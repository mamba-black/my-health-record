use crate::domain::error::PlatformError;
use crate::domain::repository::SupportRepository;
use crate::domain::support::{PendingCode, SupportGrant};
use crate::infrastructure::db_error;
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use audit_writer::{Row, optional_text, record_audit};
use toasty::Db;
use toasty::sql::Statement;
use toasty::stmt::Type;
use uuid::Uuid;

pub(crate) struct SupportRepositoryImpl {
    pub(crate) db: Db,
}

impl SupportRepositoryImpl {
    /// Ejecuta los cambios y su evento en una transacción.
    async fn apply(
        &self,
        changes: Vec<Statement>,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        let failed = "Error al guardar el acceso de soporte";
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(db_error(failed))?;
        for change in changes {
            change
                .exec(&mut transaction)
                .await
                .map_err(db_error(failed))?;
        }
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(db_error(failed))
    }
}

fn revoke_all(organization_id: &Uuid) -> Statement {
    toasty::sql::statement(
        "update platform.support_access set revoked_at = now() \
         where organization_id = $1 and revoked_at is null",
    )
    .bind(*organization_id)
}

#[async_trait]
impl SupportRepository for SupportRepositoryImpl {
    async fn grant(
        &self,
        organization_id: &Uuid,
        reason: &str,
        expires_at: jiff::Timestamp,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        let insert = toasty::sql::statement(
            "insert into platform.support_access (id, organization_id, reason, expires_at) \
             values ($1, $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(*organization_id)
        .bind(reason.to_string())
        .bind(expires_at);
        self.apply(vec![revoke_all(organization_id), insert], event)
            .await
    }

    async fn revoke(
        &self,
        organization_id: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        self.apply(vec![revoke_all(organization_id)], event).await
    }

    async fn active(
        &self,
        organization_id: &Uuid,
        operator_id: Option<&Uuid>,
        now: jiff::Timestamp,
    ) -> Result<Option<SupportGrant>, PlatformError> {
        // Sin operador, cualquier acceso abierto de la clínica (lo que ve el dueño).
        toasty::sql::query(
            "select expires_at from platform.support_access \
             where organization_id = $1 and revoked_at is null and expires_at > $3 \
               and ($2 = '' or operator_id is null or operator_id = nullif($2, '')::uuid) \
             order by expires_at desc limit 1",
        )
        .bind(*organization_id)
        .bind(optional_text(operator_id))
        .bind(now)
        .column_types([Type::Timestamp])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer el acceso de soporte"))?
        .pop()
        .map(|row| {
            Ok(SupportGrant {
                expires_at: Row::new(row).required()?,
            })
        })
        .transpose()
    }

    async fn request_code(
        &self,
        organization_id: &Uuid,
        operator_id: &Uuid,
        reason: &str,
        code_hash: &str,
        code_expires_at: jiff::Timestamp,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        let discard = toasty::sql::statement(
            "update platform.support_access set revoked_at = now() \
             where organization_id = $1 and operator_id = $2 and expires_at is null \
               and revoked_at is null",
        )
        .bind(*organization_id)
        .bind(*operator_id);
        let insert = toasty::sql::statement(
            "insert into platform.support_access \
                 (id, organization_id, operator_id, reason, code_hash, code_expires_at) \
             values ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(*organization_id)
        .bind(*operator_id)
        .bind(reason.to_string())
        .bind(code_hash.to_string())
        .bind(code_expires_at);
        self.apply(vec![discard, insert], event).await
    }

    async fn pending_code(
        &self,
        organization_id: &Uuid,
        operator_id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<Option<PendingCode>, PlatformError> {
        toasty::sql::query(
            "select id, code_hash, failed_codes::bigint from platform.support_access \
             where organization_id = $1 and operator_id = $2 and revoked_at is null \
               and expires_at is null and code_expires_at > $3 \
             order by created_at desc limit 1",
        )
        .bind(*organization_id)
        .bind(*operator_id)
        .bind(now)
        .column_types([Type::Uuid, Type::String, Type::I64])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer el código de soporte"))?
        .pop()
        .map(|row| {
            let mut row = Row::new(row);
            let id = row.required()?;
            let code_hash = row.required()?;
            let failed: i64 = row.required()?;
            Ok(PendingCode {
                id,
                code_hash,
                failed: i32::try_from(failed).unwrap_or(i32::MAX),
            })
        })
        .transpose()
    }

    async fn count_failed_code(&self, id: &Uuid) -> Result<(), PlatformError> {
        toasty::sql::statement(
            "update platform.support_access set failed_codes = failed_codes + 1 where id = $1",
        )
        .bind(*id)
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al contar el código errado"))?;
        Ok(())
    }

    async fn confirm(
        &self,
        id: &Uuid,
        expires_at: jiff::Timestamp,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        let update = toasty::sql::statement(
            "update platform.support_access set expires_at = $2, code_hash = null \
             where id = $1 and revoked_at is null and expires_at is null",
        )
        .bind(*id)
        .bind(expires_at);
        self.apply(vec![update], event).await
    }
}
