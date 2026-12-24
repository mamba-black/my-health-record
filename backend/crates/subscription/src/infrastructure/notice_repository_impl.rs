use crate::domain::calendar::Date;
use crate::domain::error::SubscriptionError;
use crate::domain::notice::NoticeKind;
use crate::domain::repository::NoticeRepository;
use crate::infrastructure::db_error;
use async_trait::async_trait;
use audit_writer::Row;
use toasty::Db;
use toasty::stmt::Type;
use uuid::Uuid;

pub(crate) struct NoticeRepositoryImpl {
    pub(crate) db: Db,
}

#[async_trait]
impl NoticeRepository for NoticeRepositoryImpl {
    async fn paid_network_owners(&self) -> Result<Vec<(Uuid, Uuid)>, SubscriptionError> {
        toasty::sql::query(
            "select distinct s.network_id, m.user_id \
             from subscription.network_subscription s \
             join administration.organization o on o.network_id = s.network_id \
             join administration.membership m on m.organization_id = o.id \
             where s.plan <> 'FREE' and m.role = 'OWNER' and m.status = 'ACTIVE'",
        )
        .column_types([Type::Uuid, Type::Uuid])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer las redes a avisar"))?
        .into_iter()
        .map(|row| {
            let mut row = Row::new(row);
            Ok((row.required()?, row.required()?))
        })
        .collect()
    }

    async fn pending(
        &self,
        network_id: &Uuid,
        covered_through: Date,
        kind: NoticeKind,
    ) -> Result<bool, SubscriptionError> {
        let failed = "Error al anotar el aviso";
        toasty::sql::statement(
            "insert into subscription.notice (network_id, covered_through, kind) \
             values ($1, $2::date, $3) on conflict do nothing",
        )
        .bind(*network_id)
        .bind(covered_through.to_string())
        .bind(kind.code().to_string())
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error(failed))?;
        let rows = toasty::sql::query(
            "select network_id from subscription.notice \
             where network_id = $1 and covered_through = $2::date and kind = $3 \
               and sent_at is null",
        )
        .bind(*network_id)
        .bind(covered_through.to_string())
        .bind(kind.code().to_string())
        .column_types([Type::Uuid])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error(failed))?;
        Ok(!rows.is_empty())
    }

    async fn mark_sent(
        &self,
        network_id: &Uuid,
        covered_through: Date,
        kind: NoticeKind,
    ) -> Result<(), SubscriptionError> {
        toasty::sql::statement(
            "update subscription.notice set sent_at = now() \
             where network_id = $1 and covered_through = $2::date and kind = $3",
        )
        .bind(*network_id)
        .bind(covered_through.to_string())
        .bind(kind.code().to_string())
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al marcar el aviso enviado"))?;
        Ok(())
    }
}
