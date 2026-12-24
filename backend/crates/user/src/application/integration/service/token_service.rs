use crate::application::dto::sign_in::SignInError;
use async_trait::async_trait;

/// Cuenta de Google que contiene un `id_token` válido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleIdentity {
    pub email: String,
    /// Identificador estable de la cuenta (`sub`).
    pub subject: Option<String>,
    /// Google confirmó que el correo es de la cuenta.
    pub email_verified: bool,
}

#[async_trait]
pub trait TokenService: Send + Sync {
    /// Valida la estructura del JWT (`header.payload.signature`), su expiración (`exp`)
    /// y extrae el correo electrónico (`email`).
    async fn validate_and_extract_email(&self, id_token: &str) -> Result<String, SignInError> {
        Ok(self.validate_identity(id_token).await?.email)
    }

    /// Igual, pero devuelve la cuenta completa.
    async fn validate_identity(&self, id_token: &str) -> Result<GoogleIdentity, SignInError>;
}
