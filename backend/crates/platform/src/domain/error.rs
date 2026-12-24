use app_core::domain::error::ClickCareError;
use thiserror::Error;

/// Errores de la operación de la plataforma.
#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("El correo «{0}» no es válido")]
    InvalidEmail(String),
    #[error("Ya existe un operador activo con ese correo")]
    OperatorAlreadyExists,
    #[error("No existe un operador con ese correo")]
    OperatorNotFound,
    /// Único mensaje para todo ingreso fallido: no revela si el correo es de un
    /// operador, si el código falló ni si está bloqueado.
    #[error(
        "No se pudo ingresar. Revisa tu cuenta y el código; tras cinco intentos fallidos \
         debes esperar 15 minutos"
    )]
    SignInRejected,
    #[error("Inicia sesión para continuar")]
    Unauthenticated,
    #[error("La clínica no existe")]
    ClinicNotFound,
    #[error("Indica el motivo del cambio")]
    EmptyReason,
    #[error("El dominio no es válido: escríbelo sin https:// ni rutas, como miclinica.com")]
    InvalidDomain,
    #[error("Otra clínica ya usa ese dominio")]
    DomainTaken,
    #[error("La clínica ya está suspendida")]
    AlreadySuspended,
    #[error("La clínica no está suspendida")]
    NotSuspended,
    #[error("Alguien cambió la clínica mientras tanto. Vuelve a cargarla")]
    Conflict,
    #[error(transparent)]
    Unknown(#[from] ClickCareError),
}
