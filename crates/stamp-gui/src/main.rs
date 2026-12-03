//! STAMP graphical application: entry point.

// Do not open a console window alongside the GUI on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    let options = stamp_gui::native_options();
    // Files named on the command line are opened at start-up: a profile,
    // then optionally its metadata, or a session file.
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    eframe::run_native(
        "STAMP",
        options,
        Box::new(move |cc| {
            let mut app = stamp_gui::StampApp::new(&cc.egui_ctx);
            app.restore_from(&cc.egui_ctx, cc.storage);
            // A file that cannot be read is reported in the window: on
            // Windows there is no console to write to.
            let read = |path: &String| -> Result<stamp_gui::platform::OpenedFile, String> {
                let bytes =
                    std::fs::read(path).map_err(|e| format!("Could not read {path}: {e}"))?;
                let name = std::path::Path::new(path)
                    .file_name()
                    .map_or_else(|| path.clone(), |n| n.to_string_lossy().into_owned());
                stamp_gui::platform::OpenedFile::new(name, bytes)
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
                    Err(error) => app.show_notice(format!("Could not read {path}: {error}")),
                }
            } else if let Some(path) = arguments.first() {
                // The profile is opened as File > Load profile opens it, so
                // that its format is detected; its metadata is not read
                // when it could not be.
                match read(path) {
                    Ok(profile) => match arguments.get(1).map(read).transpose() {
                        Ok(metadata) => app.open_files_at_start(profile, metadata),
                        Err(error) => {
                            app.open_files_at_start(profile, None);
                            // Said after anything the profile had to say.
                            let notice = match app.notice() {
                                Some(notice) => format!("{notice}\n\n{error}"),
                                None => error,
                            };
                            app.show_notice(notice);
                        }
                    },
                    Err(error) => app.show_notice(error),
                }
            }
            Ok(Box::new(app))
        }),
    )
}
