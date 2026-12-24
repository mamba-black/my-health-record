use crate::domain::error::SubscriptionError;
use crate::domain::payment::{Payment, PaymentMethod, PaymentVoid};
use crate::domain::repository::PaymentRepository;
use crate::infrastructure::{db_error, id_list, invalid_row};
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use audit_writer::{Row, record_audit};
use toasty::Db;
use toasty::stmt::{Type, Value};
use uuid::Uuid;

/// Índice único de medio y referencia entre pagos vigentes (V14).
const UNIQUE_REFERENCE: &str = "uq_payment_method_reference";

/// Columnas que lee [`payment`], en su orden.
const COLUMNS: &str = "id, network_id, amount_cents, method, reference, paid_on, period_start, \
                       period_end, registered_by, voided_at, voided_by, void_reason";

fn payment(row: Value) -> Result<Payment, SubscriptionError> {
    let mut row = Row::new(row);
    let id = row.required()?;
    let network_id = row.required()?;
    let amount_cents = row.required()?;
    let method: String = row.required()?;
    Ok(Payment {
        id,
        network_id,
        amount_cents,
        method: PaymentMethod::from_code(&method)
            .ok_or_else(|| invalid_row(format!("Medio de pago desconocido: {method}")))?,
        reference: row.required()?,
        paid_on: row.required()?,
        period_start: row.required()?,
        period_end: row.required()?,
        registered_by: row.required()?,
        voided: match (row.optional()?, row.optional()?, row.optional()?) {
            (Some(at), Some(by), Some(reason)) => Some(PaymentVoid { at, by, reason }),
            _ => None,
        },
    })
}

/// Inserta el pago dentro de la transacción de quien llama.
pub(crate) async fn insert_payment(
    transaction: &mut toasty::Transaction<'_>,
    payment: &Payment,
) -> Result<(), SubscriptionError> {
    toasty::sql::statement(
        "insert into subscription.payment (id, network_id, amount_cents, method, reference, \
           paid_on, period_start, period_end, registered_by) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(payment.id)
    .bind(payment.network_id)
    .bind(payment.amount_cents)
    .bind(payment.method.code().to_string())
    .bind(payment.reference.clone())
    .bind(payment.paid_on)
    .bind(payment.period_start)
    .bind(payment.period_end)
    .bind(payment.registered_by)
    .exec(transaction)
    .await
    .map_err(|error| {
        if error.to_string().contains(UNIQUE_REFERENCE) {
            SubscriptionError::DuplicateReference
        } else {
            db_error("Error al registrar el pago")(error)
        }
    })?;
    Ok(())
}

/// Tabla `subscription.payment`.
pub(crate) struct PaymentRepositoryImpl {
    pub(crate) db: Db,
}

impl PaymentRepositoryImpl {
    /// Pagos que cumplen `condition` sobre `$1`, del más reciente al más antiguo.
    async fn select(
        &self,
        condition: &'static str,
        value: impl Into<Value>,
    ) -> Result<Vec<Payment>, SubscriptionError> {
        toasty::sql::query(format!(
            "select {COLUMNS} from subscription.payment where {condition} order by id desc"
        ))
        .bind(value)
        .column_types([
            Type::Uuid,
            Type::Uuid,
            Type::I64,
            Type::String,
            Type::String,
            Type::Date,
            Type::Date,
            Type::Date,
            Type::Uuid,
            Type::Timestamp,
            Type::Uuid,
            Type::String,
        ])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer los pagos"))?
        .into_iter()
        .map(payment)
        .collect()
    }
}

#[async_trait]
impl PaymentRepository for PaymentRepositoryImpl {
    async fn receipt_number(&self, id: &Uuid) -> Result<i64, SubscriptionError> {
        toasty::sql::query("select receipt_number from subscription.payment where id = $1")
            .bind(*id)
            .column_types([Type::I64])
            .exec(&mut self.db.clone())
            .await
            .map_err(db_error("Error al leer el número de constancia"))?
            .pop()
            .ok_or(SubscriptionError::PaymentNotFound)
            .and_then(|row| Ok(Row::new(row).required()?))
    }

    async fn insert(&self, payment: &Payment, event: &AuditEvent) -> Result<(), SubscriptionError> {
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir el cambio del pago"))?;
        insert_payment(&mut transaction, payment).await?;
        record_audit(&mut transaction, event).await?;
        transaction
            .commit()
            .await
            .map_err(db_error("Error al confirmar el cambio del pago"))
    }

    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Payment>, SubscriptionError> {
        Ok(self.select("id = $1", *id).await?.pop())
    }

    async fn list_by_networks(
        &self,
        network_ids: &[Uuid],
    ) -> Result<Vec<Payment>, SubscriptionError> {
        if network_ids.is_empty() {
            return Ok(Vec::new());
        }
        self.select(
            "network_id = any(string_to_array($1, ',')::uuid[])",
            id_list(network_ids),
        )
        .await
    }

    async fn save_void(
        &self,
        payment: &Payment,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError> {
        let Some(voided) = &payment.voided else {
            return Err(invalid_row("El pago no está anulado".to_string()));
        };
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir el cambio del pago"))?;
        // Las filas afectadas dicen si otra petición lo anuló antes.
        let updated = toasty::sql::statement(
            "update subscription.payment \
             set voided_at = $2, voided_by = $3, void_reason = $4 \
             where id = $1 and voided_at is null",
        )
        .bind(payment.id)
        .bind(voided.at)
        .bind(voided.by)
        .bind(voided.reason.clone())
        .exec(&mut transaction)
        .await
        .map_err(db_error("Error al anular el pago"))?;
        if updated == 0 {
            return Err(SubscriptionError::AlreadyVoided);
        }
        record_audit(&mut transaction, event).await?;
        transaction
            .commit()
            .await
            .map_err(db_error("Error al confirmar el cambio del pago"))
    }
}
