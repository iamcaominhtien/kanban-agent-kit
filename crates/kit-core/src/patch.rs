//! Edit a JSON text surgically: only the parts whose value changed are rewritten,
//! every other byte (spacing, key order, number literals, escapes) is kept.
//! The result is re-parsed and compared with the intended value before use.
use crate::jsondoc::{Fmt, Indent};
use serde_json::{Map, Value};

struct Entry {
    key_start: usize,
    key_end: usize,
    node: Node,
}
enum Nk {
    Scalar,
    Arr(Vec<Node>),
    Obj(Vec<Entry>),
}
struct Node {
    start: usize,
    end: usize,
    kind: Nk,
}

struct P<'a> {
    b: &'a [u8],
    s: &'a str,
    i: usize,
}

type R<T> = std::result::Result<T, String>;

impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn string(&mut self) -> R<(usize, usize)> {
        let start = self.i;
        if self.b.get(self.i) != Some(&b'"') {
            return Err("expected string".into());
        }
        self.i += 1;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'\\' => self.i += 2,
                b'"' => {
                    self.i += 1;
                    return Ok((start, self.i));
                }
                _ => self.i += 1,
            }
        }
        Err("unterminated string".into())
    }
    fn value(&mut self) -> R<Node> {
        self.ws();
        let start = self.i;
        match self.b.get(self.i) {
            Some(b'{') => {
                self.i += 1;
                let mut entries = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Node {
                        start,
                        end: self.i,
                        kind: Nk::Obj(entries),
                    });
                }
                // Keys are compared decoded: `"hooks"` and `"hook\u0073"` are the same key.
                let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
                loop {
                    self.ws();
                    let (ks, ke) = self.string()?;
                    // Which of two equal keys a reader keeps differs between tools, so an edit
                    // could land on the wrong one: refuse.
                    let raw = String::from_utf8_lossy(&self.b[ks..ke]).into_owned();
                    let decoded = serde_json::from_str::<String>(&raw).unwrap_or(raw);
                    if !seen.insert(decoded) {
                        return Err("duplicate key".into());
                    }
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return Err("expected ':'".into());
                    }
                    self.i += 1;
                    let node = self.value()?;
                    entries.push(Entry {
                        key_start: ks,
                        key_end: ke,
                        node,
                    });
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            break;
                        }
                        _ => return Err("expected ',' or '}'".into()),
                    }
                }
                Ok(Node {
                    start,
                    end: self.i,
                    kind: Nk::Obj(entries),
                })
            }
            Some(b'[') => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Node {
                        start,
                        end: self.i,
                        kind: Nk::Arr(items),
                    });
                }
                loop {
                    items.push(self.value()?);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            break;
                        }
                        _ => return Err("expected ',' or ']'".into()),
                    }
                }
                Ok(Node {
                    start,
                    end: self.i,
                    kind: Nk::Arr(items),
                })
            }
            Some(b'"') => {
                let (s, e) = self.string()?;
                Ok(Node {
                    start: s,
                    end: e,
                    kind: Nk::Scalar,
                })
            }
            Some(_) => {
                while self.i < self.b.len()
                    && !matches!(
                        self.b[self.i],
                        b',' | b']' | b'}' | b' ' | b'\t' | b'\n' | b'\r'
                    )
                {
                    self.i += 1;
                }
                Ok(Node {
                    start,
                    end: self.i,
                    kind: Nk::Scalar,
                })
            }
            None => Err("unexpected end".into()),
        }
    }
}

struct Style {
    unit: String,
    compact: bool,
}

fn render_pretty(v: &Value, depth: usize, st: &Style) -> String {
    use serde::Serialize;
    let mut buf = Vec::new();
    let f = serde_json::ser::PrettyFormatter::with_indent(st.unit.as_bytes());
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, f);
    v.serialize(&mut ser).expect("serialize");
    let s = String::from_utf8(buf).expect("utf8");
    s.replace('\n', &format!("\n{}", st.unit.repeat(depth)))
}

/// Text for a value newly inserted into a container.
fn render_new(v: &Value, depth: usize, st: &Style, multiline_parent: bool) -> String {
    if st.compact || !multiline_parent || !(v.is_object() || v.is_array()) {
        serde_json::to_string(v).expect("serialize")
    } else {
        render_pretty(v, depth, st)
    }
}

struct Layout {
    lead: String,
    sep: String,
    trail: String,
    multiline: bool,
}

fn layout(src: &str, node: &Node, spans: &[(usize, usize)], depth: usize, st: &Style) -> Layout {
    if spans.is_empty() {
        if st.compact {
            return Layout {
                lead: String::new(),
                sep: ",".into(),
                trail: String::new(),
                multiline: false,
            };
        }
        let inner = format!("\n{}", st.unit.repeat(depth + 1));
        return Layout {
            sep: format!(",{inner}"),
            lead: inner,
            trail: format!("\n{}", st.unit.repeat(depth)),
            multiline: true,
        };
    }
    let lead = src[node.start + 1..spans[0].0].to_string();
    let trail = src[spans[spans.len() - 1].1..node.end - 1].to_string();
    let multiline =
        lead.contains('\n') || trail.contains('\n') || src[node.start..node.end].contains('\n');
    let sep = if spans.len() >= 2 {
        src[spans[0].1..spans[1].0].to_string()
    } else if lead.contains('\n') {
        format!(",{lead}")
    } else if st.compact {
        ",".into()
    } else {
        ", ".into()
    };
    Layout {
        lead,
        sep,
        trail,
        multiline,
    }
}

fn patch_node(
    src: &str,
    node: &Node,
    old: &Value,
    new: &Value,
    depth: usize,
    st: &Style,
) -> R<String> {
    if old == new {
        return Ok(src[node.start..node.end].to_string());
    }
    match (&node.kind, old, new) {
        (Nk::Obj(entries), Value::Object(om), Value::Object(nm)) => {
            if entries.len() == om.len() && om.keys().eq(nm.keys()) {
                let mut out = String::new();
                let mut pos = node.start;
                for (e, (k, nv)) in entries.iter().zip(nm.iter()) {
                    let ov = &om[k];
                    if ov != nv {
                        out.push_str(&src[pos..e.node.start]);
                        out.push_str(&patch_node(src, &e.node, ov, nv, depth + 1, st)?);
                        pos = e.node.end;
                    }
                }
                out.push_str(&src[pos..node.end]);
                return Ok(out);
            }
            rebuild_obj(src, node, entries, om, nm, depth, st)
        }
        (Nk::Arr(items), Value::Array(oa), Value::Array(na)) => {
            if items.len() == oa.len() && oa.len() == na.len() {
                let mut out = String::new();
                let mut pos = node.start;
                for ((it, ov), nv) in items.iter().zip(oa).zip(na) {
                    if ov != nv {
                        out.push_str(&src[pos..it.start]);
                        out.push_str(&patch_node(src, it, ov, nv, depth + 1, st)?);
                        pos = it.end;
                    }
                }
                out.push_str(&src[pos..node.end]);
                return Ok(out);
            }
            rebuild_arr(src, node, items, oa, na, depth, st)
        }
        _ => Ok(render_new(
            new,
            depth,
            st,
            src[node.start..node.end].contains('\n') || !st.compact,
        )),
    }
}

fn rebuild_obj(
    src: &str,
    node: &Node,
    entries: &[Entry],
    om: &Map<String, Value>,
    nm: &Map<String, Value>,
    depth: usize,
    st: &Style,
) -> R<String> {
    let spans: Vec<(usize, usize)> = entries.iter().map(|e| (e.key_start, e.node.end)).collect();
    let lay = layout(src, node, &spans, depth, st);
    let colon = entries
        .first()
        .map(|e| src[e.key_end..e.node.start].to_string())
        .unwrap_or_else(|| if st.compact { ":".into() } else { ": ".into() });
    let mut parts = Vec::new();
    // Position of each old key, found once (a linear search per key made big files quadratic).
    let old_pos: std::collections::HashMap<&String, usize> =
        om.keys().enumerate().map(|(i, k)| (k, i)).collect();
    for (k, nv) in nm {
        if let Some(&idx) = old_pos.get(k) {
            let e = entries
                .get(idx)
                .ok_or("key/entry mismatch (duplicate keys?)")?;
            let ov = &om[k];
            let child = patch_node(src, &e.node, ov, nv, depth + 1, st)?;
            parts.push(format!(
                "{}{}{}",
                &src[e.key_start..e.key_end],
                &src[e.key_end..e.node.start],
                child
            ));
        } else {
            parts.push(format!(
                "{}{}{}",
                serde_json::to_string(k).expect("key"),
                colon,
                render_new(nv, depth + 1, st, lay.multiline)
            ));
        }
    }
    if parts.is_empty() {
        return Ok("{}".into());
    }
    Ok(format!(
        "{{{}{}{}}}",
        lay.lead,
        parts.join(&lay.sep),
        lay.trail
    ))
}

fn rebuild_arr(
    src: &str,
    node: &Node,
    items: &[Node],
    oa: &[Value],
    na: &[Value],
    depth: usize,
    st: &Style,
) -> R<String> {
    let spans: Vec<(usize, usize)> = items.iter().map(|n| (n.start, n.end)).collect();
    let lay = layout(src, node, &spans, depth, st);
    let mut used = vec![false; oa.len()];
    let mut parts = Vec::new();
    for ne in na {
        let hit = (0..oa.len()).find(|&j| !used[j] && oa[j] == *ne);
        match hit {
            Some(j) => {
                used[j] = true;
                parts.push(src[items[j].start..items[j].end].to_string());
            }
            None => parts.push(render_new(ne, depth + 1, st, lay.multiline)),
        }
    }
    if parts.is_empty() {
        return Ok("[]".into());
    }
    Ok(format!(
        "[{}{}{}]",
        lay.lead,
        parts.join(&lay.sep),
        lay.trail
    ))
}

pub fn patch(src: &str, old: &Value, new: &Value, fmt: Fmt) -> R<String> {
    if old == new {
        return Ok(src.to_string());
    }
    let mut p = P {
        b: src.as_bytes(),
        s: src,
        i: 0,
    };
    let root = p.value()?;
    let _ = p.s;
    let st = Style {
        unit: match fmt.indent {
            Indent::Spaces(n) => " ".repeat(n),
            Indent::Tab => "\t".into(),
            Indent::Compact => String::new(),
        },
        compact: fmt.indent == Indent::Compact,
    };
    let text = patch_node(src, &root, old, new, 0, &st)?;
    let out = format!("{}{}{}", &src[..root.start], text, &src[root.end..]);
    let back: Value =
        serde_json::from_str(&out).map_err(|e| format!("edited text is not valid JSON: {e}"))?;
    if back != *new {
        return Err("edited text does not match the intended value".into());
    }
    Ok(out)
}
