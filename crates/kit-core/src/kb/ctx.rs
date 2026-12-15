//! What every command shares: the board, who is writing, and helpers for texts and projects.

use super::args::Args;
use super::client::{ToolOutput, Transport};
use super::meta::{answer_text, read_all};
use crate::error::{KitError, Result};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::io::Read;

/// A project on the board: its id, its ticket prefix (such as KAK) and its name.
#[derive(Debug, Clone)]
pub struct Project {
    /// The board's id for the project, as sent in requests.
    pub id: String,
    /// The ticket prefix, such as KAK, so that tickets read KAK-1.
    pub prefix: String,
    /// The project's name on the board.
    pub name: String,
}

/// Everything one command needs: the board connection and a cache of the projects.
pub struct Cx<'a> {
    /// The board connection that every tool call goes through.
    pub t: &'a dyn Transport,
    /// Projects read once, so later lookups in the same command do not call the board.
    projects: RefCell<Option<Vec<Project>>>,
}

impl<'a> Cx<'a> {
    /// A context for one command, with no projects read yet.
    pub fn new(t: &'a dyn Transport) -> Cx<'a> {
        Cx {
            t,
            projects: RefCell::new(None),
        }
    }

    /// Call a tool; a tool error becomes exit 2 or 3.
    pub fn call(&self, tool: &str, args: Value) -> Result<String> {
        let out: ToolOutput = self.t.call(tool, &args)?;
        answer_text(out)
    }

    /// Call a tool and read its answer as JSON.
    pub fn call_json(&self, tool: &str, args: Value) -> Result<Value> {
        let text = self.call(tool, args)?;
        serde_json::from_str(&text).map_err(|_| {
            KitError::Io(format!(
                "the board's answer was not JSON: {}",
                super::render::cut(&text, 120)
            ))
        })
    }

    /// All projects on the board, read once and then kept for this command.
    pub fn projects(&self) -> Result<Vec<Project>> {
        if let Some(p) = self.projects.borrow().as_ref() {
            return Ok(p.clone());
        }
        let v = self.call_json("get_projects", json!({}))?;
        let list: Vec<Project> = v
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        Some(Project {
                            id: p.get("id")?.as_str()?.to_string(),
                            prefix: p
                                .get("prefix")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                            name: p
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        *self.projects.borrow_mut() = Some(list.clone());
        Ok(list)
    }

    /// A project by prefix (any case), id or exact name. With no word: the only project, or the
    /// one named by `KB_PROJECT`.
    pub fn project(&self, word: Option<&str>) -> Result<Project> {
        let all = self.projects()?;
        let want = word
            .map(|w| w.trim().to_string())
            .or_else(|| std::env::var("KB_PROJECT").ok().filter(|s| !s.is_empty()));
        match want {
            Some(w) => all
                .iter()
                .find(|p| p.prefix.eq_ignore_ascii_case(&w) || p.id == w || p.name == w)
                .cloned()
                .ok_or_else(|| {
                    KitError::User(format!(
                        "no project {w:?}; the board has: {}",
                        all.iter()
                            .map(|p| p.prefix.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                }),
            None if all.len() == 1 => Ok(all[0].clone()),
            None => Err(KitError::User(format!(
                "which project? name it (the board has: {}) or set KB_PROJECT",
                all.iter()
                    .map(|p| p.prefix.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }
}

/// A ticket key as the board writes it: trimmed, upper case, `PREFIX-N`.
pub fn key(word: Option<&String>) -> Result<String> {
    let w = word.ok_or_else(|| KitError::User("which ticket? give its key, e.g. KAK-6".into()))?;
    let k = w.trim().to_ascii_uppercase();
    let ok = k.split_once('-').is_some_and(|(p, n)| {
        !p.is_empty()
            && p.chars().all(|c| c.is_ascii_alphanumeric())
            && !n.is_empty()
            && n.chars().all(|c| c.is_ascii_digit())
    });
    if ok {
        Ok(k)
    } else {
        Err(KitError::User(format!(
            "{w:?} is not a ticket key like KAK-6"
        )))
    }
}

/// The texts of a command: the words after the verb, or the content of `--file F`, or standard
/// input when the only word is `-`. A text is never split.
pub fn texts(a: &Args, from: usize, stdin: &mut dyn Read) -> Result<Vec<String>> {
    if let Some(f) = a.get("file") {
        if a.pos.len() > from {
            return Err(KitError::User(
                "give the text in the command or --file F, not both (the file would replace the text)".into(),
            ));
        }
        let s = std::fs::read_to_string(f)
            .map_err(|e| KitError::User(format!("cannot read {f}: {e}")))?;
        return Ok(vec![s.trim_end_matches('\n').to_string()]);
    }
    let words: Vec<String> = a.pos.iter().skip(from).cloned().collect();
    if words.len() == 1 && words[0] == "-" {
        return Ok(vec![read_all(stdin)?.trim_end_matches('\n').to_string()]);
    }
    Ok(words)
}

/// The single text a command needs, from its words, --file or standard input.
pub fn one_text(a: &Args, from: usize, what: &str, stdin: &mut dyn Read) -> Result<String> {
    let mut t = texts(a, from, stdin)?;
    match t.len() {
        1 => Ok(t.remove(0)),
        0 => Err(KitError::User(format!(
            "{what} needs its text (or --file F, or - for standard input)"
        ))),
        _ => Err(KitError::User(format!(
            "{what} takes one text: put it in quotes (\"...\"), or use --file F"
        ))),
    }
}

/// The text of an item, trimmed and lower-cased, to tell whether the same text is already there.
pub fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
