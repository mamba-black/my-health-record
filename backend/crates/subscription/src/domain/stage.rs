//! Etapa de impago. Se calcula en cada consulta y nunca se guarda, así un proceso
//! caído no regala ni quita servicio y un pago surte efecto al instante.

use crate::domain::calendar::{Date, days_between};
use crate::domain::plan::Plan;
use app_core::domain::subscription::SubscriptionStage;

/// Último día de la etapa de gracia.
pub const GRACE_LAST_DAY: i32 = 15;
/// Último día de la etapa de solo lectura.
pub const READ_ONLY_LAST_DAY: i32 = 60;

/// Etapa de una red según el último día cubierto (inclusive) y el día actual en Lima.
///
/// Un plan pagado sin cobertura no debería existir (lo impide la base): se trata como
/// de baja para no dar servicio por un dato incompleto.
pub fn stage(plan: Plan, covered_through: Option<Date>, today: Date) -> SubscriptionStage {
    if plan == Plan::Free {
        return SubscriptionStage::Current;
    }
    let Some(covered_through) = covered_through else {
        return SubscriptionStage::Terminated;
    };
    match days_between(covered_through, today) {
        ..=0 => SubscriptionStage::Current,
        1..=GRACE_LAST_DAY => SubscriptionStage::Grace,
        days if days <= READ_ONLY_LAST_DAY => SubscriptionStage::ReadOnly,
        _ => SubscriptionStage::Terminated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::calendar::lima_date;
    use jiff::ToSpan;
    use rstest::rstest;

    const COVERED: Date = jiff::civil::date(2026, 12, 20);

    #[rstest]
    #[case::por_vencer(-5, SubscriptionStage::Current)]
    #[case::ultimo_dia_cubierto(0, SubscriptionStage::Current)]
    #[case::primer_dia_de_gracia(1, SubscriptionStage::Grace)]
    #[case::ultimo_dia_de_gracia(15, SubscriptionStage::Grace)]
    #[case::primer_dia_de_solo_lectura(16, SubscriptionStage::ReadOnly)]
    #[case::ultimo_dia_de_solo_lectura(60, SubscriptionStage::ReadOnly)]
    #[case::primer_dia_de_baja(61, SubscriptionStage::Terminated)]
    fn la_etapa_depende_de_los_dias_sin_cubrir(
        #[case] days: i32,
        #[case] expected: SubscriptionStage,
    ) {
        let today = COVERED.checked_add(days.days()).expect("fecha");
        assert_eq!(stage(Plan::Agenda, Some(COVERED), today), expected);
    }

    #[test]
    fn el_plan_gratis_siempre_esta_al_dia() {
        let today = COVERED.checked_add(400.days()).expect("fecha");
        assert_eq!(stage(Plan::Free, None, today), SubscriptionStage::Current);
        assert_eq!(
            stage(Plan::Free, Some(COVERED), today),
            SubscriptionStage::Current
        );
    }

    #[test]
    fn un_plan_pagado_sin_cobertura_no_da_servicio() {
        assert_eq!(
            stage(Plan::Agenda, None, COVERED),
            SubscriptionStage::Terminated
        );
    }

    #[test]
    fn la_gracia_empieza_a_medianoche_de_lima() {
        let before = lima_date("2026-12-21T04:59:59Z".parse().expect("instante"));
        let after = lima_date("2026-12-21T05:00:00Z".parse().expect("instante"));
        assert_eq!(
            stage(Plan::Agenda, Some(COVERED), before),
            SubscriptionStage::Current
        );
        assert_eq!(
            stage(Plan::Agenda, Some(COVERED), after),
            SubscriptionStage::Grace
        );
    }
}
