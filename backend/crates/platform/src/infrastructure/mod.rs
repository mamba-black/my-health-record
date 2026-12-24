pub(crate) mod audit_log_impl;
pub mod config;
pub(crate) mod operator_repository_impl;
pub(crate) mod session;
pub(crate) mod support_codes;
pub(crate) mod support_repository_impl;
pub mod totp;

use crate::domain::error::PlatformError;
use app_core::domain::error::ClickCareError;
use tracing::error;

/// Convierte un error de toasty, dejando el detalle en el log.
pub(crate) fn db_error(context: &'static str) -> impl FnOnce(toasty::Error) -> PlatformError {
    move |error| {
        error!("{context}: {error}");
        // Las consultas nombran el esquema, así que esta tabla falta de verdad: no es un
        // `search_path` distinto.
        if is_missing_table(&error.to_string()) {
            return PlatformError::Unknown(ClickCareError::generic(format!(
                "{context}: faltan las tablas de la plataforma. Arranca antes el servidor con \
                 esta versión para aplicar las migraciones ({error})"
            )));
        }
        PlatformError::Unknown(ClickCareError::generic(format!("{context} ({error})")))
    }
}

fn is_missing_table(error: &str) -> bool {
    error.contains("relation \"platform.") && error.contains("does not exist")
}

#[cfg(test)]
mod tests {
    use super::is_missing_table;
    use rstest::rstest;

    #[rstest]
    #[case::falta_la_tabla("ERROR: relation \"platform.operator\" does not exist", true)]
    #[case::search_path("ERROR: relation \"operator\" does not exist", false)]
    #[case::base("FATAL: database \"clickcare\" does not exist", false)]
    fn solo_una_tabla_de_la_plataforma_pide_migrar(#[case] error: &str, #[case] missing: bool) {
        assert_eq!(is_missing_table(error), missing);
    }
}
