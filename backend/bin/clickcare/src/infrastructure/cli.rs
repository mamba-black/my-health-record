use clap::{Parser, Subcommand};

/// Argumentos de línea de comandos para el ejecutable `clickcare`.
#[derive(Parser, Debug, Clone, PartialEq, Eq)]
#[command(
    name = "clickcare",
    version,
    about = "Servidor backend de My Health Record (ClickCare)"
)]
pub struct Cli {
    /// Habilita el worker del contexto acotado de administración.
    #[arg(
        short = 'e',
        long,
        env,
        overrides_with = "disable_administration_worker",
        help = "Habilitar el worker de administración"
    )]
    pub enable_administration_worker: bool,

    /// Deshabilita el worker del contexto acotado de administración.
    #[arg(
        short = 'd',
        long,
        env,
        overrides_with = "enable_administration_worker",
        help = "Deshabilitar el worker de administración"
    )]
    pub disable_administration_worker: bool,

    /// Sin comando, arranca el servidor.
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Gestiona los operadores de la plataforma.
    #[command(subcommand)]
    Operator(OperatorCommand),
}

#[derive(Subcommand, Debug, Clone, PartialEq, Eq)]
pub enum OperatorCommand {
    /// Da de alta a un operador y muestra una vez su segundo factor.
    Add {
        /// Correo de su cuenta de Google.
        email: String,
        /// Rol de soporte: solo tareas de ayuda. Sin esto, es administrador.
        #[arg(long)]
        support: bool,
    },
    /// Desactiva a un operador.
    Disable { email: String },
    /// Cambia el segundo factor de un operador que perdió su dispositivo.
    ResetTotp { email: String },
}

impl Cli {
    /// Indica si el worker de administración debe arrancar.
    ///
    /// Por defecto (cuando no se especifica `--enable-administration-worker` ni
    /// `--disable-administration-worker`), el worker **sí** se arranca (`true`).
    pub fn is_administration_worker_enabled(&self) -> bool {
        !self.disable_administration_worker
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_enables_administration_worker() {
        let cli = Cli::parse_from(["clickcare"]);
        assert!(!cli.enable_administration_worker);
        assert!(!cli.disable_administration_worker);
        assert!(cli.is_administration_worker_enabled());
    }

    #[test]
    fn operator_commands_are_parsed() {
        let cli = Cli::parse_from(["clickcare", "operator", "reset-totp", "ana@example.com"]);
        assert_eq!(
            cli.command,
            Some(Command::Operator(OperatorCommand::ResetTotp {
                email: "ana@example.com".to_string()
            }))
        );
        assert_eq!(Cli::parse_from(["clickcare"]).command, None);
    }

    #[test]
    fn test_explicit_enable_flag() {
        let cli = Cli::parse_from(["clickcare", "--enable-administration-worker"]);
        assert!(cli.enable_administration_worker);
        assert!(!cli.disable_administration_worker);
        assert!(cli.is_administration_worker_enabled());

        let cli_short = Cli::parse_from(["clickcare", "-e"]);
        assert!(cli_short.enable_administration_worker);
        assert!(!cli_short.disable_administration_worker);
        assert!(cli_short.is_administration_worker_enabled());
    }

    #[test]
    fn test_explicit_disable_flag() {
        let cli = Cli::parse_from(["clickcare", "--disable-administration-worker"]);
        assert!(!cli.enable_administration_worker);
        assert!(cli.disable_administration_worker);
        assert!(!cli.is_administration_worker_enabled());

        let cli_short = Cli::parse_from(["clickcare", "-d"]);
        assert!(!cli_short.enable_administration_worker);
        assert!(cli_short.disable_administration_worker);
        assert!(!cli_short.is_administration_worker_enabled());
    }

    #[test]
    fn test_override_disable_then_enable() {
        let cli = Cli::parse_from([
            "clickcare",
            "--disable-administration-worker",
            "--enable-administration-worker",
        ]);
        assert!(cli.enable_administration_worker);
        assert!(!cli.disable_administration_worker);
        assert!(cli.is_administration_worker_enabled());
    }

    #[test]
    fn test_override_enable_then_disable() {
        let cli = Cli::parse_from([
            "clickcare",
            "--enable-administration-worker",
            "--disable-administration-worker",
        ]);
        assert!(!cli.enable_administration_worker);
        assert!(cli.disable_administration_worker);
        assert!(!cli.is_administration_worker_enabled());
    }
}
