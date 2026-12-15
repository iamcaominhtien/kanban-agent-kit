//! Replace things that look like secrets before any text goes to a model.
//!
//! This is a safety net that works on the *shape of a string* (an API key, a JWT, a private key
//! block), not on what the user means. Nothing here decides what a lesson is.
/// The text that replaces each secret.
pub const MASK: &str = "[REDACTED]";

/// Whether a character can be part of a token-like word.
fn is_tok(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '+' | '=')
}

/// Whether one word has the known shape of an API key, access token or JWT.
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
    for (p, min) in [
        ("sk_live_", 20usize),
        ("rk_live_", 20),
        ("glpat-", 20),
        ("npm_", 36),
        ("hf_", 30),
        ("ya29.", 30),
    ] {
        if lower(p) && n >= min {
            return true;
        }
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

/// The name in front of `=` says what the value is: a value of 8 or more characters after one of
/// these is masked even when the value itself has no known shape.
fn secret_name(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [
        "secret",
        "token",
        "password",
        "passwd",
        "api_key",
        "apikey",
        "api-key",
        "private_key",
        "access_key",
        "auth_key",
    ]
    .iter()
    .any(|k| n.contains(k))
}

/// One word, checked as a whole and piece by piece (`NAME=value`, `user:pass@host`,
/// `scheme://user:password@host`). Returns the word with the secret parts masked.
fn mask_word(word: &str, count: &mut usize) -> String {
    if secretish(word) {
        *count += 1;
        return MASK.to_string();
    }
    // credentials in a URL: scheme://user:password@host
    if let Some(i) = word.find("://") {
        let rest = &word[i + 3..];
        if let Some(at) = rest.find('@') {
            let userinfo = &rest[..at];
            if let Some(colon) = userinfo.find(':') {
                if rest[..at].find('/').is_none() && userinfo.len() > colon + 1 {
                    *count += 1;
                    return format!(
                        "{}://{}:{MASK}{}",
                        &word[..i],
                        &userinfo[..colon],
                        &rest[at..]
                    );
                }
            }
        }
    }
    // NAME=value and similar: look at each piece
    let seps = ['=', ':', '@'];
    if word.contains(seps) {
        let mut out = String::new();
        let mut piece = String::new();
        let mut name = String::new();
        let mut changed = false;
        for c in word.chars() {
            if seps.contains(&c) {
                if piece.is_empty() {
                    out.push(c);
                    continue;
                }
                out.push_str(&flush_piece(&mut piece, &mut changed, count, None));
                out.push(c);
                name = out
                    .trim_end_matches(seps)
                    .rsplit(|x| seps.contains(&x))
                    .next()
                    .unwrap_or("")
                    .to_string();
            } else {
                piece.push(c);
            }
        }
        let by_name = if name.is_empty() {
            None
        } else {
            Some(name.as_str())
        };
        out.push_str(&flush_piece(&mut piece, &mut changed, count, by_name));
        if changed {
            return out;
        }
    }
    word.to_string()
}

/// Masks a piece of a word that is secret-shaped, or a value after a secret-like name.
fn flush_piece(
    piece: &mut String,
    changed: &mut bool,
    count: &mut usize,
    name: Option<&str>,
) -> String {
    let p = std::mem::take(piece);
    if p.is_empty() {
        return p;
    }
    let by_name = name.is_some_and(|n| secret_name(n) && p.len() >= 8 && p.chars().all(is_tok));
    if secretish(&p) || by_name {
        *changed = true;
        *count += 1;
        MASK.to_string()
    } else {
        p
    }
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
        let bearer_value = *prev_bearer && word.len() >= 16 && word.chars().all(is_tok);
        if bearer_value {
            res.push_str(MASK);
            *count += 1;
        } else {
            res.push_str(&mask_word(word, count));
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
        let jwt = [
            "eyJhbGciOiJIUzI1NiJ9",
            "eyJzdWIiOiIxMjM0NTY3ODkwIn0",
            "dozjgNryP4J3jVmNHl0w5N",
        ]
        .join(".");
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
    fn secrets_after_a_name_or_inside_a_url_are_masked() {
        for (text, secret) in [
            (
                "export OPENAI_API_KEY=sk-proj-abcdefghijklmnopqrstuvwxyz0123",
                "sk-proj-abcdefghijklmnopqrstuvwxyz0123",
            ),
            (
                "token=ghp_abcdefghijklmnopqrstuvwxyz0123456789",
                "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
            ),
            (
                "aws_access_key_id=AKIAABCDEFGHIJKLMNOP",
                "AKIAABCDEFGHIJKLMNOP",
            ),
            (
                "AWS_SECRET_ACCESS_KEY=wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
                "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            ),
            (
                "db: postgres://admin:hunter2hunter2@db.example.com:5432/app",
                "hunter2hunter2",
            ),
            ("https://user:p4ssw0rd-long@example.com/x", "p4ssw0rd-long"),
            ("glpat-abcdefghijklmnopqrst", "glpat-abcdefghijklmnopqrst"),
        ] {
            let (t, n) = redact(text);
            assert!(n >= 1, "{text}");
            assert!(!t.contains(secret), "{text} -> {t}");
        }
        // built here so that no key-shaped literal sits in the source
        let stripe = format!("{}_{}_abcdefghijklmnopqrstuvwx", "sk", "live");
        let (t, n) = redact(&format!("key {stripe} and more"));
        assert!(n >= 1 && !t.contains(&stripe), "{t}");
        // names and urls without a secret stay as they are
        for ok in [
            "see https://example.com/path:80 and user@example.com",
            "ratio=0.5 and time 10:30",
            "token_count=12",
        ] {
            let (t, n) = redact(ok);
            assert_eq!((t.as_str(), n), (ok, 0), "{ok}");
        }
    }

    #[test]
    fn ordinary_text_is_left_alone() {
        let s = "Đừng đổi tên file, chỉ sửa nội dung. The sk is short: sk-1. ghp_ is a prefix. Do not rename.";
        let (t, n) = redact(s);
        assert_eq!(n, 0);
        assert_eq!(t, s);
    }
}
