//! The `hold-position` option: a rule file, off until the user switches it on, that keeps the
//! agent from changing its mind without a reason. The `kk-advisor` skill gains the matching steps.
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

/// The text with its line breaks folded, so a re-wrapped line does not fail a test.
fn flat(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn hold_position_is_off_until_installed_and_writes_one_rule_file() {
    let sb = Sb::new();
    let p = sb.home().join(".claude/rules/hold-position.md");
    // Installing the other bundles never adds it.
    sb.ok(&["install", "lean-agents", "--scope", "user"]);
    assert!(!p.exists());
    sb.ok(&["install", "hold-position", "--scope", "user"]);
    assert_eq!(
        sb.read(&p),
        embedded("hold-position", "rules/hold-position.md")
    );
    sb.ok(&["uninstall", "hold-position", "--scope", "user"]);
    assert!(!p.exists());
}

#[test]
fn hold_position_rule_covers_doubt_decisions_reviews_and_numbers() {
    let t = flat(&embedded("hold-position", "rules/hold-position.md"));
    for needle in [
        "on evidence, not on who spoke last",
        // a doubt is checked first, a decision is followed
        "A doubt is not a decision",
        "A decision is followed",
        // a review is argued with, not swallowed whole
        "accepted, rejected or disputed",
        "say where it came from",
        // the opposite failure: stubbornness
        "Do not defend a position the evidence is against",
    ] {
        assert!(t.contains(needle), "missing {needle:?}");
    }
    assert!(
        t.split_whitespace().count() < 260,
        "the rule is loaded in every session: keep it short"
    );
    let d = kit_core::bundles::all()
        .unwrap()
        .into_iter()
        .find(|b| b.name == "hold-position")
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
fn the_kk_advisor_skill_argues_with_the_report_before_acting_on_it() {
    let t = flat(&embedded("lean-agents", "skills/kk-advisor/SKILL.md"));
    for needle in [
        "accepted, rejected or disputed",
        "send your rebuttal to the same agent with `SendMessage`",
        "At most two rebuttals",
        "Where you and the advisor still disagree",
    ] {
        assert!(t.contains(needle), "missing {needle:?}");
    }
    assert!(!t.contains("the advisor cannot ask or answer back"));
}
