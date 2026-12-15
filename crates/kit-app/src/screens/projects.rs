//! The projects screen (board `Projects`): one card per repository with its tokens, cost and
//! sessions, git worktrees grouped under their repository, and a share bar of all tokens. A click
//! on a card opens Sessions filtered to that project (`filters.project`). One drawing path: `draw`
//! takes a `Data`; `--sample` builds it from the board's figures and real data builds it from
//! `kit-usage` (`real::load`).

use crate::sample::projects::{Data, Project};
use crate::screens::usage::Source;
use crate::state::{Route, State};
use crate::theme::{self, TextStyle};
use crate::widgets::{
    button,
    card::Card,
    glyph, header, icon, meter, motion, paint_box, pill, press_offsets,
    record::{self, Element},
    text, tooltip,
};
use egui::{emath::TSTransform, vec2, Color32, Id, Pos2, Rect, ScrollArea, Sense, Ui, UiBuilder};
use std::sync::Arc;

pub mod real;

// ---- the board's grid (spec/Projects.md) ----
/// Left and right padding of the screen, in px.
const PAD: f32 = 24.0;
/// Space between two cards, in px, across and down.
const GAP: f32 = 16.0;
/// A card is 278.5 px high: two rows fill the board exactly.
pub const CARD_H: f32 = 278.5;
/// Inner padding of a card: 2 px border and 20 px of padding on the left, 18 on top.
const CARD_X: f32 = 22.0;
/// Top padding of a card, in px: where its header row starts.
const CARD_Y: f32 = 18.0;
/// Top of the stats (number, cost, sessions) with and without the worktrees block.
const STATS_Y_WORKTREES: f32 = 57.63;
/// Top of the stats row in a card with no worktrees block, in px from the card top.
const STATS_Y_PLAIN: f32 = 99.25;
/// Top of the worktrees label in a card, in px from the card top.
const WORKTREES_Y: f32 = 137.25;
/// Top of the row of worktree chips in a card, in px from the card top.
const CHIPS_Y: f32 = 176.88;
/// Top of the token share label in a card, in px from the card top.
const SHARE_Y: f32 = 220.5;
/// Top of the token share bar in a card, in px from the card top.
const BAR_Y: f32 = 244.5;
/// Height of a worktree chip, in px.
const CHIP_H: f32 = 28.0;
/// Space between two worktree chips, in px.
const CHIP_GAP: f32 = 6.0;

/// `.fill { animation: nb-grow .8s cubic-bezier(.2,.8,.2,1) both }`: the share bar grows.
pub const SHARE_GROW_SECONDS: f32 = meter::GROW_SECONDS;

/// The sticker and the candy fill of the cards, in the order of the board.
const ICONS: [&str; 6] = [
    "nav-folder",
    "kind-mcp",
    "nav-doc",
    "kind-skill",
    "metric-model",
    "nav-folder",
];

/// The background colour of each card by its position: the six colours of the board.
fn fills() -> [Color32; 6] {
    [
        theme::BUTTER,
        theme::LAVENDER,
        theme::BG_SURFACE,
        theme::MINT,
        theme::BG_SURFACE,
        theme::BG_SURFACE,
    ]
}

/// Text style of the big token count on a card: the theme's big text at 36 px.
const T_BIG_36: TextStyle = TextStyle {
    size: 36.0,
    line: 44.0,
    ..theme::T_BIG
};
/// Text style of a card's project name: the mono text at 15 px.
const T_MONO_15: TextStyle = TextStyle {
    size: 15.0,
    line: 24.0,
    ..theme::T_MONO
};
/// Text style of a card's cost pill: the number text at 16 px.
const T_COST: TextStyle = TextStyle {
    size: 16.0,
    line: 20.0,
    spacing_em: 0.0,
    ..theme::T_NUM
};

/// What a click on the screen asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// No action: nothing was clicked.
    None,
    /// Open Sessions filtered to this project: its name, or its folder when another project has
    /// the same name.
    Open(String),
    /// Show the sandbox projects too (the "filter hides all" card).
    ShowSandbox,
}

// ---- words ----

/// `12.8M`, `0.2M`, `27.9k`, `640`: millions with one decimal from 100k up, as the board writes
/// them (`0.2M`, not `200k`).
pub fn fmt_tokens(n: u64) -> String {
    let m = (n as f64 / 1e6 * 10.0).round() / 10.0;
    if !(100_000..1_000_000_000).contains(&n) || m >= 1000.0 {
        crate::screens::overview::fmt_tokens(n)
    } else {
        format!("{m:.1}M")
    }
}

/// The big number of a card; a figure that is not recorded is a word, never a bare 0.
fn tokens_text(p: &Project) -> String {
    if p.tokens > 0 {
        fmt_tokens(p.tokens)
    } else if p.running > 0 {
        "đang tính".to_string()
    } else {
        "not recorded".to_string()
    }
}

/// The cost pill text of a card: the price, marked when it is an estimate or unpriced.
fn cost_text(p: &Project) -> String {
    // `đang tính` only while no session of the project has finished
    let finished = p.sessions.saturating_sub(p.running);
    match p.cost {
        Some(c) if p.unpriced > 0 && p.estimated => {
            format!("${c:.2} est. + {} chưa có giá", p.unpriced)
        }
        Some(c) if p.unpriced > 0 => format!("${c:.2} + {} chưa có giá", p.unpriced),
        Some(c) if p.estimated => format!("${c:.2} est."),
        Some(c) => format!("${c:.2}"),
        None if p.running > 0 && finished == 0 => "đang tính".to_string(),
        None => kit_usage::NOT_PRICED.to_string(),
    }
}

/// The line under the screen title: the project, session and token totals.
pub fn subtitle(d: &Data) -> String {
    if d.projects.is_empty() {
        return "Chưa có dự án nào".to_string();
    }
    format!(
        "{} dự án · {} phiên · {} tokens · chi phí chưa gồm phiên đang chạy",
        d.projects.len(),
        d.total_sessions(),
        fmt_tokens(d.total_tokens())
    )
}

// ---- recording helpers ----

/// Replace the text and width of the last recorded `text` element: the board lists a label with
/// the full string and the width of its box, while the screen may draw it cut short.
fn patch_last_text(full: &str, w: f32) {
    if !record::active() {
        return;
    }
    let mut all = record::take();
    if let Some(e) = all.iter_mut().rev().find(|e| e.kind == "text") {
        e.text = Some(full.to_string());
        e.w = w;
    }
    record::begin();
    for e in all {
        record::push(e);
    }
}

/// A label in a box `box_w` wide (a block of the board's flex column: as wide as its widest line).
fn label(ui: &Ui, pos: Pos2, box_w: f32, s: &str, style: &TextStyle) {
    text::left(ui, pos, s, style, theme::INK);
    patch_last_text(s, box_w);
}

// ---- data ----

/// How often real data is read again, in seconds.
const RELOAD_SECONDS: f64 = 10.0;

/// The settings one read depends on; a change of any of them starts a new read.
type Key = (
    Option<std::path::PathBuf>,
    Option<std::path::PathBuf>,
    bool,
    bool,
    bool,
);

/// Cached data of the screen and the state of its background reads.
#[derive(Default)]
struct Loader {
    /// The settings the cached data was read with.
    key: Option<Key>,
    /// The last data read, shown until a newer read replaces it.
    data: Option<Arc<Data>>,
    /// Screen time, in seconds, when the last read started.
    started: f64,
    /// True while a background read runs, so that no second one starts.
    reading: bool,
}

/// The data of this frame: the fixtures under `--sample`, else what `kit-usage` reads. The first
/// read (and a read after the sandbox filter changed) happens before the frame is drawn; later
/// reads run on a thread of their own, so a large index never stalls a frame.
fn data_for(ui: &Ui, st: &State) -> Arc<Data> {
    if let Some(s) = &st.data.sample {
        let mut d = s.projects.clone();
        if !st.settings.group_worktrees {
            // listed one by one: the worktree block of a card goes
            for p in &mut d.projects {
                p.worktrees.clear();
            }
        }
        return Arc::new(d);
    }
    let key: Key = (
        st.data.projects.clone(),
        st.data.index.clone(),
        st.data.no_index,
        st.filters.show_sandbox,
        st.settings.group_worktrees,
    );
    let src = Source {
        projects: key.0.clone(),
        index: key.1.clone(),
        no_index: key.2,
        include_sandbox: key.3,
    };
    let id = Id::unique("projects-loader");
    let now = ui.input(|i| i.time);
    let shared: Arc<std::sync::Mutex<Loader>> = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(std::sync::Mutex::new(Loader::default())))
            .clone()
    });
    let mut l = shared.lock().unwrap_or_else(|e| e.into_inner());
    if l.key.as_ref() != Some(&key) || l.data.is_none() {
        let data = Arc::new(real::load_with(&src, key.4));
        l.key = Some(key);
        l.data = Some(data.clone());
        l.started = now;
        return data;
    }
    if !l.reading && now - l.started >= RELOAD_SECONDS {
        l.reading = true;
        l.started = now;
        let (ctx, shared2) = (ui.ctx().clone(), shared.clone());
        std::thread::spawn(move || {
            let fresh = Arc::new(real::load_with(&src, key.4));
            let mut l = shared2.lock().unwrap_or_else(|e| e.into_inner());
            // the filter may have changed while this read ran: keep it only for the same key
            if l.key.as_ref() == Some(&key) {
                l.data = Some(fresh);
            }
            l.reading = false;
            ctx.request_repaint();
        });
    }
    l.data.clone().expect("read above")
}

/// The repository folder of a worktree folder `<repo>/.claude/worktrees/<name>`.
pub fn repo_of_checkout(key: &str) -> Option<&str> {
    key.find("/.claude/worktrees/")
        .filter(|i| *i > 0)
        .map(|i| &key[..i])
}

// ---- screen ----

/// Draws the Projects screen in `content` and applies what a click on it asked for.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    set_grouped(ui.ctx(), st.settings.group_worktrees);
    let data = data_for(ui, st);
    match draw(ui, &data, content) {
        Action::Open(name) => {
            st.filters.project = Some(name);
            st.go(Route::Sessions);
        }
        Action::ShowSandbox => st.filters.show_sandbox = true,
        Action::None => {}
    }
}

/// The 12-column grid of the board: three cards a row, the first row `6 + 3 + 3` columns when its
/// first card shows worktrees, else `4 + 4 + 4`; a short last row keeps the width of its cards.
fn layout(origin: Pos2, w: f32, projects: &[Project]) -> Vec<Rect> {
    let col = (w - 11.0 * GAP) / 12.0;
    let span = |n: f32| n * col + (n - 1.0) * GAP;
    let x_of = |k: f32| origin.x + k * (col + GAP);
    let wide_first = projects.first().is_some_and(|p| !p.worktrees.is_empty());
    let mut out = Vec::new();
    for i in 0..projects.len() {
        let (row, k) = (i / 3, i % 3);
        let spans: [f32; 3] = if row == 0 && wide_first {
            [6.0, 3.0, 3.0]
        } else {
            [4.0, 4.0, 4.0]
        };
        let start: f32 = spans[..k].iter().sum();
        out.push(Rect::from_min_size(
            Pos2::new(x_of(start), origin.y + row as f32 * (CARD_H + GAP)),
            vec2(span(spans[k]), CARD_H),
        ));
    }
    out
}

/// Draw the screen for `data` in `content`; returns what a click asked for.
pub fn draw(ui: &mut Ui, data: &Data, content: Rect) -> Action {
    let x0 = content.min.x + PAD;
    header::draw(
        ui,
        Pos2::new(x0, content.min.y + 30.5),
        Route::Projects.title(),
        Some("nav-folder"),
    );
    text::left(
        ui,
        Pos2::new(x0, content.min.y + 77.0),
        &subtitle(data),
        &theme::T_BODY,
        theme::INK,
    );
    grouped_pill(ui, Pos2::new(content.max.x - PAD, content.min.y + 24.0));
    let grid_top = content.min.y + 117.0;
    let w = content.width() - 2.0 * PAD;
    if let Some(note) = &data.note {
        return empty_card(ui, Pos2::new(x0, grid_top), Empty::Unreadable(note));
    }
    if data.projects.is_empty() {
        let what = if data.hidden_sessions > 0 {
            Empty::Hidden(data.hidden_sessions)
        } else {
            Empty::NoSessions
        };
        return empty_card(ui, Pos2::new(x0, grid_top), what);
    }
    let rects = layout(Pos2::ZERO, w, &data.projects);
    let rows = rects.len().div_ceil(3) as f32;
    let total_h = rows * CARD_H + (rows - 1.0) * GAP;
    // a margin around the grid so the hard shadow and the hover lift are not clipped
    const M: f32 = 6.0;
    let area = Rect::from_min_max(
        Pos2::new(x0 - M, grid_top - M),
        Pos2::new(content.max.x, content.max.y),
    );
    let total_tokens = data.total_tokens();
    let mut action = Action::None;
    let mut child = ui.new_child(UiBuilder::new().max_rect(area));
    ScrollArea::vertical()
        .id_salt("projects-grid")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let (whole, _) =
                ui.allocate_exact_size(vec2(w + 2.0 * M, total_h + 2.0 * M), Sense::hover());
            let origin = whole.min + vec2(M, M);
            for (i, (p, r)) in data.projects.iter().zip(&rects).enumerate() {
                let rect = r.translate(origin.to_vec2());
                if project_card(ui, i, p, rect, total_tokens) {
                    // two repositories of one name are told apart by their folder
                    let twin = data.projects.iter().filter(|q| q.name == p.name).count() > 1;
                    action = Action::Open(if let Some(repo) = repo_of_checkout(&p.key) {
                        // a worktree card listed by itself opens its repository's sessions
                        repo.to_string()
                    } else if twin {
                        p.key.clone()
                    } else {
                        p.name.clone()
                    });
                }
            }
        });
    action
}

/// `⑂ Grouped by repository`: the static pill at the top right.
fn grouped_id() -> Id {
    Id::unique("projects-grouped")
}

/// Whether worktrees are grouped under their repository (the Settings switch); the pill at the top
/// right says which.
pub fn set_grouped(ctx: &egui::Context, grouped: bool) {
    ctx.data_mut(|d| d.insert_temp(grouped_id(), grouped));
}

/// Whether worktrees are grouped, as `set_grouped` last said.
fn grouped(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(grouped_id()))
        .unwrap_or(true)
}

/// The pill at the top right that says whether worktrees are grouped under their repository.
fn grouped_pill(ui: &Ui, right_top: Pos2) {
    let label = if grouped(ui.ctx()) {
        "⑂ Grouped by repository"
    } else {
        "⑂ Listed by folder"
    };
    let w = glyph::width(ui, label, &theme::T_PILL) + 2.0 * (14.0 + 1.0);
    let rect = Rect::from_min_size(
        Pos2::new((right_top.x - w).round(), right_top.y),
        vec2(w.round(), 34.0),
    );
    paint_box(
        ui,
        rect,
        theme::BG_MUTED,
        theme::BORDER_THIN,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    glyph::label(
        ui,
        Pos2::new(
            rect.min.x + 15.0,
            rect.center().y - theme::T_PILL.line / 2.0,
        ),
        label,
        &theme::T_PILL,
        theme::INK,
    );
    if record::active() {
        record::push(
            Element::new("pill", rect)
                .text(label)
                .fill(theme::BG_MUTED)
                .border(theme::BORDER_THIN)
                .radius(theme::RADIUS_PILL)
                .shadow(theme::SHADOW_SM)
                .font(
                    theme::T_PILL.face.css_family(),
                    theme::T_PILL.size,
                    theme::T_PILL.face.weight(),
                ),
        );
    }
}

/// One repository card. Returns true when it was clicked.
fn project_card(ui: &mut Ui, i: usize, p: &Project, r: Rect, total_tokens: u64) -> bool {
    let id = format!("project-{i}");
    let resp = Card::default()
        .fill(fills()[i % 6])
        .clickable()
        .show(ui, id.clone(), r);
    motion::focus_ring(ui, &resp, r, theme::RADIUS_LG);
    let (shift, lift_shadow) = press_offsets(
        ui,
        Id::unique(("projects-lift", &id)),
        resp.hovered(),
        resp.is_pointer_button_down_on(),
        theme::SHADOW_MD,
    );
    if record::active() {
        // what the card reports for hover and press: the shadow offset of this frame
        record::push(Element::new("lift", r).shadow(lift_shadow).named(&id));
    }
    let mut truncated = false;
    ui.with_visual_transform(TSTransform::from_translation(vec2(shift, shift)), |ui| {
        truncated = card_body(ui, i, p, r, total_tokens);
    });
    if truncated {
        // the full name on hover
        tooltip::on_hover(ui, &resp, &p.name);
    }
    resp.clicked()
}

/// Draws what is inside a card; true when the name had to be cut.
fn card_body(ui: &mut Ui, i: usize, p: &Project, r: Rect, total_tokens: u64) -> bool {
    let x = r.min.x + CARD_X;
    let inner_w = r.width() - 2.0 * CARD_X;
    let y = r.min.y + CARD_Y;
    icon::draw(
        ui,
        Rect::from_min_size(Pos2::new(x, y), vec2(24.0, 24.0)),
        ICONS[i % 6],
    );
    // pills at the right of the header: the rank of the first card, the mark of a sandbox project
    let mut limit = r.max.x - CARD_X;
    let mut pills: Vec<(&str, pill::Tone)> = Vec::new();
    if i == 0 {
        pills.push(("#1", pill::Tone::Neutral));
    }
    if p.sandbox {
        pills.push(("sandbox", pill::Tone::Warning));
    }
    for (label, tone) in pills {
        let w = pill::width(ui, label, false).round();
        pill::draw(ui, Pos2::new(limit - w, y), label, tone, false);
        limit -= w + 8.0;
    }
    let name_x = x + 32.0;
    let avail = limit - name_x;
    let shown = crate::screens::overview::fit(ui, &p.name, &T_MONO_15, avail);
    let truncated = shown != p.name;
    let natural = text::width(ui, &shown, &T_MONO_15);
    text::left(ui, Pos2::new(name_x, y), &shown, &T_MONO_15, theme::INK);
    patch_last_text(&p.name, if truncated { avail } else { natural });

    // the stats: tokens, cost pill, sessions
    let has_worktrees = !p.worktrees.is_empty();
    let sy = r.min.y
        + if has_worktrees {
            STATS_Y_WORKTREES
        } else {
            STATS_Y_PLAIN
        };
    let tokens = tokens_text(p);
    let (big_style, big_y) = if p.tokens > 0 {
        (T_BIG_36, sy)
    } else {
        (theme::T_H3, sy + 10.0)
    };
    let tw = text::width(ui, &tokens, &big_style);
    text::left(ui, Pos2::new(x, big_y), &tokens, &big_style, theme::INK);
    label(ui, Pos2::new(x, sy + 44.0), tw, "tokens", &theme::T_BODY_SM);
    let cost = cost_text(p);
    let cw = text::width(ui, &cost, &T_COST) + 2.0 * (12.0 + theme::BORDER_BASE);
    let cx = x + tw + 12.0;
    let pill_rect = Rect::from_min_size(Pos2::new(cx, sy + 10.0), vec2(cw, 30.0));
    paint_box(
        ui,
        pill_rect,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        theme::SHADOW_SM,
    );
    text::centered(ui, pill_rect, &cost, &T_COST, theme::INK);
    if record::active() {
        record::push(
            Element::new("button", pill_rect)
                .text(&cost)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_PILL)
                .shadow(theme::SHADOW_SM)
                .font(T_COST.face.css_family(), T_COST.size, T_COST.face.weight()),
        );
    }
    label(
        ui,
        Pos2::new(cx, sy + 44.0),
        cw,
        &format!("{} phiên", p.sessions),
        &theme::T_BODY_SM,
    );

    if has_worktrees {
        label(
            ui,
            Pos2::new(x, r.min.y + WORKTREES_Y),
            inner_w,
            &format!("{} worktrees", p.worktrees.len()),
            &theme::T_BODY_SM,
        );
        worktree_chips(ui, p, Pos2::new(x, r.min.y + CHIPS_Y), inner_w);
    }

    // the share of all tokens
    label(
        ui,
        Pos2::new(x, r.min.y + SHARE_Y),
        inner_w,
        "Token share",
        &theme::T_BODY_SM,
    );
    // the board writes the share in whole per cents (1.6M of 24.6M is a 7 % bar)
    let frac = if total_tokens > 0 {
        (p.tokens as f64 / total_tokens as f64 * 100.0).round() as f32 / 100.0
    } else {
        0.0
    };
    let grow = meter::grow(ui, ("projects-share", i, &p.name), false);
    let track = Rect::from_min_size(Pos2::new(x, r.min.y + BAR_Y), vec2(inner_w, meter::HEIGHT));
    meter::draw(ui, track, frac, theme::INK_SECONDARY, grow);
    record_share(track, frac);
    truncated
}

/// The board lists the track (surface fill) and the fill inside it as two boxes; the meter widget
/// records one element with the colour of the fill, so the track's record gets its own fill back
/// and the fill is recorded as a box of its own.
fn record_share(track: Rect, frac: f32) {
    if !record::active() {
        return;
    }
    let mut all = record::take();
    if let Some(e) = all.iter_mut().rev().find(|e| e.kind == "meter") {
        e.fill = Some([
            theme::BG_SURFACE.r(),
            theme::BG_SURFACE.g(),
            theme::BG_SURFACE.b(),
        ]);
    }
    record::begin();
    for e in all {
        record::push(e);
    }
    let inner = track.shrink(theme::BORDER_BASE);
    record::push(
        Element::new(
            "shape",
            Rect::from_min_size(inner.min, vec2(inner.width() * frac, inner.height())),
        )
        .fill(theme::INK_SECONDARY)
        .named("share"),
    );
}

/// Width of a chip showing `s`: its text and padding, rounded to whole px.
fn chip_width(ui: &Ui, s: &str) -> f32 {
    (text::width(ui, s, &theme::T_CHIP) + 2.0 * (12.0 + theme::BORDER_THIN.floor())).round()
}

/// The checkouts of a repository as chips in one row; what does not fit is `+N`.
fn worktree_chips(ui: &Ui, p: &Project, pos: Pos2, max_w: f32) {
    let names: Vec<String> = p
        .worktrees
        .iter()
        .map(|w| {
            if w.deleted {
                format!("{} · đã xóa", w.name)
            } else {
                w.name.clone()
            }
        })
        .collect();
    let mut x = pos.x;
    for (k, n) in names.iter().enumerate() {
        let w = chip_width(ui, n);
        let rest = names.len() - k - 1;
        // keep room for a `+N` chip when more follow
        let reserve = if rest > 0 {
            CHIP_GAP + chip_width(ui, &format!("+{rest}"))
        } else {
            0.0
        };
        if x + w + reserve > pos.x + max_w && k > 0 {
            chip(ui, Pos2::new(x, pos.y), &format!("+{}", names.len() - k));
            return;
        }
        chip(ui, Pos2::new(x, pos.y), n);
        x += w + CHIP_GAP;
    }
}

/// Draws one chip with the text `s` at `pos`: a worktree name or the `+N` count.
fn chip(ui: &Ui, pos: Pos2, s: &str) {
    let r = Rect::from_min_size(pos, vec2(chip_width(ui, s), CHIP_H));
    paint_box(
        ui,
        r,
        theme::BG_MUTED,
        theme::BORDER_THIN,
        theme::RADIUS_SM,
        0.0,
    );
    text::centered(ui, r, s, &theme::T_CHIP, theme::INK);
    if record::active() {
        record::push(
            Element::new("chip", r)
                .text(s)
                .fill(theme::BG_MUTED)
                .border(theme::BORDER_THIN)
                .radius(theme::RADIUS_SM)
                .font(
                    theme::T_CHIP.face.css_family(),
                    theme::T_CHIP.size,
                    theme::T_CHIP.face.weight(),
                ),
        );
    }
}

// ---- empty states ----

/// What the Projects screen shows in place of the cards when there is no card to show.
enum Empty<'a> {
    /// No session at all: the "Dự án trống" card of the States board.
    NoSessions,
    /// The sandbox filter hides every session: the "Không khớp bộ lọc" card.
    Hidden(usize),
    /// The folder could not be read.
    Unreadable(&'a str),
}

/// One card in the visual language of the board, with the words of the States board.
fn empty_card(ui: &mut Ui, pos: Pos2, what: Empty) -> Action {
    let rect = Rect::from_min_size(pos, vec2(277.0, 202.0));
    Card::default().show(ui, "empty", rect);
    let cx = rect.center().x;
    let mut y = rect.min.y + CARD_Y;
    let sticker = if matches!(what, Empty::Hidden(_)) {
        "action-filter"
    } else {
        "flower"
    };
    icon::draw(
        ui,
        Rect::from_center_size(Pos2::new(cx, y + 20.0), vec2(40.0, 40.0)),
        sticker,
    );
    y += 46.0;
    let (title, body): (&str, String) = match &what {
        Empty::NoSessions => (
            "Dự án trống",
            "Chưa có phiên nào. Chạy Claude Code trong thư mục dự án rồi quay lại, app tự đọc phiên mới."
                .to_string(),
        ),
        Empty::Hidden(n) => (
            "Không khớp bộ lọc",
            format!("{n} phiên chạy trong thư mục tạm, bộ lọc sandbox đang ẩn chúng."),
        ),
        Empty::Unreadable(note) => ("Không đọc được dữ liệu", (*note).to_string()),
    };
    let tw = text::width(ui, title, &theme::T_H3);
    text::left(
        ui,
        Pos2::new(cx - tw / 2.0, y),
        title,
        &theme::T_H3,
        theme::INK,
    );
    y += 30.0;
    let h = paragraph(ui, Pos2::new(rect.min.x + CARD_X, y), 233.0, &body);
    y += h + 6.0;
    match what {
        Empty::Hidden(_) => {
            let label = "Xóa bộ lọc để xem lại";
            let bw = button::width(ui, label);
            let resp = button::draw(
                ui,
                "projects-clear",
                Pos2::new(cx - bw / 2.0, y),
                label,
                button::Tint::Secondary,
                true,
            );
            if resp.clicked() {
                return Action::ShowSandbox;
            }
        }
        Empty::NoSessions => {
            let label = "Chưa có dữ liệu";
            let w = pill::width(ui, label, false);
            pill::draw(
                ui,
                Pos2::new((cx - w / 2.0).round(), y),
                label,
                pill::Tone::Neutral,
                false,
            );
        }
        Empty::Unreadable(_) => {}
    }
    Action::None
}

/// Centred wrapped text in a box `w` wide at `pos`; returns its height.
fn paragraph(ui: &Ui, pos: Pos2, w: f32, s: &str) -> f32 {
    let style = &theme::T_BODY_SM;
    let mut job = egui::text::LayoutJob::simple(s.to_string(), style.font_id(), theme::INK, w);
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let h = galley.size().y.max(style.line);
    ui.painter()
        .galley(Pos2::new(pos.x + w / 2.0, pos.y), galley, theme::INK);
    if record::active() {
        record::push(
            Element::new("text", Rect::from_min_size(pos, vec2(w, h)))
                .text(s)
                .font(style.face.css_family(), style.size, style.face.weight()),
        );
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design_test;

    fn sample_cfg() -> crate::cli::Config {
        crate::cli::Config {
            sample: true,
            ..Default::default()
        }
    }

    #[test]
    fn projects_matches_board_elements() {
        let drawn = crate::shot::draw(&sample_cfg(), Route::Projects, false).expect("draws");
        let report =
            design_test::match_elements(&design_test::load_board("Projects"), &drawn.elements);
        println!(
            "Projects board elements matched: {}/{} ({:.1} per cent)",
            report.matched,
            report.total,
            report.ratio() * 100.0
        );
        for u in &report.unmatched {
            println!("unmatched: {u}");
        }
        design_test::assert_report("Projects", &report, 0.95);
        // the rule is 95 per cent; this screen holds itself to all of them
        assert!(report.unmatched.is_empty(), "{:?}", report.unmatched);
    }

    /// Every icon of the board's inventory is drawn, the theme repeats the stylesheet's motion, and
    /// the share bar grows with the board's own duration and easing (read from its source).
    #[test]
    fn projects_draws_every_board_visual() {
        design_test::assert_draws_every_visual("Projects");
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("design/source/Projects.dc.html"),
        )
        .expect("the board source");
        let sec = format!("{SHARE_GROW_SECONDS}s").replace("0.", ".");
        let need = format!("animation:nb-grow {sec} cubic-bezier(.2,.8,.2,1) both");
        assert!(
            src.contains(&need),
            "the share bar's `{need}` is not in the board source"
        );
    }

    #[test]
    fn tokens_are_written_as_the_board_writes_them() {
        assert_eq!(fmt_tokens(12_800_000), "12.8M");
        assert_eq!(fmt_tokens(5_000_000), "5.0M");
        assert_eq!(fmt_tokens(200_000), "0.2M");
        assert_eq!(fmt_tokens(100_000), "0.1M");
        assert_eq!(fmt_tokens(99_999), "100k");
        assert_eq!(fmt_tokens(640), "640");
        assert_eq!(fmt_tokens(999_960_000), "1B");
        assert_eq!(fmt_tokens(24_600_000), "24.6M");
    }
}
