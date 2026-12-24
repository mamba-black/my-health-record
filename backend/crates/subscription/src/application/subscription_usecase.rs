//! Planes y pagos que gestiona el operador. Cada cambio se audita en su transacción.

use crate::domain::calendar::{Date, Instant, lima_date};
use crate::domain::error::SubscriptionError;
use crate::domain::network_subscription::NetworkSubscription;
use crate::domain::payment::{NewPayment, Payment};
use crate::domain::plan::Plan;
use crate::domain::repository::{PaymentRepository, SubscriptionRepository};
use app_core::domain::audit::{AuditActor, AuditEvent};
use app_core::domain::subscription::SubscriptionStage;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Operaciones que registra este contexto.
pub mod operation {
    pub const PLAN_CHANGED: &str = "PLAN_CHANGED";
    pub const PAYMENT_REGISTERED: &str = "PAYMENT_REGISTERED";
    pub const PAYMENT_VOIDED: &str = "PAYMENT_VOIDED";
}

/// Suscripción con su etapa de hoy y todos sus pagos, también los anulados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionOverview {
    pub subscription: NetworkSubscription,
    pub covered_through: Option<Date>,
    pub stage: SubscriptionStage,
    pub payments: Vec<Payment>,
}

impl SubscriptionOverview {
    fn new(subscription: NetworkSubscription, payments: Vec<Payment>, today: Date) -> Self {
        Self {
            covered_through: subscription.covered_through(&payments, today),
            stage: subscription.stage(&payments, today),
            subscription,
            payments,
        }
    }
}

/// Cambio de plan que pide el operador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanChange {
    pub network_id: Uuid,
    pub plan: Plan,
    pub contracted_practitioners: u32,
    pub reason: String,
}

pub struct SubscriptionUseCases {
    pub(crate) subscriptions: Arc<dyn SubscriptionRepository>,
    pub(crate) payments: Arc<dyn PaymentRepository>,
}

impl SubscriptionUseCases {
    pub async fn overview(
        &self,
        network_id: &Uuid,
        now: Instant,
    ) -> Result<SubscriptionOverview, SubscriptionError> {
        self.overviews(std::slice::from_ref(network_id), now)
            .await?
            .remove(network_id)
            .ok_or(SubscriptionError::NetworkNotFound)
    }

    /// Suscripciones de varias redes, por red.
    pub async fn overviews(
        &self,
        network_ids: &[Uuid],
        now: Instant,
    ) -> Result<HashMap<Uuid, SubscriptionOverview>, SubscriptionError> {
        let mut payments: HashMap<Uuid, Vec<Payment>> = HashMap::new();
        for payment in self.payments.list_by_networks(network_ids).await? {
            payments
                .entry(payment.network_id)
                .or_default()
                .push(payment);
        }
        Ok(self
            .subscriptions
            .find_by_networks(network_ids)
            .await?
            .into_iter()
            .map(|subscription| {
                let network_id = subscription.network_id;
                let payments = payments.remove(&network_id).unwrap_or_default();
                (
                    network_id,
                    SubscriptionOverview::new(subscription, payments, lima_date(now)),
                )
            })
            .collect())
    }

    /// Cambia el plan y los médicos contratados. No suspende a nadie ni borra datos.
    pub async fn change_plan(
        &self,
        operator_id: Uuid,
        change: &PlanChange,
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        let reason = change.reason.trim();
        if reason.is_empty() {
            return Err(SubscriptionError::EmptyReason);
        }
        let current = self.overview(&change.network_id, now).await?.subscription;
        let changed =
            current.change_plan(change.plan, change.contracted_practitioners, lima_date(now))?;
        let mut event = event(operator_id, operation::PLAN_CHANGED, &change.network_id)
            .with_before("plan", current.plan.code())
            .with_after("plan", changed.plan.code())
            .with_before(
                "contracted_practitioners",
                current.contracted_practitioners.to_string(),
            )
            .with_after(
                "contracted_practitioners",
                changed.contracted_practitioners.to_string(),
            )
            .with_before("courtesy_through", text(current.courtesy_through))
            .with_after("courtesy_through", text(changed.courtesy_through));
        event.reason = Some(reason.to_string());
        self.subscriptions.update(&current, &changed, &event).await
    }

    pub async fn register_payment(
        &self,
        new: NewPayment,
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        let payment = Payment::register(new)?;
        let current = self.overview(&payment.network_id, now).await?;
        let mut payments = current.payments;
        payments.push(payment.clone());
        let covered = current
            .subscription
            .covered_through(&payments, lima_date(now));
        let event = payment_event(
            operation::PAYMENT_REGISTERED,
            payment.registered_by,
            &payment,
        )
        .with_before("covered_through", text(current.covered_through))
        .with_after("covered_through", text(covered));
        self.payments.insert(&payment, &event).await
    }

    /// Anula un pago y devuelve su red. Sigue visible, pero deja de cubrir su periodo.
    pub async fn void_payment(
        &self,
        operator_id: Uuid,
        payment_id: &Uuid,
        reason: &str,
        now: Instant,
    ) -> Result<Uuid, SubscriptionError> {
        let mut payment = self
            .payments
            .find_by_id(payment_id)
            .await?
            .ok_or(SubscriptionError::PaymentNotFound)?;
        payment.void(operator_id, reason, now)?;
        let current = self.overview(&payment.network_id, now).await?;
        let mut payments = current.payments;
        payments.retain(|other| other.id != payment.id);
        let covered = current
            .subscription
            .covered_through(&payments, lima_date(now));
        let mut event = payment_event(operation::PAYMENT_VOIDED, operator_id, &payment)
            .with_before("covered_through", text(current.covered_through))
            .with_after("covered_through", text(covered));
        event.reason = payment.voided.as_ref().map(|voided| voided.reason.clone());
        self.payments.save_void(&payment, &event).await?;
        Ok(payment.network_id)
    }
}

fn event(operator_id: Uuid, operation: &'static str, network_id: &Uuid) -> AuditEvent {
    let mut event = AuditEvent::new(AuditActor::Operator(operator_id), operation);
    event.network_id = Some(*network_id);
    event
}

fn payment_event(operation: &'static str, operator_id: Uuid, payment: &Payment) -> AuditEvent {
    event(operator_id, operation, &payment.network_id)
        .with_after("payment_id", payment.id.to_string())
        .with_after("amount_cents", payment.amount_cents.to_string())
        .with_after("method", payment.method.code())
        .with_after("reference", payment.reference.clone())
        .with_after("period_start", payment.period_start.to_string())
        .with_after("period_end", payment.period_end.to_string())
}

fn text(date: Option<Date>) -> String {
    date.map(|date| date.to_string()).unwrap_or_default()
}
