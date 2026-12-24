use crate::application::integration::{OperatorSession, OperatorSessions};
use crate::domain::error::PlatformError;
use app_core::domain::error::ClickCareError;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use tracing::debug;
use uuid::Uuid;

/// Vida de la sesión: 30 minutos, sin renovación.
const TTL_SECONDS: i64 = 30 * 60;
const TOKEN_TYPE: &str = "operator";

#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    typ: String,
    iat: i64,
    exp: i64,
}

/// Tokens JWT HS256 firmados con `PLATFORM_SESSION_SECRET`, distinta de la clave de las
/// sesiones de clínica.
pub(crate) struct JwtOperatorSessions {
    pub(crate) secret: Vec<u8>,
}

impl OperatorSessions for JwtOperatorSessions {
    fn issue(
        &self,
        operator_id: &Uuid,
        now: jiff::Timestamp,
    ) -> Result<OperatorSession, PlatformError> {
        let expires_at = now.as_second() + TTL_SECONDS;
        let claims = Claims {
            sub: operator_id.to_string(),
            typ: TOKEN_TYPE.to_string(),
            iat: now.as_second(),
            exp: expires_at,
        };
        let token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(&self.secret),
        )
        .map_err(|error| {
            ClickCareError::generic(format!("No se pudo firmar la sesión de operador: {error}"))
        })?;
        Ok(OperatorSession { token, expires_at })
    }

    fn verify(&self, token: &str) -> Result<Uuid, PlatformError> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 0;
        validation.set_required_spec_claims(&["exp", "sub"]);
        decode::<Claims>(token, &DecodingKey::from_secret(&self.secret), &validation)
            .inspect_err(|error| debug!("Token de operador rechazado: {error}"))
            .ok()
            .filter(|data| data.claims.typ == TOKEN_TYPE)
            .and_then(|data| Uuid::parse_str(&data.claims.sub).ok())
            .ok_or(PlatformError::Unauthenticated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::ToSpan;

    fn sessions(secret: &[u8]) -> JwtOperatorSessions {
        JwtOperatorSessions {
            secret: secret.to_vec(),
        }
    }

    #[test]
    fn la_sesion_dura_30_minutos_y_solo_vale_con_su_clave() {
        let operator_id = Uuid::now_v7();
        let now = jiff::Timestamp::now();
        let session = sessions(b"clave").issue(&operator_id, now).expect("firmar");
        assert_eq!(session.expires_at, now.as_second() + 1_800);
        assert_eq!(
            sessions(b"clave").verify(&session.token).expect("válida"),
            operator_id
        );
        assert!(sessions(b"otra").verify(&session.token).is_err());

        let expired = sessions(b"clave")
            .issue(&operator_id, now - 31.minutes())
            .expect("firmar");
        assert!(sessions(b"clave").verify(&expired.token).is_err());
    }
}
