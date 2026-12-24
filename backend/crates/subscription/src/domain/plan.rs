//! Catálogo de planes. Vive en código: cambiar un tope es un despliegue, a cambio de
//! tener capacidades y límites exhaustivos y con pruebas.

use app_core::domain::subscription::Capability;

/// Plan que contrata una red clínica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Plan {
    Free,
    Agenda,
    Clinic,
}

/// Límites de un plan. `None`: sin tope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanLimits {
    /// Médicos activos distintos en toda la red.
    pub active_practitioners: u32,
    /// Citas creadas en el mes calendario de Lima.
    pub appointments_per_month: Option<u32>,
}

impl Plan {
    pub fn code(self) -> &'static str {
        match self {
            Plan::Free => "FREE",
            Plan::Agenda => "AGENDA",
            Plan::Clinic => "CLINIC",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "FREE" => Some(Plan::Free),
            "AGENDA" => Some(Plan::Agenda),
            "CLINIC" => Some(Plan::Clinic),
            _ => None,
        }
    }

    pub fn capabilities(self) -> &'static [Capability] {
        match self {
            Plan::Free | Plan::Agenda => &[Capability::Scheduling],
            Plan::Clinic => &[Capability::Scheduling, Capability::ClinicalRecords],
        }
    }

    /// Límites del plan. El plan Gratis ignora los médicos contratados.
    pub fn limits(self, contracted_practitioners: u32) -> PlanLimits {
        match self {
            Plan::Free => PlanLimits {
                active_practitioners: 1,
                appointments_per_month: Some(50),
            },
            Plan::Agenda | Plan::Clinic => PlanLimits {
                active_practitioners: contracted_practitioners,
                appointments_per_month: None,
            },
        }
    }

    /// El plan Clínica no se asigna hasta que exista la historia clínica.
    pub fn is_assignable(self) -> bool {
        match self {
            Plan::Free | Plan::Agenda => true,
            Plan::Clinic => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::gratis(Plan::Free, 1, Some(50), false, true)]
    #[case::agenda(Plan::Agenda, 4, None, false, true)]
    #[case::clinica(Plan::Clinic, 4, None, true, false)]
    fn cada_plan_define_limites_y_capacidades(
        #[case] plan: Plan,
        #[case] practitioners: u32,
        #[case] appointments: Option<u32>,
        #[case] clinical_records: bool,
        #[case] assignable: bool,
    ) {
        let limits = plan.limits(4);
        assert_eq!(limits.active_practitioners, practitioners);
        assert_eq!(limits.appointments_per_month, appointments);
        assert!(plan.capabilities().contains(&Capability::Scheduling));
        assert_eq!(
            plan.capabilities().contains(&Capability::ClinicalRecords),
            clinical_records
        );
        assert_eq!(plan.is_assignable(), assignable);
        assert_eq!(Plan::from_code(plan.code()), Some(plan));
    }
}
