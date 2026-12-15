//! The projects screen's data from `kit-usage`: the same totals `kanban-kit usage report --by
//! project` prints (tokens and cost per project), plus the session count and the checkouts of each
//! repository from `usage sessions`. A Claude worktree `<repo>/.claude/worktrees/<name>` counts as
//! its repository, as everywhere else. Nothing is written under `~/.claude`.

use crate::sample::projects::{Data, Project, Worktree};
use crate::screens::sessions::project_name;
use crate::screens::usage::{now_iso, open_index, Source, RUNNING_WINDOW_S};
use kit_usage::index::Index;
use kit_usage::report;
use std::collections::BTreeMap;
use std::path::Path;

const MARK: &str = "/.claude/worktrees/";

/// The repository a working directory belongs to: `report::project_key` for a session row.
fn repo_key(cwd: Option<&str>, project_dir: &str) -> String {
    match cwd {
        Some(c) if !c.is_empty() => match c.find(MARK) {
            Some(i) if i > 0 => c[..i].to_string(),
            _ => c.to_string(),
        },
        _ => project_dir.to_string(),
    }
}

/// `(name, folder)` of the checkout a working directory is: `main` for the repository folder.
fn checkout(cwd: Option<&str>, key: &str) -> Option<(String, String)> {
    let c = cwd.filter(|c| !c.is_empty())?;
    match c.find(MARK) {
        Some(i) if i > 0 => {
            let rest = &c[i + MARK.len()..];
            let name = rest.split('/').next().unwrap_or("");
            (!name.is_empty()).then(|| (name.to_string(), format!("{}{MARK}{name}", &c[..i])))
        }
        _ => Some(("main".to_string(), key.to_string())),
    }
}

#[derive(Default)]
struct Group {
    name: String,
    sessions: usize,
    running: usize,
    all_sandbox: bool,
    checkouts: BTreeMap<String, String>,
}

/// Read the transcripts named by `src` (nothing is written) and build the screen's data. A folder
/// that cannot be read gives a `note`, not an error.
pub fn load(src: &Source) -> Data {
    match open_index(src) {
        Ok(idx) => from_index(&idx, &now_iso(), src.include_sandbox),
        Err(note) => Data {
            note: Some(note),
            ..Default::default()
        },
    }
}

pub fn from_index(idx: &Index, now_iso: &str, include_sandbox: bool) -> Data {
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
            g.checkouts.entry(name).or_insert(dir);
        }
    }
    let mut projects: Vec<Project> = groups
        .into_iter()
        .map(|(key, g)| {
            let cost = c.by_project.get(&key);
            // `main` first, then the worktrees by name; the block is shown only for a repository
            // that has a worktree
            let has_worktree = g.checkouts.keys().any(|n| n != "main");
            let mut worktrees: Vec<Worktree> = Vec::new();
            if has_worktree {
                worktrees = g
                    .checkouts
                    .iter()
                    .map(|(name, dir)| Worktree {
                        name: name.clone(),
                        deleted: !Path::new(dir).exists(),
                    })
                    .collect();
                worktrees.sort_by(|a, b| {
                    (a.name != "main")
                        .cmp(&(b.name != "main"))
                        .then(a.name.cmp(&b.name))
                });
            }
            Project {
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
