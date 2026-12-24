use crate::domain::invitation::Invitation;
use crate::domain::invitation::invitation_repository::InvitationRepository;
use crate::domain::membership::Membership;
use crate::infrastructure::repository::db_error;
use app_core::domain::access::MembershipRole;
use app_core::domain::error::ClickCareError;
use async_trait::async_trait;
use audit_writer::Row;
use toasty::Db;
use toasty::stmt::{Type, Value};
use uuid::Uuid;

const COLUMNS: &str = "select id, organization_id, role, extract(epoch from expires_at)::bigint, \
     issued_by, extract(epoch from issued_at)::bigint, redeemed_by, \
     extract(epoch from redeemed_at)::bigint, revoked_by, \
     extract(epoch from revoked_at)::bigint from administration.clinic_invitation";

const TYPES: [Type; 10] = [
    Type::Uuid,
    Type::Uuid,
    Type::String,
    Type::I64,
    Type::Uuid,
    Type::I64,
    Type::Uuid,
    Type::I64,
    Type::Uuid,
    Type::I64,
];

pub(crate) struct InvitationRepositoryImpl {
    pub(crate) db: Db,
}

fn invitation(row: Value) -> Result<Invitation, ClickCareError> {
    let mut row = Row::new(row);
    let id = row.required()?;
    let organization_id = row.required()?;
    let role: String = row.required()?;
    Ok(Invitation {
        id,
        organization_id,
        role: MembershipRole::from_code(&role)
            .ok_or_else(|| ClickCareError::generic(format!("Rol desconocido: {role}")))?,
        expires_at: row.required()?,
        issued_by: row.required()?,
        issued_at: row.required()?,
        redeemed_by: row.optional()?,
        redeemed_at: row.optional()?,
        revoked_by: row.optional()?,
        revoked_at: row.optional()?,
    })
}

#[async_trait]
impl InvitationRepository for InvitationRepositoryImpl {
    async fn insert(&self, invitation: &Invitation, code_hash: &str) -> Result<(), ClickCareError> {
        toasty::sql::statement(
            "insert into administration.clinic_invitation \
             (id, organization_id, role, code_hash, expires_at, issued_by, issued_at) \
             values ($1, $2, $3, $4, to_timestamp($5), $6, to_timestamp($7))",
        )
        .bind(invitation.id)
        .bind(invitation.organization_id)
        .bind(invitation.role.code().to_string())
        .bind(code_hash.to_string())
        .bind(invitation.expires_at as f64)
        .bind(invitation.issued_by)
        .bind(invitation.issued_at as f64)
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al guardar la invitación".to_string()))?;
        Ok(())
    }

    async fn list(&self, organization_id: &Uuid) -> Result<Vec<Invitation>, ClickCareError> {
        toasty::sql::query(format!(
            "{COLUMNS} where organization_id = $1 order by issued_at desc limit 50"
        ))
        .bind(*organization_id)
        .column_types(TYPES)
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al listar las invitaciones".to_string()))?
        .into_iter()
        .map(invitation)
        .collect()
    }

    async fn find_by_code_hash(
        &self,
        code_hash: &str,
    ) -> Result<Option<Invitation>, ClickCareError> {
        toasty::sql::query(format!("{COLUMNS} where code_hash = $1"))
            .bind(code_hash.to_string())
            .column_types(TYPES)
            .exec(&mut self.db.clone())
            .await
            .map_err(db_error("Error al buscar la invitación".to_string()))?
            .pop()
            .map(invitation)
            .transpose()
    }

    async fn revoke(
        &self,
        organization_id: &Uuid,
        id: &Uuid,
        user_id: &Uuid,
    ) -> Result<bool, ClickCareError> {
        let updated = toasty::sql::statement(
            "update administration.clinic_invitation set revoked_by = $3, revoked_at = now() \
             where id = $1 and organization_id = $2 and redeemed_at is null \
               and revoked_at is null and expires_at > now()",
        )
        .bind(*id)
        .bind(*organization_id)
        .bind(*user_id)
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al revocar la invitación".to_string()))?;
        Ok(updated > 0)
    }

    async fn redeem(
        &self,
        invitation_id: &Uuid,
        membership: &Membership,
    ) -> Result<bool, ClickCareError> {
        let failed = || db_error("Error al canjear la invitación".to_string());
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(failed())?;
        let claimed = toasty::sql::statement(
            "update administration.clinic_invitation set redeemed_by = $2, redeemed_at = now() \
             where id = $1 and redeemed_at is null and revoked_at is null and expires_at > now()",
        )
        .bind(*invitation_id)
        .bind(membership.user_id)
        .exec(&mut transaction)
        .await
        .map_err(failed())?;
        if claimed == 0 {
            return Ok(false);
        }
        // Una solicitud o una invitación por correo pendientes pasan a admitidas.
        let admitted = toasty::sql::statement(
            "insert into administration.membership as m (id, organization_id, user_id, role, status) \
             values ($1, $2, $3, $4, $5) \
             on conflict (organization_id, user_id, role) do update \
             set status = excluded.status, updated_at = now() \
             where m.status in ('REQUESTED', 'INVITED')",
        )
        .bind(membership.id)
        .bind(membership.organization_id)
        .bind(membership.user_id)
        .bind(membership.role.code().to_string())
        .bind(membership.status.code().to_string())
        .exec(&mut transaction)
        .await
        .map_err(failed())?;
        if admitted == 0 {
            return Ok(false);
        }
        transaction.commit().await.map_err(failed())?;
        Ok(true)
    }

    async fn recent_failures(&self, user_id: &Uuid, minutes: i64) -> Result<i64, ClickCareError> {
        let failed = "Error al contar los intentos";
        let row = toasty::sql::query(
            "select count(*) from administration.invitation_redeem_failure \
             where user_id = $1 and failed_at > now() - make_interval(mins => $2::int)",
        )
        .bind(*user_id)
        .bind(minutes)
        .column_types([Type::I64])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error(failed.to_string()))?
        .pop()
        .ok_or_else(|| ClickCareError::generic(failed.to_string()))?;
        Ok(Row::new(row).required()?)
    }

    async fn record_failure(&self, user_id: &Uuid) -> Result<(), ClickCareError> {
        let failed = || db_error("Error al anotar el intento".to_string());
        toasty::sql::statement(
            "delete from administration.invitation_redeem_failure \
             where user_id = $1 and failed_at < now() - interval '1 day'",
        )
        .bind(*user_id)
        .exec(&mut self.db.clone())
        .await
        .map_err(failed())?;
        toasty::sql::statement(
            "insert into administration.invitation_redeem_failure (user_id) values ($1)",
        )
        .bind(*user_id)
        .exec(&mut self.db.clone())
        .await
        .map_err(failed())?;
        Ok(())
    }
}
