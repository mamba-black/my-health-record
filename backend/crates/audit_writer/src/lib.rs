//! Escritura de la auditoría de la plataforma, común a los contextos.
//!
//! Cada contexto abre su propia conexión, así que registra el evento dentro de la
//! transacción de su cambio con la función SQL `platform.record_audit` (V15).

mod row;

pub use row::Row;

use app_core::domain::audit::{AuditEvent, AuditValues};
use app_core::domain::error::ClickCareError;
use toasty::db::Executor;
use toasty::stmt::Type;
use tracing::error;

/// Opcional como texto: el SQL lo convierte con `nullif($n, '')::tipo`, porque el driver
/// no sabe codificar un `NULL` sin tipo.
pub fn optional_text(value: Option<impl ToString>) -> String {
    value.map(|value| value.to_string()).unwrap_or_default()
}

fn json(values: &AuditValues) -> Result<String, ClickCareError> {
    if values.is_empty() {
        return Ok(String::new());
    }
    serde_json::to_string(values)
        .map_err(|error| ClickCareError::generic(format!("Evento de auditoría inválido ({error})")))
}

/// Inserta el evento con el `executor` de la transacción del cambio.
pub async fn record_audit(
    executor: &mut dyn Executor,
    event: &AuditEvent,
) -> Result<(), ClickCareError> {
    toasty::sql::query(
        "select platform.record_audit($1, $2, nullif($3, '')::uuid, $4, nullif($5, '')::uuid, \
           nullif($6, '')::uuid, nullif($7, ''), nullif($8, '')::jsonb, nullif($9, '')::jsonb)",
    )
    .bind(event.id)
    .bind(event.actor.code().to_string())
    .bind(optional_text(event.actor.id()))
    .bind(event.operation.to_string())
    .bind(optional_text(event.network_id))
    .bind(optional_text(event.organization_id))
    .bind(optional_text(event.reason.as_ref()))
    .bind(json(&event.before)?)
    .bind(json(&event.after)?)
    .column_types([Type::Uuid])
    .exec(executor)
    .await
    .map_err(|error| {
        error!("Error al registrar la auditoría: {error}");
        ClickCareError::generic(format!("Error al registrar la auditoría ({error})"))
    })?;
    Ok(())
}
