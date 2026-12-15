//! The `Sessions` screen through the real binary. Every call is headless (`--dump-text`, `--shot`): a test
//! must never open a window, so the helper refuses any argument list without one of those flags.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const NAME: &str = "Sessions";

fn app(args: &[&str]) -> Output {
    assert!(
        args.iter().any(|a| matches!(*a, "--dump-text" | "--shot")),
        "refusing to start the app without a headless flag (it would open a window): {args:?}"
    );
    Command::new(env!("CARGO_BIN_EXE_kanban-kit-app"))
        .args(args)
        .output()
        .expect("the binary runs")
}

/// A runner without a GPU cannot draw a picture: the pictures are checked where there is one.
fn no_gpu(o: &Output) -> bool {
    o.status.code() != Some(0)
        && String::from_utf8_lossy(&o.stderr)
            .to_lowercase()
            .contains("adapter")
}

fn lines(o: &Output) -> Vec<String> {
    String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

fn fixture_projects() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kit-usage/tests/fixtures/home/.claude/projects")
}

fn board_strings() -> Vec<String> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("design/strings")
        .join(format!("{NAME}.json"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn sessions_has_every_board_string() {
    let o = app(&["--sample", "--screen", NAME, "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let have: Vec<String> = lines(&o).iter().map(|l| l.to_lowercase()).collect();
    let missing: Vec<String> = board_strings()
        .into_iter()
        .filter(|s| !have.contains(&s.to_lowercase()))
        .collect();
    assert!(
        missing.is_empty(),
        "board strings missing from --dump-text: {missing:?}"
    );
}

#[test]
fn sessions_writes_its_picture_layout_and_elements() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().to_str().unwrap();
    let o = app(&["--sample", "--screen", NAME, "--shot", out]);
    if no_gpu(&o) {
        return;
    }
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    for ext in ["png", "layout.json", "elements.json"] {
        assert!(
            dir.path().join(format!("{NAME}.{ext}")).is_file(),
            "{NAME}.{ext}"
        );
    }
    let layout: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join(format!("{NAME}.layout.json"))).unwrap(),
    )
    .unwrap();
    assert_eq!(
        layout["cards"].as_array().unwrap().len(),
        4,
        "the board has 4 cards"
    );
}

#[test]
fn sessions_on_the_fixture_folder_draws_without_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let p = fixture_projects();
    let o = app(&[
        "--projects",
        p.to_str().unwrap(),
        "--no-index",
        "--screen",
        NAME,
        "--shot",
        dir.path().to_str().unwrap(),
    ]);
    if no_gpu(&o) {
        return;
    }
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(dir.path().join(format!("{NAME}.png")).is_file());
    let d = app(&[
        "--projects",
        p.to_str().unwrap(),
        "--no-index",
        "--screen",
        NAME,
        "--dump-text",
    ]);
    assert_eq!(d.status.code(), Some(0));
    let t = lines(&d).join("\n");
    assert!(
        !t.contains("$-0.00") && !t.contains("Err(") && !t.contains("panicked"),
        "{t}"
    );
    assert!(!t.contains("Sample data"), "real data is not sample data");
}

#[test]
fn sessions_on_an_empty_folder_shows_the_empty_state_card() {
    let empty = tempfile::tempdir().unwrap();
    let shots = tempfile::tempdir().unwrap();
    let args = [
        "--projects",
        empty.path().to_str().unwrap(),
        "--no-index",
        "--screen",
        NAME,
    ];
    let mut shot = args.to_vec();
    shot.extend(["--shot", shots.path().to_str().unwrap()]);
    let o = app(&shot);
    if no_gpu(&o) {
        return;
    }
    assert_eq!(o.status.code(), Some(0));
    let mut dump = args.to_vec();
    dump.push("--dump-text");
    let o = app(&dump);
    assert_eq!(o.status.code(), Some(0));
    let l = lines(&o);
    assert!(l.iter().any(|s| s == "Dự án trống"), "{l:?}");
    assert!(
        !l.iter().any(|s| s == "0 phiên" || s == "$0.00"),
        "no zeros: {l:?}"
    );
}
