use clap::Parser;
use kit_cli::cli::{self, Cli, Cmd};
use std::io::IsTerminal;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let res = match &cli.cmd {
        Some(Cmd::List) => cli::run_list(&cli),
        Some(Cmd::Status) => cli::run_status(&cli),
        Some(Cmd::Enable(t)) => cli::run_toggle(&cli, t, true),
        Some(Cmd::Disable(t)) => cli::run_toggle(&cli, t, false),
        Some(Cmd::Context(a)) => cli::run_context(&cli, a),
        Some(Cmd::Tui) => kit_cli::tui::run(&cli),
        None if std::io::stdout().is_terminal() => kit_cli::tui::run(&cli),
        None => cli::run_list(&cli),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if !matches!(e, kit_core::KitError::Interrupted) {
                eprintln!("error: {e}");
            }
            ExitCode::from(e.exit_code() as u8)
        }
    }
}
