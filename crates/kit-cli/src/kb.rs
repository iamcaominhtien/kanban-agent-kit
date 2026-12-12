//! `kanban-kit kb ...`: runs before the main argument parser, like `hook`, because its words and
//! flags are its own (see `kit_core::kb`).

use std::io::Write;
use std::process::ExitCode;

/// Run `kb` with the words after `kb`; prints the answer, or `error: ...` and the exit code.
pub fn run(args: &[String]) -> ExitCode {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let res = kit_core::kb::run(args, &mut input, &mut out);
    let _ = out.flush();
    match res {
        Ok(()) => ExitCode::SUCCESS,
        // `kb show ... | head -1`: the reader went away, which is not an error of ours.
        Err(e) if e.to_string().contains("Broken pipe") => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {}", kit_core::kb::render::clean(&e.to_string()));
            ExitCode::from(e.exit_code() as u8)
        }
    }
}
