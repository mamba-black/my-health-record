use app_core::domain::audit::AuditValues;
use uuid::Uuid;

/// Operaciones que registra este contexto.
pub mod operation {
    pub const OPERATOR_ADDED: &str = "OPERATOR_ADDED";
    pub const OPERATOR_DISABLED: &str = "OPERATOR_DISABLED";
    pub const OPERATOR_TOTP_RESET: &str = "OPERATOR_TOTP_RESET";
    pub const OPERATOR_SIGNED_IN: &str = "OPERATOR_SIGNED_IN";
    pub const AUDIT_LISTED: &str = "AUDIT_LISTED";
    pub const CLINICS_LISTED: &str = "CLINICS_LISTED";
    pub const CLINIC_VIEWED: &str = "CLINIC_VIEWED";
    pub const CLINIC_SUSPENDED: &str = "CLINIC_SUSPENDED";
    pub const CLINIC_REACTIVATED: &str = "CLINIC_REACTIVATED";
    pub const CLINIC_DOMAIN_CHANGED: &str = "CLINIC_DOMAIN_CHANGED";
    pub const MEMBER_BLOCKED: &str = "MEMBER_BLOCKED";
    pub const MEMBER_UNBLOCKED: &str = "MEMBER_UNBLOCKED";
    pub const MEMBER_INVITED: &str = "MEMBER_INVITED";
    pub const ACCOUNT_BLOCKED: &str = "ACCOUNT_BLOCKED";
    pub const ACCOUNT_UNBLOCKED: &str = "ACCOUNT_UNBLOCKED";
    pub const CLINIC_RENAMED: &str = "CLINIC_RENAMED";
    pub const SUPPORT_GRANTED: &str = "SUPPORT_GRANTED";
    pub const SUPPORT_REVOKED: &str = "SUPPORT_REVOKED";
    pub const SUPPORT_CODE_SENT: &str = "SUPPORT_CODE_SENT";
    pub const SUPPORT_VIEWED: &str = "SUPPORT_VIEWED";
    pub const CLINIC_CREATED: &str = "CLINIC_CREATED";
    pub const OWNER_CHANGED: &str = "OWNER_CHANGED";
}

/// Máximo de eventos por página.
pub const MAX_PAGE: u32 = 100;

/// Evento ya registrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub id: Uuid,
    pub at: jiff::Timestamp,
    /// `OPERATOR`, `OWNER` o `CLI`.
    pub actor_type: String,
    pub actor_id: Option<Uuid>,
    /// Correo, si el actor es un operador.
    pub actor_email: Option<String>,
    pub operation: String,
    pub network_id: Option<Uuid>,
    pub organization_id: Option<Uuid>,
    pub reason: Option<String>,
    pub before: AuditValues,
    pub after: AuditValues,
}

/// Filtros de la consulta. Un filtro vacío no restringe.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuditFilter {
    pub organization_id: Option<Uuid>,
    pub network_id: Option<Uuid>,
    pub operator_id: Option<Uuid>,
    /// Desde este instante, inclusive.
    pub from: Option<jiff::Timestamp>,
    /// Hasta este instante, exclusive.
    pub until: Option<jiff::Timestamp>,
    /// Solo eventos anteriores a este (el último de la página previa).
    pub before_id: Option<Uuid>,
    /// Entre 1 y [`MAX_PAGE`]; cero pide el máximo.
    pub limit: u32,
}

impl AuditFilter {
    pub fn page_size(&self) -> u32 {
        match self.limit {
            0 => MAX_PAGE,
            limit => limit.min(MAX_PAGE),
        }
    }
}
