//! Shaping what the board answered: dropping empty fields and cutting long text.

use serde_json::Value;

/// Remove `null`, empty strings, empty arrays and empty objects, at any depth. `false` and `0`
/// stay: they say something.
pub fn compact(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut out = serde_json::Map::new();
            for (k, x) in m {
                let c = compact(x);
                if !is_empty(&c) {
                    out.insert(k.clone(), c);
                }
            }
            Value::Object(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(compact).filter(|x| !is_empty(x)).collect()),
        other => other.clone(),
    }
}

/// Whether a value is null, an empty string, an empty array or an empty object.
fn is_empty(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
        _ => false,
    }
}

/// Text from the board made safe for a terminal: control characters (escape sequences, NUL,
/// bell...) are dropped; newlines and tabs stay.
pub fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}

/// At most `n` characters, with a marker that says how much was left out.
pub fn cut(s: &str, n: usize) -> String {
    let total = s.chars().count();
    if total <= n {
        return s.to_string();
    }
    let head: String = s.chars().take(n).collect();
    format!("{head} [+{} more characters, use --full]", total - n)
}

/// The first line of a text, cut.
pub fn first_line(s: &str, n: usize) -> String {
    let line = s
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let total = line.chars().count();
    if total <= n {
        line.to_string()
    } else {
        let head: String = line.chars().take(n).collect();
        format!("{head}...")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn compact_drops_empties_but_keeps_false_and_zero() {
        let v = json!({"a":null,"b":"","c":[],"d":{},"e":false,"f":0,"g":[{"x":null},{"y":1}],"h":{"i":{}}});
        assert_eq!(compact(&v), json!({"e":false,"f":0,"g":[{"y":1}]}));
    }

    #[test]
    fn clean_drops_escape_sequences_but_keeps_text_and_newlines() {
        assert_eq!(clean("a\u{1b}[31mb\u{0}c\nd\te\u{7f}"), "a[31mbc\nd\te");
    }

    #[test]
    fn cut_says_how_much_is_left() {
        assert_eq!(cut("abc", 5), "abc");
        assert_eq!(cut("abcdef", 3), "abc [+3 more characters, use --full]");
        assert_eq!(cut("đđđđ", 2), "đđ [+2 more characters, use --full]");
    }
}
