use crate::domain::error::SubscriptionError;
use crate::domain::network_subscription::NetworkSubscription;
use crate::domain::payment::Payment;
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait SubscriptionRepository: Send + Sync {
    async fn find_by_networks(
        &self,
        network_ids: &[Uuid],
    ) -> Result<Vec<NetworkSubscription>, SubscriptionError>;

    /// Reemplaza `current` por `changed` y registra `event` en la misma transacción.
    /// Falla con [`SubscriptionError::Conflict`] si la suscripción ya no es `current`.
    async fn update(
        &self,
        current: &NetworkSubscription,
        changed: &NetworkSubscription,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;
}

#[async_trait]
pub trait PaymentRepository: Send + Sync {
    /// Número correlativo de la constancia del pago.
    async fn receipt_number(&self, id: &Uuid) -> Result<i64, SubscriptionError>;

    /// Guarda el pago y `event` juntos.
    /// Falla con [`SubscriptionError::DuplicateReference`] si otro pago vigente tiene
    /// el mismo medio y la misma referencia.
    async fn insert(&self, payment: &Payment, event: &AuditEvent) -> Result<(), SubscriptionError>;

    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Payment>, SubscriptionError>;

    /// Pagos de esas redes, también los anulados, del más reciente al más antiguo.
    async fn list_by_networks(
        &self,
        network_ids: &[Uuid],
    ) -> Result<Vec<Payment>, SubscriptionError>;

    /// Guarda la anulación de `payment` y `event` juntos. Falla con [`SubscriptionError::AlreadyVoided`]
    /// si otra petición lo anuló antes.
    async fn save_void(
        &self,
        payment: &Payment,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;
}
