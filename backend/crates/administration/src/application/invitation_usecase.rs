//! Invitaciones por código: la clínica suma personal sin solicitud que aprobar.

use crate::application::membership_usecase::{
    MembershipError, MembershipWithClinic, clinic_target, status_after_admission,
};
use crate::application::state::AdministrationState;
use crate::domain::invitation::invitation_repository::InvitationRepository;
use crate::domain::invitation::{Invitation, InvitationStatus, VALID_DAYS, code_hash, new_code};
use crate::domain::membership::Membership;
use crate::domain::organization::Organization;
use app_core::domain::access::{
    MembershipRole, MembershipStatus, ProtectedAction, RequestContext, authorize,
};
use std::sync::Arc;
use uuid::Uuid;

/// Canjes fallidos que se toleran en la ventana.
const MAX_FAILURES: i64 = 5;
const FAILURE_WINDOW_MINUTES: i64 = 15;

pub struct InvitationUseCases {
    pub(crate) state: AdministrationState,
    pub(crate) invitations: Arc<dyn InvitationRepository>,
}

/// Un solo mensaje para código inexistente, usado, vencido, revocado o de otra red.
fn invalid_code() -> MembershipError {
    MembershipError::NotFound("El código no es válido o ya no está vigente".to_string())
}

fn now() -> i64 {
    jiff::Timestamp::now().as_second()
}

impl InvitationUseCases {
    /// Devuelve la invitación y su código, que no se vuelve a poder ver.
    pub async fn issue(
        &self,
        ctx: &RequestContext,
        organization_id: Uuid,
        role: MembershipRole,
    ) -> Result<(Invitation, String), MembershipError> {
        self.manage(ctx, organization_id).await?;
        if !Invitation::invitable(role) {
            return Err(MembershipError::InvalidInput(
                "Solo se puede invitar como médico o recepcionista".to_string(),
            ));
        }
        let code = new_code();
        let hash = code_hash(&code).ok_or_else(invalid_code)?;
        let issued_at = now();
        let invitation = Invitation {
            id: Uuid::now_v7(),
            organization_id,
            role,
            expires_at: issued_at + VALID_DAYS * 24 * 60 * 60,
            issued_by: ctx.user_id,
            issued_at,
            redeemed_by: None,
            redeemed_at: None,
            revoked_by: None,
            revoked_at: None,
        };
        self.invitations.insert(&invitation, &hash).await?;
        Ok((invitation, code))
    }

    pub async fn list(
        &self,
        ctx: &RequestContext,
        organization_id: Uuid,
    ) -> Result<Vec<(Invitation, InvitationStatus)>, MembershipError> {
        self.manage(ctx, organization_id).await?;
        let now = now();
        Ok(self
            .invitations
            .list(&organization_id)
            .await?
            .into_iter()
            .map(|invitation| {
                let status = invitation.status(now);
                (invitation, status)
            })
            .collect())
    }

    pub async fn revoke(
        &self,
        ctx: &RequestContext,
        organization_id: Uuid,
        invitation_id: Uuid,
    ) -> Result<(), MembershipError> {
        self.manage(ctx, organization_id).await?;
        if self
            .invitations
            .revoke(&organization_id, &invitation_id, &ctx.user_id)
            .await?
        {
            Ok(())
        } else {
            Err(MembershipError::NotFound(
                "La invitación ya no está vigente".to_string(),
            ))
        }
    }

    /// Quien tiene el código entra con su rol, sin aprobación.
    pub async fn redeem(
        &self,
        ctx: &RequestContext,
        code: &str,
    ) -> Result<MembershipWithClinic, MembershipError> {
        if self
            .invitations
            .recent_failures(&ctx.user_id, FAILURE_WINDOW_MINUTES)
            .await?
            >= MAX_FAILURES
        {
            return Err(MembershipError::TooManyAttempts);
        }
        let Some((invitation, organization)) = self.usable(ctx, code).await? else {
            self.invitations.record_failure(&ctx.user_id).await?;
            return Err(invalid_code());
        };
        // Los mismos datos que para pedir entrar. Que falten no gasta la invitación.
        authorize(
            ProtectedAction::RedeemInvitation,
            ctx,
            &clinic_target(&organization),
        )?;
        let existing = self
            .state
            .membership_repository
            .find(&organization.id, &ctx.user_id, invitation.role)
            .await?;
        let already =
            || MembershipError::AlreadyExists("Ya tienes ese rol en la clínica".to_string());
        let status = status_after_admission(invitation.role);
        let membership = match existing {
            None => Membership::new(organization.id, ctx.user_id, invitation.role, status),
            Some(mut membership)
                if matches!(
                    membership.status,
                    MembershipStatus::Requested | MembershipStatus::Invited
                ) =>
            {
                membership.status = status;
                membership
            }
            Some(_) => return Err(already()),
        };
        if !self.invitations.redeem(&invitation.id, &membership).await? {
            return Err(invalid_code());
        }
        Ok(MembershipWithClinic {
            membership,
            organization,
        })
    }

    /// Invitación vigente de una clínica de la red de quien canjea.
    async fn usable(
        &self,
        ctx: &RequestContext,
        code: &str,
    ) -> Result<Option<(Invitation, Organization)>, MembershipError> {
        let Some(hash) = code_hash(code) else {
            return Ok(None);
        };
        let Some(invitation) = self.invitations.find_by_code_hash(&hash).await? else {
            return Ok(None);
        };
        if invitation.status(now()) != InvitationStatus::Active {
            return Ok(None);
        }
        Ok(self
            .state
            .organization_repository
            .find_by_id(&invitation.organization_id)
            .await?
            .filter(|organization| organization.network_id == ctx.network_id)
            .map(|organization| (invitation, organization)))
    }

    /// El dueño o un administrador activo de la clínica.
    async fn manage(
        &self,
        ctx: &RequestContext,
        organization_id: Uuid,
    ) -> Result<(), MembershipError> {
        let organization = self
            .state
            .organization_repository
            .find_by_id(&organization_id)
            .await?
            .ok_or_else(|| MembershipError::NotFound("La clínica no existe".to_string()))?;
        authorize(
            ProtectedAction::InviteStaff,
            ctx,
            &clinic_target(&organization),
        )?;
        Ok(())
    }
}
