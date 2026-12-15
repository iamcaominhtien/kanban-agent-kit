//! Design tokens of the boards (`design/spec/_shared.md`, the `:root` block), as named constants.
//! A test reads `_shared.md` and checks that every hex colour here appears there and that every
//! border width, radius, shadow offset and spacing of the stylesheet is a constant of this file.

use egui::{Color32, FontFamily, FontId, Stroke};

/// "#RRGGBB" or "#RRGGBBAA" to a colour, at compile time.
pub const fn hex(s: &str) -> Color32 {
    const fn nib(b: u8) -> u8 {
        match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            b'A'..=b'F' => b - b'A' + 10,
            _ => panic!("not a hex digit"),
        }
    }
    let b = s.as_bytes();
    if b.len() == 9 {
        Color32::from_rgba_unmultiplied_const(
            nib(b[1]) * 16 + nib(b[2]),
            nib(b[3]) * 16 + nib(b[4]),
            nib(b[5]) * 16 + nib(b[6]),
            nib(b[7]) * 16 + nib(b[8]),
        )
    } else {
        Color32::from_rgb(
            nib(b[1]) * 16 + nib(b[2]),
            nib(b[3]) * 16 + nib(b[4]),
            nib(b[5]) * 16 + nib(b[6]),
        )
    }
}

pub const BG_CANVAS: Color32 = hex("#FFF9F0");
pub const BG_SURFACE: Color32 = hex("#FFFDF8");
pub const BG_MUTED: Color32 = hex("#F3ECE0");
pub const INK: Color32 = hex("#1C1917");
pub const INK_SECONDARY: Color32 = hex("#4A443F");
pub const LAVENDER: Color32 = hex("#8B72FF");
pub const LAVENDER_SOFT: Color32 = hex("#E9E4FF");
pub const CORAL: Color32 = hex("#FF7A59");
pub const CORAL_SOFT: Color32 = hex("#FFE4DC");
pub const MINT: Color32 = hex("#5CE1B8");
pub const MINT_SOFT: Color32 = hex("#DCF9EF");
pub const BUTTER: Color32 = hex("#FFD86B");
pub const BUTTER_SOFT: Color32 = hex("#FFF3CC");
pub const BLUSH: Color32 = hex("#FF9EC2");
pub const BLUSH_SOFT: Color32 = hex("#FFE6F0");
pub const SCRIM: Color32 = hex("#1C191780");

pub const INFO: Color32 = LAVENDER;
pub const INFO_SOFT: Color32 = LAVENDER_SOFT;
pub const SUCCESS: Color32 = MINT;
pub const SUCCESS_SOFT: Color32 = MINT_SOFT;
pub const WARNING: Color32 = BUTTER;
pub const WARNING_SOFT: Color32 = BUTTER_SOFT;
pub const DANGER: Color32 = CORAL;
pub const DANGER_SOFT: Color32 = CORAL_SOFT;
pub const FOCUS_RING: Color32 = LAVENDER;

// the three border widths of the stylesheet (Chrome snaps 1.5 to 1 and 2.5 to 2 in the board
// pictures; the authored values are these)
pub const BORDER_THIN: f32 = 1.5;
pub const BORDER_BASE: f32 = 2.0;
pub const BORDER_THICK: f32 = 2.5;

pub const RADIUS_SM: f32 = 8.0;
pub const RADIUS_MD: f32 = 12.0;
pub const RADIUS_LG: f32 = 16.0;
pub const RADIUS_PILL: f32 = 9999.0;

pub const SHADOW_SM: f32 = 2.0;
pub const SHADOW_MD: f32 = 4.0;
pub const SHADOW_LG: f32 = 6.0;
/// `.nb:hover` lifts the shadow to 5 and moves the box by (-1, -1); `.nb:active` pushes it to 0
/// and moves the box by (+4, +4).
pub const SHADOW_HOVER: f32 = 5.0;
pub const SHADOW_PRESSED: f32 = 0.0;
pub const HOVER_SHIFT: f32 = -1.0;
pub const PRESS_SHIFT: f32 = 4.0;
/// `transition: ... 90ms`
pub const PRESS_SECONDS: f32 = 0.09;

pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_5: f32 = 20.0;
pub const SPACE_6: f32 = 24.0;
pub const SPACE_8: f32 = 32.0;
pub const SPACE_10: f32 = 40.0;
pub const SPACE_12: f32 = 48.0;

pub const TOPBAR_H: f32 = 60.0;
pub const SIDEBAR_W: f32 = 232.0;
pub const SIDEBAR_W_COLLAPSED: f32 = 72.0;
pub const PANEL_W: f32 = 320.0;
pub const GAP_BENTO: f32 = 16.0;
pub const TITLEBAR_SAFE: f32 = 32.0;

/// The board frame is 1440 x 810 CSS px.
pub const FRAME_W: f32 = 1440.0;
pub const FRAME_H: f32 = 810.0;

/// Fonts: one `FontFamily::Name` per weight (see `fonts.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Display500,
    Display600,
    Display700,
    Sans400,
    Sans500,
    Sans600,
    Sans700,
    Mono500,
}

impl Face {
    pub const ALL: [Face; 8] = [
        Face::Display500,
        Face::Display600,
        Face::Display700,
        Face::Sans400,
        Face::Sans500,
        Face::Sans600,
        Face::Sans700,
        Face::Mono500,
    ];

    pub fn family_name(self) -> &'static str {
        match self {
            Face::Display500 => "space-grotesk-500",
            Face::Display600 => "space-grotesk-600",
            Face::Display700 => "space-grotesk-700",
            Face::Sans400 => "be-vietnam-pro-400",
            Face::Sans500 => "be-vietnam-pro-500",
            Face::Sans600 => "be-vietnam-pro-600",
            Face::Sans700 => "be-vietnam-pro-700",
            Face::Mono500 => "jetbrains-mono-500",
        }
    }

    pub fn family(self) -> FontFamily {
        FontFamily::Name(self.family_name().into())
    }

    /// The name the boards use (`rects.json` "font").
    pub fn css_family(self) -> &'static str {
        match self {
            Face::Display500 | Face::Display600 | Face::Display700 => "Space Grotesk",
            Face::Mono500 => "JetBrains Mono",
            _ => "Be Vietnam Pro",
        }
    }

    pub fn weight(self) -> u16 {
        match self {
            Face::Display500 | Face::Sans500 | Face::Mono500 => 500,
            Face::Display600 | Face::Sans600 => 600,
            Face::Display700 | Face::Sans700 => 700,
            Face::Sans400 => 400,
        }
    }
}

/// A type style of the stylesheet: font, size and line height in CSS px, letter spacing in em.
#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub face: Face,
    pub size: f32,
    pub line: f32,
    pub spacing_em: f32,
    pub upper: bool,
}

impl TextStyle {
    const fn new(face: Face, size: f32, line: f32) -> Self {
        Self {
            face,
            size,
            line,
            spacing_em: 0.0,
            upper: false,
        }
    }
    const fn spaced(mut self, em: f32) -> Self {
        self.spacing_em = em;
        self
    }
    const fn upper(mut self) -> Self {
        self.upper = true;
        self
    }
    pub fn font_id(&self) -> FontId {
        FontId::new(self.size, self.face.family())
    }
}

pub const T_DISPLAY: TextStyle = TextStyle::new(Face::Display700, 44.0, 48.0).spaced(-0.02);
pub const T_H1: TextStyle = TextStyle::new(Face::Display700, 32.0, 38.0).spaced(-0.01);
pub const T_H2: TextStyle = TextStyle::new(Face::Display700, 24.0, 30.0);
pub const T_H3: TextStyle = TextStyle::new(Face::Display600, 18.0, 24.0);
pub const T_BODY: TextStyle = TextStyle::new(Face::Sans400, 15.0, 24.0);
pub const T_BODY_SM: TextStyle = TextStyle::new(Face::Sans400, 13.0, 20.0);
pub const T_LABEL: TextStyle = TextStyle::new(Face::Sans600, 12.0, 16.0).spaced(0.02);
pub const T_MONO: TextStyle = TextStyle::new(Face::Mono500, 13.0, 20.0);
/// `.h`: the page title, drawn in capitals.
pub const T_PAGE_TITLE: TextStyle = TextStyle::new(Face::Display700, 34.0, 38.0)
    .spaced(-0.01)
    .upper();
pub const T_BIG: TextStyle = TextStyle::new(Face::Display700, 40.0, 44.0).spaced(-0.02);
pub const T_NUM: TextStyle = TextStyle::new(Face::Display700, 30.0, 34.0).spaced(-0.01);
pub const T_NAV: TextStyle = TextStyle::new(Face::Sans600, 14.0, 20.0);
pub const T_BTN: TextStyle = TextStyle::new(Face::Sans600, 14.0, 20.0);
pub const T_KBD: TextStyle = TextStyle::new(Face::Mono500, 11.0, 16.0);
pub const T_PILL: TextStyle = TextStyle::new(Face::Sans600, 12.0, 16.0);
pub const T_CHIP: TextStyle = TextStyle::new(Face::Sans500, 13.0, 20.0);
pub const T_INPUT: TextStyle = TextStyle::new(Face::Sans400, 14.0, 20.0);
pub const T_TH: TextStyle = TextStyle::new(Face::Sans600, 14.0, 20.0);
pub const T_TD: TextStyle = TextStyle::new(Face::Sans400, 14.0, 20.0);
pub const T_SEG: TextStyle = TextStyle::new(Face::Sans600, 13.0, 18.0);
pub const T_TITLEBAR: TextStyle = TextStyle::new(Face::Sans600, 13.0, 20.0);

pub fn ink_stroke(width: f32) -> Stroke {
    Stroke::new(width, INK)
}

/// A colour as the board's `rects.json` writes it: "rgb(r, g, b)".
pub fn css_rgb(c: Color32) -> String {
    format!("rgb({}, {}, {})", c.r(), c.g(), c.b())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    fn read(rel: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)).unwrap()
    }

    /// Every `#RRGGBB` / `#RRGGBBAA` (as 6 or 8 hex digits) in a text, upper-cased.
    fn hexes(text: &str) -> BTreeSet<String> {
        let b = text.as_bytes();
        let mut out = BTreeSet::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'#' {
                let digits = b[i + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .count();
                if digits == 6 || digits == 8 {
                    out.insert(text[i..i + 1 + digits].to_uppercase());
                }
                i += 1 + digits;
            } else {
                i += 1;
            }
        }
        out
    }

    #[test]
    fn every_hex_colour_of_theme_rs_appears_in_the_board_stylesheet() {
        let theme = read("src/theme.rs");
        // the part before this test module
        let code = theme.split("#[cfg(test)]").next().unwrap();
        let css = hexes(&read("design/spec/_shared.md"));
        let used: BTreeSet<String> = hexes(code).into_iter().filter(|h| h.len() >= 7).collect();
        assert!(
            used.len() >= 16,
            "found only {} colours in theme.rs",
            used.len()
        );
        for h in used {
            assert!(
                css.contains(&h),
                "{h} of theme.rs is not in design/spec/_shared.md"
            );
        }
    }

    /// `--name:value` pairs of the `:root` block, for names starting with the given prefixes.
    fn root_vars(prefixes: &[&str]) -> Vec<(String, String)> {
        let css = read("design/spec/_shared.md");
        let root = css
            .split(":root{")
            .nth(1)
            .unwrap()
            .split('}')
            .next()
            .unwrap()
            .to_string();
        let mut out = Vec::new();
        for decl in root.split(';') {
            for part in decl.split_whitespace() {
                if let Some((n, v)) = part.strip_prefix("--").and_then(|p| p.split_once(':')) {
                    if prefixes.iter().any(|p| n.starts_with(p)) {
                        out.push((n.to_string(), v.to_string()));
                    }
                }
            }
        }
        out
    }

    /// `pub const NAME: f32 = value;` lines of theme.rs.
    fn f32_consts() -> Vec<(String, f32)> {
        read("src/theme.rs")
            .lines()
            .filter_map(|l| {
                let l = l.trim().strip_prefix("pub const ")?;
                let (name, rest) = l.split_once(": f32 = ")?;
                Some((name.to_string(), rest.trim_end_matches(';').parse().ok()?))
            })
            .collect()
    }

    fn px(v: &str) -> f32 {
        v.trim_end_matches("px").parse().unwrap()
    }

    #[test]
    fn every_border_width_radius_shadow_offset_and_spacing_of_the_stylesheet_is_a_named_constant() {
        let consts = f32_consts();
        let vars = root_vars(&[
            "border-",
            "radius-",
            "space-",
            "shadow-",
            "topbar-",
            "sidebar-",
            "panel-",
            "gap-",
            "titlebar-",
        ]);
        assert!(vars.len() >= 24, "read only {} variables", vars.len());
        for (name, value) in vars {
            let const_name = name.replace("-safe", "").replace('-', "_").to_uppercase();
            let const_name = if name == "titlebar-safe" {
                "TITLEBAR_SAFE".to_string()
            } else {
                const_name
            };
            if name.starts_with("shadow-") {
                // "2px 2px 0 var(--ink)": the offset is the constant
                let offset: f32 = px(value.split_whitespace().next().unwrap());
                let got = consts
                    .iter()
                    .find(|(n, _)| *n == const_name)
                    .unwrap_or_else(|| panic!("no constant {const_name} for --{name}"));
                assert_eq!(got.1, offset, "{const_name}");
                continue;
            }
            let want = if value == "9999px" {
                9999.0
            } else {
                px(&value)
            };
            let got = consts
                .iter()
                .find(|(n, _)| *n == const_name)
                .unwrap_or_else(|| panic!("no constant {const_name} for --{name}"));
            assert_eq!(got.1, want, "{const_name} = --{name}");
        }
    }

    #[test]
    fn hover_and_press_values_come_from_the_nb_rules() {
        let css = read("design/spec/_shared.md");
        assert!(css.contains(&format!(
            "box-shadow:{0}px {0}px 0 var(--ink)",
            super::SHADOW_HOVER
        )));
        assert!(css.contains(&format!("translate({0}px,{0}px)", super::HOVER_SHIFT)));
        assert!(css.contains(&format!("translate({0}px,{0}px)", super::PRESS_SHIFT)));
    }

    #[test]
    fn type_styles_match_the_stylesheet_recipes() {
        let css = read("design/spec/_shared.md");
        for (needle, s) in [
            (".t-h1{font:700 32px/38px", super::T_H1),
            (".t-h2{font:700 24px/30px", super::T_H2),
            (".t-h3{font:600 18px/24px", super::T_H3),
            (".t-body{font:400 15px/24px", super::T_BODY),
            (".t-label{font:600 12px/16px", super::T_LABEL),
            (".h{font:700 34px/38px", super::T_PAGE_TITLE),
            (".num{font:700 30px/34px", super::T_NUM),
            (".big{font:700 40px/44px", super::T_BIG),
            (".t-display{font:700 44px/48px", super::T_DISPLAY),
        ] {
            assert!(css.contains(needle), "{needle} missing from the stylesheet");
            assert!(
                needle.contains(&format!("{} {}px/{}px", s.face.weight(), s.size, s.line)),
                "{needle}"
            );
        }
        let upper = super::T_PAGE_TITLE.upper;
        assert!(upper);
    }
}
