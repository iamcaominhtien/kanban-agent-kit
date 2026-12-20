//! Edit a subagent definition (`model`, `disallowedTools`) and set the global subagent model
//! (environment variables), with the same ownership and backup rules as the installer.
use crate::agentcfg;
use crate::changes::{self, Kind, Target};
use crate::error::{KitError, Result};
use crate::names;
use crate::paths::Env;
use crate::plan::{Disk, Docs};
use std::path::PathBuf;

/// A change to one subagent file: its name, target, model and deny list.
#[derive(Clone, Debug)]
pub struct AgentEdit {
    /// The agent's name, which is also its file name without `.md`.
    pub name: String,
    /// Which folder holds the file: the user's or the shared project's.
    pub target: Target,
    /// `None` leaves the model alone, `Some(None)` removes the line, `Some(Some(m))` sets it.
    pub model: Option<Option<String>>,
    /// The same for the deny list (`disallowedTools`).
    pub deny: Option<Option<Vec<String>>>,
}

/// A subagent model set through env variables; with force it wins over each agent's own model.
#[derive(Clone, Debug)]
pub struct SubagentModel {
    /// The settings the environment variables are written to.
    pub target: Target,
    /// `Some(m)` sets the model; `None` removes what the kit set.
    pub model: Option<String>,
    /// With a model: also force it over the definitions' own `model` and the per-call model.
    pub force: bool,
}

/// The env variable naming the model for subagents whose file and call set none.
pub const ENV_MODEL: &str = "CLAUDE_CODE_SUBAGENT_MODEL";
/// The environment variable that makes that model win over the agents' own settings.
pub const ENV_FORCE: &str = "CLAUDE_CODE_SUBAGENT_MODEL_FORCE";

/// The folder of subagent files for a target; local settings have none.
pub fn agents_dir(env: &Env, t: Target) -> Result<PathBuf> {
    match t {
        Target::User => Ok(env.user_agents()),
        Target::Shared => Ok(env.project_agents()),
        Target::Local => Err(KitError::User(
            "agent files have no git-ignored project folder: use --shared (the committed .claude/agents) or --scope user".into(),
        )),
    }
}

/// The agent names in a folder, comma-separated, or `none` when there are none.
fn listing(dir: &PathBuf) -> String {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.strip_suffix(".md").map(String::from)
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    if names.is_empty() {
        "none".into()
    } else {
        names.join(", ")
    }
}

/// The path of an existing agent file; an error lists the agents that exist.
fn path_of(env: &Env, name: &str, t: Target) -> Result<PathBuf> {
    names::validate(Kind::Agent, name)?;
    let dir = agents_dir(env, t)?;
    let p = dir.join(format!("{name}.md"));
    if matches!(Docs::disk(&p), Disk::Missing) {
        return Err(KitError::User(format!(
            "no agent file {} (agents here: {}; plugin agents cannot be edited)",
            p.display(),
            listing(&dir)
        )));
    }
    Ok(p)
}

/// (model, deny list, file) as written in the agent file.
pub fn current(
    env: &Env,
    name: &str,
    t: Target,
) -> Result<(Option<String>, Option<Vec<String>>, PathBuf)> {
    if env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::current_agent(env, name, t);
    }
    let p = path_of(env, name, t)?;
    let text = std::fs::read_to_string(&p).map_err(|e| KitError::io(&p, e))?;
    let fm = agentcfg::parse(&text).map_err(|e| KitError::User(format!("{}: {e}", p.display())))?;
    Ok((fm.model(&text), fm.deny(&text), p))
}

/// Stages a model and deny-list change for one agent file; other bytes stay the same.
pub fn edit(docs: &mut Docs, e: &AgentEdit, notes: &mut Vec<String>) -> Result<()> {
    if docs.env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::edit_agent(docs, e, notes);
    }
    let path = path_of(docs.env, &e.name, e.target)?;
    let before = {
        let td = docs.text(&path)?;
        td.orig.clone().expect("the file exists")
    };
    let wrap = |m: KitError| match m {
        KitError::User(s) => {
            KitError::User(format!("{}: {s}; nothing was written", path.display()))
        }
        o => o,
    };
    let mut text = before.clone();
    if let Some(m) = &e.model {
        if let Some(v) = m {
            agentcfg::check_model(v)?;
        }
        let fm = agentcfg::parse(&text).map_err(wrap)?;
        text = fm.set(&text, "model", m.as_deref());
    }
    if let Some(d) = &e.deny {
        let value = match d {
            Some(list) => {
                let mut seen: Vec<&str> = Vec::new();
                for t in list {
                    agentcfg::check_tool(t)?;
                    if !seen.contains(&t.as_str()) {
                        seen.push(t);
                    }
                }
                if seen.is_empty() {
                    None
                } else {
                    Some(seen.join(", "))
                }
            }
            None => None,
        };
        let fm = agentcfg::parse(&text).map_err(wrap)?;
        text = fm.set(&text, "disallowedTools", value.as_deref());
    }
    if text == before {
        notes.push(format!(
            "no change: {} already has these values",
            path.display()
        ));
        return Ok(());
    }
    docs.text(&path)?.new = Some(text.clone());
    crate::install::refresh_recorded_hash(docs, &path, &before, &text)
}

/// Sets or removes the environment variables that choose the model for subagents.
pub fn set_subagent_model(
    docs: &mut Docs,
    m: &SubagentModel,
    notes: &mut Vec<String>,
) -> Result<()> {
    if docs.env.harness == crate::paths::Harness::Antigravity {
        return Err(KitError::User(
            "`subagent-model` sets Claude Code's CLAUDE_CODE_SUBAGENT_MODEL env var; for Antigravity, edit a subagent's model with `kanban-kit --agent antigravity agent <name> --model flash|pro|inherit`".into(),
        ));
    }
    match &m.model {
        Some(v) => {
            if v == "inherit" {
                return Err(KitError::User(
                    "`inherit` is not a model for CLAUDE_CODE_SUBAGENT_MODEL: use an alias (haiku, sonnet, opus, fable) or a full model id".into(),
                ));
            }
            agentcfg::check_model(v)?;
            changes::set_env(docs, m.target, ENV_MODEL, Some(v), false, notes)?;
            if m.force {
                changes::set_env(docs, m.target, ENV_FORCE, Some("1"), false, notes)?;
            } else {
                changes::set_env(docs, m.target, ENV_FORCE, None, true, notes)?;
            }
        }
        None => {
            changes::set_env(docs, m.target, ENV_FORCE, None, false, notes)?;
            changes::set_env(docs, m.target, ENV_MODEL, None, false, notes)?;
        }
    }
    Ok(())
}
