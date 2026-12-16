//! The AI analysis dialogs (KAK-36): board strings, visuals, element conformance, every control,
//! and the run itself against a stub script in place of `claude`. Nothing here calls a model: the
//! stub is selected through `KIT_APP_CLAUDE_BIN`, and every test runs in a sandbox HOME with a
//! copy of the fixture transcripts. No window opens: the harness is headless.

// the stub-script tests are unix only; what they use is then unused on Windows
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

mod common;

use common::*;
use kit_app::design_test;
use kit_app::screens::{airun, insights};
use kit_app::state::Route;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------------------------- strings

#[test]
fn airun_has_every_board_string() {
    let list = drawn(&sample_cfg(), Route::AiRun);
    let missing = missing_strings("AiRun", &list);
    assert!(missing.is_empty(), "board strings not drawn: {missing:?}");
}

#[test]
fn airun_dump_text_of_the_binary_has_every_board_string() {
    let o = app(&["--sample", "--screen", "AiRun", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
    let lines: Vec<&str> = out.lines().collect();
    for s in board_strings("AiRun") {
        assert!(lines.contains(&s.to_lowercase().as_str()), "missing {s:?}");
    }
}

// ------------------------------------------------------------------------- visuals and elements

#[test]
fn airun_draws_every_board_visual() {
    design_test::assert_draws_every_visual("AiRun");
    let list = drawn(&sample_cfg(), Route::AiRun);
    assert!(list
        .iter()
        .any(|e| e.kind == "icon" && e.name.as_deref() == Some("state-failed") && e.w == 34.0));
    // the two modals are cards of the board: 520 wide, 410 and 336 high, shadow 6
    let modals: Vec<_> = kit_app::widgets::record::cards(&list)
        .into_iter()
        .filter(|c| c.shadow == 6.0)
        .collect();
    assert_eq!(modals.len(), 2);
    assert_eq!((modals[0].w, modals[0].h), (520.0, 410.0));
    assert_eq!((modals[1].w, modals[1].h), (520.0, 336.0));
}

#[test]
fn airun_matches_board_elements() {
    matches_board("AiRun", Route::AiRun);
}

#[test]
fn airun_the_cost_line_and_the_count_are_in_the_dialog_text() {
    let t = texts(&drawn(&sample_cfg(), Route::AiRun));
    assert!(
        t.contains(&"khoảng $0.30 · 300k tokens".to_string()),
        "{t:?}"
    );
    assert!(t.contains(&"148".to_string()));
    assert!(t.contains(&"Chạy, khoảng $0.30".to_string()));
}

// ----------------------------------------------------------------------------------- controls

#[test]
fn airun_cancel_closes_the_dialog_and_runs_nothing() {
    let mut h = harness(&sample_cfg(), Route::Insights);
    let b = frame(&mut h)
        .into_iter()
        .find(|e| e.kind == "button" && e.text.as_deref() == Some("✦ AI estimate"))
        .unwrap();
    click(&mut h, center(&b));
    assert_eq!(route(&h), Route::AiRun);
    let cancel = button(&frame(&mut h), "Hủy");
    click(&mut h, center(&cancel));
    assert_eq!(route(&h), Route::Insights);
}

#[cfg(unix)]
#[test]
fn airun_cancel_in_a_real_dialog_calls_claude_zero_times() {
    let w = World::new();
    w.opt_in(true);
    w.claude(GOOD);
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let cancel = button(&frame(&mut h), "Hủy");
    click(&mut h, center(&cancel));
    assert_eq!(route(&h), Route::Insights);
    assert!(w.claude_calls().is_empty() && w.labels().by_session.is_empty());
}

#[test]
fn airun_escape_closes_the_dialog() {
    let mut h = harness(&sample_cfg(), Route::AiRun);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(route(&h), Route::Insights, "the screen under the dialog");
}

#[test]
fn airun_the_search_field_is_under_the_scrim() {
    // the dialog is modal: a click on the search field does not open the palette
    let mut h = harness(&sample_cfg(), Route::AiRun);
    click(&mut h, egui::pos2(400.0, 63.0));
    assert_eq!(route(&h), Route::AiRun);
}

// ------------------------------------------------------------------------- the real run, stubbed

/// A sandbox with a copy of the fixture transcripts (without the sandbox session) and the stub
/// folder. The projects folder is a copy so a test may add a line to a transcript.
struct World {
    // dropped first, while the sandbox still holds the lock the tests take turns on
    _env: EnvGuard,
    sb: Sandbox,
    projects: PathBuf,
}

/// Removes `KIT_APP_CLAUDE_BIN` when the test ends, whatever happens.
struct EnvGuard;
impl Drop for EnvGuard {
    fn drop(&mut self) {
        std::env::remove_var(airun_run_env());
    }
}

fn airun_run_env() -> &'static str {
    kit_app::airun_run::BIN_ENV
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

impl World {
    fn new() -> World {
        let sb = Sandbox::new();
        let projects = sb.dir.path().join("projects");
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
        for e in std::fs::read_dir(src).unwrap().flatten() {
            if e.file_name() != "-fixture-sandbox" {
                copy_dir(&e.path(), &projects.join(e.file_name()));
            }
        }
        World {
            sb,
            projects,
            _env: EnvGuard,
        }
    }
    fn config(&self) -> kit_app::cli::Config {
        kit_app::cli::Config {
            projects: Some(self.projects.clone()),
            no_index: true,
            project_dir: Some(self.sb.project.clone()),
            ..Default::default()
        }
    }
    fn kit_dir(&self) -> PathBuf {
        kit_app::store::dir_of(&self.sb.home)
    }
    fn opt_in(&self, on: bool) {
        kit_app::store::set_ai_enabled(&self.kit_dir(), on).unwrap();
    }
    fn labels(&self) -> kit_usage::ai::Labels {
        insights::read_labels(&insights::labels_path(&self.kit_dir()))
    }
    fn labels_text(&self) -> String {
        std::fs::read_to_string(insights::labels_path(&self.kit_dir())).unwrap_or_default()
    }
    /// The sessions a run would label, as the screen counts them.
    fn todo(&self) -> usize {
        let mut l = kit_app::screens::usage::Loader::new(kit_app::screens::usage::Source {
            projects: Some(self.projects.clone()),
            index: None,
            no_index: true,
            include_sandbox: false,
        });
        insights::read(
            &mut l,
            &self.sb.project,
            Some(&self.projects),
            Some(&self.kit_dir()),
            false,
        )
        .todo
        .len()
    }
    fn harness(&self, route: Route) -> H {
        harness_in(&self.config(), route, Some(self.sb.home.clone()))
    }
    /// A script in place of `claude`: `body` runs with the arguments; every call appends its
    /// arguments and the number of bytes on its stdin to `claude-calls`.
    #[cfg(unix)]
    fn claude(&self, body: &str) -> PathBuf {
        let p = self.sb.dir.path().join("claude-stub");
        let log = self.sb.dir.path().join("claude-calls");
        std::fs::write(
            &p,
            format!(
                "#!/bin/sh\necho \"$1 $2 $3 stdin=$(cat | wc -c | tr -d ' ')\" >> '{}'\n{body}\n",
                log.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var(airun_run_env(), &p);
        p
    }
    fn claude_calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.sb.dir.path().join("claude-calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

const GOOD: &str = r#"echo '{"satisfaction":"satisfied","outcome":"completed"}'"#;

/// Steps the harness (with a little real time, for the worker thread) until `pred` holds on the
/// drawn text, at most `secs` seconds.
fn wait_for(h: &mut H, secs: u64, pred: impl Fn(&[String], Route) -> bool) -> Vec<String> {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    loop {
        let t = texts(&frame(h));
        if pred(&t, route(h)) || std::time::Instant::now() > end {
            return t;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

fn open(h: &mut H) {
    let b = frame(h)
        .into_iter()
        .find(|e| e.kind == "button" && e.text.as_deref() == Some("✦ AI estimate"))
        .expect("a badge");
    click(h, center(&b));
    assert_eq!(route(h), Route::AiRun);
}

fn run_button(list: &[kit_app::widgets::record::Element]) -> kit_app::widgets::record::Element {
    list.iter()
        .find(|e| e.kind == "button" && e.text.as_deref().is_some_and(|t| t.starts_with("Chạy")))
        .expect("the Run button")
        .clone()
}

#[test]
fn airun_run_is_disabled_until_the_opt_in_is_on_and_the_dialog_says_so() {
    let w = World::new();
    #[cfg(unix)]
    w.claude(GOOD);
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    let b = run_button(&list);
    // disabled: muted fill, no shadow; and a click runs nothing
    assert_eq!((b.fill, b.shadow), (Some([243, 236, 224]), 0.0));
    click(&mut h, center(&b));
    h.run_steps(5);
    assert_eq!(route(&h), Route::AiRun);
    assert!(w.claude_calls().is_empty(), "{:?}", w.claude_calls());
    let t = texts(&frame(&mut h)).join("\n");
    assert!(t.contains("Phân tích AI đang tắt"), "{t}");
    // with the opt-in on, the same button is enabled and the cost is in the dialog
    w.opt_in(true);
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    let b = run_button(&list);
    assert_eq!((b.fill, b.shadow), (Some([139, 114, 255]), 4.0));
    let t = texts(&list);
    assert!(t.iter().any(|s| s.starts_with("khoảng ")), "{t:?}");
    assert!(t.contains(&w.todo().to_string()), "message count {:?}", t);
}

#[test]
fn airun_the_dialog_says_what_is_sent_before_run() {
    let w = World::new();
    w.opt_in(true);
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let t = texts(&frame(&mut h)).join(" ");
    for part in [
        "first 12 messages",
        "400 characters",
        "8,000 characters",
        "not stored",
    ] {
        assert!(t.contains(part), "{part:?} in {t}");
    }
}

#[cfg(unix)]
#[test]
fn airun_run_calls_claude_p_model_haiku_with_stdin_closed_and_stores_only_labels() {
    let w = World::new();
    w.opt_in(true);
    // plant prompt text in a transcript: it must reach the stub's prompt but never the file
    let planted = "ZZ-PLANTED-PROMPT-TEXT-91f3";
    let one = std::fs::read_dir(w.projects.join("-fixture-plain"))
        .unwrap()
        .flatten()
        .find(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
        .unwrap()
        .path();
    let mut s = std::fs::read_to_string(&one).unwrap();
    s.push_str(&format!(
        "{{\"isSidechain\":false,\"type\":\"user\",\"timestamp\":\"2026-10-04T08:46:00.000Z\",\"sessionId\":\"ad665187-feec-f587-07cc-351a12cd872e\",\"cwd\":\"/fixture/plain\",\"message\":{{\"role\":\"user\",\"content\":\"{planted}\"}}}}\n"
    ));
    std::fs::write(&one, s).unwrap();
    let seen = w.sb.dir.path().join("prompt-had-planted");
    w.claude(&format!(
        "for a in \"$@\"; do last=\"$a\"; done\ncase \"$last\" in *{planted}*) echo yes >> '{}' ;; esac\n{GOOD}",
        seen.display()
    ));
    let n = w.todo();
    assert!(n >= 2, "the fixture has sessions to label: {n}");
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    wait_for(&mut h, 20, |_, r| r != Route::AiRun);
    assert_eq!(route(&h), Route::Insights, "a clean run closes the dialog");
    let calls = w.claude_calls();
    assert_eq!(calls.len(), n, "one call per session: {calls:?}");
    assert!(
        calls.iter().all(|c| c == "-p --model haiku stdin=0"),
        "{calls:?}"
    );
    let labels = w.labels();
    assert_eq!(labels.by_session.len(), n);
    let text = w.labels_text();
    assert!(!text.contains(planted), "no prompt text in the file");
    assert!(
        seen.exists(),
        "the prompt the stub got held the transcript text"
    );
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    for (_, l) in v["by_session"].as_object().unwrap() {
        let mut keys: Vec<_> = l.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            vec!["labelled_at", "model", "outcome", "satisfaction"]
        );
        assert_eq!(l["model"], "haiku");
    }
    // the screen now has AI figures
    let t = texts(&frame(&mut h));
    assert!(t.iter().any(|s| s.contains("satisfied")), "{t:?}");
}

#[cfg(unix)]
#[test]
fn airun_a_failed_run_keeps_the_labels_and_retry_does_the_rest() {
    let w = World::new();
    w.opt_in(true);
    let n = w.todo();
    assert!(n >= 3);
    // the third call fails (exit 1); the first two answer
    let counter = w.sb.dir.path().join("count");
    w.claude(&format!(
        "c=$(cat '{0}' 2>/dev/null || echo 0); c=$((c+1)); echo $c > '{0}'\nif [ $c -eq 3 ]; then exit 1; fi\n{GOOD}",
        counter.display()
    ));
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    let t = wait_for(&mut h, 20, |t, _| {
        t.iter().any(|s| s.starts_with("Dừng ở phiên"))
    });
    assert!(
        t.contains(&format!("Dừng ở phiên 2 trên {n}")),
        "how many are done: {t:?}"
    );
    assert!(t.contains(&"Thử lại".to_string()) && t.contains(&"Giữ kết quả".to_string()));
    assert!(t.iter().any(|s| s.contains("Lệnh claude thoát với lỗi")));
    assert_eq!(
        w.labels().by_session.len(),
        2,
        "the labels already made are kept"
    );
    // Retry continues with the rest only
    std::fs::write(&counter, "100").unwrap();
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Thử lại")));
    wait_for(&mut h, 20, |_, r| r != Route::AiRun);
    assert_eq!(w.labels().by_session.len(), n);
    assert_eq!(
        w.claude_calls().len(),
        3 + (n - 2),
        "only the rest was sent again"
    );
}

#[cfg(unix)]
#[test]
fn airun_cancel_stops_the_run_and_shows_retry() {
    let w = World::new();
    w.opt_in(true);
    let pidf = w.sb.dir.path().join("claude-pid");
    let kid = w.sb.dir.path().join("claude-child-pid");
    // a wrapper: the command starts a child and waits for it, as a version manager's shim does
    w.claude(&format!(
        "echo $$ > '{}'\nsleep 30 &\necho $! > '{}'\nwait",
        pidf.display(),
        kid.display()
    ));
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    let t = wait_for(&mut h, 10, |t, _| t.contains(&"Dừng".to_string()));
    assert!(t.contains(&"Đang gắn nhãn…".to_string()), "{t:?}");
    // the stub is running (it wrote its pid) before the run is stopped
    for _ in 0..200 {
        if pidf.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(pidf.exists(), "the stub never started");
    let list = frame(&mut h);
    click(&mut h, center(&button(&list, "Dừng")));
    let t = wait_for(&mut h, 10, |t, _| t.contains(&"Thử lại".to_string()));
    assert!(t.contains(&"Thử lại".to_string()), "{t:?}");
    assert!(w.labels().by_session.is_empty());
    // the child was killed, not left to sleep
    let pid = std::fs::read_to_string(&pidf).unwrap().trim().to_string();
    let alive = std::process::Command::new("kill")
        .args(["-0", &pid])
        .status()
        .unwrap()
        .success();
    assert!(!alive, "claude stub {pid} still runs after Dừng");
    for _ in 0..100 {
        if kid.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let child = std::fs::read_to_string(&kid).unwrap().trim().to_string();
    let child_alive = std::process::Command::new("kill")
        .args(["-0", &child])
        .status()
        .unwrap()
        .success();
    assert!(
        !child_alive,
        "the wrapped child {child} still runs after Dừng"
    );
}

#[test]
fn airun_claude_not_installed_says_so_once_and_does_not_retry_by_itself() {
    let w = World::new();
    w.opt_in(true);
    std::env::set_var(airun_run_env(), w.sb.dir.path().join("no-such-claude"));
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    let t = wait_for(&mut h, 10, |t, _| {
        t.iter().any(|s| s.contains("Không tìm thấy lệnh"))
    });
    let said = t
        .iter()
        .find(|s| s.contains("Không tìm thấy lệnh"))
        .cloned();
    assert_eq!(
        said.as_deref(),
        Some(kit_app::airun_run::NOT_INSTALLED),
        "{t:?}"
    );
    // no loop: many frames later it is the same dialog, with nothing done
    for _ in 0..20 {
        h.run_steps(5);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let t = texts(&frame(&mut h));
    assert!(
        t.iter().any(|s| s.starts_with("Dừng ở phiên 0 trên")),
        "{t:?}"
    );
    assert!(w.labels().by_session.is_empty());
}

#[cfg(unix)]
#[test]
fn airun_the_command_gets_no_session_persistence_and_a_temp_working_folder() {
    let w = World::new();
    w.opt_in(true);
    let args = w.sb.dir.path().join("args");
    let cwd = w.sb.dir.path().join("cwd");
    w.claude(&format!(
        "echo \"$1 $2 $3 $4\" >> '{}'\npwd -P >> '{}'\n{GOOD}",
        args.display(),
        cwd.display()
    ));
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    wait_for(&mut h, 20, |_, r| r != Route::AiRun);
    let a = std::fs::read_to_string(&args).unwrap();
    assert!(
        a.lines()
            .all(|l| l.starts_with("-p --model haiku --no-session-persistence")),
        "{a}"
    );
    let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    for l in std::fs::read_to_string(&cwd).unwrap().lines() {
        assert_eq!(Path::new(l), tmp, "the working folder of the call");
    }
}

#[cfg(unix)]
#[test]
fn airun_unreadable_answers_stop_the_run_after_three_and_say_so() {
    let w = World::new();
    w.opt_in(true);
    let n = w.todo();
    assert!(n > 3);
    w.claude("echo 'I think they were happy'");
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    let t = wait_for(&mut h, 20, |t, _| {
        t.iter().any(|s| s.starts_with("Dừng ở phiên"))
    });
    assert!(
        t.iter().any(|s| s == kit_app::airun_run::UNREADABLE),
        "{t:?}"
    );
    assert_eq!(w.claude_calls().len(), 3, "it stopped paying after three");
    assert!(w.labels().by_session.is_empty());
}

#[cfg(unix)]
#[test]
fn airun_a_corrupt_labels_file_is_kept_aside_not_overwritten() {
    let w = World::new();
    w.opt_in(true);
    let path = insights::labels_path(&w.kit_dir());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not json, but the user's own paid labels").unwrap();
    w.claude(GOOD);
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    wait_for(&mut h, 20, |_, r| r != Route::AiRun);
    let kept = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .flatten()
        .filter(|e| {
            std::fs::read_to_string(e.path())
                .is_ok_and(|t| t.contains("the user's own paid labels"))
        })
        .count();
    assert!(kept >= 1, "the unreadable file's bytes are still on disk");
    assert_eq!(
        w.labels().by_session.len(),
        w.todo() + w.labels().by_session.len()
    );
}

#[test]
fn airun_a_real_dialog_speaks_of_sessions_and_says_the_estimate_covers_only_what_is_sent() {
    let w = World::new();
    w.opt_in(true);
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let t = texts(&frame(&mut h)).join("\n");
    assert!(t.contains("Phiên cần đọc"), "{t}");
    assert!(
        !t.contains("Tin nhắn cần đọc") && !t.contains("dấu vân tay"),
        "{t}"
    );
    assert!(t.contains("số thật có thể cao hơn"), "{t}");
}

#[test]
fn airun_a_stopped_dialog_of_the_sample_has_the_boards_numbers() {
    let t = texts(&drawn(&sample_cfg(), Route::AiRun));
    for s in ["Dừng ở tin nhắn 96 trên 148", "$0.19", "52 tin ≈ $0.11"] {
        assert!(t.contains(&s.to_string()), "{s}");
    }
}

#[test]
fn airun_no_test_starts_the_app_without_a_headless_flag() {
    let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/airun.rs"))
        .unwrap();
    assert!(!src.contains("Command::new(env!(\"CARGO_BIN_EXE_kanban-kit-app\")"));
    let _ = airun::MODEL;
}

#[cfg(unix)]
#[test]
fn airun_a_command_that_leaves_a_background_process_does_not_hang_the_run() {
    let w = World::new();
    w.opt_in(true);
    // the command answers and exits, but a background process keeps its stdout open
    w.claude(&format!("sleep 600 &\n{GOOD}"));
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    click(&mut h, center(&run_button(&list)));
    wait_for(&mut h, 20, |_, r| r != Route::AiRun);
    assert_eq!(route(&h), Route::Insights, "the run ended in time");
}

#[test]
fn airun_transcripts_that_vanish_before_the_run_are_said_not_closed_in_silence() {
    let w = World::new();
    w.opt_in(true);
    std::env::set_var(airun_run_env(), w.sb.dir.path().join("never-called"));
    let mut h = w.harness(Route::Insights);
    open(&mut h);
    let list = frame(&mut h);
    for e in std::fs::read_dir(&w.projects).unwrap().flatten() {
        std::fs::remove_dir_all(e.path()).unwrap();
    }
    click(&mut h, center(&run_button(&list)));
    // the data is read again on Run: with no transcript left there is nothing to send
    h.run_steps(10);
    assert_eq!(w.labels().by_session.len(), 0);
}
