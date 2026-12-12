//! Atención inmediata (sobrecupo): recepción registra al paciente que llegó sin cita
//! como adicional del médico de turno, el médico puede rechazarlo y la clínica fija el
//! límite diario (cambio walk-in-attention).

use crate::application::booking_usecase::PatientChoice;
use crate::application::reception_usecase::{CheckInResult, verify_on_arrival};
use crate::application::state::{SchedulingState, allow, is_member};
use crate::domain::appointment::{Appointment, DocumentCheck};
use crate::domain::calendar::{Instant, at, local_date, local_time};
use crate::domain::error::SchedulingError;
use crate::domain::schedule::{Schedule, walk_in_limit};
use app_core::domain::access::{AccessDenied, ProtectedAction, RequestContext};
use tracing::info;
use uuid::Uuid;

/// Casos de uso del sobrecupo.
pub struct WalkInUseCases {
    state: SchedulingState,
}

impl WalkInUseCases {
    pub fn new(state: SchedulingState) -> Self {
        Self { state }
    }

    /// Registra un sobrecupo: el médico tiene que estar de turno ahora en la clínica y
    /// no haber alcanzado su límite diario. Nace «llegó» y no genera recordatorio. Si
    /// recepción vio el documento físico, tiene el mismo efecto que en una llegada.
    pub async fn register(
        &self,
        ctx: &RequestContext,
        organization_id: Uuid,
        practitioner_user_id: Uuid,
        patient: PatientChoice,
        document_check: Option<DocumentCheck>,
    ) -> Result<CheckInResult, SchedulingError> {
        let clinic = self.state.clinic_in_network(ctx, &organization_id).await?;
        allow(ProtectedAction::RegisterWalkIn, ctx, &clinic)?;
        let schedule = self
            .practitioner_schedule(&organization_id, &practitioner_user_id)
            .await?;
        let exceptions = self.state.schedules.exceptions(&schedule.id).await?;
        let now = self.state.clock.now();
        let period = schedule.walk_in_period(&clinic.zone, &exceptions, now)?;
        let patient = match patient {
            PatientChoice::Existing(id) => self
                .state
                .patients
                .find(&organization_id, &id)
                .await?
                .ok_or_else(|| SchedulingError::NotFound("El paciente no existe".to_string()))?,
            PatientChoice::New(data) => {
                self.state.patients.register(&organization_id, data).await?
            }
        };
        let appointment = Appointment::walk_in(
            clinic.network_id,
            organization_id,
            practitioner_user_id,
            patient.id,
            period,
            ctx.user_id,
            document_check,
        );
        let (day_start, day_end) = local_day(now, &clinic.zone)?;
        self.state
            .appointments
            .insert_walk_in(&appointment, day_start, day_end)
            .await?;
        info!(
            "Sobrecupo registrado: id={} clínica={organization_id} médico={practitioner_user_id} por user={}",
            appointment.id, ctx.user_id
        );
        verify_on_arrival(&self.state, ctx, &clinic, appointment).await
    }

    /// El médico rechaza un sobrecupo de su propia agenda. Sale de la cola y deja de
    /// contar para el límite diario.
    pub async fn reject(
        &self,
        ctx: &RequestContext,
        appointment_id: Uuid,
    ) -> Result<Appointment, SchedulingError> {
        let not_found = || SchedulingError::NotFound("La cita no existe".to_string());
        let mut appointment = self
            .state
            .appointments
            .find(&ctx.network_id, &appointment_id)
            .await?
            .ok_or_else(not_found)?;
        if !is_member(ctx, &appointment.organization_id) {
            return Err(not_found());
        }
        let clinic = self
            .state
            .clinic_in_network(ctx, &appointment.organization_id)
            .await?;
        allow(ProtectedAction::RejectWalkIn, ctx, &clinic)?;
        if ctx.user_id != appointment.practitioner_user_id {
            return Err(SchedulingError::Denied(AccessDenied::Forbidden));
        }
        appointment.reject(ctx.user_id, self.state.clock.now())?;
        self.state.appointments.update(&appointment).await?;
        appointment.version += 1;
        info!(
            "Sobrecupo rechazado: id={} por el médico {}",
            appointment.id, ctx.user_id
        );
        Ok(appointment)
    }

    /// El dueño o un administrador fija el límite diario de sobrecupos de un médico en
    /// la clínica. El médico necesita tener horario en esa clínica.
    pub async fn set_limit(
        &self,
        ctx: &RequestContext,
        organization_id: Uuid,
        practitioner_user_id: Uuid,
        limit: u16,
    ) -> Result<Schedule, SchedulingError> {
        let clinic = self.state.clinic_in_network(ctx, &organization_id).await?;
        allow(ProtectedAction::ConfigureClinic, ctx, &clinic)?;
        let limit = walk_in_limit(limit)?;
        if !self
            .state
            .schedules
            .set_walk_in_limit(&organization_id, &practitioner_user_id, limit)
            .await?
        {
            return Err(no_schedule());
        }
        info!(
            "Límite de sobrecupos: médico={practitioner_user_id} clínica={organization_id} límite={limit} por user={}",
            ctx.user_id
        );
        self.state
            .schedules
            .find(&organization_id, &practitioner_user_id)
            .await?
            .ok_or_else(no_schedule)
    }

    /// Horario de un médico activo en la clínica.
    async fn practitioner_schedule(
        &self,
        organization_id: &Uuid,
        practitioner_user_id: &Uuid,
    ) -> Result<Schedule, SchedulingError> {
        let active = self
            .state
            .clinics
            .active_practitioners(organization_id)
            .await?
            .iter()
            .any(|p| p.user_id == *practitioner_user_id);
        self.state
            .schedules
            .find(organization_id, practitioner_user_id)
            .await?
            .filter(|_| active)
            .ok_or_else(no_schedule)
    }
}

fn no_schedule() -> SchedulingError {
    SchedulingError::NotFound("El médico no atiende en esta clínica".to_string())
}

/// Día local de la clínica que contiene `now`: `[00:00, 00:00 del día siguiente)`.
fn local_day(now: Instant, zone: &crate::domain::calendar::Zone) -> Result<(Instant, Instant), SchedulingError> {
    let today = local_date(now, zone);
    let midnight = local_time(0, 0);
    let start = midnight.and_then(|time| at(today, time, zone));
    let end = today
        .tomorrow()
        .ok()
        .zip(midnight)
        .and_then(|(tomorrow, time)| at(tomorrow, time, zone));
    start.zip(end).ok_or_else(|| {
        SchedulingError::Invalid("No se pudo calcular el día local de la clínica".to_string())
    })
}
