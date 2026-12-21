//! `kanban-kit hook <name>`: the entry point Claude Code and Antigravity run. It is handled before
//! the argument parser: whatever happens (bad arguments, garbage on stdin, a panic) the process
//! exits 0, because any other exit code from a hook can block the user's tool calls.
use kit_core::limits::{handle, handle_antigravity, HookCtx};
use std::io::Read;

/// Largest hook input read from stdin, in bytes. A bigger input is ignored.
const MAX_INPUT: u64 = 8 * 1024 * 1024;

/// Parse `(is_antigravity, hook_name)` from `args` when this invocation is a hook call.
fn parse_hook_args(args: &[String]) -> Option<(bool, String)> {
    let mut is_agy = std::env::var("KANBAN_KIT_AGENT")
        .ok()
        .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "antigravity" | "agy"));
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--agent" {
            if let Some(v) = args.get(i + 1) {
                is_agy = matches!(v.to_ascii_lowercase().as_str(), "antigravity" | "agy");
            }
            i += 2;
            continue;
        }
        if let Some(v) = args[i].strip_prefix("--agent=") {
            is_agy = matches!(v.to_ascii_lowercase().as_str(), "antigravity" | "agy");
            i += 1;
            continue;
        }
        if args[i] == "hook" {
            let name = args
                .get(i + 1)
                .cloned()
                .unwrap_or_else(|| "agent-limit".into());
            return Some((is_agy, name));
        }
        return None;
    }
    None
}

/// Does this command line ask for the hook? (`kanban-kit [--agent ...] hook ...`)
pub fn wanted(args: &[String]) -> bool {
    parse_hook_args(args).is_some()
}

/// Reads the hook input from stdin and exits with 0, whatever happens.
pub fn run() -> ! {
    let args: Vec<String> = std::env::args().collect();
    let (is_agy, hook_name) = parse_hook_args(&args).unwrap_or((false, "agent-limit".into()));
    let out = std::panic::catch_unwind(|| {
        // Read on a helper thread: a caller that never closes stdin must not hold us past
        // the harness timeout (the spawn/stop is allowed then).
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
        if is_agy && hook_name == "end-check" {
            return kit_core::antigravity::handle_end_check(&input);
        }
        if hook_name == "no-attribution" {
            return kit_core::attribution::handle(&input);
        }
        let ctx = HookCtx::from_process()?;
        if is_agy {
            handle_antigravity(&ctx, &input)
        } else {
            handle(&ctx, &input)
        }
    })
    .unwrap_or(None);
    if let Some(text) = out {
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{text}"); // a closed pipe must not panic
    }
    std::process::exit(0)
}
