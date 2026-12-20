//! The AI labelling run behind the AI analysis dialog: `claude -p --model <model>` once per
//! session with stdin closed, on a worker thread, so the screen keeps drawing. Each label is
//! written to `ai-labels.json` as soon as it is made (the labels of a run that stops are kept),
//! and only labels are stored, never text. A failure stops the run once: nothing retries by
//! itself, the dialog offers Retry. The command is `claude`, or the program named by
//! `KIT_APP_CLAUDE_BIN`, which exists so a test can stand in a stub script; the app never sets it.

use kit_usage::ai::{self, Labels};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The environment variable that names the program run in place of `claude` (tests only).
pub const BIN_ENV: &str = "KIT_APP_CLAUDE_BIN";

/// The environment variable that names the program run in place of `agy` (tests only).
pub const AGY_BIN_ENV: &str = "KIT_APP_AGY_BIN";

/// The sentence for a `claude` that is not installed.
pub const NOT_INSTALLED: &str =
    "Không tìm thấy lệnh `claude`. Cài Claude Code và đăng nhập (chạy `claude` một lần), rồi bấm Thử lại.";
/// The sentence for an `agy` that is not installed.
pub const AGY_NOT_INSTALLED: &str =
    "Không tìm thấy lệnh `agy`. Cài Antigravity CLI và đăng nhập, rồi bấm Thử lại.";
/// The sentence for a `claude` that exited with an error.
pub const FAILED: &str = "Lệnh claude thoát với lỗi. Hãy kiểm tra tài khoản rồi thử lại.";
/// The sentence for an `agy` that exited with an error.
pub const AGY_FAILED: &str = "Lệnh agy thoát với lỗi. Hãy kiểm tra tài khoản rồi thử lại.";
/// The sentence for answers that were not the two labels.
pub const UNREADABLE: &str =
    "Claude trả lời nhưng không theo dạng nhãn nên chưa lưu gì cho các phiên đó. Thử lại sau, hoặc đổi model.";
/// The sentence for unreadable Antigravity answers.
pub const AGY_UNREADABLE: &str =
    "Antigravity trả lời nhưng không theo dạng nhãn nên chưa lưu gì cho các phiên đó. Thử lại sau, hoặc đổi model.";
/// The sentence for a run the user stopped.
pub const CANCELLED: &str = "Anh đã dừng lần chạy. Các nhãn đã có vẫn được giữ.";

/// How far a run is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// Sessions this run is to label.
    pub total: usize,
    /// Sessions labelled so far.
    pub done: usize,
    /// Sessions whose answer was not the two labels (nothing was stored for them, but the call was
    /// paid for).
    pub failed: usize,
    /// Sessions whose transcript could not be read (no call was made for them).
    pub skipped: usize,
    /// The worker has ended (finished, failed or stopped).
    pub finished: bool,
    /// Why it stopped early: a sentence that says what to do; `None` for a clean end.
    pub error: Option<String>,
    /// The user asked it to stop.
    pub cancelled: bool,
}

/// A run in flight: the progress the worker writes and the flag that stops it.
#[derive(Clone)]
pub struct Run {
    /// The progress, shared with the worker thread.
    progress: Arc<Mutex<Progress>>,
    /// Set to ask the worker to stop.
    cancel: Arc<AtomicBool>,
}

impl Run {
    /// The progress now.
    pub fn progress(&self) -> Progress {
        self.progress
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }
    /// Asks the worker to stop: the command in flight is killed and no other starts.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

/// The program that stands for `claude`: read once when a run starts, so a run never changes
/// program half way (and a test's stub is never swapped for the real command by another test).
pub fn program_from_env() -> String {
    program_from_env_for(kit_core::Harness::Claude)
}

/// The CLI program to invoke for `harness` (`claude` or `agy`, overridable in tests).
pub fn program_from_env_for(harness: kit_core::Harness) -> String {
    match harness {
        kit_core::Harness::Claude => {
            std::env::var(BIN_ENV).unwrap_or_else(|_| "claude".to_string())
        }
        kit_core::Harness::Antigravity => std::env::var(AGY_BIN_ENV)
            .or_else(|_| std::env::var(BIN_ENV))
            .unwrap_or_else(|_| "agy".to_string()),
    }
}

/// The most answers in a row that may be unreadable before the run stops (each one was paid for).
pub const MAX_UNREADABLE_IN_A_ROW: usize = 3;

/// Kills the command and everything it started: the command runs in its own process group, so a
/// wrapper script (a version manager's shim) does not leave `claude` running and spending.
fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

/// One call of `claude -p` or `agy -p` with stdin closed. Polls so a cancel kills it.
fn call(
    harness: kit_core::Harness,
    prog: &str,
    prompt: &str,
    model: &str,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let mut cmd = Command::new(prog);
    match harness {
        kit_core::Harness::Claude => {
            // `--no-session-persistence`: the run must not add sessions of its own to the history
            // it measures; the working folder is a temp one, so no project file or hook loads
            cmd.args(["-p", "--model", model, "--no-session-persistence", prompt]);
        }
        kit_core::Harness::Antigravity => {
            let mapped = match model {
                "haiku" => "flash_lite",
                "sonnet" => "flash",
                "opus" => "pro",
                other => other,
            };
            cmd.args(["-p", "--model", mapped, prompt]);
        }
    }
    cmd.current_dir(std::env::temp_dir());
    let (not_inst, failed, bin_label) = match harness {
        kit_core::Harness::Claude => (NOT_INSTALLED, FAILED, "claude"),
        kit_core::Harness::Antigravity => (AGY_NOT_INSTALLED, AGY_FAILED, "agy"),
    };
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                not_inst.to_string()
            } else {
                format!("Không chạy được lệnh `{bin_label}` ({e}). Kiểm tra cài đặt rồi thử lại.")
            }
        })?;
    let mut out = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut out, &mut s);
        s
    });
    let status = loop {
        if cancel.load(Ordering::SeqCst) {
            kill_tree(&mut child);
            let _ = child.wait();
            // not joined: a grandchild of the killed command may still hold the pipe open, and the
            // reader ends with it; the stop must not wait for that
            drop(reader);
            return Err(CANCELLED.to_string());
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                kill_tree(&mut child);
                let _ = child.wait();
                return Err(format!(
                    "Không chạy được lệnh `{bin_label}` (lỗi khi chờ nó: {e})."
                ));
            }
        }
    };
    // anything the command left behind in its group is stopped, so the pipe closes and the read ends
    kill_tree(&mut child);
    let text = reader.join().unwrap_or_default();
    if status.success() {
        Ok(text)
    } else {
        Err(failed.to_string())
    }
}

/// Starts labelling `todo` (session id and transcript path) with `model`, storing into the labels
/// file `labels`. `on_change` is called after each step (the screen repaints from it).
pub fn start(
    prog: String,
    todo: Vec<(String, PathBuf)>,
    model: String,
    today: String,
    labels: PathBuf,
    on_change: impl Fn() + Send + 'static,
) -> Run {
    start_for(
        kit_core::Harness::Claude,
        prog,
        todo,
        model,
        today,
        labels,
        on_change,
    )
}

/// Harness-aware variant of `start`.
pub fn start_for(
    harness: kit_core::Harness,
    prog: String,
    todo: Vec<(String, PathBuf)>,
    model: String,
    today: String,
    labels: PathBuf,
    on_change: impl Fn() + Send + 'static,
) -> Run {
    let run = Run {
        progress: Arc::new(Mutex::new(Progress {
            total: todo.len(),
            ..Default::default()
        })),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    let r = run.clone();
    std::thread::spawn(move || {
        let set = |f: &dyn Fn(&mut Progress)| {
            f(&mut r.progress.lock().unwrap_or_else(|p| p.into_inner()));
            on_change();
        };
        // a labels file that cannot be read is moved aside before the first save, so the labels
        // in it are never overwritten (the `.bak` of the next save would hold only our own)
        kit_usage::keep_unreadable(&labels, |b| serde_json::from_slice::<Labels>(b).is_ok());
        let mut stored: Labels = std::fs::read(&labels)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let backend = |p: &str| call(harness, &prog, p, &model, &r.cancel);
        let (unreadable_msg, bin_label) = match harness {
            kit_core::Harness::Claude => (UNREADABLE, "claude"),
            kit_core::Harness::Antigravity => (AGY_UNREADABLE, "agy"),
        };
        let mut unreadable_in_a_row = 0usize;
        for (sid, path) in todo {
            if r.cancel.load(Ordering::SeqCst) {
                break;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                set(&|p| p.skipped += 1);
                continue;
            };
            match ai::label_one(&backend, &bytes, &model, &today) {
                Ok(l) => {
                    stored.by_session.insert(sid, l);
                    if let Err(e) = save(&labels, &stored) {
                        set(&|p| p.error = Some(e.clone()));
                        break;
                    }
                    unreadable_in_a_row = 0;
                    set(&|p| p.done += 1);
                }
                Err(e)
                    if e == CANCELLED
                        || e == FAILED
                        || e == AGY_FAILED
                        || e == NOT_INSTALLED
                        || e == AGY_NOT_INSTALLED
                        || e.starts_with("Không chạy được") =>
                {
                    set(&|p| p.error = Some(e.clone()));
                    break;
                }
                Err(_) => {
                    unreadable_in_a_row += 1;
                    set(&|p| p.failed += 1);
                    if unreadable_in_a_row >= MAX_UNREADABLE_IN_A_ROW {
                        set(&|p| p.error = Some(unreadable_msg.to_string()));
                        break;
                    }
                }
            }
        }
        let cancelled = r.cancel.load(Ordering::SeqCst);
        set(&|p| {
            if p.error.is_none() && p.done == 0 && p.failed == 0 && p.skipped > 0 {
                p.error = Some(format!(
                    "Không đọc được bản ghi của các phiên cần gắn nhãn (file đã bị xóa hay đổi quyền?). Chưa gọi {bin_label} lần nào."
                ));
            }
            if p.error.is_none() && p.failed > 0 {
                p.error = Some(unreadable_msg.to_string());
            }
            p.finished = true;
            p.cancelled = cancelled;
            if cancelled && p.error.is_none() {
                p.error = Some(CANCELLED.to_string());
            }
        });
    });
    run
}

/// Writes the labels the safe way (the old file is kept as `.bak`).
fn save(path: &Path, l: &Labels) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(l).map_err(|e| e.to_string())?;
    kit_usage::write_keeping_backup(path, &bytes).map_err(|e| {
        format!(
            "Không ghi được {}: {e}. Các nhãn đã làm chưa được lưu.",
            path.display()
        )
    })
}
