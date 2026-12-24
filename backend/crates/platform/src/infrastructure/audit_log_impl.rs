use crate::domain::audit::{AuditEntry, AuditFilter};
use crate::domain::error::PlatformError;
use crate::domain::repository::AuditLog;
use crate::infrastructure::db_error;
use app_core::domain::audit::AuditEvent;
use app_core::domain::error::ClickCareError;
use async_trait::async_trait;
use audit_writer::{optional_text, record_audit};
use toasty::Db;
use toasty::stmt::{Type, Value};
use uuid::Uuid;

fn conversion(error: &dyn std::fmt::Display) -> PlatformError {
    PlatformError::Unknown(ClickCareError::generic(format!(
        "Evento de auditoría con un valor inesperado ({error})"
    )))
}

pub(crate) struct AuditLogImpl {
    pub(crate) db: Db,
}

#[async_trait]
impl AuditLog for AuditLogImpl {
    async fn record(&self, event: &AuditEvent) -> Result<(), PlatformError> {
        Ok(record_audit(&mut self.db.clone(), event).await?)
    }

    async fn list(&self, filter: &AuditFilter) -> Result<Vec<AuditEntry>, PlatformError> {
        // SQL crudo por necesidad: filtros opcionales y columnas JSONB. Los ids son
        // UUIDv7, así que su orden es el de creación.
        toasty::sql::query(
            "select e.id, e.created_at, e.actor_type, coalesce(e.actor_id::text, ''), \
                    coalesce(o.email, ''), e.operation, coalesce(e.network_id::text, ''), \
                    coalesce(e.organization_id::text, ''), coalesce(e.reason, ''), \
                    coalesce(e.before::text, '{}'), coalesce(e.after::text, '{}') \
             from platform.audit_event e \
             left join platform.operator o on e.actor_type = 'OPERATOR' and o.id = e.actor_id \
             where ($1 = '' or e.organization_id = nullif($1, '')::uuid) \
               and ($2 = '' or e.network_id = nullif($2, '')::uuid) \
               and ($3 = '' or (e.actor_type = 'OPERATOR' and e.actor_id = nullif($3, '')::uuid)) \
               and ($4 = '' or e.created_at >= nullif($4, '')::timestamptz) \
               and ($5 = '' or e.created_at < nullif($5, '')::timestamptz) \
               and ($6 = '' or e.id < nullif($6, '')::uuid) \
             order by e.id desc \
             limit $7",
        )
        .bind(optional_text(filter.organization_id))
        .bind(optional_text(filter.network_id))
        .bind(optional_text(filter.operator_id))
        .bind(optional_text(filter.from))
        .bind(optional_text(filter.until))
        .bind(optional_text(filter.before_id))
        .bind(i64::from(filter.page_size()))
        .column_types([
            Type::Uuid,
            Type::Timestamp,
            Type::String,
            Type::String,
            Type::String,
            Type::String,
            Type::String,
            Type::String,
            Type::String,
            Type::String,
            Type::String,
        ])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al consultar la auditoría"))?
        .into_iter()
        .map(entry)
        .collect()
    }
}

fn entry(row: Value) -> Result<AuditEntry, PlatformError> {
    let mut columns = row.into_record().fields.into_iter();
    let mut next = || {
        columns
            .next()
            .ok_or_else(|| conversion(&"falta una columna"))
    };
    let id = Uuid::try_from(next()?).map_err(|error| conversion(&error))?;
    let at = jiff::Timestamp::try_from(next()?).map_err(|error| conversion(&error))?;
    let mut string = || String::try_from(next()?).map_err(|error| conversion(&error));
    let optional = |text: String| (!text.is_empty()).then_some(text);
    let optional_id = |text: String| {
        optional(text)
            .map(|text| Uuid::parse_str(&text).map_err(|error| conversion(&error)))
            .transpose()
    };
    let values = |text: String| serde_json::from_str(&text).map_err(|error| conversion(&error));
    Ok(AuditEntry {
        id,
        at,
        actor_type: string()?,
        actor_id: optional_id(string()?)?,
        actor_email: optional(string()?),
        operation: string()?,
        network_id: optional_id(string()?)?,
        organization_id: optional_id(string()?)?,
        reason: optional(string()?),
        before: values(string()?)?,
        after: values(string()?)?,
    })
}
