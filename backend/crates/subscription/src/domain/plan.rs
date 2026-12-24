//! Catálogo de planes. Vive en código: cambiar un tope es un despliegue, a cambio de
//! tener capacidades y límites exhaustivos y con pruebas.

use crate::domain::error::SubscriptionError;
use app_core::domain::subscription::Capability;

/// Tope de un límite, para detectar un error al escribir.
pub const MAX_LIMIT: u32 = 1_000_000;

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

    /// El plan Clínica no se asigna hasta que exista la historia clínica.
    pub fn is_assignable(self) -> bool {
        match self {
            Plan::Free | Plan::Agenda => true,
            Plan::Clinic => false,
        }
    }
}

/// Lo que una red lleva usado frente a sus límites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanUsage {
    pub appointments_used: u32,
    pub active_practitioners: u32,
    pub limits: PlanLimits,
}

/// Límites configurables de un plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlanSettings {
    pub plan: Plan,
    /// Solo el plan Gratis: en los pagados rigen los médicos contratados.
    pub max_practitioners: Option<u32>,
    /// `None`: sin límite.
    pub appointments_per_month: Option<u32>,
}

impl PlanSettings {
    /// Los que rigen mientras el administrador no cambie nada.
    pub fn default_for(plan: Plan) -> Self {
        let free = plan == Plan::Free;
        Self {
            plan,
            max_practitioners: free.then_some(1),
            appointments_per_month: free.then_some(50),
        }
    }

    pub fn validate(self) -> Result<Self, SubscriptionError> {
        let in_range = |value: Option<u32>| value.is_none_or(|v| (1..=MAX_LIMIT).contains(&v));
        let practitioners_fit = self.max_practitioners.is_some() == (self.plan == Plan::Free);
        if practitioners_fit
            && in_range(self.max_practitioners)
            && in_range(self.appointments_per_month)
        {
            Ok(self)
        } else {
            Err(SubscriptionError::InvalidLimits)
        }
    }

    pub fn limits(&self, contracted_practitioners: u32) -> PlanLimits {
        PlanLimits {
            active_practitioners: self.max_practitioners.unwrap_or(contracted_practitioners),
            appointments_per_month: self.appointments_per_month,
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
        let limits = PlanSettings::default_for(plan).limits(4);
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

    #[test]
    fn los_medicos_solo_se_fijan_en_el_plan_gratis() {
        let free = PlanSettings::default_for(Plan::Free);
        assert!(free.validate().is_ok());
        assert!(
            PlanSettings {
                max_practitioners: None,
                ..free
            }
            .validate()
            .is_err()
        );
        assert!(
            PlanSettings {
                appointments_per_month: Some(0),
                ..free
            }
            .validate()
            .is_err()
        );
    }
}
