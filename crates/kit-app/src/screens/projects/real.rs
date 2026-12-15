//! The projects screen's data from `kit-usage`: the same totals `kanban-kit usage report --by
//! project` prints (tokens and cost per project), plus the session count and the checkouts of each
//! repository from `usage sessions`. A Claude worktree `<repo>/.claude/worktrees/<name>` counts as
//! its repository, as everywhere else. Nothing is written under `~/.claude`.

use crate::sample::projects::{Data, Project, Worktree};
use crate::screens::sessions::{project_name, repo_key};
use crate::screens::usage::{now_iso, open_index, Source, RUNNING_WINDOW_S};
use kit_usage::index::Index;
use kit_usage::report;
use std::collections::BTreeMap;
use std::path::Path;

/// The folder part that marks a Claude worktree inside a repository path.
const MARK: &str = "/.claude/worktrees/";

/// `(name, folder)` of the checkout a working directory is: `main` for the repository folder.
fn checkout(cwd: Option<&str>, key: &str) -> Option<(String, String)> {
    let c = cwd.filter(|c| !c.is_empty())?;
    match c.find(MARK) {
        Some(i) if i > 0 => {
            let rest = &c[i + MARK.len()..];
            let name = rest.split('/').next().unwrap_or("");
            // a worktree folder called `main` must not hide the repository's own `main`
            (!name.is_empty()).then(|| {
                let shown = if name == "main" {
                    "worktrees/main"
                } else {
                    name
                };
                (shown.to_string(), format!("{}{MARK}{name}", &c[..i]))
            })
        }
        _ => Some(("main".to_string(), key.to_string())),
    }
}

/// One repository while the sessions are grouped: counts and its checkouts.
#[derive(Default)]
struct Group {
    /// The name Sessions filters by: the last folder of the repository.
    name: String,
    /// Number of sessions read for the repository.
    sessions: usize,
    /// How many of those sessions are still running.
    running: usize,
    /// True while every session of the repository ran in a throw-away place.
    all_sandbox: bool,
    /// folder -> name
    checkouts: BTreeMap<String, String>,
}

/// Read the transcripts named by `src` (nothing is written) and build the screen's data. A folder
/// that cannot be read gives a `note`, not an error.
pub fn load(src: &Source) -> Data {
    load_with(src, true)
}

/// As `load`; `group` false lists every checkout (a repository's own folder and each git
/// worktree) as a card of its own, which is what the Settings switch "Gộp worktree theo
/// repository" turns off.
pub fn load_with(src: &Source, group: bool) -> Data {
    match open_index(src) {
        Ok(idx) => from_index_with(&idx, &now_iso(), src.include_sandbox, group),
        Err(note) => Data {
            note: Some(note),
            ..Default::default()
        },
    }
}

/// Builds the screen data from an open index, with `now_iso` as the current time.
pub fn from_index(idx: &Index, now_iso: &str, include_sandbox: bool) -> Data {
    from_index_with(idx, now_iso, include_sandbox, true)
}

/// One card for each checkout, with the totals of its own sessions.
fn listed(idx: &Index, now_iso: &str, include_sandbox: bool) -> Data {
    #[derive(Default)]
    struct Acc {
        name: String,
        sessions: usize,
        running: usize,
        tokens: u64,
        cost: Option<f64>,
        estimated: bool,
        unpriced: usize,
        all_sandbox: bool,
    }
    let mut by: BTreeMap<String, Acc> = BTreeMap::new();
    let mut hidden = 0;
    for r in report::sessions(idx, now_iso, RUNNING_WINDOW_S) {
        if !include_sandbox && r.sandbox {
            hidden += 1;
            continue;
        }
        let key = repo_key(r.cwd.as_deref(), &r.project_dir);
        let co = checkout(r.cwd.as_deref(), &key);
        let repo_name = project_name(r.cwd.as_deref(), &r.project_dir);
        let (shown, dir) = match co {
            Some((n, d)) if n != "main" => (format!("{repo_name} / {n}"), d),
            Some((_, d)) => (repo_name, d),
            None => (repo_name, key),
        };
        let a = by.entry(dir).or_insert_with(|| Acc {
            name: shown,
            all_sandbox: true,
            ..Default::default()
        });
        a.sessions += 1;
        a.running += usize::from(r.running);
        a.all_sandbox &= r.sandbox;
        // as the grouped totals do, a running session adds no tokens and no cost yet
        if r.running {
            continue;
        }
        a.tokens += r.tokens.total();
        match r.cost.usd {
            Some(u) => {
                a.cost = Some(a.cost.unwrap_or(0.0) + u);
                a.estimated |= r.cost.source != "cost-state";
            }
            None if r.cost.source == "unknown" => a.unpriced += 1,
            None => {}
        }
    }
    let mut projects: Vec<Project> = by
        .into_iter()
        .map(|(key, a)| Project {
            key,
            name: a.name,
            tokens: a.tokens,
            cost: a.cost,
            estimated: a.estimated,
            unpriced: a.unpriced,
            sessions: a.sessions,
            running: a.running,
            worktrees: Vec::new(),
            sandbox: a.all_sandbox,
        })
        .collect();
    projects.sort_by(|a, b| b.tokens.cmp(&a.tokens).then(a.name.cmp(&b.name)));
    Data {
        projects,
        hidden_sessions: hidden,
        note: None,
    }
}

/// `group` false lists the checkouts one by one (`listed`).
pub fn from_index_with(idx: &Index, now_iso: &str, include_sandbox: bool, group: bool) -> Data {
    if !group {
        return listed(idx, now_iso, include_sandbox);
    }
    let t = report::totals_at(idx, include_sandbox, now_iso, RUNNING_WINDOW_S);
    let c = report::cost_totals(idx, now_iso, RUNNING_WINDOW_S, include_sandbox);
    let rows = report::sessions(idx, now_iso, RUNNING_WINDOW_S);
    let mut groups: BTreeMap<String, Group> = BTreeMap::new();
    let mut hidden = 0;
    for r in &rows {
        if !include_sandbox && r.sandbox {
            hidden += 1;
            continue;
        }
        let key = repo_key(r.cwd.as_deref(), &r.project_dir);
        let g = groups.entry(key.clone()).or_insert_with(|| Group {
            name: project_name(r.cwd.as_deref(), &r.project_dir),
            all_sandbox: true,
            ..Default::default()
        });
        g.sessions += 1;
        g.running += usize::from(r.running);
        g.all_sandbox &= r.sandbox;
        if let Some((name, dir)) = checkout(r.cwd.as_deref(), &key) {
            g.checkouts.entry(dir).or_insert(name);
        }
    }
    let mut projects: Vec<Project> = groups
        .into_iter()
        .map(|(key, g)| {
            let cost = c.by_project.get(&key);
            // `main` first, then the worktrees by name; the block is shown only for a repository
            // that has a worktree
            let has_worktree = g.checkouts.values().any(|n| n != "main");
            let mut worktrees: Vec<Worktree> = Vec::new();
            if has_worktree {
                worktrees = g
                    .checkouts
                    .iter()
                    .map(|(dir, name)| Worktree {
                        name: name.clone(),
                        deleted: is_gone(dir),
                    })
                    .collect();
                worktrees.sort_by(|a, b| {
                    (a.name != "main")
                        .cmp(&(b.name != "main"))
                        .then(a.name.cmp(&b.name))
                });
            }
            Project {
                key: key.clone(),
                unpriced: cost.map_or(0, |x| x.unpriced),
                name: g.name,
                tokens: t.by_project.get(&key).map_or(0, |m| m.total()),
                cost: cost.and_then(|x| x.cost_usd),
                estimated: cost.is_some_and(|x| x.cost_source != "cost-state"),
                sessions: g.sessions,
                running: g.running,
                worktrees,
                sandbox: g.all_sandbox,
            }
        })
        .collect();
    projects.sort_by(|a, b| b.tokens.cmp(&a.tokens).then(a.name.cmp(&b.name)));
    Data {
        projects,
        hidden_sessions: hidden,
        note: None,
    }
}

/// The folder is gone. A folder on a volume that is not mounted (`/Volumes/<name>` missing) is
/// unknown, not gone: its history is not marked.
fn is_gone(dir: &str) -> bool {
    if Path::new(dir).exists() {
        return false;
    }
    match dir.strip_prefix("/Volumes/") {
        Some(rest) => {
            let vol = rest.split('/').next().unwrap_or("");
            Path::new("/Volumes").join(vol).exists()
        }
        None => true,
    }
}
