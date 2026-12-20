//! The command line of `kanban-kit-app`.

use crate::state::Route;
use std::path::PathBuf;

/// The usage text, shown for --help and after a usage error.
pub const USAGE: &str = "kanban-kit-app [--agent claude|antigravity] [--sample] [--screen NAME] [--shot DIR] [--dump-text]\n\
    \x20                [--projects DIR] [--index FILE] [--no-index] [--project-dir DIR]\n\
    \n\
    With no --shot and no --dump-text it opens the window. --shot DIR draws the screen(s) headless\n\
    into DIR/NAME.png (1440x810) with NAME.layout.json and NAME.elements.json. --dump-text prints\n\
    the strings the screen draws, one per line. No window opens for either.";

/// The options read from the command line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Config {
    /// Which AI agent harness to inspect (`claude` or `antigravity`).
    pub harness: kit_core::Harness,
    /// The folder given by --projects, if any.
    pub projects: Option<PathBuf>,
    /// The file given by --index, if any.
    pub index: Option<PathBuf>,
    /// Ignore any index file and read every transcript afresh (--no-index).
    pub no_index: bool,
    /// True when --sample is given: draw the sample data.
    pub sample: bool,
    /// The screen given by --screen, if any.
    pub screen: Option<Route>,
    /// The board state given by --screen (SessionV2, LogDebug, ...), if it names one.
    pub scene: Option<crate::screens::sess2::Scene>,
    /// The folder given by --shot, if any: the screens are drawn into it.
    pub shot: Option<PathBuf>,
    /// True when --dump-text is given: print the text of the screen.
    pub dump_text: bool,
    /// The project folder given by --project-dir, if any.
    pub project_dir: Option<PathBuf>,
    /// True when -h or --help is given.
    pub help: bool,
}

/// A mistake of the caller: exit code 2.
#[derive(Debug, PartialEq)]
pub struct UsageError(pub String);

/// The names of all screens and board states, joined with commas, for messages.
pub fn screen_names() -> String {
    let mut names: Vec<&str> = Route::ALL.iter().map(|r| r.name()).collect();
    for s in crate::screens::sess2::Scene::ALL {
        if !names.contains(&s.name()) {
            names.push(s.name());
        }
    }
    names.join(", ")
}

/// Read the command-line arguments into a Config, or say what is wrong with them.
pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Config, UsageError> {
    let mut cfg = Config {
        harness: match std::env::var("KANBAN_KIT_AGENT")
            .ok()
            .as_deref()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("antigravity" | "agy") => kit_core::Harness::Antigravity,
            _ => kit_core::Harness::Claude,
        },
        ..Config::default()
    };
    let mut it = args.into_iter();
    let value = |it: &mut dyn Iterator<Item = String>, flag: &str| {
        it.next()
            .filter(|v| !v.starts_with("--"))
            .ok_or_else(|| UsageError(format!("{flag} needs a value\n{USAGE}")))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--agent" => {
                let v = value(&mut it, "--agent")?;
                cfg.harness = match v.to_ascii_lowercase().as_str() {
                    "claude" => kit_core::Harness::Claude,
                    "antigravity" | "agy" => kit_core::Harness::Antigravity,
                    _ => {
                        return Err(UsageError(format!(
                            "unknown agent `{v}` (expected claude or antigravity)\n{USAGE}"
                        )))
                    }
                };
            }
            "--projects" => cfg.projects = Some(value(&mut it, "--projects")?.into()),
            "--index" => cfg.index = Some(value(&mut it, "--index")?.into()),
            "--no-index" => cfg.no_index = true,
            "--sample" => cfg.sample = true,
            "--screen" => {
                let n = value(&mut it, "--screen")?;
                if let Some(sc) = crate::screens::sess2::Scene::from_name(&n) {
                    cfg.scene = Some(sc);
                    cfg.screen = Some(sc.route());
                } else {
                    cfg.screen = Some(Route::from_name(&n).ok_or_else(|| {
                        UsageError(format!(
                            "unknown screen `{n}`; the names are: {}",
                            screen_names()
                        ))
                    })?);
                }
            }
            "--shot" => cfg.shot = Some(value(&mut it, "--shot")?.into()),
            "--dump-text" => cfg.dump_text = true,
            "--project-dir" => cfg.project_dir = Some(value(&mut it, "--project-dir")?.into()),
            "-h" | "--help" => cfg.help = true,
            other => return Err(UsageError(format!("unknown argument `{other}`\n{USAGE}"))),
        }
    }
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(a: &[&str]) -> Result<Config, UsageError> {
        parse(a.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_every_flag() {
        let c = p(&[
            "--projects",
            "/p",
            "--index",
            "/i",
            "--no-index",
            "--sample",
            "--screen",
            "AiRun",
            "--shot",
            "/s",
            "--dump-text",
            "--project-dir",
            "/d",
        ])
        .unwrap();
        assert_eq!(c.screen, Some(Route::AiRun));
        assert!(c.sample && c.no_index && c.dump_text);
        assert_eq!(c.shot, Some("/s".into()));
        assert_eq!(c.project_dir, Some("/d".into()));
    }

    #[test]
    fn an_unknown_screen_lists_the_14_names() {
        let e = p(&["--screen", "Nope"]).unwrap_err();
        for r in Route::ALL {
            assert!(e.0.contains(r.name()));
        }
    }

    #[test]
    fn a_missing_value_or_an_unknown_flag_is_a_usage_error() {
        assert!(p(&["--shot"]).is_err());
        assert!(p(&["--shot", "--sample"]).is_err());
        assert!(p(&["--bogus"]).is_err());
        assert!(p(&["--agent", "unknown"]).is_err());
    }

    #[test]
    fn parses_agent_flag() {
        assert_eq!(p(&[]).unwrap().harness, kit_core::Harness::Claude);
        assert_eq!(
            p(&["--agent", "antigravity"]).unwrap().harness,
            kit_core::Harness::Antigravity
        );
        assert_eq!(
            p(&["--agent", "claude"]).unwrap().harness,
            kit_core::Harness::Claude
        );
    }
}
