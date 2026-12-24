use crate::domain::calendar::Date;
use crate::domain::error::SubscriptionError;
use crate::domain::payment::{Payment, covered_through};
use crate::domain::plan::{Plan, PlanLimits, PlanSettings};
use crate::domain::stage::stage;
use app_core::domain::error::ClickCareError;
use app_core::domain::subscription::SubscriptionStage;
use uuid::Uuid;

/// Tope de médicos contratados, para detectar un error al escribir.
pub const MAX_CONTRACTED_PRACTITIONERS: u32 = 1_000;

/// Lo que contrata una red clínica. Cubre todas sus clínicas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkSubscription {
    pub network_id: Uuid,
    pub plan: Plan,
    pub contracted_practitioners: u32,
    /// Último día de servicio concedido sin pago (la transición de las redes que ya
    /// existían). Un plan pagado siempre lo tiene: así su etapa nunca es indefinida.
    pub courtesy_through: Option<Date>,
}

impl NetworkSubscription {
    pub fn limits(&self, settings: &PlanSettings) -> PlanLimits {
        settings.limits(self.contracted_practitioners)
    }

    /// Último día cubierto por la cortesía y los pagos vigentes.
    pub fn covered_through(&self, payments: &[Payment], today: Date) -> Option<Date> {
        covered_through(self.courtesy_through, payments, today)
    }

    pub fn stage(&self, payments: &[Payment], today: Date) -> SubscriptionStage {
        stage(self.plan, self.covered_through(payments, today), today)
    }

    /// Suscripción con el plan nuevo.
    ///
    /// Al pasar de Gratis a un plan pagado, la cortesía termina ayer: la red empieza en
    /// gracia hoy, en vez de caer de baja por una cobertura antigua.
    pub fn change_plan(
        &self,
        plan: Plan,
        contracted_practitioners: u32,
        today: Date,
    ) -> Result<Self, SubscriptionError> {
        if !plan.is_assignable() {
            return Err(SubscriptionError::PlanNotAvailable);
        }
        if !(1..=MAX_CONTRACTED_PRACTITIONERS).contains(&contracted_practitioners) {
            return Err(SubscriptionError::InvalidPractitioners(
                MAX_CONTRACTED_PRACTITIONERS,
            ));
        }
        let courtesy_through = if self.plan == Plan::Free && plan != Plan::Free {
            let yesterday = today.yesterday().map_err(|error| {
                ClickCareError::generic(format!("Fecha fuera de rango ({error})"))
            })?;
            Some(yesterday)
        } else {
            self.courtesy_through
        };
        Ok(Self {
            network_id: self.network_id,
            plan,
            contracted_practitioners,
            courtesy_through,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn date(text: &str) -> Date {
        text.parse().expect("fecha")
    }

    fn subscription(plan: Plan, courtesy: Option<&str>) -> NetworkSubscription {
        NetworkSubscription {
            network_id: Uuid::now_v7(),
            plan,
            contracted_practitioners: 1,
            courtesy_through: courtesy.map(date),
        }
    }

    #[rstest]
    #[case::sin_cortesia(None)]
    #[case::cortesia_antigua(Some("2025-01-31"))]
    fn de_gratis_a_agenda_empieza_en_gracia(#[case] courtesy: Option<&str>) {
        let today = date("2026-12-24");
        let changed = subscription(Plan::Free, courtesy)
            .change_plan(Plan::Agenda, 3, today)
            .expect("cambio");
        assert_eq!(changed.courtesy_through, Some(date("2026-12-23")));
        assert_eq!(changed.stage(&[], today), SubscriptionStage::Grace);
    }

    #[test]
    fn cambiar_solo_los_medicos_conserva_la_cobertura() {
        let changed = subscription(Plan::Agenda, Some("2027-03-01"))
            .change_plan(Plan::Agenda, 5, date("2026-12-24"))
            .expect("cambio");
        assert_eq!(changed.courtesy_through, Some(date("2027-03-01")));
        assert_eq!(changed.contracted_practitioners, 5);
    }

    #[test]
    fn rechaza_el_plan_clinica_y_cantidades_invalidas() {
        let free = subscription(Plan::Free, None);
        let today = date("2026-12-24");
        assert!(matches!(
            free.change_plan(Plan::Clinic, 1, today),
            Err(SubscriptionError::PlanNotAvailable)
        ));
        for count in [0, MAX_CONTRACTED_PRACTITIONERS + 1] {
            assert!(matches!(
                free.change_plan(Plan::Agenda, count, today),
                Err(SubscriptionError::InvalidPractitioners(_))
            ));
        }
    }
}
