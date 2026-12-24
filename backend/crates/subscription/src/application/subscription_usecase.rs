//! Planes y pagos que gestiona el operador. Cada cambio se audita en su transacción.

use crate::domain::calendar::{Date, Instant, lima_date};
use crate::domain::error::SubscriptionError;
use crate::domain::network_subscription::NetworkSubscription;
use crate::domain::payment::{NewPayment, Payment, PaymentMethod, next_month};
use crate::domain::plan::{Plan, PlanSettings, PlanUsage};
use crate::domain::plan_request::PlanRequest;
use crate::domain::repository::{
    PaymentProofRepository, PaymentRepository, PlanRequestRepository, SubscriptionRepository,
};
use app_core::domain::audit::{AuditActor, AuditEvent};
use app_core::domain::subscription::SubscriptionStage;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Operaciones que registra este contexto.
pub mod operation {
    pub const PLAN_CHANGED: &str = "PLAN_CHANGED";
    pub const PLAN_LIMITS_CHANGED: &str = "PLAN_LIMITS_CHANGED";
    pub const PAYMENT_REGISTERED: &str = "PAYMENT_REGISTERED";
    pub const PAYMENT_VOIDED: &str = "PAYMENT_VOIDED";
    pub const PROOF_UPLOADED: &str = "PAYMENT_PROOF_UPLOADED";
    pub const PROOF_REJECTED: &str = "PAYMENT_PROOF_REJECTED";
    pub const PLAN_REQUESTED: &str = "PLAN_REQUESTED";
    pub const PLAN_REQUEST_APPROVED: &str = "PLAN_REQUEST_APPROVED";
    pub const PLAN_REQUEST_REJECTED: &str = "PLAN_REQUEST_REJECTED";
}

/// Suscripción con su etapa de hoy y todos sus pagos, también los anulados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionOverview {
    pub subscription: NetworkSubscription,
    pub covered_through: Option<Date>,
    pub stage: SubscriptionStage,
    pub payments: Vec<Payment>,
    /// Solo en la consulta de una red.
    pub plan_request: Option<PlanRequest>,
}

impl SubscriptionOverview {
    fn new(subscription: NetworkSubscription, payments: Vec<Payment>, today: Date) -> Self {
        Self {
            covered_through: subscription.covered_through(&payments, today),
            stage: subscription.stage(&payments, today),
            subscription,
            plan_request: None,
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
    pub(crate) proofs: Arc<dyn PaymentProofRepository>,
    pub(crate) plan_requests: Arc<dyn PlanRequestRepository>,
}

impl SubscriptionUseCases {
    pub async fn overview(
        &self,
        network_id: &Uuid,
        now: Instant,
    ) -> Result<SubscriptionOverview, SubscriptionError> {
        let mut overview = self
            .overviews(std::slice::from_ref(network_id), now)
            .await?
            .remove(network_id)
            .ok_or(SubscriptionError::NetworkNotFound)?;
        overview.plan_request = self.plan_requests.latest(network_id).await?;
        Ok(overview)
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

    /// Consumo de la red frente a los límites de su plan.
    pub async fn usage(&self, network_id: &Uuid) -> Result<PlanUsage, SubscriptionError> {
        let subscription = self
            .subscriptions
            .find_by_networks(std::slice::from_ref(network_id))
            .await?
            .pop()
            .ok_or(SubscriptionError::NetworkNotFound)?;
        let settings = self
            .plan_settings()
            .await?
            .into_iter()
            .find(|settings| settings.plan == subscription.plan)
            .unwrap_or_else(|| PlanSettings::default_for(subscription.plan));
        let (appointments_used, active_practitioners) =
            self.subscriptions.usage(network_id).await?;
        Ok(PlanUsage {
            appointments_used,
            active_practitioners,
            limits: subscription.limits(&settings),
        })
    }

    /// Límites vigentes de todos los planes.
    pub async fn plan_settings(&self) -> Result<Vec<PlanSettings>, SubscriptionError> {
        let saved = self.subscriptions.plan_settings().await?;
        Ok([Plan::Free, Plan::Agenda, Plan::Clinic]
            .into_iter()
            .map(|plan| {
                saved
                    .iter()
                    .find(|settings| settings.plan == plan)
                    .copied()
                    .unwrap_or_else(|| PlanSettings::default_for(plan))
            })
            .collect())
    }

    pub async fn update_plan_settings(
        &self,
        operator_id: Uuid,
        settings: PlanSettings,
        reason: &str,
    ) -> Result<(), SubscriptionError> {
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(SubscriptionError::EmptyReason);
        }
        let settings = settings.validate()?;
        let number = |value: Option<u32>| value.map_or_else(String::new, |v| v.to_string());
        let mut event = AuditEvent::new(
            AuditActor::Operator(operator_id),
            operation::PLAN_LIMITS_CHANGED,
        )
        .with_after("plan", settings.plan.code())
        .with_after("max_practitioners", number(settings.max_practitioners))
        .with_after(
            "appointments_per_month",
            number(settings.appointments_per_month),
        );
        event.reason = Some(reason.to_string());
        self.subscriptions
            .save_plan_settings(&settings, &event)
            .await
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
        let event = self.registration_event(&payment, now).await?;
        self.payments.insert(&payment, &event).await
    }

    /// Evento del registro, con la cobertura antes y después.
    pub(crate) async fn registration_event(
        &self,
        payment: &Payment,
        now: Instant,
    ) -> Result<AuditEvent, SubscriptionError> {
        let current = self.overview(&payment.network_id, now).await?;
        let mut payments = current.payments;
        payments.push(payment.clone());
        let covered = current
            .subscription
            .covered_through(&payments, lima_date(now));
        Ok(payment_event(
            operation::PAYMENT_REGISTERED,
            payment.registered_by,
            payment,
        )
        .with_before("covered_through", text(current.covered_through))
        .with_after("covered_through", text(covered)))
    }

    /// Pago del mes siguiente a lo cubierto, pagado hoy.
    pub(crate) async fn next_month_payment(
        &self,
        operator_id: Uuid,
        network_id: Uuid,
        amount_cents: i64,
        method: PaymentMethod,
        reference: String,
        now: Instant,
    ) -> Result<NewPayment, SubscriptionError> {
        let current = self.overview(&network_id, now).await?;
        if current.subscription.plan == Plan::Free {
            return Err(SubscriptionError::FreePlan);
        }
        let today = lima_date(now);
        let (period_start, period_end) = next_month(current.covered_through, current.stage, today)?;
        Ok(NewPayment {
            network_id,
            amount_cents,
            method,
            reference,
            paid_on: today,
            period_start,
            period_end,
            registered_by: operator_id,
        })
    }

    /// Marca pagado el mes siguiente. Sin número de operación, la referencia se genera.
    pub async fn mark_month_paid(
        &self,
        operator_id: Uuid,
        network_id: Uuid,
        amount_cents: i64,
        method: PaymentMethod,
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        let reference = format!("MANUAL-{}", Uuid::now_v7().simple());
        let payment = self
            .next_month_payment(
                operator_id,
                network_id,
                amount_cents,
                method,
                reference,
                now,
            )
            .await?;
        self.register_payment(payment, now).await
    }

    /// Pago vigente de la red con el número de su constancia.
    pub async fn receipt(
        &self,
        network_id: &Uuid,
        payment_id: &Uuid,
        now: Instant,
    ) -> Result<(Payment, i64), SubscriptionError> {
        let payment = self
            .overview(network_id, now)
            .await?
            .payments
            .into_iter()
            .find(|payment| payment.id == *payment_id)
            .ok_or(SubscriptionError::PaymentNotFound)?;
        if payment.voided.is_some() {
            return Err(SubscriptionError::AlreadyVoided);
        }
        let number = self.payments.receipt_number(payment_id).await?;
        Ok((payment, number))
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
