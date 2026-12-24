mod infrastructure;

use crate::infrastructure::cli::{Cli, Command};
use crate::infrastructure::log::init_observability;
use crate::infrastructure::{run_operator_command, start_server};
use clap::Parser;
use dotenvy::dotenv;
use std::io::Write;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();

    let cli = Cli::parse();
    if let Some(Command::Operator(command)) = cli.command {
        // Sin log: su salida es para la terminal y no debe mezclarse con el segundo factor.
        if let Err(error) = run_operator_command(command).await {
            writeln!(std::io::stderr(), "{error}")?;
            std::process::exit(1);
        }
        return Ok(());
    }
    init_observability();
    let enable_administration_worker = cli.is_administration_worker_enabled();

    start_server(None, enable_administration_worker).await?;

    Ok(())
}
