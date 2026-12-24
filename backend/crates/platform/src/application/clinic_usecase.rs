//! Administración de las clínicas como clientes. Cada consulta y cambio se audita.

use crate::application::integration::ClinicAdministration;
use crate::domain::audit::operation;
use crate::domain::clinic::{Clinic, ClinicDetail, ClinicSearch, normalize_domain};
use crate::domain::error::PlatformError;
use crate::domain::operator::Operator;
use crate::domain::repository::AuditLog;
use app_core::domain::access::ClinicStatus;
use app_core::domain::audit::{AuditActor, AuditEvent};
use std::sync::Arc;
use uuid::Uuid;

pub struct ClinicUseCases {
    pub(crate) clinics: Arc<dyn ClinicAdministration>,
    pub(crate) audit_log: Arc<dyn AuditLog>,
}

impl ClinicUseCases {
    pub async fn search(
        &self,
        operator: &Operator,
        search: &ClinicSearch,
    ) -> Result<Vec<Clinic>, PlatformError> {
        let clinics = self.clinics.search(search).await?;
        let event = AuditEvent::new(AuditActor::Operator(operator.id), operation::CLINICS_LISTED);
        self.audit_log.record(&event).await?;
        Ok(clinics)
    }

    pub async fn detail(
        &self,
        operator: &Operator,
        id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<ClinicDetail, PlatformError> {
        let clinic = self.clinic(id).await?;
        let owner = self.clinics.owner(&clinic).await?;
        let activity = self.clinics.activity(&clinic, now).await?;
        self.audit_log
            .record(&event(operator, operation::CLINIC_VIEWED, &clinic))
            .await?;
        Ok(ClinicDetail {
            clinic,
            owner,
            activity,
        })
    }

    pub async fn suspend(
        &self,
        operator: &Operator,
        id: &Uuid,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        let clinic = self.clinic(id).await?;
        if clinic.status == ClinicStatus::Suspended {
            return Err(PlatformError::AlreadySuspended);
        }
        let mut event = event(operator, operation::CLINIC_SUSPENDED, &clinic)
            .with_before("status", clinic.status.code())
            .with_after("status", ClinicStatus::Suspended.code());
        event.reason = Some(reason.clone());
        self.clinics.suspend(&clinic, &reason, &event).await
    }

    /// Devuelve la clínica al estado que tenía antes de suspenderse.
    pub async fn reactivate(
        &self,
        operator: &Operator,
        id: &Uuid,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        let clinic = self.clinic(id).await?;
        let restored = clinic
            .suspension
            .as_ref()
            .ok_or(PlatformError::NotSuspended)?
            .previous_status;
        let mut event = event(operator, operation::CLINIC_REACTIVATED, &clinic)
            .with_before("status", clinic.status.code())
            .with_after("status", restored.code());
        event.reason = Some(reason);
        self.clinics.reactivate(&clinic, restored, &event).await
    }

    /// Asigna o cambia el dominio propio; vacío lo quita.
    pub async fn set_domain(
        &self,
        operator: &Operator,
        id: &Uuid,
        domain: &str,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        let domain = match domain.trim() {
            "" => None,
            domain => Some(normalize_domain(domain)?),
        };
        let clinic = self.clinic(id).await?;
        let mut event = event(operator, operation::CLINIC_DOMAIN_CHANGED, &clinic)
            .with_before("domain", clinic.custom_domain.clone().unwrap_or_default())
            .with_after("domain", domain.clone().unwrap_or_default());
        event.reason = Some(reason);
        self.clinics
            .set_domain(&clinic, domain.as_deref(), &event)
            .await
    }

    async fn clinic(&self, id: &Uuid) -> Result<Clinic, PlatformError> {
        self.clinics
            .find(id)
            .await?
            .ok_or(PlatformError::ClinicNotFound)
    }
}

fn event(operator: &Operator, operation: &'static str, clinic: &Clinic) -> AuditEvent {
    let mut event = AuditEvent::new(AuditActor::Operator(operator.id), operation);
    event.network_id = Some(clinic.network_id);
    event.organization_id = Some(clinic.id);
    event
}

fn required_reason(reason: &str) -> Result<String, PlatformError> {
    match reason.trim() {
        "" => Err(PlatformError::EmptyReason),
        reason => Ok(reason.to_string()),
    }
}
