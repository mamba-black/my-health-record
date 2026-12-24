//! Fechas de la suscripción: días civiles en hora de Lima.

pub type Date = jiff::civil::Date;
pub type Instant = jiff::Timestamp;

/// Día civil en Lima. Perú no aplica horario de verano, así que basta el desfase fijo
/// UTC-5 y el dominio no necesita cargar la base de zonas horarias.
pub fn lima_date(instant: Instant) -> Date {
    jiff::tz::offset(-5).to_datetime(instant).date()
}

/// Días transcurridos desde `from` hasta `to` (negativo si `to` es anterior).
pub(crate) fn days_between(from: Date, to: Date) -> i32 {
    // Entre dos fechas civiles la diferencia en días siempre cabe en `i32`.
    to.duration_since(from)
        .as_hours()
        .div_euclid(24)
        .try_into()
        .unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::justo_antes_de_medianoche("2027-01-01T04:59:59Z", "2026-12-31")]
    #[case::medianoche_en_lima("2027-01-01T05:00:00Z", "2027-01-01")]
    fn el_dia_cambia_a_medianoche_de_lima(#[case] instant: &str, #[case] expected: &str) {
        let instant: Instant = instant.parse().expect("instante");
        assert_eq!(lima_date(instant), expected.parse().expect("fecha"));
    }
}
