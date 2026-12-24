//! Pagos que el operador registra a mano. Un pago no se edita ni se borra: se anula.

use crate::domain::calendar::{Date, Instant};
use crate::domain::error::SubscriptionError;
use app_core::domain::subscription::SubscriptionStage;
use jiff::ToSpan;
use uuid::Uuid;

/// Medio por el que pagó la clínica.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaymentMethod {
    Transfer,
    Yape,
    Plin,
    Cash,
    Other,
}

impl PaymentMethod {
    pub fn code(self) -> &'static str {
        match self {
            PaymentMethod::Transfer => "TRANSFER",
            PaymentMethod::Yape => "YAPE",
            PaymentMethod::Plin => "PLIN",
            PaymentMethod::Cash => "CASH",
            PaymentMethod::Other => "OTHER",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "TRANSFER" => Some(PaymentMethod::Transfer),
            "YAPE" => Some(PaymentMethod::Yape),
            "PLIN" => Some(PaymentMethod::Plin),
            "CASH" => Some(PaymentMethod::Cash),
            "OTHER" => Some(PaymentMethod::Other),
            _ => None,
        }
    }
}

/// Datos que escribe el operador al registrar un pago.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPayment {
    pub network_id: Uuid,
    /// Monto en céntimos de sol.
    pub amount_cents: i64,
    pub method: PaymentMethod,
    pub reference: String,
    pub paid_on: Date,
    /// Primer y último día cubiertos, ambos inclusive.
    pub period_start: Date,
    pub period_end: Date,
    pub registered_by: Uuid,
}

/// Anulación de un pago.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentVoid {
    pub at: Instant,
    pub by: Uuid,
    pub reason: String,
}

/// Pago registrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    pub id: Uuid,
    pub network_id: Uuid,
    pub amount_cents: i64,
    pub method: PaymentMethod,
    pub reference: String,
    pub paid_on: Date,
    pub period_start: Date,
    pub period_end: Date,
    pub registered_by: Uuid,
    pub voided: Option<PaymentVoid>,
}

impl Payment {
    /// Valida los datos y crea el pago.
    pub fn register(new: NewPayment) -> Result<Self, SubscriptionError> {
        if new.amount_cents <= 0 {
            return Err(SubscriptionError::InvalidAmount);
        }
        let reference = new.reference.trim().to_string();
        if reference.is_empty() {
            return Err(SubscriptionError::EmptyReference);
        }
        if new.period_end < new.period_start {
            return Err(SubscriptionError::InvalidPeriod);
        }
        Ok(Self {
            id: Uuid::now_v7(),
            network_id: new.network_id,
            amount_cents: new.amount_cents,
            method: new.method,
            reference,
            paid_on: new.paid_on,
            period_start: new.period_start,
            period_end: new.period_end,
            registered_by: new.registered_by,
            voided: None,
        })
    }

    /// Anula el pago. Sigue visible, pero deja de cubrir su periodo.
    pub fn void(&mut self, by: Uuid, reason: &str, at: Instant) -> Result<(), SubscriptionError> {
        if self.voided.is_some() {
            return Err(SubscriptionError::AlreadyVoided);
        }
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(SubscriptionError::EmptyReason);
        }
        self.voided = Some(PaymentVoid {
            at,
            by,
            reason: reason.to_string(),
        });
        Ok(())
    }
}

/// Mes que cubre el siguiente pago: continúa la cobertura mientras la red opera y, tras
/// perderla, empieza hoy.
pub fn next_month(
    covered_through: Option<Date>,
    stage: SubscriptionStage,
    today: Date,
) -> Result<(Date, Date), SubscriptionError> {
    let keeps_service = matches!(stage, SubscriptionStage::Current | SubscriptionStage::Grace);
    let start = match covered_through.filter(|_| keeps_service) {
        Some(covered) => covered.tomorrow(),
        None => Ok(today),
    };
    start
        .and_then(|start| Ok((start, start.checked_add(1.month())?.yesterday()?)))
        .map_err(|_| SubscriptionError::InvalidPeriod)
}

/// Último día cubierto por la cortesía y los pagos vigentes, visto desde `today`.
///
/// Un pago adelantado extiende la cobertura si empieza a más tardar el día siguiente
/// al último cubierto. Si deja un hueco, cuenta recién desde que empieza su periodo.
pub fn covered_through(
    courtesy_through: Option<Date>,
    payments: &[Payment],
    today: Date,
) -> Option<Date> {
    let mut periods: Vec<(Date, Date)> = payments
        .iter()
        .filter(|payment| payment.voided.is_none())
        .map(|payment| (payment.period_start, payment.period_end))
        .collect();
    periods.sort_unstable();
    periods
        .into_iter()
        .fold(courtesy_through, |covered, (start, end)| {
            let contiguous = covered
                .and_then(|covered| covered.tomorrow().ok())
                .is_some_and(|next| start <= next);
            if start <= today || contiguous {
                covered.max(Some(end))
            } else {
                covered
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    use rstest::rstest;

    fn new_payment(period_start: Date, period_end: Date) -> NewPayment {
        NewPayment {
            network_id: Uuid::now_v7(),
            amount_cents: 9_900,
            method: PaymentMethod::Yape,
            reference: " 123456 ".to_string(),
            paid_on: period_start,
            period_start,
            period_end,
            registered_by: Uuid::now_v7(),
        }
    }

    fn payment(period_start: Date, period_end: Date) -> Payment {
        Payment::register(new_payment(period_start, period_end)).expect("pago válido")
    }

    #[rstest]
    #[case::continua(
        Some(date(2026, 12, 31)),
        SubscriptionStage::Current,
        date(2027, 1, 1),
        date(2027, 1, 31)
    )]
    #[case::en_gracia(
        Some(date(2026, 12, 9)),
        SubscriptionStage::Grace,
        date(2026, 12, 10),
        date(2027, 1, 9)
    )]
    #[case::sin_servicio(
        Some(date(2026, 9, 1)),
        SubscriptionStage::Terminated,
        date(2026, 12, 20),
        date(2027, 1, 19)
    )]
    #[case::primer_pago(
        None,
        SubscriptionStage::Terminated,
        date(2026, 12, 20),
        date(2027, 1, 19)
    )]
    fn el_mes_siguiente_continua_la_cobertura(
        #[case] covered: Option<Date>,
        #[case] stage: SubscriptionStage,
        #[case] start: Date,
        #[case] end: Date,
    ) {
        let period = next_month(covered, stage, date(2026, 12, 20)).expect("periodo");
        assert_eq!(period, (start, end));
    }

    #[test]
    fn registrar_limpia_la_referencia() {
        let payment = payment(date(2026, 12, 1), date(2026, 12, 31));
        assert_eq!(payment.reference, "123456");
        assert_eq!(payment.voided, None);
    }

    #[test]
    fn registrar_rechaza_datos_invalidos() {
        let valid = new_payment(date(2026, 12, 1), date(2026, 12, 31));
        assert!(matches!(
            Payment::register(NewPayment {
                amount_cents: 0,
                ..valid.clone()
            }),
            Err(SubscriptionError::InvalidAmount)
        ));
        assert!(matches!(
            Payment::register(NewPayment {
                reference: "  ".to_string(),
                ..valid.clone()
            }),
            Err(SubscriptionError::EmptyReference)
        ));
        assert!(matches!(
            Payment::register(NewPayment {
                period_end: date(2026, 11, 30),
                ..valid
            }),
            Err(SubscriptionError::InvalidPeriod)
        ));
    }

    #[test]
    fn anular_exige_motivo_y_ocurre_una_sola_vez() {
        let mut payment = payment(date(2026, 12, 1), date(2026, 12, 31));
        let operator = Uuid::now_v7();
        assert!(matches!(
            payment.void(operator, " ", Instant::UNIX_EPOCH),
            Err(SubscriptionError::EmptyReason)
        ));
        payment
            .void(operator, "Monto equivocado", Instant::UNIX_EPOCH)
            .expect("anular");
        assert!(matches!(
            payment.void(operator, "Otra vez", Instant::UNIX_EPOCH),
            Err(SubscriptionError::AlreadyVoided)
        ));
    }

    #[rstest]
    #[case::sin_pagos(None, vec![], None)]
    #[case::solo_cortesia(Some(date(2026, 12, 10)), vec![], Some(date(2026, 12, 10)))]
    #[case::vigente(None, vec![(date(2026, 12, 1), date(2026, 12, 31))], Some(date(2026, 12, 31)))]
    #[case::adelantado_contiguo(None,
        vec![(date(2027, 1, 1), date(2027, 1, 31)), (date(2026, 12, 1), date(2026, 12, 31))],
        Some(date(2027, 1, 31)))]
    #[case::adelantado_con_hueco(None,
        vec![(date(2026, 11, 1), date(2026, 11, 30)), (date(2027, 1, 1), date(2027, 1, 31))],
        Some(date(2026, 11, 30)))]
    #[case::hueco_ya_pasado(None,
        vec![(date(2026, 10, 1), date(2026, 10, 31)), (date(2026, 12, 1), date(2026, 12, 31))],
        Some(date(2026, 12, 31)))]
    #[case::pago_tras_la_cortesia(Some(date(2026, 12, 31)),
        vec![(date(2027, 1, 1), date(2027, 1, 31))], Some(date(2027, 1, 31)))]
    fn la_cobertura_sigue_los_pagos_vigentes(
        #[case] courtesy: Option<Date>,
        #[case] periods: Vec<(Date, Date)>,
        #[case] expected: Option<Date>,
    ) {
        let payments: Vec<Payment> = periods
            .into_iter()
            .map(|(start, end)| payment(start, end))
            .collect();
        assert_eq!(
            covered_through(courtesy, &payments, date(2026, 12, 24)),
            expected
        );
    }

    #[test]
    fn un_pago_anulado_no_cubre() {
        let mut january = payment(date(2027, 1, 1), date(2027, 1, 31));
        january
            .void(Uuid::now_v7(), "Rebotó", Instant::UNIX_EPOCH)
            .expect("anular");
        let payments = [payment(date(2026, 12, 1), date(2026, 12, 31)), january];
        assert_eq!(
            covered_through(None, &payments, date(2027, 1, 10)),
            Some(date(2026, 12, 31))
        );
    }
}
