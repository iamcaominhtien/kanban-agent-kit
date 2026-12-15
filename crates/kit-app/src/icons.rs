//! Icon and sticker names (the `aria-label` names of the boards) to their SVG files. The files
//! are embedded at compile time (`icons_table.rs`, generated from `assets/icons` and
//! `assets/stickers`); a test fails if a name used by a spec has no file.

pub use crate::icons_table::TABLE;

/// SVG bytes of an icon or sticker, or of one of its animated layers (`sun.rays`).
pub fn svg(name: &str) -> Option<&'static [u8]> {
    TABLE.iter().find(|(n, _)| *n == name).map(|(_, b)| *b)
}

/// The `uri` an `egui::Image` uses for the icon.
pub fn uri(name: &str) -> String {
    format!("bytes://icon-{name}.svg")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Every `icon "name"` of the 14 specs and every name of their "Icons and stickers used" lists.
    pub fn spec_icon_names() -> BTreeSet<String> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("design/spec");
        let mut names = BTreeSet::new();
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.file_name().unwrap().to_string_lossy().starts_with('_') {
                continue;
            }
            let text = std::fs::read_to_string(&p).unwrap();
            for line in text.lines() {
                if let Some(rest) = line.trim_start().strip_prefix("- icon \"") {
                    let n = rest.split('"').next().unwrap();
                    // "89 percent" is a label of the ring chart, not an icon
                    if !n.contains(' ') {
                        names.insert(n.to_string());
                    }
                }
            }
            if let Some(list) = text
                .split("## Icons and stickers used (aria-label names)")
                .nth(1)
            {
                for line in list.lines().skip(1) {
                    if line.starts_with("## ") {
                        break;
                    }
                    if let Some(n) = line.strip_prefix("- ") {
                        // "89 percent" is a label of the ring, not an icon
                        if n.chars().all(|c| c.is_ascii_lowercase() || c == '-') {
                            names.insert(n.to_string());
                        }
                    }
                }
            }
        }
        names
    }

    #[test]
    fn every_spec_icon_exists() {
        let names = spec_icon_names();
        assert!(
            names.len() >= 25,
            "found only {} icon names in the specs",
            names.len()
        );
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for n in &names {
            // the five stickers (sun, flame, bulb, flower, bolt) live in assets/stickers, next to icons
            let file = ["icons", "stickers"]
                .iter()
                .map(|d| root.join(d).join(format!("{n}.svg")))
                .find(|p| p.is_file());
            assert!(
                file.is_some(),
                "spec icon `{n}` has no SVG file in assets/icons or assets/stickers"
            );
            assert!(svg(n).is_some(), "spec icon `{n}` is not embedded");
        }
    }

    #[test]
    fn every_embedded_svg_parses() {
        for (n, b) in TABLE {
            let s = std::str::from_utf8(b).unwrap();
            assert!(s.contains("<svg"), "{n} is not an SVG");
        }
    }
}
