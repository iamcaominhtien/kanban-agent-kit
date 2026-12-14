//! Install engine behaviour that needs the test seams of `Engine` (TC-43, TC-44 on KAK-6).
use kit_core::install::{BundleFile, Dest, HookSpec};
use kit_core::{Bundle, Engine, Env, Install, KitError, Op, Target, Uninstall};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn setup() -> (tempfile::TempDir, Env) {
    let d = tempfile::tempdir().unwrap();
    fs::create_dir_all(d.path().join("home/.claude")).unwrap();
    fs::create_dir_all(d.path().join("proj")).unwrap();
    Command::new("git")
        .args(["init", "-q"])
        .current_dir(d.path().join("proj"))
        .status()
        .unwrap();
    let env = Env::new(d.path().join("home"), &d.path().join("proj"));
    (d, env)
}

fn bundle() -> Bundle {
    Bundle {
        name: "demo".into(),
        version: "1.0.0".into(),
        description: "demo".into(),
        files: vec![
            BundleFile {
                dest: Dest::Skills,
                path: "demo/SKILL.md".into(),
                content: "skill\n".into(),
                mode: None,
            },
            BundleFile {
                dest: Dest::Skills,
                path: "demo/run.sh".into(),
                content: "#!/bin/sh\n".into(),
                mode: Some(0o755),
            },
        ],
        hooks: vec![HookSpec {
            kind: kit_core::install::HookKind::Command,
            event: "Stop".into(),
            matcher: None,
            args: "hook stop".into(),
            prompt: None,
            model: None,
            timeout: None,
        }],
    }
}

fn install(adopt: bool) -> Op {
    Op::Install(Install {
        bundle: bundle(),
        target: Target::User,
        adopt,
        hook_binary: PathBuf::from("/opt/fake/kanban-kit"),
    })
}

fn tmp_files(root: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().contains(".tmp"))
            {
                out.push(p.display().to_string());
            }
        }
    }
    out
}

#[test]
fn tc43_a_failure_while_writing_leaves_nothing_behind() {
    let (d, env) = setup();
    let settings = env.user_settings();
    fs::write(&settings, "{\"theme\":\"dark\"}\n").unwrap();
    let mut eng = Engine::new(env.clone());
    eng.fail_after_tmp = true;
    let r = eng.apply_ops(&[install(false)]);
    assert!(r.is_err());
    assert_eq!(
        fs::read_to_string(&settings).unwrap(),
        "{\"theme\":\"dark\"}\n"
    );
    assert!(
        !env.user_skills().join("demo").exists(),
        "a file was written before the failure"
    );
    assert!(!env.manifest().exists());
    assert!(tmp_files(d.path()).is_empty(), "{:?}", tmp_files(d.path()));
}

#[test]
fn tc44_a_settings_edit_between_plan_and_write_is_kept_and_the_plan_is_redone() {
    let (_d, env) = setup();
    let settings = env.user_settings();
    fs::write(&settings, "{\"theme\":\"dark\"}\n").unwrap();
    let mut eng = Engine::new(env.clone());
    let s2 = settings.clone();
    let done = std::sync::atomic::AtomicBool::new(false);
    let done = std::sync::Arc::new(done);
    let d2 = done.clone();
    eng.before_commit = Some(Box::new(move || {
        if !d2.swap(true, std::sync::atomic::Ordering::SeqCst) {
            fs::write(&s2, "{\"theme\":\"dark\",\"added\":\"by the user\"}\n").unwrap();
        }
    }));
    eng.apply_ops(&[install(false)])
        .expect("plan is redone on the new bytes");
    let now = fs::read_to_string(&settings).unwrap();
    assert!(now.contains("\"added\":\"by the user\""), "{now}");
    assert!(now.contains("hook stop"), "{now}");
    assert!(env.user_skills().join("demo/SKILL.md").exists());
}

#[test]
fn tc44_a_target_file_that_appears_between_plan_and_write_is_never_overwritten() {
    let (_d, env) = setup();
    let skill = env.user_skills().join("demo/SKILL.md");
    let mut eng = Engine::new(env.clone());
    let s2 = skill.clone();
    eng.before_commit = Some(Box::new(move || {
        fs::create_dir_all(s2.parent().unwrap()).unwrap();
        fs::write(&s2, "the user's own file\n").unwrap();
    }));
    let r = eng.apply_ops(&[install(false)]);
    assert!(matches!(r, Err(KitError::Conflict(_))), "{:?}", r.err());
    assert_eq!(fs::read_to_string(&skill).unwrap(), "the user's own file\n");
    assert!(!env.manifest().exists(), "nothing may be recorded");
    assert!(
        !env.user_settings().exists()
            || !fs::read_to_string(env.user_settings())
                .unwrap()
                .contains("hook stop")
    );
}

#[test]
fn install_then_uninstall_restores_the_tree() {
    let (_d, env) = setup();
    let eng = Engine::new(env.clone());
    eng.apply_ops(&[install(false)]).unwrap();
    assert!(env.user_skills().join("demo/run.sh").exists());
    eng.apply_ops(&[Op::Uninstall(Uninstall {
        bundle: "demo".into(),
        target: Target::User,
    })])
    .unwrap();
    assert!(!env.user_skills().join("demo").exists());
}

#[test]
fn review3_a_failure_after_the_first_file_undoes_the_files_already_written() {
    let (d, env) = setup();
    let settings = env.user_settings();
    fs::write(&settings, "{\"theme\":\"dark\"}\n").unwrap();
    for n in 0..4 {
        let mut eng = Engine::new(env.clone());
        eng.fail_at_write = Some(n);
        let r = eng.apply_ops(&[install(false)]);
        assert!(r.is_err(), "write {n} was supposed to fail");
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            "{\"theme\":\"dark\"}\n",
            "settings after a failure at write {n}"
        );
        assert!(
            !env.user_skills().join("demo").exists(),
            "skill files left after a failure at write {n}"
        );
        assert!(
            !env.manifest().exists(),
            "manifest left after a failure at write {n}"
        );
        assert!(tmp_files(d.path()).is_empty(), "{:?}", tmp_files(d.path()));
    }
    // and without the failure it goes through, so the fixture itself is fine
    Engine::new(env.clone())
        .apply_ops(&[install(false)])
        .unwrap();
    assert!(env.user_skills().join("demo/SKILL.md").exists());
}

#[test]
fn review3_an_uninstall_that_fails_half_way_puts_the_removed_files_back() {
    let (_d, env) = setup();
    Engine::new(env.clone())
        .apply_ops(&[install(false)])
        .unwrap();
    let snapshot = |p: &std::path::Path| fs::read_to_string(p).unwrap();
    let skill = env.user_skills().join("demo/SKILL.md");
    let (s0, m0, h0) = (
        snapshot(&skill),
        snapshot(&env.manifest()),
        snapshot(&env.user_settings()),
    );
    let mut eng = Engine::new(env.clone());
    eng.fail_at_write = Some(2); // the two skill files are removed, the settings write fails
    let r = eng.apply_ops(&[Op::Uninstall(Uninstall {
        bundle: "demo".into(),
        target: Target::User,
    })]);
    assert!(r.is_err());
    assert_eq!(snapshot(&skill), s0);
    assert!(env.user_skills().join("demo/run.sh").exists());
    assert_eq!(snapshot(&env.manifest()), m0);
    assert_eq!(snapshot(&env.user_settings()), h0);
}

#[test]
fn a_rule_file_is_one_markdown_file_and_nothing_deeper() {
    let read = |_: Dest, _: &str| Ok("x\n".to_string());
    let ok = r#"{"name":"r","version":"1.0.0","description":"d","files":[{"dest":"rules","path":"a.md"}]}"#;
    assert!(Bundle::parse(ok, &read).is_ok());
    for bad in ["a/b.md", "a.txt", "../a.md"] {
        let j = ok.replace("a.md", bad);
        assert!(Bundle::parse(&j, &read).is_err(), "{bad} was accepted");
    }
}

#[test]
fn two_paths_that_differ_only_by_letter_case_are_refused() {
    let read = |_: Dest, _: &str| Ok("x\n".to_string());
    let two = |a: &str, b: &str| {
        format!(
            r#"{{"name":"r","version":"1.0.0","description":"d","files":[{{"dest":"agents","path":"{a}"}},{{"dest":"agents","path":"{b}"}}]}}"#
        )
    };
    assert!(Bundle::parse(&two("a.md", "b.md"), &read).is_ok());
    let e = Bundle::parse(&two("kk-x.md", "KK-X.md"), &read).unwrap_err();
    assert!(e.to_string().contains("letter case"), "{e}");
}
