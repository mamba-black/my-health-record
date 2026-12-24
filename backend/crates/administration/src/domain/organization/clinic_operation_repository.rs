use crate::domain::organization::Organization;
use app_core::domain::access::{ClinicStatus, MembershipRole, MembershipStatus};
use app_core::domain::audit::AuditEvent;
use app_core::domain::error::ClickCareError;
use async_trait::async_trait;
use thiserror::Error;
use uuid::Uuid;

/// Clínica vista por quien opera la plataforma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatedClinic {
    pub organization: Organization,
    pub suspension: Option<ClinicSuspension>,
}

/// Suspensión vigente. Las clínicas suspendidas antes de V14 no tienen motivo ni fecha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClinicSuspension {
    pub reason: Option<String>,
    pub at: Option<jiff::Timestamp>,
    /// Estado al que vuelve si se reactiva.
    pub previous_status: ClinicStatus,
}

/// Médicos activos distintos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivePractitioners {
    pub in_clinic: u32,
    pub in_network: u32,
}

#[derive(Debug, Error)]
pub enum ClinicOperationError {
    #[error("La clínica cambió mientras tanto")]
    Conflict,
    #[error("Otra clínica ya usa ese dominio")]
    DomainTaken,
    #[error("Otra clínica ya usa ese enlace")]
    SubdomainTaken,
    #[error("Se llegó al límite de médicos del plan")]
    PractitionerLimit,
    #[error(transparent)]
    Unknown(#[from] ClickCareError),
}

/// Operaciones de la plataforma sobre las clínicas de **todas** las redes. No lo usa
/// ninguna API de clínica.
///
/// Cada cambio se guarda con su evento de auditoría en la misma transacción y falla con
/// [`ClinicOperationError::Conflict`] si la clínica ya no está como se leyó.
#[async_trait]
pub trait ClinicOperationRepository: Send + Sync {
    /// Clínicas cuyo nombre, enlace o dominio contiene `text`, o cuyo RUC es `text`, de
    /// la más reciente a la más antigua. `before_id` continúa la página anterior.
    async fn search(
        &self,
        text: &str,
        before_id: Option<&Uuid>,
        limit: u32,
    ) -> Result<Vec<OperatedClinic>, ClinicOperationError>;

    async fn find(&self, id: &Uuid) -> Result<Option<OperatedClinic>, ClinicOperationError>;

    async fn active_practitioners(
        &self,
        organization_id: &Uuid,
        network_id: &Uuid,
    ) -> Result<ActivePractitioners, ClinicOperationError>;

    /// Suspende la clínica, que estaba en `current`.
    async fn suspend(
        &self,
        id: &Uuid,
        current: ClinicStatus,
        reason: &str,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError>;

    /// Devuelve la clínica a `restored`.
    async fn reactivate(
        &self,
        id: &Uuid,
        restored: ClinicStatus,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError>;

    async fn set_custom_domain(
        &self,
        id: &Uuid,
        current: Option<&str>,
        domain: Option<&str>,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError>;

    /// Cambia el estado de una membresía de la clínica, que estaba en `current`.
    async fn set_membership_status(
        &self,
        id: &Uuid,
        membership_id: &Uuid,
        current: MembershipStatus,
        status: MembershipStatus,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError>;

    /// Invita a una cuenta de la red a la clínica.
    async fn invite_member(
        &self,
        id: &Uuid,
        user_id: &Uuid,
        role: MembershipRole,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError>;

    /// Pasa la clínica de `current_owner` a `new_owner`. El anterior pierde su membresía
    /// de dueño; la red cambia de dueño si no le queda otra clínica a su nombre.
    async fn transfer_ownership(
        &self,
        id: &Uuid,
        current_owner: &Uuid,
        new_owner: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError>;

    /// Corrige el nombre y el enlace de la clínica, que tenía `current_subdomain`.
    async fn rename(
        &self,
        id: &Uuid,
        current_subdomain: &str,
        name: &str,
        subdomain: &str,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError>;
}
