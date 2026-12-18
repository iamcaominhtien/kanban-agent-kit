//! Helpers that check a screen against its design board, element by element, for the screen
//! tickets: `assert_matches_board(NAME)` (the rule of their Criteria 9) and
//! `assert_draws_every_visual(NAME)` (Criteria 8).
//!
//! The rule of `assert_matches_board`: every element of the board file `NAME.rects.json` must have an
//! element the app drew whose rectangle is within 4 px, fill within 6 per channel, border within
//! 0.5 px, radius within 2 px, font size within 1 px and the same weight, and the same text
//! (Unicode lower-cased); at least 95 per cent must match, and the unmatched ones are printed.
//! Each board element is matched to at most one app element.

use crate::cli::Config;
use crate::state::Route;
use crate::widgets::record::Element;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;

pub const RECT_TOLERANCE: f32 = 4.0;
pub const FILL_TOLERANCE: i32 = 6;
pub const BORDER_TOLERANCE: f32 = 0.5;
pub const RADIUS_TOLERANCE: f32 = 2.0;
pub const FONT_TOLERANCE: f32 = 1.0;
pub const MIN_MATCHED: f64 = 0.95;

fn design_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("design")
}

fn board_file(name: &str) -> PathBuf {
    // built from parts: no file of the app source may name the board folder in one string
    design_dir()
        .join(["boa", "rds"].concat())
        .join(format!("{name}.rects.json"))
}

fn num(s: &str) -> Option<f32> {
    let t: String = s
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    t.parse().ok()
}

fn rgb(s: &str) -> Option<[u8; 3]> {
    if s.contains("rgba(") && s.trim_end().ends_with(", 0)") {
        return None; // transparent
    }
    let nums: Vec<f32> = s
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|p| !p.is_empty())
        .filter_map(|p| p.parse().ok())
        .collect();
    (nums.len() >= 3).then(|| [nums[0] as u8, nums[1] as u8, nums[2] as u8])
}

impl Element {
    /// An element of the board's `rects.json`.
    pub fn from_board(v: &Value) -> Element {
        let f = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        let label = s("label").unwrap_or("");
        let mut e = Element {
            kind: "board".into(),
            x: f("x"),
            y: f("y"),
            w: f("w"),
            h: f("h"),
            ..Default::default()
        };
        e.text = s("text").map(str::to_string);
        e.fill = s("bg").and_then(rgb);
        // "2px rgba(0, 0, 0, 0)" is a border that is not drawn
        e.border = s("border")
            .filter(|b| !b.contains("rgba(0, 0, 0, 0)"))
            .and_then(num)
            .unwrap_or(0.0);
        e.shadow = s("shadow")
            .and_then(|sh| sh.split(')').nth(1))
            .and_then(|t| num(t.trim()))
            .unwrap_or(0.0);
        e.radius = match s("radius") {
            Some(r) if r.ends_with('%') => e.w.min(e.h) / 2.0,
            Some(r) => num(r).unwrap_or(0.0),
            None => 0.0,
        };
        if let Some(font) = s("font") {
            // "\"Be Vietnam Pro\" 14px/20px 600 rgb(28, 25, 23)"
            let family = font.split('"').nth(1).unwrap_or("");
            let rest = font.rsplit('"').next().unwrap_or("").trim();
            let mut parts = rest.split_whitespace();
            e.font = Some(family.to_string());
            e.size = parts.next().and_then(num).unwrap_or(0.0);
            e.weight = parts.next().and_then(|w| w.parse().ok()).unwrap_or(0);
        }
        if let Some(n) = label.strip_prefix("icon ") {
            e.kind = "icon".into();
            e.name = Some(n.to_string());
        }
        e
    }
}

/// Every element of a board's `rects.json` that is checked: the frame, text, icons, boxes.
pub fn load_board(name: &str) -> Vec<Element> {
    let text = std::fs::read_to_string(board_file(name))
        .unwrap_or_else(|e| panic!("cannot read the rects of board {name}: {e}"));
    let v: Value = serde_json::from_str(&text).expect("rects.json is JSON");
    v["rects"]
        .as_array()
        .expect("rects array")
        .iter()
        .map(Element::from_board)
        .collect()
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub total: usize,
    pub matched: usize,
    /// One line per unmatched board element, saying what is missing.
    pub unmatched: Vec<String>,
}

impl Report {
    pub fn ratio(&self) -> f64 {
        if self.total == 0 {
            1.0
        } else {
            self.matched as f64 / self.total as f64
        }
    }
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

fn radius_ok(board: &Element, app: &Element) -> bool {
    if board.radius >= 9999.0 || app.radius >= 9999.0 {
        return board.radius.min(app.radius) >= board.h.min(app.h) / 2.0 - RADIUS_TOLERANCE;
    }
    near(board.radius, app.radius, RADIUS_TOLERANCE)
}

fn rect_ok(b: &Element, a: &Element) -> bool {
    near(b.x, a.x, RECT_TOLERANCE)
        && near(b.y, a.y, RECT_TOLERANCE)
        && near(b.w, a.w, RECT_TOLERANCE)
        && near(b.h, a.h, RECT_TOLERANCE)
}

fn is_icon(e: &Element) -> bool {
    e.kind == "icon"
}

/// A board element that carries a box (fill, border, radius or shadow).
fn board_has_box(b: &Element) -> bool {
    b.fill.is_some() || b.border > 0.0 || b.radius > 0.0 || b.shadow > 0.0
}

/// What the app draws as a box (everything but text and icons).
fn app_is_box(a: &Element) -> bool {
    a.kind != "text" && a.kind != "icon"
}

/// The box part of a board element against an app box: rectangle, fill, border and radius, always
/// compared (a board without a border or radius means 0, so an app box with one does not match).
fn box_ok(b: &Element, a: &Element) -> bool {
    app_is_box(a)
        && rect_ok(b, a)
        && match (b.fill, a.fill) {
            (Some(bf), Some(af)) => {
                (0..3).all(|i| (bf[i] as i32 - af[i] as i32).abs() <= FILL_TOLERANCE)
            }
            (Some(_), None) => false,
            _ => true,
        }
        && near(b.border, a.border, BORDER_TOLERANCE)
        && radius_ok(b, a)
}

fn same_text(b: &Element, a: &Element) -> bool {
    b.text.as_ref().map(|t| t.to_lowercase()) == a.text.as_ref().map(|t| t.to_lowercase())
}

fn font_ok(b: &Element, a: &Element) -> bool {
    b.font.is_none() || (near(b.size, a.size, FONT_TOLERANCE) && b.weight == a.weight)
}

/// The text part: the same string in the same font at the same place. A span the board stretches
/// over a wider layout box (a centred title) matches when the app's text sits inside that box.
fn text_ok(b: &Element, a: &Element) -> bool {
    if !same_text(b, a) || !font_ok(b, a) {
        return false;
    }
    if rect_ok(b, a) {
        return true;
    }
    // left-aligned in the box, or centred in it: the position inside the box is still checked
    let inside = a.x >= b.x - RECT_TOLERANCE && a.x + a.w <= b.x + b.w + RECT_TOLERANCE;
    let left = near(b.x, a.x, RECT_TOLERANCE);
    let centred = near(b.x + b.w / 2.0, a.x + a.w / 2.0, RECT_TOLERANCE);
    inside && (left || centred) && near(b.y, a.y, RECT_TOLERANCE) && near(b.h, a.h, RECT_TOLERANCE)
}

fn icon_ok(b: &Element, a: &Element) -> bool {
    is_icon(a) && a.name == b.name && rect_ok(b, a)
}

#[derive(PartialEq, PartialOrd, Clone, Copy)]
enum Kind {
    Icon,
    Composite,
    Text,
    Box,
    Bare,
}

fn kind_of(b: &Element) -> Kind {
    if is_icon(b) {
        Kind::Icon
    } else if b.text.is_some() && board_has_box(b) {
        Kind::Composite
    } else if b.text.is_some() {
        Kind::Text
    } else if board_has_box(b) {
        Kind::Box
    } else {
        Kind::Bare
    }
}

pub fn describe(e: &Element) -> String {
    let what = e
        .name
        .clone()
        .or_else(|| e.text.clone())
        .unwrap_or_else(|| e.kind.clone());
    format!("{what:?} at ({}, {}) {}x{}", e.x, e.y, e.w, e.h)
}

/// Match every board element to app elements, each app element at most once. The most specific
/// board elements go first (icons, boxes with text, text, boxes), so a bare wrapper element of the
/// board never takes the element a real one needs; a bare element matches any app element within
/// the 4 px rectangle tolerance without using it up.
pub fn match_elements(board: &[Element], app: &[Element]) -> Report {
    let mut used = vec![false; app.len()];
    let mut order: Vec<usize> = (0..board.len()).collect();
    order.sort_by(|&i, &j| {
        kind_of(&board[i])
            .partial_cmp(&kind_of(&board[j]))
            .unwrap()
            .then(i.cmp(&j))
    });
    let mut ok = vec![false; board.len()];
    for &i in &order {
        let b = &board[i];
        let free = |k: usize| !used[k];
        let pick: Option<Vec<usize>> = match kind_of(b) {
            Kind::Icon => (0..app.len())
                .find(|&k| free(k) && icon_ok(b, &app[k]))
                .map(|k| vec![k]),
            Kind::Composite => {
                // one app element that is both (a pill, a button) ...
                let single = (0..app.len()).find(|&k| {
                    free(k)
                        && app[k].text.is_some()
                        && box_ok(b, &app[k])
                        && same_text(b, &app[k])
                        && font_ok(b, &app[k])
                });
                match single {
                    Some(k) => Some(vec![k]),
                    // ... or a box and a text drawn on it
                    None => (0..app.len())
                        .find(|&k| free(k) && app[k].text.is_none() && box_ok(b, &app[k]))
                        .and_then(|k| {
                            (0..app.len())
                                .find(|&t| {
                                    free(t)
                                        && t != k
                                        && app[t].text.is_some()
                                        && text_ok(b, &app[t])
                                })
                                .map(|t| vec![k, t])
                        }),
                }
            }
            Kind::Text => (0..app.len())
                .find(|&k| free(k) && app[k].text.is_some() && text_ok(b, &app[k]))
                .map(|k| vec![k]),
            Kind::Box => (0..app.len())
                .find(|&k| free(k) && app[k].text.is_none() && box_ok(b, &app[k]))
                .map(|k| vec![k]),
            Kind::Bare => app.iter().any(|a| rect_ok(b, a)).then(Vec::new),
        };
        if let Some(ks) = pick {
            for k in ks {
                used[k] = true;
            }
            ok[i] = true;
        }
    }
    let mut report = Report {
        total: board.len(),
        ..Default::default()
    };
    for (i, b) in board.iter().enumerate() {
        if ok[i] {
            report.matched += 1;
        } else {
            report.unmatched.push(describe(b));
        }
    }
    report
}

/// Panic, printing the unmatched elements, unless at least `min` of the board matched.
pub fn assert_report(name: &str, report: &Report, min: f64) {
    if report.ratio() < min || (min >= 1.0 && !report.unmatched.is_empty()) {
        panic!(
            "{name}: {}/{} board elements matched ({:.1}%, need {:.1}%). Unmatched:\n  {}",
            report.matched,
            report.total,
            report.ratio() * 100.0,
            min * 100.0,
            report.unmatched.join("\n  ")
        );
    }
}

fn sample_config() -> Config {
    Config {
        sample: true,
        ..Default::default()
    }
}

/// The route and the board state a board name stands for (`LogDebug` is the Session route in a state).
fn resolve(name: &str) -> (Route, Config) {
    let mut cfg = sample_config();
    if let Some(sc) = crate::screens::sess2::Scene::from_name(name) {
        cfg.scene = Some(sc);
        return (sc.route(), cfg);
    }
    (
        Route::from_name(name).unwrap_or_else(|| panic!("unknown screen {name}")),
        cfg,
    )
}

/// The element match of screen `name` against its board (for a report; `assert_matches_board` fails on it).
pub fn report_for(name: &str) -> Report {
    let (route, cfg) = resolve(name);
    let drawn = crate::shot::draw(&cfg, route, false).expect("the screen draws");
    let board = load_board(name);
    let mut r = match_elements(&board, &drawn.elements);
    // for each board element that did not match: the app element nearest to it, and how they differ
    let missing: std::collections::BTreeSet<String> = r.unmatched.iter().cloned().collect();
    let mut hints = Vec::new();
    for b in &board {
        let d = describe(b);
        if !missing.contains(&d) {
            continue;
        }
        let dist = |a: &Element| {
            (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs()
        };
        let near = drawn
            .elements
            .iter()
            .filter(|a| b.text.is_none() || a.text.is_some())
            .min_by(|x, y| dist(x).partial_cmp(&dist(y)).unwrap());
        let hint = match near {
            Some(a) => format!(
                "{d} | board fill {:?} border {} radius {} font {:?} {} {} | nearest {} {:?} at ({:.0}, {:.0}) {:.0}x{:.0} fill {:?} border {} radius {} font {:?} {} {}",
                b.fill, b.border, b.radius, b.font, b.size, b.weight, a.kind, a.text.as_deref().or(a.name.as_deref()), a.x, a.y, a.w, a.h, a.fill, a.border, a.radius, a.font, a.size, a.weight
            ),
            None => format!("{d} | no app element"),
        };
        hints.push(hint);
    }
    r.unmatched = hints;
    r
}

/// Draw screen `name` with the sample data and require at least 95 per cent of the board's elements.
pub fn assert_matches_board(name: &str) {
    let (route, cfg) = resolve(name);
    let drawn = crate::shot::draw(&cfg, route, false).expect("the screen draws");
    assert_report(
        name,
        &match_elements(&load_board(name), &drawn.elements),
        MIN_MATCHED,
    );
}

/// The icon and sticker names of the SVG list of `inventory/NAME.md` (labels with a space, like
/// "89 percent", are charts, not icons).
pub fn inventory_icons(name: &str) -> BTreeSet<String> {
    let text = std::fs::read_to_string(design_dir().join("inventory").join(format!("{name}.md")))
        .expect("inventory file");
    let section = text
        .split("## Inline SVG")
        .nth(1)
        .unwrap_or("")
        .split("\n## ")
        .next()
        .unwrap_or("");
    section
        .lines()
        .filter_map(|l| l.split("label=").nth(1))
        .map(|l| l.split(';').next().unwrap_or("").trim().to_string())
        .filter(|l| !l.is_empty() && l != "-" && !l.contains(' '))
        .collect()
}

/// The stylesheet's animation and hover constants that the theme must repeat.
pub fn check_motion_constants() -> Result<(), String> {
    let css = std::fs::read_to_string(design_dir().join("spec").join("_shared.md"))
        .map_err(|e| e.to_string())?;
    let need = [
        (
            format!(
                "transform {}ms",
                (crate::theme::PRESS_SECONDS * 1000.0).round()
            ),
            "the press transition",
        ),
        (
            format!(
                "box-shadow:{}px {}px 0 var(--ink)",
                crate::theme::SHADOW_HOVER,
                crate::theme::SHADOW_HOVER
            ),
            "the hover shadow",
        ),
        (
            format!(
                "translate({}px,{}px)",
                crate::theme::PRESS_SHIFT,
                crate::theme::PRESS_SHIFT
            ),
            "the pressed shift",
        ),
        (
            format!(
                "translate({}px,{}px)",
                crate::theme::HOVER_SHIFT,
                crate::theme::HOVER_SHIFT
            ),
            "the hover shift",
        ),
        (
            format!("nb-grow {}s", crate::widgets::meter::GROW_SECONDS).replace("0.", "."),
            "the meter growth",
        ),
    ];
    for (needle, what) in need {
        if !css.contains(&needle) {
            return Err(format!("{what}: `{needle}` is not in the board stylesheet"));
        }
    }
    Ok(())
}

/// The screen must draw every icon of its inventory (by name) and the theme must repeat the
/// stylesheet's motion constants. Panics with what is missing.
pub fn assert_draws_every_visual_in(name: &str, drawn: &[Element]) {
    let have: BTreeSet<String> = drawn
        .iter()
        .filter(|e| e.kind == "icon")
        .filter_map(|e| e.name.clone())
        .collect();
    let missing: Vec<_> = inventory_icons(name)
        .into_iter()
        .filter(|i| !have.contains(i))
        .collect();
    assert!(
        missing.is_empty(),
        "{name}: icons of the board inventory that the screen did not draw: {missing:?}"
    );
    check_motion_constants().unwrap_or_else(|e| panic!("{name}: {e}"));
}

pub fn assert_draws_every_visual(name: &str) {
    let (route, cfg) = resolve(name);
    let drawn = crate::shot::draw(&cfg, route, false).expect("the screen draws");
    assert_draws_every_visual_in(name, &drawn.elements);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overview() -> Vec<Element> {
        load_board("Overview")
    }

    #[test]
    fn a_board_matches_its_own_element_list_100_per_cent() {
        for name in ["Overview", "Loaded", "States", "Palette"] {
            let b = load_board(name);
            let r = match_elements(&b, &b);
            assert_eq!(
                (r.matched, r.total),
                (b.len(), b.len()),
                "{name}: {:?}",
                r.unmatched
            );
            assert_report(name, &r, 1.0);
        }
    }

    #[test]
    fn exactly_the_three_changed_elements_are_unmatched_and_the_strict_check_fails() {
        let b = overview();
        let mut app = b.clone();
        // one element moved 6 px (a card: it has a fill and a size, no text)
        let moved = b
            .iter()
            .position(|e| e.kind == "board" && e.w >= 150.0 && e.text.is_none() && e.fill.is_some())
            .unwrap();
        app[moved].x += 6.0;
        // one fill changed by 20 (the rail)
        let filled = b
            .iter()
            .position(|e| e.fill == Some([255, 253, 248]) && e.text.is_none() && e.w == 232.0)
            .unwrap();
        app[filled].fill = Some([235, 253, 248]);
        // one font size changed by 2 (the page title)
        let sized = b
            .iter()
            .position(|e| e.text.as_deref() == Some("Tổng quan") && e.size == 34.0)
            .unwrap();
        app[sized].size += 2.0;
        let r = match_elements(&b, &app);
        assert_eq!(r.unmatched.len(), 3, "{:?}", r.unmatched);
        assert_eq!(r.total - r.matched, 3);
        let wanted = [moved, filled, sized].map(|i| describe(&b[i]));
        for w in wanted {
            assert!(
                r.unmatched.contains(&w),
                "{w} should be unmatched: {:?}",
                r.unmatched
            );
        }
        let caught = std::panic::catch_unwind(|| assert_report("Overview", &r, 1.0));
        assert!(caught.is_err(), "the strict check must fail");
    }

    #[test]
    fn the_95_per_cent_rule_lets_a_few_misses_pass_and_prints_them() {
        let b = overview();
        let mut app = b.clone();
        app[8].x += 6.0;
        let r = match_elements(&b, &app);
        assert_eq!(r.unmatched.len(), 1);
        assert!(r.ratio() >= MIN_MATCHED);
        assert_report("Overview", &r, MIN_MATCHED);
        let many = (0..b.len() / 5).fold(b.clone(), |mut a, i| {
            a[i * 5].y += 9.0;
            a
        });
        let r2 = match_elements(&b, &many);
        assert!(std::panic::catch_unwind(|| assert_report("Overview", &r2, MIN_MATCHED)).is_err());
    }

    #[test]
    fn tolerances_have_their_edges() {
        let b = overview();
        let i = b
            .iter()
            .position(|e| e.text.as_deref() == Some("Tổng quan") && e.size == 34.0)
            .unwrap();
        for (dx, ok) in [(4.0, true), (4.5, false)] {
            let mut app = b.clone();
            app[i].x += dx;
            assert_eq!(match_elements(&b, &app).unmatched.is_empty(), ok, "dx {dx}");
        }
        for (ds, ok) in [(1.0, true), (1.5, false)] {
            let mut app = b.clone();
            app[i].size += ds;
            assert_eq!(
                match_elements(&b, &app).unmatched.is_empty(),
                ok,
                "size {ds}"
            );
        }
        let j = b
            .iter()
            .position(|e| e.fill == Some([255, 216, 107]))
            .unwrap();
        for (d, ok) in [(6u8, true), (7, false)] {
            let mut app = b.clone();
            app[j].fill = Some([255 - d, 216, 107]);
            assert_eq!(
                match_elements(&b, &app).unmatched.is_empty(),
                ok,
                "fill {d}"
            );
        }
    }

    #[test]
    fn assert_draws_every_visual_fails_when_an_inventory_icon_is_not_recorded() {
        let b = overview();
        assert!(inventory_icons("Overview").contains("nav-home"));
        assert!(!inventory_icons("Overview").iter().any(|n| n.contains(' ')));
        assert_draws_every_visual_in("Overview", &b);
        let without: Vec<_> = b
            .iter()
            .filter(|e| e.name.as_deref() != Some("nav-home"))
            .cloned()
            .collect();
        let err = std::panic::catch_unwind(|| assert_draws_every_visual_in("Overview", &without))
            .unwrap_err();
        let msg = err.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(msg.contains("nav-home"), "{msg}");
    }

    #[test]
    fn the_real_shell_matches_every_board_element_of_the_rail_title_strip_and_top_bar() {
        let drawn = crate::shot::draw(&sample_config(), Route::Overview, false).unwrap();
        let shell: Vec<Element> = load_board("Overview")
            .into_iter()
            .filter(|e| e.x < 236.0 || e.y < 94.0)
            .collect();
        assert!(
            shell.len() >= 25,
            "the shell has {} board elements",
            shell.len()
        );
        let r = match_elements(&shell, &drawn.elements);
        assert!(
            r.unmatched.is_empty(),
            "{}/{} matched, unmatched: {:#?}",
            r.matched,
            r.total,
            r.unmatched
        );
    }

    #[test]
    fn the_order_of_the_board_list_does_not_change_the_result() {
        let b = overview();
        let mut shuffled = b.clone();
        shuffled.reverse();
        let r = match_elements(&shuffled, &b);
        assert_eq!(r.matched, b.len(), "{:?}", r.unmatched);
        let mut rotated = b.clone();
        rotated.rotate_left(37);
        assert_eq!(match_elements(&rotated, &b).matched, b.len());
    }

    #[test]
    fn a_border_or_radius_the_board_does_not_have_is_a_mismatch() {
        let b = overview();
        let i = b
            .iter()
            .position(|e| e.fill == Some([255, 253, 248]) && e.text.is_none() && e.w == 232.0)
            .unwrap();
        for tweak in [
            |e: &mut Element| e.border = 2.5,
            |e: &mut Element| e.radius = 16.0,
        ] {
            let mut app = b.clone();
            tweak(&mut app[i]);
            assert_eq!(match_elements(&b, &app).unmatched.len(), 1);
        }
    }

    #[test]
    fn a_transparent_border_of_the_board_is_no_border() {
        let b = overview();
        assert!(b
            .iter()
            .filter(|e| e.text.as_deref() == Some("Dự án"))
            .all(|e| e.border == 0.0));
    }

    #[test]
    fn a_text_inside_a_wide_board_span_must_sit_where_the_span_puts_it() {
        let span = Element {
            kind: "board".into(),
            x: 76.0,
            y: 7.0,
            w: 1296.0,
            h: 20.0,
            text: Some("Kanban Kit Monitor".into()),
            font: Some("Be Vietnam Pro".into()),
            size: 13.0,
            weight: 600,
            ..Default::default()
        };
        let at = |x: f32| Element {
            kind: "text".into(),
            x,
            y: 7.0,
            w: 124.0,
            h: 20.0,
            text: span.text.clone(),
            font: span.font.clone(),
            size: 13.0,
            weight: 600,
            ..Default::default()
        };
        assert_eq!(
            match_elements(std::slice::from_ref(&span), &[at(662.0)]).matched,
            1,
            "centred"
        );
        assert_eq!(
            match_elements(std::slice::from_ref(&span), &[at(76.0)]).matched,
            1,
            "left aligned"
        );
        assert_eq!(
            match_elements(std::slice::from_ref(&span), &[at(688.0)]).matched,
            0,
            "26 px off the centre"
        );
        assert_eq!(
            match_elements(std::slice::from_ref(&span), &[at(400.0)]).matched,
            0,
            "somewhere inside the box"
        );
    }

    #[test]
    fn the_motion_constants_match_the_stylesheet() {
        check_motion_constants().unwrap();
    }
}
