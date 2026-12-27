#![windows_subsystem = "windows"]

mod avatar;
mod fonts;
mod steam;
mod transfer;
mod ui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 625.0])
            .with_min_inner_size([560.0, 440.0])
            .with_icon(ui::window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Dota 2 Config Transfer",
        options,
        Box::new(|cc| {
            ui::configure(&cc.egui_ctx);
            fonts::install_fallback(&cc.egui_ctx);
            Ok(Box::new(ui::App::new(&cc.egui_ctx)))
        }),
    )
}
