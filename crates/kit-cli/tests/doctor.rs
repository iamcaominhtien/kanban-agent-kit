//! `kanban-kit doctor`: the manifest set against the disk, and the one repair it makes.
mod common;
use common::*;
use serde_json::Value;

fn git_project(sb: &Sb, name: &str) -> std::path::PathBuf {
    let d = sb.home().join(name);
    std::fs::create_dir_all(&d).unwrap();
    assert!(std::process::Command::new("git")
        .args(["init", "-q", "."])
        .current_dir(&d)
        .status()
        .unwrap()
        .success());
    d
}

fn records(sb: &Sb) -> Vec<Value> {
    let t = sb.read(&sb.home().join(".claude/kanban-kit/manifest.json"));
    let v: Value = serde_json::from_str(&t).unwrap();
    v["installs"].as_array().cloned().unwrap_or_default()
}

#[test]
fn doctor_reports_records_of_projects_that_are_gone_and_fix_forgets_only_those() {
    let sb = Sb::new();
    sb.ok(&["install", "lean-agents", "--scope", "project", "--shared"]);
    let other = git_project(&sb, "gone-soon");
    let o = sb.run_in(
        &other,
        &["install", "kanban-ticket", "--scope", "project", "--shared"],
    );
    assert!(o.status.success(), "{}", se(&o));
    assert_eq!(records(&sb).len(), 2);
    std::fs::remove_dir_all(&other).unwrap();

    let t = sb.ok(&["doctor"]);
    assert!(t.contains("the project folder is gone"), "{t}");
    assert!(t.contains("kanban-kit doctor --fix"), "{t}");
    let j = sb.json(&["doctor", "--json"]);
    assert_eq!(j["orphans"], 1);

    let agent = sb.proj().join(".claude/agents/kk-advisor.md");
    assert!(agent.is_file());
    sb.ok(&["doctor", "--fix"]);
    let left = records(&sb);
    assert_eq!(left.len(), 1, "only the record of the missing project goes");
    assert_eq!(left[0]["bundle"], "lean-agents");
    assert!(
        agent.is_file(),
        "files of a project that exists are never touched"
    );
    assert!(sb.ok(&["doctor"]).contains("Nothing to fix"));
    assert!(sb.ok(&["doctor", "--fix"]).contains("nothing to forget"));
}

#[test]
fn doctor_finds_files_without_a_record_and_adopt_records_them() {
    let sb = Sb::new();
    sb.ok(&["install", "lean-agents", "--scope", "user"]);
    // an interrupted install: the files are there, the manifest never was written
    std::fs::remove_file(sb.home().join(".claude/kanban-kit/manifest.json")).unwrap();
    let t = sb.ok(&["doctor"]);
    assert!(
        t.contains("no install record") && t.contains("lean-agents") && t.contains("--adopt"),
        "{t}"
    );
    sb.ok(&["install", "lean-agents", "--scope", "user", "--adopt"]);
    let t = sb.ok(&["doctor"]);
    assert!(!t.contains("no install record"), "{t}");
    // the version is whatever the bundle ships, so a version bump does not break this test
    let manifest: Value =
        serde_json::from_str(include_str!("../../../bundles/lean-agents/bundle.json")).unwrap();
    let version = manifest["version"]
        .as_str()
        .expect("bundle.json has a version");
    assert!(
        t.contains(&format!("lean-agents {version}  user  ok")),
        "{t}"
    );
}

#[test]
fn installing_into_a_project_in_a_temporary_folder_says_the_record_will_outlive_it() {
    let sb = Sb::new(); // the sandbox is a temporary folder
    let o = sb.run(&["install", "lean-agents", "--scope", "project", "--shared"]);
    assert!(o.status.success(), "{}", se(&o));
    assert!(
        se(&o).contains("temporary folder") && se(&o).contains("doctor --fix"),
        "{}",
        se(&o)
    );
    let o = sb.run(&["install", "lean-agents", "--scope", "user"]);
    assert!(o.status.success(), "{}", se(&o));
    assert!(!se(&o).contains("temporary folder"), "{}", se(&o));
}

fn manifest_path(sb: &Sb) -> std::path::PathBuf {
    sb.home().join(".claude/kanban-kit/manifest.json")
}

/// Rewrite the manifest: `f` gets the list of records.
fn edit_records(sb: &Sb, f: impl FnOnce(&mut Vec<Value>)) {
    let mut v: Value = serde_json::from_str(&sb.read(&manifest_path(sb))).unwrap();
    let mut list = v["installs"].as_array().cloned().unwrap();
    f(&mut list);
    v["installs"] = Value::Array(list);
    sb.write(
        &manifest_path(sb),
        &serde_json::to_string_pretty(&v).unwrap(),
    );
}

#[cfg(unix)]
#[test]
fn doctor_fix_keeps_a_record_when_its_folder_is_unreadable_not_gone() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let locked = sb.home().join("locked");
    let p = locked.join("p");
    std::fs::create_dir_all(&p).unwrap();
    assert!(std::process::Command::new("git")
        .args(["init", "-q", "."])
        .current_dir(&p)
        .status()
        .unwrap()
        .success());
    let o = sb.run_in(
        &p,
        &["install", "kanban-ticket", "--scope", "project", "--shared"],
    );
    assert!(o.status.success(), "{}", se(&o));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let restore =
        || std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    if std::fs::read_dir(&locked).is_ok() {
        restore(); // running as root: a mode cannot hide the folder, nothing to test
        return;
    }
    let before = records(&sb).len();
    let t = sb.ok(&["doctor"]);
    let j = sb.json(&["doctor", "--fix", "--json"]);
    restore();
    assert!(!t.contains("project folder is gone"), "{t}");
    assert!(
        t.contains("cannot be reached") || t.contains("cannot be confirmed"),
        "{t}"
    );
    assert_eq!(j["orphans"], 0, "{j}");
    assert_eq!(
        records(&sb).len(),
        before,
        "an unreadable folder is not a gone one"
    );
}

#[test]
fn doctor_fix_keeps_records_it_cannot_prove_gone() {
    let sb = Sb::new();
    sb.ok(&["install", "lean-agents", "--scope", "user"]);
    let real_file = records(&sb)[0]["files"][0]["path"].clone();
    edit_records(&sb, |l| {
        // a drive that is not connected
        let mut a = l[0].clone();
        a["project"] = Value::String(format!("/Volumes/kk-not-mounted-{}/p", std::process::id()));
        a["files"] = Value::Array(vec![]);
        a["hooks"] = Value::Array(vec![]);
        l.push(a);
        // the project folder is gone but one of the files it installed is still there
        let mut b = l[0].clone();
        b["project"] = Value::String(sb.home().join("vanished").to_string_lossy().into_owned());
        b["files"] = Value::Array(vec![serde_json::json!({ "path": real_file })]);
        b["hooks"] = Value::Array(vec![]);
        l.push(b);
    });
    let j = sb.json(&["doctor", "--fix", "--json"]);
    assert_eq!(j["orphans"], 0, "{j}");
    assert_eq!(records(&sb).len(), 3, "nothing was forgotten");
}

#[test]
fn doctor_fix_keeps_a_backup_of_the_manifest_and_prints_one_json_document() {
    let sb = Sb::new();
    sb.ok(&["install", "lean-agents", "--scope", "user"]);
    edit_records(&sb, |l| {
        let mut a = l[0].clone();
        a["project"] = Value::String(sb.home().join("vanished").to_string_lossy().into_owned());
        a["files"] = Value::Array(vec![]);
        a["hooks"] = Value::Array(vec![]);
        l.push(a);
    });
    let o = sb.run(&["--json", "doctor", "--fix"]);
    assert!(o.status.success(), "{}", se(&o));
    let out = so(&o);
    serde_json::from_str::<Value>(&out)
        .unwrap_or_else(|e| panic!("not one JSON document: {e}\n{out}"));
    assert_eq!(records(&sb).len(), 1);
    let kept: Vec<_> = std::fs::read_dir(sb.home().join(".claude/backups/kanban-kit"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("manifest.json"))
        .collect();
    assert!(!kept.is_empty(), "no manifest backup: {kept:?}");
}

#[cfg(unix)]
#[test]
fn doctor_sees_an_interrupted_install_of_a_bundle_that_only_has_hooks() {
    use std::os::unix::fs::PermissionsExt;
    let sb = Sb::new();
    let bin = sb.home().join("kk-fake");
    std::fs::write(&bin, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    sb.ok(&[
        "install",
        "limit-agents",
        "--scope",
        "user",
        "--hook-command",
        bin.to_str().unwrap(),
    ]);
    std::fs::remove_file(manifest_path(&sb)).unwrap();
    let t = sb.ok(&["doctor"]);
    assert!(
        t.contains("limit-agents") && t.contains("no install record"),
        "{t}"
    );
}

#[test]
fn the_temporary_folder_note_waits_for_a_real_install() {
    let sb = Sb::new();
    let o = sb.run(&[
        "--dry-run",
        "install",
        "lean-agents",
        "--scope",
        "project",
        "--shared",
    ]);
    assert!(o.status.success(), "{}", se(&o));
    assert!(!se(&o).contains("temporary folder"), "{}", se(&o));
}
