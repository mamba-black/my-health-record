//! Ingreso de operadores y comprobación de su sesión en cada petición.

use crate::application::integration::{
    GoogleAccountVerifier, OperatorSession, OperatorSessions, SecondFactor,
};
use crate::domain::audit::operation;
use crate::domain::error::PlatformError;
use crate::domain::operator::{Operator, normalize_email};
use crate::domain::repository::OperatorRepository;
use app_core::domain::audit::{AuditActor, AuditEvent};
use std::sync::Arc;
use tracing::warn;

pub struct SignInUseCases {
    pub(crate) operators: Arc<dyn OperatorRepository>,
    pub(crate) google: Arc<dyn GoogleAccountVerifier>,
    pub(crate) second_factor: Arc<dyn SecondFactor>,
    pub(crate) sessions: Arc<dyn OperatorSessions>,
}

impl SignInUseCases {
    /// Ingresa con Google y un código temporal.
    ///
    /// Solo se cuentan los intentos de quien ya demostró tener la cuenta de Google del
    /// operador: un tercero no puede bloquearlo.
    pub async fn sign_in(
        &self,
        id_token: &str,
        code: &str,
        now: jiff::Timestamp,
    ) -> Result<(Operator, OperatorSession), PlatformError> {
        let account = self.google.verify(id_token).await?;
        let email =
            normalize_email(&account.email).map_err(|_invalid| PlatformError::SignInRejected)?;
        let operator = self
            .operators
            .find_by_email(&email)
            .await?
            .filter(|operator| operator.accepts_google_account(&account.subject))
            .ok_or(PlatformError::SignInRejected)?;

        if !self.operators.begin_attempt(&operator.id, now).await? {
            warn!(operator_id = %operator.id, "Ingreso de operador bloqueado por intentos fallidos");
            return Err(PlatformError::SignInRejected);
        }
        let step = self.second_factor.matching_step(
            &operator.id,
            &operator.encrypted_secret,
            code,
            now,
        )?;
        let Some(step) = step else {
            warn!(operator_id = %operator.id, "Código de operador incorrecto");
            return Err(PlatformError::SignInRejected);
        };
        let event = AuditEvent::new(
            AuditActor::Operator(operator.id),
            operation::OPERATOR_SIGNED_IN,
        );
        if !self
            .operators
            .complete_sign_in(&operator.id, step, &account.subject, &event)
            .await?
        {
            warn!(operator_id = %operator.id, "Código de operador ya usado");
            return Err(PlatformError::SignInRejected);
        }
        let session = self.sessions.issue(&operator.id, now)?;
        Ok((operator, session))
    }

    /// Operador de la sesión. Se comprueba en cada petición que siga activo.
    pub async fn authenticate(&self, token: &str) -> Result<Operator, PlatformError> {
        let id = self.sessions.verify(token)?;
        self.operators
            .find_by_id(&id)
            .await?
            .filter(|operator| operator.active)
            .ok_or(PlatformError::Unauthenticated)
    }
}
