use app_core::domain::error::ClickCareError;
use thiserror::Error;

/// Errores de la suscripción.
#[derive(Debug, Error)]
pub enum SubscriptionError {
    #[error("El monto debe ser mayor que cero")]
    InvalidAmount,
    #[error("El pago necesita una referencia")]
    EmptyReference,
    #[error("El periodo termina antes de empezar")]
    InvalidPeriod,
    #[error("Ya hay un pago vigente con ese medio y esa referencia")]
    DuplicateReference,
    #[error("Indica el motivo del cambio")]
    EmptyReason,
    #[error("El pago ya está anulado")]
    AlreadyVoided,
    #[error("El pago no existe")]
    PaymentNotFound,
    #[error("La red clínica no existe")]
    NetworkNotFound,
    #[error("El plan Clínica aún no está disponible")]
    PlanNotAvailable,
    #[error("Los médicos contratados deben ser entre 1 y {0}")]
    InvalidPractitioners(u32),
    #[error("Alguien cambió la suscripción mientras tanto. Vuelve a cargarla")]
    Conflict,
    #[error("El plan Gratis no lleva pagos. Cambia primero el plan")]
    FreePlan,
    #[error("Sube un PDF, PNG o JPG de hasta 3 MB")]
    InvalidProof,
    #[error("Ya tienes comprobantes esperando revisión")]
    TooManyProofs,
    #[error("El comprobante no existe")]
    ProofNotFound,
    #[error("Ese comprobante ya fue revisado")]
    ProofAlreadyReviewed,
    #[error("Revisa los límites: deben ser números mayores que cero")]
    InvalidLimits,
    #[error("Ya tienes ese plan con esa cantidad de médicos")]
    SamePlan,
    #[error(transparent)]
    Unknown(#[from] ClickCareError),
}
