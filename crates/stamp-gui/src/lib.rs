//! STAMP graphical application.
//!
//! A native window on Windows, Linux and macOS.

pub mod app;
pub mod assistant;
pub mod drop_down;
pub mod figure_painter;
pub mod headless;
pub mod icons;
pub mod jobs;
pub mod layout;
pub mod platform;
pub mod plot_config;
pub mod plots;
pub mod profile_table;
pub mod row_selection;
pub mod scroll_bars;
pub mod select_features;
pub mod session;
pub mod session_file;
pub mod theme;
pub mod wide_table;
pub mod wizard;
pub mod wizard_ui;

pub use app::StampApp;

/// The smallest the main window can be made, in points: room for the whole
/// menu bar (Help included) and for the frames around the plot to be used.
/// Without it Windows let the window shrink to a sliver that hid the
/// Assistant and Help menus.
pub const MIN_WINDOW_SIZE: [f32; 2] = [800.0, 560.0];

/// The smallest a window of its own holding a plot can be made.
pub const MIN_PLOT_WINDOW_SIZE: [f32; 2] = [240.0, 200.0];

/// How the main window is opened: its title, size, smallest size and icon.
pub fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("STAMP")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size(MIN_WINDOW_SIZE)
            .with_icon(icon()),
        ..Default::default()
    }
}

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

#[cfg(test)]
mod tests {
    /// The main window cannot be made smaller than its menus need, and
    /// starts larger than that.
    #[test]
    fn the_main_window_has_a_smallest_size() {
        let viewport = super::native_options().viewport;
        let smallest = viewport.min_inner_size.expect("a smallest size");
        assert_eq!(smallest, eframe::egui::Vec2::from(super::MIN_WINDOW_SIZE));
        let size = viewport.inner_size.expect("a starting size");
        assert!(size.x >= smallest.x && size.y >= smallest.y);
        assert_eq!(viewport.title.as_deref(), Some("STAMP"));
    }
}
