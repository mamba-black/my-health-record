//! Soporte temporal: lo concede el dueño y solo deja ver la agenda, sin pacientes.

use crate::application::integration::{ClinicAdministration, SupportClinic};
use crate::domain::audit::operation;
use crate::domain::error::PlatformError;
use crate::domain::operator::Operator;
use crate::domain::repository::{AuditLog, SupportRepository};
use crate::domain::support::{
    CODE_GRANT_HOURS, CODE_MINUTES, GRANT_HOURS, MAX_FAILED_CODES, SupportAgenda, SupportGrant,
};
use app_core::domain::audit::{AuditActor, AuditEvent};
use jiff::ToSpan;
use ring::digest::{SHA256, digest};
use ring::rand::{SecureRandom, SystemRandom};
use std::sync::Arc;
use uuid::Uuid;

pub struct SupportUseCases {
    pub(crate) access: Arc<dyn SupportRepository>,
    pub(crate) clinics: Arc<dyn ClinicAdministration>,
    pub(crate) support: Arc<dyn SupportClinic>,
    pub(crate) audit_log: Arc<dyn AuditLog>,
}

impl SupportUseCases {
    /// Evento de la clínica, con su red para que salga en su historial.
    async fn event(
        &self,
        actor: AuditActor,
        operation: &'static str,
        organization_id: Uuid,
    ) -> Result<AuditEvent, PlatformError> {
        let clinic = self
            .clinics
            .find(&organization_id)
            .await?
            .ok_or(PlatformError::ClinicNotFound)?;
        let mut event = AuditEvent::new(actor, operation);
        event.organization_id = Some(organization_id);
        event.network_id = Some(clinic.network_id);
        Ok(event)
    }

    /// El dueño abre el acceso a cualquier operador. Quien llama verifica que sea dueño.
    pub async fn grant(
        &self,
        owner: Uuid,
        organization_id: Uuid,
        hours: u32,
        reason: &str,
        now: jiff::Timestamp,
    ) -> Result<SupportGrant, PlatformError> {
        if !GRANT_HOURS.contains(&hours) {
            return Err(PlatformError::InvalidDuration);
        }
        let reason = required(reason)?;
        let expires_at = after_hours(now, hours)?;
        let mut event = self
            .event(
                AuditActor::Owner(owner),
                operation::SUPPORT_GRANTED,
                organization_id,
            )
            .await?
            .with_after("expires_at", expires_at.to_string());
        event.reason = Some(reason.clone());
        self.access
            .grant(&organization_id, &reason, expires_at, &event)
            .await?;
        Ok(SupportGrant { expires_at })
    }

    pub async fn revoke(&self, owner: Uuid, organization_id: Uuid) -> Result<(), PlatformError> {
        let event = self
            .event(
                AuditActor::Owner(owner),
                operation::SUPPORT_REVOKED,
                organization_id,
            )
            .await?;
        self.access.revoke(&organization_id, &event).await
    }

    /// Acceso abierto de la clínica, si lo hay.
    pub async fn status(
        &self,
        organization_id: Uuid,
        now: jiff::Timestamp,
    ) -> Result<Option<SupportGrant>, PlatformError> {
        self.access.active(&organization_id, None, now).await
    }

    /// Acceso abierto que le sirve a ese operador.
    pub async fn status_for(
        &self,
        operator: &Operator,
        organization_id: Uuid,
        now: jiff::Timestamp,
    ) -> Result<Option<SupportGrant>, PlatformError> {
        self.access
            .active(&organization_id, Some(&operator.id), now)
            .await
    }

    /// Envía al dueño un código para que lo dicte por teléfono.
    pub async fn request_code(
        &self,
        operator: &Operator,
        organization_id: Uuid,
        reason: &str,
        now: jiff::Timestamp,
    ) -> Result<(), PlatformError> {
        let reason = required(reason)?;
        let clinic = self
            .clinics
            .find(&organization_id)
            .await?
            .ok_or(PlatformError::ClinicNotFound)?;
        let owner = self
            .clinics
            .owner(&clinic)
            .await?
            .ok_or(PlatformError::AccountNotFound)?;
        let code = new_code()?;
        let expires_at = now
            .checked_add(CODE_MINUTES.minutes())
            .map_err(|_| PlatformError::InvalidDuration)?;
        let mut event = self
            .event(
                AuditActor::Operator(operator.id),
                operation::SUPPORT_CODE_SENT,
                organization_id,
            )
            .await?;
        event.reason = Some(reason.clone());
        self.access
            .request_code(
                &organization_id,
                &operator.id,
                &reason,
                &hash(&organization_id, &code),
                expires_at,
                &event,
            )
            .await?;
        self.support
            .send_code(&owner.email, &clinic.name, &code)
            .await
    }

    /// El operador escribe el código que le dictó el dueño.
    pub async fn confirm_code(
        &self,
        operator: &Operator,
        organization_id: Uuid,
        code: &str,
        now: jiff::Timestamp,
    ) -> Result<(), PlatformError> {
        let pending = self
            .access
            .pending_code(&organization_id, &operator.id, now)
            .await?
            .filter(|pending| pending.failed < MAX_FAILED_CODES)
            .ok_or(PlatformError::InvalidCode)?;
        if pending.code_hash != hash(&organization_id, code.trim()) {
            self.access.count_failed_code(&pending.id).await?;
            return Err(PlatformError::InvalidCode);
        }
        let expires_at = after_hours(now, CODE_GRANT_HOURS)?;
        let event = self
            .event(
                AuditActor::Operator(operator.id),
                operation::SUPPORT_GRANTED,
                organization_id,
            )
            .await?
            .with_after("expires_at", expires_at.to_string());
        self.access.confirm(&pending.id, expires_at, &event).await
    }

    /// Horarios y citas próximas, sin pacientes. Exige un acceso abierto.
    pub async fn agenda(
        &self,
        operator: &Operator,
        organization_id: Uuid,
        now: jiff::Timestamp,
    ) -> Result<SupportAgenda, PlatformError> {
        self.access
            .active(&organization_id, Some(&operator.id), now)
            .await?
            .ok_or(PlatformError::SupportNotGranted)?;
        let agenda = self.support.agenda(&organization_id, now).await?;
        let event = self
            .event(
                AuditActor::Operator(operator.id),
                operation::SUPPORT_VIEWED,
                organization_id,
            )
            .await?;
        self.audit_log.record(&event).await?;
        Ok(agenda)
    }
}

fn required(reason: &str) -> Result<String, PlatformError> {
    match reason.trim() {
        "" => Err(PlatformError::EmptyReason),
        reason => Ok(reason.to_string()),
    }
}

fn after_hours(now: jiff::Timestamp, hours: u32) -> Result<jiff::Timestamp, PlatformError> {
    now.checked_add(i64::from(hours).hours())
        .map_err(|_| PlatformError::InvalidDuration)
}

/// Seis dígitos al azar.
fn new_code() -> Result<String, PlatformError> {
    let mut bytes = [0u8; 4];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| PlatformError::CodeNotSent)?;
    Ok(format!("{:06}", u32::from_le_bytes(bytes) % 1_000_000))
}

fn hash(organization_id: &Uuid, code: &str) -> String {
    digest(&SHA256, format!("{organization_id}:{code}").as_bytes())
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
