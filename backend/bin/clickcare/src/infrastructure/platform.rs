//! Adaptador del puerto de clínicas de `platform` sobre `administration`, `user` y
//! `scheduling`. Solo entrega datos de la clínica, su dueño y totales.

use crate::infrastructure::scheduling::SmtpNotificationSender;
use administration::application::create_clinic_usecase::CreateClinicUseCase;
use administration::application::dto::create_clinic::{CreateClinicCommand, CreateClinicError};
use administration::application::root_organization::RootOrganizationUseCase;
use administration::domain::membership::membership_repository::MembershipRepository;
use administration::domain::organization::clinic_operation_repository::{
    ClinicOperationError, ClinicOperationRepository, OperatedClinic,
};
use app_core::domain::access::{
    ClinicStatus, FieldSubject, MembershipRole, MembershipStatus, ProtectedAction, required_fields,
    spec_of,
};
use app_core::domain::audit::AuditEvent;
use app_core::domain::error::ClickCareError;
use async_trait::async_trait;
use platform::application::integration::{ClinicAdministration, SupportClinic};
use platform::domain::clinic::NewClinic;
use platform::domain::clinic::{
    Activity, Clinic, ClinicActivity, ClinicOwner, ClinicSearch, StaffMember, Suspension,
};
use platform::domain::error::PlatformError;
use platform::domain::support::{SupportAgenda, SupportAppointment, SupportPractitioner};
use scheduling::domain::calendar::format_local_time;
use scheduling::domain::repository::{AppointmentRepository, AppointmentUsage, ScheduleRepository};
use scheduling::domain::schedule::weekday_name;
use std::sync::Arc;
use subscription::application::notice_usecase::NoticeMailer;
use subscription::domain::calendar::lima_date;
use user::domain::user::user_repository::UserRepository;
use user::domain::user::{SignUpIntent, User};
use uuid::Uuid;

pub struct ClinicAdministrationAdapter {
    pub clinics: Arc<dyn ClinicOperationRepository>,
    pub users: Arc<dyn UserRepository>,
    pub memberships: Arc<dyn MembershipRepository>,
    pub usage: Arc<dyn AppointmentUsage>,
    pub root_organizations: Arc<RootOrganizationUseCase>,
    pub create_clinic: Arc<CreateClinicUseCase>,
}

fn unknown(error: impl std::fmt::Display) -> PlatformError {
    PlatformError::Unknown(ClickCareError::generic(error.to_string()))
}

fn operation_error(error: ClinicOperationError) -> PlatformError {
    match error {
        ClinicOperationError::Conflict => PlatformError::Conflict,
        ClinicOperationError::DomainTaken => PlatformError::DomainTaken,
        ClinicOperationError::SubdomainTaken => PlatformError::SubdomainTaken,
        ClinicOperationError::PractitionerLimit => PlatformError::PractitionerLimit,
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

    async fn create_for_owner(&self, clinic: &NewClinic) -> Result<Uuid, PlatformError> {
        // Si ya tiene cuenta de dueño (un intento anterior a medias) se reutiliza.
        let existing = self
            .users
            .find_users_by_email(&clinic.owner_email)
            .await
            .map_err(unknown)?
            .into_iter()
            .find(|user| user.is_owner);
        let owner_id = match existing {
            Some(user) => user.id,
            None => {
                let id = Uuid::now_v7();
                let root = self
                    .root_organizations
                    .ensure_for_owner(id, &format!("Organización de {}", clinic.given_name))
                    .await
                    .map_err(unknown)?;
                let mut user = User::new(
                    id.to_string(),
                    root.id,
                    vec![clinic.given_name.clone()],
                    clinic.family_name.clone(),
                    None,
                    None,
                    true,
                    clinic.owner_email.clone(),
                    None,
                    None,
                )
                .map_err(unknown)?;
                user.preferred_role = SignUpIntent::ClinicOwner.preferred_role(true);
                self.users.save_user(&user).await.map_err(unknown)?;
                id
            }
        };
        let response = self
            .create_clinic
            .execute(CreateClinicCommand {
                owner_user_id: owner_id.to_string(),
                name: clinic.name.clone(),
                subdomain: clinic.subdomain.clone(),
                tax_id: None,
                given_name: clinic.given_name.clone(),
                family_name: clinic.family_name.clone(),
                second_family_name: None,
                email: Some(clinic.owner_email.clone()),
                phone: None,
                medical_license_number: None,
            })
            .await
            .map_err(|error| match error {
                CreateClinicError::SubdomainAlreadyExists(_) => PlatformError::SubdomainTaken,
                other => unknown(other),
            })?;
        if response.already_existed {
            return Err(PlatformError::OwnerHasClinic);
        }
        Ok(response.organization_id)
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

    async fn staff(&self, clinic: &Clinic) -> Result<Vec<StaffMember>, PlatformError> {
        let memberships = self
            .memberships
            .find_by_organization(&clinic.id)
            .await
            .map_err(unknown)?;
        let mut staff = Vec::with_capacity(memberships.len());
        for membership in memberships {
            let Some(user) = self
                .users
                .find_user_by_id(&membership.user_id)
                .await
                .map_err(unknown)?
            else {
                continue;
            };
            staff.push(StaffMember {
                membership_id: membership.id,
                user_id: membership.user_id,
                name: user.person.name().text().clone(),
                email: user.email(),
                role: membership.role,
                status: membership.status,
                ready_to_practice: membership.license_confirmed && membership.activation_requested,
                account_blocked: !user.active,
            });
        }
        staff.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(staff)
    }

    async fn account_by_email(
        &self,
        clinic: &Clinic,
        email: &str,
    ) -> Result<Option<Uuid>, PlatformError> {
        Ok(self
            .users
            .find_user_by_email(&clinic.network_id, email)
            .await
            .map_err(unknown)?
            .map(|user| user.id))
    }

    async fn set_membership_status(
        &self,
        clinic: &Clinic,
        member: &StaffMember,
        status: MembershipStatus,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.clinics
            .set_membership_status(
                &clinic.id,
                &member.membership_id,
                member.status,
                status,
                event,
            )
            .await
            .map_err(operation_error)
    }

    async fn set_account_active(
        &self,
        member: &StaffMember,
        active: bool,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.users
            .set_account_active(&member.user_id, active, event)
            .await
            .map_err(unknown)
    }

    async fn invite_member(
        &self,
        clinic: &Clinic,
        user_id: &Uuid,
        role: MembershipRole,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.clinics
            .invite_member(&clinic.id, user_id, role, event)
            .await
            .map_err(operation_error)
    }

    async fn transfer_ownership(
        &self,
        clinic: &Clinic,
        new_owner: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.clinics
            .transfer_ownership(&clinic.id, &clinic.owner_user_id, new_owner, event)
            .await
            .map_err(operation_error)
    }

    async fn rename(
        &self,
        clinic: &Clinic,
        name: &str,
        subdomain: &str,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.clinics
            .rename(&clinic.id, &clinic.subdomain, name, subdomain, event)
            .await
            .map_err(operation_error)
    }
}

/// Días de citas que ve soporte.
const SUPPORT_DAYS: i64 = 14;

/// Correo de los avisos de vencimiento al dueño.
pub struct NoticeMailAdapter {
    pub users: Arc<dyn UserRepository>,
    pub mail: Arc<SmtpNotificationSender>,
}

#[async_trait]
impl NoticeMailer for NoticeMailAdapter {
    async fn send(&self, user_id: &Uuid, subject: &str, body: String) -> Result<(), String> {
        let user = self
            .users
            .find_user_by_id(user_id)
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "La cuenta del dueño no existe".to_string())?;
        self.mail
            .send_text(&user.email(), subject, body)
            .await
            .map_err(|error| error.to_string())
    }
}

/// Agenda sin pacientes y envío del código, para el soporte temporal.
pub struct SupportClinicAdapter {
    pub schedules: Arc<dyn ScheduleRepository>,
    pub appointments: Arc<dyn AppointmentRepository>,
    pub users: Arc<dyn UserRepository>,
    pub mail: Option<Arc<SmtpNotificationSender>>,
}

impl SupportClinicAdapter {
    async fn name(&self, user_id: &Uuid) -> Result<String, PlatformError> {
        Ok(self
            .users
            .find_user_by_id(user_id)
            .await
            .map_err(unknown)?
            .map(|user| user.person.name().text().clone())
            .unwrap_or_else(|| "Médico".to_string()))
    }
}

#[async_trait]
impl SupportClinic for SupportClinicAdapter {
    async fn agenda(
        &self,
        organization_id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<SupportAgenda, PlatformError> {
        let mut agenda = SupportAgenda::default();
        for schedule in self
            .schedules
            .by_clinic(organization_id)
            .await
            .map_err(unknown)?
        {
            agenda.practitioners.push(SupportPractitioner {
                name: self.name(&schedule.practitioner_user_id).await?,
                slot_minutes: u32::from(schedule.slot_minutes),
                blocks: schedule
                    .blocks
                    .iter()
                    .map(|block| {
                        format!(
                            "{} {}–{}",
                            weekday_name(block.weekday),
                            format_local_time(block.start),
                            format_local_time(block.end)
                        )
                    })
                    .collect(),
            });
        }
        let until = now
            .checked_add(jiff::SignedDuration::from_hours(24 * SUPPORT_DAYS))
            .map_err(unknown)?;
        for appointment in self
            .appointments
            .by_clinic(organization_id, None, now, until)
            .await
            .map_err(unknown)?
        {
            agenda.appointments.push(SupportAppointment {
                practitioner_name: self.name(&appointment.practitioner_user_id).await?,
                start: appointment.start,
                end: appointment.end,
                status: appointment.status.code().to_string(),
            });
        }
        Ok(agenda)
    }

    async fn send_code(
        &self,
        to: &str,
        clinic_name: &str,
        code: &str,
    ) -> Result<(), PlatformError> {
        let mail = self.mail.as_ref().ok_or(PlatformError::CodeNotSent)?;
        let body = format!(
            "Soporte de ClickCare pide acceso a la agenda de {clinic_name}, sin datos de \
             pacientes, por 1 hora.\n\nSi estás hablando con soporte y quieres darlo, dicta \
             este código: {code}\n\nVence en 15 minutos. Si no lo pediste, no lo compartas."
        );
        mail.send_text(to, "Código de soporte de ClickCare", body)
            .await
            .map_err(|_| PlatformError::CodeNotSent)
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
