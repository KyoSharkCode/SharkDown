// Release builds on Windows run without a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod shell;
mod theme;
mod thumbnails;
mod widgets;

fn main() -> eframe::Result {
    // A second copy asks the first to show its window and ends.
    let Some(instance) = shell::single_instance() else { return Ok(()) };

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/sharkdown.png"))
        .expect("icono incrustado válido");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("SharkDown")
            .with_app_id("sharkdown")
            .with_icon(icon)
            .with_inner_size([980.0, 760.0])
            .with_min_inner_size([640.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("SharkDown", options, Box::new(move |cc| Ok(Box::new(app::SharkDownApp::new(cc, instance)))))
}
