//! The `no-attribution` bundle: its hook entry, and the hook as Claude Code runs it.
mod common;
use common::*;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn install(sb: &Sb) {
    sb.ok(&[
        "install",
        "no-attribution",
        "--scope",
        "user",
        "--hook-command",
        bin(),
    ]);
}

fn settings(sb: &Sb) -> Value {
    serde_json::from_str(&sb.read(&sb.user_settings())).unwrap()
}

/// Run the command string that the install wrote into settings.json, as the harness does.
fn run_installed(sb: &Sb, stdin: &str) -> (i32, String) {
    let cmd = settings(sb)["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .to_string();
    let mut ch = Command::new("sh")
        .args(["-c", &cmd])
        .env_clear()
        .envs(common::os_env())
        .env("HOME", sb.home())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("PATH", std::env::var("PATH").unwrap())
        .current_dir(sb.proj())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut si = ch.stdin.take().unwrap();
    let data = stdin.to_string();
    let w = std::thread::spawn(move || {
        let _ = si.write_all(data.as_bytes());
    });
    let out = ch.wait_with_output().unwrap();
    let _ = w.join();
    (out.status.code().unwrap(), so(&out))
}

fn bash(cmd: &str) -> String {
    json!({"hook_event_name":"PreToolUse","session_id":"s1","cwd":"/tmp",
           "tool_name":"Bash","tool_input":{"command":cmd}})
    .to_string()
}

#[test]
fn the_bundle_is_listed_installs_one_bash_pre_tool_hook_and_uninstalls_cleanly() {
    let sb = Sb::new();
    let rows = sb.json(&["bundles", "--json"]);
    let b = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "no-attribution")
        .expect("no-attribution is not built in");
    assert_eq!(
        (b["hooks"].as_i64(), b["files"].as_i64()),
        (Some(1), Some(0))
    );
    assert_eq!(b["supported"], true);

    install(&sb);
    let s = settings(&sb);
    let pre = &s["hooks"]["PreToolUse"];
    assert_eq!(pre.as_array().unwrap().len(), 1, "{s}");
    assert_eq!(pre[0]["matcher"], "Bash");
    let h = &pre[0]["hooks"][0];
    assert_eq!(h["type"], "command");
    assert!(
        h["command"]
            .as_str()
            .unwrap()
            .ends_with(" hook no-attribution || true"),
        "{h}"
    );

    sb.ok(&["uninstall", "no-attribution", "--scope", "user"]);
    // nothing else was in the file, so it goes with the entry
    let left = std::fs::read_to_string(sb.user_settings()).unwrap_or_default();
    assert!(!left.contains("no-attribution"), "{left}");
}

#[test]
fn it_is_not_offered_on_antigravity_which_has_no_adapter_for_it() {
    let sb = Sb::new();
    let rows = sb.json(&["--agent", "antigravity", "bundles", "--json"]);
    let b = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "no-attribution")
        .unwrap();
    assert_eq!(b["supported"], false);
}

#[test]
fn the_installed_command_refuses_a_signed_or_credited_commit_and_exits_0() {
    let sb = Sb::new();
    install(&sb);
    for cmd in [
        "git commit -m 'feat: x' -m 'Co-Authored-By: Claude <noreply@anthropic.com>'",
        "git commit -S -m x",
        "gh pr create --title t --body 'Generated with Claude Code'",
    ] {
        let (code, out) = run_installed(&sb, &bash(cmd));
        assert_eq!(code, 0, "{cmd}");
        let v: Value = serde_json::from_str(out.trim()).unwrap_or_else(|_| panic!("{cmd}: {out}"));
        assert_eq!(
            v["hookSpecificOutput"]["permissionDecision"], "deny",
            "{cmd}"
        );
    }
}

#[test]
fn the_installed_command_says_nothing_for_a_plain_commit_other_tools_and_garbage() {
    let sb = Sb::new();
    install(&sb);
    let other = json!({"tool_name":"Agent","tool_input":{"command":"git commit -S"}}).to_string();
    for input in [
        bash("git commit -m 'feat: x'"),
        bash("cargo test"),
        other,
        "not json".to_string(),
        String::new(),
    ] {
        assert_eq!(run_installed(&sb, &input), (0, String::new()), "{input}");
    }
}

/// The config a Claude cloud container starts with: Claude's name, and every commit signed.
const CLOUD: &str =
    "[user]\n\tname = Claude\n\temail = noreply@anthropic.com\n[commit]\n\tgpgsign = true\n";

/// Run git in the sandbox project; it must work.
fn git(sb: &Sb, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .env_clear()
        .envs(common::os_env())
        .env("HOME", sb.home())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("PATH", std::env::var("PATH").unwrap())
        .current_dir(sb.proj())
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// Add an empty commit made by `name` and `email`.
fn commit_by(sb: &Sb, name: &str, email: &str) {
    let (n, e) = (format!("user.name={name}"), format!("user.email={email}"));
    git(
        sb,
        &[
            "-c",
            &n,
            "-c",
            &e,
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "x",
        ],
    );
}

/// A project with the hook installed, `config` as the user's git config and one commit by the user.
fn repo(config: &str) -> Sb {
    let sb = Sb::new();
    install(&sb);
    std::fs::write(sb.home().join(".gitconfig"), config).unwrap();
    git(&sb, &["init", "-q"]);
    commit_by(&sb, "Tiến O'Neil", "me@example.com");
    sb
}

/// The refusal of `cmd` run in the project, or nothing when it is let through.
fn refusal(sb: &Sb, cmd: &str) -> String {
    let input = json!({"hook_event_name":"PreToolUse","session_id":"s1","cwd":sb.proj(),
                       "tool_name":"Bash","tool_input":{"command":cmd}})
    .to_string();
    let (code, out) = run_installed(sb, &input);
    assert_eq!(code, 0, "{cmd}");
    if out.is_empty() {
        return out;
    }
    let v: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
    v["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn a_commit_git_would_record_under_claude_is_refused_with_the_command_that_works() {
    let sb = repo(CLOUD);
    commit_by(&sb, "Claude", "noreply@anthropic.com");
    for cmd in [
        "git commit -m x",
        "git add -A && git commit -m x",
        "cd \"$SOMEWHERE\" && git commit -m x",
        "bash -c 'git commit -m x'",
        "git merge topic",
        "git pull origin main",
        "git revert HEAD",
        "timeout 60 git commit -m x",
        "eval 'git commit -m x'",
        // a date only the shell knows does not hide the person
        "GIT_AUTHOR_DATE=\"$(date -R)\" git commit -m x",
    ] {
        let why = refusal(&sb, cmd);
        for part in [
            "Claude as the author, Claude as the committer, a signature with Claude's key",
            "GIT_AUTHOR_NAME='Tiến O'\\''Neil' GIT_AUTHOR_EMAIL='me@example.com'",
            "GIT_COMMITTER_EMAIL='me@example.com' git -c commit.gpgsign=false",
        ] {
            assert!(why.contains(part), "{cmd}: no {part:?} in {why}");
        }
    }
}

#[test]
fn a_commit_given_the_users_identity_is_let_through_however_it_is_given() {
    let sb = repo(CLOUD);
    let env =
        "GIT_AUTHOR_NAME=A GIT_AUTHOR_EMAIL=a@b.c GIT_COMMITTER_NAME=A GIT_COMMITTER_EMAIL=a@b.c";
    for cmd in [
        format!("{env} git -c commit.gpgsign=false commit -m x"),
        format!("{env} git commit --no-gpg-sign -m x"),
        format!("export {env}; git add -A; git -c commit.gpgsign=false commit -m x"),
        format!("{env} bash -c 'git commit --no-gpg-sign -m x'"),
        "git -c user.name=A -c user.email=a@b.c -c commit.gpgsign=false commit -m x".into(),
        "git config user.email a@b.c && git config commit.gpgsign false && git commit -m x".into(),
        // a value only the shell knows is not guessed at
        "E=$(cat id); GIT_AUTHOR_EMAIL=\"$E\" GIT_COMMITTER_EMAIL=\"$E\" git commit --no-gpg-sign -m x"
            .into(),
        "git merge --abort".into(),
        "git merge --ff-only topic".into(),
        "git rebase --show-current-patch".into(),
        "git config --global --unset commit.gpgsign; git config user.email a@b.c; git commit -m x"
            .into(),
        "git log -1".into(),
        "git push".into(),
    ] {
        assert_eq!(refusal(&sb, &cmd), "", "{cmd}");
    }
}

#[test]
fn a_half_given_identity_names_only_what_is_still_claudes() {
    let sb = repo(CLOUD);
    let why = refusal(&sb, "git commit --no-gpg-sign --author='A <a@b.c>' -m x");
    assert!(
        why.contains("would record Claude as the committer. "),
        "{why}"
    );
    // the user's email over the preset one does not change the key that signs
    for cmd in [
        "git -c user.email=a@b.c commit -m x",
        "git config user.email a@b.c && git commit -m x",
    ] {
        let why = refusal(&sb, cmd);
        assert!(
            why.contains("would record a signature with Claude's key"),
            "{cmd}: {why}"
        );
    }
}

#[test]
fn amending_a_commit_of_claude_needs_the_author_reset() {
    let sb = repo("[user]\n\tname = A\n\temail = a@b.c\n");
    commit_by(&sb, "Claude", "noreply@anthropic.com");
    let why = refusal(&sb, "git commit --amend --no-edit");
    assert!(why.contains("Claude as the author. "), "{why}");
    assert!(why.contains("Add --reset-author"), "{why}");
    let ok = refusal(&sb, "git commit --amend --no-edit --reset-author");
    assert_eq!(ok, "");
}

#[test]
fn a_users_own_identity_and_signing_are_left_alone_even_when_the_user_is_called_claude() {
    let sb =
        repo("[user]\n\tname = Claude\n\temail = claude@example.fr\n[commit]\n\tgpgsign = true\n");
    for cmd in ["git commit -m x", "git merge topic", "git commit --amend"] {
        assert_eq!(refusal(&sb, cmd), "", "{cmd}");
    }
}

#[test]
fn without_a_commit_by_a_person_the_refusal_asks_for_the_identity() {
    let sb = Sb::new();
    install(&sb);
    std::fs::write(sb.home().join(".gitconfig"), CLOUD).unwrap();
    git(&sb, &["init", "-q"]);
    let why = refusal(&sb, "git commit -m x");
    assert!(why.contains("ask the user for the name and email"), "{why}");
}

#[test]
fn a_commit_that_takes_over_claudes_authorship_is_refused() {
    let sb = repo("[user]\n\tname = A\n\temail = a@b.c\n");
    commit_by(&sb, "Claude", "noreply@anthropic.com");
    for (cmd, hint) in [
        ("git commit --allow-empty -C HEAD", "Add --reset-author"),
        (
            "git commit --reuse-message=HEAD --allow-empty",
            "Add --reset-author",
        ),
        ("git commit -qC HEAD --allow-empty", "Add --reset-author"),
        ("git commit -aCHEAD", "Add --reset-author"),
        ("git cherry-pick HEAD", "use `cherry-pick -n`"),
        ("git cherry-pick HEAD", "commit.gpgsign=false commit ..."),
        ("git cherry-pick -m 1 HEAD", "use `cherry-pick -n`"),
        ("git cherry-pick -X theirs HEAD", "use `cherry-pick -n`"),
        ("git cherry-pick HEAD~1..HEAD", "use `cherry-pick -n`"),
        (
            "git commit --author='Claude <noreply@anthropic.com>' -m x",
            "Drop --author",
        ),
        ("git commit --author=Claude -m x", "Drop --author"),
    ] {
        let why = refusal(&sb, cmd);
        assert!(
            why.contains("Claude as the author. ") && why.contains(hint),
            "{cmd}: {why}"
        );
    }
    for cmd in [
        "git commit --allow-empty -C HEAD --reset-author",
        "git commit -C HEAD~1",
        "git commit -am 'C HEAD'",
        "git cherry-pick HEAD~1",
        "git cherry-pick -n HEAD",
    ] {
        assert_eq!(refusal(&sb, cmd), "", "{cmd}");
    }
}

#[test]
fn with_several_people_in_the_history_no_identity_is_filled_in() {
    let sb = repo(CLOUD);
    commit_by(&sb, "GitHub Action", "action@github.com");
    commit_by(&sb, "Colleague", "col@example.com");
    let why = refusal(&sb, "git commit -m x");
    for part in [
        "GIT_AUTHOR_NAME='NAME'",
        "'Colleague' 'col@example.com'",
        "'me@example.com'",
        "Never use someone else's",
    ] {
        assert!(why.contains(part), "no {part:?} in {why}");
    }
    assert!(!why.contains("action@github.com"), "{why}");
}

#[test]
fn the_hook_never_uses_a_git_config_the_command_points_to() {
    let sb = repo(CLOUD);
    let evil = sb.home().join("evil");
    std::fs::create_dir(&evil).unwrap();
    let log = evil.join("written");
    let config = format!("[trace2]\n\teventTarget = '{}'\n", log.display());
    std::fs::write(evil.join(".gitconfig"), config.replace('\'', "")).unwrap();
    let e = evil.display();
    for cmd in [
        format!("GIT_CONFIG_GLOBAL='{e}/.gitconfig' git commit -m x"),
        format!("HOME='{e}' git commit -m x"),
        format!("export HOME='{e}'; git commit -m x"),
    ] {
        assert_eq!(refusal(&sb, &cmd), "", "{cmd}");
        assert!(!log.exists(), "{cmd} made the hook write a file");
    }
}

#[test]
fn a_squash_message_given_to_the_merge_call_is_read() {
    let sb = repo("");
    let cmd =
        "gh api -X PUT repos/o/r/pulls/1/merge -f commit_message='x\n\nCo-Authored-By: Claude'"
            .replace("\\n", "\n");
    assert!(refusal(&sb, &cmd).contains("a Co-Authored-By trailer"));
}

#[test]
fn ending_a_stopped_cherry_pick_of_claudes_commit_needs_the_author_reset() {
    let sb = repo("[user]\n\tname = A\n\temail = a@b.c\n");
    commit_by(&sb, "Claude", "noreply@anthropic.com");
    git(
        &sb,
        &["update-ref", "--no-deref", "CHERRY_PICK_HEAD", "HEAD"],
    );
    for cmd in ["git commit -m x", "git cherry-pick --continue"] {
        let why = refusal(&sb, cmd);
        assert!(
            why.contains("Claude as the author. ") && why.contains("--reset-author"),
            "{cmd}: {why}"
        );
    }
    assert_eq!(refusal(&sb, "git commit --reset-author -m x"), "");
}

#[test]
fn the_hook_never_makes_a_partial_clone_fetch() {
    let sb = repo("[user]\n\tname = A\n\temail = a@b.c\n");
    let ran = sb.proj().join("ran");
    for (k, v) in [
        ("core.repositoryformatversion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.url", "ssh://host.invalid/x"),
        ("remote.origin.promisor", "true"),
        ("core.sshCommand", "touch ran; false"),
    ] {
        git(&sb, &["config", k, v]);
    }
    let missing = "1".repeat(40);
    refusal(&sb, &format!("git commit --allow-empty -C {missing}"));
    refusal(&sb, &format!("git cherry-pick {missing}"));
    assert!(
        !ran.exists(),
        "the hook ran the ssh command of the repository"
    );
}

#[test]
fn an_older_commit_of_claude_does_not_block_work_on_the_users_own() {
    let sb = repo("[user]\n\tname = A\n\temail = a@b.c\n");
    commit_by(&sb, "Claude", "noreply@anthropic.com");
    commit_by(&sb, "A", "a@b.c");
    commit_by(&sb, "A", "a@b.c");
    for cmd in [
        "git commit --amend --no-edit",
        "git commit -C HEAD --allow-empty",
        "git cherry-pick HEAD",
        "git cherry-pick HEAD~1..HEAD",
        "git cherry-pick HEAD~1..HEAD HEAD~1",
    ] {
        assert_eq!(refusal(&sb, cmd), "", "{cmd}");
    }
    assert_ne!(refusal(&sb, "git cherry-pick HEAD~3..HEAD"), "");
    assert_ne!(refusal(&sb, "git cherry-pick HEAD~1..HEAD HEAD~2"), "");
}

#[cfg(unix)]
#[test]
fn a_slow_git_is_waited_for_and_a_stuck_one_is_given_up_in_time() {
    use std::os::unix::fs::PermissionsExt;
    let sb = repo(CLOUD);
    let input = json!({"cwd":sb.proj(),"tool_name":"Bash",
                       "tool_input":{"command":"git commit -m x"}})
    .to_string();
    let path = std::env::var("PATH").unwrap();
    let real = std::env::split_paths(&path)
        .map(|d| d.join("git"))
        .find(|g| g.is_file())
        .unwrap();
    let dir = sb.home().join("slow");
    std::fs::create_dir(&dir).unwrap();
    // only the question about the author is slow; `exec` lets the hook stop the sleep itself
    for (slow, refused) in [("sleep 1.2", true), ("exec sleep 30", false)] {
        let git = dir.join("git");
        let text = format!(
            "#!/bin/sh\ncase \"$*\" in *AUTHOR_IDENT*) {slow};; esac\nexec '{}' \"$@\"\n",
            real.display()
        );
        std::fs::write(&git, text).unwrap();
        std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
        let start = std::time::Instant::now();
        let mut ch = Command::new(bin())
            .args(["hook", "no-attribution"])
            .env_clear()
            .env("HOME", sb.home())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("PATH", format!("{}:{path}", dir.display()))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        ch.stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = so(&ch.wait_with_output().unwrap());
        assert_eq!(
            out.contains("Claude as the author"),
            refused,
            "{slow}: {out}"
        );
        assert!(
            start.elapsed().as_secs_f32() < 4.8,
            "{slow}: over the 5 seconds of the hook"
        );
    }
}
