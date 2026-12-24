//! Adaptador del puerto de clínicas de `platform` sobre `administration`, `user` y
//! `scheduling`. Solo entrega datos de la clínica, su dueño y totales.

use administration::domain::organization::clinic_operation_repository::{
    ClinicOperationError, ClinicOperationRepository, OperatedClinic,
};
use app_core::domain::access::{
    ClinicStatus, FieldSubject, ProtectedAction, required_fields, spec_of,
};
use app_core::domain::audit::AuditEvent;
use app_core::domain::error::ClickCareError;
use async_trait::async_trait;
use platform::application::integration::ClinicAdministration;
use platform::domain::clinic::{
    Activity, Clinic, ClinicActivity, ClinicOwner, ClinicSearch, Suspension,
};
use platform::domain::error::PlatformError;
use scheduling::domain::repository::AppointmentUsage;
use std::sync::Arc;
use subscription::domain::calendar::lima_date;
use user::domain::user::user_repository::UserRepository;
use uuid::Uuid;

pub struct ClinicAdministrationAdapter {
    pub clinics: Arc<dyn ClinicOperationRepository>,
    pub users: Arc<dyn UserRepository>,
    pub usage: Arc<dyn AppointmentUsage>,
}

fn unknown(error: impl std::fmt::Display) -> PlatformError {
    PlatformError::Unknown(ClickCareError::generic(error.to_string()))
}

fn operation_error(error: ClinicOperationError) -> PlatformError {
    match error {
        ClinicOperationError::Conflict => PlatformError::Conflict,
        ClinicOperationError::DomainTaken => PlatformError::DomainTaken,
        ClinicOperationError::Unknown(error) => PlatformError::Unknown(error),
    }
}

fn clinic(operated: OperatedClinic) -> Clinic {
    let OperatedClinic {
        organization,
        suspension,
    } = operated;
    let present = organization.present_fields();
    let missing_fields = required_fields(ProtectedAction::ActivateClinic)
        .into_iter()
        .filter(|field| spec_of(*field).subject == FieldSubject::Clinic)
        .filter(|field| !present.contains(field))
        .collect();
    Clinic {
        id: organization.id,
        network_id: organization.network_id,
        name: organization.trade_name.unwrap_or(organization.name),
        legal_name: organization.legal_name,
        tax_id: organization.tax_id,
        subdomain: organization.subdomain,
        custom_domain: organization.custom_domain,
        status: organization.status,
        owner_user_id: organization.owner_user_id,
        missing_fields,
        suspension: suspension.map(|suspension| Suspension {
            reason: suspension.reason,
            at: suspension.at,
            previous_status: suspension.previous_status,
        }),
    }
}

/// Mes calendario de Lima que contiene `now`: `[inicio, inicio del siguiente)`.
fn lima_month(now: jiff::Timestamp) -> Result<(jiff::Timestamp, jiff::Timestamp), PlatformError> {
    let start = lima_date(now).first_of_month();
    let next = start.last_of_month().tomorrow().map_err(unknown)?;
    let lima = jiff::tz::TimeZone::fixed(jiff::tz::offset(-5));
    let midnight = |date: jiff::civil::Date| {
        date.to_zoned(lima.clone())
            .map(|zoned| zoned.timestamp())
            .map_err(unknown)
    };
    Ok((midnight(start)?, midnight(next)?))
}

#[async_trait]
impl ClinicAdministration for ClinicAdministrationAdapter {
    async fn search(&self, search: &ClinicSearch) -> Result<Vec<Clinic>, PlatformError> {
        Ok(self
            .clinics
            .search(
                search.text.trim(),
                search.before_id.as_ref(),
                search.page_size(),
            )
            .await
            .map_err(operation_error)?
            .into_iter()
            .map(clinic)
            .collect())
    }

    async fn find(&self, id: &Uuid) -> Result<Option<Clinic>, PlatformError> {
        Ok(self
            .clinics
            .find(id)
            .await
            .map_err(operation_error)?
            .map(clinic))
    }

    async fn owner(&self, clinic: &Clinic) -> Result<Option<ClinicOwner>, PlatformError> {
        Ok(self
            .users
            .find_user_by_id(&clinic.owner_user_id)
            .await
            .map_err(unknown)?
            .map(|user| ClinicOwner {
                name: user.person.name().text().clone(),
                email: user.email(),
            }))
    }

    async fn activity(
        &self,
        clinic: &Clinic,
        now: jiff::Timestamp,
    ) -> Result<ClinicActivity, PlatformError> {
        let practitioners = self
            .clinics
            .active_practitioners(&clinic.id, &clinic.network_id)
            .await
            .map_err(operation_error)?;
        let (from, to) = lima_month(now)?;
        let appointments = self
            .usage
            .created_between(&clinic.network_id, &clinic.id, from, to)
            .await
            .map_err(unknown)?;
        Ok(ClinicActivity {
            clinic: Activity {
                active_practitioners: practitioners.in_clinic,
                appointments_this_month: appointments.in_clinic,
            },
            network: Activity {
                active_practitioners: practitioners.in_network,
                appointments_this_month: appointments.in_network,
            },
        })
    }

    async fn suspend(
        &self,
        clinic: &Clinic,
        reason: &str,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.clinics
            .suspend(&clinic.id, clinic.status, reason, event)
            .await
            .map_err(operation_error)
    }

    async fn reactivate(
        &self,
        clinic: &Clinic,
        restored: ClinicStatus,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.clinics
            .reactivate(&clinic.id, restored, event)
            .await
            .map_err(operation_error)
    }

    async fn set_domain(
        &self,
        clinic: &Clinic,
        domain: Option<&str>,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.clinics
            .set_custom_domain(&clinic.id, clinic.custom_domain.as_deref(), domain, event)
            .await
            .map_err(operation_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::fin_de_mes_en_lima(
        "2027-01-01T04:59:59Z",
        "2026-12-01T05:00:00Z",
        "2027-01-01T05:00:00Z"
    )]
    #[case::inicio_de_mes_en_lima(
        "2027-01-01T05:00:00Z",
        "2027-01-01T05:00:00Z",
        "2027-02-01T05:00:00Z"
    )]
    fn el_mes_es_el_calendario_de_lima(
        #[case] now: jiff::Timestamp,
        #[case] start: jiff::Timestamp,
        #[case] end: jiff::Timestamp,
    ) {
        assert_eq!(lima_month(now).expect("mes"), (start, end));
    }
}
