//! The AI analysis dialogs (board `AiRun`) over the Insights screen: the question before a run
//! (what it reads, what it costs), the run itself, and the stopped state with Retry. The board
//! draws the question and the stopped state side by side; `--sample` does the same from the
//! sample data, and real data shows one dialog at a time, by the phase of the run. The same
//! drawing code serves both: only the data and the number of dialogs differ. A run needs the AI
//! opt-in of Settings (Run stays disabled until it is on), and it spends money only after Run.

use super::insights::{self, para, put, wrap};
use crate::airun_run::{self, Progress, Run};
use crate::sample::airun::{Confirm, Stopped};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::{
    button::{self, Tint},
    icon, paint_box,
    record::{self, Element},
    text,
};
use egui::{Align2, Area, Context, Id, Order, Pos2, Rect, Sense, Ui, Vec2};
use kit_usage::ai;

/// The width of a modal.
const MODAL_W: f32 = 520.0;
/// The room between the modal's edge and its text (24 padding and the 2 px border).
const INSET: f32 = 26.0;
/// The width of the text column of a modal.
const BODY_W: f32 = MODAL_W - 2.0 * INSET;
/// The space between the two modals of the board.
const MODAL_GAP: f32 = 24.0;
/// The height of the question modal on the board.
const CONFIRM_H: f32 = 410.0;
/// The height of the stopped modal on the board.
const STOPPED_H: f32 = 336.0;
/// The model a run uses (`claude -p --model`); the stored labels name it.
pub const MODEL: &str = "haiku";
/// The model's full name, for the price.
pub const MODEL_FULL: &str = "claude-haiku-5-5";

/// The bold 15 px figure at the end of a row.
const BOLD15: TextStyle = TextStyle {
    face: Face::Sans700,
    size: 15.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 13 px text of the note boxes, on a 24 px line.
const NOTE: TextStyle = TextStyle {
    face: Face::Sans400,
    size: 13.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};

/// What the user clicked in a dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Run (or Retry): start labelling.
    Run,
    /// Cancel or Keep: close the dialog.
    Close,
    /// Stop the run in flight.
    Stop,
}

/// Where the dialog of a real run is.
#[derive(Clone, Default)]
enum Phase {
    /// The question, before anything runs.
    #[default]
    Confirm,
    /// A run is in flight.
    Running(Run),
    /// A run stopped: the progress it had and why.
    Stopped(Progress),
}

/// The egui id of the phase.
fn phase_id() -> Id {
    Id::unique("airun-phase")
}

/// The phase now (the question when none is stored).
pub fn phase_is_confirm(ctx: &Context) -> bool {
    !matches!(
        ctx.data(|d| d.get_temp::<Phase>(phase_id())),
        Some(Phase::Running(_)) | Some(Phase::Stopped(_))
    )
}

/// Whether a run is in flight.
pub fn is_running(ctx: &Context) -> bool {
    matches!(
        ctx.data(|d| d.get_temp::<Phase>(phase_id())),
        Some(Phase::Running(_))
    )
}

/// Back to the question, for the next time the dialog is opened.
fn forget(ctx: &Context) {
    ctx.data_mut(|d| d.remove_temp::<Phase>(phase_id()));
}

/// `0.3` as `$0.30`.
pub fn usd(v: f64) -> String {
    // a real cost under one cent is not "$0.00"
    if v > 0.0 && v < 0.005 {
        "dưới $0.01".to_string()
    } else {
        format!("${v:.2}")
    }
}

/// The question a real run asks: from the sessions that have no label, and the price of the model.
pub fn confirm_of(live: &insights::Live, scope: &str, today: &str) -> Confirm {
    let q = ai::quote(live.todo.len(), ai::TOKENS_PER_SESSION, MODEL_FULL, today);
    Confirm {
        unlabelled: live.unlabelled,
        total: live.data.sessions,
        scope: scope.into(),
        messages: q.messages_sent,
        model: MODEL_FULL.trim_start_matches("claude-").into(),
        usd: q.est_usd,
        tokens: q.est_input_tokens + q.est_output_tokens,
        real: true,
        capped_at: (live.unlabelled > live.todo.len()).then_some(live.todo.len()),
    }
}

/// The stopped state of a real run: what was read, what it cost (an estimate, `≈`) and what the
/// rest would cost.
pub fn stopped_of(p: &Progress, today: &str) -> Stopped {
    let rest = p.total.saturating_sub(p.done);
    // the calls that were answered and the ones answered with something unreadable were all paid for
    let paid = p.done + p.failed;
    let cost = |n: usize| {
        ai::quote(n, ai::TOKENS_PER_SESSION, MODEL_FULL, today)
            .est_usd
            .map(usd)
    };
    Stopped {
        done: p.done,
        total: p.total,
        reason: p
            .error
            .clone()
            .unwrap_or_else(|| airun_run::FAILED.to_string()),
        spent: cost(paid).map_or("chưa có giá".into(), |c| format!("≈ {c}")),
        remaining: match cost(rest) {
            Some(c) => format!("{rest} phiên ≈ {c}"),
            None => format!("{rest} phiên"),
        },
        sessions: p.done,
        real: true,
    }
}

/// The tokens as the dialog writes them: `300k`.
fn k(n: u64) -> String {
    if n >= 1_000 && n.is_multiple_of(1_000) {
        format!("{}k", n / 1_000)
    } else {
        super::loaded::fmt_k(n)
    }
}

/// Draws Insights under the scrim and the dialog or dialogs over it.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let live = insights::live_for(ui, st);
    insights::draw(ui, st, content, &live.data);
    let ctx = ui.ctx().clone();
    let frame = ctx.content_rect().shrink(2.0);
    let today = &super::usage::now_iso()[..10].to_string();
    // the scrim over the whole frame (recorded once; each modal records itself)
    if record::active() {
        record::push(Element::new("shape", frame).fill(theme::INK).named("scrim"));
    }
    let sample = st.data.sample.clone();
    let mut act: Option<Act> = None;
    Area::new(Id::unique("airun-overlay"))
        .order(Order::Foreground)
        .fixed_pos(frame.min)
        .constrain(false)
        .show(&ctx, |ui| {
            let scrim = ui.interact(frame, Id::unique("airun-scrim"), Sense::click());
            ui.painter().rect_filled(frame, 0.0, theme::SCRIM);
            let _ = scrim;
            if let Some(s) = &sample {
                // the board: both states, side by side
                let total_w = 2.0 * MODAL_W + MODAL_GAP;
                let x0 = frame.center().x - total_w / 2.0;
                let a = Rect::from_center_size(
                    Pos2::new(x0 + MODAL_W / 2.0, frame.center().y),
                    Vec2::new(MODAL_W, CONFIRM_H),
                );
                let b = Rect::from_center_size(
                    Pos2::new(x0 + MODAL_W * 1.5 + MODAL_GAP, frame.center().y),
                    Vec2::new(MODAL_W, STOPPED_H),
                );
                let ca = confirm_dialog(ui, a, &s.airun.confirm, s.airun.opt_in, None, "ai-q");
                let cb = stopped_dialog(ui, b, &s.airun.stopped, s.airun.opt_in, "ai-stopped");
                act = ca.or(cb);
                return;
            }
            let phase = ctx
                .data(|d| d.get_temp::<Phase>(phase_id()))
                .unwrap_or(Phase::Confirm);
            match phase {
                Phase::Confirm => {
                    let c = confirm_of(&live, "đang xem", today);
                    let can = live.opt_in && !live.todo.is_empty();
                    let extra = extras(ui, &c, live.opt_in, live.todo.is_empty(), st.harness);
                    let h = CONFIRM_H + 24.0 * extra.len() as f32;
                    let r = Rect::from_center_size(frame.center(), Vec2::new(MODAL_W, h));
                    act = confirm_dialog(ui, r, &c, can, Some(&extra), "ai-q");
                }
                Phase::Running(run) => {
                    let p = run.progress();
                    let r = Rect::from_center_size(frame.center(), Vec2::new(MODAL_W, 250.0));
                    act = running_dialog(ui, r, &p);
                }
                Phase::Stopped(p) => {
                    let s = stopped_of(&p, today);
                    let lines = wrap(ui, &s.reason, &theme::T_BODY_SM, BODY_W).len().max(1);
                    let h = STOPPED_H + 20.0 * (lines as f32 - 1.0);
                    let r = Rect::from_center_size(frame.center(), Vec2::new(MODAL_W, h));
                    act = stopped_dialog(ui, r, &s, live.opt_in, "ai-stopped");
                }
            }
        });
    // a running run is polled; its end moves the dialog on
    if let Some(Phase::Running(run)) = ctx.data(|d| d.get_temp::<Phase>(phase_id())) {
        let p = run.progress();
        if p.finished {
            insights::invalidate(&ctx);
            if p.error.is_some() {
                ctx.data_mut(|d| d.insert_temp(phase_id(), Phase::Stopped(p)));
            } else {
                forget(&ctx);
                close(st);
            }
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape)) && !is_running(&ctx);
    match act {
        Some(Act::Close) => {
            forget(&ctx);
            close(st);
        }
        None if escape => {
            forget(&ctx);
            close(st);
        }
        Some(Act::Stop) => {
            if let Some(Phase::Running(run)) = ctx.data(|d| d.get_temp::<Phase>(phase_id())) {
                run.cancel();
            }
        }
        Some(Act::Run) => {
            if st.is_sample() {
                return;
            }
            // Retry reads the labels again, so only what is still without a label is sent
            insights::invalidate(&ctx);
            let live = insights::live_for(ui, st);
            if !live.opt_in || live.todo.is_empty() {
                return;
            }
            let Some(dir) = st.kit_dir() else {
                return;
            };
            let repaint = ctx.clone();
            let model = match st.harness {
                kit_core::Harness::Claude => MODEL,
                kit_core::Harness::Antigravity => "flash_lite",
            };
            let run = airun_run::start_for(
                st.harness,
                airun_run::program_from_env_for(st.harness),
                live.todo.clone(),
                model.to_string(),
                today.to_string(),
                insights::labels_path(&dir),
                move || repaint.request_repaint(),
            );
            ctx.data_mut(|d| d.insert_temp(phase_id(), Phase::Running(run)));
        }
        None => {}
    }
}

/// Leaves the dialog: back to the screen it opened over.
fn close(st: &mut State) {
    if !st.go_back() {
        st.go(Route::Insights);
    }
}

/// The lines under the note of a real question: what is sent, and why Run is off.
fn extras(
    ui: &Ui,
    c: &Confirm,
    opt_in: bool,
    nothing: bool,
    harness: kit_core::Harness,
) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if let Some(n) = c.capped_at {
        v.push(format!(
            "Lần chạy này chỉ gồm {n} phiên đầu; chạy lại cho các phiên còn lại."
        ));
    }
    let cmd_note = match harness {
        kit_core::Harness::Claude => "Ước tính chỉ tính phần gửi đi. Mỗi lần gọi `claude -p` còn nạp ngữ cảnh khởi động riêng của nó, nên số thật có thể cao hơn.",
        kit_core::Harness::Antigravity => "Ước tính chỉ tính phần gửi đi. Mỗi lần gọi `agy -p` còn nạp ngữ cảnh khởi động riêng của nó, nên số thật có thể cao hơn.",
    };
    for l in wrap(ui, cmd_note, &NOTE, BODY_W) {
        v.push(l);
    }
    for l in wrap(ui, &format!("Gửi đi: {}", ai::WHAT_IS_SENT), &NOTE, BODY_W) {
        v.push(l);
    }
    if !opt_in {
        v.push("Phân tích AI đang tắt. Bật trong Cài đặt trước khi chạy.".into());
    } else if nothing {
        v.push("Không có phiên nào cần gắn nhãn.".into());
    }
    v
}

/// A modal: the box (a card of the board) at `r`.
fn modal(ui: &Ui, r: Rect) {
    paint_box(
        ui,
        r,
        theme::BG_SURFACE,
        theme::BORDER_BASE,
        theme::RADIUS_LG,
        theme::SHADOW_LG,
    );
    if record::active() {
        record::push(
            Element::new("card", r)
                .fill(theme::BG_SURFACE)
                .border(theme::BORDER_BASE)
                .radius(theme::RADIUS_LG)
                .shadow(theme::SHADOW_LG),
        );
    }
}

/// A row of a modal: the label at the left, the bold figure at the right, a 1 px rule under.
fn row(ui: &Ui, x: f32, y: f32, label: &str, value: &str) {
    let lw = text::width(ui, label, &theme::T_BODY);
    put(
        ui,
        Pos2::new(x, y),
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(lw, 24.0)),
        label,
        &theme::T_BODY,
        theme::INK,
    );
    let vw = text::width(ui, value, &BOLD15);
    let vx = x + BODY_W - vw;
    put(
        ui,
        Pos2::new(vx, y),
        Rect::from_min_size(Pos2::new(vx, y), Vec2::new(vw, 24.0)),
        value,
        &BOLD15,
        theme::INK,
    );
    ui.painter().line_segment(
        [Pos2::new(x, y + 32.5), Pos2::new(x + BODY_W, y + 32.5)],
        egui::Stroke::new(1.0, theme::INK),
    );
}

/// The width of a button: the board's own for its four labels (Chrome sets them a few px wider
/// than this font measures), else padding and label.
fn btn_w(ui: &Ui, label: &str) -> f32 {
    match label {
        "Hủy" => 62.81,
        "Thử lại" => 82.55,
        "Giữ kết quả" => 115.34,
        "Chạy, khoảng $0.30" => 178.53,
        _ => button::width(ui, label),
    }
}

/// Two buttons at the right edge: the secondary one and the main one. Returns what was clicked.
fn buttons(
    ui: &mut Ui,
    id: &str,
    right: f32,
    y: f32,
    secondary: (&str, Act),
    main: Option<(&str, Act, bool)>,
) -> Option<Act> {
    let mut act = None;
    let mut x = right;
    if let Some((label, a, enabled)) = main {
        let w = btn_w(ui, label);
        x -= w;
        let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 40.0));
        if button::draw_in(ui, (id, "main"), r, label, Tint::Lavender, enabled).clicked() {
            act = Some(a);
        }
        x -= 10.0;
    }
    let w = btn_w(ui, secondary.0);
    x -= w;
    let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 40.0));
    if button::draw_in(ui, (id, "secondary"), r, secondary.0, Tint::Secondary, true).clicked() {
        act = Some(secondary.1);
    }
    act
}

/// The cost line of the question: `khoảng $0.30 · 300k tokens`.
pub fn cost_line(c: &Confirm) -> String {
    if c.messages == 0 {
        return "chưa có gì để đọc".to_string();
    }
    match c.usd {
        Some(v) => format!("khoảng {} · {} tokens", usd(v), k(c.tokens)),
        None => format!("chưa có giá cho model này · {} tokens", k(c.tokens)),
    }
}

/// The question before a run. `extra` are the lines a real run adds under the note (what is
/// sent, why Run is off); the sample passes none and so keeps the board's height.
fn confirm_dialog(
    ui: &mut Ui,
    r: Rect,
    c: &Confirm,
    can_run: bool,
    extra: Option<&[String]>,
    id: &str,
) -> Option<Act> {
    modal(ui, r);
    let x = r.min.x + INSET;
    let y = r.min.y + INSET;
    let tw = text::width(ui, "Chạy phân tích AI?", &theme::T_H2);
    put(
        ui,
        Pos2::new(x, y),
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(tw, 30.0)),
        "Chạy phân tích AI?",
        &theme::T_H2,
        theme::INK,
    );
    para(
        ui,
        x,
        y + 34.0,
        BODY_W,
        "Một AI đọc tin nhắn của anh một lần và gắn nhãn. Chưa chạy gì cho tới khi anh bấm Chạy.",
        &theme::T_BODY_SM,
        theme::INK_SECONDARY,
    );
    let rows = [
        (
            "Phiên chưa có nhãn",
            if c.total == 0 {
                "chưa có phiên".to_string()
            } else {
                format!("{} / {} {}", c.unlabelled, c.total, c.scope)
            },
        ),
        (
            if c.real {
                "Phiên cần đọc"
            } else {
                "Tin nhắn cần đọc"
            },
            c.messages.to_string(),
        ),
        ("Model", c.model.clone()),
        ("Ước tính", cost_line(c)),
    ];
    for (i, (l, v)) in rows.iter().enumerate() {
        row(ui, x, y + 90.0 + i as f32 * 41.0, l, v.trim_end());
    }
    let note_y = y + 258.0;
    let note = if c.real {
        "Lưu: mức hài lòng, kết quả task, model và ngày của từng phiên. Không lưu nội dung."
    } else {
        "Lưu: nhãn, độ tin cậy và dấu vân tay của từng tin nhắn. Không lưu nội dung."
    };
    let h = para(ui, x, note_y, BODY_W, note, &NOTE, theme::INK);
    let mut by = note_y + h.max(48.0);
    if let Some(lines) = extra {
        for (i, l) in lines.iter().enumerate() {
            let col = if i + 1 == lines.len() && !can_run {
                theme::INK
            } else {
                theme::INK_SECONDARY
            };
            text::paint(
                ui,
                Pos2::new(x, by + i as f32 * 24.0),
                Align2::LEFT_TOP,
                l,
                &NOTE,
                col,
            );
            if record::active() {
                record::push(
                    Element::new(
                        "text",
                        Rect::from_min_size(
                            Pos2::new(x, by + i as f32 * 24.0),
                            Vec2::new(BODY_W, 24.0),
                        ),
                    )
                    .text(l)
                    .font(
                        NOTE.face.css_family(),
                        NOTE.size,
                        NOTE.face.weight(),
                    ),
                );
            }
        }
        by += 24.0 * lines.len() as f32;
    }
    let label = match c.usd {
        Some(v) if c.messages > 0 => format!("Chạy, khoảng {}", usd(v)),
        _ => "Chạy".to_string(),
    };
    buttons(
        ui,
        id,
        r.max.x - INSET,
        by + 12.0 - 0.0,
        ("Hủy", Act::Close),
        Some((&label, Act::Run, can_run)),
    )
}

/// The state of a run that stopped: how far it got, what it cost, what the rest would cost, and
/// Retry.
fn stopped_dialog(ui: &mut Ui, r: Rect, s: &Stopped, can_retry: bool, id: &str) -> Option<Act> {
    modal(ui, r);
    let x = r.min.x + INSET;
    let y = r.min.y + INSET;
    icon::draw(
        ui,
        Rect::from_min_size(Pos2::new(x, y), Vec2::splat(34.0)),
        "state-failed",
    );
    let unit = if s.real { "phiên" } else { "tin nhắn" };
    let title = format!("Dừng ở {unit} {} trên {}", s.done, s.total);
    let tw = text::width(ui, &title, &theme::T_H2);
    put(
        ui,
        Pos2::new(x + 44.0, y + 2.0),
        Rect::from_min_size(Pos2::new(x + 44.0, y + 2.0), Vec2::new(tw, 30.0)),
        &title,
        &theme::T_H2,
        theme::INK,
    );
    let ph = para(
        ui,
        x,
        y + 38.0,
        BODY_W,
        &s.reason,
        &theme::T_BODY_SM,
        theme::INK_SECONDARY,
    );
    let dy = ph - 20.0;
    row(ui, x, y + 74.0 + dy, "Đã chi", &s.spent);
    row(ui, x, y + 115.0 + dy, "Còn lại", &s.remaining);
    let note = if s.real {
        format!(
            "{} phiên đã có nhãn được giữ lại và ghi \"AI estimate\". Mỗi phiên là một lần gọi; nhãn được lưu ngay khi phiên xong, nên Thử lại chỉ gửi các phiên còn lại.",
            s.done
        )
    } else {
        format!(
            "{} tin nhắn đã có nhãn (trong {} phiên của lần chạy này) được giữ lại và ghi \"AI estimate\". Nhãn gắn theo từng tin; một phiên chỉ tính là đã gắn nhãn khi mọi tin của nó xong.",
            s.done, s.sessions
        )
    };
    para(ui, x, y + 160.0 + dy, BODY_W, &note, &NOTE, theme::INK);
    buttons(
        ui,
        id,
        r.max.x - INSET,
        y + 244.0 + dy,
        ("Giữ kết quả", Act::Close),
        Some(("Thử lại", Act::Run, can_retry)),
    )
}

/// The dialog of a run in flight: the count so far and Cancel.
fn running_dialog(ui: &mut Ui, r: Rect, p: &Progress) -> Option<Act> {
    modal(ui, r);
    let x = r.min.x + INSET;
    let y = r.min.y + INSET;
    let title = "Đang gắn nhãn…";
    let tw = text::width(ui, title, &theme::T_H2);
    put(
        ui,
        Pos2::new(x, y),
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(tw, 30.0)),
        title,
        &theme::T_H2,
        theme::INK,
    );
    para(
        ui,
        x,
        y + 34.0,
        BODY_W,
        "Đang đọc từng phiên. Bấm Dừng để dừng; các nhãn đã có vẫn được giữ.",
        &theme::T_BODY_SM,
        theme::INK_SECONDARY,
    );
    row(
        ui,
        x,
        y + 90.0,
        "Đã gắn nhãn",
        &format!("{} / {}", p.done, p.total),
    );
    let mut act = None;
    let w = button::width(ui, "Dừng");
    let b = Rect::from_min_size(
        Pos2::new(r.max.x - INSET - w, y + 158.0),
        Vec2::new(w, 40.0),
    );
    if button::draw_in(ui, "ai-stop", b, "Dừng", Tint::Secondary, true).clicked() {
        act = Some(Act::Stop);
    }
    act
}
