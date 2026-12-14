//! Replace things that look like secrets before any text goes to a model.
//!
//! This is a safety net that works on the *shape of a string* (an API key, a JWT, a private key
//! block), not on what the user means. Nothing here decides what a lesson is.
pub const MASK: &str = "[REDACTED]";

fn is_tok(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '+' | '=')
}

fn secretish(tok: &str) -> bool {
    let t = tok.trim_matches(|c: char| !is_tok(c));
    let n = t.len();
    let lower = |p: &str| t.starts_with(p);
    if lower("sk-") && n >= 20 {
        return true;
    }
    for p in ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"] {
        if lower(p) && n >= 24 {
            return true;
        }
    }
    if lower("github_pat_") && n >= 30 {
        return true;
    }
    if t.starts_with("AKIA")
        && n == 20
        && t.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return true;
    }
    if t.starts_with("AIza") && n >= 35 {
        return true;
    }
    if (lower("xoxb-") || lower("xoxp-") || lower("xoxa-") || lower("xoxs-")) && n >= 20 {
        return true;
    }
    // a JWT: three base64url parts, the first starting with eyJ
    if t.starts_with("eyJ") {
        let parts: Vec<&str> = t.split('.').collect();
        if parts.len() == 3 && parts.iter().all(|p| p.len() >= 8) {
            return true;
        }
    }
    false
}

/// Replace secret-shaped text. Returns the new text and how many things were replaced.
pub fn redact(text: &str) -> (String, usize) {
    let mut count = 0usize;
    // 1. private key blocks (possibly several lines)
    let mut out = String::with_capacity(text.len());
    let mut in_key = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t.contains("-----BEGIN") && t.contains("PRIVATE KEY-----") {
            in_key = !t.contains("-----END");
            out.push_str(MASK);
            if line.ends_with('\n') {
                out.push('\n');
            }
            count += 1;
            continue;
        }
        if in_key {
            if t.contains("-----END") {
                in_key = false;
            }
            if line.ends_with('\n') {
                out.push('\n');
            }
            continue;
        }
        out.push_str(line);
    }
    // 2. word by word
    let mut res = String::with_capacity(out.len());
    let mut word = String::new();
    let mut prev_bearer = false;
    let flush = |word: &mut String, res: &mut String, count: &mut usize, prev_bearer: &mut bool| {
        if word.is_empty() {
            return;
        }
        let bearer_value = *prev_bearer && word.len() >= 16 && word.chars().all(|c| is_tok(c));
        if secretish(word) || bearer_value {
            res.push_str(MASK);
            *count += 1;
        } else {
            res.push_str(word);
        }
        *prev_bearer = word.eq_ignore_ascii_case("bearer");
        word.clear();
    };
    for c in out.chars() {
        if c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '(' | ')' | '<' | '>' | ',' | ';') {
            flush(&mut word, &mut res, &mut count, &mut prev_bearer);
            res.push(c);
        } else {
            word.push(c);
        }
    }
    flush(&mut word, &mut res, &mut count, &mut prev_bearer);
    (res, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_token_shapes_are_masked() {
        let jwt = ["eyJhbGciOiJIUzI1NiJ9", "eyJzdWIiOiIxMjM0NTY3ODkwIn0", "dozjgNryP4J3jVmNHl0w5N"].join(".");
        let jwt = jwt.as_str();
        for secret in [
            "sk-ant-api03-abcdefghijklmnopqrstuvwxyz",
            "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            "AKIAABCDEFGHIJKLMNOP",
            jwt,
            "xoxb-123456789012-abcdefghijkl",
        ] {
            let (t, n) = redact(&format!("the key is {secret} ok"));
            assert_eq!(n, 1, "{secret}");
            assert!(!t.contains(secret), "{t}");
            assert!(t.contains(MASK));
        }
    }

    #[test]
    fn bearer_values_and_private_keys_are_masked() {
        let (t, n) = redact("Authorization: Bearer abcdef0123456789abcdef");
        assert_eq!(n, 1);
        assert!(!t.contains("abcdef0123456789abcdef"));
        let (t, n) = redact(
            "x\n-----BEGIN RSA PRIVATE KEY-----\nMIIB\nzzzz\n-----END RSA PRIVATE KEY-----\ny\n",
        );
        assert_eq!(n, 1);
        assert!(!t.contains("MIIB") && t.starts_with("x\n") && t.trim_end().ends_with('y'));
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        let s = "Đừng đổi tên file, chỉ sửa nội dung. The sk is short: sk-1. ghp_ is a prefix. Do not rename.";
        let (t, n) = redact(s);
        assert_eq!(n, 0);
        assert_eq!(t, s);
    }
}
