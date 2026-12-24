use crate::domain::calendar::Date;
use crate::domain::calendar::Instant;
use crate::domain::error::SubscriptionError;
use crate::domain::network_subscription::NetworkSubscription;
use crate::domain::notice::NoticeKind;
use crate::domain::payment::Payment;
use crate::domain::plan::PlanSettings;
use crate::domain::plan_request::PlanRequest;
use crate::domain::proof::PaymentProof;
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use uuid::Uuid;

#[async_trait]
pub trait SubscriptionRepository: Send + Sync {
    /// Límites guardados; los planes sin fila usan los del código.
    async fn plan_settings(&self) -> Result<Vec<PlanSettings>, SubscriptionError>;

    /// Citas creadas en el mes en curso (Lima) y médicos activos de la red.
    async fn usage(&self, network_id: &Uuid) -> Result<(u32, u32), SubscriptionError>;

    async fn save_plan_settings(
        &self,
        settings: &PlanSettings,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;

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

/// Comprobantes que suben las clínicas. Cada cambio se guarda con su evento.
#[async_trait]
pub trait PaymentProofRepository: Send + Sync {
    /// Los 24 más recientes de la red, sin contenido.
    async fn list(&self, network_id: &Uuid) -> Result<Vec<PaymentProof>, SubscriptionError>;

    async fn pending_networks(&self, network_ids: &[Uuid]) -> Result<Vec<Uuid>, SubscriptionError>;

    async fn content(&self, id: &Uuid) -> Result<Vec<u8>, SubscriptionError>;

    async fn insert(
        &self,
        proof: &PaymentProof,
        content: &[u8],
        uploaded_by: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;

    /// Registra el pago y aprueba el comprobante, si seguía pendiente.
    async fn approve(
        &self,
        id: &Uuid,
        payment: &Payment,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;

    async fn reject(
        &self,
        id: &Uuid,
        operator_id: &Uuid,
        reason: &str,
        now: Instant,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;
}

/// Tabla `subscription.notice`: qué avisos ya salieron.
#[async_trait]
pub trait NoticeRepository: Send + Sync {
    /// Redes en plan pagado con su dueño activo.
    async fn paid_network_owners(&self) -> Result<Vec<(Uuid, Uuid)>, SubscriptionError>;

    /// Anota el aviso y dice si falta enviarlo.
    async fn pending(
        &self,
        network_id: &Uuid,
        covered_through: Date,
        kind: NoticeKind,
    ) -> Result<bool, SubscriptionError>;

    async fn mark_sent(
        &self,
        network_id: &Uuid,
        covered_through: Date,
        kind: NoticeKind,
    ) -> Result<(), SubscriptionError>;
}

/// Tabla `subscription.plan_request`.
#[async_trait]
pub trait PlanRequestRepository: Send + Sync {
    /// El pedido por revisar, o el último si fue rechazado.
    async fn latest(&self, network_id: &Uuid) -> Result<Option<PlanRequest>, SubscriptionError>;

    /// Guarda el pedido en lugar del que estuviera por revisar, con su evento.
    async fn insert(
        &self,
        request: &PlanRequest,
        requested_by: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;

    /// Cierra un pedido por revisar. Falla si otro operador ya lo cerró.
    async fn close(
        &self,
        id: &Uuid,
        operator_id: &Uuid,
        reject_reason: Option<&str>,
        event: &AuditEvent,
    ) -> Result<(), SubscriptionError>;

    async fn pending_networks(&self, network_ids: &[Uuid]) -> Result<Vec<Uuid>, SubscriptionError>;
}
