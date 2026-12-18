//! `kanban-kit-app`: the usage and token monitor window of kanban-kit.
//! Exit codes: 0 done, 1 could not draw or start, 2 a mistake of the caller.

use kit_app::{app::App, cli, shot, state::Route};
use std::process::ExitCode;

fn main() -> ExitCode {
    let cfg = match cli::parse(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {}", e.0);
            return ExitCode::from(2);
        }
    };
    if cfg.help {
        println!("{}", cli::USAGE);
        return ExitCode::SUCCESS;
    }
    if cfg.shot.is_some() && cfg.dump_text {
        eprintln!("error: --shot and --dump-text are two different runs; give one of them");
        return ExitCode::from(2);
    }
    if let Some(dir) = &cfg.shot {
        return run_shot(&cfg, dir);
    }
    if cfg.dump_text {
        let route = cfg.screen.unwrap_or(Route::Overview);
        let drawn = std::panic::catch_unwind(|| shot::draw(&cfg, route, false));
        return match drawn.unwrap_or_else(|p| Err(shot::panic_text(p.as_ref()))) {
            Ok(r) => {
                for t in kit_app::widgets::record::all_texts(&r.elements) {
                    println!("{t}");
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        };
    }
    run_window(cfg)
}

/// Prints `error: msg` to standard error and gives the exit code for a failure.
fn fail(msg: String) -> ExitCode {
    eprintln!("error: {msg}");
    ExitCode::from(1)
}

/// Draws the screens to image files in `dir` and exits, without opening a window.
fn run_shot(cfg: &cli::Config, dir: &std::path::Path) -> ExitCode {
    // a file at the path, or anywhere above it (`afile/` or `afile/sub`), is not a folder
    let mut walked = std::path::PathBuf::new();
    let below_a_file = dir.components().any(|c| {
        walked.push(c);
        walked.is_file()
    });
    if below_a_file {
        eprintln!("error: --shot {} is a file, not a folder", dir.display());
        return ExitCode::from(2);
    }
    let routes: Vec<Route> = cfg
        .screen
        .map(|r| vec![r])
        .unwrap_or_else(|| Route::ALL.to_vec());
    for route in routes {
        let drawn = std::panic::catch_unwind(|| shot::draw(cfg, route, true));
        let r = match drawn {
            Ok(Ok(r)) => r,
            Ok(Err(e)) => return fail(e),
            Err(p) => {
                return fail(format!(
                    "the headless renderer failed: {}",
                    shot::panic_text(p.as_ref())
                ))
            }
        };
        let name = cfg.scene.map(|s| s.name()).unwrap_or(route.name());
        if let Err(e) = shot::write(dir, name, &r) {
            return fail(e);
        }
    }
    ExitCode::SUCCESS
}

/// Opens the app window and runs it until the user closes it.
fn run_window(cfg: cli::Config) -> ExitCode {
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 810.0])
            .with_min_inner_size([1100.0, 700.0])
            .with_title("Kanban Kit Monitor"),
        ..Default::default()
    };
    let route = cfg.screen.unwrap_or(Route::Overview);
    let result = eframe::run_native(
        "Kanban Kit Monitor",
        opts,
        Box::new(move |cc| {
            // the same setup as the headless draw: fonts, image loaders, no click radius in gaps
            shot::setup(&cc.egui_ctx);
            let mut app = App::new_in(&cfg, route, None);
            // the window reads a big folder on its own thread and shows a popup meanwhile
            app.state.startup_read = true;
            Ok(Box::new(app))
        }),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(format!("the window could not start: {e}")),
    }
}
