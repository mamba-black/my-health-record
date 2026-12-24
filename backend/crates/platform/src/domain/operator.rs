use crate::domain::error::PlatformError;
use uuid::Uuid;

/// Intentos fallidos que bloquean el ingreso.
pub const MAX_FAILED_ATTEMPTS: i32 = 5;
/// Ventana en que se cuentan los fallos y duración del bloqueo.
pub const LOCK_MINUTES: i64 = 15;

/// Qué puede hacer un operador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperatorRole {
    /// Todo. Es el dueño de la plataforma.
    Admin,
    /// Solo ayuda: ver clínicas, bloquear, invitar y soporte temporal.
    Support,
}

impl OperatorRole {
    pub fn code(self) -> &'static str {
        match self {
            OperatorRole::Admin => "ADMIN",
            OperatorRole::Support => "SUPPORT",
        }
    }

    /// Un código desconocido se trata como el rol con menos permisos.
    pub fn from_code(code: &str) -> Self {
        match code {
            "ADMIN" => OperatorRole::Admin,
            _ => OperatorRole::Support,
        }
    }
}

/// Operador de la plataforma. No es una cuenta de `identity` ni pertenece a una red.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operator {
    pub id: Uuid,
    pub email: String,
    /// Identificador de su cuenta de Google, fijado en el primer ingreso.
    pub google_sub: Option<String>,
    /// Secreto del segundo factor, cifrado.
    pub encrypted_secret: Vec<u8>,
    /// Último paso de tiempo usado: un código no sirve dos veces.
    pub last_step: Option<i64>,
    pub active: bool,
    pub role: OperatorRole,
}

impl Operator {
    /// Exige el rol de administrador de la plataforma.
    pub fn require_admin(&self) -> Result<(), PlatformError> {
        match self.role {
            OperatorRole::Admin => Ok(()),
            OperatorRole::Support => Err(PlatformError::AdminOnly),
        }
    }

    /// Puede ingresar con esa cuenta de Google.
    pub fn accepts_google_account(&self, google_sub: &str) -> bool {
        self.active
            && self
                .google_sub
                .as_deref()
                .is_none_or(|bound| bound == google_sub)
    }
}

/// Correo en minúsculas. Solo admite caracteres que no hay que escapar en la URI de
/// enrolamiento.
pub fn normalize_email(raw: &str) -> Result<String, PlatformError> {
    let email = raw.trim().to_lowercase();
    let valid = email.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain.contains('.')
            && !domain.starts_with('.')
            && !domain.ends_with('.')
            && !domain.contains('@')
    }) && email
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "@._+-".contains(character));
    if valid {
        Ok(email)
    } else {
        Err(PlatformError::InvalidEmail(raw.trim().to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::normaliza(" Ana@Example.COM ", Some("ana@example.com"))]
    #[case::sin_arroba("ana", None)]
    #[case::sin_dominio("ana@", None)]
    #[case::dos_arrobas("ana@x@example.com", None)]
    #[case::caracteres_de_uri("ana?secret=x@example.com", None)]
    fn normaliza_y_valida_el_correo(#[case] raw: &str, #[case] expected: Option<&str>) {
        assert_eq!(normalize_email(raw).ok().as_deref(), expected);
    }

    #[rstest]
    #[case::primer_ingreso(None, true, true)]
    #[case::misma_cuenta(Some("sub-1"), true, true)]
    #[case::otra_cuenta(Some("sub-2"), true, false)]
    #[case::desactivado(Some("sub-1"), false, false)]
    fn solo_acepta_la_cuenta_de_google_fijada(
        #[case] bound: Option<&str>,
        #[case] active: bool,
        #[case] expected: bool,
    ) {
        let operator = Operator {
            id: Uuid::now_v7(),
            email: "ana@example.com".to_string(),
            google_sub: bound.map(str::to_string),
            encrypted_secret: vec![],
            last_step: None,
            active,
            role: OperatorRole::Admin,
        };
        assert_eq!(operator.accepts_google_account("sub-1"), expected);
    }
}
