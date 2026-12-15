//! Read and edit two fields (`model`, `disallowedTools`) in the YAML frontmatter of a Claude
//! Code subagent file, changing nothing else: every other byte stays (CRLF, a BOM, comments,
//! other fields, the body).
//!
//! The frontmatter is the text between a first line `---` and the next line `---`. A field
//! starts at a line `key:` in column 0 and runs over the lines that follow until the next such
//! line (indented lines, `- item` lines, blank lines). Format facts are from the Claude Code
//! sub-agents page: `tools` / `disallowedTools` take a comma-separated string or a YAML list,
//! `model` takes an alias, a full model id or `inherit`.
use crate::error::{KitError, Result};

/// A top-level key of the frontmatter, with the byte range of its lines.
#[derive(Debug, Clone)]
struct Field {
    /// The key, such as `model`.
    key: String,
    /// Byte range of the field's lines, from the start of its first line to the end of its last
    /// non-blank line (line break included).
    start: usize,
    /// Byte offset where the field's range ends (see `start`).
    end: usize,
    /// The text after `key:` on the first line.
    first: String,
}

/// The parsed frontmatter of a subagent file, with what is needed to edit it.
#[derive(Debug)]
pub struct Frontmatter {
    /// The line break the file uses: CRLF or LF.
    nl: &'static str,
    /// Start of the closing `---` line.
    close: usize,
    /// The top-level fields of the frontmatter, in file order.
    fields: Vec<Field>,
    /// Byte range of every line of the file, each with its line break.
    lines: Vec<(usize, usize)>,
}

/// An error with the reason, for a file or value that cannot be edited.
fn bad(why: &str) -> KitError {
    KitError::User(why.to_string())
}

/// The key of a line that starts a field, or None for any other line.
fn is_key_line(line: &str) -> Option<&str> {
    let first = line.chars().next()?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return None;
    }
    let colon = line.find(':')?;
    let key = &line[..colon];
    key.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        .then_some(key)
}

/// Reads the frontmatter of a subagent file into its fields and line ranges.
pub fn parse(text: &str) -> Result<Frontmatter> {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let off = text.len() - body.len();
    // line ranges including their breaks
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut pos = 0;
    for l in body.split_inclusive('\n') {
        lines.push((off + pos, off + pos + l.len()));
        pos += l.len();
    }
    let trim = |r: &(usize, usize)| text[r.0..r.1].trim_end_matches(['\n', '\r']).to_string();
    match lines.first() {
        Some(r) if trim(r) == "---" => {}
        _ => return Err(bad("the file does not start with a `---` frontmatter line")),
    }
    let nl = if text[lines[0].0..lines[0].1].ends_with("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let close_idx = lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, r)| trim(r) == "---")
        .map(|(i, _)| i)
        .ok_or_else(|| bad("the frontmatter is not closed: no second `---` line"))?;
    let mut fields: Vec<Field> = Vec::new();
    for cur in &lines[1..close_idx] {
        let line = trim(cur);
        if let Some(key) = is_key_line(&line) {
            if fields.iter().any(|f| f.key == key) {
                return Err(bad(&format!(
                    "the key `{key}` appears twice in the frontmatter"
                )));
            }
            let first = line[key.len() + 1..].to_string();
            fields.push(Field {
                key: key.to_string(),
                start: cur.0,
                end: cur.1,
                first,
            });
        } else if let Some(f) = fields.last_mut() {
            // a continuation line; blank lines and column-0 comments do not extend the field
            if !line.trim().is_empty() && !line.starts_with('#') {
                f.end = cur.1;
            }
        }
    }
    Ok(Frontmatter {
        nl,
        close: lines[close_idx].0,
        fields,
        lines,
    })
}

/// A value without its quotes and without a trailing comment.
fn unquote(v: &str) -> String {
    let v = v.trim();
    if v.starts_with('#') {
        return String::new(); // only a comment after the key
    }
    // a trailing ` # comment`, after the closing quote when the value is quoted
    let v = match v.chars().next() {
        Some(q @ ('"' | '\'')) => match v[1..].find(q) {
            Some(end) if v[end + 2..].trim().is_empty() || v[end + 2..].trim().starts_with('#') => {
                &v[..end + 2]
            }
            Some(_) => v,
            None => v,
        },
        _ => v.split(" #").next().unwrap_or(v).trim(),
    };
    let b = v.as_bytes();
    if b.len() >= 2 && (b[0] == b'"' || b[0] == b'\'') && b[b.len() - 1] == b[0] {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

impl Frontmatter {
    /// The value of `model`, if the field is there.
    /// The plain value of a top-level key (quotes and a trailing comment removed).
    pub fn value(&self, key: &str) -> Option<String> {
        self.fields
            .iter()
            .find(|f| f.key == key)
            .map(|f| unquote(&f.first))
            .filter(|v| !v.is_empty())
    }

    /// The `model` field's value, with quotes and comments removed, if it is set.
    pub fn model(&self, _text: &str) -> Option<String> {
        self.fields
            .iter()
            .find(|f| f.key == "model")
            .map(|f| unquote(&f.first))
            .filter(|v| !v.is_empty())
    }

    /// The tools listed in `disallowedTools` (comma string or YAML list), if the field is there.
    pub fn deny(&self, text: &str) -> Option<Vec<String>> {
        let f = self.fields.iter().find(|f| f.key == "disallowedTools")?;
        let first = unquote(&f.first);
        let mut out: Vec<String> = Vec::new();
        if first.starts_with('[') && first.ends_with(']') {
            out.extend(first[1..first.len() - 1].split(',').map(unquote));
        } else if !first.is_empty() {
            out.extend(first.split(',').map(unquote));
        } else {
            for l in text[f.start..f.end].lines().skip(1) {
                if let Some(item) = l.trim_start().strip_prefix("- ") {
                    out.push(unquote(item));
                }
            }
        }
        Some(out.into_iter().filter(|s| !s.is_empty()).collect())
    }

    /// The byte range of a field, from its first line to its last non-blank line.
    fn range_with_break(&self, f: &Field) -> (usize, usize) {
        (f.start, f.end)
    }

    /// The file text with `key` set to `value` (`None` removes the field).
    pub fn set(&self, text: &str, key: &str, value: Option<&str>) -> String {
        let existing = self.fields.iter().find(|f| f.key == key);
        let line = value.map(|v| format!("{key}: {v}{}", self.nl));
        match (existing, line) {
            (Some(f), Some(l)) => {
                let (a, b) = self.range_with_break(f);
                // keep the field's own line break style when it is the last line of the file
                format!("{}{}{}", &text[..a], l, &text[b..])
            }
            (Some(f), None) => {
                let (a, b) = self.range_with_break(f);
                format!("{}{}", &text[..a], &text[b..])
            }
            (None, Some(l)) => format!("{}{}{}", &text[..self.close], l, &text[self.close..]),
            (None, None) => text.to_string(),
        }
    }

    /// How many lines the file has, frontmatter and body together.
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

/// A model: an alias, a full id, or `inherit`. Letters, digits, `.`, `-`, `_` only.
pub fn check_model(m: &str) -> Result<()> {
    let ok = !m.is_empty()
        && m.len() <= 100
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if ok {
        Ok(())
    } else {
        Err(bad(&format!(
            "{m:?} is not a model: use an alias (haiku, sonnet, opus, fable), a full model id such as claude-opus-5-5, or `inherit` (agents only)"
        )))
    }
}

/// A plain tool name (`Edit`, `mcp__server__tool`); specifiers such as `Bash(git push *)` are refused
/// because the field is a comma-separated list.
pub fn check_tool(t: &str) -> Result<()> {
    let ok = !t.is_empty()
        && t.len() <= 100
        && t.starts_with(|c: char| c.is_ascii_alphabetic())
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '-'));
    if ok {
        Ok(())
    } else {
        Err(bad(&format!(
            "{t:?} is not a plain tool name (letters, digits, _ : -); `Bash(git push *)`-style rules cannot go in this list"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: &str = "---\nname: a\ndescription: >\n  folded model: x\n  text\nmodel: haiku # cheap\ndisallowedTools:\n  - Edit\n  - Write\n\ntools: Read\n---\nbody model: no\n";

    #[test]
    fn reads_values_in_every_shape() {
        let fm = parse(F).unwrap();
        assert_eq!(fm.model(F).as_deref(), Some("haiku"));
        assert_eq!(fm.deny(F).unwrap(), vec!["Edit", "Write"]);
        let g = "---\nname: a\ndisallowedTools: \"Edit\", 'Write'\nmodel: \"opus\"\n---\n";
        let fm = parse(g).unwrap();
        assert_eq!(fm.model(g).as_deref(), Some("opus"));
        assert_eq!(fm.deny(g).unwrap(), vec!["Edit", "Write"]);
    }

    #[test]
    fn set_replaces_only_that_field_and_keeps_every_other_byte() {
        let fm = parse(F).unwrap();
        let t = fm.set(F, "model", Some("opus"));
        assert_eq!(t, F.replace("model: haiku # cheap", "model: opus"));
        let t = fm.set(F, "disallowedTools", Some("Edit, Write, NotebookEdit"));
        assert!(t.contains("disallowedTools: Edit, Write, NotebookEdit\n\ntools: Read\n"));
        assert!(!t.contains("  - Edit"));
        let t = fm.set(F, "model", None);
        assert_eq!(t, F.replace("model: haiku # cheap\n", ""));
    }

    #[test]
    fn a_new_field_goes_just_before_the_closing_line() {
        let g = "---\r\nname: a\r\ndescription: d\r\n---\r\nbody\r\n";
        let fm = parse(g).unwrap();
        assert_eq!(
            fm.set(g, "model", Some("haiku")),
            "---\r\nname: a\r\ndescription: d\r\nmodel: haiku\r\n---\r\nbody\r\n"
        );
        let b = "\u{feff}---\nname: a\n---\nx";
        assert_eq!(
            parse(b).unwrap().set(b, "model", Some("sonnet")),
            "\u{feff}---\nname: a\nmodel: sonnet\n---\nx"
        );
    }

    #[test]
    fn refuses_files_it_cannot_edit_safely() {
        for t in [
            "",
            "no frontmatter\n",
            "---\nname: a\n",
            "---\nmodel: a\nmodel: b\n---\n",
            "\n---\nname: a\n---\n",
        ] {
            assert!(parse(t).is_err(), "{t:?}");
        }
    }

    #[test]
    fn the_body_and_a_dashes_line_inside_it_are_never_touched() {
        let g = "---\nname: a\n---\ntext\n---\nmodel: x\n---\n";
        let fm = parse(g).unwrap();
        assert_eq!(fm.model(g), None);
        assert_eq!(
            fm.set(g, "model", Some("haiku")),
            "---\nname: a\nmodel: haiku\n---\ntext\n---\nmodel: x\n---\n"
        );
    }

    #[test]
    fn checks() {
        for ok in ["haiku", "claude-opus-5-5", "inherit", "gpt-4.1_x"] {
            assert!(check_model(ok).is_ok(), "{ok}");
        }
        for bad in ["", "a b", "x\ny", &"m".repeat(101), "haiku\nname: x"] {
            assert!(check_model(bad).is_err(), "{bad:?}");
        }
        assert!(check_tool("Edit").is_ok() && check_tool("mcp__a__b").is_ok());
        for bad in ["Bash(git push *)", "a,b", "", "1x", "a b"] {
            assert!(check_tool(bad).is_err(), "{bad:?}");
        }
    }
}
