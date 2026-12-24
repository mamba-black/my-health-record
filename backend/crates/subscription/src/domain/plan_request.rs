use crate::domain::plan::Plan;
use uuid::Uuid;

/// Estado del último pedido de una red que todavía interesa mostrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanRequestStatus {
    Pending,
    Rejected,
}

/// Cambio de plan pedido por el dueño.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRequest {
    pub id: Uuid,
    pub network_id: Uuid,
    pub plan: Plan,
    pub contracted_practitioners: u32,
    pub status: PlanRequestStatus,
    pub reject_reason: Option<String>,
}
