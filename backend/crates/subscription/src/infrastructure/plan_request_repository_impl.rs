use crate::domain::error::SubscriptionError;
use crate::domain::plan::Plan;
use crate::domain::plan_request::{PlanRequest, PlanRequestStatus};
use crate::domain::repository::PlanRequestRepository;
use crate::infrastructure::{db_error, id_list, invalid_row};
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use audit_writer::{Row, optional_text, record_audit};
use toasty::Db;
use toasty::stmt::Type;
use uuid::Uuid;

const FAILED: &str = "Error al guardar el pedido de plan";

pub(crate) struct PlanRequestRepositoryImpl {
    pub(crate) db: Db,
}

#[async_trait]
impl PlanRequestRepository for PlanRequestRepositoryImpl {
    async fn latest(&self, network_id: &Uuid) -> Result<Option<PlanRequest>, SubscriptionError> {
        let row = toasty::sql::query(
            "select id, plan, contracted_practitioners, status, reject_reason \
             from subscription.plan_request where network_id = $1 and status <> 'REPLACED' \
             order by id desc limit 1",
        )
        .bind(*network_id)
        .column_types([
            Type::Uuid,
            Type::String,
            Type::I32,
            Type::String,
            Type::String,
        ])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer el pedido de plan"))?
        .pop();
        let Some(row) = row else {
            return Ok(None);
        };
        let mut row = Row::new(row);
        let id = row.required()?;
        let plan: String = row.required()?;
        let contracted: i32 = row.required()?;
        let status: String = row.required()?;
        let status = match status.as_str() {
            "PENDING" => PlanRequestStatus::Pending,
            "REJECTED" => PlanRequestStatus::Rejected,
            _ => return Ok(None),
        };
        Ok(Some(PlanRequest {
            id,
            network_id: *network_id,
            plan: Plan::from_code(&plan)
                .ok_or_else(|| invalid_row(format!("Plan desconocido: {plan}")))?,
            contracted_practitioners: u32::try_from(contracted)
                .map_err(|error| invalid_row(format!("Médicos inválidos ({error})")))?,
            status,
            reject_reason: row.optional()?,
        }))
    }

    async fn insert(
        &self,
        request: &PlanRequest,
        requested_by: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError> {
        let contracted = i32::try_from(request.contracted_practitioners)
            .map_err(|error| invalid_row(format!("Médicos inválidos ({error})")))?;
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(db_error(FAILED))?;
        toasty::sql::statement(
            "update subscription.plan_request set status = 'REPLACED' \
             where network_id = $1 and status = 'PENDING'",
        )
        .bind(request.network_id)
        .exec(&mut transaction)
        .await
        .map_err(db_error(FAILED))?;
        toasty::sql::statement(
            "insert into subscription.plan_request \
             (id, network_id, plan, contracted_practitioners, requested_by) \
             values ($1, $2, $3, $4, $5)",
        )
        .bind(request.id)
        .bind(request.network_id)
        .bind(request.plan.code().to_string())
        .bind(contracted)
        .bind(*requested_by)
        .exec(&mut transaction)
        .await
        .map_err(db_error(FAILED))?;
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(db_error(FAILED))
    }

    async fn close(
        &self,
        id: &Uuid,
        operator_id: &Uuid,
        reject_reason: Option<&str>,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError> {
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(db_error(FAILED))?;
        let updated = toasty::sql::statement(
            "update subscription.plan_request \
             set status = case when $3 = '' then 'APPROVED' else 'REJECTED' end, \
                 reject_reason = nullif($3, ''), reviewed_by = $2, reviewed_at = now() \
             where id = $1 and status = 'PENDING'",
        )
        .bind(*id)
        .bind(*operator_id)
        .bind(optional_text(reject_reason))
        .exec(&mut transaction)
        .await
        .map_err(db_error(FAILED))?;
        if updated != 1 {
            return Err(SubscriptionError::Conflict);
        }
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(db_error(FAILED))
    }

    async fn pending_networks(&self, network_ids: &[Uuid]) -> Result<Vec<Uuid>, SubscriptionError> {
        if network_ids.is_empty() {
            return Ok(Vec::new());
        }
        toasty::sql::query(
            "select network_id from subscription.plan_request \
             where status = 'PENDING' and network_id = any(string_to_array($1, ',')::uuid[])",
        )
        .bind(id_list(network_ids))
        .column_types([Type::Uuid])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer los pedidos de plan"))?
        .into_iter()
        .map(|row| Ok(Row::new(row).required()?))
        .collect()
    }
}
