//! The `kanban-kit` library: the commands, the terminal UI and the agent-limit hook that main runs.
pub mod auto;
/// The command-line parser (clap) and the commands behind each subcommand.
pub mod cli;
pub mod hook;
pub mod kb;
/// The terminal UI that `kanban-kit` opens with no command, or with `tui`.
pub mod tui;
pub mod usage;
pub mod wiki;
