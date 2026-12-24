use crate::domain::audit::{AuditEntry, AuditFilter, operation};
use crate::domain::error::PlatformError;
use crate::domain::operator::Operator;
use crate::domain::repository::AuditLog;
use app_core::domain::audit::{AuditActor, AuditEvent};
use std::sync::Arc;

pub struct AuditUseCases {
    pub(crate) audit_log: Arc<dyn AuditLog>,
}

impl AuditUseCases {
    /// Consulta el registro. La propia consulta queda registrada antes de responder.
    pub async fn list(
        &self,
        operator: &Operator,
        filter: &AuditFilter,
    ) -> Result<Vec<AuditEntry>, PlatformError> {
        let entries = self.audit_log.list(filter).await?;
        let mut event = AuditEvent::new(AuditActor::Operator(operator.id), operation::AUDIT_LISTED);
        event.organization_id = filter.organization_id;
        event.network_id = filter.network_id;
        self.audit_log.record(&event).await?;
        Ok(entries)
    }
}
