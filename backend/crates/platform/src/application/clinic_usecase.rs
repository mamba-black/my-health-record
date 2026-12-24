//! Administración de las clínicas como clientes. Cada consulta y cambio se audita.

use crate::application::integration::ClinicAdministration;
use crate::domain::audit::operation;
use crate::domain::clinic::{
    Clinic, ClinicDetail, ClinicSearch, NewClinic, StaffMember, normalize_domain,
    normalize_subdomain,
};
use crate::domain::error::PlatformError;
use crate::domain::operator::{Operator, normalize_email};
use crate::domain::repository::AuditLog;
use app_core::domain::access::{ClinicStatus, MembershipRole, MembershipStatus};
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
        let staff = self.clinics.staff(&clinic).await?;
        self.audit_log
            .record(&event(operator, operation::CLINIC_VIEWED, &clinic))
            .await?;
        Ok(ClinicDetail {
            clinic,
            owner,
            activity,
            staff,
        })
    }

    /// Crea una clínica para un dueño, que luego entra por su enlace.
    pub async fn create(
        &self,
        operator: &Operator,
        clinic: NewClinic,
        reason: &str,
    ) -> Result<Uuid, PlatformError> {
        let reason = required_reason(reason)?;
        let name = clinic.name.trim().to_string();
        let given_name = clinic.given_name.trim().to_string();
        if name.is_empty() || given_name.is_empty() {
            return Err(PlatformError::EmptyName);
        }
        let clinic = NewClinic {
            name,
            given_name,
            subdomain: normalize_subdomain(&clinic.subdomain)?,
            owner_email: normalize_email(&clinic.owner_email)?,
            family_name: clinic
                .family_name
                .map(|name| name.trim().to_string())
                .filter(|name| !name.is_empty()),
        };
        let id = self.clinics.create_for_owner(&clinic).await?;
        let created = self.clinic(&id).await?;
        let mut event = event(operator, operation::CLINIC_CREATED, &created)
            .with_after("name", clinic.name)
            .with_after("subdomain", clinic.subdomain)
            .with_after("owner_email", clinic.owner_email);
        event.reason = Some(reason);
        self.audit_log.record(&event).await?;
        Ok(id)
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

    /// Corrige nombre y enlace. El enlace anterior deja de funcionar.
    pub async fn rename(
        &self,
        operator: &Operator,
        id: &Uuid,
        name: &str,
        subdomain: &str,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(PlatformError::EmptyName);
        }
        let clinic = self.clinic(id).await?;
        // Un enlace que no cambia se conserva aunque no cumpla las reglas actuales.
        let subdomain = if subdomain.trim() == clinic.subdomain {
            clinic.subdomain.clone()
        } else {
            normalize_subdomain(subdomain)?
        };
        let mut event = event(operator, operation::CLINIC_RENAMED, &clinic)
            .with_before("name", clinic.name.clone())
            .with_after("name", name)
            .with_before("subdomain", clinic.subdomain.clone())
            .with_after("subdomain", subdomain.clone());
        event.reason = Some(reason);
        self.clinics.rename(&clinic, name, &subdomain, &event).await
    }

    /// Quita o devuelve el acceso de una persona a esta clínica; su cuenta no cambia.
    pub async fn set_member_blocked(
        &self,
        operator: &Operator,
        id: &Uuid,
        membership_id: &Uuid,
        blocked: bool,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        let clinic = self.clinic(id).await?;
        let staff = self.clinics.staff(&clinic).await?;
        let member = staff
            .iter()
            .find(|member| member.membership_id == *membership_id)
            .ok_or(PlatformError::MemberNotFound)?;
        let status = if blocked {
            if !matches!(
                member.status,
                MembershipStatus::Active | MembershipStatus::Pending
            ) {
                return Err(PlatformError::MemberNotBlockable);
            }
            let other_owner = staff.iter().any(|other| {
                other.membership_id != member.membership_id
                    && other.role == MembershipRole::Owner
                    && other.status == MembershipStatus::Active
            });
            if member.role == MembershipRole::Owner && !other_owner {
                return Err(PlatformError::LastOwner);
            }
            MembershipStatus::Suspended
        } else {
            if member.status != MembershipStatus::Suspended {
                return Err(PlatformError::MemberNotBlockable);
            }
            unblocked_status(member)
        };
        let operation = if blocked {
            operation::MEMBER_BLOCKED
        } else {
            operation::MEMBER_UNBLOCKED
        };
        let mut event = event(operator, operation, &clinic)
            .with_before("member_status", member.status.code())
            .with_after("member_status", status.code())
            .with_after("member", member.email.clone())
            .with_after("role", member.role.code());
        event.reason = Some(reason);
        self.clinics
            .set_membership_status(&clinic, member, status, &event)
            .await
    }

    /// Bloquea o desbloquea la cuenta entera de una persona del personal: corta sus
    /// sesiones en todas sus clínicas. Solo un operador administrador.
    pub async fn set_account_blocked(
        &self,
        operator: &Operator,
        id: &Uuid,
        membership_id: &Uuid,
        blocked: bool,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        let clinic = self.clinic(id).await?;
        let staff = self.clinics.staff(&clinic).await?;
        let member = staff
            .iter()
            .find(|member| member.membership_id == *membership_id)
            .ok_or(PlatformError::MemberNotFound)?;
        if member.account_blocked == blocked {
            return Err(PlatformError::Conflict);
        }
        let operation = if blocked {
            operation::ACCOUNT_BLOCKED
        } else {
            operation::ACCOUNT_UNBLOCKED
        };
        let mut event =
            event(operator, operation, &clinic).with_after("member", member.email.clone());
        event.reason = Some(reason);
        self.clinics
            .set_account_active(member, !blocked, &event)
            .await
    }

    /// Invita a una cuenta de la red; la persona acepta desde «Mis clínicas».
    pub async fn invite_member(
        &self,
        operator: &Operator,
        id: &Uuid,
        email: &str,
        role: MembershipRole,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        if role == MembershipRole::Owner {
            return Err(PlatformError::InvalidRole);
        }
        let clinic = self.clinic(id).await?;
        let user_id = self.account(&clinic, email).await?;
        if self
            .clinics
            .staff(&clinic)
            .await?
            .iter()
            .any(|member| member.user_id == user_id && member.role == role)
        {
            return Err(PlatformError::AlreadyMember);
        }
        let mut event = event(operator, operation::MEMBER_INVITED, &clinic)
            .with_after("member", email.trim())
            .with_after("role", role.code());
        event.reason = Some(reason);
        self.clinics
            .invite_member(&clinic, &user_id, role, &event)
            .await
    }

    pub async fn transfer_ownership(
        &self,
        operator: &Operator,
        id: &Uuid,
        email: &str,
        reason: &str,
    ) -> Result<(), PlatformError> {
        let reason = required_reason(reason)?;
        let clinic = self.clinic(id).await?;
        let new_owner = self.account(&clinic, email).await?;
        if new_owner == clinic.owner_user_id {
            return Err(PlatformError::AlreadyOwner);
        }
        let previous = self.clinics.owner(&clinic).await?;
        let mut event = event(operator, operation::OWNER_CHANGED, &clinic)
            .with_before(
                "owner",
                previous.map(|owner| owner.email).unwrap_or_default(),
            )
            .with_after("owner", email.trim());
        event.reason = Some(reason);
        self.clinics
            .transfer_ownership(&clinic, &new_owner, &event)
            .await
    }

    async fn account(&self, clinic: &Clinic, email: &str) -> Result<Uuid, PlatformError> {
        self.clinics
            .account_by_email(clinic, email.trim())
            .await?
            .ok_or(PlatformError::AccountNotFound)
    }

    async fn clinic(&self, id: &Uuid) -> Result<Clinic, PlatformError> {
        self.clinics
            .find(id)
            .await?
            .ok_or(PlatformError::ClinicNotFound)
    }
}

/// Un médico sin colegiatura confirmada o sin activación vuelve a pendiente; los demás,
/// a activos.
fn unblocked_status(member: &StaffMember) -> MembershipStatus {
    match member.role {
        MembershipRole::Practitioner if !member.ready_to_practice => MembershipStatus::Pending,
        _ => MembershipStatus::Active,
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
