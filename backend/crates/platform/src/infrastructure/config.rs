//! Configuración y cableado de la operación de la plataforma.
//!
//! | Variable | Uso |
//! |---|---|
//! | `PLATFORM_SESSION_SECRET` | Firma las sesiones de operador. Al menos 32 caracteres y distinta de `SESSION_SECRET`. |
//! | `PLATFORM_TOTP_KEY` | Cifra los segundos factores. 32 bytes en base64. |
//!
//! Van juntas. Sin ninguna, las APIs de plataforma no se publican.

use crate::application::audit_usecase::AuditUseCases;
use crate::application::clinic_usecase::ClinicUseCases;
use crate::application::integration::{
    ClinicAdministration, GoogleAccountVerifier, SecondFactor, SupportClinic,
};
use crate::application::operator_usecase::OperatorUseCases;
use crate::application::sign_in_usecase::SignInUseCases;
use crate::application::support_usecase::SupportUseCases;
use crate::domain::error::PlatformError;
use crate::domain::repository::{AuditLog, OperatorRepository};
use crate::infrastructure::audit_log_impl::AuditLogImpl;
use crate::infrastructure::db_error;
use crate::infrastructure::operator_repository_impl::OperatorRepositoryImpl;
use crate::infrastructure::session::JwtOperatorSessions;
use crate::infrastructure::support_codes::RandomSupportCodes;
use crate::infrastructure::support_repository_impl::SupportRepositoryImpl;
use crate::infrastructure::totp::TotpSecondFactor;
use app_core::domain::error::ClickCareError;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::sync::Arc;

const MIN_SECRET_LEN: usize = 32;

/// Claves de la plataforma.
#[derive(Clone)]
pub struct PlatformConfig {
    session_secret: Vec<u8>,
    totp_key: [u8; 32],
}

impl PlatformConfig {
    /// Lee las claves del entorno. `None` si no hay ninguna.
    pub fn from_env() -> Result<Option<Self>, PlatformError> {
        let variable = |name: &str| {
            std::env::var(name)
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        Self::from_values(
            variable("PLATFORM_SESSION_SECRET").as_deref(),
            variable("PLATFORM_TOTP_KEY").as_deref(),
            variable("SESSION_SECRET").as_deref(),
        )
    }

    pub fn from_values(
        session_secret: Option<&str>,
        totp_key: Option<&str>,
        clinic_session_secret: Option<&str>,
    ) -> Result<Option<Self>, PlatformError> {
        let invalid = |message: &str| PlatformError::Unknown(ClickCareError::generic(message));
        let (session_secret, totp_key) = match (session_secret, totp_key) {
            (None, None) => return Ok(None),
            (Some(session_secret), Some(totp_key)) => (session_secret, totp_key),
            _ => {
                return Err(invalid(
                    "PLATFORM_SESSION_SECRET y PLATFORM_TOTP_KEY van juntas: falta una de las dos",
                ));
            }
        };
        if session_secret.len() < MIN_SECRET_LEN {
            return Err(invalid(
                "PLATFORM_SESSION_SECRET debe tener al menos 32 caracteres",
            ));
        }
        if Some(session_secret) == clinic_session_secret {
            return Err(invalid(
                "PLATFORM_SESSION_SECRET debe ser distinta de SESSION_SECRET",
            ));
        }
        let totp_key = STANDARD
            .decode(totp_key)
            .ok()
            .and_then(|key| <[u8; 32]>::try_from(key).ok())
            .ok_or_else(|| invalid("PLATFORM_TOTP_KEY debe ser de 32 bytes en base64"))?;
        Ok(Some(Self {
            session_secret: session_secret.as_bytes().to_vec(),
            totp_key,
        }))
    }
}

/// Casos de uso de la plataforma sobre Postgres.
pub struct DI {
    pub sign_in: Arc<SignInUseCases>,
    pub audit: Arc<AuditUseCases>,
    pub clinics: Arc<ClinicUseCases>,
    pub support: Arc<SupportUseCases>,
}

/// Arma el ingreso y la auditoría para el servidor.
pub async fn new(
    database_url: &str,
    config: &PlatformConfig,
    google: Arc<dyn GoogleAccountVerifier>,
    clinics: Arc<dyn ClinicAdministration>,
    support: Arc<dyn SupportClinic>,
) -> Result<DI, PlatformError> {
    let db = connect(database_url).await?;
    let audit_log: Arc<dyn AuditLog> = Arc::new(AuditLogImpl { db: db.clone() });
    Ok(DI {
        sign_in: Arc::new(SignInUseCases {
            operators: Arc::new(OperatorRepositoryImpl { db: db.clone() }),
            google,
            second_factor: Arc::new(TotpSecondFactor::new(&config.totp_key)?),
            sessions: Arc::new(JwtOperatorSessions {
                secret: config.session_secret.clone(),
            }),
        }),
        audit: Arc::new(AuditUseCases {
            audit_log: Arc::clone(&audit_log),
        }),
        clinics: Arc::new(ClinicUseCases {
            clinics: Arc::clone(&clinics),
            audit_log: Arc::clone(&audit_log),
        }),
        support: Arc::new(SupportUseCases {
            access: Arc::new(SupportRepositoryImpl { db }),
            clinics,
            support,
            audit_log,
            codes: Arc::new(RandomSupportCodes),
        }),
    })
}

/// Arma la gestión de operadores para la línea de comandos.
pub async fn operator_use_cases(
    database_url: &str,
    config: &PlatformConfig,
) -> Result<OperatorUseCases, PlatformError> {
    let operators: Arc<dyn OperatorRepository> = Arc::new(OperatorRepositoryImpl {
        db: connect(database_url).await?,
    });
    let second_factor: Arc<dyn SecondFactor> = Arc::new(TotpSecondFactor::new(&config.totp_key)?);
    Ok(OperatorUseCases::new(operators, second_factor))
}

/// Abre su propia conexión: la plataforma no comparte pool con otros contextos.
async fn connect(database_url: &str) -> Result<toasty::Db, PlatformError> {
    toasty::Db::builder()
        .models(toasty::models!())
        .connect(database_url)
        .await
        .map_err(db_error("Error en la conexión de la plataforma a la base"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    const SECRET: &str = "una-clave-de-sesion-de-operador-larga";

    #[rstest]
    #[case::sin_claves(None, None, None, Some(false))]
    #[case::completas(Some(SECRET), Some(STANDARD.encode([1u8; 32])), Some("otra"), Some(true))]
    #[case::falta_una(Some(SECRET), None, None, None)]
    #[case::secreto_corto(Some("corta"), Some(STANDARD.encode([1u8; 32])), None, None)]
    #[case::misma_que_clinicas(Some(SECRET), Some(STANDARD.encode([1u8; 32])), Some(SECRET), None)]
    #[case::clave_corta(Some(SECRET), Some(STANDARD.encode([1u8; 16])), None, None)]
    fn las_claves_se_validan_al_arrancar(
        #[case] session_secret: Option<&str>,
        #[case] totp_key: Option<String>,
        #[case] clinic_secret: Option<&str>,
        #[case] enabled: Option<bool>,
    ) {
        let config =
            PlatformConfig::from_values(session_secret, totp_key.as_deref(), clinic_secret);
        assert_eq!(config.ok().map(|config| config.is_some()), enabled);
    }
}
