//! Headless drawing: `--shot` and `--dump-text` render the app through `egui_kittest` (the `wgpu`
//! renderer with `pixels_per_point` 1, so a picture is 1440 x 810 pixels on any display) and open
//! no window.

use crate::app::App;
use crate::cli::Config;
use crate::state::Route;
use crate::widgets::record::{self, Element};
use egui::vec2;
use egui_kittest::Harness;
use serde::Serialize;
use std::path::Path;

/// Width of a picture in px: the board frame width.
pub const WIDTH: u32 = 1440;
/// Height of a picture in px: the board frame height.
pub const HEIGHT: u32 = 810;

/// Fonts and image loaders: what the window installs at start.
pub fn setup(ctx: &egui::Context) {
    crate::fonts::install(ctx);
    egui_extras::install_image_loaders(ctx);
    // a click in the 8 px gap between two rail items belongs to neither
    ctx.all_styles_mut(|s| s.interaction.interact_radius = 0.0);
}

/// What draw returns: the picture, if one was drawn, and the recorded elements.
pub struct Rendered {
    /// The picture, or None when only the elements were asked for.
    pub image: Option<image::RgbaImage>,
    /// The elements the screen recorded.
    pub elements: Vec<Element>,
}

/// Draw `route` once. `pixels` asks for the picture too (needs the GPU renderer); without it only
/// the recorded elements come back, which needs no GPU at all.
pub fn draw(cfg: &Config, route: Route, pixels: bool) -> Result<Rendered, String> {
    let app = App::new_in(cfg, route, None);
    let mut builder = Harness::builder()
        .with_size(vec2(WIDTH as f32, HEIGHT as f32))
        .with_pixels_per_point(1.0)
        .with_theme(egui::Theme::Light)
        .allow_missing_glyphs()
        .with_max_steps(200)
        .with_context_setup(setup);
    if pixels {
        builder = builder.wgpu();
    }
    record::begin();
    let mut h = builder.build_ui_state(
        |ui, app: &mut App| {
            record::restart();
            app.draw(ui);
        },
        app,
    );
    // an animation that never ends must not stop the picture: draw what is on screen after the steps
    h.run_ok();
    // a transcript is read on a thread: wait for it (at most two minutes), then draw what it gave
    let t0 = std::time::Instant::now();
    while crate::screens::sess2::load::reading()
        && t0.elapsed() < std::time::Duration::from_secs(120)
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
        h.step();
    }
    h.run_ok();
    let image = if pixels { Some(h.render()?) } else { None };
    drop(h);
    Ok(Rendered {
        image,
        elements: record::take(),
    })
}

/// The layout file: the cards of one screen.
#[derive(Serialize)]
struct Layout<'a> {
    /// The cards on the screen.
    cards: Vec<LayoutCard<'a>>,
}

/// One card of the layout file: its box in px and its label.
#[derive(Serialize)]
struct LayoutCard<'a> {
    /// Left edge in px.
    x: f32,
    /// Top edge in px.
    y: f32,
    /// Width in px.
    w: f32,
    /// Height in px.
    h: f32,
    /// Label of the card in the layout file.
    label: &'a str,
}

/// Write bytes to a file in one step: a temp file beside it, then a rename.
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    // write beside, then rename: a run that is killed leaves the old file, never half a picture
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let result = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Write `NAME.png`, `NAME.layout.json` and `NAME.elements.json` into `dir` (created if needed).
pub fn write(dir: &Path, name: &str, r: &Rendered) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let image = r.image.as_ref().ok_or("no picture was drawn")?;
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let cards = record::cards(&r.elements)
        .into_iter()
        .map(|c| LayoutCard {
            x: c.x,
            y: c.y,
            w: c.w,
            h: c.h,
            label: "card",
        })
        .collect();
    let layout = serde_json::to_string_pretty(&Layout { cards }).map_err(|e| e.to_string())?;
    let elements = serde_json::to_string_pretty(&r.elements).map_err(|e| e.to_string())?;
    write_file(&dir.join(format!("{name}.png")), &png)?;
    write_file(
        &dir.join(format!("{name}.layout.json")),
        (layout + "\n").as_bytes(),
    )?;
    write_file(
        &dir.join(format!("{name}.elements.json")),
        (elements + "\n").as_bytes(),
    )?;
    Ok(())
}

/// The text of a panic payload.
pub fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<String>()
        .cloned()
        .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "unknown panic".into())
}

/// Whether a failure text says the machine has no GPU adapter (the only reason a picture may be
/// skipped).
pub fn is_no_adapter(text: &str) -> bool {
    text.to_lowercase().contains("adapter")
}
