use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};
use std::{env, fs, path::PathBuf};

pub fn install_fallback(ctx: &Context) {
    let Some(windows) = env::var_os("SystemRoot") else {
        return;
    };
    let path = PathBuf::from(windows).join("Fonts");
    let Ok(bytes) = fs::read(path.join("segoeui.ttf")) else {
        return;
    };
    let mut fonts = FontDefinitions::default();
    let name = "Segoe UI".to_owned();
    fonts
        .font_data
        .insert(name.clone(), FontData::from_owned(bytes).into());
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .push(name);
    if let Ok(bytes) = fs::read(path.join("seguisb.ttf")) {
        let name = "Segoe UI Semibold".to_owned();
        let heading = FontFamily::Name("Heading".into());
        let mut fallbacks = fonts.families[&FontFamily::Proportional].clone();
        fallbacks.insert(0, name.clone());
        fonts
            .font_data
            .insert(name, FontData::from_owned(bytes).into());
        fonts.families.insert(heading.clone(), fallbacks);
        ctx.style_mut(|style| {
            style
                .text_styles
                .get_mut(&eframe::egui::TextStyle::Heading)
                .unwrap()
                .family = heading;
        });
    }
    ctx.set_fonts(fonts);
}

#[test]
fn proportional_font_covers_extended_nickname_characters() {
    let ctx = Context::default();
    install_fallback(&ctx);
    let _ = ctx.run(Default::default(), |ctx| {
        ctx.fonts_mut(|fonts| {
            let font = eframe::egui::FontId::proportional(14.0);
            assert!(fonts.has_glyphs(
                &font,
                "\u{0262}\u{026a}\u{0274}\u{0280}\u{0410}\u{041e}\u{1d04}\u{1d07}\u{1d0d}\u{1d1b}"
            ));
        });
    });
}
