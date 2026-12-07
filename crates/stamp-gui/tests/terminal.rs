//! The terminal of the Assistant panel, drawn by the headless renderer
//! with a real program running in it.

/// Right-clicking the terminal opens a menu of Copy and Paste: Copy takes
/// the text selected by dragging over it, Paste asks for the clipboard's
/// text, which the window then delivers as a paste. With nothing selected,
/// Copy is greyed out.
#[cfg(unix)]
#[test]
fn right_click_menu_copies_and_pastes() {
    use eframe::egui;
    use stamp_gui::assistant::terminal::Terminal;
    use stamp_gui::headless::Renderer;
    use std::collections::HashMap;

    let mut renderer = Renderer::new(600.0, 200.0, 1.0);
    stamp_gui::figure_painter::install_plot_font(&renderer.ctx);
    let mut terminal = Terminal::spawn(
        &renderer.ctx,
        "test",
        "sh",
        &[
            "-c".to_string(),
            "printf 'Hello from the terminal'; sleep 30".to_string(),
        ],
        &std::env::temp_dir(),
        HashMap::new(),
    )
    .unwrap();
    for _ in 0..200 {
        renderer.run(1, |ui| terminal.show(ui));
        if terminal.screen_text().contains("terminal") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(terminal
        .screen_text()
        .starts_with("Hello from the terminal"));

    // Drag over the first line, then open the menu.
    let row = 8.0;
    renderer.drag(egui::pos2(1.0, row), egui::pos2(150.0, row), |ui| {
        terminal.show(ui)
    });
    renderer.right_click(egui::pos2(60.0, row), |ui| terminal.show(ui));
    if let Some(folder) = std::env::var_os("STAMP_SCREENSHOTS") {
        let image = renderer.render(|ui| terminal.show(ui));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            std::path::Path::new(&folder).join("terminal_menu.png"),
            image.to_png(),
        )
        .unwrap();
    }
    let copy = *renderer
        .text_rects("Copy")
        .first()
        .expect("the menu offers Copy");
    let paste = *renderer
        .text_rects("Paste")
        .first()
        .expect("the menu offers Paste");
    renderer.click(copy.center(), |ui| terminal.show(ui));
    let copied = renderer.copied().to_vec();
    assert_eq!(copied.len(), 1, "{copied:?}");
    assert!(
        copied[0].contains("from the"),
        "the selected text: {copied:?}"
    );
    assert!(
        renderer.text_rects("Paste").is_empty(),
        "the menu closes once Copy is chosen"
    );
    assert!(paste.center().y > copy.center().y);

    // Copying ends the selection: Copy is greyed out, and does nothing.
    renderer.right_click(egui::pos2(60.0, row), |ui| terminal.show(ui));
    let copy = renderer.text_rects("Copy")[0];
    renderer.click(copy.center(), |ui| terminal.show(ui));
    assert_eq!(renderer.copied().len(), 1);

    // Paste asks the window for the clipboard's text.
    if renderer.text_rects("Paste").is_empty() {
        renderer.right_click(egui::pos2(60.0, row), |ui| terminal.show(ui));
    }
    let paste = renderer.text_rects("Paste")[0];
    renderer.click(paste.center(), |ui| terminal.show(ui));
    assert_eq!(renderer.pastes_asked(), 1);
    assert!(terminal.has_focus(), "the paste goes to the terminal");
}
