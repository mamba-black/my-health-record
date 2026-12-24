pub mod config;
pub(crate) mod notice_repository_impl;
pub(crate) mod payment_repository_impl;
pub(crate) mod plan_request_repository_impl;
pub(crate) mod proof_repository_impl;
pub(crate) mod subscription_repository_impl;

use crate::domain::error::SubscriptionError;
use app_core::domain::error::ClickCareError;
use tracing::error;
use uuid::Uuid;

/// Convierte un error de toasty, dejando el detalle en el log.
pub(crate) fn db_error(context: &'static str) -> impl FnOnce(toasty::Error) -> SubscriptionError {
    move |error| {
        error!("{context}: {error}");
        SubscriptionError::Unknown(ClickCareError::generic(format!("{context} ({error})")))
    }
}

/// Fila con un valor que el dominio no conoce.
pub(crate) fn invalid_row(detail: String) -> SubscriptionError {
    SubscriptionError::Unknown(ClickCareError::generic(detail))
}

/// Ids separados por comas, para `any(string_to_array($1, ',')::uuid[])`: el driver no
/// codifica arreglos.
pub(crate) fn id_list(ids: &[Uuid]) -> String {
    let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    ids.join(",")
}
