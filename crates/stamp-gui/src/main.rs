//! STAMP graphical application: entry point.

// Do not open a console window alongside the GUI on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    use eframe::egui;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("STAMP")
            .with_inner_size([1280.0, 800.0])
            .with_icon(stamp_gui::icon()),
        ..Default::default()
    };
    // Files named on the command line are opened at start-up: a profile,
    // then optionally its metadata, or a session file.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    eframe::run_native(
        "STAMP",
        options,
        Box::new(move |cc| {
            let mut app = stamp_gui::StampApp::new(&cc.egui_ctx);
            app.restore_from(&cc.egui_ctx, cc.storage);
            let read = |path: &String| {
                let bytes = std::fs::read(path).ok()?;
                let name = std::path::Path::new(path)
                    .file_name()?
                    .to_string_lossy()
                    .into_owned();
                let bytes = stamp_core::text::decompress(&bytes).ok()?;
                Some((name, stamp_core::text::decode(&bytes).into_owned()))
            };
            // A session file holds its own data and metadata.
            let session = arguments.first().filter(|path| {
                std::path::Path::new(path)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(stamp_gui::session_file::EXTENSION))
            });
            if let Some(path) = session {
                match std::fs::read(path) {
                    Ok(bytes) => {
                        let name = std::path::Path::new(path)
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.clone());
                        let file = stamp_gui::platform::OpenedFile { name, bytes };
                        app.open_session_file(&cc.egui_ctx, &file);
                    }
                    Err(error) => eprintln!("Could not read {path}: {error}"),
                }
            } else {
                if let Some((name, text)) = arguments.first().and_then(read) {
                    app.load_profile(&name, &text);
                }
                if let Some((name, text)) = arguments.get(1).and_then(read) {
                    app.load_metadata(&name, &text);
                }
            }
            Ok(Box::new(app))
        }),
    )
}
