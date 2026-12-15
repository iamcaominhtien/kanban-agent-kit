//! Test helpers: draw a closure into a headless `egui_kittest` harness (no window) and read back
//! what the widgets recorded, or the pixels.

use crate::shot;
use crate::widgets::record::{self, Element};
use egui::{vec2, Ui, Vec2};
use egui_kittest::{Harness, HarnessBuilder};

fn builder<S>(size: Vec2) -> HarnessBuilder<S> {
    Harness::builder()
        .with_size(size)
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        // a short step, so a chord (1.5 s) does not run out between two key presses of a test
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(200)
        .with_context_setup(shot::setup)
}

/// Draw `f` on a 1440 x 810 screen and return the elements recorded by the last frame.
pub fn record_ui(mut f: impl FnMut(&mut Ui)) -> Vec<Element> {
    record::begin();
    let mut h = builder::<()>(vec2(1440.0, 810.0)).build_ui(|ui| {
        record::restart();
        f(ui);
    });
    h.run();
    drop(h);
    record::take()
}

/// Run `f` once inside a ui (to measure text, read the context).
pub fn with_ui(f: impl FnOnce(&mut Ui)) {
    let mut f = Some(f);
    let mut h = builder::<()>(vec2(400.0, 300.0)).build_ui(move |ui| {
        if let Some(f) = f.take() {
            f(ui);
        }
    });
    h.run();
}

/// Draw `f` on a canvas-coloured screen of `size` and return the picture, or `None` when this
/// machine has no GPU adapter for the headless renderer.
pub fn render_ui(size: Vec2, mut f: impl FnMut(&mut Ui)) -> Option<image::RgbaImage> {
    let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut h = builder::<()>(size).wgpu().build_ui(|ui| {
            ui.painter()
                .rect_filled(ui.ctx().content_rect(), 0.0, crate::theme::BG_CANVAS);
            f(ui);
        });
        h.run();
        h.render()
    }));
    match attempt {
        Ok(Ok(img)) => Some(img),
        Ok(Err(e)) if shot::is_no_adapter(&e) => {
            eprintln!("skipped: no GPU adapter for the headless renderer on this machine");
            None
        }
        Ok(Err(e)) => panic!("the headless render failed: {e}"),
        Err(p) if shot::is_no_adapter(&shot::panic_text(p.as_ref())) => {
            eprintln!("skipped: no GPU adapter for the headless renderer on this machine");
            None
        }
        // any other panic is a bug in what was drawn, not a missing GPU
        Err(p) => std::panic::resume_unwind(p),
    }
}

/// A harness with a state, for tests that click.
pub fn harness_state<'a, S>(
    size: Vec2,
    f: impl FnMut(&mut Ui, &mut S) + 'a,
    state: S,
) -> Harness<'a, S> {
    builder::<S>(size).build_ui_state(f, state)
}

/// Press and release the primary button at `pos` (moving there first).
pub fn click<S>(h: &mut Harness<'_, S>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.run();
    let ev = |pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    h.event(ev(true));
    h.run();
    h.event(ev(false));
    h.run();
}

/// The app at 1440 x 810 on `route` with the sample data, recording what it draws.
pub fn app_harness(route: crate::state::Route) -> Harness<'static, crate::app::App> {
    let cfg = crate::cli::Config {
        sample: true,
        ..Default::default()
    };
    record::begin();
    let mut h = builder::<crate::app::App>(vec2(1440.0, 810.0)).build_ui_state(
        |ui, app: &mut crate::app::App| {
            record::restart();
            app.draw(ui);
        },
        crate::app::App::new(&cfg, route),
    );
    h.run();
    h
}
