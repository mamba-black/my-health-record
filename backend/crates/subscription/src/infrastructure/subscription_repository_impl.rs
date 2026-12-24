use crate::domain::error::SubscriptionError;
use crate::domain::network_subscription::NetworkSubscription;
use crate::domain::plan::Plan;
use crate::domain::repository::SubscriptionRepository;
use crate::infrastructure::{db_error, id_list, invalid_row};
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use audit_writer::{Row, optional_text, record_audit};
use toasty::Db;
use toasty::stmt::{Type, Value};
use uuid::Uuid;

fn subscription(row: Value) -> Result<NetworkSubscription, SubscriptionError> {
    let mut row = Row::new(row);
    let network_id = row.required()?;
    let plan: String = row.required()?;
    let contracted: i32 = row.required()?;
    Ok(NetworkSubscription {
        network_id,
        plan: Plan::from_code(&plan)
            .ok_or_else(|| invalid_row(format!("Plan desconocido: {plan}")))?,
        contracted_practitioners: u32::try_from(contracted)
            .map_err(|error| invalid_row(format!("Médicos contratados inválidos ({error})")))?,
        courtesy_through: row.optional()?,
    })
}

/// Tabla `subscription.network_subscription`. La fila la crea un trigger (V14) con cada
/// red, así que aquí nunca se inserta.
pub(crate) struct SubscriptionRepositoryImpl {
    pub(crate) db: Db,
}

#[async_trait]
impl SubscriptionRepository for SubscriptionRepositoryImpl {
    async fn find_by_networks(
        &self,
        network_ids: &[Uuid],
    ) -> Result<Vec<NetworkSubscription>, SubscriptionError> {
        if network_ids.is_empty() {
            return Ok(Vec::new());
        }
        toasty::sql::query(
            "select network_id, plan, contracted_practitioners, courtesy_through \
             from subscription.network_subscription \
             where network_id = any(string_to_array($1, ',')::uuid[])",
        )
        .bind(id_list(network_ids))
        .column_types([Type::Uuid, Type::String, Type::I32, Type::Date])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer las suscripciones"))?
        .into_iter()
        .map(subscription)
        .collect()
    }

    async fn update(
        &self,
        current: &NetworkSubscription,
        changed: &NetworkSubscription,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError> {
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir el cambio de plan"))?;
        // Las filas afectadas dicen si otro operador la cambió antes.
        let updated = toasty::sql::statement(
            "update subscription.network_subscription \
             set plan = $2, contracted_practitioners = $3, \
                 courtesy_through = nullif($4, '')::date, updated_at = now() \
             where network_id = $1 and plan = $5 and contracted_practitioners = $6 \
               and coalesce(courtesy_through::text, '') = $7",
        )
        .bind(changed.network_id)
        .bind(changed.plan.code().to_string())
        .bind(contracted(changed)?)
        .bind(optional_text(changed.courtesy_through))
        .bind(current.plan.code().to_string())
        .bind(contracted(current)?)
        .bind(optional_text(current.courtesy_through))
        .exec(&mut transaction)
        .await
        .map_err(db_error("Error al guardar la suscripción de la red"))?;
        if updated != 1 {
            return Err(SubscriptionError::Conflict);
        }
        record_audit(&mut transaction, event).await?;
        transaction
            .commit()
            .await
            .map_err(db_error("Error al confirmar el cambio de plan"))
    }
}

fn contracted(subscription: &NetworkSubscription) -> Result<i32, SubscriptionError> {
    i32::try_from(subscription.contracted_practitioners)
        .map_err(|error| invalid_row(format!("Demasiados médicos contratados ({error})")))
}
