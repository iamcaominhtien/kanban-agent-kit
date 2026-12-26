//! The `kanban-kit` program: reads the command line and runs the chosen command.
use clap::Parser;
use kit_cli::cli::{self, Cli, Cmd};
use std::io::IsTerminal;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if kit_cli::hook::wanted(&args) {
        kit_cli::hook::run();
    }
    if args.get(1).map(String::as_str) == Some("kb") {
        return kit_cli::kb::run(&args[2..]);
    }
    let cli = Cli::parse();
    let res = match &cli.cmd {
        Some(Cmd::List) => cli::run_list(&cli),
        Some(Cmd::Status) => cli::run_status(&cli),
        Some(Cmd::Enable(t)) => cli::run_toggle(&cli, t, true),
        Some(Cmd::Disable(t)) => cli::run_toggle(&cli, t, false),
        Some(Cmd::Context(a)) => cli::run_context(&cli, a),
        Some(Cmd::Tui(a)) => kit_cli::tui::run(&cli, &a.mcp_name),
        Some(Cmd::Bundles) => cli::run_bundles(&cli),
        Some(Cmd::Install(a)) => cli::run_install(&cli, a),
        Some(Cmd::Uninstall(a)) => cli::run_uninstall(&cli, a),
        Some(Cmd::Kanban(a)) => cli::run_kanban(&cli, a),
        Some(Cmd::Limits(a)) => cli::run_limits(&cli, a),
        Some(Cmd::Memory) => cli::run_memory(&cli),
        Some(Cmd::Doctor(a)) => cli::run_doctor(&cli, a),
        Some(Cmd::App(a)) => kit_cli::usage::run_app(&cli, a, cli.json),
        Some(Cmd::Usage(a)) => kit_cli::usage::run(&cli, a, cli.json),
        Some(Cmd::Kb(a)) => return kit_cli::kb::run(&a.args),
        Some(Cmd::Setups { cmd }) => kit_cli::auto::run_setups(&cli, cmd),
        Some(Cmd::Jobs { cmd }) => kit_cli::auto::run_jobs(&cli, cmd),
        Some(Cmd::Inbox { cmd }) => kit_cli::auto::run_inbox(&cli, cmd),
        Some(Cmd::Wiki { cmd }) => kit_cli::wiki::run_wiki(&cli, cmd),
        Some(Cmd::Agent(a)) => cli::run_agent(&cli, a),
        Some(Cmd::SubagentModel(a)) => cli::run_subagent_model(&cli, a),
        Some(Cmd::Autocompact(a)) => cli::run_autocompact(&cli, a),
        None if std::io::stdout().is_terminal() => kit_cli::tui::run(&cli, "kanban"),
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
