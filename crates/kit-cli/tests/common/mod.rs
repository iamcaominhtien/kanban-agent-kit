#![allow(dead_code)]
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

pub struct Sb {
    pub dir: TempDir,
}

pub fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_kanban-kit")
}

impl Sb {
    pub fn new() -> Sb {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("home/.claude")).unwrap();
        fs::create_dir_all(dir.path().join("proj")).unwrap();
        let sb = Sb { dir };
        let st = Command::new("git")
            .args(["init", "-q"])
            .current_dir(sb.proj())
            .status()
            .unwrap();
        assert!(st.success());
        sb
    }
    pub fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }
    pub fn proj(&self) -> PathBuf {
        self.dir.path().join("proj")
    }
    /// Project root as kanban-kit sees it (canonical).
    pub fn proj_key(&self) -> String {
        self.proj()
            .canonicalize()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }
    pub fn user_settings(&self) -> PathBuf {
        self.home().join(".claude/settings.json")
    }
    pub fn local_settings(&self) -> PathBuf {
        self.proj().join(".claude/settings.local.json")
    }
    pub fn claude_json(&self) -> PathBuf {
        self.home().join(".claude.json")
    }
    pub fn backups(&self) -> Vec<PathBuf> {
        let d = self.home().join(".claude/backups/kanban-kit");
        let mut v: Vec<PathBuf> = fs::read_dir(d)
            .map(|r| r.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }
    pub fn write(&self, path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    pub fn read(&self, path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }
    pub fn run_in(&self, cwd: &Path, args: &[&str]) -> Output {
        Command::new(bin())
            .env_clear()
            .envs(os_env())
            .env("HOME", self.home())
            .env("PATH", std::env::var("PATH").unwrap())
            .current_dir(cwd)
            .args(args)
            .output()
            .unwrap()
    }
    pub fn run(&self, args: &[&str]) -> Output {
        self.run_in(&self.proj(), args)
    }
    /// Run and require exit 0.
    pub fn ok(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(
            o.status.success(),
            "args {:?}\nstdout: {}\nstderr: {}",
            args,
            so(&o),
            se(&o)
        );
        so(&o)
    }
    /// Run and require a non-zero exit; returns stderr.
    pub fn fail(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(
            !o.status.success(),
            "args {:?} should fail\nstdout: {}",
            args,
            so(&o)
        );
        se(&o)
    }
    pub fn json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.ok(args)).expect("stdout is JSON")
    }
}

pub fn so(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}
pub fn se(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

pub fn keys(v: &Value) -> Vec<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

pub fn changed_lines(a: &str, b: &str) -> usize {
    let (x, y): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
    assert_eq!(x.len(), y.len(), "line count differs");
    x.iter().zip(&y).filter(|(p, q)| p != q).count()
}

// ---- helpers for the start-context estimator tests ----

/// Folder name Claude Code uses for a project path.
pub fn mangle(p: &std::path::Path) -> String {
    p.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

impl Sb {
    /// ~/.claude/projects/<this project>
    pub fn sessions_dir(&self) -> PathBuf {
        self.home()
            .join(".claude/projects")
            .join(mangle(&self.proj().canonicalize().unwrap()))
    }
    pub fn session(&self, name: &str, lines: &[String]) -> PathBuf {
        let p = self.sessions_dir().join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, lines.join("\n") + "\n").unwrap();
        p
    }
    /// A skill whose listing line `- <name>: <description>` is exactly `len` chars.
    pub fn skill(&self, name: &str, len: usize) {
        let desc = "x".repeat(len - format!("- {name}: ").len());
        self.write(
            &self.home().join(format!(".claude/skills/{name}/SKILL.md")),
            &format!("---\nname: {name}\ndescription: {desc}\n---\nbody\n"),
        );
    }
}

/// An assistant line whose usage sums to `n` (10 + n-90 + 80).
pub fn a(n: u64) -> String {
    format!("{{\"type\":\"assistant\",\"message\":{{\"usage\":{{\"input_tokens\":10,\"cache_creation_input_tokens\":{},\"cache_read_input_tokens\":80}}}}}}", n - 90)
}

pub fn listing(lines: &[(&str, usize)]) -> String {
    let content: Vec<String> = lines
        .iter()
        .map(|(n, len)| format!("- {n}: {}", "x".repeat(len - format!("- {n}: ").len())))
        .collect();
    format!(
        "{{\"type\":\"attachment\",\"attachment\":{{\"type\":\"skill_listing\",\"content\":{}}}}}",
        serde_json::to_string(&content.join("\n")).unwrap()
    )
}

/// What a child process needs from the system when its environment is cleared: nothing on
/// Unix; on Windows SystemRoot (without it even a socket cannot be opened) and friends.
pub fn os_env() -> Vec<(String, String)> {
    if !cfg!(windows) {
        return Vec::new();
    }
    [
        "SystemRoot",
        "SYSTEMROOT",
        "windir",
        "ComSpec",
        "PATHEXT",
        "TEMP",
        "TMP",
        "USERPROFILE",
    ]
    .iter()
    .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
    .collect()
}
