//! Words the user types on the command line that are also names of the board's fields: a flag
//! (`--status`) or a command (`kb status KEY done`). Typed here once; the board's own keys are in
//! `fields`.

/// `--status`, and the `status` command.
pub const STATUS: &str = "status";
/// `--type`.
pub const TYPE: &str = "type";
/// `--priority`.
pub const PRIORITY: &str = "priority";
/// `--title`.
pub const TITLE: &str = "title";
