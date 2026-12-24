//! Cambio de plan que pide el dueño: se aplica cuando un operador lo aprueba.

use crate::application::subscription_usecase::{PlanChange, SubscriptionUseCases, operation};
use crate::domain::calendar::{Instant, lima_date};
use crate::domain::error::SubscriptionError;
use crate::domain::plan::Plan;
use crate::domain::plan_request::{PlanRequest, PlanRequestStatus};
use app_core::domain::audit::{AuditActor, AuditEvent};
use uuid::Uuid;

impl SubscriptionUseCases {
    pub async fn request_plan(
        &self,
        owner: Uuid,
        network_id: Uuid,
        plan: Plan,
        contracted_practitioners: u32,
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        let current = self.overview(&network_id, now).await?.subscription;
        if current.plan == plan && current.contracted_practitioners == contracted_practitioners {
            return Err(SubscriptionError::SamePlan);
        }
        // Las mismas reglas que al aplicarlo, sin guardar nada.
        current.change_plan(plan, contracted_practitioners, lima_date(now))?;
        let request = PlanRequest {
            id: Uuid::now_v7(),
            network_id,
            plan,
            contracted_practitioners,
            status: PlanRequestStatus::Pending,
            reject_reason: None,
        };
        let mut event = AuditEvent::new(AuditActor::Owner(owner), operation::PLAN_REQUESTED)
            .with_after("plan", plan.code())
            .with_after(
                "contracted_practitioners",
                contracted_practitioners.to_string(),
            );
        event.network_id = Some(network_id);
        self.plan_requests.insert(&request, &owner, &event).await
    }

    /// Sin motivo de rechazo, se aplica el cambio pedido.
    pub async fn review_plan_request(
        &self,
        operator_id: Uuid,
        network_id: Uuid,
        reject_reason: Option<&str>,
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        let request = self
            .plan_requests
            .latest(&network_id)
            .await?
            .filter(|request| request.status == PlanRequestStatus::Pending)
            .ok_or(SubscriptionError::Conflict)?;
        let operation = match reject_reason {
            Some(_) => operation::PLAN_REQUEST_REJECTED,
            None => operation::PLAN_REQUEST_APPROVED,
        };
        let mut event = AuditEvent::new(AuditActor::Operator(operator_id), operation)
            .with_after("plan", request.plan.code());
        event.network_id = Some(network_id);
        event.reason = reject_reason.map(str::to_string);
        if reject_reason.is_none() {
            let change = PlanChange {
                network_id,
                plan: request.plan,
                contracted_practitioners: request.contracted_practitioners,
                reason: "Pedido del dueño".to_string(),
            };
            self.change_plan(operator_id, &change, now).await?;
        }
        self.plan_requests
            .close(&request.id, &operator_id, reject_reason, &event)
            .await
    }

    /// Redes con un pedido de plan por revisar.
    pub async fn networks_with_plan_requests(
        &self,
        network_ids: &[Uuid],
    ) -> Result<Vec<Uuid>, SubscriptionError> {
        self.plan_requests.pending_networks(network_ids).await
    }
}
