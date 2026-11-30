//! STAMP graphical application.
//!
//! A native window on Windows, Linux and macOS.

pub mod app;
pub mod assistant;
pub mod figure_painter;
pub mod headless;
pub mod icons;
pub mod jobs;
pub mod layout;
pub mod platform;
pub mod plot_config;
pub mod plots;
pub mod profile_table;
pub mod select_features;
pub mod session;
pub mod session_file;
pub mod theme;
pub mod wizard;
pub mod wizard_ui;

pub use app::StampApp;

/// STAMP's icon, decoded from the PNG built into the program: the icon of
/// the window, also shown in the About window.
pub fn icon() -> eframe::egui::IconData {
    let decoder = png::Decoder::new(std::io::Cursor::new(
        &include_bytes!("../assets/icon.png")[..],
    ));
    let decode = || -> Option<eframe::egui::IconData> {
        let mut reader = decoder.read_info().ok()?;
        let mut rgba = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut rgba).ok()?;
        (info.color_type == png::ColorType::Rgba && info.bit_depth == png::BitDepth::Eight).then(
            || {
                rgba.truncate(info.buffer_size());
                eframe::egui::IconData {
                    rgba,
                    width: info.width,
                    height: info.height,
                }
            },
        )
    };
    // Without an icon the window still works.
    decode().unwrap_or_default()
}
