use app_core::domain::access::AccessDenied;
use app_core::domain::error::ClickCareError;
use thiserror::Error;

/// Errores de la agenda.
#[derive(Debug, Error)]
pub enum SchedulingError {
    #[error("Acceso denegado: {0:?}")]
    Denied(AccessDenied),
    /// Lo ajeno o lo inexistente: no se revela cuál de los dos es.
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Invalid(String),
    /// Datos de un paciente nuevo que faltan (los escribe recepción).
    #[error("Faltan datos del paciente: {0}")]
    MissingPatientData(String),
    #[error("El horario se cruza con tu agenda en otra clínica el {weekday} entre {start} y {end}")]
    CrossClinicOverlap {
        weekday: String,
        start: String,
        end: String,
    },
    #[error("Hay {0} citas activas en ese rango: reprográmalas o cancélalas primero")]
    ExceptionHasAppointments(usize),
    #[error("El cupo ya no está disponible")]
    SlotUnavailable,
    #[error("Ese horario no es un cupo de la agenda")]
    SlotNotOffered,
    #[error("La cita ya empezó")]
    AlreadyStarted,
    #[error("Podrás confirmar tu asistencia desde un día antes de la cita")]
    TooEarlyToConfirm,
    #[error("La cita todavía no empieza")]
    NotStarted,
    #[error("La llegada solo se registra el día de la cita")]
    NotToday,
    #[error("Solo se reprograma con el mismo médico: cancela y reserva de nuevo")]
    DifferentPractitioner,
    #[error("Un sobrecupo no se reprograma ni se marca como «no asistió»")]
    WalkInNotAllowed,
    #[error("Solo se rechazan sobrecupos")]
    NotAWalkIn,
    #[error("El médico no está de turno en esta clínica en este momento")]
    PractitionerOffDuty,
    #[error("Se alcanzó el límite de {0} sobrecupos del médico para hoy")]
    WalkInLimitReached(u16),
    /// Sin mención a planes: también lo lee el paciente.
    #[error("La clínica no puede recibir más citas este mes")]
    MonthlyLimitReached,
    #[error("La cita no está en un estado que permita esta acción")]
    InvalidState,
    #[error("La cita cambió mientras la editabas: vuelve a intentarlo")]
    Conflict,
    #[error(transparent)]
    Unknown(#[from] ClickCareError),
}

impl From<AccessDenied> for SchedulingError {
    fn from(denied: AccessDenied) -> Self {
        SchedulingError::Denied(denied)
    }
}
