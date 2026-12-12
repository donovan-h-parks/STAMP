//! The assistant's tools, driven through the window as the server drives
//! them: requests are queued, the window answers them between frames, and
//! changes are answered once the analyses and the plot have caught up.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

use serde_json::{json, Value};
use stamp_gui::assistant::tools::{Content, Outcome};
use stamp_gui::assistant::Request;
use stamp_gui::headless::Renderer;
use stamp_gui::plots::PlotKind;
use stamp_gui::session::Mode;
use stamp_gui::StampApp;

fn example(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(relative);
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    // The larger example profiles are kept gzip-compressed.
    stamp_core::text::decode(&stamp_core::text::decompress(&bytes).unwrap()).into_owned()
}

/// How long `settle` waits for analyses, plots and loading to finish.
const SETTLE_LIMIT: std::time::Duration = std::time::Duration::from_secs(120);

struct Harness {
    renderer: Renderer,
    app: StampApp,
}

impl Harness {
    /// A point in the middle of Claude Code's panel, wherever it is.
    // Used only by the tests of the terminal panel, which run on Unix.
    #[cfg_attr(not(unix), allow(dead_code))]
    fn in_panel(&self) -> eframe::egui::Pos2 {
        self.in_panel_of(stamp_gui::layout::Frame::ClaudeCode)
    }

    /// A point in the middle of the panel of one assistant, which is in
    /// its terminal.
    #[cfg_attr(not(unix), allow(dead_code))]
    fn in_panel_of(&self, frame: stamp_gui::layout::Frame) -> eframe::egui::Pos2 {
        let layout = self.app.layout();
        let tile = stamp_gui::layout::tile_of(layout, frame).expect("the assistant's panel");
        layout
            .tiles
            .rect(tile)
            .expect("the panel was laid out")
            .center()
    }

    fn enterotypes() -> Harness {
        let renderer = Renderer::new(1280.0, 800.0, 1.0);
        let mut app = StampApp::new(&renderer.ctx);
        app.load_profile(
            "Enterotypes.profile.spf",
            &example("EnterotypesArumugam/Enterotypes.profile.spf"),
        );
        app.load_metadata(
            "Enterotypes.metadata.tsv",
            &example("EnterotypesArumugam/Enterotypes.metadata.tsv"),
        );
        // These tests were written with unclassified categories as
        // features (the one phylum that differs is "Unclassified").
        app.session.unclassified = stamp_core::Unclassified::Retain;
        app.session.invalidate_all();
        // They were also written for the two-group analysis and its extended
        // error bar plot (loading metadata opens Multiple groups).
        app.set_mode(Mode::TwoGroups);
        app.set_plot_kind(PlotKind::ExtendedErrorBar);
        let mut harness = Harness { renderer, app };
        harness.settle();
        harness
    }

    /// The coal seam gas data, with the company of each sample.
    fn coal() -> Harness {
        let renderer = Renderer::new(1280.0, 800.0, 1.0);
        let mut app = StampApp::new(&renderer.ctx);
        app.load_profile("coal.spf", &example("CoalSeamGas/coal.spf.gz"));
        app.load_metadata(
            "coal.metadata.tsv",
            &example("CoalSeamGas/coal.metadata.tsv"),
        );
        let mut harness = Harness { renderer, app };
        harness.settle();
        harness
    }

    fn frames(&mut self, n: usize) {
        let app = &mut self.app;
        self.renderer.run(n, |ui| app.draw(ui));
    }

    /// Write what the window shows to `STAMP_SCREENSHOTS`, if set.
    // Used only by the tests of the terminal panel, which run on Unix.
    #[cfg_attr(not(unix), allow(dead_code))]
    fn screenshot_to(&mut self, name: &str) {
        if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
            let app = &mut self.app;
            let image = self.renderer.render(|ui| app.draw(ui));
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(
                PathBuf::from(directory).join(format!("{name}.png")),
                image.to_png(),
            )
            .unwrap();
        }
    }

    fn settle(&mut self) {
        // A time limit, not a number of frames: with every test running
        // at once on a busy machine, work in the background can take many
        // times longer than alone, while frames stay quick.
        let deadline = std::time::Instant::now() + SETTLE_LIMIT;
        while std::time::Instant::now() < deadline {
            self.frames(3);
            if self.app.is_settled() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the window did not settle within {SETTLE_LIMIT:?}");
    }

    /// Queue a tool call as the server does.
    fn send(&mut self, tool: &str, args: Value) -> Receiver<Outcome> {
        let (reply, answer) = channel();
        self.app.assistant_request(Request {
            tool: tool.to_string(),
            args,
            reply,
        });
        answer
    }

    /// Call a tool and run frames until it is answered.
    fn call(&mut self, tool: &str, args: Value) -> Outcome {
        let answer = self.send(tool, args);
        for _ in 0..4000 {
            self.frames(1);
            if let Ok(outcome) = answer.try_recv() {
                return outcome;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("{tool} was not answered");
    }
}

fn text(outcome: &Outcome) -> String {
    outcome.joined_text()
}

#[test]
fn read_tools_describe_what_the_window_shows() {
    let mut h = Harness::enterotypes();
    assert_eq!(h.app.mode, Mode::TwoGroups);

    let session = h.call("get_session", json!({}));
    assert!(!session.is_error);
    let session = text(&session);
    assert!(session.contains("Enterotypes.profile.spf"), "{session}");
    assert!(session.contains("## Analysis: Two groups"), "{session}");
    assert!(session.contains("Group field: Enterotype"), "{session}");
    assert!(session.contains("Welch's t-test"), "{session}");

    let plot = text(&h.call("get_current_plot", json!({})));
    assert!(
        plot.contains("Extended error bar plot (id `ExtendedErrorBar`)"),
        "{plot}"
    );
    assert!(plot.contains("## Items in the plot"), "{plot}");
    assert!(plot.contains("\"error_bar\""), "{plot}");

    let png = h.call("get_current_plot", json!({"format": "png"}));
    let image = png.content.iter().find_map(|c| match c {
        Content::Png(bytes) => Some(bytes.clone()),
        Content::Text(_) => None,
    });
    assert!(image.unwrap().starts_with(b"\x89PNG"));

    let svg = text(&h.call("get_current_plot", json!({"format": "svg"})));
    assert!(svg.contains("<svg"));

    let results = text(&h.call("get_results", json!({"rows": 3})));
    let table: Vec<&str> = results
        .split("```tsv\n")
        .nth(1)
        .unwrap()
        .lines()
        .take_while(|l| !l.starts_with("```"))
        .collect();
    assert_eq!(table.len(), 4, "heading and three rows: {results}");
    assert!(
        table[0].starts_with("Genus") || table[0].contains("p-values"),
        "{results}"
    );

    let samples = text(&h.call("get_samples", json!({})));
    assert!(samples.starts_with("Sample\tSwitched on\tTotal count\tEnterotype"));
    assert!(samples.contains("AM-AD-1\tyes"));

    let plots = text(&h.call("list_plots", json!({})));
    assert!(plots.contains("- `Volcano`: Volcano plot"), "{plots}");

    let options = text(&h.call("get_plot_options", json!({"plot": "volcano"})));
    assert!(options.contains("\"volcano\""), "{options}");

    // Reading changes nothing and leaves nothing to undo.
    assert!(!h.app.can_undo_assistant_change());
    let log: Vec<&str> = h
        .app
        .assistant_log()
        .iter()
        .map(|e| e.tool.as_str())
        .collect();
    assert_eq!(log[0], "get_session");
    assert_eq!(log.len(), 8);
}

#[test]
fn show_plot_changes_the_plot_and_can_be_undone() {
    let mut h = Harness::enterotypes();
    let before = h.app.plot_settings().clone();
    let outcome = h.call(
        "show_plot",
        json!({"plot": "Volcano", "options": {"min_p_exponent": -8}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(text(&outcome).contains("Now showing: Two groups analysis, Volcano plot"));
    assert_eq!(h.app.plot_kind(), PlotKind::Volcano);
    assert_eq!(h.app.plot_settings().min_p_exponent, -8);
    assert!(
        stamp_gui::assistant::describe::figure_message(h.app.figure()).is_none(),
        "the volcano plot was drawn"
    );

    // A feature for the single-feature plots.
    let feature = h.app.feature_table().last().unwrap().feature.clone();
    let outcome = h.call("show_plot", json!({"plot": "Box", "feature": feature}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(
        h.app.session.selected_feature.as_deref(),
        Some(feature.as_str())
    );
    assert!(text(&outcome).contains(&format!("Feature: {feature}")));
    // A feature the Feature table's search box hides is a feature all
    // the same.
    let other = h.app.feature_table()[0].feature.clone();
    h.app.set_feature_search("no feature is called this");
    h.settle();
    assert!(h.app.feature_table().is_empty());
    let outcome = h.call("show_plot", json!({"plot": "Box", "feature": other}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(
        h.app.session.selected_feature.as_deref(),
        Some(other.as_str())
    );
    h.app.set_feature_search("");
    let outcome = h.call("undo", json!({}));
    assert!(!outcome.is_error);
    h.settle();

    let outcome = h.call("undo", json!({}));
    assert!(!outcome.is_error);
    h.settle();
    assert_eq!(h.app.plot_kind(), PlotKind::Volcano);
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(h.app.plot_kind(), PlotKind::ExtendedErrorBar);
    assert_eq!(*h.app.plot_settings(), before);
    assert!(!h.app.can_undo_assistant_change());
}

/// A plot that is a setting of another plot is found: list_plots names it
/// with the options that give it, and show_plot takes its name.
#[test]
fn forms_of_plots_are_listed_and_shown_by_name() {
    let mut h = Harness::enterotypes();
    let plots = text(&h.call("list_plots", json!({})));
    for expected in [
        "- `Box`: Box plot. ",
        "box-and-whisker",
        "    - violin plot: violins in place of the boxes. {\"box_plot\": {\"style\": \"Violin\"}}",
        "    - NMDS: ",
        "    - Venn diagram: ",
        // The heatmap of groups has an id of its own, which the plot
        // selector does not list.
        "- `GroupHeatmap`: Heatmap of groups. ",
        // A plot of another analysis is known to exist.
        "Post-hoc plot (Multiple groups)",
    ] {
        assert!(plots.contains(expected), "{expected}: {plots}");
    }
    // The plots are under the headings of the plot selector.
    let one = plots.find("Feature tests: one feature\n").unwrap();
    let community = plots.find("Community tests\n").unwrap();
    let ordination = plots.find("- `Ordination`").unwrap();
    assert!(one < community && community < ordination, "{plots}");

    // By the name of a form: the plot, with the options of the form.
    let outcome = h.call("show_plot", json!({"plot": "violin plot"}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.plot_kind(), PlotKind::Box);
    assert_eq!(
        h.app.plot_settings().box_plot.style,
        stamp_plot::feature_plots::BoxStyle::Violin
    );
    let said = text(&outcome);
    assert!(
        said.contains(
            "\"violin plot\" is the Box plot with {\"box_plot\": {\"style\": \"Violin\"}}"
        ),
        "{said}"
    );
    assert!(
        said.contains("Now showing: Two groups analysis, Box plot"),
        "{said}"
    );
    // Its own options still apply, on top of the form's.
    let outcome = h.call(
        "show_plot",
        json!({"plot": "Box-and-whisker plot", "options": {"box_plot": {"show_points": true}}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(
        h.app.plot_settings().box_plot.style,
        stamp_plot::feature_plots::BoxStyle::Box
    );
    assert!(h.app.plot_settings().box_plot.show_points);
    // The id shows the plot as it is set.
    h.call("show_plot", json!({"plot": "beeswarm"}));
    h.call("show_plot", json!({"plot": "Volcano"}));
    h.call("show_plot", json!({"plot": "Box"}));
    assert_eq!(
        h.app.plot_settings().box_plot.style,
        stamp_plot::feature_plots::BoxStyle::Swarm
    );

    for (name, kind) in [
        ("PCoA", PlotKind::Ordination),
        ("nmds plot", PlotKind::Ordination),
        ("Venn diagram", PlotKind::SharedFeatures),
        ("stacked bar chart", PlotKind::Composition),
        ("dendrogram", PlotKind::Dendrogram),
        ("heatmap of groups", PlotKind::GroupHeatmap),
    ] {
        let outcome = h.call("show_plot", json!({"plot": name}));
        assert!(!outcome.is_error, "{name}: {}", text(&outcome));
        assert_eq!(h.app.plot_kind(), kind, "{name}");
    }
    assert_eq!(
        h.app.plot_settings().shared.style,
        stamp_plot::shared_features::Style::Venn
    );
    // The heatmap of groups keeps its columns when given options (they
    // were put back to the samples by the settings merged in).
    let outcome = h.call(
        "show_plot",
        json!({"plot": "GroupHeatmap", "options": {"group_heatmap": {"show_values": true}}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.plot_kind(), PlotKind::GroupHeatmap);

    // A plot of another analysis says which; a name that is no plot says
    // which plots it may mean.
    let outcome = h.call("show_plot", json!({"plot": "post-hoc plot"}));
    assert!(outcome.is_error);
    assert!(
        text(&outcome).contains("it is a plot of Multiple groups"),
        "{}",
        text(&outcome)
    );
    let outcome = h.call("show_plot", json!({"plot": "diversity violins by group"}));
    assert!(outcome.is_error);
    let said = text(&outcome);
    assert!(said.contains("Plots it may mean: "), "{said}");
    assert!(
        said.contains("Alpha diversity plot (`AlphaDiversity`)"),
        "{said}"
    );
}

/// get_plot_options says what each option takes, and show_plot reads
/// values given as the window words them.
#[test]
fn plot_options_list_their_choices_and_are_read_loosely() {
    let mut h = Harness::enterotypes();
    let options = text(&h.call("get_plot_options", json!({"plot": "box plot"})));
    for expected in [
        "Options of Box plot (id `Box`):",
        "- box_plot.style: \"Box\", \"Violin\" or \"Swarm\"",
        "- box_plot.label_angle: a number, or null",
        "- box_plot.value_limits: [number, number], or null",
        "- box_features: \"Selected\", \"MostSignificant\" or \"Listed\"",
        "- fonts.family: \"Arial\", \"TimesNewRoman\", \"CourierNew\" or \"DejaVuSans\"",
        "Forms of this plot:",
        "- violin plot: ",
        // Colors as they may be given back.
        "\"axes_color\": \"#",
    ] {
        assert!(options.contains(expected), "{expected}: {options}");
    }
    assert!(!options.contains("\"r\":"), "{options}");
    let current = text(&h.call("get_current_plot", json!({})));
    assert!(current.contains("get_plot_options says what each option takes"));

    let outcome = h.call(
        "show_plot",
        json!({"plot": "Box", "options": {
            "box_plot": {"style": "violin", "group_order": "median"},
            "axes_color": "navy",
        }}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    let said = text(&outcome);
    assert!(
        said.contains("box_plot.style: \"violin\" read as \"Violin\"."),
        "{said}"
    );
    let settings = h.app.plot_settings();
    assert_eq!(
        settings.box_plot.style,
        stamp_plot::feature_plots::BoxStyle::Violin
    );
    assert_eq!(
        settings.box_plot.group_order,
        stamp_plot::feature_plots::GroupOrder::Median
    );
    assert_eq!(settings.axes_color.to_hex(), "#1f3a93");

    // A value that is not taken changes nothing and says what is.
    let before = h.app.plot_settings().clone();
    let outcome = h.call(
        "show_plot",
        json!({"plot": "Volcano", "options": {"box_plot": {"style": "pie"}}}),
    );
    assert!(outcome.is_error);
    assert!(
        text(&outcome).contains("it takes \"Box\", \"Violin\" or \"Swarm\""),
        "{}",
        text(&outcome)
    );
    assert_eq!(h.app.plot_kind(), PlotKind::Box);
    assert_eq!(*h.app.plot_settings(), before);
}

/// The distances between the samples are those of the distance heatmap,
/// as a matrix or a row for each pair.
#[test]
fn distances_between_samples_are_returned() {
    let mut h = Harness::enterotypes();
    let samples = h.app.session.community_samples(Mode::TwoGroups).unwrap().0;
    let n = samples.len();
    let outcome = h.call("get_distances", json!({}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    let said = text(&outcome);
    assert!(
        said.starts_with("# Distances between samples (Bray-Curtis)"),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "{n} of the {n} in the analysis ({} pairs)",
            n * (n - 1) / 2
        )),
        "{said}"
    );
    let table = |said: &str| -> Vec<Vec<String>> {
        said.split("```tsv\n")
            .nth(1)
            .unwrap()
            .lines()
            .take_while(|l| !l.starts_with("```"))
            .map(|l| l.split('\t').map(str::to_string).collect())
            .collect()
    };
    let matrix = table(&said);
    assert_eq!(matrix.len(), n + 1);
    assert_eq!(matrix[0].len(), n + 1);
    assert_eq!(matrix[0][1..], samples[..]);
    let value = |row: usize, column: usize| -> f64 { matrix[row + 1][column + 1].parse().unwrap() };
    for i in 0..n {
        assert_eq!(matrix[i + 1][0], samples[i]);
        assert_eq!(value(i, i), 0.0);
        for j in 0..n {
            assert_eq!(value(i, j), value(j, i));
            assert!(
                (0.0..=1.0).contains(&value(i, j)),
                "Bray-Curtis is within 0 and 1"
            );
        }
    }
    // They are the distances of the community tests, which compute their
    // own, for the samples in their own order.
    let order = h.app.session.computing_order(Mode::TwoGroups, &samples);
    let results = h
        .app
        .session
        .community_results(Mode::TwoGroups)
        .expect("the community tests have run")
        .clone();
    assert_eq!(results.distances.size(), n);
    for k in 0..n {
        for l in 0..n {
            let expected = results.distances.get(k, l);
            assert!(
                (expected - value(order[k], order[l])).abs() < 1e-6,
                "{} and {}",
                samples[order[k]],
                samples[order[l]]
            );
        }
    }
    assert!(value(0, 1) > 0.0);

    // The distance heatmap draws the same distances and computes nothing
    // again.
    let computed = h.app.session.ordinations.computed();
    let outcome = h.call("show_plot", json!({"plot": "distance matrix"}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.plot_kind(), PlotKind::DistanceHeatmap);
    assert_eq!(h.app.session.ordinations.computed(), computed);

    // A row for each pair, with the groups; some samples only.
    let outcome = h.call(
        "get_distances",
        json!({"format": "pairs", "samples": [samples[0], samples[1], samples[2]]}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    let pairs = table(&text(&outcome));
    assert_eq!(
        pairs[0],
        ["Sample 1", "Sample 2", "Group 1", "Group 2", "Distance"]
    );
    assert_eq!(pairs.len(), 4);
    assert_eq!(pairs[1][..2], [samples[0].clone(), samples[1].clone()]);
    assert_eq!(pairs[1][4].parse::<f64>().unwrap(), value(0, 1));
    assert!(!pairs[1][2].is_empty());

    // Another distance, without changing the analysis.
    let distance = h.app.session.community.distance;
    let outcome = h.call(
        "get_distances",
        json!({"distance": "jaccard", "format": "pairs"}),
    );
    let said = text(&outcome);
    assert!(
        said.starts_with("# Distances between samples (Jaccard)"),
        "{said}"
    );
    assert_ne!(table(&said)[1][4].parse::<f64>().unwrap(), value(0, 1));
    assert_eq!(h.app.session.community.distance, distance);
    // Sørensen by its name or in plain letters: J / (2 - J) of the
    // Jaccard distance J.
    let jaccard = table(&said)[1][4].parse::<f64>().unwrap();
    for name in ["Sorensen", "Sørensen", "sorensen"] {
        let outcome = h.call(
            "get_distances",
            json!({"distance": name, "format": "pairs"}),
        );
        let said = text(&outcome);
        assert!(
            said.starts_with("# Distances between samples (Sørensen)"),
            "{name}: {said}"
        );
        let sorensen = table(&said)[1][4].parse::<f64>().unwrap();
        assert!(
            (sorensen - jaccard / (2.0 - jaccard)).abs() < 1e-5,
            "{sorensen} {jaccard}"
        );
    }
    assert_eq!(h.app.session.community.distance, distance);
    assert!(!h.app.can_undo_assistant_change() || h.app.plot_kind() == PlotKind::DistanceHeatmap);

    // Too many pairs are not cut short without saying: nothing is
    // returned, and the answer says how to get them.
    let outcome = h.call("get_distances", json!({"rows": 10}));
    assert!(outcome.is_error);
    assert!(
        text(&outcome).contains(&format!("{} pairs, more than 'rows' (10)", n * (n - 1) / 2)),
        "{}",
        text(&outcome)
    );
    for (args, expected) in [
        (
            json!({"samples": ["no such sample", samples[0]]}),
            "Unknown sample",
        ),
        (json!({"samples": [samples[0]]}), "at least two"),
        (json!({"distance": "manhattan"}), "Choices"),
        (json!({"format": "list"}), "use matrix or pairs"),
    ] {
        let outcome = h.call("get_distances", args);
        assert!(outcome.is_error);
        assert!(text(&outcome).contains(expected), "{}", text(&outcome));
    }
    // Two samples have only each other.
    h.app.set_mode(Mode::TwoSamples);
    h.settle();
    let outcome = h.call("get_distances", json!({}));
    assert!(outcome.is_error);
    assert!(
        text(&outcome).contains("two-sample analysis"),
        "{}",
        text(&outcome)
    );
}

#[test]
fn samples_are_switched_off_by_metadata_and_undone() {
    // The coal seam gas data, whose metadata names the company of each
    // sample.
    let mut h = Harness::coal();
    let on = |h: &Harness| {
        h.app
            .session
            .metadata
            .as_ref()
            .unwrap()
            .active_samples()
            .len()
    };
    assert_eq!(on(&h), 44);

    // "Remove samples from the QS company": the value is matched however
    // it is written.
    let outcome = h.call(
        "switch_samples",
        json!({"where": {"field": "company", "relation": "=", "value": "qs"}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(
        text(&outcome).contains("Switched off 4 sample(s); 40 of 44"),
        "{}",
        text(&outcome)
    );
    assert_eq!(on(&h), 40);
    let samples = text(&h.call("get_samples", json!({})));
    let qs_off = samples
        .lines()
        .filter(|l| l.split('\t').nth(6) == Some("QS"))
        .all(|l| l.split('\t').nth(1) == Some("no"));
    assert!(qs_off, "{samples}");

    // By name, and all back on.
    let first = samples
        .lines()
        .nth(1)
        .unwrap()
        .split('\t')
        .next()
        .unwrap()
        .to_string();
    let outcome = h.call("switch_samples", json!({"samples": [first]}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(on(&h), 39);
    let outcome = h.call("switch_samples", json!({"all": true, "active": true}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(on(&h), 44);

    for (args, expected) in [
        (
            json!({"where": {"field": "Company", "value": "Acme"}}),
            "Unknown value of Company",
        ),
        (
            json!({"where": {"field": "Planet", "value": "Mars"}}),
            "Unknown metadata field",
        ),
        (json!({"samples": ["no-such-sample"]}), "Unknown sample"),
        (json!({"all": true, "samples": []}), "exactly one of"),
    ] {
        let outcome = h.call("switch_samples", args);
        assert!(
            outcome.is_error && text(&outcome).contains(expected),
            "{}",
            text(&outcome)
        );
    }

    // Undone in turn: all on, one off, then the four of QS off, then none.
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(on(&h), 39);
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(on(&h), 40);
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(on(&h), 44);
}

/// A field of numbers with some missing ("NA") is compared as numbers
/// (100 > 30), and a sample with no value matches no comparison; the rule
/// of `where` takes only its three keys, and null counts as left out.
#[test]
fn switch_samples_compares_numbers_and_checks_its_rule() {
    let mut h = Harness::coal();
    // The coal metadata with a depth for each sample: 10, 20, ... 440 m,
    // missing for every tenth sample.
    let metadata = example("CoalSeamGas/coal.metadata.tsv");
    let mut with_depth = String::new();
    for (i, line) in metadata.lines().enumerate() {
        let depth = match i {
            0 => "Depth".to_string(),
            i if i % 10 == 0 => "NA".to_string(),
            i => (i * 10).to_string(),
        };
        with_depth.push_str(&format!("{line}\t{depth}\n"));
    }
    h.app.load_metadata("coal.depth.tsv", &with_depth);
    h.settle();
    let on = |h: &Harness| {
        h.app
            .session
            .metadata
            .as_ref()
            .unwrap()
            .active_samples()
            .len()
    };
    assert_eq!(on(&h), 44);
    let session = text(&h.call("get_session", json!({})));
    assert!(session.contains("Depth (numeric)"), "{session}");

    // Samples 4 to 44 are deeper than 30 m, but for the four with no depth.
    // ("samples": null is the same as leaving it out.)
    let outcome = h.call(
        "switch_samples",
        json!({"samples": null, "where": {"field": "Depth", "relation": ">", "value": 30}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(on(&h), 7, "{}", text(&outcome));
    let outcome = h.call(
        "switch_samples",
        json!({"all": true, "active": true, "where": null}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(on(&h), 44);
    // "=" compares numbers as numbers too.
    let outcome = h.call(
        "switch_samples",
        json!({"where": {"field": "Depth", "relation": "=", "value": "30.0"}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(on(&h), 43);

    for (args, expected) in [
        (
            json!({"where": {"field": "Depth", "operator": ">", "value": 7}}),
            "'where' does not take 'operator': give only 'field', 'relation'",
        ),
        (
            json!({"where": {"field": "Depth", "relation": 5, "value": 7}}),
            "'relation' must be a string",
        ),
        (
            json!({"where": {"field": "Depth", "relation": ">=", "value": 7}}),
            "Unknown relation '>='",
        ),
        (
            json!({"where": {"field": "Depth", "relation": ">", "value": "NA"}}),
            "Depth holds numbers",
        ),
        (
            json!({"where": {"field": "Depth", "relation": ">", "value": 1000}}),
            "No sample has Depth > 1000",
        ),
        (json!({"samples": null, "where": null}), "exactly one of"),
    ] {
        let outcome = h.call("switch_samples", args.clone());
        assert!(
            outcome.is_error && text(&outcome).contains(expected),
            "{args}: {}",
            text(&outcome)
        );
    }
    assert_eq!(on(&h), 43, "a refused rule changes nothing");
}

#[test]
fn plot_fonts_are_changed_and_undone() {
    let mut h = Harness::enterotypes();
    let before = h.app.plot_settings().fonts;
    let outcome = h.call(
        "set_plot_fonts",
        json!({"tick_labels": 12, "axis_labels": 14, "legend": 10, "font": "times new roman"}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    let fonts = h.app.plot_settings().fonts;
    assert_eq!(
        (fonts.tick, fonts.axis_label, fonts.legend),
        (12.0, 14.0, 10.0)
    );
    assert_eq!(fonts.family, stamp_plot::text::PlotFont::TimesNewRoman);
    // The figure is drawn in it.
    assert_eq!(
        h.app.figure().font,
        stamp_plot::text::PlotFont::TimesNewRoman
    );
    for (args, expected) in [
        (json!({"tick_labels": 100}), "between 4 and 36"),
        (json!({"font": "Comic Sans"}), "Unknown font"),
        (json!({}), "at least one"),
    ] {
        let outcome = h.call("set_plot_fonts", args);
        assert!(
            outcome.is_error && text(&outcome).contains(expected),
            "{}",
            text(&outcome)
        );
    }
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(h.app.plot_settings().fonts, before);
}

#[test]
fn custom_plots_use_stamps_data_and_can_be_undone() {
    let mut h = Harness::enterotypes();
    let before = h.app.plot_kind();
    let feature = "Bacteroidetes";
    let outcome = h.call(
        "show_custom_plot",
        json!({"name": format!("{feature} by enterotype"), "spec": {
            "title": format!("{feature} by enterotype"),
            "data": {"name": "profile"},
            "transform": [{"filter": {"field": "feature", "equal": feature}}],
            "mark": "boxplot",
            "encoding": {
                "x": {"field": "group", "type": "nominal", "title": "Enterotype"},
                "y": {"field": "proportion", "type": "quantitative", "title": "Proportion (%)"},
                "color": {"field": "group"}
            }
        }}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(
        text(&outcome).contains("added the plot Bacteroidetes by enterotype"),
        "{}",
        text(&outcome)
    );
    assert_eq!(h.app.plot_kind(), PlotKind::Custom);
    let figure = h.app.figure().clone();
    assert!(stamp_gui::assistant::describe::figure_message(&figure).is_none());
    // A custom plot leaves the margin STAMP's own plots leave.
    let (left, top, right, bottom) = stamp_plot::axes::content_bounds(&figure).unwrap();
    for space in [left, top, figure.width - right, figure.height - bottom] {
        assert!(
            (space - stamp_plot::axes::FIGURE_MARGIN).abs() < 1e-6,
            "{space}"
        );
    }
    // The groups have the colors of STAMP's other plots.
    let color = h.app.session.group_color("Enterotype 1");
    assert!(figure.shapes.iter().any(|s| matches!(
        s,
        stamp_plot::Shape::Rect { fill: Some(fill), .. } if *fill == color
    )));
    if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
        let app = &mut h.app;
        let image = h.renderer.render(|ui| app.draw(ui));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            PathBuf::from(directory).join("custom_plot.png"),
            image.to_png(),
        )
        .unwrap();
    }
    let description = text(&h.call("get_current_plot", json!({})));
    assert!(description.contains("Proportion (%)"), "{description}");
    assert!(
        description.contains("as given to show_custom_plot"),
        "{description}"
    );

    // The results table, by its headings.
    let headings = h.app.results_table().headings.clone();
    let rows = h.app.results_table().rows.len();
    let p_value = headings
        .iter()
        .find(|h| h.starts_with("p-value"))
        .unwrap()
        .clone();
    let outcome = h.call(
        "show_custom_plot",
        json!({"name": "P-values", "spec": {
            "data": {"name": "results"},
            "mark": "point",
            "encoding": {
                "x": {"field": p_value, "type": "quantitative"},
                "y": {"field": "feature", "type": "nominal", "sort": "x"}
            }
        }}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.figure().regions.len(), rows);

    // A plot that cannot be drawn changes nothing.
    let shown = h.app.figure().clone();
    for (spec, expected) in [
        (
            json!({"data": {"name": "otus"}, "mark": "bar"}),
            "no data named 'otus'",
        ),
        (
            json!({"data": {"name": "profile"}, "mark": "arc"}),
            "stacked bar",
        ),
        (json!("{not json"), "not valid JSON"),
    ] {
        let outcome = h.call("show_custom_plot", json!({"name": "Broken", "spec": spec}));
        assert!(
            outcome.is_error && text(&outcome).contains(expected),
            "{}",
            text(&outcome)
        );
    }
    h.settle();
    assert_eq!(*h.app.figure(), shown);

    // Undone twice: back to the plot before.
    h.app.undo_assistant_change();
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(h.app.plot_kind(), before);
    assert!(h.app.session.custom_plots.is_empty());
}

#[test]
fn custom_plots_are_kept_under_names_of_their_own() {
    let mut h = Harness::enterotypes();
    let box_plot = |feature: &str| {
        json!({
            "title": "Abundance by enterotype",
            "data": {"name": "profile"},
            "transform": [{"filter": {"field": "feature", "equal": feature}}],
            "mark": "boxplot",
            "encoding": {
                "x": {"field": "group", "type": "nominal"},
                "y": {"field": "proportion", "type": "quantitative"}
            }
        })
    };
    let names = |h: &Harness| -> Vec<String> {
        h.app
            .session
            .custom_plots
            .iter()
            .map(|p| p.name.clone())
            .collect()
    };

    // A plot needs a name of its own.
    for (args, expected) in [
        (json!({"spec": box_plot("Bacteroidetes")}), "needs 'name'"),
        (
            json!({"name": "  ", "spec": box_plot("Bacteroidetes")}),
            "needs 'name'",
        ),
        (
            json!({"name": "Box plot", "spec": box_plot("Bacteroidetes")}),
            "one of STAMP's own plots",
        ),
        (
            json!({"name": "x".repeat(81), "spec": box_plot("Bacteroidetes")}),
            "too long",
        ),
        (json!({"name": "Bacteroidetes"}), "needs 'spec'"),
    ] {
        let outcome = h.call("show_custom_plot", args.clone());
        assert!(outcome.is_error, "{args}");
        assert!(
            text(&outcome).contains(expected),
            "{args}: {}",
            text(&outcome)
        );
    }
    assert!(h.app.session.custom_plots.is_empty());

    // New plots are added under their names.
    for (name, feature) in [
        ("Bacteroidetes", "Bacteroidetes"),
        ("Firmicutes", "Firmicutes"),
    ] {
        let outcome = h.call(
            "show_custom_plot",
            json!({"name": name, "spec": box_plot(feature)}),
        );
        assert!(
            text(&outcome).contains(&format!("added the plot {name}")),
            "{}",
            text(&outcome)
        );
    }
    let outcome = h.call(
        "show_custom_plot",
        json!({"name": "Samples", "spec": {
            "data": {"name": "samples"},
            "mark": "bar",
            "encoding": {"x": {"field": "sample", "type": "nominal"},
                         "y": {"field": "total", "type": "quantitative"}}
        }}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(names(&h), ["Bacteroidetes", "Firmicutes", "Samples"]);
    assert_eq!(h.app.session.shown_custom, 2);
    assert_eq!(h.app.plot_name(), "Samples");

    // A name in use is refused, pointing to how that plot is changed.
    let outcome = h.call(
        "show_custom_plot",
        json!({"name": "firmicutes", "spec": box_plot("Proteobacteria")}),
    );
    assert!(outcome.is_error);
    assert!(
        text(&outcome).contains("\"plot\": \"Firmicutes\""),
        "{}",
        text(&outcome)
    );
    assert_eq!(names(&h).len(), 3);

    // A plot is changed in place when named, under its name or a new one.
    let before = h.app.session.custom_plots[1].id;
    let outcome = h.call(
        "show_custom_plot",
        json!({"plot": "firmicutes", "name": "Firmicutes", "spec": box_plot("Proteobacteria")}),
    );
    assert!(
        text(&outcome).contains("changed the plot Firmicutes"),
        "{}",
        text(&outcome)
    );
    assert_eq!(names(&h).len(), 3);
    assert_eq!(h.app.session.shown_custom, 1);
    assert_ne!(h.app.session.custom_plots[1].id, before);
    let outcome = h.call(
        "show_custom_plot",
        json!({"plot": "Firmicutes", "spec": box_plot("Proteobacteria")}),
    );
    assert!(
        text(&outcome).contains("\"name\": \"Firmicutes\""),
        "{}",
        text(&outcome)
    );
    let outcome = h.call(
        "show_custom_plot",
        json!({"plot": "Firmicutes", "name": "Samples", "spec": box_plot("Proteobacteria")}),
    );
    assert!(text(&outcome).contains("already drew a plot named Samples"));
    let outcome = h.call(
        "show_custom_plot",
        json!({"plot": "Firmicutes", "name": "Proteobacteria", "spec": box_plot("Proteobacteria")}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(names(&h), ["Bacteroidetes", "Proteobacteria", "Samples"]);
    let outcome = h.call(
        "show_custom_plot",
        json!({"plot": "Pie", "name": "Pie", "spec": box_plot("Proteobacteria")}),
    );
    assert!(text(&outcome).contains("Bacteroidetes, Proteobacteria, Samples"));

    // A plot drawn before is shown again by name, with show_plot.
    let outcome = h.call("show_plot", json!({"plot": "bacteroidetes"}));
    assert!(
        text(&outcome).contains("Now showing: Two groups analysis, Bacteroidetes"),
        "{}",
        text(&outcome)
    );
    assert_eq!(h.app.session.shown_custom, 0);
    assert_eq!(h.app.plot_kind(), PlotKind::Custom);
    let description = text(&h.call("get_current_plot", json!({})));
    assert!(
        description.contains("- Name: Bacteroidetes"),
        "{description}"
    );
    let plots = text(&h.call("list_plots", json!({})));
    assert!(
        plots.contains("- Bacteroidetes (shown now)\n- Proteobacteria\n- Samples"),
        "{plots}"
    );
    let outcome = h.call("show_plot", json!({"plot": "Pie"}));
    assert!(outcome.is_error);
    assert!(
        text(&outcome).contains("plots you drew"),
        "{}",
        text(&outcome)
    );

    // The user's choice in the plot list.
    h.app.set_plot_kind(PlotKind::Bar);
    h.app.choose_custom_plot(2);
    h.settle();
    assert_eq!(h.app.plot_name(), "Samples");

    // Undone: the plot shown before, and the name before.
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(h.app.session.shown_custom, 1);
    h.app.undo_assistant_change();
    assert_eq!(names(&h), ["Bacteroidetes", "Firmicutes", "Samples"]);
}

#[test]
fn group_colors_can_be_changed_and_undone() {
    let mut h = Harness::enterotypes();
    let before = h.app.session.group_color("Enterotype 3");
    let outcome = h.call(
        "set_group_colors",
        json!({"colors": {"enterotype 3": "red", "Enterotype 1": "#123456"}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(
        h.app.session.group_color("Enterotype 3"),
        stamp_plot::Color::from_hex("#e41a1c").unwrap()
    );
    assert_eq!(
        h.app.session.group_color("Enterotype 1"),
        stamp_plot::Color::rgb(0x12, 0x34, 0x56)
    );
    // The answer waits for the plot to be drawn again in the new colors:
    // served on its own, without a frame, the change is made but not yet
    // answered.
    let answer = h.send(
        "set_group_colors",
        json!({"colors": {"Enterotype 1": "#654321"}}),
    );
    let ctx = h.renderer.ctx.clone();
    h.app.serve_assistant(&ctx);
    assert_eq!(
        h.app.session.group_color("Enterotype 1"),
        stamp_plot::Color::rgb(0x65, 0x43, 0x21)
    );
    assert!(
        answer.try_recv().is_err(),
        "answered before the plot was drawn"
    );
    h.frames(3);
    assert!(!answer.try_recv().unwrap().is_error);
    let drawn = h.app.figure().shapes.iter().any(|s| {
        matches!(s, stamp_plot::Shape::Rect { fill: Some(c), .. }
            if *c == stamp_plot::Color::rgb(0x65, 0x43, 0x21))
    });
    assert!(drawn);
    let session = text(&h.call("get_session", json!({})));
    assert!(
        session.contains("Enterotype 3 (18 samples, color #e41a1c)"),
        "{session}"
    );
    for (args, expected) in [
        (json!({"colors": {"Martians": "red"}}), "Unknown group"),
        (
            json!({"colors": {"Enterotype 2": "sparkly"}}),
            "not a color",
        ),
    ] {
        let outcome = h.call("set_group_colors", args);
        assert!(
            outcome.is_error && text(&outcome).contains(expected),
            "{}",
            text(&outcome)
        );
    }
    // Two changes to undo.
    h.app.undo_assistant_change();
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(h.app.session.group_color("Enterotype 3"), before);
}

/// Stopping sharing drops the requests not yet carried out: they are
/// answered with an error and change nothing.
#[test]
fn stopping_sharing_drops_the_requests_waiting() {
    let mut h = Harness::enterotypes();
    let before = h.app.session.group_color("Enterotype 3");
    let answer = h.send(
        "set_group_colors",
        json!({"colors": {"Enterotype 3": "red"}}),
    );
    h.app.assistant_stop_sharing();
    h.frames(5);
    let outcome = answer.try_recv().expect("an answer");
    assert!(outcome.is_error, "{}", text(&outcome));
    assert!(text(&outcome).contains("stopped sharing"));
    assert_eq!(h.app.session.group_color("Enterotype 3"), before);
}

#[test]
fn mistakes_are_explained_and_change_nothing() {
    let mut h = Harness::enterotypes();
    for (tool, args, expected) in [
        (
            "show_plot",
            json!({"plot": "Pie chart"}),
            "no plot called Pie chart",
        ),
        (
            "show_plot",
            json!({"plot": "PostHoc"}),
            "not offered in the Two groups",
        ),
        (
            "show_plot",
            json!({"options": {"volcano": {"sparkle": true}}}),
            "volcano.sparkle",
        ),
        (
            "show_plot",
            json!({"feature": "Unicornia"}),
            "No feature named Unicornia",
        ),
        ("set_analysis", json!({"test": "magic"}), "Choices"),
        (
            "set_analysis",
            json!({"group1": "Martians"}),
            "Unknown group",
        ),
        (
            "set_analysis",
            json!({"sample1": "AM-AD-1"}),
            "belongs to the Two samples",
        ),
        ("set_analysis", json!({"coverage": 7}), "between 0.5 and 1"),
        (
            "set_analysis",
            json!({"flavour": "mint"}),
            "no setting flavour",
        ),
        // Every tool refuses settings it does not take, rather than
        // ignoring them.
        (
            "show_plot",
            json!({"plot": "Volcano", "color": "red"}),
            "show_plot has no setting color; it takes",
        ),
        (
            "set_plot_fonts",
            json!({"tick_labels": 12, "title": 20}),
            "set_plot_fonts has no setting title",
        ),
        (
            "get_results",
            json!({"row": 5}),
            "get_results has no setting row",
        ),
        (
            "get_session",
            json!({"verbose": true}),
            "get_session has no setting verbose; it takes none",
        ),
        (
            "switch_samples",
            json!({"all": true, "on": true}),
            "no setting on",
        ),
        ("no_such_tool", json!({}), "no tool named"),
    ] {
        let outcome = h.call(tool, args);
        assert!(outcome.is_error, "{tool}: {}", text(&outcome));
        assert!(
            text(&outcome).contains(expected),
            "{tool}: {}",
            text(&outcome)
        );
    }
    assert!(!h.app.can_undo_assistant_change());
    assert_eq!(h.app.plot_kind(), PlotKind::ExtendedErrorBar);
    // set_plot_fonts changed nothing for the size it was given.
    assert_ne!(h.app.plot_settings().fonts.tick, 12.0);
}

/// A profile level chosen at or above the parent level drops the parent
/// (to the entire sample), as the wizard does, rather than keeping a
/// parent that is not above it.
#[test]
fn set_analysis_keeps_the_parent_above_the_profile_level() {
    let mut h = Harness::coal();
    let headings: Vec<String> = h
        .app
        .session
        .tree
        .as_ref()
        .unwrap()
        .hierarchy_headings()
        .to_vec();
    assert!(headings.len() >= 3, "{headings:?}");
    let outcome = h.call(
        "set_analysis",
        json!({"profile_level": headings[2], "parent_level": headings[1]}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.parent_level.as_deref(), Some(&*headings[1]));
    // Still above: kept.
    let outcome = h.call("set_analysis", json!({"profile_level": headings.last()}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.parent_level.as_deref(), Some(&*headings[1]));
    // The parent level itself: dropped.
    let outcome = h.call("set_analysis", json!({"profile_level": headings[1]}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.profile_level, headings[1]);
    assert_eq!(h.app.session.parent_level, None);
}

#[test]
fn set_analysis_runs_the_analysis_again_before_answering() {
    let mut h = Harness::enterotypes();
    let outcome = h.call(
        "set_analysis",
        json!({"test": "mann whitney u test", "correction": "Bonferroni"}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(
        h.app.session.groups.analysis.test,
        stamp_core::stats::two_group::GroupTest::MannWhitney
    );
    let session = text(&h.call("get_session", json!({})));
    assert!(session.contains("Mann-Whitney"), "{session}");
    assert!(session.contains("Bonferroni"), "{session}");
    assert!(h.app.session.groups.output.is_some());

    let outcome = h.call(
        "set_analysis",
        json!({"mode": "Multiple groups", "groups": ["enterotype 1", "Enterotype 2", "Enterotype 3"]}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.mode, Mode::MultipleGroups);
    assert_eq!(
        h.app.session.multi.active_groups,
        ["Enterotype 1", "Enterotype 2", "Enterotype 3"]
    );
    assert!(text(&outcome).contains("Multiple groups analysis"));

    // Both changes are undone, in turn.
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(h.app.mode, Mode::TwoGroups);
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(
        h.app.session.groups.analysis.test,
        stamp_core::stats::two_group::GroupTest::Welch
    );
}

/// The assistant can set the design (pairing, the fields adjusted for)
/// and the settings of the community tests, and read their tables.
#[test]
fn the_assistant_sets_the_design_and_reads_the_community_tests() {
    use stamp_core::stats::community_analysis::DiversityTest;
    use stamp_core::stats::diversity::{Distance, Normalisation};
    let mut h = Harness::enterotypes();
    let outcome = h.call(
        "set_analysis",
        json!({
            "mode": "Multiple groups",
            "adjust_for": ["gender"],
            "distance": "jaccard",
            "permutations": 99,
            "diversity_test": "ANOVA"
        }),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.multi.adjust_for, ["Gender"]);
    let community = h.app.session.community;
    assert_eq!(community.distance, Distance::Jaccard);
    assert_eq!(community.normalisation, Normalisation::Proportions);
    assert_eq!(community.permutations, 99);
    assert_eq!(community.diversity_test, DiversityTest::Means);
    // The community tests are there once the tool has answered.
    let table = text(&h.call("get_results", json!({"table": "community"})));
    assert!(table.starts_with("Measure\tTest\tComparison"), "{table}");
    assert!(
        table.contains("Jaccard distance\tPERMANOVA\tAll groups"),
        "{table}"
    );
    assert!(
        table.contains("PERMANOVA (multi-factor)\tEnterotype, given Gender"),
        "{table}"
    );
    let session = text(&h.call("get_session", json!({})));
    assert!(session.contains("## Community tests"), "{session}");
    // ANCOM runs when its table is asked for, and the answer waits for it.
    let ancom = text(&h.call("get_results", json!({"table": "ancom", "rows": 3})));
    assert!(ancom.contains("\tW\t"), "{ancom}");
    // How many differ, and by which cut-off, then the heading and rows.
    assert_eq!(ancom.lines().count(), 5, "{ancom}");
    assert!(
        ancom
            .lines()
            .next()
            .unwrap()
            .contains("above 70% of the other features"),
        "{ancom}"
    );
    // One feature's row of the ANCOM table: the third line's feature, the
    // column before W.
    let heading: Vec<&str> = ancom.lines().nth(1).unwrap().split('\t').collect();
    let w = heading.iter().position(|&h| h == "W").unwrap();
    let row = ancom.lines().nth(2).unwrap();
    let name = row.split('\t').nth(w - 1).unwrap();
    let one = text(&h.call("get_results", json!({"table": "ancom", "feature": name})));
    assert_eq!(one.lines().count(), 3, "{one}");
    assert_eq!(one.lines().nth(2), Some(row), "{one}");
    let outcome = h.call(
        "get_results",
        json!({"table": "ancom", "feature": "No such feature"}),
    );
    assert!(outcome.is_error, "{}", text(&outcome));
    // The community table is returned whole: a feature or a row count is
    // refused, not passed over.
    for args in [
        json!({"table": "community", "feature": name}),
        json!({"table": "community", "rows": 2}),
    ] {
        let outcome = h.call("get_results", args);
        assert!(
            outcome.is_error && text(&outcome).contains("one row per test"),
            "{}",
            text(&outcome)
        );
    }
    // Given as null, they are left out, as with every other tool.
    let outcome = h.call(
        "get_results",
        json!({"table": "community", "feature": null, "rows": null}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(text(&outcome), table);
    // Two samples are not groups: no ANCOM, and no waiting for it.
    let mode = h.app.mode;
    h.app.set_mode(Mode::TwoSamples);
    h.settle();
    let outcome = h.call("get_results", json!({"table": "ancom"}));
    assert!(
        outcome.is_error && text(&outcome).contains("ANCOM compares groups"),
        "{}",
        text(&outcome)
    );
    h.app.set_mode(mode);
    h.settle();

    // Mistakes are explained, and change nothing.
    for (args, expected) in [
        (json!({"distance": "manhattan"}), "Bray-Curtis"),
        (json!({"permutations": 3}), "from 9 to 999,999"),
        (json!({"permutations": 1_000_000}), "from 9 to 999,999"),
        (json!({"diversity_test": "magic"}), "Kruskal-Wallis"),
        (
            json!({"pair_field": "Nationality"}),
            "cannot also be adjusted",
        ),
        (
            json!({"adjust_for": ["no such field"]}),
            "Unknown metadata field",
        ),
    ] {
        let outcome = h.call("set_analysis", args.clone());
        assert!(outcome.is_error, "{args}");
        assert!(
            text(&outcome).contains(expected),
            "{args}: {}",
            text(&outcome)
        );
    }
    assert_eq!(h.app.session.multi.adjust_for, ["Gender"]);
}

#[test]
fn claude_code_reaches_the_tools_over_http() {
    use std::io::{Read, Write};

    let mut h = Harness::enterotypes();
    let ctx = h.renderer.ctx.clone();
    let server = stamp_gui::assistant::window::start_sharing(&mut h.app, &ctx).unwrap();
    let (port, token) = (server.port(), server.token().to_string());

    let client = std::thread::spawn(move || {
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "show_plot", "arguments": {"plot": "Ordination"}}
        })
        .to_string();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            stream,
            "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    });
    // The window answers between frames.
    for _ in 0..4000 {
        h.frames(1);
        if client.is_finished() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let response = client.join().unwrap();
    let body: Value = serde_json::from_str(response.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["result"]["isError"], false, "{body}");
    let said = body["result"]["content"][1]["text"].as_str().unwrap();
    assert!(said.contains("Ordination plot"), "{said}");
    assert_eq!(h.app.plot_kind(), PlotKind::Ordination);

    // Stop sharing: the server stops listening, so the program can no
    // longer reach STAMP.
    h.app.assistant_stop_sharing();
    let mut refused = false;
    for _ in 0..200 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
            refused = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(refused, "STAMP still listens after Stop sharing");
}

/// Not a test: serves the Enterotypes example to a real Claude Code for
/// `STAMP_ASSISTANT_SECONDS` seconds, with its working folder written to
/// `STAMP_ASSISTANT_FOLDER`. Run with `--ignored --nocapture`, then run
/// the folder's start script (or `claude -p ... --mcp-config
/// stamp-mcp.json` there).
#[test]
#[ignore]
fn serve_for_claude_code() {
    let seconds: u64 = std::env::var("STAMP_ASSISTANT_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    let folder = PathBuf::from(std::env::var("STAMP_ASSISTANT_FOLDER").expect("a folder"));
    let mut h = Harness::enterotypes();
    let ctx = h.renderer.ctx.clone();
    let server = stamp_gui::assistant::window::start_sharing(&mut h.app, &ctx).unwrap();
    let claude = stamp_gui::assistant::launch::find_claude().expect("Claude Code is installed");
    let script =
        stamp_gui::assistant::launch::prepare(&folder, &server.url(), server.token(), &claude)
            .unwrap();
    println!("serving at {}; script {}", server.url(), script.display());
    let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    while std::time::Instant::now() < end {
        h.frames(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    for entry in h.app.assistant_log() {
        println!("{} {} -> {}", entry.tool, entry.args, entry.answer);
    }
}

/// Several assistants run at once, each in a panel of its own: opening
/// another shows its panel, opening one already running brings its panel
/// to the front, and each panel has its terminal above the buttons
/// Separate terminal and Restart.
#[cfg(unix)]
#[test]
fn each_assistant_has_a_panel_of_its_own() {
    use stamp_gui::assistant::launch::Agent;
    use stamp_gui::layout::{is_in_front, Frame};

    let renderer = Renderer::new(1280.0, 800.0, 1.0);
    let app = StampApp::new(&renderer.ctx);
    let mut h = Harness { renderer, app };
    let folder = std::env::temp_dir();
    let ctx = h.renderer.ctx.clone();
    let shell = std::env::var("STAMP_TEST_SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
    let run = |h: &mut Harness, agent: Agent, label: &str| {
        stamp_gui::assistant::window::run_in_panel(
            &mut h.app,
            &ctx,
            agent,
            label,
            &shell,
            &[],
            &folder,
        )
        .unwrap();
        h.frames(3);
    };
    let panels = |h: &Harness| -> Vec<(Agent, String)> { h.app.assistant_panels() };
    // No panel is shown until its assistant is opened.
    h.frames(2);
    for frame in Frame::ASSISTANTS {
        assert!(!h.app.frame_shown(frame), "{frame:?}");
        assert!(h.renderer.text_rects(frame.title()).is_empty(), "{frame:?}");
    }
    run(&mut h, Agent::OpenCode, "First");
    assert!(h.app.frame_shown(Frame::OpenCode));
    assert!(!h.app.frame_shown(Frame::ClaudeCode));
    run(&mut h, Agent::ClaudeCode, "Second");
    assert_eq!(
        panels(&h),
        [
            (Agent::OpenCode, "First".to_string()),
            (Agent::ClaudeCode, "Second".to_string())
        ]
    );
    assert!(h.app.frame_shown(Frame::OpenCode));
    assert!(h.app.frame_shown(Frame::ClaudeCode));
    assert!(!h.app.frame_shown(Frame::Antigravity));
    // The panels are named for their programs, and share a place to the
    // right of the plot as tabs, the one just opened in front.
    for (frame, title) in [
        (Frame::OpenCode, "OpenCode"),
        (Frame::ClaudeCode, "Claude Code"),
    ] {
        assert_eq!(frame.title(), title);
        assert_eq!(h.renderer.text_rects(title).len(), 1, "{title}");
    }
    assert!(
        h.renderer.text_rects("Assistant").len() <= 1,
        "the menu only"
    );
    assert!(h.renderer.text_rects("Google Antigravity").is_empty());
    let plot = {
        let layout = h.app.layout();
        let tile = stamp_gui::layout::tile_of(layout, Frame::Plot).unwrap();
        layout.tiles.rect(tile).unwrap()
    };
    assert!(h.in_panel().x > plot.max.x);
    assert!(is_in_front(h.app.layout(), Frame::ClaudeCode));
    assert!(!is_in_front(h.app.layout(), Frame::OpenCode));

    // The terminal fills the panel down to a row of two buttons, and
    // nothing else: no bar above the terminal.
    let panel = {
        let layout = h.app.layout();
        let tile = stamp_gui::layout::tile_of(layout, Frame::ClaudeCode).unwrap();
        layout.tiles.rect(tile).unwrap()
    };
    let button = |h: &Harness, text: &str| {
        let found = h.renderer.text_rects(text);
        assert_eq!(found.len(), 1, "{text}");
        found[0]
    };
    let separate = button(&h, "Separate terminal");
    let restart = button(&h, "Restart");
    for rect in [separate, restart] {
        assert!(panel.contains_rect(rect), "{rect:?} in {panel:?}");
        assert!(rect.min.y > panel.max.y - 32.0, "{rect:?} in {panel:?}");
    }
    // The two are at the right of the panel, in that order.
    assert!(separate.max.x < restart.min.x, "{separate:?} {restart:?}");
    assert!(
        restart.max.x > panel.max.x - 20.0,
        "{restart:?} in {panel:?}"
    );
    assert!(
        separate.min.x > panel.center().x,
        "{separate:?} in {panel:?}"
    );
    assert!(h.renderer.text_rects("Hide").is_empty());
    h.screenshot_to("assistant_panels");

    // Opening one that is running brings its panel forward rather than
    // starting it again.
    stamp_gui::assistant::window::show_agent(&mut h.app, &ctx, Agent::OpenCode);
    h.frames(3);
    assert!(is_in_front(h.app.layout(), Frame::OpenCode));
    assert_eq!(panels(&h)[0].1, "First");
    // Starting one again replaces what ran in its panel.
    run(&mut h, Agent::OpenCode, "First again");
    assert_eq!(
        panels(&h),
        [
            (Agent::OpenCode, "First again".to_string()),
            (Agent::ClaudeCode, "Second".to_string())
        ]
    );
    // The panel in front takes the keyboard when clicked; behind its tab,
    // a terminal does not go on holding it.
    let point = h.in_panel_of(Frame::OpenCode);
    let app = &mut h.app;
    h.renderer.click(point, |ui| app.draw(ui));
    assert!(h.app.assistant_terminal_has_focus());
    stamp_gui::assistant::window::show_agent(&mut h.app, &ctx, Agent::ClaudeCode);
    h.frames(3);
    assert!(is_in_front(h.app.layout(), Frame::ClaudeCode));
    assert!(!h.app.assistant_terminal_has_focus());

    // Closing a panel's tab hides it and leaves its program there, and
    // opening the assistant shows it again.
    h.app.show_frame(Frame::ClaudeCode, false);
    h.frames(3);
    assert!(!h.app.frame_shown(Frame::ClaudeCode));
    assert!(h.app.frame_shown(Frame::OpenCode));
    assert_eq!(panels(&h).len(), 2);
    stamp_gui::assistant::window::show_agent(&mut h.app, &ctx, Agent::ClaudeCode);
    h.frames(3);
    assert!(h.app.frame_shown(Frame::ClaudeCode));
    assert_eq!(panels(&h)[1].1, "Second");
}

/// The Claude Code panel is a real terminal: a shell started in it shows
/// its output, takes typed commands, and is interrupted by Ctrl+C.
#[cfg(unix)]
#[test]
fn the_claude_code_panel_runs_a_terminal() {
    use eframe::egui;

    let renderer = Renderer::new(1280.0, 800.0, 1.0);
    let app = StampApp::new(&renderer.ctx);
    let mut h = Harness { renderer, app };
    let folder = std::env::temp_dir();
    let ctx = h.renderer.ctx.clone();
    // STAMP_TEST_SHELL tries another shell (CI has dash on Ubuntu).
    let shell = std::env::var("STAMP_TEST_SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
    stamp_gui::assistant::window::run_in_panel(
        &mut h.app,
        &ctx,
        stamp_gui::assistant::launch::Agent::ClaudeCode,
        "Shell",
        &shell,
        &[],
        &folder,
    )
    .unwrap();
    // Wait (up to half a minute: CI machines can be slow) until the screen
    // shows `wanted`. Commands print a computed value, such as
    // `$((6*7))`, so that what is waited for is their output, never the
    // command as typed and echoed, whatever the shell (dash on Ubuntu,
    // bash on macOS).
    let wait_for = |h: &mut Harness, wanted: &str| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while std::time::Instant::now() < end {
            h.frames(1);
            if h.app.assistant_terminal_text().unwrap().contains(wanted) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!(
            "the terminal never showed {wanted}:\n{}",
            h.app.assistant_terminal_text().unwrap()
        );
    };
    let typed = |h: &mut Harness, events: Vec<egui::Event>| {
        let app = &mut h.app;
        h.renderer.send_events(events, |ui| app.draw(ui));
    };
    let key = |key: egui::Key, modifiers: egui::Modifiers| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    h.frames(3);
    // Clicking the panel gives it the keyboard.
    let point = h.in_panel();
    let app = &mut h.app;
    h.renderer.click(point, |ui| app.draw(ui));
    assert!(h.app.assistant_terminal_has_focus());

    typed(
        &mut h,
        vec![
            // A known prompt, to wait for after an interruption.
            egui::Event::Text("PS1='ready> '; echo stamp-$((6*7))".to_string()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "stamp-42");

    // Ctrl+C (which egui reports as Copy with nothing selected) interrupts
    // a command that would otherwise run for a minute.
    typed(
        &mut h,
        vec![
            egui::Event::Text("echo sleeping-$((2+2)); sleep 60; echo too-$((2+3))".to_string()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "sleeping-4");
    typed(&mut h, vec![egui::Event::Copy]);
    // Some shells (zsh) drop what was typed while a command is
    // interrupted: wait for the prompt to come back (within 30 s, half the
    // time `sleep 60` would take).
    //
    // "sleeping-4" is printed before the shell has started `sleep` and
    // handed it the terminal, so a Ctrl+C sent at once can reach the shell
    // alone and leave `sleep` running: it is sent again every second until
    // the prompt is back. At the prompt a further Ctrl+C only gives a new
    // prompt.
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut again = std::time::Instant::now() + std::time::Duration::from_secs(1);
    while !h
        .app
        .assistant_terminal_text()
        .unwrap()
        .trim_end()
        .ends_with("ready>")
    {
        assert!(
            std::time::Instant::now() < end,
            "no prompt after Ctrl+C:\n{}",
            h.app.assistant_terminal_text().unwrap()
        );
        if std::time::Instant::now() >= again {
            typed(&mut h, vec![egui::Event::Copy]);
            again = std::time::Instant::now() + std::time::Duration::from_secs(1);
        }
        h.frames(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    typed(
        &mut h,
        vec![
            egui::Event::Text("echo after-$((1+1))".to_string()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "after-2");
    // The prompt came back well within the minute `sleep` would have taken:
    // Ctrl+C interrupted it. (Whether the rest of the line then runs
    // depends on the shell: macOS's bash 3.2 runs it, dash does not.)

    // A paste arrives as typed text.
    typed(
        &mut h,
        vec![egui::Event::Paste("echo pasted-$((1+2))\n".to_string())],
    );
    wait_for(&mut h, "pasted-3");

    // Keys send what a terminal sends: `cat -v` shows them.
    typed(
        &mut h,
        vec![
            egui::Event::Text("echo cat-$((1+1)); cat -v".to_string()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "cat-2");
    typed(
        &mut h,
        vec![
            key(egui::Key::ArrowDown, egui::Modifiers::NONE),
            egui::Event::Text("x".to_string()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "^[[Bx");
    typed(&mut h, vec![key(egui::Key::D, egui::Modifiers::CTRL)]);

    // Claude Code's symbols: ⏵ ⏺ ✻ ⎿ and box drawing.
    typed(
        &mut h,
        vec![
            egui::Event::Text(
                "printf 'A\\342\\217\\265\\342\\217\\272\\342\\234\\273\\342\\216\\277\\342\\224\\200Z\\n'"
                    .to_string(),
            ),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "A\u{23f5}\u{23fa}\u{273b}\u{23bf}\u{2500}Z");

    // The mouse wheel scrolls back through the output.
    typed(
        &mut h,
        vec![
            egui::Event::Text("seq 1 200".to_string()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "\n200\n");
    let wheel = |lines: f32| egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, lines),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    let point = h.in_panel();
    h.renderer.move_pointer(point);
    // Ten notches, three lines each.
    typed(&mut h, vec![wheel(10.0)]);
    h.frames(5);
    let screen = h.app.assistant_terminal_text().unwrap();
    assert!(
        !screen.contains("\n200\n") && screen.contains("\n170\n"),
        "scrolled up 30 lines:\n{screen}"
    );
    // Typing returns to the bottom.
    typed(&mut h, vec![egui::Event::Text(" ".to_string())]);
    h.frames(5);
    assert!(h.app.assistant_terminal_text().unwrap().contains("\n200\n"));
    typed(
        &mut h,
        vec![key(egui::Key::Backspace, egui::Modifiers::NONE)],
    );

    // A program that asks for mouse reports (Claude Code's full-screen
    // view) gets the wheel as SGR mouse buttons 64 (up) and 65 (down).
    typed(
        &mut h,
        vec![
            egui::Event::Text(
                "clear; printf '\\033[?1000h\\033[?1006h'; echo mouse-$((2*3)); cat -v".to_string(),
            ),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    // Mouse reports are on once the marker after them is shown.
    wait_for(&mut h, "mouse-6");
    let point = h.in_panel();
    h.renderer.move_pointer(point);
    typed(&mut h, vec![wheel(1.0)]);
    typed(&mut h, vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    wait_for(&mut h, "^[[<64;");
    let screen = h.app.assistant_terminal_text().unwrap();
    // One notch, three lines (the line appears twice: as typed, and as
    // `cat` prints it).
    let line = screen.lines().find(|l| l.contains("^[[<64;")).unwrap();
    assert_eq!(line.matches("^[[<64;").count(), 3, "{screen}");
    typed(&mut h, vec![key(egui::Key::D, egui::Modifiers::CTRL)]);
    typed(
        &mut h,
        vec![
            egui::Event::Text("printf '\\033[?1000l\\033[?1006l'; seq 1 200".to_string()),
            key(egui::Key::Enter, egui::Modifiers::NONE),
        ],
    );
    wait_for(&mut h, "\n200\n");
    let point = h.in_panel();
    h.renderer.move_pointer(point);
    typed(&mut h, vec![wheel(10.0)]);
    h.frames(3);

    if let Ok(directory) = std::env::var("STAMP_SCREENSHOTS") {
        let app = &mut h.app;
        let image = h.renderer.render(|ui| app.draw(ui));
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            PathBuf::from(directory).join("terminal.png"),
            image.to_png(),
        )
        .unwrap();
    }
}

/// Not a test: runs the real Claude Code in the panel against the
/// Enterotypes example, asks it `STAMP_CLAUDE_PROMPT`, and keeps
/// screenshots in `STAMP_SCREENSHOTS`. Needs Claude Code installed and
/// signed in; uses the signed-in account. Run with `--ignored --nocapture`.
#[cfg(unix)]
#[test]
#[ignore]
fn claude_code_in_the_panel() {
    use eframe::egui;

    let folder = PathBuf::from(std::env::var("STAMP_ASSISTANT_FOLDER").expect("a folder"));
    let prompt = std::env::var("STAMP_CLAUDE_PROMPT")
        .unwrap_or_else(|_| "What does the plot in STAMP show? One sentence.".to_string());
    let shots = std::env::var("STAMP_SCREENSHOTS").ok().map(PathBuf::from);
    // STAMP_CLAUDE_DATA=coal uses the coal seam gas data instead.
    let mut h = match std::env::var("STAMP_CLAUDE_DATA").as_deref() {
        Ok("coal") => Harness::coal(),
        _ => Harness::enterotypes(),
    };
    let ctx = h.renderer.ctx.clone();
    let server = stamp_gui::assistant::window::start_sharing(&mut h.app, &ctx).unwrap();
    let claude = stamp_gui::assistant::launch::find_claude().expect("Claude Code is installed");
    stamp_gui::assistant::launch::prepare(&folder, &server.url(), server.token(), &claude).unwrap();
    let (mut program, mut args) = stamp_gui::assistant::launch::claude_command(&claude);
    // With STAMP_CLAUDE_LOG set, `script` records what passes each way.
    if let Ok(log) = std::env::var("STAMP_CLAUDE_LOG") {
        let command = format!("{program} {}", args.join(" "));
        args = ["-q", "-f", "-c", &command, &log]
            .iter()
            .map(|a| a.to_string())
            .collect();
        program = "script".to_string();
    }
    stamp_gui::assistant::window::run_in_panel(
        &mut h.app,
        &ctx,
        stamp_gui::assistant::launch::Agent::ClaudeCode,
        "Claude Code",
        &program,
        &args,
        &folder,
    )
    .unwrap();
    let shoot = |h: &mut Harness, name: &str| {
        if let Some(directory) = &shots {
            let app = &mut h.app;
            let image = h.renderer.render(|ui| app.draw(ui));
            std::fs::create_dir_all(directory).unwrap();
            std::fs::write(directory.join(format!("{name}.png")), image.to_png()).unwrap();
        }
    };
    let run_for = |h: &mut Harness, seconds: u64, until: &dyn Fn(&str) -> bool| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        while std::time::Instant::now() < end {
            h.frames(1);
            if until(&h.app.assistant_terminal_text().unwrap_or_default()) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        false
    };
    let enter = egui::Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    // The panel is drawn before it can be clicked.
    h.frames(3);
    let point = h.in_panel();
    let app = &mut h.app;
    h.renderer.click(point, |ui| app.draw(ui));
    assert!(h.app.assistant_terminal_has_focus());
    // Claude Code's first question in a new folder is whether to trust it;
    // the user answers it (Down, then Enter, for "Yes").
    let ready = |text: &str| text.contains("trust this folder") || text.contains("for shortcuts");
    run_for(&mut h, 30, &ready);
    shoot(&mut h, "claude-start");
    if h.app
        .assistant_terminal_text()
        .unwrap_or_default()
        .contains("trust this folder")
    {
        let down = egui::Event::Key {
            key: egui::Key::ArrowDown,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        // As a person would, read the question before answering it:
        // Claude Code may not take keys the moment it first draws.
        run_for(&mut h, 2, &|_| false);
        let app = &mut h.app;
        h.renderer.send_events(vec![down], |ui| app.draw(ui));
        run_for(&mut h, 1, &|_| false);
        let app = &mut h.app;
        h.renderer
            .send_events(vec![enter.clone()], |ui| app.draw(ui));
        run_for(&mut h, 30, &|text| text.contains("for shortcuts"));
    }
    run_for(&mut h, 5, &|_| false);
    shoot(&mut h, "claude-ready");
    let app = &mut h.app;
    h.renderer
        .send_events(vec![egui::Event::Text(prompt)], |ui| app.draw(ui));
    let app = &mut h.app;
    h.renderer.send_events(vec![enter], |ui| app.draw(ui));
    // The answer is in once Claude Code has used a STAMP tool and is idle
    // again.
    let wait: u64 = std::env::var("STAMP_CLAUDE_WAIT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    run_for(&mut h, wait, &|_| false);
    shoot(&mut h, "claude-answer");
    let before = h.app.assistant_terminal_text().unwrap_or_default();
    println!("{before}");
    // The mouse wheel over the panel scrolls what Claude Code shows.
    let point = h.in_panel();
    h.renderer.move_pointer(point);
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, 5.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    };
    let app = &mut h.app;
    h.renderer.send_events(vec![wheel], |ui| app.draw(ui));
    run_for(&mut h, 2, &|_| false);
    shoot(&mut h, "claude-scrolled");
    let after = h.app.assistant_terminal_text().unwrap_or_default();
    println!("wheel changed the screen: {}", before != after);
    for entry in h.app.assistant_log() {
        println!("tool: {} {}", entry.tool, entry.args);
    }
}

/// Not a test: runs the real OpenCode in the assistant panel against the
/// Enterotypes example, as Assistant > Open OpenCode does, and checks that
/// it connects to STAMP's server and lists its tools. With
/// `STAMP_OPENCODE_PROMPT` set (and OpenCode signed in to a provider), it
/// also asks that and prints the tools used. Screenshots go to
/// `STAMP_SCREENSHOTS`. OpenCode is the one installed, or
/// `STAMP_OPENCODE`; set `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and
/// `XDG_STATE_HOME` to keep it away from the user's own settings. Run with
/// `--ignored --nocapture`.
#[cfg(unix)]
#[test]
#[ignore]
fn opencode_in_the_panel() {
    use stamp_gui::assistant::launch::Agent;
    let opencode = std::env::var("STAMP_OPENCODE")
        .map(PathBuf::from)
        .ok()
        .or_else(|| Agent::OpenCode.find())
        .expect("OpenCode is installed");
    println!(
        "OpenCode {:?}",
        stamp_gui::assistant::launch::opencode_major(&opencode)
    );
    agent_in_the_panel(
        Agent::OpenCode,
        &opencode,
        std::env::var("STAMP_OPENCODE_PROMPT").ok(),
    );
}

/// Not a test: runs the real Antigravity CLI in the assistant panel, as
/// Assistant > Open Google Antigravity does, like [`opencode_in_the_panel`].
/// `agy` is the one installed, or `STAMP_ANTIGRAVITY`; the prompt is
/// `STAMP_ANTIGRAVITY_PROMPT`. Antigravity keeps its settings in
/// `~/.gemini`, so set `HOME` to keep it away from the user's own (it then
/// needs signing in there, or `GEMINI_API_KEY` and `"modelProvider":
/// "gemini"` in its `settings.json`). It connects to its MCP servers only
/// when it first needs them, so without a prompt set `STAMP_ASSISTANT_KEYS`
/// to `/mcp,Enter`, after its first-run screens (`Enter,Down,Right,Enter,Enter`
/// takes the default colors, accepts the terms with the usage statistics
/// left off, and trusts the folder). Run with `--ignored --nocapture`.
#[cfg(unix)]
#[test]
#[ignore]
fn antigravity_in_the_panel() {
    use stamp_gui::assistant::launch::Agent;
    let agy = std::env::var("STAMP_ANTIGRAVITY")
        .map(PathBuf::from)
        .ok()
        .or_else(|| Agent::Antigravity.find())
        .expect("the Antigravity CLI is installed");
    agent_in_the_panel(
        Agent::Antigravity,
        &agy,
        std::env::var("STAMP_ANTIGRAVITY_PROMPT").ok(),
    );
}

/// Run `agent`, installed at `program`, in the assistant panel against the
/// Enterotypes example, in `STAMP_ASSISTANT_FOLDER`; check that it
/// connects to STAMP, and ask it `prompt` if given. Keys listed in
/// `STAMP_ASSISTANT_KEYS` (Enter, Down, Up, Esc, or text, separated by
/// commas) are typed once the program has started, for its first-run
/// questions.
#[cfg(unix)]
fn agent_in_the_panel(
    agent: stamp_gui::assistant::launch::Agent,
    program: &std::path::Path,
    prompt: Option<String>,
) {
    use eframe::egui;

    let name = agent.name();
    let tag = name.to_lowercase().replace(' ', "-");
    let folder = PathBuf::from(std::env::var("STAMP_ASSISTANT_FOLDER").expect("a folder"));
    let shots = std::env::var("STAMP_SCREENSHOTS").ok().map(PathBuf::from);
    let mut h = Harness::enterotypes();
    let ctx = h.renderer.ctx.clone();
    let server = stamp_gui::assistant::window::start_sharing(&mut h.app, &ctx).unwrap();
    println!("{name} at {}", program.display());
    agent
        .prepare(&folder, &server.url(), server.token(), program)
        .unwrap();
    let (command, args) = agent.command(program);
    println!("{command} {}", args.join(" "));
    stamp_gui::assistant::window::run_in_panel(
        &mut h.app, &ctx, agent, name, &command, &args, &folder,
    )
    .unwrap();
    let shoot = |h: &mut Harness, name: &str| {
        if let Some(directory) = &shots {
            let app = &mut h.app;
            let image = h.renderer.render(|ui| app.draw(ui));
            std::fs::create_dir_all(directory).unwrap();
            std::fs::write(directory.join(format!("{name}.png")), image.to_png()).unwrap();
        }
    };
    let run_for = |h: &mut Harness, seconds: u64, until: &dyn Fn(&Harness) -> bool| {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        while std::time::Instant::now() < end {
            h.frames(1);
            if until(h) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        false
    };
    let key = |key: egui::Key| egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    h.frames(3);
    let point = h.in_panel();
    let app = &mut h.app;
    h.renderer.click(point, |ui| app.draw(ui));
    if let Ok(keys) = std::env::var("STAMP_ASSISTANT_KEYS") {
        run_for(&mut h, 10, &|_| false);
        shoot(&mut h, &format!("{tag}-first-run"));
        println!("{}", h.app.assistant_terminal_text().unwrap_or_default());
        for typed in keys.split(',') {
            let event = match typed {
                "Enter" => key(egui::Key::Enter),
                "Down" => key(egui::Key::ArrowDown),
                "Up" => key(egui::Key::ArrowUp),
                "Esc" => key(egui::Key::Escape),
                "Tab" => key(egui::Key::Tab),
                "Right" => key(egui::Key::ArrowRight),
                "Space" => key(egui::Key::Space),
                text => egui::Event::Text(text.to_string()),
            };
            let app = &mut h.app;
            h.renderer.send_events(vec![event], |ui| app.draw(ui));
            run_for(&mut h, 3, &|_| false);
            let screen = h.app.assistant_terminal_text().unwrap_or_default();
            let lines: Vec<&str> = screen.lines().filter(|l| !l.trim().is_empty()).collect();
            println!(
                "--- after {typed}:\n{}",
                lines[lines.len().saturating_sub(12)..].join("\n")
            );
        }
    }
    let connected = run_for(&mut h, 60, &|h| h.app.assistant_connections() > 0);
    run_for(&mut h, 5, &|_| false);
    shoot(&mut h, &format!("{tag}-start"));
    println!("{}", h.app.assistant_terminal_text().unwrap_or_default());
    assert!(connected, "{name} did not connect to STAMP");
    assert_eq!(h.app.assistant_program(), name);
    let Some(prompt) = prompt else {
        return;
    };
    let app = &mut h.app;
    h.renderer
        .send_events(vec![egui::Event::Text(prompt)], |ui| app.draw(ui));
    run_for(&mut h, 1, &|_| false);
    let app = &mut h.app;
    h.renderer
        .send_events(vec![key(egui::Key::Enter)], |ui| app.draw(ui));
    let wait: u64 = std::env::var("STAMP_CLAUDE_WAIT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(120);
    run_for(&mut h, wait, &|_| false);
    shoot(&mut h, &format!("{tag}-answer"));
    println!("{}", h.app.assistant_terminal_text().unwrap_or_default());
    for entry in h.app.assistant_log() {
        println!("tool: {} {}", entry.tool, entry.args);
    }
}

/// The full path of an example file, as the assistant would give it.
fn example_path(relative: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(relative)
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn load_data_opens_files_by_path() {
    let mut h = Harness::enterotypes();
    h.call("set_plot_fonts", json!({"axis_labels": 12}));
    assert!(h.app.can_undo_assistant_change());
    let coal = example_path("CoalSeamGas/coal.spf.gz");
    let coal_metadata = example_path("CoalSeamGas/coal.metadata.tsv");

    // Mistakes change nothing.
    let folder = example_path("CoalSeamGas");
    for (args, expected) in [
        (json!({}), "Give 'profile', 'metadata' or both"),
        (json!({"profile": coal, "color": "red"}), "no setting color"),
        (json!({"profile": "coal.spf"}), "not a full path"),
        (
            json!({"profile": format!("{folder}/missing.spf")}),
            "Could not read",
        ),
        (json!({"profile": folder}), "is a folder"),
        (json!({"profile": coal_metadata.clone()}), "Could not load"),
        (json!({"metadata": coal_metadata.clone()}), "Could not load"),
        (json!({"profile": [coal, coal_metadata]}), "Several files"),
        (
            json!({"metadata": coal_metadata, "mothur_groups": coal}),
            "go with 'profile'",
        ),
    ] {
        let outcome = h.call("load_data", args.clone());
        assert!(outcome.is_error, "{args}: {}", text(&outcome));
        assert!(
            text(&outcome).contains(expected),
            "{args}: {}",
            text(&outcome)
        );
        if expected.starts_with("Could")
            || expected.contains("full path")
            || expected.contains("folder")
        {
            assert!(
                text(&outcome).contains("Nothing was changed"),
                "{args}: {}",
                text(&outcome)
            );
        }
        assert_eq!(h.app.session.profile_name, "Enterotypes.profile.spf");
        assert_eq!(h.app.session.metadata_name, "Enterotypes.metadata.tsv");
        assert!(h.app.pending_profile().is_none());
    }
    // A device, which would be read without end, is not read at all.
    #[cfg(unix)]
    for device in ["/dev/zero", "/dev/null"] {
        for args in [json!({"profile": device}), json!({"metadata": device})] {
            let outcome = h.call("load_data", args.clone());
            assert!(
                outcome.is_error && text(&outcome).contains("is not a file"),
                "{args}: {}",
                text(&outcome)
            );
        }
    }
    assert!(h.app.can_undo_assistant_change());

    // A profile and its metadata together.
    let outcome = h.call(
        "load_data",
        json!({"profile": coal, "metadata": coal_metadata}),
    );
    let answer = text(&outcome);
    assert!(!outcome.is_error, "{answer}");
    assert!(
        answer.contains("Loaded the profile coal.spf.gz"),
        "{answer}"
    );
    assert!(
        answer.contains("Loaded the metadata coal.metadata.tsv"),
        "{answer}"
    );
    assert!(answer.contains("no longer be undone"), "{answer}");
    assert!(
        answer.contains("Now showing: Multiple groups analysis, Composition bar plot"),
        "{answer}"
    );
    assert_eq!(h.app.session.profile_name, "coal.spf.gz");
    assert_eq!(h.app.session.metadata_name, "coal.metadata.tsv");
    assert!(!h.app.can_undo_assistant_change());
    assert!(h.app.is_settled());

    // A profile alone, then its metadata, "~/" being the home folder.
    let outcome = h.call(
        "load_data",
        json!({"profile": example_path("EnterotypesArumugam/Enterotypes.profile.spf")}),
    );
    let answer = text(&outcome);
    assert!(!outcome.is_error, "{answer}");
    assert!(answer.contains("No metadata is loaded"), "{answer}");
    assert!(h.app.session.metadata.is_none());
    assert_eq!(h.app.mode, Mode::TwoSamples);
    let outcome = h.call(
        "load_data",
        json!({"metadata": example_path("EnterotypesArumugam/Enterotypes.metadata.tsv")}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.metadata_name, "Enterotypes.metadata.tsv");
    assert_eq!(h.app.mode, Mode::MultipleGroups);
    let outcome = h.call("load_data", json!({"metadata": "~/no-such-stamp-file.tsv"}));
    assert!(text(&outcome).contains("Could not read ~/no-such-stamp-file.tsv"));

    // A profile that loads with metadata that does not fit it.
    let outcome = h.call(
        "load_data",
        json!({"profile": [coal], "metadata": example_path("EnterotypesArumugam/Enterotypes.metadata.tsv")}),
    );
    let answer = text(&outcome);
    assert!(!outcome.is_error, "{answer}");
    assert!(answer.contains("could not be used"), "{answer}");
    assert_eq!(h.app.session.profile_name, "coal.spf.gz");
    assert!(h.app.session.metadata.is_none());

    // A BIOM table, with and without the field that gives its hierarchy.
    let biom = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../stamp-core/tests/data/otu_table_v2.biom")
        .canonicalize()
        .unwrap();
    let outcome = h.call("load_data", json!({"profile": biom}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.profile_name, "otu_table_v2.biom");
    assert_eq!(
        h.app
            .session
            .tree
            .as_ref()
            .unwrap()
            .hierarchy_headings()
            .len(),
        4
    );
    assert!(h.app.pending_profile().is_none());
    let outcome = h.call(
        "load_data",
        json!({"profile": biom, "biom_metadata_field": null}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(
        text(&outcome).contains("hierarchy: Observation Ids."),
        "{}",
        text(&outcome)
    );

    // A mothur taxonomy file needs its groups file.
    let directory = std::env::temp_dir().join(format!("stamp-load-data-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let taxonomy = directory.join("otus.taxonomy");
    std::fs::write(&taxonomy, "Otu1\tBacteria;Firmicutes;\n").unwrap();
    let outcome = h.call("load_data", json!({"profile": taxonomy.to_string_lossy()}));
    assert!(outcome.is_error);
    assert!(
        text(&outcome).contains("mothur_groups"),
        "{}",
        text(&outcome)
    );
    assert!(h.app.pending_profile().is_none());
    assert_eq!(h.app.session.profile_name, "otu_table_v2.biom");
    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn load_data_needs_a_profile_for_metadata() {
    let renderer = Renderer::new(1280.0, 800.0, 1.0);
    let app = StampApp::new(&renderer.ctx);
    let mut h = Harness { renderer, app };
    let outcome = h.call(
        "load_data",
        json!({"metadata": example_path("CoalSeamGas/coal.metadata.tsv")}),
    );
    assert!(outcome.is_error);
    assert!(text(&outcome).contains("No profile is loaded"));
    let outcome = h.call(
        "load_data",
        json!({"profile": example_path("CoalSeamGas/coal.spf.gz")}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.profile_name, "coal.spf.gz");
}

/// A test named with a design it does not suit is refused, as the window
/// does not offer it, and a change of design that replaces the test says
/// so (it used to answer "Done." and replace the test on the next frame).
#[test]
fn set_analysis_reports_a_test_replaced_by_the_design() {
    use stamp_core::stats::two_group::GroupTest;
    let mut h = Harness::enterotypes();
    assert_eq!(h.app.session.groups.analysis.test, GroupTest::Welch);

    // Pairing the samples replaces Welch's t-test by the paired t-test.
    let outcome = h.call("set_analysis", json!({"pair_field": "Nationality"}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(
        text(&outcome)
            .contains("The test was Welch's t-test; to suit the design it is now Paired t-test."),
        "{}",
        text(&outcome)
    );
    assert_eq!(h.app.session.groups.analysis.test, GroupTest::PairedT);

    // Tests that do not suit the design are refused, and change nothing.
    for (args, expected) in [
        (json!({"test": "Welch's t-test"}), "does not apply"),
        (
            json!({"pair_field": null, "test": "Wilcoxon signed-rank test"}),
            "compares samples in pairs",
        ),
        (
            json!({"pair_field": null, "adjust_for": ["Gender"], "test": "Welch's t-test"}),
            "cannot be adjusted",
        ),
    ] {
        let outcome = h.call("set_analysis", args.clone());
        assert!(outcome.is_error, "{args}: {}", text(&outcome));
        assert!(
            text(&outcome).contains(expected),
            "{args}: {}",
            text(&outcome)
        );
        assert_eq!(h.app.session.groups.analysis.test, GroupTest::PairedT);
        assert_eq!(
            h.app.session.groups.pair_field.as_deref(),
            Some("Nationality")
        );
    }

    // A test that suits the design is set as named, with a plain answer.
    let outcome = h.call(
        "set_analysis",
        json!({"pair_field": null, "test": "Welch's t-test"}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(text(&outcome).starts_with("Done.\n"), "{}", text(&outcome));
    assert_eq!(h.app.session.groups.analysis.test, GroupTest::Welch);
    h.frames(2);
    assert_eq!(h.app.session.groups.analysis.test, GroupTest::Welch);

    // Adjusting replaces Welch's t-test by the one that can be adjusted.
    let outcome = h.call("set_analysis", json!({"adjust_for": ["Gender"]}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(
        text(&outcome).contains("it is now t-test (equal variance)"),
        "{}",
        text(&outcome)
    );
    assert_eq!(h.app.session.groups.analysis.test, GroupTest::TTest);
}

#[test]
fn metadata_fields_are_added_for_the_session_and_undone() {
    let mut h = Harness::enterotypes();
    let original: Vec<String> = h.app.session.metadata.as_ref().unwrap().fields().to_vec();
    let samples: Vec<String> = h.app.session.metadata.as_ref().unwrap().samples().to_vec();
    let fields = |h: &Harness| h.app.session.metadata.as_ref().unwrap().fields().to_vec();

    // Mistakes change nothing.
    for (args, expected) in [
        (json!({"values": {}}), "needs 'field'"),
        (json!({"field": "Diet"}), "Give the values"),
        (
            json!({"field": "Diet", "values": {}, "groups": {}}),
            "not both",
        ),
        (
            json!({"field": original[0], "values": {samples[0].clone(): "x"}}),
            "already a metadata field",
        ),
        (
            json!({"field": "Diet", "values": {"Martian": "meat"}}),
            "No sample of the metadata is named Martian",
        ),
        (
            json!({"field": "Diet", "groups": {"Meat": [samples[0]], "Plant": [samples[0]]}}),
            "listed under both",
        ),
        (
            json!({"field": "Diet", "values": {samples[0].clone(): "a\tb"}}),
            "tab",
        ),
    ] {
        let outcome = h.call("add_metadata_field", args.clone());
        assert!(outcome.is_error, "{args}: {}", text(&outcome));
        assert!(
            text(&outcome).contains(expected),
            "{args}: {}",
            text(&outcome)
        );
    }
    assert_eq!(fields(&h), original);
    assert!(!h.app.can_undo_assistant_change());

    // A grouping given as groups, the other samples taking the default.
    let outcome = h.call(
        "add_metadata_field",
        json!({"field": "Diet", "default": "Unknown", "groups": {
            "Meat": [samples[0], samples[1], samples[2]],
            "Plant": [samples[3], samples[4]]
        }}),
    );
    let answer = text(&outcome);
    assert!(!outcome.is_error, "{answer}");
    assert!(answer.contains("Added the metadata field Diet"), "{answer}");
    assert!(answer.contains("Meat (3)"), "{answer}");
    assert!(answer.contains("Ask the user whether"), "{answer}");
    assert!(answer.contains("save_metadata_file"), "{answer}");
    assert_eq!(fields(&h).last().map(String::as_str), Some("Diet"));
    let metadata = h.app.session.metadata.as_ref().unwrap();
    assert_eq!(metadata.value(&samples[3], "Diet"), Some("Plant"));
    assert_eq!(metadata.value(&samples[9], "Diet"), Some("Unknown"));
    let session = text(&h.call("get_session", json!({})));
    assert!(
        session.contains("Fields added in this session, in no metadata file (save_metadata_file writes one with them): Diet"),
        "{session}"
    );

    // It is used like any field.
    let outcome = h.call("set_analysis", json!({"group_field": "Diet"}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.group_field.as_deref(), Some("Diet"));
    let groups: Vec<String> = h
        .app
        .session
        .grouping()
        .unwrap()
        .names()
        .map(str::to_string)
        .collect();
    assert_eq!(groups, ["Meat", "Plant", "Unknown"]);

    // Numbers, given sample by sample; samples left out have no value.
    let outcome = h.call(
        "add_metadata_field",
        json!({"field": "Score", "values": {
            samples[0].clone(): 1.5, samples[1].clone(): 2, samples[2].clone(): "3", samples[3].clone(): null
        }}),
    );
    let answer = text(&outcome);
    assert!(
        answer.contains("3 of the 39 samples have a value"),
        "{answer}"
    );
    assert!(answer.contains("It holds numbers"), "{answer}");
    assert!(h
        .app
        .session
        .numeric_fields()
        .contains(&"Score".to_string()));

    // Undone one change at a time: the fields go, and the group field
    // comes back.
    h.app.undo_assistant_change();
    h.settle();
    assert!(!fields(&h).contains(&"Score".to_string()));
    assert!(!h
        .app
        .session
        .numeric_fields()
        .contains(&"Score".to_string()));
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(
        h.app.session.group_field.as_deref(),
        Some(original[0].as_str())
    );
    h.app.undo_assistant_change();
    h.settle();
    assert_eq!(fields(&h), original);
    assert_eq!(h.app.session.added_fields, Default::default());
}

#[test]
fn metadata_is_made_for_a_field_when_none_is_loaded() {
    let renderer = Renderer::new(1280.0, 800.0, 1.0);
    let mut app = StampApp::new(&renderer.ctx);
    app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    let mut h = Harness { renderer, app };
    h.settle();
    let samples: Vec<String> = h.app.session.tree.as_ref().unwrap().sample_names().to_vec();
    let outcome = h.call(
        "add_metadata_field",
        json!({"field": "Batch", "default": "B", "groups": {"A": samples[..20]}}),
    );
    let answer = text(&outcome);
    assert!(!outcome.is_error, "{answer}");
    assert!(answer.contains("STAMP made metadata"), "{answer}");
    assert_eq!(
        h.app.session.metadata_name,
        stamp_gui::session::MADE_METADATA
    );
    assert_eq!(h.app.session.group_field.as_deref(), Some("Batch"));
    assert_eq!(
        h.app.session.metadata.as_ref().unwrap().samples().len(),
        samples.len()
    );
    h.settle();
    h.screenshot_to("metadata_made_for_a_field");

    // It can be written as a metadata file, which loads like any other.
    let directory =
        std::env::temp_dir().join(format!("stamp-metadata-field-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let file = directory.join("batches.tsv");
    let path = file.to_string_lossy().into_owned();
    let outcome = h.call("save_metadata_file", json!({"path": path}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert!(
        text(&outcome).contains("fields Batch"),
        "{}",
        text(&outcome)
    );
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.starts_with("Sample Id\tBatch\n"), "{written}");
    assert_eq!(written.lines().count(), samples.len() + 1);
    for (args, expected) in [
        (json!({"path": path}), "exists already"),
        (json!({"path": "batches.tsv"}), "not a full path"),
        (json!({"path": directory.to_string_lossy()}), "is a folder"),
    ] {
        let outcome = h.call("save_metadata_file", args.clone());
        assert!(outcome.is_error, "{args}");
        assert!(
            text(&outcome).contains(expected),
            "{args}: {}",
            text(&outcome)
        );
    }
    let outcome = h.call(
        "save_metadata_file",
        json!({"path": path, "overwrite": true}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));

    // Undone: no metadata again.
    h.app.undo_assistant_change();
    h.settle();
    assert!(h.app.session.metadata.is_none());
    assert!(h.app.session.group_field.is_none());
    assert_eq!(h.app.session.metadata_name, "");

    let outcome = h.call("load_data", json!({"metadata": path}));
    assert!(!outcome.is_error, "{}", text(&outcome));
    assert_eq!(h.app.session.metadata_name, "batches.tsv");
    assert_eq!(h.app.session.added_fields, Default::default());
    std::fs::remove_dir_all(&directory).ok();
}

#[test]
fn edit_undo_and_redo_take_away_and_bring_back_an_added_field() {
    let renderer = Renderer::new(1280.0, 800.0, 1.0);
    let mut app = StampApp::new(&renderer.ctx);
    app.load_profile(
        "Enterotypes.profile.spf",
        &example("EnterotypesArumugam/Enterotypes.profile.spf"),
    );
    let mut h = Harness { renderer, app };
    // More than the time within which changes count as one step.
    let wait = |h: &mut Harness| {
        h.frames(60);
        h.settle();
    };
    wait(&mut h);
    let samples: Vec<String> = h.app.session.tree.as_ref().unwrap().sample_names().to_vec();
    let outcome = h.call(
        "add_metadata_field",
        json!({"field": "Batch", "default": "B", "groups": {"A": samples[..20]}}),
    );
    assert!(!outcome.is_error, "{}", text(&outcome));
    wait(&mut h);
    assert!(h.app.undo());
    wait(&mut h);
    assert!(h.app.session.metadata.is_none());
    assert!(h.app.redo());
    wait(&mut h);
    let metadata = h.app.session.metadata.as_ref().expect("made again");
    assert_eq!(metadata.fields(), ["Batch"]);
    assert_eq!(metadata.value(&samples[25], "Batch"), Some("B"));
    assert_eq!(h.app.session.group_field.as_deref(), Some("Batch"));
    assert_eq!(
        h.app.session.metadata_name,
        stamp_gui::session::MADE_METADATA
    );
}
