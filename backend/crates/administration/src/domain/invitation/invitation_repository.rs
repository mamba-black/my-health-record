use crate::domain::invitation::Invitation;
use crate::domain::membership::Membership;
use app_core::domain::error::ClickCareError;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait InvitationRepository: Send + Sync {
    async fn insert(&self, invitation: &Invitation, code_hash: &str) -> Result<(), ClickCareError>;

    /// De la clínica, de la más reciente a la más antigua.
    async fn list(&self, organization_id: &Uuid) -> Result<Vec<Invitation>, ClickCareError>;

    async fn find_by_code_hash(
        &self,
        code_hash: &str,
    ) -> Result<Option<Invitation>, ClickCareError>;

    /// Revoca una invitación vigente de la clínica. `false` si ya no lo estaba.
    async fn revoke(
        &self,
        organization_id: &Uuid,
        id: &Uuid,
        user_id: &Uuid,
    ) -> Result<bool, ClickCareError>;

    /// En una transacción: marca la invitación como canjeada y deja la membresía.
    /// `false` si otro canje llegó antes; entonces no cambia nada.
    async fn redeem(
        &self,
        invitation_id: &Uuid,
        membership: &Membership,
    ) -> Result<bool, ClickCareError>;

    /// Canjes fallidos del usuario en los últimos `minutes` minutos.
    async fn recent_failures(&self, user_id: &Uuid, minutes: i64) -> Result<i64, ClickCareError>;

    /// Anota un fallo y olvida los de más de un día.
    async fn record_failure(&self, user_id: &Uuid) -> Result<(), ClickCareError>;
}
