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
    #[error("Se llegó al límite de médicos del plan de la clínica")]
    PractitionerLimit,
    #[error("Otra clínica ya usa ese enlace")]
    SubdomainTaken,
    #[error(
        "El enlace solo admite letras minúsculas, números y guiones, y no puede ser una palabra reservada"
    )]
    InvalidSubdomain,
    #[error("Escribe el nombre de la clínica")]
    EmptyName,
    #[error("La clínica ya está suspendida")]
    AlreadySuspended,
    #[error("La clínica no está suspendida")]
    NotSuspended,
    #[error("Alguien cambió la clínica mientras tanto. Vuelve a cargarla")]
    Conflict,
    #[error("Esa persona no es parte del personal de la clínica")]
    MemberNotFound,
    #[error(
        "No hay una cuenta con ese correo en la red de la clínica. Debe registrarse primero con el enlace de la clínica"
    )]
    AccountNotFound,
    #[error(
        "Solo se puede bloquear a quien está activo o pendiente, y desbloquear a quien está bloqueado"
    )]
    MemberNotBlockable,
    #[error("No se puede bloquear al único dueño activo: primero cambia el dueño")]
    LastOwner,
    #[error("Esa persona ya tiene ese rol en la clínica")]
    AlreadyMember,
    #[error("Esa persona ya es el dueño de la clínica")]
    AlreadyOwner,
    #[error("Solo se puede invitar como médico, administrador o recepcionista")]
    InvalidRole,
    #[error("Solo el administrador de la plataforma puede hacer esto")]
    AdminOnly,
    #[error("El acceso puede durar 1 o 24 horas")]
    InvalidDuration,
    #[error("El código no es válido o ya venció. Pide uno nuevo")]
    InvalidCode,
    #[error("La clínica no ha dado acceso de soporte o ya venció")]
    SupportNotGranted,
    #[error("No se pudo enviar el código: revisa la configuración del correo")]
    CodeNotSent,
    #[error("Ese correo ya es dueño de una clínica")]
    OwnerHasClinic,
    #[error(transparent)]
    Unknown(#[from] ClickCareError),
}
