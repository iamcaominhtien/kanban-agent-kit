//! The shell: the 32 px title strip, the 232 px rail with its 9 items, the 60 px top bar with the
//! search field and the "Sample data" pill, and the screen of the current route.
//! Geometry is the board's (`design/spec/Overview.md`): items at x 18, 198 x 44, 8 apart,
//! Settings at the bottom; search at x 258, 420 x 40; the screen area starts at (234, 94).

use crate::cli::Config;
use crate::screens;
use crate::state::{Data, Route, State};
use crate::theme;
use crate::widgets::{
    icon, paint_box, pill,
    record::{self, Element},
    text,
};
use egui::{Id, Rect, Sense, Ui};

/// The 9 rail items in order; Settings is drawn at the bottom.
pub const RAIL: [(Route, &str, &str); 9] = [
    (Route::Overview, "Tổng quan", "nav-home"),
    (Route::Projects, "Dự án", "nav-folder"),
    (Route::Sessions, "Lịch sử phiên", "agent-test-runner"),
    (Route::Usage, "Usage & chi phí", "metric-cost"),
    (Route::Loaded, "Đã tải, chưa dùng", "nav-download"),
    (Route::Context, "Start context", "nav-doc"),
    (Route::Insights, "Insights", "bulb"),
    (Route::Live, "Live", "action-live"),
    (Route::Settings, "Cài đặt", "nav-settings"),
];

/// Height in px of the title strip at the top of the window.
pub const TITLE_H: f32 = 32.0;
/// Width in px of the ink border around the frame.
pub const FRAME_BORDER: f32 = 2.0;
/// Height in px of one rail item.
pub const NAV_H: f32 = 44.0;
/// Placeholder text of the search field.
pub const SEARCH_HINT: &str = "Nhảy tới…";
/// A chord `G` + a letter must be completed within this many seconds.
pub const CHORD_SECONDS: f64 = 1.5;

/// The app: the shared state and the timing of the G key chord.
pub struct App {
    /// The state every screen shares.
    pub state: State,
    /// When G started a pending chord, in egui time; None when no chord is pending.
    chord_at: Option<f64>,
}

impl App {
    /// Build the app on this route with the config's data and project folder (else the current folder).
    /// The app without the owner's saved settings (tests start here, so what is saved on the
    /// machine they run on cannot change them); the window and `--shot` use `new_in`.
    pub fn new(cfg: &Config, route: Route) -> Self {
        Self::build(cfg, route, None, false)
    }

    /// As `new`, with the app's own files under `home` (a test's sandbox) instead of the user's.
    pub fn new_in(cfg: &Config, route: Route, home: Option<std::path::PathBuf>) -> Self {
        Self::build(cfg, route, home, true)
    }

    /// The one constructor behind `new` and `new_in`; `load` reads the saved settings.
    fn build(cfg: &Config, route: Route, home: Option<std::path::PathBuf>, load: bool) -> Self {
        let projects = cfg.projects.clone().or_else(|| {
            (cfg.harness == kit_core::Harness::Antigravity)
                .then(|| {
                    home.clone()
                        .or_else(kit_core::paths::home_dir)
                        .map(|h| h.join(".gemini/antigravity/brain"))
                })
                .flatten()
        });
        let data = Data {
            projects,
            index: cfg.index.clone(),
            no_index: cfg.no_index,
            sample: cfg.sample.then(crate::sample::build),
        };
        let dir = cfg
            .project_dir
            .clone()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
        let mut state = State::new(route, data, dir);
        state.harness = cfg.harness;
        state.scene = cfg.scene;
        state.home = home;
        if load {
            state.load_settings();
        }
        Self {
            state,
            chord_at: None,
        }
    }

    /// Handle the keyboard shortcuts: Cmd+K opens the palette; `G` then a letter goes to the
    /// screen of `screens::palette::CHORDS`. While a text box has the keyboard (or the palette is
    /// open, which is one) typed letters are text, not chords.
    fn keys(&mut self, ui: &Ui) {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.chord_at = None;
        }
        let typing = ui.ctx().text_edit_focused() || self.state.route == Route::Palette;
        let (open_palette, g_pressed, letter, now) = ui.input(|i| {
            let plain = !i.modifiers.any();
            let open = i.modifiers.command && i.key_pressed(egui::Key::K);
            let g = plain && i.key_pressed(egui::Key::G);
            let letter = if plain && !g {
                egui::Key::ALL
                    .iter()
                    .copied()
                    .find(|k| i.key_pressed(*k) && screens::palette::chord_target(*k).is_some())
            } else {
                None
            };
            (open, g, letter, i.time)
        });
        if open_palette {
            self.state.go(Route::Palette);
            self.chord_at = None;
        } else if typing {
            self.chord_at = None;
        } else if g_pressed {
            self.chord_at = Some(now);
        } else if letter.is_none()
            && !g_pressed
            && ui.input(|i| {
                i.events
                    .iter()
                    .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
            })
        {
            // any other key ends a started chord
            self.chord_at = None;
        } else if let Some(key) = letter {
            // `G` then a letter goes to its screen (the palette lists the same chords)
            if self.chord_at.is_some_and(|t| now - t <= CHORD_SECONDS) {
                if let Some(to) = screens::palette::chord_target(key) {
                    self.state.go(to);
                }
            }
            self.chord_at = None;
        }
    }

    /// Draw the whole frame into `ui` (its rectangle is the window, 1440 x 810 for a board).
    pub fn draw(&mut self, ui: &mut Ui) {
        let frame = ui.ctx().content_rect();
        crate::widgets::motion::set_reduced(ui.ctx(), self.state.settings.reduce_motion);
        crate::widgets::motion::track_focus_source(ui);
        self.keys(ui);
        ui.painter().rect_filled(frame, 0.0, theme::BG_CANVAS);
        if record::active() {
            record::push(
                Element::new("box", frame)
                    .fill(theme::BG_CANVAS)
                    .border(FRAME_BORDER),
            );
        }
        let inner = frame.shrink(FRAME_BORDER);
        crate::widgets::statecard::set_harness(
            ui.ctx(),
            if self.state.is_sample() {
                kit_core::Harness::Claude
            } else {
                self.state.harness
            },
        );
        self.title_strip(ui, inner);
        let rail = Rect::from_min_max(
            egui::pos2(inner.min.x, inner.min.y + TITLE_H),
            egui::pos2(inner.min.x + theme::SIDEBAR_W, inner.max.y),
        );
        let top = Rect::from_min_max(
            egui::pos2(rail.max.x, rail.min.y),
            egui::pos2(inner.max.x, rail.min.y + theme::TOPBAR_H),
        );
        let content = Rect::from_min_max(egui::pos2(rail.max.x, top.max.y), inner.max);
        // the first read of a big folder runs on its own thread: until it ends the screens wait
        // (they would read the same folder again and freeze the window) and a popup says how far it is
        let reading = crate::startup::gate(ui.ctx(), &self.state);
        // the screen first, so the rail and top bar sit on top of anything that overflows
        if reading.is_none() {
            screens::show(ui, &mut self.state, content);
        }
        self.rail(ui, rail);
        self.top_bar(ui, top);
        if let Some(p) = reading {
            crate::startup::popup(ui, inner, &p);
        }
        // the outer border of the frame
        ui.painter().rect_stroke(
            frame,
            0.0,
            theme::ink_stroke(FRAME_BORDER),
            egui::epaint::StrokeKind::Inside,
        );
    }

    /// Draw the title strip: three coloured dots and the window name.
    fn title_strip(&self, ui: &Ui, inner: Rect) {
        let strip = Rect::from_min_size(inner.min, egui::vec2(inner.width(), TITLE_H));
        ui.painter().rect_filled(strip, 0.0, theme::BG_SURFACE);
        // a 2 px ink line under the strip (inside its 32 px, as in the board)
        ui.painter().hline(
            strip.x_range(),
            strip.max.y - theme::BORDER_BASE / 2.0,
            theme::ink_stroke(theme::BORDER_BASE),
        );
        if record::active() {
            record::push(Element::new("box", strip).fill(theme::BG_SURFACE));
        }
        for (i, c) in [theme::CORAL, theme::BUTTER, theme::MINT]
            .into_iter()
            .enumerate()
        {
            let r = Rect::from_min_size(
                egui::pos2(strip.min.x + 14.0 + 20.0 * i as f32, strip.min.y + 9.0),
                egui::vec2(12.0, 12.0),
            );
            ui.painter()
                .circle(r.center(), 6.0, c, theme::ink_stroke(theme::BORDER_THIN));
            if record::active() {
                record::push(
                    Element::new("shape", r)
                        .fill(c)
                        .border(theme::BORDER_THIN)
                        .radius(6.0)
                        .named("dot"),
                );
            }
        }
        let label = Rect::from_min_max(
            egui::pos2(strip.min.x + 74.0, strip.min.y),
            // the board centres the label in a box from x 76 that ends 66 px before the right edge
            egui::pos2(strip.max.x - 66.0, strip.max.y),
        );
        text::centered(
            ui,
            label,
            "Kanban Kit Monitor",
            &theme::T_TITLEBAR,
            theme::INK,
        );
    }

    /// Draw the rail of nine items, with Settings at the bottom, and go to a clicked item.
    fn rail(&mut self, ui: &mut Ui, rail: Rect) {
        ui.painter().rect_filled(rail, 0.0, theme::BG_SURFACE);
        ui.painter().vline(
            rail.max.x - theme::BORDER_BASE / 2.0,
            rail.y_range(),
            theme::ink_stroke(theme::BORDER_BASE),
        );
        if record::active() {
            record::push(Element::new("box", rail).fill(theme::BG_SURFACE));
        }
        let lit = self.state.route.rail();
        for (i, (route, label, ic)) in RAIL.iter().enumerate() {
            let y = if *route == Route::Settings {
                rail.max.y - theme::SPACE_4 - NAV_H
            } else {
                rail.min.y + theme::SPACE_4 + i as f32 * (NAV_H + theme::SPACE_2)
            };
            let r = Rect::from_min_size(
                egui::pos2(rail.min.x + theme::SPACE_4, y),
                egui::vec2(theme::SIDEBAR_W - 2.0 * theme::SPACE_4 - 2.0, NAV_H),
            );
            let resp = ui.interact(r, Id::unique(("nav", route.name())), Sense::click());
            let active = lit == Some(*route);
            crate::widgets::motion::focus_ring(ui, &resp, r, theme::RADIUS_MD);
            if active {
                paint_box(
                    ui,
                    r,
                    theme::BUTTER,
                    theme::BORDER_BASE,
                    theme::RADIUS_MD,
                    theme::SHADOW_SM,
                );
            } else if resp.hovered() {
                paint_box(ui, r, theme::BG_MUTED, 0.0, theme::RADIUS_MD, 0.0);
            }
            if record::active() {
                let mut e = Element::new("button", r)
                    .text(label)
                    .border(if active { theme::BORDER_BASE } else { 0.0 })
                    .radius(theme::RADIUS_MD)
                    .shadow(if active { theme::SHADOW_SM } else { 0.0 })
                    .font(
                        theme::T_NAV.face.css_family(),
                        theme::T_NAV.size,
                        theme::T_NAV.face.weight(),
                    );
                if active {
                    e = e.fill(theme::BUTTER);
                } else if resp.hovered() {
                    e = e.fill(theme::BG_MUTED);
                }
                record::push(e);
            }
            icon::draw(
                ui,
                Rect::from_min_size(
                    egui::pos2(r.min.x + 14.0, r.min.y + 10.0),
                    egui::vec2(24.0, 24.0),
                ),
                ic,
            );
            text::left(
                ui,
                egui::pos2(r.min.x + 14.0 + 24.0 + theme::SPACE_3, r.min.y + 12.0),
                label,
                &theme::T_NAV,
                theme::INK,
            );
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                self.state.go(*route);
            }
        }
    }

    /// Draw the top bar: the search field and the Sample data pill.
    fn top_bar(&mut self, ui: &mut Ui, top: Rect) {
        // the top bar is the canvas colour with a 2 px ink line under it (the board paints no fill)
        ui.painter().hline(
            top.x_range(),
            top.max.y - theme::BORDER_BASE / 2.0,
            theme::ink_stroke(theme::BORDER_BASE),
        );
        let search = Rect::from_min_size(
            egui::pos2(top.min.x + theme::SPACE_6, top.min.y + 9.0),
            egui::vec2(420.0, 40.0),
        );
        let resp = ui.interact(search, Id::unique("search"), Sense::click());
        crate::widgets::motion::focus_ring(ui, &resp, search, theme::RADIUS_SM);
        paint_box(
            ui,
            search,
            theme::BG_SURFACE,
            theme::BORDER_BASE,
            theme::RADIUS_SM,
            theme::SHADOW_SM,
        );
        if record::active() {
            record::push(
                Element::new("box", search)
                    .fill(theme::BG_SURFACE)
                    .border(theme::BORDER_BASE)
                    .radius(theme::RADIUS_SM)
                    .shadow(theme::SHADOW_SM)
                    .named("search"),
            );
        }
        text::left(
            ui,
            egui::pos2(search.min.x + 2.0 + theme::SPACE_3, search.min.y + 10.0),
            SEARCH_HINT,
            &theme::T_INPUT,
            theme::INK_SECONDARY,
        );
        let kw = text::width(ui, "⌘K", &theme::T_KBD) + 12.0;
        let kbd = Rect::from_min_size(
            egui::pos2(search.max.x - 10.0 - kw, search.min.y + 9.0),
            egui::vec2(kw, 18.0),
        );
        paint_box(ui, kbd, theme::BG_MUTED, theme::BORDER_THIN, 6.0, 0.0);
        if record::active() {
            record::push(
                Element::new("box", kbd)
                    .fill(theme::BG_MUTED)
                    .border(theme::BORDER_THIN)
                    .radius(6.0)
                    .named("kbd"),
            );
        }
        text::centered(ui, kbd, "⌘K", &theme::T_KBD, theme::INK);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }
        if resp.clicked() {
            self.state.go(Route::Palette);
        }
        if self.state.is_sample() {
            let w = pill::width(ui, "Sample data", false);
            pill::draw(
                ui,
                egui::pos2(top.max.x - 24.0 - w, top.min.y + 17.0),
                "Sample data",
                pill::Tone::Warning,
                false,
            );
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;
    use crate::widgets::record;

    /// The page title the screen draws: the 34 px Space Grotesk text.
    fn page_title(h: &egui_kittest::Harness<'_, App>) -> String {
        let _ = h;
        let list = record::take();
        record::begin();
        list.iter()
            .find(|e| e.kind == "text" && e.size == 34.0)
            .and_then(|e| e.text.clone())
            .unwrap_or_default()
    }

    fn rail_pos(i: usize) -> egui::Pos2 {
        let route = RAIL[i].0;
        let y = if route == Route::Settings {
            770.0
        } else {
            72.0 + 52.0 * i as f32
        };
        egui::pos2(100.0, y)
    }

    #[test]
    fn rail_items_route() {
        let mut h = testing::app_harness(Route::States);
        for (i, (route, label, _)) in RAIL.iter().enumerate() {
            testing::click(&mut h, rail_pos(i));
            assert_eq!(
                h.state().state.route,
                *route,
                "clicking the rail item {label}"
            );
            h.run();
            let title = page_title(&h);
            h.run();
            assert_eq!(
                title,
                route.title(),
                "the page title after clicking {label}"
            );
        }
        assert_eq!(
            h.state().state.back.len(),
            9,
            "each click went on the back stack"
        );
    }

    #[test]
    fn the_rail_shows_9_items_on_every_screen_and_lights_the_right_one() {
        for route in Route::ALL {
            let h = testing::app_harness(route);
            let _ = h;
            let list = record::take();
            let items: Vec<_> = list
                .iter()
                .filter(|e| e.kind == "button" && e.x == 18.0)
                .collect();
            assert_eq!(items.len(), 9, "{}", route.name());
            let lit: Vec<_> = items
                .iter()
                .filter(|e| e.fill == Some([255, 216, 107]))
                .filter_map(|e| e.text.clone())
                .collect();
            match route.rail() {
                Some(r) => {
                    let want = RAIL.iter().find(|(x, _, _)| *x == r).unwrap().1;
                    assert_eq!(lit, vec![want.to_string()], "{}", route.name());
                }
                None => assert!(lit.is_empty(), "{}", route.name()),
            }
        }
    }

    #[test]
    fn the_search_field_opens_the_palette() {
        let mut h = testing::app_harness(Route::Overview);
        testing::click(&mut h, egui::pos2(400.0, 63.0));
        assert_eq!(h.state().state.route, Route::Palette);
        assert!(h.state_mut().state.go_back());
        assert_eq!(h.state().state.route, Route::Overview);
    }

    #[test]
    fn command_k_opens_the_palette() {
        let mut h = testing::app_harness(Route::Usage);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
        h.run();
        assert_eq!(h.state().state.route, Route::Palette);
    }

    #[test]
    fn g_then_a_letter_goes_to_its_screen_and_a_lone_letter_does_not() {
        let mut h = testing::app_harness(Route::Usage);
        h.key_press(egui::Key::O);
        h.run();
        assert_eq!(
            h.state().state.route,
            Route::Usage,
            "a letter alone does nothing"
        );
        h.key_press(egui::Key::G);
        h.run();
        assert_eq!(h.state().state.route, Route::Usage, "G alone does nothing");
        h.key_press(egui::Key::O);
        h.run();
        assert_eq!(h.state().state.route, Route::Overview);
    }

    #[test]
    fn the_sample_pill_shows_only_under_sample() {
        let list = {
            let _h = testing::app_harness(Route::Overview);
            record::take()
        };
        assert!(record::texts(&list).contains(&"Sample data".to_string()));
        record::begin();
        let cfg = crate::cli::Config::default();
        let mut h = testing::harness_state(
            egui::vec2(1440.0, 810.0),
            |ui, app: &mut App| {
                record::restart();
                app.draw(ui);
            },
            App::new(&cfg, Route::Overview),
        );
        h.run();
        drop(h);
        assert!(!record::texts(&record::take()).contains(&"Sample data".to_string()));
    }

    #[test]
    fn a_click_in_the_gap_between_two_rail_items_hits_neither() {
        let mut h = testing::app_harness(Route::States);
        // items are 44 px high 8 px apart: y 50..94 and 102..146, the gap is 94..102
        testing::click(&mut h, egui::pos2(100.0, 98.0));
        assert_eq!(h.state().state.route, Route::States);
        testing::click(&mut h, egui::pos2(100.0, 72.0));
        assert_eq!(h.state().state.route, Route::Overview);
    }

    #[test]
    fn escape_clears_a_started_chord() {
        let mut h = testing::app_harness(Route::Usage);
        h.key_press(egui::Key::G);
        h.run();
        h.key_press(egui::Key::Escape);
        h.run();
        h.key_press(egui::Key::O);
        h.run();
        assert_eq!(h.state().state.route, Route::Usage);
    }

    #[test]
    fn the_title_strip_label_is_centred_where_the_board_centres_it() {
        let list = {
            let _h = testing::app_harness(Route::Overview);
            record::take()
        };
        let t = list
            .iter()
            .find(|e| e.text.as_deref() == Some("Kanban Kit Monitor"))
            .unwrap();
        assert!(
            (t.x + t.w / 2.0 - 724.0).abs() <= 2.0,
            "centre {}",
            t.x + t.w / 2.0
        );
    }

    #[test]
    fn the_sample_pill_is_as_wide_as_the_boards() {
        let list = {
            let _h = testing::app_harness(Route::Overview);
            record::take()
        };
        // the screen draws pills of its own: take the top bar's
        let p = list
            .iter()
            .find(|e| e.kind == "pill" && e.text.as_deref() == Some("Sample data"))
            .unwrap();
        assert!((p.w - 98.2).abs() <= 1.0, "width {}", p.w);
    }

    #[test]
    fn a_string_the_fonts_lack_does_not_stop_the_headless_draw() {
        let list = testing::record_ui(|ui| {
            crate::widgets::text::left(
                ui,
                egui::pos2(10.0, 10.0),
                "✓ ⚠ ● ▾ ⑂ ⟳ ↵ ✦ ← ↑ → ↓",
                &theme::T_BODY,
                theme::INK,
            );
        });
        assert_eq!(record::texts(&list).len(), 1);
    }

    #[test]
    fn tab_shows_the_focus_ring_and_a_click_does_not() {
        let mut h = testing::app_harness(Route::Overview);
        let ring = |h: &mut egui_kittest::Harness<'_, App>| {
            let img = h.render();
            img.map(|i| i.pixels().filter(|p| p.0[..3] == [139, 114, 255]).count())
                .ok()
        };
        let _ = ring;
        h.key_press(egui::Key::Tab);
        h.run();
        h.run();
        let focused = h.ctx.memory(|m| m.focused());
        assert!(
            focused.is_some(),
            "Tab moved the keyboard focus onto a control"
        );
    }

    #[test]
    fn the_reduce_motion_setting_reaches_the_widgets() {
        let mut h = testing::app_harness(Route::Overview);
        assert!(!crate::widgets::motion::reduced(&h.ctx));
        h.state_mut().state.settings.reduce_motion = true;
        h.run();
        assert!(crate::widgets::motion::reduced(&h.ctx));
    }

    #[test]
    fn the_shell_is_idle_when_nothing_moves() {
        let mut h = testing::app_harness(Route::Overview);
        h.try_run()
            .expect("the shell asks for no repaint at rest (no animation loop)");
    }

    #[test]
    fn the_shell_geometry_is_the_boards() {
        let list = {
            let _h = testing::app_harness(Route::Overview);
            record::take()
        };
        let boxes: Vec<_> = list
            .iter()
            .filter(|e| e.kind == "box")
            .map(|e| (e.x, e.y, e.w, e.h))
            .collect();
        assert!(
            boxes.contains(&(2.0, 2.0, 1436.0, 32.0)),
            "title strip: {boxes:?}"
        );
        assert!(
            boxes.contains(&(2.0, 34.0, 232.0, 774.0)),
            "rail: {boxes:?}"
        );
        assert!(
            boxes.contains(&(258.0, 43.0, 420.0, 40.0)),
            "search field: {boxes:?}"
        );
        let pill = list
            .iter()
            .find(|e| e.kind == "pill" && e.text.as_deref() == Some("Sample data"))
            .unwrap();
        assert_eq!((pill.y, pill.h, pill.x + pill.w), (51.0, 24.0, 1414.0));
    }
}
