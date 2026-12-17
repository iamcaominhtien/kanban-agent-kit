//! The binary, driven from the outside. Every call is headless (`--dump-text`, `--shot`, a usage
//! error or `--help`): a test must never open a window on the machine of whoever runs it, so the
//! helper refuses any argument list that could start one.

use std::path::Path;
use std::process::{Command, Output};

const NAMES: [&str; 15] = [
    "Overview",
    "Projects",
    "Sessions",
    "SessionV2",
    "Usage",
    "Loaded",
    "Context",
    "Insights",
    "Live",
    "Settings",
    "States",
    "Palette",
    "Turnoff",
    "AiRun",
    "Agent",
];

/// A HOME of its own for every call, so a screen that reads real data never reads or writes the
/// `~/.claude*` of whoever runs the tests.
fn sandbox_home() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kit-app-cli-test-home-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp HOME");
    dir
}

fn app(args: &[&str]) -> Output {
    let headless = args
        .iter()
        .any(|a| matches!(*a, "--dump-text" | "--shot" | "--help" | "-h"));
    let bad_usage =
        args.iter().any(|a| !a.starts_with("--") && *a == "Nope") || args.contains(&"--bogus");
    assert!(
        headless || bad_usage,
        "refusing to start the app without a headless flag (it would open a window): {args:?}"
    );
    let home = sandbox_home();
    Command::new(env!("CARGO_BIN_EXE_kanban-kit-app"))
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .args(args)
        .output()
        .expect("the binary runs")
}

/// A screen a ticket has built has no "Not built yet" line: it draws cards.
fn is_built(name: &str) -> bool {
    let o = app(&["--sample", "--screen", name, "--dump-text"]);
    !text(&o).contains("Not built yet")
}

fn text(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn dump_text_prints_the_strings_of_the_overview_as_authored() {
    let o = app(&["--sample", "--screen", "Overview", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let lines: Vec<String> = text(&o).lines().map(str::to_string).collect();
    for want in [
        "Tổng quan",
        "Dự án",
        "Lịch sử phiên",
        "Usage & chi phí",
        "Đã tải, chưa dùng",
        "Start context",
        "Insights",
        "Live",
        "Cài đặt",
        "Nhảy tới…",
        "Sample data",
    ] {
        assert!(
            lines.iter().any(|l| l == want),
            "missing line {want:?} in {lines:?}"
        );
    }
    assert!(
        lines.iter().any(|l| l == "24.6M tokens"),
        "the overview is drawn"
    );
    assert!(!lines.iter().any(|l| l.starts_with("Not built yet")));
}

#[test]
fn the_sample_pill_is_printed_only_under_sample() {
    let o = app(&["--screen", "Overview", "--dump-text"]);
    assert_eq!(o.status.code(), Some(0));
    let t = text(&o);
    assert!(
        t.lines().any(|l| l == "Nhảy tới…"),
        "the shell was drawn: {t}"
    );
    assert!(!t.lines().any(|l| l == "Sample data"));
}

#[test]
fn every_screen_dumps_its_title_the_rail_and_the_placeholder() {
    for n in NAMES {
        let o = app(&["--sample", "--screen", n, "--dump-text"]);
        assert_eq!(o.status.code(), Some(0), "{n}");
        let t = text(&o);
        for rail in [
            "Tổng quan",
            "Dự án",
            "Lịch sử phiên",
            "Usage & chi phí",
            "Đã tải, chưa dùng",
            "Start context",
            "Insights",
            "Live",
            "Cài đặt",
        ] {
            assert!(t.lines().any(|l| l == rail), "{n}: rail item {rail}");
        }
        assert!(t.contains("Not built yet: KAK-") || is_built(n), "{n}");
    }
}

#[test]
fn an_unknown_screen_exits_2_and_lists_the_15_names() {
    let o = app(&["--screen", "Nope", "--dump-text"]);
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    for n in NAMES {
        assert!(err.contains(n), "{n} not listed in {err}");
    }
}

#[test]
fn an_unknown_flag_exits_2() {
    assert_eq!(app(&["--bogus"]).status.code(), Some(2));
}

#[test]
fn shot_into_a_file_exits_2_and_leaves_the_file_alone() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("afile");
    std::fs::write(&f, "keep").unwrap();
    let o = app(&[
        "--sample",
        "--screen",
        "Overview",
        "--shot",
        f.to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "keep");
}

fn png_size(p: &Path) -> (u32, u32) {
    let b = std::fs::read(p).unwrap();
    assert_eq!(&b[1..4], b"PNG");
    (
        u32::from_be_bytes(b[16..20].try_into().unwrap()),
        u32::from_be_bytes(b[20..24].try_into().unwrap()),
    )
}

#[test]
fn shot_writes_a_1440_by_810_picture_for_each_screen_and_creates_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("new").join("folder");
    let o = app(&["--sample", "--shot", out.to_str().unwrap()]);
    if o.status.code() == Some(1)
        && String::from_utf8_lossy(&o.stderr)
            .to_lowercase()
            .contains("adapter")
    {
        eprintln!("skipped: no GPU adapter for the headless renderer on this machine");
        return;
    }
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    for n in NAMES {
        assert_eq!(png_size(&out.join(format!("{n}.png"))), (1440, 810), "{n}");
        let layout: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(out.join(format!("{n}.layout.json"))).unwrap(),
        )
        .unwrap();
        assert!(
            layout["cards"].as_array().unwrap().is_empty() || is_built(n),
            "{n}: the placeholder draws no card"
        );
        let elements: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(out.join(format!("{n}.elements.json"))).unwrap(),
        )
        .unwrap();
        assert!(elements.as_array().unwrap().len() > 20, "{n}");
        // the placeholder draws no card; a screen that has been built draws its cards
        let placeholder = elements.as_array().unwrap().iter().any(|e| {
            e["text"]
                .as_str()
                .is_some_and(|s| s.starts_with("Not built yet: KAK-"))
        });
        assert_eq!(
            layout["cards"].as_array().unwrap().is_empty(),
            placeholder,
            "{n}: cards must be drawn exactly when the screen is built"
        );
    }
}

#[test]
fn help_prints_the_usage() {
    let o = app(&["--help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(text(&o).contains("--shot DIR"));
}

#[test]
fn shot_and_dump_text_together_exit_2() {
    let dir = tempfile::tempdir().unwrap();
    let o = app(&[
        "--screen",
        "Overview",
        "--dump-text",
        "--shot",
        dir.path().to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn shot_into_a_path_below_a_file_exits_2() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("afile");
    std::fs::write(&f, "keep").unwrap();
    for p in [format!("{}/", f.display()), format!("{}/sub", f.display())] {
        let o = app(&["--sample", "--screen", "Overview", "--shot", &p]);
        assert_eq!(o.status.code(), Some(2), "{p}");
    }
}

#[test]
fn shot_leaves_no_temporary_file_behind_and_names_the_path_on_failure() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let o = app(&[
        "--sample",
        "--screen",
        "Overview",
        "--shot",
        out.to_str().unwrap(),
    ]);
    if o.status.code() == Some(1)
        && String::from_utf8_lossy(&o.stderr)
            .to_lowercase()
            .contains("adapter")
    {
        eprintln!("skipped: no GPU adapter for the headless renderer on this machine");
        return;
    }
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let mut names: Vec<String> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "Overview.elements.json",
            "Overview.layout.json",
            "Overview.png"
        ]
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o555)).unwrap();
        let o = app(&[
            "--sample",
            "--screen",
            "Overview",
            "--shot",
            out.to_str().unwrap(),
        ]);
        std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755)).unwrap();
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(1));
        assert!(
            err.contains("Overview"),
            "the message names the file: {err}"
        );
    }
}
