//! The settings screen (board `Settings`): four cards on a 2 x 2 grid. Start context and sessions
//! (the limit, the warning level, the sandbox filter, grouping of worktrees), the AI analysis
//! opt-in, data and prices (the price table, the index path), look and motion. One drawing path:
//! `draw` takes a `Data`; `--sample` builds it from the board's figures, real data from the
//! stores (`store`), and an edit goes through `apply` either way. Nothing is written outside the
//! app's own files, and nothing at all under `--sample`.

use crate::sample::settings::{Data, PriceRow};
use crate::state::{Route, Settings, State};
use crate::store;
use crate::theme::{self, Face, TextStyle};
use crate::widgets::{
    button::{self, Tint},
    dialog, field, header, paint_box, pill, pillbtn,
    record::{self, Element},
    switch, text,
};
use egui::{vec2, Context, Id, Pos2, Rect, Ui};
use std::sync::{Arc, Mutex};

// ---- the board's grid (spec/Settings.md) ----
/// Padding of the content area, left, right and bottom.
const PAD: f32 = 24.0;
/// Gap between the cards.
const GAP: f32 = 16.0;
/// The grid starts 91 px under the top of the content (title 38 px at 30.5, then 16).
const GRID_Y: f32 = 91.0;
/// Distance from a card's edge to its text: 2 px border and 20 px padding.
const CARD_X: f32 = 22.0;
/// Distance from the top of a card to its title.
const CARD_Y: f32 = 18.0;
/// Centre of the first row inside a card, and the distance between rows.
const ROW0: f32 = 72.0;
/// Height of one row of a card.
const ROW: f32 = 44.0;
/// Width of the limit and warning fields.
const INPUT_W: f32 = 190.0;
/// Width of the box that shows the index path.
const INDEX_W: f32 = 270.0;
/// Width of the "Xem" button.
const XEM_W: f32 = 67.02;
/// Height of the AI note box.
const NOTE_H: f32 = 98.0;

/// Width of the price table dialog.
pub const PRICE_DIALOG_W: f32 = 760.0;
/// A price table read this many days ago or more is shown in the amber state.
pub const STALE_DAYS: i64 = 90;

/// The AI note: 14 px text on a 24 px line.
const T_NOTE: TextStyle = TextStyle {
    face: Face::Sans400,
    size: 14.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};

/// What a click or an edit asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// The limit field was committed with this text.
    Limit(String),
    /// The warning level field was committed with this text.
    Warning(String),
    /// The sandbox switch changed; true hides sandbox sessions.
    Sandbox(bool),
    /// The worktree switch changed; true groups them.
    Group(bool),
    /// The AI opt-in switch changed.
    Ai(bool),
    /// The reduce-motion switch changed.
    Motion(bool),
    /// The "Xem" button was pressed.
    OpenPrices,
    /// The price table was closed.
    ClosePrices,
    /// The active AI agent harness was switched in real mode.
    Agent(kit_core::Harness),
}

// ---- words ----

/// `25,000`: thousands with a comma, as the board writes the limit.
pub fn fmt_limit(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The number typed in a field: digits, or groups of three joined by one `,`, space or `_` (and a
/// `%`); anything else, a decimal point included, is not a number.
pub fn parse_number(s: &str) -> Option<u64> {
    let t = s.trim().trim_end_matches('%').trim();
    if t.is_empty() {
        return None;
    }
    let groups: Vec<&str> = if t.contains([',', ' ', '_']) {
        let sep = t.chars().find(|c| ",_ ".contains(*c))?;
        t.split(sep).collect()
    } else {
        vec![t]
    };
    let ok = groups
        .iter()
        .all(|g| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit()))
        && groups.iter().skip(1).all(|g| g.len() == 3)
        && groups[0].len() <= if groups.len() > 1 { 3 } else { usize::MAX };
    if !ok {
        return None;
    }
    groups.concat().parse().ok()
}

/// `12/2026` of a `YYYY-MM-DD` day.
pub fn month_year(day: &str) -> String {
    match (day.get(5..7), day.get(0..4)) {
        (Some(m), Some(y)) => format!("{m}/{y}"),
        _ => day.to_string(),
    }
}

/// Days since 1970-01-01 of a `YYYY-MM-DD` day, None when it is not one.
fn days_of(day: &str) -> Option<i64> {
    let y: i64 = day.get(0..4)?.parse().ok()?;
    let m: i64 = day.get(5..7)?.parse().ok()?;
    let d: i64 = day.get(8..10)?.parse().ok()?;
    // days since 1970-01-01 (H. Hinnant)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// The label of the price table button and whether it is in the amber state: `Cập nhật 12/2026`,
/// or `prices dated YYYY-MM-DD` once the table is `STALE_DAYS` days old or more.
pub fn price_label(price_day: &str, today: &str) -> (String, bool) {
    match (days_of(price_day), days_of(today)) {
        (Some(p), Some(t)) if t - p >= STALE_DAYS => (format!("prices dated {price_day}"), true),
        _ => (format!("Cập nhật {}", month_year(price_day)), false),
    }
}

/// The line under the sandbox switch: how many sessions are hidden or shown.
fn sandbox_line(d: &Data, hide: bool) -> String {
    match (d.sandbox, hide) {
        (None, _) => "đang tính".to_string(),
        (Some((_, 0)), _) => "Chưa có phiên nào".to_string(),
        (Some((h, t)), true) => format!("Đang ẩn {h} / {t} phiên"),
        (Some((h, _)), false) => format!("Đang hiện cả {h} phiên sandbox"),
    }
}

/// How the warning level is written: `90%`.
pub fn fmt_percent(p: u32) -> String {
    format!("{p}%")
}

// ---- data ----

/// Sandbox sessions and all sessions.
type Counts = Option<(usize, usize)>;
/// What the counts were read from: projects folder, index file, `--no-index`.
type CountKey = (Option<std::path::PathBuf>, Option<std::path::PathBuf>, bool);

#[derive(Default)]
/// The shared state of the thread that counts sessions.
struct Counter {
    /// What the current count belongs to.
    key: Option<CountKey>,
    /// The count, once it is in.
    counts: Counts,
    /// When the count was started, in seconds of the egui clock.
    started: f64,
    /// A count is being read now.
    reading: bool,
}

/// Sandbox sessions and all sessions, counted on a thread of their own (a large index never
/// stalls a frame); `None` until the count is in.
fn counts(ui: &Ui, st: &State) -> Counts {
    let key: CountKey = (
        st.data.projects.clone(),
        st.data.index.clone(),
        st.data.no_index,
    );
    let id = Id::unique("settings-counter");
    let now = ui.input(|i| i.time);
    let shared: Arc<Mutex<Counter>> = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Counter::default())))
            .clone()
    });
    let mut c = shared.lock().unwrap_or_else(|e| e.into_inner());
    let stale = c.key.as_ref() != Some(&key) || now - c.started >= 30.0;
    if stale && !c.reading {
        if c.key.as_ref() != Some(&key) {
            c.counts = None;
        }
        c.key = Some(key.clone());
        c.reading = true;
        c.started = now;
        let src = crate::screens::usage::Source {
            projects: key.0.clone(),
            index: key.1.clone(),
            no_index: key.2,
            include_sandbox: true,
        };
        let (ctx, s2) = (ui.ctx().clone(), shared.clone());
        std::thread::spawn(move || {
            let n = match crate::screens::usage::open_index(&src) {
                Ok(idx) => {
                    let rows = kit_usage::report::sessions(
                        &idx,
                        &crate::screens::usage::now_iso(),
                        crate::screens::usage::RUNNING_WINDOW_S,
                    );
                    (rows.iter().filter(|r| r.sandbox).count(), rows.len())
                }
                Err(_) => (0, 0),
            };
            let mut c = s2.lock().unwrap_or_else(|e| e.into_inner());
            if c.key.as_ref() == Some(&key) {
                c.counts = Some(n);
            }
            c.reading = false;
            ctx.request_repaint();
        });
    }
    c.counts
}

/// A path with the home folder written as `~`.
fn home_short(p: &std::path::Path, home: Option<std::path::PathBuf>) -> String {
    match home.and_then(|h| p.strip_prefix(&h).ok().map(|r| r.to_path_buf())) {
        Some(rest) => format!("~/{}", rest.display()).replace('\\', "/"),
        None => p.display().to_string(),
    }
}

/// The index path the screen shows: the real file, or why there is none.
fn index_text(st: &State) -> String {
    if st.data.no_index {
        return "không dùng index (--no-index)".to_string();
    }
    let home = st.home.clone().or_else(kit_core::paths::home_dir);
    let root = st
        .data
        .projects
        .clone()
        .or_else(|| home.as_ref().map(|h| st.default_projects_dir(h)));
    let path = st.data.index.clone().or_else(|| match st.harness {
        kit_core::Harness::Claude => {
            root.and_then(|r| crate::screens::usage::default_index_path(&r))
        }
        kit_core::Harness::Antigravity => home
            .as_ref()
            .map(|h| crate::store::dir_of_for(h, st.harness).join("usage-index.json")),
    });
    path.map_or_else(|| "chưa biết HOME".to_string(), |p| home_short(&p, home))
}

/// `13 thg 12` of an ISO time.
fn day_month(iso: &str) -> Option<String> {
    let m: u32 = iso.get(5..7)?.parse().ok()?;
    let d: u32 = iso.get(8..10)?.parse().ok()?;
    Some(format!("{d} thg {m}"))
}

/// The line under the AI switch: the last run and how many sessions have labels.
fn ai_last(dir: Option<&std::path::Path>, total: Option<usize>) -> String {
    let labels: Option<kit_usage::ai::Labels> = dir
        .and_then(|d| std::fs::read(d.join("ai-labels.json")).ok())
        .and_then(|b| serde_json::from_slice(&b).ok());
    let Some(l) = labels.filter(|l| !l.by_session.is_empty()) else {
        return crate::sample::settings::AI_NEVER.to_string();
    };
    let n = l.by_session.len();
    let last = l
        .by_session
        .values()
        .map(|x| x.labelled_at.as_str())
        .max()
        .and_then(day_month)
        .unwrap_or_default();
    match total {
        Some(t) => format!("Lần chạy gần nhất: {last}, {n} / {t} phiên có nhãn"),
        None => format!("Lần chạy gần nhất: {last}, {n} phiên có nhãn"),
    }
}

/// The data of this frame: the board's figures under `--sample`, else what the stores hold.
pub fn data_for(ui: &Ui, st: &State) -> Data {
    if let Some(s) = &st.data.sample {
        return s.settings.clone();
    }
    let dir = st.kit_dir();
    let sandbox = counts(ui, st);
    let mut d = Data {
        sandbox,
        index_path: index_text(st),
        today: crate::screens::usage::now_iso().chars().take(10).collect(),
        ..Data::default()
    };
    if let Some(dir) = &dir {
        d.limit = store::load_limit(dir);
        d.ai_enabled = store::ai_settings(dir).enabled;
    }
    if st.harness == kit_core::Harness::Antigravity {
        d.ai_model = "flash_lite".to_string();
    }
    d.ai_last = ai_last(dir.as_deref(), sandbox.map(|c| c.1));
    d
}

// ---- notes (what an edit that was refused says) ----

/// Where the refusal note is kept.
fn note_id() -> Id {
    Id::unique("settings-note")
}

/// Show `s` as the note of this screen, or clear it.
fn set_note(ctx: &Context, s: Option<String>) {
    ctx.data_mut(|d| {
        match s {
            Some(s) => {
                d.insert_temp(note_id(), s);
            }
            None => {
                d.remove_temp::<String>(note_id());
            }
        };
    });
}

/// The note to show, if any.
fn note(ctx: &Context) -> Option<String> {
    ctx.data(|d| d.get_temp::<String>(note_id()))
}

/// Where it is kept that the price table is open.
fn prices_id() -> Id {
    Id::unique("settings-prices-open")
}

/// Whether the price table is open.
pub fn prices_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(prices_id()))
        .unwrap_or(false)
}

// ---- acting ----

/// Write the app's settings (not under `--sample`); a failure is a note, and the change is kept in
/// memory for this run.
fn persist(ctx: &Context, st: &mut State) {
    if st.is_sample() {
        return;
    }
    let Some(dir) = st.kit_dir() else {
        set_note(
            ctx,
            Some("Chưa biết thư mục HOME, nên chưa lưu được cài đặt.".into()),
        );
        return;
    };
    match store::save_settings(&dir, &st.settings) {
        Ok(()) => {
            st.settings_problem = None;
            set_note(ctx, None);
        }
        Err(e) => set_note(
            ctx,
            Some(format!(
                "Không ghi được {}: {e}",
                store::settings_path(&dir).display()
            )),
        ),
    }
}

/// Carry out an action: validate, change the state and write the app's own files (not under `--sample`).
pub fn apply(ctx: &Context, st: &mut State, a: Action) {
    match a {
        Action::Limit(s) => {
            let Some(n) = parse_number(&s) else {
                set_note(ctx, Some("Nhập số token, ví dụ 25000. Chưa đổi gì.".into()));
                return;
            };
            let r = if let Some(sm) = st.data.sample.as_mut() {
                if n == 0 {
                    Err("Giới hạn phải lớn hơn 0 token. Chưa đổi gì.".to_string())
                } else {
                    sm.settings.limit = n;
                    Ok(())
                }
            } else if let Some(dir) = st.kit_dir() {
                store::set_limit(&dir, n)
            } else {
                Err("Chưa biết thư mục HOME, nên chưa lưu được giới hạn.".to_string())
            };
            set_note(ctx, r.err());
        }
        Action::Warning(s) => match parse_number(&s).filter(|n| (1..=100).contains(n)) {
            Some(n) => {
                st.settings.warning_percent = n as u32;
                set_note(ctx, None);
                persist(ctx, st);
            }
            None => set_note(
                ctx,
                Some(
                    "Mức cảnh báo là số từ 1 đến 100 (phần trăm của giới hạn). Chưa đổi gì.".into(),
                ),
            ),
        },
        Action::Sandbox(hide) => {
            st.settings.sandbox_filter = hide;
            st.apply_settings();
            persist(ctx, st);
        }
        Action::Group(on) => {
            st.settings.group_worktrees = on;
            persist(ctx, st);
        }
        Action::Motion(on) => {
            st.settings.reduce_motion = on;
            persist(ctx, st);
        }
        Action::Ai(on) => {
            let r = if let Some(sm) = st.data.sample.as_mut() {
                sm.settings.ai_enabled = on;
                Ok(())
            } else if let Some(dir) = st.kit_dir() {
                store::set_ai_enabled(&dir, on)
            } else {
                Err("Chưa biết thư mục HOME, nên chưa lưu được lựa chọn này.".to_string())
            };
            set_note(ctx, r.err());
        }
        Action::OpenPrices => ctx.data_mut(|d| {
            d.insert_temp(prices_id(), true);
        }),
        Action::ClosePrices => ctx.data_mut(|d| {
            d.remove_temp::<bool>(prices_id());
        }),
        Action::Agent(harness) => {
            if st.harness != harness {
                st.harness = harness;
                let home = st.home.clone().or_else(kit_core::paths::home_dir);
                st.data.projects = home.as_ref().map(|h| st.default_projects_dir(h));
                st.load_settings();
                crate::screens::insights::invalidate(ctx);
                set_note(ctx, None);
            }
        }
    }
}

// ---- drawing ----

/// Draw the screen of `st` in `content` and apply what the owner did.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let d = data_for(ui, st);
    let problem = st.settings_problem.clone();
    let mut settings = st.settings.clone();
    // the filter in use is the truth: another screen may have shown the sandbox sessions
    settings.sandbox_filter = !st.filters.show_sandbox;
    let acts = draw_with_agent(
        ui,
        &settings,
        &d,
        problem.as_deref(),
        content,
        (!st.is_sample()).then_some(st.harness),
    );
    for a in acts {
        apply(ui.ctx(), st, a);
    }
}

/// The card title at its place.
fn title(ui: &Ui, x: f32, card: Rect, s: &str) {
    text::left(
        ui,
        Pos2::new(x, card.min.y + CARD_Y),
        s,
        &theme::T_H3,
        theme::INK,
    );
}

/// A row label centred on `cy`.
fn label(ui: &Ui, x: f32, cy: f32, s: &str) -> Rect {
    text::left(ui, Pos2::new(x, cy - 12.0), s, &theme::T_BODY, theme::INK)
}

/// A paragraph of `style` wrapped to `w`, recorded as one string.
fn paragraph(ui: &Ui, pos: Pos2, w: f32, s: &str, style: &TextStyle) {
    let mut lines: Vec<String> = vec![String::new()];
    for word in s.split_whitespace() {
        let cur = lines.last_mut().expect("one line");
        let try_ = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if cur.is_empty() || text::width(ui, &try_, style) <= w {
            *cur = try_;
        } else {
            lines.push(word.to_string());
        }
    }
    for (i, l) in lines.iter().enumerate() {
        text::paint(
            ui,
            Pos2::new(pos.x, pos.y + i as f32 * style.line),
            egui::Align2::LEFT_TOP,
            l,
            style,
            theme::INK,
        );
    }
    if record::active() {
        record::push(
            Element::new(
                "text",
                Rect::from_min_size(pos, vec2(w, lines.len() as f32 * style.line)),
            )
            .text(s)
            .font(style.face.css_family(), style.size, style.face.weight()),
        );
    }
}

/// A switch right-aligned at `right`; `Some(new value)` when it was clicked.
fn switch_at(ui: &mut Ui, id: &str, right: f32, cy: f32, on: bool) -> Option<bool> {
    let mut v = on;
    let r = switch::draw(ui, id, Pos2::new(right - switch::SIZE.x, cy - 13.0), &mut v);
    r.changed().then_some(v)
}

/// Draw the screen for `d` in `content`; returns what the owner asked for.
pub fn draw(
    ui: &mut Ui,
    s: &Settings,
    d: &Data,
    problem: Option<&str>,
    content: Rect,
) -> Vec<Action> {
    draw_with_agent(ui, s, d, problem, content, None)
}

/// Draw the screen for `d` in `content`, optionally showing the live Agent switcher (`None` in `--sample`).
fn draw_with_agent(
    ui: &mut Ui,
    s: &Settings,
    d: &Data,
    problem: Option<&str>,
    content: Rect,
    agent: Option<kit_core::Harness>,
) -> Vec<Action> {
    let mut acts = Vec::new();
    let x0 = content.min.x + PAD;
    header::draw(
        ui,
        Pos2::new(x0, content.min.y + 30.5),
        Route::Settings.title(),
        Some("nav-settings"),
    );
    let w = (content.width() - 2.0 * PAD - GAP) / 2.0;
    let top = content.min.y + GRID_Y;
    let total = content.max.y - PAD - top - GAP;
    let h1 = (total * 1.2 / 2.2).round();
    let h2 = total - h1;
    let r = |col: f32, row: f32, h: f32| {
        Rect::from_min_size(
            Pos2::new(x0 + col * (w + GAP), top + row * (h1 + GAP)),
            vec2(w, h),
        )
    };
    let c1 = r(0.0, 0.0, h1);
    let c2 = r(1.0, 0.0, h1);
    let c3 = r(0.0, 1.0, h2);
    let c4 = r(1.0, 1.0, h2);
    for (i, (c, fill)) in [
        (c1, theme::BUTTER),
        (c2, theme::LAVENDER),
        (c3, theme::BG_SURFACE),
        (c4, theme::BG_SURFACE),
    ]
    .into_iter()
    .enumerate()
    {
        crate::widgets::card::Card::default()
            .fill(fill)
            .show(ui, ("settings-card", i), c);
    }
    let note_text = note(ui.ctx()).or_else(|| problem.map(str::to_string));

    // ---- Start context & Phiên
    let (x, right) = (c1.min.x + CARD_X, c1.max.x - CARD_X);
    title(ui, x, c1, "Start context & Phiên");
    let cy = |c: Rect, i: f32| c.min.y + ROW0 + ROW * i;
    label(ui, x, cy(c1, 0.0), "Giới hạn start-context");
    let f = Rect::from_min_size(
        Pos2::new(right - INPUT_W, cy(c1, 0.0) - 20.0),
        vec2(INPUT_W, field::HEIGHT),
    );
    if let Some(t) = field::draw(
        ui,
        "limit",
        f,
        &fmt_limit(d.limit),
        Some("tokens"),
        &d.limit.to_string(),
    ) {
        if parse_number(&t) != Some(d.limit) {
            acts.push(Action::Limit(t));
        }
    }
    label(ui, x, cy(c1, 1.0), "Cảnh báo ở mức");
    let f = Rect::from_min_size(
        Pos2::new(right - INPUT_W, cy(c1, 1.0) - 20.0),
        vec2(INPUT_W, field::HEIGHT),
    );
    if let Some(t) = field::draw(
        ui,
        "warning",
        f,
        &fmt_percent(s.warning_percent),
        None,
        &s.warning_percent.to_string(),
    ) {
        if parse_number(&t) != Some(u64::from(s.warning_percent)) {
            acts.push(Action::Warning(t));
        }
    }
    let c = cy(c1, 2.0);
    label(ui, x, c - 10.0, "Ẩn phiên sandbox");
    text::left(
        ui,
        Pos2::new(x, c + 2.0),
        &sandbox_line(d, s.sandbox_filter),
        &theme::T_BODY_SM,
        theme::INK,
    );
    if let Some(v) = switch_at(ui, "sandbox", right, c, s.sandbox_filter) {
        acts.push(Action::Sandbox(v));
    }
    let c = cy(c1, 3.0);
    label(ui, x, c, "Gộp worktree theo repository");
    if let Some(v) = switch_at(ui, "group", right, c, s.group_worktrees) {
        acts.push(Action::Group(v));
    }
    if let Some(n) = &note_text {
        paragraph(
            ui,
            Pos2::new(x, c1.min.y + 236.0),
            right - x,
            n,
            &theme::T_BODY_SM,
        );
    }

    // ---- Phân tích AI
    let (x, right) = (c2.min.x + CARD_X, c2.max.x - CARD_X);
    title(ui, x, c2, "Phân tích AI");
    let c = c2.min.y + 72.5;
    let lb = text::left(
        ui,
        Pos2::new(x, c2.min.y + 50.0),
        "Cho phép phân tích AI",
        &theme::T_BODY,
        theme::INK,
    );
    pill::draw(
        ui,
        Pos2::new(lb.max.x + 8.0, c2.min.y + 51.0),
        "Mặc định: tắt",
        pill::Tone::Neutral,
        false,
    );
    text::left(
        ui,
        Pos2::new(x, c2.min.y + 75.0),
        &d.ai_last,
        &theme::T_BODY_SM,
        theme::INK,
    );
    if let Some(v) = switch_at(ui, "ai", right, c, d.ai_enabled) {
        acts.push(Action::Ai(v));
    }
    let nb = Rect::from_min_size(Pos2::new(x, c2.min.y + 103.0), vec2(right - x, NOTE_H));
    paint_box(
        ui,
        nb,
        theme::BG_SURFACE,
        theme::BORDER_THIN,
        theme::RADIUS_MD,
        0.0,
    );
    if record::active() {
        record::push(
            Element::new("box", nb)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_THIN)
                .radius(theme::RADIUS_MD),
        );
    }
    let body = if d.ai_enabled {
        &d.ai_note
    } else {
        &d.ai_off_note
    };
    paragraph(
        ui,
        Pos2::new(nb.min.x + 13.0, nb.min.y + 13.0),
        nb.width() - 26.0,
        body,
        &T_NOTE,
    );
    pillbtn::draw(
        ui,
        "model",
        Pos2::new(x, c2.min.y + 209.0),
        &format!("Model: {}", d.ai_model),
        theme::BG_SURFACE,
    );

    // ---- Dữ liệu & Giá
    let (x, right) = (c3.min.x + CARD_X, c3.max.x - CARD_X);
    title(ui, x, c3, "Dữ liệu & Giá");
    let c = cy(c3, 0.0);
    label(ui, x, c, "Bảng giá model");
    let xem = Rect::from_min_size(Pos2::new(right - XEM_W, c - 16.0), vec2(XEM_W, 32.0));
    if button::draw_in(ui, "prices", xem, "Xem", Tint::Secondary, true).clicked() {
        acts.push(Action::OpenPrices);
    }
    let (plabel, stale) = if agent == Some(kit_core::Harness::Antigravity) {
        ("Không áp dụng".to_string(), false)
    } else {
        price_label(&d.price_date, &d.today)
    };
    let pw = pillbtn::width(ui, &plabel);
    pillbtn::draw(
        ui,
        "price-date",
        Pos2::new(xem.min.x - 8.0 - pw, c - 16.0),
        &plabel,
        if stale {
            theme::BUTTER
        } else {
            theme::BG_SURFACE
        },
    );
    let c = cy(c3, 1.0);
    label(ui, x, c, "Vị trí index");
    let ib = Rect::from_min_size(
        Pos2::new(right - INDEX_W, c - 20.0),
        vec2(INDEX_W, field::HEIGHT),
    );
    field::paint(ui, ib);
    let shown = fit_left(ui, &d.index_path, INDEX_W - 28.0);
    text::left(
        ui,
        Pos2::new(ib.min.x + 14.0, c - 10.0),
        &shown,
        &theme::T_MONO,
        theme::INK,
    );
    if let Some(current) = agent {
        let c = cy(c3, 2.0);
        label(ui, x, c, "Agent");
        let agy_w = pillbtn::width(ui, "Antigravity");
        let claude_w = pillbtn::width(ui, "Claude Code");
        let agy_pos = Pos2::new(right - agy_w, c - 16.0);
        let claude_pos = Pos2::new(agy_pos.x - 8.0 - claude_w, c - 16.0);
        let claude_fill = if current == kit_core::Harness::Claude {
            theme::BUTTER
        } else {
            theme::BG_SURFACE
        };
        let agy_fill = if current == kit_core::Harness::Antigravity {
            theme::BUTTER
        } else {
            theme::BG_SURFACE
        };
        if pillbtn::draw(ui, "agent-claude", claude_pos, "Claude Code", claude_fill).clicked() {
            acts.push(Action::Agent(kit_core::Harness::Claude));
        }
        if pillbtn::draw(ui, "agent-agy", agy_pos, "Antigravity", agy_fill).clicked() {
            acts.push(Action::Agent(kit_core::Harness::Antigravity));
        }
    }

    // ---- Giao diện & Chuyển động
    let (x, right) = (c4.min.x + CARD_X, c4.max.x - CARD_X);
    title(ui, x, c4, "Giao diện & Chuyển động");
    let c = cy(c4, 0.0);
    label(ui, x, c, "Reduce motion");
    if let Some(v) = switch_at(ui, "motion", right, c, s.reduce_motion) {
        acts.push(Action::Motion(v));
    }
    let c = cy(c4, 1.0);
    label(ui, x, c, "Theme");
    let tw = pillbtn::width(ui, "Paper Cream");
    pillbtn::draw(
        ui,
        "theme",
        Pos2::new(right - tw, c - 15.0),
        "Paper Cream",
        theme::BUTTER,
    );

    if prices_open(ui.ctx()) {
        let frame = ui.ctx().content_rect();
        if !prices_dialog(ui, frame, d, agent) {
            acts.push(Action::ClosePrices);
        }
    }
    acts
}

/// `s` cut from the left (with `…`) until it fits `w`: the end of a path is the part that tells
/// files apart.
fn fit_left(ui: &Ui, s: &str, w: f32) -> String {
    if text::width(ui, s, &theme::T_MONO) <= w {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    for from in 1..chars.len() {
        let t: String = std::iter::once('…')
            .chain(chars[from..].iter().copied())
            .collect();
        if text::width(ui, &t, &theme::T_MONO) <= w {
            return t;
        }
    }
    s.to_string()
}

/// A price as `$1.50`.
fn usd(v: f64) -> String {
    format!("${v:.2}")
}

/// The price table in a dialog: the rows of `kit-usage`'s table with the day they were read, or
/// an Antigravity note when Antigravity is selected. False once it was closed.
fn prices_dialog(ui: &mut Ui, frame: Rect, d: &Data, agent: Option<kit_core::Harness>) -> bool {
    if agent == Some(kit_core::Harness::Antigravity) {
        let mut closed = false;
        let open = dialog::show(
            ui,
            "prices",
            frame,
            vec2(PRICE_DIALOG_W, 260.0),
            |ui, inner| {
                let mut y = inner.min.y;
                text::left(
                    ui,
                    Pos2::new(inner.min.x, y),
                    "Bảng giá model (Antigravity)",
                    &theme::T_H3,
                    theme::INK,
                );
                y += 34.0;
                paragraph(
                    ui,
                    Pos2::new(inner.min.x, y),
                    inner.width(),
                    "Antigravity có ghi đầy đủ số token (input, output, cache đọc) và tên model trong transcript.jsonl nên các số liệu token là số thật. Tuy nhiên bảng giá tích hợp hiện chưa có đơn giá USD cho các model Antigravity/Gemini nên phần chi phí USD chưa được ước tính.",
                    &theme::T_BODY,
                );
                y += 78.0;
                text::left(
                    ui,
                    Pos2::new(inner.min.x, y),
                    "Các nhóm model Antigravity: pro, flash, flash_lite",
                    &theme::T_MONO,
                    theme::INK_SECONDARY,
                );
                let b = Rect::from_min_size(
                    Pos2::new(inner.max.x - 80.0, inner.max.y - 40.0),
                    vec2(80.0, 40.0),
                );
                if button::draw_in(ui, "prices-close", b, "Đóng", Tint::Secondary, true).clicked()
                {
                    closed = true;
                }
            },
        );
        return open && !closed;
    }
    let rows: &[PriceRow] = &d.prices;
    let h = 48.0 + 30.0 + 26.0 + 30.0 + rows.len() as f32 * 26.0 + 16.0 + 40.0;
    let mut closed = false;
    let open = dialog::show(ui, "prices", frame, vec2(PRICE_DIALOG_W, h), |ui, inner| {
        let mut y = inner.min.y;
        text::left(
            ui,
            Pos2::new(inner.min.x, y),
            "Bảng giá model",
            &theme::T_H3,
            theme::INK,
        );
        y += 30.0;
        text::left(
            ui,
            Pos2::new(inner.min.x, y),
            &format!(
                "Giá đọc ngày {}. USD cho 1 triệu token; chỉ dùng khi phiên không có cost-state.",
                d.price_date
            ),
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
        y += 26.0;
        let cols = [0.0, 290.0, 370.0, 450.0, 540.0, 630.0];
        for (c, h) in cols.iter().zip([
            "Model",
            "Input",
            "Output",
            "Cache đọc",
            "Ghi cache 5p",
            "Ghi cache 1h",
        ]) {
            text::left(
                ui,
                Pos2::new(inner.min.x + c, y),
                h,
                &theme::T_TH,
                theme::INK,
            );
        }
        y += 30.0;
        for r in rows {
            let cells = [
                r.model.clone(),
                usd(r.input),
                usd(r.output),
                usd(r.cache_read),
                usd(r.cache_write_5m),
                usd(r.cache_write_1h),
            ];
            for (c, t) in cols.iter().zip(cells) {
                text::left(
                    ui,
                    Pos2::new(inner.min.x + c, y + 3.0),
                    &t,
                    &theme::T_MONO,
                    theme::INK,
                );
            }
            y += 26.0;
        }
        let b = Rect::from_min_size(
            Pos2::new(inner.max.x - 80.0, inner.max.y - 40.0),
            vec2(80.0, 40.0),
        );
        if button::draw_in(ui, "prices-close", b, "Đóng", Tint::Secondary, true).clicked() {
            closed = true;
        }
    });
    open && !closed
}
