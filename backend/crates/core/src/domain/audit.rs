//! Evento de auditoría de la plataforma. Lo comparten los contextos porque cada uno
//! guarda el evento en la misma transacción que su cambio (`platform.record_audit`).
//!
//! No es el `AuditEvent` clínico de `crates/legal_archive`.

use std::collections::BTreeMap;
use uuid::Uuid;

/// Quién hizo la operación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditActor {
    /// Operador de la plataforma.
    Operator(Uuid),
    /// Dueño de una clínica (exporta sus datos).
    Owner(Uuid),
    /// Comando ejecutado en el servidor.
    CommandLine,
}

impl AuditActor {
    pub fn code(self) -> &'static str {
        match self {
            AuditActor::Operator(_) => "OPERATOR",
            AuditActor::Owner(_) => "OWNER",
            AuditActor::CommandLine => "CLI",
        }
    }

    pub fn id(self) -> Option<Uuid> {
        match self {
            AuditActor::Operator(id) | AuditActor::Owner(id) => Some(id),
            AuditActor::CommandLine => None,
        }
    }
}

/// Valores de un cambio. Quien audita elige cada campo: nunca se vuelca una entidad
/// entera, para no registrar credenciales ni datos de pacientes.
pub type AuditValues = BTreeMap<String, String>;

/// Evento por registrar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub id: Uuid,
    pub actor: AuditActor,
    pub operation: &'static str,
    pub network_id: Option<Uuid>,
    pub organization_id: Option<Uuid>,
    pub reason: Option<String>,
    pub before: AuditValues,
    pub after: AuditValues,
}

impl AuditEvent {
    pub fn new(actor: AuditActor, operation: &'static str) -> Self {
        Self {
            id: Uuid::now_v7(),
            actor,
            operation,
            network_id: None,
            organization_id: None,
            reason: None,
            before: AuditValues::new(),
            after: AuditValues::new(),
        }
    }

    pub fn with_before(mut self, field: &str, value: impl Into<String>) -> Self {
        self.before.insert(field.to_string(), value.into());
        self
    }

    pub fn with_after(mut self, field: &str, value: impl Into<String>) -> Self {
        self.after.insert(field.to_string(), value.into());
        self
    }
}
