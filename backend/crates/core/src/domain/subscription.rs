//! Vocabulario de la suscripción que comparten los contextos.
//!
//! El cálculo de la etapa y el catálogo de planes viven en `crates/subscription`.

/// Etapa de pago de una red clínica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubscriptionStage {
    /// Al día.
    Current,
    /// En gracia: conserva todo lo que incluye su plan.
    Grace,
    /// Solo lectura.
    ReadOnly,
    /// De baja: solo entra el dueño. No se borra ningún dato.
    Terminated,
}

/// Capacidad que incluye un plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    Scheduling,
    ClinicalRecords,
}
