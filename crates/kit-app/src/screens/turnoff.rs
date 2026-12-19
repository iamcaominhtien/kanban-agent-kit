//! The Turn off dialog (board `Turnoff`): over the loaded screen, the exact edit `kanban-kit
//! disable <kind> <name> --json --dry-run` would make, then Cancel or the confirm button, which runs
//! the same command without `--dry-run`. The app never edits a configuration itself: it runs the
//! command and shows what it printed (`files[].path`, `files[].diff`, `notes[]`, `changed`).
//! Geometry is the board's (`design/spec/Turnoff.md`): a 640 x 650 modal in the middle, its text
//! starting 26 px inside.

use super::loaded::{self, data};
use crate::sample::loaded::Row;
use crate::sample::turnoff::{FileDiff, Preview};
use crate::state::{Route, State};
use crate::theme::{self, Face, TextStyle};
use crate::widgets::{
    button::{self, Tint},
    dialog, paint_box, pill,
    record::{self, Element},
    text,
};
use egui::{Align2, Context, Pos2, Rect, Ui, Vec2};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The 15 px monospace style of the command line in the dialog.
const MONO15: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 15.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 13 px monospace style of the scope path, on a 24 px line.
const MONO13_24: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 13.0,
    line: 24.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 13 px monospace style of the backup folder, on a 20 px line.
const MONO13: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 13.0,
    line: 20.0,
    spacing_em: 0.0,
    upper: false,
};
/// The 12 px monospace style of the diff lines, on a 19 px line.
const DIFF: TextStyle = TextStyle {
    face: Face::Mono500,
    size: 12.0,
    line: 19.0,
    spacing_em: 0.0,
    upper: false,
};

/// A monospace style for ASCII; the sans face of the same size for text with letters the
/// monospace font lacks.
fn pick(style: TextStyle, s: &str) -> TextStyle {
    if s.is_ascii() {
        style
    } else {
        TextStyle {
            face: Face::Sans500,
            ..style
        }
    }
}

/// The widths of the two buttons on the board (padding 16 and the label as Chrome sets it; egui
/// sets the same labels a few px narrower).
pub const CANCEL_W: f32 = 62.81;
/// The width in px of the confirm button of the dialog.
pub const CONFIRM_W: f32 = 122.39;

/// The diff area of the board: 13 lines of 19 px from 206 px below the dialog's text origin.
const DIFF_LINES: usize = 13;

// -------------------------------------------------------------------------------------- the row

/// The `--scope` the command takes for the scope of a row: `user` for the user, `project` for the
/// project (its local file) and for `local`; any other scope cannot be changed from here.
pub fn scope_flag(scope: &str) -> Option<&'static str> {
    match scope {
        "user" => Some("user"),
        "project" | "local" => Some("project"),
        _ => None,
    }
}

/// The label of a scope flag in the scope pill: User for user, else Project.
fn scope_label(flag: &str) -> &'static str {
    if flag == "user" {
        "User"
    } else {
        "Project"
    }
}

/// The key that names a row by its kind, name and scope; the off list uses it.
fn key_of(r: &Row) -> String {
    format!("{}:{}:{}", r.kind, r.name, r.scope)
}

/// The egui id under which the row of the open dialog is kept.
fn target_id() -> egui::Id {
    egui::Id::unique("turnoff-target")
}

/// The egui id under which the preview and the outcome of the dialog are kept.
fn run_id() -> egui::Id {
    egui::Id::unique("turnoff-run")
}

/// The egui id under which the items turned off in this run are kept.
fn off_id() -> egui::Id {
    egui::Id::unique("turnoff-off")
}

/// An item that was turned off in this run of the app, with the backup the command made.
#[derive(Clone, Debug, PartialEq)]
pub struct Off {
    /// The row key: kind, name and scope joined with colons.
    pub key: String,
    /// The backup copies that the command made for the write.
    pub backups: Vec<String>,
}

/// Forget the items turned off: after a new read the list no longer has them.
pub fn forget_offs(ctx: &Context) {
    ctx.data_mut(|d| d.remove_temp::<Vec<Off>>(off_id()));
}

/// The items turned off since the list was last read.
pub fn offs(ctx: &Context) -> Vec<Off> {
    ctx.data(|d| d.get_temp::<Vec<Off>>(off_id()))
        .unwrap_or_default()
}

/// Whether the row was turned off and the list has not been read again since.
pub fn is_off(ctx: &Context, r: &Row) -> bool {
    let k = key_of(r);
    offs(ctx).iter().any(|o| o.key == k)
}

/// Open the dialog for `row` (the Turn off button of the loaded screen).
pub fn open(ctx: &Context, st: &mut State, row: Row) {
    ctx.data_mut(|d| {
        d.insert_temp(target_id(), row);
        d.remove_temp::<Run>(run_id());
    });
    st.go(Route::Turnoff);
}

/// Remember that `row` was turned off and has not been read again (the loaded screen then shows
/// the "Đã tắt, chờ quét lại" state).
pub fn mark_off(ctx: &Context, row: &Row, backups: Vec<String>) {
    ctx.data_mut(|d| {
        let mut list = d.get_temp::<Vec<Off>>(off_id()).unwrap_or_default();
        list.push(Off {
            key: key_of(row),
            backups,
        });
        d.insert_temp(off_id(), list);
    });
}

/// The row the dialog is for, when one was chosen.
pub fn target(ctx: &Context) -> Option<Row> {
    ctx.data(|d| d.get_temp::<Row>(target_id()))
}

/// Closes the dialog and forgets its row and run; goes back to the route before it.
fn close(ctx: &Context, st: &mut State) {
    ctx.data_mut(|d| {
        d.remove_temp::<Row>(target_id());
        d.remove_temp::<Run>(run_id());
    });
    if !st.go_back() {
        st.route = Route::Loaded;
    }
}

// ------------------------------------------------------------------------------------ the command

/// The `kanban-kit` binary: `KANBAN_KIT_BIN`, else the one next to this program, else the one on
/// the PATH.
pub fn kit_bin() -> PathBuf {
    if let Some(p) = std::env::var_os("KANBAN_KIT_BIN").filter(|p| !p.is_empty()) {
        return p.into();
    }
    if let Some(p) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("kanban-kit")))
        .filter(|p| p.is_file())
    {
        return p;
    }
    "kanban-kit".into()
}

/// What the command printed, or why it did not run: a sentence that says what to do.
pub fn run_disable(
    bin: &Path,
    dir: &Path,
    row: &Row,
    scope: &str,
    dry_run: bool,
) -> Result<Preview, String> {
    run_disable_for(bin, dir, row, scope, dry_run, kit_core::Harness::Claude)
}

/// Harness-aware `kanban-kit disable` call (passes `--agent antigravity` for Antigravity).
pub fn run_disable_for(
    bin: &Path,
    dir: &Path,
    row: &Row,
    scope: &str,
    dry_run: bool,
    harness: kit_core::Harness,
) -> Result<Preview, String> {
    let mut cmd = Command::new(bin);
    cmd.current_dir(dir);
    if harness == kit_core::Harness::Antigravity {
        cmd.args(["--agent", "antigravity"]);
    }
    cmd.args(["disable", &row.kind, "--json", "--scope", scope]);
    if dry_run {
        cmd.arg("--dry-run");
    }
    // the name last, after `--`: a name that starts with a dash is still a name
    cmd.args(["--", &row.name]);
    let out = cmd.output().map_err(|e| {
        format!(
            "Không chạy được kanban-kit ({}: {e}). Cài kanban-kit hoặc đặt KANBAN_KIT_BIN, chưa ghi gì.",
            bin.display()
        )
    })?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err
            .lines()
            .find(|l| !l.trim().is_empty())
            .map(|l| l.trim().trim_start_matches("error:").trim())
            .unwrap_or("không có thông báo");
        return Err(format!(
            "{first}. Chưa ghi gì, kiểm tra file nói trên rồi thử lại."
        ));
    }
    let mut p = parse(&String::from_utf8_lossy(&out.stdout)).map_err(|e| {
        if dry_run {
            e
        } else {
            "kanban-kit trả về thứ không đọc được sau khi chạy: kiểm tra file cấu hình, có thể đã ghi."
                .to_string()
        }
    })?;
    // warnings the command prints on stderr (a running Claude Code may undo the change) come first
    let warn: Vec<String> = String::from_utf8_lossy(&out.stderr)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    p.notes.splice(0..0, warn);
    Ok(p)
}

/// The JSON of `kanban-kit disable --json`.
pub fn parse(json: &str) -> Result<Preview, String> {
    let v: serde_json::Value = serde_json::from_str(json)
        .map_err(|e| format!("kanban-kit trả về thứ không đọc được ({e}). Chưa ghi gì."))?;
    let strings = |k: &str| -> Vec<String> {
        v[k].as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let files = v["files"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|f| FileDiff {
                    path: f["path"].as_str().unwrap_or("").to_string(),
                    diff: f["diff"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(Preview {
        changed: v["changed"].as_bool().unwrap_or(false),
        files,
        notes: strings("notes"),
        backups: strings("backups"),
    })
}

/// The preview under `--sample`: the board's own for its first row, a small made-up one for the
/// others (the sample never runs a command or touches a file).
fn sample_preview(st: &State, row: &Row) -> Preview {
    let s = st.data.sample.as_ref().map(|s| s.turnoff.clone());
    let s = s.unwrap_or_default();
    if row.kind == "mcp" && row.name == "computer-use" {
        return s.preview;
    }
    let path = format!("{}/.claude/settings.local.json", s.project);
    let diff = format!(
        "--- a/{path}\n+++ b/{path}\n@@ -0,0 +1,5 @@\n+{{\n+  \"skillOverrides\": {{\n+    \"{}\": \"off\"\n+  }}\n+}}\n",
        row.name
    );
    Preview {
        changed: true,
        files: vec![FileDiff { path, diff }],
        notes: vec![],
        backups: vec![],
    }
}

// ------------------------------------------------------------------------------------- the dialog

/// What the dialog keeps between frames: the preview of one row and the outcome of the confirm.
#[derive(Clone)]
struct Run {
    /// The key of the row that the preview is for.
    key: String,
    /// The preview of the command, or the sentence that says why it did not run.
    preview: Result<Preview, String>,
    /// Set by a confirm that failed: shown instead of the notes, the dialog stays open.
    write_error: Option<String>,
    /// A confirm was sent: a second click does nothing.
    sent: bool,
}

impl Default for Run {
    fn default() -> Self {
        Run {
            key: String::new(),
            preview: Ok(Preview::default()),
            write_error: None,
            sent: false,
        }
    }
}

/// The preview of the row, from the sample or a dry run; kept until the dialog closes.
fn run_for(ctx: &Context, st: &State, row: &Row, flag: Option<&str>) -> Run {
    let key = key_of(row);
    if let Some(r) = ctx
        .data(|d| d.get_temp::<Run>(run_id()))
        .filter(|r| r.key == key)
    {
        return r;
    }
    let preview = match flag {
        None => Err("Phạm vi của mục này không đổi được từ đây.".to_string()),
        Some(_) if st.is_sample() => Ok(sample_preview(st, row)),
        Some(f) => run_disable_for(&kit_bin(), &st.project_dir, row, f, true, st.harness),
    };
    let run = Run {
        key,
        preview,
        write_error: None,
        sent: false,
    };
    ctx.data_mut(|d| d.insert_temp(run_id(), run.clone()));
    run
}

/// A neutral pill that reads "before → after": the arrow is drawn as a shape (the fonts of the
/// app have no arrow), the string is recorded whole, as the board writes it.
fn arrow_pill(ui: &Ui, pos: Pos2, before: &str, after: &str) -> Rect {
    let st = &theme::T_PILL;
    let gap = 3.0;
    let arrow = 10.0;
    let bw = text::width(ui, before, st);
    let aw = text::width(ui, after, st);
    let w = (2.0 * 11.0 + bw + aw + 2.0 * gap + arrow).round();
    let rect = Rect::from_min_size(pos.round(), Vec2::new(w, pill::HEIGHT));
    paint_box(
        ui,
        rect,
        theme::BG_MUTED,
        theme::BORDER_THIN,
        theme::RADIUS_PILL,
        0.0,
    );
    let ty = rect.min.y + 4.0;
    let x = rect.min.x + 11.0;
    text::paint(
        ui,
        Pos2::new(x, ty),
        Align2::LEFT_TOP,
        before,
        st,
        theme::INK,
    );
    let c = Pos2::new(x + bw + gap + arrow / 2.0, rect.center().y);
    let stroke = egui::Stroke::new(1.5, theme::INK);
    let p = ui.painter();
    p.line_segment([c - Vec2::new(4.5, 0.0), c + Vec2::new(4.5, 0.0)], stroke);
    p.line_segment([c + Vec2::new(5.0, 0.0), c + Vec2::new(1.5, -3.5)], stroke);
    p.line_segment([c + Vec2::new(5.0, 0.0), c + Vec2::new(1.5, 3.5)], stroke);
    text::paint(
        ui,
        Pos2::new(x + bw + 2.0 * gap + arrow, ty),
        Align2::LEFT_TOP,
        after,
        st,
        theme::INK,
    );
    let whole = format!("{before} → {after}");
    let font = |e: Element| e.font(st.face.css_family(), st.size, st.face.weight());
    rec(font(
        Element::new("pill", rect)
            .text(&whole)
            .fill(theme::BG_MUTED)
            .border(theme::BORDER_THIN)
            .radius(theme::RADIUS_PILL),
    ));
    rec(font(
        Element::new(
            "text",
            Rect::from_min_size(Pos2::new(x, ty), Vec2::new(w - 22.0, 16.0)),
        )
        .text(&whole),
    ));
    rect
}

/// `~` for the home folder at the start of a path.
fn tilde(p: &str) -> String {
    match kit_core::paths::home_dir() {
        Some(h) if p.starts_with(h.to_string_lossy().as_ref()) && !h.as_os_str().is_empty() => {
            format!("~{}", &p[h.to_string_lossy().len()..])
        }
        _ => p.to_string(),
    }
}

/// The edit of a plan: per file its path and the removed and added lines, without the hunk
/// headers and context that move when another program rewrites the file in between.
fn edit_of(files: &[FileDiff]) -> Vec<(String, Vec<String>)> {
    files
        .iter()
        .map(|f| {
            let lines = f
                .diff
                .lines()
                .filter(|l| {
                    (l.starts_with('-') && !l.starts_with("---"))
                        || (l.starts_with('+') && !l.starts_with("+++"))
                })
                .map(str::to_string)
                .collect();
            (f.path.clone(), lines)
        })
        .collect()
}

/// The command the dialog names, as the board writes it.
pub fn command_text(row: &Row, flag: &str) -> String {
    command_text_for(row, flag, kit_core::Harness::Claude)
}

/// The command the dialog names for `harness`.
pub fn command_text_for(row: &Row, flag: &str, harness: kit_core::Harness) -> String {
    // the name before the flags, as the board writes it; one that starts with a dash goes last,
    // after `--`, so the line can be pasted as it stands
    let dashed = row.name.starts_with('-');
    let agent = match harness {
        kit_core::Harness::Claude => "",
        kit_core::Harness::Antigravity => " --agent antigravity",
    };
    let mut s = format!("kanban-kit{agent} disable {}", row.kind);
    if !dashed {
        s += &format!(" {}", row.name);
    }
    if flag == "user" {
        s += " --scope user";
    }
    s += " --dry-run";
    if dashed {
        s += &format!(" -- {}", row.name);
    }
    s
}

/// Adds the element to the recording of the screen, when a recording is running.
fn rec(e: Element) {
    if record::active() {
        record::push(e);
    }
}

/// Words of `s` that fit in `max` px on a line that starts `first` px in; the rest wraps at `max`.
fn flow(ui: &Ui, s: &str, style: &TextStyle, first: f32, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    let mut cur = String::new();
    let mut room = first;
    for w in s.split_whitespace() {
        let next = if cur.is_empty() {
            w.to_string()
        } else {
            format!("{cur} {w}")
        };
        if !cur.is_empty() && text::width(ui, &next, style) > room {
            lines.push(std::mem::take(&mut cur));
            room = max;
            cur = w.to_string();
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Draws the loaded screen, then the Turn off dialog over it when a row is chosen.
pub fn show(ui: &mut Ui, st: &mut State, content: Rect) {
    let d = data::data_for(ui, st);
    loaded::draw(ui, st, content, &d);
    let ctx = ui.ctx().clone();
    // a screen opened without a click (`--screen Turnoff`) is for the first unused row
    let row = target(&ctx).or_else(|| {
        let unused = d.unused();
        unused
            .iter()
            .find(|r| loaded::block_reason(r).is_none())
            .or(unused.first())
            .map(|r| (*r).clone())
    });
    let Some(row) = row else {
        return;
    };
    let flag = scope_flag(&row.scope);
    let run = run_for(&ctx, st, &row, flag);
    let frame = ctx.content_rect().shrink(2.0);
    let project = match &st.data.sample {
        Some(s) => s.turnoff.project.clone(),
        None => st.project_dir.display().to_string(),
    };
    let sample_backup = match &st.data.sample {
        Some(s) => s.turnoff.backup_dir.clone(),
        None => String::new(),
    };
    // the scrim over the whole frame (the dialog widget paints it and records only the modal)
    rec(Element::new("shape", frame).fill(theme::INK).named("scrim"));
    let mut action: Option<bool> = None; // Some(true) confirm, Some(false) cancel
    let open = dialog::show(
        ui,
        "turnoff",
        frame,
        Vec2::new(640.0, 650.0),
        |ui, inner| {
            let o = inner.min + Vec2::splat(2.0);
            action = body(
                ui,
                o,
                &row,
                flag.unwrap_or(""),
                &run,
                &d,
                &project,
                &sample_backup,
                st.harness,
            );
        },
    );
    match action {
        Some(false) => close(&ctx, st),
        Some(true) => confirm(&ctx, st, &row, flag, &run),
        None if !open => close(&ctx, st),
        None => {}
    }
}

/// Run the command for real. On success the dialog closes and the row says it waits for a rescan;
/// on a failure the dialog stays open with the command's own sentence.
fn confirm(ctx: &Context, st: &mut State, row: &Row, flag: Option<&str>, run: &Run) {
    if run.sent {
        return;
    }
    let Some(flag) = flag else { return };
    ctx.data_mut(|d| {
        let mut r = run.clone();
        r.sent = true;
        d.insert_temp(run_id(), r);
    });
    let done = if st.is_sample() {
        Ok(Preview {
            backups: vec![],
            ..run.preview.clone().unwrap_or_default()
        })
    } else {
        run_disable_for(&kit_bin(), &st.project_dir, row, flag, false, st.harness)
    };
    match done {
        Ok(p) => {
            let differs = run
                .preview
                .as_ref()
                .ok()
                .is_some_and(|pv| !st.is_sample() && edit_of(&pv.files) != edit_of(&p.files));
            let backup = p.backups.first().cloned().unwrap_or_default();
            mark_off(ctx, row, p.backups);
            // notes the preview did not already show (a warning only the write prints)
            let fresh: Vec<String> = p
                .notes
                .iter()
                .filter(|n| {
                    !run.preview
                        .as_ref()
                        .is_ok_and(|pv| pv.notes.iter().any(|m| m == *n))
                })
                .cloned()
                .collect();
            if !differs && !fresh.is_empty() {
                // the command had something to say about the write (a running Claude Code may
                // undo it): keep the dialog so it is read; Hủy closes it
                let notes = fresh.join(" ");
                ctx.data_mut(|d| {
                    let mut r = run.clone();
                    r.sent = true;
                    r.write_error = Some(format!("Đã ghi. {notes}"));
                    d.insert_temp(run_id(), r);
                });
            } else if differs {
                // the file changed between the preview and the write: say so, keep the dialog
                ctx.data_mut(|d| {
                    let mut r = run.clone();
                    r.sent = true;
                    r.write_error = Some(format!(
                        "Đã ghi, nhưng nội dung khác bản xem trước (file đổi trong lúc xem). Bản sao lưu: {backup}. Kiểm tra lại file. {}",
                        fresh.join(" ")
                    ));
                    d.insert_temp(run_id(), r);
                });
            } else {
                close(ctx, st);
            }
        }
        Err(e) => ctx.data_mut(|d| {
            let mut r = run.clone();
            // one write per opening: Cancel and open the dialog again to try once more
            r.sent = true;
            r.write_error = Some(e);
            d.insert_temp(run_id(), r);
        }),
    }
}

/// Draw the text of the dialog from `o` (26 px inside the modal). Returns the button clicked.
#[allow(clippy::too_many_arguments)]
fn body(
    ui: &mut Ui,
    o: Pos2,
    row: &Row,
    flag: &str,
    run: &Run,
    d: &crate::sample::loaded::Data,
    project: &str,
    sample_backup: &str,
    harness: kit_core::Harness,
) -> Option<bool> {
    let w = 588.0;
    let at = |dy: f32| Pos2::new(o.x, o.y + dy);
    // the modal is a card of the board (the compare harness counts cards by this record)
    rec(Element::new(
        "card",
        Rect::from_min_size(o - Vec2::splat(26.0), Vec2::new(640.0, 650.0)),
    )
    .fill(theme::BG_SURFACE)
    .border(theme::BORDER_THICK)
    .radius(theme::RADIUS_LG)
    .shadow(theme::SHADOW_LG));
    let title = format!("Tắt {}?", row.name);
    let shown_title = loaded::fit(ui, &title, &theme::T_H2, w);
    let tr = text::paint(
        ui,
        at(0.0),
        Align2::LEFT_TOP,
        &shown_title,
        &theme::T_H2,
        theme::INK,
    );
    rec(Element::new("text", tr).text(&title).font(
        theme::T_H2.face.css_family(),
        theme::T_H2.size,
        theme::T_H2.face.weight(),
    ));
    // "Xem trước = kết quả của <command>. Chưa ghi gì cho tới khi anh xác nhận.": one paragraph
    // with a code span in it, recorded as the board holds it: the string without the span
    let cmd = command_text_for(row, flag, harness);
    let before = "Xem trước = kết quả của";
    let after = ". Chưa ghi gì cho tới khi anh xác nhận.";
    let whole = format!("{before} {after}");
    let mut y = 34.0;
    text::paint(
        ui,
        at(y),
        Align2::LEFT_TOP,
        before,
        &theme::T_BODY,
        theme::INK,
    );
    y += 24.0;
    // letters the monospace font lacks (Vietnamese) are set in the sans face; a command wider
    // than the dialog is cut (the whole text is recorded)
    let mono = pick(MONO15, &cmd);
    let shown_cmd = loaded::fit(ui, &cmd, &mono, w);
    let cw = text::width(ui, &shown_cmd, &mono);
    text::paint(ui, at(y), Align2::LEFT_TOP, &shown_cmd, &mono, theme::INK);
    rec(Element::new(
        "text",
        Rect::from_min_size(at(y + 2.0), Vec2::new(cw, 20.0)),
    )
    .text(&cmd)
    .font(mono.face.css_family(), mono.size, mono.face.weight()));
    let rest = flow(ui, after, &theme::T_BODY, w - cw, w);
    for (i, l) in rest.iter().enumerate() {
        let x = if i == 0 { o.x + cw } else { o.x };
        let ly = o.y + y + 24.0 * i as f32;
        text::paint(
            ui,
            Pos2::new(x, ly),
            Align2::LEFT_TOP,
            l,
            &theme::T_BODY,
            theme::INK,
        );
    }
    rec(
        Element::new("text", Rect::from_min_size(at(34.0), Vec2::new(w, 72.0)))
            .text(&whole)
            .font(
                theme::T_BODY.face.css_family(),
                theme::T_BODY.size,
                theme::T_BODY.face.weight(),
            ),
    );

    // the scope
    let lw = text::width(ui, "Phạm vi", &theme::T_LABEL);
    text::left(ui, at(122.0), "Phạm vi", &theme::T_LABEL, theme::INK);
    let pr = pill::draw(
        ui,
        at(118.0) + Vec2::new(lw + 10.0, 0.0),
        scope_label(flag),
        pill::Tone::Info,
        false,
    );
    let place = if flag == "user" {
        kit_core::paths::home_dir().map_or_else(String::new, |h| h.display().to_string())
    } else {
        project.to_string()
    };
    text::left(
        ui,
        Pos2::new(pr.max.x + 10.0, o.y + 118.0),
        &place,
        &pick(MONO13_24, &place),
        theme::INK,
    );

    // the notes of the command, or the error
    let note = match (&run.write_error, &run.preview) {
        (Some(e), _) => e.clone(),
        (None, Err(e)) => e.clone(),
        (None, Ok(p)) => p.notes.join(" "),
    };
    let lines = flow(ui, &note, &theme::T_BODY_SM, w, w);
    for (i, l) in lines.iter().take(2).enumerate() {
        let l = if i == 1 && lines.len() > 2 {
            loaded::fit(ui, &format!("{l} …"), &theme::T_BODY_SM, w)
        } else {
            l.clone()
        };
        text::paint(
            ui,
            at(154.0 + 20.0 * i as f32),
            Align2::LEFT_TOP,
            &l,
            &theme::T_BODY_SM,
            theme::INK_SECONDARY,
        );
    }
    if !note.is_empty() {
        rec(
            Element::new("text", Rect::from_min_size(at(154.0), Vec2::new(w, 40.0)))
                .text(&note)
                .font(
                    theme::T_BODY_SM.face.css_family(),
                    theme::T_BODY_SM.size,
                    theme::T_BODY_SM.face.weight(),
                ),
        );
    }

    // the diff, line by line
    let diff = match &run.preview {
        Ok(p) => p.files.clone(),
        Err(_) => vec![],
    };
    diff_lines(ui, at(206.0), w, &diff);

    // what it saves
    let mut x = o.x;
    let py = o.y + 465.0;
    let tok = row.tokens;
    if let Some(t) = tok {
        let r = pill::draw(
            ui,
            Pos2::new(x, py),
            &format!("−{} tokens", loaded::fmt_k(t)),
            pill::Tone::Success,
            false,
        );
        x = r.max.x + 10.0;
        let r = match d.start_tokens {
            Some(b) => {
                let a = b.saturating_sub(t);
                let side = if a <= d.limit {
                    "dưới giới hạn"
                } else {
                    "vẫn trên giới hạn"
                };
                arrow_pill(
                    ui,
                    Pos2::new(x, py),
                    &loaded::fmt_k(b),
                    &format!(
                        "{}, {side} {}",
                        loaded::fmt_k(a),
                        loaded::fmt_limit(d.limit)
                    ),
                )
            }
            None => pill::draw(
                ui,
                Pos2::new(x, py),
                "chưa đo start context của phiên nào",
                pill::Tone::Neutral,
                false,
            ),
        };
        x = r.max.x + 10.0;
    } else {
        let r = pill::draw(
            ui,
            Pos2::new(x, py),
            "chưa đo số token của mục này",
            pill::Tone::Neutral,
            false,
        );
        x = r.max.x + 10.0;
    }
    if d.running {
        pill::draw(
            ui,
            Pos2::new(x, py),
            "một phiên đang chạy trong dự án này",
            pill::Tone::Warning,
            true,
        );
    }

    // the backup
    let backup = match run.preview.as_ref().ok().and_then(|p| p.backups.first()) {
        Some(b) => b.clone(),
        None if !sample_backup.is_empty() => sample_backup.to_string(),
        None => tilde(&backup_dir(harness)),
    };
    let first = "Chỉ sửa đúng mục này, các khóa khác giữ nguyên. Bản sao lưu:";
    text::left(
        ui,
        at(501.0),
        first,
        &theme::T_BODY_SM,
        theme::INK_SECONDARY,
    );
    text::left(ui, at(523.0), &backup, &MONO13, theme::INK_SECONDARY);

    // Hủy and the confirm button
    let can = matches!(&run.preview, Ok(p) if p.changed) && !run.sent;
    let bw = CONFIRM_W;
    let cw2 = CANCEL_W;
    let right = o.x + w;
    let by = o.y + 558.0;
    let at_btn =
        |x: f32, w: f32| Rect::from_min_size(Pos2::new(x, by), Vec2::new(w, button::HEIGHT));
    let confirm = button::draw_in(
        ui,
        "turnoff-confirm",
        at_btn(right - bw, bw),
        "Tắt mục này",
        Tint::Coral,
        can,
    );
    // after a write the button closes the dialog; it cancels nothing any more
    let cancel = button::draw_in(
        ui,
        "turnoff-cancel",
        at_btn(right - bw - 10.0 - cw2, cw2),
        if run.sent { "Đóng" } else { "Hủy" },
        Tint::Secondary,
        true,
    );
    if cancel.clicked() {
        Some(false)
    } else if can && confirm.clicked() {
        Some(true)
    } else {
        None
    }
}

/// The backup folder in the home folder for `harness`, with a trailing slash.
fn backup_dir(harness: kit_core::Harness) -> String {
    let rel = match harness {
        kit_core::Harness::Claude => ".claude/backups/kanban-kit",
        kit_core::Harness::Antigravity => ".gemini/config/backups/kanban-kit",
    };
    kit_core::paths::home_dir().map_or_else(
        || format!("~/{rel}/"),
        |h| format!("{}/", h.join(rel).display()),
    )
}

/// The diff lines in 19 px boxes: `---`, `+++` and `@@` muted, a removed line on coral, an added
/// one on mint. A line wider than the dialog is cut; the whole text is recorded.
fn diff_lines(ui: &mut Ui, o: Pos2, w: f32, files: &[FileDiff]) {
    // a line wider than the dialog wraps, so the whole edit is on screen (a minified settings
    // file is one long line); a plan too long for 13 lines says how many lines are not shown
    let cw = text::width(ui, "0", &DIFF).max(1.0);
    let per = ((w / cw).floor() as usize).max(8);
    let mut vis: Vec<(String, &str, bool)> = Vec::new(); // (text, whole logical line, first piece)
    let mut logical = 0usize;
    for line in files.iter().flat_map(|f| f.diff.lines()) {
        logical += 1;
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            vis.push((String::new(), line, true));
        }
        for (k, c) in chars.chunks(per).enumerate() {
            vis.push((c.iter().collect(), line, k == 0));
        }
    }
    let shown = if vis.len() > DIFF_LINES {
        DIFF_LINES - 1
    } else {
        vis.len()
    };
    for (i, (piece, line, first)) in vis.iter().take(shown).enumerate() {
        let r = Rect::from_min_size(Pos2::new(o.x, o.y + 19.0 * i as f32), Vec2::new(w, 19.0));
        let head = line.starts_with("---") || line.starts_with("+++") || line.starts_with("@@");
        let bg = if head {
            None
        } else if line.starts_with('-') {
            Some(theme::CORAL_SOFT)
        } else if line.starts_with('+') {
            Some(theme::MINT_SOFT)
        } else {
            None
        };
        if let Some(c) = bg {
            paint_box(ui, r, c, 0.0, 0.0, 0.0);
            if *first {
                rec(Element::new("shape", r).fill(c).named("diff-line"));
            }
        }
        let color = if head {
            theme::INK_SECONDARY
        } else {
            theme::INK
        };
        text::paint(
            ui,
            r.min,
            Align2::LEFT_TOP,
            piece,
            &pick(DIFF, piece),
            color,
        );
        if *first {
            rec(Element::new("text", r).text(line.trim()).font(
                DIFF.face.css_family(),
                DIFF.size,
                DIFF.face.weight(),
            ));
        }
    }
    if vis.len() > DIFF_LINES {
        let r = Rect::from_min_size(
            Pos2::new(o.x, o.y + 19.0 * shown as f32),
            Vec2::new(w, 19.0),
        );
        let hidden = vis.len() - shown;
        let more = format!("… còn {hidden} dòng của {logical} dòng chưa hiện hết");
        text::left(ui, r.min, &more, &pick(DIFF, &more), theme::INK_SECONDARY);
    }
}
