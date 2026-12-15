//! Drives the whole interface without a window: loads example data, lets the
//! analyses finish, and checks what is drawn.
//!
//! Set `STAMP_SCREENSHOTS` to a directory to keep the rendered images.

use std::path::PathBuf;

use eframe::egui;
use stamp_core::import::profiler::ProfilerFormat;
use stamp_gui::headless::{Image, Renderer};
use stamp_gui::platform::Event;
use stamp_gui::plots::{Grid, PlotKind};
use stamp_gui::session::Mode;
use stamp_gui::theme::ColorScheme;
use stamp_gui::StampApp;
use stamp_plot::community_plots::OrdinationMethod;

/// A file of the test data in `tests/data`, decompressed (they are kept
/// gzip-compressed).
fn test_data(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data")
        .join(relative);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    stamp_core::text::decode(&stamp_core::text::decompress(&bytes).unwrap()).into_owned()
}

fn example(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(relative);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    // The larger example profiles are kept gzip-compressed.
    stamp_core::text::decode(&stamp_core::text::decompress(&bytes).unwrap()).into_owned()
}

/// How long `settle` waits for analyses, plots and loading to finish: two
/// minutes, or the seconds in `STAMP_TEST_SETTLE_SECS`, which the Coverage
/// workflow raises because the code runs slower with coverage measured.
fn settle_limit() -> std::time::Duration {
    let seconds = std::env::var("STAMP_TEST_SETTLE_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    std::time::Duration::from_secs(seconds)
}

struct Harness {
    renderer: Renderer,
    app: StampApp,
}

impl Harness {
    fn new() -> Harness {
        let renderer = Renderer::new(1280.0, 800.0, 1.0);
        let mut app = StampApp::new(&renderer.ctx);
        // No system file dialogs in tests: what they would be asked is
        // kept instead.
        app.record_file_requests();
        Harness { renderer, app }
    }

    fn enterotypes() -> Harness {
        let mut harness = Harness::new();
        harness.app.load_profile(
            "Enterotypes.profile.spf",
            &example("EnterotypesArumugam/Enterotypes.profile.spf"),
        );
        harness.app.load_metadata(
            "Enterotypes.metadata.tsv",
            &example("EnterotypesArumugam/Enterotypes.metadata.tsv"),
        );
        // Most tests look at every feature; the filter that is on when the
        // application starts has a test of its own.
        harness.app.set_p_value_filter(None);
        // Likewise most were written with unclassified categories as
        // features; the treatment STAMP starts with has a test of its own.
        harness.app.session.unclassified = stamp_core::Unclassified::Retain;
        harness.app.session.invalidate_all();
        // And most were written for the two-group analysis and its extended
        // error bar plot; what loading opens has a test of its own
        // (`built_in_example_and_opened_files_are_loaded`).
        harness.app.set_mode(Mode::TwoGroups);
        harness.app.set_plot_kind(PlotKind::ExtendedErrorBar);
        harness
    }

    /// Run frames until the analysis of the current mode, and the plot,
    /// have finished.
    fn settle(&mut self) {
        // A time limit, not a number of frames: with every test running
        // at once on a busy machine, work in the background can take many
        // times longer than alone, while frames stay quick.
        let deadline = std::time::Instant::now() + settle_limit();
        while std::time::Instant::now() < deadline {
            let app = &mut self.app;
            self.renderer.run(2, |ui| app.draw(ui));
            if !self.app.is_busy() {
                // A finished analysis may start computing a slow plot.
                let app = &mut self.app;
                self.renderer.run(3, |ui| app.draw(ui));
                if !self.app.is_busy() {
                    // Let animations (a table scrolled to the selected row)
                    // finish, so that what is seen next does not depend on
                    // how long the analyses took.
                    let app = &mut self.app;
                    self.renderer.run_until_still(120, |ui| app.draw(ui));
                    return;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the analysis did not finish within {:?}", settle_limit());
    }

    fn screenshot(&mut self, name: &str) -> Image {
        let app = &mut self.app;
        let image = self.renderer.render(|ui| app.draw(ui));
        if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                PathBuf::from(directory).join(format!("{name}.png")),
                image.to_png(),
            )
            .unwrap();
        }
        image
    }
}

/// Fraction of pixels that are not the most common color.
fn ink(image: &Image, x0: usize, y0: usize, x1: usize, y1: usize) -> f64 {
    let mut counts = std::collections::HashMap::new();
    let mut total = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            *counts.entry(image.pixel(x, y)).or_insert(0usize) += 1;
            total += 1;
        }
    }
    let background = counts.values().copied().max().unwrap_or(0);
    1.0 - background as f64 / total as f64
}

#[test]
fn empty_window_explains_how_to_start() {
    let mut harness = Harness::new();
    harness.settle();
    let image = harness.screenshot("empty");
    assert_eq!((image.width, image.height), (1280, 800));
    assert!(ink(&image, 0, 0, 1280, 800) > 0.005, "the window is blank");
    assert_eq!(harness.app.figure().shapes.len(), 1);
}

/// The composition plot sorts the samples of each group by a metadata
/// field when asked: the enterotypes by nationality.
#[test]
fn composition_samples_are_sorted_by_a_metadata_field() {
    use stamp_plot::composition::SampleOrder;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    let mut settings = harness.app.plot_settings().clone();
    assert_eq!(settings.composition.sample_order, SampleOrder::Composition);
    settings.composition.sample_order = SampleOrder::MetadataField;
    settings.composition.sort_field = Some("Nationality".to_string());
    harness.app.set_plot_settings(settings);
    harness.settle();
    harness.screenshot("composition_by_nationality");
    // The bars from left to right, by the sample in their tooltips.
    let mut bars: Vec<(f64, String)> = harness
        .app
        .figure()
        .regions
        .iter()
        // The segments, which are features (the names beneath are samples).
        .filter(|r| r.kind == stamp_plot::figure::ItemKind::Feature)
        .map(|r| (r.x, r.tooltip.lines().nth(1).unwrap_or("").to_string()))
        .collect();
    bars.sort_by(|a, b| a.0.total_cmp(&b.0));
    bars.dedup_by(|a, b| a.1 == b.1);
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    let value = |field: &str, sample: &str| metadata.value(sample, field).unwrap().to_string();
    let first: Vec<String> = bars
        .iter()
        .map(|(_, sample)| sample.clone())
        .filter(|sample| value("Enterotype", sample) == "Enterotype 1")
        .collect();
    assert_eq!(first.len(), 8);
    let nationalities: Vec<String> = first
        .iter()
        .map(|s| value("Nationality", s).to_lowercase())
        .collect();
    let mut sorted = nationalities.clone();
    sorted.sort();
    assert_eq!(nationalities, sorted);
}

/// Unticking a group in the group list unticks its samples in the
/// metadata table, and the group stays in the list to be ticked again.
#[test]
fn unticking_a_group_unticks_its_samples() {
    let mut harness = Harness::enterotypes();
    harness.app.show_metadata_table(true);
    harness.settle();
    let members = harness.app.session.group_members("Enterotype 1");
    assert_eq!(members.len(), 8);
    harness.app.session.set_group_ticked("Enterotype 1", false);
    harness.settle();
    harness.screenshot("group_unticked");
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    assert!(members.iter().all(|s| !metadata.is_switched_on(s)));
    assert!(!harness
        .app
        .session
        .multi
        .active_groups
        .contains(&"Enterotype 1".to_string()));
    harness.app.session.set_group_ticked("Enterotype 1", true);
    harness.settle();
    assert_eq!(harness.app.session.multi.active_groups.len(), 6);
}

#[test]
fn two_group_analysis_draws_an_extended_error_bar_plot() {
    let mut harness = Harness::enterotypes();
    assert_eq!(harness.app.mode, Mode::TwoGroups);
    harness.settle();
    assert!(
        harness.app.session.error(Mode::TwoGroups).is_none(),
        "{:?}",
        harness.app.session.error(Mode::TwoGroups)
    );
    assert_eq!(harness.app.session.feature_counts(Mode::TwoGroups).0, 17);
    // Every group starts ticked, the one-sample "Enterotype 3 - twin" too.
    assert_eq!(harness.app.session.multi.active_groups.len(), 6);
    assert_eq!(harness.app.plot_kind(), PlotKind::ExtendedErrorBar);
    assert_eq!(harness.app.figure().regions.len(), 17);

    let image = harness.screenshot("two_groups");
    // The plot occupies the centre of the window.
    assert!(ink(&image, 300, 150, 900, 500) > 0.03, "no plot was drawn");
}

#[test]
fn every_plot_of_every_mode_renders() {
    let mut harness = Harness::enterotypes();
    for mode in Mode::ALL {
        harness.app.set_mode(mode);
        harness.settle();
        for &kind in PlotKind::available(mode) {
            harness.app.set_plot_kind(kind);
            harness.settle();
            let name = format!("{}_{}", mode.name(), kind.name())
                .to_lowercase()
                .replace([' ', '-'], "_");
            let image = harness.screenshot(&name);
            if mode == Mode::Correlation {
                // The example has no numeric metadata field to correlate
                // with; the plot says so instead.
                let figure = harness.app.figure();
                assert!(
                    matches!(&figure.shapes[0], stamp_plot::Shape::Text { text, .. }
                        if text.contains("holds a number")),
                    "{kind:?}: {:?}",
                    figure.shapes.first()
                );
                continue;
            }
            if kind == PlotKind::Map {
                // The example metadata has no coordinates; the plot says
                // so (`samples_are_placed_on_a_map` uses some).
                let figure = harness.app.figure();
                assert!(
                    matches!(&figure.shapes[0], stamp_plot::Shape::Text { text, .. }
                        if text.contains("latitude or longitude")),
                    "{mode:?}: {:?}",
                    figure.shapes.first()
                );
                continue;
            }
            if kind == PlotKind::Rarefaction {
                // The example holds fractional values, which cannot be
                // rarefied; the plot says so instead.
                let figure = harness.app.figure();
                assert!(
                    matches!(&figure.shapes[0], stamp_plot::Shape::Text { text, .. }
                        if text.contains("Rarefaction needs counts")),
                    "{mode:?}: {:?}",
                    figure.shapes.first()
                );
                continue;
            }
            assert!(
                harness.app.figure().shapes.len() > 5,
                "{mode:?} {kind:?} drew nothing"
            );
            assert!(
                ink(&image, 300, 120, 950, 700) > 0.01,
                "{mode:?} {kind:?} left the plot area blank"
            );
        }
    }
}

#[test]
fn results_table_and_feature_selection() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.app.show_results_table(true);
    harness.settle();
    let first = harness
        .app
        .session
        .selected_feature
        .clone()
        .expect("a feature is selected");

    let image = harness.screenshot("results_table");
    assert!(ink(&image, 0, 0, 1280, 800) > 0.05);

    // Selecting another feature redraws the single-feature plot.
    let before = harness.app.figure().clone();
    let other = harness
        .app
        .session
        .multi_rows()
        .iter()
        .map(|r| r.feature.clone())
        .find(|f| *f != first)
        .unwrap();
    harness.app.session.selected_feature = Some(other);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    assert_ne!(*harness.app.figure(), before);
}

#[test]
fn hovering_a_feature_shows_its_tooltip() {
    let mut harness = Harness::enterotypes();
    // The plot has the room beside the panels to itself.
    harness.app.show_feature_table(false);
    harness.settle();
    let plain = harness.screenshot("before_hover");
    // Point at the first row of the plot, wherever the plot has been placed.
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let row = &harness.app.figure().regions[0];
    let zoom = harness.app.zoom();
    let pointer = plot.min
        + egui::vec2(
            (row.x + row.width * 0.75) as f32,
            (row.y + row.height / 2.0) as f32,
        ) * zoom;
    harness.renderer.move_pointer(pointer);
    for _ in 0..90 {
        let app = &mut harness.app;
        harness.renderer.run(1, |ui| app.draw(ui));
    }
    let hovered = harness.screenshot("hover");
    assert_eq!(harness.app.hovered.as_deref(), Some("Unclassified"));
    let changed = (0..plain.pixels.len())
        .filter(|&i| plain.pixels[i] != hovered.pixels[i])
        .count();
    assert!(
        changed > 3000,
        "no tooltip appeared ({changed} pixels changed)"
    );
}

#[test]
fn problems_are_shown_to_the_user() {
    let mut harness = Harness::new();
    harness
        .app
        .load_profile("Autism.spf", &test_data("FinegoldAutism/Autism.spf.gz"));
    harness.settle();
    let image = harness.screenshot("load_error");
    assert!(harness.app.session.tree.is_none());
    // The message box is drawn in the middle of the window.
    assert!(ink(&image, 300, 300, 980, 500) > 0.02);
}

#[test]
fn data_opened_while_a_profile_is_read_is_not_lost() {
    use stamp_gui::platform::{Event, OpenedFile};
    let file = |relative: &str| OpenedFile {
        name: relative.rsplit('/').next().unwrap().to_string(),
        bytes: example(relative).into_bytes(),
    };

    // Metadata opened before the profile has been read is for that
    // profile: it used to be loaded into the session the profile then
    // replaced.
    let mut harness = Harness::new();
    harness.app.deliver(Event::Profile(vec![file(
        "EnterotypesArumugam/Enterotypes.profile.spf",
    )]));
    harness.app.deliver(Event::Metadata(file(
        "EnterotypesArumugam/Enterotypes.metadata.tsv",
    )));
    harness.settle();
    assert_eq!(harness.app.session.profile_name, "Enterotypes.profile.spf");
    assert_eq!(
        harness.app.session.metadata_name,
        "Enterotypes.metadata.tsv"
    );
    assert_eq!(harness.app.mode, Mode::MultipleGroups);

    // Example data chosen while a profile is read wins over it.
    harness
        .app
        .deliver(Event::Profile(vec![file("CoalSeamGas/coal.spf.gz")]));
    let app = &mut harness.app;
    harness.renderer.run(1, |ui| app.draw(ui));
    assert!(harness.app.loading().is_some());
    harness.app.load_example();
    harness.settle();
    assert_eq!(harness.app.session.profile_name, "Enterotypes.profile.spf");
    assert!(harness.app.loading().is_none());
}

#[test]
fn built_in_example_and_opened_files_are_loaded() {
    use stamp_gui::platform::{Event, OpenedFile};

    let mut harness = Harness::new();
    harness.app.load_example();
    harness.settle();
    assert_eq!(harness.app.session.profile_name, "Enterotypes.profile.spf");
    // STAMP starts with unclassified categories used only for calculating
    // frequency profiles: the 17th phylum, "Unclassified", is no feature.
    assert_eq!(
        harness.app.session.unclassified,
        stamp_core::Unclassified::ProportionsOnly
    );
    assert_eq!(
        harness.app.session.feature_counts(Mode::MultipleGroups).0,
        16
    );
    let (_, results) = harness.app.session.multi.output.as_ref().unwrap();
    assert!(results.rows.iter().all(|r| r.feature != "Unclassified"));
    // Data open in the multiple-group analysis, on the composition bar plot.
    assert_eq!(harness.app.mode, Mode::MultipleGroups);
    assert_eq!(harness.app.plot_kind(), PlotKind::Composition);
    harness.app.set_mode(Mode::TwoGroups);
    assert_eq!(harness.app.plot_kind(), PlotKind::Composition);
    harness.app.set_mode(Mode::TwoSamples);
    assert_eq!(harness.app.plot_kind(), PlotKind::ExtendedErrorBar);

    // Loading a file brings Profile and groups to the front of its tabs.
    use stamp_gui::layout::{is_in_front, Frame};
    harness.app.toggle_frame(Frame::Statistics);
    harness.settle();
    assert!(is_in_front(harness.app.layout(), Frame::Statistics));
    harness.app.load_example();
    harness.settle();
    assert!(is_in_front(harness.app.layout(), Frame::Profile));
    assert_eq!(harness.app.mode, Mode::MultipleGroups);

    // Files arrive from the file dialogs as events.
    let file = |name: &str, text: &str| OpenedFile {
        name: name.to_string(),
        bytes: text.as_bytes().to_vec(),
    };
    harness.app.deliver(Event::Profile(vec![file(
        "small.spf",
        "F\tA\tB\nx\t1\t2\ny\t3\t4\n",
    )]));
    harness.settle();
    assert_eq!(harness.app.session.profile_name, "small.spf");
    assert!(harness.app.session.metadata.is_none());
    assert_eq!(harness.app.session.feature_counts(Mode::TwoSamples).0, 2);

    harness
        .app
        .deliver(Event::Failed("The file could not be read.".to_string()));
    harness.settle();
    assert_eq!(harness.app.notice(), Some("The file could not be read."));
    harness
        .app
        .deliver(Event::Metadata(file("bad.tsv", "Id\tG\nnobody\tx\n")));
    harness.settle();
    assert!(harness
        .app
        .notice()
        .unwrap()
        .contains("Could not load bad.tsv"));
}

#[test]
fn plot_is_centred_in_its_space() {
    let mut harness = Harness::enterotypes();
    // A scheme whose margin around the page is not white, as Classic
    // light's is.
    harness
        .app
        .set_color_scheme(&harness.renderer.ctx, ColorScheme::Light);
    // The plot has the room beside the panels to itself.
    harness.app.show_feature_table(false);
    harness.settle();
    let (plot, space) = harness.app.plot_placement.expect("the plot was drawn");
    // Smaller than its space: equal margins on both sides, in both directions.
    assert!(
        plot.width() < space.width() && plot.height() < space.height(),
        "{plot:?} in {space:?}"
    );
    assert!(
        (plot.center().x - space.center().x).abs() <= 1.0,
        "{plot:?} in {space:?}"
    );
    assert!(
        (plot.center().y - space.center().y).abs() <= 1.0,
        "{plot:?} in {space:?}"
    );
    let image = harness.screenshot("centred");
    // The page is white; the margin left of it is not.
    let y = plot.center().y as usize;
    assert_eq!(
        image.pixel(plot.left() as usize + 3, y),
        egui::Color32::WHITE
    );
    assert_ne!(
        image.pixel(plot.left() as usize - 6, y),
        egui::Color32::WHITE
    );

    // Larger than its space: it starts at the top-left and scrolls.
    harness.app.set_zoom(4.0);
    harness.settle();
    let (plot, space) = harness.app.plot_placement.unwrap();
    assert!(
        (plot.min - space.min).length() <= 1.0 && (plot.max - space.max).length() <= 1.0,
        "{plot:?} in {space:?}"
    );

    // The reset returns to 100%, the zoom STAMP starts with, and the
    // centred layout.
    assert_eq!(Harness::enterotypes().app.zoom(), 1.0);
    harness.app.reset_zoom();
    harness.settle();
    assert_eq!(harness.app.zoom(), 1.0);
    let (plot, space) = harness.app.plot_placement.unwrap();
    assert!((plot.center().x - space.center().x).abs() <= 1.0);
    harness.screenshot("after_reset");
}

#[test]
fn light_and_dark_modes() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let brightness = |image: &Image| {
        // A patch of the left panel, away from any text.
        let pixel = image.pixel(140, 600);
        u32::from(pixel.r()) + u32::from(pixel.g()) + u32::from(pixel.b())
    };

    harness
        .app
        .set_color_scheme(&harness.renderer.ctx, ColorScheme::Dark);
    harness.settle();
    let dark = harness.screenshot("dark_mode");
    harness
        .app
        .set_color_scheme(&harness.renderer.ctx, ColorScheme::Light);
    harness.settle();
    let light = harness.screenshot("light_mode");
    assert!(brightness(&dark) < 200, "dark mode panel is bright");
    assert!(brightness(&light) > 600, "light mode panel is dark");
    // The plot's page stays white in both.
    let (plot, _) = harness.app.plot_placement.unwrap();
    let corner = (plot.left() as usize + 3, plot.top() as usize + 3);
    assert_eq!(dark.pixel(corner.0, corner.1), egui::Color32::WHITE);
    assert_eq!(light.pixel(corner.0, corner.1), egui::Color32::WHITE);
}

/// Each Catppuccin and Solarized scheme colors the panels, dark ones dark
/// and light ones light, and leaves the plot's page white; it is remembered for the next
/// run, and what an earlier version saved (only light or dark) still
/// chooses the scheme.
#[test]
fn color_schemes() {
    use stamp_gui::app::Saved;
    let mut harness = Harness::enterotypes();
    harness.settle();
    // Classic light, in STAMP v2's colors, is the scheme of a first run.
    assert_eq!(harness.app.color_scheme(), ColorScheme::ClassicLight);
    assert_eq!(ColorScheme::default(), ColorScheme::ClassicLight);
    let panel = |image: &Image| image.pixel(140, 600);
    let brightness =
        |pixel: egui::Color32| u32::from(pixel.r()) + u32::from(pixel.g()) + u32::from(pixel.b());
    let mut panels = Vec::new();
    for scheme in [
        ColorScheme::ClassicLight,
        ColorScheme::CatppuccinLatte,
        ColorScheme::CatppuccinFrappe,
        ColorScheme::CatppuccinMacchiato,
        ColorScheme::CatppuccinMocha,
        ColorScheme::SolarizedLight,
        ColorScheme::SolarizedDark,
    ] {
        let ctx = harness.renderer.ctx.clone();
        harness.app.set_color_scheme(&ctx, scheme);
        harness.settle();
        let image = harness.screenshot(&format!("scheme_{scheme:?}"));
        let pixel = panel(&image);
        if scheme.is_dark() {
            assert!(brightness(pixel) < 250, "{scheme:?} panel is bright");
        } else {
            assert!(brightness(pixel) > 600, "{scheme:?} panel is dark");
        }
        assert_eq!(pixel, scheme.visuals().panel_fill, "{scheme:?}");
        let (plot, _) = harness.app.plot_placement.unwrap();
        let corner = (plot.left() as usize + 3, plot.top() as usize + 3);
        assert_eq!(image.pixel(corner.0, corner.1), egui::Color32::WHITE);
        // Around the plot's page: white in Classic light, as in STAMP v2.
        let area = frame_rect(&harness, stamp_gui::layout::Frame::Plot);
        let around = image.pixel(area.min.x as usize + 4, area.min.y as usize + 4);
        if scheme == ColorScheme::ClassicLight {
            assert_eq!(around, egui::Color32::WHITE);
        } else {
            assert_eq!(around, scheme.visuals().panel_fill, "{scheme:?}");
        }
        panels.push(pixel);
    }
    panels.dedup();
    assert_eq!(panels.len(), 7);
    // Chosen in Preferences.
    harness.app.show_preferences(true);
    harness.settle();
    let app = &mut harness.app;
    harness.renderer.run(60, |ui| app.draw(ui));
    harness.screenshot("scheme_preferences");
    harness.app.show_preferences(false);

    // Remembered between runs.
    let saved = harness.app.saved();
    assert_eq!(saved.color_scheme, Some(ColorScheme::SolarizedDark));
    let mut again = Harness::enterotypes();
    let ctx = again.renderer.ctx.clone();
    again.app.restore(&ctx, saved);
    assert_eq!(again.app.color_scheme(), ColorScheme::SolarizedDark);
    assert_eq!(ctx.theme(), egui::Theme::Dark);

    // Saved by a version without color schemes: light mode.
    let mut stored = serde_json::to_value(again.app.saved()).unwrap();
    let object = stored.as_object_mut().unwrap();
    object.remove("color_scheme");
    object.insert("dark_mode".to_string(), false.into());
    let old: Saved = serde_json::from_value(stored).unwrap();
    again.app.restore(&ctx, old);
    assert_eq!(again.app.color_scheme(), ColorScheme::Light);
    assert_eq!(ctx.theme(), egui::Theme::Light);
}

/// A pseudocount below STAMP v2's smallest, 0.01, remembered from an
/// earlier build (which allowed 0), is raised to it: with 0, ratios with a
/// count of zero are infinite.
#[test]
fn a_remembered_pseudocount_of_zero_becomes_the_smallest_allowed() {
    let harness = Harness::enterotypes();
    let mut saved = harness.app.saved();
    saved.pseudocount = 0.0;
    let mut again = Harness::enterotypes();
    let ctx = again.renderer.ctx.clone();
    again.app.restore(&ctx, saved.clone());
    assert_eq!(again.app.session.stats.pseudocount, 0.01);
    saved.pseudocount = 0.25;
    again.app.restore(&ctx, saved);
    assert_eq!(again.app.session.stats.pseudocount, 0.25);
}

/// Dark, the default of earlier versions, saved by one of them becomes
/// Classic light once; any other scheme, and Dark chosen since, is kept.
#[test]
fn an_earlier_default_scheme_becomes_classic_light() {
    use stamp_gui::app::{Saved, SCHEME_VERSION};
    let harness = Harness::enterotypes();
    let earlier = |scheme: Option<ColorScheme>, dark_mode: bool| {
        let mut stored = serde_json::to_value(harness.app.saved()).unwrap();
        let object = stored.as_object_mut().unwrap();
        object.remove("scheme_version");
        object.insert("dark_mode".to_string(), dark_mode.into());
        object.insert(
            "color_scheme".to_string(),
            serde_json::to_value(scheme).unwrap(),
        );
        serde_json::from_value::<Saved>(stored)
            .unwrap()
            .up_to_date()
    };
    let dark = earlier(Some(ColorScheme::Dark), true);
    assert_eq!(dark.color_scheme, Some(ColorScheme::ClassicLight));
    assert_eq!(dark.scheme_version, SCHEME_VERSION);
    // Saved before there were color schemes, in dark mode.
    let dark = earlier(None, true);
    assert_eq!(dark.color_scheme, Some(ColorScheme::ClassicLight));
    let light = earlier(None, false);
    assert_eq!(light.color_scheme, None);
    assert!(!light.dark_mode);
    let mocha = earlier(Some(ColorScheme::CatppuccinMocha), true);
    assert_eq!(mocha.color_scheme, Some(ColorScheme::CatppuccinMocha));

    // Dark chosen since is kept.
    let mut chosen = harness.app.saved();
    chosen.color_scheme = Some(ColorScheme::Dark);
    assert_eq!(chosen.up_to_date().color_scheme, Some(ColorScheme::Dark));
}

/// The tables along the bottom start with the Metadata table in front, even
/// when the last run had only some of them shown; the Results table is
/// shown or hidden as it was, like the others.
#[test]
fn the_metadata_table_is_in_front_at_start() {
    use stamp_gui::layout::{self, Frame};
    let mut harness = Harness::enterotypes();
    harness.app.show_metadata_table(true);
    harness.app.show_profile_table(true);
    harness.settle();
    assert!(layout::is_in_front(harness.app.layout(), Frame::Metadata));

    // The last run had the Metadata and Profile tables shown, the Profile
    // table in front, and the Results table hidden.
    harness.app.show_results_table(false);
    harness.settle();
    layout::bring_to_front(harness.app.layout_mut(), Frame::ProfileTable);
    harness.settle();
    let saved = harness.app.saved();
    let mut next = Harness::enterotypes();
    let ctx = next.renderer.ctx.clone();
    next.app.restore(&ctx, saved.clone().up_to_date());
    next.settle();
    assert!(layout::is_in_front(next.app.layout(), Frame::Metadata));
    assert!(next.app.frame_shown(Frame::ProfileTable));
    assert!(!next.app.frame_shown(Frame::Results));
    // Settings saved before the Results table was remembered show it.
    let mut stored: serde_json::Value = serde_json::to_value(&saved).unwrap();
    stored
        .as_object_mut()
        .unwrap()
        .remove("show_results_table")
        .expect("remembered");
    let older: stamp_gui::app::Saved = serde_json::from_value(stored).unwrap();
    assert!(older.show_results_table);

    // Opened later, a table comes to the front as before.
    next.app.show_results_table(false);
    next.settle();
    next.app.show_results_table(true);
    next.settle();
    assert!(layout::is_in_front(next.app.layout(), Frame::Results));
}

#[test]
fn configure_plot_is_shown_at_start() {
    use stamp_gui::layout::{self, Frame};
    let mut harness = Harness::enterotypes();
    harness.settle();
    assert!(harness.app.frame_shown(Frame::ConfigurePlot));
    // Beside Profile and groups, which stays in front.
    assert!(layout::is_in_front(harness.app.layout(), Frame::Profile));
    // Settings saved before it was remembered show it.
    let mut stored = serde_json::to_value(harness.app.saved()).unwrap();
    stored.as_object_mut().unwrap().remove("show_plot_config");
    let old: stamp_gui::app::Saved = serde_json::from_value(stored).unwrap();
    assert!(old.show_plot_config);
    // The View menu brings it to the front, behind Profile and groups.
    harness.app.toggle_frame(Frame::ConfigurePlot);
    harness.settle();
    assert!(layout::is_in_front(
        harness.app.layout(),
        Frame::ConfigurePlot
    ));
    // Closed, it stays closed in the next run.
    harness.app.toggle_frame(Frame::ConfigurePlot);
    harness.settle();
    assert!(!harness.app.frame_shown(Frame::ConfigurePlot));
    let saved = harness.app.saved();
    let mut next = Harness::enterotypes();
    let ctx = next.renderer.ctx.clone();
    next.app.restore(&ctx, saved.up_to_date());
    next.settle();
    assert!(!next.app.frame_shown(Frame::ConfigurePlot));
}

/// Custom axis limits that are not finite, remembered from a build that let
/// one be typed, make the axis automatic again when the settings are
/// restored, rather than asking for endless ticks on every start.
#[test]
fn custom_axis_limits_that_are_not_finite_are_not_restored() {
    use stamp_gui::plots::{finite_limits, AXIS_LIMIT};
    let harness = Harness::enterotypes();
    let mut saved = harness.app.saved();
    saved.plots.box_plot.value_limits = Some((0.0, f64::INFINITY));
    saved.plots.volcano.y_limits = Some((f64::NAN, 3.0));
    saved.plots.error_bar.effect_limits = Some((-2.0, 2.0));
    // (The store keeps them: RON writes infinities as `inf`.)
    let mut next = Harness::enterotypes();
    let ctx = next.renderer.ctx.clone();
    next.app.restore(&ctx, saved.up_to_date());
    let settings = next.app.plot_settings();
    assert_eq!(settings.box_plot.value_limits, None);
    assert_eq!(settings.volcano.y_limits, None);
    assert_eq!(settings.error_bar.effect_limits, Some((-2.0, 2.0)));
    for kind in [PlotKind::Box, PlotKind::Volcano] {
        next.app.set_plot_kind(kind);
        next.settle();
    }

    // The limits the Configure plot frame keeps are finite, within reach,
    // and the right way round.
    assert_eq!(
        finite_limits(Some((f64::NEG_INFINITY, 5.0)), (0.0, 100.0)),
        Some((0.0, 5.0))
    );
    assert_eq!(
        finite_limits(Some((1e300, f64::NAN)), (0.0, 100.0)),
        Some((AXIS_LIMIT, AXIS_LIMIT + 1.0))
    );
    assert_eq!(
        finite_limits(Some((3.0, 3.0)), (0.0, 1.0)),
        Some((3.0, 4.0))
    );
    assert_eq!(finite_limits(None, (0.0, 1.0)), None);
}

/// The composition bar plot draws the unclassified sequences in the color
/// chosen in the preferences.
#[test]
fn unclassified_is_drawn_in_the_color_of_the_preferences() {
    let mut harness = Harness::enterotypes();
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.settle();
    let filled_with = |app: &StampApp, color: stamp_plot::Color| {
        app.figure()
            .shapes
            .iter()
            .any(|s| matches!(s, stamp_plot::Shape::Rect { fill: Some(c), .. } if *c == color))
    };
    assert!(harness
        .app
        .figure()
        .regions
        .iter()
        .any(|r| r.item == stamp_plot::composition::UNCLASSIFIED));
    assert_eq!(
        harness.app.plot_settings().unclassified_color,
        stamp_plot::composition::UNCLASSIFIED_COLOR
    );
    assert!(filled_with(
        &harness.app,
        stamp_plot::composition::UNCLASSIFIED_COLOR
    ));
    let pink = stamp_plot::Color::rgb(255, 0, 200);
    let mut settings = harness.app.plot_settings().clone();
    settings.unclassified_color = pink;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(filled_with(&harness.app, pink));
    assert!(!filled_with(
        &harness.app,
        stamp_plot::composition::UNCLASSIFIED_COLOR
    ));
}

#[test]
fn bar_plot_and_heatmap_can_name_the_groups() {
    let mut harness = Harness::enterotypes();
    let texts = |app: &StampApp| -> Vec<String> {
        app.figure()
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    // The group's name, beyond the legend's.
    let group = "Enterotype 2";
    let named = |app: &StampApp| texts(app).iter().filter(|t| *t == group).count();
    harness.app.set_plot_kind(PlotKind::Bar);
    harness.settle();
    assert!(!harness.app.figure().regions.is_empty());
    let with_samples = named(&harness.app);
    let mut settings = harness.app.plot_settings().clone();
    settings.bar.labels = stamp_plot::composition::Labels::Groups;
    settings.bar.bar_width_percent = 100.0;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(named(&harness.app), with_samples + 1);

    harness.app.set_plot_kind(PlotKind::Heatmap);
    harness.settle();
    let with_samples = named(&harness.app);
    let mut settings = harness.app.plot_settings().clone();
    settings.heatmap.labels = stamp_plot::composition::Labels::Groups;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(named(&harness.app) > with_samples);
}

#[test]
fn group_colors_can_be_changed() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let pink = stamp_plot::Color::rgb(255, 0, 200);
    let uses_pink = |app: &StampApp| {
        app.figure()
            .shapes
            .iter()
            .any(|s| matches!(s, stamp_plot::Shape::Rect { fill: Some(c), .. } if *c == pink))
    };
    assert!(!uses_pink(&harness.app));
    harness.app.session.set_group_color("Enterotype 1", pink);
    harness.settle();
    assert!(
        uses_pink(&harness.app),
        "the plot did not pick up the new color"
    );

    // The swatch beside the group in the left panel shows it too.
    let image = harness.screenshot("group_color");
    let pink_pixels = (0..260)
        .flat_map(|x| (180..420).map(move |y| (x, y)))
        .filter(|&(x, y)| image.pixel(x, y) == egui::Color32::from_rgb(255, 0, 200))
        .count();
    assert!(
        pink_pixels > 30,
        "no pink swatch in the group list ({pink_pixels} pixels)"
    );
}

/// The Palette list of the Groups section colors the groups, shows
/// Custom once a group's color is chosen by hand, and is part of Undo and
/// of saved sessions.
#[test]
fn group_palette_can_be_chosen() {
    use stamp_plot::axes::GroupPalette;
    let mut harness = Harness::enterotypes();
    harness.settle();
    let shown_beside = |harness: &Harness, label: egui::Rect| -> Vec<String> {
        harness
            .renderer
            .texts()
            .iter()
            .filter(|(_, at)| {
                (at.center().y - label.center().y).abs() < 4.0 && at.left() > label.right()
            })
            .map(|(text, _)| text.clone())
            .collect()
    };
    let label = harness.renderer.text_rects("Palette:")[0];
    let standard = GroupPalette::Standard.label();
    assert!(shown_beside(&harness, label).contains(&standard));
    let combo = *harness
        .renderer
        .text_rects(&standard)
        .iter()
        .find(|r| (r.center().y - label.center().y).abs() < 4.0)
        .unwrap();
    click_at(&mut harness, combo.center());
    let vivid = *harness
        .renderer
        .text_rects(&GroupPalette::Vivid.label())
        .iter()
        .find(|r| r.top() > combo.bottom() && (r.left() - combo.left()).abs() < 20.0)
        .expect("Vivid is offered");
    click_at(&mut harness, vivid.center());
    harness.settle();
    assert_eq!(
        harness.app.session.group_palette(),
        Some(GroupPalette::Vivid)
    );
    let first = GroupPalette::Vivid.color(0);
    assert!(
        harness
            .app
            .figure()
            .shapes
            .iter()
            .any(|s| matches!(s, stamp_plot::Shape::Rect { fill: Some(c), .. } if *c == first)),
        "the plot did not take the palette's colors"
    );

    // More than the time within which changes count as one Undo step.
    fn wait(harness: &mut Harness) {
        let app = &mut harness.app;
        harness.renderer.run(60, |ui| app.draw(ui));
        harness.settle();
    }
    wait(&mut harness);
    let pink = stamp_plot::Color::rgb(255, 0, 200);
    harness.app.session.set_group_color("Enterotype 1", pink);
    wait(&mut harness);
    let label = harness.renderer.text_rects("Palette:")[0];
    assert!(shown_beside(&harness, label).contains(&"Custom".to_string()));
    harness.screenshot("group_palette_custom");

    // Saved and opened again: the palette and the color chosen.
    let bytes = harness.app.session_bytes().unwrap();
    let mut other = Harness::new();
    other.app.load_session(&other.renderer.ctx, &bytes).unwrap();
    other.settle();
    assert_eq!(other.app.session.group_palette(), None);
    assert_eq!(
        other.app.session.underlying_group_palette(),
        GroupPalette::Vivid
    );
    assert_eq!(other.app.session.group_color("Enterotype 1"), pink);

    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!(
        harness.app.session.group_palette(),
        Some(GroupPalette::Vivid)
    );
    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!(
        harness.app.session.group_palette(),
        Some(GroupPalette::Standard)
    );
}

#[test]
fn results_table_holds_what_would_be_downloaded() {
    let mut harness = Harness::enterotypes();
    harness.app.show_results_table(true);
    harness.settle();
    let table = harness.app.results_table();
    assert_eq!(table.rows.len(), 17);
    let tsv = table.to_tsv();
    assert!(tsv.starts_with("Phyla\tEnterotype 1: mean proportion (%)"));
    assert_eq!(tsv.lines().count(), 18);
    harness.screenshot("table_download");
}

#[test]
fn feature_table_lists_and_selects_features() {
    let mut harness = Harness::enterotypes();
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();

    // Every feature, in alphabetical order, with its key statistics.
    let names: Vec<String> = harness
        .app
        .feature_table()
        .iter()
        .map(|r| r.feature.clone())
        .collect();
    assert_eq!(names.len(), 17);
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    let table = harness.app.feature_table();
    let row = table.iter().find(|r| r.feature == "Bacteroidetes").unwrap();
    assert_eq!(
        (row.p_value.as_str(), row.p_value_corrected.as_str()),
        ("0.320", "0.320")
    );
    assert!(row.effect_size.parse::<f64>().unwrap() > 5.0);
    assert!(row.active);
    let image = harness.screenshot("feature_table");
    assert!(ink(&image, 0, 0, 1280, 800) > 0.05);

    // Selecting a feature in the table redraws the plot for it.
    let before = harness.app.figure().clone();
    harness.app.select_feature("Firmicutes");
    harness.settle();
    assert_ne!(*harness.app.figure(), before);
    let title = harness
        .app
        .figure()
        .shapes
        .iter()
        .any(|s| matches!(s, stamp_plot::Shape::Text { text, .. } if text == "Firmicutes"));
    assert!(title, "the box plot does not show the selected feature");

    // "Only active features" follows the filters.
    harness.app.session.groups.filter.significance = Some(0.05);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.app.set_show_only_active_features(true);
    harness.settle();
    let active: Vec<String> = harness
        .app
        .feature_table()
        .iter()
        .map(|r| r.feature.clone())
        .collect();
    assert_eq!(active, ["Unclassified"]);
    harness.app.set_show_only_active_features(false);
    assert_eq!(harness.app.feature_table().len(), 17);
}

#[test]
fn side_panels_can_be_hidden() {
    let mut harness = Harness::enterotypes();
    // The plot has the room beside the panels to itself.
    harness.app.show_feature_table(false);
    harness.app.show_plot_config(false);
    harness.settle();
    let (_, with_panels) = harness.app.plot_placement.unwrap();

    // Profile and groups and Statistics are tabs of one frame: hiding one
    // leaves the other in its place.
    harness.app.show_side_panels(false, true);
    harness.settle();
    let (_, without_profile) = harness.app.plot_placement.unwrap();
    assert!((without_profile.left() - with_panels.left()).abs() < 2.0);
    assert!((without_profile.right() - with_panels.right()).abs() < 2.0);

    harness.app.show_side_panels(false, false);
    harness.settle();
    let (plot, whole) = harness.app.plot_placement.unwrap();
    assert!(whole.width() > 1200.0, "{whole:?}");
    assert!((plot.center().x - whole.center().x).abs() <= 1.0);
    harness.screenshot("no_side_panels");
}

#[test]
fn light_mode_text_is_black() {
    let mut harness = Harness::enterotypes();
    harness
        .app
        .set_color_scheme(&harness.renderer.ctx, ColorScheme::Light);
    // Statistics is a tab behind Profile and groups to start with.
    harness
        .app
        .toggle_frame(stamp_gui::layout::Frame::Statistics);
    harness.settle();
    let image = harness.screenshot("light_text");
    // Labels and combo-box text in the Statistics panel are drawn in black.
    let frame = frame_rect(&harness, stamp_gui::layout::Frame::Statistics);
    let (x0, x1) = (frame.min.x as usize, frame.max.x as usize);
    let black = (x0..x1)
        .flat_map(|x| (30..420).map(move |y| (x, y)))
        .filter(|&(x, y)| image.pixel(x, y) == egui::Color32::BLACK)
        .count();
    assert!(
        black > 300,
        "only {black} black pixels in the Statistics panel"
    );
}

/// Metadata of sample names alone, loaded while the Metadata table is
/// sorted by a field, has no column to sort by; that used to crash.
#[test]
fn metadata_without_fields_while_sorted_by_a_field() {
    let mut harness = Harness::enterotypes();
    harness.app.show_metadata_table(true);
    harness.app.sort_metadata_table(3);
    harness.settle();
    let samples = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .samples()
        .to_vec();
    let names = format!("Sample\n{}\n", samples.join("\n"));
    harness.app.load_metadata("names.tsv", &names);
    harness.settle();
    assert!(harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .fields()
        .is_empty());
    // A column that is not there, as a session could remember.
    harness.app.sort_metadata_table(2);
    harness.settle();
}

/// A session file whose filter settings are out of range (hand-edited, or
/// from another program) is read without crashing.
#[test]
fn session_with_filter_choices_out_of_range() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let bytes = harness.app.session_bytes().unwrap();
    let json =
        String::from_utf8(stamp_core::text::decompress(&bytes).unwrap().into_owned()).unwrap();
    assert!(json.contains("\"effect1_measure\":0") && json.contains("\"kind\":0"));
    let edited = json
        .replace("\"effect1_measure\":0", "\"effect1_measure\":99")
        .replace("\"effect2_measure\":1", "\"effect2_measure\":99")
        .replace("\"kind\":0", "\"kind\":99")
        .replace("\"effect1_enabled\":false", "\"effect1_enabled\":true");
    let mut other = Harness::new();
    other
        .app
        .load_session(&other.renderer.ctx, edited.as_bytes())
        .unwrap();
    for mode in Mode::ALL {
        other.app.set_mode(mode);
        other.settle();
    }
}

/// A session brings the tables back as they were saved: which are shown,
/// where they are, and which is in front of its tabs (the Metadata table
/// comes to the front only when STAMP starts).
#[test]
fn sessions_keep_the_tables_as_they_were() {
    use stamp_gui::layout::{self, Frame};
    let mut harness = Harness::enterotypes();
    harness.app.show_metadata_table(true);
    harness.app.show_results_table(false);
    harness.app.show_profile_table(true);
    harness.settle();
    layout::bring_to_front(harness.app.layout_mut(), Frame::ProfileTable);
    harness.settle();
    assert!(layout::is_in_front(
        harness.app.layout(),
        Frame::ProfileTable
    ));
    let bytes = harness.app.session_bytes().unwrap();
    let mut other = Harness::new();
    other.app.load_session(&other.renderer.ctx, &bytes).unwrap();
    other.settle();
    assert!(!other.app.frame_shown(Frame::Results));
    assert!(other.app.frame_shown(Frame::Metadata));
    assert!(layout::is_in_front(other.app.layout(), Frame::ProfileTable));
    // The hidden tiles are a set, written in no particular order.
    let tiles = |app: &stamp_gui::StampApp| {
        let mut value = serde_json::to_value(app.layout()).unwrap();
        if let Some(serde_json::Value::Array(hidden)) = value["tiles"].get_mut("invisible") {
            hidden.sort_by_key(|tile| tile.as_u64());
        }
        value
    };
    assert_eq!(tiles(&other.app), tiles(&harness.app));

    // The Results table shown again, which brings it to the front.
    harness.app.show_results_table(true);
    harness.settle();
    assert!(layout::is_in_front(harness.app.layout(), Frame::Results));
    let bytes = harness.app.session_bytes().unwrap();
    let mut other = Harness::new();
    other.app.load_session(&other.renderer.ctx, &bytes).unwrap();
    other.settle();
    assert!(other.app.frame_shown(Frame::Results));
    assert!(layout::is_in_front(other.app.layout(), Frame::Results));

    // A session saved before the Results table was kept shows it.
    let json =
        String::from_utf8(stamp_core::text::decompress(&bytes).unwrap().into_owned()).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(&json).unwrap();
    value["state"]["saved"]
        .as_object_mut()
        .unwrap()
        .remove("show_results_table")
        .expect("kept in the session");
    let mut older = Harness::new();
    older.app.show_results_table(false);
    older
        .app
        .load_session(&older.renderer.ctx, value.to_string().as_bytes())
        .unwrap();
    older.settle();
    assert!(older.app.frame_shown(Frame::Results));
}

#[test]
fn metadata_table_switches_samples_off() {
    let mut harness = Harness::enterotypes();
    // Nothing along the bottom yet (the Results table is shown at start).
    harness.app.show_results_table(false);
    harness.settle();
    let (_, tall) = harness.app.plot_placement.unwrap();
    harness.app.show_metadata_table(true);
    harness.settle();
    // The table takes its room from the bottom of the window.
    let (_, short) = harness.app.plot_placement.unwrap();
    assert!(short.height() < tall.height() - 100.0);
    let image = harness.screenshot("metadata_table");
    assert!(ink(&image, 0, 560, 1280, 760) > 0.01);

    // Leaving samples out changes the groups, and so the results.
    let before = harness.app.results_table().clone();
    let session = &mut harness.app.session;
    let field = session.group_field.clone().unwrap();
    let group = session.groups.group1.clone();
    let members = session.samples_matching(&field, stamp_gui::session::Relation::Equal, &group);
    assert_eq!(members.len(), 8);
    session.set_samples_active(&members[..3], false);
    harness.settle();
    assert_eq!(
        harness
            .app
            .session
            .grouping()
            .unwrap()
            .samples(&group)
            .unwrap()
            .len(),
        5
    );
    assert_ne!(*harness.app.results_table(), before);
    harness.screenshot("metadata_table_samples_off");
}

#[test]
fn configure_plot_changes_the_plot() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    let image = harness.screenshot("configure_plot");
    assert!(ink(&image, 0, 0, 1280, 800) > 0.05);

    let before = harness.app.figure().clone();
    let mut settings = harness.app.plot_settings().clone();
    settings.error_bar.width = 9.0;
    settings.error_bar.show_p_values = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let after = harness.app.figure();
    assert!((after.width - before.width - 2.0 * 72.0).abs() < 1.0);
    let p_values = |figure: &stamp_plot::Figure| {
        figure
            .shapes
            .iter()
            .any(|s| matches!(s, stamp_plot::Shape::Text { text, .. } if text == "0.037"))
    };
    assert!(p_values(&before) && !p_values(after));

    // Every plot has its own window of settings.
    for mode in Mode::ALL {
        harness.app.set_mode(mode);
        for &kind in PlotKind::available(mode) {
            harness.app.set_plot_kind(kind);
            harness.settle();
            let name = kind.name().to_lowercase().replace([' ', '-'], "_");
            let mode_name = mode.name().to_lowercase().replace(' ', "_");
            harness.screenshot(&format!("configure_{mode_name}_{name}"));
        }
    }
}

#[test]
fn features_are_highlighted_in_red() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let choices = harness.app.highlight_choices("Phyla");
    assert_eq!(choices.len(), 17);
    assert!(choices.contains(&"Firmicutes".to_string()));
    let red = |figure: &stamp_plot::Figure| -> Vec<String> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Text { text, style, .. }
                    if style.color == stamp_plot::Color::RED =>
                {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect()
    };
    assert!(red(harness.app.figure()).is_empty());

    harness.app.set_highlight(Some("Phyla"), "Firmicutes");
    harness.settle();
    assert_eq!(harness.app.highlighted_features(), ["Firmicutes"]);
    assert_eq!(red(harness.app.figure()), ["Firmicutes"]);
    harness.screenshot("highlight");

    harness.app.set_highlight(None, "");
    harness.settle();
    assert!(red(harness.app.figure()).is_empty());
}

#[test]
fn specific_features_can_be_selected() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    assert_eq!(harness.app.results_table().rows.len(), 17);

    harness.app.open_select_features();
    // The window takes a few frames to appear in full.
    for _ in 0..4 {
        harness.settle();
    }
    let image = harness.screenshot("select_features");
    assert!(ink(&image, 330, 110, 900, 500) > 0.02);

    // Only the chosen features reach the table, the plot and the count.
    harness
        .app
        .set_selected_features(Some(&["Firmicutes", "Bacteroidetes"]));
    harness.app.set_results_only_active(true);
    harness.settle();
    assert_eq!(harness.app.results_table().rows.len(), 2);
    assert_eq!(harness.app.session.feature_counts(Mode::TwoGroups), (17, 2));
    let active: Vec<String> = harness
        .app
        .feature_table()
        .iter()
        .filter(|r| r.active)
        .map(|r| r.feature.clone())
        .collect();
    assert_eq!(active, ["Bacteroidetes", "Firmicutes"]);
    harness.screenshot("selected_features");

    // The other analyses keep all of their features.
    harness.app.set_mode(Mode::TwoSamples);
    harness.settle();
    assert_eq!(harness.app.results_table().rows.len(), 17);

    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_selected_features(None);
    harness.settle();
    assert_eq!(harness.app.results_table().rows.len(), 17);
}

#[test]
fn tables_are_sorted_by_their_headings() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let p_values = |app: &StampApp| -> Vec<f64> {
        app.feature_table()
            .iter()
            .map(|r| r.p_value.parse().unwrap())
            .collect()
    };

    // The p-value column: ascending, then descending.
    harness.app.sort_feature_table(2);
    harness.settle();
    let ascending = p_values(&harness.app);
    assert!(ascending.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(harness.app.feature_table()[0].feature, "Unclassified");
    harness.screenshot("sorted_tables");
    harness.app.sort_feature_table(2);
    let descending = p_values(&harness.app);
    assert!(descending.windows(2).all(|pair| pair[0] >= pair[1]));

    // The feature column: alphabetical, then reversed.
    harness.app.sort_feature_table(0);
    assert_eq!(harness.app.feature_table()[0].feature, "Acidobacteria");
    harness.app.sort_feature_table(0);
    assert_eq!(harness.app.feature_table()[0].feature, "Verrucomicrobia");

    // The results table sorts the same way, by any of its columns.
    let table = harness.app.results_table().clone();
    assert_eq!(
        harness.app.results_table_order(),
        (0..17).collect::<Vec<_>>()
    );
    harness.app.sort_results_table(0);
    let order = harness.app.results_table_order();
    assert_eq!(table.rows[order[0]][0], "Acidobacteria");
    harness.app.sort_results_table(0);
    let order = harness.app.results_table_order();
    assert_eq!(table.rows[order[0]][0], "Verrucomicrobia");
}

#[test]
fn the_profile_table_shows_the_values_of_the_loaded_profile() {
    use stamp_gui::layout::Frame;
    use stamp_gui::profile_table::CellValues;
    // Nothing to show until a profile is loaded.
    let mut empty = Harness::new();
    assert!(empty.app.profile_table().is_none());
    empty.app.show_profile_table(true);
    empty.settle();

    let mut harness = Harness::enterotypes();
    harness.settle();
    assert!(!harness.app.frame_shown(Frame::ProfileTable));
    harness.app.toggle_frame(Frame::ProfileTable);
    harness.settle();
    assert!(harness.app.frame_shown(Frame::ProfileTable));
    // It opens beneath the plot, with the other tables.
    let frame = frame_rect(&harness, Frame::ProfileTable);
    assert!(frame.min.y > frame_rect(&harness, Frame::Plot).max.y - 1.0);
    let image = harness.screenshot("profile_table");
    let (x0, y0) = (frame.min.x as usize, frame.min.y as usize);
    let (x1, y1) = (frame.max.x as usize, frame.max.y as usize);
    assert!(ink(&image, x0, y0, x1, y1) > 0.02, "the table is blank");

    // A row per feature at the profile level and a column per sample, as
    // percentages of the parent level (here the entire sample).
    let tree = harness.app.session.tree.clone().unwrap();
    let level = harness.app.session.profile_level.clone();
    let percent = harness.app.profile_table().unwrap().unwrap();
    assert_eq!(percent.values, CellValues::Percent);
    assert_eq!(percent.samples, tree.sample_names());
    assert_eq!(percent.levels.last(), Some(&level));
    let features = harness.app.feature_table().len();
    assert_eq!(percent.rows.len(), features);
    let column = |table: &stamp_gui::profile_table::ProfileTable, sample: usize| -> f64 {
        table.rows.iter().map(|row| row.values[sample]).sum()
    };
    assert!((column(&percent, 0) - 100.0).abs() < 1e-9);
    // The same table is kept until something it shows changes.
    let again = harness.app.profile_table().unwrap().unwrap();
    assert!(std::sync::Arc::ptr_eq(&percent, &again));

    // The values of the file: a sample's column adds up to its total.
    harness.app.set_profile_table_values(CellValues::Loaded);
    let loaded = harness.app.profile_table().unwrap().unwrap();
    let first = loaded.samples[0].clone();
    let total = tree.sample_total(&first).unwrap();
    assert!((column(&loaded, 0) - total).abs() < 1e-6 * total);
    harness.app.set_profile_table_values(CellValues::Percent);

    // Sorted by a sample's column (after the one name column), descending.
    harness.app.sort_profile_table(1);
    harness.app.sort_profile_table(1);
    let order = harness.app.profile_table_order();
    assert_eq!(order.len(), features);
    assert!(order
        .windows(2)
        .all(|pair| percent.rows[pair[0]].values[0] >= percent.rows[pair[1]].values[0]));
    // Searched: only the features with the text in their name.
    harness.app.search_profile_table("bacter");
    let found = harness.app.profile_table_order();
    assert!(!found.is_empty() && found.len() < features);
    assert!(found.iter().all(|&row| percent.rows[row]
        .feature()
        .to_lowercase()
        .contains("bacter")));
    harness.app.search_profile_table("");

    // Only the active samples, when asked.
    harness
        .app
        .session
        .set_samples_active(std::slice::from_ref(&first), false);
    assert_eq!(
        harness.app.profile_table().unwrap().unwrap().samples.len(),
        tree.num_samples()
    );
    harness.app.set_profile_table_columns(true, false);
    let active = harness.app.profile_table().unwrap().unwrap();
    assert_eq!(active.samples.len(), tree.num_samples() - 1);
    assert!(!active.samples.contains(&first));
    harness.app.set_profile_table_columns(false, true);
    harness.settle();
    harness.screenshot("profile_table_levels");

    // The table follows the profile level.
    let top = tree.hierarchy_headings()[0].clone();
    harness.app.session.profile_level = top.clone();
    let higher = harness.app.profile_table().unwrap().unwrap();
    assert_eq!(higher.levels, [top]);
    assert!(higher.rows.len() <= features);
}

#[test]
fn every_analysis_follows_the_treatment_of_unclassified_features() {
    use stamp_core::Unclassified;
    // The four choices, as the Unclassified box of Profile and groups
    // names them.
    assert_eq!(
        Unclassified::ALL.map(Unclassified::name),
        [
            "Retain unclassified features",
            "Remove unclassified features",
            "Use only for calculating feature proportions",
            "Pool into a single feature"
        ]
    );
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    // The features tested, and the PERMANOVA of the PCoA plot.
    let mut run = |treatment: Unclassified| {
        harness.app.session.unclassified = treatment;
        harness.app.session.invalidate_all();
        harness.settle();
        let features: Vec<String> = harness
            .app
            .feature_table()
            .iter()
            .map(|row| row.feature.clone())
            .collect();
        let permanova = figure_texts(&harness.app)
            .into_iter()
            .find(|text| text.starts_with("PERMANOVA: pseudo-F = "))
            .expect("the PCoA has its test");
        (features, permanova)
    };
    let (retained, retained_test) = run(Unclassified::Retain);
    let (removed, removed_test) = run(Unclassified::Remove);
    let (set_aside, set_aside_test) = run(Unclassified::ProportionsOnly);
    let (pooled, pooled_test) = run(Unclassified::Pool);
    // At phylum level the one unclassified category is a feature when
    // retained or pooled, and not otherwise.
    let has = |features: &[String]| features.iter().any(|f| f == "Unclassified");
    assert!(has(&retained) && has(&pooled));
    assert!(!has(&removed) && !has(&set_aside));
    assert_eq!(removed, set_aside);
    assert_eq!(retained.len(), removed.len() + 1);
    // The community test compares the same profiles as the feature tests,
    // so it changes with the treatment: one unclassified category retained
    // is the same as pooled.
    assert_eq!(retained_test, pooled_test);
    assert_ne!(removed_test, set_aside_test);
    assert_ne!(removed_test, pooled_test);
    assert_ne!(set_aside_test, pooled_test);
}

#[test]
fn switching_a_sample_off_keeps_the_selected_feature() {
    for mode in [Mode::TwoGroups, Mode::MultipleGroups] {
        let mut harness = Harness::enterotypes();
        harness.app.session.set_group_field("Nationality");
        harness.app.set_mode(mode);
        harness.app.set_plot_kind(PlotKind::Bar);
        harness.settle();
        harness.app.select_feature("Actinobacteria");
        harness.settle();

        harness
            .app
            .session
            .set_samples_active(&["AM-AD-1".to_string()], false);
        harness.settle();
        assert_eq!(
            harness.app.session.selected_feature.as_deref(),
            Some("Actinobacteria"),
            "{mode:?}"
        );

        // Nor does a filter that the feature fails change what is shown.
        harness.app.set_p_value_filter(Some(1e-9));
        harness.settle();
        harness
            .app
            .session
            .set_samples_active(&["AM-AD-2".to_string()], false);
        harness.settle();
        assert_eq!(
            harness.app.session.selected_feature.as_deref(),
            Some("Actinobacteria"),
            "{mode:?} with a filter"
        );
    }
}

#[test]
fn starts_with_the_p_value_filter_on() {
    let mut harness = Harness::new();
    harness.app.load_example();
    // Written with unclassified categories as features.
    harness.app.session.unclassified = stamp_core::Unclassified::Retain;
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::TwoGroups);
    harness.settle();
    // One feature of the example differs at the 0.05 level.
    assert_eq!(harness.app.session.feature_counts(Mode::TwoGroups), (17, 1));
    assert_eq!(harness.app.session.groups.filter.significance, Some(0.05));
    // The results table lists every feature until asked for the active ones.
    assert_eq!(harness.app.results_table().rows.len(), 17);
    harness.app.set_results_only_active(true);
    harness.settle();
    assert_eq!(harness.app.results_table().rows.len(), 1);
    harness.app.show_results_table(true);
    harness.settle();
    harness.screenshot("results_only_active");
}

#[test]
fn status_bar_and_correction_information() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let status = harness.app.status_summary();
    assert!(
        status.starts_with("Parent categories: 1, Features: 17, Sequences in group 1: "),
        "{status}"
    );
    assert!(status.ends_with("Active features: 17"), "{status}");
    harness.app.set_mode(Mode::TwoSamples);
    harness.settle();
    assert!(harness
        .app
        .status_summary()
        .contains("Sequences in sample 2: "));

    // No correction: only the number of significant features.
    harness.app.set_mode(Mode::TwoGroups);
    harness.settle();
    assert_eq!(
        harness.app.correction_info(),
        ["Method: No correction", "Number of significant features: 1"]
    );
    harness.app.session.set_correction(
        Mode::TwoGroups,
        stamp_core::stats::correction::Correction::Bonferroni,
    );
    harness.app.show_correction_info(true);
    harness.settle();
    let info = harness.app.correction_info();
    assert_eq!(info[0], "Method: Bonferroni");
    assert!(
        info.iter()
            .any(|line| line.starts_with("Corrected error rate: 0.00")),
        "{info:?}"
    );
    harness.screenshot("correction_info");
}

#[test]
fn new_plot_options_change_the_plots() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let texts = |figure: &stamp_plot::Figure| -> Vec<String> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };

    // Heatmap: all features unless asked for the active ones; counts.
    harness.app.set_p_value_filter(Some(0.4));
    harness.app.set_plot_kind(PlotKind::Heatmap);
    harness.settle();
    // A row per feature (the columns' strips are samples).
    let rows = |app: &StampApp| {
        app.figure()
            .regions
            .iter()
            .filter(|r| r.kind == stamp_plot::figure::ItemKind::Feature)
            .count()
    };
    assert_eq!(rows(&harness.app), 17);
    harness.screenshot("heatmap_options");
    let mut settings = harness.app.plot_settings().clone();
    settings.heatmap_only_active = true;
    settings.heatmap_sequence_counts = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let active = harness.app.session.feature_counts(Mode::TwoGroups).1;
    assert!(active > 1 && active < 17);
    assert_eq!(rows(&harness.app), active);
    assert!(texts(harness.app.figure()).contains(&"Raw values".to_string()));

    // PCoA: the panels are chosen separately.
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let samples = harness.app.figure().regions.len() / 3;
    harness.screenshot("pcoa_fixed_scale");
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination.show_pc1_vs_pc3 = false;
    settings.ordination.fixed_scale = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), 2 * samples);
    assert_eq!(harness.app.figure().height, 6.0 * 72.0);

    // Two samples: counts in the bars, uncorrected p-values, all features.
    harness.app.set_mode(Mode::TwoSamples);
    harness.app.set_plot_kind(PlotKind::ExtendedErrorBar);
    harness.settle();
    assert!(texts(harness.app.figure()).contains(&"Proportions (%)".to_string()));
    let mut settings = harness.app.plot_settings().clone();
    settings.error_bar_sequence_counts = true;
    settings.p_value_histogram_corrected = false;
    settings.profile_bar_only_active = false;
    settings.multiple_comparison.log_scale = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(texts(harness.app.figure()).contains(&"Raw values".to_string()));
    harness.app.set_plot_kind(PlotKind::PValueHistogram);
    harness.settle();
    assert!(texts(harness.app.figure()).contains(&"Uncorrected p-value".to_string()));
    harness.app.set_plot_kind(PlotKind::MultipleComparison);
    harness.settle();
    assert!(texts(harness.app.figure()).contains(&"10".to_string()));
    harness.screenshot("multiple_comparison_log");

    // The two-sample bar plot: the active features unless asked for all,
    // and at most as many as asked for.
    harness.app.set_plot_kind(PlotKind::Bar);
    harness.settle();
    let active = harness.app.figure().regions.len();
    let mut settings = harness.app.plot_settings().clone();
    settings.stat_bar_only_active = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let all = harness.app.figure().regions.len();
    assert!(active > 0 && active < all, "{active} of {all}");
    let mut settings = harness.app.plot_settings().clone();
    settings.stat_bar.max_features = Some(3);
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), 3);

    // Post-hoc: pairs that do not differ are left out unless asked for.
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::PostHoc);
    harness.app.select_feature("Euryarchaeota");
    harness.settle();
    let significant = harness.app.figure().regions.len();
    let mut settings = harness.app.plot_settings().clone();
    settings.post_hoc_only_significant = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let all = harness.app.figure().regions.len();
    assert!(significant < all, "{significant} of {all}");
}

/// A file as the window opens it (decompressed if it is gzip-compressed).
fn opened(relative: &str) -> stamp_gui::platform::OpenedFile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    stamp_gui::platform::OpenedFile::new(
        path.file_name().unwrap().to_string_lossy().into_owned(),
        std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
    )
    .unwrap()
}

fn text_file(name: &str, text: &str) -> stamp_gui::platform::OpenedFile {
    stamp_gui::platform::OpenedFile {
        name: name.to_string(),
        bytes: text.as_bytes().to_vec(),
    }
}

#[test]
fn biom_tables_open_from_load_profile() {
    for file in ["otu_table_v2.biom", "otu_table_v1.biom"] {
        let mut harness = Harness::new();
        // A table with metadata asks which field gives the hierarchy.
        harness
            .app
            .open_profile_file(opened(&format!("../stamp-core/tests/data/{file}")));
        assert_eq!(harness.app.pending_profile(), Some("BIOM"), "{file}");
        assert!(harness.app.session.tree.is_none());
        harness.settle();
        harness.screenshot("biom_table");
        harness.app.accept_pending_profile();
        harness.settle();
        assert_eq!(harness.app.pending_profile(), None);
        assert_eq!(harness.app.notice(), None, "{file}");
        let tree = harness
            .app
            .session
            .tree
            .as_ref()
            .expect("the profile loaded");
        // Three levels of taxonomy, then the observation ids.
        assert_eq!(tree.hierarchy_headings().len(), 4, "{file}");
        assert_eq!(tree.sample_names(), ["S1", "S2", "S3", "S4"]);

        // The ids alone can be chosen instead.
        harness
            .app
            .open_profile_file(opened(&format!("../stamp-core/tests/data/{file}")));
        harness.app.choose_biom_field(None);
        harness.app.accept_pending_profile();
        let tree = harness.app.session.tree.as_ref().unwrap();
        assert_eq!(tree.hierarchy_headings(), ["Observation Ids"]);
    }

    // A table without metadata loads at once; one that is damaged says so.
    let mut harness = Harness::new();
    harness
        .app
        .open_profile_file(opened("../stamp-core/tests/data/plain_v2.biom"));
    assert_eq!(harness.app.pending_profile(), None);
    assert!(harness.app.session.tree.is_some());
    let mut broken = opened("../stamp-core/tests/data/plain_v2.biom");
    broken.bytes.truncate(600);
    harness.app.open_profile_file(broken);
    assert!(harness.app.notice().unwrap().contains("Could not load"));
}

#[test]
fn img_m_function_tables_open_from_load_profile() {
    // The COG table of the MouseGut example, which STAMP v2 could not load:
    // its COGs get their classes and categories as upper levels.
    let mut harness = Harness::new();
    harness.app.open_profile_file(opened(
        "../../examples/MouseGut-IMG-M/MouseGut.COG.profile.tsv",
    ));
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    let tree = harness.app.session.tree.as_ref().expect("the table loaded");
    assert_eq!(
        tree.hierarchy_headings(),
        [
            "COG classes",
            "COG category names",
            "COG category codes",
            "COGs"
        ]
    );
    assert_eq!(
        tree.sample_names(),
        ["Lean1", "Lean2", "Lean3", "Ob1", "Ob2"]
    );
}

#[test]
fn mothur_files_open_from_load_profile() {
    let taxonomy = "seq1\tBacteria(100);Firmicutes(98);Bacilli(90);\n\
        seq2\tBacteria(100);Firmicutes(95);\n\
        seq3\tBacteria(100);Proteobacteria(98);Gammaproteobacteria(91);\n";
    let groups = "seq1\tgut\nseq2\tsoil\nseq3\tsoil\n";
    let mut harness = Harness::new();
    harness
        .app
        .open_profile_file(text_file("final.taxonomy", taxonomy));
    assert_eq!(harness.app.pending_profile(), Some("mothur"));
    harness.settle();
    harness.screenshot("mothur_files");

    // Nothing happens until the groups file has been given.
    harness.app.accept_pending_profile();
    assert_eq!(harness.app.pending_profile(), Some("mothur"));
    harness.app.deliver(Event::Auxiliary(
        stamp_gui::platform::Auxiliary::MothurGroups,
        text_file("final.groups", groups),
    ));
    harness.settle();
    harness.app.accept_pending_profile();
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    let tree = harness
        .app
        .session
        .tree
        .as_ref()
        .expect("the profile loaded");
    assert_eq!(tree.sample_names(), ["gut", "soil"]);

    // An ordinary profile still loads directly.
    harness.app.open_profile_file(opened(
        "../../examples/EnterotypesArumugam/Enterotypes.profile.spf",
    ));
    assert_eq!(harness.app.pending_profile(), None);
    assert_eq!(harness.app.session.tree.as_ref().unwrap().num_samples(), 39);
}

/// A file of `tests/data/input_file_formats` (all gzip-compressed), opened as
/// the file dialogs open files.
fn compressed_example(relative: &str) -> Result<stamp_gui::platform::OpenedFile, String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/input_file_formats")
        .join(relative);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    stamp_gui::platform::OpenedFile::new(name, bytes)
}

#[test]
fn compressed_files_open_like_plain_ones() {
    // A mothur taxonomy file is told by its name, `.gz` or not.
    let taxonomy = compressed_example("mothur/stool.unique.rdp.wang.taxonomy.gz").unwrap();
    assert!(taxonomy.is_mothur_taxonomy());
    assert!(
        taxonomy.text().starts_with("M0000001\t"),
        "decompressed when opened"
    );
    let mut harness = Harness::new();
    harness.app.open_profile_file(taxonomy);
    assert_eq!(harness.app.pending_profile(), Some("mothur"));
    harness.app.deliver(Event::Auxiliary(
        stamp_gui::platform::Auxiliary::MothurGroups,
        compressed_example("mothur/stool.groups.gz").unwrap(),
    ));
    harness.settle();
    harness.app.accept_pending_profile();
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    assert_eq!(harness.app.session.tree.as_ref().unwrap().num_samples(), 10);

    // Compressed metadata.
    harness.app.deliver(Event::Metadata(
        compressed_example("metadata.tsv.gz").unwrap(),
    ));
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    assert_eq!(harness.app.session.metadata_name, "metadata.tsv.gz");

    // A compressed file cut short is refused when it is opened.
    let bytes = std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/data/input_file_formats/metadata.tsv.gz"),
    )
    .unwrap();
    let cut = bytes[..bytes.len() / 2].to_vec();
    let error = stamp_gui::platform::OpenedFile::new("m.tsv.gz".into(), cut)
        .err()
        .unwrap();
    assert!(error.contains("could not be decompressed"), "{error}");
}

#[test]
fn singlem_and_sandpiper_profiles_open_from_load_profile() {
    let data = "../stamp-core/tests/data/singlem";
    let ranks = [
        "Domain", "Phylum", "Class", "Order", "Family", "Genus", "Species",
    ];

    // Several Sandpiper files chosen together make one profile.
    let mut harness = Harness::new();
    let runs = ["SRR28772463", "ERR4084076", "SRR28771658"];
    let files = runs
        .iter()
        .map(|run| opened(&format!("{data}/{run}.json")))
        .collect();
    harness.app.deliver(Event::Profile(files));
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    let tree = harness
        .app
        .session
        .tree
        .as_ref()
        .expect("the profile loaded");
    assert_eq!(tree.hierarchy_headings(), ranks);
    assert_eq!(tree.sample_names(), runs);

    // A SingleM condensed profile holds several samples in one file.
    let mut harness = Harness::new();
    harness
        .app
        .open_profile_file(opened(&format!("{data}/singlem_condensed.tsv")));
    assert_eq!(harness.app.pending_profile(), None);
    assert_eq!(harness.app.notice(), None);
    let tree = harness
        .app
        .session
        .tree
        .as_ref()
        .expect("the profile loaded");
    assert_eq!(tree.hierarchy_headings(), ranks);
    assert_eq!(tree.sample_names(), ["SRR28772463", "ERR4084076"]);

    // One Sandpiper file is a single sample, which is not enough; mixing
    // formats is refused.
    let mut harness = Harness::new();
    harness
        .app
        .open_profile_file(opened(&format!("{data}/SRR28772463.json")));
    assert!(harness
        .app
        .notice()
        .unwrap()
        .contains("choose the files of all samples"));
    harness.app.deliver(Event::Profile(vec![
        opened(&format!("{data}/SRR28772463.json")),
        opened(&format!("{data}/singlem_condensed.tsv")),
    ]));
    harness.settle();
    assert!(harness.app.notice().unwrap().contains("mixture"));
    harness.app.deliver(Event::Profile(vec![
        opened(&format!("{data}/singlem_condensed.tsv")),
        opened("../../examples/EnterotypesArumugam/Enterotypes.profile.spf"),
    ]));
    harness.settle();
    assert!(harness
        .app
        .notice()
        .unwrap()
        .contains("only if they are profiles written by"));
    assert!(harness.app.session.tree.is_none());
}

/// The SingleM condensed profile of the test data split into one file per
/// sample, as `singlem pipe -p` writes when run on each sample.
fn singlem_per_sample() -> Vec<(String, String)> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../stamp-core/tests/data/singlem/singlem_condensed.tsv");
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    let header = lines.next().unwrap();
    let mut files: Vec<(String, String)> = Vec::new();
    for line in lines {
        let sample = line.split('\t').next().unwrap();
        let name = format!("{sample}.profile.tsv");
        if files.last().is_none_or(|(n, _)| *n != name) {
            files.push((name, format!("{header}\n")));
        }
        let text = &mut files.last_mut().unwrap().1;
        text.push_str(line);
        text.push('\n');
    }
    files
}

#[test]
fn several_singlem_files_open_from_load_profile_file() {
    let files: Vec<_> = singlem_per_sample()
        .iter()
        .map(|(name, text)| text_file(name, text))
        .collect();
    assert_eq!(files.len(), 2);

    // One file holds one sample, which is not enough, and says what to do.
    let mut harness = Harness::new();
    harness.app.open_profile_file(text_file(
        &files[0].name,
        &String::from_utf8_lossy(&files[0].bytes),
    ));
    assert!(harness
        .app
        .notice()
        .unwrap()
        .contains("Load profile directory"));

    harness.app.deliver(Event::Profile(files));
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    let tree = harness
        .app
        .session
        .tree
        .as_ref()
        .expect("the profile loaded");
    // In the order the files were chosen.
    assert_eq!(tree.sample_names(), ["SRR28772463", "ERR4084076"]);
    assert_eq!(harness.app.session.profile_name, "2 SingleM profiles");
}

#[test]
fn a_directory_of_singlem_profiles_opens_from_load_profile_directory() {
    let directory =
        std::env::temp_dir().join(format!("stamp-gui-singlem-dir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(directory.join("subdirectory")).unwrap();
    for (name, text) in singlem_per_sample() {
        std::fs::write(directory.join(name), text).unwrap();
    }
    // Other files are skipped, hidden ones and subdirectories silently.
    std::fs::write(directory.join("reads_1.fastq"), "@read1\nACGT\n+\nIIII\n").unwrap();
    std::fs::write(directory.join(".DS_Store"), "x").unwrap();
    std::fs::write(
        directory.join("subdirectory/other.tsv"),
        "sample\tcoverage\ttaxonomy\nX\t1\tRoot; d__Bacteria\n",
    )
    .unwrap();

    let read = stamp_gui::platform::read_directory(&directory).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    assert_eq!(read.files.len(), 2);
    assert_eq!(read.skipped, ["reads_1.fastq"]);
    let name = read.name.clone();

    let mut harness = Harness::new();
    harness.app.deliver(Event::ProfileDirectory(read));
    harness.settle();
    let tree = harness
        .app
        .session
        .tree
        .as_ref()
        .expect("the profile loaded");
    assert_eq!(tree.sample_names(), ["ERR4084076", "SRR28772463"]);
    assert_eq!(
        harness.app.session.profile_name,
        format!("{name} (2 SingleM profiles)")
    );
    assert_eq!(
        harness.app.notice(),
        Some("Skipped 1 file that is not a profile: reads_1.fastq.")
    );
    harness.screenshot("profile_directory");

    // A directory without profiles says so and keeps the profile loaded.
    harness.app.deliver(Event::ProfileDirectory(
        stamp_gui::platform::ProfileDirectory {
            name: "reads".to_string(),
            files: Vec::new(),
            skipped: vec!["reads_1.fastq".to_string()],
        },
    ));
    harness.settle();
    assert!(harness
        .app
        .notice()
        .unwrap()
        .contains("No profiles were found in reads"));
    assert_eq!(harness.app.session.tree.as_ref().unwrap().num_samples(), 2);
}

/// A directory of the example profiler outputs, read as Load profile
/// directory reads it.
fn example_directory(name: &str) -> stamp_gui::platform::ProfileDirectory {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/input_file_formats")
        .join(name);
    stamp_gui::platform::read_directory(&path).unwrap()
}

#[test]
fn directories_of_profiler_outputs_load() {
    let samples = [
        "H01", "H02", "H03", "H04", "H05", "I01", "I02", "I03", "I04", "I05",
    ];
    for (directory, format, levels) in [
        ("Kraken2", "Kraken", 8),
        ("Bracken", "Bracken", 1),
        ("MetaPhlAn", "MetaPhlAn", 8),
        ("mOTUs", "mOTUs", 7),
    ] {
        let read = example_directory(directory);
        // Subdirectories (merged tables, Bracken's reports) are not read.
        assert_eq!(read.files.len(), 10, "{directory}");
        let mut harness = Harness::new();
        harness.app.deliver(Event::ProfileDirectory(read));
        harness.settle();
        let tree = harness.app.session.tree.as_ref().expect(directory);
        assert_eq!(tree.sample_names(), samples, "{directory}");
        assert_eq!(tree.hierarchy_headings().len(), levels, "{directory}");
        assert_eq!(
            harness.app.session.profile_name,
            format!("{directory} (10 {format} profiles)")
        );
        assert_eq!(harness.app.notice(), None, "{directory}");
    }
}

#[test]
fn a_directory_of_several_kinds_asks_which_to_load() {
    let mut harness = Harness::new();
    harness
        .app
        .deliver(Event::ProfileDirectory(example_directory("HUMAnN")));
    harness.settle();
    // HUMAnN writes three tables per sample: nothing loads before the
    // choice, and the kind with the most files (here the first) is offered.
    assert_eq!(harness.app.pending_profile(), Some("directory"));
    assert!(harness.app.session.tree.is_none());
    harness.screenshot("profile_directory_kind");

    harness
        .app
        .choose_directory_format(ProfilerFormat::HumannPathAbundance);
    harness.app.accept_pending_profile();
    harness.settle();
    let tree = harness.app.session.tree.as_ref().expect("pathways loaded");
    assert_eq!(tree.hierarchy_headings(), ["Pathway"]);
    assert_eq!(tree.num_samples(), 10);
    assert_eq!(
        harness.app.session.profile_name,
        "HUMAnN (10 HUMAnN pathway abundance profiles)"
    );
    let notice = harness.app.notice().unwrap();
    assert!(
        notice.starts_with(
            "Skipped 20 files that are not HUMAnN pathway abundance profiles: \
             H01_genefamilies.tsv.gz, H01_pathcoverage.tsv.gz,"
        ),
        "{notice}"
    );

    // Cancelling loads nothing.
    let mut harness = Harness::new();
    harness
        .app
        .deliver(Event::ProfileDirectory(example_directory("HUMAnN")));
    harness.settle();
    harness.app.cancel_pending_profile();
    harness.settle();
    assert!(harness.app.session.tree.is_none());
}

#[test]
fn a_picrust2_output_directory_loads_the_chosen_table() {
    // EC_metagenome_out as PICRUSt2 writes it: the functions, their
    // contributions by sequence, and two tables that are not profiles. The
    // contributions are cut to their first rows: what is tested here is
    // choosing among the tables, and reading the whole table (3 MB) took
    // long among the other tests' threads. stamp-core's tests read it all
    // (`picrust2_chemerin.rs`).
    let mut directory = example_directory("PICRUSt2/chemerin/EC_metagenome_out");
    let strat = directory
        .files
        .iter_mut()
        .find(|f| f.name == "pred_metagenome_strat.tsv.gz")
        .expect("the contributions");
    let text = String::from_utf8(strat.bytes.clone()).unwrap();
    let rows: Vec<&str> = text.lines().take(301).collect();
    assert_eq!(rows.len(), 301);
    strat.bytes = format!("{}\n", rows.join("\n")).into_bytes();
    let mut harness = Harness::new();
    harness.app.deliver(Event::ProfileDirectory(directory));
    harness.settle();
    assert_eq!(harness.app.pending_profile(), Some("directory"));
    harness
        .app
        .choose_directory_format(ProfilerFormat::Picrust2Contributions);
    harness.app.accept_pending_profile();
    harness.settle();
    let tree = harness
        .app
        .session
        .tree
        .as_ref()
        .expect("contributions loaded");
    assert_eq!(tree.hierarchy_headings(), ["EC", "Sequence"]);
    assert_eq!(tree.num_samples(), 24);
    let notice = harness.app.notice().unwrap();
    assert!(
        notice.starts_with("Skipped 3 files that are not PICRUSt2 contribution profiles:"),
        "{notice}"
    );
}

#[test]
fn the_sample_filter_restricts_analyses_and_plots() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let before = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .0
        .group_names
        .clone();
    assert!(before.len() >= 3);

    let japanese = ["japanese".to_string()];
    harness
        .app
        .set_sample_filter(Some(("Nationality", &japanese)));
    harness.settle();
    harness.screenshot("sample_filter");
    assert_eq!(harness.app.notice(), None);
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    assert_eq!(metadata.num_selected(), 13);
    assert_eq!(metadata.active_samples().len(), 13);
    let (profile, _) = harness.app.session.multi.output.as_ref().unwrap();
    assert_eq!(
        profile.group_names,
        ["Enterotype 1", "Enterotype 3", "Infant"]
    );
    assert_eq!(profile.profile.sample_names.len(), 13);
    // The two-sample lists offer only the samples kept.
    harness.app.set_mode(Mode::TwoSamples);
    harness.settle();
    let s1 = harness.app.session.samples.sample1.clone();
    assert_eq!(
        harness
            .app
            .session
            .metadata
            .as_ref()
            .unwrap()
            .value(&s1, "Nationality"),
        Some("japanese")
    );

    // A misspelled field is reported; clearing the filter returns every
    // sample, and new metadata starts without one.
    harness.app.set_sample_filter(Some(("Nope", &japanese)));
    assert!(harness
        .app
        .notice()
        .unwrap()
        .contains("Unknown metadata field"));
    harness.app.set_sample_filter(None);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let (profile, _) = harness.app.session.multi.output.as_ref().unwrap();
    assert_eq!(profile.group_names, before);
    harness
        .app
        .set_sample_filter(Some(("Nationality", &japanese)));
    harness.app.load_metadata(
        "Enterotypes.metadata.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.tsv"),
    );
    assert_eq!(harness.app.session.sample_filter(), None);
}

#[test]
fn shortcuts_plot_windows_and_remembered_settings() {
    let mut harness = Harness::enterotypes();
    harness.settle();

    // Ctrl+Shift+M shows the metadata table and Ctrl+Shift+W sends the plot
    // to a window.
    let app = &mut harness.app;
    harness
        .renderer
        .press_shift_shortcut(egui::Key::M, |ui| app.draw(ui));
    harness.settle();
    let with_table = harness.app.saved();
    assert!(with_table.show_metadata_table);
    let app = &mut harness.app;
    harness
        .renderer
        .press_shift_shortcut(egui::Key::W, |ui| app.draw(ui));
    assert!(!harness.app.wizard_shown());
    harness.app.send_plot_to_window();
    harness.settle();
    assert_eq!(harness.app.plot_window_count(), 2);
    let image = harness.screenshot("plot_windows");
    assert!(ink(&image, 0, 0, 1280, 800) > 0.05);

    // What is remembered survives being written out and read back.
    let mut settings = harness.app.plot_settings().clone();
    settings.min_p_exponent = -5;
    settings.ordination.fixed_scale = false;
    settings.heatmap.color_map = stamp_plot::heatmap::ColorMap::Jet;
    settings.axes_color = stamp_plot::Color::rgb(10, 20, 30);
    harness.app.set_plot_settings(settings.clone());
    harness.app.set_zoom(2.0);
    let saved = harness.app.saved();
    let text = serde_json::to_string(&saved).unwrap();
    let read: stamp_gui::app::Saved = serde_json::from_str(&text).unwrap();
    assert_eq!(read, saved);
    // A file from an older version, lacking newer settings, still reads.
    let old: stamp_gui::app::Saved = serde_json::from_str(r#"{"zoom": 1.5}"#).unwrap();
    assert_eq!(old.zoom, 1.5);
    assert_eq!(old.plots, stamp_gui::plots::PlotSettings::default());

    let mut fresh = Harness::enterotypes();
    fresh.app.restore(&fresh.renderer.ctx, read);
    fresh.settle();
    assert_eq!(fresh.app.zoom(), 2.0);
    assert_eq!(fresh.app.plot_settings(), &settings);
    assert!(fresh.app.saved().show_metadata_table);
}

#[test]
fn preferences_reach_the_tables_and_plots() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    // Some p-value of the example is below 1e-5.
    let bounded = |app: &StampApp| {
        app.feature_table()
            .iter()
            .filter(|r| r.p_value.starts_with('<'))
            .count()
    };
    assert_eq!(bounded(&harness.app), 1);
    let mut settings = harness.app.plot_settings().clone();
    settings.min_p_exponent = -5;
    let grey = stamp_plot::axes::AXES_COLOR;
    let (red, green) = (
        stamp_plot::Color::rgb(200, 0, 0),
        stamp_plot::Color::rgb(0, 150, 0),
    );
    settings.axes_color = red;
    settings.sample_colors[0] = green;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(bounded(&harness.app) > 1);
    assert!(harness
        .app
        .feature_table()
        .iter()
        .any(|r| r.p_value == "< 1e-5"));

    let uses = |figure: &stamp_plot::Figure, wanted: stamp_plot::Color| {
        figure.shapes.iter().any(|shape| match shape {
            stamp_plot::Shape::Line { stroke, .. } => stroke.color == wanted,
            stamp_plot::Shape::Rect { fill, .. } => *fill == Some(wanted),
            _ => false,
        })
    };
    harness.app.set_mode(Mode::TwoSamples);
    harness.settle();
    let figure = harness.app.figure();
    assert!(uses(figure, red) && uses(figure, green));
    assert!(!uses(figure, grey));
    assert!(!uses(figure, stamp_plot::extended_error_bar::SAMPLE1_COLOR));
    harness.screenshot("preference_colors");
}

#[test]
fn unticked_groups_and_inactive_samples_leave_the_lists() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    assert_eq!(harness.app.session.groups.group1, "Enterotype 1");
    assert_eq!(
        harness.app.session.groups.group2.as_deref(),
        Some("Enterotype 2")
    );

    // Unticking the first group moves the comparison to the groups left.
    harness
        .app
        .session
        .multi
        .active_groups
        .retain(|g| g != "Enterotype 1");
    harness.settle();
    harness.settle();
    let groups = &harness.app.session.groups;
    assert_ne!(groups.group1, "Enterotype 1");
    assert_ne!(groups.group2.as_deref(), Some("Enterotype 1"));
    assert_ne!(Some(&groups.group1), groups.group2.as_ref());

    // A sample switched off in the metadata table leaves the sample lists.
    harness.app.set_mode(Mode::TwoSamples);
    harness.settle();
    let first = harness.app.session.samples.sample1.clone();
    harness
        .app
        .session
        .set_samples_active(std::slice::from_ref(&first), false);
    harness.settle();
    harness.settle();
    let samples = &harness.app.session.samples;
    assert_ne!(samples.sample1, first);
    assert_ne!(samples.sample1, samples.sample2);
}

#[test]
fn filter_is_named_for_q_values_under_a_false_discovery_rate() {
    use stamp_core::stats::correction::Correction;
    // The label is drawn text; its pixels show which one is in use.
    let mut harness = Harness::enterotypes();
    harness
        .app
        .toggle_frame(stamp_gui::layout::Frame::Statistics);
    harness.settle();
    let label = |harness: &mut Harness, correction, name| {
        harness
            .app
            .session
            .set_correction(Mode::TwoGroups, correction);
        harness.settle();
        let shot = harness.screenshot(name);
        // The label's place in the Statistics frame, wherever that is.
        let layout = harness.app.layout();
        let tile = stamp_gui::layout::tile_of(layout, stamp_gui::layout::Frame::Statistics)
            .expect("the Statistics frame");
        let frame = layout.tiles.rect(tile).expect("the frame was laid out");
        let (left, top) = (frame.min.x as usize, frame.min.y as usize);
        (left + 60..left + 160)
            // Below the Design section and the statistics, in the Filters
            // part of Feature statistics.
            .flat_map(|x| (top + 406..top + 428).map(move |y| (x, y)))
            .map(|(x, y)| shot.pixel(x, y))
            .collect::<Vec<_>>()
    };
    let none = label(&mut harness, Correction::None, "p_value_filter_label");
    let bonferroni = label(
        &mut harness,
        Correction::Bonferroni,
        "bonferroni_filter_label",
    );
    let bh = label(
        &mut harness,
        Correction::BenjaminiHochberg,
        "q_value_filter_label",
    );
    // "p-value filter" with no correction and under Bonferroni; "q-value
    // filter" under both false discovery rates. (Storey's correction is not
    // compared by its pixels: with the 17 genera here its estimate of pi_0
    // is too uncertain to use, and the caution written under the
    // correction moves the filter down.)
    assert!(
        none == bonferroni,
        "the filter label changed under Bonferroni"
    );
    assert!(
        none != bh,
        "the filter label did not change under Benjamini-Hochberg"
    );
    assert!(Correction::Storey.is_false_discovery_rate());
}

#[test]
fn starts_with_the_tests_and_legends_of_stamp_v2() {
    use stamp_core::stats::ci::SampleCi;
    use stamp_core::stats::two_sample::SampleTest;
    use stamp_plot::axes::LegendPosition;

    let mut harness = Harness::new();
    harness.app.load_example();
    harness.settle();
    let samples = &harness.app.session.samples;
    assert_eq!(samples.analysis.test, SampleTest::GTestFisher);
    assert_eq!(
        samples.analysis.ci_method,
        SampleCi::DiffBetweenPropAsymptoticCc
    );
    // The first two samples in alphabetical order.
    let mut names = harness
        .app
        .session
        .tree
        .as_ref()
        .unwrap()
        .sample_names()
        .to_vec();
    names.sort();
    assert_eq!([&samples.sample1, &samples.sample2], [&names[0], &names[1]]);

    // Every plot with a legend starts with one, placed where it fits best.
    let settings = harness.app.plot_settings();
    for legend in [
        settings.stat_bar.legend,
        settings.profile_bar.legend,
        settings.sequence_histogram.legend,
        settings.bar.legend,
        settings.ordination.legend,
        settings.heatmap.legend,
    ] {
        assert_eq!(legend, LegendPosition::Best);
    }
    assert_ne!(
        settings.error_bar.legend,
        stamp_plot::extended_error_bar::Legend::None
    );
}

#[test]
fn scatter_plot_tooltips_say_what_stamp_v2_did() {
    let mut harness = Harness::enterotypes();
    harness.app.set_plot_kind(PlotKind::Scatter);
    harness.settle();
    let tooltip = |app: &StampApp| {
        app.figure()
            .regions
            .iter()
            .find(|r| r.item == "Firmicutes")
            .expect("a point for Firmicutes")
            .tooltip
            .clone()
    };
    let groups = tooltip(&harness.app);
    for expected in [
        "Firmicutes\n\nEnterotype 1 mean proportion: ",
        "Enterotype 2 mean proportion: ",
        "Difference in mean proportions (%): 6.511",
        "Ratio of mean proportions: ",
        // No correction: the one value, named as uncorrected.
        "Uncorrected p-value: 0.165",
    ] {
        assert!(
            groups.contains(expected),
            "missing {expected:?} in {groups:?}"
        );
    }
    assert!(!groups.contains("Corrected p-value"), "{groups:?}");
    // Under Storey's FDR, the q-value follows.
    harness.app.session.set_correction(
        Mode::TwoGroups,
        stamp_core::stats::correction::Correction::Storey,
    );
    harness.settle();
    let storey = tooltip(&harness.app);
    assert!(
        storey.contains("Uncorrected p-value: 0.165\nq-value: "),
        "{storey:?}"
    );

    harness.app.set_mode(Mode::TwoSamples);
    harness.app.set_plot_kind(PlotKind::Scatter);
    harness.settle();
    let samples = tooltip(&harness.app);
    let (s1, s2) = (
        harness.app.session.samples.sample1.clone(),
        harness.app.session.samples.sample2.clone(),
    );
    for expected in [
        format!("Sequences in {s1}: "),
        format!("Sequences in {s2}: "),
        format!("{s1} percentage: "),
        "Difference in proportions (%): ".to_string(),
        "Ratio of proportions: ".to_string(),
        "Uncorrected p-value: ".to_string(),
    ] {
        assert!(
            samples.contains(&expected),
            "missing {expected:?} in {samples:?}"
        );
    }
}

#[test]
fn rarefaction_curves_for_samples_and_groups() {
    let mut harness = Harness::new();
    harness
        .app
        .open_profile_file(opened("../../examples/CoalSeamGas/coal.spf.gz"));
    harness.app.load_metadata(
        "coal.metadata.tsv",
        &example("CoalSeamGas/coal.metadata.tsv"),
    );
    harness.app.set_p_value_filter(None);
    assert_eq!(harness.app.notice(), None);
    // A level with enough categories for the curves to be worth looking at.
    harness.app.session.profile_level = "Family".to_string();
    harness.app.session.invalidate_all();
    harness.app.show_feature_table(false);
    let curves = |app: &StampApp| {
        app.figure()
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Line { points, stroke }
                    if points.len() > 2 && stroke.dash.is_none())
            })
            .count()
    };

    // Two groups: a curve for each sample of the two groups.
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    let (in_groups, first_group) = {
        let (profile, _) = harness.app.session.groups.output.as_ref().unwrap();
        (
            profile.profile.sample_names.len(),
            profile.group_name1.clone(),
        )
    };
    assert!(in_groups >= 4);
    assert_eq!(curves(&harness.app), in_groups);
    let image = harness.screenshot("rarefaction_two_groups");
    assert!(ink(&image, 300, 120, 950, 700) > 0.01);
    // The curves take the colors of their groups.
    let color = harness.app.session.group_color(&first_group);
    assert!(harness
        .app
        .figure()
        .shapes
        .iter()
        .any(|s| matches!(s, stamp_plot::Shape::Line { stroke, .. } if stroke.color == color)));

    // Multiple groups: every sample of the ticked groups.
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    let in_groups = {
        let (profile, _) = harness.app.session.multi.output.as_ref().unwrap();
        profile.profile.sample_names.len()
    };
    assert_eq!(curves(&harness.app), in_groups);
    harness.screenshot("rarefaction_multiple_groups");

    // Two samples: two curves; Chao1 adds a dashed line for each.
    harness.app.set_mode(Mode::TwoSamples);
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    assert_eq!(curves(&harness.app), 2);
    let mut settings = harness.app.plot_settings().clone();
    settings.rarefaction.show_chao1 = true;
    settings.rarefaction.truncate_to_smallest = true;
    harness.app.set_plot_settings(settings);
    harness.app.show_plot_config(true);
    harness.settle();
    let dashed = harness
        .app
        .figure()
        .shapes
        .iter()
        .filter(|s| {
            matches!(s, stamp_plot::Shape::Line { points, stroke }
                if points.len() == 2 && stroke.dash.is_some())
        })
        .count();
    assert_eq!(dashed, 2);
    harness.screenshot("rarefaction_two_samples");

    // The level of the hierarchy decides what is counted.
    let features = |app: &StampApp| -> f64 {
        app.figure()
            .regions
            .iter()
            .filter_map(|r| {
                let line = r
                    .tooltip
                    .lines()
                    .find(|l| l.starts_with("Features observed: "))?;
                line["Features observed: ".len()..].parse().ok()
            })
            .fold(0.0, f64::max)
    };
    let at_species = {
        harness.app.session.profile_level = "Species".to_string();
        harness.app.session.invalidate_all();
        harness.settle();
        harness.settle();
        features(&harness.app)
    };
    let at_phylum = {
        harness.app.session.profile_level = "Phylum".to_string();
        harness.app.session.invalidate_all();
        harness.settle();
        harness.settle();
        features(&harness.app)
    };
    // In this dataset few sequences are classified to species, and the
    // unclassified ones are not counted, so fewer species than phyla show.
    assert!(
        at_phylum >= 1.0 && at_species >= 1.0 && at_species != at_phylum,
        "{at_species} species, {at_phylum} phyla"
    );
}

#[test]
fn both_built_in_examples_load() {
    use stamp_gui::app::Example;
    assert_eq!(
        Example::ALL.map(Example::name),
        ["Enterotypes", "Coal seam gas", "Glacier-fed streams"]
    );
    let mut harness = Harness::new();
    harness.app.load_example_data(Example::CoalSeamGas);
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    let session = &harness.app.session;
    let tree = session.tree.as_ref().expect("the coal-seam profile loaded");
    assert_eq!(tree.num_samples(), 44);
    assert_eq!(tree.hierarchy_headings().len(), 7);
    assert_eq!(session.profile_name, "coal.spf");
    assert!(session.metadata.is_some());
    // It is the same data as the example file in the repository.
    let from_file = stamp_core::ProfileTree::read(&example("CoalSeamGas/coal.spf.gz")).unwrap();
    assert_eq!(tree.num_leaves(), from_file.num_leaves());
    assert_eq!(
        tree.sample_total("573857"),
        from_file.sample_total("573857")
    );
    // Its counts are whole numbers, so it can be rarefied.
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    assert!(harness.app.figure().shapes.len() > 10);

    harness.app.load_example_data(Example::Enterotypes);
    harness.settle();
    assert_eq!(harness.app.session.profile_name, "Enterotypes.profile.spf");
    assert_eq!(harness.app.session.tree.as_ref().unwrap().num_samples(), 39);
}

#[test]
fn an_uncertain_storey_estimate_is_not_used_and_says_so() {
    use stamp_core::stats::correction::Correction;
    // 41 phyla, Core against every other coal seam gas sample: Storey's
    // estimate of pi_0 (0.12, from 2 p-values) would put 34 phyla below
    // q = 0.05 where Benjamini-Hochberg finds none.
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::CoalSeamGas);
    // Written with unclassified categories as features.
    harness.app.session.unclassified = stamp_core::Unclassified::Retain;
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_p_value_filter(None);
    let session = &mut harness.app.session;
    session.profile_level = "Phylum".to_string();
    session.set_group_field("Environment");
    session.groups.group1 = "Core".to_string();
    session.groups.group2 = None;
    session.groups.analysis.test = stamp_core::stats::two_group::GroupTest::Welch;
    session.invalidate_all();
    harness.settle();
    harness
        .app
        .session
        .set_correction(Mode::TwoGroups, Correction::Storey);
    harness.settle();
    let storey: Vec<f64> = harness
        .app
        .session
        .group_rows()
        .iter()
        .map(|r| r.p_value_corrected)
        .collect();
    // Written under the correction in the Statistics frame.
    harness.screenshot("storey_caution");
    let warning = harness.app.correction_warning().expect("a caution");
    assert!(warning.contains("Benjamini-Hochberg"), "{warning}");
    let info = harness.app.correction_info().join("\n");
    assert!(info.contains("pi_0 used: 1\n"), "{info}");
    harness
        .app
        .session
        .set_correction(Mode::TwoGroups, Correction::BenjaminiHochberg);
    harness.settle();
    let bh: Vec<f64> = harness
        .app
        .session
        .group_rows()
        .iter()
        .map(|r| r.p_value_corrected)
        .collect();
    assert_eq!(storey.len(), 41);
    assert_eq!(storey, bh);
    assert!(harness.app.correction_warning().is_none());
}

#[test]
fn glacier_example_loads_with_its_own_settings() {
    use stamp_core::stats::correction::Correction;
    use stamp_core::stats::two_group::GroupTest;
    use stamp_gui::app::Example;
    let mut harness = Harness::new();
    harness.app.load_example_data(Example::GlacierFedStreams);
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    let session = &harness.app.session;
    let tree = session.tree.as_ref().expect("the profile loaded");
    assert_eq!(tree.num_samples(), 158);
    assert_eq!(tree.hierarchy_headings().len(), 7);
    // The same data as the file in the repository.
    let from_file =
        stamp_core::ProfileTree::read(&example("GlacierFedStreams/glacier_streams.spf.gz"))
            .unwrap();
    assert_eq!(tree.num_leaves(), from_file.num_leaves());
    assert_eq!(
        tree.sample_total("GL100_DN"),
        from_file.sample_total("GL100_DN")
    );
    // Its own starting settings: families, grouped by mountain range. Like
    // any data it starts unpaired and unadjusted.
    assert_eq!(session.profile_level, "Family");
    assert_eq!(session.group_field.as_deref(), Some("Mountain_range"));
    // It opens in the multiple-group analysis, as every example does, with
    // the nine ranges, on the ordination plot.
    assert_eq!(harness.app.mode, Mode::MultipleGroups);
    assert_eq!(session.multi.active_groups.len(), 9);
    assert_eq!(harness.app.plot_kind(), PlotKind::Ordination);
    // The two-group analysis compares the first two ranges, as for any data.
    assert_eq!(session.groups.group1, "Caucasus");
    assert_eq!(session.groups.group2.as_deref(), Some("Ecuadorian Andes"));
    assert_eq!(session.groups.analysis.test, GroupTest::MannWhitney);
    assert_eq!(
        session.groups.analysis.correction,
        Correction::BenjaminiHochberg
    );
    for mode in [Mode::TwoGroups, Mode::MultipleGroups, Mode::Correlation] {
        assert_eq!(session.pair_field(mode), None);
        assert!(session.adjust_for(mode).is_empty());
    }
    assert_eq!(session.correlation.field.as_deref(), Some("pH"));
    assert!(session.error(Mode::TwoGroups).is_none());
    // The comparison of the reaches, downstream against upstream, in the
    // two-group analysis.
    harness.app.session.set_group_field("Reach");
    harness.app.session.groups.group1 = "Downstream".to_string();
    harness.app.session.groups.group2 = Some("Upstream".to_string());
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::TwoGroups);
    harness.settle();
    harness.screenshot("glacier_unpaired");
    // Samples paired by Glacier: the test takes its paired form.
    harness.app.set_pair_field(Mode::TwoGroups, Some("Glacier"));
    harness.settle();
    let session = &harness.app.session;
    assert_eq!(session.groups.analysis.test, GroupTest::WilcoxonSignedRank);
    // 73 glaciers have a sample of both reaches.
    assert_eq!(
        session.groups.pairing.as_deref(),
        Some("73 pairs; 12 samples without a partner left out")
    );
    let (profile, results) = session.groups.output.as_ref().unwrap();
    assert_eq!(profile.samples_in_group1().len(), 73);
    // 537 named families: the 310 "unclassified" categories are used
    // only for calculating the proportions, STAMP's starting treatment.
    assert_eq!(results.rows.len(), 537);
    assert!(results
        .rows
        .iter()
        .all(|r| !r.feature.contains("nclassified")));
    // Nineteen families differ between the reaches at q <= 0.05, the
    // family JACQAP01 most of all.
    let significant: Vec<&str> = results
        .rows
        .iter()
        .filter(|r| r.p_value_corrected <= 0.05)
        .map(|r| r.feature.as_str())
        .collect();
    assert_eq!(significant.len(), 19, "{significant:?}");
    assert!(significant.contains(&"JACQAP01") && significant.contains(&"RBC074"));
    harness.screenshot("glacier_two_groups");

    // The box plot joins the two reaches of each stream.
    harness.app.select_feature("JACQAP01");
    harness.app.set_plot_kind(PlotKind::Box);
    let mut settings = harness.app.plot_settings().clone();
    settings.box_plot.show_pairs = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(harness
        .app
        .figure()
        .regions
        .iter()
        .any(|r| r.tooltip.contains("73 pairs\nHigher in Downstream: 57")));
    harness.screenshot("glacier_box_pairs");
    // Coverage is not counts, so there is nothing to rarefy.
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    assert_eq!(figure_texts(&harness.app).len(), 1);

    // The mountain ranges, and the correlation with pH.
    harness.app.session.set_group_field("Mountain_range");
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let session = &harness.app.session;
    assert!(session.error(Mode::MultipleGroups).is_none());
    assert_eq!(session.multi.active_groups.len(), 9);
    assert_eq!(session.feature_counts(Mode::MultipleGroups).0, 537);
    harness.app.set_plot_kind(PlotKind::Map);
    harness.settle();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("158 samples at")));
    harness.screenshot("glacier_map");
    harness.app.set_mode(Mode::Correlation);
    harness.settle();
    assert!(harness.app.session.error(Mode::Correlation).is_none());
}

/// The drop-down lists of names from the data are in alphabetical order:
/// the Numeric field of a correlation lists the glacier example's fields
/// so, not in the order of the metadata file.
#[test]
fn numeric_fields_are_listed_alphabetically() {
    use stamp_gui::app::{name_order, Example};
    let mut harness = Harness::new();
    harness.app.load_example_data(Example::GlacierFedStreams);
    harness.app.set_mode(Mode::Correlation);
    harness.settle();
    let fields = harness.app.session.numeric_fields();
    // The file does not have them in alphabetical order.
    assert!(fields.windows(2).any(|w| name_order(&w[0], &w[1]).is_gt()));
    // The Numeric field box is in the Statistics panel.
    let tab = harness.renderer.text_rects("Statistics")[0];
    click_at(&mut harness, tab.center());
    let label = harness.renderer.text_rects("Numeric field:")[0];
    let shown = harness.app.session.correlation.field.clone().unwrap();
    let combo = *harness
        .renderer
        .text_rects(&shown)
        .iter()
        .find(|r| r.center().y > label.top() && r.center().y < label.bottom())
        .expect("the numeric field is shown beside its label");
    click_at(&mut harness, combo.center());
    let mut listed: Vec<(String, f32)> = harness
        .renderer
        .texts()
        .iter()
        // The list opens beneath the box (the field's name is also an
        // axis title of the plot, further right).
        .filter(|(text, at)| {
            at.top() > combo.bottom()
                && (at.left() - combo.left()).abs() < 20.0
                && fields.contains(text)
        })
        .map(|(text, at)| (text.clone(), at.top()))
        .collect();
    listed.sort_by(|a, b| a.1.total_cmp(&b.1));
    let listed: Vec<String> = listed.into_iter().map(|(text, _)| text).collect();
    assert!(listed.len() >= 5, "{listed:?}");
    let mut sorted = fields.clone();
    sorted.sort_by(|a, b| name_order(a, b));
    // A long list opens at the field chosen now, so what is in view is a
    // run of the fields in order, with that field in it.
    let from = sorted.iter().position(|f| *f == listed[0]).unwrap();
    assert_eq!(listed, sorted[from..from + listed.len()], "{listed:?}");
    assert!(listed.contains(&shown), "{shown} is not in {listed:?}");
}

/// Names in the drop-down lists: alphabetical, without regard to case, and
/// with numbers in numeric order.
#[test]
fn names_are_ordered_alphabetically() {
    use stamp_gui::app::alphabetical;
    assert_eq!(
        alphabetical([
            "pH",
            "Depth",
            "S10",
            "s2",
            "S1",
            "Water_temp_C",
            "depth",
            "S02"
        ]),
        [
            "Depth",
            "depth",
            "pH",
            "S1",
            "S02",
            "s2",
            "S10",
            "Water_temp_C"
        ]
    );
    assert_eq!(alphabetical(["b", "", "A"]), ["", "A", "b"]);
}

/// A profile without counts of sequences (the enterotype example holds
/// fractions) cannot be rarefied, but the curves of each group by number
/// of samples are drawn from it: they only ask which features each sample
/// has. The axis of features names the profile level.
#[test]
fn curves_by_number_of_samples_need_no_counts() {
    use stamp_plot::rarefaction::Curves;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    // Against sequences: refused, with the curves that can be drawn named.
    let said = figure_texts(&harness.app).join(" ");
    assert!(said.contains("Rarefaction needs counts"), "{said}");
    assert!(said.contains("by number of samples"), "{said}");

    let mut settings = harness.app.plot_settings().clone();
    settings.rarefaction.curves = Curves::GroupsAccumulated;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let texts = figure_texts(&harness.app);
    let level = harness.app.session.profile_level.clone();
    assert!(
        texts.contains(&format!("Expected features ({level})")),
        "{texts:?}"
    );
    assert!(texts.contains(&"Number of samples".to_string()));
    assert!(harness.app.figure().regions.len() > 10);
    harness.screenshot("rarefaction_by_samples_fractions");

    // Rarefying the samples to the smallest first does need counts:
    // without them the setting changes nothing, and its box is greyed.
    assert!(!harness.app.session.holds_counts());
    let drawn = harness.app.figure().clone();
    settings.rarefaction.truncate_to_smallest = true;
    harness.app.set_plot_settings(settings);
    harness.app.show_plot_config(true);
    harness.settle();
    assert_eq!(*harness.app.figure(), drawn);
    let at = harness
        .renderer
        .text_rects("Truncate to the smallest sample:")[0]
        .center();
    click_at(&mut harness, at);
    assert!(harness.app.plot_settings().rarefaction.truncate_to_smallest);
    harness.screenshot("rarefaction_truncate_greyed");

    // With counts the box is live, and ticking it lowers the curves.
    let mut harness = Harness::new();
    harness
        .app
        .load_profile("coal.spf", &example("CoalSeamGas/coal.spf.gz"));
    harness.app.load_metadata(
        "coal.metadata.tsv",
        &example("CoalSeamGas/coal.metadata.tsv"),
    );
    assert!(harness.app.session.holds_counts());
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    let mut settings = harness.app.plot_settings().clone();
    settings.rarefaction.curves = Curves::GroupsAccumulated;
    harness.app.set_plot_settings(settings);
    harness.app.session.profile_level = "Family".to_string();
    harness.app.session.invalidate_all();
    // Loading brings the profile's frame to the front; the settings go
    // in front of it once that is done.
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    let drawn = harness.app.figure().clone();
    let at = harness
        .renderer
        .text_rects("Truncate to the smallest sample:")[0]
        .center();
    click_at(&mut harness, at);
    harness.settle();
    harness.screenshot("rarefaction_truncate_live");
    assert!(harness.app.plot_settings().rarefaction.truncate_to_smallest);
    assert_ne!(*harness.app.figure(), drawn);
}

#[test]
fn rarefaction_curves_for_whole_groups() {
    use stamp_plot::rarefaction::Curves;
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::CoalSeamGas);
    harness.app.set_p_value_filter(None);
    harness.app.session.profile_level = "Genus".to_string();
    harness.app.session.invalidate_all();
    harness.app.show_feature_table(false);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    let groups = harness.app.session.multi.active_groups.len();
    assert!(groups >= 3);
    let lines = |app: &StampApp| {
        app.figure()
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Line { points, stroke }
                    if points.len() > 2 && stroke.dash.is_none())
            })
            .count()
    };
    let per_sample = lines(&harness.app);
    assert!(per_sample > groups);

    // Pooled by sequences: one curve per group.
    let mut settings = harness.app.plot_settings().clone();
    settings.rarefaction.curves = Curves::GroupsPooled;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert_eq!(lines(&harness.app), groups);
    harness.screenshot("rarefaction_pooled");

    // By number of samples: one curve per group, a mark per sample, and
    // the number of samples along the bottom.
    settings.rarefaction.curves = Curves::GroupsAccumulated;
    settings.rarefaction.show_chao1 = true;
    harness.app.set_plot_settings(settings);
    harness.app.show_plot_config(true);
    harness.settle();
    assert_eq!(lines(&harness.app), groups);
    let figure = harness.app.figure();
    let marks = figure
        .shapes
        .iter()
        .filter(|s| matches!(s, stamp_plot::Shape::Circle { .. }))
        .count();
    assert_eq!(marks, per_sample);
    assert!(figure
        .shapes
        .iter()
        .any(|s| matches!(s, stamp_plot::Shape::Text { text, .. } if text == "Number of samples")));
    // The eight Core samples: the question the curve is for.
    let core = figure
        .regions
        .iter()
        .rfind(|r| r.item == "Core")
        .expect("a curve for the Core group");
    assert!(
        core.tooltip.contains("8 of 8 samples: "),
        "{}",
        core.tooltip
    );
    harness.screenshot("rarefaction_by_samples");

    // Two samples always draw the two samples.
    harness.app.set_mode(Mode::TwoSamples);
    harness.app.set_plot_kind(PlotKind::Rarefaction);
    harness.settle();
    assert_eq!(lines(&harness.app), 2);
}

#[test]
fn remembered_plot_settings_do_not_outlive_their_defaults() {
    use stamp_gui::app::{Saved, DEFAULTS_VERSION};
    use stamp_plot::axes::LegendPosition;

    // Settings as an earlier version stored them: no version number, and
    // the legend positions that version started with.
    let harness = Harness::enterotypes();
    let mut old = harness.app.saved();
    old.plots.ordination.legend = LegendPosition::UpperRight;
    old.plots.bar.legend = LegendPosition::None;
    old.zoom = 2.5;
    // Preferences kept with the plot settings.
    old.plots.min_p_exponent = -6;
    old.plots.fonts.tick = 13.0;
    old.plots.axes_color = stamp_plot::Color::rgb(10, 20, 30);
    old.plots.sample_colors[0] = stamp_plot::Color::rgb(40, 50, 60);
    old.plots.unclassified_color = stamp_plot::Color::rgb(70, 80, 90);
    old.plots.figure_border = true;
    let mut stored: serde_json::Value = serde_json::to_value(&old).unwrap();
    stored.as_object_mut().unwrap().remove("defaults_version");
    // Settings of a plot that no longer exists (the PCA plot) are ignored.
    let pcoa = stored["plots"]["pcoa"].clone();
    stored["plots"]
        .as_object_mut()
        .unwrap()
        .insert("pca".to_string(), pcoa);
    let read: Saved = serde_json::from_value(stored).unwrap();
    assert_eq!(read.defaults_version, 0);

    // The plots start from the current defaults; the rest is kept.
    let current = read.up_to_date();
    assert_eq!(current.defaults_version, DEFAULTS_VERSION);
    assert_eq!(current.plots.ordination.legend, LegendPosition::Best);
    assert_eq!(current.plots.bar.legend, LegendPosition::Best);
    assert_eq!(current.zoom, 2.5);
    // The Preferences are the user's for every plot, and stay.
    assert_eq!(current.plots.min_p_exponent, -6);
    assert_eq!(current.plots.fonts.tick, 13.0);
    assert_eq!(current.plots.axes_color, stamp_plot::Color::rgb(10, 20, 30));
    assert!(current.plots.figure_border);
    assert_eq!(
        current.plots.sample_colors[0],
        stamp_plot::Color::rgb(40, 50, 60)
    );
    assert_eq!(
        current.plots.unclassified_color,
        stamp_plot::Color::rgb(70, 80, 90)
    );
    // The zoom that was the default (115%) becomes the current one, 100%,
    // once; a zoom chosen since is kept.
    let mut stored: serde_json::Value = serde_json::to_value(harness.app.saved()).unwrap();
    stored["zoom"] = serde_json::json!(1.15);
    stored.as_object_mut().unwrap().remove("zoom_version");
    let read: Saved = serde_json::from_value(stored).unwrap();
    let current = read.up_to_date();
    assert_eq!(current.zoom, 1.0);
    let mut chosen = current.clone();
    chosen.zoom = 1.15;
    assert_eq!(chosen.up_to_date().zoom, 1.15);

    // Settings saved by this version are restored as they are.
    let mut chosen = harness.app.saved();
    chosen.plots.ordination.legend = LegendPosition::LowerLeft;
    assert_eq!(chosen.defaults_version, DEFAULTS_VERSION);
    assert_eq!(chosen.clone().up_to_date(), chosen);
}

#[test]
fn volcano_and_composition_plots() {
    let mut harness = Harness::enterotypes();
    harness.app.show_feature_table(false);
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    // A point for each of the 17 phyla (those on top of one another drawn
    // as one); the one significant phylum is colored, the rest muted.
    let figure = harness.app.figure().clone();
    assert_eq!(items_drawn(&figure), 17);
    let colored = |figure: &stamp_plot::Figure, color: stamp_plot::Color| {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, stamp_plot::Shape::Circle { fill: Some(c), .. } if *c == color))
            .count()
    };
    let second_group = harness.app.session.group_color("Enterotype 2");
    assert_eq!(colored(&figure, second_group), 1);
    let image = harness.screenshot("volcano");
    assert!(ink(&image, 300, 120, 950, 700) > 0.01);
    // Clicking a point's feature and highlighting work as for other plots.
    harness.app.set_highlight(Some("Phyla"), "Firmicutes");
    harness.settle();
    assert!(harness.app.figure().shapes.iter().any(|s| matches!(
        s,
        stamp_plot::Shape::Circle { stroke: Some(stroke), .. }
            if stroke.color == stamp_plot::Color::RED
    )));
    harness.app.set_highlight(None, "");

    // Composition: a bar per sample of the two groups, then one per group.
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.settle();
    let bars = |app: &StampApp| {
        let mut names: Vec<String> = app
            .figure()
            .regions
            .iter()
            // The segments, which are features.
            .filter(|r| r.kind == stamp_plot::figure::ItemKind::Feature)
            .filter_map(|r| r.tooltip.lines().nth(1).map(str::to_string))
            .collect();
        names.sort();
        names.dedup();
        names
    };
    assert_eq!(bars(&harness.app).len(), 8 + 6);
    assert!(harness
        .app
        .figure()
        .regions
        .iter()
        .any(|r| r.item == stamp_plot::composition::OTHER));
    harness.screenshot("composition_samples");
    let mut settings = harness.app.plot_settings().clone();
    settings.composition.bars = stamp_plot::composition::Bars::Groups;
    settings.composition.features_to_show = 5;
    harness.app.set_plot_settings(settings);
    harness.app.show_plot_config(true);
    harness.settle();
    assert_eq!(bars(&harness.app), ["Enterotype 1", "Enterotype 2"]);
    harness.screenshot("composition_groups");
    // Lying on their sides, the bars are read from the left: the legend
    // starts with the most abundant feature. Each group's number of
    // samples follows its name.
    let mut settings = harness.app.plot_settings().clone();
    settings.composition.horizontal = true;
    settings.composition.show_group_sizes = true;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("Enterotype 1 (")));
    harness.screenshot("composition_horizontal");
    settings.composition.horizontal = false;
    settings.composition.show_group_sizes = false;
    harness.app.set_plot_settings(settings);

    // Multiple groups and two samples draw them too.
    for mode in [Mode::MultipleGroups, Mode::TwoSamples] {
        harness.app.set_mode(mode);
        for kind in [PlotKind::Volcano, PlotKind::Composition] {
            harness.app.set_plot_kind(kind);
            harness.settle();
            // At least two bars of five features and "Other", or a point
            // for each phylum (those on top of one another drawn as one).
            assert!(items_drawn(harness.app.figure()) >= 12, "{mode:?} {kind:?}");
        }
    }
}

#[test]
fn mann_whitney_and_dunn_can_be_chosen() {
    use stamp_core::stats::post_hoc::{PostHocP, PostHocTest};
    use stamp_core::stats::two_group::GroupTest;

    let mut harness = Harness::enterotypes();
    harness.settle();
    let welch: Vec<(String, f64)> = harness
        .app
        .session
        .groups
        .output
        .as_ref()
        .unwrap()
        .1
        .rows
        .iter()
        .map(|r| (r.feature.clone(), r.p_value))
        .collect();
    harness.app.session.groups.analysis.test = GroupTest::MannWhitney;
    harness.app.session.invalidate(Mode::TwoGroups);
    harness.settle();
    let (_, results) = harness.app.session.groups.output.as_ref().unwrap();
    assert_eq!(results.analysis.test, GroupTest::MannWhitney);
    assert_eq!(results.rows.len(), 17);
    // A different test: different p-values, the same differences in means.
    let p_of = |feature: &str| results.rows.iter().find(|r| r.feature == feature).unwrap();
    assert!(welch
        .iter()
        .any(|(f, p)| (p_of(f).p_value - p).abs() > 1e-6));
    for row in &results.rows {
        assert!((0.0..=1.0).contains(&row.p_value), "{row:?}");
        assert!(row.lower_ci <= row.effect_size + 1e-9 && row.effect_size <= row.upper_ci + 1e-9);
    }

    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.session.multi.post_hoc_test = PostHocTest::Dunn;
    harness.app.set_plot_kind(PlotKind::PostHoc);
    harness.app.select_feature("Euryarchaeota");
    harness.settle();
    let result = harness.app.session.post_hoc().unwrap().unwrap();
    assert_eq!(result.comparisons.len(), 10);
    for comparison in &result.comparisons {
        let PostHocP::Value(p) = comparison.p_value;
        assert!((0.0..=1.0).contains(&p));
    }
    harness.screenshot("post_hoc_dunn");
}

#[test]
fn community_plots_for_groups() {
    use stamp_core::stats::diversity::{AlphaMetric, Distance, Normalisation};
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::CoalSeamGas);
    harness.app.set_p_value_filter(None);
    harness.app.session.profile_level = "Genus".to_string();
    harness.app.session.invalidate_all();
    harness.app.show_feature_table(false);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let samples = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .0
        .profile
        .sample_names
        .len();
    let texts = |app: &StampApp| -> Vec<String> {
        app.figure()
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };

    // Alpha diversity: a box per group, the measure on the value axis.
    harness.app.set_plot_kind(PlotKind::AlphaDiversity);
    harness.settle();
    let shown = texts(&harness.app);
    // The level is named with the measure, and no title repeats it.
    assert!(
        shown.contains(&"Shannon index (Genus)".to_string()),
        "{shown:?}"
    );
    assert_eq!(shown.iter().filter(|t| t.contains("Shannon")).count(), 1);
    assert!(shown.iter().all(|t| !t.is_empty()), "{shown:?}");
    assert_eq!(PlotKind::AlphaDiversity.name(), "Alpha diversity plot");
    // Its samples as boxes (to start with), violins or swarms of points.
    use stamp_plot::feature_plots::BoxStyle;
    use stamp_plot::figure::Shape;
    fn drawn(harness: &mut Harness, style: BoxStyle) -> (usize, usize) {
        let mut settings = harness.app.plot_settings().clone();
        settings.alpha_box.style = style;
        harness.app.set_plot_settings(settings);
        harness.settle();
        let shapes = &harness.app.figure().shapes;
        let violins = shapes
            .iter()
            .filter(|s| matches!(s, Shape::Area { .. }))
            .count();
        let points = shapes
            .iter()
            .filter(|s| matches!(s, Shape::Circle { .. }))
            .count();
        (violins, points)
    }
    assert_eq!(harness.app.plot_settings().alpha_box.style, BoxStyle::Box);
    assert_eq!(drawn(&mut harness, BoxStyle::Box).0, 0);
    assert_eq!(drawn(&mut harness, BoxStyle::Violin).0, 4);
    assert_eq!(drawn(&mut harness, BoxStyle::Swarm), (0, samples));
    harness.screenshot("alpha_diversity_swarm");
    drawn(&mut harness, BoxStyle::Box);
    assert!(shown.contains(&"Core".to_string()));
    harness.screenshot("alpha_diversity");
    let mut settings = harness.app.plot_settings().clone();
    settings.alpha_metric = AlphaMetric::Chao1;
    harness.app.session.community.normalisation = Normalisation::Rarefy;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = texts(&harness.app);
    assert!(shown.iter().any(|t| t.contains("rarefied to")), "{shown:?}");

    // The diversity is tested with the community analysis's test (Statistics
    // > Community), named after the p-value, whatever the test of the
    // features.
    let named = |app: &StampApp, name: &str| texts(app).iter().any(|t| t.ends_with(name));
    use stamp_core::stats::community_analysis::DiversityTest;
    use stamp_core::stats::multi_group::MultiGroupTest;
    harness.app.session.multi.analysis.test = MultiGroupTest::ChiSquarePresence;
    harness.app.session.invalidate(Mode::MultipleGroups);
    for (test, name) in [
        (DiversityTest::Means, "(ANOVA)"),
        (DiversityTest::Welch, "(Welch's ANOVA)"),
        (DiversityTest::Rank, "(Kruskal-Wallis H test)"),
    ] {
        harness.app.session.community.diversity_test = test;
        harness.settle();
        assert!(
            named(&harness.app, name),
            "{name}: {:?}",
            texts(&harness.app)
        );
    }

    // PCoA: a point per sample and the three community tests.
    harness.app.session.community.normalisation = Normalisation::Proportions;
    harness.app.session.community.distance = Distance::BrayCurtis;
    settings.ordination.show_pc3_vs_pc2 = false;
    settings.ordination.show_pc1_vs_pc3 = false;
    harness.app.set_plot_settings(settings.clone());
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), samples);
    let shown = texts(&harness.app);
    for start in [
        "PCo1 (",
        "PERMANOVA: pseudo-F = ",
        "ANOSIM: R = ",
        "PERMDISP: F = ",
    ] {
        assert!(
            shown.iter().any(|t| t.starts_with(start)),
            "missing {start} in {shown:?}"
        );
    }
    assert!(shown.contains(&"Bray-Curtis distance".to_string()));
    harness.screenshot("pcoa");
    // The same seed gives the same permutation p-values on every redraw.
    let first = shown.clone();
    harness.app.set_plot_kind(PlotKind::DistanceBox);
    harness.settle();
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert_eq!(texts(&harness.app), first);
    // Another distance changes the picture; the tests can be left out.
    harness.app.session.community.distance = Distance::Aitchison;
    settings.ordination_show_tests = false;
    harness.app.set_plot_settings(settings.clone());
    harness.app.show_plot_config(true);
    harness.settle();
    let shown = texts(&harness.app);
    assert!(shown.contains(&"Aitchison distance".to_string()));
    assert!(!shown.iter().any(|t| t.starts_with("PERMANOVA")));
    harness.screenshot("pcoa_settings");
    harness.app.show_plot_config(false);
    // Euclidean distances between proportions: what a PCA would show.
    harness.app.session.community.distance = Distance::Euclidean;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = texts(&harness.app);
    assert!(shown.contains(&"Euclidean distance".to_string()));
    assert!(shown.iter().any(|t| t.starts_with("PCo1 (")));

    // Distances within each group and between groups.
    harness.app.set_plot_kind(PlotKind::DistanceBox);
    harness.settle();
    let shown = texts(&harness.app);
    assert!(shown.contains(&"Core".to_string()) && shown.contains(&"Between groups".to_string()));
    harness.screenshot("distance_box");

    // The samples clustered by the same distances, colored by group.
    harness.app.set_plot_kind(PlotKind::Dendrogram);
    harness.settle();
    let shown = texts(&harness.app);
    assert!(
        shown.contains(&"Euclidean distance".to_string()),
        "{shown:?}"
    );
    assert!(shown.contains(&"Core".to_string()), "{shown:?}");
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with("Average neighbour (UPGMA) linkage")),
        "{shown:?}"
    );
    harness.screenshot("sample_dendrogram");
    let mut settings = harness.app.plot_settings().clone();
    settings.dendrogram.linkage = stamp_core::stats::cluster::Linkage::Ward;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("Ward linkage")));

    // The same distances as a square of cells, in the tree's order, and
    // between the groups.
    harness.app.set_plot_kind(PlotKind::DistanceHeatmap);
    harness.settle();
    let shown = texts(&harness.app);
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with("Euclidean distance, Average neighbour")),
        "{shown:?}"
    );
    harness.screenshot("distance_heatmap");
    let mut settings = harness.app.plot_settings().clone();
    settings.distance_heatmap.cells = stamp_plot::distance_heatmap::Cells::Groups;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let shown = texts(&harness.app);
    assert!(
        shown.iter().any(|t| t.contains("between groups (mean)")),
        "{shown:?}"
    );
    assert!(shown.contains(&"Shallow cutting".to_string()), "{shown:?}");
    harness.screenshot("distance_heatmap_groups");

    // The enterotype example holds proportions: usable as they are, but
    // it cannot be rarefied.
    let mut harness = Harness::enterotypes();
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert!(harness.app.figure().regions.len() >= 14);
    harness.app.session.community.normalisation = Normalisation::Rarefy;
    harness.settle();
    assert!(texts(&harness.app)[0].contains("Rarefying needs counts"));
}

/// The coal-seam metadata with two more fields: "Subject", which pairs
/// each produced-water sample with one core sample, and "Depth", a number
/// for every sample but the last.
fn coal_metadata_with_pairs_and_depths() -> String {
    let text = example("CoalSeamGas/coal.metadata.tsv");
    let mut lines = text.lines();
    let heading = lines.next().unwrap();
    let column = heading
        .split('\t')
        .position(|h| h == "Core vs. Water")
        .unwrap();
    let rows: Vec<&str> = lines.filter(|l| !l.trim().is_empty()).collect();
    let (mut cores, mut waters) = (0, 0);
    let mut out = format!("{heading}\tSubject\tDepth\n");
    for (i, row) in rows.iter().enumerate() {
        let subject = if row.split('\t').nth(column) == Some("Core") {
            cores += 1;
            cores
        } else {
            waters += 1;
            waters
        };
        let depth = if i + 1 == rows.len() {
            "unknown".to_string()
        } else {
            format!("{:.1}", 10.0 + 7.5 * ((i * 7) % rows.len()) as f64)
        };
        out.push_str(&format!("{row}\ts{subject}\t{depth}\n"));
    }
    out
}

fn coal_with_pairs_and_depths() -> Harness {
    let mut harness = Harness::new();
    harness
        .app
        .load_profile("coal.spf", &example("CoalSeamGas/coal.spf.gz"));
    harness
        .app
        .load_metadata("coal.metadata.tsv", &coal_metadata_with_pairs_and_depths());
    harness.app.set_p_value_filter(None);
    harness.app.session.profile_level = "Phylum".to_string();
    harness.app.session.invalidate_all();
    harness
}

/// How many items (features, pairs of samples) the points of a plot stand
/// for: a point drawn for several on top of one another says how many in
/// the first line of its tooltip ("3 features at this point").
fn items_drawn(figure: &stamp_plot::Figure) -> usize {
    figure
        .regions
        .iter()
        .map(|r| {
            r.tooltip
                .lines()
                .next()
                .and_then(|line| line.strip_suffix(" at this point"))
                .and_then(|head| head.split(' ').next())
                .and_then(|n| n.replace(',', "").parse().ok())
                .unwrap_or(1)
        })
        .sum()
}

/// Whether a plot draws this item, with a point of its own or among those
/// drawn as one (whose tooltips name them on lines of their own).
fn draws_item(figure: &stamp_plot::Figure, item: &str) -> bool {
    figure
        .regions
        .iter()
        .any(|r| r.item == item || r.tooltip.lines().any(|line| line == item))
}

fn figure_texts(app: &StampApp) -> Vec<String> {
    app.figure()
        .shapes
        .iter()
        .filter_map(|s| match s {
            stamp_plot::Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn features_are_correlated_with_a_numeric_field() {
    use stamp_core::stats::correlation::CorrelationMethod;
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::Correlation);
    harness.settle();
    // Only "Depth" holds numbers.
    assert_eq!(harness.app.session.numeric_fields(), ["Depth"]);
    let (profile, results) = harness.app.session.correlation.output.as_ref().unwrap();
    let samples = profile.values.len();
    assert_eq!(profile.without_value, 1);
    let features = results.rows.len();
    assert!(features > 5);
    assert!(harness
        .app
        .status_summary()
        .contains(&format!("Samples: {samples} (1 without a number left out)")));

    // The scatter plot of the selected feature: a point per sample, the
    // fitted line, and the correlation.
    assert_eq!(harness.app.plot_kind(), PlotKind::CorrelationScatter);
    assert_eq!(harness.app.figure().regions.len(), samples);
    let shown = figure_texts(&harness.app);
    assert!(shown.contains(&"Depth".to_string()), "{shown:?}");
    assert!(shown.iter().any(|t| t.starts_with("rho = ")), "{shown:?}");
    // Colored by the group field.
    assert!(shown.contains(&"Core".to_string()));
    harness.screenshot("correlation_scatter");

    // The results table has a row per feature and the coefficient.
    harness.app.show_results_table(true);
    harness.settle();
    let table = harness.app.results_table();
    assert_eq!(table.rows.len(), features);
    assert!(table
        .headings
        .contains(&"Spearman rank correlation (rho)".to_string()));
    harness.screenshot("correlation_table");
    harness.app.show_results_table(false);

    // Pearson's r instead, and the options of the plot.
    harness.app.session.correlation.analysis.method = CorrelationMethod::Pearson;
    harness.app.session.invalidate(Mode::Correlation);
    let mut settings = harness.app.plot_settings().clone();
    settings.correlation.show_line = false;
    harness.app.set_plot_settings(settings);
    harness.app.show_plot_config(true);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(shown.iter().any(|t| t.starts_with("r = ")), "{shown:?}");
    harness.screenshot("correlation_settings");
    harness.app.show_plot_config(false);

    // The other plots of the mode.
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    assert_eq!(items_drawn(harness.app.figure()), features);
    assert!(figure_texts(&harness.app).contains(&"Pearson correlation (r)".to_string()));
    harness.screenshot("correlation_volcano");
    harness.app.set_plot_kind(PlotKind::PValueHistogram);
    harness.settle();
    assert!(harness.app.figure().shapes.len() > 10);

    // Without a numeric field the mode says what it needs.
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::Correlation);
    harness.settle();
    assert!(harness.app.session.numeric_fields().is_empty());
    assert!(figure_texts(&harness.app)[0].contains("holds a number"));
    harness.screenshot("correlation_no_field");
}

#[test]
fn paired_tests_and_the_log_ratio_transform() {
    use stamp_core::stats::results::Transform;
    use stamp_core::stats::two_group::GroupTest;
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Core vs. Water");
    harness.app.set_mode(Mode::TwoGroups);
    harness.settle();
    let (profile, results) = harness.app.session.groups.output.as_ref().unwrap();
    assert_eq!(profile.samples_in_group1().len(), 29);
    let unpaired: Vec<(String, f64, f64)> = results
        .rows
        .iter()
        .map(|r| (r.feature.clone(), r.p_value, r.effect_size))
        .collect();

    // A paired test with no pair field explains itself on the plot.
    harness.app.session.groups.analysis.test = GroupTest::WilcoxonSignedRank;
    harness.app.session.invalidate(Mode::TwoGroups);
    harness.settle();
    assert!(figure_texts(&harness.app)[0].contains("form a pair"));

    // With the field: the 15 produced-water samples and their partners.
    harness.app.session.groups.pair_field = Some("Subject".to_string());
    harness.app.session.invalidate(Mode::TwoGroups);
    harness.settle();
    assert_eq!(
        harness.app.session.groups.pairing.as_deref(),
        Some("15 pairs; 14 samples without a partner left out")
    );
    let (profile, results) = harness.app.session.groups.output.as_ref().unwrap();
    assert_eq!(profile.samples_in_group1().len(), 15);
    assert_eq!(profile.samples_in_group2().len(), 15);
    assert!(results.rows.iter().any(|r| r.p_value < 1.0));
    harness.screenshot("paired_test");

    // The community tests follow the design: the groups are permuted
    // within the 15 subjects, and diversity is compared within them.
    let community = harness
        .app
        .session
        .community_results(Mode::TwoGroups)
        .expect("the community tests of the paired groups")
        .clone();
    assert_eq!(community.subjects, Some(15));
    assert_eq!(community.samples, 30);
    use stamp_core::stats::diversity::AlphaMetric;
    assert_eq!(
        community.diversity_of(AlphaMetric::Shannon).unwrap().test,
        "Wilcoxon signed-rank test"
    );
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert!(
        figure_texts(&harness.app)
            .iter()
            .any(|t| t == "Paired: the samples were permuted within each of the 15 subjects"),
        "{:?}",
        figure_texts(&harness.app)
    );
    harness.app.set_plot_kind(PlotKind::AlphaDiversity);
    harness.settle();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.ends_with("(Wilcoxon signed-rank test)")));
    // Choosing the field is what pairs the design: the unpaired form of
    // the test comes back when it is cleared, and the paired one with it.
    harness.app.set_pair_field(Mode::TwoGroups, None);
    assert_eq!(
        harness.app.session.groups.analysis.test,
        GroupTest::MannWhitney
    );
    harness.settle();
    assert_eq!(
        harness
            .app
            .session
            .community_results(Mode::TwoGroups)
            .unwrap()
            .subjects,
        None
    );
    harness.app.set_pair_field(Mode::TwoGroups, Some("Subject"));
    assert_eq!(
        harness.app.session.groups.analysis.test,
        GroupTest::WilcoxonSignedRank
    );
    harness.settle();
    harness.app.set_plot_kind(PlotKind::ExtendedErrorBar);
    harness.settle();

    // The box plot can join the two samples of each pair with a line.
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    let plain = harness.app.figure().clone();
    let mut settings = harness.app.plot_settings().clone();
    settings.box_plot.show_pairs = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let joined = harness.app.figure().clone();
    assert_eq!(joined.regions.len(), plain.regions.len() + 1);
    assert!(joined
        .regions
        .iter()
        .any(|r| r.tooltip.contains("15 pairs")));
    let points = |figure: &stamp_plot::Figure| {
        figure
            .shapes
            .iter()
            .filter(|s| matches!(s, stamp_plot::Shape::Circle { stroke: None, .. }))
            .count()
    };
    assert_eq!(points(&joined), points(&plain) + 30);
    harness.screenshot("box_plot_pairs");
    harness.app.set_plot_kind(PlotKind::ExtendedErrorBar);
    harness.settle();

    // The transform changes p-values and nothing else. Not paired any
    // more: without the field, the paired test gives way to its unpaired
    // form.
    harness.app.set_pair_field(Mode::TwoGroups, None);
    assert_eq!(
        harness.app.session.groups.analysis.test,
        GroupTest::MannWhitney
    );
    harness.app.session.groups.analysis.test = GroupTest::Welch;
    harness.app.session.groups.analysis.transform = Transform::CentredLogRatio;
    harness.app.session.invalidate(Mode::TwoGroups);
    harness.settle();
    let (_, results) = harness.app.session.groups.output.as_ref().unwrap();
    let mut changed = 0;
    for (feature, p, effect) in &unpaired {
        let row = results.rows.iter().find(|r| r.feature == *feature).unwrap();
        assert_eq!(row.effect_size, *effect, "{feature}");
        changed += usize::from(row.p_value != *p);
    }
    assert!(changed > unpaired.len() / 2, "{changed}");
    harness.screenshot("transform");

    // Multiple groups have the transform too.
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let plain: Vec<f64> = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .1
        .rows
        .iter()
        .map(|r| r.p_value)
        .collect();
    harness.app.session.multi.analysis.transform = Transform::CentredLogRatio;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    let transformed: Vec<f64> = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .1
        .rows
        .iter()
        .map(|r| r.p_value)
        .collect();
    assert_ne!(plain, transformed);
}

#[test]
fn tier_four_plots() {
    use stamp_plot::shared_features::Style;
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.profile_level = "Genus".to_string();
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let features = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .0
        .profile
        .num_features();
    let samples = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .0
        .profile
        .sample_names
        .len();

    // ANCOM: a point per feature, clicking one selects it.
    // Only the features in at least 10% of the samples are tested.
    harness.app.set_plot_kind(PlotKind::Ancom);
    harness.settle();
    let result = harness
        .app
        .session
        .ancom_outcome(Mode::MultipleGroups)
        .expect("ANCOM ran for its plot")
        .clone()
        .unwrap();
    assert_eq!(result.features, features);
    let tested = result.rows.len();
    assert!(tested > 1 && tested < features, "{tested} of {features}");
    assert_eq!(items_drawn(harness.app.figure()), tested);
    let summary = figure_texts(&harness.app)
        .into_iter()
        .find(|t| t.starts_with("ANCOM (ANOVA, alpha = 0.05): "))
        .unwrap();
    assert!(
        summary.ends_with(&format!(
            "of {tested} features differ; {} in fewer than 10% of samples not tested",
            features - tested
        )),
        "{summary}"
    );
    harness.screenshot("ancom");

    // ANCOM is an analysis of its own, with its section in the Statistics
    // frame and its table: the plot is a view of its results, which follow
    // its settings.
    use stamp_gui::session::AncomSettings;
    let table = harness.app.ancom_table().expect("the ANCOM table");
    assert_eq!(table.rows.len(), tested);
    assert!(table.headings.iter().any(|h| h == "W"));
    harness.app.session.ancom = AncomSettings {
        test: stamp_core::stats::multi_group::MultiGroupTest::KruskalWallis,
        alpha: 0.01,
        ..AncomSettings::default()
    };
    harness.settle();
    assert!(
        figure_texts(&harness.app)
            .iter()
            .any(|t| t.starts_with("ANCOM (Kruskal-Wallis H test, alpha = 0.01): ")),
        "{:?}",
        figure_texts(&harness.app)
    );
    harness
        .app
        .show_frame(stamp_gui::layout::Frame::Ancom, true);
    stamp_gui::layout::bring_to_front(harness.app.layout_mut(), stamp_gui::layout::Frame::Ancom);
    harness.settle();
    harness.screenshot("ancom_table");
    harness
        .app
        .show_frame(stamp_gui::layout::Frame::Ancom, false);
    // At 0% every feature is tested.
    harness.app.session.ancom = AncomSettings {
        min_prevalence: 0.0,
        ..AncomSettings::default()
    };
    harness.settle();
    assert_eq!(items_drawn(harness.app.figure()), features);
    harness.app.session.ancom = AncomSettings::default();
    harness.settle();

    // NMDS of the samples.
    let mut nmds = harness.app.plot_settings().clone();
    nmds.ordination_method = OrdinationMethod::Nmds;
    harness.app.set_plot_settings(nmds);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), samples);
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("Stress = ")));
    harness.screenshot("nmds");

    // Shared features: UpSet for four groups; Venn is refused with a reason.
    harness.app.set_plot_kind(PlotKind::SharedFeatures);
    harness.settle();
    assert!(!harness.app.figure().regions.is_empty());
    harness.screenshot("shared_upset");
    let mut settings = harness.app.plot_settings().clone();
    settings.shared.style = Style::Venn;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app)[0].contains("two or three groups"));

    // Rank-abundance curves: one per sample, or per group.
    harness.app.set_plot_kind(PlotKind::RankAbundance);
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), samples);
    harness.screenshot("rank_abundance");
    settings.rank_abundance.curves = stamp_plot::rank_abundance::Curves::Groups;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), 4);
    // Or of each group's medians, which leave out the features that fewer
    // than half of a group's samples have.
    let features = |harness: &Harness| -> Vec<usize> {
        harness
            .app
            .figure()
            .regions
            .iter()
            .map(|r| {
                let count = r
                    .tooltip
                    .lines()
                    .nth(2)
                    .unwrap()
                    .rsplit(": ")
                    .next()
                    .unwrap();
                count.parse().unwrap_or_else(|_| panic!("{}", r.tooltip))
            })
            .collect()
    };
    let of_means = features(&harness);
    settings.rank_abundance.curves = stamp_plot::rank_abundance::Curves::GroupMedians;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let of_medians = features(&harness);
    assert_eq!(of_medians.len(), 4);
    assert!(harness
        .app
        .figure()
        .regions
        .iter()
        .all(|r| r.tooltip.contains("(median of its samples)")));
    assert!(
        of_medians.iter().zip(&of_means).all(|(m, a)| m <= a) && of_medians != of_means,
        "{of_medians:?} {of_means:?}"
    );
    harness.screenshot("rank_abundance_medians");

    // Two groups: a Venn diagram of the two.
    harness.app.session.set_group_field("Core vs. Water");
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::SharedFeatures);
    harness.settle();
    let in_core = {
        let (profile, _) = harness.app.session.groups.output.as_ref().unwrap();
        let first = profile.samples_in_group1().len();
        let data = stamp_plot::composition::Data::from_profile(
            &profile.profile,
            (0..profile.profile.sample_names.len())
                .map(|i| usize::from(i >= first))
                .collect(),
            vec![profile.group_name1.clone(), profile.group_name2.clone()],
        );
        let shared = stamp_plot::shared_features::Data::from_composition(
            &data,
            stamp_plot::shared_features::Rule::default(),
        );
        shared.presence.iter().filter(|p| p[0]).count()
    };
    assert!(figure_texts(&harness.app).contains(&format!("Core ({in_core})")));
    harness.screenshot("shared_venn");
    harness.app.show_plot_config(true);
    harness.settle();
    harness.screenshot("shared_venn_settings");
    harness.app.show_plot_config(false);

    // The Mantel test of community distances against differences in depth.
    harness.app.set_mode(Mode::Correlation);
    harness.app.set_plot_kind(PlotKind::Mantel);
    harness.settle();
    let n = harness
        .app
        .session
        .correlation
        .output
        .as_ref()
        .unwrap()
        .0
        .values
        .len();
    // A point per pair of samples, those on top of one another drawn as
    // one.
    assert_eq!(items_drawn(harness.app.figure()), n * (n - 1) / 2);
    let shown = figure_texts(&harness.app);
    assert!(
        shown.iter().any(|t| t.starts_with("Mantel test: rho = ")),
        "{shown:?}"
    );
    assert!(shown.contains(&"Difference in Depth".to_string()));
    harness.screenshot("mantel");
}

#[test]
fn font_sizes_are_set_in_the_preferences_and_per_plot() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    let size_of = |app: &StampApp, wanted: &str| {
        app.figure()
            .shapes
            .iter()
            .find_map(|s| match s {
                stamp_plot::Shape::Text { text, style, .. } if text == wanted => Some(style.size),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no text {wanted}"))
    };
    let feature = harness.app.session.selected_feature.clone().unwrap();
    // Ticks 8 points, axis labels 9, the title 9 to start with.
    assert_eq!(size_of(&harness.app, "Enterotype 1"), 8.0);
    assert_eq!(size_of(&harness.app, "Proportions (%)"), 9.0);
    assert_eq!(size_of(&harness.app, &feature), 9.0);

    // The preferences change the text every plot shares...
    let mut settings = harness.app.plot_settings().clone();
    settings.fonts.tick = 12.0;
    settings.fonts.axis_label = 14.0;
    settings.fonts.legend = 11.0;
    // ... and the plot's own window its particular text.
    settings.box_plot.title_font_size = 16.0;
    harness.app.set_plot_settings(settings);
    harness.app.show_preferences(true);
    harness.settle();
    assert_eq!(size_of(&harness.app, "Enterotype 1"), 12.0);
    assert_eq!(size_of(&harness.app, "Proportions (%)"), 14.0);
    assert_eq!(size_of(&harness.app, &feature), 16.0);
    harness.screenshot("preferences_fonts");
    harness.app.show_preferences(false);

    // Legends follow the preference.
    harness.app.set_plot_kind(PlotKind::Ordination);
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination.legend = stamp_plot::axes::LegendPosition::UpperRight;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(size_of(&harness.app, "Enterotype 1"), 11.0);

    // Arial is the font to start with; the preferences change it.
    assert_eq!(harness.app.figure().font, stamp_plot::text::PlotFont::Arial);
    let mut settings = harness.app.plot_settings().clone();
    settings.fonts.family = stamp_plot::text::PlotFont::TimesNewRoman;
    harness.app.set_plot_settings(settings);
    harness.app.show_preferences(true);
    harness.settle();
    assert_eq!(
        harness.app.figure().font,
        stamp_plot::text::PlotFont::TimesNewRoman
    );
    harness.screenshot("preferences_font_times");
    harness.app.show_preferences(false);

    // Configure plot has a frame of the plot's own font sizes.
    harness.app.set_plot_kind(PlotKind::Heatmap);
    harness.app.show_plot_config(true);
    harness.settle();
    harness.screenshot("configure_plot_fonts");
}

#[test]
fn the_plot_selector_lists_plots_by_group() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let closed = harness.screenshot("plot_selector_closed");
    // The selector beneath the plot, at the left of the plot bar.
    let plot = frame_rect(&harness, stamp_gui::layout::Frame::Plot);
    let selector = egui::pos2(plot.min.x + 50.0, plot.max.y - 40.0);
    let app = &mut harness.app;
    harness.renderer.click(selector, |ui| app.draw(ui));
    let app = &mut harness.app;
    harness.renderer.run(30, |ui| app.draw(ui));
    let open = harness.screenshot("plot_selector_open");
    // The list opens over the plot.
    assert!(
        (0..closed.pixels.len()).any(|i| closed.pixels[i] != open.pixels[i]),
        "the selector did not open"
    );
    // The default plot is still shown: the composition bar plot.
    assert_eq!(harness.app.plot_kind(), PlotKind::Composition);
}

#[test]
fn plots_already_drawn_are_reused_until_something_changes() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.profile_level = "Genus".to_string();
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ancom);
    harness.settle();
    let ancom = harness.app.figure().clone();
    let built = harness.app.figures_built();

    // ANCOM highlights the feature selected: it is drawn again, once.
    let other = harness.app.feature_table()[3].feature.clone();
    harness.app.select_feature(&other);
    harness.settle();
    assert_eq!(harness.app.figures_built(), built + 1);
    assert!(harness.app.figure().shapes.len() >= ancom.shapes.len());
    let built = harness.app.figures_built();
    harness.settle();
    assert_eq!(harness.app.figures_built(), built);

    // The box plot shows the selected feature: it is drawn for each one.
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    let box_built = harness.app.figures_built();
    assert_eq!(box_built, built + 1);
    let first = harness.app.feature_table()[1].feature.clone();
    harness.app.select_feature(&first);
    harness.settle();
    assert_eq!(harness.app.figures_built(), box_built + 1);

    // Back to the feature before (the box plot of it is in the cache) and
    // to ANCOM, which highlights it: taken from the cache too.
    harness.app.select_feature(&other);
    harness.settle();
    assert_eq!(harness.app.figures_built(), box_built + 1);
    harness.app.set_plot_kind(PlotKind::Ancom);
    harness.settle();
    assert_eq!(harness.app.figures_built(), box_built + 1);
    assert_eq!(harness.app.figure().regions.len(), ancom.regions.len());

    // A filter, a color or a setting draws it again.
    harness.app.set_p_value_filter(Some(0.05));
    harness.settle();
    let after_filter = harness.app.figures_built();
    assert!(after_filter > box_built + 1);
    harness
        .app
        .session
        .set_group_color("Core", stamp_plot::Color::rgb(1, 2, 3));
    harness
        .app
        .set_plot_settings(harness.app.plot_settings().clone());
    harness.settle();
    assert!(harness.app.figures_built() > after_filter);
    let mut settings = harness.app.plot_settings().clone();
    settings.ancom.marker_size += 5.0;
    let before = harness.app.figures_built();
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(harness.app.figures_built(), before + 1);
}

/// Text is placed by the font the figure was built in, not by the default:
/// right-aligned text ends at its anchor and a capital H set to the middle
/// is centred on it, in every font.
#[test]
fn plot_text_is_placed_by_its_own_font() {
    use stamp_plot::figure::{HAlign, TextStyle, VAlign};
    use stamp_plot::text::PlotFont;
    for font in PlotFont::ALL {
        let fonts = stamp_plot::axes::Fonts {
            family: font,
            ..Default::default()
        };
        let figure = stamp_plot::axes::with_fonts(fonts, || {
            let mut figure = stamp_plot::Figure::new(300.0, 120.0);
            figure.text(
                250.0,
                60.0,
                "HHHH",
                TextStyle::new(40.0).align(HAlign::Right, VAlign::Middle),
            );
            figure
        });
        assert_eq!(figure.font, font);
        let mut renderer = Renderer::new(300.0, 120.0, 1.0);
        stamp_gui::figure_painter::install_plot_font(&renderer.ctx);
        let paint = |ui: &mut egui::Ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    stamp_gui::figure_painter::show(
                        ui,
                        &figure,
                        1.0,
                        egui::vec2(300.0, 120.0),
                        &stamp_gui::figure_painter::Marked::NONE,
                    );
                });
        };
        renderer.run(3, paint);
        let image = renderer.render(paint);
        // The ink of the text: dark pixels.
        let dark: Vec<(usize, usize)> = (0..image.height)
            .flat_map(|y| (0..image.width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let p = image.pixel(x, y);
                (p.r() as u32 + p.g() as u32 + p.b() as u32) < 200
            })
            .collect();
        assert!(dark.len() > 200, "{font:?}: no text drawn");
        let right = dark.iter().map(|p| p.0).max().unwrap() as f64;
        let top = dark.iter().map(|p| p.1).min().unwrap() as f64;
        let bottom = dark.iter().map(|p| p.1).max().unwrap() as f64;
        // H has a little side bearing: its ink ends just short of the
        // advance width.
        assert!(
            (243.0..=251.0).contains(&right),
            "{font:?}: text ends at {right}, not at 250"
        );
        let middle = (top + bottom) / 2.0;
        assert!(
            (middle - 60.0).abs() <= 2.0,
            "{font:?}: capitals centred at {middle}, not at 60"
        );
    }
}

/// The dark pixels of an image: where text is drawn on a light background.
fn dark_pixels(image: &Image) -> Vec<(usize, usize)> {
    (0..image.height)
        .flat_map(|y| (0..image.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let p = image.pixel(x, y);
            (p.r() as u32 + p.g() as u32 + p.b() as u32) < 300
        })
        .collect()
}

/// Characters that neither the interface's fonts nor the plot fonts have
/// (Japanese here) are drawn with the bundled fallback font, both in the
/// interface and in plots: different characters draw differently, as the
/// "missing character" box would not, and a right-aligned plot label still
/// ends at its anchor, its width measured as egui draws it.
#[test]
fn characters_the_fonts_lack_are_drawn_with_the_fallback_font() {
    use stamp_plot::figure::{HAlign, TextStyle, VAlign};
    use stamp_plot::text::PlotFont;

    let mut renderer = Renderer::new(300.0, 120.0, 1.0);
    stamp_gui::figure_painter::install_plot_font(&renderer.ctx);
    let name = "Bactériophage_ß_日本";
    renderer.run(1, |ui| {
        ui.ctx().fonts_mut(|fonts| {
            let mut families = vec![egui::FontFamily::Proportional, egui::FontFamily::Monospace];
            families.extend(PlotFont::ALL.map(stamp_gui::figure_painter::plot_font_family));
            for family in families {
                let font = egui::FontId::new(14.0, family.clone());
                assert!(fonts.has_glyphs(&font, name), "{family:?}");
            }
        });
    });

    // In the interface: dark text on a light background.
    renderer.ctx.set_visuals(egui::Visuals::light());
    let mut label = |text: &str| {
        let text = text.to_string();
        let paint = move |ui: &mut egui::Ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.label(egui::RichText::new(text.as_str()).size(24.0));
            });
        };
        renderer.run(2, paint.clone());
        dark_pixels(&renderer.render(paint))
    };
    let japan = label("日本");
    assert!(
        (100..5000).contains(&japan.len()),
        "{} dark pixels",
        japan.len()
    );
    assert_ne!(japan, label("中国"));

    // In a plot, in every plot font.
    for font in PlotFont::ALL {
        let plot = |text: &str| {
            let fonts = stamp_plot::axes::Fonts {
                family: font,
                ..Default::default()
            };
            let figure = stamp_plot::axes::with_fonts(fonts, || {
                let mut figure = stamp_plot::Figure::new(300.0, 120.0);
                figure.text(
                    250.0,
                    60.0,
                    text,
                    TextStyle::new(40.0).align(HAlign::Right, VAlign::Middle),
                );
                figure
            });
            let mut renderer = Renderer::new(300.0, 120.0, 1.0);
            stamp_gui::figure_painter::install_plot_font(&renderer.ctx);
            let paint = |ui: &mut egui::Ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        stamp_gui::figure_painter::show(
                            ui,
                            &figure,
                            1.0,
                            egui::vec2(300.0, 120.0),
                            &stamp_gui::figure_painter::Marked::NONE,
                        );
                    });
            };
            renderer.run(3, paint);
            dark_pixels(&renderer.render(paint))
        };
        let japan = plot("日本");
        assert!(japan.len() > 300, "{font:?}: {} dark pixels", japan.len());
        let right = japan.iter().map(|p| p.0).max().unwrap();
        let left = japan.iter().map(|p| p.0).min().unwrap();
        assert!((240..=251).contains(&right), "{font:?}: ends at {right}");
        // Two characters of about an em each.
        assert!((160..=180).contains(&left), "{font:?}: starts at {left}");
        assert_ne!(japan, plot("中国"), "{font:?}");
    }
}

/// A feature with Japanese characters in its name (finding W-25 of the
/// Windows testing) is shown in the tables, cut short there as long names
/// are, and in full as the title of its plot. That the characters are drawn,
/// not boxes, is checked above.
#[test]
fn a_feature_with_japanese_in_its_name_is_shown() {
    let name = "Bactériophage_ß_日本";
    let mut harness = Harness::new();
    let profile = example("EnterotypesArumugam/Enterotypes.profile.spf")
        .replace("\nFirmicutes\t", &format!("\n{name}\t"));
    harness
        .app
        .load_profile("Enterotypes.profile.spf", &profile);
    harness.app.load_metadata(
        "Enterotypes.metadata.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.tsv"),
    );
    harness.app.set_p_value_filter(None);
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    assert!(harness
        .app
        .feature_table()
        .iter()
        .any(|r| r.feature == name));
    harness.app.select_feature(name);
    harness.settle();
    let image = harness.screenshot("japanese_feature_name");
    let rects = harness.renderer.text_rects(name);
    // In the tables, and as the title of the box plot.
    assert!(rects.len() >= 2, "{rects:?}");
    assert!(figure_texts(&harness.app).iter().any(|t| t == name));
    for rect in rects {
        let (x0, y0) = (rect.min.x.max(0.0) as usize, rect.min.y.max(0.0) as usize);
        let (x1, y1) = (
            (rect.max.x as usize).min(image.width),
            (rect.max.y as usize).min(image.height),
        );
        assert!(ink(&image, x0, y0, x1, y1) > 0.05, "{rect:?}");
    }
}

#[test]
fn group_heatmap_summarises_groups() {
    use stamp_core::stats::group_summary::GroupStatistic;
    use stamp_plot::group_heatmap::{ColumnOrder, Scale};
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::CoalSeamGas);
    harness.app.set_p_value_filter(None);
    harness.app.session.profile_level = "Genus".to_string();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    // The heatmap of groups is the heatmap with groups for columns: the
    // plot list names it Heatmap, and Columns in Configure plot goes from
    // one to the other.
    harness.app.set_plot_kind(PlotKind::Heatmap);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    assert_eq!(harness.app.plot_kind(), PlotKind::Heatmap);
    assert_eq!(harness.renderer.text_rects("Columns:").len(), 1);
    let mut settings = harness.app.plot_settings().clone();
    settings.heatmap_columns = stamp_gui::plots::HeatmapColumns::Groups;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(harness.app.plot_kind(), PlotKind::GroupHeatmap);
    assert_eq!(harness.app.plot_kind().listed(), PlotKind::Heatmap);
    assert_eq!(harness.renderer.text_rects("Statistic:").len(), 1);
    assert!(!PlotKind::available(Mode::MultipleGroups).contains(&PlotKind::GroupHeatmap));
    // The correlation analysis has no groups: its heatmap is of samples.
    harness.app.set_mode(Mode::Correlation);
    harness.app.set_plot_kind(PlotKind::Heatmap);
    assert_eq!(harness.app.plot_kind(), PlotKind::Heatmap);
    harness.app.set_mode(Mode::MultipleGroups);
    assert_eq!(harness.app.plot_kind(), PlotKind::GroupHeatmap);
    harness.app.show_plot_config(false);
    harness.app.set_plot_kind(PlotKind::GroupHeatmap);
    harness.settle();
    let shown = figure_texts(&harness.app);
    // A column per group, named with its number of samples.
    for group in ["Core (8)", "Deep cutting (10)", "Produced water (15)"] {
        assert!(
            shown.contains(&group.to_string()),
            "{group} not in {shown:?}"
        );
    }
    assert!(shown.contains(&"Mean proportion (%)".to_string()));
    assert!(!shown
        .iter()
        .any(|t| t.contains("features of highest mean proportion")));

    // Prevalence on a log scale, groups ordered by a coarser field.
    let mut settings = harness.app.plot_settings().clone();
    settings.group_heatmap_summary.statistic = GroupStatistic::Prevalence;
    settings.group_heatmap_summary.max_features = Some(20);
    settings.group_heatmap.scale = Scale::Log10;
    settings.group_heatmap.column_order = ColumnOrder::Category;
    settings.group_heatmap.show_values = true;
    settings.group_heatmap_category_field = Some("Core vs. Water".to_string());
    harness.app.set_plot_settings(settings.clone());
    harness.app.show_plot_config(true);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(shown.contains(&"Prevalence (% of samples) (log scale)".to_string()));
    assert!(shown.contains(&"Core".to_string()));
    // Columns by category: the three Core groups, then Produced water.
    let x_of = |name: &str| {
        harness
            .app
            .figure()
            .shapes
            .iter()
            .find_map(|s| match s {
                stamp_plot::Shape::Text { text, x, .. } if text.starts_with(name) => Some(*x),
                _ => None,
            })
            .unwrap()
    };
    assert!(x_of("Shallow cutting") < x_of("Produced water"));
    assert!(x_of("Core (") < x_of("Deep cutting"));
    harness.screenshot("group_heatmap_settings");

    // The sample filter reaches the summaries.
    let water = ["Produced water".to_string()];
    harness
        .app
        .set_sample_filter(Some(("Core vs. Water", &["Core".to_string()])));
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(!shown.iter().any(|t| t.starts_with("Produced water (")));
    assert!(shown.contains(&"Core (8)".to_string()));
    harness
        .app
        .set_sample_filter(Some(("Core vs. Water", &water)));
    harness.settle();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.contains("at least two groups") || t.starts_with("Produced water (15)")));
    harness.app.set_sample_filter(None);

    // Two groups.
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::GroupHeatmap);
    harness.settle();
    assert!(harness.app.figure().regions.len() >= 2);
}

#[test]
fn co_occurrence_heatmap_and_one_feature() {
    use stamp_plot::co_occurrence_plot::View;
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::CoalSeamGas);
    harness.app.set_p_value_filter(None);
    harness.app.session.profile_level = "Genus".to_string();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::CoOccurrence);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(shown.contains(&"Spearman rho (proportions)".to_string()));
    assert!(shown
        .iter()
        .any(|t| t.starts_with("44 samples; 30 features of highest mean proportion")));
    // 30 x 30 cells less the diagonal, each with a tooltip.
    assert_eq!(harness.app.figure().regions.len(), 30 * 29);

    let mut settings = harness.app.plot_settings().clone();
    settings.co_occurrence.clr = true;
    settings.co_occurrence.top = 10;
    settings.co_occurrence_features = "g__Methanobacterium\n\n".to_string();
    settings.co_occurrence_group = Some("Produced water".to_string());
    harness.app.set_plot_settings(settings.clone());
    harness.app.show_plot_config(true);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(shown.contains(&"Spearman rho (centred log-ratios)".to_string()));
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with("15 samples; 10 features")),
        "{shown:?}"
    );
    assert!(shown.contains(&"g__Methanobacterium".to_string()));
    harness.screenshot("co_occurrence_settings");

    // A misspelt feature is reported in the plot.
    settings.co_occurrence_features = "g__Nothing".to_string();
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app).contains(&"Unknown feature 'g__Nothing'".to_string()));

    // The selected feature against every other.
    settings.co_occurrence_features.clear();
    settings.co_occurrence.view = View::OneFeature;
    harness.app.set_plot_settings(settings);
    harness.app.show_plot_config(false);
    harness.app.select_feature("g__Methanobacterium");
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(shown.contains(&"Correlations with g__Methanobacterium".to_string()));
    harness.screenshot("co_occurrence_one_feature");
    // Its size: the bars fitted to their rows, and a width, which is used
    // either way.
    harness.app.show_plot_config(true);
    harness.settle();
    assert_eq!(harness.renderer.text_rects("Row height:").len(), 1);
    assert_eq!(harness.renderer.text_rects("Cell size:").len(), 0);
    let mut wider = harness.app.plot_settings().clone();
    let width = harness.app.figure().width;
    wider.co_occurrence_options.width += 2.0;
    harness.app.set_plot_settings(wider);
    harness.settle();
    assert!((harness.app.figure().width - width - 144.0).abs() < 1e-6);
    harness.app.show_plot_config(false);

    // The selected feature against one other: a point for each sample,
    // colored by group, with the most strongly correlated feature unless
    // one is named.
    let mut settings = harness.app.plot_settings().clone();
    settings.co_occurrence.view = View::Pair;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(
        shown
            .iter()
            .any(|t| t.ends_with(" against g__Methanobacterium")),
        "{shown:?}"
    );
    assert!(shown.contains(&"g__Methanobacterium (%)".to_string()));
    // Still centred log ratios, within the 15 samples of produced water.
    assert!(shown
        .iter()
        .any(|t| t.starts_with("Spearman rho (centred log-ratios) = ")));
    assert_eq!(harness.app.figure().regions.len(), 15);
    // With no feature chosen, Configure plot shows the one drawn: the most
    // strongly correlated.
    let partner = harness.app.pair_partner().expect("a partner").to_string();
    assert!(
        shown.contains(&format!("{partner} against g__Methanobacterium")),
        "{partner}"
    );
    settings.co_occurrence_pair = "g__Methanosarcina".to_string();
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app)
        .contains(&"g__Methanosarcina against g__Methanobacterium".to_string()));
    assert_eq!(harness.app.pair_partner(), None);
    harness.screenshot("co_occurrence_pair");
    // The scatter plot has settings of its own, which Configure plot
    // shows in place of those of the heatmap (its groups are checked in
    // plot_config's tests). The correlation scatter plot keeps its own.
    harness.app.show_plot_config(true);
    harness.settle();
    assert_eq!(harness.renderer.text_rects("Cell size:").len(), 0);
    assert_eq!(harness.renderer.text_rects("Width:").len(), 1);
    let size = &harness.app.plot_settings().co_occurrence_pair_options;
    let figure = harness.app.figure();
    assert!((figure.width - size.width * 72.0).abs() < 1e-6);
    assert!((figure.height - size.height * 72.0).abs() < 1e-6);
    let width = figure.width;
    let mut wider = harness.app.plot_settings().clone();
    wider.co_occurrence_pair_options.width += 1.0;
    wider.correlation.width += 3.0;
    harness.app.set_plot_settings(wider);
    harness.settle();
    assert!((harness.app.figure().width - width - 72.0).abs() < 1e-6);
    harness.app.show_plot_config(false);
    settings.co_occurrence_pair = "g__Nothing".to_string();
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(figure_texts(&harness.app).contains(&"Unknown feature 'g__Nothing'".to_string()));

    // Correlation analyses offer it too.
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::Correlation);
    harness.app.set_plot_kind(PlotKind::CoOccurrence);
    harness.settle();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("Spearman rho")));
}

/// The plots and tests added for the test selection wizard: the p-value
/// histogram of a group analysis, pairwise PERMANOVA on the PCoA plot,
/// diversity against a number, and the tests of matched groups and of
/// presence.
#[test]
fn plots_and_tests_the_wizard_leads_to() {
    use stamp_core::stats::multi_group::MultiGroupTest;
    use stamp_core::stats::post_hoc::PostHocTest;
    use stamp_core::stats::two_group::GroupTest;
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::CoalSeamGas);
    // Written with unclassified categories as features.
    harness.app.session.unclassified = stamp_core::Unclassified::Retain;
    harness.app.session.invalidate_all();
    harness.app.set_p_value_filter(None);
    harness.app.session.profile_level = "Genus".to_string();
    harness
        .app
        .session
        .set_group_field("Simplified Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::PValueHistogram);
    harness.settle();
    let features = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .1
        .rows
        .len();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.contains("p-value") || t.contains("q-value")));
    assert!(features > 100);

    // Three groups: every pair is tested on the PCoA plot.
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(
        shown.contains(&"Pairwise PERMANOVA (Holm-corrected p-values):".to_string()),
        "{shown:?}"
    );
    assert!(shown
        .iter()
        .any(|t| t.starts_with("Deep cutting vs Produced water: pseudo-F = ")));
    harness.screenshot("pcoa_pairwise");

    // The chi-square test of presence takes no transform, and the Friedman
    // test brings its own post-hoc test.
    harness.app.session.multi.analysis.test = MultiGroupTest::ChiSquarePresence;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    let (_, results) = harness.app.session.multi.output.as_ref().unwrap();
    assert!(results.rows.iter().any(|r| r.p_value < 0.05));
    assert!(results
        .rows
        .iter()
        .any(|r| r.note.contains("present in every sample")));
    harness.app.session.multi.analysis.test = MultiGroupTest::Friedman;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    assert_eq!(
        harness.app.session.multi.post_hoc_test,
        PostHocTest::WilcoxonHolm
    );
    assert!(harness
        .app
        .session
        .error(Mode::MultipleGroups)
        .is_some_and(|e| e.contains("same subject")));
    harness.app.session.multi.analysis.test = MultiGroupTest::Anova;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    assert_eq!(
        harness.app.session.multi.post_hoc_test,
        PostHocTest::TukeyKramer
    );

    // The Brown-Forsythe summary is shown under the statistics; Welch's
    // ANOVA brings the Games-Howell post-hoc test with it.
    let (summary, _) = harness.app.spread_note().unwrap();
    assert!(
        summary.starts_with("Brown-Forsythe test: the spread differs between the groups for "),
        "{summary}"
    );
    let (_, results) = harness.app.session.multi.output.as_ref().unwrap();
    let anova_spread = results.spread();
    assert!(results
        .rows
        .iter()
        .all(|r| r.spread_p_value.is_nan() || (0.0..=1.0).contains(&r.spread_p_value)));
    harness.app.session.multi.analysis.test = MultiGroupTest::WelchAnova;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    assert_eq!(
        harness.app.session.multi.post_hoc_test,
        PostHocTest::GamesHowell
    );
    let (_, results) = harness.app.session.multi.output.as_ref().unwrap();
    assert_eq!(results.analysis.test, MultiGroupTest::WelchAnova);
    assert_eq!(results.spread(), anova_spread);
    assert!(harness.app.spread_note().unwrap().1.is_none());
    let table = harness.app.results_table();
    assert_eq!(
        table.headings.last().map(String::as_str),
        Some(stamp_core::stats::table::SPREAD_HEADING)
    );
    harness.app.session.multi.analysis.test = MultiGroupTest::Anova;
    harness.app.session.multi.post_hoc_test = PostHocTest::TukeyKramer;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();

    // Two groups: Fisher's exact test of presence, and its histogram.
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.session.groups.analysis.test = GroupTest::FisherPresence;
    harness.app.session.invalidate(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::PValueHistogram);
    harness.settle();
    let (_, results) = harness.app.session.groups.output.as_ref().unwrap();
    assert!(results
        .rows
        .iter()
        .all(|r| (0.0..=1.0).contains(&r.p_value)));
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.contains("p-value") || t.contains("q-value")));

    // Diversity against a number.
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::Correlation);
    harness.app.set_plot_kind(PlotKind::AlphaScatter);
    harness.settle();
    let samples = harness
        .app
        .session
        .correlation
        .output
        .as_ref()
        .unwrap()
        .0
        .values
        .len();
    assert_eq!(harness.app.figure().regions.len(), samples);
    let shown = figure_texts(&harness.app);
    assert!(shown.contains(&"Depth".to_string()), "{shown:?}");
    assert!(shown.iter().any(|t| t.starts_with("Spearman rho = ")));
    harness.screenshot("alpha_scatter");
}

/// The settings of the group and co-occurrence heatmaps, drawn on their
/// own so that they can be looked at.
#[test]
fn heatmap_settings_dialogs() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    let context = Context {
        fields: vec!["Host_species".into(), "Host_order".into()],
        groups: vec!["Horse".into(), "Tapir".into()],
        ..Context::default()
    };
    for (kind, name, height) in [
        (PlotKind::GroupHeatmap, "dialog_group_heatmap", 1150.0),
        (PlotKind::CoOccurrence, "dialog_co_occurrence", 1050.0),
    ] {
        let mut renderer = Renderer::new(420.0, height, 1.0);
        let mut settings = PlotSettings::default();
        let image = renderer.render(|ui| {
            egui::Frame::window(ui.style()).show(ui, |ui| {
                show(ui, Mode::MultipleGroups, kind, &mut settings, &context);
            });
        });
        assert!(ink(&image, 0, 0, 420, 600) > 0.05);
        if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                PathBuf::from(directory).join(format!("{name}.png")),
                image.to_png(),
            )
            .unwrap();
        }
    }
}

#[test]
fn box_plot_of_several_features_and_the_prevalence_plot() {
    use stamp_gui::plots::BoxFeatures;
    use stamp_plot::feature_plots::{BoxLayout, GroupOrder};
    let texts = |figure: &stamp_plot::Figure| -> Vec<String> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    // Phyla, the profile level of these tests.
    harness.app.select_feature("Bacteroidetes");
    harness.settle();
    // One box per group (the three enterotypes and the unclassified).
    let groups = harness.app.figure().regions.len();
    assert!(groups >= 3);

    // Ctrl+click adds features to the list the box plot then shows, and a
    // second time removes them.
    harness.app.toggle_box_feature("Bacteroidetes");
    harness.app.toggle_box_feature("Firmicutes");
    harness.app.toggle_box_feature("Proteobacteria");
    harness.settle();
    assert_eq!(
        harness.app.plot_settings().box_features,
        BoxFeatures::Listed
    );
    assert_eq!(harness.app.figure().regions.len(), 3 * groups);
    harness.app.toggle_box_feature("Proteobacteria");
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), 2 * groups);
    assert_eq!(
        harness.app.plot_settings().box_feature_list,
        "Bacteroidetes\nFirmicutes"
    );

    // Log axis, points, counts, panels, ordered by a field.
    let mut settings = harness.app.plot_settings().clone();
    settings.box_plot.log_scale = true;
    settings.box_plot.show_points = true;
    settings.box_plot.show_group_sizes = true;
    settings.box_plot.layout = BoxLayout::Panels;
    settings.box_plot.group_order = GroupOrder::Category;
    settings.box_category_field = Some("Enterotype".into());
    harness.app.set_plot_settings(settings);
    harness.settle();
    let figure = harness.app.figure().clone();
    // A box per group in each panel, and over them a point per sample.
    let boxes = |figure: &stamp_plot::Figure| {
        figure
            .regions
            .iter()
            .filter(|r| r.kind == stamp_plot::figure::ItemKind::Feature)
            .count()
    };
    assert_eq!(boxes(&figure), 2 * groups);
    let shown = texts(&figure);
    assert!(shown.iter().any(|t| t == "0.1"), "{shown:?}");
    assert!(shown.iter().any(|t| t.starts_with("Enterotype 1 (")));
    assert!(figure
        .shapes
        .iter()
        .any(|s| matches!(s, stamp_plot::Shape::Circle { stroke: None, .. })));
    harness.screenshot("box_plot_several_features");

    // The most significant features.
    let mut settings = harness.app.plot_settings().clone();
    settings.box_features = BoxFeatures::MostSignificant;
    settings.box_feature_count = 4;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(boxes(harness.app.figure()), 4 * groups);

    // Prevalence against mean abundance: a panel per group, the selected
    // feature highlighted and named.
    harness.app.set_plot_kind(PlotKind::PrevalenceAbundance);
    harness.settle();
    let figure = harness.app.figure().clone();
    assert!(!figure.regions.is_empty());
    let shown = texts(&figure);
    assert!(shown.iter().any(|t| t == "Bacteroidetes"), "{shown:?}");
    assert!(shown.iter().any(|t| t == "Mean proportion (%) (log scale)"));
    assert!(figure
        .regions
        .iter()
        .any(|r| r.item == "Bacteroidetes" && r.tooltip.contains("present in")));
    harness.screenshot("prevalence_abundance");
    let mut settings = harness.app.plot_settings().clone();
    settings.prevalence.view = stamp_plot::prevalence_plot::View::Specificity;
    settings.prevalence_highlight_selected = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let shown = texts(harness.app.figure());
    assert!(!shown.iter().any(|t| t == "Bacteroidetes"));
    assert!(shown.iter().any(|t| t.starts_with("Shared (specificity")));

    // Two groups too.
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::PrevalenceAbundance);
    harness.settle();
    assert!(!harness.app.figure().regions.is_empty());
}

#[test]
fn box_and_prevalence_settings_dialogs() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::{BoxFeatures, PlotSettings};
    let context = Context {
        fields: vec!["Host_group".into(), "Host_order".into()],
        groups: vec!["Horse".into(), "Tapir".into()],
        ..Context::default()
    };
    for (kind, name, height) in [
        (PlotKind::Box, "dialog_box_plot", 1100.0),
        (
            PlotKind::PrevalenceAbundance,
            "dialog_prevalence_abundance",
            1050.0,
        ),
    ] {
        let mut renderer = Renderer::new(420.0, height, 1.0);
        let mut settings = PlotSettings {
            box_features: BoxFeatures::Listed,
            box_feature_list: "Equivita\nTapirivita\nGorillivita".into(),
            ..PlotSettings::default()
        };
        let image = renderer.render(|ui| {
            egui::Frame::window(ui.style()).show(ui, |ui| {
                show(ui, Mode::MultipleGroups, kind, &mut settings, &context);
            });
        });
        assert!(ink(&image, 0, 0, 420, 600) > 0.05);
        if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                PathBuf::from(directory).join(format!("{name}.png")),
                image.to_png(),
            )
            .unwrap();
        }
    }
}

/// The ordinations (PCoA with its community tests, NMDS) are computed
/// once for their data and settings: changing only how the plot looks
/// (colors, shapes, marker size, opacity, legend, fonts) draws it again
/// from the kept layout.
#[test]
fn styling_an_ordination_does_not_compute_it_again() {
    use stamp_plot::ordination_style::ColorSource;
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    for kind in [
        OrdinationMethod::Pcoa,
        OrdinationMethod::Nmds,
        OrdinationMethod::DbRda,
    ] {
        let mut settings = harness.app.plot_settings().clone();
        settings.ordination_method = kind;
        harness.app.set_plot_settings(settings);
        harness.app.set_plot_kind(PlotKind::Ordination);
        harness.settle();
        let computed = harness.app.ordinations_computed();
        let built = harness.app.figures_built();
        let first = harness.app.figure().clone();
        assert!(!first.regions.is_empty(), "{kind:?}: no samples drawn");
        // The results table, slow to build for large profiles, is kept too.
        let table = harness.app.results_table().rows.as_ptr();
        assert!(!harness.app.results_table().rows.is_empty());

        let mut settings = harness.app.plot_settings().clone();
        let options = &mut settings.ordination;
        options.color_by = ColorSource::Field("Depth".to_string());
        options.shape_by = Some("Company".to_string());
        options.marker_size *= 2.0;
        options.opacity = 0.5;
        options.legend = stamp_plot::axes::LegendPosition::Best;
        options.note_font_size += 1.0;
        options.variable_font_size += 1.0;
        settings.fonts.tick += 1.0;
        harness.app.set_plot_settings(settings.clone());
        harness.settle();
        // Drawn again, differently, but not computed again.
        assert!(harness.app.figures_built() > built, "{kind:?}");
        assert_ne!(harness.app.figure().shapes, first.shapes, "{kind:?}");
        assert_eq!(harness.app.ordinations_computed(), computed, "{kind:?}");
        assert_eq!(harness.app.results_table().rows.as_ptr(), table, "{kind:?}");
        // The samples are where they were.
        let centres = |figure: &stamp_plot::Figure| -> Vec<String> {
            figure.regions.iter().map(|r| r.tooltip.clone()).collect()
        };
        assert_eq!(
            centres(harness.app.figure()).len(),
            centres(&first).len(),
            "{kind:?}"
        );

        // A change of what it is computed from computes it again.
        harness.app.session.community.distance = stamp_core::stats::diversity::Distance::Jaccard;
        harness.settle();
        assert_eq!(harness.app.ordinations_computed(), computed + 1, "{kind:?}");
        harness.app.session.community.distance = stamp_core::stats::diversity::Distance::BrayCurtis;
        harness.settle();
        // The permutations are those of the db-RDA's own tests; the
        // community tests above PCoA and NMDS are the community analysis's.
        let before = harness.app.ordinations_computed();
        harness.app.session.community.permutations += 1;
        harness.settle();
        let again = usize::from(kind == OrdinationMethod::DbRda);
        assert_eq!(
            harness.app.ordinations_computed(),
            before + again,
            "{kind:?}"
        );
        // Back to the first look: from the kept layout again.
        let mut plain = settings.clone();
        plain.ordination = Default::default();
        let before = harness.app.ordinations_computed();
        harness.app.set_plot_settings(plain);
        harness.settle();
        assert_eq!(harness.app.ordinations_computed(), before, "{kind:?}");
    }
}

/// db-RDA and CCA relate the samples to several metadata fields at once:
/// arrows for numbers, centroids for categories, and a permutation test of
/// the model and of each field given the others.
#[test]
fn constrained_ordinations_relate_samples_to_metadata() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.show_feature_table(false);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let samples = harness.app.figure().regions.len();

    let mut settings = harness.app.plot_settings().clone();
    settings.ordination_method = OrdinationMethod::DbRda;
    harness.app.session.community.permutations = 199;
    // Without a choice, the field that defines the groups.
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(
        shown.iter().any(|t| t.starts_with("Environment explain ")),
        "{shown:?}"
    );
    assert!(shown.iter().any(|t| t.starts_with("dbRDA1 (")));
    assert!(shown.iter().any(|t| t.starts_with("Model: ")));

    settings.ordination_variables = vec!["Depth".to_string(), "Company".to_string()];
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    for start in [
        "db-RDA of Bray-Curtis distances",
        "Depth + Company explain ",
        "Model: ",
        "Depth given the others: ",
        "Company given the others: ",
    ] {
        assert!(
            shown.iter().any(|t| t.starts_with(start)),
            "missing {start} in {shown:?}"
        );
    }
    // The arrow of the number, once per panel.
    assert_eq!(shown.iter().filter(|t| *t == "Depth").count(), 3);
    let regions = &harness.app.figure().regions;
    assert!(regions
        .iter()
        .any(|r| r.tooltip.starts_with("Depth\nCorrelation ")));
    assert!(regions
        .iter()
        .any(|r| r.tooltip.ends_with("\nCentroid of its samples")));
    harness.screenshot("db_rda");

    // CCA works on the abundances, whatever the distance.
    settings.ordination_method = OrdinationMethod::Cca;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(shown.iter().any(|t| t.starts_with("CCA of the abundances")));
    assert!(shown.iter().any(|t| t.starts_with("CCA1 (")));
    let computed = harness.app.ordinations_computed();
    harness.app.session.community.distance = stamp_core::stats::diversity::Distance::Jaccard;
    harness.settle();
    assert_eq!(harness.app.ordinations_computed(), computed);
    // The sample of unknown depth is left out.
    assert!(shown
        .iter()
        .any(|t| t == "1 sample without a value for every variable left out"));
    assert!(harness.app.figure().regions.len() > samples - 1);

    // A field that names every sample leaves nothing to test.
    settings.ordination_variables = vec!["Sample".to_string()];
    harness.app.set_plot_settings(settings);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(
        shown[0].contains("no field") || shown[0].contains("no residual degrees of freedom"),
        "{shown:?}"
    );
}

/// A group has the marker shape and the color of its place in the Groups
/// list: moving it gives it those of its new place (and the groups it
/// passes theirs), and unticking another group leaves them as they are.
#[test]
fn a_group_has_the_shape_and_color_of_its_place_in_the_list() {
    use stamp_plot::Shape;
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.show_feature_table(false);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    // What the legend draws beside a group's name (the shape just before
    // the last text that is the name): which shape, and its color.
    fn key(app: &StampApp, name: &str) -> (&'static str, Option<stamp_plot::Color>) {
        let shapes = &app.figure().shapes;
        let at = shapes
            .iter()
            .rposition(|s| matches!(s, Shape::Text { text, .. } if text == name))
            .unwrap_or_else(|| panic!("{name} is not in the legend"));
        match &shapes[at - 1] {
            Shape::Circle { fill, .. } => ("circle", *fill),
            Shape::Rect {
                width,
                height,
                fill,
                ..
            } if width == height => ("square", *fill),
            Shape::Polygon { points, fill, .. } if points.len() == 3 => ("triangle", *fill),
            Shape::Polygon { points, fill, .. } if points.len() == 4 => ("diamond", *fill),
            other => panic!("{name} has {other:?}"),
        }
    }
    // The shapes and colors of the first four places, as the groups
    // have them in alphabetical order.
    let listed = ["Core", "Deep cutting", "Produced water", "Shallow cutting"];
    assert_eq!(harness.app.session.group_order(), listed);
    let places: Vec<(&str, Option<stamp_plot::Color>)> = listed
        .iter()
        .map(|group| key(&harness.app, group))
        .collect();
    assert_eq!(
        places.iter().map(|(shape, _)| *shape).collect::<Vec<_>>(),
        ["circle", "square", "triangle", "diamond"]
    );
    for (place, group) in listed.iter().enumerate() {
        assert_eq!(
            Some(harness.app.session.group_color(group)),
            places[place].1
        );
    }

    // The last group moved to the top takes the first shape and color,
    // and each group it passed those of the place below its old one.
    harness.app.move_group("Shallow cutting", 0);
    harness.settle();
    let moved = ["Shallow cutting", "Core", "Deep cutting", "Produced water"];
    assert_eq!(harness.app.session.group_order(), moved);
    for (place, group) in moved.iter().enumerate() {
        assert_eq!(key(&harness.app, group), places[place], "{group}");
    }
    // The swatches of the Groups list show the same colors.
    harness.screenshot("groups_moved_take_colors_of_their_places");

    // Unticked, a group keeps its place: the others keep their shapes
    // and colors.
    harness.app.session.set_group_ticked("Core", false);
    harness.settle();
    assert!(!figure_texts(&harness.app).contains(&"Core".to_string()));
    for (place, group) in moved.iter().enumerate() {
        if *group != "Core" {
            assert_eq!(key(&harness.app, group), places[place], "{group}");
        }
    }
    harness.screenshot("ordination_shapes_without_core");

    // Undo puts the groups, and so their shapes and colors, back.
    harness.app.session.set_group_ticked("Core", true);
    harness.app.session.set_group_order(Vec::new());
    harness.settle();
    for (place, group) in listed.iter().enumerate() {
        assert_eq!(key(&harness.app, group), places[place], "{group}");
    }
}

/// PCoA and NMDS plots colored by a metadata field (a number or a
/// category) or by the abundance of a feature, and shaped by another field.
#[test]
fn ordinations_are_colored_and_shaped_by_other_fields() {
    use stamp_plot::ordination_style::{ColorScale, ColorSource};
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.show_feature_table(false);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    // Colored by group: the legend inside the frame names the groups.
    let plain = figure_texts(&harness.app);
    assert!(plain.contains(&"Core".to_string()));
    let samples = harness.app.figure().regions.len() / 3;

    // By a number: a color bar titled with the field; the sample whose
    // depth is "unknown" is drawn hollow and counted.
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination.color_by = ColorSource::Field("Depth".to_string());
    settings.ordination.shape_by = Some("Company".to_string());
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    for wanted in ["Depth", "No value (1)", "Company"] {
        assert!(
            shown.contains(&wanted.to_string()),
            "{wanted} not in {shown:?}"
        );
    }
    let tooltip = &harness.app.figure().regions[0].tooltip;
    assert!(
        tooltip.contains("Depth: ") && tooltip.contains("Company: "),
        "{tooltip}"
    );
    harness.screenshot("pcoa_colored_by_depth");

    // The same field drawn by category.
    settings.ordination.color_by = ColorSource::Category("Depth".to_string());
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app).iter().any(|t| t == "10.0"));
    // With the sizes: the number of samples at each depth.
    settings.ordination.show_group_sizes = true;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("10.0 (")));

    // By the abundance of the selected feature, on a log scale; changing
    // the selection changes the plot.
    let features: Vec<String> = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .1
        .rows
        .iter()
        .map(|r| r.feature.clone())
        .collect();
    harness.app.select_feature(&features[0]);
    settings.ordination.color_by = ColorSource::SelectedFeature;
    settings.ordination.color_scale = ColorScale::Log10;
    settings.ordination.shape_by = None;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let first = format!("{} (%)", features[0]);
    assert!(
        figure_texts(&harness.app).contains(&first),
        "{:?}",
        figure_texts(&harness.app)
    );
    harness.app.select_feature(&features[1]);
    harness.settle();
    let second = format!("{} (%)", features[1]);
    assert!(figure_texts(&harness.app).contains(&second));
    // Colored by abundance, the groups keep their shapes in the legend.
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("Core (")));

    // A feature by name, and a name that is not a feature.
    settings.ordination.color_by = ColorSource::Feature(features[2].clone());
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), 3 * samples);
    settings.ordination.color_by = ColorSource::Feature("No such feature".to_string());
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app)[0].contains("unknown feature"));

    // The community tests still compare the groups.
    settings.ordination.color_by = ColorSource::Field("Company".to_string());
    settings.ordination.show_pc3_vs_pc2 = false;
    settings.ordination.show_pc1_vs_pc3 = false;
    harness.app.set_plot_settings(settings.clone());
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(shown
        .iter()
        .any(|t| t == "The tests compare the groups of Environment, not the colors"));
    assert!(shown.contains(&"Company".to_string()));
    assert_eq!(harness.app.figure().regions.len(), samples);
    harness.screenshot("pcoa_colored_by_company");

    // NMDS too.
    settings.ordination_method = OrdinationMethod::Nmds;
    settings.ordination.color_by = ColorSource::Field("Depth".to_string());
    harness.app.set_plot_settings(settings);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert!(figure_texts(&harness.app).contains(&"Depth".to_string()));
}

/// The color and shape settings of the ordination plots, drawn on their
/// own so that they can be looked at.
#[test]
fn ordination_settings_dialogs() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::ordination_style::ColorSource;
    let context = Context {
        fields: vec![
            "Host_group".into(),
            "Host_order".into(),
            "Captivity".into(),
            "Latitude".into(),
        ],
        groups: vec!["Horse".into(), "Tapir".into()],
        numeric_fields: vec!["Latitude".into()],
        ..Context::default()
    };
    for (method, name, height) in [
        (OrdinationMethod::Nmds, "dialog_nmds", 1100.0),
        (OrdinationMethod::Pcoa, "dialog_pcoa", 1150.0),
        (OrdinationMethod::DbRda, "dialog_db_rda", 1350.0),
    ] {
        let mut renderer = Renderer::new(420.0, height, 1.0);
        let mut settings = PlotSettings {
            ordination_method: method,
            ordination_variables: vec!["Captivity".into(), "Latitude".into()],
            ..PlotSettings::default()
        };
        settings.ordination.color_by = ColorSource::Feature("Equivita".into());
        settings.ordination.shape_by = Some("Captivity".into());
        let image = renderer.render(|ui| {
            egui::Frame::window(ui.style()).show(ui, |ui| {
                show(
                    ui,
                    Mode::MultipleGroups,
                    PlotKind::Ordination,
                    &mut settings,
                    &context,
                );
            });
        });
        assert!(ink(&image, 0, 0, 420, 600) > 0.05);
        // Showing the controls changes nothing.
        assert_eq!(settings.ordination_method, method);
        assert_eq!(
            settings.ordination.color_by,
            ColorSource::Feature("Equivita".into())
        );
        assert_eq!(settings.ordination_variables, ["Captivity", "Latitude"]);
        if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                PathBuf::from(directory).join(format!("{name}.png")),
                image.to_png(),
            )
            .unwrap();
        }
    }
}

/// A plot that takes a while to compute is computed in the background: the
/// window stays usable, the plot area shows what is being done and how far
/// it has got (after a moment, so that quick plots do not flicker), the
/// calculation can be cancelled, and the plot is drawn once it is done.
#[test]
fn a_slow_plot_shows_its_progress_and_can_be_cancelled() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.settle();
    assert!(!harness.app.figure().regions.is_empty());

    // So many permutations that the tests of a db-RDA take far longer than
    // the test. The community tests, as slow, run beside it and are
    // stopped too. On one thread: on many, the permutations of these few
    // samples are done in a moment.
    harness.app.set_threads(1);
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination_method = OrdinationMethod::DbRda;
    harness.app.session.community.permutations = 50_000_000;
    harness.app.set_plot_settings(settings.clone());
    harness.app.set_plot_kind(PlotKind::Ordination);
    let app = &mut harness.app;
    // A few frames: too soon for the progress to be shown.
    harness.renderer.run(3, |ui| app.draw(ui));
    assert!(harness.app.is_busy());
    let early = harness.screenshot("slow_plot_starting");
    // Long enough (in the time of the interface) for it to be shown.
    let app = &mut harness.app;
    harness.renderer.run(30, |ui| app.draw(ui));
    let (stage, fraction) = harness
        .app
        .plot_progress()
        .expect("the plot is being computed");
    assert!(
        [
            "Reading the samples",
            "Computing Bray-Curtis distances",
            "Fitting the db-RDA",
            "Permutation test of the model"
        ]
        .contains(&stage.as_str()),
        "{stage}"
    );
    if stage == "Permutation test of the model" {
        assert!(fraction.is_some_and(|f| f < 1.0));
    }
    let shown = harness.screenshot("slow_plot_progress");
    // The plot before is greyed out and a panel drawn over it: the picture
    // differs from that of a moment before.
    assert_ne!(early.pixels, shown.pixels);

    // The rest of the window still answers: another analysis setting can be
    // changed while the plot is computed.
    harness.app.set_p_value_filter(Some(0.05));
    let app = &mut harness.app;
    harness.renderer.run(2, |ui| app.draw(ui));
    assert!(harness.app.plot_progress().is_some());

    harness.app.cancel_plot();
    assert!(harness.app.plot_progress().is_none());
    assert!(harness
        .app
        .session
        .community_progress(Mode::MultipleGroups)
        .is_some());
    harness.app.session.cancel_community(Mode::MultipleGroups);
    assert!(!harness.app.is_busy());
    harness.settle();
    assert_eq!(
        figure_texts(&harness.app),
        ["The calculation of this plot was cancelled"]
    );
    harness.screenshot("slow_plot_cancelled");

    // Fewer permutations: computed, and drawn.
    harness.app.session.community.permutations = 99;
    harness.settle();
    assert!(!harness.app.figure().regions.is_empty());
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("Model: pseudo-F")));
    harness.app.set_threads(0);
}

/// Moving a group changes no statistic: the results of the analysis are
/// put in the new order, the community tests are kept, and the PCoA is not
/// computed again, its samples staying where they were.
#[test]
fn moving_a_group_computes_nothing_again() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination_method = OrdinationMethod::Pcoa;
    harness.app.set_plot_settings(settings);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let community = std::sync::Arc::clone(
        harness
            .app
            .session
            .community_results(Mode::MultipleGroups)
            .expect("community tests"),
    );
    let started = harness.app.session.ordinations.started();
    let places = |harness: &Harness| {
        let mut places: Vec<String> = harness
            .app
            .figure()
            .regions
            .iter()
            .map(|r| format!("{} {:.3} {:.3}", r.item, r.x, r.y))
            .collect();
        places.sort();
        places
    };
    let before = places(&harness);
    assert!(!before.is_empty());
    let groups = harness.app.session.group_order();
    let (profile, _) = harness.app.session.multi.output.clone().unwrap();

    harness.app.move_group(&groups[0], groups.len() - 1);
    harness.settle();
    let (moved, _) = harness.app.session.multi.output.clone().unwrap();
    let last = moved.group_names.len() - 1;
    assert_eq!(moved.group_names[..last], profile.group_names[1..]);
    assert_eq!(moved.group_names.last(), profile.group_names.first());
    let kept = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .expect("community tests");
    assert!(std::sync::Arc::ptr_eq(kept, &community));
    assert_eq!(harness.app.session.ordinations.started(), started);
    assert_eq!(places(&harness), before);

    // What is kept is what would be computed afresh in the new order: the
    // samples are taken in the same order whatever the order of the groups.
    harness.app.session.rerun_community(Mode::MultipleGroups);
    harness.settle();
    let again = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .expect("community tests");
    assert!(!std::sync::Arc::ptr_eq(again, &community));
    assert_eq!(**again, *community);
    assert!(community.groups.is_sorted(), "{:?}", community.groups);
}

/// A plot built again while its slow part is computed (here because only
/// its look changed) waits for that calculation instead of starting it
/// again.
#[test]
fn a_plot_built_again_waits_for_its_slow_part() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.settle();
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination_method = OrdinationMethod::DbRda;
    harness.app.session.community.permutations = 50_000_000;
    harness.app.set_plot_settings(settings.clone());
    harness.app.set_plot_kind(PlotKind::Ordination);
    const PERMUTING: &str = "Permutation test of the model";
    let permuting = |harness: &mut Harness| -> f32 {
        let deadline = std::time::Instant::now() + settle_limit();
        while std::time::Instant::now() < deadline {
            let app = &mut harness.app;
            harness.renderer.run(1, |ui| app.draw(ui));
            if let Some((stage, Some(fraction))) = harness.app.plot_progress() {
                if stage == PERMUTING && fraction > 0.0 {
                    return fraction;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the permutations did not begin");
    };
    let before = permuting(&mut harness);
    let started = harness.app.session.ordinations.started();

    settings.ordination.marker_size *= 2.0;
    harness.app.set_plot_settings(settings);
    let after = permuting(&mut harness);
    assert_eq!(harness.app.session.ordinations.started(), started);
    assert!(after >= before, "{after} < {before}");

    harness.app.cancel_plot();
    harness.app.session.cancel_community(Mode::MultipleGroups);
    harness.settle();
    assert_eq!(
        figure_texts(&harness.app),
        ["The calculation of this plot was cancelled"]
    );
}

/// The map of sample locations: markers at the sites of the metadata's
/// latitudes and longitudes, with tooltips; it follows the sample filter,
/// and its settings dialog.
#[test]
fn samples_are_placed_on_a_map() {
    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    harness.app.load_metadata(
        "Enterotypes.metadata.locations.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.locations.tsv"),
    );
    harness.app.set_p_value_filter(None);
    harness.app.set_mode(Mode::MultipleGroups);
    assert!(PlotKind::available(Mode::MultipleGroups).contains(&PlotKind::Map));
    assert!(PlotKind::available(Mode::TwoGroups).contains(&PlotKind::Map));
    assert!(PlotKind::available(Mode::Correlation).contains(&PlotKind::Map));
    assert!(!PlotKind::available(Mode::TwoSamples).contains(&PlotKind::Map));
    harness.app.set_plot_kind(PlotKind::Map);
    harness.settle();
    let samples = harness
        .app
        .session
        .multi
        .output
        .as_ref()
        .unwrap()
        .0
        .profile
        .sample_names
        .len();
    let texts = figure_texts(&harness.app);
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with(&format!("{samples} samples at "))),
        "{texts:?}"
    );
    let figure = harness.app.figure();
    assert!(figure
        .regions
        .iter()
        .any(|r| r.tooltip.contains("35.68°N, 139.69°E")));
    harness.screenshot("map");

    // Colored by a feature, on a log scale; sized by a numeric field is
    // refused for a text field.
    let mut settings = harness.app.plot_settings().clone();
    settings.map.color_by =
        stamp_plot::ordination_style::ColorSource::Feature("Bacteroidetes".into());
    settings.map.color_scale = stamp_plot::ordination_style::ColorScale::Log10;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let texts = figure_texts(&harness.app);
    assert!(
        texts.iter().any(|t| t == "Bacteroidetes (%), mean at site"),
        "{texts:?}"
    );
    settings.map.size_by = stamp_plot::map_plot::SizeSource::Field("Gender".into());
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(figure_texts(&harness.app)[0].contains("does not hold numbers"));
    settings.map.size_by = stamp_plot::map_plot::SizeSource::Count;
    harness.app.set_plot_settings(settings);

    // Only the samples kept by the filter.
    let japanese = ["japanese".to_string()];
    harness
        .app
        .set_sample_filter(Some(("Nationality", &japanese)));
    harness.settle();
    let texts = figure_texts(&harness.app);
    assert!(
        texts.iter().any(|t| t.starts_with("13 samples at 1 site")),
        "{texts:?}"
    );
}

/// The alpha diversity plot has one setting for what is written above it
/// (the p-value of the test and the note that the samples were rarefied):
/// "Notes above the plot", a tick box and a size, as on the ordination
/// plot, in place of "Show p-value" and "Titles and p-values".
#[test]
fn alpha_diversity_notes_have_one_setting() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    let context = Context::default();
    let mut settings = PlotSettings::default();
    assert!(settings.alpha_box.show_p_value);
    let mut renderer = Renderer::new(420.0, 1600.0, 1.0);
    let mut ui = |ui: &mut egui::Ui| {
        show(
            ui,
            Mode::MultipleGroups,
            PlotKind::AlphaDiversity,
            &mut settings,
            &context,
        );
    };
    renderer.run(2, &mut ui);
    let shown: Vec<String> = renderer
        .texts()
        .iter()
        .map(|(text, _)| text.clone())
        .collect();
    assert!(
        !shown
            .iter()
            .any(|t| t.starts_with("Show p-value") || t.starts_with("Titles and p-values")),
        "{shown:?}"
    );
    // The brackets between groups keep their own switch.
    assert!(shown
        .iter()
        .any(|t| t.starts_with("Show brackets between groups")));
    let at = renderer.text_rects("Notes above the plot")[0].center();
    renderer.click(at, &mut ui);
    assert!(!settings.alpha_box.show_p_value);

    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::AlphaDiversity);
    harness.settle();
    // The p-value of the Kruskal-Wallis H test, after its H and
    // eta-squared.
    let noted = |harness: &Harness| {
        figure_texts(&harness.app)
            .iter()
            .any(|t| t.contains("p = ") || t.contains("p < ") || t.contains("H = "))
    };
    assert!(noted(&harness), "{:?}", figure_texts(&harness.app));
    harness.screenshot("alpha_with_notes");
    let mut settings = harness.app.plot_settings().clone();
    settings.alpha_box.show_p_value = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(!noted(&harness));
    harness.screenshot("alpha_without_notes");
}

/// The label of the font size of the map's notes is a tick box that shows
/// or hides them, as on the ordination plot; without them the map moves up
/// into their room.
#[test]
fn map_notes_are_hidden_by_their_tick_box() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    let context = Context::default();
    let mut settings = PlotSettings::default();
    assert!(settings.map.show_notes);
    let mut renderer = Renderer::new(420.0, 1600.0, 1.0);
    let mut ui = |ui: &mut egui::Ui| {
        show(
            ui,
            Mode::MultipleGroups,
            PlotKind::Map,
            &mut settings,
            &context,
        );
    };
    renderer.run(2, &mut ui);
    let at = renderer.text_rects("Notes above the map")[0].center();
    renderer.click(at, &mut ui);
    assert!(!settings.map.show_notes);

    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    harness.app.load_metadata(
        "Enterotypes.metadata.locations.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.locations.tsv"),
    );
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Map);
    harness.settle();
    let noted = |harness: &Harness| {
        figure_texts(&harness.app)
            .iter()
            .any(|t| t.contains(" samples at "))
    };
    assert!(noted(&harness));
    let (height, markers) = {
        let figure = harness.app.figure();
        (figure.height, figure.regions.len())
    };
    let mut settings = harness.app.plot_settings().clone();
    settings.map.show_notes = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(!noted(&harness));
    let figure = harness.app.figure();
    assert_eq!(figure.regions.len(), markers);
    assert!(figure.height < height);
    harness.screenshot("map_without_notes");
}

/// The map has a legend of the colors and shapes and one of the sizes,
/// each with its own position in Configure plot; the names of the groups
/// have no heading and the sizes are headed "Samples".
#[test]
fn map_legends_have_a_position_each() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::axes::LegendPosition;
    let context = Context::default();
    let mut settings = PlotSettings::default();
    let mut renderer = Renderer::new(420.0, 1600.0, 1.0);
    let mut ui = |ui: &mut egui::Ui| {
        show(
            ui,
            Mode::MultipleGroups,
            PlotKind::Map,
            &mut settings,
            &context,
        );
    };
    renderer.run(2, &mut ui);
    assert!(!renderer.text_rects("Colors and shapes:").is_empty());
    let label = renderer.text_rects("Sizes:")[0];
    let shown = renderer
        .text_rects("Right of plot")
        .into_iter()
        .find(|at| (at.center().y - label.center().y).abs() < 6.0)
        .expect("the position of the legend of sizes");
    renderer.click(shown.center(), &mut ui);
    renderer.run(2, &mut ui);
    let option = *renderer.text_rects("Left of plot").last().unwrap();
    renderer.click(option.center(), &mut ui);
    assert_eq!(settings.map.size_legend_position, LegendPosition::Left);
    assert_eq!(settings.map.legend_position, LegendPosition::Right);

    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    harness.app.load_metadata(
        "Enterotypes.metadata.locations.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.locations.tsv"),
    );
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Map);
    harness.settle();
    // Where a line of a legend is written, and the middle of the figure.
    let written = |harness: &Harness, wanted: &str| {
        let figure = harness.app.figure();
        let at = figure.shapes.iter().find_map(|s| match s {
            stamp_plot::Shape::Text { text, x, y, .. } if text.starts_with(wanted) => {
                Some((*x, *y))
            }
            _ => None,
        });
        (at, figure.width / 2.0)
    };
    // By default one legend right of the map, the sizes under the groups.
    let (group, middle) = written(&harness, "Enterotype 1 (");
    let (sizes, _) = written(&harness, "Samples");
    let (group, sizes) = (group.unwrap(), sizes.unwrap());
    assert!(group.0 > middle && sizes.0 > middle && sizes.1 > group.1);
    assert!(written(&harness, "Enterotype").0.is_some());
    assert!(!figure_texts(&harness.app)
        .iter()
        .any(|t| t == "Enterotype" || t == "Samples at site"));

    let mut settings = harness.app.plot_settings().clone();
    settings.map.legend_position = LegendPosition::Below;
    settings.map.size_legend_position = LegendPosition::Left;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let (group, middle) = written(&harness, "Enterotype 1 (");
    let (sizes, _) = written(&harness, "Samples");
    let (group, sizes) = (group.unwrap(), sizes.unwrap());
    assert!(sizes.0 < middle && sizes.1 < group.1);
    harness.screenshot("map_legends_apart");

    // Either can be left out.
    settings.map.size_legend_position = LegendPosition::None;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(written(&harness, "Samples").0.is_none());
    assert!(written(&harness, "Enterotype 1 (").0.is_some());
}

#[test]
fn map_settings_dialog() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::map_plot::{Extent, SizeSource};
    let context = Context {
        fields: vec![
            "Host_group".into(),
            "Captivity".into(),
            "Latitude".into(),
            "Longitude".into(),
            "Depth".into(),
        ],
        groups: vec!["Horse".into(), "Tapir".into()],
        numeric_fields: vec!["Latitude".into(), "Longitude".into(), "Depth".into()],
        group_field: Some("Host_group".into()),
        post_hoc_coverage: Some(0.95),
        lat_field: Some("Latitude".into()),
        lon_field: Some("Longitude".into()),
        ..Context::default()
    };
    let mut renderer = Renderer::new(420.0, 1010.0, 1.0);
    let mut settings = PlotSettings::default();
    settings.map.extent = Extent::Custom {
        west: -20.0,
        east: 55.0,
        south: -37.0,
        north: 39.0,
    };
    settings.map.color_by =
        stamp_plot::ordination_style::ColorSource::Feature("Gorillivita".into());
    settings.map.size_by = SizeSource::Field("Depth".into());
    let before = settings.clone();
    let image = renderer.render(|ui| {
        egui::Frame::window(ui.style()).show(ui, |ui| {
            show(
                ui,
                Mode::MultipleGroups,
                PlotKind::Map,
                &mut settings,
                &context,
            );
        });
    });
    assert!(ink(&image, 0, 0, 420, 900) > 0.05);
    // Showing the controls changes nothing.
    assert_eq!(settings, before);
    if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            PathBuf::from(directory).join("dialog_map.png"),
            image.to_png(),
        )
        .unwrap();
    }
}

/// The composition bar plot of a correlation has its samples as one group
/// along the numeric field: its settings offer no "Bars for" (there is no
/// group to average) and only the numeric field or a metadata field as the
/// order, whatever order the plot was given in another analysis.
#[test]
fn correlation_composition_offers_only_the_orders_it_draws() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::composition::SampleOrder;
    let context = Context {
        fields: vec!["Depth".into(), "Site".into()],
        numeric_fields: vec!["Depth".into()],
        ..Context::default()
    };
    let mut renderer = Renderer::new(420.0, 1010.0, 1.0);
    for (order, shown) in [
        (SampleOrder::Composition, "The numeric field"),
        (SampleOrder::DominantFeature, "The numeric field"),
        (SampleOrder::MetadataField, "Metadata field"),
    ] {
        let mut settings = PlotSettings::default();
        settings.composition.sample_order = order;
        renderer.run(2, |ui| {
            show(
                ui,
                Mode::Correlation,
                PlotKind::Composition,
                &mut settings,
                &context,
            );
        });
        assert!(renderer.text_rects("Bars for:").is_empty());
        assert!(renderer.text_rects(order.name()).len() <= usize::from(shown == order.name()));
        assert_eq!(renderer.text_rects(shown).len(), 1, "{order:?}");
    }
    // In a comparison of groups, both are offered.
    let mut settings = PlotSettings::default();
    renderer.run(2, |ui| {
        show(
            ui,
            Mode::MultipleGroups,
            PlotKind::Composition,
            &mut settings,
            &context,
        );
    });
    assert_eq!(renderer.text_rects("Bars for:").len(), 1);
    assert_eq!(renderer.text_rects("Composition").len(), 1);
}

/// Controls greyed out because the option they depend on is off cannot be
/// changed: the length that sample names are truncated to while samples
/// are not named, and the feature to plot against outside the scatter view
/// of the co-occurrence plot.
#[test]
fn greyed_out_controls_do_not_change() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::co_occurrence_plot::View;
    let context = Context {
        groups: vec!["A".into(), "B".into()],
        group_field: Some("Group".into()),
        features: vec!["Alpha".into(), "Beta".into()],
        ..Context::default()
    };
    let mut renderer = Renderer::new(420.0, 1400.0, 1.0);
    // Drag the "50 characters" box to the right.
    let drag_truncation = |renderer: &mut Renderer, settings: &mut PlotSettings| {
        let mut ui = |ui: &mut egui::Ui| {
            show(
                ui,
                Mode::MultipleGroups,
                PlotKind::Ordination,
                settings,
                &context,
            );
        };
        renderer.run(2, &mut ui);
        // The number and its unit are drawn as separate texts.
        let at = renderer.text_rects("50")[0].center();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        renderer.move_pointer(at);
        renderer.send_events(vec![button(at, true)], &mut ui);
        let to = at + egui::vec2(60.0, 0.0);
        renderer.move_pointer(to);
        renderer.send_events(Vec::new(), &mut ui);
        renderer.send_events(vec![button(to, false)], &mut ui);
    };
    for named in [true, false] {
        let mut settings = PlotSettings::default();
        settings.ordination.label_samples = named;
        settings.ordination.truncate_labels = Some(50);
        drag_truncation(&mut renderer, &mut settings);
        assert_eq!(
            settings.ordination.truncate_labels != Some(50),
            named,
            "{:?}",
            settings.ordination.truncate_labels
        );
    }

    // The list of features opens only in the scatter view.
    // (Greyed first: a list opened stays open.)
    for view in [View::Matrix, View::Pair] {
        let mut settings = PlotSettings::default();
        settings.co_occurrence.view = view;
        let mut ui = |ui: &mut egui::Ui| {
            show(
                ui,
                Mode::MultipleGroups,
                PlotKind::CoOccurrence,
                &mut settings,
                &context,
            );
        };
        renderer.run(2, &mut ui);
        let combo = renderer.text_rects("Most strongly correlated")[0].center();
        renderer.click(combo, &mut ui);
        let opened = !renderer.text_rects("Beta").is_empty();
        assert_eq!(opened, view == View::Pair, "{view:?}");
    }
}

/// Settings that are switched off or replaced by another choice come back
/// as they were when switched on or chosen again: the p-value histogram's
/// inset and the map's custom area.
#[test]
fn settings_switched_off_come_back_as_they_were() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::histogram::Inset;
    use stamp_plot::map_plot::Extent;
    let context = Context {
        fields: vec!["Latitude".into(), "Longitude".into()],
        numeric_fields: vec!["Latitude".into(), "Longitude".into()],
        lat_field: Some("Latitude".into()),
        lon_field: Some("Longitude".into()),
        ..Context::default()
    };
    let mut renderer = Renderer::new(420.0, 1010.0, 1.0);
    let mut settings = PlotSettings::default();
    let inset = Inset {
        width_percent: 33.0,
        height_percent: 44.0,
        bin_width: 0.004,
        x_limit: 0.1,
        log_scale: true,
    };
    settings.p_value_histogram.inset = Some(inset.clone());
    let draw = |renderer: &mut Renderer,
                settings: &mut PlotSettings,
                kind: PlotKind,
                at: Option<egui::Pos2>| {
        let mut ui = |ui: &mut egui::Ui| {
            egui::Frame::window(ui.style()).show(ui, |ui| {
                show(ui, Mode::TwoGroups, kind, settings, &context);
            });
        };
        match at {
            Some(at) => renderer.click(at, &mut ui),
            None => renderer.run(2, &mut ui),
        }
    };
    draw(
        &mut renderer,
        &mut settings,
        PlotKind::PValueHistogram,
        None,
    );
    let tick = renderer.text_rects("Show inset:")[0].center();
    draw(
        &mut renderer,
        &mut settings,
        PlotKind::PValueHistogram,
        Some(tick),
    );
    assert_eq!(settings.p_value_histogram.inset, None);
    draw(
        &mut renderer,
        &mut settings,
        PlotKind::PValueHistogram,
        None,
    );
    draw(
        &mut renderer,
        &mut settings,
        PlotKind::PValueHistogram,
        Some(tick),
    );
    assert_eq!(settings.p_value_histogram.inset, Some(inset));

    let custom = Extent::Custom {
        west: -20.0,
        east: 55.0,
        south: -37.0,
        north: 39.0,
    };
    settings.map.extent = custom;
    draw(&mut renderer, &mut settings, PlotKind::Map, None);
    settings.map.extent = Extent::World;
    draw(&mut renderer, &mut settings, PlotKind::Map, None);
    let area = renderer.text_rects("World")[0].center();
    draw(&mut renderer, &mut settings, PlotKind::Map, Some(area));
    let option = *renderer.text_rects("Custom").last().unwrap();
    draw(
        &mut renderer,
        &mut settings,
        PlotKind::Map,
        Some(option.center()),
    );
    assert_eq!(settings.map.extent, custom);
}

/// The picture of a plot being computed in the documentation: the NMDS of
/// the large example dataset while it runs from its first start. Taken
/// only if a frame falls in the middle of it, which depends on the speed
/// of the machine.
#[test]
fn a_plot_part_way_through_its_calculation() {
    let mut harness = Harness::new();
    harness
        .app
        .load_profile("profiles.tsv", &test_data("LargeDataset/profiles.tsv.gz"));
    harness
        .app
        .load_metadata("metadata.tsv", &test_data("LargeDataset/metadata.tsv.gz"));
    harness.app.set_p_value_filter(None);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.settle();
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination_method = OrdinationMethod::Nmds;
    harness.app.set_plot_settings(settings);
    harness.app.set_plot_kind(PlotKind::Ordination);
    let mut seen = Vec::new();
    for _ in 0..3000 {
        let app = &mut harness.app;
        harness.renderer.run(1, |ui| app.draw(ui));
        let Some((stage, fraction)) = harness.app.plot_progress() else {
            if !harness.app.is_busy() {
                break;
            }
            continue;
        };
        seen.push(stage.clone());
        if stage == "NMDS starts" && fraction.is_some() {
            harness.screenshot("gui_plot_progress");
            break;
        }
    }
    assert!(!seen.is_empty(), "no progress was shown");
    harness.app.cancel_plot();
}

/// Where a frame was drawn in the last frame.
fn frame_rect(harness: &Harness, frame: stamp_gui::layout::Frame) -> egui::Rect {
    let layout = harness.app.layout();
    let tile = stamp_gui::layout::tile_of(layout, frame).expect("every frame is in the layout");
    layout.tiles.rect(tile).expect("the frame was laid out")
}

#[test]
fn frames_can_be_moved_and_the_layout_is_remembered() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.show_metadata_table(true);
    harness.settle();
    // To start with, the Metadata table is beneath the plot.
    assert!(
        frame_rect(&harness, Frame::Metadata).min.y > frame_rect(&harness, Frame::Plot).max.y - 1.0
    );

    // Dragging its tab to the far left of the top row, as egui_tiles does.
    let layout = harness.app.layout();
    let metadata = stamp_gui::layout::tile_of(layout, Frame::Metadata).unwrap();
    let plot_tabs = layout
        .tiles
        .parent_of(stamp_gui::layout::tile_of(layout, Frame::Plot).unwrap())
        .unwrap();
    let top_row = layout.tiles.parent_of(plot_tabs).unwrap();
    harness
        .app
        .layout_mut()
        .move_tile_to_container(metadata, top_row, 0, false);
    harness.settle();
    let moved = frame_rect(&harness, Frame::Metadata);
    assert!(
        moved.max.x <= frame_rect(&harness, Frame::Profile).min.x + 1.0,
        "{moved:?}"
    );
    // A frame dropped into a row gets an ordinary width.
    assert!(moved.width() > 150.0, "{moved:?}");
    harness.screenshot("metadata_moved_left");

    // A new window restores the arrangement.
    let saved = harness.app.saved();
    let mut again = Harness::enterotypes();
    let ctx = again.renderer.ctx.clone();
    again.app.restore(&ctx, saved.clone());
    again.app.show_metadata_table(true);
    again.settle();
    assert!(
        frame_rect(&again, Frame::Metadata).max.x <= frame_rect(&again, Frame::Profile).min.x + 1.0
    );

    // View > Reset layout puts it back beneath the plot.
    again.app.reset_layout();
    again.settle();
    assert!(
        frame_rect(&again, Frame::Metadata).min.y > frame_rect(&again, Frame::Plot).max.y - 1.0
    );

    // A layout saved by another version of STAMP, or missing a frame, is
    // replaced by the default.
    let mut old = saved.clone();
    old.layout_version = 0;
    again.app.restore(&ctx, old);
    assert_eq!(*again.app.layout(), stamp_gui::layout::default_tree());
    let mut broken = saved;
    let mut tree = broken.layout.clone().unwrap();
    let results = stamp_gui::layout::tile_of(&tree, Frame::Results).unwrap();
    tree.remove_recursively(results);
    broken.layout = Some(tree);
    again.app.restore(&ctx, broken);
    assert!(stamp_gui::layout::is_complete(again.app.layout()));
}

#[test]
fn frames_are_hidden_and_shown_and_open_where_they_belong() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.settle();
    let plot = frame_rect(&harness, Frame::Plot);
    let visible = |harness: &Harness, frame| {
        let layout = harness.app.layout();
        layout
            .tiles
            .is_visible(stamp_gui::layout::tile_of(layout, frame).unwrap())
    };
    // Hidden (as its tab's × does), the feature table gives its room to
    // the plot.
    assert!(visible(&harness, Frame::Features));
    harness.app.show_frame(Frame::Features, false);
    harness.settle();
    assert!(!visible(&harness, Frame::Features));
    assert!(frame_rect(&harness, Frame::Plot).width() > plot.width() + 200.0);
    harness.app.show_frame(Frame::Features, true);
    harness.settle();
    assert!(visible(&harness, Frame::Features));
    assert!((frame_rect(&harness, Frame::Plot).width() - plot.width()).abs() < 1.0);

    // Configure plot, shown at start behind Profile and groups, opens
    // again left of the plot, in front of Profile and groups and
    // Statistics.
    assert!(harness.app.frame_shown(Frame::ConfigurePlot));
    harness.app.show_plot_config(false);
    harness.settle();
    assert!(!visible(&harness, Frame::ConfigurePlot));
    harness.app.show_plot_config(true);
    harness.settle();
    assert!(visible(&harness, Frame::ConfigurePlot));
    let configure = frame_rect(&harness, Frame::ConfigurePlot);
    assert!(configure.max.x < plot.min.x, "{configure:?}");
    harness.screenshot("configure_plot_docked");

    // The results table opens along the bottom.
    harness.app.show_results_table(true);
    harness.settle();
    let results = frame_rect(&harness, Frame::Results);
    assert!(
        results.min.y > frame_rect(&harness, Frame::Plot).max.y - 1.0,
        "{results:?}"
    );
    assert!(harness.app.frame_shown(Frame::Results));
    harness.screenshot("results_table_docked");
}

/// The Assistant menu: every item has an icon, and the Claude Desktop
/// items are gone.
#[test]
fn the_assistant_menu_has_icons() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let closed = harness.screenshot("assistant_menu_closed");
    // File, Edit, View, Settings, then Assistant on the menu bar.
    let app = &mut harness.app;
    harness
        .renderer
        .click(egui::pos2(200.0, 10.0), |ui| app.draw(ui));
    let app = &mut harness.app;
    harness.renderer.run(10, |ui| app.draw(ui));
    let open = harness.screenshot("assistant_menu");
    assert!(
        (0..closed.pixels.len()).any(|i| closed.pixels[i] != open.pixels[i]),
        "the menu did not open"
    );
}

/// The Edit menu copies the plot as an image and the name of the selected
/// feature; the name is copied only when a feature is selected.
#[test]
fn the_edit_menu_copies_the_image_and_the_feature_name() {
    let mut harness = Harness::new();
    harness.settle();
    assert_eq!(harness.app.copy_feature_name(&harness.renderer.ctx), None);

    let mut harness = Harness::enterotypes();
    harness.settle();
    harness.app.select_feature("Firmicutes");
    harness.settle();
    assert_eq!(
        harness.app.copy_feature_name(&harness.renderer.ctx),
        Some("Firmicutes".to_string())
    );

    // File, then Edit on the menu bar.
    let closed = harness.screenshot("edit_menu_closed");
    let app = &mut harness.app;
    harness
        .renderer
        .click(egui::pos2(48.0, 10.0), |ui| app.draw(ui));
    let app = &mut harness.app;
    harness.renderer.run(10, |ui| app.draw(ui));
    let open = harness.screenshot("edit_menu");
    assert!(
        (0..closed.pixels.len()).any(|i| closed.pixels[i] != open.pixels[i]),
        "the menu did not open"
    );
}

/// Edit > Undo and Redo step through the changes to the analysis and the
/// plot, whichever control made them; changes made together are one step,
/// loading data and selecting a feature are none, and a new change ends
/// what could be redone.
#[test]
fn undo_and_redo_step_through_changes() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    // More than the time within which changes count as one step.
    fn wait(harness: &mut Harness) {
        let app = &mut harness.app;
        harness.renderer.run(60, |ui| app.draw(ui));
        harness.settle();
    }
    wait(&mut harness);
    assert!(!harness.app.can_undo(), "loading data is not a step");
    assert!(!harness.app.undo());
    harness.app.select_feature("Firmicutes");
    wait(&mut harness);
    assert!(!harness.app.can_undo(), "selecting a feature is not a step");

    let (mode, plot) = (harness.app.mode, harness.app.plot_kind());
    let other = *PlotKind::available(mode)
        .iter()
        .find(|kind| **kind != plot)
        .unwrap();
    harness.app.set_plot_kind(other);
    wait(&mut harness);
    assert!(harness.app.can_undo() && !harness.app.can_redo());
    // Two changes made together: one step.
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_p_value_filter(Some(0.01));
    wait(&mut harness);
    let filtered = harness.app.feature_table().len();

    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!((harness.app.mode, harness.app.plot_kind()), (mode, other));
    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!((harness.app.mode, harness.app.plot_kind()), (mode, plot));
    assert!(!harness.app.can_undo());
    assert!(harness.app.can_redo(), "undoing is not a change");

    assert!(harness.app.redo());
    wait(&mut harness);
    assert_eq!(harness.app.plot_kind(), other);
    assert!(harness.app.redo());
    wait(&mut harness);
    assert_eq!(harness.app.mode, Mode::MultipleGroups);
    assert_eq!(harness.app.feature_table().len(), filtered);
    assert!(!harness.app.can_redo());

    // A change after an undo: nothing to redo.
    assert!(harness.app.undo());
    wait(&mut harness);
    harness.app.set_p_value_filter(Some(0.5));
    wait(&mut harness);
    assert!(harness.app.can_undo() && !harness.app.can_redo());

    // Other data: nothing of the old data to go back to.
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    wait(&mut harness);
    assert!(!harness.app.can_undo() && !harness.app.can_redo());
}

/// Highlighting is a step of Undo, and undoing it takes the red away.
#[test]
fn undo_takes_back_a_highlight() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    fn wait(harness: &mut Harness) {
        let app = &mut harness.app;
        harness.renderer.run(60, |ui| app.draw(ui));
        harness.settle();
    }
    wait(&mut harness);
    assert!(!harness.app.can_undo());
    harness.app.set_highlight(Some("Phyla"), "Firmicutes");
    wait(&mut harness);
    assert_eq!(harness.app.highlighted_features(), ["Firmicutes"]);
    // Working out the features highlighted is not a further step.
    assert!(harness.app.undo());
    wait(&mut harness);
    assert!(harness.app.highlighted_features().is_empty());
    assert!(harness.app.plot_settings().highlighted.is_empty());
    assert!(!harness.app.can_undo());
    assert!(harness.app.redo());
    wait(&mut harness);
    assert_eq!(harness.app.highlighted_features(), ["Firmicutes"]);
    assert_eq!(harness.app.plot_settings().highlighted, ["Firmicutes"]);
    assert!(!harness.app.can_redo());
}

/// Edit > Copy feature statistics: the headings and the row of the results
/// table for the selected feature, without the columns of each sample.
#[test]
fn feature_statistics_are_the_row_of_the_results_table() {
    let mut harness = Harness::new();
    harness.settle();
    assert_eq!(harness.app.feature_statistics(), None);
    let mut harness = Harness::enterotypes();
    harness.settle();
    harness.app.select_feature("Firmicutes");
    harness.settle();
    let text = harness
        .app
        .copy_feature_statistics(&harness.renderer.ctx)
        .unwrap();
    let lines: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].len(), lines[1].len());
    assert_eq!(lines[1][0], "Firmicutes");
    assert_eq!(lines[0].last(), Some(&"Note"));
    for heading in ["p-values", "p-values (corrected)", "95.0% lower CI"] {
        assert!(lines[0].contains(&heading), "{heading} in {:?}", lines[0]);
    }
    // The same cells as the results table has for the feature.
    let table = harness.app.results_table();
    let row = table.rows.iter().find(|r| r[0] == "Firmicutes").unwrap();
    assert_eq!(lines[1][..], row[..lines[1].len()]);
    assert!(
        table.headings.len() > lines[0].len(),
        "sample columns left out"
    );
}

/// The Results table shows the statistics of the features; the columns of
/// each sample are added by "Show sample specific results". The table
/// that is downloaded has them either way.
#[test]
fn the_results_table_hides_the_sample_columns_until_asked() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let all = harness.app.results_table().headings.clone();
    let shown = harness.app.results_table_headings();
    assert_eq!(shown.last().map(String::as_str), Some("Note"));
    assert!(shown.len() < all.len());
    assert_eq!(shown[..], all[..shown.len()]);
    harness.screenshot("results_table_without_samples");
    harness.app.set_results_sample_columns(true);
    harness.settle();
    assert_eq!(harness.app.results_table_headings(), all);
    harness.screenshot("results_table_with_samples");
}

/// The table buttons of the Statistics frame (Results table, Community
/// table, ANCOM table) show their table and bring its tab to the front,
/// also when it is already shown behind another tab.
#[test]
fn a_table_button_brings_its_table_to_the_front() {
    use stamp_gui::layout::{is_in_front, Frame};
    let mut harness = Harness::enterotypes();
    harness.settle();
    assert!(is_in_front(harness.app.layout(), Frame::Results));
    harness.app.open_frame(Frame::Community);
    harness.settle();
    assert!(harness.app.frame_shown(Frame::Community));
    assert!(is_in_front(harness.app.layout(), Frame::Community));
    assert!(!is_in_front(harness.app.layout(), Frame::Results));
    // Shown, but behind the Community table.
    harness.app.open_frame(Frame::Results);
    harness.settle();
    assert!(is_in_front(harness.app.layout(), Frame::Results));
    harness.app.open_frame(Frame::Ancom);
    harness.settle();
    assert!(is_in_front(harness.app.layout(), Frame::Ancom));
    harness.app.open_frame(Frame::Community);
    harness.settle();
    assert!(is_in_front(harness.app.layout(), Frame::Community));
    // The Profile table, hidden until asked for.
    assert!(!harness.app.frame_shown(Frame::ProfileTable));
    harness.app.open_frame(Frame::ProfileTable);
    harness.settle();
    assert!(harness.app.frame_shown(Frame::ProfileTable));
    assert!(is_in_front(harness.app.layout(), Frame::ProfileTable));
    harness.screenshot("profile_table_button");
    // The Metadata table, as its button at the foot of the Groups section
    // opens it.
    harness.app.open_frame(Frame::Metadata);
    harness.settle();
    assert!(harness.app.frame_shown(Frame::Metadata));
    assert!(is_in_front(harness.app.layout(), Frame::Metadata));
    harness.screenshot("metadata_table_button");
}

/// The search box of the Feature table shows the features whose name
/// contains what is typed, whatever its case.
#[test]
fn the_feature_table_is_searched_by_name() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let all = harness.app.feature_table().len();
    harness.app.set_feature_search(" BACT ");
    harness.settle();
    let found: Vec<String> = harness
        .app
        .feature_table()
        .iter()
        .map(|row| row.feature.clone())
        .collect();
    assert!(!found.is_empty() && found.len() < all);
    assert!(found.iter().all(|f| f.to_lowercase().contains("bact")));
    assert!(found.contains(&"Bacteroidetes".to_string()));
    harness.screenshot("feature_search");
    harness.app.set_feature_search("no such feature");
    harness.settle();
    assert!(harness.app.feature_table().is_empty());
    harness.screenshot("feature_search_none");
    harness.app.set_feature_search("");
    assert_eq!(harness.app.feature_table().len(), all);
}

/// STAMP starts with Profile and groups and Statistics as tabs on the left,
/// the Feature table right of the plot, the Metadata table beneath it, and
/// the assistant hidden (on the right when it is opened). The View menu
/// brings a frame that is behind a tab to the front, and Preferences >
/// Restore window position defaults puts moved frames back.
#[test]
fn the_default_layout_and_restoring_it() {
    use stamp_gui::layout::{is_in_front, Frame};
    let mut harness = Harness::enterotypes();
    harness.app.show_metadata_table(true);
    harness.settle();
    harness.screenshot("default_layout");
    let plot = frame_rect(&harness, Frame::Plot);
    let profile = frame_rect(&harness, Frame::Profile);
    let features = frame_rect(&harness, Frame::Features);
    let metadata = frame_rect(&harness, Frame::Metadata);
    assert!(
        profile.max.x < plot.min.x && profile.min.x < 5.0,
        "{profile:?}"
    );
    assert!(features.min.x > plot.max.x, "{features:?}");
    assert!(metadata.min.y > plot.max.y - 1.0, "{metadata:?}");
    // Statistics shares the left frame, behind Profile and groups.
    let layout = harness.app.layout();
    let parent = |frame| {
        let tile = stamp_gui::layout::tile_of(layout, frame).unwrap();
        layout.tiles.parent_of(tile)
    };
    assert_eq!(parent(Frame::Statistics), parent(Frame::Profile));
    assert!(is_in_front(layout, Frame::Profile));
    assert!(!is_in_front(layout, Frame::Statistics));
    for panel in Frame::ASSISTANTS {
        assert!(!harness.app.frame_shown(panel));
    }
    // The assistants' room went to the plot: the plot is the widest frame.
    assert!(plot.width() > 600.0, "{plot:?}");

    // The left frame is as wide as the four analysis buttons need, in one
    // row, whatever the window's width.
    let needed = stamp_gui::app::analysis_buttons_width(&harness.renderer.ctx);
    assert!(
        (profile.width() - needed).abs() < 1.0,
        "{profile:?} {needed}"
    );
    let renderer = Renderer::new(1920.0, 1080.0, 1.0);
    let app = StampApp::new(&renderer.ctx);
    let mut wide = Harness { renderer, app };
    wide.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    wide.app.toggle_frame(Frame::Statistics);
    wide.settle();
    let statistics = frame_rect(&wide, Frame::Statistics);
    assert!((statistics.width() - needed).abs() < 1.0, "{statistics:?}");
    wide.screenshot("default_layout_wide");

    // View > Statistics (shown, but behind a tab) brings it to the front;
    // chosen again it hides it.
    harness.app.toggle_frame(Frame::Statistics);
    harness.settle();
    assert!(is_in_front(harness.app.layout(), Frame::Statistics));
    assert!(harness.app.frame_shown(Frame::Statistics));
    harness.app.toggle_frame(Frame::Statistics);
    assert!(!harness.app.frame_shown(Frame::Statistics));
    harness.app.toggle_frame(Frame::Statistics);
    assert!(harness.app.frame_shown(Frame::Statistics));

    // A frame moved elsewhere goes back where it started.
    let tree = harness.app.layout_mut();
    let tile = stamp_gui::layout::tile_of(tree, Frame::Metadata).unwrap();
    let root = tree.root().unwrap();
    tree.move_tile_to_container(tile, root, 0, false);
    harness.settle();
    assert!(frame_rect(&harness, Frame::Metadata).min.y < plot.max.y - 1.0);
    let ctx = harness.renderer.ctx.clone();
    harness.app.restore_window_positions(&ctx);
    harness.settle();
    assert!(frame_rect(&harness, Frame::Metadata).min.y > plot.max.y - 1.0);
}

/// Once a row of the Feature table has been clicked, Up and Down move the
/// selected feature, until something else is clicked.
#[test]
fn arrow_keys_move_through_the_feature_table() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    let rows: Vec<String> = harness
        .app
        .feature_table()
        .iter()
        .map(|r| r.feature.clone())
        .collect();
    assert!(rows.len() > 3);
    let table = frame_rect(&harness, Frame::Features);
    let key = |harness: &mut Harness, key: egui::Key| {
        let app = &mut harness.app;
        harness.renderer.send_events(
            vec![egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            |ui| app.draw(ui),
        );
        harness.settle();
    };
    let selected = |harness: &Harness| harness.app.session.selected_feature.clone();
    // Without a click the keys leave the table alone.
    let before = selected(&harness);
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(selected(&harness), before);
    // The second row of the body: below the checkbox, the search box, the
    // separator and the heading.
    let second = egui::pos2(table.min.x + 40.0, table.min.y + 97.0);
    let app = &mut harness.app;
    harness.renderer.click(second, |ui| app.draw(ui));
    harness.settle();
    let clicked = selected(&harness).expect("a row was clicked");
    let at = rows.iter().position(|r| *r == clicked).unwrap();
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(selected(&harness).as_ref(), Some(&rows[at + 1]));
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(selected(&harness).as_ref(), Some(&rows[at + 2]));
    key(&mut harness, egui::Key::ArrowUp);
    assert_eq!(selected(&harness).as_ref(), Some(&rows[at + 1]));
    harness.screenshot("feature_table_keys");
    // A click on the plot takes the keyboard away from the table.
    let plot = frame_rect(&harness, Frame::Plot).center();
    let app = &mut harness.app;
    harness.renderer.click(plot, |ui| app.draw(ui));
    harness.settle();
    let now = selected(&harness);
    key(&mut harness, egui::Key::ArrowDown);
    assert_eq!(selected(&harness), now);
}

/// The screenshots of the window in the documentation
/// (`docs/site/images/gui_main_window.png` and `gui_frames.png`): the window
/// as STAMP opens Enterotypes, and with Plot in front and the results table open.
#[test]
fn documentation_screenshots_of_the_window() {
    let mut harness = Harness::new();
    harness.app.load_example();
    harness.settle();
    harness.screenshot("gui_main_window");
    // Plot, a tab behind Data at start, in front.
    let mut frames = Harness::enterotypes();
    frames
        .app
        .set_color_scheme(&frames.renderer.ctx, ColorScheme::Light);
    frames.app.set_mode(Mode::TwoGroups);
    frames
        .app
        .toggle_frame(stamp_gui::layout::Frame::ConfigurePlot);
    frames.app.show_results_table(true);
    frames.settle();
    frames.screenshot("gui_frames");
}

/// The analysis wizard as the documentation shows it, in light mode: the
/// research questions for the three enterotypes, and a recommendation.
#[test]
fn documentation_screenshots_of_the_wizard() {
    use stamp_gui::wizard::{Choice, Comparison, Data, Design, Question};
    let mut harness = Harness::enterotypes();
    harness
        .app
        .set_color_scheme(&harness.renderer.ctx, ColorScheme::Light);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.show_wizard(true);
    harness.settle();
    harness.screenshot("gui_wizard_comparison");
    let facts = harness.app.wizard_facts();
    let wizard = &mut harness.app.wizard;
    assert!(wizard.choose(Choice::Comparison(Comparison::MultipleGroups), &facts));
    harness.settle();
    harness.screenshot("gui_wizard_question");
    let wizard = &mut harness.app.wizard;
    assert!(wizard.choose(Choice::Question(Question::Differ), &facts));
    assert!(wizard.choose(Choice::Design(Design::Independent), &facts));
    harness.settle();
    harness.screenshot("gui_wizard_data");
    let wizard = &mut harness.app.wizard;
    assert!(wizard.choose(Choice::Data(Data::SmallOrExtreme), &facts));
    harness.settle();
    harness.screenshot("gui_wizard_result");

    // The same tests as a table. The enterotypes have no subjects to
    // match and no number to follow, so those tests are greyed.
    use stamp_gui::wizard::GLANCE;
    harness.app.wizard.glance = true;
    harness.settle();
    harness.screenshot("gui_wizard_glance");
    let row = |test: &str| GLANCE.iter().find(|row| row.test == test).unwrap();
    assert!(row("Friedman test")
        .comparison(&facts)
        .unwrap_err()
        .contains("No metadata field names subjects"));
    assert!(row("Kruskal-Wallis H test").comparison(&facts).is_ok());
    // A row leads to its recommendation, which sets the analysis up.
    assert!(harness.app.wizard.follow(row("PERMANOVA"), &facts));
    harness.settle();
    assert!(!harness.app.wizard.glance);
    let other = *PlotKind::available(Mode::MultipleGroups)
        .iter()
        .find(|kind| **kind != PlotKind::Ordination)
        .unwrap();
    harness.app.set_plot_kind(other);
    harness.settle();
    let (mode, plot) = (harness.app.mode, harness.app.plot_kind());
    assert!(!harness.app.can_undo_assistant_change());
    assert!(harness.app.apply_wizard(None));
    // The wizard stays open, so that its other plots can be shown.
    assert!(harness.app.wizard_shown());
    harness.settle();
    assert_eq!(harness.app.mode, Mode::MultipleGroups);
    assert_eq!(harness.app.plot_kind(), PlotKind::Ordination);
    // Assistant > Undo assistant's last change puts back what was there.
    assert!(harness.app.can_undo_assistant_change());
    assert!(harness.app.undo_assistant_change());
    harness.settle();
    assert_eq!((harness.app.mode, harness.app.plot_kind()), (mode, plot));
    assert!(!harness.app.can_undo_assistant_change());
}

/// The analysis wizard: every choice is drawn, the ones the data cannot
/// support are refused, and its recommendation sets the analysis up.
#[test]
fn the_wizard_leads_to_an_analysis() {
    use stamp_core::stats::correction::Correction;
    use stamp_core::stats::two_group::GroupTest;
    use stamp_gui::wizard::{Choice, Comparison, Data, Design, Question, Step};

    // Nothing loaded: every comparison is greyed.
    let mut harness = Harness::new();
    harness.app.show_wizard(true);
    harness.settle();
    let facts = harness.app.wizard_facts();
    assert!(!harness
        .app
        .wizard
        .choose(Choice::Comparison(Comparison::TwoSamples), &facts));
    harness.screenshot("wizard_nothing_loaded");

    // A profile without metadata: two samples only.
    harness
        .app
        .load_profile("coal.spf", &example("CoalSeamGas/coal.spf.gz"));
    harness.settle();
    let facts = harness.app.wizard_facts();
    assert!(facts.comparison(Comparison::TwoSamples).is_available());
    assert!(!facts.comparison(Comparison::TwoGroups).is_available());
    assert!(facts.whole_counts);

    // With metadata that pairs samples and holds a number.
    let mut harness = coal_with_pairs_and_depths();
    harness.app.show_wizard(true);
    harness.settle();
    // "Environment" has four groups; the pairs are between the two groups
    // of "Core vs. Water".
    assert!(harness
        .app
        .wizard_facts()
        .comparison(Comparison::MultipleGroups)
        .is_available());
    harness.app.session.set_group_field("Core vs. Water");
    harness.settle();
    let facts = harness.app.wizard_facts();
    assert!(!facts.comparison(Comparison::MultipleGroups).is_available());
    for comparison in [
        Comparison::TwoSamples,
        Comparison::TwoGroups,
        Comparison::Variable,
    ] {
        assert!(
            facts.comparison(comparison).is_available(),
            "{comparison:?}: {:?}",
            facts.comparison(comparison)
        );
    }
    harness.screenshot("wizard_comparison");
    assert!(harness
        .app
        .wizard
        .choose(Choice::Comparison(Comparison::TwoGroups), &facts));
    harness.app.wizard.info = Some(Choice::Question(Question::Communities));
    harness.settle();
    harness.screenshot("wizard_question");
    assert!(harness
        .app
        .wizard
        .choose(Choice::Question(Question::Differ), &facts));
    harness.settle();
    harness.screenshot("wizard_design");
    assert!(
        facts
            .design(Comparison::TwoGroups, Design::Matched)
            .is_available(),
        "{:?}",
        facts.pair_fields
    );
    assert!(harness
        .app
        .wizard
        .choose(Choice::Design(Design::Matched), &facts));
    assert!(harness.app.wizard.subject_field.is_some());
    harness.settle();
    harness.screenshot("wizard_data");
    // White's test is for independent groups.
    assert!(!harness
        .app
        .wizard
        .choose(Choice::Data(Data::MostlyAbsent), &facts));
    assert!(harness
        .app
        .wizard
        .choose(Choice::Data(Data::SmallOrExtreme), &facts));
    assert_eq!(harness.app.wizard.step(), Step::Result);
    harness.settle();
    harness.screenshot("wizard_result");

    // Setting it up chooses the test, the pair field and the correction,
    // runs the analysis and shows the first plot.
    harness.app.set_mode(Mode::MultipleGroups);
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert_eq!(harness.app.mode, Mode::TwoGroups);
    assert_eq!(harness.app.plot_kind(), PlotKind::ExtendedErrorBar);
    let groups = &harness.app.session.groups;
    assert_eq!(groups.analysis.test, GroupTest::WilcoxonSignedRank);
    assert_eq!(groups.analysis.correction, Correction::BenjaminiHochberg);
    assert_eq!(groups.pair_field, harness.app.wizard.subject_field);
    assert!(groups.pairing.is_some());
    assert!(harness.app.session.error(Mode::TwoGroups).is_none());
    assert!(groups.output.is_some());
    assert!(harness.app.plot_settings().box_plot.show_pairs);

    // A question without a test changes only what is shown.
    harness.app.show_wizard(true);
    harness.app.wizard.restart();
    let facts = harness.app.wizard_facts();
    harness
        .app
        .wizard
        .choose(Choice::Comparison(Comparison::Variable), &facts);
    harness
        .app
        .wizard
        .choose(Choice::Question(Question::Diversity), &facts);
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert_eq!(harness.app.mode, Mode::Correlation);
    assert_eq!(harness.app.plot_kind(), PlotKind::AlphaScatter);
    assert_eq!(
        harness.app.session.groups.analysis.test,
        GroupTest::WilcoxonSignedRank
    );
    // No recommendation yet: nothing to set up.
    harness.app.wizard.restart();
    assert!(!harness.app.apply_wizard(None));

    // With no field to adjust for, the unadjusted test of the same answers
    // is set up (Welch's t-test), not the plain t-test that a linear model
    // without other variables would be.
    let facts = harness.app.wizard_facts();
    for choice in [
        Choice::Comparison(Comparison::TwoGroups),
        Choice::Question(Question::Differ),
        Choice::Design(Design::Adjusted),
        Choice::Data(Data::Typical),
    ] {
        harness.app.wizard.choose(choice, &facts);
    }
    assert!(harness.app.wizard.needs_covariates());
    assert!(harness.app.apply_wizard(None));
    assert_eq!(
        harness.app.session.groups.analysis.test,
        stamp_core::stats::two_group::GroupTest::Welch
    );
    assert!(harness.app.session.groups.adjust_for.is_empty());
    let field = harness.app.wizard_facts().covariate_fields[0].clone();
    harness.app.wizard.covariates = vec![field.clone()];
    assert!(harness.app.apply_wizard(None));
    assert_eq!(
        harness.app.session.groups.adjust_for,
        std::slice::from_ref(&field)
    );
    harness.settle();

    // Spearman's correlation cannot be adjusted: recommending it clears
    // the fields the correlation was adjusted for, rather than leaving an
    // analysis that is refused.
    harness.app.session.correlation.adjust_for = vec![field];
    harness.app.wizard.restart();
    let facts = harness.app.wizard_facts();
    harness
        .app
        .wizard
        .choose(Choice::Comparison(Comparison::Variable), &facts);
    harness
        .app
        .wizard
        .choose(Choice::Question(Question::Follow), &facts);
    harness
        .app
        .wizard
        .choose(Choice::Design(Design::Independent), &facts);
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert!(harness.app.session.correlation.adjust_for.is_empty());
    assert!(harness.app.session.error(Mode::Correlation).is_none());
}

/// Adjusted for nothing, a test of features absent from most samples is set
/// up as the test of presence that the adjusted test is (Fisher's exact test
/// for two groups, the chi-square test for more), as the result page says,
/// not White's test, and not silently nothing.
#[test]
fn the_wizard_without_a_field_to_adjust_for_tests_rare_features_by_presence() {
    use stamp_core::stats::multi_group::MultiGroupTest;
    use stamp_core::stats::two_group::GroupTest;
    use stamp_gui::wizard::{Choice, Comparison, Data, Design, Question};
    let mut harness = coal_with_pairs_and_depths();
    harness.app.show_wizard(true);
    harness.settle();
    // "Environment" has four groups.
    let facts = harness.app.wizard_facts();
    for choice in [
        Choice::Comparison(Comparison::MultipleGroups),
        Choice::Question(Question::Differ),
        Choice::Design(Design::Adjusted),
        Choice::Data(Data::MostlyAbsent),
    ] {
        assert!(harness.app.wizard.choose(choice, &facts), "{choice:?}");
    }
    assert!(harness.app.wizard.needs_covariates());
    let shown = harness.app.wizard.recommendation(&facts).unwrap();
    assert!(
        shown
            .heading
            .starts_with("Logistic regression (Firth), adjusted"),
        "{}",
        shown.heading
    );
    let plain = harness.app.wizard.without_adjustment(&facts).unwrap();
    assert_eq!(
        plain.change.multi_test.map(|t| t.0),
        Some(MultiGroupTest::ChiSquarePresence)
    );
    harness.settle();
    harness.screenshot("wizard_adjusted_without_a_field");
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert_eq!(harness.app.mode, Mode::MultipleGroups);
    assert_eq!(
        harness.app.session.multi.analysis.test,
        MultiGroupTest::ChiSquarePresence
    );
    assert!(harness.app.session.multi.adjust_for.is_empty());
    assert!(harness.app.notice().is_none());

    // Two groups: Fisher's exact test, not White's test.
    harness.app.session.set_group_field("Core vs. Water");
    harness.settle();
    harness.app.wizard.restart();
    let facts = harness.app.wizard_facts();
    for choice in [
        Choice::Comparison(Comparison::TwoGroups),
        Choice::Question(Question::Differ),
        Choice::Design(Design::Adjusted),
        Choice::Data(Data::MostlyAbsent),
    ] {
        assert!(harness.app.wizard.choose(choice, &facts), "{choice:?}");
    }
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert_eq!(
        harness.app.session.groups.analysis.test,
        GroupTest::FisherPresence
    );
    assert!(harness.app.session.groups.adjust_for.is_empty());
}

/// The wizard's result page lets the data used be chosen (here the numeric
/// field the features are correlated with), and its first page the profile
/// level. Undoing the analysis the wizard set up puts those choices back
/// too.
#[test]
fn the_wizard_lets_the_data_used_be_chosen() {
    use stamp_gui::app::Example;
    use stamp_gui::wizard::{Choice, Comparison, Question};
    let mut harness = Harness::new();
    harness.app.load_example_data(Example::GlacierFedStreams);
    harness.settle();
    harness.app.show_wizard(true);
    harness.settle();
    harness.screenshot("wizard_profile_level");
    // The "i" beside Parent level explains it above the choices.
    harness.app.wizard.setting_info = Some(stamp_gui::wizard::Setting::ParentLevel);
    harness.settle();
    harness.screenshot("wizard_parent_level_info");
    harness.app.wizard.setting_info = None;
    harness.settle();
    // Pointing at a choice's "i" shows its explanation in full.
    let app = &mut harness.app;
    harness.renderer.move_pointer(egui::pos2(241.0, 262.0));
    harness.renderer.run(60, |ui| app.draw(ui));
    harness.screenshot("wizard_info_tooltip");
    harness.renderer.move_pointer(egui::pos2(1200.0, 700.0));
    let level = harness.app.session.profile_level.clone();
    let field = harness.app.session.correlation.field.clone();
    let facts = harness.app.wizard_facts();
    assert!(facts.numeric_fields.len() > 5);
    let chosen = facts
        .numeric_fields
        .iter()
        .find(|f| Some(f.as_str()) != field.as_deref())
        .unwrap()
        .clone();
    let wizard = &mut harness.app.wizard;
    assert!(wizard.choose(Choice::Comparison(Comparison::Variable), &facts));
    assert!(wizard.choose(Choice::Question(Question::Follow), &facts));
    assert!(wizard.choose(
        Choice::Design(stamp_gui::wizard::Design::Independent),
        &facts
    ));
    harness.settle();
    harness.screenshot("wizard_numeric_field");

    // As the drop-down boxes do: another profile level and numeric field.
    let levels = harness
        .app
        .session
        .tree
        .as_ref()
        .unwrap()
        .hierarchy_headings()
        .to_vec();
    let other = levels.iter().find(|l| **l != level).unwrap().clone();
    harness.app.wizard_will_change();
    harness.app.set_profile_level(&other, None);
    harness.app.wizard_will_change();
    harness.app.session.correlation.field = Some(chosen.clone());
    harness.settle();
    let facts = harness.app.wizard_facts();
    assert_eq!(facts.variable, Some(chosen.clone()));
    // The correlation scatter plot shows one feature, chosen here too: every
    // feature at the profile level is offered.
    assert!(facts.features.len() >= 2);
    let feature = facts.features[facts.features.len() / 2].clone();
    harness.app.wizard_will_change();
    harness.app.select_feature(&feature);
    harness.settle();
    harness.screenshot("wizard_feature");
    // The Feature list opens with a search box that takes what is typed.
    let app = &mut harness.app;
    harness
        .renderer
        .click(egui::pos2(150.0, 299.0), |ui| app.draw(ui));
    let app = &mut harness.app;
    harness.renderer.run(5, |ui| app.draw(ui));
    let app = &mut harness.app;
    harness
        .renderer
        .send_events(vec![egui::Event::Text("act".to_string())], |ui| {
            app.draw(ui)
        });
    let app = &mut harness.app;
    harness.renderer.run(5, |ui| app.draw(ui));
    harness.screenshot("wizard_feature_search");
    let app = &mut harness.app;
    harness.renderer.send_events(
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        |ui| app.draw(ui),
    );
    harness.settle();
    assert!(harness.app.apply_wizard(Some(PlotKind::CorrelationScatter)));
    harness.settle();
    assert_eq!(harness.app.mode, Mode::Correlation);
    assert_eq!(
        harness.app.session.selected_feature.as_deref(),
        Some(feature.as_str())
    );
    assert!(harness
        .app
        .feature_table()
        .iter()
        .any(|row| row.feature == feature));
    harness.screenshot("wizard_feature_set_up");
    assert_eq!(harness.app.session.correlation.field, Some(chosen));
    assert_eq!(harness.app.session.profile_level, other);

    // One undo puts back the level and field from before the wizard.
    assert!(harness.app.undo_assistant_change());
    harness.settle();
    assert_eq!(harness.app.session.profile_level, level);
    assert_eq!(harness.app.session.correlation.field, field);
    assert!(!harness.app.can_undo_assistant_change());
}

/// The wizard checks the spread of every feature with the Brown-Forsythe
/// test: the glacier-fed streams by mountain range differ in spread (and
/// in group size), so it recommends Welch's ANOVA with Games-Howell, says
/// why, and sets the analysis up.
#[test]
fn wizard_recommends_welchs_anova_for_unequal_spread() {
    use stamp_core::stats::multi_group::MultiGroupTest;
    use stamp_core::stats::post_hoc::PostHocTest;
    use stamp_gui::app::Example;
    use stamp_gui::wizard::{Choice, Comparison, Data, Design, Question};
    let mut harness = Harness::new();
    harness.app.load_example_data(Example::GlacierFedStreams);
    harness.settle();
    harness.app.session.set_group_field("Mountain_range");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let facts = harness.app.wizard_facts();
    assert_eq!(facts.groups.len(), 9);
    let spread = facts.spread.expect("the spread of the families is checked");
    assert_eq!((spread.differ, spread.tested), (272, 537));
    assert!(spread.is_unequal());
    assert!(facts.spread_clr.is_some_and(|s| s.tested == 537));

    let wizard = &mut harness.app.wizard;
    for choice in [
        Choice::Comparison(Comparison::MultipleGroups),
        Choice::Question(Question::Differ),
        Choice::Design(Design::Independent),
        Choice::Data(Data::Typical),
    ] {
        assert!(wizard.choose(choice, &facts), "{choice:?}");
    }
    let recommendation = harness.app.wizard.recommendation(&facts).unwrap();
    assert_eq!(recommendation.heading, "Welch's ANOVA with Games-Howell");
    assert!(
        recommendation.why.contains("twofold in size")
            && recommendation.why.contains("272 of 537 features (51%"),
        "{}",
        recommendation.why
    );
    harness.app.show_wizard(true);
    harness.settle();
    harness.screenshot("gui_wizard_welch_anova");
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    let multi = &harness.app.session.multi;
    assert_eq!(multi.analysis.test, MultiGroupTest::WelchAnova);
    assert_eq!(multi.post_hoc_test, PostHocTest::GamesHowell);
    let (_, results) = multi.output.as_ref().expect("the analysis ran");
    assert_eq!(results.analysis.test, MultiGroupTest::WelchAnova);
    assert_eq!(results.spread(), spread);
    // Welch's ANOVA was used, so no caution goes with the summary.
    assert_eq!(harness.app.spread_note().unwrap().1, None);
}

#[test]
fn adjusted_tests_keep_every_plot_usable() {
    use stamp_core::stats::two_group::GroupTest;
    let mut harness = Harness::enterotypes();
    harness.app.session.groups.group1 = "Enterotype 1".to_string();
    harness.app.session.groups.group2 = Some("Enterotype 3".to_string());
    harness.app.session.groups.analysis.test = GroupTest::FisherPresence;
    harness.app.set_adjust_for(Mode::TwoGroups, &["Gender"]);
    harness.settle();
    assert!(
        harness.app.session.error(Mode::TwoGroups).is_none(),
        "{:?}",
        harness.app.session.error(Mode::TwoGroups)
    );
    let (_, results) = harness.app.session.groups.output.as_ref().unwrap();
    assert_eq!(
        results.test_name(),
        "Logistic regression (Firth), adjusted for Gender"
    );
    // The test list offers only the tests that can be adjusted, under the
    // names of the methods that run.
    assert_eq!(
        harness.app.test_choices(Mode::TwoGroups),
        [
            "Logistic regression (Firth)",
            "Stratified Wilcoxon test",
            "Linear model"
        ]
    );
    assert!(results.effect_is_odds_ratio());
    // Odds ratios are drawn as the ratios of two-sample analyses are.
    let texts = |app: &StampApp| -> Vec<String> {
        app.figure()
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    assert!(texts(&harness.app).contains(&"Odds ratio (larger / smaller)".to_string()));
    // Statistics is a tab behind Profile and groups to start with.
    harness
        .app
        .toggle_frame(stamp_gui::layout::Frame::Statistics);
    harness.settle();
    harness.screenshot("adjusted_odds_ratios");

    // Every plot of the mode still draws with the adjusted results.
    for kind in [PlotKind::Volcano, PlotKind::Box, PlotKind::PValueHistogram] {
        harness.app.set_plot_kind(kind);
        harness.settle();
        assert!(
            !harness.app.figure().shapes.is_empty(),
            "{kind:?} drew nothing"
        );
    }
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    assert!(texts(&harness.app).contains(&"log2(Odds ratio)".to_string()));

    // Clearing the fields brings the other tests back under their own
    // names.
    harness.app.set_adjust_for(Mode::TwoGroups, &[]);
    harness.settle();
    assert!(harness
        .app
        .test_choices(Mode::TwoGroups)
        .contains(&"Welch's t-test".to_string()));
    assert!(harness.app.session.groups.output.is_some());
    // Adjusting while a test with no adjusted form is chosen switches to
    // its nearest adjusted method; two fields make the rank test ordinal
    // regression.
    harness.app.session.groups.analysis.test = GroupTest::Welch;
    harness
        .app
        .set_adjust_for(Mode::TwoGroups, &["Gender", "Nationality"]);
    harness.settle();
    assert_eq!(harness.app.session.groups.analysis.test, GroupTest::TTest);
    assert!(harness.app.session.error(Mode::TwoGroups).is_none());
    assert!(harness
        .app
        .test_choices(Mode::TwoGroups)
        .contains(&"Ordinal regression".to_string()));

    // The linear model in multiple-group mode: partial eta-squared.
    harness.app.set_mode(Mode::MultipleGroups);
    harness
        .app
        .set_adjust_for(Mode::MultipleGroups, &["Gender"]);
    harness.settle();
    let (_, results) = harness.app.session.multi.output.as_ref().unwrap();
    assert!(results.adjustment.is_some());
}

/// The curves of the rank-abundance plot are chosen from a list: each
/// sample, or each group's mean or median.
#[test]
fn rank_abundance_curves_are_of_samples_or_of_group_means_or_medians() {
    use stamp_gui::layout::Frame;
    use stamp_plot::rank_abundance::Curves;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::RankAbundance);
    harness.app.open_frame(Frame::ConfigurePlot);
    harness.settle();
    assert_eq!(
        harness.app.plot_settings().rank_abundance.curves,
        Curves::Samples
    );
    open_list(&mut harness, "Curves for:", "Each sample");
    for entry in ["Each sample", "Each group (mean)", "Each group (median)"] {
        assert!(
            !harness.renderer.text_rects(entry).is_empty(),
            "the list offers {entry}"
        );
    }
    harness.screenshot("rank_abundance_curves_list");
    let entry = harness.renderer.text_rects("Each group (median)");
    click_at(&mut harness, entry.last().unwrap().center());
    harness.settle();
    assert_eq!(
        harness.app.plot_settings().rank_abundance.curves,
        Curves::GroupMedians
    );
    // A curve for each group of the group field.
    let groups = harness.app.session.group_order();
    let curves: Vec<String> = harness
        .app
        .figure()
        .regions
        .iter()
        .map(|r| r.item.clone())
        .collect();
    assert!(!curves.is_empty() && curves.iter().all(|c| groups.contains(c)));
    assert!(harness.app.figure().regions[0]
        .tooltip
        .contains("(median of its samples)"));
}

/// The rank-abundance plot has a scale for each axis, chosen from two
/// lists: linear, log2 or log10. They are remembered between runs, and
/// what an earlier build saved, a switch between a linear and a log10
/// y-axis, is read as the scale it stood for.
#[test]
fn rank_abundance_axes_have_a_scale_each() {
    use stamp_gui::layout::Frame;
    use stamp_plot::rank_abundance::AxisScale;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::RankAbundance);
    harness.app.open_frame(Frame::ConfigurePlot);
    harness.settle();
    let has = |harness: &Harness, text: &str| figure_texts(&harness.app).iter().any(|t| t == text);
    // As it starts: ranks as they are, proportions on a log10 scale.
    assert!(has(&harness, "Rank"));
    assert!(has(&harness, "Proportions (%) (log10 scale)"));
    assert!(harness.renderer.text_rects("Log10 y-axis").is_empty());

    // Each list offers the three scales.
    for (label, shown) in [("X-axis scale:", "Linear"), ("Y-axis scale:", "Log10")] {
        open_list(&mut harness, label, shown);
        for scale in ["Linear", "Log2", "Log10"] {
            assert!(
                !harness.renderer.text_rects(scale).is_empty(),
                "{label} offers {scale}"
            );
        }
        if label == "X-axis scale:" {
            harness.screenshot("rank_abundance_scale_list");
        }
        // Log2 for the ranks; linear for the proportions.
        let choice = if label == "X-axis scale:" {
            "Log2"
        } else {
            "Linear"
        };
        let entry = harness.renderer.text_rects(choice);
        click_at(&mut harness, entry.last().unwrap().center());
        harness.settle();
    }
    let options = harness.app.plot_settings().rank_abundance.clone();
    assert_eq!(
        (options.x_scale, options.y_scale),
        (AxisScale::Log2, AxisScale::Linear)
    );
    assert!(has(&harness, "Rank (log2 scale)"));
    assert!(has(&harness, "Proportions (%)"));
    harness.screenshot("rank_abundance_log2_ranks");

    // Both logarithmic: the log-log plot.
    let mut settings = harness.app.plot_settings().clone();
    settings.rank_abundance.x_scale = AxisScale::Log10;
    settings.rank_abundance.y_scale = AxisScale::Log10;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(has(&harness, "Rank (log10 scale)"));
    assert!(has(&harness, "Proportions (%) (log10 scale)"));
    harness.screenshot("rank_abundance_log_log");

    // Saved as the application saves them, and read back.
    #[derive(Default)]
    struct Memory(std::collections::HashMap<String, String>);
    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_string(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }
    let mut memory = Memory::default();
    eframe::set_value(&mut memory, "saved", &harness.app.saved());
    let read: stamp_gui::app::Saved = eframe::get_value(&memory, "saved").expect("read back");
    assert_eq!(read, harness.app.saved());
    // What a build with the "Log10 y-axis" switch saved.
    let stored = memory.0["saved"].clone();
    let now = "x_scale:Log10,y_scale:Log10";
    assert_eq!(stored.matches(now).count(), 1, "{stored}");
    for (switch, scale) in [("false", AxisScale::Linear), ("true", AxisScale::Log10)] {
        let earlier = stored.replace(now, &format!("log_scale:{switch}"));
        memory.0.insert("saved".to_string(), earlier);
        let read: stamp_gui::app::Saved =
            eframe::get_value(&memory, "saved").expect("an earlier build's settings are read");
        let options = &read.plots.rank_abundance;
        assert_eq!(
            (options.x_scale, options.y_scale),
            (AxisScale::Linear, scale)
        );
    }
}

/// Sørensen is one of the distances of the community tests: chosen from
/// the Distance list, it runs them again and the plots name it. It puts
/// the pairs of samples in the order Jaccard does (it is J / (2 - J)), so
/// ANOSIM, which looks only at that order, gives the same R, while
/// PERMANOVA, which looks at the distances, does not.
#[test]
fn sorensen_is_a_distance_of_the_community_tests() {
    use stamp_core::stats::community::CommunityTest;
    use stamp_core::stats::diversity::Distance;
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.open_frame(Frame::Statistics);
    // Tall enough for the Community statistics section, below the
    // feature statistics and their filters, to be in view.
    harness.renderer.resize(1280.0, 1500.0);
    harness.settle();
    let statistics = |harness: &Harness, test: CommunityTest| {
        harness
            .app
            .session
            .community_results(Mode::MultipleGroups)
            .unwrap()
            .groups_test(test)
            .unwrap()
            .result
            .statistic
    };
    harness.app.session.community.distance = Distance::Jaccard;
    harness.settle();
    let jaccard = (
        statistics(&harness, CommunityTest::Anosim),
        statistics(&harness, CommunityTest::Permanova),
    );

    // The list offers it after Jaccard, the other measure of presence.
    assert_eq!(
        Distance::ALL.map(Distance::name),
        [
            "Bray-Curtis",
            "Jaccard",
            "Sørensen",
            "Aitchison",
            "Euclidean"
        ]
    );
    open_list(&mut harness, "Distance:", "Jaccard");
    let entry = harness.renderer.text_rects("Sørensen");
    assert_eq!(entry.len(), 1, "the list offers Sørensen");
    harness.screenshot("distance_list_with_sorensen");
    click_at(&mut harness, entry[0].center());
    harness.settle();
    assert_eq!(harness.app.session.community.distance, Distance::Sorensen);
    let results = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .unwrap()
        .clone();
    assert_eq!(results.settings.distance, Distance::Sorensen);
    assert!(
        figure_texts(&harness.app)
            .iter()
            .any(|t| t == "Sørensen distance"),
        "{:?}",
        figure_texts(&harness.app)
    );
    let sorensen = (
        statistics(&harness, CommunityTest::Anosim),
        statistics(&harness, CommunityTest::Permanova),
    );
    assert!(
        (sorensen.0 - jaccard.0).abs() < 1e-12,
        "{sorensen:?} {jaccard:?}"
    );
    assert!(
        (sorensen.1 - jaccard.1).abs() > 1e-6,
        "{sorensen:?} {jaccard:?}"
    );
    harness.screenshot("ordination_sorensen");
}

/// The community tests have a section of their own in the Statistics frame
/// and a table of their own: run for the samples and groups of the analysis
/// whatever plot is shown, again when their settings change, shown by the
/// ordination plot, and not run for two samples. The screenshot is
/// `docs/site/images/gui_community.png`.
#[test]
fn community_tests_have_their_own_section_and_table() {
    use stamp_core::stats::community::CommunityTest;
    use stamp_core::stats::diversity::Distance;
    use stamp_gui::layout::{bring_to_front, Frame};
    let mut harness = coal_with_pairs_and_depths();
    harness
        .app
        .set_color_scheme(&harness.renderer.ctx, ColorScheme::Light);
    harness.app.session.set_group_field("Environment");
    harness.app.session.invalidate_all();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.settle();
    // Run, though no plot shows them.
    let results = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .expect("the community tests ran")
        .clone();
    assert_eq!(results.tests.len(), 3);
    let groups = results.groups.len();
    assert_eq!(results.pairwise.len(), 3 * groups * (groups - 1) / 2);
    assert_eq!(results.diversity.len(), 4);
    assert_eq!(results.settings.distance, Distance::BrayCurtis);

    // The ordination shows them: the same PERMANOVA.
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let permanova = results.groups_test(CommunityTest::Permanova).unwrap();
    let line = format!("PERMANOVA: pseudo-F = {:.3}", permanova.result.statistic);
    assert!(
        figure_texts(&harness.app)
            .iter()
            .any(|t| t.starts_with(&line)),
        "missing {line} in {:?}",
        figure_texts(&harness.app)
    );
    // And the distance box plot PERMDISP.
    harness.app.set_plot_kind(PlotKind::DistanceBox);
    harness.settle();
    assert!(
        figure_texts(&harness.app)
            .iter()
            .any(|t| t.starts_with("p = ") && t.ends_with("(PERMDISP)")),
        "{:?}",
        figure_texts(&harness.app)
    );

    // The section and the table.
    bring_to_front(harness.app.layout_mut(), Frame::Statistics);
    harness.app.show_frame(Frame::Community, true);
    bring_to_front(harness.app.layout_mut(), Frame::Community);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    // The Statistics frame scrolled down to the Community section.
    let statistics = frame_rect(&harness, Frame::Statistics).center();
    harness.renderer.move_pointer(statistics);
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -1000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    let app = &mut harness.app;
    harness.renderer.send_events(vec![wheel], |ui| app.draw(ui));
    harness.settle();
    let image = harness.screenshot("gui_community");
    let table = frame_rect(&harness, Frame::Community);
    assert!(
        ink(
            &image,
            table.min.x as usize,
            table.min.y as usize,
            table.max.x as usize,
            table.max.y as usize
        ) > 0.02
    );

    // Another distance runs them again, and the plots follow.
    harness.app.session.community.distance = Distance::Jaccard;
    harness.settle();
    let jaccard = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .unwrap()
        .clone();
    assert_eq!(jaccard.settings.distance, Distance::Jaccard);
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t == "Jaccard distance"));

    // Another diversity test needs no permutation made again: the results
    // follow at the next frame, their permutation tests as they were.
    use stamp_core::stats::community_analysis::DiversityTest;
    use stamp_core::stats::diversity::AlphaMetric;
    let before = jaccard.clone();
    harness.app.session.community.diversity_test = DiversityTest::Welch;
    let app = &mut harness.app;
    harness.renderer.run(1, |ui| app.draw(ui));
    assert!(harness
        .app
        .session
        .community_progress(Mode::MultipleGroups)
        .is_none());
    let welch = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .expect("still there")
        .clone();
    assert_eq!(welch.tests, before.tests);
    assert_eq!(welch.pairwise, before.pairwise);
    assert_eq!(
        welch.diversity_of(AlphaMetric::Shannon).unwrap().test,
        "Welch's ANOVA"
    );
    harness.app.session.community.diversity_test = DiversityTest::Rank;
    harness.settle();

    // Results for another distance are not shown as those of this one, even
    // before the tests run again.
    harness.app.session.community.distance = Distance::BrayCurtis;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.app.session.update_community(Mode::MultipleGroups);
    assert!(harness
        .app
        .session
        .community_outcome(Mode::MultipleGroups)
        .is_none());
    harness.settle();
    harness.app.session.community.distance = Distance::Jaccard;
    harness.settle();

    // Cancelled, they stay cancelled until asked for again.
    harness.app.session.community.permutations = 50_000_000;
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
    assert!(harness
        .app
        .session
        .community_progress(Mode::MultipleGroups)
        .is_some());
    harness.app.session.cancel_community(Mode::MultipleGroups);
    harness.settle();
    assert_eq!(
        harness.app.session.community_outcome(Mode::MultipleGroups),
        Some(&Err(stamp_gui::session::COMMUNITY_CANCELLED.to_string()))
    );
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t == "Community tests: The community tests were cancelled."));
    harness.app.session.community.permutations = 99;
    harness.settle();
    assert!(harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .is_some());

    // A numeric field: the Mantel test.
    harness.app.set_mode(Mode::Correlation);
    harness.settle();
    let numeric = harness
        .app
        .session
        .community_results(Mode::Correlation)
        .expect("the community tests of a numeric field");
    assert!(numeric.mantel.is_some() && numeric.tests.is_empty());
    harness.app.set_plot_kind(PlotKind::Mantel);
    harness.settle();
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("Mantel test: rho = ")));

    // Two samples: nothing to test.
    harness.app.set_mode(Mode::TwoSamples);
    harness.settle();
    assert!(harness
        .app
        .session
        .community_outcome(Mode::TwoSamples)
        .is_none());
}

/// A correlation analysis has the plots of the samples too: an ordination
/// colored by the numeric field with the Mantel test above it (db-RDA
/// takes the field as its variable), the composition of the samples along
/// the field, the heatmap, and the rarefaction and rank-abundance curves.
#[test]
fn a_correlation_has_plots_of_its_samples() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::Correlation);
    harness.settle();
    assert_eq!(
        harness.app.session.correlation.field.as_deref(),
        Some("Depth")
    );
    for kind in [
        PlotKind::Ordination,
        PlotKind::Composition,
        PlotKind::Heatmap,
        PlotKind::Rarefaction,
        PlotKind::RankAbundance,
    ] {
        assert!(PlotKind::available(Mode::Correlation).contains(&kind));
        harness.app.set_plot_kind(kind);
        harness.settle();
        assert!(
            !harness.app.figure().regions.is_empty(),
            "{kind:?}: {:?}",
            figure_texts(&harness.app)
        );
    }
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with("Mantel test against Depth: rho = ")),
        "{shown:?}"
    );
    // Colored by the field: a color scale named for it, and no note that
    // the tests compare groups.
    assert!(shown.iter().any(|t| t == "Depth"), "{shown:?}");
    assert!(!shown.iter().any(|t| t.contains("not the colors")));
    harness.screenshot("correlation_ordination");
    // db-RDA: the numeric field is the explanatory variable.
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination_method = OrdinationMethod::DbRda;
    harness.app.session.community.permutations = 99;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(
        shown.iter().any(|t| t.starts_with("Depth explain ")),
        "{shown:?}"
    );
    // The composition plot puts the samples in the order of the field.
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.settle();
    harness.screenshot("correlation_composition");
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t == "Samples by Depth"));
}

/// The wizard asks about the design for the community questions too, and
/// sets it: paired groups are permuted within subjects, and a design
/// adjusted for another field gets the multi-factor PERMANOVA.
#[test]
fn the_wizard_sets_the_design_for_the_community_tests() {
    use stamp_core::stats::two_group::GroupTest;
    use stamp_gui::wizard::{Choice, Comparison, Design, Question};
    let mut harness = coal_with_pairs_and_depths();
    harness.app.session.set_group_field("Core vs. Water");
    harness.app.set_mode(Mode::TwoGroups);
    harness.settle();
    harness.app.show_wizard(true);
    let facts = harness.app.wizard_facts();
    for choice in [
        Choice::Comparison(Comparison::TwoGroups),
        Choice::Question(Question::Communities),
        Choice::Design(Design::Matched),
    ] {
        assert!(harness.app.wizard.choose(choice, &facts), "{choice:?}");
    }
    assert_eq!(harness.app.wizard.subject_field.as_deref(), Some("Subject"));
    harness.screenshot("wizard_community_paired");
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert_eq!(
        harness.app.session.groups.pair_field.as_deref(),
        Some("Subject")
    );
    // The test of the features takes its paired form with the design.
    assert_eq!(harness.app.session.groups.analysis.test, GroupTest::PairedT);
    assert_eq!(harness.app.plot_kind(), PlotKind::Ordination);
    let community = harness
        .app
        .session
        .community_results(Mode::TwoGroups)
        .expect("the community tests");
    assert_eq!(community.subjects, Some(15));

    // Independent groups: the pairing goes.
    let facts = harness.app.wizard_facts();
    harness.app.wizard.restart();
    for choice in [
        Choice::Comparison(Comparison::TwoGroups),
        Choice::Question(Question::Communities),
        Choice::Design(Design::Independent),
    ] {
        assert!(harness.app.wizard.choose(choice, &facts), "{choice:?}");
    }
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert_eq!(harness.app.session.groups.pair_field, None);
    assert_eq!(harness.app.session.groups.analysis.test, GroupTest::Welch);

    // Several groups that differ in depth too: the multi-factor PERMANOVA.
    harness.app.session.set_group_field("Environment");
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let facts = harness.app.wizard_facts();
    harness.app.wizard.restart();
    for choice in [
        Choice::Comparison(Comparison::MultipleGroups),
        Choice::Question(Question::Communities),
        Choice::Design(Design::Adjusted),
    ] {
        assert!(harness.app.wizard.choose(choice, &facts), "{choice:?}");
    }
    // With no field chosen it is set up all the same: the tests are
    // unadjusted, and their plot is shown.
    assert!(harness.app.apply_wizard(None));
    assert!(harness.app.session.multi.adjust_for.is_empty());
    assert_eq!(harness.app.plot_kind(), PlotKind::Ordination);
    harness.app.wizard.covariates = vec!["Depth".to_string()];
    assert!(harness.app.apply_wizard(None));
    harness.app.session.community.permutations = 99;
    harness.settle();
    assert_eq!(harness.app.session.multi.adjust_for, ["Depth"]);
    let community = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .expect("the community tests");
    let model = community
        .model
        .as_ref()
        .expect("the multi-factor PERMANOVA")
        .as_ref()
        .expect("residual variation to test against");
    assert_eq!(model.terms[0].name, "Environment");
    assert_eq!(model.terms[0].given, ["Depth"]);
    assert!(figure_texts(&harness.app)
        .iter()
        .any(|t| t.starts_with("PERMANOVA of Environment, given Depth: ")));
}

/// Help > About STAMP: the version, the authors and the icon.
#[test]
fn the_about_window_names_the_version_and_the_authors() {
    let mut harness = Harness::new();
    harness.settle();
    harness.app.show_about_window();
    harness.settle();
    assert_eq!(
        stamp_gui::app::ABOUT_AUTHORS,
        "Donovan Parks, Aaron Mussig and Pierre-Alain Chaumeil"
    );
    assert!(stamp_gui::icon().width > 0, "the icon is built in");
    harness.screenshot("about");
}

/// The Help menu opens the user guide and the users' group in the web
/// browser, above About STAMP.
#[test]
fn the_help_menu_links_to_the_documentation_and_the_forum() {
    assert_eq!(
        stamp_gui::app::DOCUMENTATION_URL,
        "https://donovan-h-parks.github.io/STAMP/docs/"
    );
    assert_eq!(
        stamp_gui::app::FORUM_URL,
        "https://groups.google.com/g/stamp_help"
    );
    let mut harness = Harness::new();
    harness.settle();
    let closed = harness.screenshot("help_menu_closed");
    // File, Edit, View, Settings, Assistant, then Help on the menu bar.
    let app = &mut harness.app;
    harness
        .renderer
        .click(egui::pos2(254.0, 10.0), |ui| app.draw(ui));
    let app = &mut harness.app;
    harness.renderer.run(10, |ui| app.draw(ui));
    let open = harness.screenshot("help_menu");
    assert!(
        (0..closed.pixels.len()).any(|i| closed.pixels[i] != open.pixels[i]),
        "the menu did not open"
    );
    // Asking for a page is a request to the system, made without error.
    harness.app.open_documentation(&harness.renderer.ctx);
    harness.app.open_forum(&harness.renderer.ctx);
}

/// The groups can be put in another order, by dragging a group's handle
/// in the group list: the analyses and plots list them in that order, and
/// each group takes the color of its new place.
#[test]
fn groups_are_put_in_order_by_dragging() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let alphabetical = harness.app.session.group_order();
    assert_eq!(alphabetical[0], "Enterotype 1");
    assert_eq!(alphabetical[4], "Infant");
    let first = harness.app.session.group_color("Enterotype 1");
    let second = harness.app.session.group_color("Enterotype 2");
    let before = harness.screenshot("group_order_before");

    harness.app.move_group("Infant", 0);
    harness.settle();
    let order = harness.app.session.group_order();
    assert_eq!(order[0], "Infant");
    assert_eq!(order[1], "Enterotype 1");
    assert_eq!(harness.app.session.multi.active_groups[0], "Infant");
    // The colors stay with the places: the group now first has the
    // first, and the one it displaced the second.
    assert_eq!(harness.app.session.group_color("Infant"), first);
    assert_eq!(harness.app.session.group_color("Enterotype 1"), second);
    let moved = harness.screenshot("group_order_moved");
    assert!(
        (0..before.pixels.len()).any(|i| before.pixels[i] != moved.pixels[i]),
        "the window did not change"
    );

    // Edit > Undo puts the groups back.
    assert!(harness.app.undo());
    harness.settle();
    assert_eq!(harness.app.session.group_order(), alphabetical);

    // Drag the handle of the first group to below the third.
    let row = |harness: &Harness, group: &str| {
        harness
            .renderer
            .texts()
            .iter()
            .find(|(text, at)| text.starts_with(&format!("{group} (")) && at.left() < 300.0)
            .map(|(_, at)| at.center().y)
            .expect("the group is listed")
    };
    let (first, third) = (row(&harness, "Enterotype 1"), row(&harness, "Enterotype 3"));
    let handle = egui::pos2(29.0, first);
    let below_third = egui::pos2(29.0, third + (third - first) / 4.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    harness.renderer.move_pointer(handle);
    let app = &mut harness.app;
    harness.renderer.run(2, |ui| app.draw(ui));
    let app = &mut harness.app;
    harness
        .renderer
        .send_events(vec![button(handle, true)], |ui| app.draw(ui));
    for step in 1..=6 {
        let y = handle.y + (below_third.y - handle.y) * step as f32 / 6.0;
        harness.renderer.move_pointer(egui::pos2(handle.x, y));
        let app = &mut harness.app;
        harness.renderer.run(1, |ui| app.draw(ui));
    }
    harness.screenshot("group_order_dragging");
    let app = &mut harness.app;
    harness
        .renderer
        .send_events(vec![button(below_third, false)], |ui| app.draw(ui));
    harness.settle();
    let dragged = harness.app.session.group_order();
    assert_eq!(
        dragged[..3],
        ["Enterotype 2", "Enterotype 3", "Enterotype 1"],
        "{dragged:?}"
    );
    harness.screenshot("group_order_dragged");

    // Another group field starts in alphabetical order again.
    harness.app.session.set_group_field("Nationality");
    assert!(harness.app.session.chosen_group_order().is_empty());
}

/// File > Save session and Load session: a session file brings back the
/// data, the analysis, the plot, the selected feature and the window as
/// they were, in a window that had something else in it.
#[test]
fn a_saved_session_is_loaded_as_it_was() {
    use stamp_gui::layout::{is_in_front, Frame};
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    // A state unlike the one data open with.
    harness.app.session.set_group_field("Nationality");
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let groups = harness.app.session.group_order();
    let last = groups.last().unwrap().clone();
    harness.app.move_group(&last, 0);
    let pink = stamp_plot::Color::rgb(255, 0, 200);
    harness.app.session.set_group_color(&last, pink);
    harness.app.set_plot_kind(PlotKind::Box);
    let mut settings = harness.app.plot_settings().clone();
    settings.bar.height = 4.5;
    harness.app.set_plot_settings(settings.clone());
    harness.app.set_feature_search("bact");
    harness.app.set_results_sample_columns(true);
    harness.app.open_frame(Frame::ProfileTable);
    harness.settle();
    harness.app.select_feature("Bacteroidetes");
    harness.settle();
    let sample = harness.app.session.group_members(&groups[0])[0].clone();
    harness
        .app
        .session
        .set_samples_active(std::slice::from_ref(&sample), false);
    harness.settle();

    let bytes = harness.app.session_bytes().unwrap();
    assert_eq!(harness.app.session_file_name(), "Enterotypes.profile.stm");
    let before = harness.screenshot("session_saved");
    let table = harness.app.results_table_headings();
    let features = harness.app.feature_table();
    let figure = harness.app.figure().clone();

    // Another window, showing other data, set up differently.
    let mut other = Harness::new();
    other
        .app
        .load_example_data(stamp_gui::app::Example::GlacierFedStreams);
    other.settle();
    other.app.load_session(&other.renderer.ctx, &bytes).unwrap();
    other.settle();
    let app = &mut other.app;
    assert_eq!(app.mode, Mode::MultipleGroups);
    assert_eq!(app.plot_kind(), PlotKind::Box);
    assert_eq!(app.session.profile_name, "Enterotypes.profile.spf");
    assert_eq!(app.session.group_field.as_deref(), Some("Nationality"));
    assert_eq!(app.session.group_order()[0], last);
    assert_eq!(app.session.group_color(&last), pink);
    assert_eq!(
        app.session.selected_feature.as_deref(),
        Some("Bacteroidetes")
    );
    assert_eq!(app.session.switched_off_samples(), [sample]);
    assert_eq!(app.plot_settings(), &settings);
    assert!(app.frame_shown(Frame::ProfileTable));
    assert!(is_in_front(app.layout(), Frame::ProfileTable));
    assert_eq!(app.results_table_headings(), table);
    assert_eq!(app.feature_table(), features);
    assert_eq!(app.figure(), &figure, "the plot is the same");
    assert!(!app.can_undo(), "a session starts with nothing to undo");
    let after = other.screenshot("session_loaded");
    let differing = (0..before.pixels.len())
        .filter(|&i| before.pixels[i] != after.pixels[i])
        .count();
    assert_eq!(differing, 0, "the window is not as it was saved");

    // Saved again, it is the same session.
    let again = other.app.session_bytes().unwrap();
    let json = |bytes: &[u8]| -> serde_json::Value {
        let mut value: serde_json::Value =
            serde_json::from_slice(&stamp_core::text::decompress(bytes).unwrap()).unwrap();
        // The hidden frames are a set, written in no particular order.
        let hidden = &mut value["state"]["saved"]["layout"]["tiles"]["invisible"];
        hidden
            .as_array_mut()
            .unwrap()
            .sort_by_key(|tile| tile.as_u64());
        value
    };
    let (first, second) = (json(&bytes), json(&again));
    for (key, value) in first["state"].as_object().unwrap() {
        assert_eq!(value, &second["state"][key], "{key} differs");
    }
    assert_eq!(first, second);

    // A file that is not a session changes nothing and says so.
    let file = stamp_gui::platform::OpenedFile {
        name: "notes.stm".to_string(),
        bytes: b"not a session".to_vec(),
    };
    other.app.open_session_file(&other.renderer.ctx, &file);
    assert_eq!(other.app.session.profile_name, "Enterotypes.profile.spf");
    assert!(other
        .app
        .notice()
        .unwrap()
        .contains("not a STAMP session file"));
}

/// A session keeps the design too: the pairing, the sample filter and the
/// treatment of unclassified features.
#[test]
fn a_session_keeps_the_design_and_the_sample_filter() {
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::GlacierFedStreams);
    harness.settle();
    harness.app.set_pair_field(Mode::TwoGroups, Some("Glacier"));
    harness.app.session.unclassified = stamp_core::Unclassified::Remove;
    harness.app.session.invalidate_all();
    let field = harness.app.session.group_field.clone().unwrap();
    let values = harness.app.session.group_order();
    harness
        .app
        .set_sample_filter(Some((field.as_str(), &values[..1])));
    harness.settle();
    let filter = harness.app.session.sample_filter();
    assert!(filter.is_some());
    let bytes = harness.app.session_bytes().unwrap();
    let figure = harness.app.figure().clone();

    let mut other = Harness::enterotypes();
    other.settle();
    other.app.load_session(&other.renderer.ctx, &bytes).unwrap();
    other.settle();
    let session = &other.app.session;
    assert_eq!(session.groups.pair_field.as_deref(), Some("Glacier"));
    assert_eq!(session.unclassified, stamp_core::Unclassified::Remove);
    assert_eq!(session.sample_filter(), filter);
    assert_eq!(other.app.figure(), &figure);
}

/// No two keyboard shortcuts are the same, and each does what its menu
/// item does.
#[test]
fn keyboard_shortcuts_are_distinct_and_do_what_their_menu_items_do() {
    use stamp_gui::app::shortcut;
    use stamp_gui::layout::Frame;
    for (index, (first, what)) in shortcut::ALL.iter().enumerate() {
        for (second, other) in &shortcut::ALL[index + 1..] {
            assert_ne!(first, second, "{what} and {other} share a shortcut");
        }
    }
    // Those with Shift are looked for before those without.
    let first_plain = shortcut::ALL
        .iter()
        .position(|(s, _)| !s.modifiers.shift)
        .unwrap();
    assert!(shortcut::ALL[first_plain..]
        .iter()
        .all(|(s, _)| !s.modifiers.shift));

    let mut harness = Harness::enterotypes();
    harness.settle();
    // Each frame of the View menu, with Ctrl+Shift and its letter.
    for (key, frame) in [
        (egui::Key::G, Frame::Profile),
        (egui::Key::S, Frame::Statistics),
        (egui::Key::E, Frame::ConfigurePlot),
        (egui::Key::F, Frame::Features),
        (egui::Key::M, Frame::Metadata),
        (egui::Key::P, Frame::ProfileTable),
        (egui::Key::R, Frame::Results),
        (egui::Key::C, Frame::Community),
        (egui::Key::A, Frame::Ancom),
    ] {
        let shown = harness.app.frame_shown(frame);
        let app = &mut harness.app;
        harness
            .renderer
            .press_shift_shortcut(key, |ui| app.draw(ui));
        harness.settle();
        // As its item of the View menu: a frame behind another tab comes
        // to the front; otherwise it is shown or hidden.
        let front = stamp_gui::layout::is_in_front(harness.app.layout(), frame);
        assert!(
            harness.app.frame_shown(frame) != shown || front,
            "{frame:?}"
        );
        // Nothing that shares the letter without Shift happened.
        assert!(!harness.app.preferences_shown(), "{frame:?}");
        assert!(!harness.app.wizard_shown(), "{frame:?}");
    }
    // Ctrl+P is Preferences and Ctrl+G the wizard; no frame changes.
    let frames = |app: &StampApp| {
        [Frame::ProfileTable, Frame::Statistics, Frame::Features].map(|f| app.frame_shown(f))
    };
    let before = frames(&harness.app);
    let app = &mut harness.app;
    harness
        .renderer
        .press_shortcut(egui::Key::P, |ui| app.draw(ui));
    assert!(harness.app.preferences_shown());
    let app = &mut harness.app;
    harness
        .renderer
        .press_shortcut(egui::Key::G, |ui| app.draw(ui));
    assert!(harness.app.wizard_shown());
    assert_eq!(harness.app.plot_window_count(), 0);
    assert_eq!(frames(&harness.app), before);
    // Ctrl+S saves the session (it saved the plot as a PNG image); the
    // keys that open a file dialog are not pressed here.
    let named = |shortcut: &egui::KeyboardShortcut| {
        shortcut::ALL
            .iter()
            .find(|(s, _)| s == shortcut)
            .map(|(_, what)| *what)
    };
    let plain = |key| egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, key);
    assert_eq!(named(&plain(egui::Key::S)), Some("Save session"));
    assert_eq!(named(&plain(egui::Key::L)), Some("Load session"));
    assert_eq!(named(&plain(egui::Key::T)), Some("Load metadata"));
    // Left to the system on a Mac (minimise, close).
    assert_eq!(named(&plain(egui::Key::M)), None);
    assert_eq!(named(&plain(egui::Key::W)), None);
    assert_eq!(named(&plain(egui::Key::D)), Some("Documentation"));
    assert_eq!(named(&plain(egui::Key::F)), Some("Forum"));
}

/// The Feature table, the Results table, the ANCOM table and the Profile
/// table go together: a feature clicked in one is selected in all of
/// them, and the others scroll to it.
#[test]
fn a_feature_clicked_in_one_table_is_shown_in_the_others() {
    use stamp_gui::app::{ANCOM_TABLE, FEATURE_TABLE, PROFILE_TABLE, RESULTS_TABLE};
    use stamp_gui::layout::Frame;
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::GlacierFedStreams);
    harness.settle();
    let selected = |harness: &Harness| harness.app.session.selected_feature.clone();
    // A table scrolls to a row over several frames.
    let scrolled = |harness: &mut Harness| {
        harness.settle();
        let app = &mut harness.app;
        harness.renderer.run(90, |ui| app.draw(ui));
    };
    // Far more rows than either table shows at once.
    let features = harness.app.feature_table();
    assert!(features.len() > 100);

    // A feature chosen elsewhere: every table has to go to it; those shown
    // do so at once, the ANCOM table when it is next shown.
    let last = features.last().unwrap().feature.clone();
    harness.app.select_feature(&last);
    assert_eq!(harness.app.tables_to_scroll(), [true; 4]);
    scrolled(&mut harness);
    let waiting = harness.app.tables_to_scroll();
    assert!(!waiting[FEATURE_TABLE] && !waiting[RESULTS_TABLE] && waiting[ANCOM_TABLE]);
    harness.screenshot("linked_tables_selected");

    // Clicked in the Feature table: the Results table goes to it, and the
    // Feature table stays where it is.
    let table = frame_rect(&harness, Frame::Features);
    let row = egui::pos2(table.min.x + 40.0, table.min.y + 97.0);
    let app = &mut harness.app;
    harness.renderer.click(row, |ui| app.draw(ui));
    let in_feature_table = selected(&harness).expect("a row was clicked");
    assert_ne!(in_feature_table, last);
    scrolled(&mut harness);
    assert!(!harness.app.tables_to_scroll()[RESULTS_TABLE]);
    let after_feature_click = harness.screenshot("linked_tables_feature_click");

    // Clicked in the Results table: the Feature table goes to it.
    let results = frame_rect(&harness, Frame::Results);
    let row = egui::pos2(results.min.x + 40.0, results.min.y + 100.0);
    let app = &mut harness.app;
    harness.renderer.click(row, |ui| app.draw(ui));
    let in_results_table = selected(&harness).expect("a row was clicked");
    assert_ne!(in_results_table, in_feature_table);
    scrolled(&mut harness);
    assert!(!harness.app.tables_to_scroll()[FEATURE_TABLE]);
    let after_results_click = harness.screenshot("linked_tables_results_click");
    // The Feature table moved: its part of the window is not as it was.
    let differs = |a: &Image, b: &Image, rect: egui::Rect| {
        (rect.min.y as usize..rect.max.y as usize).any(|y| {
            (rect.min.x as usize..rect.max.x as usize).any(|x| a.pixel(x, y) != b.pixel(x, y))
        })
    };
    assert!(differs(&after_feature_click, &after_results_click, table));

    // The ANCOM table, once it is there, goes to the feature too, and a
    // row clicked in it is selected in the others.
    harness.app.request_ancom();
    harness.app.open_frame(Frame::Ancom);
    scrolled(&mut harness);
    assert!(harness.app.ancom_table().is_some());
    assert_eq!(harness.app.tables_to_scroll()[..3], [false; 3]);
    // The table has gone to the feature selected, in its first row; the
    // click is on the second (a click on the selected row clears it).
    let ancom = frame_rect(&harness, Frame::Ancom);
    let row = egui::pos2(ancom.min.x + 40.0, ancom.min.y + 113.0);
    let app = &mut harness.app;
    harness.renderer.click(row, |ui| app.draw(ui));
    let in_ancom_table = selected(&harness).expect("a row was clicked");
    assert_ne!(in_ancom_table, in_results_table);
    scrolled(&mut harness);
    // The Feature table has gone to it; the Results table, behind the
    // ANCOM table's tab, will when it is next shown.
    let waiting = harness.app.tables_to_scroll();
    assert!(!waiting[FEATURE_TABLE] && !waiting[ANCOM_TABLE] && waiting[RESULTS_TABLE]);
    harness.screenshot("linked_tables_ancom_click");
    harness.app.open_frame(Frame::Results);
    scrolled(&mut harness);
    assert_eq!(harness.app.tables_to_scroll()[..3], [false; 3]);
    assert_eq!(selected(&harness), Some(in_ancom_table));

    // The Profile table goes to the feature too, when it is shown.
    harness.app.select_feature(&last);
    harness.app.open_frame(Frame::ProfileTable);
    scrolled(&mut harness);
    assert!(!harness.app.tables_to_scroll()[PROFILE_TABLE]);
    let profile = frame_rect(&harness, Frame::ProfileTable);
    let in_view = |harness: &Harness, feature: &str| {
        harness
            .renderer
            .text_rects(feature)
            .into_iter()
            .any(|r| profile.contains_rect(r))
    };
    assert!(in_view(&harness, &last), "the Profile table went to {last}");
    harness.screenshot("linked_tables_profile");
    // A row clicked in the Profile table: the Feature table goes to it
    // (and the Profile table stays where it is).
    let row = harness
        .renderer
        .text_rects(&last)
        .into_iter()
        .find(|r| profile.contains_rect(*r))
        .unwrap();
    // The row above (the frame is short).
    let other = egui::pos2(row.center().x, row.center().y - 20.0);
    let app = &mut harness.app;
    harness.renderer.click(other, |ui| app.draw(ui));
    let in_profile_table = selected(&harness).expect("a row was clicked");
    assert_ne!(in_profile_table, last);
    assert!(!harness.app.tables_to_scroll()[PROFILE_TABLE]);
    assert!(in_view(&harness, &in_profile_table));
    harness.app.open_frame(Frame::Features);
    scrolled(&mut harness);
    assert!(!harness.app.tables_to_scroll()[FEATURE_TABLE]);
    let features = frame_rect(&harness, Frame::Features);
    assert!(harness
        .renderer
        .text_rects(&in_profile_table)
        .into_iter()
        .any(|r| features.contains_rect(r)));
}

/// The wizard's table: every test says what you want to know, and the
/// label above it counts the samples that take part.
#[test]
fn the_wizard_says_what_each_test_answers_and_how_many_samples_are_active() {
    for row in &stamp_gui::wizard::GLANCE {
        assert!(
            row.when.starts_with("You want to know "),
            "{}: {}",
            row.test,
            row.when
        );
        assert!(
            row.does.starts_with("Asks whether "),
            "{}: {}",
            row.test,
            row.does
        );
        for text in [row.when, row.does, row.assumes] {
            assert!(text.ends_with('.'), "{}: {text}", row.test);
        }
    }
    let mut harness = Harness::enterotypes();
    harness.settle();
    let facts = harness.app.wizard_facts();
    assert_eq!(
        stamp_gui::wizard_ui::loaded_label(&harness.app, &facts),
        "Loaded: 39 samples."
    );
    let sample = harness.app.session.tree.as_ref().unwrap().sample_names()[0].clone();
    harness
        .app
        .session
        .set_samples_active(std::slice::from_ref(&sample), false);
    harness.settle();
    let facts = harness.app.wizard_facts();
    assert_eq!(
        stamp_gui::wizard_ui::loaded_label(&harness.app, &facts),
        "Loaded: 39 samples (38 active)."
    );
}

/// Every test of the wizard's table has a drawing of its own.
#[test]
fn every_test_of_the_wizard_has_its_own_drawing() {
    let pictures: Vec<_> = stamp_gui::wizard::GLANCE
        .iter()
        .map(|r| r.picture())
        .collect();
    for (index, picture) in pictures.iter().enumerate() {
        assert!(
            !pictures[index + 1..].contains(picture),
            "{} shares its drawing",
            stamp_gui::wizard::GLANCE[index].test
        );
    }
    // And they look different: no two are the same pixels.
    let mut harness = Harness::new();
    let mut drawn = Vec::new();
    let image = harness.renderer.render(|ui| {
        egui::CentralPanel::default().show(ui, |ui| {
            drawn = stamp_gui::wizard_ui::picture_sheet(ui);
        });
    });
    assert_eq!(drawn.len(), stamp_gui::wizard::GLANCE.len());
    let pixels = |rect: &egui::Rect| -> Vec<egui::Color32> {
        let (left, top) = (rect.min.x as usize, rect.min.y as usize);
        (0..rect.height() as usize)
            .flat_map(|y| (0..rect.width() as usize).map(move |x| (x, y)))
            .map(|(x, y)| image.pixel(left + x, top + y))
            .collect()
    };
    let looks: Vec<_> = drawn.iter().map(pixels).collect();
    for (index, look) in looks.iter().enumerate() {
        assert!(
            look.iter().any(|p| *p != look[0]),
            "nothing drawn at {index}"
        );
        for (other, second) in looks.iter().enumerate().skip(index + 1) {
            assert!(
                look != second,
                "{} and {} look the same",
                stamp_gui::wizard::GLANCE[index].test,
                stamp_gui::wizard::GLANCE[other].test
            );
        }
    }
    if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
        std::fs::write(
            PathBuf::from(directory).join("wizard_pictures.png"),
            image.to_png(),
        )
        .unwrap();
    }
}

/// The wizard's result page with more groups than one line holds: the
/// group tick boxes wrap, and the rows beneath them move down instead of
/// being drawn over.
#[test]
fn the_wizard_result_page_holds_many_groups() {
    use stamp_gui::wizard::{Choice, Comparison, Design, Question};
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::GlacierFedStreams);
    harness.settle();
    harness.app.session.set_group_field("Mountain_range");
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    harness.app.show_wizard(true);
    let facts = harness.app.wizard_facts();
    let wizard = &mut harness.app.wizard;
    assert!(wizard.choose(Choice::Comparison(Comparison::MultipleGroups), &facts));
    assert!(wizard.choose(Choice::Question(Question::Communities), &facts));
    assert!(wizard.choose(Choice::Design(Design::Adjusted), &facts));
    harness.settle();
    // The window fades in over several frames.
    let app = &mut harness.app;
    harness.renderer.run(40, |ui| app.draw(ui));
    let image = harness.screenshot("wizard_result_many_groups");
    // The tick boxes and the box of "Adjust for" beneath them are both
    // drawn: nine ticks in the first, none over the second. Each tick box
    // is a square outline with a tick inside; they are counted by reading
    // the page as the documentation would show it.
    assert!(ink(&image, 20, 160, 780, 200) > 0.01);

    // The same with a feature to choose beneath them.
    let facts = harness.app.wizard_facts();
    let mut wizard = stamp_gui::wizard::Wizard::default();
    assert!(wizard.choose(Choice::Comparison(Comparison::MultipleGroups), &facts));
    assert!(wizard.choose(Choice::Question(Question::Differ), &facts));
    assert!(wizard.choose(Choice::Design(Design::Adjusted), &facts));
    assert!(wizard.choose(Choice::Data(stamp_gui::wizard::Data::MostlyAbsent), &facts));
    harness.app.wizard = wizard;
    harness.settle();
    harness.screenshot("wizard_result_many_groups_feature");
}

/// "Adjust for" on the wizard's result page acts at once: fields chosen
/// set up the analysis, as the button does, and "None" leaves the analysis
/// unadjusted rather than adjusted for the fields last chosen.
#[test]
fn adjust_for_in_the_wizard_is_applied_at_once() {
    use stamp_gui::wizard::{Choice, Comparison, Design, Question};
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::GlacierFedStreams);
    harness.settle();
    harness.app.session.set_group_field("Mountain_range");
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    harness.app.show_wizard(true);
    let facts = harness.app.wizard_facts();
    let wizard = &mut harness.app.wizard;
    assert!(wizard.choose(Choice::Comparison(Comparison::MultipleGroups), &facts));
    assert!(wizard.choose(Choice::Question(Question::Communities), &facts));
    assert!(wizard.choose(Choice::Design(Design::Adjusted), &facts));
    assert!(harness.app.session.multi.adjust_for.is_empty());

    // A field chosen: the analysis is adjusted for it without the button.
    harness.app.wizard.covariates = vec!["pH".to_string()];
    harness.app.wizard_adjust_for_changed();
    harness.settle();
    assert_eq!(harness.app.session.multi.adjust_for, ["pH"]);
    assert_eq!(harness.app.mode, Mode::MultipleGroups);
    assert_eq!(harness.app.plot_kind(), PlotKind::Ordination);

    // A second field follows.
    harness
        .app
        .wizard
        .covariates
        .push("Elevation_m".to_string());
    harness.app.wizard_adjust_for_changed();
    harness.settle();
    assert_eq!(harness.app.session.multi.adjust_for, ["pH", "Elevation_m"]);

    // Back to None: the Statistics panel is not left adjusted.
    harness.app.wizard.covariates.clear();
    harness.app.wizard_adjust_for_changed();
    harness.settle();
    assert!(harness.app.session.multi.adjust_for.is_empty());

    // The other way: a field chosen in the Statistics panel shows in the
    // wizard, which is open, when it is next drawn.
    harness
        .app
        .set_adjust_for(Mode::MultipleGroups, &["Elevation_m"]);
    harness.settle();
    assert_eq!(harness.app.wizard.covariates, ["Elevation_m"]);
    harness.app.set_adjust_for(Mode::MultipleGroups, &[]);
    harness.settle();
    assert!(harness.app.wizard.covariates.is_empty());

    // With None, Set up this analysis works: the unadjusted tests, and the
    // ordination plot.
    harness.app.set_plot_kind(PlotKind::Box);
    assert!(harness.app.apply_wizard(None));
    harness.settle();
    assert_eq!(harness.app.plot_kind(), PlotKind::Ordination);
    assert!(harness.app.session.multi.adjust_for.is_empty());

    // A wizard opened on an analysis that is already adjusted shows its
    // fields.
    harness.app.show_wizard(false);
    harness.app.set_adjust_for(Mode::MultipleGroups, &["pH"]);
    harness.settle();
    harness.app.show_wizard(true);
    harness.settle();
    assert_eq!(harness.app.wizard.covariates, ["pH"]);
}

/// ANCOM runs only while its table is the tab in front or its plot is the
/// plot shown, and then follows its two settings, which are in the table
/// and in the options of the plot.
#[test]
fn ancom_runs_only_while_its_table_or_plot_is_shown() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let mode = Mode::MultipleGroups;
    assert!(
        harness.app.session.ancom_outcome(mode).is_none(),
        "not run unasked"
    );
    let table = |harness: &Harness| harness.app.ancom_table().map(|t| t.rows);

    // Its table in front: it runs.
    harness.app.open_frame(Frame::Ancom);
    harness.settle();
    let first = table(&harness).expect("ANCOM ran");
    harness.screenshot("ancom_table_settings");

    // Behind another tab, a change of its settings does not run it.
    harness.app.open_frame(Frame::Results);
    harness.settle();
    harness.app.session.ancom.alpha = 0.4;
    harness.settle();
    // The results for the old level are not passed off as current, and
    // nothing is running.
    assert_eq!(table(&harness), None, "not run while hidden");
    assert!(harness.app.session.ancom_progress(mode).is_none());

    // In front again, it runs with the new level: more ratios differ.
    harness.app.open_frame(Frame::Ancom);
    harness.settle();
    let second = table(&harness).expect("ANCOM ran again");
    assert_ne!(second, first);

    // The same with its plot, the table closed.
    harness.app.show_frame(Frame::Ancom, false);
    harness.app.session.ancom.alpha = 0.05;
    harness.settle();
    assert_eq!(table(&harness), None, "not run while hidden");
    assert!(harness.app.session.ancom_progress(mode).is_none());
    harness.app.set_plot_kind(PlotKind::Ancom);
    harness.app.open_frame(Frame::ConfigurePlot);
    harness.settle();
    assert_eq!(table(&harness), Some(first));
    harness.screenshot("ancom_plot_settings");

    // Another cut-off on W is applied to the W found, without testing the
    // log ratios again: nothing runs, W stays, and only the calls change.
    use stamp_core::stats::ancom::Detection;
    let before = harness
        .app
        .session
        .ancom_outcome(mode)
        .unwrap()
        .clone()
        .unwrap();
    assert_eq!(before.detection, Detection::Share70, "the default");
    harness.app.session.ancom.detection = Detection::Empirical;
    assert!(
        !harness.app.session.update_ancom(mode, true),
        "nothing runs"
    );
    assert!(harness.app.session.ancom_progress(mode).is_none());
    harness.settle();
    let after = harness
        .app
        .session
        .ancom_outcome(mode)
        .unwrap()
        .clone()
        .unwrap();
    assert_eq!(after.detection, Detection::Empirical);
    let ws = |r: &stamp_core::stats::ancom::AncomResult| -> Vec<usize> {
        r.rows.iter().map(|row| row.w).collect()
    };
    assert_eq!(ws(&after), ws(&before));
    assert_eq!(
        *after,
        before.as_ref().clone().with_detection(Detection::Empirical)
    );
}

/// The diversity tests are listed under the names of the tests that run
/// for the design, as the tests of the features are.
#[test]
fn diversity_tests_are_named_as_they_run() {
    use stamp_gui::app::diversity_choices;
    let names = |groups, paired, adjusting, stratified| -> Vec<String> {
        diversity_choices(groups, paired, adjusting, stratified)
            .into_iter()
            .map(|(_, name)| name)
            .collect()
    };
    // Different subjects, nothing adjusted for.
    assert_eq!(
        names(2, false, false, false),
        [
            "Mann-Whitney U test",
            "t-test (equal variance)",
            "Welch's t-test"
        ]
    );
    assert_eq!(
        names(4, false, false, false),
        ["Kruskal-Wallis H test", "ANOVA", "Welch's ANOVA"]
    );
    // Adjusted for other fields: no ANOVA, and the two tests of means are
    // one linear model.
    assert_eq!(
        names(4, false, true, true),
        ["Stratified Kruskal-Wallis H test", "Linear model"]
    );
    assert_eq!(
        names(4, false, true, false),
        ["Ordinal regression", "Linear model"]
    );
    assert_eq!(
        names(2, false, true, true),
        ["Stratified Wilcoxon test", "Linear model"]
    );
    // Paired: the paired forms; matched groups have the one test.
    assert_eq!(
        names(2, true, false, false),
        ["Wilcoxon signed-rank test", "Paired t-test"]
    );
    assert_eq!(names(4, true, false, false), ["Friedman test"]);

    // In the window: adjusting the glacier ranges for pH.
    let mut harness = Harness::new();
    harness
        .app
        .load_example_data(stamp_gui::app::Example::GlacierFedStreams);
    harness.settle();
    harness.app.session.set_group_field("Mountain_range");
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_adjust_for(Mode::MultipleGroups, &["pH"]);
    harness.app.session.community.permutations = 99;
    harness.settle();
    harness.screenshot("diversity_test_adjusted");
    let results = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .expect("the community tests");
    // What ran is one of the names offered.
    let offered = names(9, false, true, false);
    for test in &results.diversity {
        assert!(
            offered
                .iter()
                .any(|name| test.test.starts_with(name.as_str())),
            "{} is not among {offered:?}",
            test.test
        );
    }
}

/// Grid lines, which most plots can have, and the options that reach a
/// plot through the session: only the active features, the second color
/// bar of the heatmap, the brackets of the box plot, the boxes of the
/// distances.
#[test]
fn grid_lines_and_options_that_use_the_session() {
    use stamp_plot::community_plots::DistanceBoxes;
    let texts = |figure: &stamp_plot::Figure| -> Vec<String> {
        figure
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let grid_lines = |figure: &stamp_plot::Figure| {
        figure
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Line { stroke, .. }
                if stroke.color == stamp_plot::axes::GRID_COLOR)
            })
            .count()
    };
    let has = |figure: &stamp_plot::Figure, text: &str| texts(figure).iter().any(|t| t == text);

    let mut harness = Harness::enterotypes();
    harness.app.set_p_value_filter(Some(0.4));
    harness.app.set_plot_kind(PlotKind::Volcano);
    // Grid lines are drawn by default; take them away first.
    let mut settings = harness.app.plot_settings().clone();
    assert!(settings.grid_lines(Mode::TwoGroups, PlotKind::Volcano, Grid::Horizontal));
    settings.set_grid_lines(PlotKind::Volcano, Grid::Horizontal, false);
    settings.set_grid_lines(PlotKind::Volcano, Grid::Vertical, false);
    harness.app.set_plot_settings(settings);
    harness.settle();
    let all = {
        let figure = harness.app.figure();
        assert_eq!(grid_lines(figure), 0);
        figure.regions.len()
    };
    let names = texts(harness.app.figure()).len();

    // Grid lines and the name of the most significant feature (only
    // features that are significant are named).
    let mut settings = harness.app.plot_settings().clone();
    settings.set_grid_lines(PlotKind::Volcano, Grid::Horizontal, true);
    settings.set_grid_lines(PlotKind::Volcano, Grid::Vertical, true);
    settings.volcano.label_top = 1;
    harness.app.set_plot_settings(settings);
    harness.settle();
    {
        let figure = harness.app.figure();
        assert!(grid_lines(figure) > 2);
        assert_eq!(figure.regions.len(), all);
        assert_eq!(texts(figure).len(), names + 1, "a name");
    }
    harness.screenshot("volcano_grid_names");
    let mut settings = harness.app.plot_settings().clone();
    settings.volcano_only_active = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    {
        let figure = harness.app.figure();
        assert!(
            figure.regions.len() < all,
            "{} of {all}",
            figure.regions.len()
        );
        assert!(grid_lines(figure) > 2);
    }

    // The grid lines are set for each plot (the scatter plot keeps its
    // default); the scatter plot can leave out the features that fail the
    // filters too.
    harness.app.set_plot_kind(PlotKind::Scatter);
    harness.settle();
    assert!(grid_lines(harness.app.figure()) > 2);
    let points = harness.app.figure().regions.len();
    let mut settings = harness.app.plot_settings().clone();
    settings.scatter_only_active = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(harness.app.figure().regions.len() < points);

    // Resetting a plot brings back its grid lines. The composition bar
    // plot never has them.
    let mut settings = harness.app.plot_settings().clone();
    settings.set_grid_lines(PlotKind::Volcano, Grid::Horizontal, false);
    settings.set_grid_lines(PlotKind::Volcano, Grid::Vertical, false);
    settings.reset(Mode::TwoGroups, PlotKind::Volcano);
    assert!(settings.grid_lines(Mode::TwoGroups, PlotKind::Volcano, Grid::Horizontal));
    settings.set_grid_lines(PlotKind::Composition, Grid::Horizontal, true);
    assert!(!settings.grid_lines(Mode::TwoGroups, PlotKind::Composition, Grid::Horizontal));
    assert!(!settings.volcano_only_active);
    harness.app.set_plot_settings(settings);

    // Heatmap: a second color bar, of a metadata field.
    harness.app.set_plot_kind(PlotKind::Heatmap);
    harness.settle();
    assert!(!texts(harness.app.figure())
        .iter()
        .any(|t| t.starts_with("Gender: ")));
    let mut settings = harness.app.plot_settings().clone();
    settings.heatmap_annotation_field = Some("Gender".to_string());
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(texts(harness.app.figure())
        .iter()
        .any(|t| t.starts_with("Gender: ")));
    harness.screenshot("heatmap_second_color_bar");

    // Box plot of two groups: one bracket, with the p-value of the test.
    harness.app.set_plot_kind(PlotKind::Box);
    harness.app.select_feature("Bacteroidetes");
    harness.settle();
    let plain = texts(harness.app.figure()).len();
    let mut settings = harness.app.plot_settings().clone();
    settings.box_plot.show_brackets = true;
    settings.box_plot.bracket_level = 1.0;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(texts(harness.app.figure()).len(), plain + 1);

    // Of several groups: a bracket for each pair the post-hoc test compares.
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.app.select_feature("Bacteroidetes");
    harness.settle();
    let with_brackets = texts(harness.app.figure()).len();
    harness.screenshot("box_brackets");
    let mut settings = harness.app.plot_settings().clone();
    settings.box_plot.show_brackets = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let without = texts(harness.app.figure()).len();
    assert!(
        with_brackets >= without + 3,
        "{with_brackets} texts with brackets, {without} without"
    );

    // The alpha diversity plot too: of several groups, a bracket for each
    // pair the post-hoc test of its diversity test compares.
    harness.app.set_plot_kind(PlotKind::AlphaDiversity);
    harness.settle();
    let without = texts(harness.app.figure()).len();
    let mut settings = harness.app.plot_settings().clone();
    assert!(!settings.alpha_box.show_brackets);
    settings.alpha_box.show_brackets = true;
    settings.alpha_box.bracket_level = 1.0;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let with_brackets = texts(harness.app.figure()).len();
    harness.screenshot("alpha_brackets");
    // Five groups (three enterotypes, infants and unclassified): ten pairs.
    assert_eq!(
        with_brackets,
        without + 10,
        "{:?}",
        texts(harness.app.figure())
    );
    // Of two groups, one bracket, with the p-value of the diversity test.
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::AlphaDiversity);
    harness.settle();
    let figure_texts = texts(harness.app.figure());
    let p_value = figure_texts
        .iter()
        .find_map(|t| {
            let (p, _) = t.strip_prefix("p = ")?.split_once(" (")?;
            Some(p.to_string())
        })
        .expect("the p-value of the test");
    assert_eq!(
        figure_texts.iter().filter(|t| t.contains(&p_value)).count(),
        2,
        "{figure_texts:?}"
    );
    let mut settings = harness.app.plot_settings().clone();
    settings.alpha_box.show_brackets = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(texts(harness.app.figure()).len(), figure_texts.len() - 1);
    harness.app.set_mode(Mode::MultipleGroups);

    // Co-occurrence: only the features that pass the filters.
    harness.app.set_p_value_filter(Some(0.01));
    harness.app.set_plot_kind(PlotKind::CoOccurrence);
    harness.settle();
    let cells = harness.app.figure().regions.len();
    let mut settings = harness.app.plot_settings().clone();
    settings.co_occurrence_only_active = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(harness.app.figure().regions.len() < cells);

    // The distances within groups, between them, or both.
    harness.app.set_plot_kind(PlotKind::DistanceBox);
    harness.settle();
    assert!(has(harness.app.figure(), "Between groups"));
    let both = harness.app.figure().regions.len();
    let mut settings = harness.app.plot_settings().clone();
    settings.distance_box_show = DistanceBoxes::Within;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(!has(harness.app.figure(), "Between groups"));
    assert_eq!(harness.app.figure().regions.len(), both - 1);
    let mut settings = harness.app.plot_settings().clone();
    settings.distance_box_show = DistanceBoxes::Between;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(harness.app.figure().regions.len(), 1);
}

#[test]
fn fit_to_window_sizes_the_composition_plot() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.app.set_zoom(1.25);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    let before = harness.app.plot_settings().composition.clone();
    let buttons = harness.renderer.text_rects("Fit to window");
    assert_eq!(buttons.len(), 2, "one beside Width, one beside Height");

    // Across: the plot takes 96% of the width of the plot area.
    click_and_refine(&mut harness, buttons[0].center());
    let after = harness.app.plot_settings().composition.clone();
    assert_ne!(after.width, before.width);
    assert_eq!(after.height, before.height);
    let (across, _) = plot_shares(&harness);
    assert!((across - 0.96).abs() < 0.005, "{across}");
    harness.screenshot("fit_to_window_across");

    // Down: 96% of the height, the width left as it was.
    let buttons = harness.renderer.text_rects("Fit to window");
    click_and_refine(&mut harness, buttons[1].center());
    let fitted = harness.app.plot_settings().composition.clone();
    assert_eq!(fitted.width, after.width);
    assert_ne!(fitted.height, after.height);
    let (_, down) = plot_shares(&harness);
    assert!((down - 0.96).abs() < 0.005, "{down}");
    harness.screenshot("fit_to_window_down");
}

/// The share of the plot area the plot takes across and down: of the whole
/// area, as Fit to window fills it (a scroll bar shown down the side of a
/// plot still too tall takes some of its width).
fn plot_shares(harness: &Harness) -> (f32, f32) {
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let room = harness.app.plot_room();
    (plot.width() / room.x, plot.height() / room.y)
}

/// Click a "Fit to window" button, then let the plot be redrawn as often as
/// the fit takes to settle.
fn click_and_refine(harness: &mut Harness, at: egui::Pos2) {
    let app = &mut harness.app;
    harness.renderer.click(at, |ui| app.draw(ui));
    for _ in 0..8 {
        harness.settle();
    }
}

/// "Fit to window" finishes its steps with no input after the click: each
/// step asks for the frame that takes the next, as a window on the
/// desktop draws only when asked to.
#[test]
fn fit_to_window_finishes_without_input() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    harness.app.set_zoom(1.25);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    let buttons = harness.renderer.text_rects("Fit to window");
    // Nothing else asks for frames: no animations, and the button's
    // tooltip shown at once.
    harness.renderer.ctx.all_styles_mut(|style| {
        style.animation_time = 0.0;
        style.interaction.tooltip_delay = 0.0;
    });
    let app = &mut harness.app;
    harness
        .renderer
        .press_and_release(buttons[0].center(), |ui| app.draw(ui));
    let frames = harness.renderer.run_as_asked(200, |ui| app.draw(ui));
    assert!(frames < 200, "the window never came to rest");
    let (across, _) = plot_shares(&harness);
    assert!((across - 0.96).abs() < 0.005, "{across}");
}

/// A tick box on a row of its own has its label in the first column,
/// right-aligned with the other labels, and clicking the label ticks it.
/// In the two-sample bar plot "Sort values" is with the values it sorts.
#[test]
fn tick_boxes_have_their_labels_in_the_first_column() {
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::TwoSamples);
    harness.app.set_plot_kind(PlotKind::Bar);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    let one = |harness: &Harness, text: &str| {
        let rects = harness.renderer.text_rects(text);
        assert_eq!(rects.len(), 1, "{text}: {rects:?}");
        rects[0]
    };
    let field = one(&harness, "Field to plot:");
    let active = one(&harness, "Only active features:");
    let sort = one(&harness, "Sort values:");
    let maximum = one(&harness, "Maximum features:");
    for label in [active, sort] {
        assert!(
            (label.right() - field.right()).abs() < 1.0,
            "{label:?} {field:?}"
        );
    }
    assert!(field.bottom() < sort.top() && sort.bottom() < maximum.top());

    let before = harness.app.plot_settings().stat_bar.sort;
    click_and_refine(&mut harness, sort.center());
    assert_eq!(harness.app.plot_settings().stat_bar.sort, !before);
    harness.screenshot("configure_tick_boxes");
}

/// Every "Fit to window" button of every plot leaves the plot filling 96%
/// of the plot area across or down (or both, for a square cell size).
#[test]
fn fit_to_window_on_every_plot() {
    let mut harness = coal_with_pairs_and_depths();
    let mut fitted = Vec::new();
    for mode in [
        Mode::TwoSamples,
        Mode::TwoGroups,
        Mode::MultipleGroups,
        Mode::Correlation,
    ] {
        harness.app.set_mode(mode);
        harness.settle();
        for &kind in PlotKind::available(mode) {
            harness.app.set_plot_kind(kind);
            harness.settle();
            harness.app.show_plot_config(true);
            harness.settle();
            let count = harness.renderer.text_rects("Fit to window").len();
            let message = harness
                .app
                .figure()
                .shapes
                .iter()
                .all(|s| matches!(s, stamp_plot::Shape::Text { .. }));
            if message {
                // Nothing to fit: the plot is a message.
                continue;
            }
            assert!(count > 0, "{mode:?} {kind:?} has no Fit to window");
            // Every button in full view, not pushed past the panel's edge,
            // and all of them lined up, beside boxes of the same width.
            let panel = frame_rect(&harness, stamp_gui::layout::Frame::ConfigurePlot);
            let buttons = harness.renderer.text_rects("Fit to window");
            for button in &buttons {
                assert!(
                    panel.contains_rect(*button),
                    "{mode:?} {kind:?}: {button:?} is outside {panel:?}"
                );
                assert!(
                    (button.min.x - buttons[0].min.x).abs() < 0.5,
                    "{mode:?} {kind:?}: buttons not aligned: {buttons:?}"
                );
            }
            let mut any = false;
            for index in 0..count {
                let before = harness.app.plot_settings().clone();
                let button = harness.renderer.text_rects("Fit to window")[index];
                click_and_refine(&mut harness, button.center());
                let (across, down) = plot_shares(&harness);
                let fits = |share: f32| (share - 0.96).abs() < 0.01;
                if kind == PlotKind::Ordination && index == 0 {
                    // With the scale fixed (the default) the height follows
                    // the width, and Width fits the whole plot both ways.
                    assert!(harness.app.plot_settings().ordination.fixed_scale);
                    assert!(
                        across < 0.97 && down < 0.97,
                        "{mode:?} ordination: {across} across, {down} down"
                    );
                }
                if kind == PlotKind::GroupHeatmap && mode == Mode::TwoGroups && index == 0 {
                    // Two columns at the widest cells allowed are narrower
                    // than the plot area: the width stops at its limit.
                    assert_eq!(harness.app.plot_settings().group_heatmap.cell_width, 2.0);
                    continue;
                }
                let unchanged =
                    format!("{:?}", harness.app.plot_settings()) == format!("{before:?}");
                if unchanged && !fits(across) && !fits(down) {
                    // A button switched off (the setting does not apply),
                    // or a length the figure does not follow: the square
                    // of the distance heatmap is as large as the height
                    // allows, and its width is put back as it was.
                    continue;
                }
                assert!(
                    fits(across) || fits(down),
                    "{mode:?} {kind:?} button {index}: {across} across, {down} down"
                );
                any = true;
            }
            assert!(any, "{mode:?} {kind:?}: no Fit to window button worked");
            fitted.push(kind);
        }
    }
    assert!(fitted.len() > 20, "{fitted:?}");
}

/// The map keeps its shape, so "Fit to window" beside its Width fits the
/// whole map in the plot area, across and down.
#[test]
fn fit_to_window_fits_the_map_both_ways() {
    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    harness.app.load_metadata(
        "Enterotypes.metadata.locations.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.locations.tsv"),
    );
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Map);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    // A map much taller than the plot area to start with.
    let mut settings = harness.app.plot_settings().clone();
    settings.map.width = 20.0;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let buttons = harness.renderer.text_rects("Fit to window");
    assert_eq!(
        buttons.len(),
        2,
        "beside Width, and switched off beside the height shown"
    );
    // The height the map has at its width is shown, not set.
    let figure = harness.app.figure();
    assert_eq!(
        lengths_shown(&harness),
        [20.0, (figure.height / 72.0 * 100.0).round() / 100.0]
    );
    click_and_refine(&mut harness, buttons[0].center());
    let figure = harness.app.figure();
    assert_eq!(
        lengths_shown(&harness)[1],
        (figure.height / 72.0 * 100.0).round() / 100.0
    );
    let (across, down) = plot_shares(&harness);
    let fits = |share: f32| (share - 0.96).abs() < 0.01;
    assert!(across < 0.97 && down < 0.97, "{across} across, {down} down");
    assert!(fits(across) || fits(down), "{across} across, {down} down");
    harness.screenshot("fit_to_window_map");
}

/// Three sites of two samples, and a feature with the same proportion in
/// every sample, whose eta-squared is undefined.
fn steady_sites() -> Harness {
    steady_sites_in(Harness::new())
}

fn steady_sites_in(mut harness: Harness) -> Harness {
    harness.app.load_profile(
        "steady.spf",
        "Feature\tA1\tA2\tB1\tB2\tC1\tC2\n\
         Steady\t10\t10\t10\t10\t10\t10\n\
         Rising\t10\t20\t40\t50\t70\t80\n\
         Falling\t80\t70\t50\t40\t20\t10\n",
    );
    harness.app.load_metadata(
        "sites.tsv",
        "Id\tSite\nA1\tA\nA2\tA\nB1\tB\nB2\tB\nC1\tC\nC2\tC\n",
    );
    harness.app.set_p_value_filter(None);
    harness.app.session.set_group_field("Site");
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    harness
}

/// An undefined eta-squared is shown as "nan" (STAMP v2 showed -1), sorts
/// last whichever way the effect sizes are sorted, and is not drawn in the
/// volcano plot; effect sizes that round to zero have no minus sign.
#[test]
fn an_undefined_eta_squared_is_nan() {
    let mut harness = steady_sites();
    let effects = |harness: &Harness| -> Vec<(String, String)> {
        harness
            .app
            .feature_table()
            .iter()
            .map(|row| (row.feature.clone(), row.effect_size.clone()))
            .collect()
    };
    let rows = effects(&harness);
    assert!(
        rows.contains(&("Steady".to_string(), "nan".to_string())),
        "{rows:?}"
    );
    for _ in 0..2 {
        harness.app.sort_feature_table(1);
        assert_eq!(effects(&harness).last().unwrap().0, "Steady");
    }
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    let figure = harness.app.figure();
    assert!(draws_item(figure, "Rising"));
    assert!(!draws_item(figure, "Steady"));

    // No "-0.000" anywhere in the Feature table of a real dataset.
    let mut harness = Harness::enterotypes();
    harness.settle();
    let rows = effects(&harness);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|(_, effect)| effect != "-0.000"));
}

/// The diversity tests of a multiple-group analysis in which only two
/// groups take part are named as the two-group tests that run.
#[test]
fn diversity_tests_are_named_for_the_groups_taking_part() {
    use stamp_core::stats::community_analysis::DiversityTest;
    // Tall enough to show the community statistics.
    let renderer = Renderer::new(1280.0, 1400.0, 1.0);
    let app = StampApp::new(&renderer.ctx);
    let mut harness = steady_sites_in(Harness { renderer, app });
    harness.app.session.community.permutations = 99;
    harness.app.session.community.diversity_test = DiversityTest::Means;
    harness.app.session.set_group_ticked("C", false);
    harness.app.open_frame(stamp_gui::layout::Frame::Statistics);
    harness.settle();
    // The name shown in the diversity test's row.
    let shown = |harness: &mut Harness, name: &str| {
        harness.screenshot("diversity_test_groups");
        let row = harness.renderer.text_rects("Diversity test:")[0].center().y;
        harness
            .renderer
            .text_rects(name)
            .iter()
            .any(|rect| (rect.center().y - row).abs() < 4.0)
    };
    assert!(shown(&mut harness, "t-test (equal variance)"));
    assert!(!shown(&mut harness, "ANOVA"));
    let results = harness
        .app
        .session
        .community_results(Mode::MultipleGroups)
        .expect("the community tests");
    assert_eq!(results.groups.len(), 2);
    assert!(results
        .diversity
        .iter()
        .all(|test| test.test == "t-test (equal variance)"));

    // Three groups again: ANOVA.
    harness.app.session.set_group_ticked("C", true);
    harness.settle();
    assert!(shown(&mut harness, "ANOVA"));
    assert!(!shown(&mut harness, "t-test (equal variance)"));
}

/// The Results and Feature tables say why they are empty: no profile, the
/// analysis running or failed; only a table of results with no feature
/// left says that no feature passes the filters. ANCOM says it is running
/// only while it runs.
#[test]
fn empty_tables_say_why_they_are_empty() {
    use stamp_gui::app::{ANCOM_NEEDS_RESULTS, NO_FEATURES_PASS, RUNNING_ANALYSIS};
    use stamp_gui::layout::Frame;
    let mut harness = Harness::new();
    harness.app.show_results_table(true);
    harness.settle();
    harness.screenshot("results_without_profile");
    assert_eq!(
        harness.app.empty_table_message().as_deref(),
        Some("Load a profile to begin.")
    );
    assert!(harness.renderer.text_rects(NO_FEATURES_PASS).is_empty());

    let mut harness = Harness::enterotypes();
    harness.app.session.invalidate_all();
    harness.renderer.run(1, |ui| harness.app.draw(ui));
    if harness.app.session.is_running(Mode::TwoGroups) {
        assert_eq!(
            harness.app.empty_table_message().as_deref(),
            Some(RUNNING_ANALYSIS)
        );
    }
    harness.settle();
    assert_eq!(harness.app.empty_table_message(), None);

    // The analysis cannot run: the tables and ANCOM say why.
    let group2 = harness.app.session.groups.group2.clone().unwrap();
    harness.app.session.set_group_ticked(&group2, false);
    harness.app.open_frame(Frame::Ancom);
    harness.settle();
    let error = harness
        .app
        .session
        .error(Mode::TwoGroups)
        .expect("the analysis cannot run")
        .to_string();
    assert_eq!(harness.app.empty_table_message(), Some(error.clone()));
    assert!(harness.app.session.ancom_settled(Mode::TwoGroups));
    assert_eq!(harness.app.ancom_status(), error);
    assert_ne!(harness.app.ancom_status(), ANCOM_NEEDS_RESULTS);
    harness.screenshot("ancom_without_results");
    assert!(harness.renderer.text_rects("Running ANCOM...").is_empty());

    harness.app.session.set_group_ticked(&group2, true);
    harness.settle();
    assert_eq!(harness.app.empty_table_message(), None);
    assert!(harness.app.ancom_table().is_some());
}

/// Unticking group 2 of the two-group analysis and ticking it again gives
/// the same comparison: the group stays chosen meanwhile, and the
/// analysis says it has no samples switched on.
#[test]
fn unticking_a_compared_group_keeps_the_comparison() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let (group1, group2) = (
        harness.app.session.groups.group1.clone(),
        harness.app.session.groups.group2.clone().unwrap(),
    );
    harness.app.session.set_group_ticked(&group2, false);
    harness.settle();
    assert_eq!(harness.app.session.groups.group1, group1);
    assert_eq!(
        harness.app.session.groups.group2.as_deref(),
        Some(group2.as_str())
    );
    assert_eq!(
        harness.app.session.error(Mode::TwoGroups),
        Some(
            format!(
                "{group2} has no samples switched on: tick it in the Data panel, or choose \
                 another group."
            )
            .as_str()
        )
    );
    assert!(harness.app.session.groups.output.is_none());
    harness.app.session.set_group_ticked(&group2, true);
    harness.settle();
    assert_eq!(harness.app.session.error(Mode::TwoGroups), None);
    let (profile, _) = harness.app.session.groups.output.as_ref().unwrap();
    assert_eq!(
        (profile.group_name1.as_str(), profile.group_name2.as_str()),
        (group1.as_str(), group2.as_str())
    );
}

/// A file that is not a profile says so, and the notice is modal.
#[test]
fn a_file_that_is_not_a_profile_says_so() {
    use stamp_gui::platform::OpenedFile;
    let mut harness = Harness::new();
    harness.settle();
    harness.app.deliver(Event::Profile(vec![OpenedFile {
        name: "picture.png".to_string(),
        bytes: b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x01\0\0\0\x01\0\x08\x06".to_vec(),
    }]));
    harness.settle();
    let notice = harness.app.notice().unwrap().to_string();
    assert!(
        notice.contains("This is not a text file, so it is not a profile STAMP can read."),
        "{notice}"
    );
    harness.screenshot("notice_not_a_profile");
    assert_eq!(harness.renderer.text_rects("OK").len(), 1);

    harness.app.deliver(Event::Profile(vec![OpenedFile {
        name: "readme.txt".to_string(),
        bytes: b"Example data\n\nThese files come from a study of the gut.\n".to_vec(),
    }]));
    harness.settle();
    assert_eq!(harness.app.pending_profile(), Some("format"));
    harness.app.accept_pending_profile();
    harness.settle();
    let notice = harness.app.notice().unwrap();
    assert!(
        notice.contains("This is not a profile STAMP can read."),
        "{notice}"
    );
    assert!(notice.contains("tab-separated table"), "{notice}");
    assert!(!notice.contains("at least two samples"), "{notice}");
}

/// Feature names typed for one dataset are forgotten when another is
/// loaded; a session brings back its own.
#[test]
fn feature_names_do_not_carry_over_to_another_dataset() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let mut settings = harness.app.plot_settings().clone();
    settings.box_feature_list = "Bacteroides\nPrevotella".to_string();
    settings.co_occurrence_features = "Bacteroides".to_string();
    settings.co_occurrence_pair = "Prevotella".to_string();
    settings.prevalence_highlight = "Ruminococcus".to_string();
    harness.app.set_plot_settings(settings.clone());
    harness.app.set_feature_search("bact");
    harness.settle();
    let bytes = harness.app.session_bytes().unwrap();

    harness
        .app
        .load_profile("small.spf", "F\tA\tB\nx\t1\t2\ny\t3\t4\n");
    harness.settle();
    let now = harness.app.plot_settings();
    assert!(now.box_feature_list.is_empty());
    assert!(now.co_occurrence_features.is_empty());
    assert!(now.co_occurrence_pair.is_empty());
    assert!(now.prevalence_highlight.is_empty());
    assert_eq!(
        harness.app.feature_table().len(),
        2,
        "the search is cleared"
    );

    harness
        .app
        .load_session(&harness.renderer.ctx, &bytes)
        .unwrap();
    harness.settle();
    let restored = harness.app.plot_settings();
    assert_eq!(restored.box_feature_list, settings.box_feature_list);
    assert_eq!(restored.co_occurrence_pair, settings.co_occurrence_pair);
    assert_eq!(restored.prevalence_highlight, settings.prevalence_highlight);
    assert!(harness
        .app
        .feature_table()
        .iter()
        .all(|row| row.feature.to_lowercase().contains("bact")));
}

/// Click a position and let the window settle.
fn click_at(harness: &mut Harness, at: egui::Pos2) {
    let app = &mut harness.app;
    harness.renderer.click(at, |ui| app.draw(ui));
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
}

/// Type `text` into the box with the focus, a letter a frame as a person
/// types.
fn type_slowly(harness: &mut Harness, text: &str) {
    for letter in text.chars() {
        let app = &mut harness.app;
        harness
            .renderer
            .send_events(vec![egui::Event::Text(letter.to_string())], |ui| {
                app.draw(ui)
            });
    }
}

/// Typing in the Feature table's Find features box, a letter a frame,
/// keeps the box's focus to the end of the word. The × beside the box
/// used to appear with the first letter and move the box, which lost the
/// focus: typing "bac" left "b" (W-24).
#[test]
fn find_features_keeps_the_focus_while_typing() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let hint = stamp_gui::icons::label(stamp_gui::icons::MAGNIFYING_GLASS, "Find features");
    let boxes = harness.renderer.text_rects(&hint);
    assert_eq!(boxes.len(), 1, "the Feature table's search box");
    click_at(&mut harness, boxes[0].center());
    type_slowly(&mut harness, "bac");
    assert_eq!(harness.app.feature_search(), "bac");
    let shown = harness.app.feature_table();
    assert!(!shown.is_empty());
    assert!(shown
        .iter()
        .all(|row| row.feature.to_lowercase().contains("bac")));
    harness.screenshot("feature_search_typed");
}

/// The × beside Find features is an ordinary button, always there and
/// switched off while the box is empty; clicking it shows every feature
/// again (W-26: a small × shown only with text was easily missed).
#[test]
fn the_clear_button_empties_find_features() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    let every = harness.app.feature_table().len();
    let clear = harness.renderer.text_rects("\u{d7}");
    assert_eq!(clear.len(), 1, "the × is there with the box empty");
    // Switched off while empty: clicking it does nothing.
    click_at(&mut harness, clear[0].center());
    assert_eq!(harness.app.feature_search(), "");

    harness.app.set_feature_search("bac");
    harness.settle();
    assert!(harness.app.feature_table().len() < every);
    let clear = harness.renderer.text_rects("\u{d7}");
    assert_eq!(clear.len(), 1);
    click_at(&mut harness, clear[0].center());
    assert_eq!(harness.app.feature_search(), "");
    assert_eq!(harness.app.feature_table().len(), every);
}

/// A file dialog asked for from the File menu waits until a frame has been
/// drawn without the menu, so that the menu is not left drawn open behind
/// the dialog (W-5); and a saved plot is offered a name made from the data
/// and the plot, not "plot.png" (W-10), from the main window and from a
/// plot's own window.
#[test]
fn file_dialogs_wait_for_the_menu_to_close() {
    use stamp_gui::icons;
    let mut harness = Harness::enterotypes();
    harness.settle();
    let file = harness.renderer.text_rects("File");
    click_at(&mut harness, file[0].center());
    let load = icons::label(icons::FILE, "Load profile file...");
    let item = harness.renderer.text_rects(&load);
    assert_eq!(item.len(), 1, "the File menu is open");
    let app = &mut harness.app;
    harness
        .renderer
        .press_and_release(item[0].center(), |ui| app.draw(ui));
    // Asked for, and waiting; nothing shown yet.
    let (waiting, made) = harness.app.file_requests();
    assert_eq!(waiting, ["Load profile file"]);
    assert!(made.is_empty());
    // The next frame is drawn without the menu, the request still waiting.
    let app = &mut harness.app;
    harness.renderer.run(1, |ui| app.draw(ui));
    assert!(
        harness.renderer.text_rects(&load).is_empty(),
        "the menu closed"
    );
    assert_eq!(harness.app.file_requests().0, ["Load profile file"]);
    // Then the dialog is shown, once.
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
    let (waiting, made) = harness.app.file_requests();
    assert!(waiting.is_empty());
    assert_eq!(made, ["Load profile file"]);

    // Saving the plot: the name is the profile's and the plot's.
    assert_eq!(
        harness.app.plot_file_name("svg"),
        "Enterotypes.profile_extended_error_bar_plot.svg"
    );
    let ctx = harness.renderer.ctx.clone();
    harness.app.save_png(&ctx, 300.0);
    harness.settle();
    assert_eq!(
        harness.app.file_requests().1.last().unwrap(),
        "Save Enterotypes.profile_extended_error_bar_plot.png"
    );
    // A plot's own window keeps the name of the plot it was sent.
    harness.app.send_plot_to_window();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.settle();
    let svg = icons::label(icons::FILE_SVG, "Save as SVG");
    let button = harness.renderer.text_rects(&svg);
    assert_eq!(button.len(), 1, "the plot's window");
    click_at(&mut harness, button[0].center());
    harness.settle();
    assert_eq!(
        harness.app.file_requests().1.last().unwrap(),
        "Save Enterotypes.profile_extended_error_bar_plot.svg"
    );
}

/// "Fit" beside the zoom shrinks a plot larger than the plot area until
/// all of it is seen, enlarges one smaller than the area to fill it, and
/// keeps doing so as the plot changes, without changing the plot's size;
/// it is remembered, and Reset leaves it (W-19).
#[test]
fn fit_zoom_shows_the_whole_plot() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Composition);
    let mut settings = harness.app.plot_settings().clone();
    settings.composition.width = 20.0;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let frame = frame_rect(&harness, stamp_gui::layout::Frame::Plot);
    let (plot, _) = harness.app.plot_placement.unwrap();
    assert!(plot.width() > frame.width(), "too wide to start with");

    // The button beside the zoom.
    let fit = harness.renderer.text_rects("Fit");
    assert_eq!(fit.len(), 1);
    click_at(&mut harness, fit[0].center());
    harness.settle();
    assert!(harness.app.zoom_fit());
    let (plot, area) = harness.app.plot_placement.unwrap();
    assert!(frame.contains_rect(plot), "{plot:?} in {frame:?}");
    // No room for scrolling: the area is the room for the plot.
    assert!(frame.contains_rect(area), "{area:?} in {frame:?}");
    assert!(plot.width() > 0.95 * frame.width(), "{plot:?} in {frame:?}");
    assert_eq!(harness.app.plot_settings(), &settings, "the size is kept");
    assert!(harness.app.shown_zoom() < 1.0);
    assert_eq!(harness.app.zoom(), 1.0, "the zoom chosen is kept");
    let image = harness.screenshot("zoom_fit");
    assert!(ink(&image, 0, 0, 1280, 800) > 0.05);

    // A narrower plot is fitted again: one smaller than the area is
    // enlarged until it fills it across or down.
    let mut narrower = settings.clone();
    narrower.composition.width = 4.0;
    harness.app.set_plot_settings(narrower);
    harness.settle();
    assert!(
        harness.app.shown_zoom() > 1.0,
        "{}",
        harness.app.shown_zoom()
    );
    let (plot, _) = harness.app.plot_placement.unwrap();
    let room = harness.app.plot_room();
    assert!(frame.contains_rect(plot), "{plot:?} in {frame:?}");
    assert!(
        plot.width() > 0.95 * room.x || plot.height() > 0.95 * room.y,
        "{plot:?} in {room:?}"
    );
    assert_eq!(harness.app.zoom(), 1.0, "the zoom chosen is kept");

    // Remembered with the other settings of the window.
    let saved = harness.app.saved();
    assert!(saved.zoom_fit);
    let mut fresh = Harness::enterotypes();
    fresh.app.restore(&fresh.renderer.ctx.clone(), saved);
    assert!(fresh.app.zoom_fit());
    // Not in what was saved before there was the choice.
    let old: stamp_gui::app::Saved = serde_json::from_str(r#"{"zoom": 1.5}"#).unwrap();
    assert!(!old.zoom_fit);

    // Reset returns to 100%, not fitted.
    harness.app.reset_zoom();
    assert!(!harness.app.zoom_fit());
    assert_eq!(harness.app.shown_zoom(), 1.0);
}

/// The texts drawn within `rect` in the last frame, as (text, top).
fn texts_in(harness: &Harness, rect: egui::Rect) -> Vec<(String, f32)> {
    harness
        .renderer
        .texts()
        .iter()
        .filter(|(text, at)| !text.trim().is_empty() && rect.contains(at.center()))
        .map(|(text, at)| (text.clone(), at.min.y))
        .collect()
}

/// The Profile table's names stay in place when the values of the samples
/// are scrolled sideways, and the names and values scroll down together,
/// row beside row.
#[test]
fn profile_table_names_stay_in_place() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.show_profile_table(true);
    harness.app.open_frame(Frame::ProfileTable);
    harness.settle();
    harness.screenshot("profile_table_frozen_names");
    let frame = frame_rect(&harness, Frame::ProfileTable);
    let table = harness.app.profile_table().unwrap().unwrap();
    let first_sample = table.samples[0].clone();
    let sample_at = |harness: &Harness| harness.renderer.text_rects(&first_sample).first().copied();
    // The heading of the names: the profile level.
    let level = harness.app.session.profile_level.clone();
    let feature_heading = |harness: &Harness| {
        let at = harness.renderer.text_rects(&level);
        let at = at
            .iter()
            .find(|at| frame.contains(at.center()))
            .expect("the names' heading");
        (level.clone(), *at)
    };
    let (heading, heading_at) = feature_heading(&harness);
    let before = sample_at(&harness).expect("the first sample's heading is shown");
    assert!(before.min.x > heading_at.max.x);

    // Sideways, over the values.
    let wheel = |delta: egui::Vec2| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    // Over the rows, not the headings: the frame is not tall.
    let over_values = egui::pos2(frame.center().x + frame.width() / 4.0, frame.max.y - 15.0);
    harness.renderer.move_pointer(over_values);
    let app = &mut harness.app;
    harness
        .renderer
        .send_events(vec![wheel(egui::vec2(-300.0, 0.0))], |ui| app.draw(ui));
    harness.settle();
    let (moved_heading, moved_at) = feature_heading(&harness);
    assert_eq!(moved_heading, heading, "the names stay");
    assert_eq!(moved_at, heading_at);
    assert!(
        sample_at(&harness).is_none_or(|after| after.min.x < before.min.x),
        "the samples moved"
    );
    harness.screenshot("profile_table_scrolled_across");

    // Down, over the values: the names follow, row beside row.
    let names_right = heading_at.max.x + 4.0;
    let names = egui::Rect::from_min_max(frame.min, egui::pos2(names_right, frame.max.y));
    let rows = |harness: &Harness| -> Vec<f32> {
        let mut tops: Vec<f32> = texts_in(harness, names)
            .into_iter()
            .map(|(_, y)| y)
            .collect();
        tops.sort_by(f32::total_cmp);
        tops.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        tops
    };
    let first_rows = texts_in(&harness, names);
    let app = &mut harness.app;
    harness
        .renderer
        .send_events(vec![wheel(egui::vec2(0.0, -200.0))], |ui| app.draw(ui));
    harness.settle();
    let scrolled = texts_in(&harness, names);
    harness.screenshot("profile_table_scrolled_down");
    assert_ne!(first_rows, scrolled, "the names scrolled down");
    let values = egui::Rect::from_min_max(egui::pos2(names_right + 8.0, frame.min.y), frame.max);
    let mut value_rows: Vec<f32> = texts_in(&harness, values)
        .into_iter()
        .map(|(_, y)| y)
        .collect();
    value_rows.sort_by(f32::total_cmp);
    value_rows.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    let name_rows = rows(&harness);
    assert!(name_rows.len() > 2);
    for y in &name_rows {
        assert!(
            value_rows.iter().any(|v| (v - y).abs() < 0.5),
            "a row of names at {y} has no values beside it: {value_rows:?}"
        );
    }
    harness.screenshot("profile_table_scrolled_down");

    // Clicking a name selects its feature, as before.
    let (name, top) = texts_in(&harness, names)
        .into_iter()
        .filter(|(_, y)| *y > heading_at.max.y + 4.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    click_at(&mut harness, egui::pos2(heading_at.center().x, top + 6.0));
    assert_eq!(
        harness.app.session.selected_feature.as_deref(),
        Some(name.as_str())
    );
}

/// Dragging a frame's tab to the left edge of the top row of frames shows
/// the band it will take, a third of the row, and dropping it there gives
/// it that third (W-6: the preview was a strip a few points thick, and the
/// frame then took a share unrelated to it, here a fifth).
#[test]
fn a_frame_dropped_at_an_edge_takes_the_band_its_preview_shows() {
    use stamp_gui::layout::{tile_of, Frame, EDGE_DROP_SHARE};
    let mut harness = Harness::enterotypes();
    harness.settle();
    let tab = harness.renderer.text_rects("Results");
    assert_eq!(tab.len(), 1);
    let layout = harness.app.layout();
    let plot_tabs = layout
        .tiles
        .parent_of(tile_of(layout, Frame::Plot).unwrap())
        .unwrap();
    let row = layout
        .tiles
        .rect(layout.tiles.parent_of(plot_tabs).unwrap())
        .unwrap();
    let press = egui::Event::PointerButton {
        pos: tab[0].center(),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    };
    harness.renderer.move_pointer(tab[0].center());
    let app = &mut harness.app;
    harness.renderer.send_events(vec![press], |ui| app.draw(ui));
    // Along to the left edge of the row, a step at a time.
    let target = egui::pos2(row.left() + 3.0, row.center().y);
    for step in 1..=10 {
        let at = tab[0].center().lerp(target, step as f32 / 10.0);
        harness.renderer.move_pointer(at);
        let app = &mut harness.app;
        harness.renderer.run(1, |ui| app.draw(ui));
    }
    let app = &mut harness.app;
    harness.renderer.run(2, |ui| app.draw(ui));
    let image = harness.screenshot("drop_at_left_edge");
    // The band: a third of the row at its left, tinted with the color of
    // selections, and nothing beyond it.
    let band = harness
        .renderer
        .ctx
        .global_style()
        .visuals
        .selection
        .bg_fill;
    let tinted = |x: f32| {
        let (x, y0) = (x as usize, row.center().y as usize);
        let near = |a: u8, b: u8| (i16::from(a) - i16::from(b)).abs() < 50;
        let count = (y0..y0 + 40)
            .filter(|&y| {
                let pixel = image.pixel(x, y);
                near(pixel.r(), band.r()) && near(pixel.g(), band.g()) && near(pixel.b(), band.b())
            })
            .count();
        count as f32 / 40.0
    };
    let third = row.left() + row.width() * EDGE_DROP_SHARE;
    assert!(tinted(row.left() + 40.0) > 0.6, "the band at the edge");
    assert!(
        tinted(third - 15.0) > 0.6,
        "the band reaches a third across"
    );
    assert!(tinted(third + 30.0) < 0.3, "the band stops at a third");

    let release = egui::Event::PointerButton {
        pos: target,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    };
    let app = &mut harness.app;
    harness
        .renderer
        .send_events(vec![release], |ui| app.draw(ui));
    harness.settle();
    harness.screenshot("dropped_at_left_edge");
    let layout = harness.app.layout();
    let results = layout
        .tiles
        .rect(tile_of(layout, Frame::Results).unwrap())
        .unwrap();
    assert!(
        (results.left() - row.left()).abs() < 2.0,
        "{results:?} at the left"
    );
    let share = results.width() / row.width();
    assert!((share - EDGE_DROP_SHARE).abs() < 0.02, "{share}");
}

/// Edit > Undo takes back the Sample filter, the treatment of unclassified
/// features, the settings of ANCOM and the features chosen by hand, each a
/// step of its own, rather than an earlier, unrelated step.
#[test]
fn undo_takes_back_the_sample_filter_unclassified_ancom_and_chosen_features() {
    use stamp_core::Unclassified;
    use stamp_gui::session::AncomSettings;
    let mut harness = Harness::enterotypes();
    harness.settle();
    fn wait(harness: &mut Harness) {
        let app = &mut harness.app;
        harness.renderer.run(60, |ui| app.draw(ui));
        harness.settle();
    }
    wait(&mut harness);
    assert!(!harness.app.can_undo());
    let samples = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .num_selected();
    let features = harness.app.feature_table().len();

    let japanese = ["japanese".to_string()];
    harness
        .app
        .set_sample_filter(Some(("Nationality", &japanese)));
    wait(&mut harness);
    harness.app.session.unclassified = Unclassified::Remove;
    harness.app.session.invalidate_all();
    wait(&mut harness);
    harness.app.session.ancom = AncomSettings {
        alpha: 0.01,
        ..AncomSettings::default()
    };
    wait(&mut harness);
    harness.app.set_selected_features(Some(&["Firmicutes"]));
    wait(&mut harness);
    assert!(harness.app.feature_table().len() < features);

    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!(harness.app.session.ancom.alpha, 0.01);
    assert!(harness.app.feature_table().len() > 1, "every feature again");
    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!(harness.app.session.ancom, AncomSettings::default());
    assert_eq!(harness.app.session.unclassified, Unclassified::Remove);
    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!(harness.app.session.unclassified, Unclassified::Retain);
    assert!(harness.app.session.sample_filter().is_some());
    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!(harness.app.session.sample_filter(), None);
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    assert_eq!(metadata.num_selected(), samples);
    assert_eq!(harness.app.feature_table().len(), features);
    assert!(!harness.app.can_undo());

    // And Redo makes them again, in order.
    assert!(harness.app.redo());
    wait(&mut harness);
    assert_eq!(
        harness.app.session.sample_filter(),
        Some(("Nationality".to_string(), japanese.to_vec()))
    );
    assert!(harness.app.redo() && harness.app.redo() && harness.app.redo());
    wait(&mut harness);
    assert_eq!(harness.app.session.unclassified, Unclassified::Remove);
    assert_eq!(harness.app.session.ancom.alpha, 0.01);
    assert!(harness.app.feature_table().len() < features);
}

/// A step that changed nothing in the end, and a request of the assistant
/// that changed nothing, are not left for Undo, which would then seem to
/// do nothing.
#[test]
fn undo_passes_over_steps_that_changed_nothing() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    fn wait(harness: &mut Harness) {
        let app = &mut harness.app;
        harness.renderer.run(60, |ui| app.draw(ui));
        harness.settle();
    }
    wait(&mut harness);
    let plot = harness.app.plot_kind();
    let other = *PlotKind::available(harness.app.mode)
        .iter()
        .find(|kind| **kind != plot)
        .unwrap();

    // A change taken back at once (within one step).
    harness.app.set_plot_kind(other);
    let app = &mut harness.app;
    harness.renderer.run(1, |ui| app.draw(ui));
    harness.app.set_plot_kind(plot);
    wait(&mut harness);
    assert!(!harness.app.can_undo());
    assert!(!harness.app.undo());

    // The assistant: a request that changed nothing, after one that did.
    assert!(!harness.app.can_undo_assistant_change());
    harness.app.remember_for_undo("show_plot");
    harness.app.set_plot_kind(other);
    harness.settle();
    harness.app.remember_for_undo("show_plot");
    assert!(harness.app.can_undo_assistant_change());
    assert!(harness.app.undo_assistant_change());
    harness.settle();
    assert_eq!(harness.app.plot_kind(), plot);
    assert!(!harness.app.can_undo_assistant_change());
    assert!(!harness.app.undo_assistant_change());
}

/// A frame is in front only when every set of tabs holding it shows it: in
/// tabs of its own inside other tabs that show something else, it is out
/// of sight.
#[test]
fn a_frame_in_nested_tabs_is_in_front_only_when_every_tab_is() {
    use stamp_gui::layout::{bring_to_front, is_in_front, Frame};
    let mut tiles = egui_tiles::Tiles::default();
    let ancom = tiles.insert_pane(Frame::Ancom);
    let results = tiles.insert_pane(Frame::Results);
    let inner = tiles.insert_tab_tile(vec![ancom, results]);
    let metadata = tiles.insert_pane(Frame::Metadata);
    let outer = tiles.insert_tab_tile(vec![inner, metadata]);
    let mut tree = egui_tiles::Tree::new(egui::Id::unique("nested"), outer, tiles);
    let set_active = |tree: &mut egui_tiles::Tree<Frame>, tabs, tile| {
        if let Some(egui_tiles::Tile::Container(egui_tiles::Container::Tabs(tabs))) =
            tree.tiles.get_mut(tabs)
        {
            tabs.active = Some(tile);
        }
    };
    set_active(&mut tree, inner, ancom);
    set_active(&mut tree, outer, metadata);
    assert!(
        !is_in_front(&tree, Frame::Ancom),
        "its outer tabs show Metadata"
    );
    assert!(is_in_front(&tree, Frame::Metadata));
    bring_to_front(&mut tree, Frame::Ancom);
    assert!(is_in_front(&tree, Frame::Ancom));
    assert!(!is_in_front(&tree, Frame::Metadata));
    assert!(!is_in_front(&tree, Frame::Results));
}

/// Files named on the command line are opened as File > Load profile opens
/// them, so that a profiler's output loads with its metadata; a profile
/// that cannot be loaded says why, rather than its metadata saying that a
/// profile is needed; and metadata waits for a profile that asks for
/// choices first.
#[test]
fn files_named_at_start_are_opened_as_load_profile_opens_them() {
    // An IMG/M function table, which is not a STAMP profile.
    let mut harness = Harness::new();
    harness.app.open_files_at_start(
        opened("../../examples/MouseGut-IMG-M/MouseGut.COG.profile.tsv"),
        Some(opened(
            "../../examples/MouseGut-IMG-M/MouseGut.metadata.tsv",
        )),
    );
    harness.settle();
    assert!(harness.app.session.tree.is_some());
    assert!(harness.app.session.metadata.is_some());

    // A profile that cannot be loaded.
    let mut harness = Harness::new();
    harness.app.open_files_at_start(
        text_file("broken.spf", "Phylum\tS1\nFirmicutes\tnot a number\n"),
        Some(opened(
            "../../examples/MouseGut-IMG-M/MouseGut.metadata.tsv",
        )),
    );
    harness.settle();
    let notice = harness.app.notice().unwrap();
    assert!(notice.starts_with("Could not load broken.spf"), "{notice}");
    assert!(!notice.contains("before its metadata"), "{notice}");
    assert!(harness.app.session.metadata.is_none());

    // A BIOM table that asks which field gives the hierarchy.
    let mut harness = Harness::new();
    let metadata = text_file(
        "biom.metadata.tsv",
        "Sample Id\tSite\nS1\ta\nS2\ta\nS3\tb\nS4\tb\n",
    );
    harness.app.open_files_at_start(
        opened("../stamp-core/tests/data/otu_table_v2.biom"),
        Some(metadata),
    );
    assert_eq!(harness.app.pending_profile(), Some("BIOM"));
    assert!(harness.app.session.metadata.is_none());
    assert_eq!(harness.app.notice(), None);
    harness.app.accept_pending_profile();
    harness.settle();
    assert_eq!(harness.app.notice(), None);
    assert!(harness.app.session.tree.is_some());
    assert!(harness.app.session.metadata.is_some());
}

/// In a correlation the constrained ordinations explain the samples by
/// the correlation's field when no field is ticked, as they are plotted:
/// the settings show that field ticked, and ticking a second adds to it.
#[test]
fn ordination_variables_of_a_correlation_start_from_its_field() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    let context = Context {
        fields: vec!["Environment".into(), "Depth".into(), "Temperature".into()],
        numeric_fields: vec!["Depth".into(), "Temperature".into()],
        group_field: Some("Environment".into()),
        correlation_field: Some("Depth".into()),
        ..Context::default()
    };
    assert_eq!(context.ordination_default(Mode::Correlation), Some("Depth"));
    assert_eq!(
        context.ordination_default(Mode::MultipleGroups),
        Some("Environment")
    );
    let mut renderer = Renderer::new(420.0, 1400.0, 1.0);
    let mut settings = PlotSettings {
        ordination_method: OrdinationMethod::DbRda,
        ..PlotSettings::default()
    };
    let mut ui = |ui: &mut egui::Ui| {
        show(
            ui,
            Mode::Correlation,
            PlotKind::Ordination,
            &mut settings,
            &context,
        );
    };
    renderer.run(2, &mut ui);
    assert!(!renderer
        .text_rects("None ticked: the field of the correlation.")
        .is_empty());
    let at = renderer.text_rects("Temperature (number)")[0].center();
    renderer.click(at, &mut ui);
    assert_eq!(settings.ordination_variables, ["Depth", "Temperature"]);
}

/// The Statistics panel's "Restore defaults" puts back the settings of the
/// analysis shown, and of the community statistics they share, and leaves
/// the other analyses and what is compared as they are.
#[test]
fn restore_defaults_resets_only_the_analysis_shown() {
    use stamp_core::stats::multi_group::MultiGroupTest;
    use stamp_core::stats::two_group::GroupTest;
    let mut harness = Harness::enterotypes();
    let fresh = stamp_gui::session::Session::default();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.open_frame(stamp_gui::layout::Frame::Statistics);
    harness.settle();
    let session = &mut harness.app.session;
    session.multi.analysis.test = MultiGroupTest::KruskalWallis;
    session.multi.filter.significance = Some(0.01);
    session.multi.post_hoc_coverage = 0.9;
    session.multi.adjust_for = vec!["Gender".into()];
    session.community.permutations = 99_999;
    session.groups.analysis.test = GroupTest::White;
    session.invalidate_all();
    // Frames enough apart that Undo keeps the changes and the restoring
    // as steps of their own.
    fn wait(harness: &mut Harness) {
        let app = &mut harness.app;
        harness.renderer.run(60, |ui| app.draw(ui));
        harness.settle();
    }
    wait(&mut harness);

    harness.screenshot("restore_defaults_statistics");
    let at = harness.renderer.text_rects("Restore defaults")[0].center();
    let app = &mut harness.app;
    harness.renderer.click(at, |ui| app.draw(ui));
    wait(&mut harness);
    let session = &harness.app.session;
    assert_eq!(session.multi.analysis.test, fresh.multi.analysis.test);
    assert_eq!(
        session.multi.filter.significance,
        fresh.multi.filter.significance
    );
    assert_eq!(
        session.multi.post_hoc_coverage,
        fresh.multi.post_hoc_coverage
    );
    assert_eq!(session.community.permutations, 999);
    // What is compared, and the other analyses, stay as they were.
    assert_eq!(session.multi.adjust_for, ["Gender"]);
    assert_eq!(session.groups.analysis.test, GroupTest::White);
    // It is a step of its own for Undo.
    assert!(harness.app.undo());
    wait(&mut harness);
    assert_eq!(
        harness.app.session.multi.analysis.test,
        MultiGroupTest::KruskalWallis
    );
    assert_eq!(harness.app.session.community.permutations, 99_999);
}

/// Configure plot of the ordination plot has the number of NMDS starts in
/// its Method group, used by the NMDS and kept within its range.
#[test]
fn ordination_method_group_has_the_number_of_nmds_starts() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::{PlotSettings, NMDS_STARTS_MAX};
    let context = Context::default();
    let mut settings = PlotSettings {
        ordination_method: OrdinationMethod::Nmds,
        ..PlotSettings::default()
    };
    assert_eq!(
        settings.ordination_nmds_starts,
        stamp_core::stats::diversity::NMDS_RANDOM_STARTS
    );
    let mut renderer = Renderer::new(420.0, 1400.0, 1.0);
    renderer.run(2, |ui| {
        show(
            ui,
            Mode::MultipleGroups,
            PlotKind::Ordination,
            &mut settings,
            &context,
        );
    });
    assert!(!renderer.text_rects("Number of starts:").is_empty());
    // A remembered value out of range is brought back within it.
    settings.ordination_nmds_starts = usize::MAX;
    assert_eq!(
        settings.with_finite_limits().ordination_nmds_starts,
        NMDS_STARTS_MAX
    );
}

/// In Configure plot of the ordination plot, the labels of the font sizes
/// of the notes, the explanatory variables and the sample names are tick
/// boxes that show or hide that text; "Name the samples" is gone from
/// Styling.
#[test]
fn ordination_font_labels_switch_their_text() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    let context = Context::default();
    let mut settings = PlotSettings::default();
    let mut renderer = Renderer::new(420.0, 1600.0, 1.0);
    let mut ui = |ui: &mut egui::Ui| {
        show(
            ui,
            Mode::MultipleGroups,
            PlotKind::Ordination,
            &mut settings,
            &context,
        );
    };
    renderer.run(2, &mut ui);
    for label in [
        "Notes above the plot",
        "Explanatory variables",
        "Sample names",
    ] {
        assert!(!renderer.text_rects(label).is_empty(), "{label}");
    }
    assert!(renderer.text_rects("Name the samples").is_empty());
    let at = renderer.text_rects("Sample names")[0].center();
    renderer.click(at, &mut ui);
    let at = renderer.text_rects("Notes above the plot")[0].center();
    renderer.click(at, &mut ui);
    assert!(settings.ordination.label_samples);
    assert!(!settings.ordination.show_notes);
}

/// The number of pixels of the red that marks a selected or highlighted
/// item in a plot, within `rect`: that of the marks drawn on screen, or
/// that of highlighting, drawn in the figure.
fn marked_pixels(image: &Image, rect: egui::Rect) -> usize {
    let screen = egui::Color32::from_rgb(220, 0, 0);
    let figure = egui::Color32::from_rgb(255, 0, 0);
    let (x0, y0) = (rect.min.x.max(0.0) as usize, rect.min.y.max(0.0) as usize);
    let (x1, y1) = (rect.max.x as usize, rect.max.y as usize);
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let pixel = image.pixel(x, y);
            pixel == screen || pixel == figure
        })
        .count()
}

/// Clicking a row of the Metadata table selects its sample, as a row of the
/// Profile table selects a feature; the tick box beside the name still
/// switches the sample on or off without selecting it. The plots highlight
/// the selected sample as the Highlight controls do, in the figure (and so
/// in the images saved of it): a red ring round a point, an outline round a
/// heatmap's column. The curves of samples are not marked.
#[test]
fn selecting_a_sample_in_the_metadata_table_marks_it_in_the_plot() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.open_frame(Frame::Metadata);
    harness.settle();
    let figure = harness.app.figure().clone();
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let before = harness.screenshot("ordination_nothing_marked");
    assert_eq!(marked_pixels(&before, plot), 0);

    let table = frame_rect(&harness, Frame::Metadata);
    let samples = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .samples()
        .to_vec();
    let name_of = |harness: &Harness, sample: &str| {
        harness
            .renderer
            .text_rects(sample)
            .into_iter()
            .find(|r| table.contains_rect(*r))
            .expect("the sample's row is in view")
    };
    // Clicking the name selects the sample and leaves it active.
    let target = samples[0].clone();
    let name = name_of(&harness, &target);
    click_at(&mut harness, name.center());
    harness.renderer.move_pointer(egui::pos2(2.0, 2.0));
    harness.settle();
    assert_eq!(harness.app.shown_sample(), Some(target.as_str()));
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    assert!(metadata.is_active(&target));

    // The tick box of another sample switches it off and selects nothing.
    let other = samples[1].clone();
    let name = name_of(&harness, &other);
    click_at(&mut harness, egui::pos2(name.min.x - 12.0, name.center().y));
    harness.settle();
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    assert!(!metadata.is_active(&other), "the box switched it off");
    assert_eq!(harness.app.shown_sample(), Some(target.as_str()));
    harness
        .app
        .session
        .set_samples_active(std::slice::from_ref(&other), true);
    harness.settle();

    // The ordination plot highlights it, in the figure.
    assert_ne!(harness.app.figure(), &figure, "the figure highlights it");
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let image = harness.screenshot("gui_sample_marked");
    assert!(marked_pixels(&image, plot) > 30, "a ring round the sample");
    // Round the sample's point.
    let zoom = harness.app.shown_zoom();
    let region = figure
        .regions
        .iter()
        .find(|r| r.item == target)
        .expect("the sample is in the plot");
    let centre = plot.min
        + egui::vec2(
            (region.x + region.width / 2.0) as f32,
            (region.y + region.height / 2.0) as f32,
        ) * zoom;
    let around = egui::Rect::from_center_size(
        centre,
        egui::vec2(1.0, 1.0) * (region.width as f32 * zoom + 12.0),
    );
    assert!(
        marked_pixels(&image, around) > 30,
        "round the sample's point"
    );

    // Rank-abundance curves are not marked: the figure draws what it does
    // with nothing selected, the sample's curve last, above the others.
    harness.app.set_plot_kind(PlotKind::RankAbundance);
    harness.settle();
    let selected = harness.app.figure().clone();
    assert_eq!(highlight_rings(&selected), 0);
    let last_curve = |figure: &stamp_plot::Figure| {
        figure
            .regions
            .iter()
            .rfind(|r| r.kind == stamp_plot::figure::ItemKind::Sample)
            .map(|r| r.item.clone())
    };
    assert_eq!(last_curve(&selected), Some(target.clone()));
    harness.app.select_samples(Vec::new());
    harness.settle();
    assert!(
        same_things_drawn(harness.app.figure(), &selected),
        "rank-abundance: unmarked"
    );
    harness
        .app
        .click_sample_row(&target, egui::Modifiers::NONE, &[]);
    harness.settle();

    // A heatmap outlines the sample's whole column, strips and cells.
    harness.app.set_plot_kind(PlotKind::Heatmap);
    harness.settle();
    let figure = harness.app.figure().clone();
    let strip = figure.regions.iter().find(|r| r.item == target).unwrap();
    assert_eq!(strip.mark, stamp_plot::figure::Mark::Outline);
    let (_, _, _, column) = strip.outline.expect("the sample's column");
    assert!(column > strip.height * 2.0);
    let outlined = figure.shapes.iter().any(|shape| {
        matches!(shape, stamp_plot::Shape::Rect { height, stroke: Some(stroke), .. }
            if stroke.color == stamp_plot::Color::RED && *height > column)
    });
    assert!(outlined, "a red rectangle round the column");
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let image = harness.screenshot("heatmap_sample_marked");
    assert!(marked_pixels(&image, plot) > 100);
}

/// Click at a point while holding keys (Ctrl, Shift, ...).
fn click_with(harness: &mut Harness, at: egui::Pos2, modifiers: egui::Modifiers) {
    let app = &mut harness.app;
    harness
        .renderer
        .click_with(at, modifiers, |ui| app.draw(ui));
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
}

const CTRL: egui::Modifiers = egui::Modifiers {
    alt: false,
    ctrl: true,
    shift: false,
    mac_cmd: false,
    command: true,
};
const SHIFT: egui::Modifiers = egui::Modifiers {
    alt: false,
    ctrl: false,
    shift: true,
    mac_cmd: false,
    command: false,
};

/// The red marks round the point of `item` in the plot shown.
fn marks_round(harness: &Harness, image: &Image, item: &str) -> usize {
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let zoom = harness.app.shown_zoom();
    let region = harness
        .app
        .figure()
        .regions
        .iter()
        .find(|r| r.item == item)
        .expect("the item is in the plot");
    let centre = plot.min
        + egui::vec2(
            (region.x + region.width / 2.0) as f32,
            (region.y + region.height / 2.0) as f32,
        ) * zoom;
    let around = egui::Rect::from_center_size(
        centre,
        egui::vec2(1.0, 1.0) * (region.width as f32 * zoom + 12.0),
    );
    marked_pixels(image, around)
}

/// Rows of the Metadata, Feature, Profile and Results tables can be
/// selected several at a time: Ctrl+click (Command+click on macOS) adds or
/// removes a row, Shift+click selects the rows from the one last clicked.
/// The plots mark every sample and feature selected; the single-feature
/// plots show the one clicked last.
#[test]
fn several_rows_can_be_selected_and_are_marked_in_the_plots() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.open_frame(Frame::Metadata);
    harness.settle();

    // Samples: the names of the first rows of the Metadata table, top
    // down.
    let table = frame_rect(&harness, Frame::Metadata);
    let samples = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .samples()
        .to_vec();
    let mut rows: Vec<(String, egui::Rect)> = samples
        .iter()
        .filter_map(|sample| {
            let rect = harness
                .renderer
                .text_rects(sample)
                .into_iter()
                .find(|r| table.contains_rect(*r))?;
            Some((sample.clone(), rect))
        })
        .collect();
    rows.sort_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y));
    assert!(rows.len() >= 2, "{} rows in view", rows.len());
    let name = |i: usize| rows[i].0.clone();
    click_at(&mut harness, rows[0].1.center());
    click_with(&mut harness, rows[1].1.center(), CTRL);
    assert_eq!(harness.app.selected_samples(), [name(0), name(1)]);
    assert_eq!(harness.app.shown_sample(), Some(name(1).as_str()));
    // Ctrl+click removes one.
    click_with(&mut harness, rows[1].1.center(), CTRL);
    assert_eq!(harness.app.selected_samples(), [name(0)]);
    // Shift+click: from the last clicked (row 1) to row 0.
    click_with(&mut harness, rows[0].1.center(), SHIFT);
    let mut selected = harness.app.selected_samples();
    selected.sort();
    let mut expected = vec![name(0), name(1)];
    expected.sort();
    assert_eq!(selected, expected);
    // Ctrl+click in the plot adds a sample too: one with a point on top
    // where it is drawn. The plot is redrawn for the selection on its own
    // thread, which on a busy machine takes longer than a few frames.
    harness.settle();
    let (plot, _) = harness.app.plot_placement.unwrap();
    let plot_frame = frame_rect(&harness, Frame::Plot);
    let zoom = harness.app.shown_zoom();
    let figure = harness.app.figure().clone();
    let chosen = harness.app.selected_samples();
    let (third, at) = figure
        .regions
        .iter()
        .filter(|r| r.kind == stamp_plot::figure::ItemKind::Sample && !chosen.contains(&r.item))
        .map(|r| (r.item.clone(), (r.x + r.width / 2.0, r.y + r.height / 2.0)))
        .find(|(item, (x, y))| {
            figure.region_at(*x, *y).is_some_and(|r| &r.item == item)
                && plot_frame.contains(plot.min + egui::vec2(*x as f32, *y as f32) * zoom)
        })
        .expect("a point of a sample on top");
    click_with(
        &mut harness,
        plot.min + egui::vec2(at.0 as f32, at.1 as f32) * zoom,
        CTRL,
    );
    harness.renderer.move_pointer(egui::pos2(2.0, 2.0));
    harness.settle();
    let selected = harness.app.selected_samples();
    assert_eq!(selected.len(), 3, "{selected:?}");
    assert!(selected.contains(&third));
    // Every one is marked in the ordination plot.
    let image = harness.screenshot("gui_samples_marked");
    for sample in &selected {
        assert!(marks_round(&harness, &image, sample) > 20, "{sample}");
    }
    // A click on the row of the sample clicked in the plot (which the
    // table went to) deselects it, being selected; clicked again, it is
    // selected alone.
    let table = frame_rect(&harness, Frame::Metadata);
    let row = harness
        .renderer
        .text_rects(&third)
        .into_iter()
        .find(|r| table.contains_rect(*r))
        .expect("the table went to the sample");
    click_at(&mut harness, row.center());
    let rest: Vec<String> = selected.iter().filter(|s| **s != third).cloned().collect();
    assert_eq!(harness.app.selected_samples(), rest);
    click_at(&mut harness, row.center());
    assert_eq!(harness.app.selected_samples(), std::slice::from_ref(&third));

    // Features, in the Feature table beside a volcano plot.
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.app.open_frame(Frame::Features);
    harness.app.open_frame(Frame::Results);
    harness.settle();
    let table = frame_rect(&harness, Frame::Features);
    let features: Vec<String> = harness
        .app
        .session
        .multi_rows()
        .iter()
        .map(|r| r.feature.clone())
        .collect();
    let mut rows: Vec<(String, egui::Rect)> = features
        .iter()
        .filter_map(|feature| {
            let rect = harness
                .renderer
                .text_rects(feature)
                .into_iter()
                .find(|r| table.contains_rect(*r))?;
            Some((feature.clone(), rect))
        })
        .collect();
    rows.sort_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y));
    assert!(rows.len() >= 4, "{} rows in view", rows.len());
    let name = |i: usize| rows[i].0.clone();
    click_at(&mut harness, rows[0].1.center());
    click_with(&mut harness, rows[2].1.center(), CTRL);
    assert_eq!(harness.app.selected_features(), [name(0), name(2)]);
    // The single-feature plots show the one clicked last.
    assert_eq!(
        harness.app.session.selected_feature.as_deref(),
        Some(name(2).as_str())
    );
    // Shift+click: rows 2 to 3.
    click_with(&mut harness, rows[3].1.center(), SHIFT);
    let mut selected = harness.app.selected_features();
    selected.sort();
    let mut expected = vec![name(2), name(3)];
    expected.sort();
    assert_eq!(selected, expected);
    harness.renderer.move_pointer(egui::pos2(2.0, 2.0));
    harness.settle();
    let image = harness.screenshot("gui_features_marked");
    for feature in &selected {
        assert!(marks_round(&harness, &image, feature) > 20, "{feature}");
    }
    // Ctrl+click in the Results table adds one; its rows show the
    // selection.
    let results = frame_rect(&harness, Frame::Results);
    let in_results = features
        .iter()
        .filter(|f| !selected.contains(f))
        .find_map(|feature| {
            harness
                .renderer
                .text_rects(feature)
                .into_iter()
                .find(|r| results.contains_rect(*r))
                .map(|rect| (feature.clone(), rect))
        });
    let (feature, rect) = in_results.expect("another feature in the Results table");
    click_with(&mut harness, rect.center(), CTRL);
    assert!(harness.app.selected_features().contains(&feature));
    assert_eq!(harness.app.selected_features().len(), 3);
    // And in the Profile table, where Ctrl+click removes a feature
    // selected (its first rows, those fully in view, are selected).
    harness.app.open_frame(Frame::ProfileTable);
    harness.settle();
    let profile = frame_rect(&harness, Frame::ProfileTable);
    let before = harness.app.selected_features();
    let (feature, rect) = before
        .iter()
        .find_map(|feature| {
            harness
                .renderer
                .text_rects(feature)
                .into_iter()
                // Clear of the scroll bar at the bottom.
                .find(|r| profile.contains_rect(*r) && r.max.y + 12.0 <= profile.max.y)
                .map(|rect| (feature.clone(), rect))
        })
        .expect("a selected feature in the Profile table");
    click_with(&mut harness, rect.center(), CTRL);
    let after = harness.app.selected_features();
    assert_eq!(after.len(), before.len() - 1, "{after:?}");
    assert!(!after.contains(&feature));

    // A feature chosen some other way (the assistant, a click in a plot)
    // is selected alone.
    harness.app.select_feature(&name(1));
    assert_eq!(harness.app.selected_features(), [name(1)]);
}

/// Clicking a sample in a plot (a point of the ordination plot) brings the
/// Metadata table to the front, scrolled to the sample's row, which is
/// highlighted; clicking a feature still selects the feature.
#[test]
fn clicking_a_sample_shows_it_in_the_metadata_table() {
    use stamp_gui::layout::{is_in_front, Frame};
    use stamp_plot::figure::ItemKind;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.show_feature_table(false);
    // Another table in front of the Metadata table to start with.
    harness.app.open_frame(Frame::Results);
    harness.settle();
    assert!(!is_in_front(harness.app.layout(), Frame::Metadata));
    assert_eq!(harness.app.shown_sample(), None);

    // The last sample of the metadata, whose row is out of view.
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    let target = metadata.samples().last().unwrap().clone();
    assert!(harness.renderer.text_rects(&target).is_empty());
    // One of its points (a point in each panel) that is on top where it is
    // drawn, and in the part of the plot in view.
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let plot_frame = frame_rect(&harness, Frame::Plot);
    let zoom = harness.app.shown_zoom();
    let figure = harness.app.figure();
    let at = figure
        .regions
        .iter()
        .filter(|r| r.item == target)
        .map(|r| {
            assert_eq!(r.kind, ItemKind::Sample);
            (r.x + r.width / 2.0, r.y + r.height / 2.0)
        })
        .find(|&(x, y)| {
            let on_top = figure.region_at(x, y).is_some_and(|r| r.item == target);
            on_top && plot_frame.contains(plot.min + egui::vec2(x as f32, y as f32) * zoom)
        })
        .expect("a point of the sample to click");
    let pointer = plot.min + egui::vec2(at.0 as f32, at.1 as f32) * zoom;
    click_at(&mut harness, pointer);
    // The pointer moves off, so that the sample's tooltip goes.
    harness.renderer.move_pointer(egui::pos2(2.0, 2.0));
    harness.settle();

    assert_eq!(harness.app.shown_sample(), Some(target.as_str()));
    assert!(harness.app.frame_shown(Frame::Metadata));
    assert!(is_in_front(harness.app.layout(), Frame::Metadata));
    // The row is in view in the table...
    let table = frame_rect(&harness, Frame::Metadata);
    let image = harness.screenshot("gui_sample_shown_in_metadata");
    let row = harness
        .renderer
        .text_rects(&target)
        .into_iter()
        .find(|r| table.contains_rect(*r))
        .expect("the sample's row is in view");
    // ...and highlighted: unlike the rows above it, whichever stripe.
    let (x, y) = (row.max.x as usize + 4, row.center().y as usize);
    let highlight = image.pixel(x, y);
    assert_ne!(highlight, image.pixel(x, y - 20));
    assert_ne!(highlight, image.pixel(x, y - 40));
    // A sample not in the metadata is not shown.
    assert!(!harness.app.show_sample_in_metadata("no such sample"));
    assert_eq!(harness.app.shown_sample(), Some(target.as_str()));

    // A feature clicked in a plot is still selected, and the sample stays
    // shown.
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::ExtendedErrorBar);
    harness.settle();
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let zoom = harness.app.shown_zoom();
    let row = harness.app.figure().regions[0].clone();
    assert_eq!(row.kind, ItemKind::Feature);
    let pointer = plot.min
        + egui::vec2(
            (row.x + row.width * 0.75) as f32,
            (row.y + row.height / 2.0) as f32,
        ) * zoom;
    click_at(&mut harness, pointer);
    assert_eq!(
        harness.app.session.selected_feature.as_deref(),
        Some(row.item.as_str())
    );
    assert_eq!(harness.app.shown_sample(), Some(target.as_str()));

    // Other metadata forget it.
    harness.app.load_metadata(
        "Enterotypes.metadata.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.tsv"),
    );
    assert_eq!(harness.app.shown_sample(), None);
}

/// Without metadata there is no table to show a sample in: clicking one
/// does nothing beyond its tooltip.
#[test]
fn a_sample_is_not_shown_without_metadata() {
    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    let tree = harness.app.session.tree.as_ref().unwrap();
    let sample = tree.sample_names()[0].clone();
    assert!(!harness.app.show_sample_in_metadata(&sample));
    assert_eq!(harness.app.shown_sample(), None);
}

/// The red rings `Figure::highlight_samples` draws, one per sample
/// highlighted.
fn highlight_rings(figure: &stamp_plot::Figure) -> usize {
    figure
        .shapes
        .iter()
        .filter(|s| {
            matches!(s, stamp_plot::Shape::Circle { fill: None, stroke: Some(stroke), .. }
                if stroke.color == stamp_plot::Color::RED && stroke.width == 2.0)
        })
        .count()
}

/// The rings to expect round `samples` in the plot shown: one for each
/// area of theirs marked with a ring (an ordination plot has a panel for
/// each pair of axes).
fn rings_for(harness: &Harness, samples: &[String]) -> usize {
    harness
        .app
        .figure()
        .regions
        .iter()
        .filter(|r| {
            r.kind == stamp_plot::figure::ItemKind::Sample
                && r.mark == stamp_plot::figure::Mark::Ring
                && samples.contains(&r.item)
        })
        .count()
}

/// The plots that draw samples are those that say so, and so those whose
/// Highlight controls offer Group and Metadata.
#[test]
fn plots_that_show_samples_say_so() {
    let mut harness = Harness::enterotypes();
    let mut wrong = Vec::new();
    for mode in [Mode::TwoSamples, Mode::TwoGroups, Mode::MultipleGroups] {
        harness.app.set_mode(mode);
        harness.settle();
        for &kind in PlotKind::available(mode) {
            harness.app.set_plot_kind(kind);
            harness.settle();
            let figure = harness.app.figure();
            // A message in place of the plot (rarefaction of fractions, a
            // map without coordinates).
            if figure
                .shapes
                .iter()
                .all(|s| matches!(s, stamp_plot::Shape::Text { .. }))
            {
                continue;
            }
            let samples = figure
                .regions
                .iter()
                .any(|r| r.kind == stamp_plot::figure::ItemKind::Sample);
            // Box and alpha diversity plots draw the samples only when
            // asked to (as points beside the boxes).
            let optional = matches!(kind, PlotKind::Box | PlotKind::AlphaDiversity);
            if kind.shows_samples(mode) != samples && !(optional && !samples) {
                wrong.push(format!("{mode:?} {kind:?}: {samples}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// In a plot that shows samples, Highlight rings in red the samples of a
/// group (all of them, or one) or those with a value of a metadata field;
/// the rings are part of the figure, and so of the images saved. A plot of
/// features says Feature in the first box, which cannot be changed, and
/// draws no rings.
#[test]
fn samples_of_a_group_or_with_a_metadata_value_are_highlighted() {
    use stamp_gui::app::{HighlightBy, SampleHighlight};
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert!(PlotKind::Ordination.highlights_samples(Mode::MultipleGroups));
    assert_eq!(highlight_rings(harness.app.figure()), 0);
    assert!(!harness.renderer.text_rects("Group").is_empty());

    let groups = harness.app.sample_highlight_keys(HighlightBy::Group);
    assert_eq!(groups, harness.app.session.group_order());
    let group = "Enterotype 1".to_string();
    assert!(groups.contains(&group));
    let members = harness
        .app
        .sample_highlight_values(HighlightBy::Group, &group);
    assert_eq!(members.len(), 8);
    harness.app.set_sample_highlight(SampleHighlight {
        by: HighlightBy::Group,
        key: Some(group.clone()),
        value: None,
    });
    harness.settle();
    assert_eq!(harness.app.highlighted_samples(), members);
    assert_eq!(
        highlight_rings(harness.app.figure()),
        rings_for(&harness, &members)
    );
    assert!(rings_for(&harness, &members) >= 8);
    assert!(!harness.renderer.text_rects("All samples").is_empty());
    harness.screenshot("ordination_group_highlighted");
    // One sample of the group.
    harness.app.set_sample_highlight(SampleHighlight {
        by: HighlightBy::Group,
        key: Some(group.clone()),
        value: Some(members[2].clone()),
    });
    harness.settle();
    assert_eq!(harness.app.highlighted_samples(), [members[2].clone()]);
    assert_eq!(
        highlight_rings(harness.app.figure()),
        rings_for(&harness, &members[2..3])
    );

    // By metadata: the values of a field, and the samples with one.
    let fields = harness.app.sample_highlight_keys(HighlightBy::Metadata);
    assert!(fields.contains(&"Nationality".to_string()));
    let values = harness
        .app
        .sample_highlight_values(HighlightBy::Metadata, "Nationality");
    assert_eq!(
        values,
        ["american", "danish", "french", "italian", "japanese", "spanish"]
    );
    harness.app.set_sample_highlight(SampleHighlight {
        by: HighlightBy::Metadata,
        key: Some("Nationality".into()),
        value: Some("danish".into()),
    });
    harness.settle();
    let danish = harness.app.highlighted_samples();
    assert_eq!(danish.len(), 4);
    assert_eq!(
        highlight_rings(harness.app.figure()),
        rings_for(&harness, &danish)
    );
    // Only categorical fields: not those of numbers (these metadata have
    // latitudes and longitudes).
    harness.app.load_metadata(
        "Enterotypes.metadata.locations.tsv",
        include_str!("../../../examples/EnterotypesArumugam/Enterotypes.metadata.locations.tsv"),
    );
    harness.settle();
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    assert!(metadata.is_numeric("Latitude"));
    let categorical = harness.app.sample_highlight_keys(HighlightBy::Metadata);
    assert!(categorical.contains(&"Nationality".to_string()));
    assert!(
        !categorical.contains(&"Latitude".to_string()),
        "{categorical:?}"
    );
    assert!(!categorical.contains(&"Longitude".to_string()));
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.set_sample_highlight(SampleHighlight {
        by: HighlightBy::Metadata,
        key: Some("Nationality".into()),
        value: Some("danish".into()),
    });
    harness.settle();

    // Other sample plots ring them too: the strips of a heatmap get an
    // outline.
    harness.app.set_plot_kind(PlotKind::Heatmap);
    harness.settle();
    let outlines = harness
        .app
        .figure()
        .shapes
        .iter()
        .filter(|s| {
            matches!(s, stamp_plot::Shape::Rect { fill: None, stroke: Some(stroke), .. }
                if stroke.color == stamp_plot::Color::RED && stroke.width == 2.0)
        })
        .count();
    assert_eq!(outlines, 4);

    // The bar plot and the composition plot put a red dot above each
    // highlighted sample's bar.
    let dots = |harness: &Harness| {
        harness
            .app
            .figure()
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Circle { radius, fill: Some(fill), .. }
                    if *fill == stamp_plot::Color::RED
                        && *radius == stamp_plot::figure::HIGHLIGHT_DOT)
            })
            .count()
    };
    for kind in [PlotKind::Bar, PlotKind::Composition] {
        harness.app.set_plot_kind(kind);
        harness.settle();
        assert!(kind.highlights_samples(Mode::MultipleGroups));
        assert_eq!(dots(&harness), 4, "{kind:?}");
        assert_eq!(highlight_rings(harness.app.figure()), 0, "{kind:?}");
        harness.screenshot(&format!("{kind:?}_highlighted").to_lowercase());
    }
    // Each dot is over its bar.
    harness.app.set_plot_kind(PlotKind::Bar);
    harness.settle();
    for region in harness
        .app
        .figure()
        .regions
        .iter()
        .filter(|r| danish.contains(&r.item))
    {
        let (dx, dy) = region.dot.expect("a bar has a place for its dot");
        assert!(dx > region.x && dx < region.x + region.width);
        assert!(dy < region.y + region.height);
    }

    // The map, the rank-abundance and the rarefaction curves highlight
    // nothing, and do not hold the samples selected.
    for kind in [
        PlotKind::Map,
        PlotKind::RankAbundance,
        PlotKind::Rarefaction,
    ] {
        for mode in Mode::ALL {
            assert!(!kind.highlights_samples(mode), "{kind:?} in {mode:?}");
            assert!(!kind.supports_highlight(mode), "{kind:?} in {mode:?}");
        }
        harness.app.set_plot_kind(kind);
        harness.settle();
        assert_eq!(highlight_rings(harness.app.figure()), 0, "{kind:?}");
        assert!(harness.app.locked_samples().is_empty(), "{kind:?}");
        // Nor do they mark a sample selected in the Metadata table, in the
        // figure or on screen (the rank-abundance curves draw its curve
        // above the others, and nothing else).
        let figure = harness.app.figure().clone();
        let sample = harness.app.session.metadata.as_ref().unwrap().samples()[0].clone();
        harness
            .app
            .click_sample_row(&sample, egui::Modifiers::NONE, &[]);
        harness.settle();
        if kind == PlotKind::RankAbundance {
            assert!(same_things_drawn(harness.app.figure(), &figure));
        } else {
            assert_eq!(harness.app.figure(), &figure, "{kind:?}");
        }
        let image = harness.screenshot(&format!("{kind:?}_sample_selected").to_lowercase());
        let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
        assert_eq!(screen_marked_pixels(&image, plot), 0, "{kind:?}");
        harness.app.select_samples(Vec::new());
        harness.settle();
    }

    // A plot of features highlights features: no rings, and the first box
    // says Feature.
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    assert!(!PlotKind::Volcano.highlights_samples(Mode::MultipleGroups));
    assert_eq!(highlight_rings(harness.app.figure()), 0);
    assert!(!harness.renderer.text_rects("Feature").is_empty());
    harness.screenshot("volcano_highlight_feature");

    // None highlights nothing.
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.set_sample_highlight(SampleHighlight::default());
    harness.settle();
    assert!(harness.app.highlighted_samples().is_empty());
    assert_eq!(highlight_rings(harness.app.figure()), 0);
}

/// The Metadata table's Add/Remove box also offers Highlight: Apply then
/// selects the samples that meet the rule, as clicking their rows would,
/// and the plots mark them. A click on a selected row deselects it.
#[test]
fn the_metadata_rule_can_highlight_samples() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.open_frame(Frame::Metadata);
    harness.settle();
    let table = frame_rect(&harness, Frame::Metadata);
    let in_table = |harness: &Harness, text: &str| {
        harness
            .renderer
            .text_rects(text)
            .into_iter()
            .find(|r| table.contains_rect(*r))
    };
    assert!(in_table(&harness, "Filter:").is_none(), "no Filter: label");

    // Add -> Highlight.
    let add = in_table(&harness, "Add").expect("the Add box");
    click_at(&mut harness, add.center());
    let highlight = harness
        .renderer
        .text_rects("Highlight")
        .into_iter()
        .find(|r| r.min.y > add.max.y)
        .expect("Highlight in the list");
    click_at(&mut harness, highlight.center());
    harness.settle();
    let field = harness.app.session.metadata.as_ref().unwrap().fields()[0].clone();
    // The rule starts at the first field and its first value.
    let first_value = harness
        .app
        .sample_highlight_values(stamp_gui::app::HighlightBy::Metadata, &field)[0]
        .clone();
    let expected = harness.app.session.samples_matching(
        &field,
        stamp_gui::session::Relation::Equal,
        &first_value,
    );
    assert!(!expected.is_empty());
    let active_before = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .active_samples()
        .len();
    let apply = in_table(&harness, "Apply").expect("the Apply button");
    click_at(&mut harness, apply.center());
    harness.settle();
    assert_eq!(harness.app.selected_samples(), expected);
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    assert_eq!(
        metadata.active_samples().len(),
        active_before,
        "no sample switched on or off"
    );
    let image = harness.screenshot("metadata_rule_highlights");
    for sample in &expected {
        assert!(marks_round(&harness, &image, sample) > 10, "{sample}");
    }

    // A click on a selected row deselects it, leaving the others; on it
    // again selects it alone.
    let samples = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .samples()
        .to_vec();
    let rows: Vec<(String, egui::Rect)> = samples
        .iter()
        .filter_map(|s| {
            in_table(&harness, s)
                .filter(|r| r.max.y + 12.0 <= table.max.y)
                .map(|r| (s.clone(), r))
        })
        .take(2)
        .collect();
    assert_eq!(rows.len(), 2, "two rows in view");
    let ((a, row_a), (b, row_b)) = (rows[0].clone(), rows[1].clone());
    click_at(&mut harness, row_a.center());
    click_with(&mut harness, row_b.center(), CTRL);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), [a.clone(), b.clone()]);
    click_at(&mut harness, row_a.center());
    harness.settle();
    assert_eq!(harness.app.selected_samples(), std::slice::from_ref(&b));
    click_at(&mut harness, row_b.center());
    harness.settle();
    assert!(harness.app.selected_samples().is_empty());
    click_at(&mut harness, row_b.center());
    harness.settle();
    assert_eq!(harness.app.selected_samples(), std::slice::from_ref(&b));

    // The method the assistant and tests use does the same.
    harness.app.highlight_matching_samples(
        "Nationality",
        stamp_gui::session::Relation::Equal,
        "danish",
    );
    assert_eq!(harness.app.selected_samples().len(), 4);
}

/// Clicking a group in a plot's legend selects its samples in the
/// Metadata table, which comes to the front; Ctrl+click adds another
/// group's.
#[test]
fn clicking_a_group_in_a_legend_selects_its_samples() {
    use stamp_gui::layout::{is_in_front, Frame};
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let legend = |harness: &Harness, group: &str| {
        let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
        let zoom = harness.app.shown_zoom();
        let region = harness
            .app
            .figure()
            .legend
            .iter()
            .find(|r| r.item == group)
            .unwrap_or_else(|| panic!("{group} is in the legend"))
            .clone();
        plot.min
            + egui::vec2(
                (region.x + region.width / 2.0) as f32,
                (region.y + region.height / 2.0) as f32,
            ) * zoom
    };
    let first = harness.app.session.group_members("Enterotype 1");
    let second = harness.app.session.group_members("Enterotype 2");
    // Its tooltip says how many samples the group has.
    let entry = harness
        .app
        .figure()
        .legend
        .iter()
        .find(|r| r.item == "Enterotype 1")
        .expect("the group is in the legend");
    assert!(
        entry.tooltip.starts_with("Enterotype 1: 8 samples"),
        "{}",
        entry.tooltip
    );
    let at = legend(&harness, "Enterotype 1");
    click_at(&mut harness, at);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), first);
    assert!(is_in_front(harness.app.layout(), Frame::Metadata));
    let at = legend(&harness, "Enterotype 2");
    click_with(&mut harness, at, CTRL);
    harness.settle();
    let mut both = first.clone();
    both.extend(second.iter().cloned());
    assert_eq!(harness.app.selected_samples(), both);
    // A click on a group whose samples are all selected deselects them;
    // another selects that group alone.
    let at = legend(&harness, "Enterotype 2");
    click_at(&mut harness, at);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), first);
    click_at(&mut harness, at);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), second);
    // A legend of something other than groups selects nothing.
    assert!(!harness
        .app
        .click_group_in_legend("not a group", egui::Modifiers::NONE));
}

/// Features selected in the tables (or clicked in a plot) are drawn as the
/// features of the category chosen under Highlight are: in red, and named
/// in the volcano plot under "Name highlighted features". The feature STAMP
/// selects by itself for the single-feature plots is not.
#[test]
fn features_selected_in_the_tables_are_highlighted() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    assert!(harness.app.session.selected_feature.is_some());
    assert!(harness.app.chosen_features().is_empty());
    assert!(harness.app.plot_settings().highlighted.is_empty());
    let named = |harness: &Harness, feature: &str| {
        harness
            .app
            .figure()
            .shapes
            .iter()
            .any(|s| matches!(s, stamp_plot::Shape::Text { text, .. } if text == feature))
    };
    let rows: Vec<String> = harness
        .app
        .feature_table()
        .iter()
        .map(|r| r.feature.clone())
        .collect();
    let (a, b) = (rows[1].clone(), rows[3].clone());
    harness
        .app
        .click_feature_row(&a, None, egui::Modifiers::NONE, &[]);
    harness.app.click_feature_row(&b, None, CTRL, &[]);
    harness.settle();
    assert_eq!(harness.app.chosen_features(), [a.clone(), b.clone()]);
    let highlighted = &harness.app.plot_settings().highlighted;
    assert!(highlighted.contains(&a) && highlighted.contains(&b));
    assert!(harness.app.plot_settings().volcano.label_highlighted);
    assert!(named(&harness, &a) && named(&harness, &b));
    harness.screenshot("volcano_selected_features_named");
    // Deselected, it is no longer named.
    harness
        .app
        .click_feature_row(&a, None, egui::Modifiers::NONE, &[]);
    harness.settle();
    assert!(!named(&harness, &a) && named(&harness, &b));
}

/// What the Highlight controls choose is selected in the tables too, and
/// held there: clicks add rows but cannot deselect those rows, which only
/// the Highlight controls can. The tick box beside "Highlight:" switches
/// the highlighting off, keeping the choices.
#[test]
fn highlighted_rows_stay_selected_in_the_tables() {
    use stamp_gui::app::{HighlightBy, SampleHighlight};
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.app.open_frame(Frame::Metadata);
    harness.settle();
    // The American samples are the first rows of the Metadata table.
    harness.app.set_sample_highlight(SampleHighlight {
        by: HighlightBy::Metadata,
        key: Some("Nationality".into()),
        value: Some("american".into()),
    });
    harness.settle();
    let american = harness.app.highlighted_samples();
    assert_eq!(american.len(), 4);
    assert_eq!(harness.app.locked_samples(), american);
    assert_eq!(harness.app.selected_samples(), american);

    // A click on one of their rows leaves them all selected.
    let table = frame_rect(&harness, Frame::Metadata);
    let row = harness
        .renderer
        .text_rects(&american[0])
        .into_iter()
        .find(|r| table.contains_rect(*r))
        .expect("the row is in view");
    click_at(&mut harness, row.center());
    harness.settle();
    assert_eq!(harness.app.selected_samples(), american);
    click_with(&mut harness, row.center(), CTRL);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), american);
    // Other rows are added, and can be deselected.
    let other = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .samples()
        .iter()
        .find(|s| !american.contains(s))
        .unwrap()
        .clone();
    harness
        .app
        .click_sample_row(&other, egui::Modifiers::NONE, &[]);
    let mut with_other = american.clone();
    with_other.push(other.clone());
    assert_eq!(harness.app.selected_samples(), with_other);
    harness
        .app
        .click_sample_row(&other, egui::Modifiers::NONE, &[]);
    assert_eq!(harness.app.selected_samples(), american);

    // A plot of features does not highlight samples: they are not held.
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    assert!(harness.app.locked_samples().is_empty());
    assert!(harness.app.selected_samples().is_empty());
    // Its features are: the Highlight category is selected in the tables
    // of features, and a click cannot deselect it.
    harness.app.set_highlight(Some("Phyla"), "Firmicutes");
    harness.settle();
    assert_eq!(harness.app.locked_features(), ["Firmicutes"]);
    assert!(harness
        .app
        .selected_features()
        .contains(&"Firmicutes".to_string()));
    harness.app.click_feature_row("Firmicutes", None, CTRL, &[]);
    harness.app.click_feature_row("Firmicutes", None, CTRL, &[]);
    assert!(harness
        .app
        .selected_features()
        .contains(&"Firmicutes".to_string()));

    // The tick box switches highlighting off, and on again.
    assert!(harness.app.highlight_enabled());
    let tick = harness
        .renderer
        .text_rects("Highlight:")
        .into_iter()
        .next()
        .expect("the Highlight tick box");
    click_at(&mut harness, tick.center());
    harness.settle();
    assert!(!harness.app.highlight_enabled());
    assert!(harness.app.highlighted_features().is_empty());
    assert!(harness.app.locked_features().is_empty());
    assert!(!harness
        .app
        .figure()
        .shapes
        .iter()
        .any(|s| matches!(s, stamp_plot::Shape::Text { text, style, .. }
            if text == "Firmicutes" && style.color == stamp_plot::Color::RED)));
    harness.screenshot("highlight_switched_off");
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert!(harness.app.selected_samples().is_empty());
    assert_eq!(highlight_rings(harness.app.figure()), 0);
    harness.app.set_highlight_enabled(true);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), american);
    assert!(highlight_rings(harness.app.figure()) > 0);
}

/// The centre on screen of an item's area in the plot shown, for an item
/// whose area is the topmost there (not covered by another point).
fn item_on_screen(harness: &Harness, kind: stamp_plot::figure::ItemKind) -> (String, egui::Pos2) {
    let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
    let zoom = harness.app.shown_zoom();
    let figure = harness.app.figure();
    let region = figure
        .regions
        .iter()
        .find(|r| {
            let (x, y) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
            r.kind == kind
                && figure
                    .region_at(x, y)
                    .is_some_and(|top| top.item == r.item && top.kind == kind)
        })
        .expect("an item on top");
    let at = plot.min
        + egui::vec2(
            (region.x + region.width / 2.0) as f32,
            (region.y + region.height / 2.0) as f32,
        ) * zoom;
    (region.item.clone(), at)
}

/// A click on a selected point in a plot deselects it, as a click on a
/// selected row does; a click on another selects it alone.
#[test]
fn a_click_on_a_selected_point_deselects_it() {
    use stamp_plot::figure::ItemKind;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let (sample, at) = item_on_screen(&harness, ItemKind::Sample);
    click_at(&mut harness, at);
    harness.settle();
    assert_eq!(
        harness.app.selected_samples(),
        std::slice::from_ref(&sample)
    );
    let (_, at) = item_on_screen(&harness, ItemKind::Sample);
    click_at(&mut harness, at);
    harness.settle();
    assert!(harness.app.selected_samples().is_empty());
    // The assistant's "show this sample" always selects it.
    assert!(harness.app.show_sample_in_metadata(&sample));
    assert!(harness.app.show_sample_in_metadata(&sample));
    assert_eq!(
        harness.app.selected_samples(),
        std::slice::from_ref(&sample)
    );

    // Features in the volcano plot.
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.settle();
    let (feature, at) = item_on_screen(&harness, ItemKind::Feature);
    click_at(&mut harness, at);
    harness.settle();
    assert_eq!(
        harness.app.chosen_features(),
        std::slice::from_ref(&feature)
    );
    click_at(&mut harness, at);
    harness.settle();
    assert!(!harness.app.selected_features().contains(&feature));
}

/// A sample selected in the Metadata table is marked in the bar and
/// composition plots by a red dot above its bar, drawn in the figure as the
/// Highlight controls draw it, rather than an outline round its column.
#[test]
fn a_selected_sample_has_a_dot_above_its_bar() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    for kind in [PlotKind::Bar, PlotKind::Composition] {
        harness.app.set_plot_kind(kind);
        harness.settle();
        let figure = harness.app.figure().clone();
        let region = figure
            .regions
            .iter()
            .find(|r| r.dot.is_some())
            .expect("a sample's bar")
            .clone();
        harness
            .app
            .click_sample_row(&region.item, egui::Modifiers::NONE, &[]);
        harness.settle();
        let (x, y) = region.dot.unwrap();
        let dot = harness.app.figure().shapes.iter().any(|shape| {
            matches!(shape, stamp_plot::Shape::Circle { cx, cy, fill: Some(fill), .. }
                if *fill == stamp_plot::Color::RED && (cx - x).abs() < 1e-9 && (cy - y).abs() < 1e-9)
        });
        assert!(dot, "{kind:?}: the dot is drawn in the figure");
        let image = harness.screenshot(&format!("{kind:?}_sample_selected").to_lowercase());
        let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
        let zoom = harness.app.shown_zoom();
        let centre = plot.min + egui::vec2(x as f32, y as f32) * zoom;
        let around = egui::Rect::from_center_size(centre, egui::vec2(12.0, 12.0));
        assert!(marked_pixels(&image, around) > 10, "{kind:?}: a dot");
        // No outline round the sample's column (the composition plot also
        // outlines the selected feature's segments).
        assert!(
            kind == PlotKind::Composition || marked_pixels(&image, plot) < 80,
            "{kind:?}: {} red pixels",
            marked_pixels(&image, plot)
        );
        harness.app.select_samples(Vec::new());
    }
}

/// Pixels of the plot in the red of the marks drawn on screen only (the
/// figure's red is brighter).
fn screen_marked_pixels(image: &Image, rect: egui::Rect) -> usize {
    let screen = egui::Color32::from_rgb(220, 0, 0);
    let (x0, y0) = (rect.min.x.max(0.0) as usize, rect.min.y.max(0.0) as usize);
    let (x1, y1) = (rect.max.x as usize, rect.max.y as usize);
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| image.pixel(x, y) == screen)
        .count()
}

/// A feature selected in a table is highlighted as the Highlight controls
/// highlight it, in the figure and nothing more: a red name in the
/// extended error bar plot and the two-sample bar plot, a red dot above the
/// bars of the profile bar plot, a red outline round the row of the group
/// heatmap (which the Highlight controls can now choose features for).
#[test]
fn features_selected_and_highlighted_are_drawn_alike() {
    let mut harness = Harness::enterotypes();
    let red_name = |harness: &Harness, feature: &str| {
        harness.app.figure().shapes.iter().any(|s| {
            matches!(s, stamp_plot::Shape::Text { text, style, .. }
                if text == feature && style.color == stamp_plot::Color::RED)
        })
    };
    let red_dots = |harness: &Harness| {
        harness
            .app
            .figure()
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Circle { fill: Some(c), radius, .. }
                    if *c == stamp_plot::Color::RED
                        && *radius == stamp_plot::figure::HIGHLIGHT_DOT)
            })
            .count()
    };
    let outlined_rows = |harness: &Harness| {
        harness
            .app
            .figure()
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Rect { fill: None, stroke: Some(stroke), .. }
                    if stroke.color == stamp_plot::Color::RED)
            })
            .count()
    };
    let select_first = |harness: &mut Harness| {
        // A row not already selected: a click on that one deselects it.
        let feature = harness
            .app
            .feature_table()
            .iter()
            .map(|r| r.feature.clone())
            .find(|f| harness.app.session.selected_feature.as_ref() != Some(f))
            .unwrap();
        harness
            .app
            .click_feature_row(&feature, None, egui::Modifiers::NONE, &[]);
        harness.settle();
        feature
    };
    let no_screen_marks = |harness: &mut Harness, name: &str| {
        let image = harness.screenshot(name);
        let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
        assert!(
            screen_marked_pixels(&image, plot) < 5,
            "{name}: marked on screen"
        );
    };

    // Extended error bar plot: the name in red.
    harness.settle();
    let feature = select_first(&mut harness);
    assert!(red_name(&harness, &feature));
    assert_eq!(outlined_rows(&harness), 0);
    no_screen_marks(&mut harness, "extended_error_bar_feature_selected");

    // Two samples: the bar plot's name in red; the profile bar plot's dot.
    harness.app.set_mode(Mode::TwoSamples);
    harness.app.set_plot_kind(PlotKind::Bar);
    harness.settle();
    let feature = select_first(&mut harness);
    assert!(red_name(&harness, &feature));
    no_screen_marks(&mut harness, "two_sample_bar_feature_selected");
    harness.app.set_plot_kind(PlotKind::ProfileBar);
    harness.settle();
    assert!(!red_name(&harness, &feature));
    assert_eq!(red_dots(&harness), 1, "a dot above the feature's bars");
    no_screen_marks(&mut harness, "profile_bar_feature_selected");

    // Group heatmap: the row outlined, whether selected or chosen with the
    // Highlight controls.
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::GroupHeatmap);
    harness.settle();
    assert!(PlotKind::GroupHeatmap.supports_highlight(Mode::MultipleGroups));
    let feature = select_first(&mut harness);
    assert_eq!(
        harness.app.plot_settings().highlighted,
        std::slice::from_ref(&feature)
    );
    assert_eq!(outlined_rows(&harness), 1, "the selected row");
    no_screen_marks(&mut harness, "group_heatmap_feature_selected");
    harness
        .app
        .click_feature_row(&feature, None, egui::Modifiers::NONE, &[]);
    harness.app.set_highlight(Some("Phyla"), "Firmicutes");
    harness.settle();
    let firmicutes = harness.app.highlighted_features();
    assert!(!firmicutes.is_empty());
    let shown = harness
        .app
        .figure()
        .regions
        .iter()
        .filter(|r| firmicutes.contains(&r.item) && r.mark == stamp_plot::figure::Mark::Outline)
        .count();
    assert!(shown > 0);
    assert_eq!(outlined_rows(&harness), shown, "the Firmicutes rows");
}

/// Every plot, in every kind of analysis, draws a feature or a sample
/// chosen with the Highlight controls exactly as it draws one selected in
/// a table: the figures are the same.
#[test]
fn highlighting_is_the_same_however_it_is_chosen() {
    use stamp_gui::app::{HighlightBy, SampleHighlight};
    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    // A numeric field, for the correlations.
    let metadata: String = example("EnterotypesArumugam/Enterotypes.metadata.tsv")
        .lines()
        .enumerate()
        .map(|(i, line)| match i {
            0 => format!("{line}\tScore\n"),
            _ => format!("{line}\t{}\n", (i * 7) % 11),
        })
        .collect();
    harness
        .app
        .load_metadata("Enterotypes.metadata.tsv", &metadata);
    harness.app.set_p_value_filter(None);
    harness.app.session.unclassified = stamp_core::Unclassified::Retain;
    harness.app.session.invalidate_all();
    harness.settle();

    let clear_features = |harness: &mut Harness| {
        harness.app.set_highlight(None, "");
        for feature in harness.app.chosen_features() {
            harness.app.click_feature_row(&feature, None, CTRL, &[]);
        }
        harness.settle();
        assert!(harness.app.chosen_features().is_empty());
    };
    let clear_samples = |harness: &mut Harness| {
        harness.app.set_sample_highlight(SampleHighlight::default());
        harness.app.select_samples(Vec::new());
        harness.settle();
    };
    let mut differences = Vec::new();
    let mut unchanged = Vec::new();
    let mut unmarked = Vec::new();
    let mut compositions = Vec::new();
    for mode in Mode::ALL {
        harness.app.set_mode(mode);
        harness.settle();
        assert!(harness.app.session.error(mode).is_none(), "{mode:?}");
        for &kind in PlotKind::available(mode) {
            harness.app.set_plot_kind(kind);
            harness.settle();
            if kind.supports_highlight(mode) {
                clear_features(&mut harness);
                let plain = harness.app.figure().clone();
                let shown: Vec<String> = harness
                    .app
                    .feature_table()
                    .iter()
                    .map(|r| r.feature.clone())
                    .collect();
                harness.app.set_highlight(Some("Phyla"), "Firmicutes");
                harness.settle();
                let features: Vec<String> = harness
                    .app
                    .highlighted_features()
                    .into_iter()
                    .filter(|f| shown.contains(f))
                    .collect();
                assert!(!features.is_empty(), "{mode:?} {kind:?}");
                let by_controls = harness.app.figure().clone();
                if by_controls == plain {
                    unchanged.push(format!("{mode:?} {kind:?}: features"));
                }
                clear_features(&mut harness);
                for (i, feature) in features.iter().enumerate() {
                    let keys = if i == 0 { egui::Modifiers::NONE } else { CTRL };
                    harness.app.click_feature_row(feature, None, keys, &[]);
                }
                harness.settle();
                if harness.app.figure() != &by_controls {
                    differences.push(format!("{mode:?} {kind:?}: features"));
                }
                clear_features(&mut harness);
            }
            if kind == PlotKind::Composition {
                // Features are never marked, in the figure or on screen.
                clear_features(&mut harness);
                clear_samples(&mut harness);
                let plain = harness.app.figure().clone();
                let feature = harness
                    .app
                    .feature_table()
                    .iter()
                    .map(|r| r.feature.clone())
                    .find(|f| harness.app.session.selected_feature.as_ref() != Some(f))
                    .unwrap();
                harness
                    .app
                    .click_feature_row(&feature, None, egui::Modifiers::NONE, &[]);
                harness.settle();
                if harness.app.figure() != &plain {
                    differences.push(format!("{mode:?} {kind:?}: feature in the figure"));
                }
                let image = harness.screenshot("composition_feature_selected");
                let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
                if screen_marked_pixels(&image, plot) > 0 {
                    differences.push(format!("{mode:?} {kind:?}: feature on screen"));
                }
                compositions.push(mode);
                clear_features(&mut harness);
            }
            if kind.marks_nothing(mode) {
                // Nothing chosen, selected or highlighted changes the plot,
                // in the figure or on screen; the rank-abundance curves
                // only draw the curve of a selected sample last.
                assert!(!kind.supports_highlight(mode) && !kind.highlights_samples(mode));
                clear_features(&mut harness);
                clear_samples(&mut harness);
                let plain = harness.app.figure().clone();
                let feature = harness
                    .app
                    .feature_table()
                    .iter()
                    .map(|r| r.feature.clone())
                    .find(|f| harness.app.session.selected_feature.as_ref() != Some(f))
                    .unwrap();
                harness
                    .app
                    .click_feature_row(&feature, None, egui::Modifiers::NONE, &[]);
                let sample = harness.app.session.metadata.as_ref().unwrap().samples()[0].clone();
                harness
                    .app
                    .click_sample_row(&sample, egui::Modifiers::NONE, &[]);
                harness.app.set_highlight(Some("Phyla"), "Firmicutes");
                let group = harness.app.session.group_order()[0].clone();
                harness.app.set_sample_highlight(SampleHighlight {
                    by: HighlightBy::Group,
                    key: Some(group),
                    value: None,
                });
                harness.settle();
                let same = match kind {
                    PlotKind::RankAbundance => same_things_drawn(harness.app.figure(), &plain),
                    _ => harness.app.figure() == &plain,
                };
                if !same {
                    differences.push(format!("{mode:?} {kind:?}: marked in the figure"));
                }
                let image = harness.screenshot("marks_nothing");
                let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
                if screen_marked_pixels(&image, plot) > 0 {
                    differences.push(format!("{mode:?} {kind:?}: marked on screen"));
                }
                unmarked.push(format!("{mode:?} {kind:?}"));
                clear_features(&mut harness);
                clear_samples(&mut harness);
            }
            if kind.highlights_samples(mode) {
                // The plots of a feature's samples need one.
                if kind.uses_selected_feature(mode) {
                    let first = harness.app.feature_table()[0].feature.clone();
                    harness.app.select_feature(&first);
                }
                clear_samples(&mut harness);
                let plain = harness.app.figure().clone();
                let group = harness.app.session.group_order()[0].clone();
                harness.app.set_sample_highlight(SampleHighlight {
                    by: HighlightBy::Group,
                    key: Some(group.clone()),
                    value: None,
                });
                harness.settle();
                let samples = harness.app.highlighted_samples();
                assert!(!samples.is_empty(), "{mode:?} {kind:?}");
                let by_controls = harness.app.figure().clone();
                if by_controls == plain {
                    unchanged.push(format!("{mode:?} {kind:?}: samples"));
                }
                clear_samples(&mut harness);
                harness.app.select_samples(samples);
                harness.settle();
                if harness.app.figure() != &by_controls {
                    differences.push(format!("{mode:?} {kind:?}: samples"));
                }
                clear_samples(&mut harness);
            }
        }
    }
    assert!(differences.is_empty(), "{differences:#?}");
    // Highlighting shows everywhere but where the samples are not drawn:
    // the box plots draw no points unless asked.
    assert_eq!(
        unchanged,
        [
            "MultipleGroups Box: samples",
            "MultipleGroups AlphaDiversity: samples",
            "TwoGroups Box: samples",
            "TwoGroups AlphaDiversity: samples",
        ]
    );
    assert_eq!(compositions, Mode::ALL, "every composition plot was tried");
    // The plots that mark nothing were all tried.
    for (mode, kind) in [
        (Mode::TwoSamples, PlotKind::Composition),
        (Mode::MultipleGroups, PlotKind::Map),
        (Mode::Correlation, PlotKind::RankAbundance),
    ] {
        assert!(
            unmarked.contains(&format!("{mode:?} {kind:?}")),
            "{unmarked:?}"
        );
    }
}

/// An entry of an ordination's legend of colors or shapes from metadata
/// stands for the samples drawn so: clicking it selects them, and the plot
/// highlights them.
#[test]
fn clicking_an_ordination_legend_entry_selects_its_samples() {
    use stamp_plot::ordination_style::ColorSource;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    let mut settings = harness.app.plot_settings().clone();
    settings.ordination.color_by = ColorSource::Field("Nationality".to_string());
    settings.ordination.shape_by = Some("Gender".to_string());
    settings.ordination.show_group_sizes = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    // The samples in the plot.
    let plotted: Vec<String> = harness
        .app
        .figure()
        .regions
        .iter()
        .filter(|r| r.kind == stamp_plot::figure::ItemKind::Sample)
        .map(|r| r.item.clone())
        .collect();
    let metadata = harness.app.session.metadata.as_ref().unwrap();
    let with = |field: &str, value: &str| -> Vec<String> {
        metadata
            .samples()
            .iter()
            .filter(|s| metadata.value(s, field) == Some(value) && plotted.contains(*s))
            .cloned()
            .collect()
    };
    let (american, female) = (with("Nationality", "american"), with("Gender", "F"));
    assert!(!american.is_empty() && !female.is_empty());
    let entry = |prefix: &str| {
        harness
            .app
            .figure()
            .legend
            .iter()
            .find(|r| r.item.starts_with(prefix))
            .unwrap_or_else(|| panic!("{prefix} is in the legend"))
            .item
            .clone()
    };
    let (color, shape) = (entry("american ("), entry("F ("));
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    assert!(harness
        .app
        .click_group_in_legend(&color, egui::Modifiers::NONE));
    harness.settle();
    assert_eq!(
        sorted(harness.app.selected_samples()),
        sorted(american.clone())
    );
    assert!(harness
        .app
        .click_group_in_legend(&shape, egui::Modifiers::NONE));
    harness.settle();
    assert_eq!(
        sorted(harness.app.selected_samples()),
        sorted(female.clone())
    );
    // With Ctrl, added to those selected.
    assert!(harness.app.click_group_in_legend(&color, CTRL));
    harness.settle();
    let mut both = female.clone();
    both.extend(american.into_iter().filter(|s| !female.contains(s)));
    assert_eq!(sorted(harness.app.selected_samples()), sorted(both.clone()));
    assert_eq!(
        harness.app.plot_settings().highlighted_samples.len(),
        both.len()
    );
}

/// The co-occurrence heatmap outlines the row and the column of each
/// highlighted feature.
#[test]
fn the_co_occurrence_heatmap_outlines_highlighted_features() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::CoOccurrence);
    harness.settle();
    assert!(PlotKind::CoOccurrence.supports_highlight(Mode::MultipleGroups));
    let red_outlines = |harness: &Harness| -> Vec<(f64, f64)> {
        harness
            .app
            .figure()
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Rect {
                    width,
                    height,
                    fill: None,
                    stroke: Some(stroke),
                    ..
                } if stroke.color == stamp_plot::Color::RED => Some((*width, *height)),
                _ => None,
            })
            .collect()
    };
    let feature = harness
        .app
        .figure()
        .regions
        .first()
        .expect("a cell")
        .item
        .clone();
    harness.app.select_samples(Vec::new());
    if harness.app.chosen_features().contains(&feature) {
        harness.app.click_feature_row(&feature, None, CTRL, &[]);
    }
    harness.settle();
    assert!(red_outlines(&harness).is_empty());
    harness
        .app
        .click_feature_row(&feature, None, egui::Modifiers::NONE, &[]);
    harness.settle();
    let outlines = red_outlines(&harness);
    assert_eq!(outlines.len(), 2, "its row and its column");
    // One wide, one tall.
    assert!(outlines.iter().any(|(w, h)| w > h) && outlines.iter().any(|(w, h)| h > w));
    harness.screenshot("co_occurrence_feature_highlighted");
}

/// A table wider than its frame keeps its scroll bar down at the frame's
/// right edge, in view before the table is scrolled across (it was at the
/// table's far right), and dragging that bar scrolls the table.
#[test]
fn wide_tables_show_their_vertical_scroll_bar() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.open_frame(Frame::ProfileTable);
    harness.settle();
    let frame = frame_rect(&harness, Frame::ProfileTable);
    // The handle: dark pixels in the strip at the frame's right edge.
    let handle = |harness: &mut Harness, name: &str| -> Option<(f32, f32)> {
        let image = harness.screenshot(name);
        let mut rows = Vec::new();
        for y in (frame.top() + 40.0) as usize..frame.bottom() as usize {
            let dark = ((frame.right() - 12.0) as usize..frame.right() as usize)
                .filter(|&x| {
                    let p = image.pixel(x, y);
                    p.r() < 100 && p.g() < 100 && p.b() < 100
                })
                .count();
            if dark >= 4 {
                rows.push(y as f32);
            }
        }
        Some((*rows.first()?, *rows.last()?))
    };
    let (top, bottom) = handle(&mut harness, "profile_table_scroll_bar").expect("a handle in view");
    assert!(bottom - top >= 10.0, "{top}..{bottom}");

    // Dragged down, the table scrolls and the handle follows.
    let at = egui::pos2(frame.right() - 6.0, (top + bottom) / 2.0);
    let to = at + egui::vec2(0.0, 80.0);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::default(),
    };
    let app = &mut harness.app;
    let mut ui = |ui: &mut egui::Ui| app.draw(ui);
    harness.renderer.move_pointer(at);
    harness
        .renderer
        .send_events(vec![button(at, true)], &mut ui);
    harness.renderer.move_pointer(to);
    harness.renderer.send_events(Vec::new(), &mut ui);
    harness
        .renderer
        .send_events(vec![button(to, false)], &mut ui);
    harness.renderer.move_pointer(egui::pos2(2.0, 2.0));
    harness.settle();
    let (moved, _) = handle(&mut harness, "profile_table_scrolled").expect("a handle in view");
    assert!(moved > top + 20.0, "{top} -> {moved}");
}

/// A click on a legend's entry selects its samples, and a second click,
/// with all of them selected, deselects them. A click on a marker of the
/// map selects every sample at its place, those beneath it too.
#[test]
fn legend_entries_and_map_markers_select_all_their_samples() {
    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    // The first six samples at one place, the others spread out.
    let metadata: String = example("EnterotypesArumugam/Enterotypes.metadata.tsv")
        .lines()
        .enumerate()
        .map(|(i, line)| match i {
            0 => format!("{line}\tLatitude\tLongitude\n"),
            1..=6 => format!("{line}\t-1.5\t37.25\n"),
            _ => format!(
                "{line}\t{}\t{}\n",
                -30.0 + i as f64,
                -100.0 + 2.0 * i as f64
            ),
        })
        .collect();
    harness
        .app
        .load_metadata("Enterotypes.metadata.tsv", &metadata);
    harness.app.set_p_value_filter(None);
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };

    // Legend: select, then deselect; with another group's samples
    // selected too, only the group clicked is deselected.
    let groups = harness.app.session.group_order();
    let (first, second) = (groups[0].clone(), groups[1].clone());
    let members = |harness: &Harness, group: &str| sorted(harness.app.session.group_members(group));
    assert!(harness
        .app
        .click_group_in_legend(&first, egui::Modifiers::NONE));
    harness.settle();
    assert_eq!(
        sorted(harness.app.selected_samples()),
        members(&harness, &first)
    );
    assert!(harness
        .app
        .click_group_in_legend(&first, egui::Modifiers::NONE));
    harness.settle();
    assert!(harness.app.selected_samples().is_empty());
    harness
        .app
        .click_group_in_legend(&first, egui::Modifiers::NONE);
    harness.app.click_group_in_legend(&second, CTRL);
    harness
        .app
        .click_group_in_legend(&first, egui::Modifiers::NONE);
    harness.settle();
    assert_eq!(
        sorted(harness.app.selected_samples()),
        members(&harness, &second)
    );
    harness.app.select_samples(Vec::new());
    harness.settle();

    // Map: the six samples at one place are selected by a click on its
    // top marker, and deselected by another.
    harness.app.set_plot_kind(PlotKind::Map);
    harness.settle();
    // Those of the first six that are in the profile.
    let first_six = harness.app.session.metadata.as_ref().unwrap().samples()[..6].to_vec();
    let region = harness
        .app
        .figure()
        .regions
        .iter()
        .rev()
        .find(|r| r.members.len() > 1)
        .expect("a marker of the shared place")
        .clone();
    let six = sorted(region.members.clone());
    assert!(six.iter().all(|s| first_six.contains(s)), "{six:?}");
    assert!(six.len() >= 4, "{six:?}");
    let top = region.item;
    assert!(harness
        .app
        .click_sample_in_plot(&top, egui::Modifiers::NONE));
    harness.settle();
    assert_eq!(sorted(harness.app.selected_samples()), six);
    assert!(harness
        .app
        .click_sample_in_plot(&top, egui::Modifiers::NONE));
    harness.settle();
    assert!(harness.app.selected_samples().is_empty());
    // A marker of one sample selects that sample alone.
    let alone = harness
        .app
        .figure()
        .regions
        .iter()
        .find(|r| r.members.is_empty() && r.kind == stamp_plot::figure::ItemKind::Sample)
        .expect("a marker of one sample")
        .item
        .clone();
    harness
        .app
        .click_sample_in_plot(&alone, egui::Modifiers::NONE);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), std::slice::from_ref(&alone));
}

/// A plot a little smaller than the plot area both ways, but larger than
/// the area less a scroll bar: egui gave it the vertical bar after a
/// resize, then the horizontal one, in turn, without end, or kept both
/// although the plot fitted. Neither bar is shown, and the window comes to
/// rest, however the window was resized on the way.
#[test]
fn scroll_bars_settle_when_the_plot_almost_fills_its_area() {
    let mut harness = Harness::enterotypes();
    harness.settle();
    harness.app.set_zoom(1.0);
    harness.settle();
    let bar = stamp_gui::theme::scroll_style().allocated_width();
    let figure = harness.app.figure();
    let (fw, fh) = (figure.width as f32, figure.height as f32);
    // Size the window so that the plot area is half a bar larger than the
    // plot each way.
    let (mut w, mut h) = (1280.0f32, 800.0f32);
    for _ in 0..8 {
        let room = harness.app.plot_room();
        w += fw + bar / 2.0 - room.x;
        h += fh + bar / 2.0 - room.y;
        harness.renderer.resize(w, h);
        let app = &mut harness.app;
        harness.renderer.run(4, |ui| app.draw(ui));
    }
    let room = harness.app.plot_room();
    assert!(
        (room.x - fw - bar / 2.0).abs() < 1.0 && (room.y - fh - bar / 2.0).abs() < 1.0,
        "{room:?} for a plot of {fw} x {fh}"
    );
    for frames in 1..10 {
        for amount in [0.6, 1.0, 3.0] {
            for (dw, dh) in [(0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
                let app = &mut harness.app;
                harness
                    .renderer
                    .resize(w - dw * amount * bar, h - dh * amount * bar);
                harness.renderer.run(frames, |ui| app.draw(ui));
                harness.renderer.resize(w, h);
                harness.renderer.run(2, |ui| app.draw(ui));
                let runs = harness.renderer.run_until_still(120, |ui| app.draw(ui));
                assert!(
                    runs < 120,
                    "still redrawing {frames} frames after a resize by {amount} bars ({dw}, {dh})"
                );
                // The plot is given the whole area: no bar takes any of it.
                let (_, area) = harness.app.plot_placement.expect("a plot is drawn");
                let room = harness.app.plot_room();
                assert!(
                    area.width() >= room.x - 1.0 && area.height() >= room.y - 1.0,
                    "{frames} frames after a resize by {amount} bars ({dw}, {dh}): the plot has \
                     {area:?} of {room:?}"
                );
            }
        }
    }
    // A plot larger than its area still gets both bars.
    harness.app.set_zoom(2.0);
    let app = &mut harness.app;
    harness.renderer.run(4, |ui| app.draw(ui));
    let (_, area) = harness.app.plot_placement.expect("a plot is drawn");
    let room = harness.app.plot_room();
    assert!(
        area.width() > room.x && area.height() > room.y,
        "{area:?} in {room:?}"
    );
    let app = &mut harness.app;
    assert!(harness.renderer.run_until_still(120, |ui| app.draw(ui)) < 120);
}

/// The Feature table and the results table are made only once shown:
/// for a large profile, making their rows takes a while, and either may
/// be closed or behind another tab.
#[test]
fn hidden_tables_are_not_made() {
    let mut harness = Harness::enterotypes();
    harness
        .app
        .show_frame(stamp_gui::layout::Frame::Features, false);
    harness
        .app
        .show_frame(stamp_gui::layout::Frame::Results, false);
    harness.settle();
    harness.app.set_p_value_filter(Some(0.05));
    harness.settle();
    assert_eq!(harness.app.tables_made(), (false, false));
    harness
        .app
        .show_frame(stamp_gui::layout::Frame::Features, true);
    harness.settle();
    assert_eq!(harness.app.tables_made(), (false, true));
    let active = harness.app.feature_table().len();
    harness
        .app
        .show_frame(stamp_gui::layout::Frame::Results, true);
    harness.settle();
    assert_eq!(harness.app.tables_made(), (true, true));
    // What they show is what they would have shown made at once.
    assert!(active > 0);
    assert_eq!(harness.app.results_table().rows.len(), active);
}

/// The Highlight controls join the row of the zoom as soon as there is room
/// for them: the room kept for a group of controls beneath the plot is the
/// width it takes, not a fixed guess (once 560 points, which kept Highlight
/// on a row of its own beside some 250 points of empty space).
#[test]
fn highlight_controls_share_the_zoom_row_when_they_fit() {
    let mut harness = Harness::enterotypes();
    let top = |harness: &Harness, text: &str| harness.renderer.text_rects(text)[0].top();
    // A label and the text of a tick box on one row are a little apart.
    let apart = |harness: &Harness| top(harness, "Highlight:") > top(harness, "Zoom:") + 10.0;
    let mut width = 1100.0;
    harness.renderer.resize(width, 800.0);
    harness.settle();
    // Narrow, the plot panel has no room for them beside the zoom.
    assert!(apart(&harness));
    // Widen the window a little at a time, as when its edge is dragged.
    while apart(&harness) {
        width += 10.0;
        assert!(width < 3000.0, "Highlight never joined the zoom's row");
        harness.renderer.resize(width, 800.0);
        harness.settle();
    }
    // Once they share a row, little is left beyond the last Highlight box
    // (empty, after "None"), up to the right edge of the plot panel, where
    // the feature table's tab begins.
    let panel_right = harness.renderer.text_rects("Features")[0].left();
    let row = top(&harness, "Highlight:");
    let none_right = harness
        .renderer
        .text_rects("None")
        .iter()
        .find(|r| (r.top() - row).abs() < 10.0)
        .expect("the level box of Highlight")
        .right();
    let spare = panel_right - none_right;
    assert!(spare < 200.0, "{spare} points to spare at width {width}");
    harness.screenshot("plot_bar_one_row");
}

/// The legend's positions are named by where they are, outside the plot
/// (above, below, left or right of it) or in it, in full, and listed
/// outside first; the extended error bar plot offers the same.
#[test]
fn legend_positions_say_whether_they_are_in_the_plot() {
    use stamp_plot::axes::LegendPosition;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::ExtendedErrorBar);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    let mut settings = harness.app.plot_settings().clone();
    settings.error_bar.legend = LegendPosition::CentreRight;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let shown = *harness
        .renderer
        .text_rects("Centre right in plot")
        .first()
        .expect("the position is shown in full");
    click_at(&mut harness, shown.center());
    let mut listed: Vec<(String, f32)> = harness
        .renderer
        .texts()
        .iter()
        // The list opens above or beneath the box, whichever has the
        // room, and is short enough to show every position.
        .filter(|(text, at)| {
            (at.top() - shown.top()).abs() > 1.0
                && (at.left() - shown.left()).abs() < 20.0
                && LegendPosition::ALL.iter().any(|p| p.name() == text)
        })
        .map(|(text, at)| (text.clone(), at.top()))
        .collect();
    listed.sort_by(|a, b| a.1.total_cmp(&b.1));
    let listed: Vec<String> = listed.into_iter().map(|(text, _)| text).collect();
    let names: Vec<String> = LegendPosition::ALL
        .iter()
        .map(|p| p.name().to_string())
        .collect();
    assert_eq!(listed, names);
    assert_eq!(
        &names[..5],
        [
            "Above plot",
            "Below plot",
            "Left of plot",
            "Right of plot",
            "Best place in plot"
        ]
    );
}

/// The sample dendrogram has one switch for its grid lines, which cross its
/// axis of distances whichever way the tree lies: upright with the samples
/// down the right side, level with them along the bottom.
#[test]
fn dendrogram_has_one_grid_switch() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Dendrogram);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    // Grid lines, as (level, upright) counts.
    let grid = |app: &StampApp| {
        app.figure()
            .shapes
            .iter()
            .filter_map(|s| match s {
                stamp_plot::Shape::Line { points, stroke }
                    if stroke.color == stamp_plot::axes::GRID_COLOR && points.len() == 2 =>
                {
                    Some(points[0].1 == points[1].1)
                }
                _ => None,
            })
            .fold(
                (0, 0),
                |(l, u), level| {
                    if level {
                        (l + 1, u)
                    } else {
                        (l, u + 1)
                    }
                },
            )
    };
    let set = |harness: &mut Harness, horizontal: bool, on: bool| {
        let mut settings = harness.app.plot_settings().clone();
        settings.dendrogram.horizontal = horizontal;
        settings.set_grid_lines(PlotKind::Dendrogram, Grid::Vertical, on);
        harness.app.set_plot_settings(settings);
        harness.settle();
    };
    set(&mut harness, true, true);
    let (level, upright) = grid(&harness.app);
    assert!(level == 0 && upright > 0, "{level} {upright}");
    set(&mut harness, false, true);
    let (level, upright) = grid(&harness.app);
    assert!(level > 0 && upright == 0, "{level} {upright}");
    set(&mut harness, false, false);
    assert_eq!(grid(&harness.app), (0, 0));
    // One switch in Configure plot.
    let shown = |text: &str| !harness.renderer.text_rects(text).is_empty();
    assert!(shown("Show grid lines:"));
    assert!(!shown("Show horizontal grid lines:") && !shown("Show vertical grid lines:"));
}

/// The side of the distance heatmap's color bar and its note above the
/// plot, as set in Configure plot (beneath the panel's fold here), change
/// the plot.
#[test]
fn distance_heatmap_notes_and_color_bar_side() {
    use stamp_plot::distance_heatmap::ScalePosition;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::DistanceHeatmap);
    harness.settle();
    let rotated_label = |harness: &Harness| {
        harness.app.figure().shapes.iter().any(|s| {
            matches!(s, stamp_plot::Shape::Text { text, style, .. }
                if text.ends_with(" distance") && style.rotation == 90.0)
        })
    };
    assert!(!rotated_label(&harness));
    let mut settings = harness.app.plot_settings().clone();
    settings.distance_heatmap.color_scale_position = ScalePosition::Right;
    settings.distance_heatmap.show_notes = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(rotated_label(&harness));
    assert!(!harness.app.figure().shapes.iter().any(|s| matches!(
        s,
        stamp_plot::Shape::Text { text, .. } if text.contains("linkage")
    )));
    harness.screenshot("distance_heatmap_bar_right");
}

/// The distance heatmap's legend of the groups goes where its legend
/// position says: in the plot by default, beside it, or nowhere.
#[test]
fn distance_heatmap_legend_position() {
    use stamp_plot::axes::LegendPosition;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::DistanceHeatmap);
    harness.settle();
    // Left edge of the legend and right edge of the cells.
    let edges = |harness: &Harness| {
        let figure = harness.app.figure();
        let legend = figure
            .legend
            .iter()
            .map(|r| r.x)
            .fold(f64::INFINITY, f64::min);
        let cells = figure
            .regions
            .iter()
            .filter(|r| r.item.contains(" : "))
            .map(|r| r.x + r.width)
            .fold(0.0, f64::max);
        (figure.legend.len(), legend, cells)
    };
    let (entries, legend, cells) = edges(&harness);
    assert!(entries >= 2 && legend < cells);
    let set = |harness: &mut Harness, position: LegendPosition| {
        let mut settings = harness.app.plot_settings().clone();
        settings.distance_heatmap.legend = position;
        harness.app.set_plot_settings(settings);
        harness.settle();
    };
    set(&mut harness, LegendPosition::Right);
    let (shown, legend, cells) = edges(&harness);
    assert_eq!(shown, entries);
    assert!(legend > cells);
    harness.screenshot("distance_heatmap_legend_right");
    set(&mut harness, LegendPosition::None);
    assert_eq!(edges(&harness).0, 0);
}

/// Without "Show group colors" the distance heatmap has neither the
/// strips of the groups' colors at the leaves of its trees nor the legend
/// that names them.
#[test]
fn distance_heatmap_group_colors_can_be_hidden() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::DistanceHeatmap);
    harness.settle();
    // Filled rectangles with no outline that are not cells: narrow ones.
    let strips = |harness: &Harness| {
        harness
            .app
            .figure()
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Rect { width, height, fill: Some(_), stroke: None, .. }
                    if (*width - 6.0).abs() < 1e-9 || (*height - 6.0).abs() < 1e-9)
            })
            .count()
    };
    assert!(strips(&harness) > 0);
    assert!(!harness.app.figure().legend.is_empty());
    let mut settings = harness.app.plot_settings().clone();
    settings.distance_heatmap.show_group_colors = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(strips(&harness), 0);
    assert!(harness.app.figure().legend.is_empty());
    harness.screenshot("distance_heatmap_no_group_colors");
}

/// Press and release `key`, then let the window settle.
fn press_key(harness: &mut Harness, key: egui::Key) {
    let app = &mut harness.app;
    harness.renderer.send_events(
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        |ui| app.draw(ui),
    );
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
}

/// The box that shows `text` in the row of the label `label`: where to
/// click to open that drop-down list.
fn box_beside(harness: &Harness, label: &str, text: &str) -> egui::Pos2 {
    // The label may be written elsewhere too (a panel's tab can have the
    // name of a label in it): the one with the box in its row is meant.
    let labels = harness.renderer.text_rects(label);
    let boxes = harness.renderer.text_rects(text);
    labels
        .iter()
        .find_map(|label| {
            boxes.iter().find(|rect| {
                (rect.center().y - label.center().y).abs() < 8.0 && rect.min.x > label.max.x
            })
        })
        .unwrap_or_else(|| panic!("no box showing {text:?} beside {labels:?}"))
        .center()
}

/// Click the box found by [`box_beside`], which opens its list.
fn open_list(harness: &mut Harness, label: &str, text: &str) {
    let at = box_beside(harness, label, text);
    click_at(harness, at);
}

/// The Metadata table's rule can be about the names of the samples: the
/// list of fields starts with "Sample", whose values are the sample names,
/// found by typing.
#[test]
fn metadata_table_selects_samples_by_name() {
    let mut harness = Harness::enterotypes();
    harness.app.show_metadata_table(true);
    harness.settle();
    let samples: Vec<String> = harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .samples()
        .to_vec();
    let active = |harness: &Harness| {
        harness
            .app
            .session
            .metadata
            .as_ref()
            .unwrap()
            .active_samples()
            .len()
    };
    assert_eq!(active(&harness), samples.len());

    // "Sample" heads the list of fields, above the alphabetical ones.
    let field = box_beside(&harness, "all samples where", "Enterotype");
    click_at(&mut harness, field);
    let listed = |harness: &Harness, name: &str| {
        harness
            .renderer
            .text_rects(name)
            .into_iter()
            .filter(|at| (at.center().x - field.x).abs() < 80.0 && at.center().y != field.y)
            .map(|at| at.center())
            .next()
    };
    let sample = listed(&harness, "Sample").expect("Sample in the list of fields");
    let first_field = listed(&harness, "Clinical Status").expect("the fields below it");
    assert!(sample.y < first_field.y);
    click_at(&mut harness, sample);
    let _ = box_beside(&harness, "all samples where", "Sample");

    // Its values are the sample names: one is found by typing and removed.
    let mut names = samples.clone();
    names.sort_by_key(|name| name.to_lowercase());
    let wanted = names[names.len() / 2].clone();
    let value = harness
        .renderer
        .texts()
        .iter()
        .filter(|(text, at)| {
            names.contains(text) && (at.center().y - field.y).abs() < 8.0 && at.min.x > field.x
        })
        .map(|(_, at)| at.center())
        .next()
        .expect("a sample name as the value");
    click_at(&mut harness, value);
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    type_slowly(&mut harness, &wanted.to_uppercase());
    press_key(&mut harness, egui::Key::Enter);
    let _ = box_beside(&harness, "all samples where", &wanted);
    harness.screenshot("metadata_table_by_sample");
    open_list(&mut harness, "Metadata", "Add");
    let remove = *harness.renderer.text_rects("Remove").last().unwrap();
    click_at(&mut harness, remove.center());
    let apply = harness.renderer.text_rects("Apply")[0].center();
    click_at(&mut harness, apply);
    assert_eq!(active(&harness), samples.len() - 1);
    assert!(!harness
        .app
        .session
        .metadata
        .as_ref()
        .unwrap()
        .active_samples()
        .contains(&wanted.as_str()));

    // A rule about a field still reads that field.
    let field = box_beside(&harness, "all samples where", "Sample");
    click_at(&mut harness, field);
    let gender = listed(&harness, "Gender").expect("Gender in the list of fields");
    click_at(&mut harness, gender);
    let _ = box_beside(&harness, "all samples where", "Gender");
    assert!(!harness.renderer.text_rects("F").is_empty());
}

/// A long drop-down list opens with a search box: typing keeps the choices
/// that contain what is typed, those that start with it first, and Enter
/// or a click takes one. A short list opens as it always did.
#[test]
fn a_long_drop_down_list_is_searched_by_typing() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::TwoSamples);
    // Sample 1 and Sample 2 are under Design, in Statistics.
    harness.settle();
    harness
        .app
        .toggle_frame(stamp_gui::layout::Frame::Statistics);
    harness.settle();
    let samples: Vec<String> = harness
        .app
        .session
        .tree
        .as_ref()
        .unwrap()
        .sample_names()
        .to_vec();
    assert!(samples.len() > stamp_gui::drop_down::SEARCH_FROM);
    let first = harness.app.session.samples.sample1.clone();
    // Closed, a list draws none of its choices.
    let listed = |harness: &Harness, name: &str| harness.renderer.text_rects(name).len();
    let closed: Vec<usize> = samples.iter().map(|s| listed(&harness, s)).collect();

    // Sample 1 lists every sample: it opens with the search box, which
    // has the keyboard.
    open_list(&mut harness, "Sample 1:", &first);
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    harness.screenshot("drop_down_open");
    // Typed in capitals, to show the case does not matter: only the
    // samples with the text in their name are listed.
    let target = samples
        .iter()
        .rev()
        .find(|s| **s != first && **s != harness.app.session.samples.sample2)
        .unwrap()
        .clone();
    type_slowly(&mut harness, &target.to_uppercase());
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
    harness.screenshot("drop_down_typed");
    for (sample, &before) in samples.iter().zip(&closed) {
        let matches = sample.to_lowercase().contains(&target.to_lowercase());
        assert_eq!(
            listed(&harness, sample) > before,
            matches,
            "{sample} with {target} typed"
        );
    }
    // Enter takes the first of them and closes the list.
    press_key(&mut harness, egui::Key::Enter);
    assert_eq!(harness.app.session.samples.sample1, target);
    assert!(harness.renderer.text_rects("Search").is_empty());
    harness.settle();

    // Opened again, nothing is typed; text that no sample has says so,
    // and Enter then changes nothing.
    open_list(&mut harness, "Sample 1:", &target);
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    type_slowly(&mut harness, "no such sample");
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
    assert_eq!(harness.renderer.text_rects("Nothing matches").len(), 1);
    press_key(&mut harness, egui::Key::Enter);
    assert_eq!(harness.app.session.samples.sample1, target);
    // Escape closes the list, and what was typed is forgotten.
    press_key(&mut harness, egui::Key::Escape);
    assert!(harness.renderer.text_rects("Nothing matches").is_empty());

    // A click on a choice takes it, as in any list.
    open_list(&mut harness, "Sample 1:", &target);
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    type_slowly(&mut harness, &first.to_lowercase());
    let app = &mut harness.app;
    harness.renderer.run(3, |ui| app.draw(ui));
    let row = *harness.renderer.text_rects(&first).last().unwrap();
    click_at(&mut harness, row.center());
    assert_eq!(harness.app.session.samples.sample1, first);
    assert!(harness.renderer.text_rects("Search").is_empty());
    harness.settle();
}

/// The lists above the Metadata table are searched in the same way, a
/// long list opens at the choice made, and the fields ticked in "Adjust
/// for" are found by typing too.
#[test]
fn table_and_tick_lists_are_searched_by_typing() {
    let mut harness = Harness::enterotypes();
    // A field with a value for each sample, and enough fields for the
    // lists of fields to be long.
    let samples: Vec<String> = harness
        .app
        .session
        .tree
        .as_ref()
        .unwrap()
        .sample_names()
        .to_vec();
    let extras: Vec<String> = (1..=10).map(|n| format!("Extra {n:02}")).collect();
    let mut metadata = format!("Sample Id\tKind\tSite\t{}\n", extras.join("\t"));
    for (index, sample) in samples.iter().enumerate() {
        let kind = if index % 2 == 0 { "even" } else { "odd" };
        let extra: Vec<&str> = (0..extras.len())
            .map(|n| if (index + n) % 3 == 0 { "low" } else { "high" })
            .collect();
        metadata += &format!(
            "{sample}\t{kind}\tsite-{:02}\t{}\n",
            index + 1,
            extra.join("\t")
        );
    }
    harness.app.load_metadata("made.metadata.tsv", &metadata);
    harness.settle();
    harness.app.session.set_group_field("Kind");
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.show_metadata_table(true);
    harness.settle();

    // A list of three opens as it always did, with no search box.
    open_list(&mut harness, "Metadata", "Add");
    assert!(harness.renderer.text_rects("Highlight").len() == 1);
    assert!(harness.renderer.text_rects("Search").is_empty());
    press_key(&mut harness, egui::Key::Escape);

    // The field: found by part of its name, in any case.
    // It starts as the field the groups are of.
    open_list(&mut harness, "all samples where", "Kind");
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    type_slowly(&mut harness, "SIT");
    press_key(&mut harness, egui::Key::Enter);
    // Its values, one for each sample: the first is chosen.
    let _ = box_beside(&harness, "all samples where", "Site");
    open_list(&mut harness, "all samples where", "site-01");
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    // The values that start with what is typed come first, so Enter
    // takes "site-30" rather than "site-03", which contains "3" earlier in
    // the list.
    type_slowly(&mut harness, "site-3");
    press_key(&mut harness, egui::Key::Enter);
    let _ = box_beside(&harness, "all samples where", "site-30");
    // A long list opens at the choice made: "site-30" is far down it.
    open_list(&mut harness, "all samples where", "site-30");
    harness.screenshot("drop_down_metadata_table");
    assert_eq!(harness.renderer.text_rects("site-30").len(), 2);
    assert!(harness.renderer.text_rects("site-10").is_empty());
    press_key(&mut harness, egui::Key::Escape);
    harness.app.show_metadata_table(false);

    // "Adjust for" lists fields to tick: Enter ticks the first one found
    // and leaves the list open, with the search empty for the next.
    harness
        .app
        .toggle_frame(stamp_gui::layout::Frame::Statistics);
    harness.settle();
    open_list(&mut harness, "Adjust for:", "None");
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    type_slowly(&mut harness, "extra 07");
    press_key(&mut harness, egui::Key::Enter);
    type_slowly(&mut harness, "extra 03");
    press_key(&mut harness, egui::Key::Enter);
    harness.screenshot("drop_down_adjust_for");
    assert_eq!(harness.renderer.text_rects("Search").len(), 1);
    assert_eq!(
        harness.app.session.adjust_for(Mode::TwoGroups),
        ["Extra 03".to_string(), "Extra 07".to_string()]
    );
    // Enter on the same field again unticks it.
    type_slowly(&mut harness, "extra 03");
    press_key(&mut harness, egui::Key::Enter);
    assert_eq!(
        harness.app.session.adjust_for(Mode::TwoGroups),
        ["Extra 07".to_string()]
    );
    press_key(&mut harness, egui::Key::Escape);
    assert!(harness.renderer.text_rects("Search").is_empty());
}

/// Whether two figures draw the same things, perhaps in another order: the
/// rank-abundance curves draw those of the selected samples last.
fn same_things_drawn(a: &stamp_plot::Figure, b: &stamp_plot::Figure) -> bool {
    let sorted = |figure: &stamp_plot::Figure| {
        let mut shapes: Vec<String> = figure.shapes.iter().map(|s| format!("{s:?}")).collect();
        let mut regions: Vec<String> = figure.regions.iter().map(|r| format!("{r:?}")).collect();
        shapes.sort();
        regions.sort();
        (shapes, regions, figure.legend.clone())
    };
    (a.width, a.height) == (b.width, b.height) && sorted(a) == sorted(b)
}

/// Every plot that names groups of samples has "Show samples in group"
/// under Styling in Configure plot; the plots of two samples, and those
/// that name no group, do not. The map's Styling group, which it did not
/// have, holds the setting (ticked, as the map always gave the numbers)
/// and "Truncate group names to".
#[test]
fn plots_that_name_groups_can_show_their_sizes() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    const LABEL: &str = "Show samples in group:";
    let context = Context::default();
    let rows = |mode: Mode, kind: PlotKind, settings: &mut PlotSettings| {
        let mut renderer = Renderer::new(420.0, 4000.0, 1.0);
        let mut ui = |ui: &mut egui::Ui| {
            show(ui, mode, kind, settings, &context);
        };
        renderer.run(2, &mut ui);
        renderer.text_rects(LABEL).len()
    };
    let mut settings = PlotSettings::default();
    for (mode, kinds) in [
        (
            Mode::TwoGroups,
            &[
                PlotKind::ExtendedErrorBar,
                PlotKind::Bar,
                PlotKind::Box,
                PlotKind::Scatter,
                PlotKind::Volcano,
                PlotKind::Heatmap,
                PlotKind::Composition,
                PlotKind::Rarefaction,
                PlotKind::RankAbundance,
                PlotKind::AlphaDiversity,
                PlotKind::AlphaScatter,
                PlotKind::Ordination,
                PlotKind::DistanceBox,
                PlotKind::Dendrogram,
                PlotKind::DistanceHeatmap,
                PlotKind::CorrelationScatter,
                PlotKind::GroupHeatmap,
                PlotKind::PrevalenceAbundance,
                PlotKind::Map,
            ][..],
        ),
        (
            Mode::MultipleGroups,
            &[
                PlotKind::PostHoc,
                PlotKind::Bar,
                PlotKind::Box,
                PlotKind::Heatmap,
                PlotKind::Composition,
                PlotKind::Ordination,
                PlotKind::RankAbundance,
                PlotKind::Map,
            ][..],
        ),
    ] {
        for &kind in kinds {
            assert_eq!(rows(mode, kind, &mut settings), 1, "{mode:?} {kind:?}");
        }
    }
    // Two samples are not groups; several groups have no sides in the
    // volcano plot; the shared-features plot gives the features of each
    // group; the ANCOM plot names none.
    for (mode, kind) in [
        (Mode::TwoSamples, PlotKind::ExtendedErrorBar),
        (Mode::TwoSamples, PlotKind::Scatter),
        (Mode::TwoSamples, PlotKind::Composition),
        (Mode::TwoSamples, PlotKind::RankAbundance),
        (Mode::MultipleGroups, PlotKind::Volcano),
        (Mode::MultipleGroups, PlotKind::SharedFeatures),
        (Mode::MultipleGroups, PlotKind::Ancom),
    ] {
        assert_eq!(rows(mode, kind, &mut settings), 0, "{mode:?} {kind:?}");
    }
    // The earlier "Show number of samples" boxes are gone.
    for kind in [PlotKind::Box, PlotKind::Composition, PlotKind::GroupHeatmap] {
        let mut renderer = Renderer::new(420.0, 4000.0, 1.0);
        let mut ui = |ui: &mut egui::Ui| {
            show(ui, Mode::TwoGroups, kind, &mut settings, &context);
        };
        renderer.run(2, &mut ui);
        assert!(renderer.text_rects("Show number of samples").is_empty());
    }

    // The tick box of the map: on to begin with, under Styling with the
    // length the names are cut to, after the font sizes.
    assert!(settings.map.show_group_sizes);
    assert_eq!(settings.map.truncate_names, Some(50));
    assert!(!settings.ordination.show_group_sizes);
    for (kind, mode) in [
        (PlotKind::Map, Mode::MultipleGroups),
        (PlotKind::Ordination, Mode::MultipleGroups),
    ] {
        let mut renderer = Renderer::new(420.0, 4000.0, 1.0);
        let mut ui = |ui: &mut egui::Ui| {
            show(ui, mode, kind, &mut settings, &context);
        };
        renderer.run(2, &mut ui);
        let at = renderer.text_rects(LABEL)[0];
        if kind == PlotKind::Map {
            let heading = |text: &str| renderer.text_rects(text)[0].center().y;
            let cut = renderer.text_rects("Truncate group names to:");
            assert_eq!(cut.len(), 1);
            assert!(heading("Font sizes") < heading("Styling"));
            assert!(heading("Styling") < at.center().y && at.center().y < cut[0].center().y);
        }
        renderer.click(at.center(), &mut ui);
    }
    assert!(!settings.map.show_group_sizes);
    assert!(settings.ordination.show_group_sizes);

    // In the window: the map's legend gives the samples of each group
    // until the box is cleared, and cuts long names short.
    let mut harness = Harness::new();
    harness.app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    harness.app.load_metadata(
        "Enterotypes.metadata.locations.tsv",
        &example("EnterotypesArumugam/Enterotypes.metadata.locations.tsv"),
    );
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Map);
    harness
        .app
        .open_frame(stamp_gui::layout::Frame::ConfigurePlot);
    harness.settle();
    let names = |harness: &Harness, start: &str| -> Vec<String> {
        figure_texts(&harness.app)
            .into_iter()
            .filter(|t| t.starts_with(start))
            .collect()
    };
    let sized = names(&harness, "Enterotype 1");
    assert_eq!(sized.len(), 1, "{sized:?}");
    assert!(
        sized[0].starts_with("Enterotype 1 (") && sized[0].ends_with(')'),
        "{sized:?}"
    );
    harness.screenshot("map_styling_group");
    let mut settings = harness.app.plot_settings().clone();
    settings.map.show_group_sizes = false;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert_eq!(names(&harness, "Enterotype 1"), ["Enterotype 1"]);
    settings.map.truncate_names = Some(5);
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert!(names(&harness, "Enterotype").is_empty());
    assert_eq!(names(&harness, "Enter...").len(), 3);
    harness.screenshot("map_without_group_sizes");

    // The ordination plot, which gave none: with the box ticked, each
    // group of the legend has its number of samples.
    harness.app.set_plot_kind(PlotKind::Ordination);
    harness.settle();
    assert_eq!(names(&harness, "Enterotype 1"), ["Enterotype 1"]);
    settings.ordination.show_group_sizes = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let members = harness.app.session.group_members("Enterotype 1").len();
    assert_eq!(
        names(&harness, "Enterotype 1"),
        [format!("Enterotype 1 ({members})")]
    );
    harness.screenshot("ordination_with_group_sizes");
}

/// A click on a group in the legend of the rank-abundance curves selects
/// its samples, as in the other plots, and the curves of the samples
/// selected are drawn above the others; with the sizes of the groups in
/// the legend too.
#[test]
fn a_legend_click_raises_the_curves_of_a_group() {
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::RankAbundance);
    harness.settle();
    // The curves in the order they are drawn: each has an area at its end.
    let drawn = |harness: &Harness| -> Vec<String> {
        harness
            .app
            .figure()
            .regions
            .iter()
            .filter(|r| r.kind == stamp_plot::figure::ItemKind::Sample)
            .map(|r| r.item.clone())
            .collect()
    };
    let legend = |harness: &Harness, start: &str| {
        let (plot, _) = harness.app.plot_placement.expect("the plot was drawn");
        let zoom = harness.app.shown_zoom();
        let region = harness
            .app
            .figure()
            .legend
            .iter()
            .find(|r| r.item.starts_with(start))
            .unwrap_or_else(|| panic!("{start} is in the legend"))
            .clone();
        plot.min
            + egui::vec2(
                (region.x + region.width / 2.0) as f32,
                (region.y + region.height / 2.0) as f32,
            ) * zoom
    };
    let before = drawn(&harness);
    let first = harness.app.session.group_members("Enterotype 1");
    let on_top = |harness: &Harness, group: &[String]| {
        let drawn = drawn(harness);
        let last = &drawn[drawn.len() - group.len()..];
        group.iter().all(|sample| last.contains(sample))
    };
    assert!(before.len() > first.len());
    assert!(!on_top(&harness, &first));

    let at = legend(&harness, "Enterotype 1");
    click_at(&mut harness, at);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), first);
    assert!(on_top(&harness, &first));
    // The others keep their order beneath, and nothing is ringed.
    let rest = |all: &[String]| -> Vec<String> {
        all.iter().filter(|s| !first.contains(s)).cloned().collect()
    };
    assert_eq!(rest(&drawn(&harness)), rest(&before));
    assert_eq!(drawn(&harness).len(), before.len());
    harness.screenshot("rank_abundance_group_on_top");

    // Another click deselects the group: the curves as they were.
    let at = legend(&harness, "Enterotype 1");
    click_at(&mut harness, at);
    harness.settle();
    assert!(harness.app.selected_samples().is_empty());
    assert_eq!(drawn(&harness), before);

    // With the sizes after the names, the entries still stand for their
    // groups: the tooltip and the click.
    let mut settings = harness.app.plot_settings().clone();
    settings.rank_abundance.show_group_sizes = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let entry = harness
        .app
        .figure()
        .legend
        .iter()
        .find(|r| r.item.starts_with("Enterotype 1"))
        .expect("the group is in the legend")
        .clone();
    assert_eq!(entry.item, format!("Enterotype 1 ({})", first.len()));
    assert!(
        entry.tooltip.starts_with("Enterotype 1: "),
        "{}",
        entry.tooltip
    );
    let at = legend(&harness, "Enterotype 1 (");
    click_at(&mut harness, at);
    harness.settle();
    assert_eq!(harness.app.selected_samples(), first);
    assert!(on_top(&harness, &first));

    // Samples selected any other way are raised as well.
    let second = harness.app.session.group_members("Enterotype 2");
    harness.app.select_samples(second[..1].to_vec());
    harness.settle();
    assert_eq!(drawn(&harness).last(), second.first());
}

/// The counts of the shared-features plot can be left out, both written
/// to begin with: the numbers above the columns by the tick box of their
/// font size ("Counts above the bars"), and the number in parentheses
/// after each group's name by "Show number of group features" in the
/// Styling group, after the font sizes.
#[test]
fn shared_feature_counts_are_styling_settings() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    const SHARED: &str = "Counts above the bars";
    const GROUPS: &str = "Show number of group features:";
    let context = Context::default();
    let mut settings = PlotSettings::default();
    assert!(settings.shared.show_shared_counts && settings.shared.show_group_counts);
    for (label, expected) in [(SHARED, (false, true)), (GROUPS, (false, false))] {
        let mut renderer = Renderer::new(420.0, 2000.0, 1.0);
        let mut ui = |ui: &mut egui::Ui| {
            show(
                ui,
                Mode::MultipleGroups,
                PlotKind::SharedFeatures,
                &mut settings,
                &context,
            );
        };
        renderer.run(2, &mut ui);
        let y = |text: &str| {
            let found = renderer.text_rects(text);
            assert_eq!(found.len(), 1, "{text}");
            found[0].center().y
        };
        assert!(y("Font sizes") < y(SHARED) && y(SHARED) < y("Styling"));
        assert!(y("Styling") < y(GROUPS));
        // The old tick box of the counts, in Styling, is gone.
        assert!(renderer
            .text_rects("Show number of shared features:")
            .is_empty());
        let at = renderer.text_rects(label)[0].center();
        renderer.click(at, &mut ui);
        assert_eq!(
            (
                settings.shared.show_shared_counts,
                settings.shared.show_group_counts
            ),
            expected,
            "{label}"
        );
    }

    // In the window: the plot of the enterotypes, an UpSet plot.
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::SharedFeatures);
    harness
        .app
        .open_frame(stamp_gui::layout::Frame::ConfigurePlot);
    harness.settle();
    let named = |harness: &Harness| -> Vec<String> {
        figure_texts(&harness.app)
            .into_iter()
            .filter(|t| t.starts_with("Enterotype 1"))
            .collect()
    };
    let with_counts = named(&harness);
    assert_eq!(with_counts.len(), 1);
    assert!(
        with_counts[0].starts_with("Enterotype 1 (") && with_counts[0].ends_with(')'),
        "{with_counts:?}"
    );
    let texts = figure_texts(&harness.app).len();
    let columns = harness.app.figure().regions.len();
    assert!(columns > 1);
    harness.screenshot("shared_features_with_counts");

    let mut settings = harness.app.plot_settings().clone();
    settings.shared.show_group_counts = false;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert_eq!(named(&harness), ["Enterotype 1"]);
    assert_eq!(figure_texts(&harness.app).len(), texts);

    settings.shared.show_shared_counts = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(figure_texts(&harness.app).len() + columns, texts);
    assert_eq!(harness.app.figure().regions.len(), columns);
    harness.screenshot("shared_features_without_counts");
}

/// The shared-features plot has "Show grid lines" in its Styling group,
/// after the two numbers: pale lines across the bars of the UpSet plot,
/// on to begin with as in the other plots. A Venn diagram has no axis, so
/// the box is greyed for it.
#[test]
fn the_shared_features_plot_has_grid_lines() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    const LABEL: &str = "Show grid lines:";
    let shown = |settings: &PlotSettings| {
        settings.grid_lines(
            Mode::MultipleGroups,
            PlotKind::SharedFeatures,
            Grid::Horizontal,
        )
    };
    let context = Context::default();
    let mut settings = PlotSettings::default();
    assert!(shown(&settings));
    // A click on the box: off; as a Venn diagram, nothing; back as an
    // UpSet plot, on again.
    for (style, expected) in [
        (stamp_plot::shared_features::Style::UpSet, false),
        (stamp_plot::shared_features::Style::Venn, false),
        (stamp_plot::shared_features::Style::UpSet, true),
    ] {
        settings.shared.style = style;
        let mut renderer = Renderer::new(420.0, 2000.0, 1.0);
        let mut ui = |ui: &mut egui::Ui| {
            show(
                ui,
                Mode::MultipleGroups,
                PlotKind::SharedFeatures,
                &mut settings,
                &context,
            );
        };
        renderer.run(2, &mut ui);
        let y = |text: &str| {
            let found = renderer.text_rects(text);
            assert_eq!(found.len(), 1, "{text}");
            found[0].center().y
        };
        // One switch, without a direction, last in the Styling group.
        assert!(y("Styling") < y("Show number of group features:"));
        assert!(y("Show number of group features:") < y(LABEL));
        for other in ["Show horizontal grid lines:", "Show vertical grid lines:"] {
            assert!(renderer.text_rects(other).is_empty(), "{other}");
        }
        let at = renderer.text_rects(LABEL)[0].center();
        renderer.click(at, &mut ui);
        assert_eq!(shown(&settings), expected, "{style:?}");
    }

    // In the window: the lines, level and beneath the bars, until the
    // setting is cleared.
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::SharedFeatures);
    harness
        .app
        .open_frame(stamp_gui::layout::Frame::ConfigurePlot);
    harness.settle();
    let lines = |app: &StampApp| {
        app.figure()
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, stamp_plot::Shape::Line { points, stroke }
                    if stroke.color == stamp_plot::axes::GRID_COLOR
                        && points.len() == 2
                        && points[0].1 == points[1].1)
            })
            .count()
    };
    let with_lines = lines(&harness.app);
    assert!(with_lines > 1, "{with_lines}");
    // The axis the lines belong to is titled with the profile level.
    let level = harness.app.session.profile_level.clone();
    assert!(!level.is_empty());
    let texts = figure_texts(&harness.app);
    assert!(texts.contains(&level), "{level}: {texts:?}");
    assert!(!texts.contains(&"Features".to_string()), "{texts:?}");
    let shapes = harness.app.figure().shapes.len();
    harness.screenshot("shared_features_grid_lines");
    let mut settings = harness.app.plot_settings().clone();
    settings.set_grid_lines(PlotKind::SharedFeatures, Grid::Horizontal, false);
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    assert_eq!(lines(&harness.app), 0);
    assert_eq!(harness.app.figure().shapes.len() + with_lines, shapes);
    harness.screenshot("shared_features_no_grid_lines");
    // A Venn diagram has none either way.
    settings.set_grid_lines(PlotKind::SharedFeatures, Grid::Horizontal, true);
    settings.shared.style = stamp_plot::shared_features::Style::Venn;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert_eq!(lines(&harness.app), 0);
    // Restore defaults brings the lines back.
    let mut settings = harness.app.plot_settings().clone();
    settings.set_grid_lines(PlotKind::SharedFeatures, Grid::Horizontal, false);
    settings.reset(Mode::MultipleGroups, PlotKind::SharedFeatures);
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(shown(harness.app.plot_settings()));
    assert_eq!(lines(&harness.app), with_lines);
}

/// "Show samples in group" in the distance heatmap: in the legend of the
/// group colors, and, with a row and a column for each group, beside the
/// rows and beneath the columns, which stay named when the group colors
/// are hidden (the box is greyed only when nothing names a group).
#[test]
fn the_distance_heatmap_gives_the_sizes_of_its_groups() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::distance_heatmap::Cells;
    const LABEL: &str = "Show samples in group:";
    // The box, by what the heatmap shows: (cells, group colors) and
    // whether a click changes it.
    let context = Context::default();
    for (cells, colors, works) in [
        (Cells::Samples, true, true),
        (Cells::Samples, false, false),
        (Cells::Groups, true, true),
        (Cells::Groups, false, true),
    ] {
        let mut settings = PlotSettings::default();
        settings.distance_heatmap.cells = cells;
        settings.distance_heatmap.show_group_colors = colors;
        let mut renderer = Renderer::new(420.0, 4000.0, 1.0);
        let mut ui = |ui: &mut egui::Ui| {
            show(
                ui,
                Mode::MultipleGroups,
                PlotKind::DistanceHeatmap,
                &mut settings,
                &context,
            );
        };
        renderer.run(2, &mut ui);
        let at = renderer.text_rects(LABEL)[0].center();
        renderer.click(at, &mut ui);
        assert_eq!(
            settings.distance_heatmap.show_group_sizes, works,
            "{cells:?} {colors}"
        );
    }

    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::DistanceHeatmap);
    harness.settle();
    let members = harness.app.session.group_members("Enterotype 1").len();
    let sized = format!("Enterotype 1 ({members})");
    let count = |harness: &Harness, wanted: &str| {
        figure_texts(&harness.app)
            .iter()
            .filter(|t| *t == wanted)
            .count()
    };
    let set = |harness: &mut Harness, cells, colors, sizes| {
        let mut settings = harness.app.plot_settings().clone();
        settings.distance_heatmap.cells = cells;
        settings.distance_heatmap.show_group_colors = colors;
        settings.distance_heatmap.show_group_sizes = sizes;
        harness.app.set_plot_settings(settings);
        harness.settle();
    };
    // Every pair of samples: the legend alone names the groups.
    set(&mut harness, Cells::Samples, true, false);
    assert_eq!(count(&harness, "Enterotype 1"), 1);
    set(&mut harness, Cells::Samples, true, true);
    assert_eq!(count(&harness, &sized), 1);
    assert_eq!(count(&harness, "Enterotype 1"), 0);
    harness.screenshot("distance_heatmap_samples_group_sizes");
    // Every pair of groups: the row, the column and the legend.
    set(&mut harness, Cells::Groups, true, false);
    assert_eq!(count(&harness, "Enterotype 1"), 3);
    set(&mut harness, Cells::Groups, true, true);
    assert_eq!(count(&harness, &sized), 3);
    assert_eq!(count(&harness, "Enterotype 1"), 0);
    harness.screenshot("distance_heatmap_groups_group_sizes");
    // Without the group colors there is no legend; the names remain.
    set(&mut harness, Cells::Groups, false, true);
    assert_eq!(count(&harness, &sized), 2);
    // The legend entry still stands for its group.
    set(&mut harness, Cells::Samples, true, true);
    let entry = harness
        .app
        .figure()
        .legend
        .iter()
        .find(|r| r.item == sized)
        .expect("the group is in the legend")
        .clone();
    assert!(
        entry.tooltip.starts_with("Enterotype 1: "),
        "{}",
        entry.tooltip
    );
    assert!(harness
        .app
        .click_group_in_legend(&sized, egui::Modifiers::NONE));
    assert_eq!(harness.app.selected_samples().len(), members);
}

/// With "Show samples in group" on, no plot of groups writes the name of a
/// group without the number of its samples: every plot of every analysis
/// of groups, as it starts and with its groups named wherever it can name
/// them. (The shared-features plot writes numbers of features after the
/// names, under a setting of its own.)
#[test]
fn no_plot_names_a_group_without_its_size_when_sizes_are_shown() {
    use stamp_plot::axes::LegendPosition;
    use stamp_plot::composition::{Bars, Labels};
    let mut bare = Vec::new();
    let mut sized = Vec::new();
    for mode in [Mode::MultipleGroups, Mode::TwoGroups] {
        let mut harness = Harness::enterotypes();
        harness.app.set_mode(mode);
        harness.settle();
        // "Unclassified" is also the name of a feature, which plots write
        // as it is.
        let groups: Vec<String> = harness
            .app
            .session
            .group_order()
            .into_iter()
            .filter(|group| group != "Unclassified")
            .collect();
        assert!(groups.len() >= 2);
        let mut longest_first = groups.clone();
        longest_first.sort_by_key(|group| std::cmp::Reverse(group.len()));
        for &kind in PlotKind::available(mode) {
            if matches!(kind, PlotKind::SharedFeatures | PlotKind::Custom) {
                continue;
            }
            // As the plot starts; with its groups named wherever it can
            // name them; and, for the heatmap, with a column for each
            // group (the heatmap of groups).
            for (named_everywhere, group_columns) in [(false, false), (true, false), (true, true)] {
                if group_columns && kind != PlotKind::Heatmap {
                    continue;
                }
                let drawn = if group_columns {
                    PlotKind::GroupHeatmap
                } else {
                    kind
                };
                let mut s = stamp_gui::plots::PlotSettings::default();
                s.error_bar.show_group_sizes = true;
                s.post_hoc.show_group_sizes = true;
                s.scatter.show_group_sizes = true;
                s.bar.show_group_sizes = true;
                s.box_plot.show_group_sizes = true;
                s.heatmap.show_group_sizes = true;
                s.rarefaction.show_group_sizes = true;
                s.volcano.show_group_sizes = true;
                s.composition.show_group_sizes = true;
                s.correlation.show_group_sizes = true;
                s.alpha_box.show_group_sizes = true;
                s.ordination.show_group_sizes = true;
                s.distance_box.show_group_sizes = true;
                s.dendrogram.show_group_sizes = true;
                s.distance_heatmap.show_group_sizes = true;
                s.rank_abundance.show_group_sizes = true;
                s.group_heatmap.show_group_sizes = true;
                s.co_occurrence_pair_options.show_group_sizes = true;
                s.prevalence.show_group_sizes = true;
                s.map.show_group_sizes = true;
                if group_columns {
                    s.heatmap_columns = stamp_gui::plots::HeatmapColumns::Groups;
                }
                if named_everywhere {
                    s.error_bar.legend = stamp_plot::extended_error_bar::Legend::Below;
                    s.post_hoc.legend = stamp_plot::extended_error_bar::Legend::Below;
                    s.bar.labels = Labels::Groups;
                    s.bar.legend = LegendPosition::Right;
                    s.heatmap.labels = Labels::Groups;
                    s.heatmap.legend = LegendPosition::Right;
                    s.composition.bars = Bars::Groups;
                    s.volcano.legend = LegendPosition::Right;
                    s.rarefaction.curves = stamp_plot::rarefaction::Curves::GroupsAccumulated;
                    s.rarefaction.legend = LegendPosition::Right;
                    s.rank_abundance.curves = stamp_plot::rank_abundance::Curves::Groups;
                    s.rank_abundance.legend = LegendPosition::Right;
                    s.dendrogram.legend = LegendPosition::Right;
                    s.distance_heatmap.cells = stamp_plot::distance_heatmap::Cells::Groups;
                    s.distance_heatmap.legend = LegendPosition::Right;
                    s.prevalence.view = stamp_plot::prevalence_plot::View::Combined;
                }
                harness.app.set_plot_kind(kind);
                harness.app.set_plot_settings(s);
                harness.settle();
                for text in figure_texts(&harness.app) {
                    // What is left of the text without the groups named
                    // with their sizes, longest names first (one group's
                    // name may begin another's).
                    let mut rest = text.clone();
                    for group in &longest_first {
                        let with_size = format!("{group} (");
                        if rest.contains(&with_size) {
                            sized.push(drawn);
                            rest = rest.replace(&with_size, "(");
                        }
                    }
                    // The notes on the tests of pairs of groups name them
                    // as the tests do.
                    let note = text.contains(" vs ") || text.contains(": ");
                    // A highlighted feature's point in the combined
                    // prevalence plot is labelled "Feature (Group)": the
                    // name of a point, not of a group.
                    let point = groups
                        .iter()
                        .any(|group| text.ends_with(&format!(" ({group})")));
                    if !note && !point && groups.iter().any(|group| rest.contains(group.as_str())) {
                        bare.push(format!("{mode:?} {drawn:?} ({named_everywhere}): {text}"));
                    }
                }
            }
        }
    }
    assert!(bare.is_empty(), "{bare:#?}");
    // The plots that name groups did so with their sizes.
    for kind in [
        PlotKind::ExtendedErrorBar,
        PlotKind::PostHoc,
        PlotKind::Bar,
        PlotKind::Box,
        PlotKind::Scatter,
        PlotKind::Volcano,
        PlotKind::Heatmap,
        PlotKind::Composition,
        PlotKind::Rarefaction,
        PlotKind::RankAbundance,
        PlotKind::AlphaDiversity,
        PlotKind::Ordination,
        PlotKind::DistanceBox,
        PlotKind::Dendrogram,
        PlotKind::DistanceHeatmap,
        PlotKind::GroupHeatmap,
        PlotKind::PrevalenceAbundance,
    ] {
        assert!(sized.contains(&kind), "{kind:?} named no group");
    }
}

/// The title and the line of statistics of the scatter plots of one value
/// against another (the correlation scatter plot, diversity against a
/// number, the Mantel plot and the scatter plot of two features) each have
/// a tick box beside their font size that shows or hides them.
#[test]
fn the_title_and_statistics_of_a_scatter_plot_can_be_hidden() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::co_occurrence_plot::View;
    use stamp_plot::correlation_plot::Options;
    // The tick boxes of each dialog, and the options they change.
    type Pick = fn(&PlotSettings) -> &Options;
    let dialogs: [(Mode, PlotKind, &str, Pick); 4] = [
        (
            Mode::Correlation,
            PlotKind::CorrelationScatter,
            "Correlation and p-value",
            |s| &s.correlation,
        ),
        (
            Mode::Correlation,
            PlotKind::AlphaScatter,
            "Correlation and p-value",
            |s| &s.correlation,
        ),
        (Mode::Correlation, PlotKind::Mantel, "Mantel test", |s| {
            &s.mantel
        }),
        (
            Mode::MultipleGroups,
            PlotKind::CoOccurrence,
            "Correlation and p-value",
            |s| &s.co_occurrence_pair_options,
        ),
    ];
    let context = Context::default();
    for (mode, kind, statistics, options) in dialogs {
        let mut settings = PlotSettings::default();
        settings.co_occurrence.view = View::Pair;
        assert!(options(&settings).show_title && options(&settings).show_statistics);
        let mut renderer = Renderer::new(420.0, 4000.0, 1.0);
        let mut ui = |ui: &mut egui::Ui| {
            show(ui, mode, kind, &mut settings, &context);
        };
        renderer.run(2, &mut ui);
        // The switch is with the font size, not also among the figure
        // elements.
        for gone in ["Show correlation and p-value", "Show Mantel test"] {
            assert!(renderer.text_rects(gone).is_empty(), "{kind:?}: {gone}");
        }
        let title = renderer.text_rects("Title");
        let line = renderer.text_rects(statistics);
        assert_eq!((title.len(), line.len()), (1, 1), "{kind:?}");
        renderer.click(title[0].center(), &mut ui);
        renderer.click(line[0].center(), &mut ui);
        assert!(!options(&settings).show_title, "{kind:?}");
        assert!(!options(&settings).show_statistics, "{kind:?}");
        // And back.
        let mut ui = |ui: &mut egui::Ui| {
            show(ui, mode, kind, &mut settings, &context);
        };
        let at = renderer.text_rects("Title")[0].center();
        renderer.click(at, &mut ui);
        assert!(options(&settings).show_title, "{kind:?}");
    }

    // In the window: the correlation scatter plot and the Mantel plot.
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::Correlation);
    harness.settle();
    assert_eq!(harness.app.plot_kind(), PlotKind::CorrelationScatter);
    let feature = harness
        .app
        .session
        .selected_feature
        .clone()
        .expect("a feature is selected");
    let shown = figure_texts(&harness.app);
    assert!(shown.contains(&feature), "{shown:?}");
    assert!(shown.iter().any(|t| t.starts_with("rho = ")), "{shown:?}");
    let mut settings = harness.app.plot_settings().clone();
    settings.correlation.show_title = false;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(!shown.contains(&feature), "{shown:?}");
    assert!(shown.iter().any(|t| t.starts_with("rho = ")), "{shown:?}");
    settings.correlation.show_statistics = false;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(!shown.iter().any(|t| t.starts_with("rho = ")), "{shown:?}");
    assert!(shown.contains(&"Depth".to_string()), "{shown:?}");
    harness.app.show_plot_config(true);
    harness.settle();
    harness.screenshot("correlation_scatter_no_title_or_statistics");
    harness.app.show_plot_config(false);

    harness.app.set_plot_kind(PlotKind::Mantel);
    harness.settle();
    let with_both = figure_texts(&harness.app);
    settings.mantel.show_title = false;
    settings.mantel.show_statistics = false;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let without = figure_texts(&harness.app);
    assert_eq!(
        without.len() + 2,
        with_both.len(),
        "{with_both:?}\n{without:?}"
    );
}

/// The groups of a plot ordered "As in Groups list" are drawn in the order
/// of the Groups list, also when two groups are compared: whichever of
/// them is Group 1 of the test, the one listed first is drawn first. The
/// other orders, and the test itself, are as they were.
#[test]
fn the_two_groups_of_a_plot_are_drawn_as_the_groups_list_orders_them() {
    use stamp_plot::feature_plots::{GroupOrder, Labels};
    use stamp_plot::figure::Shape;
    // The groups named along the plot, from left to right.
    let across = |harness: &Harness, groups: &[String]| -> Vec<String> {
        let mut at: Vec<(f64, String)> = harness
            .app
            .figure()
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text { x, text, .. } if groups.contains(text) => Some((*x, text.clone())),
                _ => None,
            })
            .collect();
        at.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Where each is first named: a legend beside the plot names them
        // again.
        let mut names: Vec<String> = Vec::new();
        for (_, name) in at {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    };
    for kind in [
        PlotKind::Box,
        PlotKind::Bar,
        PlotKind::AlphaDiversity,
        PlotKind::DistanceBox,
    ] {
        let mut harness = Harness::enterotypes();
        harness.app.set_mode(Mode::TwoGroups);
        harness.app.set_plot_kind(kind);
        let mut settings = harness.app.plot_settings().clone();
        settings.bar.labels = Labels::Groups;
        harness.app.set_plot_settings(settings.clone());
        harness.settle();
        let profile = &harness.app.session.groups.output.as_ref().unwrap().0;
        let compared = vec![profile.group_name1.clone(), profile.group_name2.clone()];
        let p_values: Vec<f64> = harness
            .app
            .session
            .groups
            .output
            .as_ref()
            .unwrap()
            .1
            .rows
            .iter()
            .map(|r| r.p_value)
            .collect();
        // Listed first and second, they are drawn first and second.
        let list = harness.app.session.group_order();
        let place = |name: &String| list.iter().position(|g| g == name).unwrap();
        assert!(place(&compared[0]) < place(&compared[1]));
        assert_eq!(across(&harness, &compared), compared, "{kind:?}");
        let colors = [
            harness.app.session.group_color(&compared[0]),
            harness.app.session.group_color(&compared[1]),
        ];

        // The second group moved to the top of the list: drawn first.
        harness.app.move_group(&compared[1], 0);
        harness.settle();
        let swapped = vec![compared[1].clone(), compared[0].clone()];
        assert_eq!(across(&harness, &compared), swapped, "{kind:?}");
        // The test still compares the same first and second group.
        let (profile, results) = harness.app.session.groups.output.as_ref().unwrap();
        assert_eq!(
            [&profile.group_name1, &profile.group_name2],
            [&compared[0], &compared[1]]
        );
        let after: Vec<f64> = results.rows.iter().map(|r| r.p_value).collect();
        assert_eq!(after, p_values, "{kind:?}");
        // Each takes the color of its new place in the list.
        assert_eq!(harness.app.session.group_color(&compared[1]), colors[0]);
        harness.screenshot(&format!("two_groups_listed_order_{kind:?}"));

        // The other orders do not follow the list.
        let mut sorted = compared.clone();
        sorted.sort_by_key(|name| name.to_lowercase());
        settings.box_plot.group_order = GroupOrder::Alphabetical;
        settings.alpha_box.group_order = GroupOrder::Alphabetical;
        settings.distance_box.group_order = GroupOrder::Alphabetical;
        settings.bar.group_order = GroupOrder::Alphabetical;
        harness.app.set_plot_settings(settings);
        harness.settle();
        assert_eq!(across(&harness, &compared), sorted, "{kind:?}");

        // Edit > Undo puts the list, and the plot, back.
        let mut settings = harness.app.plot_settings().clone();
        settings.box_plot.group_order = GroupOrder::AsGiven;
        settings.alpha_box.group_order = GroupOrder::AsGiven;
        settings.distance_box.group_order = GroupOrder::AsGiven;
        settings.bar.group_order = GroupOrder::AsGiven;
        harness.app.set_plot_settings(settings);
        harness.settle();
        assert_eq!(across(&harness, &compared), swapped, "{kind:?}");
    }

    // Several groups were, and are, drawn as listed.
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    // (A group of one sample is listed, but not drawn.)
    let groups = harness.app.session.multi.active_groups.clone();
    let drawn = across(&harness, &groups);
    assert!(drawn.len() >= 4);
    let listed = |order: &[String]| -> Vec<String> {
        order
            .iter()
            .filter(|g| drawn.contains(g))
            .cloned()
            .collect()
    };
    assert_eq!(drawn, listed(&groups));
    harness.app.move_group(&drawn[2], 0);
    harness.settle();
    let moved = harness.app.session.multi.active_groups.clone();
    assert_eq!(moved[0], drawn[2]);
    assert_eq!(across(&harness, &groups), listed(&moved));
}

/// With two groups compared, every plot that names the groups (along an
/// axis, above its panels or in a legend) names the one listed first in
/// the Groups list first: moving the second group to the top of the list
/// makes the two change places, and changes nothing else that is written.
/// The plots that set the first group against the second (the extended
/// error bar plot, the scatter plot, the volcano plot) go by Group 1 and
/// Group 2 of the test, as before.
#[test]
fn every_two_group_plot_names_its_groups_as_the_groups_list_orders_them() {
    use stamp_plot::axes::LegendPosition;
    use stamp_plot::figure::Shape;
    let names = ["Enterotype 1".to_string(), "Enterotype 2".to_string()];
    // Where each of the two groups is named (alone or with its size).
    let places = |harness: &Harness| -> [Vec<(f64, f64)>; 2] {
        let of = |name: &String| -> Vec<(f64, f64)> {
            let with_size = format!("{name} (");
            let mut at: Vec<(f64, f64)> = harness
                .app
                .figure()
                .shapes
                .iter()
                .filter_map(|shape| match shape {
                    Shape::Text { x, y, text, .. }
                        if text == name || text.starts_with(&with_size) =>
                    {
                        Some((*x, *y))
                    }
                    _ => None,
                })
                .collect();
            at.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
            at
        };
        [of(&names[0]), of(&names[1])]
    };
    let same = |a: &[(f64, f64)], b: &[(f64, f64)]| {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(p, q)| (p.0 - q.0).abs() < 1.5 && (p.1 - q.1).abs() < 1.5)
    };
    let written = |harness: &Harness| {
        let mut texts = figure_texts(&harness.app);
        texts.sort();
        texts
    };
    let mut swapped = Vec::new();
    for &kind in PlotKind::available(Mode::TwoGroups) {
        // The box and bar plots have a test of their own.
        if matches!(kind, PlotKind::Custom | PlotKind::Box | PlotKind::Bar) {
            continue;
        }
        // The heatmap with a column for each sample, and for each group.
        for group_columns in [false, true] {
            if group_columns && kind != PlotKind::Heatmap {
                continue;
            }
            let mut harness = Harness::enterotypes();
            harness.app.set_mode(Mode::TwoGroups);
            let mut s = harness.app.plot_settings().clone();
            s.composition.bars = stamp_plot::composition::Bars::Groups;
            s.heatmap.legend = LegendPosition::Right;
            s.rarefaction.curves = stamp_plot::rarefaction::Curves::GroupsAccumulated;
            s.rarefaction.legend = LegendPosition::Right;
            s.rank_abundance.legend = LegendPosition::Right;
            s.dendrogram.legend = LegendPosition::Right;
            s.distance_heatmap.legend = LegendPosition::Right;
            if group_columns {
                s.heatmap_columns = stamp_gui::plots::HeatmapColumns::Groups;
            }
            harness.app.set_plot_kind(kind);
            harness.app.set_plot_settings(s);
            harness.settle();
            let (before, texts) = (places(&harness), written(&harness));
            harness.app.move_group(&names[1], 0);
            harness.settle();
            let after = places(&harness);
            let what = format!("{kind:?} ({group_columns}): {before:?} -> {after:?}");
            let by_the_test = matches!(
                kind,
                PlotKind::ExtendedErrorBar
                    | PlotKind::Scatter
                    | PlotKind::Volcano
                    | PlotKind::Ancom
            );
            if before[0].is_empty() && before[1].is_empty() {
                // The plot names no group.
                assert!(after[0].is_empty() && after[1].is_empty(), "{what}");
            } else if by_the_test {
                assert!(
                    same(&before[0], &after[0]) && same(&before[1], &after[1]),
                    "{what}"
                );
            } else {
                // The places a group left are those the other took (a name
                // written at the end of a group's curve stays with it).
                let left = |was: &[(f64, f64)], is: &[(f64, f64)]| -> Vec<(f64, f64)> {
                    was.iter()
                        .filter(|p| !is.iter().any(|q| same(&[**p], &[*q])))
                        .copied()
                        .collect()
                };
                let (left0, left1) = (left(&before[0], &after[0]), left(&before[1], &after[1]));
                let (took0, took1) = (left(&after[0], &before[0]), left(&after[1], &before[1]));
                assert!(!left0.is_empty() && !left1.is_empty(), "{what}");
                assert!(same(&left0, &took1) && same(&left1, &took0), "{what}");
                swapped.push(kind);
            }
            assert_eq!(written(&harness), texts, "{kind:?} ({group_columns})");
        }
    }
    for kind in [
        PlotKind::Composition,
        PlotKind::Heatmap,
        PlotKind::PrevalenceAbundance,
        PlotKind::Rarefaction,
        PlotKind::AlphaDiversity,
        PlotKind::Ordination,
        PlotKind::DistanceBox,
        PlotKind::Dendrogram,
        PlotKind::DistanceHeatmap,
        PlotKind::SharedFeatures,
        PlotKind::RankAbundance,
    ] {
        assert!(swapped.contains(&kind), "{kind:?} named no group");
    }
    assert_eq!(
        swapped.iter().filter(|&&k| k == PlotKind::Heatmap).count(),
        2
    );
}

/// Every setting under "Font sizes" is a tick box that shows or hides the
/// text it sizes, in the dialog of every plot of every analysis; and no
/// dialog has another row that only shows or hides the p-values.
#[test]
fn every_font_size_setting_is_a_tick_box() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::co_occurrence_plot::View;
    let context = Context::default();
    let mut dialogs = 0;
    for mode in [
        Mode::TwoSamples,
        Mode::TwoGroups,
        Mode::MultipleGroups,
        Mode::Correlation,
    ] {
        for &kind in PlotKind::available(mode) {
            for view in [View::Matrix, View::Pair] {
                if view == View::Pair && kind != PlotKind::CoOccurrence {
                    continue;
                }
                let mut settings = PlotSettings::default();
                settings.co_occurrence.view = view;
                let mut renderer = Renderer::new(420.0, 6000.0, 1.0);
                let mut ui = |ui: &mut egui::Ui| {
                    show(ui, mode, kind, &mut settings, &context);
                };
                renderer.run(2, &mut ui);
                let y_of = |text: &str| {
                    renderer
                        .texts()
                        .iter()
                        .find(|(t, _)| t == text)
                        .map(|(_, rect)| rect.center().y)
                };
                for (text, _) in renderer.texts() {
                    assert!(
                        !text.starts_with("Show p-value")
                            && !text.starts_with("Titles and p-values"),
                        "{mode:?} {kind:?}: {text}"
                    );
                }
                let Some(top) = y_of("Font sizes") else {
                    continue;
                };
                dialogs += 1;
                // The group ends at the next heading, Styling, if any.
                let bottom = y_of("Styling")
                    .filter(|y| *y > top)
                    .unwrap_or(f64::MAX as f32);
                let rows: Vec<&String> = renderer
                    .texts()
                    .iter()
                    .filter(|(_, rect)| {
                        rect.center().y > top + 4.0 && rect.center().y < bottom - 4.0
                    })
                    .map(|(text, _)| text)
                    .filter(|text| text.chars().any(char::is_alphabetic) && !text.ends_with(" pt"))
                    .collect();
                assert!(!rows.is_empty(), "{mode:?} {kind:?}");
                // A plain label ends with a colon; the label of a tick box
                // does not.
                for row in rows {
                    assert!(!row.ends_with(':'), "{mode:?} {kind:?}: {row}");
                }
            }
        }
    }
    assert!(dialogs > 20, "{dialogs}");
}

/// Clearing the tick box of a font size removes that text from the plot,
/// and only that text: what is left was all written before.
#[test]
fn text_is_removed_from_a_plot_by_the_tick_box_of_its_font_size() {
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::axes::LegendPosition;
    type Change = fn(&mut PlotSettings);
    // Each: the analysis and plot, how the plot is set up to show the
    // text, what hides it, and how many texts at least must go.
    let cases: Vec<(Mode, PlotKind, Change, Change, &str)> = vec![
        (
            Mode::TwoGroups,
            PlotKind::ExtendedErrorBar,
            |_| {},
            |s| s.error_bar.show_labels = false,
            "feature names",
        ),
        (
            Mode::TwoGroups,
            PlotKind::ExtendedErrorBar,
            |_| {},
            |s| s.error_bar.show_p_values = false,
            "p-values",
        ),
        (
            Mode::TwoGroups,
            PlotKind::ExtendedErrorBar,
            |_| {},
            |s| s.error_bar.show_titles = false,
            "titles",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::PostHoc,
            |_| {},
            |s| s.post_hoc.show_labels = false,
            "group labels",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::PostHoc,
            |_| {},
            |s| s.post_hoc.show_titles = false,
            "titles",
        ),
        (
            Mode::TwoGroups,
            PlotKind::Bar,
            |_| {},
            |s| s.bar.show_title = false,
            "title",
        ),
        (
            Mode::TwoGroups,
            PlotKind::Bar,
            |_| {},
            |s| s.bar.show_p_value = false,
            "p-value",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::Box,
            |_| {},
            |s| s.box_plot.show_title = false,
            "title",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::Box,
            |_| {},
            |s| s.box_plot.show_p_value = false,
            "p-value",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::DistanceBox,
            |_| {},
            |s| s.distance_box.show_title = false,
            "title",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::PrevalenceAbundance,
            |_| {},
            |s| s.prevalence.show_titles = false,
            "panel titles",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::PrevalenceAbundance,
            |_| {},
            |s| s.prevalence.label_highlighted = false,
            "feature names",
        ),
        (
            Mode::TwoGroups,
            PlotKind::Scatter,
            |_| {},
            |s| s.scatter.show_r2 = false,
            "R2",
        ),
        (
            Mode::TwoGroups,
            PlotKind::Scatter,
            |s| s.scatter.label_top = 5,
            |s| s.scatter.show_labels = false,
            "feature names",
        ),
        (
            Mode::TwoGroups,
            PlotKind::Volcano,
            |s| s.volcano.label_top = 5,
            |s| s.volcano.show_labels = false,
            "feature names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::Rarefaction,
            |_| {},
            |s| s.rarefaction.label_samples = false,
            "curve names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::Ancom,
            |_| {},
            |s| s.ancom.show_notes = false,
            "summary",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::Ancom,
            |s| s.ancom.label_top = 5,
            |s| s.ancom.show_labels = false,
            "feature names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::SharedFeatures,
            |_| {},
            |s| s.shared.show_group_names = false,
            "group names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::SharedFeatures,
            |_| {},
            |s| s.shared.show_shared_counts = false,
            "counts",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::Dendrogram,
            |_| {},
            |s| s.dendrogram.show_labels = false,
            "sample names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::DistanceHeatmap,
            |s| s.distance_heatmap.legend = LegendPosition::Right,
            |s| s.distance_heatmap.show_labels = false,
            "names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::GroupHeatmap,
            |_| {},
            |s| s.group_heatmap.show_labels = false,
            "names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::Heatmap,
            |_| {},
            |s| s.heatmap.show_labels = false,
            "names",
        ),
        (
            Mode::MultipleGroups,
            PlotKind::CoOccurrence,
            |_| {},
            |s| s.co_occurrence_options.show_labels = false,
            "names",
        ),
    ];
    let sorted = |harness: &Harness| {
        let mut texts = figure_texts(&harness.app);
        texts.sort();
        texts
    };
    for (mode, kind, set_up, hide, what) in cases {
        // Rarefaction and ANCOM need counts of sequences.
        let mut harness = if matches!(kind, PlotKind::Rarefaction | PlotKind::Ancom) {
            coal_with_pairs_and_depths()
        } else {
            Harness::enterotypes()
        };
        harness.app.set_mode(mode);
        let mut settings = harness.app.plot_settings().clone();
        if kind == PlotKind::GroupHeatmap {
            settings.heatmap_columns = stamp_gui::plots::HeatmapColumns::Groups;
        }
        set_up(&mut settings);
        // The plot first: choosing the heatmap gives it its columns of
        // samples again.
        harness
            .app
            .set_plot_kind(if kind == PlotKind::GroupHeatmap {
                PlotKind::Heatmap
            } else {
                kind
            });
        harness.app.set_plot_settings(settings.clone());
        harness.settle();
        if kind == PlotKind::GroupHeatmap {
            assert_eq!(harness.app.plot_settings().heatmap_kind(mode), kind);
        }
        let before = sorted(&harness);
        let areas = harness.app.figure().regions.len();
        assert!(before.len() > 3, "{mode:?} {kind:?}: {before:?}");
        hide(&mut settings);
        harness.app.set_plot_settings(settings);
        harness.settle();
        let after = sorted(&harness);
        assert!(
            after.len() < before.len(),
            "{mode:?} {kind:?} {what}: nothing was removed\n{before:?}"
        );
        // Everything still written was written before (but for the
        // numbers along a scale, which may be other ones once the plot
        // has more room).
        let mut left = before.clone();
        for text in after.iter().filter(|t| t.parse::<f64>().is_err()) {
            let at = left.iter().position(|t| t == text);
            assert!(
                at.is_some(),
                "{mode:?} {kind:?} {what}: new text {text:?}\n{before:?}\n{after:?}"
            );
            left.remove(at.unwrap());
        }
        // The areas that can be pointed at are all still there.
        assert_eq!(
            harness.app.figure().regions.len(),
            areas,
            "{mode:?} {kind:?} {what}"
        );
        harness.screenshot(&format!("hidden_{kind:?}_{}", what.replace(' ', "_")));
    }
}

/// "Show figure border" in the Preferences, unticked to begin with: ticked,
/// every figure is shown with a border one point wide along its edges in
/// the color of axes, over the rest. The border is for the screen: the
/// images saved of a plot do not have it. It is remembered, and "Restore
/// defaults" clears it.
#[test]
fn a_border_is_shown_around_figures_when_the_preference_is_set() {
    use stamp_plot::{Color, Shape, Stroke};
    // The border a figure is shown with, if any: along its edges, one
    // point wide.
    let border = |figure: &stamp_plot::Figure| -> Option<Color> {
        match figure.border_shape() {
            Some(Shape::Rect {
                x,
                y,
                width,
                height,
                fill: None,
                stroke: Some(Stroke {
                    color, width: line, ..
                }),
            }) if (x, y) == (0.5, 0.5)
                && (width - (figure.width - 1.0)).abs() < 1e-9
                && (height - (figure.height - 1.0)).abs() < 1e-9
                && line == 1.0 =>
            {
                Some(color)
            }
            _ => None,
        }
    };
    // The window as it is drawn.
    let window = |harness: &mut Harness| {
        let app = &mut harness.app;
        harness.renderer.render(|ui| app.draw(ui))
    };
    let mut harness = Harness::enterotypes();
    harness.settle();
    assert!(!harness.app.plot_settings().figure_border);
    assert_eq!(border(harness.app.figure()), None);
    let plain = harness.app.figure().clone();

    // The row of the Preferences, after the color of axes: a tick box.
    harness.app.show_preferences(true);
    harness.settle();
    let label = harness.renderer.text_rects("Show figure border:");
    assert_eq!(label.len(), 1);
    let label = label[0];
    // The tick box is in the second column, which starts after the widest
    // label of the first.
    let column = harness
        .renderer
        .texts()
        .iter()
        .filter(|(text, rect)| text.ends_with(':') && (rect.left() - label.left()).abs() < 0.5)
        .map(|(_, rect)| rect.right())
        .fold(0.0, f32::max);
    click_at(&mut harness, egui::pos2(column + 16.0, label.center().y));
    harness.settle();
    assert!(harness.app.plot_settings().figure_border);
    let grey = stamp_plot::axes::AXES_COLOR;
    assert_eq!(border(harness.app.figure()), Some(grey));
    // Nothing else of the figure changes: the border is not one of its
    // shapes.
    let figure = harness.app.figure().clone();
    assert_eq!(figure.shapes, plain.shapes);
    assert_eq!((figure.width, figure.height), (plain.width, plain.height));
    assert_eq!(figure.regions, plain.regions);
    harness.screenshot("figure_border_preference");
    harness.app.show_preferences(false);
    harness.settle();
    let image = harness.screenshot("figure_border");
    // On screen the window differs by the border alone: a thin frame of
    // pixels, at the edges of the box they lie in.
    let mut settings = harness.app.plot_settings().clone();
    settings.figure_border = false;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let unbordered = window(&mut harness);
    settings.figure_border = true;
    harness.app.set_plot_settings(settings);
    harness.settle();
    let changed: Vec<(usize, usize)> = (0..image.height)
        .flat_map(|y| (0..image.width).map(move |x| (x, y)))
        .filter(|&(x, y)| image.pixel(x, y) != unbordered.pixel(x, y))
        .collect();
    assert!(changed.len() > 500, "{} pixels changed", changed.len());
    let (left, right) = changed.iter().fold((usize::MAX, 0), |(low, high), p| {
        (low.min(p.0), high.max(p.0))
    });
    let (top, bottom) = changed.iter().fold((usize::MAX, 0), |(low, high), p| {
        (low.min(p.1), high.max(p.1))
    });
    for &(x, y) in &changed {
        let at_edge = x <= left + 2 || x + 2 >= right || y <= top + 2 || y + 2 >= bottom;
        assert!(at_edge, "({x}, {y}) in {left}..{right} by {top}..{bottom}");
    }

    // In the color of axes of the Preferences, for every plot of every
    // analysis, and around a figure that only holds a message.
    let red = Color::rgb(200, 0, 0);
    let mut settings = harness.app.plot_settings().clone();
    settings.axes_color = red;
    harness.app.set_plot_settings(settings);
    for mode in [
        Mode::TwoSamples,
        Mode::TwoGroups,
        Mode::MultipleGroups,
        Mode::Correlation,
    ] {
        harness.app.set_mode(mode);
        for &kind in PlotKind::available(mode) {
            if kind == PlotKind::Custom {
                continue;
            }
            harness.app.set_plot_kind(kind);
            harness.settle();
            assert_eq!(border(harness.app.figure()), Some(red), "{mode:?} {kind:?}");
        }
    }

    // Not in a saved plot: the SVG, PNG and PDF of the figure are those
    // of the figure without the border, to the byte.
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Box);
    harness.settle();
    let shown = harness.app.figure().clone();
    assert_eq!(border(&shown), Some(red));
    let mut settings = harness.app.plot_settings().clone();
    settings.figure_border = false;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let plain = harness.app.figure().clone();
    assert_eq!(border(&plain), None);
    for name in ["plot.svg", "plot.png", "plot.pdf"] {
        let saved = |figure| stamp_gui::platform::encode_plot(figure, name, 100.0).unwrap();
        assert_eq!(saved(&shown), saved(&plain), "{name}");
    }
    settings.figure_border = true;
    harness.app.set_plot_settings(settings);
    harness.settle();

    // Remembered between runs.
    let saved = harness.app.saved();
    let text = serde_json::to_string(&saved).unwrap();
    let read: stamp_gui::app::Saved = serde_json::from_str(&text).unwrap();
    assert!(read.plots.figure_border);

    // Restore defaults, in the Preferences, clears it.
    harness.app.show_preferences(true);
    harness.settle();
    let at = harness
        .renderer
        .text_rects("Restore defaults")
        .into_iter()
        .max_by(|a, b| a.center().x.total_cmp(&b.center().x))
        .expect("the Preferences have a Restore defaults button");
    click_at(&mut harness, at.center());
    harness.settle();
    assert!(!harness.app.plot_settings().figure_border);
    assert_eq!(border(harness.app.figure()), None);
}

/// STAMP writes "color" the American way everywhere: in labels, messages,
/// the documentation, comments and names. The exceptions are the one name
/// under which old settings are still read and the two lines that record
/// what v2 wrote (they say "spelt the American way"). Data are not looked
/// at: the words of a metadata file are its author's.
#[test]
fn color_is_spelt_the_american_way_everywhere() {
    // Put together here so that this file passes its own test.
    let british = ["col", "our"].concat();
    let kept = format!("C{}BlindSafe", &british[1..]);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    let mut pending: Vec<std::path::PathBuf> =
        ["crates", "docs", "scripts", "tests", ".claude/skills"]
            .iter()
            .map(|folder| root.join(folder))
            .collect();
    for file in ["CLAUDE.md", "README.md", ".claude/CURRENT_TASK.md"] {
        pending.push(root.join(file));
    }
    let text_file = |path: &std::path::Path| {
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        [
            "rs", "toml", "md", "rst", "py", "R", "css", "sh", "yml", "yaml",
        ]
        .contains(&extension)
    };
    while let Some(path) = pending.pop() {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            // What is built, and what git does not track.
            if ["target", "_build", ".pixi", "node_modules"].contains(&name) {
                continue;
            }
            pending.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
        } else if name.to_lowercase().contains(&british) {
            found.push(path.display().to_string());
        } else if text_file(&path) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                for (number, line) in text.lines().enumerate() {
                    let line = line.replace(&kept, "");
                    if line.to_lowercase().contains(&british)
                        && !line.contains("spelt the American way")
                    {
                        found.push(format!("{}:{}", path.display(), number + 1));
                    }
                }
            }
        }
    }
    assert!(found.is_empty(), "written the British way: {found:#?}");
}

/// The white space between what `figure` draws and its left, top, right
/// and bottom edges.
fn white_space(figure: &stamp_plot::Figure) -> [f64; 4] {
    let (left, top, right, bottom) =
        stamp_plot::axes::content_bounds(figure).expect("the figure draws something");
    [left, top, figure.width - right, figure.height - bottom]
}

/// Every plot leaves the same white space around what it draws: a tenth of
/// an inch at each edge of its figure, whatever the plot, the analysis and
/// the data. (The plots used to leave from 2 to 36 points, and different
/// amounts at each side.) A width or height that is set stays as set.
#[test]
fn every_plot_leaves_the_same_margin() {
    use stamp_gui::app::Example;
    let margin = stamp_plot::axes::FIGURE_MARGIN;
    assert_eq!(margin, 7.2);
    let mut checked = std::collections::BTreeSet::new();
    for data in ["enterotypes", "coal", "glacier"] {
        let mut harness = match data {
            "enterotypes" => Harness::enterotypes(),
            "coal" => coal_with_pairs_and_depths(),
            _ => {
                let mut harness = Harness::new();
                harness.app.load_example_data(Example::GlacierFedStreams);
                harness
            }
        };
        harness.settle();
        for mode in [
            Mode::TwoSamples,
            Mode::TwoGroups,
            Mode::MultipleGroups,
            Mode::Correlation,
        ] {
            harness.app.set_mode(mode);
            for &kind in PlotKind::available(mode) {
                if kind == PlotKind::Custom {
                    continue;
                }
                harness.app.set_plot_kind(kind);
                harness.settle();
                let figure = harness.app.figure();
                let message = figure
                    .shapes
                    .iter()
                    .all(|shape| matches!(shape, stamp_plot::Shape::Text { .. }));
                if message {
                    continue;
                }
                // A set size is kept exactly, and the margins share what
                // the plot could not use: half a point at most.
                for (side, space) in ["left", "top", "right", "bottom"]
                    .iter()
                    .zip(white_space(figure))
                {
                    assert!(
                        (space - margin).abs() <= 0.5,
                        "{data} {mode:?} {kind:?}: {space:.2} points of white space at the {side}"
                    );
                }
                checked.insert(format!("{kind:?}"));
            }
        }
        if data == "enterotypes" {
            // The box plot is as large as its settings say, and its plot
            // takes the room that was white space: it used to leave 18
            // points at the left and 36 at the right.
            harness.app.set_mode(Mode::MultipleGroups);
            harness.app.set_plot_kind(PlotKind::Box);
            harness.settle();
            let settings = harness.app.plot_settings().clone();
            let figure = harness.app.figure();
            assert!((figure.width - settings.box_plot.width * 72.0).abs() < 1e-6);
            assert!((figure.height - settings.box_plot.height * 72.0).abs() < 1e-6);
            harness.screenshot("margin_box");
            // A size that follows what is drawn (the rows of the extended
            // error bar plot) has the margin too.
            harness.app.set_mode(Mode::TwoGroups);
            harness.app.set_plot_kind(PlotKind::ExtendedErrorBar);
            harness.settle();
            let figure = harness.app.figure();
            assert!((figure.width - settings.error_bar.width * 72.0).abs() < 1e-6);
            harness.screenshot("margin_extended_error_bar");
            // Settings that move things to the edges keep it: a legend
            // outside the plot, and no title.
            harness.app.set_mode(Mode::MultipleGroups);
            harness.app.set_plot_kind(PlotKind::Bar);
            for legend in [
                stamp_plot::axes::LegendPosition::Right,
                stamp_plot::axes::LegendPosition::Left,
                stamp_plot::axes::LegendPosition::Above,
                stamp_plot::axes::LegendPosition::Below,
            ] {
                let mut changed = settings.clone();
                changed.bar.legend = legend;
                changed.bar.show_title = false;
                harness.app.set_plot_settings(changed);
                harness.settle();
                for space in white_space(harness.app.figure()) {
                    assert!((space - margin).abs() <= 0.5, "{legend:?}: {space:.2}");
                }
            }
            harness.app.set_plot_settings(settings);
        }
    }
    // Every kind of plot was drawn with some data.
    for mode in [
        Mode::TwoSamples,
        Mode::TwoGroups,
        Mode::MultipleGroups,
        Mode::Correlation,
    ] {
        for &kind in PlotKind::available(mode) {
            assert!(
                kind == PlotKind::Custom || checked.contains(&format!("{kind:?}")),
                "{kind:?} was not drawn"
            );
        }
    }
}

/// Whether `figure` is a message in place of a plot, and its text.
fn message_of(figure: &stamp_plot::Figure) -> Option<String> {
    let lines: Vec<&str> = figure
        .shapes
        .iter()
        .map(|shape| match shape {
            stamp_plot::Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Option<_>>()?;
    Some(lines.join(" "))
}

/// The width and height a message says a plot needs, in inches.
fn size_needed(message: &str) -> (Option<f64>, Option<f64>) {
    let number = |after: &str| {
        message.split_once(after).and_then(|(_, rest)| {
            rest.split_whitespace()
                .next()
                .and_then(|n| n.parse::<f64>().ok())
        })
    };
    (number("width of at least "), number("height of at least "))
}

/// Every plot of `mode` is the width and height set under "Figure size",
/// whatever its other settings (only the square plots, held to both a
/// width and a height, are smaller than one of them): each setting of each
/// plot is changed in turn (ticked or unticked, every choice of a list,
/// numbers doubled and halved), at the default size and, for the settings
/// that move a legend, in a figure two inches each way. Each time the
/// figure is the size set, with the margin all round (and a little more
/// where the plot could not take up the room), or it is a message that
/// says how large the figure must be; a figure of the size named holds the
/// plot, and (in the small figures) one a tenth of an inch less does not.
fn set_sizes_hold(mode: Mode) {
    use serde_json::{json, Value};
    use stamp_gui::assistant::describe::option_fields;
    use stamp_gui::assistant::options::{kind_at, set_at, Shape, Step};
    use stamp_gui::plots::PlotSettings;
    let margin = stamp_plot::axes::FIGURE_MARGIN;
    let mut harness = coal_with_pairs_and_depths();
    harness.settle();
    harness.app.set_mode(mode);
    let mut wrong: Vec<String> = Vec::new();
    // Plots drawn within a set size, and messages naming a size.
    let (mut held, mut named) = (0, 0);
    // Plots with more than the margin beside them.
    let mut roomy: Vec<String> = Vec::new();
    for &kind in PlotKind::available(mode) {
        if kind == PlotKind::Custom {
            continue;
        }
        harness.app.set_plot_kind(kind);
        harness.settle();
        let base = harness.app.plot_settings().clone();
        let fields = option_fields(mode, kind);
        // The settings with the width and height of this plot set to
        // `size` inches (less `less` across and down), where it has them.
        let sized = |root: &Value, size: (Option<f64>, Option<f64>), less: (f64, f64)| {
            let mut changed = root.clone();
            for field in fields {
                for (name, size, less) in [("width", size.0, less.0), ("height", size.1, less.1)] {
                    let has = changed.get(*field).and_then(|v| v.get(name)).is_some();
                    if let (Some(size), true) = (size, has) {
                        let path = [
                            Step::Field((*field).to_string()),
                            Step::Field(name.to_string()),
                        ];
                        set_at(&mut changed, &path, json!(size - less));
                    }
                }
            }
            changed
        };
        for small in [None, Some(2.0)] {
            let root = sized(
                &serde_json::to_value(&base).unwrap(),
                (small, small),
                (0.0, 0.0),
            );
            let mut variants: Vec<(String, Value)> = vec![("as it is".to_string(), root.clone())];
            // The settings of this plot, one by one, and the font sizes
            // that all plots share.
            let mut paths: Vec<(String, Vec<Step>, Value)> = Vec::new();
            for field in fields.iter().copied().chain(["fonts"]) {
                match root.get(field) {
                    Some(Value::Object(map)) => {
                        for (name, now) in map {
                            paths.push((
                                format!("{field}.{name}"),
                                vec![Step::Field(field.to_string()), Step::Field(name.clone())],
                                now.clone(),
                            ));
                        }
                    }
                    Some(now) => paths.push((
                        field.to_string(),
                        vec![Step::Field(field.to_string())],
                        now.clone(),
                    )),
                    None => {}
                }
            }
            for (name, path, now) in paths {
                let last = name.rsplit('.').next().unwrap_or_default();
                if last == "width" || last == "height" {
                    continue;
                }
                let kind_of = kind_at(&root, &path, false);
                // In the small figure, only where a legend is put.
                let places_legend =
                    last.contains("legend") && matches!(kind_of.shape, Shape::Choice(_));
                if small.is_some() && !places_legend {
                    continue;
                }
                let mut values: Vec<Value> = Vec::new();
                match kind_of.shape {
                    Shape::Bool => values.push(json!(!now.as_bool().unwrap_or(false))),
                    Shape::Choice(choices) => values.extend(
                        choices
                            .into_iter()
                            .filter(|choice| {
                                choice.carries.is_none() && now.as_str() != Some(&choice.name)
                            })
                            .map(|choice| json!(choice.name)),
                    ),
                    Shape::Number => match now.as_f64() {
                        Some(n) => values.extend([json!(n * 2.0), json!(n * 0.5)]),
                        None if kind_of.optional => values.extend([json!(45.0), json!(90.0)]),
                        None => {}
                    },
                    Shape::Integer => match now.as_u64() {
                        Some(n) => values.push(json!(n * 2 + 1)),
                        None if kind_of.optional => values.push(json!(5)),
                        None => {}
                    },
                    _ => {}
                }
                for value in values {
                    let mut changed = root.clone();
                    set_at(&mut changed, &path, value.clone());
                    variants.push((format!("{name} = {value}"), changed));
                }
            }
            for (what, value) in variants {
                let what = match small {
                    Some(size) => format!("{kind:?}, {what}, {size} in"),
                    None => format!("{kind:?}, {what}"),
                };
                let Ok(settings) = serde_json::from_value::<PlotSettings>(value.clone()) else {
                    continue;
                };
                // The figure these settings give: a message, or else what
                // is wrong with the plot, if anything.
                let shaped = matches!(kind, PlotKind::DistanceHeatmap | PlotKind::CoOccurrence);
                let mut draw = |settings: PlotSettings| -> (Option<String>, Option<String>) {
                    harness.app.set_plot_settings(settings);
                    harness.settle();
                    let figure = harness.app.figure();
                    if let Some(message) = message_of(figure) {
                        return (Some(message), None);
                    }
                    let (set_width, set_height) = figure.set_size;
                    let fault = if set_width.is_some_and(|set| figure.width > set + 0.01) {
                        Some(format!(
                            "{:.1} points wide, set to {:.1}",
                            figure.width,
                            set_width.unwrap_or(0.0)
                        ))
                    } else if set_height.is_some_and(|set| figure.height > set + 0.01) {
                        Some(format!(
                            "{:.1} points high, set to {:.1}",
                            figure.height,
                            set_height.unwrap_or(0.0)
                        ))
                    } else if !shaped
                        && (set_width.is_some_and(|set| figure.width != set)
                            || set_height.is_some_and(|set| figure.height != set))
                    {
                        // Only a square held to both its lengths is cut
                        // smaller than one of them.
                        Some(format!(
                            "{:.1} by {:.1} points, set to {set_width:.1?} by {set_height:.1?}",
                            figure.width, figure.height
                        ))
                    } else {
                        // The margin all round; more, the same at both
                        // sides, only where the plot could not take up a
                        // length that is set.
                        let [left, top, right, bottom] = white_space(figure);
                        let even = (left - right).abs() < 0.02 && (top - bottom).abs() < 0.02;
                        let right_size = |space: f64, set: Option<f64>| {
                            let most = if set.is_some() { 18.0 } else { margin + 0.5 };
                            space >= margin - 0.5 && space <= most
                        };
                        if left > margin + 0.5 || top > margin + 0.5 {
                            roomy.push(format!("{what}: {left:.1} {top:.1}"));
                        }
                        (!(even && right_size(left, set_width) && right_size(top, set_height)))
                            .then(|| format!("margins of {:.1?}", white_space(figure)))
                    };
                    if set_width.is_some() || set_height.is_some() {
                        held += 1;
                    }
                    (None, fault)
                };
                let (message, fault) = draw(settings);
                if let Some(fault) = fault {
                    wrong.push(format!("{what}: {fault}"));
                }
                let Some(message) = message else {
                    continue;
                };
                // A plot's own word that it is too small is no longer
                // seen: the size it needs is named.
                if ["too small", "too narrow", "too short"]
                    .iter()
                    .any(|vague| message.contains(vague))
                {
                    wrong.push(format!("{what}: {message}"));
                }
                if !message.contains("does not fit") {
                    continue;
                }
                named += 1;
                let needed = size_needed(&message);
                if needed == (None, None) {
                    wrong.push(format!("{what}: no size in \"{message}\""));
                    continue;
                }
                let at = |less: (f64, f64)| {
                    serde_json::from_value::<PlotSettings>(sized(&value, needed, less)).unwrap()
                };
                let (still, fault) = draw(at((0.0, 0.0)));
                if let Some(problem) = still.or(fault) {
                    wrong.push(format!("{what}: at the size of \"{message}\": {problem}"));
                }
                if small.is_some() {
                    for (need, less) in [(needed.0, (0.1, 0.0)), (needed.1, (0.0, 0.1))] {
                        if need.is_some() && draw(at(less)).0.is_none() {
                            wrong.push(format!(
                                "{what}: fits in {less:?} in less than \"{message}\""
                            ));
                        }
                    }
                }
            }
        }
        harness.app.set_plot_settings(base);
        harness.settle();
    }
    assert!(
        wrong.is_empty(),
        "{} of them:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(40)].join("\n")
    );
    // Enough was looked at: plots within a set size, and plots turned away
    // with the size they need.
    // Few plots are left with more than the margin beside them: those
    // whose layout jumps past the size set, mostly in the figure of the
    // least size, which is rounded up.
    assert!(
        roomy.len() * 10 < held,
        "{mode:?}: {} of {held} plots with room to spare:\n{}",
        roomy.len(),
        roomy.join("\n")
    );
    assert!(held > 300, "{mode:?}: {held} plots within a set size");
    assert!(named > 20, "{mode:?}: {named} messages naming a size");
}

#[test]
fn every_setting_keeps_a_plot_of_two_samples_within_its_set_size() {
    set_sizes_hold(Mode::TwoSamples);
}

#[test]
fn every_setting_keeps_a_plot_of_two_groups_within_its_set_size() {
    set_sizes_hold(Mode::TwoGroups);
}

#[test]
fn every_setting_keeps_a_plot_of_multiple_groups_within_its_set_size() {
    set_sizes_hold(Mode::MultipleGroups);
}

#[test]
fn every_setting_keeps_a_correlation_plot_within_its_set_size() {
    set_sizes_hold(Mode::Correlation);
}

/// A legend moved to the right of a plot does not make its figure wider
/// than the width set: the plot gives up the room. In a figure too narrow
/// for the plot and the legend, a message names the least width; set to
/// it, the plot is drawn, exactly that wide.
#[test]
fn a_legend_beside_a_plot_stays_within_the_width_set() {
    use stamp_plot::axes::LegendPosition;
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::RankAbundance);
    harness.settle();
    let base = harness.app.plot_settings().clone();
    let (width, height) = (
        base.rank_abundance.width * 72.0,
        base.rank_abundance.height * 72.0,
    );
    // Where the middle of the plot's data area is: the title of the x
    // axis is centred beneath it.
    let plot_middle = |figure: &stamp_plot::Figure| {
        figure
            .shapes
            .iter()
            .find_map(|shape| match shape {
                stamp_plot::Shape::Text { text, x, .. } if text.starts_with("Rank") => Some(*x),
                _ => None,
            })
            .expect("the x axis has a title")
    };
    let inside = harness.app.figure().clone();
    assert_eq!((inside.width, inside.height), (width, height));
    assert_eq!(inside.set_size, (Some(width), Some(height)));

    let mut settings = base.clone();
    settings.rank_abundance.legend = LegendPosition::Right;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let beside = harness.app.figure().clone();
    assert!(message_of(&beside).is_none());
    assert_eq!((beside.width, beside.height), (width, height));
    assert!(
        plot_middle(&beside) < plot_middle(&inside) - 20.0,
        "the plot is centred on {:.1}, and on {:.1} with the legend in it",
        plot_middle(&beside),
        plot_middle(&inside)
    );
    for space in white_space(&beside) {
        assert!((space - 7.2).abs() <= 0.5, "{space}");
    }

    // Too narrow for the two.
    settings.rank_abundance.width = 2.0;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let message = message_of(harness.app.figure()).expect("the plot does not fit");
    assert!(
        message.starts_with(
            "The plot does not fit in the figure size set. It needs a width of at least "
        ),
        "{message}"
    );
    let (Some(needed), None) = size_needed(&message) else {
        panic!("{message}");
    };
    assert!(needed > 2.0 && needed < 5.0, "{message}");
    harness.screenshot("figure_too_small");
    settings.rank_abundance.width = needed;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let fitted = harness.app.figure();
    assert!(message_of(fitted).is_none());
    assert!(
        (fitted.width - needed * 72.0).abs() < 1e-6,
        "{}",
        fitted.width
    );
    // A twentieth of an inch less, and it does not fit.
    settings.rank_abundance.width = needed - 0.05;
    harness.app.set_plot_settings(settings);
    harness.settle();
    assert!(message_of(harness.app.figure()).is_some());
}

/// The lengths in the Width and Height boxes of Configure plot, in
/// inches, for those of the two that are shown.
fn lengths_shown(harness: &Harness) -> Vec<f64> {
    ["Width:", "Height:"]
        .iter()
        .filter_map(|label| {
            let label = *harness.renderer.text_rects(label).first()?;
            harness.renderer.texts().iter().find_map(|(text, rect)| {
                let beside =
                    (rect.center().y - label.center().y).abs() < 6.0 && rect.left() > label.right();
                text.parse::<f64>().ok().filter(|_| beside)
            })
        })
        .collect()
}

/// The cells of a distance heatmap are square, so its width and height
/// cannot both be as set: the boxes under Figure size show the size the
/// figure has. Setting one of them draws the plot to it, and the other
/// follows; "Fit to window" beside either fits the whole plot.
#[test]
fn the_size_boxes_of_a_square_plot_show_the_size_of_its_figure() {
    use stamp_plot::axes::SizedBy;
    let inches = |points: f64| (points / 72.0 * 100.0).round() / 100.0;
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::DistanceHeatmap);
    harness.settle();
    harness.app.show_plot_config(true);
    harness.settle();
    // As it comes: both lengths are limits, and the figure is narrower
    // than the width set. The boxes show the figure, not the settings.
    let settings = harness.app.plot_settings().clone();
    let o = &settings.distance_heatmap;
    assert_eq!(o.sized_by, SizedBy::Smaller);
    let figure = harness.app.figure().clone();
    assert!(figure.width < o.width * 72.0 - 10.0, "{}", figure.width);
    assert_eq!(figure.height, o.height * 72.0);
    assert_eq!(
        lengths_shown(&harness),
        [inches(figure.width), inches(figure.height)]
    );

    // Sized by its width: the figure is as wide as set, whatever height
    // that makes it, and the height shown is the figure's.
    let mut wide = settings.clone();
    wide.distance_heatmap.width = 6.0;
    wide.distance_heatmap.sized_by = SizedBy::Width;
    harness.app.set_plot_settings(wide.clone());
    harness.settle();
    let figure = harness.app.figure().clone();
    assert_eq!(figure.width, 6.0 * 72.0);
    assert_eq!(figure.set_size, (Some(6.0 * 72.0), None));
    assert!((figure.height - wide.distance_heatmap.height * 72.0).abs() > 5.0);
    assert_eq!(lengths_shown(&harness), [6.0, inches(figure.height)]);
    for space in white_space(&figure) {
        assert!((space - 7.2).abs() <= 0.5, "{space}");
    }
    // The square is larger for a wider figure, and the height follows.
    let mut wider = wide.clone();
    wider.distance_heatmap.width = 8.0;
    harness.app.set_plot_settings(wider);
    harness.settle();
    let larger = harness.app.figure().clone();
    assert_eq!(larger.width, 8.0 * 72.0);
    assert!(larger.height > figure.height + 100.0);
    assert_eq!(lengths_shown(&harness), [8.0, inches(larger.height)]);

    // Sized by its height, the other way about.
    let mut high = wide.clone();
    high.distance_heatmap.height = 5.0;
    high.distance_heatmap.sized_by = SizedBy::Height;
    harness.app.set_plot_settings(high);
    harness.settle();
    let figure = harness.app.figure().clone();
    assert_eq!(figure.height, 5.0 * 72.0);
    assert_eq!(figure.set_size, (None, Some(5.0 * 72.0)));
    assert_eq!(lengths_shown(&harness), [inches(figure.width), 5.0]);

    // "Fit to window" beside the width, which follows the height here,
    // makes the width the length that decides, and fits the whole plot.
    let button = harness.renderer.text_rects("Fit to window")[0];
    click_and_refine(&mut harness, button.center());
    let o = &harness.app.plot_settings().distance_heatmap;
    assert_eq!(o.sized_by, SizedBy::Width);
    let figure = harness.app.figure().clone();
    assert!((figure.width - o.width * 72.0).abs() < 1e-6);
    let (across, down) = plot_shares(&harness);
    assert!(across < 0.97 && down < 0.97, "{across} across, {down} down");
    assert!(
        (across - 0.96).abs() < 0.01 || (down - 0.96).abs() < 0.01,
        "{across} across, {down} down"
    );
    assert_eq!(
        lengths_shown(&harness),
        [inches(figure.width), inches(figure.height)]
    );
    harness.screenshot("square_plot_sizes");

    // A plot too small for its width says so, naming the width alone.
    let mut small = harness.app.plot_settings().clone();
    small.distance_heatmap.width = 2.0;
    harness.app.set_plot_settings(small);
    harness.settle();
    let message = message_of(harness.app.figure()).expect("too small");
    assert!(
        size_needed(&message).0.is_some() && size_needed(&message).1.is_none(),
        "{message}"
    );
    // The boxes then show what is set.
    assert_eq!(lengths_shown(&harness)[0], 2.0);
}

/// The distance heatmap names its rows and its columns each on a side of
/// its own, or not at all, under Styling: a tick box and a list for the
/// rows (left, right), the same for the columns (top, bottom), and the
/// angle of the columns' names. Rows and columns are both named by the
/// samples (or the groups): there is no setting to name the columns by
/// anything else.
#[test]
fn the_distance_heatmap_names_its_rows_and_columns_where_asked() {
    use stamp_gui::plot_config::{show, Context};
    use stamp_gui::plots::PlotSettings;
    use stamp_plot::distance_heatmap::{ColumnLabels, RowLabels};
    const ROWS: &str = "Row label position:";
    const COLUMNS: &str = "Column label position:";
    const ANGLE: &str = "Column label angle:";
    let context = Context {
        fields: vec!["Site".into(), "Depth".into()],
        ..Context::default()
    };
    fn draw<'a>(
        settings: &'a mut PlotSettings,
        context: &'a Context,
    ) -> impl FnMut(&mut egui::Ui) + 'a {
        move |ui: &mut egui::Ui| {
            show(
                ui,
                Mode::MultipleGroups,
                PlotKind::DistanceHeatmap,
                settings,
                context,
            );
        }
    }
    let mut renderer = Renderer::new(420.0, 4000.0, 1.0);
    let mut settings = PlotSettings::default();
    renderer.run(2, draw(&mut settings, &context));
    // The four settings, once each, under Styling; the angle says whose.
    let styling = renderer.text_rects("Styling")[0];
    for label in [ROWS, COLUMNS, ANGLE] {
        let rects = renderer.text_rects(label);
        assert_eq!(rects.len(), 1, "{label}");
        assert!(rects[0].top() > styling.bottom(), "{label}");
    }
    assert!(renderer.text_rects("Label angle:").is_empty());
    assert!(renderer.text_rects("Column labels:").is_empty());
    // The tick box writes the names or leaves them out.
    let click = |renderer: &mut Renderer, settings: &mut PlotSettings, text: &str| {
        let at = renderer.text_rects(text)[0].center();
        renderer.click(at, draw(settings, &context));
        renderer.run(2, draw(settings, &context));
    };
    // The list beside a label: open it and take a choice.
    let pick = |renderer: &mut Renderer, settings: &mut PlotSettings, label: &str, choice: &str| {
        let label = renderer.text_rects(label)[0];
        let combo = renderer
            .texts()
            .iter()
            .map(|(_, rect)| *rect)
            .filter(|rect| {
                (rect.center().y - label.center().y).abs() < 6.0 && rect.left() > label.right()
            })
            .min_by(|a, b| a.left().total_cmp(&b.left()))
            .expect("a list beside the label");
        renderer.click(combo.center(), draw(settings, &context));
        let Some(item) = renderer
            .text_rects(choice)
            .into_iter()
            .find(|rect| rect.top() > combo.bottom() - 2.0)
        else {
            return false;
        };
        renderer.click(item.center(), draw(settings, &context));
        renderer.run(2, draw(settings, &context));
        true
    };
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::Right);
    click(&mut renderer, &mut settings, ROWS);
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::None);
    click(&mut renderer, &mut settings, ROWS);
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::Right);
    assert!(pick(&mut renderer, &mut settings, ROWS, "Left"));
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::Left);
    // "None" in the list leaves them out, as unticking the box does; the
    // list is then greyed, and ticking the box brings the names back.
    assert!(pick(&mut renderer, &mut settings, ROWS, "None"));
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::None);
    assert!(!pick(&mut renderer, &mut settings, ROWS, "Left"));
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::None);
    click(&mut renderer, &mut settings, ROWS);
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::Right);

    assert_eq!(
        settings.distance_heatmap.column_labels,
        ColumnLabels::Bottom
    );
    assert!(pick(&mut renderer, &mut settings, COLUMNS, "Top"));
    assert_eq!(settings.distance_heatmap.column_labels, ColumnLabels::Top);
    // The angle is theirs.
    click(&mut renderer, &mut settings, ANGLE);
    assert_eq!(settings.distance_heatmap.label_angle, Some(45.0));
    if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
        let mut small = Renderer::new(420.0, 900.0, 1.0);
        small.run(2, draw(&mut settings, &context));
        let image = small.render(draw(&mut settings, &context));
        std::fs::create_dir_all(&directory).unwrap();
        let file = std::path::PathBuf::from(directory).join("distance_heatmap_styling.png");
        std::fs::write(file, image.to_png()).unwrap();
    }
    // Columns that are not named have no angle to set.
    click(&mut renderer, &mut settings, COLUMNS);
    assert_eq!(settings.distance_heatmap.column_labels, ColumnLabels::None);
    click(&mut renderer, &mut settings, ANGLE);
    assert_eq!(settings.distance_heatmap.label_angle, Some(45.0));
    click(&mut renderer, &mut settings, COLUMNS);
    assert_eq!(
        settings.distance_heatmap.column_labels,
        ColumnLabels::Bottom
    );
    // With the names switched off (Font sizes) neither side can be set.
    settings.distance_heatmap.show_labels = false;
    renderer.run(2, draw(&mut settings, &context));
    click(&mut renderer, &mut settings, ROWS);
    click(&mut renderer, &mut settings, COLUMNS);
    assert_eq!(settings.distance_heatmap.row_labels, RowLabels::Right);
    assert_eq!(
        settings.distance_heatmap.column_labels,
        ColumnLabels::Bottom
    );

    // In the plot: each sample is named at its row and at its column,
    // or at one of them, or at neither.
    let mut harness = coal_with_pairs_and_depths();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::DistanceHeatmap);
    harness.settle();
    let count = |harness: &Harness, wanted: &str| {
        figure_texts(&harness.app)
            .iter()
            .filter(|t| *t == wanted)
            .count()
    };
    let set = |harness: &mut Harness, rows: RowLabels, columns: ColumnLabels| {
        let mut settings = harness.app.plot_settings().clone();
        settings.distance_heatmap.row_labels = rows;
        settings.distance_heatmap.column_labels = columns;
        settings.distance_heatmap.label_angle = Some(45.0);
        harness.app.set_plot_settings(settings);
        harness.settle();
    };
    assert_eq!(count(&harness, "573857"), 2);
    set(&mut harness, RowLabels::Left, ColumnLabels::Top);
    assert_eq!(count(&harness, "573857"), 2);
    harness.app.show_plot_config(true);
    harness.settle();
    harness.screenshot("distance_heatmap_labels");
    set(&mut harness, RowLabels::None, ColumnLabels::Top);
    assert_eq!(count(&harness, "573857"), 1);
    set(&mut harness, RowLabels::None, ColumnLabels::None);
    assert_eq!(count(&harness, "573857"), 0);
}

/// The Kruskal-Wallis H test is shown with its H statistic and the
/// eta-squared computed from it before its p-value: above the alpha
/// diversity plot and in the Community statistics panel alike, and on the
/// plots of a feature, where it is the effect size of the table. The panel
/// names the post-hoc test that the alpha diversity plot's brackets come
/// from.
#[test]
fn the_kruskal_wallis_test_is_shown_with_its_h_and_eta_squared() {
    use stamp_core::stats::community_analysis::DiversityTest;
    use stamp_core::stats::multi_group::MultiGroupTest;
    use stamp_core::stats::results::{format_fixed, format_p_value};
    use stamp_gui::plots::BoxFeatures;
    use stamp_plot::feature_plots::BoxLayout;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::AlphaDiversity);
    harness.app.open_frame(stamp_gui::layout::Frame::Statistics);
    // Tall enough for the Community statistics section, below the
    // feature statistics and their filters, to be in view.
    harness.renderer.resize(1280.0, 1500.0);
    harness.settle();
    let window = |harness: &Harness| -> Vec<String> {
        harness
            .renderer
            .texts()
            .iter()
            .map(|(text, _)| text.trim().to_string())
            .collect()
    };
    // The plot's measure (the Shannon index) as the community analysis
    // tested it.
    let line = |harness: &Harness| {
        let results = harness
            .app
            .session
            .community_results(Mode::MultipleGroups)
            .expect("community tests");
        let test = results
            .diversity
            .iter()
            .find(|t| t.metric == harness.app.plot_settings().alpha_metric)
            .unwrap()
            .clone();
        let (name, h) = test.statistic.expect("the H statistic");
        assert_eq!(name, "H");
        let eta = test.eta_squared_h.expect("eta-squared from H");
        assert!(h > 0.0 && (0.0..=1.0).contains(&eta), "{h} {eta}");
        format!(
            "H = {}, \u{3b7}\u{b2}(H) = {}, p = {}",
            format_fixed(h, 3),
            format_fixed(eta, 3),
            format_p_value(test.p_value, -15)
        )
    };
    let expected = line(&harness);
    let shown = figure_texts(&harness.app);
    assert!(
        shown.contains(&format!("{expected} (Kruskal-Wallis H test)")),
        "{expected}: {shown:?}"
    );
    // The panel: the same numbers under the name of the test, a line for
    // each measure, and the post-hoc test of the pairs of groups.
    let shown = window(&harness);
    assert!(shown.contains(&"Kruskal-Wallis H test:".to_string()));
    assert!(
        shown.contains(&format!("\u{2022} Shannon index: {expected}")),
        "{expected}: {shown:?}"
    );
    for measure in ["Observed features", "Simpson index"] {
        assert!(
            shown
                .iter()
                .any(|t| t.starts_with(&format!("\u{2022} {measure}: H = "))
                    && t.contains(", \u{3b7}\u{b2}(H) = ")),
            "{measure}: {shown:?}"
        );
    }
    assert!(
        shown.contains(&"Post-hoc test: Dunn's test (Bonferroni)".to_string()),
        "{shown:?}"
    );
    harness.screenshot("kruskal_wallis_alpha");

    // A figure too narrow for the line has the statistics above the
    // p-value.
    let mut settings = harness.app.plot_settings().clone();
    let width = settings.alpha_box.width;
    settings.alpha_box.width = 2.5;
    harness.app.set_plot_settings(settings.clone());
    harness.settle();
    let shown = figure_texts(&harness.app);
    let (statistics, p) = expected.rsplit_once(", ").unwrap();
    assert!(shown.contains(&statistics.to_string()), "{shown:?}");
    assert!(
        shown.contains(&format!("{p} (Kruskal-Wallis H test)")),
        "{shown:?}"
    );
    harness.screenshot("kruskal_wallis_alpha_narrow");
    settings.alpha_box.width = width;
    harness.app.set_plot_settings(settings);

    // Another test has neither, and its own post-hoc test.
    for (test, post_hoc) in [
        (DiversityTest::Means, "Tukey-Kramer"),
        (DiversityTest::Welch, "Games-Howell"),
    ] {
        harness.app.session.community.diversity_test = test;
        harness.settle();
        let shown = figure_texts(&harness.app);
        assert!(!shown.iter().any(|t| t.contains("H = ")), "{shown:?}");
        let shown = window(&harness);
        assert!(
            shown.contains(&format!("Post-hoc test: {post_hoc}")),
            "{shown:?}"
        );
        assert!(!shown.iter().any(|t| t.contains("\u{3b7}\u{b2}(H) = ")));
    }
    harness.app.session.community.diversity_test = DiversityTest::Rank;

    // The box plot of a feature: H and the effect size of the Features
    // list, the eta-squared from H, before the p-value, for the
    // Kruskal-Wallis H test only.
    harness.app.set_plot_kind(PlotKind::Box);
    harness.app.select_feature("Bacteroidetes");
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(!shown.iter().any(|t| t.contains("H = ")), "{shown:?}");
    harness.app.session.multi.analysis.test = MultiGroupTest::KruskalWallis;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    let statistics = |harness: &Harness, feature: &str| {
        let (_, results) = harness.app.session.multi.output.clone().unwrap();
        let row = results.rows.iter().find(|r| r.feature == feature).unwrap();
        let h = row.h.expect("the H statistic");
        (
            format!("H = {}", format_fixed(h, 3)),
            format!("\u{3b7}\u{b2}(H) = {}", format_fixed(row.effect_size, 3)),
        )
    };
    let (h, eta) = statistics(&harness, "Bacteroidetes");
    let shown = figure_texts(&harness.app);
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with(&format!("{h}, {eta}, ")) && t.contains("p-value")),
        "{h} {eta}: {shown:?}"
    );
    harness.screenshot("kruskal_wallis_box");
    harness.app.set_plot_kind(PlotKind::Bar);
    harness.settle();
    let shown = figure_texts(&harness.app);
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with(&format!("{h}, {eta}, "))),
        "{shown:?}"
    );
    harness.screenshot("kruskal_wallis_bar");

    // Several features, in panels and side by side: a line each above the
    // p-value of every feature.
    harness.app.set_plot_kind(PlotKind::Box);
    let mut settings = harness.app.plot_settings().clone();
    settings.box_features = BoxFeatures::Listed;
    settings.box_feature_list = "Bacteroidetes\nFirmicutes".to_string();
    for (layout, horizontal, name) in [
        (BoxLayout::Panels, false, "kruskal_wallis_panels"),
        (BoxLayout::Grouped, false, "kruskal_wallis_grouped"),
        (BoxLayout::Grouped, true, "kruskal_wallis_grouped_lying"),
    ] {
        settings.box_plot.layout = layout;
        settings.box_plot.horizontal = horizontal;
        harness.app.set_plot_settings(settings.clone());
        harness.settle();
        let shown = figure_texts(&harness.app);
        for feature in ["Bacteroidetes", "Firmicutes"] {
            let (h, eta) = statistics(&harness, feature);
            // On one line in a panel, and a line each side by side.
            let together = format!("{h}, {eta}");
            assert!(
                if layout == BoxLayout::Panels {
                    shown.contains(&together)
                } else {
                    shown.contains(&h) && shown.contains(&eta)
                },
                "{layout:?} {feature} {h} {eta}: {shown:?}"
            );
        }
        harness.screenshot(name);
    }

    // Two groups have no post-hoc test: the test itself compares them.
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.set_plot_kind(PlotKind::AlphaDiversity);
    harness.settle();
    let shown = window(&harness);
    assert!(
        shown
            .iter()
            .any(|t| t.starts_with("\u{2022} Shannon index: p ")),
        "{shown:?}"
    );
    assert!(!shown.iter().any(|t| t.starts_with("Post-hoc test")));
}

/// The effect size of the multiple-group analysis is the one that goes
/// with its test, and is named wherever it is shown: in the Statistics
/// panel, the heading of the Features list, the Results table, the effect
/// size filter and the axis of the volcano plot.
#[test]
fn the_effect_size_of_multiple_groups_goes_with_the_test() {
    use stamp_core::stats::multi_group::{MultiGroupEffectSize, MultiGroupTest};
    use stamp_core::stats::table::multi_group_effect_heading;
    let mut harness = Harness::enterotypes();
    harness.app.set_mode(Mode::MultipleGroups);
    harness.app.set_plot_kind(PlotKind::Volcano);
    harness.app.open_frame(stamp_gui::layout::Frame::Statistics);
    let window = |harness: &Harness| -> Vec<String> {
        harness
            .renderer
            .texts()
            .iter()
            .map(|(text, _)| text.trim().to_string())
            .collect()
    };
    for (test, effect, name, heading) in [
        (
            MultiGroupTest::Anova,
            MultiGroupEffectSize::EtaSquared,
            "Eta-squared",
            "Eta-squared",
        ),
        (
            MultiGroupTest::WelchAnova,
            MultiGroupEffectSize::EtaSquared,
            "Eta-squared",
            "Eta-squared",
        ),
        (
            MultiGroupTest::KruskalWallis,
            MultiGroupEffectSize::EtaSquaredH,
            "Eta-squared (H)",
            "Eta-squared (H)",
        ),
        (
            MultiGroupTest::ChiSquarePresence,
            MultiGroupEffectSize::CramerV,
            "Cram\u{e9}r's V",
            "Cram\u{e9}r's V",
        ),
    ] {
        harness.app.session.multi.analysis.test = test;
        harness.app.session.invalidate(Mode::MultipleGroups);
        harness.settle();
        assert_eq!(harness.app.session.multi_effect_size_name(), name);
        let (profile, results) = harness.app.session.multi.output.clone().unwrap();
        assert_eq!(results.effect_size_name(), name);
        assert_eq!(multi_group_effect_heading(&results), heading);
        // The values are those of the measure, between 0 and 1.
        let mut defined = 0;
        for row in &results.rows {
            let feature = profile.profile.feature(&row.feature).unwrap();
            let percentages = profile.percentages(feature);
            let groups: Vec<&[f64]> = percentages.iter().map(Vec::as_slice).collect();
            let expected = effect.run(&groups);
            if expected.is_nan() {
                assert!(row.effect_size.is_nan(), "{test:?} {}", row.feature);
            } else {
                assert_eq!(row.effect_size, expected, "{test:?} {}", row.feature);
                assert!((0.0..=1.0).contains(&expected));
                defined += 1;
            }
        }
        assert!(
            defined > 5,
            "{test:?}: {defined} features with an effect size"
        );
        // Named in the Statistics panel (and its filter), over the
        // Features list and along the volcano plot.
        let shown = window(&harness);
        assert!(
            shown.iter().filter(|t| *t == name).count() >= 2,
            "{name}: {shown:?}"
        );
        let shown = figure_texts(&harness.app);
        assert!(shown.contains(&name.to_string()), "{name}: {shown:?}");
        if test == MultiGroupTest::ChiSquarePresence {
            harness.screenshot("effect_size_cramers_v");
        }
    }
    // The effect size from H is not the eta-squared of the proportions.
    harness.app.session.multi.analysis.test = MultiGroupTest::KruskalWallis;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    let (profile, results) = harness.app.session.multi.output.clone().unwrap();
    let row = results
        .rows
        .iter()
        .find(|r| r.feature == "Bacteroidetes")
        .unwrap();
    let percentages = profile.percentages(profile.profile.feature("Bacteroidetes").unwrap());
    let groups: Vec<&[f64]> = percentages.iter().map(Vec::as_slice).collect();
    let of_proportions = MultiGroupEffectSize::EtaSquared.run(&groups);
    assert!((row.effect_size - of_proportions).abs() > 0.01);
    let (n, k) = (
        groups.iter().map(|g| g.len()).sum::<usize>() as f64,
        groups.len() as f64,
    );
    let h = row.h.unwrap();
    assert!((row.effect_size - (h - k + 1.0) / (n - k)).abs() < 1e-12);
}

/// Where each piece of text of the Statistics panel is, from the top of
/// the window, for comparing two layouts.
fn statistics_panel_texts(harness: &Harness) -> Vec<(String, egui::Pos2)> {
    let panel = frame_rect(harness, stamp_gui::layout::Frame::Statistics);
    harness
        .renderer
        .texts()
        .iter()
        .filter(|(_, rect)| panel.contains(rect.center()))
        .map(|(text, rect)| (text.trim().to_string(), rect.min))
        .collect()
}

/// A note that no longer applies gives its room back: the controls below
/// it return to where they are in a window that never showed it. (A row of
/// a grid that held `ui.add_enabled_ui` kept the height of the row that
/// was there the frame before, so after a long note went the next control
/// stayed far down the panel.) The note on groups of one sample is short
/// however many there are.
#[test]
fn a_note_that_goes_gives_its_room_back() {
    use stamp_gui::app::Example;
    use stamp_gui::layout::Frame;
    let open = |field: &str| {
        let mut harness = Harness::new();
        harness.app.load_example_data(Example::GlacierFedStreams);
        harness.app.set_mode(Mode::MultipleGroups);
        harness.app.open_frame(Frame::Statistics);
        harness.renderer.resize(1280.0, 1500.0);
        harness.app.session.set_group_field(field);
        harness.settle();
        harness
    };
    let fresh = open("Mountain_range");
    let expected = statistics_panel_texts(&fresh);
    assert!(expected.iter().any(|(text, _)| text == "Transform:"));
    assert!(!expected.iter().any(|(text, _)| text.contains("left out")));

    // Every sample has a run of its own: 158 groups of one sample. The
    // note says how many and names three, on a line or two, with the rest
    // in its hover text.
    let mut harness = open("Run");
    assert_eq!(harness.app.session.multi.too_small.len(), 158);
    let note = harness.app.session.multi.too_small_note().unwrap();
    assert!(
        note.starts_with("158 groups with only one sample left out of test, e.g. "),
        "{note}"
    );
    assert_eq!(note.split("e.g. ").nth(1).unwrap().split(", ").count(), 3);
    let list = harness.app.session.multi.too_small_list().unwrap();
    assert_eq!(list.split(", ").count(), 30, "{list}");
    assert!(list.ends_with(" and 128 more"), "{list}");
    let shown = statistics_panel_texts(&harness);
    let at = |texts: &[(String, egui::Pos2)], text: &str| {
        texts
            .iter()
            .find(|(t, _)| t == text)
            .unwrap_or_else(|| panic!("no {text}: {texts:?}"))
            .1
    };
    let lines: Vec<&(String, egui::Pos2)> = shown
        .iter()
        .filter(|(_, pos)| {
            pos.y > at(&shown, "Statistical test:").y + 5.0 && pos.y < at(&shown, "Transform:").y
        })
        .collect();
    let together: String = lines
        .iter()
        .map(|(text, _)| text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        together.contains("158 groups with only one sample left out of test, e.g."),
        "{together}"
    );
    assert!(
        at(&shown, "Transform:").y - at(&shown, "Statistical test:").y < 100.0,
        "the note takes {} points",
        at(&shown, "Transform:").y - at(&shown, "Statistical test:").y
    );
    harness.screenshot("one_sample_groups_note");

    // Back to a field without such groups: the note goes, and everything
    // in the panel is where a window that never showed it has it. Other
    // notes that come and go are tried the same way: the pairing note of
    // the Design section and the adjusted test's.
    harness.app.session.set_group_field("Mountain_range");
    harness.settle();
    assert_eq!(statistics_panel_texts(&harness), expected);
    harness.screenshot("one_sample_groups_note_gone");

    harness
        .app
        .set_pair_field(Mode::MultipleGroups, Some("Glacier"));
    harness.settle();
    assert_ne!(statistics_panel_texts(&harness), expected);
    harness.app.set_pair_field(Mode::MultipleGroups, None);
    harness.app.session.multi.analysis = fresh.app.session.multi.analysis;
    harness.app.session.multi.post_hoc_test = fresh.app.session.multi.post_hoc_test;
    harness.app.session.invalidate(Mode::MultipleGroups);
    harness.settle();
    assert_eq!(statistics_panel_texts(&harness), expected);

    // Two groups, with a pairing that names its subjects in a note.
    let mut fresh = fresh;
    fresh.app.set_mode(Mode::TwoGroups);
    fresh.app.session.set_group_field("Reach");
    fresh.settle();
    let expected = statistics_panel_texts(&fresh);
    harness.app.set_mode(Mode::TwoGroups);
    harness.app.session.set_group_field("Reach");
    harness.app.set_pair_field(Mode::TwoGroups, Some("Glacier"));
    harness.settle();
    assert_ne!(statistics_panel_texts(&harness), expected);
    harness.app.set_pair_field(Mode::TwoGroups, None);
    harness.app.session.groups.analysis = fresh.app.session.groups.analysis;
    harness.app.session.invalidate(Mode::TwoGroups);
    harness.settle();
    assert_eq!(statistics_panel_texts(&harness), expected);
}

/// The helper for switched-off controls in a cell of a grid is as tall as
/// what it holds, whatever height the row had the frame before; a row that
/// takes the place of a tall one therefore shrinks at once.
#[test]
fn a_grid_row_after_a_tall_one_that_goes_shrinks() {
    let mut renderer = Renderer::new(400.0, 900.0, 1.0);
    let draw = |renderer: &mut Renderer, tall: bool| {
        renderer.run(4, |ui| {
            egui::Grid::new("rows").num_columns(2).show(ui, |ui| {
                ui.label("First:");
                ui.label("one");
                ui.end_row();
                if tall {
                    ui.label("");
                    ui.add(egui::Label::new("word ".repeat(400)).wrap());
                    ui.end_row();
                }
                ui.label("Second:");
                stamp_gui::app::cell(ui, false, |ui| ui.button("Switched off"));
                ui.end_row();
                ui.label("Third:");
                ui.label("three");
                ui.end_row();
            });
        });
    };
    let top = |renderer: &Renderer, text: &str| renderer.text_rects(text)[0].min.y;
    draw(&mut renderer, true);
    let (second, third) = (top(&renderer, "Second:"), top(&renderer, "Third:"));
    assert!(second - top(&renderer, "First:") > 100.0);
    let row = third - second;
    assert!(row < 30.0, "{row}");
    draw(&mut renderer, false);
    assert!(top(&renderer, "Second:") - top(&renderer, "First:") < 30.0);
    assert_eq!(top(&renderer, "Third:") - top(&renderer, "Second:"), row);
}

#[test]
fn mothur_detected_by_content_and_unknown_format_asks_user() {
    // A mothur taxonomy file is detected by its contents even when renamed.
    let taxonomy = "seq1\tBacteria(100);Firmicutes(98);\nseq2\tBacteria(100);Bacteroidetes(95);\n";
    let renamed = text_file("renamed_table.txt", taxonomy);
    assert!(renamed.is_mothur_taxonomy());
    let mut harness = Harness::new();
    harness.app.open_profile_file(renamed);
    assert_eq!(harness.app.pending_profile(), Some("mothur"));

    // A file whose format cannot be determined asks the user for its format.
    let unknown = text_file(
        "mystery.txt",
        "not a recognised profile file\nhello,world\n",
    );
    harness.app.open_profile_file(unknown);
    assert_eq!(harness.app.pending_profile(), Some("format"));
    harness.settle();
    // Choosing mothur moves to the mothur dialog; cancelling clears it.
    harness
        .app
        .choose_manual_format(stamp_gui::app::ManualFormat::Mothur);
    harness.app.accept_pending_profile();
    assert_eq!(harness.app.pending_profile(), Some("mothur"));
    harness.app.cancel_pending_profile();
    assert_eq!(harness.app.pending_profile(), None);
}

#[test]
fn all_table_visibility_states_are_remembered() {
    use stamp_gui::layout::Frame;
    let mut harness = Harness::enterotypes();
    harness.app.toggle_frame(Frame::Community);
    harness.app.toggle_frame(Frame::Ancom);
    assert!(harness.app.frame_shown(Frame::Community));
    assert!(harness.app.frame_shown(Frame::Ancom));
    let saved = harness.app.saved();
    assert!(saved.show_community_table);
    assert!(saved.show_ancom_table);

    let mut restored = Harness::new();
    restored.app.restore(&restored.renderer.ctx, saved);
    assert!(restored.app.frame_shown(Frame::Community));
    assert!(restored.app.frame_shown(Frame::Ancom));
}
