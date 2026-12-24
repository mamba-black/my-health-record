//! Vocabulario de la suscripción que comparten los contextos.
//!
//! El cálculo de la etapa y el catálogo de planes viven en `crates/subscription`.

use std::collections::HashMap;
use uuid::Uuid;

/// Etapa de pago de una red clínica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubscriptionStage {
    /// Al día.
    Current,
    /// En gracia: conserva todo lo que incluye su plan.
    Grace,
    /// Solo lectura.
    ReadOnly,
    /// De baja: solo entra el dueño. No se borra ningún dato.
    Terminated,
}

/// Lo que la regla de autorización sabe de la suscripción de una red.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubscriptionView {
    pub stage: SubscriptionStage,
    pub capabilities: &'static [Capability],
}

impl SubscriptionView {
    /// Al día y con todo incluido: para pruebas y para el modo que solo observa.
    pub const FULL: Self = Self {
        stage: SubscriptionStage::Current,
        capabilities: &[Capability::Scheduling, Capability::ClinicalRecords],
    };
}

/// Suscripciones que puede tocar quien llama: la de la red de cada clínica donde tiene
/// membresía y la de la red de su cuenta, donde reserva como paciente.
#[derive(Debug, Clone, Default)]
pub struct Subscriptions {
    pub account: Option<SubscriptionView>,
    /// Por clínica (`organization_id`).
    pub clinics: HashMap<Uuid, Option<SubscriptionView>>,
}

impl Subscriptions {
    pub fn account_only(account: SubscriptionView) -> Self {
        Self {
            account: Some(account),
            clinics: HashMap::new(),
        }
    }

    /// La de la red de la clínica donde se actúa.
    pub fn of(&self, organization_id: Option<Uuid>) -> Option<SubscriptionView> {
        organization_id
            .and_then(|id| self.clinics.get(&id).copied())
            .unwrap_or(self.account)
    }
}

/// Capacidad que incluye un plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    Scheduling,
    ClinicalRecords,
}
