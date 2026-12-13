use kit_core::{Change, Engine, Env, Kind, KitError, Target};
use serde_json::Value;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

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

fn plugin(name: &str, enable: bool) -> Change {
    Change {
        kind: Kind::Plugin,
        name: name.into(),
        enable,
        target: Target::User,
    }
}

const TEXT: &str = "{\n  \"enabledPlugins\": {\n    \"flow@flow\": true\n  }\n}\n";

#[test]
fn tc10_failure_after_temp_write_leaves_original_and_no_temp() {
    let (d, env) = setup();
    let f = env.user_settings();
    fs::write(&f, TEXT).unwrap();
    let mut eng = Engine::new(env);
    eng.fail_after_tmp = true;
    let r = eng.apply(&[plugin("flow@flow", false)]);
    assert!(r.is_err());
    assert_eq!(fs::read_to_string(&f).unwrap(), TEXT);
    let tmp: Vec<_> = fs::read_dir(d.path().join("home/.claude"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".tmp"))
        .collect();
    assert!(tmp.is_empty(), "{tmp:?}");
}

#[cfg(unix)]
#[test]
fn tc10_success_replaces_file_by_rename_in_same_dir() {
    let (d, env) = setup();
    let f = env.user_settings();
    fs::write(&f, TEXT).unwrap();
    let ino = fs::metadata(&f).unwrap().ino();
    let eng = Engine::new(env);
    eng.apply(&[plugin("flow@flow", false)]).unwrap();
    assert_ne!(
        fs::metadata(&f).unwrap().ino(),
        ino,
        "a new inode means rename-replace"
    );
    let tmp: Vec<PathBuf> = fs::read_dir(d.path().join("home/.claude"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().contains(".tmp"))
        .collect();
    assert!(tmp.is_empty());
}

#[test]
fn tc11_file_changed_between_plan_and_commit_is_merged_not_lost() {
    let (_d, env) = setup();
    let cj = env.claude_json();
    let key = env.project_key();
    let v = serde_json::json!({"numStartups": 1, "projects": {key.clone(): {"disabledMcpServers": []}}});
    fs::write(&cj, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let mut eng = Engine::new(env);
    let done = Arc::new(AtomicBool::new(false));
    let (cj2, key2, done2) = (cj.clone(), key.clone(), done.clone());
    eng.before_commit = Some(Box::new(move || {
        if !done2.swap(true, Ordering::SeqCst) {
            // Claude Code rewrites the file while we hold a stale plan.
            let v = serde_json::json!({"numStartups": 2, "newKey": true, "projects": {key2.clone(): {"disabledMcpServers": []}}});
            fs::write(&cj2, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        }
    }));
    eng.apply(&[Change {
        kind: Kind::Mcp,
        name: "web-search".into(),
        enable: false,
        target: Target::Local,
    }])
    .unwrap();
    let after: Value = serde_json::from_str(&fs::read_to_string(&cj).unwrap()).unwrap();
    assert_eq!(
        after["numStartups"], 2,
        "the other writer's change survives"
    );
    assert_eq!(after["newKey"], true);
    assert_eq!(
        after["projects"][&key]["disabledMcpServers"],
        serde_json::json!(["web-search"])
    );
}

#[test]
fn tc11_gives_up_with_conflict_when_the_file_never_settles() {
    let (_d, env) = setup();
    let f = env.user_settings();
    fs::write(&f, TEXT).unwrap();
    let mut eng = Engine::new(env);
    let f2 = f.clone();
    let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    eng.before_commit = Some(Box::new(move || {
        let i = n.fetch_add(1, Ordering::SeqCst);
        fs::write(
            &f2,
            format!(
                "{{\n  \"enabledPlugins\": {{\n    \"flow@flow\": true\n  }},\n  \"n\": {i}\n}}\n"
            ),
        )
        .unwrap();
    }));
    match eng.apply(&[plugin("flow@flow", false)]) {
        Err(KitError::Conflict(_)) => {}
        other => panic!("expected conflict, got {:?}", other.map(|_| ())),
    }
    assert!(
        fs::read_to_string(&f)
            .unwrap()
            .contains("\"flow@flow\": true"),
        "nothing of ours was written"
    );
}

#[cfg(unix)]
#[test]
fn s7_a_batch_is_checked_before_the_first_file_is_replaced() {
    use std::os::unix::fs::PermissionsExt;
    let (_d, env) = setup();
    let user = env.user_settings();
    fs::write(&user, TEXT).unwrap();
    let local_dir = env.local_settings().parent().unwrap().to_path_buf();
    fs::create_dir_all(&local_dir).unwrap();
    fs::set_permissions(&local_dir, fs::Permissions::from_mode(0o555)).unwrap();
    let eng = Engine::new(env);
    let local = Change {
        kind: Kind::Plugin,
        name: "x@m".into(),
        enable: false,
        target: Target::Local,
    };
    let r = eng.apply(&[plugin("flow@flow", false), local]);
    fs::set_permissions(&local_dir, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        matches!(&r, Err(KitError::Io(m)) if m.contains("permission denied")),
        "second file unwritable -> refused up front, as an I/O failure"
    );
    assert_eq!(
        fs::read_to_string(&user).unwrap(),
        TEXT,
        "the first file was not replaced either"
    );
}
