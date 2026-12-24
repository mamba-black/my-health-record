//! `clickcare operator …`: alta, baja y recuperación de operadores.

use crate::infrastructure::cli::OperatorCommand;
use app_core::domain::error::ClickCareError;
use platform::domain::error::PlatformError;
use platform::domain::operator::OperatorRole;
use platform::infrastructure::config::{PlatformConfig, operator_use_cases};
use std::io::Write;

/// Ejecuta el comando y escribe el resultado en `output`.
///
/// La URI de enrolamiento contiene el secreto: va a la terminal y nunca al log.
pub async fn run(
    command: OperatorCommand,
    database_url: &str,
    config: &PlatformConfig,
    output: &mut (dyn Write + Send),
) -> Result<(), PlatformError> {
    let operators = operator_use_cases(database_url, config).await?;
    let message = match command {
        OperatorCommand::Add { email, support } => {
            let role = if support {
                OperatorRole::Support
            } else {
                OperatorRole::Admin
            };
            enrollment_message(&operators.add(&email, role).await?)
        }
        OperatorCommand::ResetTotp { email } => {
            enrollment_message(&operators.reset_totp(&email).await?)
        }
        OperatorCommand::Disable { email } => {
            operators.disable(&email).await?;
            "Operador desactivado. Su sesión ya no es válida.".to_string()
        }
    };
    writeln!(output, "{message}")
        .map_err(|error| ClickCareError::generic(format!("No se pudo escribir: {error}")))?;
    Ok(())
}

fn enrollment_message(uri: &str) -> String {
    format!(
        "Agrega esta cuenta a tu app de autenticación. No se volverá a mostrar:\n\n{uri}\n\n\
         Si la app no abre el enlace, agrega la cuenta a mano con el valor de «secret»."
    )
}
