//! What the tests of the loaded screen and the Turn off dialog share. Everything is headless; the
//! tests that read a configuration or write one run under a sandbox HOME of their own (a temp
//! folder), never the real `~/.claude*`.

#![allow(dead_code)]

use kit_app::app::App;
use kit_app::cli::Config;
use kit_app::state::Route;
use kit_app::widgets::record::{self, Element};
use kit_app::{design_test, shot};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Mutex, MutexGuard, OnceLock};

pub const FIXTURE: &str = "../kit-usage/tests/fixtures/home/.claude/projects";

/// The fixture folder as an absolute path (for a command that runs in another folder).
pub fn fixture_abs() -> String {
    std::fs::canonicalize(FIXTURE)
        .expect("the fixture folder")
        .display()
        .to_string()
}

pub fn sample_cfg() -> Config {
    Config {
        sample: true,
        ..Default::default()
    }
}

pub fn drawn(cfg: &Config, route: Route) -> Vec<Element> {
    shot::draw(cfg, route, false)
        .expect("the screen draws")
        .elements
}

pub fn texts(list: &[Element]) -> Vec<String> {
    record::texts(list)
}

/// The binary, headless only: refuses an argument list that could open a window.
pub fn app(args: &[&str]) -> Output {
    assert!(
        args.contains(&"--dump-text") || args.contains(&"--shot"),
        "refusing to start the app without a headless flag: {args:?}"
    );
    Command::new(env!("CARGO_BIN_EXE_kanban-kit-app"))
        .args(args)
        .output()
        .expect("the binary runs")
}

pub fn board_strings(name: &str) -> Vec<String> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("design/strings/{name}.json"));
    let text = std::fs::read_to_string(p).expect("strings file");
    serde_json::from_str(&text).expect("strings json")
}

pub fn missing_strings(name: &str, list: &[Element]) -> Vec<String> {
    let have: Vec<String> = texts(list).iter().map(|s| s.to_lowercase()).collect();
    board_strings(name)
        .into_iter()
        .filter(|s| !have.contains(&s.to_lowercase()))
        .collect()
}

pub fn matches_board(name: &str, route: Route) {
    let r =
        design_test::match_elements(&design_test::load_board(name), &drawn(&sample_cfg(), route));
    println!(
        "{name} element match: {}/{} ({:.1} per cent); unmatched: {:#?}",
        r.matched,
        r.total,
        r.ratio() * 100.0,
        r.unmatched
    );
    design_test::assert_report(name, &r, design_test::MIN_MATCHED);
}

// ------------------------------------------------------------------------------------ harness

pub type H = egui_kittest::Harness<'static, App>;

pub fn harness(cfg: &Config, route: Route) -> H {
    harness_in(cfg, route, None)
}

/// As `harness`, with the app's own files under `home` (a sandbox) instead of the user's.
pub fn harness_in(cfg: &Config, route: Route, home: Option<PathBuf>) -> H {
    record::begin();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 810.0))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(300)
        .with_context_setup(shot::setup)
        .build_ui_state(
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            App::new_in(cfg, route, home),
        );
    h.run();
    h
}

/// The elements of the latest frame.
pub fn frame(h: &mut H) -> Vec<Element> {
    h.run_steps(3);
    record::take();
    record::begin();
    h.run_steps(1);
    let list = record::take();
    record::begin();
    list
}

pub fn click(h: &mut H, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.run_steps(2);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        h.run_steps(2);
    }
}

pub fn center(e: &Element) -> egui::Pos2 {
    egui::pos2(e.x + e.w / 2.0, e.y + e.h / 2.0)
}

/// The Turn off buttons of the latest frame, top to bottom.
pub fn turn_off_buttons(list: &[Element]) -> Vec<Element> {
    let mut v: Vec<Element> = list
        .iter()
        .filter(|e| e.kind == "button" && e.text.as_deref() == Some("Turn off"))
        .cloned()
        .collect();
    v.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
    v
}

pub fn button(list: &[Element], label: &str) -> Element {
    list.iter()
        .find(|e| e.kind == "button" && e.text.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no button {label:?} in {:?}", texts(list)))
        .clone()
}

/// The route the app is on.
pub fn route(h: &H) -> Route {
    h.state().state.route
}

// ------------------------------------------------------------------------------------- sandbox

static LOCK: Mutex<()> = Mutex::new(());
static REAL_HOME: OnceLock<Option<std::ffi::OsString>> = OnceLock::new();

/// A HOME of its own for one test: a project folder, a user skill folder and a `~/.claude.json`
/// that keeps `computer-use` enabled for the project. Tests that use one run one at a time (HOME
/// is the process's), and the real HOME comes back afterwards.
pub struct Sandbox {
    pub dir: tempfile::TempDir,
    pub home: PathBuf,
    pub project: PathBuf,
    _guard: MutexGuard<'static, ()>,
    real_home: Option<std::ffi::OsString>,
}

impl Sandbox {
    pub fn new() -> Sandbox {
        let guard = LOCK.lock().unwrap_or_else(|p| p.into_inner());
        // build the CLI first, while cargo still sees the real HOME
        let kit = real_kit();
        let real_home = REAL_HOME.get_or_init(|| std::env::var_os("HOME")).clone();
        let dir = tempfile::tempdir().expect("temp dir");
        let root = dir.path().canonicalize().expect("canonical temp dir");
        let home = root.join("home");
        let project = root.join("proj");
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        for n in [
            "legacy-deploy-v1",
            "old-changelog",
            "tmp-notes",
            "jira-sync-beta",
        ] {
            let d = home.join(".claude/skills").join(n);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("SKILL.md"),
                format!("---\nname: {n}\ndescription: a skill of the test fixture\n---\nBody of {n}, a few words so it has a size.\n"),
            )
            .unwrap();
        }
        // built as JSON, so a path with backslashes (Windows) is escaped
        let cfg = serde_json::json!({
            "projects": {
                project.display().to_string(): {
                    "allowedTools": [],
                    "enabledMcpServers": ["computer-use"],
                    "disabledMcpServers": [],
                    "hasTrustDialogAccepted": true
                }
            }
        })
        .to_string();
        std::fs::write(home.join(".claude.json"), cfg).unwrap();
        std::env::set_var("HOME", &home);
        std::env::set_var("KANBAN_KIT_BIN", kit);
        Sandbox {
            dir,
            home,
            project,
            _guard: guard,
            real_home,
        }
    }

    /// What a write of ours would leave in the real HOME (the one the process started with): the
    /// names in its backup folder and the modification time of its manifest. A running Claude Code
    /// rewrites `~/.claude.json` itself, so that file is not a fair witness.
    pub fn real_traces(&self) -> (Vec<String>, Option<std::time::SystemTime>) {
        let Some(home) = self.real_home.clone().map(PathBuf::from) else {
            return (vec![], None);
        };
        let mut names: Vec<String> = std::fs::read_dir(home.join(".claude/backups/kanban-kit"))
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        let manifest = std::fs::metadata(home.join(".claude/kanban-kit/manifest.json"))
            .and_then(|m| m.modified())
            .ok();
        (names, manifest)
    }

    pub fn claude_json(&self) -> PathBuf {
        self.home.join(".claude.json")
    }

    /// The app config for the fixture transcripts and this project, nothing saved on disk.
    pub fn config(&self) -> Config {
        Config {
            projects: Some(FIXTURE.into()),
            no_index: true,
            project_dir: Some(self.project.clone()),
            ..Default::default()
        }
    }

    /// Put a stub in place of `kanban-kit`: a shell script with `body`; it gets the arguments and
    /// writes a line per call to `calls` in the sandbox.
    #[cfg(unix)]
    pub fn stub(&self, body: &str) -> PathBuf {
        let p = self.dir.path().join("kanban-kit-stub");
        let calls = self.dir.path().join("calls");
        std::fs::write(
            &p,
            format!("#!/bin/sh\necho \"$@\" >> '{}'\n{body}\n", calls.display()),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("KANBAN_KIT_BIN", &p);
        p
    }

    /// The calls the stub saw, one line each.
    pub fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        std::env::remove_var("KANBAN_KIT_BIN");
        match &self.real_home {
            Some(h) => std::env::set_var("HOME", h),
            None => std::env::remove_var("HOME"),
        }
    }
}

/// The `kanban-kit` binary of this workspace, built (or found up to date) once through cargo, which
/// reports where it put it: the target folder's layout is cargo's business, not ours.
pub fn real_kit() -> PathBuf {
    static BIN: OnceLock<PathBuf> = OnceLock::new();
    BIN.get_or_init(|| {
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let out = Command::new(cargo)
            .args([
                "build",
                "-p",
                "kit-cli",
                "--locked",
                "--bin",
                "kanban-kit",
                "--message-format=json",
            ])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stderr(std::process::Stdio::null())
            .output()
            .expect("cargo builds kanban-kit");
        assert!(
            out.status.success(),
            "cannot build kanban-kit for the tests"
        );
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok())
            .filter(|v| v["reason"] == "compiler-artifact" && v["target"]["name"] == "kanban-kit")
            .filter_map(|v| v["executable"].as_str().map(PathBuf::from))
            .next_back()
            .expect("cargo reports the kanban-kit executable")
    })
    .clone()
}
