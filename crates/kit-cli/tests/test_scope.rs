//! The `test-scope` option of KAK-20: a rule file, off until the user switches it on, that
//! keeps test runs to what changed. finish-rule gains the matching sentence.
mod common;
use common::*;

fn embedded(name: &str, key: &str) -> String {
    let b = kit_core::bundles::EMBEDDED
        .iter()
        .find(|e| e.json.contains(&format!("\"name\": \"{name}\"")))
        .unwrap();
    b.files
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, c)| c.to_string())
        .unwrap()
}

#[test]
fn test_scope_is_off_until_installed_and_writes_one_rule_file() {
    let sb = Sb::new();
    let p = sb.home().join(".claude/rules/test-scope.md");
    // Installing the other bundles never adds it.
    sb.ok(&["install", "lean-agents", "--scope", "user"]);
    assert!(!p.exists());
    sb.ok(&["install", "test-scope", "--scope", "user"]);
    assert_eq!(sb.read(&p), embedded("test-scope", "rules/test-scope.md"));
    sb.ok(&["uninstall", "test-scope", "--scope", "user"]);
    assert!(!p.exists());
}

#[test]
fn test_scope_rule_keeps_its_limits_and_its_safety_line() {
    let t = embedded("test-scope", "rules/test-scope.md");
    for needle in [
        "run the tests of what changed",
        "A shared interface",
        "run no tests",
        "A green run stays valid until something it covers changes",
        "re-run the test that failed",
        "The whole suite is CI's job. With no CI, run it once at the end",
        "every claim about the work still needs a run that covers it",
    ] {
        assert!(t.contains(needle), "missing {needle:?}");
    }
    assert!(
        t.split_whitespace().count() < 220,
        "the rule is loaded in every session: keep it short"
    );
    let d = kit_core::bundles::all()
        .unwrap()
        .into_iter()
        .find(|b| b.name == "test-scope")
        .unwrap()
        .description
        .to_lowercase();
    assert!(
        d.contains("off by default") && d.contains("not proven"),
        "{d}"
    );
    assert!(
        d.len() <= 520,
        "{} characters is too long for an 80x24 panel",
        d.len()
    );
}

#[test]
fn finish_rule_accepts_an_earlier_green_run_as_evidence() {
    let t = embedded("finish-rule", "rules/finish-rule.md");
    assert!(t.contains(
        "A green run from earlier is still\nevidence when nothing it covers has changed since"
    ));
}
