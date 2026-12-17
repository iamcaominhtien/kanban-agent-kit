//! The "Tools used" card of the Session page: five small cards (tools, skills, hooks, MCP servers,
//! subagents) with counts and errors; a click on a row filters the log.

use super::kit::{self, boxed, count_pill, put, r, warn_pill, M11, M12, S12_16, S12_16_600};
use super::View;
use crate::theme;
use crate::widgets::card::Card;
use crate::widgets::icon;
use crate::widgets::record::{self, Element};
use egui::{Id, Rect, Sense, Ui};
use kit_usage::session_view::Key;

/// What a click on a row asks the log to filter by.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// A `key:value` term.
    Term(Key, String),
    /// A free word.
    Word(String),
}

/// One row of a small card: a name, its calls and its errors.
pub struct Item {
    /// The name shown.
    pub name: String,
    /// Calls.
    pub calls: u64,
    /// Errors among them.
    pub errors: u64,
    /// What a click filters by.
    pub pick: Pick,
}

/// One small card's data.
pub struct Group {
    /// The heading.
    pub title: &'static str,
    /// The icon.
    pub icon: &'static str,
    /// Every item, most called first.
    pub items: Vec<Item>,
    /// The text when there is no item.
    pub empty: &'static str,
}

/// The five groups for the whole session, or for one agent.
pub fn groups(view: &View, only: Option<usize>) -> Vec<Group> {
    let u = view.log.used(only);
    let tools = u
        .tools
        .iter()
        .map(|(n, c, e)| Item {
            name: n.clone(),
            calls: *c,
            errors: *e,
            pick: Pick::Term(Key::Tool, n.clone()),
        })
        .collect();
    let skills = u
        .skills
        .iter()
        .map(|(n, c)| Item {
            name: n.clone(),
            calls: *c,
            errors: 0,
            pick: Pick::Term(Key::Skill, n.clone()),
        })
        .collect();
    let hooks = u
        .hooks
        .iter()
        .map(|(n, c, e)| Item {
            name: n.clone(),
            calls: *c,
            errors: *e,
            pick: Pick::Word(n.clone()),
        })
        .collect();
    let mcp = u
        .mcp
        .iter()
        .map(|(n, c, e)| Item {
            name: n.clone(),
            calls: *c,
            errors: *e,
            pick: Pick::Term(Key::Tool, n.clone()),
        })
        .collect();
    let subs = u
        .subagents
        .iter()
        .map(|(n, c)| Item {
            name: n.clone(),
            calls: *c,
            errors: 0,
            pick: Pick::Term(Key::Agent, n.clone()),
        })
        .collect();
    vec![
        Group {
            title: "Tools",
            icon: "kind-tool",
            items: tools,
            empty: "Chưa gọi tool nào",
        },
        Group {
            title: "Skills",
            icon: "kind-skill",
            items: skills,
            empty: "Chưa dùng skill nào",
        },
        Group {
            title: "Hooks",
            icon: "kind-hook",
            items: hooks,
            empty: "Chưa có hook nào chạy",
        },
        Group {
            title: "MCP servers",
            icon: "kind-mcp",
            items: mcp,
            empty: "Chưa dùng MCP server nào",
        },
        Group {
            title: "Subagents",
            icon: "agent-advisor",
            items: subs,
            empty: "Không có subagent",
        },
    ]
}

/// Draws one small card in `rect`; returns what its clicked row filters by.
fn small(ui: &mut Ui, rect: Rect, g: &Group, scope: &str) -> Option<Pick> {
    boxed(
        ui,
        rect,
        theme::BG_SURFACE,
        theme::BORDER_THIN,
        theme::RADIUS_MD,
        0.0,
        "box",
    );
    icon::draw(
        ui,
        r(rect.min.x + 9.0, rect.min.y + 7.0, 18.0, 18.0),
        g.icon,
    );
    put(
        ui,
        rect.min.x + 33.0,
        rect.min.y + 9.0,
        g.title,
        &S12_16_600,
        theme::INK,
    );
    let total: u64 = g.items.iter().map(|i| i.calls).sum();
    count_pill(
        ui,
        rect.max.x - 10.0,
        rect.min.y + 7.0,
        &total.to_string(),
        theme::BG_MUTED,
        18.0,
    );
    let mut picked = None;
    if g.items.is_empty() {
        put(
            ui,
            rect.min.x + 9.0,
            rect.min.y + 29.0,
            g.empty,
            &S12_16,
            theme::INK,
        );
        return None;
    }
    let shown = g.items.iter().take(3);
    let pill_zone = 31.0;
    for (k, it) in shown.enumerate() {
        let y = rect.min.y + 27.0 + 17.0 * k as f32;
        let row = r(rect.min.x + 4.0, y, rect.width() - 8.0, 17.0);
        let resp = ui.interact(
            row,
            Id::unique(("tools-row", scope, g.title, k)),
            Sense::click(),
        );
        if resp.hovered() {
            ui.painter().rect_filled(row, 4.0, theme::BG_MUTED);
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            picked = Some(it.pick.clone());
        }
        let name_w = rect.width() - 18.0 - 60.0;
        let name = if it.name.starts_with("mcp__") {
            kit::fit_mid(ui, &it.name, &M11, name_w.max(40.0))
        } else {
            kit::fit(ui, &it.name, &M11, name_w.max(40.0))
        };
        kit::plain(ui, egui::pos2(rect.min.x + 9.0, y), &name, &M11, theme::INK);
        if record::active() {
            let wide = (rect.width() - 18.0 - 6.0 - 44.0).max(40.0);
            let _ = wide;
            record::push(
                Element::new(
                    "text",
                    r(rect.min.x + 9.0, y, kit::tw(ui, &name, &M11), 24.0),
                )
                .text(&it.name)
                .font("JetBrains Mono", 11.0, 500),
            );
        }
        let right_edge = rect.max.x - 9.0 - pill_zone;
        if it.errors > 0 {
            let lab = format!("⚠{}", it.errors);
            let w = crate::widgets::glyph::width(ui, &lab, &kit::S10_12_600) + 14.0;
            warn_pill(ui, rect.max.x - 9.0 - w, y + 4.0, &lab);
            kit::in_cell(
                ui,
                r(rect.max.x - 9.0 - w - 6.0 - 24.0, y, 24.0, 24.0),
                &it.calls.to_string(),
                &M12,
                theme::INK,
                kit::Align::Right,
            );
        } else {
            kit::in_cell(
                ui,
                r(right_edge - 24.0, y, 24.0, 24.0),
                &it.calls.to_string(),
                &M12,
                theme::INK,
                kit::Align::Right,
            );
        }
    }
    if g.items.len() > 3 {
        let rest: u64 = g.items.iter().skip(3).map(|i| i.calls).sum();
        let more = g.items.len() - 3;
        let text = if g.title == "Hooks" {
            if more == 1 {
                format!("+{more} loại hook · {rest} lượt")
            } else {
                format!("+{more} loại hook")
            }
        } else {
            format!("+{more} khác · {rest} lượt")
        };
        put(
            ui,
            rect.min.x + 9.0,
            rect.min.y + 81.0,
            &text,
            &S12_16,
            theme::INK,
        );
    }
    picked
}

/// Draws the card into `card`; returns the row that was clicked.
pub fn draw(ui: &mut Ui, card: Rect, view: &View) -> Option<Pick> {
    Card::default().show(ui, "session-tools", card);
    let t = put(
        ui,
        card.min.x + 22.0,
        card.min.y + 18.0,
        "Tools used",
        &kit::H3,
        theme::INK,
    );
    let hint = if view.log.agents.len() <= 1 {
        "cả phiên · bấm một dòng để lọc log"
    } else {
        "cả phiên · số = lượt gọi · bấm để lọc log"
    };
    put(
        ui,
        t.max.x + 8.0,
        card.min.y + 22.0,
        hint,
        &kit::S12_20,
        theme::INK,
    );
    let gs = groups(view, None);
    let x0 = card.min.x + 22.0;
    let inner_w = card.width() - 44.0;
    let w3 = (inner_w - 11.0) / 3.0;
    let w2 = (inner_w - 6.0) / 2.0;
    let mut pick = None;
    for (i, g) in gs.iter().enumerate() {
        let rect = if i < 3 {
            r(x0 + i as f32 * (w3 + 5.5), card.min.y + 48.0, w3, 103.0)
        } else {
            r(
                x0 + (i - 3) as f32 * (w2 + 6.0),
                card.min.y + 157.0,
                w2,
                103.0,
            )
        };
        if let Some(p) = small(ui, rect, g, "all") {
            pick = Some(p);
        }
    }
    pick
}
