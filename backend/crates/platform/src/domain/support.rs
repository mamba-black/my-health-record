//! Acceso temporal de soporte a la agenda de una clínica.

use crate::domain::error::PlatformError;
use uuid::Uuid;

/// Códigos que el dueño dicta por teléfono.
pub trait SupportCodes: Send + Sync {
    /// Seis dígitos al azar.
    fn new_code(&self) -> Result<String, PlatformError>;

    /// Huella que se guarda en lugar del código.
    fn hash(&self, organization_id: &Uuid, code: &str) -> String;
}

/// Horas que el dueño puede conceder.
pub const GRANT_HOURS: [u32; 2] = [1, 24];
/// Duración del acceso abierto con un código.
pub const CODE_GRANT_HOURS: u32 = 1;
/// Vida de un código dictado por teléfono.
pub const CODE_MINUTES: i64 = 15;
/// Códigos errados que anulan la solicitud.
pub const MAX_FAILED_CODES: i32 = 5;

/// Acceso vigente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportGrant {
    pub expires_at: jiff::Timestamp,
}

/// Solicitud de código pendiente de confirmar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingCode {
    pub id: Uuid,
    pub code_hash: String,
    pub failed: i32,
}

/// Lo que soporte ve de la agenda. No lleva ningún dato de pacientes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SupportAgenda {
    pub practitioners: Vec<SupportPractitioner>,
    pub appointments: Vec<SupportAppointment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportPractitioner {
    pub name: String,
    pub slot_minutes: u32,
    /// «lunes 09:00–13:00».
    pub blocks: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupportAppointment {
    pub practitioner_name: String,
    pub start: jiff::Timestamp,
    pub end: jiff::Timestamp,
    pub status: String,
}
