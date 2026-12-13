//! TC-36..TC-51: the start-of-session context estimator.
mod common;
use common::*;
use serde_json::{json, Value};
use std::fs;

fn ctx(sb: &Sb, args: &[&str]) -> Value {
    let mut v = vec!["context", "--json"];
    v.extend_from_slice(args);
    sb.json(&v)
}

fn piece(j: &Value, kind: &str, name: &str) -> Value {
    j["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["kind"] == kind && p["name"] == name)
        .unwrap_or_else(|| panic!("no piece {kind}:{name}"))
        .clone()
}

#[test]
fn tc36_median_of_one_and_three() {
    let sb = Sb::new();
    sb.session(
        "s1.jsonl",
        &[
            "{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}".into(),
            a(90_000),
        ],
    );
    let j = ctx(&sb, &[]);
    assert_eq!(j["now"]["tokens"], 90_000);
    assert_eq!(j["now"]["pct"], json!({"200000": 45.0, "1000000": 9.0}));
    assert_eq!(
        (j["method"].as_str(), j["sessions"].as_u64()),
        (Some("measured"), Some(1))
    );
    let sb = Sb::new();
    for (i, n) in [80_000u64, 90_000, 100_000].iter().enumerate() {
        sb.session(&format!("s{i}.jsonl"), &[a(*n), a(1_000_000)]); // the second assistant line is ignored
    }
    let j = ctx(&sb, &[]);
    assert_eq!(
        (j["now"]["tokens"].as_u64(), j["sessions"].as_u64()),
        (Some(90_000), Some(3))
    );
}

#[test]
fn tc37_even_median_is_the_rounded_mean() {
    for (vals, want) in [
        (vec![80_000u64, 90_000], 85_000u64),
        (vec![80_001, 90_000], 85_001),
        (vec![10_000, 20_000, 30_000, 100_000], 25_000),
    ] {
        let sb = Sb::new();
        for (i, n) in vals.iter().enumerate() {
            sb.session(&format!("s{i}.jsonl"), &[a(*n)]);
        }
        let j = ctx(&sb, &[]);
        assert_eq!(j["now"]["tokens"].as_u64(), Some(want), "{vals:?}");
        assert_eq!(j["sessions"].as_u64(), Some(vals.len() as u64));
    }
    let sb = Sb::new();
    sb.session("a.jsonl", &[a(80_000)]);
    sb.session("b.jsonl", &[a(90_000)]);
    assert_eq!(
        ctx(&sb, &[])["now"]["pct"],
        json!({"200000": 42.5, "1000000": 8.5})
    );
}

#[test]
fn tc38_no_transcripts_uses_the_model() {
    for make_dir in [false, true] {
        let sb = Sb::new();
        sb.skill("alpha", 318);
        sb.skill("beta", 636);
        if make_dir {
            fs::create_dir_all(sb.home().join(".claude/projects")).unwrap();
        }
        let o = sb.run(&["context", "--json", "--scope", "user"]);
        assert!(o.status.success() && se(&o).is_empty(), "{}", se(&o));
        let j: Value = serde_json::from_str(&so(&o)).unwrap();
        assert_eq!(j["method"], "model");
        assert_eq!(j["sessions"], 0);
        assert_eq!(j["now"]["tokens"], 25_400);
        assert_eq!(j["now"]["pct"], json!({"200000": 12.7, "1000000": 2.5}));
        let h = sb.ok(&["context", "--scope", "user"]);
        assert!(
            h.contains("Start context now: ~25400 tokens (12.7% of 200k, 2.5% of 1M) [estimate]"),
            "{h}"
        );
        assert!(h.contains("model estimate (no transcripts found)"), "{h}");
    }
    // canary: only the sandbox HOME is ever read
    let sb = Sb::new();
    sb.session("c.jsonl", &[a(12_345)]);
    assert_eq!(ctx(&sb, &[])["now"]["tokens"], 12_345);
}

#[test]
fn tc39_unusable_sessions_are_skipped() {
    let sb = Sb::new();
    sb.session("good1.jsonl", &[a(80_000)]);
    sb.session("good2.jsonl", &[a(100_000)]);
    sb.session(
        "bad_garbage.jsonl",
        &["not json at all".into(), "{\"type\":\"assistant\"".into()],
    );
    sb.session("mixed.jsonl", &["{{{".into(), "nope".into(), a(90_000)]);
    sb.session(
        "noassist.jsonl",
        &[
            "{\"type\":\"user\"}".into(),
            "{\"type\":\"attachment\",\"attachment\":{\"type\":\"x\"}}".into(),
        ],
    );
    sb.session(
        "nousage.jsonl",
        &[
            "{\"type\":\"assistant\",\"message\":{}}".into(),
            "{\"type\":\"assistant\",\"message\":{\"usage\":{\"input_tokens\":5}}}".into(),
        ],
    );
    fs::write(sb.sessions_dir().join("empty.jsonl"), "").unwrap();
    let huge = format!("{}\n{}\n", "a".repeat(20 * 1024 * 1024), a(95_000));
    fs::write(sb.sessions_dir().join("huge.jsonl"), huge).unwrap();
    let t = std::time::Instant::now();
    let j = ctx(&sb, &[]);
    assert!(t.elapsed().as_secs() < 10);
    // the 20 MiB file is over the per-file read budget and is not used
    assert_eq!(j["sessions"], 3);
    assert_eq!(j["now"]["tokens"], 90_000);
}

#[test]
fn tc40_only_the_newest_ten_sessions() {
    let sb = Sb::new();
    for i in 1..=10 {
        let p = sb.session(&format!("f{i:02}.jsonl"), &[a(100_000)]);
        touch(&p, &format!("2026121{}{:02}00", 0, i));
    }
    for n in ["old1.jsonl", "old2.jsonl"] {
        let p = sb.session(n, &[a(1_000_000)]);
        touch(&p, "202601010000");
    }
    let j = ctx(&sb, &[]);
    assert_eq!(
        (j["sessions"].as_u64(), j["now"]["tokens"].as_u64()),
        (Some(10), Some(100_000))
    );
    touch(&sb.sessions_dir().join("old1.jsonl"), "202612110000");
    let j = ctx(&sb, &[]);
    assert_eq!(j["sessions"], 10);
    assert_eq!(j["now"]["tokens"], 100_000);
}

fn touch(p: &std::path::Path, stamp: &str) {
    assert!(std::process::Command::new("touch")
        .args(["-t", stamp])
        .arg(p)
        .status()
        .unwrap()
        .success());
}

#[test]
fn tc41_prefers_the_project_dir_else_all_projects() {
    let sb = Sb::new();
    let other = sb.home().join(".claude/projects/-other-project");
    fs::create_dir_all(&other).unwrap();
    for n in ["b", "c", "d"] {
        fs::write(other.join(format!("{n}.jsonl")), a(150_000) + "\n").unwrap();
    }
    sb.session("a.jsonl", &[a(50_000)]);
    let j = ctx(&sb, &[]);
    assert_eq!(
        (j["now"]["tokens"].as_u64(), j["sessions"].as_u64()),
        (Some(50_000), Some(1))
    );
    fs::remove_dir_all(sb.sessions_dir()).unwrap();
    let j = ctx(&sb, &[]);
    assert_eq!(
        (j["now"]["tokens"].as_u64(), j["sessions"].as_u64()),
        (Some(150_000), Some(3))
    );
    sb.session("only-garbage.jsonl", &["garbage".into()]); // preferred dir has no usable session
    let j = ctx(&sb, &[]);
    assert_eq!(
        (j["now"]["tokens"].as_u64(), j["sessions"].as_u64()),
        (Some(150_000), Some(3))
    );
}

#[test]
fn tc42_skills_plugin_prefix_and_agents_are_attributed() {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.skill("beta", 636);
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\n    \"flow@flow\": true\n  }\n}\n",
    );
    sb.write(
        &sb.home().join(".claude/agents/reviewer.md"),
        "---\nname: reviewer\ndescription: r\n---\n",
    );
    let agent_line = |n: &str| format!("- {n}: {}", "x".repeat(159 - format!("- {n}: ").len()));
    let agents = json!({"type": "attachment", "attachment": {"type": "agent_listing_delta", "addedTypes": ["flow:reviewer", "reviewer"], "addedLines": [agent_line("flow:reviewer"), agent_line("reviewer")]}});
    sb.session(
        "s1.jsonl",
        &[
            listing(&[
                ("alpha", 318),
                ("beta", 636),
                ("flow:a", 159),
                ("flow:b", 159),
                ("flowx:c", 159),
            ]),
            agents.to_string(),
            a(90_000),
        ],
    );
    let j = ctx(&sb, &["--scope", "user"]);
    assert_eq!(piece(&j, "skill", "alpha")["tokens"], 100);
    assert_eq!(piece(&j, "skill", "alpha")["source"], "measured");
    assert_eq!(piece(&j, "skill", "beta")["tokens"], 200);
    let flow = piece(&j, "plugin", "flow@flow");
    assert_eq!(
        (flow["tokens"].as_u64(), flow["source"].as_str()),
        (Some(150), Some("measured")),
        "159*3 chars; flowx: is not flow:"
    );
    assert_eq!(piece(&j, "agent", "reviewer")["tokens"], 50);
}

#[test]
fn tc43_mcp_cost_is_block_plus_deferred_names() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"srv\":{\"command\":\"x\"},\"quiet\":{\"command\":\"y\"}}}\n",
    );
    let block = format!("## srv\n{}", "x".repeat(285));
    let instr = json!({"type": "attachment", "attachment": {"type": "mcp_instructions_delta", "addedNames": ["other", "srv"], "addedBlocks": ["## other\nignored", block]}});
    let defer = json!({"type": "attachment", "attachment": {"type": "deferred_tools_delta", "addedNames": ["mcp__srv__t1", "mcp__srv__t2", "mcp__other__z"]}});
    sb.session(
        "s1.jsonl",
        &[instr.to_string(), defer.to_string(), a(90_000)],
    );
    let j = ctx(&sb, &[]);
    let srv = piece(&j, "mcp", "srv");
    assert_eq!(
        (srv["tokens"].as_u64(), srv["source"].as_str()),
        (Some(100), Some("measured"))
    );
    let q = piece(&j, "mcp", "quiet");
    assert_eq!(
        (q["tokens"].as_u64(), q["source"].as_str()),
        (Some(0), Some("unknown"))
    );
}

#[test]
fn tc44_fallback_sources() {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.write(
        &sb.home().join(".claude/agents/reviewer.md"),
        &format!(
            "---\nname: reviewer\ndescription: {}\n---\n",
            "x".repeat(147)
        ),
    );
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"srv\":{\"command\":\"x\"}}}\n",
    );
    // The desktop-app tools are listed only where the desktop app is installed.
    sb.write(
        &sb.home()
            .join("Library/Application Support/Claude/claude_desktop_config.json"),
        "{}",
    );
    sb.session("s1.jsonl", &[a(90_000)]);
    let j = ctx(&sb, &[]);
    assert_eq!(
        (
            piece(&j, "skill", "alpha")["tokens"].as_u64(),
            piece(&j, "skill", "alpha")["source"].as_str()
        ),
        (Some(100), Some("frontmatter"))
    );
    assert_eq!(
        (
            piece(&j, "agent", "reviewer")["tokens"].as_u64(),
            piece(&j, "agent", "reviewer")["source"].as_str()
        ),
        (Some(50), Some("frontmatter"))
    );
    assert_eq!(piece(&j, "mcp", "srv")["source"], "unknown");
    let b = piece(&j, "desktop", "Claude_Browser");
    assert_eq!(b["source"], "research");
    let listed = sb.json(&["list", "--json"]);
    let lt = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "Claude_Browser")
        .unwrap()["est_tokens"]
        .clone();
    assert_eq!(b["tokens"], lt);
    sb.session("s1.jsonl", &[listing(&[("alpha", 636)]), a(90_000)]);
    let j = ctx(&sb, &[]);
    assert_eq!(
        (
            piece(&j, "skill", "alpha")["tokens"].as_u64(),
            piece(&j, "skill", "alpha")["source"].as_str()
        ),
        (Some(200), Some("measured"))
    );
    assert_eq!(
        piece(&j, "agent", "reviewer")["source"],
        "frontmatter",
        "other pieces keep their fallback"
    );
}

fn what_if_sb() -> Sb {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.skill("beta", 636);
    sb.write(
        &sb.user_settings(),
        "{\n  \"skillOverrides\": {\n    \"beta\": \"off\"\n  }\n}\n",
    );
    sb.session(
        "s1.jsonl",
        &[listing(&[("alpha", 318), ("beta", 636)]), a(90_000)],
    );
    sb
}

#[test]
fn tc45_what_if_arithmetic() {
    let sb = what_if_sb();
    let after = |args: &[&str]| {
        let j = ctx(&sb, args);
        (
            j["after"]["tokens"].as_i64().unwrap(),
            j["delta"].as_i64().unwrap(),
        )
    };
    // the session listed beta (200) but it is off today, so "now" is 90000 - 200
    assert_eq!(after(&["--disable", "skill:alpha"]), (89_700, -100));
    assert_eq!(after(&["--enable", "skill:beta"]), (90_000, 200));
    assert_eq!(
        after(&["--disable", "skill:alpha", "--enable", "skill:beta"]),
        (89_900, 100)
    );
    assert_eq!(after(&["--disable", "skill:beta"]), (89_800, 0));
    assert_eq!(after(&["--enable", "skill:alpha"]), (89_800, 0));
    assert_eq!(
        after(&["--disable", "skill:alpha", "--disable", "skill:alpha"]),
        (89_700, -100)
    );
    let j = ctx(&sb, &["--disable", "skill:alpha"]);
    let p = j["after"]["pct"]["200000"].as_f64().unwrap();
    assert!(
        (p - 44.95).abs() <= 0.05 + 1e-9
            && (j["after"]["pct"]["1000000"].as_f64().unwrap() - 9.0).abs() < 0.05
    );
}

#[test]
fn tc46_bad_names_and_syntax_exit_2() {
    let sb = what_if_sb();
    let before = fs::read_to_string(sb.user_settings()).unwrap();
    let bad: [&[&str]; 8] = [
        &["--enable", "skill:nope"],
        &["--disable", "plugin:flow@flow"],
        &["--enable", "foo:bar"],
        &["--enable", "alpha"],
        &["--enable", ":alpha"],
        &["--disable", "skill:"],
        &["--scope", "bogus"],
        &["--disable", "skill:alpha", "--enable", "skill:nope"],
    ];
    for args in bad {
        let mut v = vec!["context", "--json"];
        v.extend_from_slice(args);
        let o = sb.run(&v);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", se(&o));
        assert!(so(&o).is_empty(), "{args:?} printed {}", so(&o));
        assert!(!se(&o).trim().is_empty());
    }
    let o = sb.run(&["context", "--enable", "skill:nope"]);
    assert!(se(&o).contains("unknown skill: nope"), "{}", se(&o));
    let o = sb.run(&["context", "--enable", "foo:bar"]);
    assert!(se(&o).contains("unknown kind: foo"), "{}", se(&o));
    let o = sb.run(&["context", "--enable", "Skill:alpha"]);
    assert_eq!(o.status.code(), Some(2), "KIND is case-sensitive");
    assert_eq!(fs::read_to_string(sb.user_settings()).unwrap(), before);
}

#[test]
fn tc47_names_split_on_the_first_colon_only() {
    let sb = Sb::new();
    // the item is named by the frontmatter `name`, not by its folder
    sb.write(
        &sb.home().join(".claude/skills/ns-tool/SKILL.md"),
        &format!(
            "---\nname: ns:tool\ndescription: {}\n---\n",
            "x".repeat(318 - "- ns:tool: ".len())
        ),
    );
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"a:b\":{\"command\":\"x\"}}}\n",
    );
    sb.session("s1.jsonl", &[listing(&[("ns:tool", 318)]), a(90_000)]);
    let j = ctx(&sb, &["--disable", "skill:ns:tool"]);
    assert_eq!(piece(&j, "skill", "ns:tool")["name"], "ns:tool");
    assert_eq!(
        (j["delta"].as_i64(), j["after"]["tokens"].as_i64()),
        (Some(-100), Some(89_900))
    );
    let j = ctx(&sb, &["--disable", "mcp:a:b"]);
    assert_eq!(j["delta"], 0);
    assert_eq!(piece(&j, "mcp", "a:b")["name"], "a:b");
    let o = sb.run(&["context", "--json", "--disable", "plugin:flow@flow:extra"]);
    assert_eq!(o.status.code(), Some(2));
    // a skill with a colon that is a LOCAL skill can be switched too
    sb.ok(&["disable", "skill", "ns:tool", "--scope", "user"]);
    assert!(sb
        .read(&sb.user_settings())
        .contains("\"ns:tool\": \"off\""));
}

#[test]
fn tc48_percentages_and_window() {
    for (n, p200, p1m) in [
        (333u64, 0.2, 0.0),
        (90_000, 45.0, 9.0),
        (199_999, 100.0, 20.0),
        (1_000_000, 500.0, 100.0),
    ] {
        let sb = Sb::new();
        sb.session("s.jsonl", &[a(n)]);
        let j = ctx(&sb, &[]);
        assert_eq!(j["now"]["pct"]["200000"].as_f64(), Some(p200), "{n}");
        assert_eq!(j["now"]["pct"]["1000000"].as_f64(), Some(p1m), "{n}");
    }
    let sb = Sb::new();
    sb.session("s.jsonl", &[a(90_000)]);
    assert_eq!(
        ctx(&sb, &["--window", "400000"])["now"]["pct"],
        json!({"200000": 45.0, "1000000": 9.0, "400000": 22.5})
    );
    assert_eq!(
        ctx(&sb, &["--window", "200000"])["now"]["pct"],
        json!({"200000": 45.0, "1000000": 9.0})
    );
    for bad in ["0", "abc"] {
        assert_eq!(
            sb.run(&["context", "--window", bad]).status.code(),
            Some(2),
            "--window {bad}"
        );
    }
}

#[test]
fn tc49_json_shape_is_exact() {
    let sb = what_if_sb();
    let j = ctx(&sb, &["--disable", "skill:alpha"]);
    let mut k = keys(&j);
    k.sort();
    assert_eq!(k, ["after", "delta", "method", "now", "pieces", "sessions"]);
    assert_eq!(keys(&j["now"]), ["tokens", "pct"].map(String::from));
    assert!(j["after"].is_object() && j["delta"].is_i64());
    for p in j["pieces"].as_array().unwrap() {
        let mut pk = keys(p);
        pk.sort();
        assert_eq!(pk, ["enabled", "kind", "name", "source", "tokens"]);
    }
    let none = ctx(&sb, &[]);
    assert!(none["after"].is_null());
    assert_eq!(none["delta"], 0);
    let toks: Vec<u64> = none["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["tokens"].as_u64().unwrap())
        .collect();
    assert!(
        toks.windows(2).all(|w| w[0] >= w[1]),
        "pieces sorted by tokens descending"
    );
}

#[test]
fn tc50_human_output_format() {
    let sb = Sb::new();
    let lines: Vec<(String, usize)> = (1..=12).map(|k| (format!("s{k:02}"), 318 * k)).collect();
    for (n, l) in &lines {
        sb.skill(n, *l);
    }
    let refs: Vec<(&str, usize)> = lines.iter().map(|(n, l)| (n.as_str(), *l)).collect();
    for (i, n) in [80_000u64, 90_000, 100_000].iter().enumerate() {
        sb.session(&format!("s{i}.jsonl"), &[listing(&refs), a(*n)]);
    }
    let h = sb.ok(&["context", "--scope", "user"]);
    let l: Vec<&str> = h.lines().collect();
    assert_eq!(
        l[0], "Start context now: ~90000 tokens (45.0% of 200k, 9.0% of 1M) [estimate]",
        "{h}"
    );
    assert!(l[1].contains("measured from 3 recent session(s)"), "{h}");
    let h = sb.ok(&["context", "--scope", "user", "--disable", "skill:s12"]);
    assert!(
        h.contains("After changes: ~88800 tokens (44.4% of 200k, 8.9% of 1M), change -1200"),
        "{h}"
    );
    let rows: Vec<&str> = h
        .lines()
        .skip_while(|l| !l.starts_with("Largest"))
        .skip(1)
        .take_while(|l| !l.trim().is_empty())
        .collect();
    assert_eq!(rows.len(), 10, "{h}");
    assert!(
        rows[0].contains("s12") && rows[0].contains("1200") && rows[0].contains("measured"),
        "{}",
        rows[0]
    );
    assert!(
        rows[9].contains("s03") && rows[9].contains("300"),
        "{}",
        rows[9]
    );
    fs::remove_dir_all(sb.sessions_dir()).unwrap();
    let h = sb.ok(&["context", "--scope", "user"]);
    assert!(h.contains("model estimate (no transcripts found)"), "{h}");
}

#[test]
fn tc51_scope_status_and_list() {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.write(
        &sb.local_settings(),
        "{\n  \"skillOverrides\": {\n    \"alpha\": \"off\"\n  }\n}\n",
    );
    sb.session("s1.jsonl", &[listing(&[("alpha", 318)]), a(90_000)]);
    let proj = ctx(&sb, &["--disable", "skill:alpha", "--scope", "project"]);
    assert_eq!(
        (proj["after"]["tokens"].as_i64(), proj["delta"].as_i64()),
        (Some(89_900), Some(0)),
        "off in the project view"
    );
    let user = ctx(&sb, &["--disable", "skill:alpha", "--scope", "user"]);
    assert_eq!(
        (user["after"]["tokens"].as_i64(), user["delta"].as_i64()),
        (Some(89_900), Some(-100))
    );
    let default = ctx(&sb, &["--disable", "skill:alpha"]);
    assert_eq!(default["delta"], 0, "default scope is project");
    let st = sb.ok(&["status"]);
    assert_eq!(
        st.lines()
            .filter(|l| l.starts_with("Start context now: ~"))
            .count(),
        1,
        "{st}"
    );
    let list = sb.ok(&["list"]);
    assert!(!list.contains("Start context"));
    let lj = sb.json(&["list", "--json"]);
    assert!(
        lj.as_array()
            .unwrap()
            .iter()
            .all(|i| i.get("est_source").is_none()),
        "list --json keeps its shape"
    );
}

#[test]
fn tc42_each_piece_keeps_the_newest_session_that_mentions_it() {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.skill("beta", 636);
    let old = sb.session(
        "old.jsonl",
        &[listing(&[("alpha", 318), ("beta", 636)]), a(90_000)],
    );
    touch(&old, "202612100000");
    let new = sb.session("new.jsonl", &[listing(&[("alpha", 636)]), a(90_000)]);
    touch(&new, "202612110000");
    let j = ctx(&sb, &["--scope", "user"]);
    assert_eq!(
        piece(&j, "skill", "alpha")["tokens"],
        200,
        "newest session wins for alpha"
    );
    let beta = piece(&j, "skill", "beta");
    assert_eq!(
        (beta["tokens"].as_u64(), beta["source"].as_str()),
        (Some(200), Some("measured")),
        "beta only appears in the older one"
    );
}

#[test]
fn tc48_human_window_label_is_short() {
    let sb = Sb::new();
    sb.session("s.jsonl", &[a(90_000)]);
    let h = sb.ok(&["context", "--window", "400000"]);
    assert!(h.contains("22.5% of 400k"), "{h}");
}

#[cfg(unix)]
#[test]
fn tc64_fifo_and_device_transcripts_do_not_hang() {
    let sb = Sb::new();
    sb.session("good.jsonl", &[a(90_000)]);
    let fifo = sb.sessions_dir().join("pipe.jsonl");
    assert!(std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap()
        .success());
    #[cfg(unix)]
    std::os::unix::fs::symlink("/dev/zero", sb.sessions_dir().join("zero.jsonl")).unwrap();
    let t = std::time::Instant::now();
    let j = ctx(&sb, &[]);
    assert!(t.elapsed().as_secs() < 10, "hung");
    assert_eq!(
        (j["sessions"].as_u64(), j["now"]["tokens"].as_u64()),
        (Some(1), Some(90_000))
    );
}

#[test]
fn tc65_absurd_usage_numbers_are_unusable() {
    let sb = Sb::new();
    sb.session("good.jsonl", &[a(90_000)]);
    sb.session(
        "wrap.jsonl",
        &["{\"type\":\"assistant\",\"message\":{\"usage\":{\"input_tokens\":18446744073709551615,\"cache_read_input_tokens\":18446744073709551615}}}".into()],
    );
    let j = ctx(&sb, &[]);
    assert_eq!(
        (j["sessions"].as_u64(), j["now"]["tokens"].as_u64()),
        (Some(1), Some(90_000))
    );
}

#[test]
fn tc66_server_names_with_shared_prefix_do_not_steal_tools() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"my\":{\"command\":\"x\"},\"my__srv\":{\"command\":\"y\"},\"my.dot\":{\"command\":\"z\"}}}\n",
    );
    let defer = json!({"type": "attachment", "attachment": {"type": "deferred_tools_delta", "addedNames": ["mcp__my__a", "mcp__my__srv__t", "mcp__my_dot__q"]}});
    sb.session("s1.jsonl", &[defer.to_string(), a(90_000)]);
    let j = ctx(&sb, &[]);
    let t = |n: &str| piece(&j, "mcp", n)["tokens"].as_u64().unwrap();
    // chars: "my__a"(5)+5+1=11, "my__srv__t"(10)+6=16, "my_dot__q"(9)+6=15; tokens = chars/3.18 rounded
    assert_eq!((t("my"), t("my__srv"), t("my.dot")), (3, 5, 5));
}

#[test]
fn tc67_same_piece_enabled_and_disabled_is_refused() {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.session("s1.jsonl", &[listing(&[("alpha", 318)]), a(90_000)]);
    let out = sb.run(&[
        "context",
        "--enable",
        "skill:alpha",
        "--disable",
        "skill:alpha",
    ]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn tc68_skill_override_by_folder_name_and_crlf() {
    let sb = Sb::new();
    let dir = sb.home().join(".claude/skills/folder-x");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\r\nname: real-name\r\ndescription: does things\r\n---\r\nbody\r\n",
    )
    .unwrap();
    sb.write(
        &sb.user_settings(),
        "{\n  \"skillOverrides\": {\n    \"folder-x\": \"off\"\n  }\n}\n",
    );
    let j = ctx(&sb, &[]);
    let p = piece(&j, "skill", "real-name");
    assert_eq!(p["enabled"], false, "folder-name override counts");
    assert!(
        p["tokens"].as_u64().unwrap() > 0,
        "CRLF frontmatter is read"
    );
    sb.ok(&["enable", "skill", "real-name", "--scope", "user"]);
    let j = ctx(&sb, &[]);
    assert_eq!(piece(&j, "skill", "real-name")["enabled"], true);
    let s = fs::read_to_string(sb.user_settings()).unwrap();
    assert!(!s.contains("folder-x"), "{s}");
}

#[test]
fn tc69_desktop_deny_rule_is_listed_without_the_app() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"permissions\": {\"deny\": [\"mcp__Claude_Browser\"]}\n}\n",
    );
    let j = ctx(&sb, &[]);
    let p = piece(&j, "desktop", "Claude_Browser");
    assert_eq!(
        (p["enabled"].as_bool(), p["tokens"].as_u64()),
        (Some(false), Some(0))
    );
    assert!(j["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["kind"] != "desktop" || x["name"] == "Claude_Browser"));
}

#[test]
fn tc70_non_integer_usage_makes_the_session_unusable() {
    let sb = Sb::new();
    sb.session("good.jsonl", &[a(90_000)]);
    for (i, v) in ["-5", "1.5", "\"5\"", "null"].iter().enumerate() {
        sb.session(
            &format!("bad{i}.jsonl"),
            &[format!("{{\"type\":\"assistant\",\"message\":{{\"usage\":{{\"input_tokens\":{v},\"cache_creation_input_tokens\":100,\"cache_read_input_tokens\":100}}}}}}")],
        );
    }
    let j = ctx(&sb, &[]);
    assert_eq!(
        (j["sessions"].as_u64(), j["now"]["tokens"].as_u64()),
        (Some(1), Some(90_000))
    );
}

#[test]
fn tc71_unlisted_skills_are_not_added_to_old_sessions() {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    let dir = sb.home().join(".claude/skills/hidden");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!(
            "---\nname: hidden\ndescription: {}\ndisable-model-invocation: true\n---\n",
            "x".repeat(600)
        ),
    )
    .unwrap();
    sb.session("s1.jsonl", &[listing(&[("alpha", 318)]), a(90_000)]);
    let j = ctx(&sb, &[]);
    assert_eq!(
        j["now"]["tokens"], 90_000,
        "hidden skill is not in any listing"
    );
    assert_eq!(piece(&j, "skill", "hidden")["tokens"], 0);
}

/// A transcript with the request records Claude Code 2.1.x writes: the system message
/// carries the MCP instructions, the shape carries every tool schema.
fn request_lines(total: u64) -> Vec<String> {
    let sys_msg = format!(
        "# Environment\n{}\n# MCP Server Instructions\n\nintro\n\n## kanban\n{}\n## computer-use\n{}",
        "e".repeat(1000),
        "k".repeat(3000),
        "c".repeat(600)
    );
    let shape = json!({"type":"api-request-shape","shapeHash":"S","shape":{
    "system":[{"type":"text","text":"s".repeat(1500)}],
    "tools":[
        {"name":"Read","description":"d".repeat(800),"input_schema":{}},
        {"name":"mcp__Claude_Browser__click","description":"b".repeat(1500),"input_schema":{}},
        {"name":"mcp__kanban__list","description":"l".repeat(300),"input_schema":{}}
    ]}});
    let sysb = json!({"type":"api-request-blob","hash":"M","message":{"role":"system","content":[{"type":"text","text":sys_msg}]}});
    let userb = json!({"type":"api-request-blob","hash":"U","message":{"role":"user","content":[{"type":"text","text":"hello"}]}});
    let req = json!({"type":"api-request","shapeHash":"S","tail":["U","M"]});
    vec![
        shape.to_string(),
        sysb.to_string(),
        userb.to_string(),
        req.to_string(),
        a(total),
    ]
}

#[test]
fn tc72_request_records_measure_mcp_and_the_fixed_part() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    sb.session("s1.jsonl", &request_lines(2_500));
    let j = ctx(&sb, &[]);
    let k = piece(&j, "mcp", "kanban");
    assert_eq!(k["source"], "measured");
    // kanban = 3000+~10 instruction chars + its tool schema, out of a ~2500 token request
    let t = k["tokens"].as_u64().unwrap();
    assert!((900..1700).contains(&t), "kanban tokens {t}");
    let h = sb.ok(&["context"]);
    assert!(h.contains("Not switchable: ~"), "{h}");
    assert!(
        h.contains("system prompt") && h.contains("Built-in tools"),
        "{h}"
    );
    // switching it off takes exactly its measured size off
    let off = ctx(&sb, &["--disable", "mcp:kanban"]);
    assert_eq!(off["delta"].as_i64(), Some(-(t as i64)));
}

#[test]
fn tc73_unbelievable_request_records_are_ignored() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    // 100 tokens cannot hold ~8000 characters: the records do not describe this request
    sb.session("s1.jsonl", &request_lines(100));
    let h = sb.ok(&["context"]);
    assert!(!h.contains("Not switchable"), "{h}");
}

#[test]
fn tc75_skill_listing_after_the_last_server_is_not_charged_to_it() {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    let skills = format!(
        "The following skills are available for use with the Skill tool:\n\n- alpha: {}\n- other: {}",
        "x".repeat(300),
        "y".repeat(6000)
    );
    let sys_msg = format!(
        "# Environment\nenv\n# MCP Server Instructions\n\n## kanban\n{}\n\n{}",
        "k".repeat(400),
        skills
    );
    let lines = vec![
        json!({"type":"api-request-shape","shapeHash":"S","shape":{"system":[{"type":"text","text":"s".repeat(900)}],"tools":[]}}).to_string(),
        json!({"type":"api-request-blob","hash":"M","message":{"role":"system","content":[{"type":"text","text":sys_msg}]}}).to_string(),
        json!({"type":"api-request","shapeHash":"S","tail":["M"]}).to_string(),
        a(2_600),
    ];
    sb.session("s1.jsonl", &lines);
    let j = ctx(&sb, &[]);
    let k = piece(&j, "mcp", "kanban")["tokens"].as_u64().unwrap();
    assert!(k < 250, "kanban got the skill listing: {k}");
    // the listed skill line is measured from the system message
    let al = piece(&j, "skill", "alpha");
    assert_eq!(al["source"], "measured");
    let h = sb.ok(&["context"]);
    assert!(h.contains("of skill/agent/tool-name listings"), "{h}");
}

/// One session whose first request has the given system text, tools and usage.
fn req_session(sb: &Sb, sys_msg: &str, tools: &[(&str, usize)], total: u64) {
    let tools: Vec<Value> = tools
        .iter()
        .map(|(n, c)| json!({"name": n, "description": "d".repeat(*c), "input_schema": {}}))
        .collect();
    let lines = vec![
        json!({"type":"api-request-shape","shapeHash":"S","shape":{"system":[{"type":"text","text":"s"}],"tools":tools}}).to_string(),
        json!({"type":"api-request-blob","hash":"M","message":{"role":"system","content":[{"type":"text","text":sys_msg}]}}).to_string(),
        json!({"type":"api-request","shapeHash":"S","tail":["M"]}).to_string(),
        a(total),
    ];
    sb.session("s1.jsonl", &lines);
}

#[test]
fn tc76_prefix_named_servers_keep_their_own_tools() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"my\":{\"command\":\"x\"},\"my__srv\":{\"command\":\"y\"}}}\n",
    );
    req_session(
        &sb,
        &format!("# MCP Server Instructions\n\n## my\n{}", "m".repeat(100)),
        &[("mcp__my__a", 100), ("mcp__my__srv__b", 3000)],
        1_500,
    );
    let j = ctx(&sb, &[]);
    let t = |n: &str| piece(&j, "mcp", n)["tokens"].as_u64().unwrap();
    assert!(
        t("my") < 200,
        "my took the other server's tools: {}",
        t("my")
    );
    assert!(
        t("my__srv") > 800,
        "my__srv lost its tools: {}",
        t("my__srv")
    );
}

#[test]
fn tc77_subheadings_in_instructions_are_not_servers() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    req_session(
        &sb,
        &format!(
            "# MCP Server Instructions\n\n## kanban\n{}\n## Sub heading\n{}\n## Other part\n{}",
            "a".repeat(1000),
            "b".repeat(1000),
            "c".repeat(1000)
        ),
        &[("Read", 100)],
        1_200,
    );
    let j = ctx(&sb, &[]);
    let t = piece(&j, "mcp", "kanban")["tokens"].as_u64().unwrap();
    // all 3000+ chars belong to kanban: ~3000 chars of ~3200 total
    assert!(t > 1000, "kanban lost its sub-sections: {t}");
}

#[test]
fn tc78_plugin_mcp_server_is_charged_to_the_plugin() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\"x@m\": true}\n}\n",
    );
    req_session(
        &sb,
        &format!(
            "# MCP Server Instructions\n\n## plugin:x:y\n{}",
            "p".repeat(1500)
        ),
        &[("mcp__plugin_x_y__t", 1500)],
        1_200,
    );
    let j = ctx(&sb, &[]);
    let t = piece(&j, "plugin", "x@m")["tokens"].as_u64().unwrap();
    assert!(
        (600..=1_200).contains(&t),
        "plugin got {t}, the whole request is 1200"
    );
    let off = ctx(&sb, &["--disable", "plugin:x@m"]);
    assert_eq!(off["delta"].as_i64(), Some(-(t as i64)));
}

#[test]
fn tc79_plugin_ids_that_are_prefixes_of_each_other() {
    let sb = Sb::new();
    sb.write(
        &sb.user_settings(),
        "{\n  \"enabledPlugins\": {\"x@m\": true, \"x_y@m\": true}\n}\n",
    );
    req_session(
        &sb,
        &format!(
            "# MCP Server Instructions\n\n## plugin:x:y\n{}\n## plugin:x_y:z\n{}",
            "a".repeat(500),
            "b".repeat(3000)
        ),
        &[("mcp__plugin_x_y__t", 100), ("mcp__plugin_x_y_z__t", 100)],
        1_300,
    );
    let j = ctx(&sb, &[]);
    let x = piece(&j, "plugin", "x@m")["tokens"].as_u64().unwrap();
    let xy = piece(&j, "plugin", "x_y@m")["tokens"].as_u64().unwrap();
    assert!(
        x + xy <= 1_300,
        "plugins together exceed the request: {x}+{xy}"
    );
    assert!(xy > x, "x_y owns the bigger server: {x} vs {xy}");
}

#[test]
fn tc80_hyphenated_subheading_is_not_a_server() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"codegraph\":{\"command\":\"x\"}}}\n",
    );
    req_session(
        &sb,
        &format!(
            "# MCP Server Instructions\n\n## codegraph\n{}\n## Anti-patterns\n{}",
            "a".repeat(1000),
            "b".repeat(1000)
        ),
        &[("Read", 100)],
        900,
    );
    let t = piece(&ctx(&sb, &[]), "mcp", "codegraph")["tokens"]
        .as_u64()
        .unwrap();
    assert!(t > 600, "codegraph lost the Anti-patterns section: {t}");
}

#[test]
fn tc81_colon_headings_with_spaces_are_subheadings_and_announced_servers_are_known() {
    let sb = Sb::new();
    sb.write(
        &sb.proj().join(".mcp.json"),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    // `plainword` is in no config and has no tools: only the announcement names it
    let announce = json!({"type":"attachment","attachment":{"type":"mcp_instructions_delta","addedNames":["kanban","plainword"],"addedBlocks":["x","y"]}});
    let mut lines = vec![announce.to_string()];
    let sys = format!(
        "# MCP Server Instructions\n\n## kanban\n{}\n## One tool: codegraph_explore - use it\n{}\n## plainword\n{}",
        "a".repeat(1000),
        "b".repeat(1000),
        "c".repeat(1000)
    );
    let tools: Vec<Value> = vec![json!({"name":"Read","description":"d","input_schema":{}})];
    lines.push(json!({"type":"api-request-shape","shapeHash":"S","shape":{"system":[{"type":"text","text":"s"}],"tools":tools}}).to_string());
    lines.push(json!({"type":"api-request-blob","hash":"M","message":{"role":"system","content":[{"type":"text","text":sys}]}}).to_string());
    lines.push(json!({"type":"api-request","shapeHash":"S","tail":["M"]}).to_string());
    lines.push(a(1_000));
    sb.session("s1.jsonl", &lines);
    let j = ctx(&sb, &[]);
    let k = piece(&j, "mcp", "kanban")["tokens"].as_u64().unwrap();
    // kanban owns its section and the colon sub-heading (~2000 of ~3000 chars of 1000 tokens)
    assert!((550..=750).contains(&k), "kanban {k}");
}

#[test]
fn tc82_builtin_tools_are_measured_and_switched_with_a_deny_rule() {
    let sb = Sb::new();
    req_session(
        &sb,
        "# Environment\nenv",
        &[
            ("Artifact", 6000),
            ("Read", 400),
            ("DeferredToolPlaceholder", 10),
        ],
        2_300,
    );
    let j = ctx(&sb, &[]);
    let art = piece(&j, "tool", "Artifact");
    assert_eq!(art["source"], "measured");
    let t = art["tokens"].as_u64().unwrap();
    assert!((1_700..2_300).contains(&t), "Artifact {t}");
    assert!(j["pieces"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["name"] != "DeferredToolPlaceholder"));
    // what-if equals its measured tokens
    let off = ctx(&sb, &["--disable", "tool:Artifact"]);
    assert_eq!(off["delta"].as_i64(), Some(-(t as i64)));
    // writing: a plain deny rule, owned by the tool, removable again
    sb.ok(&["disable", "tool", "Artifact", "--scope", "user"]);
    let s = fs::read_to_string(sb.user_settings()).unwrap();
    assert!(s.contains("\"deny\"") && s.contains("\"Artifact\""), "{s}");
    let j = ctx(&sb, &["--scope", "user"]);
    assert_eq!(piece(&j, "tool", "Artifact")["enabled"], false);
    sb.ok(&["enable", "tool", "Artifact", "--scope", "user"]);
    let s = fs::read_to_string(sb.user_settings()).unwrap();
    assert!(!s.contains("Artifact"), "{s}");
}

#[test]
fn tc83_core_tools_warn_and_mcp_names_are_refused_as_tools() {
    let sb = Sb::new();
    req_session(&sb, "# Environment\nenv", &[("Read", 400)], 1_000);
    let out = sb.run(&["disable", "tool", "Read", "--scope", "user", "--dry-run"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("core tool"), "{text}");
    let bad = sb.run(&["disable", "tool", "mcp__kanban", "--scope", "user"]);
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn tc84_unknown_tool_name_warns_but_is_written() {
    let sb = Sb::new();
    req_session(&sb, "# Environment\nenv", &[("Artifact", 600)], 250);
    let out = sb.run(&[
        "disable",
        "tool",
        "artifact",
        "--scope",
        "user",
        "--dry-run",
    ]);
    assert_eq!(out.status.code(), Some(0));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("no built-in tool named") && err.contains("case-sensitive"),
        "{err}"
    );
    let ok = sb.run(&[
        "disable",
        "tool",
        "Artifact",
        "--scope",
        "user",
        "--dry-run",
    ]);
    assert!(!String::from_utf8_lossy(&ok.stderr).contains("no built-in tool named"));
}

#[test]
fn an_mcp_server_in_user_scope_says_why_it_cannot_be_switched_even_when_it_is_measured() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use kit_cli::tui::{App, Mode};
    use kit_core::{Engine, Env, Scope};
    let sb = Sb::new();
    sb.write(
        &sb.claude_json(),
        "{\"mcpServers\":{\"kanban\":{\"command\":\"x\"}}}\n",
    );
    sb.session("s1.jsonl", &request_lines(2_500));
    let mut app = App::new(Engine::new(Env::new(sb.home(), &sb.proj())), Scope::User);
    let k = |c: KeyCode| KeyEvent::new(c, KeyModifiers::NONE);
    app.on_key(k(KeyCode::Tab)); // the MCP tab; the measured server sorts first
    app.on_key(k(KeyCode::Char(' ')));
    let Mode::Message(m) = app.mode.clone() else {
        panic!("no message after space on an MCP server in user scope");
    };
    assert!(m.contains("per project") && m.contains("press p"), "{m}");
    // the notice says why and what to do, not how the token figure was measured
    assert!(!m.contains("measured"), "{m}");
    assert!(m.trim_end().ends_with("--scope project)"), "{m}");
}
