//! The state every screen shares, so a screen ticket edits its own file and not `app.rs`:
//! the route and the back stack, the filters, the app's own settings and the data handle.
//! The start-context limit and the AI opt-in are not stored here: they stay in the `kit-usage`
//! stores (`RunStore.limit`, `AiSettings.enabled`) so the CLI and the app agree.

use std::path::PathBuf;

/// The 15 screens (the boards). Palette, Turnoff and AiRun are overlays over another screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    /// The Overview screen, the first board.
    Overview,
    /// The Projects screen: one card per repository, with its worktrees, tokens and cost.
    Projects,
    /// The Sessions list.
    Sessions,
    /// One session's page, opened from Sessions.
    Session,
    /// The Usage and cost screen.
    Usage,
    /// The Loaded screen, for config that is loaded but not used.
    Loaded,
    /// The Start context screen (a placeholder until its screen is built).
    Context,
    /// The Insights screen (a placeholder until its ticket draws it).
    Insights,
    /// The Live screen (a placeholder until its ticket draws it).
    Live,
    /// The Settings screen (a placeholder until its ticket draws it).
    Settings,
    /// The States screen (a placeholder until its ticket draws it).
    States,
    /// The command palette, an overlay over another screen.
    Palette,
    /// The Turn off overlay, shown over Loaded.
    Turnoff,
    /// The AI run overlay, shown over Insights.
    AiRun,
    /// One agent of a session, opened from the Session page.
    Agent,
}

impl Route {
    /// Every route, in the order that the screen names are listed.
    pub const ALL: [Route; 15] = [
        Route::Overview,
        Route::Projects,
        Route::Sessions,
        Route::Session,
        Route::Usage,
        Route::Loaded,
        Route::Context,
        Route::Insights,
        Route::Live,
        Route::Settings,
        Route::States,
        Route::Palette,
        Route::Turnoff,
        Route::AiRun,
        Route::Agent,
    ];

    /// The board name: what `--screen` takes and what the board files `NAME.png` and `NAME.rects.json` are called.
    pub fn name(self) -> &'static str {
        match self {
            Route::Overview => "Overview",
            Route::Projects => "Projects",
            Route::Sessions => "Sessions",
            Route::Session => "SessionV2",
            Route::Usage => "Usage",
            Route::Loaded => "Loaded",
            Route::Context => "Context",
            Route::Insights => "Insights",
            Route::Live => "Live",
            Route::Settings => "Settings",
            Route::States => "States",
            Route::Palette => "Palette",
            Route::Turnoff => "Turnoff",
            Route::AiRun => "AiRun",
            Route::Agent => "Agent",
        }
    }

    /// The route with this name, or None when no route has it.
    pub fn from_name(n: &str) -> Option<Route> {
        Route::ALL.into_iter().find(|r| r.name() == n)
    }

    /// The page title of the board, as authored (the screen draws it in capitals).
    pub fn title(self) -> &'static str {
        match self {
            Route::Overview | Route::Palette => "Tổng quan",
            Route::Projects => "Dự án",
            Route::Sessions => "Lịch sử phiên",
            Route::Session => "Phiên bb4592",
            Route::Usage => "Usage & chi phí",
            Route::Loaded | Route::Turnoff => "Đã tải, chưa dùng",
            Route::Context => "Start context",
            Route::Insights | Route::AiRun => "Insights",
            Route::Live => "Live",
            Route::Settings => "Cài đặt",
            Route::States => "Các trạng thái",
            Route::Agent => "kk-advisor",
        }
    }

    /// The ticket that builds the screen (shown by the placeholder).
    pub fn ticket(self) -> &'static str {
        match self {
            Route::Overview => "KAK-30",
            Route::Projects => "KAK-31",
            Route::Sessions => "KAK-32",
            Route::Session | Route::Agent => "KAK-45",
            Route::Usage => "KAK-33",
            Route::Loaded | Route::Turnoff => "KAK-34",
            Route::Context => "KAK-35",
            Route::Insights | Route::AiRun => "KAK-36",
            Route::Live => "KAK-37",
            Route::Settings => "KAK-38",
            Route::States | Route::Palette => "KAK-39",
        }
    }

    /// The rail item that is lit while this screen is shown (the boards: Session lights Sessions,
    /// Turnoff lights Loaded, AiRun lights Insights, Palette lights Overview, States none).
    pub fn rail(self) -> Option<Route> {
        match self {
            Route::Session | Route::Agent => Some(Route::Sessions),
            Route::Turnoff => Some(Route::Loaded),
            Route::AiRun => Some(Route::Insights),
            Route::Palette => Some(Route::Overview),
            Route::States => None,
            r => Some(r),
        }
    }
}

/// Chip selections and the chosen project, kept across screens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filters {
    /// The project the filters are set to, if any.
    pub project: Option<String>,
    /// Whether sandbox sessions are shown.
    pub show_sandbox: bool,
    /// Which chips of the Sessions screen are on, one flag per chip.
    pub sessions_chips: Vec<bool>,
    /// Which chips of the Loaded screen are on, one flag per chip.
    pub loaded_chips: Vec<bool>,
}

/// The app's own settings. Loaded from and saved to `settings.json` in the app folder by T11;
/// defaults now.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Warn when the start context reaches this share of its limit.
    pub warning_percent: u32,
    /// Whether worktrees are grouped; no screen reads it yet.
    pub group_worktrees: bool,
    /// Whether the sandbox filter starts on; no screen reads it yet.
    pub sandbox_filter: bool,
    /// Whether animations are reduced; the app reads it when it draws.
    pub reduce_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            warning_percent: 90,
            group_worktrees: true,
            sandbox_filter: true,
            reduce_motion: false,
        }
    }
}

/// Where the data comes from: the command-line flags, and the fixtures under `--sample`.
#[derive(Clone, Debug, Default)]
pub struct Data {
    /// The projects folder from --projects, if given.
    pub projects: Option<PathBuf>,
    /// The index file from --index, if given.
    pub index: Option<PathBuf>,
    /// Ignore any index file and read every transcript afresh (--no-index).
    pub no_index: bool,
    /// The sample fixture data, set by --sample.
    pub sample: Option<crate::sample::Sample>,
}

/// The state every screen shares: the route, its back stack, filters, settings and data.
#[derive(Clone, Debug)]
pub struct State {
    /// The screen being shown.
    pub route: Route,
    /// The screens to return to, the most recent last.
    pub back: Vec<Route>,
    /// The filters that the screens share.
    pub filters: Filters,
    /// The app's own settings.
    pub settings: Settings,
    /// Where the data comes from.
    pub data: Data,
    /// The project whose configuration Loaded shows and Turn off changes.
    pub project_dir: PathBuf,
    /// Which AI agent harness the app is inspecting (`Claude` or `Antigravity`).
    pub harness: kit_core::Harness,
    /// True in the real window: the first read of the transcripts runs on its own thread, with a popup.
    pub startup_read: bool,
    /// The home folder the app's own files live under (`<home>/.claude/kanban-kit`); `None` means
    /// the user's own (`HOME`). A test sets a sandbox here.
    pub home: Option<PathBuf>,
    /// Why `settings.json` could not be read, when it could not (the Settings screen says so).
    pub settings_problem: Option<String>,
    /// The board state `--screen` named for the Session or Agent page, if any.
    pub scene: Option<crate::screens::sess2::Scene>,
}

/// The most screens kept on the back stack.
const BACK_LIMIT: usize = 50;

impl State {
    /// A state on this route, with the data and the project folder given.
    pub fn new(route: Route, data: Data, project_dir: PathBuf) -> Self {
        Self {
            route,
            back: Vec::new(),
            filters: Filters::default(),
            settings: Settings::default(),
            data,
            project_dir,
            harness: kit_core::Harness::Claude,
            startup_read: false,
            home: None,
            settings_problem: None,
            scene: None,
        }
    }

    /// The folder of the app's own files, when a home folder is known.
    pub fn kit_dir(&self) -> Option<PathBuf> {
        self.home
            .clone()
            .or_else(kit_core::paths::home_dir)
            .map(|h| crate::store::dir_of_for(&h, self.harness))
    }

    /// Default transcripts root for the active harness (`~/.claude/projects` or `~/.gemini/antigravity/brain`).
    pub fn default_projects_dir(&self, home: &std::path::Path) -> PathBuf {
        match self.harness {
            kit_core::Harness::Claude => home.join(".claude/projects"),
            kit_core::Harness::Antigravity => home.join(".gemini/antigravity/brain"),
        }
    }

    /// Load `settings.json` (real data only: under `--sample` the settings are the board's) and
    /// apply what it says to the filters.
    pub fn load_settings(&mut self) {
        if self.is_sample() {
            return;
        }
        if let Some(dir) = self.kit_dir() {
            let l = crate::store::load_settings(&dir);
            self.settings = l.settings;
            self.settings_problem = l.problem;
        }
        self.apply_settings();
    }

    /// The settings drive the shared filters: the sandbox filter ON hides sandbox sessions.
    pub fn apply_settings(&mut self) {
        self.filters.show_sandbox = !self.settings.sandbox_filter;
    }
    /// Whether the app runs on the built-in sample data.
    pub fn is_sample(&self) -> bool {
        self.data.sample.is_some()
    }

    /// Go to a screen; the one left goes on the back stack. Going to the screen already shown does
    /// nothing.
    pub fn go(&mut self, to: Route) {
        if to == self.route {
            return;
        }
        self.back.push(self.route);
        if self.back.len() > BACK_LIMIT {
            self.back.remove(0);
        }
        self.route = to;
    }

    /// Back to the screen before; false when there is none.
    pub fn go_back(&mut self) -> bool {
        match self.back.pop() {
            Some(r) => {
                self.route = r;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st() -> State {
        State::new(Route::Overview, Data::default(), PathBuf::from("."))
    }

    #[test]
    fn routes_to_all_15_screens_by_name() {
        let mut s = st();
        let mut seen = std::collections::HashSet::new();
        for r in Route::ALL {
            s.go(r);
            assert_eq!(s.route, r);
            assert_eq!(Route::from_name(r.name()), Some(r));
            assert!(!r.title().is_empty() && r.ticket().starts_with("KAK-"));
            seen.insert(r);
        }
        assert_eq!(seen.len(), 15);
        assert_eq!(Route::from_name("Nope"), None);
    }

    #[test]
    fn keeps_a_back_stack() {
        let mut s = st();
        s.go(Route::Projects);
        s.go(Route::Session);
        s.go(Route::Session); // same screen: no entry
        assert_eq!(s.back, vec![Route::Overview, Route::Projects]);
        assert!(s.go_back());
        assert_eq!(s.route, Route::Projects);
        assert!(s.go_back());
        assert_eq!(s.route, Route::Overview);
        assert!(!s.go_back());
        assert_eq!(s.route, Route::Overview);
    }

    #[test]
    fn the_back_stack_is_bounded() {
        let mut s = st();
        for i in 0..200 {
            s.go(if i % 2 == 0 {
                Route::Usage
            } else {
                Route::Live
            });
        }
        assert!(s.back.len() <= 50);
    }

    #[test]
    fn rail_lighting_follows_the_boards() {
        assert_eq!(Route::Session.rail(), Some(Route::Sessions));
        assert_eq!(Route::Turnoff.rail(), Some(Route::Loaded));
        assert_eq!(Route::AiRun.rail(), Some(Route::Insights));
        assert_eq!(Route::Palette.rail(), Some(Route::Overview));
        assert_eq!(Route::States.rail(), None);
    }

    #[test]
    fn settings_default_reduce_motion_off() {
        assert!(!Settings::default().reduce_motion);
    }
}
