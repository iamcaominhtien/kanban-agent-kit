//! Loaded versus used: what the start context carries, against what the transcripts actually called.

use crate::index::Index;
use kit_core::{Item, Kind};
use serde::Serialize;
use std::collections::BTreeMap;

/// One loaded item and how often the transcripts called it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Row {
    /// The kind of item: plugin, skill, agent, MCP server and so on.
    pub kind: &'static str,
    /// The name the item goes by.
    pub name: String,
    /// Where the item applies: user or project.
    pub scope: String,
    /// Estimated tokens the item adds to the start context.
    pub est_tokens: u64,
    /// Times called in the sessions read. 0 here is a real zero: the item was loaded and never called.
    pub used: u64,
    /// Another loaded item spells the same in tool names (`my-server` and `my_server`): the count is shared, not exact.
    pub ambiguous: bool,
    /// How many sessions were read in all (the same on every row): `used_in_sessions` is a share of it.
    pub sessions_read: usize,
    /// In how many of them the item was called at least once.
    pub used_in_sessions: usize,
    /// Whether the user can switch the item: yes, experimental or no.
    pub controllable: String,
}

/// How a tool name spells an MCP server: `mcp__<server>__<tool>`. Claude Code keeps letters,
/// digits, `_` and `-` (real calls read `mcp__computer-use__...`); anything else becomes `_`.
fn mcp_key(server: &str) -> String {
    server
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// A plugin is listed as `name@marketplace`; its skills and tools are named after `name`.
fn plugin_name(name: &str) -> &str {
    name.split('@').next().unwrap_or(name)
}

/// Calls per tool name, skill name and agent type over every transcript in the index.
fn counts(
    idx: &Index,
) -> (
    BTreeMap<String, u64>,
    BTreeMap<String, u64>,
    BTreeMap<String, u64>,
) {
    let (mut tools, mut skills, mut agents) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for e in idx.files.values() {
        for (k, v) in &e.agg.tools {
            *tools.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &e.agg.skills_used {
            *skills.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &e.agg.agent_types_used {
            *agents.entry(k.clone()).or_default() += v;
        }
    }
    (tools, skills, agents)
}

/// Call counts keyed by name: tools, skills or agent types.
type Counts = BTreeMap<String, u64>;

/// How often `i` was called in the given counts (the matching rules of build decision 14).
fn used_in(i: &Item, tools: &Counts, skills: &Counts, agents: &Counts) -> u64 {
    match i.kind {
        // Exact name only: a plugin skill `plug:review` is not the local skill `review`.
        Kind::Skill => skills.get(&i.name).copied().unwrap_or(0),
        Kind::Mcp | Kind::Connector | Kind::Desktop => {
            let p = format!("mcp__{}__", mcp_key(&i.name));
            tools
                .iter()
                .filter(|(k, _)| k.starts_with(&p))
                .map(|(_, v)| v)
                .sum()
        }
        Kind::Plugin => {
            let pn = plugin_name(&i.name);
            let sk: u64 = skills
                .iter()
                .filter(|(k, _)| k.starts_with(&format!("{pn}:")))
                .map(|(_, v)| v)
                .sum();
            let p = format!("mcp__plugin_{}_", mcp_key(pn));
            sk + tools
                .iter()
                .filter(|(k, _)| k.starts_with(&p))
                .map(|(_, v)| v)
                .sum::<u64>()
        }
        Kind::Agent => agents.get(&i.name).copied().unwrap_or(0),
        Kind::Tool => tools.get(&i.name).copied().unwrap_or(0),
        Kind::Hook => 0,
    }
}

/// Counts per session: a main transcript and its subagent files together.
fn per_session(idx: &Index) -> Vec<(Counts, Counts, Counts)> {
    let mut by: BTreeMap<String, (Counts, Counts, Counts)> = BTreeMap::new();
    for e in idx.files.values() {
        let key = if e.agg.is_subagent {
            e.parent_session.clone().unwrap_or_default()
        } else {
            e.agg.session_id.clone()
        };
        if key.is_empty()
            || (!e.agg.is_subagent && e.agg.offset == 0)
            || crate::report::is_sandbox(e.agg.cwd.as_deref())
        {
            continue; // not a session read (nothing in it, or a sandbox run)
        }
        let c = by.entry(key).or_default();
        for (k, v) in &e.agg.tools {
            *c.0.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &e.agg.skills_used {
            *c.1.entry(k.clone()).or_default() += v;
        }
        for (k, v) in &e.agg.agent_types_used {
            *c.2.entry(k.clone()).or_default() += v;
        }
    }
    by.into_values().collect()
}

/// Pairs each enabled loaded item with how often the transcripts called it.
pub fn loaded_vs_used(items: &[Item], idx: &Index) -> Vec<Row> {
    let (tools, skills, agents) = counts(idx);
    let sessions = per_session(idx);
    items
        .iter()
        .filter(|i| i.enabled && !i.is_shadowed())
        .map(|i| {
            let used = used_in(i, &tools, &skills, &agents);
            let used_in_sessions = sessions
                .iter()
                .filter(|(t, s, a)| used_in(i, t, s, a) > 0)
                .count();
            let key = mcp_key(&i.name);
            let ambiguous = matches!(
                i.kind,
                Kind::Mcp | Kind::Connector | Kind::Desktop | Kind::Plugin
            ) && items
                .iter()
                .filter(|o| {
                    o.enabled && o.kind == i.kind && mcp_key(&o.name) == key && o.name != i.name
                })
                .count()
                > 0;
            Row {
                ambiguous,
                kind: i.kind.as_str(),
                name: i.name.clone(),
                scope: i.scope.clone(),
                est_tokens: i.est_tokens,
                used,
                sessions_read: sessions.len(),
                used_in_sessions,
                controllable: i.controllable.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::Entry;

    fn item(kind: Kind, name: &str) -> Item {
        Item {
            kind,
            name: name.into(),
            source: String::new(),
            scope: "user".into(),
            enabled: true,
            est_tokens: 100,
            est_source: String::new(),
            controllable: "yes".into(),
            note: None,
        }
    }

    #[test]
    fn a_copy_that_claude_code_does_not_load_is_not_listed_as_loaded() {
        let mut shadowed = item(Kind::Skill, "dup");
        shadowed.scope = "project".into();
        shadowed.est_tokens = 0;
        shadowed.note = Some("shadowed by user copy: Claude Code loads only that one".into());
        let rows = loaded_vs_used(&[item(Kind::Skill, "dup"), shadowed], &Index::default());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].scope, "user");
    }

    #[test]
    fn loaded_items_that_were_never_called_show_a_real_zero() {
        let mut idx = Index::default();
        let mut e = Entry::default();
        e.agg.tools.insert("mcp__kanban__ticket".into(), 4);
        e.agg.skills_used.insert("kk-ship".into(), 2);
        e.agg.skills_used.insert("engineering:debug".into(), 1);
        idx.files.insert("p/a.jsonl".into(), e);
        let rows = loaded_vs_used(
            &[
                item(Kind::Mcp, "kanban"),
                item(Kind::Mcp, "computer-use"),
                item(Kind::Skill, "kk-ship"),
                item(Kind::Skill, "engineering:debug"),
                item(Kind::Skill, "debug"),
                item(Kind::Skill, "idle"),
            ],
            &idx,
        );
        let used: Vec<u64> = rows.iter().map(|r| r.used).collect();
        // names match exactly: the local skill `debug` is not `engineering:debug`
        assert_eq!(used, vec![4, 0, 2, 1, 0, 0]);
        // a plugin skill is not the local skill with the same last word, and look-alike server names are flagged
        let mut e2 = Entry::default();
        e2.agg.skills_used.insert("plug:review".into(), 2);
        e2.agg.skills_used.insert("review".into(), 1);
        e2.agg.tools.insert("mcp__my_server__t".into(), 5);
        let mut i2 = Index::default();
        i2.files.insert("p/b.jsonl".into(), e2);
        let r = loaded_vs_used(
            &[
                item(Kind::Skill, "review"),
                item(Kind::Mcp, "my server"),
                item(Kind::Mcp, "my_server"),
            ],
            &i2,
        );
        assert_eq!(r[0].used, 1);
        assert!(r[1].ambiguous && r[2].ambiguous);
    }

    #[test]
    fn hyphenated_servers_and_marketplace_plugins_are_credited() {
        // real tool names keep the hyphen: mcp__computer-use__screenshot
        let mut e = Entry::default();
        e.agg
            .tools
            .insert("mcp__computer-use__screenshot".into(), 3);
        e.agg
            .tools
            .insert("mcp__plugin_design_figma__get".into(), 2);
        e.agg.skills_used.insert("design:critique".into(), 4);
        let mut idx = Index::default();
        idx.files.insert("p/c.jsonl".into(), e);
        let r = loaded_vs_used(
            &[
                item(Kind::Mcp, "computer-use"),
                item(Kind::Plugin, "design@claude-plugins"),
            ],
            &idx,
        );
        assert_eq!(r[0].used, 3);
        assert_eq!(r[1].used, 6);
        assert!(!r[0].ambiguous);
    }
}
