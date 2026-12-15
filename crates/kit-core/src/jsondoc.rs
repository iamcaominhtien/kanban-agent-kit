//! JSON files read and written with their layout kept, and helpers to reach values.
use crate::error::{KitError, Result};
use serde::Serialize;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Largest JSON file Doc::load accepts, in bytes (100 MiB); a bigger one is refused.
pub const MAX_BYTES: u64 = 100 * 1024 * 1024;

/// How JSON lines are indented: with spaces, a tab, or not at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Indent {
    /// Indent with this many spaces per level.
    Spaces(usize),
    /// Indent with one tab per level.
    Tab,
    /// No line breaks and no indentation.
    Compact,
}

/// Layout of a JSON file: its indentation and whether it ends with a newline.
#[derive(Clone, Copy, Debug)]
pub struct Fmt {
    /// Indent unit: spaces per level, one tab per level, or compact with no line breaks.
    pub indent: Indent,
    /// True when the text ends with one final newline after the closing brace.
    pub newline: bool,
}

impl Fmt {
    /// Two spaces per level with a final newline, for a new file.
    pub const DEFAULT: Fmt = Fmt {
        indent: Indent::Spaces(2),
        newline: true,
    };
}

/// Serialize a value as JSON text in the given layout.
pub fn render(v: &Value, fmt: Fmt) -> String {
    let mut out = match fmt.indent {
        Indent::Compact => serde_json::to_string(v).expect("serialize"),
        other => {
            let unit: Vec<u8> = match other {
                Indent::Tab => vec![b'\t'],
                Indent::Spaces(n) => vec![b' '; n],
                Indent::Compact => unreachable!(),
            };
            let mut buf = Vec::new();
            let f = serde_json::ser::PrettyFormatter::with_indent(&unit);
            let mut ser = serde_json::Serializer::with_formatter(&mut buf, f);
            v.serialize(&mut ser).expect("serialize");
            String::from_utf8(buf).expect("utf8")
        }
    };
    if fmt.newline {
        out.push('\n');
    }
    out
}

/// Work out the layout of existing JSON text from its indentation.
fn detect_fmt(s: &str) -> Fmt {
    let newline = s.ends_with('\n');
    let body = s.trim_end_matches('\n');
    if !body.contains('\n') {
        return Fmt {
            indent: Indent::Compact,
            newline,
        };
    }
    for line in body.lines().skip(1) {
        let t = line.trim_start_matches([' ', '\t']);
        if t.is_empty() {
            continue;
        }
        let ws = &line[..line.len() - t.len()];
        if ws.starts_with('\t') {
            return Fmt {
                indent: Indent::Tab,
                newline,
            };
        }
        if !ws.is_empty() {
            return Fmt {
                indent: Indent::Spaces(ws.len()),
                newline,
            };
        }
    }
    Fmt {
        indent: Indent::Spaces(2),
        newline,
    }
}

/// A JSON file loaded as an ordered value tree, remembering the exact text it
/// came from so a write can be compared, backed up and diffed.
pub struct Doc {
    /// The path as given to `Doc::load`; may be a symlink (writes go to `write_path`).
    pub path: PathBuf,
    /// Real file behind a symlink; writes go here so the link stays a link.
    pub write_path: PathBuf,
    /// The file text as it was read; None when there was no file.
    pub orig: Option<String>,
    /// The value as it was read, to compare the edits with and patch from.
    orig_value: Value,
    /// The current value; edits change it, then `finish` writes the difference.
    pub value: Value,
    /// Layout found in the file by `detect_fmt` on load, or `Fmt::DEFAULT` for a new or empty file.
    pub fmt: Fmt,
    /// Whether a backup copy is kept before the file is replaced.
    pub backup: bool,
    /// Remove the file when it ends up as an empty object (the kit created it).
    pub delete_if_empty: bool,
    /// Whether a failed surgical edit may rewrite the whole file in a uniform style.
    reformat: bool,
}

impl Doc {
    /// Read a JSON file into a `Doc`, or start an empty one when the file is missing.
    pub fn load(path: &Path, backup: bool, reformat: bool) -> Result<Doc> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Doc {
                    path: path.to_path_buf(),
                    write_path: path.to_path_buf(),
                    orig: None,
                    orig_value: Value::Object(Map::new()),
                    value: Value::Object(Map::new()),
                    fmt: Fmt::DEFAULT,
                    backup,
                    delete_if_empty: false,
                    reformat,
                })
            }
            Err(e) => return Err(KitError::io(path, e)),
            Ok(_) => {}
        }
        let real = fs::canonicalize(path).map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                let target = fs::read_link(path)
                    .map(|t| t.display().to_string())
                    .unwrap_or_default();
                KitError::User(format!(
                    "{} is a symlink to {target}, which does not exist; create the target or remove the link",
                    path.display()
                ))
            } else {
                KitError::io(path, e)
            }
        })?;
        let md = fs::metadata(&real).map_err(|e| KitError::io(path, e))?;
        if !md.is_file() {
            return Err(KitError::User(format!(
                "{}: not a regular file",
                path.display()
            )));
        }
        if md.len() > MAX_BYTES {
            return Err(KitError::User(format!(
                "{}: file too large ({} bytes, limit {})",
                path.display(),
                md.len(),
                MAX_BYTES
            )));
        }
        let s = fs::read_to_string(&real).map_err(|e| {
            if e.kind() == std::io::ErrorKind::InvalidData {
                KitError::User(format!(
                    "{}: not valid UTF-8; nothing was written",
                    path.display()
                ))
            } else {
                KitError::io(path, e)
            }
        })?;
        // A UTF-8 byte order mark is kept byte for byte: parsing and patching see the text
        // after it, and `finish` puts it back.
        let body = s.strip_prefix('\u{feff}').unwrap_or(&s);
        if body.trim().is_empty() {
            return Ok(Doc {
                path: path.to_path_buf(),
                write_path: real,
                orig: Some(s),
                orig_value: Value::Object(Map::new()),
                value: Value::Object(Map::new()),
                fmt: Fmt::DEFAULT,
                backup,
                delete_if_empty: false,
                reformat,
            });
        }
        let value: Value = serde_json::from_str(body)
            .map_err(|e| KitError::User(format!("{}: invalid JSON: {}", path.display(), e)))?;
        if !value.is_object() {
            return Err(KitError::User(format!(
                "{}: top-level must be an object",
                path.display()
            )));
        }
        let fmt = detect_fmt(body);
        Ok(Doc {
            path: path.to_path_buf(),
            write_path: real,
            orig: Some(s),
            orig_value: value.clone(),
            value,
            fmt,
            backup,
            delete_if_empty: false,
            reformat,
        })
    }

    /// The new file text when this doc differs from what was loaded, else None.
    /// Edits are surgical (see patch.rs); with `reformat` a failed edit falls back
    /// to rewriting the whole file in the detected style.
    pub fn finish(&self) -> Result<Option<String>> {
        let empty = |v: &Value| v.as_object().map(|m| m.is_empty()).unwrap_or(false);
        match &self.orig {
            None => Ok(if empty(&self.value) {
                None
            } else {
                Some(render(&self.value, Fmt::DEFAULT))
            }),
            Some(o) if o.trim().is_empty() => Ok(if empty(&self.value) {
                None
            } else {
                Some(render(&self.value, Fmt::DEFAULT))
            }),
            Some(o) => {
                if self.value == self.orig_value {
                    return Ok(None);
                }
                let (bom, body) = match o.strip_prefix('\u{feff}') {
                    Some(rest) => ("\u{feff}", rest),
                    None => ("", o.as_str()),
                };
                match crate::patch::patch(body, &self.orig_value, &self.value, self.fmt) {
                    Ok(t) => {
                        // A file written with CRLF everywhere gets CRLF in the lines we add.
                        let crlf = body.contains("\r\n") && !body.replace("\r\n", "").contains('\n');
                        let t = if crlf {
                            t.replace("\r\n", "\n").replace('\n', "\r\n")
                        } else {
                            t
                        };
                        let t = format!("{bom}{t}");
                        Ok(if t == *o { None } else { Some(t) })
                    }
                    // A duplicate key is never "reformatted away": one of the two blocks would
                    // be dropped without the user knowing which.
                    Err(e) if self.reformat && !e.to_string().contains("duplicate key") => {
                        Ok(Some(render(&self.value, self.fmt)))
                    }
                    Err(e) => Err(KitError::User(format!(
                        "{}: cannot edit this file without reformatting it ({e}); nothing was written. Re-run with --reformat to rewrite it in a uniform style.",
                        self.path.display()
                    ))),
                }
            }
        }
    }
}

/// The value at a path of object keys, or None when one is missing.
pub fn get_path<'a>(v: &'a Value, p: &[&str]) -> Option<&'a Value> {
    let mut cur = v;
    for k in p {
        cur = cur.get(*k)?;
    }
    Some(cur)
}

/// Walk (creating objects) down to the object at `p`.
pub fn ensure_obj<'a>(v: &'a mut Value, p: &[&str]) -> Result<&'a mut Map<String, Value>> {
    let mut cur = v;
    for k in p {
        let m = cur
            .as_object_mut()
            .ok_or_else(|| KitError::User(format!("expected an object at {k:?}")))?;
        cur = m
            .entry((*k).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    cur.as_object_mut()
        .ok_or_else(|| KitError::User(format!("expected an object at {}", p.join("."))))
}

/// The array under `key` of the object at `p` (created when missing).
pub fn ensure_arr<'a>(v: &'a mut Value, p: &[&str], key: &str) -> Result<&'a mut Vec<Value>> {
    let obj = ensure_obj(v, p)?;
    let e = obj
        .entry(key.to_string())
        .or_insert_with(|| Value::Array(Vec::new()));
    e.as_array_mut()
        .ok_or_else(|| KitError::User(format!("expected an array at {key:?}")))
}

/// The strings of the array under `key` in the object at a path; empty when missing.
pub fn str_list(v: &Value, p: &[&str], key: &str) -> Vec<String> {
    get_path(v, p)
        .and_then(|o| o.get(key))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}
