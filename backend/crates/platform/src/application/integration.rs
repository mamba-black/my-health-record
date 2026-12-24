//! Puertos hacia el exterior.

use crate::domain::clinic::NewClinic;
use crate::domain::clinic::{Clinic, ClinicActivity, ClinicOwner, ClinicSearch, StaffMember};
use crate::domain::error::PlatformError;
use crate::domain::support::SupportAgenda;
use app_core::domain::access::{ClinicStatus, MembershipRole, MembershipStatus};
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use uuid::Uuid;

/// Cuenta de Google con el correo verificado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleAccount {
    pub subject: String,
    pub email: String,
}

/// Valida el `id_token` de Google. Lo implementa `bin/clickcare` con el verificador
/// del contexto `user`, así este crate no depende de él.
#[async_trait]
pub trait GoogleAccountVerifier: Send + Sync {
    /// Falla con [`PlatformError::SignInRejected`] si el token o el correo no son válidos.
    async fn verify(&self, id_token: &str) -> Result<GoogleAccount, PlatformError>;
}

/// Segundo factor recién creado.
pub struct Enrollment {
    /// `otpauth://…` para la app de autenticación. Contiene el secreto: se muestra una
    /// sola vez y nunca se registra en el log.
    pub uri: String,
    pub encrypted_secret: Vec<u8>,
}

/// Códigos temporales de segundo factor.
pub trait SecondFactor: Send + Sync {
    fn enroll(&self, operator_id: &Uuid, email: &str) -> Result<Enrollment, PlatformError>;

    /// Paso de tiempo al que corresponde `code`, si es válido en `now`.
    fn matching_step(
        &self,
        operator_id: &Uuid,
        encrypted_secret: &[u8],
        code: &str,
        now: jiff::Timestamp,
    ) -> Result<Option<i64>, PlatformError>;
}

/// Sesión de un operador. No se renueva: al vencer, vuelve a ingresar.
#[derive(Clone, PartialEq, Eq)]
pub struct OperatorSession {
    pub token: String,
    /// Vencimiento en segundos Unix.
    pub expires_at: i64,
}

pub trait OperatorSessions: Send + Sync {
    fn issue(
        &self,
        operator_id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<OperatorSession, PlatformError>;

    /// Operador del token. Falla con [`PlatformError::Unauthenticated`].
    fn verify(&self, token: &str) -> Result<Uuid, PlatformError>;
}

/// Clínicas de todas las redes. Lo implementa `bin/clickcare` sobre `administration`,
/// `user` y `scheduling`.
///
/// Cada cambio se guarda junto con su evento, y falla con [`PlatformError::Conflict`]
/// si la clínica ya no está como en `clinic`.
#[async_trait]
pub trait ClinicAdministration: Send + Sync {
    async fn search(&self, search: &ClinicSearch) -> Result<Vec<Clinic>, PlatformError>;

    async fn find(&self, id: &Uuid) -> Result<Option<Clinic>, PlatformError>;

    /// Crea la clínica y la cuenta de su dueño, que entra con su Google. Devuelve la
    /// clínica creada.
    async fn create_for_owner(&self, clinic: &NewClinic) -> Result<Uuid, PlatformError>;

    async fn owner(&self, clinic: &Clinic) -> Result<Option<ClinicOwner>, PlatformError>;

    async fn activity(
        &self,
        clinic: &Clinic,
        now: jiff::Timestamp,
    ) -> Result<ClinicActivity, PlatformError>;

    async fn suspend(
        &self,
        clinic: &Clinic,
        reason: &str,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn reactivate(
        &self,
        clinic: &Clinic,
        restored: ClinicStatus,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn set_domain(
        &self,
        clinic: &Clinic,
        domain: Option<&str>,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn staff(&self, clinic: &Clinic) -> Result<Vec<StaffMember>, PlatformError>;

    /// Cuenta de la red de la clínica con ese correo.
    async fn account_by_email(
        &self,
        clinic: &Clinic,
        email: &str,
    ) -> Result<Option<Uuid>, PlatformError>;

    async fn set_membership_status(
        &self,
        clinic: &Clinic,
        member: &StaffMember,
        status: MembershipStatus,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn set_account_active(
        &self,
        member: &StaffMember,
        active: bool,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn invite_member(
        &self,
        clinic: &Clinic,
        user_id: &Uuid,
        role: MembershipRole,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn transfer_ownership(
        &self,
        clinic: &Clinic,
        new_owner: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn rename(
        &self,
        clinic: &Clinic,
        name: &str,
        subdomain: &str,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;
}

/// Lo que soporte temporal necesita de la agenda y del correo.
#[async_trait]
pub trait SupportClinic: Send + Sync {
    /// Horarios y citas de las próximas dos semanas, sin pacientes.
    async fn agenda(
        &self,
        organization_id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<SupportAgenda, PlatformError>;

    /// Falla si no hay correo configurado. El código nunca va al log.
    async fn send_code(&self, to: &str, clinic_name: &str, code: &str)
    -> Result<(), PlatformError>;
}
