//! Checks the names of items before they go into JSON or permission rules.
use crate::changes::Kind;
use crate::error::{KitError, Result};

/// Names end up as JSON string values or inside permission rules, never in
/// file paths. Still reject anything that could break a rule or look like a path.
pub fn validate(kind: Kind, name: &str) -> Result<()> {
    let bad = |why: &str| Err(KitError::User(format!("invalid name {name:?}: {why}")));
    if name.is_empty() {
        return bad("empty");
    }
    if name.chars().count() > 200 {
        return bad("longer than 200 characters");
    }
    if name.chars().any(|c| c.is_control()) {
        return bad("contains a control character");
    }
    if name.trim() != name {
        return bad("leading or trailing space");
    }
    match kind {
        Kind::Mcp | Kind::Connector => Ok(()),
        _ => {
            let ok = name.chars().all(|c| {
                c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | ':' | '@' | '-' | '+')
            });
            if !ok {
                return bad("only letters, digits and . _ : @ - + are allowed");
            }
            if name.contains("..") {
                return bad("contains '..'");
            }
            Ok(())
        }
    }
}
