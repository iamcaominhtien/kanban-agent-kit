//! `kanban-kit autocompact`: the percentage at which Claude Code compacts a conversation.
mod common;

use common::*;
use serde_json::{json, Value};

const VAR: &str = "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE";
const START: &str = "{\n  \"theme\": \"dark\",\n  \"env\": {\"A\": \"1\"}\n}\n";

fn value(sb: &Sb, p: &std::path::Path) -> Value {
    let v: Value = serde_json::from_str(&sb.read(p)).unwrap();
    v["env"][VAR].clone()
}

#[test]
fn default_sets_68_and_unset_gives_the_file_back_byte_for_byte() {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), START);
    let out = sb.ok(&["autocompact", "default", "--scope", "user"]);
    assert!(out.contains("about 680k tokens"), "{out}");
    assert_eq!(value(&sb, &sb.user_settings()), json!("68"));
    assert!(!sb.read(&sb.user_settings()).contains("autoCompactWindow"));
    let shown = sb.ok(&["autocompact", "--scope", "user"]);
    assert!(shown.contains("68%"), "{shown}");
    assert_eq!(
        sb.json(&["autocompact", "--scope", "user", "--json"]),
        json!({"percent": 68, "value": "68", "overridden_by": null, "inherited": null})
    );
    let again = sb.ok(&["autocompact", "default", "--scope", "user"]);
    assert!(again.contains("no change"), "{again}");
    sb.ok(&["autocompact", "unset", "--scope", "user"]);
    assert_eq!(sb.read(&sb.user_settings()), START);
}

#[test]
fn any_percentage_can_be_set_and_changed_with_or_without_the_percent_sign() {
    let sb = Sb::new();
    sb.ok(&["autocompact", "1", "--scope", "user"]);
    sb.ok(&["autocompact", "75%", "--scope", "user"]);
    assert_eq!(value(&sb, &sb.user_settings()), json!("75"));
    sb.ok(&["autocompact", "100"]);
    assert_eq!(value(&sb, &sb.local_settings()), json!("100"));
    sb.ok(&["autocompact", "unset", "--scope", "user"]);
    assert!(!sb.read(&sb.user_settings()).contains(VAR));
}

#[test]
fn a_bad_percentage_is_a_user_mistake_and_nothing_is_written() {
    let sb = Sb::new();
    for bad in ["0", "101", "-5", "6.8", "abc", "%", "68%%"] {
        let o = sb.run(&["autocompact", "--scope", "user", "--", bad]);
        assert_eq!(o.status.code(), Some(2), "{bad}: {}", se(&o));
    }
    assert!(!sb.user_settings().exists());
}

#[test]
fn a_value_the_user_wrote_is_never_overwritten_or_removed() {
    let sb = Sb::new();
    let own = format!("{{\"env\":{{\"{VAR}\":\"50\"}}}}\n");
    sb.write(&sb.user_settings(), &own);
    for arg in ["default", "unset"] {
        let o = sb.run(&["autocompact", arg, "--scope", "user"]);
        assert_eq!(o.status.code(), Some(2), "{arg}: {}", se(&o));
    }
    assert_eq!(sb.read(&sb.user_settings()), own);
}

#[test]
fn a_project_value_that_wins_over_the_user_one_is_said() {
    let sb = Sb::new();
    let shared = sb.proj().join(".claude/settings.json");
    sb.write(&shared, &format!("{{\"env\":{{\"{VAR}\":\"60\"}}}}\n"));
    let out = sb.ok(&["autocompact", "default", "--scope", "user"]);
    assert!(
        out.contains("settings.json") && out.contains("wins"),
        "{out}"
    );
    let shown = sb.ok(&["autocompact", "--scope", "user"]);
    assert!(shown.contains("68%") && shown.contains("\"60\""), "{shown}");
    let v = sb.json(&["autocompact", "--scope", "user", "--json"]);
    assert_eq!(v["overridden_by"]["value"], json!("60"), "{v}");
    // the local file wins over the shared one, and nothing wins over it
    let local = sb.ok(&["autocompact", "70"]);
    assert!(!local.contains("wins"), "{local}");
}

#[test]
fn a_dry_run_writes_nothing() {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), START);
    let out = sb.ok(&["autocompact", "default", "--scope", "user", "--dry-run"]);
    assert!(out.contains(VAR), "{out}");
    assert_eq!(sb.read(&sb.user_settings()), START);
}

#[test]
fn antigravity_has_no_such_setting() {
    let sb = Sb::new();
    for args in [vec!["autocompact"], vec!["autocompact", "default"]] {
        let mut a = vec!["--agent", "antigravity", "--scope", "user"];
        a.extend(args);
        let o = sb.run(&a);
        assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    }
}

#[test]
fn a_window_you_set_is_left_alone_and_named_as_what_the_percentage_is_of() {
    for own in [
        "{\"autoCompactWindow\":200000}\n",
        "{\"env\":{\"CLAUDE_CODE_AUTO_COMPACT_WINDOW\":\"200k\"}}\n",
    ] {
        let sb = Sb::new();
        sb.write(&sb.user_settings(), own);
        let out = sb.ok(&["autocompact", "default", "--scope", "user"]);
        assert!(out.contains("68% of the window"), "{own}: {out}");
        assert!(!out.contains("1M"), "{own}: {out}");
        sb.ok(&["autocompact", "unset", "--scope", "user"]);
        assert_eq!(sb.read(&sb.user_settings()), own);
    }
}

#[test]
fn a_window_saved_per_model_and_a_very_low_percentage_are_said() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\"modelSettings\":{\"m\":{\"autoCompactWindow\":1000000}}}\n",
    );
    let out = sb.ok(&["autocompact", "10", "--scope", "user"]);
    assert!(out.contains("wins for that model"), "{out}");
    assert!(out.contains("under 20%"), "{out}");
}

#[test]
fn showing_the_project_scope_says_the_user_value_and_odd_values_are_named() {
    let sb = Sb::new();
    sb.ok(&["autocompact", "default", "--scope", "user"]);
    let shown = sb.ok(&["autocompact"]);
    assert!(
        shown.contains("not set here") && shown.contains("sets \"68\", which applies here"),
        "{shown}"
    );
    sb.write(
        &sb.local_settings(),
        &format!("{{\"env\":{{\"{VAR}\":80}}}}\n"),
    );
    let odd = sb.ok(&["autocompact"]);
    assert!(odd.contains("80 is not a percentage"), "{odd}");
    sb.write(&sb.local_settings(), "{not json");
    assert!(!sb.run(&["autocompact"]).status.success());
}

#[test]
fn with_no_value_of_its_own_a_project_shows_the_committed_value_before_the_users() {
    let sb = Sb::new();
    sb.ok(&["autocompact", "default", "--scope", "user"]);
    let shared = sb.proj().join(".claude/settings.json");
    sb.write(&shared, &format!("{{\"env\":{{\"{VAR}\":\"60\"}}}}\n"));
    let v = sb.json(&["autocompact", "--json"]);
    assert_eq!(v["inherited"]["value"], json!("60"), "{v}");
    let v = sb.json(&["autocompact", "--shared", "--json"]);
    assert_eq!(v["inherited"], Value::Null, "{v}");
}

#[test]
fn an_unreadable_user_file_is_not_passed_over_and_auto_is_not_a_window_you_chose() {
    let sb = Sb::new();
    sb.write(&sb.user_settings(), "{not json");
    assert!(!sb.run(&["autocompact"]).status.success());
    sb.write(
        &sb.user_settings(),
        "{\"autoCompactWindow\":\"auto\",\"modelSettings\":{\"m\":{\"autoCompactWindow\":\"auto\"}}}\n",
    );
    let out = sb.ok(&["autocompact", "default", "--scope", "user"]);
    assert!(out.contains("about 680k tokens"), "{out}");
    assert!(!out.contains("wins for that model"), "{out}");
}
