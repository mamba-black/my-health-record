//! Alta, baja y recuperación de operadores. Solo por línea de comandos.

use crate::application::integration::SecondFactor;
use crate::domain::audit::operation;
use crate::domain::error::PlatformError;
use crate::domain::operator::{Operator, OperatorRole, normalize_email};
use crate::domain::repository::OperatorRepository;
use app_core::domain::audit::{AuditActor, AuditEvent};
use std::sync::Arc;
use uuid::Uuid;

pub struct OperatorUseCases {
    operators: Arc<dyn OperatorRepository>,
    second_factor: Arc<dyn SecondFactor>,
}

impl OperatorUseCases {
    pub fn new(
        operators: Arc<dyn OperatorRepository>,
        second_factor: Arc<dyn SecondFactor>,
    ) -> Self {
        Self {
            operators,
            second_factor,
        }
    }

    /// Da de alta a un operador, o reactiva a uno desactivado con un segundo factor
    /// nuevo. Devuelve la URI de enrolamiento.
    pub async fn add(&self, email: &str, role: OperatorRole) -> Result<String, PlatformError> {
        let email = normalize_email(email)?;
        let existing = self.operators.find_by_email(&email).await?;
        if existing.as_ref().is_some_and(|operator| operator.active) {
            return Err(PlatformError::OperatorAlreadyExists);
        }
        let id = existing
            .as_ref()
            .map_or_else(Uuid::now_v7, |operator| operator.id);
        let enrollment = self.second_factor.enroll(&id, &email)?;
        let event = event(operation::OPERATOR_ADDED, &id, &email);
        if existing.is_some() {
            self.operators
                .enroll(&id, &enrollment.encrypted_secret, role, &event)
                .await?;
        } else {
            let operator = Operator {
                id,
                email,
                google_sub: None,
                encrypted_secret: enrollment.encrypted_secret,
                last_step: None,
                active: true,
                role,
            };
            self.operators.insert(&operator, &event).await?;
        }
        Ok(enrollment.uri)
    }

    /// Desactiva al operador: su sesión deja de valer en la siguiente petición.
    pub async fn disable(&self, email: &str) -> Result<(), PlatformError> {
        let operator = self.active(email).await?;
        let event = event(operation::OPERATOR_DISABLED, &operator.id, &operator.email);
        self.operators.disable(&operator.id, &event).await
    }

    /// Cambia el segundo factor. Devuelve la nueva URI de enrolamiento.
    pub async fn reset_totp(&self, email: &str) -> Result<String, PlatformError> {
        let operator = self.active(email).await?;
        let enrollment = self.second_factor.enroll(&operator.id, &operator.email)?;
        let event = event(
            operation::OPERATOR_TOTP_RESET,
            &operator.id,
            &operator.email,
        );
        self.operators
            .enroll(
                &operator.id,
                &enrollment.encrypted_secret,
                operator.role,
                &event,
            )
            .await?;
        Ok(enrollment.uri)
    }

    async fn active(&self, email: &str) -> Result<Operator, PlatformError> {
        self.operators
            .find_by_email(&normalize_email(email)?)
            .await?
            .filter(|operator| operator.active)
            .ok_or(PlatformError::OperatorNotFound)
    }
}

fn event(operation: &'static str, id: &Uuid, email: &str) -> AuditEvent {
    AuditEvent::new(AuditActor::CommandLine, operation)
        .with_after("operator_id", id.to_string())
        .with_after("email", email)
}
