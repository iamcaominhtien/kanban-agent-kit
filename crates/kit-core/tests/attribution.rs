//! The `no-attribution` hook: which command lines it refuses and which it lets through.
use kit_core::attribution::{findings, handle};
use serde_json::json;

/// Findings of a command run in no particular folder.
fn f(cmd: &str) -> Vec<String> {
    findings(cmd, None)
}

#[test]
fn a_trailer_in_a_commit_message_is_refused_however_the_message_is_given() {
    let heredoc =
        "git commit -F - <<'EOF'\nfeat: x\n\nCo-Authored-By: Claude <noreply@anthropic.com>\nEOF";
    let subst = "git commit -m \"$(cat <<'EOF'\nfeat: x\n\nco-authored-by: Claude\nEOF\n)\"";
    for cmd in [
        "git commit -m 'feat: x' -m 'Co-Authored-By: Claude <noreply@anthropic.com>'",
        "git commit -m \"feat: x\n\nCo-authored-by: Claude\"",
        "git commit --trailer 'Co-Authored-By: Claude' -m x",
        "git add -A && git commit -m x -m 'Co-Authored-By: Claude'",
        "cd /tmp && git -C /repo commit -m 'x' -m 'CO-AUTHORED-BY: c'",
        heredoc,
        subst,
    ] {
        assert_eq!(f(cmd), ["a Co-Authored-By trailer"], "{cmd}");
    }
}

#[test]
fn the_generated_with_line_and_the_sign_off_trailer_are_refused() {
    assert_eq!(
        f("gh pr create --title t --body '🤖 Generated with [Claude Code](https://claude.com/claude-code)'"),
        ["a \"Generated with Claude Code\" line"]
    );
    assert_eq!(
        f("git commit -m 'x' -m 'Signed-off-by: A <a@b.c>'"),
        ["a Signed-off-by trailer"]
    );
}

#[test]
fn signing_flags_are_refused_alone_and_in_a_cluster() {
    for (cmd, what) in [
        ("git commit -S -m x", "a signed commit (-S)"),
        ("git commit -SABCD1234 -m x", "a signed commit (-S)"),
        ("git commit -aS -m x", "a signed commit (-S)"),
        ("git commit --gpg-sign -m x", "a signed commit (--gpg-sign)"),
        (
            "git commit --gpg-sign=KEY -m x",
            "a signed commit (--gpg-sign)",
        ),
        ("git commit -s -m x", "a sign-off (-s)"),
        ("git commit -sm x", "a sign-off (-s)"),
        ("git commit -am x --signoff", "a sign-off (--signoff)"),
        (
            "git -c commit.gpgsign=true commit -m x",
            "commit.gpgsign turned on",
        ),
        (
            "git -c commit.gpgSign=TRUE commit -m x",
            "commit.gpgsign turned on",
        ),
    ] {
        assert_eq!(f(cmd), [what], "{cmd}");
    }
}

#[test]
fn a_plain_commit_and_words_that_only_look_like_flags_are_let_through() {
    for cmd in [
        "git commit -m 'feat: x'",
        "git commit -am 'fix: sign -S and -s in the text'",
        "git commit -m'fix: -s is a flag'",
        "git commit -F msg.txt",
        "git commit --no-gpg-sign -m x",
        "git commit --amend --no-edit",
        "git commit -m x -- -s",
        "git -c commit.gpgsign=false commit -m x",
        "git log --grep='Co-Authored-By:' -S foo",
        "git status -s",
        "git push -s origin main",
        "grep -rn 'Co-Authored-By:' .",
        "echo 'Generated with Claude Code'",
        "git commit -m \"$(git log -1 --format=%s)\"",
        "gh pr view 47 --json state",
        "gh pr create --title t --body 'a plain description'",
        "# git commit -S\nls",
        "cargo test",
    ] {
        assert!(f(cmd).is_empty(), "{cmd}: {:?}", f(cmd));
    }
}

#[test]
fn a_message_file_is_read_and_a_relative_one_is_read_from_the_working_folder() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("m.txt"),
        "feat: x\n\nCo-Authored-By: Claude\n",
    )
    .unwrap();
    std::fs::write(
        d.path().join("pr.md"),
        "## Summary\n\nGenerated with Claude Code\n",
    )
    .unwrap();
    std::fs::write(d.path().join("ok.txt"), "feat: x\n").unwrap();
    let cwd = d.path().to_str();
    for cmd in [
        "git commit -F m.txt",
        "git commit --file=m.txt",
        "git commit -aFm.txt",
        "git commit -a -F m.txt",
    ] {
        assert_eq!(findings(cmd, cwd), ["a Co-Authored-By trailer"], "{cmd}");
    }
    for cmd in [
        "gh pr create --title t --body-file pr.md",
        "gh pr edit 3 --body-file=pr.md",
        "gh -R o/r pr create -F pr.md",
        "gh pr merge 3 --squash --body-file pr.md",
    ] {
        assert_eq!(
            findings(cmd, cwd),
            ["a \"Generated with Claude Code\" line"],
            "{cmd}"
        );
    }
    assert!(findings("git commit -F ok.txt", cwd).is_empty());
    assert!(findings("git commit -F missing.txt", cwd).is_empty());
    assert!(findings("git commit -F -", cwd).is_empty());
}

#[test]
fn the_hook_answers_with_a_deny_decision_only_for_a_bash_command_with_something_to_remove() {
    let bash = |cmd: &str| {
        json!({"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":cmd}})
            .to_string()
    };
    let out = handle(&bash("git commit -S -m x")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["hookSpecificOutput"]["permissionDecision"], "deny");
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    let why = v["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(
        why.contains("a signed commit (-S)") && why.contains("run the command again"),
        "{why}"
    );

    // with an identity of its own, so the git settings of the machine do not matter
    let own = "git -c user.name=A -c user.email=a@b.c -c author.email=a@b.c \
               -c committer.email=a@b.c -c commit.gpgsign=false commit -m x";
    assert!(handle(&bash(own)).is_none());
    let other = json!({"tool_name":"Write","tool_input":{"command":"git commit -S"}}).to_string();
    assert!(handle(&other).is_none(), "only Bash is read");
    for junk in ["", "not json", "{}", "[1]", "{\"tool_name\":\"Bash\"}"] {
        assert!(handle(junk).is_none(), "{junk}");
    }
}

#[test]
fn the_default_heredoc_form_is_read_whole_even_with_a_stray_quote_in_the_message() {
    // a quote inside "$( ... )" belongs to the inner command, and the body is not a command line
    let body_quote = "git commit -m \"$(cat <<'EOF'\nfix: say \"hi\n\nTell Claude not to run git commit -s here.\nEOF\n)\"";
    assert!(f(body_quote).is_empty(), "{:?}", f(body_quote));
    let with_trailer =
        "git commit -m \"$(cat <<'EOF'\nfix: say \"hi\n\nCo-Authored-By: Claude\nEOF\n)\"";
    assert_eq!(f(with_trailer), ["a Co-Authored-By trailer"]);
    // backticks, nested substitutions and arithmetic stay inside their word
    assert!(f("git commit -m \"`date` $(echo \"a)b\")\"").is_empty());
    assert_eq!(
        f("x=$((1 << 2))\ngit commit -S -m x"),
        ["a signed commit (-S)"]
    );
}

#[test]
fn text_that_only_talks_about_the_phrases_is_let_through() {
    for cmd in [
        "gh pr create --title t --body 'The hook refuses a Co-Authored-By: trailer'",
        "git commit -m \"$(cat <<'EOF'\nfeat: refuse the \"Generated with Claude Code\" line\nEOF\n)\"",
        "git commit -m x && grep -c 'Signed-off-by:' CHANGELOG.md",
        "git commit -m 'docs: no Signed-off-by: lines'",
        "gh pr edit 3 --body 'Release notes: Claude no longer adds Generated with Claude Code'",
    ] {
        assert!(f(cmd).is_empty(), "{cmd}: {:?}", f(cmd));
    }
    // on a line of its own it is the real thing, in any of the forms Claude Code writes
    assert_eq!(
        f("gh pr create --body \"$(cat <<'EOF'\n## Summary\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\nEOF\n)\""),
        ["a \"Generated with Claude Code\" line"]
    );
    assert_eq!(
        f("git commit -m 'x' --trailer 'co-authored-by: C <c@d.e>'"),
        ["a Co-Authored-By trailer"]
    );
}

#[test]
fn gh_api_calls_that_set_a_pull_request_or_issue_text_are_read_like_gh_pr() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    std::fs::write(d.path().join("sub/b.md"), "x\nGenerated with Claude Code\n").unwrap();
    let cwd = d.path().to_str();
    let line = ["a \"Generated with Claude Code\" line"];
    assert_eq!(
        findings(
            "gh api -X PATCH repos/o/r/pulls/5 -f body='Generated with Claude Code'",
            cwd
        ),
        line
    );
    assert_eq!(
        findings(
            "gh api -X PATCH repos/o/r/pulls/5 -F body=@sub/b.md -f title=t",
            cwd
        ),
        line
    );
    assert_eq!(
        findings(
            "gh api repos/o/r/issues/5/comments -f body='Co-Authored-By: C'",
            cwd
        ),
        ["a Co-Authored-By trailer"]
    );
    // other endpoints and a clean body are not touched
    assert!(findings(
        "gh api repos/o/r/actions/runs -f body='Co-Authored-By: C'",
        cwd
    )
    .is_empty());
    assert!(findings(
        "gh api -X PATCH repos/o/r/pulls/5 -f title=t -f body=ok",
        cwd
    )
    .is_empty());
}

#[test]
fn a_relative_message_file_is_read_from_the_folder_of_cd_and_git_dash_c() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("sub")).unwrap();
    std::fs::write(d.path().join("sub/m.txt"), "x\n\nCo-Authored-By: C\n").unwrap();
    std::fs::write(d.path().join("m.txt"), "clean\n").unwrap();
    let cwd = d.path().to_str();
    let trailer = ["a Co-Authored-By trailer"];
    assert_eq!(findings("cd sub && git commit -F m.txt", cwd), trailer);
    assert_eq!(findings("git -C sub commit -F m.txt", cwd), trailer);
    // single quotes keep the backslashes of a Windows path
    let abs = format!(
        "git commit -F '{}'",
        d.path().join("sub").join("m.txt").display()
    );
    assert_eq!(findings(&abs, cwd), trailer);
    // the clean file in the session folder is not mistaken for the one in sub
    assert!(findings("git commit -F m.txt", cwd).is_empty());
    assert!(findings("cd sub && cd .. && git commit -F m.txt", cwd).is_empty());
}

#[test]
fn a_message_written_in_the_same_line_and_a_shell_c_string_are_read() {
    assert_eq!(
        f("cat > /tmp/m <<'EOF'\nfeat: x\n\nCo-Authored-By: Claude\nEOF\ngit commit -F /tmp/m"),
        ["a Co-Authored-By trailer"]
    );
    assert_eq!(
        f("bash -c \"git commit -S -m x\""),
        ["a signed commit (-S)"]
    );
    assert_eq!(
        f("sh -c 'bash -lc \"git commit -s -m x\"'"),
        ["a sign-off (-s)"]
    );
}

#[test]
fn only_a_real_git_command_counts_and_value_options_do_not_look_like_flags() {
    for cmd in [
        "echo git commit -S",
        "printf '%s' git commit -s",
        "git commit --template -s -m x",
        "git commit --fixup -S",
        "git -c commit.gpgsign=0 commit -m x",
    ] {
        assert!(f(cmd).is_empty(), "{cmd}: {:?}", f(cmd));
    }
    for cmd in [
        "FOO=1 git commit -S",
        "command git commit -S",
        "env X=1 /usr/bin/git commit -S",
    ] {
        assert_eq!(f(cmd), ["a signed commit (-S)"], "{cmd}");
    }
    assert_eq!(
        f("git -c commit.gpgsign commit -m x"),
        ["commit.gpgsign turned on"]
    );
}

#[test]
fn odd_input_never_panics() {
    for cmd in [
        "git commit -m 'unterminated",
        "git commit -m \"unterminated $(",
        "git commit -m x \\",
        "git commit <<",
        "git commit <<-",
        "git commit -F - <<EOF",
        "$(((((",
        "`",
        "git -C",
        "git -c",
        "gh pr",
        "gh api",
        "gh -R",
        "git commit -é -Sé",
        "bash -c",
        "cd",
    ] {
        let _ = f(cmd);
    }
    let long = "git commit -m x ".repeat(20_000) + &"<<x\n".repeat(20_000);
    let _ = f(&long);
}

#[test]
fn a_bullet_that_quotes_the_generated_with_line_is_a_sentence_not_the_line() {
    let ok = "gh pr create --title t --body \"$(cat <<'EOF'\n## Release notes\n- \"Generated with Claude Code\" lines are now refused\n- `Generated with Claude Code` is gone\n> Generated with Claude Code\nGenerated with Claude Code lines are refused\nEOF\n)\"";
    assert!(f(ok).is_empty(), "{:?}", f(ok));
    for line in [
        "Generated with Claude Code",
        "🤖 Generated with [Claude Code](https://claude.com/claude-code)",
        "**Generated with Claude Code**",
        "  _Generated with [Claude Code](https://claude.com/claude-code)_",
    ] {
        let cmd = format!("gh pr create --body \"$(cat <<'EOF'\nx\n{line}\nEOF\n)\"");
        assert_eq!(f(&cmd), ["a \"Generated with Claude Code\" line"], "{line}");
    }
}

#[test]
fn a_signing_flag_is_seen_after_shell_keywords_sudo_and_xargs() {
    for cmd in [
        "if true; then git commit -S -m x; fi",
        "for i in 1; do git commit -S -m x; done",
        "! git commit -S -m x",
        "{ git commit -S -m x; }",
        "sudo -u me git commit -S -m x",
        "env -u HOME git commit -S -m x",
        "xargs git commit -S",
    ] {
        assert_eq!(f(cmd), ["a signed commit (-S)"], "{cmd}");
    }
    assert!(f("sudo -u me ls -S").is_empty());
}

#[test]
fn gh_api_fields_may_come_before_the_path_and_input_files_are_read() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(
        d.path().join("m.json"),
        "{\"body\":\"x\"}\nCo-Authored-By: C\n",
    )
    .unwrap();
    let cwd = d.path().to_str();
    assert_eq!(
        findings(
            "gh api -f body='Generated with Claude Code' repos/o/r/pulls/5",
            cwd
        ),
        ["a \"Generated with Claude Code\" line"]
    );
    assert_eq!(
        findings("gh api repos/o/r/pulls/5 --input m.json", cwd),
        ["a Co-Authored-By trailer"]
    );
    // a field that is not a message is not scanned
    assert!(findings(
        "gh api repos/o/r/issues -f q='Generated with Claude Code'",
        cwd
    )
    .is_empty());
}

#[test]
fn very_deep_nesting_ends_without_overflowing_the_stack() {
    let deep = "\"$(".repeat(100_000);
    let _ = f(&deep);
    let deeper = format!("git commit -m {deep}");
    let _ = f(&deeper);
}
