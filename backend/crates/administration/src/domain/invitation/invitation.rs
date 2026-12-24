use app_core::domain::access::MembershipRole;
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Sin `0`, `O`, `1` ni `I`, para dictarlo sin dudas. Son 32 caracteres.
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LENGTH: usize = 8;
pub const VALID_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitationStatus {
    Active,
    Redeemed,
    Expired,
    Revoked,
}

/// Invitación de una clínica para un rol. Sirve una sola vez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitation {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub role: MembershipRole,
    /// Segundos Unix.
    pub expires_at: i64,
    pub issued_by: Uuid,
    pub issued_at: i64,
    pub redeemed_by: Option<Uuid>,
    pub redeemed_at: Option<i64>,
    pub revoked_by: Option<Uuid>,
    pub revoked_at: Option<i64>,
}

impl Invitation {
    /// Se invita solo como médico o recepcionista.
    pub fn invitable(role: MembershipRole) -> bool {
        matches!(
            role,
            MembershipRole::Practitioner | MembershipRole::Receptionist
        )
    }

    pub fn status(&self, now: i64) -> InvitationStatus {
        if self.redeemed_at.is_some() {
            InvitationStatus::Redeemed
        } else if self.revoked_at.is_some() {
            InvitationStatus::Revoked
        } else if self.expires_at <= now {
            InvitationStatus::Expired
        } else {
            InvitationStatus::Active
        }
    }
}

/// Código `XXXX-XXXX` a partir del azar del sistema que trae un UUID v4.
pub fn new_code() -> String {
    let random = Uuid::new_v4().into_bytes();
    // Los bytes 6 y 8 llevan la versión y la variante: no son azar.
    let code: String = [0, 1, 2, 3, 4, 5, 7, 9]
        .iter()
        .map(|index| char::from(ALPHABET[usize::from(random[*index] % 32)]))
        .collect();
    format!("{}-{}", &code[..4], &code[4..])
}

/// Resumen con el que se guarda y se busca. `None` si no tiene forma de código.
pub fn code_hash(typed: &str) -> Option<String> {
    let code: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (code.len() == CODE_LENGTH).then(|| {
        Sha256::digest(code.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_codigo_no_tiene_caracteres_ambiguos() {
        for _ in 0..200 {
            let code = new_code();
            assert_eq!(code.len(), 9);
            assert!(!code.chars().any(|c| "0O1I".contains(c)), "{code}");
        }
    }

    #[test]
    fn se_puede_escribir_con_o_sin_guion_y_en_minusculas() {
        let expected = code_hash("K7M2-QX9P");
        assert!(expected.is_some());
        assert_eq!(code_hash("k7m2qx9p"), expected);
        assert_eq!(code_hash(" k7m2 qx9p "), expected);
        assert_eq!(code_hash("K7M2"), None);
    }

    #[test]
    fn el_estado_se_deriva() {
        let mut invitation = Invitation {
            id: Uuid::now_v7(),
            organization_id: Uuid::now_v7(),
            role: MembershipRole::Receptionist,
            expires_at: 100,
            issued_by: Uuid::now_v7(),
            issued_at: 0,
            redeemed_by: None,
            redeemed_at: None,
            revoked_by: None,
            revoked_at: None,
        };
        assert_eq!(invitation.status(99), InvitationStatus::Active);
        assert_eq!(invitation.status(100), InvitationStatus::Expired);
        invitation.revoked_at = Some(50);
        assert_eq!(invitation.status(99), InvitationStatus::Revoked);
    }
}
