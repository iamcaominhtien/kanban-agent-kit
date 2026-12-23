//! "How big is the context at the start of a session?" Calibrated from the
//! transcripts Claude Code itself writes, with a documented fallback.
use crate::changes::Kind;
use crate::error::{KitError, Result};
use crate::estimate::tokens;
use crate::items::{Item, Scope};
use crate::paths::Env;
use crate::plan::Engine;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

/// The context window sizes, in tokens, that the report shows the start context against.
pub const WINDOWS: [u64; 2] = [200_000, 1_000_000];
/// System prompt + built-in tool schemas, from docs/research/01-session-context.md
/// (25,100 tokens on Claude Code 2.1.332). Used only when no transcript exists.
pub const FIXED_FALLBACK: u64 = 25_100;
/// How many sessions are read to calibrate the measurement.
const MAX_SESSIONS: usize = 10;
/// The longest transcript line that is kept in memory, in bytes.
const MAX_LINE: usize = 8 * 1024 * 1024;
/// How many transcript files are tried, newest first.
const MAX_FILES_TRIED: usize = 30;
/// The most bytes read from one transcript file.
const MAX_FILE_READ: u64 = 16 * 1024 * 1024;
/// The most bytes read from all transcripts together.
const MAX_TOTAL_READ: u64 = 128 * 1024 * 1024;
/// A first request larger than this is not a real session (or a lying transcript).
const MAX_PLAUSIBLE_TOTAL: u64 = 10_000_000;

/// What one transcript's start-of-session attachments mention, in characters.
#[derive(Default, Debug, Clone)]
struct Seen {
    /// Characters of the MCP instruction text, by server name.
    mcp_blocks: BTreeMap<String, usize>,
    /// Names of the deferred MCP tools that the session lists.
    tools: BTreeSet<String>,
    /// Characters of each skill listing line, by skill name.
    skills: BTreeMap<String, usize>,
    /// Characters of each agent listing line, by agent name.
    agents: BTreeMap<String, usize>,
    /// The real request of this session (newest first when merged): lets a server's
    /// instructions and tool schemas be measured once the config's server names are known.
    reqs: Vec<ReqData>,
    /// What cannot be switched off, from the same request.
    fixed: Option<Fixed>,
}

/// Per-server raw material of one real request.
#[derive(Clone, Debug, Default)]
struct ReqData {
    /// real total / total chars, turns characters into tokens
    ratio: f64,
    /// `## heading` sections of the MCP instructions, in order: (heading, chars)
    sections: Vec<(String, usize)>,
    /// tool schemas: (name after `mcp__`, chars)
    tools: Vec<(String, usize)>,
    /// built-in tool schemas: (name, chars)
    builtin: Vec<(String, usize)>,
    /// server names seen in tool names and in the deferred-tool list
    extra_known: BTreeSet<String>,
}

impl ReqData {
    /// The server names this request knows: the config's names and those seen in it.
    fn known(&self, config: &[String]) -> Vec<String> {
        let mut k: BTreeSet<String> = config.iter().map(|n| norm(n)).collect();
        k.extend(self.extra_known.iter().cloned());
        k.into_iter().collect()
    }

    /// Characters of one server: its instruction sections plus its tool schemas.
    /// A heading starts a server only when it names a known server (or looks like a
    /// server id); other `## ` lines are sub-headings of the server before them. A tool
    /// goes to the LONGEST known server prefix of its name.
    fn server_chars(&self, name: &str, config: &[String]) -> usize {
        let known = self.known(config);
        let want = norm(name);
        let mut cur: Option<String> = None;
        let mut total = 0usize;
        for (h, c) in &self.sections {
            let hn = norm(h);
            // `plugin:x:y` and `claude.ai ...` are server ids; a hyphenated word like
            // "Anti-patterns" is a sub-heading unless the config or tools name it.
            let looks_like_id =
                !h.contains(char::is_whitespace) && (h.contains(':') || h.contains('.'));
            if known.contains(&hn) || looks_like_id || cur.is_none() {
                cur = Some(hn);
            }
            if cur.as_deref() == Some(want.as_str()) {
                total += c;
            }
        }
        let own = format!("{want}__");
        for (rest, c) in &self.tools {
            let longer = known.iter().any(|k| {
                k.len() > want.len() && k.starts_with(&want) && rest.starts_with(&format!("{k}__"))
            });
            if rest.starts_with(&own) && !longer {
                total += c;
            }
        }
        total
    }

    /// Tokens of one built-in tool, from its measured characters.
    fn tool_tokens(&self, name: &str) -> Option<u64> {
        let c = self.builtin.iter().find(|(n, _)| n == name)?.1;
        Some((c as f64 / self.ratio).round() as u64)
    }

    /// Tokens of one MCP server in this request; None when the request does not have it.
    fn tokens(&self, name: &str, config: &[String]) -> Option<u64> {
        let c = self.server_chars(name, config);
        (c > 0).then(|| (c as f64 / self.ratio).round() as u64)
    }

    /// Plugin-provided MCP servers (`plugin:<id>:<server>`) belong to the plugin. Ids can
    /// be prefixes of each other (`x` and `x_y`): the longest enabled id that fits wins.
    fn plugin_tokens(
        &self,
        plugin: &str,
        all_plugins: &[String],
        config: &[String],
    ) -> Option<u64> {
        let norm_id = |p: &str| norm(p.split('@').next().unwrap_or(p));
        let mine = format!("plugin_{}_", norm_id(plugin));
        let longer: Vec<String> = all_plugins
            .iter()
            .map(|p| format!("plugin_{}_", norm_id(p)))
            .filter(|q| q.len() > mine.len() && q.starts_with(&mine))
            .collect();
        let owns = |server: &str| {
            let n = norm(server);
            n.starts_with(&mine) && !longer.iter().any(|q| n.starts_with(q.as_str()))
        };
        let mut names: BTreeSet<String> = BTreeSet::new(); // normalised, so a server is counted once
        for (h, _) in &self.sections {
            if owns(h) {
                names.insert(norm(h));
            }
        }
        for (rest, _) in &self.tools {
            if let Some(srv) = rest.split("__").next() {
                if owns(srv) {
                    names.insert(norm(srv));
                }
            }
        }
        let c: usize = names.iter().map(|n| self.server_chars(n, config)).sum();
        (c > 0).then(|| (c as f64 / self.ratio).round() as u64)
    }
}

/// The part of the first request no switch removes, in tokens.
#[derive(Clone, Copy, Debug, Default)]
pub struct Fixed {
    /// Tokens of the system prompt.
    pub system: u64,
    /// Tokens of the built-in tool schemas.
    pub builtin_tools: u64,
    /// Tokens of the environment text.
    pub environment: u64,
    /// Tokens of the other text sent at the start of the session.
    pub messages: u64,
    /// Skill listing, agent list and deferred-tool names: they follow your skills,
    /// plugins, agents and MCP servers, so they are NOT part of `total`.
    pub listed: u64,
}

impl Fixed {
    /// What no switch removes (built-in tools are NOT included: each can be denied).
    pub fn total(&self) -> u64 {
        self.system + self.environment + self.messages
    }
}

/// What a transcript says about the first request, before the usage is known.
#[derive(Default)]
struct ReqParts {
    /// Characters of the system prompt.
    system_chars: usize,
    /// Characters of each tool schema, with its name.
    tools: Vec<(String, usize)>,
    /// Characters of the environment text.
    env_chars: usize,
    /// Characters of the other text sent at the start.
    message_chars: usize,
    /// Characters of each MCP instruction section, with its heading.
    sections: Vec<(String, usize)>,
    /// Server names found in the deferred tool list.
    deferred_servers: BTreeSet<String>,
    /// Characters of the skill, agent and deferred tool listings.
    listed_chars: usize,
}

/// Claude Code writes non-identifier characters of a server name as `_` in tool names.
fn norm(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl Seen {
    /// Does the session mention any MCP server or MCP tool?
    fn has_mcp(&self) -> bool {
        !self.mcp_blocks.is_empty() || !self.tools.is_empty()
    }

    /// Characters of one MCP server: its instruction block plus its deferred tool
    /// names. A tool name goes to the LONGEST known server whose prefix it has, so
    /// `my__srv` and `my` do not steal each other's tools.
    fn mcp_chars(&self, name: &str, known: &[String]) -> usize {
        let mine = format!("{}__", norm(name));
        let longer: Vec<String> = known
            .iter()
            .map(|k| format!("{}__", norm(k)))
            .filter(|p| p.len() > mine.len() && p.starts_with(&mine))
            .collect();
        let tools: usize = self
            .tools
            .iter()
            .filter_map(|t| t.strip_prefix("mcp__"))
            .filter(|rest| {
                rest.starts_with(&mine) && !longer.iter().any(|l| rest.starts_with(l.as_str()))
            })
            .map(|rest| rest.chars().count() + "mcp__".len() + 1)
            .sum();
        self.mcp_blocks.get(name).copied().unwrap_or(0) + tools
    }

    /// Characters of a plugin: its skill and agent listing lines plus its MCP tool names.
    fn plugin_chars(&self, plugin: &str) -> usize {
        let id = plugin.split('@').next().unwrap_or(plugin);
        let prefix = format!("{id}:");
        let listed: usize = self
            .skills
            .iter()
            .chain(self.agents.iter())
            .filter(|(n, _)| n.starts_with(&prefix))
            .map(|(_, c)| *c)
            .sum();
        let own_mcp = format!("mcp__plugin_{}_", norm(id));
        let tools: usize = self
            .tools
            .iter()
            .filter(|t| t.starts_with(&own_mcp))
            .map(|t| t.chars().count() + 1)
            .sum();
        listed + tools
    }

    /// Characters of a piece in this session, None when the session says nothing about it.
    fn chars(&self, kind: Kind, name: &str, known: &[String]) -> Option<usize> {
        let c = match kind {
            Kind::Skill => *self.skills.get(name)?,
            Kind::Agent => *self.agents.get(name)?,
            Kind::Mcp => self.mcp_chars(name, known),
            Kind::Plugin => self.plugin_chars(name),
            _ => return None,
        };
        (c > 0).then_some(c)
    }

    /// Tokens of a piece in this session, preferring the real-request measurement.
    fn tok(&self, kind: Kind, name: &str, known: &[String]) -> Option<u64> {
        if let Some(t) = self.req_tokens(kind, name, known) {
            return Some(t);
        }
        self.chars(kind, name, known).map(tokens)
    }

    /// Measured from a real request, newest session first.
    fn req_tokens(&self, kind: Kind, name: &str, known: &[String]) -> Option<u64> {
        self.reqs.iter().find_map(|r| match kind {
            Kind::Mcp | Kind::Desktop | Kind::Connector => r.tokens(name, known),
            Kind::Plugin => r.plugin_tokens(name, known, known),
            Kind::Tool => r.tool_tokens(name),
            _ => None,
        })
    }

    /// Does this session carry the listing the piece would have appeared in?
    fn lists(&self, kind: Kind) -> bool {
        if matches!(
            kind,
            Kind::Mcp | Kind::Desktop | Kind::Connector | Kind::Plugin | Kind::Tool
        ) && !self.reqs.is_empty()
        {
            return true;
        }
        match kind {
            Kind::Skill => !self.skills.is_empty(),
            Kind::Agent => !self.agents.is_empty(),
            Kind::Mcp => self.has_mcp(),
            Kind::Plugin => !self.skills.is_empty() || !self.agents.is_empty() || self.has_mcp(),
            _ => false,
        }
    }

    /// Add an older session's pieces; what is already here stays, so the newer session wins.
    fn merge_older(&mut self, o: Seen) {
        for (k, v) in o.mcp_blocks {
            self.mcp_blocks.entry(k).or_insert(v);
        }
        for (k, v) in o.skills {
            self.skills.entry(k).or_insert(v);
        }
        for (k, v) in o.agents {
            self.agents.entry(k).or_insert(v);
        }
        self.tools.extend(o.tools);
        self.reqs.extend(o.reqs);
        if self.fixed.is_none() {
            self.fixed = o.fixed;
        }
    }
}

/// What the transcripts say about the start-of-session context: totals and pieces.
#[derive(Default, Debug)]
pub struct Calibration {
    /// First-request totals of the sessions read, newest first.
    pub totals: Vec<u64>,
    /// What each session read says, newest first.
    recs: Vec<Seen>,
    /// Per piece, the newest session that mentions it wins.
    merged: Seen,
    /// The median came from other projects' sessions (this project had none usable).
    pub other_projects: bool,
}

/// `/Users/me/a.b` -> `-Users-me-a-b`, the folder name Claude Code uses.
pub fn project_dir_name(p: &Path) -> String {
    p.to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// `.jsonl` regular files of a folder, newest first. FIFOs, devices and links to
/// them are skipped: reading one could block forever.
fn newest_first(dir: &Path) -> Vec<(std::time::SystemTime, PathBuf)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "jsonl").unwrap_or(false))
                .filter_map(|p| {
                    let md = fs::metadata(&p).ok()?;
                    md.is_file().then(|| md.modified().ok().map(|t| (t, p)))?
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|f| std::cmp::Reverse(f.0));
    v
}

impl Calibration {
    /// Read the newest usable sessions of this project, or of all projects if none is usable.
    pub fn load(env: &Env) -> Calibration {
        if env.harness == crate::paths::Harness::Antigravity {
            return Calibration::default();
        }
        let root = env.home.join(".claude/projects");
        // This project's sessions first; when none of them is usable, every project's.
        let mut preferred: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        for p in [&env.project_top, &env.project_main] {
            let d = root.join(project_dir_name(p));
            if d.is_dir() {
                preferred = newest_first(&d);
                break;
            }
        }
        let cal = Calibration::from_files(preferred);
        if cal.sessions() > 0 {
            return cal;
        }
        let mut all: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        for d in fs::read_dir(&root).into_iter().flatten().flatten() {
            all.extend(newest_first(&d.path()));
        }
        all.sort_by_key(|f| std::cmp::Reverse(f.0));
        let mut cal = Calibration::from_files(all);
        cal.other_projects = cal.sessions() > 0;
        cal
    }

    /// Read sessions from these files, newest first, until a cap is reached.
    fn from_files(files: Vec<(std::time::SystemTime, PathBuf)>) -> Calibration {
        let mut cal = Calibration::default();
        let mut budget = MAX_TOTAL_READ;
        for (_, f) in files.into_iter().take(MAX_FILES_TRIED) {
            if cal.totals.len() >= MAX_SESSIONS || budget == 0 {
                break;
            }
            cal.read_session(&f, &mut budget);
        }
        cal
    }

    /// Read lines up to the first assistant message. A session whose first
    /// assistant line has no usable `usage` is skipped as a whole.
    fn read_session(&mut self, path: &Path, budget: &mut u64) {
        let Ok(file) = fs::File::open(path) else {
            return;
        };
        let mut rd = BufReader::new(file);
        let limit = (*budget).min(MAX_FILE_READ);
        let mut read = 0u64;
        let mut seen = Seen::default();
        let mut buf: Vec<u8> = Vec::new();
        let mut shapes: HashMap<String, (usize, Vec<(String, usize)>)> = HashMap::new();
        let mut blobs: HashMap<String, BlobInfo> = HashMap::new();
        let mut first_req: Option<(String, Vec<String>)> = None;
        loop {
            buf.clear();
            let step = read_line_capped(&mut rd, &mut buf, MAX_LINE, limit - read);
            let (n, truncated) = match step {
                Ok(Some(x)) => x,
                _ => {
                    *budget = budget.saturating_sub(read);
                    return;
                }
            };
            read += n as u64;
            if truncated {
                continue; // a line this big is not one we need, and is never held whole in memory
            }
            let Ok(d) = serde_json::from_slice::<Value>(&buf) else {
                continue;
            };
            match d.get("type").and_then(Value::as_str) {
                Some("attachment") => {
                    if let Some(a) = d.get("attachment") {
                        collect(a, &mut seen);
                    }
                }
                Some("api-request-shape") => {
                    if let Some(h) = d.get("shapeHash").and_then(Value::as_str) {
                        shapes.insert(h.to_string(), shape_info(d.get("shape")));
                    }
                }
                Some("api-request-blob") => {
                    if let Some(h) = d.get("hash").and_then(Value::as_str) {
                        blobs.insert(h.to_string(), blob_info(d.get("message")));
                    }
                }
                Some("api-request") if first_req.is_none() => {
                    let h = d.get("shapeHash").and_then(Value::as_str);
                    let tail: Vec<String> = d
                        .get("tail")
                        .and_then(Value::as_array)
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .map(String::from)
                                .collect()
                        })
                        .unwrap_or_default();
                    if let Some(h) = h {
                        first_req = Some((h.to_string(), tail));
                    }
                }
                Some("assistant") => {
                    *budget = budget.saturating_sub(read);
                    let usage = d.pointer("/message/usage");
                    // A field that is there but not a plain non-negative integer
                    // (negative, float, string, null) makes the whole session unusable.
                    let mut bad = usage.is_none();
                    let mut g = |k: &str| match usage.and_then(|u| u.get(k)) {
                        None => 0,
                        Some(v) => v.as_u64().unwrap_or_else(|| {
                            bad = true;
                            0
                        }),
                    };
                    let total = g("input_tokens")
                        .saturating_add(g("cache_creation_input_tokens"))
                        .saturating_add(g("cache_read_input_tokens"));
                    if bad || total == 0 || total > MAX_PLAUSIBLE_TOTAL {
                        return; // no usage, or not a believable number: skip this session
                    }
                    if let Some((h, tail)) = &first_req {
                        measure_request(&mut seen, total, shapes.get(h), tail, &blobs);
                    }
                    self.totals.push(total);
                    // Sessions come newest first: a piece keeps the newest session that mentions it.
                    self.merged.merge_older(seen.clone());
                    self.recs.push(seen);
                    return;
                }
                _ => {}
            }
        }
    }

    /// What no switch removes, from the newest session whose request records were readable.
    /// Built-in tools seen in the requests with their measured tokens, biggest first.
    /// A tool that is denied today still shows because an older session carried it.
    pub fn builtin_tools(&self) -> Vec<(String, u64)> {
        let mut m: BTreeMap<String, u64> = BTreeMap::new();
        for r in &self.merged.reqs {
            for (n, _) in &r.builtin {
                if let Some(t) = r.tool_tokens(n) {
                    m.entry(n.clone()).or_insert(t);
                }
            }
        }
        let mut v: Vec<(String, u64)> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }

    /// The fixed part of the first request, from the newest session that has one.
    pub fn fixed(&self) -> Option<Fixed> {
        self.recs.iter().find_map(|r| r.fixed)
    }

    /// How many sessions the totals come from.
    pub fn sessions(&self) -> usize {
        self.totals.len()
    }

    /// Median of the first-request totals, each corrected to TODAY's setup: what the
    /// session had but is switched off now is taken out, what is on now but the
    /// session did not list is put in (only when the session has that kind of listing).
    pub fn now_tokens(&self, items: &[Item]) -> Option<u64> {
        if self.totals.is_empty() {
            return None;
        }
        let known = known_mcp(items);
        let mut adj: Vec<u64> = self
            .totals
            .iter()
            .zip(&self.recs)
            .map(|(total, rec)| {
                let mut t = *total as i128;
                for it in items.iter().filter(|i| !i.is_shadowed()) {
                    match (rec.tok(it.kind, &it.name, &known), it.enabled) {
                        (Some(tk), false) => t -= tk as i128,
                        (None, true) if rec.lists(it.kind) => t += it.est_tokens as i128,
                        _ => {}
                    }
                }
                t.clamp(0, u64::MAX as i128) as u64
            })
            .collect();
        adj.sort_unstable();
        let n = adj.len();
        Some(if n % 2 == 1 {
            adj[n / 2]
        } else {
            (adj[n / 2 - 1] + adj[n / 2]).div_ceil(2)
        })
    }

    /// Measured tokens of one piece, when the transcripts mention it.
    pub fn tokens_for(&self, kind: Kind, name: &str, known: &[String]) -> Option<u64> {
        self.merged.tok(kind, name, known)
    }

    /// The skill or agent names any session read has listed; empty for other kinds.
    pub fn listed_names(&self, kind: Kind) -> Vec<String> {
        match kind {
            Kind::Skill => self.merged.skills.keys().cloned().collect(),
            Kind::Agent => self.merged.agents.keys().cloned().collect(),
            _ => Vec::new(),
        }
    }

    /// Set the token estimate of each measured item, and say where it comes from.
    pub fn apply(&self, items: &mut [Item]) {
        let known = known_mcp(items);
        for it in items.iter_mut().filter(|i| !i.is_shadowed()) {
            if let Some(t) = self.tokens_for(it.kind, &it.name, &known) {
                it.est_tokens = t;
                it.est_source = "measured".into();
                let from_request = self.merged.req_tokens(it.kind, &it.name, &known).is_some();
                let measured = if from_request {
                    Some("measured from the real request: instructions + tool schemas")
                } else if it.kind == Kind::Mcp {
                    Some("measured: instructions and tool names only; full tool schemas are not in transcripts")
                } else {
                    None
                };
                if let Some(m) = measured {
                    // A row that cannot be switched keeps only its reason: that is what the
                    // message on the space key shows, and the `m` in the source column
                    // already says the figure is measured.
                    if !(it.controllable == "no" && it.note.is_some()) {
                        it.note = Some(m.to_string());
                    }
                }
            }
        }
    }
}

/// What a request is made of, taken from the transcript's own records.
struct BlobInfo {
    /// Whether this record is a system message.
    system: bool,
    /// System text before/outside every known header.
    env_chars: usize,
    /// Characters of the text that is not system text.
    other_chars: usize,
    /// Characters of each MCP instruction section, with its heading.
    sections: Vec<(String, usize)>,
    /// Server names found in the deferred tool list.
    deferred_servers: BTreeSet<String>,
    /// Characters of the skill listing.
    skills_chars: usize,
    /// Characters of the agent listing.
    agents_chars: usize,
    /// Characters of the deferred tool list.
    deferred_chars: usize,
    /// `- name: description` lines of the skill and agent listings.
    skill_lines: BTreeMap<String, usize>,
    /// Characters of each agent line, by agent name.
    agent_lines: BTreeMap<String, usize>,
}

/// Which known part of the system message a piece of text belongs to.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// MCP server instructions.
    Mcp,
    /// The skill listing.
    Skills,
    /// The agent listing.
    Agents,
    /// The deferred tool list.
    Deferred,
}

/// Headers that start a known part of the system message (at the start of a line).
const HEADERS: [(&str, Part); 4] = [
    ("# MCP Server Instructions", Part::Mcp),
    ("The following skills are available", Part::Skills),
    ("Available agent types for the Agent tool", Part::Agents),
    ("The following deferred tools", Part::Deferred),
];

/// Cut a system text into (part, text) at its known headers; the text before the
/// first header is returned separately. A part ends where the next header starts,
/// so the skills listing that follows the last MCP server is not charged to it.
fn split_system(t: &str) -> (usize, Vec<(Part, &str)>) {
    let mut cuts: Vec<(usize, Part)> = Vec::new();
    let mut pos = 0usize;
    for line in t.split_inclusive('\n') {
        for (h, part) in HEADERS {
            if line.starts_with(h) {
                cuts.push((pos, part));
            }
        }
        pos += line.len();
    }
    let head = cuts.first().map(|c| c.0).unwrap_or(t.len());
    let parts = cuts
        .iter()
        .enumerate()
        .map(|(i, (at, part))| {
            let end = cuts.get(i + 1).map(|c| c.0).unwrap_or(t.len());
            (*part, &t[*at..end])
        })
        .collect();
    (t[..head].chars().count(), parts)
}

/// The characters of a request's system text, and of each tool schema by name.
fn shape_info(shape: Option<&Value>) -> (usize, Vec<(String, usize)>) {
    let sys = shape
        .and_then(|s| s.get("system"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .map(|t| t.chars().count())
                .sum()
        })
        .unwrap_or(0);
    let tools = shape
        .and_then(|s| s.get("tools"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|t| {
                    let name = t
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    (name, t.to_string().chars().count())
                })
                .collect()
        })
        .unwrap_or_default();
    (sys, tools)
}

/// Sizes one recorded request message: system text by its known parts, other text as plain.
fn blob_info(msg: Option<&Value>) -> BlobInfo {
    let mut b = BlobInfo {
        system: msg.and_then(|m| m.get("role")).and_then(Value::as_str) == Some("system"),
        env_chars: 0,
        other_chars: 0,
        sections: Vec::new(),
        deferred_servers: BTreeSet::new(),
        skills_chars: 0,
        agents_chars: 0,
        deferred_chars: 0,
        skill_lines: BTreeMap::new(),
        agent_lines: BTreeMap::new(),
    };
    let texts: Vec<String> = match msg.and_then(|m| m.get("content")) {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.get("text").and_then(Value::as_str).map(String::from))
            .collect(),
        _ => vec![],
    };
    for t in texts {
        if !b.system {
            b.other_chars += t.chars().count();
            continue;
        }
        let (head, parts) = split_system(&t);
        b.env_chars += head;
        for (part, seg) in parts {
            let n = seg.chars().count();
            match part {
                Part::Mcp => {
                    for sec in seg.split("\n## ").skip(1) {
                        let name = sec.lines().next().unwrap_or("").trim();
                        b.sections.push((name.to_string(), sec.chars().count() + 4));
                    }
                }
                Part::Skills | Part::Agents => {
                    let (total, lines) = if part == Part::Skills {
                        (&mut b.skills_chars, &mut b.skill_lines)
                    } else {
                        (&mut b.agents_chars, &mut b.agent_lines)
                    };
                    *total += n;
                    for l in seg.lines() {
                        if let Some((name, _)) =
                            l.strip_prefix("- ").and_then(|r| r.split_once(": "))
                        {
                            *lines.entry(name.to_string()).or_default() += l.chars().count();
                        }
                    }
                }
                Part::Deferred => {
                    b.deferred_chars += n;
                    for w in seg.split(|c: char| c.is_whitespace() || c == ',') {
                        if let Some(r) = w.trim().strip_prefix("mcp__") {
                            if let Some(srv) = r.split("__").next() {
                                b.deferred_servers.insert(norm(srv));
                            }
                        }
                    }
                }
            }
        }
    }
    b
}

/// Split the first request into parts; the parts are scaled so they add up to the
/// real total (only the split inside the request assumes one chars/token ratio).
fn measure_request(
    seen: &mut Seen,
    total: u64,
    shape: Option<&(usize, Vec<(String, usize)>)>,
    tail: &[String],
    blobs: &HashMap<String, BlobInfo>,
) {
    let Some((sys, tools)) = shape else { return };
    let mut p = ReqParts {
        system_chars: *sys,
        tools: tools.clone(),
        ..Default::default()
    };
    for h in tail {
        if let Some(b) = blobs.get(h) {
            p.env_chars += b.env_chars;
            p.message_chars += b.other_chars;
            p.listed_chars += b.skills_chars + b.agents_chars + b.deferred_chars;
            for (k, v) in &b.skill_lines {
                seen.skills.entry(k.clone()).or_insert(*v);
            }
            for (k, v) in &b.agent_lines {
                seen.agents.entry(k.clone()).or_insert(*v);
            }
            p.sections.extend(b.sections.iter().cloned());
            p.deferred_servers
                .extend(b.deferred_servers.iter().cloned());
        }
    }
    let chars: usize = p.system_chars
        + p.tools.iter().map(|t| t.1).sum::<usize>()
        + p.env_chars
        + p.message_chars
        + p.listed_chars
        + p.sections.iter().map(|x| x.1).sum::<usize>();
    let ratio = chars as f64 / total as f64;
    if !(1.5..6.0).contains(&ratio) {
        return; // the records do not describe this request; keep the attachment method
    }
    let tk = |c: usize| (c as f64 / ratio).round() as u64;
    let mut builtin = 0usize;
    let mut mcp_tools: Vec<(String, usize)> = Vec::new();
    let mut builtin_tools: Vec<(String, usize)> = Vec::new();
    let mut extra_known = p.deferred_servers.clone();
    for (name, c) in &p.tools {
        match name.strip_prefix("mcp__") {
            Some(rest) => {
                if let Some(srv) = rest.split("__").next() {
                    extra_known.insert(norm(srv));
                }
                mcp_tools.push((norm(rest), *c));
            }
            None => {
                builtin += c;
                builtin_tools.push((name.clone(), *c));
            }
        }
    }
    // The attachment that announces MCP instructions names the servers exactly.
    extra_known.extend(seen.mcp_blocks.keys().map(|k| norm(k)));
    seen.reqs.push(ReqData {
        ratio,
        sections: p.sections.clone(),
        tools: mcp_tools,
        builtin: builtin_tools,
        extra_known,
    });
    seen.fixed = Some(Fixed {
        system: tk(p.system_chars),
        builtin_tools: tk(builtin),
        environment: tk(p.env_chars),
        messages: tk(p.message_chars),
        listed: tk(p.listed_chars),
    });
}

/// The names of the MCP servers and plugins in the item list.
fn known_mcp(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter(|i| matches!(i.kind, Kind::Mcp | Kind::Plugin))
        .map(|i| i.name.clone())
        .collect()
}

/// Read one line into `buf`, keeping at most `cap` bytes. Returns the bytes
/// consumed and whether the line was longer than `cap` (None at end of file).
fn read_line_capped<R: BufRead>(
    rd: &mut R,
    buf: &mut Vec<u8>,
    cap: usize,
    budget: u64,
) -> std::io::Result<Option<(usize, bool)>> {
    let (mut total, mut truncated) = (0usize, false);
    loop {
        if total as u64 >= budget {
            return Ok(None); // byte budget spent: stop reading this file
        }
        let avail = rd.fill_buf()?;
        if avail.is_empty() {
            return Ok(if total == 0 {
                None
            } else {
                Some((total, truncated))
            });
        }
        let (take, done) = match avail.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (avail.len(), false),
        };
        if buf.len() + take <= cap {
            buf.extend_from_slice(&avail[..take]);
        } else {
            truncated = true;
        }
        rd.consume(take);
        total += take;
        if done {
            return Ok(Some((total, truncated)));
        }
    }
}

/// Read one attachment record and add what it lists to the session's pieces.
fn collect(a: &Value, seen: &mut Seen) {
    let strs = |k: &str| -> Vec<&str> {
        a.get(k)
            .and_then(Value::as_array)
            .map(|v| v.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default()
    };
    match a.get("type").and_then(Value::as_str) {
        Some("mcp_instructions_delta") => {
            for (n, b) in strs("addedNames").into_iter().zip(strs("addedBlocks")) {
                *seen.mcp_blocks.entry(n.to_string()).or_default() += b.chars().count();
            }
        }
        Some("deferred_tools_delta") => {
            for n in strs("addedNames") {
                if n.starts_with("mcp__") {
                    seen.tools.insert(n.to_string());
                }
            }
        }
        Some("skill_listing") => {
            if let Some(c) = a.get("content").and_then(Value::as_str) {
                for l in c.lines() {
                    if let Some((name, _)) = l.strip_prefix("- ").and_then(|r| r.split_once(": ")) {
                        *seen.skills.entry(name.to_string()).or_default() += l.chars().count();
                    }
                }
            }
        }
        Some("agent_listing_delta") => {
            for l in strs("addedLines") {
                if let Some((name, _)) = l.strip_prefix("- ").and_then(|r| r.split_once(": ")) {
                    *seen.agents.entry(name.to_string()).or_default() += l.chars().count();
                }
            }
        }
        _ => {}
    }
}

/// The start-context tokens, and the share of each window they fill.
#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    /// The start-context tokens.
    pub tokens: u64,
    /// The percent of each window, keyed by the window size.
    pub pct: BTreeMap<String, f64>,
}

/// A snapshot of the tokens and their share of each window.
pub fn snapshot(tokens: u64, windows: &[u64]) -> Snapshot {
    let pct = windows
        .iter()
        .map(|w| {
            (
                w.to_string(),
                (tokens as f64 / *w as f64 * 1000.0).round() / 10.0,
            )
        })
        .collect();
    Snapshot { tokens, pct }
}

/// One item in the report: its kind, name, tokens and whether it is on.
#[derive(Clone, Debug, Serialize)]
pub struct Piece {
    /// Same spelling as `--enable KIND:NAME` (plugin, mcp, skill, agent, connector, desktop).
    pub kind: String,
    /// The item's name.
    pub name: String,
    /// Tokens the item adds, measured or estimated.
    pub tokens: u64,
    /// Where the token figure comes from: measured, frontmatter, research or unknown.
    pub source: String,
    /// Whether the item is on today.
    pub enabled: bool,
}

/// The start-context report: now, after the changes asked for, and each item.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    /// The start context now.
    pub now: Snapshot,
    /// "measured" (median of real first requests) or "model" (fixed + enabled pieces).
    pub method: String,
    /// How many sessions the figure is measured from.
    pub sessions: usize,
    /// The sessions came from other projects (not part of the JSON).
    #[serde(skip)]
    pub other_projects: bool,
    /// What no switch removes, when a transcript's request records were readable.
    #[serde(skip)]
    pub fixed: Option<Fixed>,
    /// The start context after the changes asked for, if any.
    pub after: Option<Snapshot>,
    /// Tokens the changes add (positive) or save (negative).
    pub delta: i64,
    /// Every item, biggest first.
    pub pieces: Vec<Piece>,
}

/// One change to try: switch an item on or off.
#[derive(Clone, Debug)]
pub struct WhatIf {
    /// The kind of item.
    pub kind: Kind,
    /// The item's name.
    pub name: String,
    /// True to switch the item on, false to switch it off.
    pub enable: bool,
}

/// Tokens gained (+) or saved (-) by these toggles, relative to the items' current state.
pub fn delta(items: &[Item], what: &[WhatIf]) -> Result<i64> {
    let mut d = 0i64;
    let mut seen: Vec<(Kind, &str, bool)> = Vec::new();
    for w in what {
        let key = (w.kind, w.name.as_str(), w.enable);
        if seen.contains(&(w.kind, w.name.as_str(), !w.enable)) {
            return Err(KitError::User(format!(
                "{}:{} is both enabled and disabled",
                w.kind.as_str(),
                w.name
            )));
        }
        if seen.contains(&key) {
            continue; // the same toggle given twice counts once
        }
        seen.push(key);
        // The copy Claude Code loads, not the shadowed one that costs 0.
        // Both copies may be off together (a deny rule or override works on the name): then
        // neither is marked, and the one in the winning scope is the one that would load.
        // Approximate when only the winner is off (a folder-keyed skill override): what
        // Claude Code loads then is not measured.
        let wins = match w.kind {
            Kind::Skill => "user",
            Kind::Agent => "project",
            _ => "",
        };
        let named = |i: &&Item| i.kind == w.kind && i.name == w.name;
        let it = items
            .iter()
            .find(|i| named(i) && !i.is_shadowed() && i.scope == wins)
            .or_else(|| items.iter().find(|i| named(i) && !i.is_shadowed()))
            .or_else(|| items.iter().find(named))
            .ok_or_else(|| KitError::User(format!("unknown {}: {}", w.kind.as_str(), w.name)))?;
        match (w.enable, it.enabled) {
            (true, false) => d += it.est_tokens as i64,
            (false, true) => d -= it.est_tokens as i64,
            _ => {}
        }
    }
    Ok(d)
}

/// The windows to report: the standard ones, plus the extra one when it is new.
pub fn windows_with(extra: Option<u64>) -> Vec<u64> {
    let mut w = WINDOWS.to_vec();
    if let Some(e) = extra {
        if e > 0 && !w.contains(&e) {
            w.push(e);
        }
    }
    w
}

/// Start-of-session context now, and after the what-if toggles.
pub fn baseline(items: &[Item], cal: &Calibration, desktop_app: bool) -> (u64, String) {
    match cal.now_tokens(items) {
        Some(m) => (m, "measured".into()),
        None => (
            FIXED_FALLBACK
                + items
                    .iter()
                    .filter(|i| i.enabled)
                    // The desktop-app tools only load when the desktop app is there.
                    .filter(|i| desktop_app || i.kind != Kind::Desktop)
                    .map(|i| i.est_tokens)
                    .sum::<u64>(),
            "model".into(),
        ),
    }
}

/// The Claude desktop app keeps its files here (macOS).
pub fn desktop_app_present(env: &Env) -> bool {
    env.home.join("Library/Application Support/Claude").is_dir()
}

/// Build the start-context report for this scope, with the what-if changes applied.
pub fn report(
    engine: &Engine,
    scope: Scope,
    what: &[WhatIf],
    extra_window: Option<u64>,
) -> Result<Report> {
    if engine.env.harness == crate::paths::Harness::Antigravity {
        return crate::antigravity::context_report(engine, scope, what, extra_window);
    }
    let cal = Calibration::load(&engine.env);
    let items = crate::items::load_with(engine, scope, &cal)?;
    let (now, method) = baseline(&items, &cal, desktop_app_present(&engine.env));
    let d = delta(&items, what)?;
    let w = windows_with(extra_window);
    let after = (!what.is_empty()).then(|| snapshot((now as i64 + d).max(0) as u64, &w));
    let mut pieces: Vec<Piece> = items
        .iter()
        .map(|i| Piece {
            kind: i.kind.as_str().to_string(),
            name: i.name.clone(),
            tokens: i.est_tokens,
            source: i.est_source.clone(),
            enabled: i.enabled,
        })
        .collect();
    pieces.sort_by(|a, b| b.tokens.cmp(&a.tokens).then(a.name.cmp(&b.name)));
    Ok(Report {
        now: snapshot(now, &w),
        method,
        sessions: cal.sessions(),
        other_projects: cal.other_projects,
        fixed: cal.fixed(),
        after,
        delta: d,
        pieces,
    })
}
