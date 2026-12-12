use clap::Parser;
use kit_cli::cli::{self, Cli, Cmd};
use std::io::IsTerminal;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if kit_cli::hook::wanted(&args) {
        kit_cli::hook::run();
    }
    let cli = Cli::parse();
    let res = match &cli.cmd {
        Some(Cmd::List) => cli::run_list(&cli),
        Some(Cmd::Status) => cli::run_status(&cli),
        Some(Cmd::Enable(t)) => cli::run_toggle(&cli, t, true),
        Some(Cmd::Disable(t)) => cli::run_toggle(&cli, t, false),
        Some(Cmd::Context(a)) => cli::run_context(&cli, a),
        Some(Cmd::Tui) => kit_cli::tui::run(&cli),
        Some(Cmd::Bundles) => cli::run_bundles(&cli),
        Some(Cmd::Install(a)) => cli::run_install(&cli, a),
        Some(Cmd::Uninstall(a)) => cli::run_uninstall(&cli, a),
        Some(Cmd::Kanban(a)) => cli::run_kanban(&cli, a),
        Some(Cmd::Limits(a)) => cli::run_limits(&cli, a),
        Some(Cmd::Memory) => cli::run_memory(&cli),
        Some(Cmd::Agent(a)) => cli::run_agent(&cli, a),
        Some(Cmd::SubagentModel(a)) => cli::run_subagent_model(&cli, a),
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
