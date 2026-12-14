//! Setups through the engine: install, remove, the shapes of files before and after.
use kit_core::install::Op;
use kit_core::paths::Env;
use kit_core::setup::{SetupDef, SetupInstall, SetupRemove};
use kit_core::Engine;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Sb {
    _d: tempfile::TempDir,
    root: PathBuf,
    env: Env,
}

fn git(cwd: &Path, args: &[&str]) {
    assert!(
        Command::new("git")
            .arg("-C")
            .arg(cwd)
            .args(args)
            .status()
            .unwrap()
            .success(),
        "git {args:?}"
    );
}

fn sb() -> Sb {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("home/.claude")).unwrap();
    fs::create_dir_all(root.join("proj")).unwrap();
    git(&root.join("proj"), &["init", "-q"]);
    git(&root.join("proj"), &["config", "user.email", "t@t"]);
    git(&root.join("proj"), &["config", "user.name", "t"]);
    git(
        &root.join("proj"),
        &["commit", "-q", "--allow-empty", "-m", "init"],
    );
    let env = Env::new(root.join("home"), &root.join("proj"));
    Sb { _d: d, root, env }
}

/// Every file and folder under the sandbox (not .git objects) with a content hash.
fn snap(root: &Path) -> BTreeMap<String, String> {
    fn walk(base: &Path, p: &Path, out: &mut BTreeMap<String, String>) {
        let Ok(rd) = fs::read_dir(p) else { return };
        for e in rd.flatten() {
            let path = e.path();
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if rel.starts_with("proj/.git/objects")
                || rel.starts_with("proj/.git/logs")
                || rel.starts_with("proj/.git/refs")
                || rel.ends_with(".git/index")
                || rel.ends_with(".git/HEAD")
                || rel.ends_with(".git/config")
                || rel.ends_with(".git/description")
                || rel.contains(".git/hooks/") && rel.ends_with(".sample")
                || rel.ends_with(".git/COMMIT_EDITMSG")
            {
                continue;
            }
            if path.is_dir() {
                out.insert(format!("{rel}/"), "dir".into());
                walk(base, &path, out);
            } else {
                out.insert(
                    rel,
                    kit_core::install::sha_hex(&fs::read_to_string(&path).unwrap_or_default()),
                );
            }
        }
    }
    let mut m = BTreeMap::new();
    walk(root, root, &mut m);
    m
}

fn full_def() -> SetupDef {
    SetupDef::parse(
        r#"{"id":"docs-sync","version":"1","description":"all kinds","artifacts":[
          {"kind":"block","dest":"personal-project","id":"notes","text":"Convert docs after commit.\nSecond line."},
          {"kind":"exclude","line":"/.kk/"},
          {"kind":"git-hook","event":"post-commit"},
          {"kind":"job","job":{"id":"docs-sync","enabled":true,"trigger":{"type":"git","event":"post-commit","repo":"/x"},
             "work":{"preset":"docs","repo":"/x","command":"kakemono convert {input} -o {output}","output_dir":".kk/converted"}}},
          {"kind":"schedule-record","name":"nightly","note":"made in Desktop"}
        ]}"#,
    )
    .unwrap()
}

fn install_op(def: SetupDef) -> Op {
    Op::SetupInstall(SetupInstall {
        def,
        binary: PathBuf::from("/opt/kit/kanban-kit"),
        allow_tracked_hook: false,
        replace: false,
    })
}

#[test]
fn install_then_remove_restores_every_byte() {
    let s = sb();
    // pre-existing user hook and notes file
    let hooks = s.root.join("proj/.git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(
        hooks.join("post-commit"),
        "#!/bin/sh\necho mine\necho also mine\n",
    )
    .unwrap();
    let before = snap(&s.root);
    let eng = Engine::new(s.env.clone());
    let (plan, _w) = eng.apply_ops(&[install_op(full_def())]).unwrap();
    assert!(plan.changed());
    let after = snap(&s.root);
    let hook = fs::read_to_string(hooks.join("post-commit")).unwrap();
    assert!(
        hook.starts_with("#!/bin/sh\necho mine\necho also mine\n"),
        "{hook}"
    );
    assert!(hook.contains("kanban-kit:begin setup=docs-sync hook=post-commit"));
    assert!(hook.contains("jobs fire --event post-commit"));
    let notes = fs::read_to_string(s.root.join("proj/CLAUDE.local.md")).unwrap();
    assert!(notes.contains("kanban-kit:begin setup=docs-sync block=notes"));
    let ex = fs::read_to_string(s.root.join("proj/.git/info/exclude")).unwrap();
    assert!(ex.lines().any(|l| l == "/.kk/"));
    assert!(ex.lines().any(|l| l == "/CLAUDE.local.md"));
    assert!(s
        .root
        .join("home/.claude/kanban-kit/jobs/docs-sync.json")
        .exists());
    assert_ne!(before, after);

    let (_plan, _w) = eng
        .apply_ops(&[Op::SetupRemove(SetupRemove {
            id: "docs-sync".into(),
        })])
        .unwrap();
    let back = snap(&s.root);
    // the kit state dir stays (manifest), everything else is as before
    let strip = |m: &BTreeMap<String, String>| -> BTreeMap<String, String> {
        m.iter()
            .filter(|(k, _)| {
                !k.starts_with("home/.claude/kanban-kit") && !k.starts_with("home/.claude/backups")
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    };
    assert_eq!(
        strip(&before),
        strip(&back),
        "tree outside the kit state dir is as before"
    );
    assert_eq!(
        fs::read_to_string(hooks.join("post-commit")).unwrap(),
        "#!/bin/sh\necho mine\necho also mine\n"
    );
}

#[test]
fn installing_twice_is_one_copy() {
    let s = sb();
    let eng = Engine::new(s.env.clone());
    eng.apply_ops(&[install_op(full_def())]).unwrap();
    let once = snap(&s.root);
    let (plan, w) = eng.apply_ops(&[install_op(full_def())]).unwrap();
    assert!(!plan.changed() && w.is_empty());
    assert!(
        plan.notes.iter().any(|n| n.contains("already installed")),
        "{:?}",
        plan.notes
    );
    assert_eq!(once, snap(&s.root));
    let notes = fs::read_to_string(s.root.join("proj/CLAUDE.local.md")).unwrap();
    assert_eq!(notes.matches("kanban-kit:begin").count(), 1);
}

#[test]
fn a_tracked_hooks_folder_is_refused_without_the_flag() {
    let s = sb();
    let dir = s.root.join("proj/.githooks");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("post-commit"), "#!/bin/sh\necho team\n").unwrap();
    git(&s.root.join("proj"), &["add", ".githooks"]);
    git(&s.root.join("proj"), &["commit", "-q", "-m", "hooks"]);
    git(
        &s.root.join("proj"),
        &["config", "core.hooksPath", ".githooks"],
    );
    let before = snap(&s.root);
    let eng = Engine::new(s.env.clone());
    let e = eng
        .apply_ops(&[install_op(full_def())])
        .err()
        .expect("should fail");
    assert!(e.to_string().contains("--allow-tracked-hook"), "{e}");
    assert_eq!(before, snap(&s.root), "nothing written on refusal");
    let op = Op::SetupInstall(SetupInstall {
        def: full_def(),
        binary: PathBuf::from("/opt/kit/kanban-kit"),
        allow_tracked_hook: true,
        replace: false,
    });
    eng.apply_ops(&[op]).unwrap();
    let h = fs::read_to_string(dir.join("post-commit")).unwrap();
    assert!(h.starts_with("#!/bin/sh\necho team\n") && h.contains("kanban-kit:begin"));
}

#[test]
fn edited_block_is_kept_and_reported_on_remove() {
    let s = sb();
    let eng = Engine::new(s.env.clone());
    eng.apply_ops(&[install_op(full_def())]).unwrap();
    let p = s.root.join("proj/CLAUDE.local.md");
    let t = fs::read_to_string(&p)
        .unwrap()
        .replace("Second line.", "Second line, edited by me.");
    fs::write(&p, t).unwrap();
    let (plan, _) = eng
        .apply_ops(&[Op::SetupRemove(SetupRemove {
            id: "docs-sync".into(),
        })])
        .unwrap();
    assert!(
        plan.kept.iter().any(|k| k.reason.contains("edited by you")),
        "{:?}",
        plan.kept.iter().map(|k| &k.reason).collect::<Vec<_>>()
    );
    assert!(fs::read_to_string(&p).unwrap().contains("edited by me"));
}

#[test]
fn dry_plan_does_not_write() {
    let s = sb();
    let before = snap(&s.root);
    let eng = Engine::new(s.env.clone());
    let plan = eng.plan_ops(&[install_op(full_def())]).unwrap();
    assert!(plan.changed() && !plan.files.is_empty());
    assert_eq!(before, snap(&s.root));
}

#[test]
fn a_python_hook_is_refused_and_nothing_is_written() {
    let s = sb();
    let hooks = s.root.join("proj/.git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    fs::write(
        hooks.join("post-commit"),
        "#!/usr/bin/env python3\nprint('x')\n",
    )
    .unwrap();
    let before = snap(&s.root);
    let eng = Engine::new(s.env.clone());
    let e = eng
        .apply_ops(&[install_op(full_def())])
        .err()
        .expect("should fail");
    assert!(e.to_string().contains("not a shell script"), "{e}");
    assert_eq!(before, snap(&s.root));
}

#[test]
fn two_setups_in_one_file_are_removed_independently() {
    let s = sb();
    let eng = Engine::new(s.env.clone());
    let mk = |id: &str| {
        SetupDef::parse(&format!(
            r#"{{"id":"{id}","version":"1","artifacts":[{{"kind":"block","dest":"personal-project","id":"b","text":"text of {id}"}}]}}"#
        ))
        .unwrap()
    };
    eng.apply_ops(&[install_op(mk("one"))]).unwrap();
    eng.apply_ops(&[install_op(mk("two"))]).unwrap();
    eng.apply_ops(&[Op::SetupRemove(SetupRemove { id: "one".into() })])
        .unwrap();
    let t = fs::read_to_string(s.root.join("proj/CLAUDE.local.md")).unwrap();
    assert!(!t.contains("text of one") && t.contains("text of two"));
    eng.apply_ops(&[Op::SetupRemove(SetupRemove { id: "two".into() })])
        .unwrap();
    assert!(
        !s.root.join("proj/CLAUDE.local.md").exists(),
        "file made by the kit is gone with its last block"
    );
}

/// What a `kill -9` in the middle of an install leaves: the journal (written first), a probe
/// file of the engine and an empty folder the install made. Removing the setup takes all of it.
#[test]
fn removing_a_killed_install_also_sweeps_its_leftovers() {
    let s = sb();
    let before = snap(&s.root);
    let proj = s.root.join("proj");
    let jdir = s.root.join("home/.claude/kanban-kit/journal");
    fs::create_dir_all(&jdir).unwrap();
    fs::create_dir_all(proj.join(".kk/sub")).unwrap();
    fs::write(proj.join(".kk/sub/.kanban-kit-probe-9-9.tmp"), "").unwrap();
    fs::write(
        jdir.join("half.json"),
        serde_json::json!({"v":1,"id":"half","version":"1","description":"","project":proj,
            "started":"2026-12-14T00:00:00Z","pid":1,
            "artifacts":[{"kind":"file","file":proj.join(".kk/sub/a.md"),"sha":"x",
                          "top_created":proj.join(".kk"),"file_existed":false}]})
        .to_string(),
    )
    .unwrap();
    let eng = Engine::new(s.env.clone());
    let op = Op::SetupRemove(SetupRemove { id: "half".into() });
    let plan = eng.plan_ops(std::slice::from_ref(&op)).unwrap();
    assert!(plan.changed());
    assert!(
        plan.notes.iter().any(|n| n.contains("left behind")),
        "the preview names the leftovers: {:?}",
        plan.notes
    );
    assert!(proj.join(".kk").exists(), "planning removes nothing");
    eng.apply_ops(&[op]).unwrap();
    assert!(
        !proj.join(".kk").exists(),
        "the folder the install made is gone"
    );
    assert!(kit_core::setup::unfinished(&s.env).is_empty());
    let mut after = snap(&s.root);
    after.retain(|k, _| {
        !k.starts_with("home/.claude/kanban-kit") && !k.starts_with("home/.claude/backups")
    });
    let mut b = before.clone();
    b.retain(|k, _| {
        !k.starts_with("home/.claude/kanban-kit") && !k.starts_with("home/.claude/backups")
    });
    assert_eq!(b, after, "the tree is as it was before the install");
}

#[cfg(unix)]
#[test]
fn a_refused_install_leaves_no_folder_behind_not_even_the_backup_folder() {
    use std::os::unix::fs::PermissionsExt;
    let s = sb();
    let local = s.root.join("proj/CLAUDE.local.md");
    fs::write(&local, "mine\n").unwrap();
    fs::set_permissions(&local, fs::Permissions::from_mode(0o444)).unwrap();
    let before = snap(&s.root);
    let eng = Engine::new(s.env.clone());
    let err = match eng.apply_ops(&[install_op(full_def())]) {
        Ok(_) => panic!("the install must be refused"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("CLAUDE.local.md"), "{err}");
    assert_eq!(before, snap(&s.root), "nothing, no empty folder either");
    assert!(!s.root.join("home/.claude/backups").exists());
}

#[test]
fn a_manifest_of_the_wrong_shape_is_refused_not_read_as_empty() {
    let s = sb();
    let mp = s.env.manifest();
    fs::create_dir_all(mp.parent().unwrap()).unwrap();
    for bad in ["[]", "{\"setups\": 3}", "{\"inst"] {
        fs::write(&mp, bad).unwrap();
        let e = kit_core::setup::read_records(&s.env)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("manifest.json") && e.contains("backups"),
            "{bad}: {e}"
        );
        assert_eq!(
            fs::read_to_string(&mp).unwrap(),
            bad,
            "the file is not touched"
        );
    }
}
