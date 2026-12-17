//! One `FontFamily::Name` per font weight. The font files are embedded at compile time: a file
//! that is missing is a compile error, not a blank glyph at run time.

use crate::theme::Face;
use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// The embedded font file of a face, as bytes.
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

/// System fonts that hold Chinese, Japanese and Korean letters, tried in this order (none is embedded).
const CJK_CANDIDATES: [&str; 11] = [
    "/System/Library/Fonts/Hiragino Sans GB.ttc",
    "/System/Library/Fonts/STHeiti Medium.ttc",
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/AppleSDGothicNeo.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "C:\\Windows\\Fonts\\msyh.ttc",
    "C:\\Windows\\Fonts\\YuGothR.ttc",
];

/// The family name of the system CJK fallback in the font set.
const CJK_KEY: &str = "cjk-fallback";

/// Whether the bytes start like a TrueType, OpenType or collection file.
fn looks_like_font(b: &[u8]) -> bool {
    b.len() > 1_000_000
        && (b.starts_with(b"ttcf")
            || b.starts_with(&[0, 1, 0, 0])
            || b.starts_with(b"OTTO")
            || b.starts_with(b"true"))
}

/// The bytes of the first system CJK font that can be read, read once per run.
fn cjk_font() -> Option<Arc<Vec<u8>>> {
    static FONT: std::sync::OnceLock<Option<Arc<Vec<u8>>>> = std::sync::OnceLock::new();
    FONT.get_or_init(|| {
        CJK_CANDIDATES
            .iter()
            .filter_map(|p| std::fs::read(p).ok())
            // a file egui cannot parse would panic at startup: take the first that looks like a font
            .find(|b| looks_like_font(b))
            .map(Arc::new)
    })
    .clone()
}

/// The font set: each face is its own family, with egui's default fonts as fallback.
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
        // Vietnamese letters the mono subset lacks come from Be Vietnam Pro; arrows from Space Grotesk
        if face == Face::Mono500 {
            list.push(Face::Sans500.family_name().to_string());
        }
        if face != Face::Display500 {
            list.push(Face::Display500.family_name().to_string());
        }
        list.extend(fallback.iter().cloned());
        fonts.families.insert(face.family(), list);
    }
    // names in Chinese, Japanese or Korean (agent names can be) need a system font: last in every list
    if let Some(bytes) = cjk_font() {
        fonts.font_data.insert(
            CJK_KEY.to_string(),
            Arc::new(FontData::from_blob(bytes.clone(), 0)),
        );
        for list in fonts.families.values_mut() {
            list.push(CJK_KEY.to_string());
        }
    }
    fonts
}

/// Install the fonts into the egui context.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(definitions());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_cjk_font_is_the_last_fallback_of_every_family_when_the_machine_has_one() {
        let defs = definitions();
        if cjk_font().is_none() {
            return; // no such font here (a CI runner): names in CJK stay blank, as before
        }
        assert!(defs.font_data.contains_key(CJK_KEY));
        for (family, list) in &defs.families {
            assert_eq!(list.last().map(String::as_str), Some(CJK_KEY), "{family:?}");
        }
    }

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
    fn the_glyphs_the_shell_needs_are_in_the_fonts() {
        // a harness that does NOT allow missing glyphs: a string the fonts cannot draw panics here
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(600.0, 200.0))
            .with_context_setup(crate::shot::setup)
            .build_ui(|ui| {
                for s in [
                    "Tổng quan",
                    "Dự án",
                    "Lịch sử phiên",
                    "Usage & chi phí",
                    "Đã tải, chưa dùng",
                    "Start context",
                    "Cài đặt",
                    "Kanban Kit Monitor",
                    "Not built yet: KAK-30",
                ] {
                    crate::widgets::text::left(
                        ui,
                        egui::pos2(10.0, 10.0),
                        s,
                        &crate::theme::T_NAV,
                        crate::theme::INK,
                    );
                }
                crate::widgets::text::left(
                    ui,
                    egui::pos2(10.0, 40.0),
                    "Nhảy tới…",
                    &crate::theme::T_INPUT,
                    crate::theme::INK,
                );
                crate::widgets::text::left(
                    ui,
                    egui::pos2(10.0, 70.0),
                    "⌘K",
                    &crate::theme::T_KBD,
                    crate::theme::INK,
                );
                crate::widgets::text::left(
                    ui,
                    egui::pos2(10.0, 100.0),
                    "Sample data",
                    &crate::theme::T_PILL,
                    crate::theme::INK,
                );
            });
        h.run();
    }
}
