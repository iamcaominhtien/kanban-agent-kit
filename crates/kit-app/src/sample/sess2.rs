//! The `--sample` sessions of the Session page v2 and the Agent page: one small log per board
//! (the rows the board shows), the figures the board prints that no few rows could add up to, and
//! the page state each board starts in. Times are local, so the clock text matches the boards.

use crate::screens::sess2::{Fixed, Head, PageUi, Scene, View};
use crate::screens::session::{AgentRow, Detail};
use crate::screens::sessions::{CostCell, Status};
use chrono::TimeZone;
use kit_usage::session_log::{Agent, AgentState, Event, Level, SessionLog};
use kit_usage::session_view::{self, Query};
use kit_usage::transcript::ModelTotals;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Local time on 16 December 2026 (the board's date), in ms since the epoch.
fn t(h: u32, m: u32, s: u32) -> i64 {
    chrono::Local
        .with_ymd_and_hms(2026, 12, 16, h, m, s)
        .single()
        .map(|d| d.timestamp_millis())
        .unwrap_or(0)
}

/// An agent of a board: name, spawn number, id, state, first and last event, tokens, errors.
#[allow(clippy::too_many_arguments)]
fn agent(
    name: &str,
    seq: usize,
    id: &str,
    state: AgentState,
    span: Option<(i64, i64)>,
    tokens: u64,
    errors: u64,
) -> Agent {
    let mut tk = BTreeMap::new();
    tk.insert(
        "claude-opus-5-5".to_string(),
        ModelTotals {
            cache_read: tokens,
            ..Default::default()
        },
    );
    Agent {
        key: if seq == 0 {
            name.into()
        } else {
            format!("{name}#{seq:02}")
        },
        name: name.into(),
        id: id.into(),
        seq,
        model: Some("claude-opus-5-5".into()),
        span,
        state,
        tokens: tk,
        tools: BTreeMap::new(),
        skills: BTreeMap::new(),
        mcp: BTreeMap::new(),
        hooks: BTreeMap::new(),
        spawned: BTreeMap::new(),
        last_request_tokens: 0,
        notified: Default::default(),
        errors,
        day: "2026-12-16".into(),
    }
}

/// One event of a board.
fn ev(
    agent: usize,
    ts: i64,
    level: Level,
    kind: &str,
    summary: &str,
    tool: Option<&str>,
    reason: &str,
) -> Event {
    Event {
        ts,
        agent,
        level,
        kind: kind.into(),
        summary: summary.into(),
        detail: summary.into(),
        detail_chars: summary.chars().count(),
        tool: tool.map(str::to_string),
        skill: None,
        mcp: None,
        tool_use_id: None,
        reason: reason.into(),
    }
}

/// The eight lanes of the Session board: main and seven subagents.
fn lanes8() -> Vec<Agent> {
    let run = AgentState::Running;
    let done = AgentState::Done;
    vec![
        agent(
            "main",
            0,
            "",
            run,
            Some((t(2, 10, 0), t(4, 35, 0))),
            111_020_000,
            0,
        ),
        agent(
            "general-purpose",
            1,
            "9b1d2c3e4f5a",
            done,
            Some((t(2, 10, 41), t(2, 31, 20))),
            28_400_000,
            0,
        ),
        agent(
            "kk-advisor",
            2,
            "a3f1c2e90000",
            done,
            Some((t(2, 12, 8), t(2, 19, 41))),
            4_770_000,
            0,
        ),
        agent(
            "web-fetch",
            3,
            "c4d5e6f70000",
            done,
            Some((t(2, 33, 2), t(2, 34, 11))),
            270_000,
            0,
        ),
        agent(
            "kk-tester-writer",
            4,
            "d1e2f3a40000",
            done,
            Some((t(2, 41, 15), t(2, 58, 40))),
            16_200_000,
            0,
        ),
        agent(
            "plugin-dev:agent-creator-helper",
            5,
            "e7f8a9b00000",
            done,
            Some((t(2, 44, 0), t(2, 52, 30))),
            9_340_000,
            0,
        ),
        agent(
            "kk-tester-execute",
            6,
            "f2a3b4c50000",
            done,
            Some((t(3, 52, 10), t(4, 7, 55))),
            12_300_000,
            11,
        ),
        agent(
            "kk-advisor",
            7,
            "7d20b4c10000",
            run,
            Some((t(4, 34, 2), t(4, 35, 0))),
            380_000,
            0,
        ),
    ]
}

/// The figures the Session board prints for each lane (cost per agent).
fn costs8() -> Vec<Option<f64>> {
    vec![None, None, None, None, None, None, Some(14.80), None]
}

/// The error and warning rows the filtered boards show, for `kk-advisor` (agent index 2).
fn advisor_errors() -> Vec<Event> {
    vec![
        ev(
            2,
            t(2, 14, 52),
            Level::Error,
            "tool_use_error",
            "Edit: File has not been read yet. Read it first before writing to it.",
            Some("Edit"),
            "tool_use_error: lệnh bị chặn hoặc đầu vào không hợp lệ",
        ),
        ev(
            2,
            t(2, 15, 33),
            Level::Error,
            "tool_result",
            "WebFetch: is_error · 404 Not Found https://docs.rs/egui/0.40/egui/struct.Strokee.html",
            Some("WebFetch"),
            "is_error của tool không phải Bash",
        ),
        ev(
            2,
            t(2, 17, 48),
            Level::Error,
            "api_error",
            "API error 529 overloaded_error · thử lại lần 2/3 sau 8s",
            None,
            "isApiErrorMessage: lệnh gọi API thất bại",
        ),
        ev(
            2,
            t(2, 18, 30),
            Level::Error,
            "hook",
            "Stop hook rust_lint.py exit 2: dừng lượt (clippy: unused variable `sel`)",
            None,
            "preventedContinuation: hook đã dừng lượt",
        ),
    ]
}

/// The rows of the Session board in the range 02:30 to 02:58.
fn session_rows() -> Vec<Event> {
    let info = Level::Info;
    vec![
        ev(1, t(2, 31, 7), info, "assistant", "Mình đọc session.rs trước, rồi so với board Session để biết cái gì còn dùng được.", None, "lời của assistant"),
        ev(3, t(2, 33, 2), info, "hook", "PreToolUse:WebFetch · audit.sh · exit 0 · 0,1 s (không chặn)", None, "hook chạy bình thường"),
        ev(4, t(2, 41, 15), info, "thinking", "Cần ca cho khoảng chọn rỗng, khoảng ngược (kéo từ phải sang trái) và double-click đặt lại.", None, "suy nghĩ của assistant"),
        ev(4, t(2, 44, 52), Level::Warning, "tool_result", "Bash exit 1: cargo test -p kit-app --lib timeline:: (2 failed, 14 passed)", Some("Bash"), "Bash thoát với mã 1 (khác 0)"),
        ev(5, t(2, 46, 3), Level::Error, "tool_use_error", "Edit: File has not been read yet. Read it first before writing to it.", Some("Edit"), "tool_use_error: lệnh bị chặn hoặc đầu vào không hợp lệ"),
    ]
}

/// The tool, skill, hook and MCP counts of the whole Session board, put on main.
fn tools_of_session(a: &mut Agent) {
    let t = |a: &mut Agent, n: &str, c: u64, e: u64| {
        a.tools.insert(n.into(), (c, e));
    };
    t(a, "Bash", 96, 6);
    t(a, "Read", 60, 0);
    t(a, "Edit", 30, 2);
    for (n, c) in [
        ("Grep", 6),
        ("Glob", 4),
        ("Write", 3),
        ("WebFetch", 3),
        ("TodoWrite", 2),
        ("LS", 1),
        ("Fetch", 1),
        ("Notebook", 1),
        ("Skill", 0),
        ("Plan", 1),
    ] {
        if c > 0 {
            t(a, n, c, 0);
        }
    }
    for (n, c) in [
        ("kanban-ticket", 5),
        ("kk-verify", 3),
        ("kk-delegate", 2),
        ("kk-ship", 1),
    ] {
        a.skills.insert(n.into(), c);
    }
    a.hooks.insert("PostToolUse".into(), (41, 3));
    a.hooks.insert("PreToolUse".into(), (38, 0));
    a.hooks.insert("Stop".into(), (3, 1));
    a.hooks.insert("SubagentStart".into(), (1, 0));
    a.hooks.insert("UserPromptSubmit".into(), (1, 0));
    t(a, "mcp__kanban__ticket", 12, 0);
    t(a, "mcp__claude-in-chrome__navigate", 7, 0);
    t(a, "mcp__plugin_engineering_atlassian__getJiraIssue", 4, 1);
    t(a, "mcp__a__b", 2, 0);
    t(a, "mcp__a__c", 1, 0);
    for (n, c) in [
        ("kk-advisor", 2),
        ("kk-tester-writer", 1),
        ("kk-tester-execute", 1),
        ("general-purpose", 1),
        ("Plan", 1),
        ("Explore", 1),
    ] {
        a.spawned.insert(n.into(), c);
    }
}

/// The Detail (header pills) of a board's session.
pub fn detail(scene: Scene) -> Detail {
    let none = scene == Scene::SessionNone;
    let rows = |names: &[&str]| -> Vec<AgentRow> {
        names
            .iter()
            .enumerate()
            .map(|(i, n)| AgentRow {
                key: format!("{n}{i}"),
                name: (*n).into(),
                icon: crate::screens::session::icon_for(n).into(),
                tokens: 0,
                status: if i == names.len() - 1 && !none {
                    Status::Running
                } else {
                    Status::Done
                },
                start: 0.0,
                end: 1.0,
            })
            .collect()
    };
    if none {
        Detail {
            id: "9c4e12".into(),
            project: "docs-site".into(),
            status: Some(Status::Done),
            version: Some("2.1.345".into()),
            tokens: 1_200_000,
            cost: Some(CostCell::Estimate(1.84)),
            estimate: None,
            agents: rows(&["main"]),
            lines: Some((86, 12)),
            minutes: 52.0,
            events: Vec::new(),
        }
    } else {
        Detail {
            id: "bb4592".into(),
            project: "kanban-agent-kit".into(),
            status: Some(Status::Running),
            version: Some("2.1.345".into()),
            tokens: 182_680_000,
            cost: Some(CostCell::Estimate(214.30)),
            estimate: None,
            agents: rows(&[
                "main",
                "general-purpose",
                "kk-advisor",
                "web-fetch",
                "kk-tester-writer",
                "plugin-dev",
                "kk-tester-execute",
                "kk-advisor",
            ]),
            lines: Some((3120, 870)),
            minutes: 145.0,
            events: Vec::new(),
        }
    }
}

/// The agent the Agent page shows for a scene (an index into its log's agents).
pub fn agent_of(scene: Option<Scene>) -> Option<usize> {
    match scene {
        Some(Scene::Agent) => Some(1),
        Some(Scene::AgentIdle) => Some(2),
        _ => None,
    }
}

/// The 76-line text of the opened row of the LogExpanded board.
fn long_text() -> String {
    let mut s = String::from(
        "mcp__kanban__ticket: is_error · ValidationError: 25 validation errors for TicketInput",
    );
    for i in 0..25 {
        s.push_str(&format!(
            "\n  acceptance_criteria.{i}.text\n    Input should be a valid string [type=string_type, input_value=None, input_type=NoneType]\n      For further information visit https://errors.pydantic.dev/2.9/v/string_type"
        ));
    }
    s
}

/// The view of a board: its log, header, fixed figures and costs.
pub fn view(scene: Scene, d: &Detail) -> View {
    let mut agents = lanes8();
    let mut events: Vec<Event> = Vec::new();
    let mut fixed: Option<Fixed> = None;
    let mut loading = None;
    let mut costs = costs8();
    let mut calls: Vec<Option<(u64, u64)>> = Vec::new();
    let mut hover = None;
    let big = Some(Fixed {
        result: 1284,
        total: 48210,
        levels: [7, 31, 1246, 0],
        debug_all: 2341,
        rows: None,
    });
    match scene {
        Scene::SessionV2 | Scene::SessionV2Token => {
            tools_of_session(&mut agents[0]);
            events = session_rows();
            calls = vec![None, None, None, None, None, None, Some((104, 11))];
            fixed = big;
            hover = Some((
                6,
                672.0,
                if scene == Scene::SessionV2Token {
                    353.0
                } else {
                    289.0
                },
            ));
        }
        Scene::LogFiltered | Scene::LogEmpty => {
            events = advisor_errors();
            fixed = Some(Fixed {
                result: if scene == Scene::LogEmpty { 0 } else { 4 },
                total: 48210,
                levels: if scene == Scene::LogEmpty {
                    [0; 4]
                } else {
                    [4, 0, 0, 0]
                },
                debug_all: 2341,
                rows: None,
            });
        }
        Scene::LogExpanded => {
            let mut open = ev(0, t(2, 46, 40), Level::Error, "tool_result", "mcp__kanban__ticket: is_error · ValidationError: 25 validation errors for TicketInput", Some("mcp__kanban__ticket"), "is_error của tool không phải Bash");
            open.detail = long_text();
            open.detail_chars = 5200;
            open.tool_use_id = Some("toolu_01XqRtYuIoPaS9fE".into());
            events = vec![
                ev(3, t(2, 33, 2), Level::Info, "tool_use", "WebFetch https://docs.rs/egui/latest/egui/struct.Painter.html", Some("WebFetch"), "một lệnh gọi tool"),
                ev(4, t(2, 41, 15), Level::Info, "thinking", "Cần ca cho khoảng chọn rỗng, khoảng ngược (kéo từ phải sang trái) và double-click đặt lại.", None, "suy nghĩ của assistant"),
                ev(4, t(2, 44, 52), Level::Warning, "tool_result", "Bash exit 1: cargo test -p kit-app --lib timeline:: (2 failed, 14 passed)", Some("Bash"), "Bash thoát với mã 1 (khác 0)"),
                open,
                ev(0, t(2, 47, 30), Level::Warning, "permission", "Permission rejected: Bash rm -rf target (người dùng từ chối)", Some("Bash"), "người dùng từ chối cấp quyền"),
                ev(4, t(2, 51, 10), Level::Warning, "hook", "Stop · rust_lint.py · stderr 4 dòng, exit 1 · 9,8 s (không dừng lượt)", None, "hook ghi ra stderr hoặc thoát khác 0 và không dừng lượt"),
            ];
            fixed = big;
        }
        Scene::LogDebug => {
            let dbg = Level::Debug;
            let info = Level::Info;
            events = vec![
                ev(
                    0,
                    t(2, 31, 7),
                    dbg,
                    "api-request",
                    "POST /v1/messages · claude-opus-5-5 · in 41 208 · out 1 203 · 4.1s",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    0,
                    t(2, 31, 7),
                    dbg,
                    "data-flow-records",
                    "3 records: tool_use_summary, message_delta, usage",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    1,
                    t(2, 31, 9),
                    info,
                    "tool_use",
                    "Read crates/kit-app/src/screens/session.rs",
                    Some("Read"),
                    "một lệnh gọi tool",
                ),
                ev(
                    1,
                    t(2, 31, 9),
                    info,
                    "hook",
                    "PreToolUse:Read · audit.sh · exit 0 · 0,1 s",
                    None,
                    "hook chạy bình thường",
                ),
                ev(
                    1,
                    t(2, 31, 9),
                    dbg,
                    "api-request",
                    "POST /v1/messages · claude-sonnet-5-5 · in 8 412 · out 96 · 1.2s",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    1,
                    t(2, 31, 10),
                    dbg,
                    "file-history-snapshot",
                    "snapshot 3 files, 18.2 KB",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    3,
                    t(2, 33, 2),
                    info,
                    "tool_use",
                    "WebFetch https://docs.rs/egui/latest/egui/struct.Painter.html",
                    Some("WebFetch"),
                    "một lệnh gọi tool",
                ),
                ev(
                    3,
                    t(2, 33, 3),
                    dbg,
                    "data-flow-records",
                    "2 records: tool_use_summary, usage",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    4,
                    t(2, 41, 15),
                    info,
                    "thinking",
                    kit_usage::session_log::THINKING_DROPPED,
                    None,
                    "transcript không có phần thinking",
                ),
                ev(
                    4,
                    t(2, 41, 16),
                    dbg,
                    "api-request",
                    "POST /v1/messages · claude-sonnet-5-5 · in 22 007 · out 311 · 2.6s",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    4,
                    t(2, 44, 52),
                    Level::Warning,
                    "tool_result",
                    "Bash exit 1: cargo test -p kit-app --lib timeline:: (2 failed, 14 passed)",
                    Some("Bash"),
                    "Bash thoát với mã 1 (khác 0)",
                ),
                ev(
                    4,
                    t(2, 44, 52),
                    dbg,
                    "data-flow-records",
                    "4 records: tool_result, usage, stop_reason, cost",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    5,
                    t(2, 46, 3),
                    Level::Error,
                    "tool_use_error",
                    "Edit: File has not been read yet. Read it first before writing to it.",
                    Some("Edit"),
                    "tool_use_error: lệnh bị chặn hoặc đầu vào không hợp lệ",
                ),
                ev(
                    5,
                    t(2, 46, 3),
                    dbg,
                    "api-request",
                    "POST /v1/messages · claude-sonnet-5-5 · in 9 774 · out 54 · 0.9s",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    0,
                    t(2, 47, 30),
                    Level::Warning,
                    "permission",
                    "Permission rejected: Bash rm -rf target (người dùng từ chối)",
                    Some("Bash"),
                    "người dùng từ chối cấp quyền",
                ),
                ev(
                    4,
                    t(2, 51, 10),
                    dbg,
                    "file-history-snapshot",
                    "snapshot 5 files, 41.7 KB",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ),
                ev(
                    0,
                    t(2, 55, 48),
                    Level::Warning,
                    "compact",
                    "Context compacted: 168k → 24k tokens",
                    None,
                    "compact_boundary: cuộc trò chuyện đã được nén",
                ),
            ];
            fixed = Some(Fixed {
                result: 50551,
                total: 50551,
                levels: [7, 31, 1246, 2341],
                debug_all: 2341,
                rows: Some((1204, 1220)),
            });
        }
        Scene::LogLoading => {
            loading = Some((6, 8));
        }
        Scene::Agent => {
            agents = vec![
                agent(
                    "main",
                    0,
                    "",
                    AgentState::Running,
                    Some((t(2, 10, 0), t(4, 35, 0))),
                    0,
                    0,
                ),
                agent(
                    "kk-advisor",
                    7,
                    "a3f1c2e90000",
                    AgentState::Done,
                    Some((t(2, 12, 8), t(2, 19, 41))),
                    0,
                    4,
                ),
            ];
            let a = &mut agents[1];
            a.tokens.clear();
            a.tokens.insert(
                "claude-opus-5-5".into(),
                ModelTotals {
                    input: 41_200,
                    output: 18_900,
                    cache_read: 4_310_000,
                    cache_write_unsplit: 402_000,
                    ..Default::default()
                },
            );
            for (n, c, e) in [
                ("Read", 24, 0),
                ("Grep", 14, 0),
                ("Bash", 9, 2),
                ("WebFetch", 5, 1),
                ("Edit", 3, 1),
                ("Glob", 3, 0),
            ] {
                a.tools.insert(n.into(), (c, e));
            }
            a.skills.insert("kk-verify".into(), 1);
            a.tools.insert("mcp__kanban__ticket".into(), (2, 0));
            let mut v = vec![
                ev(1, t(2, 12, 8), Level::Info, "hook", "SubagentStart · log.sh · exit 0 · 0,1 s", None, "hook chạy bình thường"),
                ev(1, t(2, 12, 21), Level::Info, "thinking", "Board cũ có thẻ 'Sự kiện' ở đáy; v2 đưa sự kiện vào log nên phải bỏ thẻ đó, tránh trùng.", None, "suy nghĩ của assistant"),
            ];
            v.extend(advisor_errors().into_iter().map(|mut e| {
                e.agent = 1;
                e
            }));
            // the ticks of the activity strip: events of the agent that the log does not list (internal records)
            for s in [9u32, 91, 280, 407, 443] {
                v.push(ev(
                    1,
                    t(2, 12, 8) + s as i64 * 1000,
                    Level::Debug,
                    "thinking",
                    "internal",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ));
            }
            for s in [23u32, 41, 63, 109, 136, 154, 185, 226, 253, 299, 317, 366] {
                v.push(ev(
                    1,
                    t(2, 12, 8) + s as i64 * 1000,
                    Level::Debug,
                    "tool_use",
                    "internal",
                    None,
                    "bản ghi nội bộ của Claude Code",
                ));
            }
            v.sort_by_key(|e| e.ts);
            events = v;
            fixed = Some(Fixed {
                result: 58,
                total: 58,
                levels: [4, 3, 51, 0],
                debug_all: 212,
                rows: None,
            });
            costs = vec![None, Some(5.91)];
        }
        Scene::AgentIdle => {
            agents = vec![
                agent(
                    "main",
                    0,
                    "",
                    AgentState::Running,
                    Some((t(4, 0, 0), t(4, 35, 0))),
                    0,
                    0,
                ),
                agent(
                    "kk-advisor",
                    7,
                    "a3f1c2e90000",
                    AgentState::Done,
                    Some((t(4, 10, 0), t(4, 20, 0))),
                    0,
                    0,
                ),
                agent(
                    "kk-advisor",
                    12,
                    "7d20b4c10000",
                    AgentState::Running,
                    Some((t(4, 34, 2), t(4, 35, 0))),
                    0,
                    0,
                ),
            ];
            let a = &mut agents[2];
            a.tokens.clear();
            a.tokens.insert(
                "claude-opus-5-5".into(),
                ModelTotals {
                    input: 12_400,
                    output: 900,
                    cache_read: 310_000,
                    cache_write_unsplit: 60_000,
                    ..Default::default()
                },
            );
            events = vec![
                ev(2, t(4, 34, 2) + 2000, Level::Debug, "thinking", "internal", None, "bản ghi nội bộ của Claude Code"),
                ev(2, t(4, 34, 2) + 17000, Level::Debug, "thinking", "internal", None, "bản ghi nội bộ của Claude Code"),
                ev(2, t(4, 34, 2), Level::Info, "user", "Đánh giá board Agent v2: tên cột, thứ tự thẻ, và trạng thái rỗng có đủ không?", None, "lời của người dùng"),
                ev(2, t(4, 34, 3), Level::Info, "hook", "SubagentStart · log.sh · exit 0 · 0,1 s", None, "hook chạy bình thường"),
                ev(2, t(4, 34, 9), Level::Info, "thinking", kit_usage::session_log::THINKING_DROPPED, None, "transcript không có phần thinking"),
                ev(2, t(4, 34, 41) + 900, Level::Info, "assistant", "Mình thấy ba chỗ cần xem: thẻ Tool calls khi rỗng, khoảng cách giữa các thẻ token, và …", None, "lời của assistant"),
            ];
            fixed = Some(Fixed {
                result: 4,
                total: 4,
                levels: [0, 0, 4, 0],
                debug_all: 9,
                rows: None,
            });
            costs = vec![None, None, Some(0.41)];
        }
        Scene::SessionNone => {
            let mut m = agent(
                "main",
                0,
                "",
                AgentState::Done,
                Some((t(9, 12, 3), t(10, 4, 13))),
                1_200_000,
                0,
            );
            for (n, c, e) in [
                ("Bash", 62, 4),
                ("Read", 48, 0),
                ("Edit", 21, 0),
                ("Grep", 3, 0),
                ("Glob", 2, 0),
                ("Write", 1, 0),
                ("WebFetch", 1, 0),
                ("TodoWrite", 1, 0),
                ("LS", 1, 0),
            ] {
                m.tools.insert(n.into(), (c, e));
            }
            m.skills.insert("kk-verify".into(), 1);
            m.hooks.insert("PostToolUse".into(), (6, 1));
            m.hooks.insert("PreToolUse".into(), (6, 0));
            m.hooks.insert("UserPromptSubmit".into(), (1, 0));
            m.hooks.insert("Stop".into(), (1, 0));
            m.tools.insert("mcp__kanban__ticket".into(), (3, 0));
            agents = vec![m];
            events = vec![
                ev(
                    0,
                    t(9, 12, 3),
                    Level::Info,
                    "user",
                    "Sửa lỗi chính tả trong trang cài đặt và chạy lại trình kiểm tra liên kết.",
                    None,
                    "lời của người dùng",
                ),
                ev(
                    0,
                    t(9, 12, 5),
                    Level::Info,
                    "hook",
                    "UserPromptSubmit · context.sh · exit 0 · 0,2 s",
                    None,
                    "hook chạy bình thường",
                ),
                ev(
                    0,
                    t(9, 12, 10),
                    Level::Info,
                    "thinking",
                    "Chỉ cần sửa văn bản và chạy lint, không cần subagent.",
                    None,
                    "suy nghĩ của assistant",
                ),
                ev(
                    0,
                    t(9, 12, 31),
                    Level::Info,
                    "tool_use",
                    "Read docs/install.md",
                    Some("Read"),
                    "một lệnh gọi tool",
                ),
                ev(
                    0,
                    t(9, 13, 2),
                    Level::Warning,
                    "tool_result",
                    "Bash exit 1: npx linkcheck docs/ (2 liên kết hỏng)",
                    Some("Bash"),
                    "Bash thoát với mã 1 (khác 0)",
                ),
                ev(
                    0,
                    t(9, 14, 20),
                    Level::Info,
                    "assistant",
                    "Đã sửa 2 liên kết và 5 lỗi chính tả, chạy lại linkcheck: sạch.",
                    None,
                    "lời của assistant",
                ),
            ];
            fixed = Some(Fixed {
                result: 212,
                total: 212,
                levels: [0, 5, 207, 96],
                debug_all: 96,
                rows: None,
            });
            costs = vec![None];
        }
    }
    let log = Arc::new(SessionLog {
        id: d.id.clone(),
        project: d.project.clone(),
        agents,
        events,
        corrupt_lines: 0,
        has_main: true,
        lower: Vec::new(),
    });
    let mut head: Head = crate::screens::sess2::head_of(d, &log);
    // the boards write the agents pill from the lanes
    if scene == Scene::SessionNone {
        head.agents = "1 agent".into();
    }
    View {
        log,
        head,
        fixed,
        loading,
        sample: true,
        now_ms: t(4, 35, 0),
        fake_hover: hover,
        costs,
        calls,
    }
}

/// Sets the page state a board starts in.
pub fn start(p: &mut PageUi, scene: Scene, log: &SessionLog) {
    let set = |p: &mut PageUi, text: &str| {
        p.query = session_view::parse(text).unwrap_or_else(|_| Query::default());
        p.text = text.to_string();
    };
    let sel = Some((t(2, 30, 0), t(2, 58, 0)));
    match scene {
        Scene::SessionV2 => {
            p.range = sel;
            p.fake_hover = true;
        }
        Scene::SessionV2Token => {
            p.range = sel;
            p.token = true;
            p.fake_hover = true;
        }
        Scene::LogFiltered => {
            set(p, "agent:kk-advisor level:error");
            p.range = log.span();
        }
        Scene::LogEmpty => set(p, "agent:kk-advisor level:error tool:Bash"),
        Scene::LogExpanded => {
            p.range = sel;
            p.open = log.events.iter().position(|e| e.detail_chars == 5200);
        }
        Scene::LogDebug => {
            p.range = sel;
            p.show_debug = true;
        }
        Scene::LogLoading | Scene::Agent | Scene::AgentIdle | Scene::SessionNone => {}
    }
}
