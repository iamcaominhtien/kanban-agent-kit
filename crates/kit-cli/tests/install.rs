//! `install` / `uninstall` / `bundles` (M2). Case ids (TC-n) are the tester's cases on KAK-6.
mod common;
use common::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = "/opt/fake/kanban-kit";

struct K {
    sb: Sb,
    bundles: PathBuf,
}

type Snap = BTreeMap<PathBuf, Vec<u8>>;

fn mk(
    dir: &Path,
    name: &str,
    version: &str,
    files: &[(&str, &str, &str, Option<&str>)],
    hooks: Value,
) {
    let b = dir.join(name);
    let mut fl = Vec::new();
    for (dest, path, content, mode) in files {
        let p = b.join("files").join(dest).join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, content).unwrap();
        let mut f = json!({"dest": dest, "path": path});
        if let Some(m) = mode {
            f["mode"] = json!(m);
        }
        fl.push(f);
    }
    fs::create_dir_all(&b).unwrap();
    let j = json!({"name": name, "version": version, "description": format!("test bundle {name}"), "files": fl, "hooks": hooks});
    fs::write(
        b.join("bundle.json"),
        serde_json::to_string_pretty(&j).unwrap(),
    )
    .unwrap();
}

fn pre_hook() -> Value {
    json!([{"event": "PreToolUse", "matcher": "Agent", "args": "hook pre-agent", "timeout": 5}])
}

fn skill_files(n: &str) -> Vec<(String, String, String, Option<&'static str>)> {
    vec![
        (
            "skills".into(),
            format!("{n}/SKILL.md"),
            format!("---\nname: {n}\ndescription: test\n---\nbody\n"),
            None,
        ),
        (
            "skills".into(),
            format!("{n}/run.sh"),
            "#!/bin/sh\necho hi\n".into(),
            Some("0755"),
        ),
    ]
}

impl K {
    fn new() -> K {
        let sb = Sb::new();
        let bundles = sb.dir.path().join("bundles");
        let k = K { sb, bundles };
        let b = &k.bundles;
        mk(b, "hookb", "1.0.0", &[], pre_hook());
        let f = skill_files("fileb");
        let fr: Vec<(&str, &str, &str, Option<&str>)> = f
            .iter()
            .map(|(a, b, c, d)| (a.as_str(), b.as_str(), c.as_str(), *d))
            .collect();
        mk(b, "fileb", "1.0.0", &fr, json!([]));
        let m = skill_files("mixb");
        let mr: Vec<(&str, &str, &str, Option<&str>)> = m
            .iter()
            .map(|(a, b, c, d)| (a.as_str(), b.as_str(), c.as_str(), *d))
            .collect();
        mk(
            b,
            "mixb",
            "1.0.0",
            &mr,
            json!([{"event": "Stop", "args": "hook stop"}]),
        );
        mk(
            b,
            "agentb",
            "1.0.0",
            &[(
                "agents",
                "helper.md",
                "---\nname: helper\ndescription: h\n---\nhi\n",
                None,
            )],
            json!([]),
        );
        k
    }
    fn run_with(&self, cwd: &Path, bundles: &Path, args: &[&str]) -> Output {
        Command::new(bin())
            .env_clear()
            .envs(common::os_env())
            .env("HOME", self.sb.home())
            .env("PATH", std::env::var("PATH").unwrap())
            .env("KANBAN_KIT_BUNDLE_DIR", bundles)
            .current_dir(cwd)
            .args(args)
            .output()
            .unwrap()
    }
    fn run(&self, args: &[&str]) -> Output {
        self.run_with(&self.sb.proj(), &self.bundles, args)
    }
    fn ok(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(
            o.status.success(),
            "{args:?}\nout: {}\nerr: {}",
            so(&o),
            se(&o)
        );
        so(&o)
    }
    /// Exit code and stderr.
    fn code(&self, args: &[&str]) -> (i32, String) {
        let o = self.run(args);
        (o.status.code().unwrap(), se(&o))
    }
    fn inst(&self, name: &str, scope: &[&str]) -> Output {
        let mut a = vec!["install", name, "--hook-command", BIN];
        a.extend_from_slice(scope);
        self.run(&a)
    }
    fn inst_ok(&self, name: &str, scope: &[&str]) -> String {
        let o = self.inst(name, scope);
        assert!(
            o.status.success(),
            "install {name}\nout: {}\nerr: {}",
            so(&o),
            se(&o)
        );
        so(&o)
    }
    fn settings(&self) -> PathBuf {
        self.sb.user_settings()
    }
    fn manifest(&self) -> PathBuf {
        self.sb.home().join(".claude/kanban-kit/manifest.json")
    }
    fn skills(&self) -> PathBuf {
        self.sb.home().join(".claude/skills")
    }
    fn snap(&self) -> Snap {
        let mut m = Snap::new();
        for root in [self.sb.home(), self.sb.proj()] {
            walk(&root, &mut m);
        }
        m
    }
    fn hooks_of(&self, path: &Path, event: &str) -> Vec<Value> {
        // A settings file the kit created is removed again when nothing is left in it.
        let Ok(text) = fs::read_to_string(path) else {
            return Vec::new();
        };
        let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
        v["hooks"][event].as_array().cloned().unwrap_or_default()
    }
}

fn walk(p: &Path, m: &mut Snap) {
    let md = match fs::symlink_metadata(p) {
        Ok(x) => x,
        Err(_) => return,
    };
    if md.is_dir() {
        m.insert(p.to_path_buf(), b"<dir>".to_vec());
        let mut es: Vec<_> = fs::read_dir(p)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        es.sort();
        for e in es {
            walk(&e, m);
        }
    } else if md.file_type().is_symlink() {
        m.insert(
            p.to_path_buf(),
            format!("<link {}>", fs::read_link(p).unwrap().display()).into_bytes(),
        );
    } else {
        m.insert(p.to_path_buf(), fs::read(p).unwrap());
    }
}

fn backups(k: &K) -> usize {
    k.sb.backups().len()
}

// ---- TC-1, TC-24: listing and names ---------------------------------------------

#[test]
fn tc1_bundles_lists_and_writes_nothing() {
    let k = K::new();
    let before = k.snap();
    let out = k.ok(&["bundles"]);
    for n in ["hookb", "fileb", "mixb", "agentb"] {
        assert!(out.contains(n), "{out}");
    }
    assert!(out.contains("not installed"));
    assert_eq!(k.snap(), before, "listing wrote something");
    k.inst_ok("hookb", &["--scope", "user"]);
    let j: Value = serde_json::from_str(&k.ok(&["bundles", "--json"])).unwrap();
    let h = j
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "hookb")
        .unwrap();
    assert_eq!(h["version"], "1.0.0");
    assert_eq!(h["installed"][0], "user (1.0.0)");
    let f = j
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "fileb")
        .unwrap();
    assert_eq!(f["installed"].as_array().unwrap().len(), 0);
}

#[test]
fn tc24_unknown_and_pathlike_names_are_rejected_without_touching_anything() {
    let k = K::new();
    let before = k.snap();
    for name in ["nope", "../../etc", "../x", "a/b", "", "/abs/path"] {
        for cmd in ["install", "uninstall"] {
            let (c, e) = k.code(&[cmd, name, "--scope", "user", "--hook-command", BIN]);
            assert_eq!(c, 2, "{cmd} {name:?}: {e}");
        }
    }
    assert_eq!(k.snap(), before);
}

// ---- TC-2..TC-5: hook insertion ---------------------------------------------------

// these compare hook commands with a Unix path such as /opt/fake/kanban-kit
#[cfg(unix)]
#[test]
fn tc2_hook_into_settings_without_hooks_key_keeps_every_original_line() {
    let k = K::new();
    let orig = "{\n    \"model\": \"opus\",\n    \"env\": {\"A\": \"1\"}\n}\n";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("hookb", &["--scope", "user"]);
    let now = k.sb.read(&k.settings());
    for l in orig.lines() {
        assert!(
            now.lines()
                .any(|x| x == l || x.trim_end_matches(',') == l.trim_end_matches(',')),
            "lost line {l:?}\n{now}"
        );
    }
    let g = k.hooks_of(&k.settings(), "PreToolUse");
    assert_eq!(g.len(), 1);
    assert_eq!(g[0]["matcher"], "Agent");
    assert_eq!(
        g[0]["hooks"][0]["command"],
        format!("'{BIN}' hook pre-agent")
    );
    assert_eq!(g[0]["hooks"][0]["timeout"], 5);
    assert!(
        now.contains("\n        \"PreToolUse\""),
        "4-space style not kept:\n{now}"
    );
    assert_eq!(backups(&k), 1);
    let m: Value = serde_json::from_str(&k.sb.read(&k.manifest())).unwrap();
    assert_eq!(m["installs"][0]["bundle"], "hookb");
}

#[test]
fn tc3_kit_group_is_appended_and_user_groups_stay_byte_identical() {
    let k = K::new();
    let g1 = "{\"matcher\":\"Bash\", \"hooks\":[{\"type\":\"command\",\"command\":\"echo mine\"}]}";
    let g2 = "{\"matcher\":\"Edit\",\"hooks\":[{\"type\":\"command\",\"command\":\"echo e\"}]}";
    let user = format!("[ {g1},\n    {g2} ]");
    let orig = format!("{{\n  \"hooks\": {{\"PreToolUse\": {user}}}\n}}\n");
    k.sb.write(&k.settings(), &orig);
    k.inst_ok("hookb", &["--scope", "user"]);
    let now = k.sb.read(&k.settings());
    assert!(
        now.contains(&format!("[ {g1},\n    {g2},")),
        "user groups were rewritten:\n{now}"
    );
    let g = k.hooks_of(&k.settings(), "PreToolUse");
    assert_eq!(g.len(), 3);
    assert_eq!(g[2]["matcher"], "Agent");
}

#[test]
fn tc4_event_key_is_created_next_to_other_events() {
    let k = K::new();
    let orig = "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"x\"}]}]},\"theme\":\"dark\"}";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("hookb", &["--scope", "user"]);
    let now = k.sb.read(&k.settings());
    assert!(
        now.contains("\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"x\"}]}]"),
        "{now}"
    );
    assert!(now.contains("\"theme\":\"dark\""));
    assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 1);
}

#[test]
fn tc5_missing_settings_file_is_created_and_uninstall_leaves_no_hooks() {
    let k = K::new();
    assert!(!k.settings().exists());
    k.inst_ok("hookb", &["--scope", "user"]);
    assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 1);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    // The file did not exist before the install, so it does not exist after the uninstall.
    assert!(!k.settings().exists());
}

// ---- TC-6: idempotence --------------------------------------------------------------

#[test]
fn tc6_install_twice_changes_nothing() {
    let k = K::new();
    k.inst_ok("mixb", &["--scope", "user"]);
    let (snap, nb) = (k.snap(), backups(&k));
    let out = k.inst_ok("mixb", &["--scope", "user"]);
    assert!(out.contains("no change"), "{out}");
    assert_eq!(k.snap(), snap);
    assert_eq!(backups(&k), nb);
    let j: Value =
        serde_json::from_str(&k.inst_ok("mixb", &["--scope", "user", "--json"])).unwrap();
    assert_eq!(j["changed"], false);
    assert_eq!(j["files"].as_array().unwrap().len(), 0);
}

// ---- TC-7..TC-12: files and scopes -----------------------------------------------

#[cfg(unix)]
#[test]
fn tc7_skill_files_get_their_modes_and_settings_is_not_touched() {
    use std::os::unix::fs::PermissionsExt;
    let k = K::new();
    k.inst_ok("fileb", &["--scope", "user"]);
    let d = k.skills().join("fileb");
    assert_eq!(
        k.sb.read(&d.join("SKILL.md")),
        "---\nname: fileb\ndescription: test\n---\nbody\n"
    );
    let mode = |p: &str| fs::metadata(d.join(p)).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode("run.sh"), 0o755);
    assert_eq!(mode("SKILL.md"), 0o644);
    assert!(!k.settings().exists());
}

#[test]
fn tc8_agent_file_installs_and_uninstalls() {
    let k = K::new();
    k.inst_ok("agentb", &["--scope", "user"]);
    let f = k.sb.home().join(".claude/agents/helper.md");
    assert!(f.is_file());
    k.ok(&["uninstall", "agentb", "--scope", "user"]);
    assert!(!f.exists());
    assert!(
        !f.parent().unwrap().exists(),
        "the agents folder the kit created goes when empty"
    );
    // a folder that was there before stays
    fs::create_dir_all(f.parent().unwrap()).unwrap();
    k.inst_ok("agentb", &["--scope", "user"]);
    k.ok(&["uninstall", "agentb", "--scope", "user"]);
    assert!(f.parent().unwrap().is_dir());
}

#[test]
fn tc9_project_local_hooks_go_only_to_settings_local() {
    let k = K::new();
    let out = k.inst_ok("hookb", &["--scope", "project"]);
    assert!(out.contains("not git-ignored"), "{out}");
    assert_eq!(k.hooks_of(&k.sb.local_settings(), "PreToolUse").len(), 1);
    assert!(!k.sb.proj().join(".claude/settings.json").exists());
    // once the file is ignored the warning goes away
    k.ok(&["uninstall", "hookb", "--scope", "project"]);
    k.sb.write(
        &k.sb.proj().join(".gitignore"),
        ".claude/settings.local.json\n",
    );
    let out = k.inst_ok("hookb", &["--scope", "project"]);
    assert!(!out.contains("not git-ignored"), "{out}");
    assert!(!k.sb.proj().join(".claude/skills").exists());
}

#[test]
fn tc10_files_at_project_scope_without_shared_are_refused_whole() {
    let k = K::new();
    let before = k.snap();
    for b in ["fileb", "mixb"] {
        let o = k.inst(b, &["--scope", "project"]);
        assert_eq!(o.status.code(), Some(2), "{}", se(&o));
        assert!(se(&o).contains("--shared"), "{}", se(&o));
    }
    assert_eq!(k.snap(), before);
}

#[test]
fn tc11_shared_files_land_in_the_repo_and_tc12_hooks_are_refused_there() {
    let k = K::new();
    k.inst_ok("fileb", &["--scope", "project", "--shared"]);
    assert!(k.sb.proj().join(".claude/skills/fileb/SKILL.md").is_file());
    assert!(!k.sb.proj().join(".claude/settings.json").exists());
    let before = k.snap();
    for b in ["hookb", "mixb"] {
        let o = k.inst(b, &["--scope", "project", "--shared"]);
        assert_eq!(o.status.code(), Some(2), "{}", se(&o));
        assert!(
            se(&o).contains("absolute path") || se(&o).contains("path on your machine"),
            "{}",
            se(&o)
        );
    }
    assert_eq!(k.snap(), before);
}

// ---- TC-13..TC-17: conflicts and adopt ---------------------------------------------

#[test]
fn tc13_existing_unrecorded_file_is_a_conflict_and_nothing_is_written() {
    let k = K::new();
    let p = k.skills().join("fileb/SKILL.md");
    k.sb.write(&p, "mine\n");
    let before = k.snap();
    let (c, e) = k.code(&["install", "fileb", "--scope", "user"]);
    assert_eq!(c, 3, "{e}");
    assert!(e.contains("SKILL.md"), "{e}");
    assert_eq!(k.snap(), before);
}

#[test]
fn tc14_conflict_is_found_before_the_first_write() {
    let k = K::new();
    k.sb.write(&k.settings(), "{\"theme\":\"dark\"}\n");
    k.sb.write(&k.skills().join("mixb/run.sh"), "user script\n");
    let before = k.snap();
    let (c, _) = k.code(&["install", "mixb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 3);
    assert_eq!(k.snap(), before);
}

#[test]
fn tc15_adopt_takes_identical_files_only() {
    let k = K::new();
    let p = k.skills().join("fileb/SKILL.md");
    let script = k.skills().join("fileb/run.sh");
    k.sb.write(&p, "---\nname: fileb\ndescription: test\n---\nbody\n");
    k.sb.write(&script, "#!/bin/sh\necho hi\n");
    let bk = backups(&k);
    k.ok(&["install", "fileb", "--scope", "user", "--adopt"]);
    assert_eq!(
        backups(&k),
        bk,
        "an adopted file must not be rewritten or backed up"
    );
    k.ok(&["uninstall", "fileb", "--scope", "user"]);
    assert!(!p.exists() && !script.exists());
    // one byte different: not adopted
    k.sb.write(&p, "---\nname: fileb\ndescription: test\n---\nbody");
    let before = k.snap();
    let (c, _) = k.code(&["install", "fileb", "--scope", "user", "--adopt"]);
    assert_eq!(c, 3);
    assert_eq!(k.snap(), before);
}

// these compare hook commands with a Unix path such as /opt/fake/kanban-kit
#[cfg(unix)]
#[test]
fn tc16_identical_hook_added_by_the_user_needs_adopt() {
    let k = K::new();
    let h = format!("{{\"matcher\":\"Agent\",\"hooks\":[{{\"type\":\"command\",\"command\":\"'{BIN}' hook pre-agent\",\"timeout\":5}}]}}");
    let orig = format!("{{\"hooks\":{{\"PreToolUse\":[{h}]}}}}\n");
    k.sb.write(&k.settings(), &orig);
    let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 3, "{e}");
    assert_eq!(k.sb.read(&k.settings()), orig);
    k.inst_ok("hookb", &["--scope", "user", "--adopt"]);
    assert_eq!(
        k.sb.read(&k.settings()),
        orig,
        "adopt must not change the file"
    );
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 0);
}

// these compare hook commands with a Unix path such as /opt/fake/kanban-kit
#[cfg(unix)]
#[test]
fn tc17_user_group_with_the_same_handler_is_never_edited() {
    let k = K::new();
    let h = format!("{{\"matcher\":\"Bash\",\"hooks\":[{{\"type\":\"command\",\"command\":\"'{BIN}' hook pre-agent\",\"timeout\":5}}]}}");
    let orig = format!("{{\"hooks\":{{\"PreToolUse\":[{h}]}}}}\n");
    k.sb.write(&k.settings(), &orig);
    let (c, _) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 3);
    assert_eq!(k.sb.read(&k.settings()), orig);
}

// ---- TC-18..TC-23: uninstall --------------------------------------------------------

#[test]
fn tc18_round_trip_restores_crlf_tab_unicode_file_exactly() {
    let k = K::new();
    let orig = "{\r\n\t\"name\": \"Tiến\",\r\n\t\"theme\": \"dark\"\r\n}";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("mixb", &["--scope", "user"]);
    assert!(k.skills().join("mixb/SKILL.md").exists());
    k.ok(&["uninstall", "mixb", "--scope", "user"]);
    assert_eq!(k.sb.read(&k.settings()), orig);
    assert!(!k.skills().join("mixb").exists());
    let m: Value = serde_json::from_str(&k.sb.read(&k.manifest())).unwrap();
    assert!(m.get("installs").is_none());
    assert!(backups(&k) >= 1);
}

#[test]
fn tc19_uninstall_prunes_what_it_created() {
    let k = K::new();
    let orig = "{\"theme\":\"dark\"}\n";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("hookb", &["--scope", "user"]);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    assert_eq!(k.sb.read(&k.settings()), orig);
    let o2 = "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"x\"}]}]}}\n";
    k.sb.write(&k.settings(), o2);
    k.inst_ok("hookb", &["--scope", "user"]);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    assert_eq!(k.sb.read(&k.settings()), o2);
}

#[test]
fn tc20_a_handler_the_user_edited_is_kept_and_reported() {
    let k = K::new();
    k.inst_ok("hookb", &["--scope", "user"]);
    let edited =
        k.sb.read(&k.settings())
            .replace("\"timeout\": 5", "\"timeout\": 9");
    assert!(edited.contains("\"timeout\": 9"));
    k.sb.write(&k.settings(), &edited);
    let j: Value =
        serde_json::from_str(&k.ok(&["uninstall", "hookb", "--scope", "user", "--json"])).unwrap();
    assert_eq!(
        k.sb.read(&k.settings()),
        edited,
        "the user's edit must survive byte for byte"
    );
    assert!(
        j["kept"][0]["reason"].as_str().unwrap().contains("changed"),
        "{j}"
    );
    let m: Value = serde_json::from_str(&k.sb.read(&k.manifest())).unwrap();
    assert!(m.get("installs").is_none());
}

#[test]
fn tc21_an_edited_skill_file_is_kept_and_so_is_its_folder() {
    let k = K::new();
    k.inst_ok("fileb", &["--scope", "user"]);
    let skill = k.skills().join("fileb/SKILL.md");
    let mut t = k.sb.read(&skill);
    t.push_str("my own line\n");
    k.sb.write(&skill, &t);
    let j: Value =
        serde_json::from_str(&k.ok(&["uninstall", "fileb", "--scope", "user", "--json"])).unwrap();
    assert_eq!(k.sb.read(&skill), t);
    assert!(!k.skills().join("fileb/run.sh").exists());
    let kept = j["kept"].as_array().unwrap();
    assert_eq!(kept.len(), 1);
    assert!(kept[0]["path"].as_str().unwrap().ends_with("SKILL.md"));
    assert!(backups(&k) >= 1, "the removed script must have a backup");
}

#[test]
fn tc22_deleted_file_is_forgotten_and_a_folder_with_user_files_stays() {
    let k = K::new();
    k.inst_ok("fileb", &["--scope", "user"]);
    fs::remove_file(k.skills().join("fileb/run.sh")).unwrap();
    k.sb.write(&k.skills().join("fileb/notes.txt"), "mine\n");
    k.ok(&["uninstall", "fileb", "--scope", "user"]);
    assert!(k.skills().join("fileb/notes.txt").is_file());
    assert!(!k.skills().join("fileb/SKILL.md").exists());
    k.inst_ok("fileb", &["--scope", "user"]);
    fs::remove_file(k.skills().join("fileb/notes.txt")).unwrap();
    fs::remove_file(k.skills().join("fileb/run.sh")).unwrap();
    k.ok(&["uninstall", "fileb", "--scope", "user"]);
    assert!(!k.skills().join("fileb").exists());
}

#[test]
fn tc23_uninstalling_something_not_installed_changes_nothing() {
    let k = K::new();
    let before = k.snap();
    let (c, e) = k.code(&["uninstall", "hookb", "--scope", "user"]);
    assert_eq!(c, 2, "{e}");
    assert_eq!(k.snap(), before);
    k.inst_ok("fileb", &["--scope", "user"]);
    let snap = k.snap();
    let (c, _) = k.code(&["uninstall", "hookb", "--scope", "user"]);
    assert_eq!(c, 2);
    assert_eq!(k.snap(), snap, "another bundle's records must stay");
}

// ---- TC-25, TC-26, TC-49: upgrade ---------------------------------------------------

fn v2(k: &K) -> PathBuf {
    let d = k.sb.dir.path().join("bundles2");
    mk(
        &d,
        "mixb",
        "2.0.0",
        &[
            (
                "skills",
                "mixb/SKILL.md",
                "---\nname: mixb\ndescription: v2\n---\nnew body\n",
                None,
            ),
            ("skills", "mixb/extra.md", "extra\n", None),
        ],
        json!([{"event": "Stop", "args": "hook stop", "timeout": 9}]),
    );
    d
}

#[test]
fn tc25_upgrade_replaces_adds_and_removes_and_leaves_other_groups_alone() {
    let k = K::new();
    k.sb.write(
        &k.settings(),
        "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"mine\"}]}]}}\n",
    );
    k.inst_ok("mixb", &["--scope", "user"]);
    let d2 = v2(&k);
    let o = k.run_with(
        &k.sb.proj(),
        &d2,
        &["install", "mixb", "--scope", "user", "--hook-command", BIN],
    );
    assert!(o.status.success(), "{}{}", so(&o), se(&o));
    let d = k.skills().join("mixb");
    assert!(se(&o).is_empty());
    assert!(k.sb.read(&d.join("SKILL.md")).contains("new body"));
    assert!(d.join("extra.md").exists());
    assert!(!d.join("run.sh").exists(), "a file dropped by v2 must go");
    let g = k.hooks_of(&k.settings(), "Stop");
    assert_eq!(g.len(), 2);
    assert_eq!(g[0]["hooks"][0]["command"], "mine");
    assert_eq!(g[1]["hooks"][0]["timeout"], 9);
    let m: Value = serde_json::from_str(&k.sb.read(&k.manifest())).unwrap();
    assert_eq!(m["installs"][0]["version"], "2.0.0");
    assert_eq!(m["installs"][0]["files"].as_array().unwrap().len(), 2);
}

#[test]
fn tc26_upgrade_with_an_edited_file_and_a_downgrade_are_refused() {
    let k = K::new();
    k.inst_ok("mixb", &["--scope", "user"]);
    let skill = k.skills().join("mixb/SKILL.md");
    k.sb.write(&skill, "edited\n");
    let d2 = v2(&k);
    let before = k.snap();
    let o = k.run_with(
        &k.sb.proj(),
        &d2,
        &["install", "mixb", "--scope", "user", "--hook-command", BIN],
    );
    assert_eq!(o.status.code(), Some(3), "{}", se(&o));
    assert!(se(&o).contains("SKILL.md"));
    assert_eq!(k.snap(), before);
    // downgrade: install v2 on a clean sandbox, then offer v1
    let k = K::new();
    let d2 = v2(&k);
    let o = k.run_with(
        &k.sb.proj(),
        &d2,
        &["install", "mixb", "--scope", "user", "--hook-command", BIN],
    );
    assert!(o.status.success(), "{}", se(&o));
    let before = k.snap();
    let (c, e) = k.code(&["install", "mixb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 3, "{e}");
    assert_eq!(k.snap(), before);
}

// these compare hook commands with a Unix path such as /opt/fake/kanban-kit
#[cfg(unix)]
#[test]
fn tc49_a_different_hook_command_updates_the_kit_handler_in_place() {
    let k = K::new();
    k.inst_ok("hookb", &["--scope", "user"]);
    let o = k.run(&[
        "install",
        "hookb",
        "--scope",
        "user",
        "--hook-command",
        "/opt/new/kanban-kit",
    ]);
    assert!(o.status.success(), "{}", se(&o));
    let g = k.hooks_of(&k.settings(), "PreToolUse");
    assert_eq!(g.len(), 1, "no second group");
    assert!(g[0]["hooks"][0]["command"]
        .as_str()
        .unwrap()
        .contains("/opt/new/kanban-kit"));
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 0);
}

// ---- TC-27..TC-31: refusals -----------------------------------------------------------

#[test]
fn tc27_bad_settings_stop_everything_before_any_write() {
    for bad in ["{\"model\": \"opus\",", "[]", "null", "// comment\n{}"] {
        let k = K::new();
        k.sb.write(&k.settings(), bad);
        let before = k.snap();
        let (c, e) = k.code(&["install", "mixb", "--scope", "user", "--hook-command", BIN]);
        assert_eq!(c, 2, "{bad:?}: {e}");
        assert!(e.contains("settings.json"), "{e}");
        assert_eq!(k.snap(), before, "{bad:?}");
    }
}

#[test]
fn tc28_hooks_of_the_wrong_type_stop_everything() {
    for bad in [
        "{\"hooks\":[]}",
        "{\"hooks\":\"x\"}",
        "{\"hooks\":{\"PreToolUse\":{}}}",
        "{\"hooks\":{\"PreToolUse\":\"a\"}}",
        "{\"hooks\":null}",
    ] {
        let k = K::new();
        k.sb.write(&k.settings(), bad);
        let before = k.snap();
        let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
        assert_eq!(c, 2, "{bad}: {e}");
        assert_eq!(k.snap(), before, "{bad}");
    }
}

#[cfg(unix)]
#[test]
fn tc29_read_only_settings_or_skills_folder_leave_no_partial_state() {
    use std::os::unix::fs::PermissionsExt;
    let k = K::new();
    k.sb.write(&k.settings(), "{}\n");
    fs::set_permissions(k.settings(), fs::Permissions::from_mode(0o444)).unwrap();
    let before = k.snap();
    let (c, _) = k.code(&["install", "mixb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 1, "a read-only settings.json is an I/O failure");
    assert_eq!(
        k.snap(),
        before,
        "files were written although settings.json is read-only"
    );
    fs::set_permissions(k.settings(), fs::Permissions::from_mode(0o644)).unwrap();
    fs::create_dir_all(k.skills()).unwrap();
    fs::set_permissions(k.skills(), fs::Permissions::from_mode(0o555)).unwrap();
    let before = k.snap();
    let (c, _) = k.code(&["install", "mixb", "--scope", "user", "--hook-command", BIN]);
    fs::set_permissions(k.skills(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(c, 1, "a read-only skills folder is an I/O failure");
    assert_eq!(
        k.snap(),
        before,
        "settings were written although the skills folder is read-only"
    );
}

#[cfg(unix)]
#[test]
fn tc31_symlinked_skills_parent_is_followed_symlinked_bundle_folder_is_refused() {
    use std::os::unix::fs::symlink;
    let k = K::new();
    let shared = k.sb.home().join("shared/skills");
    fs::create_dir_all(&shared).unwrap();
    fs::create_dir_all(k.sb.home().join(".claude")).unwrap();
    symlink(&shared, k.skills()).unwrap();
    k.inst_ok("fileb", &["--scope", "user"]);
    assert!(shared.join("fileb/SKILL.md").is_file());
    k.ok(&["uninstall", "fileb", "--scope", "user"]);
    assert!(fs::symlink_metadata(k.skills())
        .unwrap()
        .file_type()
        .is_symlink());
    assert!(!shared.join("fileb").exists());
    // the bundle folder itself is a symlink: refuse, write nothing through it
    let elsewhere = k.sb.home().join("elsewhere");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(&elsewhere, shared.join("fileb")).unwrap();
    let (c, e) = k.code(&["install", "fileb", "--scope", "user"]);
    assert_eq!(c, 2, "{e}");
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);
}

// ---- TC-32, TC-33: dry run and json ------------------------------------------------

#[test]
fn tc32_dry_run_shows_the_diff_and_changes_nothing() {
    let k = K::new();
    k.sb.write(&k.settings(), "{}\n");
    let before = k.snap();
    let out = k.inst_ok("mixb", &["--scope", "user", "--dry-run"]);
    assert!(
        out.contains("+++") && !out.contains("PreToolUse") && out.contains("Stop"),
        "{out}"
    );
    assert!(out.contains("dry run"));
    let j: Value =
        serde_json::from_str(&k.inst_ok("mixb", &["--scope", "user", "--dry-run", "--json"]))
            .unwrap();
    assert_eq!(j["dry_run"], true);
    assert_eq!(j["backups"].as_array().unwrap().len(), 0);
    let ops: Vec<&str> = j["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["op"].as_str().unwrap())
        .collect();
    assert!(
        ops.contains(&"create") && ops.contains(&"update"),
        "{ops:?}"
    );
    assert_eq!(k.snap(), before);
    k.inst_ok("mixb", &["--scope", "user"]);
    let before = k.snap();
    let j: Value = serde_json::from_str(&k.ok(&[
        "uninstall",
        "mixb",
        "--scope",
        "user",
        "--dry-run",
        "--json",
    ]))
    .unwrap();
    let ops: Vec<&str> = j["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["op"].as_str().unwrap())
        .collect();
    assert!(ops.contains(&"remove"), "{ops:?}");
    assert_eq!(k.snap(), before);
}

// these compare hook commands with a Unix path such as /opt/fake/kanban-kit
#[cfg(unix)]
#[test]
fn tc33_json_shape_and_errors_stay_off_stdout() {
    let k = K::new();
    let j: Value =
        serde_json::from_str(&k.inst_ok("mixb", &["--scope", "user", "--json"])).unwrap();
    let mut keys: Vec<_> = j.as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "action", "backups", "bundle", "changed", "dry_run", "files", "kept", "notes", "scope",
            "version"
        ]
    );
    assert_eq!(j["action"], "install");
    assert!(j["files"][0]["path"].as_str().unwrap().starts_with('/'));
    k.sb.write(&k.settings(), "{bad");
    let o = k.run(&[
        "install",
        "hookb",
        "--scope",
        "user",
        "--hook-command",
        BIN,
        "--json",
    ]);
    assert_eq!(o.status.code(), Some(2));
    assert!(
        so(&o).is_empty(),
        "stdout must stay empty on an error: {}",
        so(&o)
    );
}

// ---- TC-34, TC-35: the hook command ----------------------------------------------------

#[cfg(unix)]
#[test]
fn tc34_command_is_quoted_so_sh_runs_a_path_with_space_and_quote() {
    use std::os::unix::fs::PermissionsExt;
    let k = K::new();
    let dir = k.sb.dir.path().join("my dir/o'neil");
    fs::create_dir_all(&dir).unwrap();
    let fake = dir.join("fake-kit");
    fs::write(&fake, "#!/bin/sh\necho ran \"$@\"\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    let o = k.run(&[
        "install",
        "hookb",
        "--scope",
        "user",
        "--hook-command",
        fake.to_str().unwrap(),
    ]);
    assert!(o.status.success(), "{}", se(&o));
    let g = k.hooks_of(&k.settings(), "PreToolUse");
    let cmd = g[0]["hooks"][0]["command"].as_str().unwrap();
    let out = Command::new("sh").arg("-c").arg(cmd).output().unwrap();
    assert_eq!(so(&out).trim(), "ran hook pre-agent", "command was {cmd}");
}

#[cfg(unix)]
#[test]
fn tc35_a_binary_in_a_temp_or_build_folder_is_refused_without_hook_command() {
    use std::os::unix::fs::PermissionsExt;
    let k = K::new();
    let bindir = k.sb.dir.path().join("bin");
    fs::create_dir_all(&bindir).unwrap();
    fs::copy(bin(), bindir.join("kanban-kit")).unwrap();
    fs::set_permissions(bindir.join("kanban-kit"), fs::Permissions::from_mode(0o755)).unwrap();
    let o = Command::new(bin())
        .env_clear()
        .envs(common::os_env())
        .env("HOME", k.sb.home())
        .env("PATH", &bindir)
        .env("KANBAN_KIT_BUNDLE_DIR", &k.bundles)
        .current_dir(k.sb.proj())
        .args(["install", "hookb", "--scope", "user"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("--hook-command"), "{}", se(&o));
    assert!(!k.settings().exists());
}

// ---- TC-36..TC-38: scope guards ---------------------------------------------------------

#[cfg(unix)]
#[test]
fn tc36_claude_md_files_are_never_opened() {
    use std::os::unix::fs::PermissionsExt;
    let k = K::new();
    let files = [
        k.sb.home().join(".claude/CLAUDE.md"),
        k.sb.proj().join("CLAUDE.md"),
        k.sb.proj().join("AGENTS.md"),
        k.sb.proj().join("CLAUDE.local.md"),
    ];
    for f in &files {
        k.sb.write(f, "sentinel\n");
        fs::set_permissions(f, fs::Permissions::from_mode(0o000)).unwrap();
    }
    k.inst_ok("mixb", &["--scope", "user"]);
    k.ok(&[
        "install",
        "hookb",
        "--scope",
        "project",
        "--hook-command",
        BIN,
    ]);
    k.ok(&["bundles"]);
    k.ok(&["uninstall", "mixb", "--scope", "user"]);
    for f in &files {
        fs::set_permissions(f, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(k.sb.read(f), "sentinel\n");
    }
}

#[test]
fn tc37_project_scope_in_the_home_folder_is_refused() {
    let k = K::new();
    let h = k.sb.home();
    let o = k.run_with(
        &h,
        &k.bundles,
        &[
            "install",
            "hookb",
            "--scope",
            "project",
            "--hook-command",
            BIN,
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("home folder"));
    assert!(!h.join(".claude/settings.local.json").exists());
}

#[test]
fn tc38_linked_worktree_uses_the_main_checkouts_local_settings() {
    let k = K::new();
    let p = k.sb.proj();
    assert!(Command::new("git")
        .args([
            "-c",
            "user.email=a@b",
            "-c",
            "user.name=t",
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            "x"
        ])
        .current_dir(&p)
        .status()
        .unwrap()
        .success());
    let wt = k.sb.dir.path().join("wt");
    assert!(Command::new("git")
        .args(["worktree", "add", "-q", wt.to_str().unwrap()])
        .current_dir(&p)
        .status()
        .unwrap()
        .success());
    let o = k.run_with(
        &wt,
        &k.bundles,
        &[
            "install",
            "hookb",
            "--scope",
            "project",
            "--hook-command",
            BIN,
        ],
    );
    assert!(o.status.success(), "{}", se(&o));
    assert_eq!(k.hooks_of(&k.sb.local_settings(), "PreToolUse").len(), 1);
    assert!(!wt.join(".claude").exists());
    // from the main checkout it is already installed
    let out = k.inst_ok("hookb", &["--scope", "project"]);
    assert!(out.contains("no change"), "{out}");
    let o = k.run_with(
        &wt,
        &k.bundles,
        &["uninstall", "hookb", "--scope", "project"],
    );
    assert!(o.status.success(), "{}", se(&o));
    assert_eq!(k.hooks_of(&k.sb.local_settings(), "PreToolUse").len(), 0);
}

// ---- TC-39, TC-40: formatting ------------------------------------------------------------

#[test]
fn tc39_formatting_survives_install_and_uninstall() {
    let cases: [(&str, &str); 4] = [
        ("bom", "\u{feff}{\n  \"a\": 1\n}\n"),
        ("crlf", "{\r\n  \"a\": 1\r\n}\r\n"),
        ("tabs", "{\n\t\"a\": 1\n}\n"),
        ("min", "{\"a\":1}"),
    ];
    for (name, orig) in cases {
        let k = K::new();
        k.sb.write(&k.settings(), orig);
        k.inst_ok("hookb", &["--scope", "user"]);
        let now = k.sb.read(&k.settings());
        assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 1, "{name}");
        match name {
            "crlf" => assert!(
                !now.replace("\r\n", "").contains('\n'),
                "{name}: bare LF inserted: {now:?}"
            ),
            "tabs" => assert!(now.contains("\n\t\"hooks\""), "{name}: {now:?}"),
            "min" => assert!(!now.contains('\n'), "{name}: {now:?}"),
            _ => assert!(now.starts_with('\u{feff}'), "{name}"),
        }
        k.ok(&["uninstall", "hookb", "--scope", "user"]);
        assert_eq!(k.sb.read(&k.settings()), orig, "{name}");
    }
}

#[test]
fn tc40_odd_json_is_not_reserialised() {
    let k = K::new();
    let dup = "{\"a\":1,\"a\":2}";
    k.sb.write(&k.settings(), dup);
    let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(
        c, 2,
        "a file with duplicate keys is refused, not reserialised: {e}"
    );
    assert_eq!(k.sb.read(&k.settings()), dup);
    let orig = "{\"s\":\"\\u00e9\u{1f600}\",\"n\":12345678901234567890123,\"hooks\":{\"Stop\":[]}}";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("mixb", &["--scope", "user"]);
    let now = k.sb.read(&k.settings());
    assert!(
        now.contains("\\u00e9") && now.contains("12345678901234567890123"),
        "{now}"
    );
    k.inst_ok("hookb", &["--scope", "user"]);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    k.ok(&["uninstall", "mixb", "--scope", "user"]);
    assert_eq!(k.sb.read(&k.settings()), orig);
}

// ---- TC-41..TC-43: several bundles, manifest, crash ---------------------------------------

#[test]
fn tc41_two_bundles_on_one_event_uninstall_in_either_order() {
    for first in ["hookb", "hookc"] {
        let k = K::new();
        mk(
            &k.bundles,
            "hookc",
            "1.0.0",
            &[],
            json!([{"event": "PreToolUse", "matcher": "Bash", "args": "hook other"}]),
        );
        let orig = "{\"theme\":\"dark\"}\n";
        k.sb.write(&k.settings(), orig);
        k.inst_ok("hookb", &["--scope", "user"]);
        k.inst_ok("hookc", &["--scope", "user"]);
        assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 2);
        let second = if first == "hookb" { "hookc" } else { "hookb" };
        k.ok(&["uninstall", first, "--scope", "user"]);
        let left = k.hooks_of(&k.settings(), "PreToolUse");
        assert_eq!(left.len(), 1, "{first}");
        k.ok(&["uninstall", second, "--scope", "user"]);
        assert_eq!(k.sb.read(&k.settings()), orig, "{first} first");
    }
}

#[test]
fn tc42_missing_or_corrupt_manifest() {
    let k = K::new();
    k.inst_ok("mixb", &["--scope", "user"]);
    fs::remove_file(k.manifest()).unwrap();
    let before = k.snap();
    let (c, e) = k.code(&["install", "mixb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 3, "{e}");
    assert!(e.contains("--adopt"), "{e}");
    assert_eq!(k.snap(), before, "nothing may be duplicated");
    let (c, _) = k.code(&["uninstall", "mixb", "--scope", "user"]);
    assert_eq!(c, 2);
    assert_eq!(k.snap(), before);
    k.sb.write(&k.manifest(), "{not json");
    let before = k.snap();
    for args in [
        vec!["install", "hookb", "--scope", "user", "--hook-command", BIN],
        vec!["uninstall", "hookb", "--scope", "user"],
        vec!["bundles"],
    ] {
        let (c, e) = k.code(&args);
        assert_eq!(c, 2, "{args:?}: {e}");
        assert!(e.contains("manifest.json"), "{e}");
    }
    assert_eq!(k.snap(), before);
}

#[test]
fn tc43_an_interrupted_install_is_repaired_by_adopt_without_a_second_hook() {
    let k = K::new();
    k.inst_ok("mixb", &["--scope", "user"]);
    // the crash: files and settings are written, the manifest is not
    fs::remove_file(k.manifest()).unwrap();
    let (c, e) = k.code(&["install", "mixb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 3, "{e}");
    k.inst_ok("mixb", &["--scope", "user", "--adopt"]);
    assert_eq!(k.hooks_of(&k.settings(), "Stop").len(), 1);
    k.ok(&["uninstall", "mixb", "--scope", "user"]);
    assert_eq!(k.hooks_of(&k.settings(), "Stop").len(), 0);
    assert!(!k.skills().join("mixb").exists());
    let leftovers: Vec<_> = walk_names(&k.sb.home())
        .into_iter()
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}

fn walk_names(p: &Path) -> Vec<String> {
    let mut m = Snap::new();
    walk(p, &mut m);
    m.keys().map(|k| k.to_string_lossy().into_owned()).collect()
}

// ---- TC-45, TC-46, TC-47, TC-48, TC-50 -------------------------------------------------------

#[test]
fn tc45_every_overwrite_and_removal_has_a_backup_equal_to_the_old_bytes() {
    let k = K::new();
    let orig = "{\"theme\":\"dark\"}\n";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("hookb", &["--scope", "user"]);
    let after_install = k.sb.read(&k.settings());
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    let all: Vec<String> =
        k.sb.backups()
            .iter()
            .map(|b| fs::read_to_string(b).unwrap())
            .collect();
    assert!(
        all.iter().any(|b| b == orig),
        "no backup of the original settings"
    );
    assert!(
        all.contains(&after_install),
        "no backup of the file before the uninstall"
    );
    let names: std::collections::BTreeSet<_> =
        k.sb.backups()
            .iter()
            .map(|b| b.file_name().unwrap().to_owned())
            .collect();
    assert_eq!(
        names.len(),
        k.sb.backups().len(),
        "backup names must be unique"
    );
}

#[test]
#[allow(clippy::type_complexity)]
fn tc46_bad_bundle_definitions_are_rejected_at_load() {
    let cases: Vec<(&str, Vec<(&str, &str, &str, Option<&str>)>, Value)> = vec![
        ("empty", vec![], json!([])),
        (
            "lowercase",
            vec![],
            json!([{"event": "pretooluse", "args": "x"}]),
        ),
        (
            "notcamel",
            vec![],
            json!([{"event": "Pre Tool", "args": "x"}]),
        ),
        (
            "abs",
            vec![("skills", "/abs/SKILL.md", "x", None)],
            json!([]),
        ),
        (
            "dotdot",
            vec![("skills", "../../.bashrc", "x", None)],
            json!([]),
        ),
        (
            "dotdot2",
            vec![("skills", "x/../../../y", "x", None)],
            json!([]),
        ),
        (
            "rootfile",
            vec![("skills", "SKILL.md", "x", None)],
            json!([]),
        ),
        ("agentdir", vec![("agents", "d/x.md", "x", None)], json!([])),
    ];
    for (name, files, hooks) in cases {
        let k = K::new();
        let d = k.sb.dir.path().join("bad");
        // files declared with ".." must exist on disk too: write them where `mk` would not
        mk(
            &d,
            "bad",
            "1.0.0",
            &files
                .iter()
                .filter(|f| !f.1.contains("..") && !f.1.starts_with('/'))
                .cloned()
                .collect::<Vec<_>>(),
            hooks.clone(),
        );
        if !files.is_empty() {
            let mut j: Value =
                serde_json::from_str(&fs::read_to_string(d.join("bad/bundle.json")).unwrap())
                    .unwrap();
            j["files"] = Value::Array(
                files
                    .iter()
                    .map(|f| json!({"dest": f.0, "path": f.1}))
                    .collect(),
            );
            fs::write(d.join("bad/bundle.json"), j.to_string()).unwrap();
            for f in &files {
                if !f.1.contains("..") && !f.1.starts_with('/') {
                    continue;
                }
            }
        }
        let before = k.snap();
        let o = k.run_with(
            &k.sb.proj(),
            &d,
            &["install", "bad", "--scope", "user", "--hook-command", BIN],
        );
        assert_eq!(o.status.code(), Some(2), "{name}: {}{}", so(&o), se(&o));
        assert_eq!(k.snap(), before, "{name}");
    }
    // the same target twice
    let k = K::new();
    let d = k.sb.dir.path().join("bad");
    mk(
        &d,
        "dup",
        "1.0.0",
        &[("skills", "dup/SKILL.md", "x", None)],
        json!([]),
    );
    let mut j: Value =
        serde_json::from_str(&fs::read_to_string(d.join("dup/bundle.json")).unwrap()).unwrap();
    let f = j["files"][0].clone();
    j["files"].as_array_mut().unwrap().push(f);
    fs::write(d.join("dup/bundle.json"), j.to_string()).unwrap();
    let o = k.run_with(&k.sb.proj(), &d, &["install", "dup", "--scope", "user"]);
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
}

#[test]
fn tc47_bytes_that_are_not_utf8_are_never_converted() {
    let k = K::new();
    let mut bad = b"{\"s\":\"".to_vec();
    bad.push(0xff);
    bad.extend_from_slice(b"\"}");
    fs::create_dir_all(k.sb.home().join(".claude")).unwrap();
    fs::write(k.settings(), &bad).unwrap();
    let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 2, "{e}");
    assert_eq!(fs::read(k.settings()).unwrap(), bad);
    let k = K::new();
    let p = k.skills().join("fileb/SKILL.md");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, [0xffu8, 0xfe, 0x00]).unwrap();
    let (c, e) = k.code(&["install", "fileb", "--scope", "user"]);
    assert_eq!(c, 3, "{e}");
    assert_eq!(fs::read(&p).unwrap(), [0xffu8, 0xfe, 0x00]);
}

#[test]
fn tc48_parallel_installs_never_corrupt_or_duplicate() {
    for _ in 0..8 {
        let k = K::new();
        k.sb.write(&k.settings(), "{\"theme\":\"dark\"}\n");
        let spawn = |name: &str| {
            Command::new(bin())
                .env_clear()
                .envs(common::os_env())
                .env("HOME", k.sb.home())
                .env("PATH", std::env::var("PATH").unwrap())
                .env("KANBAN_KIT_BUNDLE_DIR", &k.bundles)
                .current_dir(k.sb.proj())
                .args(["install", name, "--scope", "user", "--hook-command", BIN])
                .spawn()
                .unwrap()
        };
        let (mut a, mut b) = (spawn("hookb"), spawn("mixb"));
        let (sa, sb_) = (a.wait().unwrap(), b.wait().unwrap());
        for s in [sa, sb_] {
            assert!(matches!(s.code(), Some(0) | Some(3)), "exit {s:?}");
        }
        serde_json::from_str::<Value>(&k.sb.read(&k.settings()))
            .expect("settings.json is valid JSON");
        serde_json::from_str::<Value>(&k.sb.read(&k.manifest())).expect("manifest is valid JSON");
        // whatever ran must agree with what the manifest says
        for (name, event) in [("hookb", "PreToolUse"), ("mixb", "Stop")] {
            let m: Value = serde_json::from_str(&k.sb.read(&k.manifest())).unwrap();
            let recorded = m["installs"]
                .as_array()
                .map(|a| a.iter().any(|r| r["bundle"] == name))
                .unwrap_or(false);
            let n = k.hooks_of(&k.settings(), event).len();
            assert!(n <= 1, "{name}: duplicate group");
            assert_eq!(recorded, n == 1, "{name}: manifest and settings disagree");
        }
    }
}

#[test]
fn tc50_user_and_project_installs_are_independent() {
    let k = K::new();
    k.inst_ok("hookb", &["--scope", "user"]);
    let (c, e) = k.code(&[
        "install",
        "hookb",
        "--scope",
        "project",
        "--hook-command",
        BIN,
    ]);
    assert_eq!(c, 3, "an overlapping scope is refused: {e}");
    let j: Value = serde_json::from_str(&k.ok(&["bundles", "--json"])).unwrap();
    let h = j
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "hookb")
        .unwrap();
    assert_eq!(h["installed"].as_array().unwrap().len(), 1);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    k.inst_ok("hookb", &["--scope", "project"]);
    assert_eq!(k.hooks_of(&k.sb.local_settings(), "PreToolUse").len(), 1);
    assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 0);
}

// ---- regressions from the Opus review of M2 -------------------------------------------

#[test]
fn review1_an_upgrade_never_overwrites_a_file_the_user_has_at_a_new_path() {
    let k = K::new();
    mk(
        &k.bundles,
        "up",
        "1.0.0",
        &[("skills", "up/SKILL.md", "v1\n", None)],
        json!([]),
    );
    k.inst_ok("up", &["--scope", "user"]);
    let notes = k.skills().join("up/notes.md");
    k.sb.write(&notes, "my notes\n");
    let d2 = k.sb.dir.path().join("bundles2");
    mk(
        &d2,
        "up",
        "2.0.0",
        &[
            ("skills", "up/SKILL.md", "v2\n", None),
            ("skills", "up/notes.md", "bundle notes\n", None),
        ],
        json!([]),
    );
    let before = k.snap();
    let o = k.run_with(&k.sb.proj(), &d2, &["install", "up", "--scope", "user"]);
    assert_eq!(o.status.code(), Some(3), "{}", se(&o));
    assert_eq!(k.sb.read(&notes), "my notes\n");
    assert_eq!(k.snap(), before);
}

#[test]
fn review2_uninstall_removes_only_the_group_it_emptied_and_the_kits_own_copy() {
    let k = K::new();
    // the user's own empty group is not ours to delete
    let orig = "{\"hooks\":{\"Stop\":[{\"matcher\":\"placeholder\",\"hooks\":[]}]}}\n";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("mixb", &["--scope", "user"]);
    k.ok(&["uninstall", "mixb", "--scope", "user"]);
    assert_eq!(k.sb.read(&k.settings()), orig);
    // an identical handler the user added in a group of their own survives
    k.inst_ok("hookb", &["--scope", "user"]);
    let mut v: Value = serde_json::from_str(&k.sb.read(&k.settings())).unwrap();
    let handler = v["hooks"]["PreToolUse"][0]["hooks"][0].clone();
    let user_group = json!({"matcher": "Bash", "hooks": [handler]});
    v["hooks"]["PreToolUse"]
        .as_array_mut()
        .unwrap()
        .insert(0, user_group.clone());
    k.sb.write(&k.settings(), &serde_json::to_string_pretty(&v).unwrap());
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    let left = k.hooks_of(&k.settings(), "PreToolUse");
    assert_eq!(
        left,
        vec![user_group],
        "the user's copy must stay, the kit's goes"
    );
}

#[test]
fn review5_a_bundle_with_several_hooks_leaves_no_container_behind() {
    let k = K::new();
    mk(
        &k.bundles,
        "multi",
        "1.0.0",
        &[],
        json!([
            {"event": "Stop", "args": "hook a"},
            {"event": "Stop", "args": "hook b"},
            {"event": "PreToolUse", "matcher": "Agent", "args": "hook c"}
        ]),
    );
    let orig = "{\"model\":\"x\"}\n";
    k.sb.write(&k.settings(), orig);
    k.inst_ok("multi", &["--scope", "user"]);
    assert_eq!(k.hooks_of(&k.settings(), "Stop").len(), 2);
    k.ok(&["uninstall", "multi", "--scope", "user"]);
    assert_eq!(k.sb.read(&k.settings()), orig);
}

#[test]
fn review4_an_interrupted_upgrade_is_repaired_by_installing_again() {
    let k = K::new();
    k.inst_ok("mixb", &["--scope", "user"]);
    let d2 = v2(&k);
    // the crash: the new SKILL.md is on disk, nothing else changed, the manifest still says v1
    fs::write(
        k.skills().join("mixb/SKILL.md"),
        "---\nname: mixb\ndescription: v2\n---\nnew body\n",
    )
    .unwrap();
    let o = k.run_with(
        &k.sb.proj(),
        &d2,
        &["install", "mixb", "--scope", "user", "--hook-command", BIN],
    );
    assert!(o.status.success(), "{}{}", so(&o), se(&o));
    let m: Value = serde_json::from_str(&k.sb.read(&k.manifest())).unwrap();
    assert_eq!(m["installs"][0]["version"], "2.0.0");
}

#[test]
fn review5b_an_upgrade_keeps_remembering_which_folders_the_kit_created() {
    let k = K::new();
    assert!(!k.skills().exists());
    k.inst_ok("mixb", &["--scope", "user"]);
    let d2 = v2(&k);
    let o = k.run_with(
        &k.sb.proj(),
        &d2,
        &["install", "mixb", "--scope", "user", "--hook-command", BIN],
    );
    assert!(o.status.success(), "{}", se(&o));
    k.ok(&["uninstall", "mixb", "--scope", "user"]);
    assert!(
        !k.skills().exists(),
        "the skills folder the kit created must go with the last skill"
    );
}

#[test]
fn review_a_manifest_from_a_newer_kit_is_not_edited_and_bad_versions_are_refused() {
    let k = K::new();
    k.sb.write(
        &k.manifest(),
        "{\"installs\":[{\"v\":2,\"bundle\":\"x\",\"version\":\"1.0.0\",\"target\":\"user\",\"files\":[],\"hooks\":[]}]}\n",
    );
    let before = k.snap();
    let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("newer kanban-kit"), "{e}");
    assert_eq!(k.snap(), before);
    let k = K::new();
    for bad in ["1.0.0-beta", "v2", "", "1..0"] {
        mk(
            &k.bundles,
            "badver",
            bad,
            &[],
            json!([{"event": "Stop", "args": "x"}]),
        );
        let (c, e) = k.code(&[
            "install",
            "badver",
            "--scope",
            "user",
            "--hook-command",
            BIN,
        ]);
        assert_eq!(c, 2, "{bad:?}: {e}");
    }
}

// ---- regressions from the tester's re-check of M2 ---------------------------------------

#[test]
fn recheck_tc26_editing_only_the_hook_blocks_an_upgrade() {
    let k = K::new();
    k.inst_ok("mixb", &["--scope", "user"]);
    let edited =
        k.sb.read(&k.settings())
            .replace("hook stop", "hook stop --mine");
    k.sb.write(&k.settings(), &edited);
    let d2 = v2(&k);
    let before = k.snap();
    let o = k.run_with(
        &k.sb.proj(),
        &d2,
        &["install", "mixb", "--scope", "user", "--hook-command", BIN],
    );
    assert_eq!(o.status.code(), Some(3), "{}", se(&o));
    assert!(se(&o).contains("Stop hook"), "{}", se(&o));
    assert_eq!(k.snap(), before);
}

#[test]
fn recheck_tc41_an_upgrade_keeps_the_position_of_the_group() {
    let k = K::new();
    mk(
        &k.bundles,
        "hooka",
        "1.0.0",
        &[],
        json!([{"event": "PreToolUse", "matcher": "A", "args": "hook a", "timeout": 5}]),
    );
    mk(
        &k.bundles,
        "hookb2",
        "1.0.0",
        &[],
        json!([{"event": "PreToolUse", "matcher": "B", "args": "hook b"}]),
    );
    k.inst_ok("hooka", &["--scope", "user"]);
    k.inst_ok("hookb2", &["--scope", "user"]);
    let d2 = k.sb.dir.path().join("bundles2");
    mk(
        &d2,
        "hooka",
        "2.0.0",
        &[],
        json!([{"event": "PreToolUse", "matcher": "A", "args": "hook a", "timeout": 9}]),
    );
    let o = k.run_with(
        &k.sb.proj(),
        &d2,
        &["install", "hooka", "--scope", "user", "--hook-command", BIN],
    );
    assert!(o.status.success(), "{}{}", so(&o), se(&o));
    let g = k.hooks_of(&k.settings(), "PreToolUse");
    assert_eq!(g.len(), 2);
    assert_eq!(g[0]["matcher"], "A", "the upgraded group must stay first");
    assert_eq!(g[0]["hooks"][0]["timeout"], 9);
    assert_eq!(g[1]["matcher"], "B");
    // and it still uninstalls cleanly
    k.ok(&["uninstall", "hooka", "--scope", "user"]);
    k.ok(&["uninstall", "hookb2", "--scope", "user"]);
    assert_eq!(k.hooks_of(&k.settings(), "PreToolUse").len(), 0);
}

#[test]
fn recheck_tc42_a_corrupt_manifest_says_how_to_recover() {
    let k = K::new();
    k.sb.write(&k.manifest(), "{not json");
    let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 2);
    assert!(e.contains("manifest.json") && e.contains("--adopt"), "{e}");
}

#[test]
fn recheck_duplicate_keys_are_refused_wherever_they_are() {
    let k = K::new();
    for dup in [
        "{\"hooks\":{},\"hooks\":{}}",
        "{\"a\":1,\"a\":2}",
        "{\"x\":{\"b\":1,\"b\":2}}",
    ] {
        k.sb.write(&k.settings(), dup);
        let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
        assert_eq!(c, 2, "{dup}: {e}");
        assert_eq!(k.sb.read(&k.settings()), dup);
    }
}

#[test]
fn recheck_paths_must_be_in_plain_form_and_uninstall_json_has_a_null_version() {
    let k = K::new();
    let d = k.sb.dir.path().join("odd");
    for (n, path) in [
        ("o1", "q//SKILL.md"),
        ("o2", "q/./SKILL.md"),
        ("o3", "q/SKILL.md/"),
    ] {
        mk(
            &d,
            n,
            "1.0.0",
            &[("skills", "q/SKILL.md", "x\n", None)],
            json!([]),
        );
        let mut j: Value =
            serde_json::from_str(&fs::read_to_string(d.join(n).join("bundle.json")).unwrap())
                .unwrap();
        j["files"][0]["path"] = json!(path);
        fs::write(d.join(n).join("bundle.json"), j.to_string()).unwrap();
        fs::create_dir_all(d.join(n).join("files/skills/q")).unwrap();
        let o = k.run_with(&k.sb.proj(), &d, &["install", n, "--scope", "user"]);
        assert_eq!(o.status.code(), Some(2), "{path}: {}", se(&o));
    }
    k.inst_ok("fileb", &["--scope", "user"]);
    let j: Value =
        serde_json::from_str(&k.ok(&["uninstall", "fileb", "--scope", "user", "--json"])).unwrap();
    assert!(j["version"].is_null(), "{j}");
}

// ---- regressions from the advisor's review of the seven disputed M2 cases -----------------

#[test]
fn tc5_a_settings_file_the_kit_created_is_removed_again_but_a_used_one_is_kept() {
    let k = K::new();
    k.inst_ok("hookb", &["--scope", "user"]);
    assert!(k.settings().exists());
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    assert!(!k.settings().exists(), "the file the kit created is gone");
    let backups = fs::read_dir(k.sb.home().join(".claude/backups/kanban-kit"))
        .map(|d| d.count())
        .unwrap_or(0);
    assert!(backups > 0, "a backup of the removed file is kept");

    // The user writes something into it in between: it stays.
    k.inst_ok("hookb", &["--scope", "user"]);
    let text = k.sb.read(&k.settings());
    let edited = text.replacen('{', "{\"theme\":\"dark\",", 1);
    k.sb.write(&k.settings(), &edited);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    let v: Value = serde_json::from_str(&k.sb.read(&k.settings())).unwrap();
    assert_eq!(v["theme"], "dark", "{v}");
    assert!(v.get("hooks").is_none(), "{v}");

    // A file that was there before is never removed.
    k.sb.write(&k.settings(), "{}\n");
    k.inst_ok("hookb", &["--scope", "user"]);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    assert!(k.settings().exists());
}

#[test]
fn tc5_the_last_bundle_out_removes_a_file_another_bundle_created() {
    let k = K::new();
    k.inst_ok("hookb", &["--scope", "user"]);
    k.inst_ok("mixb", &["--scope", "user"]);
    k.ok(&["uninstall", "hookb", "--scope", "user"]);
    assert!(k.settings().exists(), "mixb still has a hook in it");
    k.ok(&["uninstall", "mixb", "--scope", "user"]);
    assert!(!k.settings().exists());
}

#[cfg(unix)]
#[test]
fn tc30_a_dangling_settings_symlink_is_a_clear_user_error() {
    let k = K::new();
    let link = k.settings();
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(k.sb.dir.path().join("nowhere.json"), &link).unwrap();
    let (c, e) = k.code(&["install", "hookb", "--scope", "user", "--hook-command", BIN]);
    assert_eq!(c, 2, "{e}");
    assert!(e.contains("symlink") && e.contains("does not exist"), "{e}");
    assert!(!k.sb.dir.path().join("nowhere.json").exists());
}

#[test]
fn tc37_a_non_repo_subfolder_is_a_project_and_git_is_not_heard_from() {
    let k = K::new();
    let sub = k.sb.home().join("sub");
    fs::create_dir_all(&sub).unwrap();
    let o = k.run_with(
        &sub,
        &k.bundles,
        &[
            "install",
            "hookb",
            "--scope",
            "project",
            "--hook-command",
            BIN,
        ],
    );
    assert!(o.status.success(), "{}", se(&o));
    assert!(!se(&o).contains("fatal"), "{}", se(&o));
    assert!(sub.join(".claude/settings.local.json").exists());
}

#[test]
fn tc38_a_worktree_whose_main_checkout_is_gone_is_refused() {
    let k = K::new();
    let p = k.sb.proj();
    let git = |args: &[&str], dir: &Path| {
        assert!(Command::new("git")
            .args(["-c", "user.email=a@b", "-c", "user.name=t"])
            .args(args)
            .current_dir(dir)
            .status()
            .unwrap()
            .success())
    };
    git(&["commit", "--allow-empty", "-q", "-m", "x"], &p);
    let wt = k.sb.dir.path().join("wt");
    git(&["worktree", "add", "-q", wt.to_str().unwrap()], &p);
    fs::remove_dir_all(&p).unwrap();
    let o = k.run_with(
        &wt,
        &k.bundles,
        &[
            "install",
            "hookb",
            "--scope",
            "project",
            "--hook-command",
            BIN,
        ],
    );
    assert_eq!(o.status.code(), Some(2), "{}", se(&o));
    assert!(se(&o).contains("main checkout is missing"), "{}", se(&o));
    assert!(!se(&o).contains("fatal"), "{}", se(&o));
    assert!(!wt.join(".claude").exists());
}

#[test]
fn tc40_an_escaped_duplicate_hooks_key_is_refused_even_with_reformat() {
    let k = K::new();
    let orig = "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"mine\"}]}]},\"hook\\u0073\":{}}";
    for extra in [&[][..], &["--reformat"][..]] {
        k.sb.write(&k.settings(), orig);
        let mut a = vec!["install", "hookb", "--scope", "user", "--hook-command", BIN];
        a.extend_from_slice(extra);
        let (c, e) = k.code(&a);
        assert_eq!(c, 2, "{extra:?}: {e}");
        assert_eq!(
            k.sb.read(&k.settings()),
            orig,
            "the user's hook is never lost"
        );
    }
}

#[test]
fn tc50_a_bundle_without_hooks_can_be_installed_at_both_scopes() {
    let k = K::new();
    k.inst_ok("agentb", &["--scope", "user"]);
    let o = k.run(&["install", "agentb", "--scope", "project", "--shared"]);
    assert!(o.status.success(), "{}", se(&o));
    k.ok(&["uninstall", "agentb", "--scope", "user"]);
    assert!(k.sb.proj().join(".claude/agents/helper.md").exists());
    k.ok(&["uninstall", "agentb", "--scope", "project", "--shared"]);
    assert!(!k.sb.proj().join(".claude/agents/helper.md").exists());
}
