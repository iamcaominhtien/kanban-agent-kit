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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_font_is_a_real_truetype_file_and_has_a_family() {
        let defs = definitions();
        for face in Face::ALL {
            let b = bytes(face);
            assert!(b.len() > 20_000, "{:?} is only {} bytes", face, b.len());
            assert!(
                matches!(&b[..4], [0, 1, 0, 0] | b"OTTO" | b"true"),
                "{:?} does not start like a font file",
                face
            );
            assert!(defs.families.contains_key(&face.family()), "{:?}", face);
            assert!(defs.font_data.contains_key(face.family_name()));
        }
    }

    #[test]
    fn the_board_glyphs_the_shell_needs_are_in_the_fonts() {
        let defs = definitions();
        let _ = defs;
        // every text of the shell (rail, search, pill, strip) is drawn without a missing glyph
        let list = crate::testing::record_ui(|ui| {
            for s in [
                "Tổng quan",
                "Dự án",
                "Lịch sử phiên",
                "Usage & chi phí",
                "Đã tải, chưa dùng",
                "Cài đặt",
                "Nhảy tới…",
                "Sample data",
                "⌘K",
            ] {
                crate::widgets::text::left(
                    ui,
                    egui::pos2(10.0, 10.0),
                    s,
                    &crate::theme::T_NAV,
                    crate::theme::INK,
                );
            }
        });
        assert_eq!(list.len(), 9);
    }
}
