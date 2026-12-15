//! One `FontFamily::Name` per font weight. The font files are embedded at compile time: a file
//! that is missing is a compile error, not a blank glyph at run time.

use crate::theme::Face;
use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

fn bytes(face: Face) -> &'static [u8] {
    match face {
        Face::Display500 => include_bytes!("../assets/fonts/SpaceGrotesk-500.ttf"),
        Face::Display600 => include_bytes!("../assets/fonts/SpaceGrotesk-600.ttf"),
        Face::Display700 => include_bytes!("../assets/fonts/SpaceGrotesk-700.ttf"),
        Face::Sans400 => include_bytes!("../assets/fonts/BeVietnamPro-Regular.ttf"),
        Face::Sans500 => include_bytes!("../assets/fonts/BeVietnamPro-Medium.ttf"),
        Face::Sans600 => include_bytes!("../assets/fonts/BeVietnamPro-SemiBold.ttf"),
        Face::Sans700 => include_bytes!("../assets/fonts/BeVietnamPro-Bold.ttf"),
        Face::Mono500 => include_bytes!("../assets/fonts/JetBrainsMono-Medium.subset.ttf"),
    }
}

pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    for face in Face::ALL {
        let key = face.family_name().to_string();
        fonts
            .font_data
            .insert(key.clone(), Arc::new(FontData::from_static(bytes(face))));
        // the face first, then egui's default fonts for glyphs the file lacks (arrows, ✦)
        let mut list = vec![key];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(face.family(), list);
    }
    fonts
}

pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}
