//! APIs de los operadores de la plataforma.
//!
//! No comparten nada con la sesión de las clínicas: otra clave, otro tipo de token y
//! otra tabla de identidades. Cada llamada comprueba que el operador siga activo.

use crate::infrastructure::grpc;
use crate::infrastructure::grpc::access::{bearer_token, field_to_proto};
use crate::infrastructure::grpc::platform_admin_api_server::PlatformAdminApi;
use crate::infrastructure::grpc::platform_auth_api_server::PlatformAuthApi;
use crate::infrastructure::grpc::subdomain_resolver::SubdomainResolver;
use crate::infrastructure::grpc::user_api_impl::clinic_status_to_proto;
use app_core::domain::access::{MembershipRole, MembershipStatus};
use app_core::domain::subscription::SubscriptionStage;
use async_trait::async_trait;
use platform::application::audit_usecase::AuditUseCases;
use platform::application::clinic_usecase::ClinicUseCases;
use platform::application::integration::{GoogleAccount, GoogleAccountVerifier};
use platform::application::sign_in_usecase::SignInUseCases;
use platform::domain::audit::{AuditEntry, AuditFilter};
use platform::domain::clinic::{Activity, Clinic, ClinicDetail, ClinicSearch};
use platform::domain::error::PlatformError;
use platform::domain::operator::Operator;
use std::sync::Arc;
use subscription::application::subscription_usecase::{
    PlanChange, SubscriptionOverview, SubscriptionUseCases,
};
use subscription::domain::error::SubscriptionError;
use subscription::domain::payment::{NewPayment, Payment, PaymentMethod};
use subscription::domain::plan::Plan;
use tonic::{Request, Response, Status};
use tracing::error;
use user::application::dto::sign_in::SignInError;
use user::application::integration::service::token_service::TokenService;
use uuid::Uuid;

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
}

impl PlatformAdminApiImpl {
    async fn operator<T>(&self, request: &Request<T>) -> Result<Operator, Status> {
        self.sign_in
            .authenticate(bearer_token(request.metadata())?)
            .await
            .map_err(to_status)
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
        Ok(Response::new(detail_to_proto(detail, subscription)))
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
        let clinics = clinics
            .into_iter()
            .map(|clinic| {
                let subscription = subscriptions.get(&clinic.network_id);
                clinic_to_proto(clinic, subscription)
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

    async fn suspend_clinic(
        &self,
        request: Request<grpc::ClinicChangeRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.operator(&request).await?;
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
        let operator = self.operator(&request).await?;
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
        let operator = self.operator(&request).await?;
        let request = request.into_inner();
        let id = required_id(&request.organization_id, "organization_id")?;
        self.clinics
            .set_domain(&operator, &id, &request.domain, &request.reason)
            .await
            .map_err(to_status)?;
        self.clinic_detail(&operator, &id).await
    }

    async fn rename_clinic(
        &self,
        request: Request<grpc::RenameClinicRequest>,
    ) -> Result<Response<grpc::AdminClinicDetail>, Status> {
        let operator = self.operator(&request).await?;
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
        let operator = self.operator(&request).await?;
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
        let operator = self.operator(&request).await?;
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

    async fn register_payment(
        &self,
        request: Request<grpc::RegisterPaymentRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let operator = self.operator(&request).await?;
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

    async fn void_payment(
        &self,
        request: Request<grpc::VoidPaymentRequest>,
    ) -> Result<Response<grpc::NetworkSubscriptionInfo>, Status> {
        let operator = self.operator(&request).await?;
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
                membership_id: member.membership_id.to_string(),
                name: member.name,
                email: member.email,
                role: role_to_proto(member.role) as i32,
                status: status_to_proto(member.status) as i32,
            })
            .collect(),
        suspension,
    }
}

fn subscription_to_proto(overview: SubscriptionOverview) -> grpc::NetworkSubscriptionInfo {
    grpc::NetworkSubscriptionInfo {
        network_id: overview.subscription.network_id.to_string(),
        plan: plan_to_proto(overview.subscription.plan) as i32,
        contracted_practitioners: overview.subscription.contracted_practitioners,
        stage: stage_to_proto(overview.stage) as i32,
        covered_through: overview.covered_through.map(|date| date.to_string()),
        payments: overview
            .payments
            .into_iter()
            .map(payment_to_proto)
            .collect(),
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
        | E::InvalidPractitioners(_) => Status::invalid_argument(error.to_string()),
        E::DuplicateReference => Status::already_exists(error.to_string()),
        E::NetworkNotFound | E::PaymentNotFound => Status::not_found(error.to_string()),
        E::AlreadyVoided | E::PlanNotAvailable => Status::failed_precondition(error.to_string()),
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
        | PlatformError::EmptyName => Status::invalid_argument(error.to_string()),
        PlatformError::OperatorAlreadyExists
        | PlatformError::DomainTaken
        | PlatformError::SubdomainTaken => {
            Status::already_exists(error.to_string())
        }
        PlatformError::OperatorNotFound
        | PlatformError::ClinicNotFound
        | PlatformError::MemberNotFound
        | PlatformError::AccountNotFound => Status::not_found(error.to_string()),
        PlatformError::AlreadySuspended
        | PlatformError::NotSuspended
        | PlatformError::MemberNotBlockable
        | PlatformError::LastOwner
        | PlatformError::AlreadyMember
        | PlatformError::AlreadyOwner => Status::failed_precondition(error.to_string()),
        PlatformError::Conflict => Status::aborted(error.to_string()),
        PlatformError::Unknown(cause) => {
            error!("Error en la plataforma: {cause}");
            Status::internal("No se pudo completar la operación")
        }
    }
}
