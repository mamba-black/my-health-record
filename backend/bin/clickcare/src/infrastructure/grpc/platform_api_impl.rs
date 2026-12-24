//! APIs de los operadores de la plataforma.
//!
//! No comparten nada con la sesión de las clínicas: otra clave, otro tipo de token y
//! otra tabla de identidades. Cada llamada comprueba que el operador siga activo.

use crate::infrastructure::grpc;
use crate::infrastructure::grpc::access::{
    AccessContextBuilder, bearer_token, claims_of, field_to_proto,
};
use crate::infrastructure::grpc::clinic_subscription_api_server::ClinicSubscriptionApi;
use crate::infrastructure::grpc::platform_admin_api_server::PlatformAdminApi;
use crate::infrastructure::grpc::platform_auth_api_server::PlatformAuthApi;
use crate::infrastructure::grpc::subdomain_resolver::SubdomainResolver;
use crate::infrastructure::grpc::support_access_api_server::SupportAccessApi;
use crate::infrastructure::grpc::user_api_impl::clinic_status_to_proto;
use app_core::domain::access::{MembershipRole, MembershipStatus};
use app_core::domain::subscription::SubscriptionStage;
use async_trait::async_trait;
use platform::application::audit_usecase::AuditUseCases;
use platform::application::clinic_usecase::ClinicUseCases;
use platform::application::integration::ClinicAdministration;
use platform::application::integration::{GoogleAccount, GoogleAccountVerifier};
use platform::application::sign_in_usecase::SignInUseCases;
use platform::application::support_usecase::SupportUseCases;
use platform::domain::audit::{AuditEntry, AuditFilter};
use platform::domain::clinic::NewClinic;
use platform::domain::clinic::{Activity, Clinic, ClinicDetail, ClinicSearch};
use platform::domain::error::PlatformError;
use platform::domain::operator::Operator;
use platform::domain::support::SupportGrant;
use std::sync::Arc;
use subscription::application::subscription_usecase::{
    PlanChange, SubscriptionOverview, SubscriptionUseCases,
};
use subscription::domain::error::SubscriptionError;
use subscription::domain::payment::{NewPayment, Payment, PaymentMethod};
use subscription::domain::plan::{Plan, PlanSettings};
use subscription::domain::proof::ProofStatus;
use tonic::{Request, Response, Status};
use tracing::error;
use user::application::dto::sign_in::SignInError;
use user::application::integration::service::token_service::TokenService;
use uuid::Uuid;

/// Cuenta de la sesión y clínica pedida, solo si es su dueño activo.
async fn owner_of<T>(
    access: &AccessContextBuilder,
    request: &Request<T>,
    id: &str,
) -> Result<(Uuid, Uuid), Status> {
    let (_user, ctx) = access.build(&claims_of(request)?).await?;
    let id = required_id(id, "organization_id")?;
    let is_owner = ctx.memberships.iter().any(|membership| {
        membership.organization_id == id
            && membership.role == MembershipRole::Owner
            && membership.status == MembershipStatus::Active
    });
    if is_owner {
        Ok((ctx.user_id, id))
    } else {
        Err(Status::permission_denied(
            "Solo el dueño de la clínica puede hacer esto",
        ))
    }
}

async fn proofs_response(
    subscriptions: &SubscriptionUseCases,
    network_id: &Uuid,
) -> Result<Response<grpc::PaymentProofs>, Status> {
    let proofs = subscriptions
        .proofs(network_id)
        .await
        .map_err(subscription_to_status)?
        .into_iter()
        .map(|proof| grpc::PaymentProofInfo {
            id: proof.id.to_string(),
            file_name: proof.file_name,
            status: match proof.status {
                ProofStatus::Pending => grpc::ProofStatus::Pending,
                ProofStatus::Approved => grpc::ProofStatus::Approved,
                ProofStatus::Rejected => grpc::ProofStatus::Rejected,
            } as i32,
            reject_reason: proof.reject_reason,
            created_at: proof.created_at.as_second(),
        })
        .collect();
    Ok(Response::new(grpc::PaymentProofs { proofs }))
}

/// `ClinicSubscriptionApi`: el dueño sube sus comprobantes de pago.
pub struct ClinicSubscriptionApiImpl {
    pub subscriptions: Arc<SubscriptionUseCases>,
    pub clinics: Arc<dyn ClinicAdministration>,
    pub access: Arc<AccessContextBuilder>,
}

impl ClinicSubscriptionApiImpl {
    /// Cuenta y red de la clínica, solo para su dueño.
    async fn network<T>(&self, request: &Request<T>, id: &str) -> Result<(Uuid, Uuid), Status> {
        let (owner, id) = owner_of(&self.access, request, id).await?;
        let clinic = self
            .clinics
            .find(&id)
            .await
            .map_err(to_status)?
            .ok_or_else(|| Status::not_found("La clínica no existe"))?;
        Ok((owner, clinic.network_id))
    }
}

#[async_trait]
impl ClinicSubscriptionApi for ClinicSubscriptionApiImpl {
    async fn get_my_subscription(
        &self,
        request: Request<grpc::ClinicProofsRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let (_owner, network_id) = self
            .network(&request, &request.get_ref().organization_id)
            .await?;
        let mut overview = self
            .subscriptions
            .overview(&network_id, jiff::Timestamp::now())
            .await
            .map_err(subscription_to_status)?;
        // Los anulados y su motivo son del registro interno de la plataforma.
        overview.payments.retain(|payment| payment.voided.is_none());
        let usage = self
            .subscriptions
            .usage(&network_id)
            .await
            .map_err(subscription_to_status)?;
        Ok(Response::new(grpc::NetworkSubscriptionInfo {
            usage: Some(grpc::PlanUsage {
                appointments_used: usage.appointments_used,
                appointments_limit: usage.limits.appointments_per_month,
                active_practitioners: usage.active_practitioners,
                practitioners_limit: usage.limits.active_practitioners,
            }),
            ..subscription_to_proto(overview)
        }))
    }

    async fn get_my_payment_receipt(
        &self,
        request: Request<grpc::PaymentReceiptRequest>,
    ) -> Result<Response<grpc::PaymentReceipt>, Status> {
        let (_owner, id) =
            owner_of(&self.access, &request, &request.get_ref().organization_id).await?;
        let clinic = self
            .clinics
            .find(&id)
            .await
            .map_err(to_status)?
            .ok_or_else(|| Status::not_found("La clínica no existe"))?;
        let payment_id = required_id(&request.get_ref().payment_id, "payment_id")?;
        let now = jiff::Timestamp::now();
        let (payment, number) = self
            .subscriptions
            .receipt(&clinic.network_id, &payment_id, now)
            .await
            .map_err(subscription_to_status)?;
        let html = receipt_html(
            clinic.legal_name.as_deref().unwrap_or(&clinic.name),
            clinic.tax_id.as_deref(),
            &payment,
            number,
            now,
        );
        Ok(Response::new(grpc::PaymentReceipt { html }))
    }

    async fn request_plan_change(
        &self,
        request: Request<grpc::RequestPlanChangeRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let (owner, network_id) = self
            .network(&request, &request.get_ref().organization_id)
            .await?;
        let request = request.into_inner();
        let now = jiff::Timestamp::now();
        self.subscriptions
            .request_plan(
                owner,
                network_id,
                plan_from_proto(request.plan())?,
                request.contracted_practitioners,
                now,
            )
            .await
            .map_err(subscription_to_status)?;
        let mut overview = self
            .subscriptions
            .overview(&network_id, now)
            .await
            .map_err(subscription_to_status)?;
        overview.payments.retain(|payment| payment.voided.is_none());
        Ok(Response::new(subscription_to_proto(overview)))
    }

    async fn upload_payment_proof(
        &self,
        request: Request<grpc::UploadProofRequest>,
    ) -> Result<Response<grpc::PaymentProofs>, Status> {
        let (owner, network_id) = self
            .network(&request, &request.get_ref().organization_id)
            .await?;
        let request = request.into_inner();
        self.subscriptions
            .upload_proof(
                owner,
                network_id,
                &request.file_name,
                &request.content,
                jiff::Timestamp::now(),
            )
            .await
            .map_err(subscription_to_status)?;
        proofs_response(&self.subscriptions, &network_id).await
    }

    async fn list_my_payment_proofs(
        &self,
        request: Request<grpc::ClinicProofsRequest>,
    ) -> Result<Response<grpc::PaymentProofs>, Status> {
        let (_owner, network_id) = self
            .network(&request, &request.get_ref().organization_id)
            .await?;
        proofs_response(&self.subscriptions, &network_id).await
    }
}

/// `SupportAccessApi`: el dueño abre y cierra el soporte temporal de su clínica.
pub struct SupportAccessApiImpl {
    pub support: Arc<SupportUseCases>,
    pub access: Arc<AccessContextBuilder>,
}

impl SupportAccessApiImpl {
    /// Cuenta de la sesión y clínica pedida, solo si es su dueño activo.
    async fn owner<T>(&self, request: &Request<T>, id: &str) -> Result<(Uuid, Uuid), Status> {
        owner_of(&self.access, request, id).await
    }
}

fn support_access(grant: Option<SupportGrant>) -> Response<grpc::SupportAccess> {
    Response::new(grpc::SupportAccess {
        expires_at: grant.map(|grant| grant.expires_at.as_second()),
    })
}

#[async_trait]
impl SupportAccessApi for SupportAccessApiImpl {
    async fn get_support_access(
        &self,
        request: Request<grpc::SupportClinicRequest>,
    ) -> Result<Response<grpc::SupportAccess>, Status> {
        let (_owner, id) = self
            .owner(&request, &request.get_ref().organization_id)
            .await?;
        let grant = self
            .support
            .status(id, jiff::Timestamp::now())
            .await
            .map_err(to_status)?;
        Ok(support_access(grant))
    }

    async fn grant_support_access(
        &self,
        request: Request<grpc::GrantSupportRequest>,
    ) -> Result<Response<grpc::SupportAccess>, Status> {
        let (owner, id) = self
            .owner(&request, &request.get_ref().organization_id)
            .await?;
        let request = request.into_inner();
        let grant = self
            .support
            .grant(
                owner,
                id,
                request.hours,
                &request.reason,
                jiff::Timestamp::now(),
            )
            .await
            .map_err(to_status)?;
        Ok(support_access(Some(grant)))
    }

    async fn revoke_support_access(
        &self,
        request: Request<grpc::SupportClinicRequest>,
    ) -> Result<Response<grpc::SupportAccess>, Status> {
        let (owner, id) = self
            .owner(&request, &request.get_ref().organization_id)
            .await?;
        self.support.revoke(owner, id).await.map_err(to_status)?;
        Ok(support_access(None))
    }
}

/// Adapta el verificador de Google del contexto `user`.
pub struct GoogleAccountVerifierAdapter {
    pub token_service: Arc<dyn TokenService>,
}

#[async_trait]
impl GoogleAccountVerifier for GoogleAccountVerifierAdapter {
    async fn verify(&self, id_token: &str) -> Result<GoogleAccount, PlatformError> {
        let identity = self
            .token_service
            .validate_identity(id_token)
            .await
            .map_err(|error| match error {
                SignInError::UnknownError(error) => PlatformError::Unknown(error),
                _ => PlatformError::SignInRejected,
            })?;
        match identity.subject {
            Some(subject) if identity.email_verified => Ok(GoogleAccount {
                subject,
                email: identity.email,
            }),
            _ => Err(PlatformError::SignInRejected),
        }
    }
}

pub struct PlatformAuthApiImpl {
    pub sign_in: Arc<SignInUseCases>,
}

pub struct PlatformAdminApiImpl {
    pub sign_in: Arc<SignInUseCases>,
    pub audit: Arc<AuditUseCases>,
    pub clinics: Arc<ClinicUseCases>,
    pub subscriptions: Arc<SubscriptionUseCases>,
    pub subdomains: Arc<SubdomainResolver>,
    pub support: Arc<SupportUseCases>,
}

impl PlatformAdminApiImpl {
    async fn operator<T>(&self, request: &Request<T>) -> Result<Operator, Status> {
        self.sign_in
            .authenticate(bearer_token(request.metadata())?)
            .await
            .map_err(to_status)
    }

    /// Operador que además es administrador de la plataforma.
    async fn admin<T>(&self, request: &Request<T>) -> Result<Operator, Status> {
        let operator = self.operator(request).await?;
        operator.require_admin().map_err(to_status)?;
        Ok(operator)
    }

    async fn support_agenda(
        &self,
        operator: &Operator,
        id: Uuid,
    ) -> Result<Response<grpc::SupportAgendaInfo>, Status> {
        let agenda = self
            .support
            .agenda(operator, id, jiff::Timestamp::now())
            .await
            .map_err(to_status)?;
        Ok(Response::new(grpc::SupportAgendaInfo {
            practitioners: agenda
                .practitioners
                .into_iter()
                .map(|practitioner| grpc::SupportPractitionerInfo {
                    name: practitioner.name,
                    slot_minutes: practitioner.slot_minutes,
                    blocks: practitioner.blocks,
                })
                .collect(),
            appointments: agenda
                .appointments
                .into_iter()
                .map(|appointment| grpc::SupportAppointmentInfo {
                    practitioner_name: appointment.practitioner_name,
                    start: appointment.start.as_second(),
                    end: appointment.end.as_second(),
                    status: appointment.status,
                })
                .collect(),
        }))
    }

    async fn plan_settings_list(&self) -> Result<Response<grpc::PlanSettingsList>, Status> {
        let plans = self
            .subscriptions
            .plan_settings()
            .await
            .map_err(subscription_to_status)?
            .into_iter()
            .map(|settings| grpc::PlanSettingsInfo {
                plan: plan_to_proto(settings.plan) as i32,
                max_practitioners: settings.max_practitioners,
                appointments_per_month: settings.appointments_per_month,
            })
            .collect();
        Ok(Response::new(grpc::PlanSettingsList { plans }))
    }

    async fn network_of(&self, operator: &Operator, organization_id: &str) -> Result<Uuid, Status> {
        let id = required_id(organization_id, "organization_id")?;
        Ok(self
            .clinics
            .detail(operator, &id, jiff::Timestamp::now())
            .await
            .map_err(to_status)?
            .clinic
            .network_id)
    }

    /// Detalle de una clínica con la suscripción de su red. Queda auditado.
    async fn clinic_detail(
        &self,
        operator: &Operator,
        id: &Uuid,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let now = jiff::Timestamp::now();
        let detail = self
            .clinics
            .detail(operator, id, now)
            .await
            .map_err(to_status)?;
        let subscription = self
            .subscriptions
            .overview(&detail.clinic.network_id, now)
            .await
            .map_err(subscription_to_status)?;
        let mut response = detail_to_proto(detail, subscription);
        response.can_administer = operator.require_admin().is_ok();
        response.support_expires_at = self
            .support
            .status_for(operator, *id, jiff::Timestamp::now())
            .await
            .map_err(to_status)?
            .map(|grant| grant.expires_at.as_second());
        Ok(Response::new(response))
    }

    async fn set_member_blocked(
        &self,
        request: Request<grpc::MemberChangeRequest>,
        blocked: bool,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.operator(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        let membership_id = required_id(&request.membership_id, "membership_id")?;
        self.clinics
            .set_member_blocked(&operator, &id, &membership_id, blocked, &request.reason)
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn network_subscription(
        &self,
        network_id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let overview = self
            .subscriptions
            .overview(network_id, now)
            .await
            .map_err(subscription_to_status)?;
        Ok(Response::new(subscription_to_proto(overview)))
    }
}

#[tonic::async_trait]
impl PlatformAuthApi for PlatformAuthApiImpl {
    async fn sign_in(
        &self,
        request: Request<grpc::OperatorSignInRequest>,
    ) -> Result<Response<grpc::OperatorSession>, Status> {
        let request = request.into_inner();
        let (operator, session) = self
            .sign_in
            .sign_in(
                &request.id_token,
                &request.totp_code,
                jiff::Timestamp::now(),
            )
            .await
            .map_err(to_status)?;
        Ok(Response::new(grpc::OperatorSession {
            access_token: session.token,
            expires_at: session.expires_at,
            email: operator.email,
        }))
    }
}

#[tonic::async_trait]
impl PlatformAdminApi for PlatformAdminApiImpl {
    async fn list_audit_events(
        &self,
        request: Request<grpc::ListAuditEventsRequest>,
    ) -> Result<Response<grpc::AuditEvents>, Status> {
        let operator = self.operator(&request).await?;
        let request = request.into_inner();
        let filter = AuditFilter {
            organization_id: optional_id(request.organization_id, "organization_id")?,
            network_id: optional_id(request.network_id, "network_id")?,
            operator_id: optional_id(request.operator_id, "operator_id")?,
            from: optional_instant(request.from, "from")?,
            until: optional_instant(request.until, "until")?,
            before_id: optional_id(request.before_id, "before_id")?,
            limit: request.limit,
        };
        let events = self
            .audit
            .list(&operator, &filter)
            .await
            .map_err(to_status)?
            .into_iter()
            .map(entry_to_proto)
            .collect();
        Ok(Response::new(grpc::AuditEvents { events }))
    }

    async fn search_clinics(
        &self,
        request: Request<grpc::SearchClinicsRequest>,
    ) -> Result<Response<grpc::AdminClinics>, Status> {
        let operator = self.operator(&request).await?;
        let request = request.into_inner();
        let search = ClinicSearch {
            text: request.text,
            before_id: optional_id(request.before_id, "before_id")?,
            limit: request.limit,
        };
        let clinics = self
            .clinics
            .search(&operator, &search)
            .await
            .map_err(to_status)?;
        let network_ids: Vec<Uuid> = clinics.iter().map(|clinic| clinic.network_id).collect();
        let subscriptions = self
            .subscriptions
            .overviews(&network_ids, jiff::Timestamp::now())
            .await
            .map_err(subscription_to_status)?;
        let pending = self
            .subscriptions
            .networks_with_pending_proofs(&network_ids)
            .await
            .map_err(subscription_to_status)?;
        let requested = self
            .subscriptions
            .networks_with_plan_requests(&network_ids)
            .await
            .map_err(subscription_to_status)?;
        let clinics = clinics
            .into_iter()
            .map(|clinic| {
                let subscription = subscriptions.get(&clinic.network_id);
                let proof_pending = pending.contains(&clinic.network_id);
                grpc::AdminClinic {
                    proof_pending,
                    plan_request_pending: requested.contains(&clinic.network_id),
                    ..clinic_to_proto(clinic, subscription)
                }
            })
            .collect();
        Ok(Response::new(grpc::AdminClinics { clinics }))
    }

    async fn get_clinic(
        &self,
        request: Request<grpc::AdminClinicRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.operator(&request).await?;
        let id = required_id(&request.into_inner().organization_id, "organization_id")?;
        self.clinic_detail(&operator, &id).await
    }

    async fn create_clinic_for_owner(
        &self,
        request: Request<grpc::CreateOwnerClinicRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let clinic = NewClinic {
            name: request.name,
            subdomain: request.subdomain,
            owner_email: request.owner_email,
            given_name: request.given_name,
            family_name: request.family_name,
        };
        let id = self
            .clinics
            .create(&operator, clinic, &request.reason)
            .await
            .map_err(to_status)?;
        self.subdomains.forget_all().await;
        self.clinic_detail(&operator, &id).await
    }

    async fn suspend_clinic(
        &self,
        request: Request<grpc::ClinicChangeRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.clinics
            .suspend(&operator, &id, &request.reason)
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn reactivate_clinic(
        &self,
        request: Request<grpc::ClinicChangeRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.clinics
            .reactivate(&operator, &id, &request.reason)
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn set_clinic_domain(
        &self,
        request: Request<grpc::SetClinicDomainRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.clinics
            .set_domain(&operator, &id, &request.domain, &request.reason)
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn request_support_code(
        &self,
        request: Request<grpc::ClinicChangeRequest>,
    ) -> Result<Response<grpc::SupportCodeSent>, Status> {
        let operator = self.operator(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.support
            .request_code(&operator, id, &request.reason, jiff::Timestamp::now())
            .await
            .map_err(to_status)?;
        Ok(Response::new(grpc::SupportCodeSent {}))
    }

    async fn confirm_support_code(
        &self,
        request: Request<grpc::SupportCodeRequest>,
    ) -> Result<Response<grpc::SupportAgendaInfo>, Status> {
        let operator = self.operator(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.support
            .confirm_code(&operator, id, &request.code, jiff::Timestamp::now())
            .await
            .map_err(to_status)?;
        self.support_agenda(&operator, id).await
    }

    async fn get_support_agenda(
        &self,
        request: Request<grpc::AdminClinicRequest>,
    ) -> Result<Response<grpc::SupportAgendaInfo>, Status> {
        let operator = self.operator(&request).await?;
        let id = required_id(&request.into_inner().organization_id, "organization_id")?;
        self.support_agenda(&operator, id).await
    }

    async fn rename_clinic(
        &self,
        request: Request<grpc::RenameClinicRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.clinics
            .rename(
                &operator,
                &id,
                &request.name,
                &request.subdomain,
                &request.reason,
            )
            .await
            .map_err(to_status)?;
        self.subdomains.forget_all().await;
        self.clinic_detail(&operator, &id).await
    }

    async fn block_member(
        &self,
        request: Request<grpc::MemberChangeRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        self.set_member_blocked(request, true).await
    }

    async fn unblock_member(
        &self,
        request: Request<grpc::MemberChangeRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        self.set_member_blocked(request, false).await
    }

    async fn set_account_blocked(
        &self,
        request: Request<grpc::AccountChangeRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        let membership_id = required_id(&request.membership_id, "membership_id")?;
        self.clinics
            .set_account_blocked(
                &operator,
                &id,
                &membership_id,
                request.blocked,
                &request.reason,
            )
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn invite_member(
        &self,
        request: Request<grpc::InviteStaffByEmailRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.operator(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        let role = role_from_proto(request.role())?;
        self.clinics
            .invite_member(&operator, &id, &request.email, role, &request.reason)
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn change_owner(
        &self,
        request: Request<grpc::ChangeOwnerRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.clinics
            .transfer_ownership(&operator, &id, &request.email, &request.reason)
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn change_plan(
        &self,
        request: Request<grpc::ChangePlanRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let change = PlanChange {
            network_id: required_id(&request.network_id, "network_id")?,
            plan: plan_from_proto(request.plan())?,
            contracted_practitioners: request.contracted_practitioners,
            reason: request.reason,
        };
        let now = jiff::Timestamp::now();
        self.subscriptions
            .change_plan(operator.id, &change, now)
            .await
            .map_err(subscription_to_status)?;
        self.network_subscription(&change.network_id, now).await
    }

    async fn review_plan_request(
        &self,
        request: Request<grpc::ReviewPlanRequestRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let network_id = required_id(&request.network_id, "network_id")?;
        let reason = request
            .reject_reason
            .as_deref()
            .map(str::trim)
            .filter(|reason| !reason.is_empty());
        let now = jiff::Timestamp::now();
        self.subscriptions
            .review_plan_request(operator.id, network_id, reason, now)
            .await
            .map_err(subscription_to_status)?;
        self.network_subscription(&network_id, now).await
    }

    async fn register_payment(
        &self,
        request: Request<grpc::RegisterPaymentRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let network_id = required_id(&request.network_id, "network_id")?;
        let payment = NewPayment {
            network_id,
            amount_cents: request.amount_cents,
            method: method_from_proto(request.method())?,
            paid_on: date(&request.paid_on, "paid_on")?,
            period_start: date(&request.period_start, "period_start")?,
            period_end: date(&request.period_end, "period_end")?,
            reference: request.reference,
            registered_by: operator.id,
        };
        let now = jiff::Timestamp::now();
        self.subscriptions
            .register_payment(payment, now)
            .await
            .map_err(subscription_to_status)?;
        self.network_subscription(&network_id, now).await
    }

    async fn mark_month_paid(
        &self,
        request: Request<grpc::MarkMonthPaidRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let network_id = required_id(&request.network_id, "network_id")?;
        let method = method_from_proto(request.method())?;
        let now = jiff::Timestamp::now();
        self.subscriptions
            .mark_month_paid(operator.id, network_id, request.amount_cents, method, now)
            .await
            .map_err(subscription_to_status)?;
        self.network_subscription(&network_id, now).await
    }

    async fn get_payment_receipt(
        &self,
        request: Request<grpc::PaymentReceiptRequest>,
    ) -> Result<Response<grpc::PaymentReceipt>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        let payment_id = required_id(&request.payment_id, "payment_id")?;
        let now = jiff::Timestamp::now();
        let clinic = self
            .clinics
            .detail(&operator, &id, now)
            .await
            .map_err(to_status)?
            .clinic;
        let (payment, number) = self
            .subscriptions
            .receipt(&clinic.network_id, &payment_id, now)
            .await
            .map_err(subscription_to_status)?;
        let html = receipt_html(
            clinic.legal_name.as_deref().unwrap_or(&clinic.name),
            clinic.tax_id.as_deref(),
            &payment,
            number,
            now,
        );
        Ok(Response::new(grpc::PaymentReceipt { html }))
    }

    async fn get_plan_settings(
        &self,
        request: Request<grpc::GetPlanSettingsRequest>,
    ) -> Result<Response<grpc::PlanSettingsList>, Status> {
        self.admin(&request).await?;
        self.plan_settings_list().await
    }

    async fn update_plan_settings(
        &self,
        request: Request<grpc::UpdatePlanSettingsRequest>,
    ) -> Result<Response<grpc::PlanSettingsList>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let settings = request
            .settings
            .ok_or_else(|| Status::invalid_argument("Faltan los límites"))?;
        let settings = PlanSettings {
            plan: plan_from_proto(settings.plan())?,
            max_practitioners: settings.max_practitioners,
            appointments_per_month: settings.appointments_per_month,
        };
        self.subscriptions
            .update_plan_settings(operator.id, settings, &request.reason)
            .await
            .map_err(subscription_to_status)?;
        self.plan_settings_list().await
    }

    async fn list_payment_proofs(
        &self,
        request: Request<grpc::ClinicProofsRequest>,
    ) -> Result<Response<grpc::PaymentProofs>, Status> {
        let operator = self.admin(&request).await?;
        let network_id = self
            .network_of(&operator, &request.get_ref().organization_id)
            .await?;
        proofs_response(&self.subscriptions, &network_id).await
    }

    async fn get_payment_proof_file(
        &self,
        request: Request<grpc::ProofFileRequest>,
    ) -> Result<Response<grpc::PaymentProofFile>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let network_id = self.network_of(&operator, &request.organization_id).await?;
        let proof_id = required_id(&request.proof_id, "proof_id")?;
        let (proof, content) = self
            .subscriptions
            .proof_file(&network_id, &proof_id)
            .await
            .map_err(subscription_to_status)?;
        Ok(Response::new(grpc::PaymentProofFile {
            content_type: proof.content_type,
            content,
        }))
    }

    async fn approve_payment_proof(
        &self,
        request: Request<grpc::ApproveProofRequest>,
    ) -> Result<Response<grpc::PaymentProofs>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let method = method_from_proto(request.method())?;
        let network_id = self.network_of(&operator, &request.organization_id).await?;
        let proof_id = required_id(&request.proof_id, "proof_id")?;
        self.subscriptions
            .approve_proof(
                operator.id,
                network_id,
                &proof_id,
                request.amount_cents,
                method,
                jiff::Timestamp::now(),
            )
            .await
            .map_err(subscription_to_status)?;
        proofs_response(&self.subscriptions, &network_id).await
    }

    async fn reject_payment_proof(
        &self,
        request: Request<grpc::RejectProofRequest>,
    ) -> Result<Response<grpc::PaymentProofs>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let network_id = self.network_of(&operator, &request.organization_id).await?;
        let proof_id = required_id(&request.proof_id, "proof_id")?;
        self.subscriptions
            .reject_proof(
                operator.id,
                network_id,
                &proof_id,
                &request.reason,
                jiff::Timestamp::now(),
            )
            .await
            .map_err(subscription_to_status)?;
        proofs_response(&self.subscriptions, &network_id).await
    }

    async fn void_payment(
        &self,
        request: Request<grpc::VoidPaymentRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let operator = self.admin(&request).await?;
        let request = request.into_inner();
        let payment_id = required_id(&request.payment_id, "payment_id")?;
        let now = jiff::Timestamp::now();
        let network_id = self
            .subscriptions
            .void_payment(operator.id, &payment_id, &request.reason, now)
            .await
            .map_err(subscription_to_status)?;
        self.network_subscription(&network_id, now).await
    }
}

/// Constancia interna de un pago. No reemplaza a una boleta ni a una factura.
fn receipt_html(
    clinic_name: &str,
    tax_id: Option<&str>,
    payment: &Payment,
    number: i64,
    now: jiff::Timestamp,
) -> String {
    let day = |date: jiff::civil::Date| date.strftime("%d/%m/%Y").to_string();
    let method = match payment.method {
        PaymentMethod::Transfer => "Transferencia",
        PaymentMethod::Yape => "Yape",
        PaymentMethod::Plin => "Plin",
        PaymentMethod::Cash => "Efectivo",
        PaymentMethod::Other => "Otro",
    };
    let cells: String = [
        ("Constancia N.º", format!("{number:06}")),
        ("Clínica", clinic_name.to_string()),
        ("RUC", tax_id.unwrap_or("—").to_string()),
        (
            "Monto",
            format!(
                "S/ {}.{:02}",
                payment.amount_cents / 100,
                payment.amount_cents % 100
            ),
        ),
        ("Medio de pago", method.to_string()),
        ("Referencia", payment.reference.clone()),
        ("Fecha de pago", day(payment.paid_on)),
        (
            "Periodo cubierto",
            format!(
                "{} – {}",
                day(payment.period_start),
                day(payment.period_end)
            ),
        ),
        (
            "Emitida",
            day(subscription::domain::calendar::lima_date(now)),
        ),
    ]
    .into_iter()
    .map(|(label, value)| format!("<tr><th>{label}</th><td>{}</td></tr>", escape_html(&value)))
    .collect();
    format!(
        "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\">\
         <title>Constancia de pago {number:06}</title>\
         <style>body{{font-family:sans-serif;margin:48px;color:#0f172a}}\
         table{{border-collapse:collapse;width:100%}}\
         th,td{{border-bottom:1px solid #cbd5e1;padding:8px;text-align:left}}\
         th{{width:35%}}p{{color:#475569}}</style></head>\
         <body><h1>ClickCare</h1><h2>Constancia de pago</h2><table>{cells}</table>\
         <p>Documento informativo. No es un comprobante de pago ante SUNAT.</p></body></html>"
    )
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn role_from_proto(role: grpc::MembershipRole) -> Result<MembershipRole, Status> {
    match role {
        grpc::MembershipRole::Owner => Ok(MembershipRole::Owner),
        grpc::MembershipRole::Admin => Ok(MembershipRole::Admin),
        grpc::MembershipRole::Practitioner => Ok(MembershipRole::Practitioner),
        grpc::MembershipRole::Receptionist => Ok(MembershipRole::Receptionist),
        grpc::MembershipRole::Unspecified => Err(Status::invalid_argument("Elige el rol")),
    }
}

fn role_to_proto(role: MembershipRole) -> grpc::MembershipRole {
    match role {
        MembershipRole::Owner => grpc::MembershipRole::Owner,
        MembershipRole::Admin => grpc::MembershipRole::Admin,
        MembershipRole::Practitioner => grpc::MembershipRole::Practitioner,
        MembershipRole::Receptionist => grpc::MembershipRole::Receptionist,
    }
}

fn status_to_proto(status: MembershipStatus) -> grpc::MembershipStatus {
    match status {
        MembershipStatus::Invited => grpc::MembershipStatus::Invited,
        MembershipStatus::Requested => grpc::MembershipStatus::Requested,
        MembershipStatus::Pending => grpc::MembershipStatus::Pending,
        MembershipStatus::Active => grpc::MembershipStatus::Active,
        MembershipStatus::Suspended => grpc::MembershipStatus::Suspended,
    }
}

fn required_id(raw: &str, field: &str) -> Result<Uuid, Status> {
    Uuid::parse_str(raw)
        .map_err(|_invalid| Status::invalid_argument(format!("{field} no es un UUID")))
}

fn date(raw: &str, field: &str) -> Result<jiff::civil::Date, Status> {
    raw.parse()
        .map_err(|_invalid| Status::invalid_argument(format!("{field} no es una fecha AAAA-MM-DD")))
}

fn plan_from_proto(plan: grpc::SubscriptionPlan) -> Result<Plan, Status> {
    match plan {
        grpc::SubscriptionPlan::Free => Ok(Plan::Free),
        grpc::SubscriptionPlan::Agenda => Ok(Plan::Agenda),
        grpc::SubscriptionPlan::Clinic => Ok(Plan::Clinic),
        grpc::SubscriptionPlan::Unspecified => Err(Status::invalid_argument("Elige un plan")),
    }
}

fn plan_to_proto(plan: Plan) -> grpc::SubscriptionPlan {
    match plan {
        Plan::Free => grpc::SubscriptionPlan::Free,
        Plan::Agenda => grpc::SubscriptionPlan::Agenda,
        Plan::Clinic => grpc::SubscriptionPlan::Clinic,
    }
}

fn stage_to_proto(stage: SubscriptionStage) -> grpc::SubscriptionStage {
    match stage {
        SubscriptionStage::Current => grpc::SubscriptionStage::Current,
        SubscriptionStage::Grace => grpc::SubscriptionStage::Grace,
        SubscriptionStage::ReadOnly => grpc::SubscriptionStage::ReadOnly,
        SubscriptionStage::Terminated => grpc::SubscriptionStage::Terminated,
    }
}

fn method_from_proto(method: grpc::PaymentMethod) -> Result<PaymentMethod, Status> {
    match method {
        grpc::PaymentMethod::Transfer => Ok(PaymentMethod::Transfer),
        grpc::PaymentMethod::Yape => Ok(PaymentMethod::Yape),
        grpc::PaymentMethod::Plin => Ok(PaymentMethod::Plin),
        grpc::PaymentMethod::Cash => Ok(PaymentMethod::Cash),
        grpc::PaymentMethod::Other => Ok(PaymentMethod::Other),
        grpc::PaymentMethod::Unspecified => Err(Status::invalid_argument("Elige el medio de pago")),
    }
}

fn method_to_proto(method: PaymentMethod) -> grpc::PaymentMethod {
    match method {
        PaymentMethod::Transfer => grpc::PaymentMethod::Transfer,
        PaymentMethod::Yape => grpc::PaymentMethod::Yape,
        PaymentMethod::Plin => grpc::PaymentMethod::Plin,
        PaymentMethod::Cash => grpc::PaymentMethod::Cash,
        PaymentMethod::Other => grpc::PaymentMethod::Other,
    }
}

/// Toda red tiene suscripción (V14). Si faltara, el plan y la etapa van sin especificar.
fn clinic_to_proto(
    clinic: Clinic,
    subscription: Option<&SubscriptionOverview>,
) -> grpc::AdminClinic {
    grpc::AdminClinic {
        organization_id: clinic.id.to_string(),
        network_id: clinic.network_id.to_string(),
        name: clinic.name,
        legal_name: clinic.legal_name,
        tax_id: clinic.tax_id,
        subdomain: clinic.subdomain,
        custom_domain: clinic.custom_domain,
        status: clinic_status_to_proto(clinic.status) as i32,
        plan: subscription
            .map(|overview| plan_to_proto(overview.subscription.plan))
            .unwrap_or_default() as i32,
        stage: subscription
            .map(|overview| stage_to_proto(overview.stage))
            .unwrap_or_default() as i32,
        paid: subscription.is_some_and(|overview| {
            overview.subscription.plan != Plan::Free && overview.stage == SubscriptionStage::Current
        }),
        // Solo la lista lo completa.
        proof_pending: false,
        plan_request_pending: false,
    }
}

fn detail_to_proto(
    mut detail: ClinicDetail,
    subscription: SubscriptionOverview,
) -> grpc::AdminClinicDetail {
    let suspension = detail
        .clinic
        .suspension
        .take()
        .map(|suspension| grpc::ClinicSuspensionInfo {
            reason: suspension.reason,
            at: suspension.at.map(|at| at.as_second()),
            previous_status: clinic_status_to_proto(suspension.previous_status) as i32,
        });
    let (owner_name, owner_email) = detail.owner.map(|owner| (owner.name, owner.email)).unzip();
    let totals = |activity: Activity| grpc::ActivityTotals {
        active_practitioners: activity.active_practitioners,
        appointments_this_month: activity.appointments_this_month,
    };
    grpc::AdminClinicDetail {
        missing_fields: detail
            .clinic
            .missing_fields
            .iter()
            .map(|field| field_to_proto(*field) as i32)
            .collect(),
        clinic: Some(clinic_to_proto(detail.clinic, Some(&subscription))),
        owner_name,
        owner_email,
        clinic_activity: Some(totals(detail.activity.clinic)),
        network_activity: Some(totals(detail.activity.network)),
        subscription: Some(subscription_to_proto(subscription)),
        staff: detail
            .staff
            .into_iter()
            .map(|member| grpc::AdminStaffMember {
                account_blocked: member.account_blocked,
                membership_id: member.membership_id.to_string(),
                name: member.name,
                email: member.email,
                role: role_to_proto(member.role) as i32,
                status: status_to_proto(member.status) as i32,
            })
            .collect(),
        suspension,
        // Dependen del operador: los completa `clinic_detail`.
        can_administer: false,
        support_expires_at: None,
    }
}

fn subscription_to_proto(overview: SubscriptionOverview) -> grpc::NetworkSubscriptionInfo {
    grpc::NetworkSubscriptionInfo {
        network_id: overview.subscription.network_id.to_string(),
        plan: plan_to_proto(overview.subscription.plan) as i32,
        contracted_practitioners: overview.subscription.contracted_practitioners,
        stage: stage_to_proto(overview.stage) as i32,
        covered_through: overview.covered_through.map(|date| date.to_string()),
        plan_request: overview
            .plan_request
            .as_ref()
            .map(|request| grpc::PlanRequestInfo {
                plan: plan_to_proto(request.plan) as i32,
                contracted_practitioners: request.contracted_practitioners,
                reject_reason: request.reject_reason.clone(),
            }),
        payments: overview
            .payments
            .into_iter()
            .map(payment_to_proto)
            .collect(),
        usage: None,
    }
}

fn payment_to_proto(payment: Payment) -> grpc::PaymentInfo {
    let (voided_at, void_reason) = payment
        .voided
        .map(|voided| (voided.at.as_second(), voided.reason))
        .unzip();
    grpc::PaymentInfo {
        id: payment.id.to_string(),
        amount_cents: payment.amount_cents,
        method: method_to_proto(payment.method) as i32,
        reference: payment.reference,
        paid_on: payment.paid_on.to_string(),
        period_start: payment.period_start.to_string(),
        period_end: payment.period_end.to_string(),
        voided_at,
        void_reason,
    }
}

fn subscription_to_status(error: SubscriptionError) -> Status {
    use SubscriptionError as E;
    match error {
        E::InvalidAmount
        | E::EmptyReference
        | E::InvalidPeriod
        | E::EmptyReason
        | E::InvalidPractitioners(_)
        | E::InvalidProof
        | E::InvalidLimits
        | E::SamePlan => Status::invalid_argument(error.to_string()),
        E::DuplicateReference => Status::already_exists(error.to_string()),
        E::NetworkNotFound | E::PaymentNotFound | E::ProofNotFound => {
            Status::not_found(error.to_string())
        }
        E::AlreadyVoided
        | E::PlanNotAvailable
        | E::FreePlan
        | E::TooManyProofs
        | E::ProofAlreadyReviewed => Status::failed_precondition(error.to_string()),
        E::Conflict => Status::aborted(error.to_string()),
        E::Unknown(cause) => {
            error!("Error en la suscripción: {cause}");
            Status::internal("No se pudo completar la operación")
        }
    }
}

fn optional_id(raw: Option<String>, field: &str) -> Result<Option<Uuid>, Status> {
    raw.map(|raw| {
        Uuid::parse_str(&raw)
            .map_err(|_invalid| Status::invalid_argument(format!("{field} no es un UUID")))
    })
    .transpose()
}

fn optional_instant(raw: Option<i64>, field: &str) -> Result<Option<jiff::Timestamp>, Status> {
    raw.map(|seconds| {
        jiff::Timestamp::from_second(seconds)
            .map_err(|_invalid| Status::invalid_argument(format!("{field} está fuera de rango")))
    })
    .transpose()
}

fn entry_to_proto(entry: AuditEntry) -> grpc::AuditEventInfo {
    grpc::AuditEventInfo {
        id: entry.id.to_string(),
        at: entry.at.as_second(),
        actor_type: entry.actor_type,
        actor_id: entry.actor_id.map(|id| id.to_string()),
        actor_email: entry.actor_email,
        operation: entry.operation,
        network_id: entry.network_id.map(|id| id.to_string()),
        organization_id: entry.organization_id.map(|id| id.to_string()),
        reason: entry.reason,
        before: entry.before.into_iter().collect(),
        after: entry.after.into_iter().collect(),
    }
}

fn to_status(error: PlatformError) -> Status {
    match error {
        PlatformError::SignInRejected | PlatformError::Unauthenticated => {
            Status::unauthenticated(error.to_string())
        }
        PlatformError::InvalidEmail(_)
        | PlatformError::InvalidDomain
        | PlatformError::EmptyReason
        | PlatformError::InvalidRole
        | PlatformError::InvalidSubdomain
        | PlatformError::EmptyName
        | PlatformError::InvalidDuration
        | PlatformError::InvalidCode => Status::invalid_argument(error.to_string()),
        PlatformError::OperatorAlreadyExists
        | PlatformError::DomainTaken
        | PlatformError::SubdomainTaken
        | PlatformError::OwnerHasClinic => Status::already_exists(error.to_string()),
        PlatformError::OperatorNotFound
        | PlatformError::ClinicNotFound
        | PlatformError::MemberNotFound
        | PlatformError::AccountNotFound => Status::not_found(error.to_string()),
        PlatformError::AlreadySuspended
        | PlatformError::NotSuspended
        | PlatformError::MemberNotBlockable
        | PlatformError::LastOwner
        | PlatformError::AlreadyMember
        | PlatformError::AlreadyOwner
        | PlatformError::CodeNotSent
        | PlatformError::PractitionerLimit => Status::failed_precondition(error.to_string()),
        PlatformError::AdminOnly | PlatformError::SupportNotGranted => {
            Status::permission_denied(error.to_string())
        }
        PlatformError::Conflict => Status::aborted(error.to_string()),
        PlatformError::Unknown(cause) => {
            error!("Error en la plataforma: {cause}");
            Status::internal("No se pudo completar la operación")
        }
    }
}
