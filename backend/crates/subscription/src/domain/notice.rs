//! Avisos de vencimiento al dueño de la red.

use crate::domain::calendar::{Date, days_between};
use crate::domain::stage::{GRACE_LAST_DAY, READ_ONLY_LAST_DAY};

/// Aviso que corresponde a un momento del ciclo de cobro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Expiring,
    Expired,
    ReadOnlySoon,
    ReadOnly,
    TerminationSoon,
    Terminated,
}

/// Días de anticipación de los avisos previos.
const EXPIRING_DAYS: i32 = 7;
const READ_ONLY_WARNING_DAYS: i32 = 3;
const TERMINATION_WARNING_DAYS: i32 = 7;

impl NoticeKind {
    pub fn code(self) -> &'static str {
        match self {
            NoticeKind::Expiring => "EXPIRING",
            NoticeKind::Expired => "EXPIRED",
            NoticeKind::ReadOnlySoon => "READ_ONLY_SOON",
            NoticeKind::ReadOnly => "READ_ONLY",
            NoticeKind::TerminationSoon => "TERMINATION_SOON",
            NoticeKind::Terminated => "TERMINATED",
        }
    }

    /// Solo el aviso vigente: si el proceso estuvo caído, los anteriores ya no se envían.
    pub fn due(covered_through: Date, today: Date) -> Option<NoticeKind> {
        let read_only_from = GRACE_LAST_DAY + 1;
        let terminated_from = READ_ONLY_LAST_DAY + 1;
        Some(match days_between(covered_through, today) {
            days if days < -EXPIRING_DAYS => return None,
            days if days <= 0 => NoticeKind::Expiring,
            days if days < read_only_from - READ_ONLY_WARNING_DAYS => NoticeKind::Expired,
            days if days < read_only_from => NoticeKind::ReadOnlySoon,
            days if days < terminated_from - TERMINATION_WARNING_DAYS => NoticeKind::ReadOnly,
            days if days < terminated_from => NoticeKind::TerminationSoon,
            _ => NoticeKind::Terminated,
        })
    }

    /// Asunto y texto del correo.
    pub fn message(self, covered_through: Date) -> (&'static str, String) {
        let date = covered_through.strftime("%d/%m/%Y");
        let (subject, body) = match self {
            NoticeKind::Expiring => (
                "Tu pago de ClickCare está por vencer",
                format!("Tu servicio está pagado hasta el {date}."),
            ),
            NoticeKind::Expired => (
                "Tu pago de ClickCare venció",
                format!("Tu pago venció el {date}. Por ahora todo sigue funcionando."),
            ),
            NoticeKind::ReadOnlySoon => (
                "Tu clínica pasará a solo lectura",
                format!("Tu pago venció el {date}. En pocos días no se podrán crear citas."),
            ),
            NoticeKind::ReadOnly => (
                "Tu clínica está en solo lectura",
                "Por falta de pago no se pueden crear ni reprogramar citas.".to_string(),
            ),
            NoticeKind::TerminationSoon => (
                "Tu servicio se dará de baja",
                "En una semana tu equipo dejará de tener acceso. No se borra ningún dato."
                    .to_string(),
            ),
            NoticeKind::Terminated => (
                "Tu servicio de ClickCare está de baja",
                "Tu equipo ya no tiene acceso. No se borró ningún dato.".to_string(),
            ),
        };
        (
            subject,
            format!(
                "{body}\n\nPara regularizar, entra a ClickCare y sube tu constancia en «Mi pago»."
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::ToSpan;
    use rstest::rstest;

    #[rstest]
    #[case(-8, None)]
    #[case(-7, Some(NoticeKind::Expiring))]
    #[case(0, Some(NoticeKind::Expiring))]
    #[case(1, Some(NoticeKind::Expired))]
    #[case(13, Some(NoticeKind::ReadOnlySoon))]
    #[case(16, Some(NoticeKind::ReadOnly))]
    #[case(54, Some(NoticeKind::TerminationSoon))]
    #[case(61, Some(NoticeKind::Terminated))]
    fn cada_momento_tiene_su_aviso(#[case] days: i32, #[case] expected: Option<NoticeKind>) {
        let covered = jiff::civil::date(2026, 12, 20);
        let today = covered.checked_add(days.days()).expect("fecha");

        assert_eq!(NoticeKind::due(covered, today), expected);
    }
}
