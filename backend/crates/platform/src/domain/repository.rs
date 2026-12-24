use crate::domain::audit::{AuditEntry, AuditFilter};
use crate::domain::error::PlatformError;
use crate::domain::operator::Operator;
use crate::domain::operator::OperatorRole;
use crate::domain::support::{PendingCode, SupportGrant};
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use uuid::Uuid;

/// Operadores. Cada cambio se guarda en la misma transacción que su evento.
#[async_trait]
pub trait OperatorRepository: Send + Sync {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Operator>, PlatformError>;

    async fn find_by_email(&self, email: &str) -> Result<Option<Operator>, PlatformError>;

    async fn insert(&self, operator: &Operator, event: &AuditEvent) -> Result<(), PlatformError>;

    /// Reemplaza el segundo factor, borra los intentos fallidos y deja activo al operador.
    async fn enroll(
        &self,
        id: &Uuid,
        encrypted_secret: &[u8],
        role: OperatorRole,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn disable(&self, id: &Uuid, event: &AuditEvent) -> Result<(), PlatformError>;

    /// Cuenta un intento **antes** de verificar el código y dice si se permite. Así,
    /// varios intentos simultáneos no superan el límite.
    async fn begin_attempt(&self, id: &Uuid, now: jiff::Timestamp) -> Result<bool, PlatformError>;

    /// Consume el paso del código, fija la cuenta de Google y borra los intentos.
    /// Devuelve `false` si el paso ya se usó o el operador dejó de estar activo.
    async fn complete_sign_in(
        &self,
        id: &Uuid,
        step: i64,
        google_sub: &str,
        event: &AuditEvent,
    ) -> Result<bool, PlatformError>;
}

#[async_trait]
pub trait AuditLog: Send + Sync {
    /// Registra una consulta. Debe llamarse antes de responder.
    async fn record(&self, event: &AuditEvent) -> Result<(), PlatformError>;

    /// Del más reciente al más antiguo.
    async fn list(&self, filter: &AuditFilter) -> Result<Vec<AuditEntry>, PlatformError>;
}

/// Accesos temporales de soporte. Cada cambio se guarda con su evento.
#[async_trait]
pub trait SupportRepository: Send + Sync {
    /// Abre un acceso para cualquier operador y cierra los anteriores.
    async fn grant(
        &self,
        organization_id: &Uuid,
        reason: &str,
        expires_at: jiff::Timestamp,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn revoke(&self, organization_id: &Uuid, event: &AuditEvent)
    -> Result<(), PlatformError>;

    /// Acceso abierto que sirve a ese operador; sin operador, cualquiera.
    async fn active(
        &self,
        organization_id: &Uuid,
        operator_id: Option<&Uuid>,
        now: jiff::Timestamp,
    ) -> Result<Option<SupportGrant>, PlatformError>;

    async fn request_code(
        &self,
        organization_id: &Uuid,
        operator_id: &Uuid,
        reason: &str,
        code_hash: &str,
        code_expires_at: jiff::Timestamp,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;

    async fn pending_code(
        &self,
        organization_id: &Uuid,
        operator_id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<Option<PendingCode>, PlatformError>;

    async fn count_failed_code(&self, id: &Uuid) -> Result<(), PlatformError>;

    async fn confirm(
        &self,
        id: &Uuid,
        expires_at: jiff::Timestamp,
        event: &AuditEvent,
    ) -> Result<(), PlatformError>;
}
