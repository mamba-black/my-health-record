use crate::infrastructure::export::ClinicExporter;
use crate::infrastructure::grpc;
use crate::infrastructure::grpc as grpc_invitation;
use crate::infrastructure::grpc::access::{AccessContextBuilder, claims_of, denied_to_status};
use crate::infrastructure::grpc::clinic_api_impl::mapper::to_status;
use crate::infrastructure::grpc::clinic_api_server::ClinicApi;
use crate::infrastructure::grpc::user_api_impl::{clinic_status_to_proto, membership_to_proto};
use crate::infrastructure::grpc::{
    ClinicExport, ExportClinicRequest, Invitations, IssueInvitationRequest, IssuedInvitation,
    ListInvitationsRequest, Membership, RedeemInvitationRequest, RevokeInvitationRequest,
};
use crate::infrastructure::independent::IndependentClinics;
use administration::application::create_clinic_usecase::CreateClinicUseCase;
use administration::application::dto::create_clinic::CreateClinicCommand;
use administration::application::invitation_usecase::InvitationUseCases;
use administration::application::membership_usecase::{
    ClinicSetup, MembershipError, MembershipUseCases, MembershipWithClinic,
};
use administration::domain::invitation::InvitationStatus;
use administration::domain::organization::Organization;
use app_core::domain::access::RequestContext;
use app_core::domain::access::{
    AccessTarget, MembershipRole, MembershipStatus, ProtectedAction, authorize,
};
use std::sync::Arc;
use tonic::{Request, Response, Status};
use tracing::debug;
use user::domain::user::user::User;
use user::domain::user::user_repository::UserRepository;
use uuid::Uuid;

/// Adaptador del servicio gRPC `ClinicApi`. Todas sus operaciones exigen sesión: el
/// interceptor deja la identidad en la petición y cada operación consulta la regla.
pub struct ClinicApiImpl {
    create_clinic_use_case: Arc<CreateClinicUseCase>,
    membership_use_cases: Arc<MembershipUseCases>,
    access: Arc<AccessContextBuilder>,
    user_repository: Arc<dyn UserRepository>,
    exporter: Arc<ClinicExporter>,
    invitations: Arc<InvitationUseCases>,
    independent: IndependentClinics,
}

impl ClinicApiImpl {
    pub fn new(
        create_clinic_use_case: Arc<CreateClinicUseCase>,
        membership_use_cases: Arc<MembershipUseCases>,
        access: Arc<AccessContextBuilder>,
        user_repository: Arc<dyn UserRepository>,
        exporter: Arc<ClinicExporter>,
        invitations: Arc<InvitationUseCases>,
        independent: IndependentClinics,
    ) -> Self {
        Self {
            create_clinic_use_case,
            membership_use_cases,
            access,
            user_repository,
            exporter,
            invitations,
            independent,
        }
    }

    async fn ctx<T>(
        &self,
        request: &Request<T>,
    ) -> Result<
        (
            user::domain::user::User,
            app_core::domain::access::RequestContext,
        ),
        Status,
    > {
        let claims = claims_of(request)?;
        self.access.build(&claims).await
    }
}

fn parse_id(raw: &str, label: &str) -> Result<Uuid, Status> {
    Uuid::parse_str(raw.trim())
        .map_err(|_| Status::invalid_argument(format!("{label} no es válido")))
}

fn membership_error(error: MembershipError, organization_id: Option<Uuid>) -> Status {
    match error {
        MembershipError::Denied(denied) => denied_to_status(denied, organization_id),
        MembershipError::NotFound(message) => Status::not_found(message),
        MembershipError::AlreadyExists(message) => Status::already_exists(message),
        MembershipError::InvalidInput(message) => Status::invalid_argument(message),
        MembershipError::LastOwner => Status::failed_precondition(error.to_string()),
        MembershipError::TooManyAttempts => Status::resource_exhausted(error.to_string()),
        // El tope lo impone la base al activar a un médico.
        MembershipError::Unknown(error) if error.to_string().contains("limit_practitioners") => {
            Status::resource_exhausted("Se llegó al límite de médicos del plan de la clínica")
        }
        MembershipError::Unknown(error) => Status::internal(error.to_string()),
    }
}

fn clinic_summary(organization: &Organization) -> grpc::ClinicSummary {
    grpc::ClinicSummary {
        organization_id: organization.id.to_string(),
        name: organization.name.clone(),
        status: clinic_status_to_proto(organization.status) as i32,
        tax_id: organization.tax_id.clone(),
        legal_name: organization.legal_name.clone(),
        trade_name: organization.trade_name.clone(),
        ipress_code: organization.ipress_code.clone(),
    }
}

impl ClinicApiImpl {
    async fn independent_clinics(
        &self,
        user: &User,
    ) -> Result<Response<grpc::IndependentClinics>, Status> {
        let clinics = self
            .independent
            .list(user)
            .await?
            .into_iter()
            .map(|clinic| grpc::IndependentClinic {
                name: clinic.name,
                subdomain: clinic.subdomain,
            })
            .collect();
        Ok(Response::new(grpc::IndependentClinics { clinics }))
    }

    async fn invitations_of(
        &self,
        ctx: &RequestContext,
        organization_id: Uuid,
    ) -> Result<Response<Invitations>, Status> {
        let found = self
            .invitations
            .list(ctx, organization_id)
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        let mut invitations = Vec::with_capacity(found.len());
        for (invitation, status) in found {
            invitations.push(self.invitation(invitation, status, None).await?);
        }
        Ok(Response::new(Invitations { invitations }))
    }

    /// Con los nombres de quienes intervinieron.
    async fn invitation(
        &self,
        invitation: administration::domain::invitation::Invitation,
        status: InvitationStatus,
        issuer: Option<&User>,
    ) -> Result<grpc_invitation::Invitation, Status> {
        let issued_by_name = match issuer {
            Some(user) => user.person.name().text().clone(),
            None => self.name(invitation.issued_by).await?,
        };
        let redeemed_by_name = match invitation.redeemed_by {
            Some(id) => Some(self.name(id).await?),
            None => None,
        };
        let revoked_by_name = match invitation.revoked_by {
            Some(id) => Some(self.name(id).await?),
            None => None,
        };
        let status = match status {
            InvitationStatus::Active => grpc_invitation::InvitationStatus::Active,
            InvitationStatus::Redeemed => grpc_invitation::InvitationStatus::Redeemed,
            InvitationStatus::Expired => grpc_invitation::InvitationStatus::Expired,
            InvitationStatus::Revoked => grpc_invitation::InvitationStatus::Revoked,
        };
        Ok(grpc_invitation::Invitation {
            id: invitation.id.to_string(),
            role: match invitation.role {
                MembershipRole::Practitioner => grpc::MembershipRole::Practitioner,
                _ => grpc::MembershipRole::Receptionist,
            } as i32,
            status: status as i32,
            expires_at: invitation.expires_at,
            issued_by_name,
            redeemed_by_name,
            revoked_by_name,
        })
    }

    async fn name(&self, user_id: Uuid) -> Result<String, Status> {
        Ok(self
            .user_repository
            .find_user_by_id(&user_id)
            .await
            .map_err(|error| Status::internal(error.to_string()))?
            .map(|user| user.person.name().text().clone())
            .unwrap_or_default())
    }
}

#[tonic::async_trait]
impl ClinicApi for ClinicApiImpl {
    /// Crea una clínica pendiente de activación; quien la crea queda como su dueño.
    #[tracing::instrument(skip(self, request))]
    async fn create_clinic(
        &self,
        request: Request<grpc::CreateClinicRequest>,
    ) -> Result<Response<grpc::CreateClinicResponse>, Status> {
        let (user, ctx) = self.ctx(&request).await?;
        authorize(
            ProtectedAction::CreateClinic,
            &ctx,
            &AccessTarget::default(),
        )
        .map_err(|denied| denied_to_status(denied, None))?;

        let mut command: CreateClinicCommand = request.into_inner().into();
        // El dueño es siempre la cuenta de la sesión, nunca un dato del cliente.
        command.owner_user_id = ctx.user_id.to_string();
        if command.given_name.trim().is_empty() {
            command.given_name = user.person.name().given().join(" ");
            command.family_name = user.person.name().family().clone();
            command.email = Some(user.email());
        }
        debug!("command: {command:?}");

        self.independent.ensure_same_network(&user).await?;

        let response = self
            .create_clinic_use_case
            .execute(command)
            .await
            .map(|response| Response::new(response.into()))
            .map_err(to_status)?;
        self.access.invalidate(&ctx.user_id);
        Ok(response)
    }

    async fn create_independent_clinic(
        &self,
        request: Request<grpc::IndependentClinicRequest>,
    ) -> Result<Response<grpc::IndependentClinics>, Status> {
        let (user, ctx) = self.ctx(&request).await?;
        authorize(
            ProtectedAction::CreateClinic,
            &ctx,
            &AccessTarget::default(),
        )
        .map_err(|denied| denied_to_status(denied, None))?;
        let owns_clinic = ctx.memberships.iter().any(|membership| {
            membership.role == MembershipRole::Owner
                && membership.status == MembershipStatus::Active
        });
        if !owns_clinic {
            return Err(Status::permission_denied(
                "Solo quien ya es dueño puede abrir una clínica independiente",
            ));
        }
        let request = request.into_inner();
        self.independent
            .create(&user, &request.name, &request.subdomain)
            .await?;
        self.independent_clinics(&user).await
    }

    async fn list_independent_clinics(
        &self,
        request: Request<grpc::ListIndependentClinicsRequest>,
    ) -> Result<Response<grpc::IndependentClinics>, Status> {
        let (user, _ctx) = self.ctx(&request).await?;
        self.independent_clinics(&user).await
    }

    async fn update_clinic_setup(
        &self,
        request: Request<grpc::UpdateClinicSetupRequest>,
    ) -> Result<Response<grpc::ClinicSummary>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let request = request.into_inner();
        let organization_id = parse_id(&request.organization_id, "La clínica")?;
        self.membership_use_cases
            .update_setup(
                &ctx,
                organization_id,
                ClinicSetup {
                    tax_id: request.tax_id,
                    legal_name: request.legal_name,
                    trade_name: request.trade_name,
                    ipress_code: request.ipress_code,
                },
            )
            .await
            .map(|organization| Response::new(clinic_summary(&organization)))
            .map_err(|error| membership_error(error, Some(organization_id)))
    }

    async fn activate_clinic(
        &self,
        request: Request<grpc::ClinicIdRequest>,
    ) -> Result<Response<grpc::ClinicSummary>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let organization_id = parse_id(&request.get_ref().organization_id, "La clínica")?;
        self.membership_use_cases
            .activate_clinic(&ctx, organization_id)
            .await
            .map(|organization| Response::new(clinic_summary(&organization)))
            .map_err(|error| membership_error(error, Some(organization_id)))
    }

    async fn invite_member(
        &self,
        request: Request<grpc::InviteMemberRequest>,
    ) -> Result<Response<grpc::Membership>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let request = request.into_inner();
        let organization_id = parse_id(&request.organization_id, "La clínica")?;
        let role = match grpc::MembershipRole::try_from(request.role) {
            Ok(grpc::MembershipRole::Practitioner) => MembershipRole::Practitioner,
            Ok(grpc::MembershipRole::Admin) => MembershipRole::Admin,
            Ok(grpc::MembershipRole::Receptionist) => MembershipRole::Receptionist,
            _ => {
                return Err(Status::invalid_argument(
                    "Solo se puede invitar como médico, administrador o recepcionista",
                ));
            }
        };
        // Primero se decide si puede invitar: así no se revela si un correo existe.
        let clinic = self
            .membership_use_cases
            .clinic(&organization_id)
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        authorize(
            ProtectedAction::InviteStaff,
            &ctx,
            &administration::application::membership_usecase::clinic_target(&clinic),
        )
        .map_err(|denied| denied_to_status(denied, Some(organization_id)))?;
        let invitee = self
            .user_repository
            // Solo dentro de la organización de la clínica: nunca en otra red.
            .find_user_by_email(&clinic.network_id, request.email.trim())
            .await
            .map_err(|error| Status::internal(error.to_string()))?
            .ok_or_else(|| {
                Status::not_found(
                    "No hay una cuenta con ese correo: la persona debe registrarse primero",
                )
            })?;
        let entry = self
            .membership_use_cases
            .invite(&ctx, organization_id, invitee.id, role)
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        self.access.invalidate(&invitee.id);
        Ok(Response::new(membership_to_proto(&entry)))
    }

    async fn issue_invitation(
        &self,
        request: Request<IssueInvitationRequest>,
    ) -> Result<Response<IssuedInvitation>, Status> {
        let (user, ctx) = self.ctx(&request).await?;
        let request = request.into_inner();
        let organization_id = parse_id(&request.organization_id, "organization_id")?;
        let role = match grpc::MembershipRole::try_from(request.role) {
            Ok(grpc::MembershipRole::Practitioner) => MembershipRole::Practitioner,
            Ok(grpc::MembershipRole::Receptionist) => MembershipRole::Receptionist,
            _ => {
                return Err(Status::invalid_argument(
                    "Solo se puede invitar como médico o recepcionista",
                ));
            }
        };
        let (invitation, code) = self
            .invitations
            .issue(&ctx, organization_id, role)
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        let status = invitation.status(invitation.issued_at);
        Ok(Response::new(IssuedInvitation {
            invitation: Some(self.invitation(invitation, status, Some(&user)).await?),
            code,
        }))
    }

    async fn list_invitations(
        &self,
        request: Request<ListInvitationsRequest>,
    ) -> Result<Response<Invitations>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let organization_id = parse_id(&request.get_ref().organization_id, "organization_id")?;
        self.invitations_of(&ctx, organization_id).await
    }

    async fn revoke_invitation(
        &self,
        request: Request<RevokeInvitationRequest>,
    ) -> Result<Response<Invitations>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let request = request.into_inner();
        let organization_id = parse_id(&request.organization_id, "organization_id")?;
        self.invitations
            .revoke(
                &ctx,
                organization_id,
                parse_id(&request.invitation_id, "invitation_id")?,
            )
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        self.invitations_of(&ctx, organization_id).await
    }

    async fn redeem_invitation(
        &self,
        request: Request<RedeemInvitationRequest>,
    ) -> Result<Response<Membership>, Status> {
        let (user, ctx) = self.ctx(&request).await?;
        // El código no se registra en el log.
        let entry = self
            .invitations
            .redeem(&ctx, &request.get_ref().code)
            .await
            .map_err(|error| membership_error(error, None))?;
        self.access.invalidate(&user.id);
        Ok(Response::new(membership_to_proto(&entry)))
    }

    async fn export_clinic(
        &self,
        request: Request<ExportClinicRequest>,
    ) -> Result<Response<ClinicExport>, Status> {
        let claims = claims_of(&request)?;
        let (user, ctx) = self.access.build(&claims).await?;
        let organization_id = Uuid::parse_str(&request.get_ref().organization_id)
            .map_err(|_| Status::invalid_argument("Clínica inválida"))?;
        let clinic = self
            .membership_use_cases
            .clinic(&organization_id)
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        authorize(
            ProtectedAction::ExportClinicData,
            &ctx,
            &administration::application::membership_usecase::clinic_target(&clinic),
        )
        .map_err(|denied| denied_to_status(denied, Some(organization_id)))?;
        let archive = self
            .exporter
            .export(user.id, clinic.network_id, clinic.id, &clinic.subdomain)
            .await
            .map_err(|error| {
                tracing::error!("{error}");
                Status::internal("No se pudo exportar la clínica")
            })?;
        Ok(Response::new(ClinicExport {
            file_name: archive.file_name,
            content: archive.content,
        }))
    }

    async fn join_clinic(
        &self,
        request: Request<grpc::MembershipIdRequest>,
    ) -> Result<Response<grpc::Membership>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let membership_id = parse_id(&request.get_ref().membership_id, "La membresía")?;
        let entry = self
            .membership_use_cases
            .join(&ctx, membership_id)
            .await
            .map_err(|error| membership_error(error, None))?;
        self.done(entry)
    }

    async fn activate_practitioner(
        &self,
        request: Request<grpc::MembershipIdRequest>,
    ) -> Result<Response<grpc::Membership>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let membership_id = parse_id(&request.get_ref().membership_id, "La membresía")?;
        let entry = self
            .membership_use_cases
            .activate_practitioner(&ctx, membership_id)
            .await
            .map_err(|error| membership_error(error, None))?;
        self.done(entry)
    }

    async fn confirm_license(
        &self,
        request: Request<grpc::MembershipIdRequest>,
    ) -> Result<Response<grpc::Membership>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let membership_id = parse_id(&request.get_ref().membership_id, "La membresía")?;
        let entry = self
            .membership_use_cases
            .confirm_license(&ctx, membership_id)
            .await
            .map_err(|error| membership_error(error, None))?;
        // Confirmada por una clínica, la colegiatura deja de ser editable por el médico.
        self.user_repository
            .set_license_verified(&entry.membership.user_id)
            .await
            .map_err(|error| Status::internal(error.to_string()))?;
        self.done(entry)
    }

    async fn suspend_membership(
        &self,
        request: Request<grpc::MembershipIdRequest>,
    ) -> Result<Response<grpc::Membership>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let membership_id = parse_id(&request.get_ref().membership_id, "La membresía")?;
        let entry = self
            .membership_use_cases
            .suspend(&ctx, membership_id)
            .await
            .map_err(|error| membership_error(error, None))?;
        self.done(entry)
    }

    async fn request_membership(
        &self,
        request: Request<grpc::RequestMembershipRequest>,
    ) -> Result<Response<grpc::Membership>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let request = request.into_inner();
        let role = match grpc::MembershipRole::try_from(request.role) {
            Ok(grpc::MembershipRole::Practitioner) => MembershipRole::Practitioner,
            Ok(grpc::MembershipRole::Receptionist) => MembershipRole::Receptionist,
            _ => {
                return Err(Status::invalid_argument(
                    "Solo se puede pedir entrar como médico o recepcionista",
                ));
            }
        };
        let entry = self
            .membership_use_cases
            .request_membership(&ctx, &request.subdomain, role)
            .await
            .map_err(|error| membership_error(error, None))?;
        self.done(entry)
    }

    async fn approve_membership(
        &self,
        request: Request<grpc::MembershipIdRequest>,
    ) -> Result<Response<grpc::Membership>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let membership_id = parse_id(&request.get_ref().membership_id, "La membresía")?;
        let entry = self
            .membership_use_cases
            .approve(&ctx, membership_id)
            .await
            .map_err(|error| membership_error(error, None))?;
        self.done(entry)
    }

    async fn list_clinic_members(
        &self,
        request: Request<grpc::ClinicIdRequest>,
    ) -> Result<Response<grpc::ClinicMembers>, Status> {
        let (_user, ctx) = self.ctx(&request).await?;
        let organization_id = parse_id(&request.get_ref().organization_id, "La clínica")?;
        let organization = self
            .membership_use_cases
            .clinic(&organization_id)
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        let memberships = self
            .membership_use_cases
            .list_members(&ctx, organization_id)
            .await
            .map_err(|error| membership_error(error, Some(organization_id)))?;
        let mut members = Vec::with_capacity(memberships.len());
        for membership in memberships {
            let person = self
                .user_repository
                .find_user_by_id(&membership.user_id)
                .await
                .map_err(|error| Status::internal(error.to_string()))?;
            let (display_name, email) = person
                .map(|user| (user.person.name().text().clone(), user.email()))
                .unwrap_or_default();
            members.push(grpc::ClinicMember {
                membership: Some(membership_to_proto(&MembershipWithClinic {
                    membership,
                    organization: organization.clone(),
                })),
                display_name,
                email,
            });
        }
        Ok(Response::new(grpc::ClinicMembers { members }))
    }
}

impl ClinicApiImpl {
    /// Invalida las membresías en caché del afectado y responde.
    fn done(&self, entry: MembershipWithClinic) -> Result<Response<grpc::Membership>, Status> {
        self.access.invalidate(&entry.membership.user_id);
        Ok(Response::new(membership_to_proto(&entry)))
    }
}

mod mapper {
    use crate::infrastructure::grpc;
    use administration::application::dto::create_clinic::{
        CreateClinicCommand, CreateClinicError, CreateClinicResponse,
    };
    use tonic::Status;

    /// Traduce el DTO plano de la API al comando del caso de uso.
    ///
    /// El mapeo a Value Objects FHIR ocurre después, dentro del dominio: la
    /// estructura plana del DTO no cruza esa frontera.
    impl From<grpc::CreateClinicRequest> for CreateClinicCommand {
        fn from(request: grpc::CreateClinicRequest) -> Self {
            // `network_id` del contrato se ignora: la clínica cuelga siempre de la
            // Organization raíz de su dueño.
            CreateClinicCommand {
                owner_user_id: request.owner_user_id,
                name: request.name,
                subdomain: request.subdomain,
                tax_id: request.tax_id,
                given_name: request.given_name,
                family_name: request.family_name,
                second_family_name: request.second_family_name,
                email: request.email,
                phone: request.phone,
                medical_license_number: request.medical_license_number,
            }
        }
    }

    impl From<CreateClinicResponse> for grpc::CreateClinicResponse {
        fn from(response: CreateClinicResponse) -> Self {
            grpc::CreateClinicResponse {
                organization_id: response.organization_id.to_string(),
                network_id: response.network_id.to_string(),
                practitioner_id: response.practitioner_id.to_string(),
                already_existed: response.already_existed,
            }
        }
    }

    pub fn to_status(error: CreateClinicError) -> Status {
        match error {
            CreateClinicError::InvalidOwnerUserId(_)
            | CreateClinicError::EmptyName
            | CreateClinicError::EmptySubdomain
            | CreateClinicError::ReservedSubdomain(_)
            | CreateClinicError::InvalidSubdomainFormat(_) => {
                Status::invalid_argument(error.to_string())
            }
            CreateClinicError::SubdomainAlreadyExists(_) => {
                Status::already_exists(error.to_string())
            }
            CreateClinicError::MissingPractitioner | CreateClinicError::Unknown(_) => {
                Status::internal(error.to_string())
            }
        }
    }
}
