//! `kanban-kit hook agent-limit`: the entry point Claude Code runs. It is handled before the
//! argument parser: whatever happens (bad arguments, garbage on stdin, a panic) the process
//! exits 0, because any other exit code from a hook can block the user's tool calls.
use kit_core::limits::{handle, HookCtx};
use std::io::Read;

/// Largest hook input read from stdin, in bytes. A bigger input is ignored.
const MAX_INPUT: u64 = 8 * 1024 * 1024;

/// Does this command line ask for the hook? (`kanban-kit hook ...`)
pub fn wanted(args: &[String]) -> bool {
    args.get(1).map(String::as_str) == Some("hook")
}

/// Reads the hook input from stdin and exits with 0, whatever happens.
pub fn run() -> ! {
    let out = std::panic::catch_unwind(|| {
        // Read on a helper thread: a caller that never closes stdin must not hold us past
        // Claude Code's own timeout (the spawn is allowed then).
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let ok = std::io::stdin()
                .take(MAX_INPUT + 1)
                .read_to_end(&mut bytes)
                .is_ok();
            let _ = tx.send(ok.then_some(bytes));
        });
        let bytes = rx
            .recv_timeout(std::time::Duration::from_secs(3))
            .ok()
            .flatten()?;
        if bytes.len() as u64 > MAX_INPUT {
            return None;
        }
        let input = String::from_utf8(bytes).ok()?;
        let ctx = HookCtx::from_process()?;
        handle(&ctx, &input)
    })
    .unwrap_or(None);
    if let Some(text) = out {
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{text}"); // a closed pipe must not panic
    }
    std::process::exit(0)
}
