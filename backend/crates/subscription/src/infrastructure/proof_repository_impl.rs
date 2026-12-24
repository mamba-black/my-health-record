use crate::domain::calendar::Instant;
use crate::domain::error::SubscriptionError;
use crate::domain::payment::Payment;
use crate::domain::proof::{PaymentProof, ProofStatus};
use crate::domain::repository::PaymentProofRepository;
use crate::infrastructure::payment_repository_impl::insert_payment;
use crate::infrastructure::{db_error, id_list, invalid_row};
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use audit_writer::{Row, record_audit};
use toasty::Db;
use toasty::stmt::Type;
use uuid::Uuid;

/// Tabla `subscription.payment_proof`.
pub(crate) struct PaymentProofRepositoryImpl {
    pub(crate) db: Db,
}

const REVIEW: &str = "Error al revisar el comprobante";

#[async_trait]
impl PaymentProofRepository for PaymentProofRepositoryImpl {
    async fn list(&self, network_id: &Uuid) -> Result<Vec<PaymentProof>, SubscriptionError> {
        toasty::sql::query(
            "select id, network_id, file_name, content_type, status, reject_reason, created_at \
             from subscription.payment_proof where network_id = $1 order by id desc limit 24",
        )
        .bind(*network_id)
        .column_types([
            Type::Uuid,
            Type::Uuid,
            Type::String,
            Type::String,
            Type::String,
            Type::String,
            Type::Timestamp,
        ])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer los comprobantes"))?
        .into_iter()
        .map(|row| {
            let mut row = Row::new(row);
            let id = row.required()?;
            let network_id = row.required()?;
            let file_name = row.required()?;
            let content_type = row.required()?;
            let status: String = row.required()?;
            Ok(PaymentProof {
                id,
                network_id,
                file_name,
                content_type,
                status: ProofStatus::from_code(&status)
                    .ok_or_else(|| invalid_row(format!("Estado desconocido: {status}")))?,
                reject_reason: row.optional()?,
                created_at: row.required()?,
            })
        })
        .collect()
    }

    async fn pending_networks(&self, network_ids: &[Uuid]) -> Result<Vec<Uuid>, SubscriptionError> {
        toasty::sql::query(
            "select distinct network_id from subscription.payment_proof \
             where status = 'PENDING' and network_id = any(string_to_array($1, ',')::uuid[])",
        )
        .bind(id_list(network_ids))
        .column_types([Type::Uuid])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer los comprobantes"))?
        .into_iter()
        .map(|row| Ok(Row::new(row).required()?))
        .collect()
    }

    async fn content(&self, id: &Uuid) -> Result<Vec<u8>, SubscriptionError> {
        toasty::sql::query("select content from subscription.payment_proof where id = $1")
            .bind(*id)
            .column_types([Type::Bytes])
            .exec(&mut self.db.clone())
            .await
            .map_err(db_error("Error al leer el comprobante"))?
            .pop()
            .ok_or(SubscriptionError::ProofNotFound)
            .and_then(|row| Ok(Row::new(row).required()?))
    }

    async fn insert(
        &self,
        proof: &PaymentProof,
        content: &[u8],
        uploaded_by: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError> {
        let failed = "Error al guardar el comprobante";
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(db_error(failed))?;
        toasty::sql::statement(
            "insert into subscription.payment_proof \
                 (id, network_id, file_name, content_type, content, uploaded_by) \
             values ($1, $2, $3, $4, $5, $6)",
        )
        .bind(proof.id)
        .bind(proof.network_id)
        .bind(proof.file_name.clone())
        .bind(proof.content_type.clone())
        .bind(content.to_vec())
        .bind(*uploaded_by)
        .exec(&mut transaction)
        .await
        .map_err(db_error(failed))?;
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(db_error(failed))
    }

    async fn approve(
        &self,
        id: &Uuid,
        payment: &Payment,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError> {
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(db_error(REVIEW))?;
        insert_payment(&mut transaction, payment).await?;
        // Si otro operador ya lo revisó no se actualiza nada y la transacción se deshace.
        let updated = toasty::sql::statement(
            "update subscription.payment_proof \
             set status = 'APPROVED', reviewed_by = $2, reviewed_at = now(), payment_id = $3 \
             where id = $1 and status = 'PENDING'",
        )
        .bind(*id)
        .bind(payment.registered_by)
        .bind(payment.id)
        .exec(&mut transaction)
        .await
        .map_err(db_error(REVIEW))?;
        if updated != 1 {
            return Err(SubscriptionError::ProofAlreadyReviewed);
        }
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(db_error(REVIEW))
    }

    async fn reject(
        &self,
        id: &Uuid,
        operator_id: &Uuid,
        reason: &str,
        now: Instant,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError> {
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(db_error(REVIEW))?;
        let updated = toasty::sql::statement(
            "update subscription.payment_proof \
             set status = 'REJECTED', reviewed_by = $2, reviewed_at = $3, reject_reason = $4 \
             where id = $1 and status = 'PENDING'",
        )
        .bind(*id)
        .bind(*operator_id)
        .bind(now)
        .bind(reason.to_string())
        .exec(&mut transaction)
        .await
        .map_err(db_error(REVIEW))?;
        if updated != 1 {
            return Err(SubscriptionError::ProofAlreadyReviewed);
        }
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(db_error(REVIEW))
    }
}
