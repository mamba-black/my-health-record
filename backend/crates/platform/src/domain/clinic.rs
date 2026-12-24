use crate::domain::error::PlatformError;
use app_core::domain::access::{ClinicStatus, MembershipRole, MembershipStatus, ProfileField};
use uuid::Uuid;

/// Clínicas por página, como máximo.
pub const MAX_PAGE: u32 = 50;

/// Clínica como cliente de la plataforma. Nunca lleva datos de pacientes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clinic {
    pub id: Uuid,
    pub network_id: Uuid,
    pub name: String,
    pub legal_name: Option<String>,
    pub tax_id: Option<String>,
    pub subdomain: String,
    pub custom_domain: Option<String>,
    pub status: ClinicStatus,
    pub owner_user_id: Uuid,
    /// Datos de la clínica que faltan para activarla.
    pub missing_fields: Vec<ProfileField>,
    pub suspension: Option<Suspension>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suspension {
    pub reason: Option<String>,
    pub at: Option<jiff::Timestamp>,
    /// Estado al que vuelve si se reactiva.
    pub previous_status: ClinicStatus,
}

/// Dueño de la clínica, para contactarlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClinicOwner {
    pub name: String,
    pub email: String,
}

/// Persona del personal de una clínica. Nunca es un paciente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaffMember {
    pub membership_id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: MembershipRole,
    pub status: MembershipStatus,
    /// Colegiatura confirmada y activación pedida: solo importa en médicos.
    pub ready_to_practice: bool,
    /// La cuenta entera está bloqueada, en todas las clínicas.
    pub account_blocked: bool,
}

/// Actividad, solo como totales.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Activity {
    pub active_practitioners: u32,
    /// Citas creadas en el mes calendario de Lima, también las canceladas.
    pub appointments_this_month: u32,
}

/// Actividad de la clínica y de toda su red, que es la que cuenta para el plan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClinicActivity {
    pub clinic: Activity,
    pub network: Activity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClinicDetail {
    pub clinic: Clinic,
    pub owner: Option<ClinicOwner>,
    pub activity: ClinicActivity,
    pub staff: Vec<StaffMember>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClinicSearch {
    /// Nombre, enlace, dominio o RUC. Vacío: todas.
    pub text: String,
    /// Última clínica de la página anterior.
    pub before_id: Option<Uuid>,
    /// Entre 1 y [`MAX_PAGE`]; cero pide el máximo.
    pub limit: u32,
}

impl ClinicSearch {
    pub fn page_size(&self) -> u32 {
        match self.limit {
            0 => MAX_PAGE,
            limit => limit.min(MAX_PAGE),
        }
    }
}

/// Enlaces de la plataforma que ninguna clínica puede usar.
const RESERVED_SUBDOMAINS: [&str; 5] = ["app", "api", "admin", "www", "static"];

/// Enlace en minúsculas: letras, números y guiones, sin reservados.
pub fn normalize_subdomain(raw: &str) -> Result<String, PlatformError> {
    let subdomain = raw.trim().to_lowercase();
    let valid = !subdomain.is_empty()
        && subdomain.len() <= 63
        && !subdomain.starts_with('-')
        && !subdomain.ends_with('-')
        && subdomain
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && !RESERVED_SUBDOMAINS.contains(&subdomain.as_str());
    if valid {
        Ok(subdomain)
    } else {
        Err(PlatformError::InvalidSubdomain)
    }
}

/// Clínica que el administrador crea para un dueño.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewClinic {
    pub name: String,
    pub subdomain: String,
    pub owner_email: String,
    pub given_name: String,
    pub family_name: Option<String>,
}

/// Dominio en minúsculas, sin protocolo, puerto ni ruta (`miclinica.com`).
pub fn normalize_domain(raw: &str) -> Result<String, PlatformError> {
    let domain = raw.trim().to_lowercase();
    let labels: Vec<&str> = domain.split('.').collect();
    let valid_label = |label: &&str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    };
    // Una dirección IP no es un dominio: su última etiqueta es numérica.
    let valid = domain.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(valid_label)
        && labels
            .last()
            .is_some_and(|label| label.bytes().any(|byte| byte.is_ascii_alphabetic()));
    if valid {
        Ok(domain)
    } else {
        Err(PlatformError::InvalidDomain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::normaliza(" MiClinica.com ", Some("miclinica.com"))]
    #[case::subdominio("citas.mi-clinica.com.pe", Some("citas.mi-clinica.com.pe"))]
    #[case::con_protocolo("https://miclinica.com", None)]
    #[case::con_puerto("miclinica.com:443", None)]
    #[case::con_ruta("miclinica.com/inicio", None)]
    #[case::sin_punto("localhost", None)]
    #[case::ip("192.168.1.10", None)]
    #[case::punto_final("miclinica.com.", None)]
    #[case::guion("-clinica.com", None)]
    #[case::vacio("", None)]
    fn normaliza_y_valida_el_dominio(#[case] raw: &str, #[case] expected: Option<&str>) {
        assert_eq!(normalize_domain(raw).ok().as_deref(), expected);
    }
}
