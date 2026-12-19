//! The Insights screen (board `Insights`): automation, friction, how sessions end, an AI estimate
//! of satisfaction and task outcome, and what is loaded versus used. The sample and the real data
//! fill the same `sample::insights::Data`, so there is one drawing path. Geometry is the board's
//! (`design/spec/Insights.md`): padding 24, a 12-column grid with 16 px gaps, two rows of equal
//! height, cards with 16 px of padding on top and 20 px at the sides, content bottom-aligned.
//! The `✦ AI estimate` badges open the AI analysis dialog (`Route::AiRun`).

use super::loaded;
use super::usage::{now_iso, Loader, Source};
use crate::sample::insights::{Ai, Data, Labels, Metric, Used};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::statecard::{self, Kind, Spec};
use crate::widgets::{
    aibadge,
    card::Card,
    glyph, header, icon, meter, paint_box, pill,
    record::{self, Element},
    text,
};
use egui::{epaint::StrokeKind, Align2, Color32, CornerRadius, Pos2, Rect, Ui, Vec2};
use kit_usage::ai::{self, Satisfaction};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// The padding in px from the content edge to the title and the cards.
const PAD: f32 = 24.0;
/// The space in px between the cards.
const GAP: f32 = 16.0;
/// The padding of a card at the left and the right, border included (2 + 20).
const CARD_X: f32 = 22.0;
/// The room between a card's bottom edge and its last line (16 padding + 2 border).
const CARD_BOTTOM: f32 = 18.0;
/// The width in px of the text column of a tile.
const TILE_TEXT_W: f32 = 233.0;
/// How long a read of the folders is used before they are read again.
pub const REFRESH_SECONDS: f64 = 10.0;
/// The most sessions one AI run labels, so one click never spends without a limit.
pub const RUN_CAP: usize = 50;

/// The 56 px number of a tile (`.big` with an inline font size).
const BIG56: TextStyle = TextStyle {
    face: Face::Display700,
    size: 56.0,
    line: 60.0,
    spacing_em: -0.02,
    upper: false,
};
/// The 14 px label of the big pills of the satisfaction tile.
const PILL14: TextStyle = TextStyle {
    face: Face::Sans600,
    size: 14.0,
    line: 16.0,
    spacing_em: 0.0,
    upper: false,
};

// ------------------------------------------------------------------------------------ the data

/// What the real folders gave: the data the screen draws, and what the AI run needs.
#[derive(Clone, Debug, Default)]
pub struct Live {
    /// The data of the screen.
    pub data: Data,
    /// Sessions with no AI label (id and transcript path), the ones a run would read; at most
    /// `RUN_CAP`.
    pub todo: Vec<(String, PathBuf)>,
    /// All sessions with no AI label (the figure of the dialog).
    pub unlabelled: usize,
    /// Whether the AI opt-in of Settings is on.
    pub opt_in: bool,
}

/// `n` out of `total` as whole percent, rounded.
pub fn pct(n: usize, total: usize) -> u32 {
    if total == 0 {
        0
    } else {
        ((n as f64 * 100.0 / total as f64).round()) as u32
    }
}

/// The path of the stored AI labels in the app's folder.
pub fn labels_path(dir: &std::path::Path) -> PathBuf {
    dir.join("ai-labels.json")
}

/// The path of the hand labels the owner wrote for the sample (`usage ai agree` reads the same
/// kind of file).
pub fn hand_path(dir: &std::path::Path) -> PathBuf {
    dir.join("ai-hand-labels.json")
}

/// The stored labels in `path`; none when the file is missing or cannot be read (nothing is
/// moved aside: looking writes nothing).
pub fn read_labels(path: &std::path::Path) -> ai::Labels {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// What the labels add up to, with the agreement against the hand labels.
pub fn labels_summary(l: &ai::Labels, hand: &ai::Labels) -> Labels {
    let n = l.by_session.len();
    let count = |f: &dyn Fn(&ai::Label) -> bool| l.by_session.values().filter(|x| f(x)).count();
    // one dimension at a time: the other one is made equal so only this one decides
    let one = |sat: bool| -> Option<(u32, usize)> {
        let proj = |src: &ai::Labels| ai::Labels {
            by_session: src
                .by_session
                .iter()
                .map(|(k, v)| {
                    let mut v = v.clone();
                    if sat {
                        v.outcome = ai::Outcome::Completed;
                    } else {
                        v.satisfaction = Satisfaction::Neutral;
                    }
                    (k.clone(), v)
                })
                .collect(),
        };
        ai::agreement(&proj(l), &proj(hand)).map(|(f, c)| ((f * 100.0).round() as u32, c))
    };
    Labels {
        labelled: n,
        completed: pct(count(&|x| x.outcome == ai::Outcome::Completed), n),
        partial: pct(count(&|x| x.outcome == ai::Outcome::Partial), n),
        abandoned: pct(count(&|x| x.outcome == ai::Outcome::Abandoned), n),
        satisfied: pct(count(&|x| x.satisfaction == Satisfaction::Satisfied), n),
        neutral: pct(count(&|x| x.satisfaction == Satisfaction::Neutral), n),
        disappointed: pct(count(&|x| x.satisfaction == Satisfaction::Disappointed), n),
        angry: pct(count(&|x| x.satisfaction == Satisfaction::Angry), n),
        outcome_agree: one(false),
        satisfaction_agree: one(true),
    }
}

/// The friction score of the board: errors and failed hooks per 100 tool calls, whole and at most
/// 100.
pub fn friction_score(per_100: f64) -> u32 {
    per_100.round().clamp(0.0, 100.0) as u32
}

/// The numbers of `kit_usage::insights::Insights` as the screen shows them. The automation is the
/// tool calls per prompt the CLI prints (`usage insights`), not a share.
pub fn from_insights(i: &kit_usage::insights::Insights) -> Data {
    Data {
        sessions: i.sessions,
        automation: Metric {
            value: i.automation.map(|a| format!("{a:.1}")),
            caption: "tool call cho mỗi lời nhắc".into(),
        },
        friction: i.friction_per_100.map(friction_score),
        ended: i.ended_cleanly_rate.map(|r| {
            (
                (r * 100.0).round() as u32,
                i.ended_cleanly,
                i.finished_sessions,
            )
        }),
        ..Default::default()
    }
}

/// "Used vs loaded" rows and the unused-items signal, from the rows of the Loaded screen.
fn used_rows(rows: &[crate::sample::loaded::Row]) -> (Vec<Used>, Vec<String>) {
    let of = |label: &str, kinds: &[&str]| {
        let all: Vec<_> = rows
            .iter()
            .filter(|r| kinds.contains(&r.kind.as_str()))
            .collect();
        let used = all.iter().filter(|r| r.used > 0).count();
        Used {
            label: label.into(),
            used,
            loaded: all.len(),
            frac: if all.is_empty() {
                0.0
            } else {
                used as f32 / all.len() as f32
            },
        }
    };
    let used = vec![
        of("Skills", &["skill"]),
        of("MCP servers", &["mcp"]),
        of("Plugins", &["plugin"]),
    ];
    let unused: Vec<_> = rows.iter().filter(|r| r.unused()).collect();
    let mut signals = Vec::new();
    if !unused.is_empty() {
        let measured: Vec<u64> = unused.iter().filter_map(|r| r.tokens).collect();
        signals.push(if measured.is_empty() {
            format!("{} mục chưa dùng", unused.len())
        } else {
            let plus = if measured.len() < unused.len() {
                "+"
            } else {
                ""
            };
            format!(
                "{} mục chưa dùng tốn {}{plus} tokens",
                unused.len(),
                loaded::fmt_k(measured.iter().sum())
            )
        });
    }
    (used, signals)
}

/// Reads the folders and gives what the screen draws and the AI run needs. `dir` is the app's
/// folder (`<home>/.claude/kanban-kit`); nothing is written.
pub fn read(
    loader: &mut Loader,
    project_dir: &std::path::Path,
    root: Option<&std::path::Path>,
    dir: Option<&std::path::Path>,
    include_sandbox: bool,
) -> Live {
    read_for(
        loader,
        project_dir,
        root,
        dir,
        include_sandbox,
        kit_core::Harness::Claude,
    )
}

/// Harness-aware variant of `read`.
pub fn read_for(
    loader: &mut Loader,
    project_dir: &std::path::Path,
    root: Option<&std::path::Path>,
    dir: Option<&std::path::Path>,
    include_sandbox: bool,
    harness: kit_core::Harness,
) -> Live {
    let opt_in = dir.is_some_and(|d| crate::store::ai_settings(d).enabled);
    let usage = loader.load();
    if let Some(n) = usage.note {
        return Live {
            data: Data {
                note: Some(n),
                ..Default::default()
            },
            opt_in,
            ..Default::default()
        };
    }
    let Some(idx) = loader.index() else {
        return Live {
            opt_in,
            ..Default::default()
        };
    };
    let ins = kit_usage::insights::compute_at(idx, include_sandbox, &now_iso(), 120);
    let mut data = from_insights(&ins);
    let labels = dir
        .map(|d| read_labels(&labels_path(d)))
        .unwrap_or_default();
    let todo_all: Vec<(String, PathBuf)> = idx
        .files
        .iter()
        .filter(|(_, e)| {
            !e.agg.is_subagent
                && !e.deleted
                && !e.agg.session_id.is_empty()
                && !labels.by_session.contains_key(&e.agg.session_id)
                && !kit_usage::report::is_sandbox(e.agg.cwd.as_deref())
        })
        .map(|(k, e)| {
            (
                e.agg.session_id.clone(),
                root.map(|r| r.join(k)).unwrap_or_else(|| PathBuf::from(k)),
            )
        })
        .collect();
    let unlabelled = todo_all.len();
    data.ai = Some(if !opt_in {
        Ai::Off
    } else if labels.by_session.is_empty() {
        Ai::NoLabels
    } else {
        let hand = dir.map(|d| read_labels(&hand_path(d))).unwrap_or_default();
        Ai::Labels(Box::new(labels_summary(&labels, &hand)))
    });
    let l = loaded::data::read_for(loader, project_dir, harness);
    let (used, signals) = used_rows(&l.rows);
    data.used = used;
    data.signals = signals;
    Live {
        data,
        todo: todo_all.into_iter().take(RUN_CAP).collect(),
        unlabelled,
        opt_in,
    }
}

/// The last read and the time it was made.
#[derive(Clone)]
struct Cached {
    /// What was asked for: the folders and the sandbox filter.
    key: (
        Option<PathBuf>,
        Option<PathBuf>,
        bool,
        PathBuf,
        Option<PathBuf>,
        bool,
    ),
    /// What the read gave.
    live: Arc<Live>,
    /// The time of the read, from the egui input clock.
    at: f64,
    /// The loader that keeps the index in memory.
    loader: Arc<Mutex<Loader>>,
}

/// The cache of the real read, shared by the frames.
#[derive(Clone)]
struct Slot(Arc<Mutex<Option<Cached>>>);

/// The egui id of the cache.
fn slot_id() -> egui::Id {
    egui::Id::unique("insights-live")
}

/// What the screen shows this frame: the sample under `--sample`, else the folders, read again
/// every `REFRESH_SECONDS` and after a run.
pub fn live_for(ui: &Ui, st: &State) -> Arc<Live> {
    if let Some(s) = &st.data.sample {
        return Arc::new(Live {
            data: s.insights.clone(),
            todo: Vec::new(),
            unlabelled: s.airun.confirm.unlabelled,
            opt_in: s.airun.opt_in,
        });
    }
    let key = (
        st.data.projects.clone(),
        st.data.index.clone(),
        st.data.no_index,
        st.project_dir.clone(),
        st.home.clone(),
        st.filters.show_sandbox,
    );
    let ctx = ui.ctx();
    let slot = ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(slot_id(), || Slot(Arc::new(Mutex::new(None))))
            .clone()
    });
    let now = ui.input(|i| i.time);
    let mut cache = slot.0.lock().unwrap_or_else(|p| p.into_inner());
    let stale = cache
        .as_ref()
        .is_none_or(|c| c.key != key || now - c.at >= REFRESH_SECONDS);
    if stale {
        let loader = match cache.take().filter(|c| c.key == key) {
            Some(c) => c.loader,
            None => Arc::new(Mutex::new(Loader::new(Source {
                projects: key.0.clone(),
                index: key.1.clone(),
                no_index: key.2,
                include_sandbox: key.5,
            }))),
        };
        let root = key
            .0
            .clone()
            .or_else(|| kit_core::paths::home_dir().map(|h| st.default_projects_dir(&h)));
        let dir = st.kit_dir();
        let live = {
            let mut l = loader.lock().unwrap_or_else(|p| p.into_inner());
            Arc::new(read_for(
                &mut l,
                &st.project_dir,
                root.as_deref(),
                dir.as_deref(),
                key.5,
                st.harness,
            ))
        };
        *cache = Some(Cached {
            key,
            live,
            at: now,
            loader,
        });
    }
    cache.as_ref().expect("just filled").live.clone()
}

/// Makes the next frame read the folders again (a run changed the labels).
pub fn invalidate(ctx: &egui::Context) {
    let slot: Option<Slot> = ctx.data_mut(|d| d.get_temp(slot_id()));
    if let Some(s) = slot {
        // the loader (and its index in memory) stays: only the read is made stale
        if let Some(c) = s.0.lock().unwrap_or_else(|p| p.into_inner()).as_mut() {
            c.at = f64::NEG_INFINITY;
        }
    }
}

// ------------------------------------------------------------------------------------ drawing

/// Draws the screen with the data of this frame.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let live = live_for(ui, st);
    draw(ui, st, content, &live.data);
    if !st.is_sample() {
        if let Some(spec) = ai_state(&live.data) {
            if statecard::notice(ui, content, &spec, 0) && spec.kind == Kind::AiOff {
                st.go(Route::Settings);
            }
        }
    }
}

/// The state card of the AI estimates: off, or some sessions without a label. `None` when there
/// is nothing to say (no session, or every session has its label).
pub fn ai_state(d: &Data) -> Option<Spec> {
    if d.sessions == 0 {
        return None;
    }
    match d.ai() {
        Ai::Off => Some(Spec::ai_off()),
        Ai::NoLabels => Some(Spec::no_labels(d.sessions, d.sessions)),
        Ai::Labels(l) if l.labelled < d.sessions => {
            Some(Spec::no_labels(d.sessions - l.labelled, d.sessions))
        }
        Ai::Labels(_) => None,
    }
}

/// Adds the element to the recording of the screen, when a recording is running.
fn rec(e: Element) {
    if record::active() {
        record::push(e);
    }
}

/// Paints `s` with its line box at `line` and records it as the board's DOM box `boxr` (which
/// can be wider or taller than the line).
pub(super) fn put(ui: &Ui, line: Pos2, boxr: Rect, s: &str, style: &TextStyle, color: Color32) {
    text::paint(ui, line, Align2::LEFT_TOP, s, style, color);
    rec(Element::new("text", boxr).text(s).font(
        style.face.css_family(),
        style.size,
        style.face.weight(),
    ));
}

/// A block text: its box is `w` wide and one line high.
pub(super) fn block(ui: &Ui, x: f32, y: f32, w: f32, s: &str, style: &TextStyle, color: Color32) {
    put(
        ui,
        Pos2::new(x, y),
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, style.line)),
        s,
        style,
        color,
    );
}

/// Splits the text into lines of at most `max` px, breaking between words.
pub fn wrap(ui: &Ui, s: &str, style: &TextStyle, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in s.split_whitespace() {
        let next = if cur.is_empty() {
            w.to_string()
        } else {
            format!("{cur} {w}")
        };
        if !cur.is_empty() && text::width(ui, &next, style) > max {
            out.push(std::mem::take(&mut cur));
            cur = w.to_string();
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A paragraph of lines wrapped to `w`, its top at `y`; recorded as one text, as the board holds
/// it. Returns the height it takes.
pub(super) fn para(
    ui: &Ui,
    x: f32,
    y: f32,
    w: f32,
    s: &str,
    style: &TextStyle,
    color: Color32,
) -> f32 {
    let lines = wrap(ui, s, style, w);
    for (i, l) in lines.iter().enumerate() {
        text::paint(
            ui,
            Pos2::new(x, y + i as f32 * style.line),
            Align2::LEFT_TOP,
            l,
            style,
            color,
        );
    }
    let h = lines.len() as f32 * style.line;
    rec(Element::new(
        "text",
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h)),
    )
    .text(s)
    .font(style.face.css_family(), style.size, style.face.weight()));
    h
}

/// How many lines `s` takes at width `w`.
fn lines_of(ui: &Ui, s: &str, style: &TextStyle, w: f32) -> usize {
    wrap(ui, s, style, w).len().max(1)
}

/// A 30 px pill with a 14 px label on a candy fill (the satisfaction tile). Returns its rect.
fn big_pill(ui: &Ui, pos: Pos2, label: &str, fill: Color32) -> Rect {
    let w = 2.0 * 11.0 + text::width(ui, label, &PILL14);
    let r = Rect::from_min_size(pos, Vec2::new(w, 30.0));
    paint_box(ui, r, fill, theme::BORDER_THIN, theme::RADIUS_PILL, 0.0);
    text::paint(
        ui,
        Pos2::new(r.min.x + 11.0, r.min.y + 7.0),
        Align2::LEFT_TOP,
        label,
        &PILL14,
        theme::INK,
    );
    rec(Element::new(
        "text",
        Rect::from_min_size(
            Pos2::new(r.min.x + 11.0, r.min.y + 7.0),
            Vec2::new(w - 22.0, 16.0),
        ),
    )
    .text(label)
    .font(PILL14.face.css_family(), PILL14.size, PILL14.face.weight()));
    rec(Element::new("pill", r)
        .text(label)
        .fill(fill)
        .border(theme::BORDER_THIN)
        .radius(theme::RADIUS_PILL)
        .font(PILL14.face.css_family(), PILL14.size, PILL14.face.weight()));
    r
}

/// The 12 px pill of the friction level: the board writes the dot as a `●` in the label, in ink.
fn level_pill(ui: &Ui, pos: Pos2, label: &str, tone: pill::Tone) {
    let w = 2.0 * 11.0 + glyph::width(ui, label, &theme::T_PILL);
    let r = Rect::from_min_size(pos, Vec2::new(w.round(), pill::HEIGHT));
    paint_box(
        ui,
        r,
        tone.soft(),
        theme::BORDER_THIN,
        theme::RADIUS_PILL,
        0.0,
    );
    glyph::label(
        ui,
        Pos2::new(r.min.x + 11.0, r.min.y + 4.0),
        label,
        &theme::T_PILL,
        theme::INK,
    );
    rec(Element::new("pill", r)
        .text(label)
        .fill(tone.soft())
        .border(theme::BORDER_THIN)
        .radius(theme::RADIUS_PILL)
        .font(
            theme::T_PILL.face.css_family(),
            theme::T_PILL.size,
            theme::T_PILL.face.weight(),
        ));
}

/// The tone and label of a friction score: up to 33 is low, up to 66 is middle, above is high.
pub fn friction_level(score: u32) -> (&'static str, pill::Tone) {
    match score {
        0..=33 => ("● Thấp", pill::Tone::Success),
        34..=66 => ("● Vừa", pill::Tone::Warning),
        _ => ("● Cao", pill::Tone::Danger),
    }
}

/// The subtitle under the title.
pub fn subtitle(d: &Data) -> String {
    if d.labelled() > 0 {
        format!(
            "Phân tích hiệu suất · {} phiên · {} đã gắn nhãn AI",
            d.sessions,
            d.labelled()
        )
    } else {
        format!("Phân tích hiệu suất · {} phiên", d.sessions)
    }
}

/// Draws the title, the tiles and the two bottom cards from the given data, without reading any
/// folder.
pub fn draw(ui: &mut Ui, st: &mut State, content: Rect, d: &Data) {
    let x0 = content.min.x + PAD;
    let width = content.max.x - PAD - x0;
    let title = header::draw(
        ui,
        Pos2::new(x0, content.min.y + 30.5),
        Route::Insights.title(),
        None,
    );
    loaded::bulb(
        ui,
        Rect::from_min_size(
            // 10 px after the title; the title is drawn about 2 px narrower than Chrome sets it
            Pos2::new(title.max.x + 12.0, title.min.y - 6.5),
            Vec2::splat(44.0),
        ),
    );
    let top = content.min.y + 117.0;
    if d.sessions == 0 {
        empty(ui, Pos2::new(x0, top), d);
        return;
    }
    let sub = subtitle(d);
    let sw = text::width(ui, &sub, &theme::T_BODY);
    put(
        ui,
        Pos2::new(x0, content.min.y + 77.0),
        Rect::from_min_size(
            Pos2::new(x0, content.min.y + 77.0),
            Vec2::new(sw, theme::T_BODY.line),
        ),
        &sub,
        &theme::T_BODY,
        theme::INK,
    );
    let row_h = (content.max.y - PAD - top - GAP) / 2.0;
    let col = (width - 11.0 * GAP) / 12.0;
    let span = |from: usize, n: usize| {
        (
            x0 + from as f32 * (col + GAP),
            n as f32 * col + (n as f32 - 1.0) * GAP,
        )
    };
    let tile = |from: usize, n: usize, row: usize| {
        let (x, w) = span(from, n);
        Rect::from_min_size(
            Pos2::new(x, top + row as f32 * (row_h + GAP)),
            Vec2::new(w, row_h),
        )
    };
    let mut go_ai = false;
    automation(ui, tile(0, 3, 0), d);
    friction(ui, tile(3, 3, 0), d);
    go_ai |= ended(ui, tile(6, 3, 0), d);
    go_ai |= satisfaction(ui, tile(9, 3, 0), d);
    used_card(ui, tile(0, 7, 1), d);
    signals(ui, tile(7, 5, 1), d);
    if go_ai {
        st.go(Route::AiRun);
    }
}

/// The tile title: `span.t-h3` on the top line of the card.
pub(super) fn tile_title(ui: &Ui, r: Rect, s: &str, w: f32) {
    block(
        ui,
        r.min.x + CARD_X,
        r.min.y + CARD_BOTTOM,
        w,
        s,
        &theme::T_H3,
        theme::INK,
    );
}

/// The Automation tile (butter): the number and what it counts.
fn automation(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default()
        .fill(theme::BUTTER)
        .show(ui, "insights-automation", r);
    let x = r.min.x + CARD_X;
    tile_title(ui, r, "Automation", TILE_TEXT_W);
    let bottom = r.max.y - CARD_BOTTOM;
    block(
        ui,
        x,
        bottom - 20.0,
        TILE_TEXT_W,
        &d.automation.caption,
        &theme::T_BODY_SM,
        theme::INK,
    );
    let big = d.automation.value.as_deref().unwrap_or("not recorded");
    let style = if d.automation.value.is_some() {
        BIG56
    } else {
        theme::T_H2
    };
    block(
        ui,
        x,
        bottom - 20.0 - style.line,
        TILE_TEXT_W,
        big,
        &style,
        theme::INK,
    );
}

/// The Friction tile: the score out of 100 and its level.
fn friction(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default().show(ui, "insights-friction", r);
    let x = r.min.x + CARD_X;
    tile_title(ui, r, "Friction score", TILE_TEXT_W);
    let bottom = r.max.y - CARD_BOTTOM;
    let Some(score) = d.friction else {
        block(
            ui,
            x,
            bottom - theme::T_H2.line,
            TILE_TEXT_W,
            "not recorded",
            &theme::T_H2,
            theme::INK,
        );
        return;
    };
    let (label, tone) = friction_level(score);
    level_pill(ui, Pos2::new(x, bottom - pill::HEIGHT), label, tone);
    // the number sits on the line above the pill (6 px apart); its box is the 71 px of the
    // font, the line box 60
    let num = score.to_string();
    let nw = text::width(ui, &num, &BIG56);
    let box_y = bottom - pill::HEIGHT - 72.0;
    put(
        ui,
        Pos2::new(x, box_y + 5.5),
        Rect::from_min_size(Pos2::new(x, box_y), Vec2::new(nw, 71.0)),
        &num,
        &BIG56,
        theme::INK,
    );
    let sx = x + nw + 3.45;
    let sy = box_y + 40.0;
    let sw = text::width(ui, "/ 100", &theme::T_BODY);
    put(
        ui,
        Pos2::new(sx, sy - 2.5),
        Rect::from_min_size(Pos2::new(sx, sy), Vec2::new(sw, 19.0)),
        "/ 100",
        &theme::T_BODY,
        theme::INK,
    );
}

/// The dashed rule above the AI estimate badge of a tile: 2 px, dashed, over `w`.
fn dashed_top(ui: &Ui, x: f32, y: f32, w: f32) {
    let st = egui::Stroke::new(2.0, theme::INK);
    let pts = [Pos2::new(x, y + 1.0), Pos2::new(x + w, y + 1.0)];
    ui.painter()
        .extend(egui::Shape::dashed_line(&pts, st, 6.0, 4.0));
}

/// The Ended cleanly tile: the share, the finished sessions, and below the AI estimate of the
/// task outcome. Returns true when the badge was clicked.
fn ended(ui: &mut Ui, r: Rect, d: &Data) -> bool {
    Card::default().show(ui, "insights-ended", r);
    let x = r.min.x + CARD_X;
    tile_title(ui, r, "Ended cleanly", TILE_TEXT_W);
    let small = &theme::T_BODY_SM;
    // the AI part is stacked up from the bottom
    let (outcome, agree): (String, String) = match d.ai() {
        Ai::Off => (
            "AI off".into(),
            "Kết quả task đang ẩn. Bật phân tích AI trong Settings.".into(),
        ),
        Ai::NoLabels => (
            "Chưa có nhãn AI".into(),
            "Bấm ✦ AI estimate để chạy phân tích.".into(),
        ),
        Ai::Labels(l) => (
            format!(
                "Kết quả task: {}% hoàn thành · {}% một phần · {}% bỏ dở",
                l.completed, l.partial, l.abandoned
            ),
            match l.outcome_agree {
                Some((p, n)) => format!(
                    "trên {} phiên đã gắn nhãn · khớp {p}% với {n} nhãn gắn tay",
                    l.labelled
                ),
                None => format!(
                    "trên {} phiên đã gắn nhãn · chưa có nhãn gắn tay",
                    l.labelled
                ),
            },
        ),
    };
    let mut y = r.max.y - CARD_BOTTOM - lines_of(ui, &agree, small, TILE_TEXT_W) as f32 * 20.0;
    para(ui, x, y, TILE_TEXT_W, &agree, small, theme::INK);
    y -= lines_of(ui, &outcome, small, TILE_TEXT_W) as f32 * 20.0 + 4.0;
    para(ui, x, y + 4.0, TILE_TEXT_W, &outcome, small, theme::INK);
    // the dashed rule (35 px high with the badge under it) and the badge
    let div = Rect::from_min_size(Pos2::new(x, y - 35.0), Vec2::new(TILE_TEXT_W, 35.0));
    dashed_top(ui, div.min.x, div.min.y, div.width());
    rec(Element::new("box", div).border(2.0));
    let clicked = aibadge::draw(
        ui,
        "ended-ai",
        Pos2::new(x, div.min.y + 11.0),
        "✦ AI estimate",
    )
    .on_hover_text("Chạy phân tích AI")
    .clicked();
    // the share and the finished sessions above the rule, 10 px apart
    let cap_y = div.min.y - 10.0 - 20.0;
    match d.ended {
        Some((p, ended, finished)) => {
            block(
                ui,
                x,
                cap_y,
                TILE_TEXT_W,
                &format!("{ended} / {finished} phiên"),
                small,
                theme::INK_SECONDARY,
            );
            block(
                ui,
                x,
                cap_y - BIG56.line,
                TILE_TEXT_W,
                &format!("{p}%"),
                &BIG56,
                theme::INK,
            );
        }
        None => {
            block(
                ui,
                x,
                cap_y,
                TILE_TEXT_W,
                "chưa có phiên nào kết thúc",
                small,
                theme::INK_SECONDARY,
            );
            block(
                ui,
                x,
                cap_y - theme::T_H2.line,
                TILE_TEXT_W,
                "not recorded",
                &theme::T_H2,
                theme::INK,
            );
        }
    }
    clicked
}

/// The Satisfaction tile (lavender): the AI estimate with its agreement and three pills. Returns
/// true when the badge was clicked.
fn satisfaction(ui: &mut Ui, r: Rect, d: &Data) -> bool {
    Card::default()
        .fill(theme::LAVENDER)
        .show(ui, "insights-satisfaction", r);
    let x = r.min.x + CARD_X;
    let tw = text::width(ui, "Satisfaction", &theme::T_H3);
    block(
        ui,
        x,
        r.min.y + CARD_BOTTOM,
        tw,
        "Satisfaction",
        &theme::T_H3,
        theme::INK,
    );
    let clicked = aibadge::draw(
        ui,
        "satisfaction-ai",
        Pos2::new(x, r.min.y + CARD_BOTTOM + 24.0),
        "✦ AI estimate",
    )
    .on_hover_text("Chạy phân tích AI")
    .clicked();
    let small = &theme::T_BODY_SM;
    let bottom = r.max.y - CARD_BOTTOM;
    match d.ai() {
        Ai::Labels(l) => {
            let rows = [
                (format!("{}% satisfied", l.satisfied), theme::MINT),
                (format!("{}% disappointed", l.disappointed), theme::CORAL),
                (format!("{}% angry", l.angry), theme::CORAL),
            ];
            for (i, (label, fill)) in rows.iter().enumerate() {
                let y = bottom - 30.0 - (2 - i) as f32 * 38.0;
                big_pill(ui, Pos2::new(x, y), label, *fill);
            }
            let agree = match l.satisfaction_agree {
                Some((p, n)) => format!(
                    "trên {} phiên đã gắn nhãn · khớp {p}% với {n} nhãn gắn tay · {}% trung tính",
                    l.labelled, l.neutral
                ),
                None => format!(
                    "trên {} phiên đã gắn nhãn · chưa có nhãn gắn tay · {}% trung tính",
                    l.labelled, l.neutral
                ),
            };
            let h = lines_of(ui, &agree, small, TILE_TEXT_W) as f32 * 20.0;
            para(
                ui,
                x,
                bottom - 30.0 - 76.0 - 6.0 - h,
                TILE_TEXT_W,
                &agree,
                small,
                theme::INK,
            );
        }
        other => {
            let (head, line) = if other == Ai::Off {
                (
                    "AI off",
                    "Satisfaction đang ẩn. Bật phân tích AI trong Settings.",
                )
            } else {
                (
                    "Chưa có nhãn AI",
                    "Chưa phiên nào có nhãn. Bấm ✦ AI estimate để chạy phân tích.",
                )
            };
            let h = lines_of(ui, line, small, TILE_TEXT_W) as f32 * 20.0;
            para(ui, x, bottom - h, TILE_TEXT_W, line, small, theme::INK);
            block(
                ui,
                x,
                bottom - h - 6.0 - theme::T_H2.line,
                TILE_TEXT_W,
                head,
                &theme::T_H2,
                theme::INK,
            );
        }
    }
    clicked
}

/// The Used vs loaded card: one track per kind of item.
fn used_card(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default().show(ui, "insights-used", r);
    let x = r.min.x + CARD_X;
    let w = r.width() - 2.0 * CARD_X;
    tile_title(ui, r, "Used vs loaded", w);
    let reduce = crate::widgets::motion::reduced(ui.ctx());
    for (i, u) in d.used.iter().enumerate() {
        let y = r.min.y + 52.0 + i as f32 * 50.0;
        let nw = text::width(ui, &u.label, &theme::T_BODY);
        block(ui, x, y, nw, &u.label, &theme::T_BODY, theme::INK);
        let count = format!("{} of {}", u.used, u.loaded);
        let cw = text::width(ui, &count, &theme::T_BODY_SM);
        put(
            ui,
            Pos2::new(x + w - cw, y + 2.0),
            Rect::from_min_size(Pos2::new(x + w - cw, y), Vec2::new(cw, 24.0)),
            &count,
            &theme::T_BODY_SM,
            theme::INK,
        );
        let track = Rect::from_min_size(Pos2::new(x, y + 24.0), Vec2::new(w, meter::HEIGHT));
        let progress = meter::grow(ui, ("insights-used", i), reduce);
        track_with_fill(ui, track, u.frac, progress);
    }
}

/// A `.track` with its `.fill`: the fill is ink-secondary with a 2 px ink end, square on the
/// right, and grows from the left (`nb-grow`).
fn track_with_fill(ui: &Ui, track: Rect, frac: f32, progress: f32) {
    paint_box(
        ui,
        track,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_PILL,
        0.0,
    );
    rec(Element::new("box", track)
        .fill(theme::BG_SURFACE)
        .border(theme::BORDER_BASE)
        .radius(theme::RADIUS_PILL));
    let inner = track.shrink(theme::BORDER_BASE);
    let full = Rect::from_min_size(
        inner.min,
        Vec2::new(inner.width() * frac.clamp(0.0, 1.0), inner.height()),
    );
    rec(Element::new("box", full).fill(theme::INK_SECONDARY));
    let w = full.width() * progress.clamp(0.0, 1.0);
    if w > 0.5 {
        let f = Rect::from_min_size(inner.min, Vec2::new(w, inner.height()));
        let left = (inner.height() / 2.0) as u8;
        let radius = CornerRadius {
            nw: left,
            sw: left,
            ne: 0,
            se: 0,
        };
        ui.painter().rect_filled(f, radius, theme::INK_SECONDARY);
        let cap = Rect::from_min_max(Pos2::new((f.max.x - 2.0).max(f.min.x), f.min.y), f.max);
        ui.painter().rect_filled(cap, 0.0, theme::INK);
        ui.painter().rect_stroke(
            track,
            CornerRadius::from(8u8),
            egui::Stroke::new(0.0, theme::INK),
            StrokeKind::Inside,
        );
    }
}

/// The mint card: the flower and the notable signals.
fn signals(ui: &mut Ui, r: Rect, d: &Data) {
    Card::default()
        .fill(theme::MINT)
        .show(ui, "insights-signals", r);
    let x = r.min.x + CARD_X;
    let w = r.width() - 2.0 * CARD_X;
    icon::draw(
        ui,
        Rect::from_min_size(Pos2::new(x, r.min.y + CARD_BOTTOM), Vec2::splat(84.0)),
        "flower",
    );
    let n = d.signals.len() as f32;
    let list_y = r.max.y - CARD_BOTTOM - n * 24.0;
    block(
        ui,
        x,
        list_y - 6.0 - 24.0,
        w,
        "Tín hiệu nổi bật",
        &theme::T_H3,
        theme::INK,
    );
    for (i, s) in d.signals.iter().enumerate() {
        let y = list_y + i as f32 * 24.0;
        ui.painter()
            .circle_filled(Pos2::new(x + 9.0, y + 12.0), 2.5, theme::INK);
        block(ui, x + 18.0, y, w - 18.0, s, &theme::T_BODY, theme::INK);
    }
    if d.signals.is_empty() {
        block(
            ui,
            x,
            r.max.y - CARD_BOTTOM - 24.0,
            w,
            "Chưa có tín hiệu nào nổi bật.",
            &theme::T_BODY,
            theme::INK,
        );
    }
}

/// The state card of the States board: a project with nothing to count, or a folder that could
/// not be read.
fn empty(ui: &mut Ui, o: Pos2, d: &Data) {
    let (title, body) = match &d.note {
        Some(n) => ("Không thể đọc log".to_string(), n.clone()),
        None => (
            "Dự án trống".to_string(),
            crate::widgets::statecard::empty_project_body(ui).to_string(),
        ),
    };
    let r = Rect::from_min_size(o, Vec2::new(277.0, 184.66));
    Card::default().show(ui, "insights-empty", r);
    let c = r.center().x;
    icon::draw(
        ui,
        Rect::from_min_size(Pos2::new(c - 20.0, r.min.y + 24.33), Vec2::splat(40.0)),
        "flower",
    );
    text::draw(
        ui,
        Pos2::new(c, r.min.y + 70.33 + 12.0),
        Align2::CENTER_CENTER,
        &title,
        &theme::T_H3,
        theme::INK,
    );
    for (i, l) in wrap(ui, &body, &theme::T_BODY_SM, 233.0).iter().enumerate() {
        text::left(
            ui,
            Pos2::new(r.min.x + 22.0, r.min.y + 100.33 + 20.0 * i as f32),
            l,
            &theme::T_BODY_SM,
            theme::INK,
        );
    }
}
