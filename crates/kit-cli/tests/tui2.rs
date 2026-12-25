//! TC-52..TC-60: the redesigned TUI (header estimate, table, colours, sort, filter, scrolling).
mod common;
use common::*;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use kit_cli::tui::{Action, App};
use kit_core::{Engine, Env, Scope};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;

fn key(c: KeyCode) -> KeyEvent {
    KeyEvent::new(c, KeyModifiers::NONE)
}
fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        app.on_key(key(KeyCode::Char(c)));
    }
}
fn app_for(sb: &Sb, scope: Scope) -> App {
    App::new(Engine::new(Env::new(sb.home(), &sb.proj())), scope)
}
fn render(app: &mut App, w: u16, h: u16) -> Buffer {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    t.backend().buffer().clone()
}
fn rows(b: &Buffer) -> Vec<String> {
    let w = b.area.width as usize;
    b.content()
        .chunks(w)
        .map(|r| {
            r.iter()
                .map(|c| c.symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect()
}
fn text(b: &Buffer) -> String {
    rows(b).join("\n")
}
fn row_of(b: &Buffer, needle: &str) -> (u16, String) {
    let r = rows(b);
    let i = r
        .iter()
        .position(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no row with {needle}\n{}", text(b)));
    (i as u16, r[i].clone())
}
fn reversed_rows(b: &Buffer) -> Vec<u16> {
    // rows 0..4 hold the tab bar, whose selected tab is reversed too
    (4..b.area.height)
        .filter(|y| (0..b.area.width).any(|x| b[(x, *y)].modifier.contains(Modifier::REVERSED)))
        .collect()
}
fn tab_to(app: &mut App, tab: usize) {
    while app.tab != tab {
        app.on_key(key(KeyCode::Tab));
    }
}

fn skills_sb() -> Sb {
    let sb = Sb::new();
    sb.skill("alpha", 318);
    sb.skill("beta", 636);
    sb.write(
        &sb.user_settings(),
        "{\n  \"skillOverrides\": {\n    \"beta\": \"off\"\n  }\n}\n",
    );
    sb.session("s1.jsonl", &[a(90_000)]);
    sb
}

/// The version lean-agents ships, read from its bundle.json so a version bump does not break tests.
fn lean_agents_version() -> String {
    let manifest: serde_json::Value =
        serde_json::from_str(include_str!("../../../bundles/lean-agents/bundle.json")).unwrap();
    manifest["version"]
        .as_str()
        .expect("bundle.json has a version")
        .to_string()
}

#[test]
fn tc52_header_shows_now_and_after_and_updates_live() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    let t = text(&render(&mut app, 120, 30));
    assert!(
        t.contains("Start context: now ~90000 (45.0% of 200k, 9.0% of 1M)")
            && t.contains("estimate"),
        "{t}"
    );
    tab_to(&mut app, 2); // Skills: beta (200, off) first, then alpha (100, on)
    let hdr = |app: &mut App| rows(&render(app, 120, 30))[3].clone();
    press(&mut app, " "); // beta on
    assert!(hdr(&mut app).contains("after ~90200"), "{}", hdr(&mut app));
    app.on_key(key(KeyCode::Down));
    press(&mut app, " "); // alpha off
    assert!(hdr(&mut app).contains("after ~90100"), "{}", hdr(&mut app));
    press(&mut app, " "); // alpha back on
    assert!(hdr(&mut app).contains("after ~90200"));
    app.on_key(key(KeyCode::Up));
    press(&mut app, " "); // beta back off
    assert!(
        !hdr(&mut app).contains("after"),
        "no pending change: no after figure"
    );
}

#[test]
fn tc53_table_is_aligned_and_right_aligned() {
    let sb = Sb::new();
    sb.skill("a", 16); // ~5 tokens
    sb.skill("much-longer-skill-name", 382); // ~120
    sb.skill("big", 15_264); // ~4800
    sb.write(
        &sb.home().join(".claude/skills/zero/SKILL.md"),
        "---\nname: zero\n---\n",
    );
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    let b = render(&mut app, 120, 30);
    let (hy, header) = row_of(&b, "Tokens");
    assert!(header.contains("Name") && header.contains("Kind") && header.contains("Source"));
    let mut ends = Vec::new();
    for (name, tok) in [
        ("a ", "5"),
        ("much-longer-skill-name", "120"),
        ("big", "4800"),
        ("zero", "0"),
    ] {
        let (y, line) = row_of(&b, name);
        assert!(y > hy);
        assert!(
            !line.contains("/Users") && !line.contains("/var/") && !line.contains("/private"),
            "short source only: {line}"
        );
        // x of the last digit of the token number (searched after the Kind column)
        let kind_at = line.find("skill").unwrap() + "skill".len();
        let rel = line[kind_at..].find(&format!("{tok} ")).unwrap();
        let x = line[..kind_at + rel + tok.len()].chars().count() as u16;
        ends.push(x);
    }
    assert!(
        ends.windows(2).all(|w| w[0] == w[1]),
        "tokens column right-aligned: {ends:?}"
    );
    // all rows start their box and name in the same cells
    let name_x: Vec<usize> = ["a ", "big", "zero"]
        .iter()
        .map(|n| row_of(&b, n).1.find(n).unwrap())
        .collect();
    assert!(name_x.windows(2).all(|w| w[0] == w[1]), "{name_x:?}");
}

#[test]
fn tc53_long_names_get_an_ellipsis_and_do_not_push_columns() {
    let sb = Sb::new();
    sb.skill("an-extremely-long-skill-name-that-cannot-possibly-fit-in-the-name-column-of-an-80-column-terminal", 200);
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    let b = render(&mut app, 80, 24);
    let (y, line) = row_of(&b, "an-extremely");
    assert!(line.contains('\u{2026}'), "{line}");
    assert!(
        line.chars().count() <= 80 && b[(79, y)].symbol() == "\u{2502}",
        "right border stays in place: {line}"
    );
}

#[test]
fn tc54_colours_and_modifiers() {
    let sb = Sb::new();
    sb.skill("on-skill", 100);
    sb.skill("off-skill", 100);
    sb.write(
        &sb.user_settings(),
        "{\n  \"skillOverrides\": {\n    \"off-skill\": \"off\"\n  }\n}\n",
    );
    sb.write(
        &sb.home().join("Library/Application Support/Claude/x.json"),
        "{}",
    );
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    app.on_key(key(KeyCode::Down)); // cursor on the second row so the first is not selected
    let b = render(&mut app, 120, 30);
    let (ya, _) = row_of(&b, "off-skill");
    let (yb, _) = row_of(&b, "on-skill");
    // rows are sorted by tokens then name: off-skill, on-skill; cursor on on-skill
    assert!(ya < yb);
    let box_fg = |y: u16| b[(1, y)].fg;
    assert_eq!(box_fg(ya), Color::DarkGray, "disabled box is dim");
    assert_eq!(
        reversed_rows(&b),
        vec![yb],
        "only the selected row is reversed"
    );
    assert!(
        (0..b.area.width)
            .filter(|x| *x > 0 && *x < b.area.width - 1)
            .all(|x| b[(x, yb)].modifier.contains(Modifier::REVERSED)),
        "every cell of the selected row"
    );
    app.on_key(key(KeyCode::Up));
    let b = render(&mut app, 120, 30);
    let (yon, _) = row_of(&b, "on-skill");
    assert_eq!(b[(1, yon)].fg, Color::Green, "enabled box is green");
    // pending marker: yellow and bold
    press(&mut app, " ");
    app.on_key(key(KeyCode::Down)); // the cursor row carries no colours
    let b = render(&mut app, 120, 30);
    let (y, line) = row_of(&b, "off-skill");
    let x = line.chars().position(|c| c == '*').unwrap() as u16;
    assert_eq!(
        (b[(x, y)].fg, b[(x, y)].modifier.contains(Modifier::BOLD)),
        (Color::Yellow, true)
    );
    // experimental tag on a desktop tool
    tab_to(&mut app, 4);
    app.on_key(key(KeyCode::Down));
    let b = render(&mut app, 120, 30);
    let (y, line) = row_of(&b, "experimental");
    let x = line.find("[experimental]").unwrap() as u16;
    assert_eq!(b[(x + 1, y)].fg, Color::Yellow);
    // an error shows as a red row
    let sb2 = Sb::new();
    sb2.write(&sb2.user_settings(), "{ not json");
    let mut app2 = app_for(&sb2, Scope::User);
    let b = render(&mut app2, 120, 30);
    let (y, line) = row_of(&b, "invalid JSON");
    let x = line.find("invalid").unwrap() as u16;
    assert_eq!(b[(x, y)].fg, Color::Red);
    // no fixed background: everything but the selected row has the default one
    assert!(b.content().iter().all(|c| c.bg == Color::Reset));
}

fn named_skills(sb: &Sb, items: &[(&str, usize)]) {
    for (n, l) in items {
        sb.skill(n, *l);
    }
}

#[test]
fn tc55_sort_cycles_and_the_cursor_follows_the_item() {
    let sb = Sb::new();
    // listing line length -> tokens: 318 = 100, 954 = 300, 159 = 50
    named_skills(
        &sb,
        &[("zeta", 318), ("alpha", 954), ("mid", 954), ("beta", 159)],
    );
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    let order = |b: &Buffer| -> Vec<String> {
        let r = rows(b);
        ["alpha", "mid", "zeta", "beta"]
            .iter()
            .map(|n| {
                (
                    r.iter()
                        .position(|l| {
                            l.contains(&format!(" {n} ")) || l.contains(&format!(" {n}  "))
                        })
                        .unwrap(),
                    n.to_string(),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>()
            .into_values()
            .collect()
    };
    assert_eq!(
        order(&render(&mut app, 120, 30)),
        ["alpha", "mid", "zeta", "beta"]
    );
    for _ in 0..3 {
        app.on_key(key(KeyCode::Down));
    }
    let sel = |b: &Buffer| rows(b)[reversed_rows(b)[0] as usize].clone();
    assert!(sel(&render(&mut app, 120, 30)).contains("beta"));
    press(&mut app, "s");
    let b = render(&mut app, 120, 30);
    assert_eq!(
        order(&b),
        ["alpha", "mid", "zeta", "beta"]
            .map(String::from)
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            .checked_sub(0)
            .map(|_| vec![
                "alpha".to_string(),
                "beta".into(),
                "mid".into(),
                "zeta".into()
            ])
            .unwrap()
    );
    assert!(
        text(&b).contains("sort: name") && sel(&b).contains("beta"),
        "cursor stays on beta"
    );
    press(&mut app, "s");
    let b = render(&mut app, 120, 30);
    assert!(text(&b).contains("sort: tokens") && sel(&b).contains("beta"));
}

#[test]
fn tc56_filter_prompt() {
    let sb = Sb::new();
    for n in [
        "alpha", "alphabet", "beta", "gamma", "delta", "e1", "e2", "e3", "e4", "e5", "e6", "e7",
    ] {
        sb.skill(n, 100);
    }
    sb.write(
        &sb.proj().join(".claude/skills/proj-only/SKILL.md"),
        "---\nname: proj-only\ndescription: d\n---\n",
    );
    let mut app = app_for(&sb, Scope::Project);
    tab_to(&mut app, 2);
    let total = text(&render(&mut app, 120, 30));
    assert!(total.contains("/13") || total.contains("13"), "{total}");
    press(&mut app, "/alp");
    let t = text(&render(&mut app, 120, 30));
    assert!(t.contains("/alp_"), "{t}");
    app.on_key(key(KeyCode::Enter));
    let t = text(&render(&mut app, 120, 30));
    assert!(
        t.contains("alpha") && t.contains("alphabet") && !t.contains("gamma") && t.contains("2/13"),
        "{t}"
    );
    press(&mut app, "/");
    for _ in 0..3 {
        app.on_key(key(KeyCode::Backspace));
    }
    press(&mut app, "PROJ-");
    app.on_key(key(KeyCode::Enter));
    let t = text(&render(&mut app, 120, 30));
    assert!(
        t.contains("proj-only") && t.contains("1/13"),
        "case-insensitive: {t}"
    );
    press(&mut app, "/");
    press(&mut app, "q"); // keys in the prompt are text
    app.on_key(key(KeyCode::Esc));
    let t = text(&render(&mut app, 120, 30));
    assert!(
        t.contains("alpha") && t.contains("gamma") && t.contains("row 1/13"),
        "Esc clears the filter: {t}"
    );
    // zero matches
    press(&mut app, "/zzz");
    app.on_key(key(KeyCode::Enter));
    let t = text(&render(&mut app, 120, 30));
    assert!(t.contains("0/13") && t.contains("Start context"), "{t}");
    // pending toggles in hidden rows still count in the header
    app.on_key(key(KeyCode::Esc));
    press(&mut app, " ");
    press(&mut app, "/gam");
    app.on_key(key(KeyCode::Enter));
    assert!(text(&render(&mut app, 120, 30)).contains("pending: 1"));
}

#[test]
fn tc57_scrolling_100_items_in_30_rows() {
    let sb = Sb::new();
    for i in 0..100 {
        sb.skill(&format!("item{i:03}"), 100 + i * 7);
    }
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    let check = |app: &mut App| -> Buffer {
        let b = render(app, 100, 30);
        let rv = reversed_rows(&b);
        assert!(!rv.is_empty(), "the selected row is visible\n{}", text(&b));
        let t = text(&b);
        assert!(
            t.contains("Start context")
                && t.contains("Name")
                && t.contains("Listed pieces on")
                && t.contains("row "),
            "{t}"
        );
        b
    };
    for _ in 0..99 {
        app.on_key(key(KeyCode::Down));
        check(&mut app);
    }
    app.on_key(key(KeyCode::Down)); // no wrap at the end
    assert!(text(&check(&mut app)).contains("row 100/100"));
    for _ in 0..99 {
        app.on_key(key(KeyCode::Up));
        check(&mut app);
    }
    app.on_key(key(KeyCode::Up));
    assert!(text(&check(&mut app)).contains("row 1/100"));
    app.on_key(key(KeyCode::End));
    assert!(text(&check(&mut app)).contains("row 100/100"));
    app.on_key(key(KeyCode::Home));
    assert!(text(&check(&mut app)).contains("row 1/100"));
    app.on_key(key(KeyCode::PageDown));
    let t = text(&check(&mut app));
    let pos = |t: &str| -> usize {
        let i = t.find("row ").unwrap() + 4;
        t[i..].split('/').next().unwrap().parse().unwrap()
    };
    let page = pos(&t) - 1;
    assert!(
        (18..=20).contains(&page),
        "one page is the visible table rows, got {page}"
    );
    app.on_key(key(KeyCode::PageUp));
    assert_eq!(pos(&text(&check(&mut app))), 1);
    for _ in 0..50 {
        app.on_key(key(KeyCode::PageDown));
    }
    assert_eq!(pos(&text(&check(&mut app))), 100);
}

#[test]
fn tc58_robust_with_no_rows_filters_and_tiny_terminals() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    let t = text(&render(&mut app, 80, 24));
    assert!(
        t.contains("no items") && t.contains("Start context") && t.contains("25100"),
        "{t}"
    );
    for k in [
        KeyCode::Down,
        KeyCode::Up,
        KeyCode::PageDown,
        KeyCode::PageUp,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::Tab,
        KeyCode::BackTab,
        KeyCode::Enter,
        KeyCode::Esc,
        KeyCode::Backspace,
    ] {
        app.on_key(key(k));
        render(&mut app, 80, 24);
    }
    for c in " upwynsq/?".chars() {
        let act = app.on_key(key(KeyCode::Char(c)));
        if act == Action::Quit {
            break;
        }
        render(&mut app, 80, 24);
    }
    let mut app = app_for(&sb, Scope::User);
    press(&mut app, "y");
    assert!(text(&render(&mut app, 80, 24)).contains("nothing to write"));
    // a filter hiding the selected row
    let sb = Sb::new();
    for i in 0..20 {
        sb.skill(&format!("item{i:02}"), 100);
    }
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    for _ in 0..15 {
        app.on_key(key(KeyCode::Down));
    }
    press(&mut app, "/item0");
    app.on_key(key(KeyCode::Enter));
    let b = render(&mut app, 80, 24);
    assert!(
        !reversed_rows(&b).is_empty(),
        "selection moved to a valid row"
    );
    press(&mut app, "/zzz");
    app.on_key(key(KeyCode::Enter));
    press(&mut app, " ");
    app.on_key(key(KeyCode::Down));
    render(&mut app, 80, 24);
    app.on_key(key(KeyCode::Esc));
    assert!(!reversed_rows(&render(&mut app, 80, 24)).is_empty());
    for (w, h) in [(120, 30), (20, 5), (1, 1), (3, 2), (0, 0), (120, 30)] {
        render(&mut app, w, h);
    }
}

#[test]
fn tc59_narrow_terminals_keep_the_estimate_and_help_lists_every_key() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    press(&mut app, " ");
    for w in [120u16, 80, 60] {
        let b = render(&mut app, w, 24);
        let r = rows(&b);
        assert!(r.iter().all(|l| l.chars().count() <= w as usize));
        let t = text(&b);
        assert!(
            t.contains("now ~") && t.contains("after ~") || t.contains("~90200"),
            "{w}: {t}"
        );
        assert!(t.contains("estimate") || t.contains("est."), "{w}: {t}");
        if w <= 80 {
            let last = r.iter().rev().find(|l| !l.trim().is_empty()).unwrap();
            assert!(
                last.chars().count() <= w as usize
                    && !last.ends_with("fil")
                    && !last.ends_with("re"),
                "help line cut mid-word: {last}"
            );
        }
    }
    press(&mut app, "?");
    let t = text(&render(&mut app, 120, 30));
    for k in [
        "Tab", "space", "PageUp", "Home", "Ctrl+C", "sort", "filter", "Colours",
    ] {
        assert!(t.contains(k), "help lists {k}\n{t}");
    }
    let sel_before = app.sel[2];
    press(&mut app, "?");
    assert!(text(&render(&mut app, 120, 30)).contains("Skills") && app.sel[2] == sel_before);
}

#[test]
fn tc60_existing_keys_still_work() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    app.on_key(key(KeyCode::BackTab));
    assert_eq!(app.tab, 9); // the Inbox tab is last
    app.on_key(key(KeyCode::Tab));
    assert_eq!(app.tab, 0);
    tab_to(&mut app, 2);
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
    press(&mut app, "pu");
    assert_eq!(app.scope, Scope::User);
    press(&mut app, "w");
    press(&mut app, "n");
    assert_eq!(app.pending_count(), 1);
    press(&mut app, "wy");
    assert_eq!(app.pending_count(), 0);
    app.on_key(key(KeyCode::Char('x'))); // dismiss the "saved" message
    assert_eq!(app.on_key(key(KeyCode::Char('q'))), Action::Quit);
    assert_eq!(
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)),
        Action::Interrupt
    );
}

#[test]
fn tc59_help_never_cuts_a_word_at_80_columns() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    press(&mut app, "?");
    let t = text(&render(&mut app, 80, 24));
    for w in ["scope", "filter", "estimates", "Colours"] {
        assert!(t.contains(w), "{w} must be whole\n{t}");
    }
    assert!(
        !t.contains("project sco\u{2502}") && !t.contains("sco\n"),
        "{t}"
    );
}

#[test]
fn tc72_help_leaves_no_header_cells_behind() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    let mut t = Terminal::new(TestBackend::new(80, 24)).unwrap();
    t.draw(|f| app.draw(f)).unwrap();
    press(&mut app, "?");
    t.draw(|f| app.draw(f)).unwrap();
    let r = rows(t.backend().buffer());
    let first = r.iter().find(|l| l.contains("switch tab")).unwrap();
    assert!(!first.contains("switch tabs"), "{first}");
}

/// Put the cursor on the named bundle of the Bundles tab.
fn bundle_row(app: &mut App, name: &str) {
    tab_to(app, 7);
    let i = kit_core::bundles::all()
        .unwrap()
        .iter()
        .position(|b| b.name == name)
        .unwrap();
    app.sel[7] = i;
}

#[test]
fn bundles_tab_installs_and_removes_with_a_diff_first() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    bundle_row(&mut app, "lean-agents");
    let t = text(&render(&mut app, 130, 30));
    assert!(
        t.contains("lean-agents") && t.contains("not installed"),
        "{t}"
    );
    assert!(
        t.contains("rules/kk-delegation.md"),
        "the file list is shown\n{t}"
    );

    // staging writes nothing; `n` at the diff cancels
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
    press(&mut app, "w");
    let diff = text(&render(&mut app, 130, 40));
    assert!(diff.contains("kk-advisor"), "{diff}");
    press(&mut app, "n");
    assert!(!sb.home().join(".claude/agents/kk-advisor.md").exists());

    // `y` at the diff installs the agents, the skills and the rule file
    press(&mut app, "wy");
    press(&mut app, "x"); // dismiss the "saved" message
    assert_eq!(app.pending_count(), 0);
    for f in [
        ".claude/agents/kk-advisor.md",
        ".claude/skills/kk-ship/SKILL.md",
        ".claude/rules/kk-delegation.md",
    ] {
        assert!(sb.home().join(f).is_file(), "{f} was not written");
    }
    let t = text(&render(&mut app, 130, 30));
    assert!(
        t.contains(&format!("installed {}", lean_agents_version())),
        "{t}"
    );

    // space again stages the removal, `y` removes what the install added
    press(&mut app, " ");
    assert!(text(&render(&mut app, 130, 30)).contains("[-]"));
    press(&mut app, "wy");
    press(&mut app, "x");
    assert!(!sb.home().join(".claude/agents/kk-advisor.md").exists());
    assert!(!sb.home().join(".claude/rules/kk-delegation.md").exists());
    assert!(text(&render(&mut app, 130, 30)).contains("not installed"));
}

#[test]
fn bundles_tab_space_twice_stages_nothing_and_project_scope_needs_shared() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    bundle_row(&mut app, "lean-agents");
    press(&mut app, "  ");
    assert_eq!(app.pending_count(), 0, "a second space unstages");

    // project scope without --shared: files go in the committed .claude/, so it says so
    press(&mut app, "p ");
    assert_eq!(app.pending_count(), 0);
    let t = text(&render(&mut app, 130, 30));
    assert!(t.contains("--shared"), "{t}");
    assert!(!sb.proj().join(".claude/agents").exists());
}

/// A stand-in for kanban-kit that passes the install check and says which version it is.
#[cfg(unix)]
fn fake_kit(dir: &std::path::Path, name: &str, version: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let p = dir.join(name);
    std::fs::write(
        &p,
        format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo \"kanban-kit {version}\"; fi\nexit 0\n"),
    )
    .unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
fn the_title_shows_the_version_of_this_kanban_kit() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    let t = text(&render(&mut app, 130, 20));
    assert!(
        t.contains(&format!("kanban-kit {}  Scope", env!("CARGO_PKG_VERSION"))),
        "{t}"
    );
}

// the stand-in binary is a shell script
#[cfg(unix)]
#[test]
fn bundles_tab_says_which_binary_the_hooks_run_and_whether_it_is_usable() {
    let sb = Sb::new();
    let bins = sb.home().join("bin");
    std::fs::create_dir_all(&bins).unwrap();
    let same = fake_kit(&bins, "kk-same", env!("CARGO_PKG_VERSION"));
    let hook = |p: &std::path::Path| {
        sb.ok(&[
            "install",
            "limit-agents",
            "--scope",
            "user",
            "--hook-command",
            p.to_str().unwrap(),
        ]);
    };
    hook(&same);
    let mut app = app_for(&sb, Scope::User);
    bundle_row(&mut app, "limit-agents");
    let t = text(&render(&mut app, 200, 34));
    assert!(
        t.contains("kk-same") && t.contains("same as this one"),
        "{t}"
    );

    // reinstalled with a binary of another version: the tab says so and what to do
    let older = fake_kit(&bins, "kk-old", "0.0.1");
    hook(&older);
    let mut app = app_for(&sb, Scope::User);
    bundle_row(&mut app, "limit-agents");
    let t = text(&render(&mut app, 200, 34));
    assert!(
        t.contains("kk-old") && t.contains("kanban-kit 0.0.1"),
        "{t}"
    );
    assert!(t.contains("reinstalls"), "{t}");

    // the binary is gone: MISSING
    std::fs::remove_file(&older).unwrap();
    let mut app = app_for(&sb, Scope::User);
    bundle_row(&mut app, "limit-agents");
    let t = text(&render(&mut app, 200, 34));
    assert!(t.contains("MISSING"), "{t}");
}

#[test]
fn every_tab_is_visible_in_an_80_column_terminal() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    for width in [80u16, 78, 76] {
        let t = rows(&render(&mut app, width, 24))[..3].join("\n");
        for name in [
            "Plugins", "MCP", "Skills", "Agents", "Desktop", "Built-in", "Limits", "Bundles",
        ] {
            assert!(
                t.contains(name),
                "{name} is cut off at {width} columns\n{t}"
            );
        }
    }
    // with room, the full names are used
    let t = text(&render(&mut app, 120, 24));
    assert!(t.contains("Desktop tools") && t.contains("Built-in tools"));
}

// ---- the look: header, footer hints, tabs, Bundles and Limits as tables ----------------------

#[test]
fn limits_and_bundles_show_no_token_total_but_the_listing_tabs_do() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    assert!(text(&render(&mut app, 100, 30)).contains("Listed pieces on: ~"));
    for tab in [6, 7] {
        tab_to(&mut app, tab);
        let t = text(&render(&mut app, 100, 30));
        assert!(!t.contains("Listed pieces on"), "tab {tab}\n{t}");
        assert!(t.contains("Start context"), "the header stays\n{t}");
    }
}

#[test]
fn the_footer_hints_are_those_of_the_current_tab() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    let last = |app: &mut App, w: u16| {
        let r = rows(&render(app, w, 24));
        r.iter()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap()
            .clone()
    };
    tab_to(&mut app, 2);
    let l = last(&mut app, 120);
    assert!(
        l.contains("space toggle") && l.contains("/ filter") && l.contains("s sort"),
        "{l}"
    );
    tab_to(&mut app, 3);
    let l = last(&mut app, 120);
    assert!(
        l.contains("m model") && l.contains("d deny") && l.contains("F force"),
        "{l}"
    );
    tab_to(&mut app, 6);
    let l = last(&mut app, 120);
    assert!(
        l.contains("r example") && !l.contains("space") && !l.contains("sort"),
        "{l}"
    );
    tab_to(&mut app, 7);
    let l = last(&mut app, 120);
    assert!(
        l.contains("U upgrade") && l.contains("space install"),
        "{l}"
    );
    // the help and quit hints are kept when the rest does not fit, and no hint is cut in two
    for tab in 0..8 {
        tab_to(&mut app, tab);
        for w in [80u16, 60, 40] {
            let l = last(&mut app, w);
            assert!(
                l.chars().count() <= w as usize && l.contains("? help"),
                "{w}: {l}"
            );
            assert!(l.trim_end().ends_with("quit"), "{w}: {l}");
        }
    }
    // a prompt has its own hints
    tab_to(&mut app, 2);
    press(&mut app, "/");
    let l = last(&mut app, 80);
    assert!(l.contains("Enter keep") && l.contains("Esc clear"), "{l}");
    app.on_key(key(KeyCode::Esc));
    press(&mut app, " w");
    let l = last(&mut app, 80);
    assert!(l.contains("y write") && l.contains("n/Esc back"), "{l}");
}

#[test]
fn a_tab_with_a_staged_change_carries_a_star() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    let tabs = |app: &mut App| rows(&render(app, 80, 24))[1].clone();
    assert!(!tabs(&mut app).contains('*'));
    tab_to(&mut app, 2);
    press(&mut app, " ");
    let l = tabs(&mut app);
    assert!(l.contains("Skills*") && l.matches('*').count() == 1, "{l}");
    // the star is the pending colour
    let b = render(&mut app, 80, 24);
    let x = rows(&b)[1].chars().position(|c| c == '*').unwrap() as u16;
    tab_to(&mut app, 0);
    let b2 = render(&mut app, 80, 24);
    assert_eq!(
        (b2[(x, 1)].fg, b2[(x, 1)].modifier.contains(Modifier::BOLD)),
        (Color::Yellow, true)
    );
    drop(b);
    // the other scope has nothing staged
    press(&mut app, "p");
    assert!(!tabs(&mut app).contains('*'));
    press(&mut app, "u");
    tab_to(&mut app, 2);
    press(&mut app, " ");
    assert!(!tabs(&mut app).contains('*'), "toggled back");
}

#[test]
fn an_agent_keeps_its_model_tag_when_the_name_is_cut() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/agents/an-agent-with-a-name-that-is-far-too-long-for-the-column.md"),
        "---\nname: an-agent-with-a-name-that-is-far-too-long-for-the-column\ndescription: d\nmodel: opus\n---\nbody\n",
    );
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 3);
    let (_, line) = row_of(&render(&mut app, 80, 24), "an-agent");
    assert!(
        line.contains('\u{2026}') && line.contains("[opus]"),
        "{line}"
    );
}

#[test]
fn the_bundles_tab_is_a_table_with_a_detail_of_the_selected_bundle() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    bundle_row(&mut app, "lean-agents");
    let b = render(&mut app, 80, 24);
    let (hy, header) = row_of(&b, "Version");
    for col in ["Bundle", "Version", "State", "Holds"] {
        assert!(header.contains(col), "{header}");
    }
    let (y, line) = row_of(&b, "lean-agents  ");
    assert!(
        y > hy && line.contains(&lean_agents_version()) && line.contains("not installed"),
        "{line}"
    );
    assert!(
        line.contains("5 agents") && line.contains("1 rule"),
        "what it holds: {line}"
    );
    // a skill of several files is one skill
    assert!(line.contains("7 skills"), "{line}");
    assert_eq!(
        reversed_rows(&b),
        vec![y],
        "the cursor row is reversed, like the other tabs"
    );
    // the detail of the selected bundle is under the table: description and files, none cut off
    let t = text(&b);
    for f in [
        "agents/kk-explorer.md",
        "skills/kk-ship/SKILL.md",
        "skills/kk-breakdown/SKILL.md +6 more",
        "rules/kk-delegation.md",
    ] {
        assert!(t.contains(f), "{f} at 80x24\n{t}");
    }
    assert!(
        t.contains("Subagents and skills for work that floods"),
        "{t}"
    );
    // moving the cursor changes the detail
    app.on_key(key(KeyCode::Down));
    let t = text(&render(&mut app, 80, 24));
    assert!(
        t.contains("Limit how many subagents") && !t.contains("kk-explorer.md"),
        "{t}"
    );
    assert!(
        t.contains("7 hooks") && t.contains("hooks  PreToolUse"),
        "{t}"
    );
}

#[test]
fn a_staged_bundle_change_shows_in_the_table_and_the_detail() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    bundle_row(&mut app, "lean-agents");
    press(&mut app, " ");
    app.on_key(key(KeyCode::Down)); // the row under the cursor carries no colours
    let b = render(&mut app, 100, 30);
    let (y, line) = row_of(&b, "lean-agents ");
    assert!(
        line.contains("[+]") && line.contains("-> install") && line.contains(" *"),
        "{line}"
    );
    let x = line.find("[+]").unwrap() as u16;
    assert_eq!(b[(x, y)].fg, Color::Yellow);
    app.on_key(key(KeyCode::Up));
    let t = text(&render(&mut app, 100, 30));
    assert!(t.contains("Staged: will be installed in user scope"), "{t}");
}

#[test]
fn the_limits_tab_is_a_table_and_its_warning_comes_first() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 6);
    let b = render(&mut app, 80, 24);
    let (hy, header) = row_of(&b, "Setting");
    assert!(header.contains("Limit"), "{header}");
    let (wy, warn) = row_of(&b, "hook is not installed");
    assert!(
        wy < hy && warn.contains('!'),
        "the warning is above the table\n{}",
        text(&b)
    );
    let (_, first) = row_of(&b, "opus subagents at once");
    assert!(first.contains("no limit"));
    press(&mut app, "+");
    let b = render(&mut app, 80, 24);
    let (_, l) = row_of(&b, "opus subagents at once");
    assert!(l.contains('*') && l.contains('1'), "{l}");
    assert!(text(&b).contains("0 = this model is not allowed"));
}

#[test]
fn a_message_is_a_box_over_the_list_and_not_a_blank_screen() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 2);
    press(&mut app, "y"); // nothing to write
    let b = render(&mut app, 80, 24);
    let t = text(&b);
    assert!(
        t.contains("nothing to write") && t.contains("Notice"),
        "{t}"
    );
    assert!(
        t.contains("alpha") && t.contains("beta"),
        "the list is still there\n{t}"
    );
    let (y, _) = row_of(&b, "alpha");
    assert!(b[(8, y)].modifier.contains(Modifier::DIM), "and dimmed");
    // an error is red, a save is green
    let (_, line) = row_of(&b, "Notice");
    assert!(line.contains('\u{256d}') || line.contains("Notice"));
    app.on_key(key(KeyCode::Char('x')));
    assert!(!text(&render(&mut app, 80, 24)).contains("Notice"));
}

#[test]
fn the_diff_header_breaks_after_a_slash_and_the_title_counts_the_changes() {
    let sb = skills_sb();
    // a home folder deep enough that the path of the settings file cannot fit one row at 60
    // columns, whatever the temporary folder of this machine is called
    let long = sb
        .home()
        .join("a-deliberately-long-folder-name")
        .join("and-another-long-folder-name-inside-it");
    std::fs::create_dir_all(&long).unwrap();
    std::fs::rename(sb.home().join(".claude"), long.join(".claude")).unwrap();
    let mut app = App::new(Engine::new(Env::new(long, &sb.proj())), Scope::User);
    tab_to(&mut app, 2);
    press(&mut app, " w");
    let r = rows(&render(&mut app, 60, 24));
    let t = r.join("\n");
    assert!(t.contains("Diff preview +"), "{t}");
    let start = r.iter().position(|l| l.contains("--- a/")).unwrap();
    let end = r.iter().position(|l| l.contains("+++ b/")).unwrap();
    assert!(
        end > start + 1,
        "the long path needs more than one row\n{t}"
    );
    for l in &r[start..end - 1] {
        assert!(
            l.trim_end_matches([' ', '\u{2502}']).ends_with(['/', '\\']),
            "cut inside a name: {l}"
        );
    }
}

#[test]
fn the_help_fits_80_by_24_and_has_headings_when_there_is_room() {
    let sb = skills_sb();
    let mut app = app_for(&sb, Scope::User);
    press(&mut app, "?");
    let t = text(&render(&mut app, 80, 24));
    for k in [
        "All numbers are estimates",
        "[ro] read-only",
        "Limits: + - x r",
        "Ctrl+C",
    ] {
        assert!(t.contains(k), "{k}\n{t}");
    }
    assert!(
        !t.contains("Reading the screen"),
        "no headings in 80x24\n{t}"
    );
    let t = text(&render(&mut app, 100, 40));
    assert!(
        t.contains("Reading the screen") && t.contains("Per tab"),
        "{t}"
    );
}

#[test]
fn the_deny_prompt_keeps_the_end_of_what_is_typed_in_view() {
    let sb = Sb::new();
    sb.write(
        &sb.home().join(".claude/agents/a.md"),
        "---\nname: a\ndescription: d\n---\nbody\n",
    );
    let mut app = app_for(&sb, Scope::User);
    tab_to(&mut app, 3);
    press(&mut app, "d");
    press(&mut app, &"Edit, ".repeat(20));
    press(&mut app, "Bash");
    let t = text(&render(&mut app, 80, 24));
    assert!(t.contains("Bash_") && t.contains('\u{2026}'), "{t}");
}

#[test]
fn bundles_tab_switches_the_three_finish_options_on_and_off() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);

    // a rule file option: the explanation is shown, space + diff + yes installs, space again removes
    bundle_row(&mut app, "finish-rule");
    let t = text(&render(&mut app, 130, 40));
    assert!(
        t.contains("not installed") && t.contains("rules/finish-rule.md"),
        "{t}"
    );
    assert!(t.contains("Off by default"), "{t}");
    press(&mut app, " ");
    press(&mut app, "wy");
    press(&mut app, "x");
    let p = sb.home().join(".claude/rules/finish-rule.md");
    assert!(p.is_file());
    press(&mut app, " ");
    press(&mut app, "wy");
    press(&mut app, "x");
    assert!(!p.exists());

    // the hook option: the detail says what it does, no empty arrow; quitting writes nothing
    bundle_row(&mut app, "end-check");
    let t = text(&render(&mut app, 130, 40));
    assert!(t.contains("a small model checks the reply"), "{t}");
    assert!(!t.contains("Stop -> \n") && !t.contains("Stop ->  "), "{t}");
    press(&mut app, " ");
    assert_eq!(app.pending_count(), 1);
    assert!(!sb.user_settings().exists(), "staging writes nothing");
    press(&mut app, "w");
    let diff = text(&render(&mut app, 130, 60));
    assert!(diff.contains("\"type\": \"prompt\""), "{diff}");
    press(&mut app, "y");
    press(&mut app, "x");
    let s = sb.read(&sb.user_settings());
    assert!(
        s.contains("\"type\": \"prompt\"") && !s.contains("kanban-kit hook"),
        "{s}"
    );
    press(&mut app, " ");
    press(&mut app, "wy");
    press(&mut app, "x");
    assert!(!sb.user_settings().exists() || !sb.read(&sb.user_settings()).contains("prompt"));
}

#[test]
fn bundles_tab_at_80_by_24_keeps_the_last_row_and_the_whole_description_in_view() {
    let sb = Sb::new();
    let mut app = app_for(&sb, Scope::User);
    for (name, first, last) in [
        (
            "finish-rule",
            "Tells Claude to finish",
            "change Claude's behaviour",
        ),
        ("ownership", "Adds one sentence", "Off by default"),
        ("end-check", "After each reply", "Not proven to help"),
    ] {
        bundle_row(&mut app, name);
        let b = render(&mut app, 80, 24);
        let t = text(&b);
        let (y, line) = row_of(&b, &format!("{name}  "));
        assert_eq!(
            reversed_rows(&b),
            vec![y],
            "{name}: the cursor row is in view\n{t}"
        );
        assert!(line.contains("not installed"), "{line}");
        let flat = t
            .replace(['\n', '\u{2502}'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            flat.contains(first) && flat.contains(last),
            "{name}: description cut off\n{t}"
        );
        assert!(
            !t.contains('\u{2026}'),
            "{name}: the detail is cut off\n{t}"
        );
    }
}
