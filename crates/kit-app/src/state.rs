//! The state every screen shares, so a screen ticket edits its own file and not `app.rs`:
//! the route and the back stack, the filters, the app's own settings and the data handle.
//! The start-context limit and the AI opt-in are not stored here: they stay in the `kit-usage`
//! stores (`RunStore.limit`, `AiSettings.enabled`) so the CLI and the app agree.

use std::path::PathBuf;

/// The 14 screens (the boards). Palette, Turnoff and AiRun are overlays over another screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    Overview,
    Projects,
    Sessions,
    Session,
    Usage,
    Loaded,
    Context,
    Insights,
    Live,
    Settings,
    States,
    Palette,
    Turnoff,
    AiRun,
}

impl Route {
    pub const ALL: [Route; 14] = [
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
    ];

    /// The board name: what `--screen` takes and what the board files `NAME.png` and `NAME.rects.json` are called.
    pub fn name(self) -> &'static str {
        match self {
            Route::Overview => "Overview",
            Route::Projects => "Projects",
            Route::Sessions => "Sessions",
            Route::Session => "Session",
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
        }
    }

    pub fn from_name(n: &str) -> Option<Route> {
        Route::ALL.into_iter().find(|r| r.name() == n)
    }

    /// The page title of the board, as authored (the screen draws it in capitals).
    pub fn title(self) -> &'static str {
        match self {
            Route::Overview | Route::Palette => "Tổng quan",
            Route::Projects => "Dự án",
            Route::Sessions => "Lịch sử phiên",
            Route::Session => "Phiên 3f9a21",
            Route::Usage => "Usage & chi phí",
            Route::Loaded | Route::Turnoff => "Đã tải, chưa dùng",
            Route::Context => "Start context",
            Route::Insights | Route::AiRun => "Insights",
            Route::Live => "Live",
            Route::Settings => "Cài đặt",
            Route::States => "Các trạng thái",
        }
    }

    /// The ticket that builds the screen (shown by the placeholder).
    pub fn ticket(self) -> &'static str {
        match self {
            Route::Overview => "KAK-30",
            Route::Projects => "KAK-31",
            Route::Sessions | Route::Session => "KAK-32",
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
            Route::Session => Some(Route::Sessions),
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
    pub project: Option<String>,
    pub show_sandbox: bool,
    pub sessions_chips: Vec<bool>,
    pub loaded_chips: Vec<bool>,
}

/// The app's own settings. Loaded from and saved to `settings.json` in the app folder by T11;
/// defaults now.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Warn when the start context reaches this share of its limit.
    pub warning_percent: u32,
    pub group_worktrees: bool,
    pub sandbox_filter: bool,
    pub reduce_motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            warning_percent: 80,
            group_worktrees: true,
            sandbox_filter: true,
            reduce_motion: false,
        }
    }
}

/// Where the data comes from: the command-line flags, and the fixtures under `--sample`.
#[derive(Clone, Debug, Default)]
pub struct Data {
    pub projects: Option<PathBuf>,
    pub index: Option<PathBuf>,
    pub no_index: bool,
    pub sample: Option<crate::sample::Sample>,
}

#[derive(Clone, Debug)]
pub struct State {
    pub route: Route,
    pub back: Vec<Route>,
    pub filters: Filters,
    pub settings: Settings,
    pub data: Data,
    /// The project whose configuration Loaded shows and Turn off changes.
    pub project_dir: PathBuf,
}

const BACK_LIMIT: usize = 50;

impl State {
    pub fn new(route: Route, data: Data, project_dir: PathBuf) -> Self {
        Self {
            route,
            back: Vec::new(),
            filters: Filters::default(),
            settings: Settings::default(),
            data,
            project_dir,
        }
    }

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
    fn routes_to_all_14_screens_by_name() {
        let mut s = st();
        let mut seen = std::collections::HashSet::new();
        for r in Route::ALL {
            s.go(r);
            assert_eq!(s.route, r);
            assert_eq!(Route::from_name(r.name()), Some(r));
            assert!(!r.title().is_empty() && r.ticket().starts_with("KAK-"));
            seen.insert(r);
        }
        assert_eq!(seen.len(), 14);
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
