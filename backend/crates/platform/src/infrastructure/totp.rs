//! Códigos TOTP (RFC 6238: SHA-1, 6 dígitos, 30 segundos) con el secreto cifrado.

use crate::application::integration::{Enrollment, SecondFactor};
use crate::domain::error::PlatformError;
use app_core::domain::error::ClickCareError;
use data_encoding::BASE32_NOPAD;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use uuid::Uuid;

const STEP_SECONDS: i64 = 30;
const SECRET_LEN: usize = 20;
/// Pasos de tolerancia a cada lado, por relojes desfasados.
const SKEW: i64 = 1;

/// Cifra cada secreto con AES-256-GCM. El id del operador va como dato autenticado:
/// el secreto de uno no sirve copiado en la fila de otro.
pub struct TotpSecondFactor {
    key: LessSafeKey,
    random: SystemRandom,
}

fn crypto_error(context: &str) -> PlatformError {
    PlatformError::Unknown(ClickCareError::generic(context))
}

impl TotpSecondFactor {
    pub fn new(key: &[u8; 32]) -> Result<Self, PlatformError> {
        let key = UnboundKey::new(&AES_256_GCM, key)
            .map_err(|_unspecified| crypto_error("PLATFORM_TOTP_KEY no es una clave válida"))?;
        Ok(Self {
            key: LessSafeKey::new(key),
            random: SystemRandom::new(),
        })
    }

    fn encrypt(&self, operator_id: &Uuid, secret: &[u8]) -> Result<Vec<u8>, PlatformError> {
        let mut nonce = [0u8; NONCE_LEN];
        self.random
            .fill(&mut nonce)
            .map_err(|_unspecified| crypto_error("Sin fuente de números aleatorios"))?;
        let mut sealed = secret.to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(operator_id.as_bytes()),
                &mut sealed,
            )
            .map_err(|_unspecified| crypto_error("No se pudo cifrar el segundo factor"))?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    fn decrypt(&self, operator_id: &Uuid, encrypted: &[u8]) -> Result<Vec<u8>, PlatformError> {
        let unreadable = || {
            crypto_error(
                "No se pudo descifrar el segundo factor: revisa PLATFORM_TOTP_KEY o usa \
                 «clickcare operator reset-totp»",
            )
        };
        let (nonce, sealed) = encrypted
            .split_first_chunk::<NONCE_LEN>()
            .ok_or_else(unreadable)?;
        let mut buffer = sealed.to_vec();
        self.key
            .open_in_place(
                Nonce::assume_unique_for_key(*nonce),
                Aad::from(operator_id.as_bytes()),
                &mut buffer,
            )
            .map(|secret| secret.to_vec())
            .map_err(|_unspecified| unreadable())
    }
}

impl SecondFactor for TotpSecondFactor {
    fn enroll(&self, operator_id: &Uuid, email: &str) -> Result<Enrollment, PlatformError> {
        let mut secret = [0u8; SECRET_LEN];
        self.random
            .fill(&mut secret)
            .map_err(|_unspecified| crypto_error("Sin fuente de números aleatorios"))?;
        Ok(Enrollment {
            uri: format!(
                "otpauth://totp/ClickCare:{email}?secret={}&issuer=ClickCare",
                BASE32_NOPAD.encode(&secret)
            ),
            encrypted_secret: self.encrypt(operator_id, &secret)?,
        })
    }

    fn matching_step(
        &self,
        operator_id: &Uuid,
        encrypted_secret: &[u8],
        code: &str,
        now: jiff::Timestamp,
    ) -> Result<Option<i64>, PlatformError> {
        let code = code.trim();
        if code.len() != 6 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
            return Ok(None);
        }
        let secret = self.decrypt(operator_id, encrypted_secret)?;
        let current = step_at(now);
        Ok((current - SKEW..=current + SKEW).find(|step| code_for(&secret, *step) == code))
    }
}

/// Paso de tiempo de un instante.
pub fn step_at(now: jiff::Timestamp) -> i64 {
    now.as_second().div_euclid(STEP_SECONDS)
}

/// Código de 6 dígitos de un paso (RFC 4226, truncamiento dinámico).
pub fn code_for(secret: &[u8], step: i64) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let digest = hmac::sign(&key, &step.to_be_bytes());
    let digest = digest.as_ref();
    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    let number = digest[offset..offset + 4]
        .iter()
        .fold(0u32, |number, byte| (number << 8) | u32::from(*byte))
        & 0x7fff_ffff;
    format!("{:06}", number % 1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn at(second: i64) -> jiff::Timestamp {
        jiff::Timestamp::from_second(second).expect("instante")
    }

    /// Vectores SHA-1 del apéndice B de la RFC 6238 (últimos 6 de sus 8 dígitos).
    #[rstest]
    #[case(59, "287082")]
    #[case(1_111_111_109, "081804")]
    #[case(1_111_111_111, "050471")]
    #[case(1_234_567_890, "005924")]
    #[case(2_000_000_000, "279037")]
    #[case(20_000_000_000, "353130")]
    fn cumple_los_vectores_de_la_rfc_6238(#[case] second: i64, #[case] expected: &str) {
        assert_eq!(
            code_for(b"12345678901234567890", step_at(at(second))),
            expected
        );
    }

    #[test]
    fn acepta_un_paso_de_desfase_y_no_mas() {
        let factor = TotpSecondFactor::new(&[7; 32]).expect("clave");
        let operator_id = Uuid::now_v7();
        let secret = b"12345678901234567890";
        let encrypted = factor.encrypt(&operator_id, secret).expect("cifrar");
        let code = code_for(secret, 1_000);
        let found = |second: i64| {
            factor
                .matching_step(&operator_id, &encrypted, &code, at(second))
                .expect("verificar")
        };
        assert_eq!(found(1_000 * 30), Some(1_000));
        assert_eq!(found(999 * 30), Some(1_000));
        assert_eq!(found(1_001 * 30), Some(1_000));
        assert_eq!(found(1_002 * 30), None);
        assert_eq!(found(998 * 30), None);
    }

    #[test]
    fn el_secreto_va_cifrado_y_atado_al_operador() {
        let factor = TotpSecondFactor::new(&[7; 32]).expect("clave");
        let operator_id = Uuid::now_v7();
        let secret = b"12345678901234567890";
        let encrypted = factor.encrypt(&operator_id, secret).expect("cifrar");
        assert!(!encrypted.windows(secret.len()).any(|part| part == secret));
        assert_eq!(
            factor.decrypt(&operator_id, &encrypted).expect("descifrar"),
            secret
        );
        assert!(factor.decrypt(&Uuid::now_v7(), &encrypted).is_err());
        let other_key = TotpSecondFactor::new(&[8; 32]).expect("clave");
        assert!(other_key.decrypt(&operator_id, &encrypted).is_err());
    }
}
