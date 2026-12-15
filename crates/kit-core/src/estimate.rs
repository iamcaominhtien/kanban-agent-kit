//! Token and character estimates for the files that make up the start context.
use std::fs;
use std::path::Path;

/// Characters per token, measured in KAK-5 (87,180 tokens / 277,121 chars).
pub const CHARS_PER_TOKEN: f64 = 3.18;

/// Estimated tokens for a count of characters, at CHARS_PER_TOKEN per token.
pub fn tokens(chars: usize) -> u64 {
    (chars as f64 / CHARS_PER_TOKEN).round() as u64
}

/// Characters of the line Claude Code lists in context for a skill or agent:
/// `- <name>: <description>`, taken from the YAML frontmatter. `fallback_name`
/// (the folder or file name) is used when `name:` is missing. 0 without a description.
/// The `name:` of a SKILL.md / agent .md frontmatter (Claude Code names the item by it).
pub fn frontmatter_name(path: &Path) -> Option<String> {
    let s = read_bounded(path, 64 * 1024).ok()?;
    let rest = s.strip_prefix("---\n")?;
    let end = rest.find("\n---")?;
    rest[..end]
        .lines()
        .find_map(|l| l.strip_prefix("name:"))
        .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
        .filter(|n| !n.is_empty())
}

/// Characters of the one-line listing Claude Code shows for a skill or agent, or 0.
pub fn listing_chars(path: &Path, fallback_name: &str) -> usize {
    let Ok(s) = read_bounded(path, 64 * 1024) else {
        return 0;
    };
    let Some(rest) = s.strip_prefix("---\n") else {
        return 0;
    };
    let Some(end) = rest.find("\n---") else {
        return 0;
    };
    let lines: Vec<&str> = rest[..end].lines().collect();
    let value = |key: &str| -> Option<String> {
        let i = lines.iter().position(|l| {
            l.strip_prefix(key)
                .map(|r| r.starts_with(':'))
                .unwrap_or(false)
        })?;
        let first = lines[i][key.len() + 1..].trim();
        if first == ">" || first == "|" || first == ">-" || first == "|-" {
            // block scalar: the indented lines that follow
            let body: Vec<&str> = lines[i + 1..]
                .iter()
                .take_while(|l| l.starts_with(' ') || l.starts_with('\t') || l.is_empty())
                .map(|l| l.trim())
                .collect();
            return Some(body.join(" ").trim().to_string());
        }
        Some(first.trim_matches(|c| c == '"' || c == '\'').to_string())
    };
    let Some(desc) = value("description") else {
        return 0;
    };
    let name = value("name")
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    format!("- {name}: {desc}").chars().count()
}

/// Read at most `max` bytes of a regular file (lossy UTF-8). Refuses FIFOs,
/// devices and anything that is not a plain file, so a hostile repo cannot hang or
/// exhaust memory by pointing a path at `/dev/zero` or a pipe.
pub fn read_bounded(path: &Path, max: u64) -> std::io::Result<String> {
    use std::io::Read;
    let md = fs::metadata(path)?;
    if !md.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut buf = Vec::new();
    fs::File::open(path)?.take(max).read_to_end(&mut buf)?;
    Ok(String::from_utf8_lossy(&buf).replace("\r\n", "\n"))
}
