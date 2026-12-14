use super::*;
use crate::figure::Shape;
use serde_json::json;

fn draw(spec: Value) -> Result<Built, String> {
    let profile = Table::from_json(
        json!([
            {"sample": "s1", "feature": "Bacteroides", "count": 40, "proportion": 40.0, "group": "Gut"},
            {"sample": "s1", "feature": "Prevotella", "count": 60, "proportion": 60.0, "group": "Gut"},
            {"sample": "s2", "feature": "Bacteroides", "count": 10, "proportion": 20.0, "group": "Gut"},
            {"sample": "s2", "feature": "Prevotella", "count": 40, "proportion": 80.0, "group": "Gut"},
            {"sample": "s3", "feature": "Bacteroides", "count": 5, "proportion": 25.0, "group": "Skin"},
            {"sample": "s3", "feature": "Prevotella", "count": 15, "proportion": 75.0, "group": "Skin"}
        ])
        .as_array()
        .unwrap(),
    )
    .unwrap();
    let samples = Table::from_json(
        json!([
            {"sample": "s1", "Site": "North"},
            {"sample": "s2", "Site": "South"},
            {"sample": "s3", "Site": "South"}
        ])
        .as_array()
        .unwrap(),
    )
    .unwrap();
    let tables = HashMap::from([
        ("profile".to_string(), Arc::new(profile)),
        ("samples".to_string(), Arc::new(samples)),
    ]);
    let colors = HashMap::from([
        ("Gut".to_string(), Color::rgb(1, 2, 3)),
        ("Skin".to_string(), Color::rgb(4, 5, 6)),
    ]);
    plot(&spec, &tables, &colors)
}

fn texts(figure: &Figure) -> Vec<String> {
    figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn rects(figure: &Figure) -> Vec<(f64, f64, f64, f64, Option<Color>)> {
    figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect {
                x,
                y,
                width,
                height,
                fill,
                ..
            } => Some((*x, *y, *width, *height, *fill)),
            _ => None,
        })
        .collect()
}

fn values() -> Value {
    json!({"values": [
        {"taxon": "A", "abundance": 3, "site": "x"},
        {"taxon": "B", "abundance": 7, "site": "x"},
        {"taxon": "C", "abundance": 5, "site": "y"}
    ]})
}

#[test]
fn a_bar_chart_has_bars_axes_and_tooltips() {
    let built = draw(json!({
        "title": "Abundance",
        "data": values(),
        "mark": "bar",
        "encoding": {
            "x": {"field": "taxon", "type": "nominal"},
            "y": {"field": "abundance", "type": "quantitative"}
        }
    }))
    .unwrap();
    let f = &built.figure;
    let bars: Vec<_> = rects(f)
        .into_iter()
        .filter(|r| r.4 == Some(DEFAULT_COLOR))
        .collect();
    assert_eq!(bars.len(), 3);
    // B (7) is taller than C (5), which is taller than A (3); all stand on
    // the same base.
    assert!(bars[1].3 > bars[2].3 && bars[2].3 > bars[0].3);
    assert!((bars[0].1 + bars[0].3 - (bars[1].1 + bars[1].3)).abs() < 1e-9);
    let t = texts(f);
    for label in ["Abundance", "A", "B", "C", "taxon", "abundance", "0", "7"] {
        assert!(t.contains(&label.to_string()), "{label} missing from {t:?}");
    }
    assert_eq!(f.regions.len(), 3);
    assert!(f.regions[1].tooltip.contains("abundance: 7"));
    assert!(
        f.width > 180.0 && f.height > 200.0,
        "{} x {}",
        f.width,
        f.height
    );
    assert!(built.notes.is_empty(), "{:?}", built.notes);
}

#[test]
fn sorting_by_the_other_axis() {
    let built = draw(json!({
        "data": values(),
        "mark": "bar",
        "encoding": {
            "y": {"field": "taxon", "type": "nominal", "sort": "-x"},
            "x": {"field": "abundance", "type": "quantitative"}
        }
    }))
    .unwrap();
    // Horizontal bars, largest at the top.
    let bars: Vec<_> = rects(&built.figure)
        .into_iter()
        .filter(|r| r.4 == Some(DEFAULT_COLOR))
        .collect();
    let b = bars
        .iter()
        .find(|r| (r.2 - bars.iter().map(|r| r.2).fold(0.0, f64::max)).abs() < 1e-9)
        .unwrap();
    assert!(bars.iter().all(|r| r.1 >= b.1));
}

#[test]
fn stacked_and_grouped_bars() {
    let stacked = draw(json!({
        "data": {"name": "profile"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "sample", "type": "nominal"},
            "y": {"field": "proportion", "type": "quantitative"},
            "color": {"field": "feature", "type": "nominal"}
        }
    }))
    .unwrap();
    let f = &stacked.figure;
    let bars: Vec<_> = rects(f)
        .into_iter()
        .filter(|r| r.4.is_some_and(|c| axes::GROUP_COLORS[..2].contains(&c)))
        .filter(|r| r.2 > 15.0)
        .collect();
    assert_eq!(bars.len(), 6, "{:?}", rects(f));
    // Each sample's two pieces together reach 100%: the same height.
    let total = |x: f64| {
        bars.iter()
            .filter(|r| (r.0 - x).abs() < 1e-6)
            .map(|r| r.3)
            .sum::<f64>()
    };
    assert!((total(bars[0].0) - total(bars[2].0)).abs() < 1e-6);
    assert!(texts(f).contains(&"Prevotella".to_string()));
    assert!(texts(f).contains(&"feature".to_string()));

    let grouped = draw(json!({
        "data": {"name": "profile"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "sample", "type": "nominal"},
            "xOffset": {"field": "feature"},
            "y": {"field": "count", "type": "quantitative"},
            "color": {"field": "feature", "type": "nominal"}
        }
    }))
    .unwrap();
    let bars: Vec<_> = rects(&grouped.figure)
        .into_iter()
        .filter(|r| r.4.is_some_and(|c| axes::GROUP_COLORS[..2].contains(&c)))
        .filter(|r| r.2 > 5.0 && (r.2 - 14.0).abs() > 0.01)
        .collect();
    assert_eq!(bars.len(), 6);
    // Side by side, not on top of each other.
    assert!(bars[0].0 != bars[1].0);
}

#[test]
fn group_colors_are_used_for_groups() {
    let built = draw(json!({
        "data": {"name": "profile"},
        "transform": [{"filter": "datum.feature == 'Prevotella'"}],
        "mark": "point",
        "encoding": {
            "x": {"field": "count", "type": "quantitative"},
            "y": {"field": "proportion", "type": "quantitative"},
            "color": {"field": "group", "type": "nominal"}
        }
    }))
    .unwrap();
    let strokes: Vec<Color> = built
        .figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Circle {
                stroke: Some(st),
                fill: None,
                ..
            } => Some(st.color),
            _ => None,
        })
        .collect();
    assert!(strokes.contains(&Color::rgb(1, 2, 3)) && strokes.contains(&Color::rgb(4, 5, 6)));
}

#[test]
fn aggregates_in_the_encoding_and_lookups() {
    let built = draw(json!({
        "data": {"name": "profile"},
        "transform": [{"lookup": "sample", "from": {"data": {"name": "samples"}, "key": "sample", "fields": ["Site"]}}],
        "mark": "bar",
        "encoding": {
            "x": {"field": "Site", "type": "nominal"},
            "y": {"aggregate": "mean", "field": "count", "type": "quantitative"}
        }
    }))
    .unwrap();
    let t = texts(&built.figure);
    assert!(t.contains(&"North".to_string()) && t.contains(&"South".to_string()));
    assert!(t.contains(&"Mean of count".to_string()));
    assert!(built
        .figure
        .regions
        .iter()
        .any(|r| r.tooltip.contains("Mean of count: 50")));
}

#[test]
fn layers_share_axes() {
    let built = draw(json!({
        "data": values(),
        "layer": [
            {"mark": "bar", "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}},
            {"mark": {"type": "text", "dy": -6}, "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}, "text": {"field": "abundance"}}},
            {"mark": {"type": "rule", "strokeDash": [4, 2], "color": "red"}, "encoding": {"y": {"datum": 4}}}
        ]
    }))
    .unwrap();
    let f = &built.figure;
    assert!(texts(f).contains(&"7".to_string()));
    let dashed = f.shapes.iter().any(|s| matches!(s, Shape::Line { stroke, .. } if stroke.dash == Some((4.0, 2.0)) && stroke.color == Color::rgb(255, 0, 0)));
    assert!(dashed);
}

#[test]
fn logarithmic_and_color_scales() {
    let built = draw(json!({
        "data": {"values": [{"a": 0.01, "b": 1, "v": 1}, {"a": 50, "b": 2, "v": 9}, {"a": 0, "b": 3, "v": 5}]},
        "mark": "circle",
        "encoding": {
            "x": {"field": "a", "type": "quantitative", "scale": {"type": "log"}},
            "y": {"field": "b", "type": "quantitative"},
            "color": {"field": "v", "type": "quantitative", "scale": {"scheme": "blues"}}
        }
    }))
    .unwrap();
    let t = texts(&built.figure);
    assert!(t.contains(&"0.01".to_string()) && t.contains(&"100".to_string()));
    assert!(built
        .notes
        .iter()
        .any(|n| n.contains("1 marks were left out")));
}

#[test]
fn missing_values_on_a_linear_scale_are_left_out() {
    let built = draw(json!({
        "data": {"values": [{"a": 1, "b": 1}, {"a": null, "b": 2}, {"b": 3}, {"a": 4, "b": 4}]},
        "mark": "circle",
        "encoding": {
            "x": {"field": "a", "type": "quantitative"},
            "y": {"field": "b", "type": "quantitative"}
        }
    }))
    .unwrap();
    let circles: Vec<(f64, f64)> = built
        .figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Circle { cx, cy, .. } => Some((*cx, *cy)),
            _ => None,
        })
        .collect();
    assert_eq!(circles.len(), 2);
    assert!(circles.iter().all(|(x, y)| x.is_finite() && y.is_finite()));
    assert!(built
        .notes
        .iter()
        .any(|n| n.contains("2 marks were left out")));
}

#[test]
fn histograms_lines_areas_and_heatmaps() {
    let hist = draw(json!({
        "data": {"name": "profile"},
        "mark": "bar",
        "encoding": {
            "x": {"field": "count", "bin": {"step": 20}},
            "y": {"aggregate": "count"}
        }
    }))
    .unwrap();
    assert!(texts(&hist.figure).contains(&"Count of Records".to_string()));
    // 5 to 60 in bins of 20: 0 to 20, 20 to 40 (empty) and 40 to 60 (with
    // the largest value).
    assert_eq!(
        rects(&hist.figure)
            .iter()
            .filter(|r| r.4 == Some(DEFAULT_COLOR))
            .count(),
        2
    );

    let line = draw(json!({
        "data": {"name": "profile"},
        "mark": {"type": "line", "point": true},
        "encoding": {
            "x": {"field": "sample"},
            "y": {"field": "count"},
            "color": {"field": "feature"}
        }
    }))
    .unwrap();
    let lines = line
        .figure
        .shapes
        .iter()
        .filter(|s| matches!(s, Shape::Line { points, .. } if points.len() == 3))
        .count();
    assert_eq!(lines, 2);

    let area = draw(json!({
        "data": {"name": "profile"},
        "mark": "area",
        "encoding": {
            "x": {"field": "sample"},
            "y": {"field": "proportion", "stack": "normalize"},
            "color": {"field": "feature"}
        }
    }))
    .unwrap();
    assert_eq!(
        area.figure
            .shapes
            .iter()
            .filter(|s| matches!(s, Shape::Area { .. }))
            .count(),
        2
    );

    let heat = draw(json!({
        "data": {"name": "profile"},
        "mark": "rect",
        "encoding": {
            "x": {"field": "sample"},
            "y": {"field": "feature"},
            "color": {"field": "proportion", "type": "quantitative"}
        }
    }))
    .unwrap();
    assert!(rects(&heat.figure).len() >= 6);
    assert!(heat
        .figure
        .regions
        .iter()
        .any(|r| r.item == "Prevotella" && r.tooltip.contains("proportion: 80")));
}

#[test]
fn box_plots_and_error_bars() {
    let boxes = draw(json!({
        "data": {"name": "profile"},
        "mark": "boxplot",
        "encoding": {
            "x": {"field": "feature"},
            "y": {"field": "proportion"},
            "color": {"field": "feature"}
        }
    }))
    .unwrap();
    let tips: Vec<&str> = boxes
        .figure
        .regions
        .iter()
        .map(|r| r.tooltip.as_str())
        .collect();
    assert!(
        tips.iter()
            .any(|t| t.contains("median: 75") && t.contains("samples: 3")),
        "{tips:?}"
    );

    let bars = draw(json!({
        "data": {"name": "profile"},
        "layer": [
            {"mark": "bar", "encoding": {"x": {"field": "feature"}, "y": {"aggregate": "mean", "field": "proportion"}}},
            {"mark": {"type": "errorbar", "extent": "stdev", "ticks": true}, "encoding": {"x": {"field": "feature"}, "y": {"field": "proportion"}}}
        ]
    }))
    .unwrap();
    assert!(bars
        .figure
        .regions
        .iter()
        .any(|r| r.tooltip.contains("mean ± standard deviation")));
}

#[test]
fn mistakes_are_explained() {
    let error = |spec: Value| draw(spec).err().unwrap();
    assert!(error(json!({"data": values(), "mark": "arc"})).contains("stacked bar"));
    assert!(error(json!({"data": values(), "facet": {}, "mark": "bar"})).contains("single panel"));
    assert!(error(json!({"data": {"name": "otu"}, "mark": "bar"}))
        .contains("available: profile, samples"));
    assert!(
        error(json!({"data": values(), "mark": "bar", "encoding": {"x": {"field": "nope"}}}))
            .contains("no field 'nope'")
    );
    assert!(error(json!({"data": {"url": "x.csv"}, "mark": "bar"})).contains("URL"));
    assert!(error(json!({"mark": "bar"})).contains("needs data"));
    assert!(error(json!({"data": values(), "layer": [{"mark": "bar", "transform": [{"filter": "taxon == 1"}]}]}))
        .starts_with("transform 1"));
    let noted = draw(json!({"data": values(), "mark": {"type": "bar", "wobble": 3}, "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}})).unwrap();
    assert!(noted.notes.iter().any(|n| n.contains("wobble")));
}

#[test]
fn a_square_root_scale_of_zeros_still_places_the_marks() {
    let built = draw(json!({
        "data": {"values": [{"t": "A", "v": 0}, {"t": "B", "v": 0}, {"t": "C", "v": -2}]},
        "mark": "point",
        "encoding": {
            "x": {"field": "t", "type": "nominal"},
            "y": {"field": "v", "type": "quantitative", "scale": {"type": "sqrt"}}
        }
    }))
    .unwrap();
    // The two zeros are drawn (the negative value has no square root).
    assert_eq!(built.figure.regions.len(), 2);
    // The axis starts at zero, and has no ticks below it.
    let t = texts(&built.figure);
    assert!(t.iter().any(|t| t.starts_with('0')), "{t:?}");
    assert!(!t.iter().any(|t| t.starts_with('\u{2212}')), "{t:?}");
}

#[test]
fn a_color_scale_of_one_value_has_one_tick() {
    let colored = |data: Value, scale: Value| {
        draw(json!({"data": data, "mark": "point", "encoding": {
            "x": {"field": "taxon"}, "y": {"field": "abundance", "type": "quantitative"},
            "color": {"field": "abundance", "type": "quantitative", "scale": scale}}}))
        .unwrap()
        .figure
    };
    let same = json!({"values": [{"taxon": "A", "abundance": 5}, {"taxon": "B", "abundance": 5}]});
    for figure in [
        colored(same, json!({})),
        colored(values(), json!({"domain": [5, 5]})),
    ] {
        let svg = crate::svg::to_svg(&figure);
        assert!(!svg.contains("NaN"), "{svg}");
        assert!(texts(&figure).iter().filter(|t| *t == "5").count() >= 1);
    }
    // A reversed domain is ticked too.
    let reversed = colored(values(), json!({"domain": [10, 0]}));
    assert!(texts(&reversed).contains(&"10".to_string()));
}

#[test]
fn names_of_data_used() {
    let spec = json!({
        "data": {"name": "profile"},
        "transform": [{"lookup": "sample", "from": {"data": {"name": "samples"}, "key": "sample"}}],
        "layer": [{"mark": "bar"}, {"data": {"name": "results"}, "mark": "point"}]
    });
    let mut names = data_names(&spec);
    names.sort();
    assert_eq!(names, ["profile", "results", "samples"]);
}

#[test]
fn colors_from_css() {
    assert_eq!(parse_color("#f00"), Some(Color::rgb(255, 0, 0)));
    assert_eq!(parse_color("steelblue"), Some(Color::rgb(70, 130, 180)));
    assert_eq!(parse_color("rgb(1, 2, 3)"), Some(Color::rgb(1, 2, 3)));
    assert_eq!(parse_color("nonsense"), None);
    // A character of more than one byte where a hex digit should be is no
    // color, not a panic.
    assert_eq!(parse_color("#abcde\u{e9}"), None);
    assert_eq!(parse_color("#\u{e9}a"), None);
}

/// Pictures of example plots, written to the folder named by
/// `STAMP_CUSTOM_PLOTS`, for looking at: `STAMP_CUSTOM_PLOTS=/some/dir
/// cargo test -p stamp-plot --release --lib custom::tests::gallery --
/// --ignored`.
#[test]
#[ignore]
fn gallery() {
    let Ok(dir) = std::env::var("STAMP_CUSTOM_PLOTS") else {
        return;
    };
    let examples = [
        (
            "bar",
            json!({"title": "Abundance", "data": values(), "mark": "bar",
            "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}}),
        ),
        (
            "stacked",
            json!({"data": {"name": "profile"}, "mark": "bar",
            "encoding": {"x": {"field": "sample"}, "y": {"field": "proportion", "title": "Proportion (%)"},
                         "color": {"field": "feature"}}}),
        ),
        (
            "grouped",
            json!({"data": {"name": "profile"}, "mark": "bar",
            "encoding": {"x": {"field": "sample"}, "xOffset": {"field": "feature"},
                         "y": {"field": "count"}, "color": {"field": "feature"}}}),
        ),
        (
            "scatter",
            json!({"data": {"name": "profile"}, "mark": "point",
            "encoding": {"x": {"field": "count"}, "y": {"field": "proportion"},
                         "color": {"field": "group"}, "shape": {"field": "feature"}}}),
        ),
        (
            "heatmap",
            json!({"data": {"name": "profile"}, "mark": "rect",
            "encoding": {"x": {"field": "sample"}, "y": {"field": "feature"},
                         "color": {"field": "proportion", "type": "quantitative"}}}),
        ),
        (
            "boxplot",
            json!({"data": {"name": "profile"}, "mark": "boxplot",
            "encoding": {"x": {"field": "feature"}, "y": {"field": "proportion"}, "color": {"field": "group"}, "xOffset": {"field": "group"}}}),
        ),
        (
            "layers",
            json!({"data": values(), "layer": [
            {"mark": "bar", "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}},
            {"mark": {"type": "text", "dy": -6}, "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}, "text": {"field": "abundance"}}},
            {"mark": {"type": "rule", "strokeDash": [4, 2], "color": "red"}, "encoding": {"y": {"datum": 4}}}]}),
        ),
        (
            "line",
            json!({"data": {"name": "profile"}, "mark": {"type": "line", "point": true},
            "encoding": {"x": {"field": "sample"}, "y": {"field": "count"}, "color": {"field": "feature"}}}),
        ),
        (
            "area",
            json!({"data": {"name": "profile"}, "mark": "area",
            "encoding": {"x": {"field": "sample"}, "y": {"field": "proportion", "stack": "normalize"}, "color": {"field": "feature"}}}),
        ),
        (
            "horizontal",
            json!({"data": {"name": "profile"}, "mark": "bar",
            "encoding": {"y": {"field": "sample", "sort": "-x"}, "x": {"aggregate": "sum", "field": "count"}, "color": {"field": "feature"}}}),
        ),
        (
            "histogram",
            json!({"data": {"name": "profile"}, "mark": "bar",
            "encoding": {"x": {"field": "count", "bin": {"step": 20}}, "y": {"aggregate": "count"}}}),
        ),
        (
            "errorbars",
            json!({"data": {"name": "profile"}, "layer": [
            {"mark": "bar", "encoding": {"x": {"field": "feature"}, "y": {"aggregate": "mean", "field": "proportion"}}},
            {"mark": {"type": "errorbar", "extent": "stdev", "ticks": true}, "encoding": {"x": {"field": "feature"}, "y": {"field": "proportion"}}}]}),
        ),
    ];
    for (name, spec) in examples {
        let built = draw(spec).unwrap_or_else(|e| panic!("{name}: {e}"));
        let png = crate::export::to_png(&built.figure, 150.0).unwrap();
        std::fs::write(format!("{dir}/{name}.png"), png).unwrap();
    }
}

#[test]
fn long_slanted_band_labels_stay_inside_the_figure() {
    // A long label second, behind a short one, in narrow bands: it reaches
    // further left than the first.
    let long = "B glacier-fed stream sediment of the far north";
    let names = ["A", long, "C", "D", "E", "F", "G", "H"];
    let values: Vec<Value> = names
        .iter()
        .enumerate()
        .map(|(i, n)| json!({"name": n, "v": i + 1}))
        .collect();
    let built = draw(json!({
        "data": {"values": values},
        "width": 240,
        "mark": "bar",
        "encoding": {
            "x": {"field": "name", "type": "nominal", "axis": {"labelAngle": -45}},
            "y": {"field": "v", "type": "quantitative"}
        }
    }))
    .unwrap();
    let left = crate::axes::left_of_text(&built.figure, long);
    assert!(left.is_finite() && left >= 8.0 - 1e-6, "{left}");
}

// Helpers for the tests below.

fn draw_with(spec: Value, tables: HashMap<String, Arc<Table>>) -> Result<Built, String> {
    plot(&spec, &tables, &HashMap::new())
}

fn error(spec: Value) -> String {
    draw(spec).err().expect("the description should be refused")
}

fn figure(spec: Value) -> Figure {
    draw(spec).unwrap_or_else(|e| panic!("{e}")).figure
}

fn has_note(built: &Built, part: &str) -> bool {
    built.notes.iter().any(|n| n.contains(part))
}

/// Every line of a figure: its points and stroke.
fn lines(figure: &Figure) -> Vec<(Vec<(f64, f64)>, Stroke)> {
    figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Line { points, stroke } => Some((points.clone(), *stroke)),
            _ => None,
        })
        .collect()
}

/// Lines of two points drawn with `color`, as (x0, y0, x1, y1, stroke).
fn segments_of(figure: &Figure, color: Color) -> Vec<(f64, f64, f64, f64, Stroke)> {
    lines(figure)
        .into_iter()
        .filter(|(p, s)| p.len() == 2 && s.color == color)
        .map(|(p, s)| (p[0].0, p[0].1, p[1].0, p[1].1, s))
        .collect()
}

/// A circle: (cx, cy, radius, fill, stroke).
type CircleShape = (f64, f64, f64, Option<Color>, Option<Stroke>);

fn circles(figure: &Figure) -> Vec<CircleShape> {
    figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Circle {
                cx,
                cy,
                radius,
                fill,
                stroke,
            } => Some((*cx, *cy, *radius, *fill, *stroke)),
            _ => None,
        })
        .collect()
}

/// Polygons as (number of points, fill, stroke).
fn polygons(figure: &Figure) -> Vec<(usize, Option<Color>, Option<Stroke>)> {
    figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Polygon {
                points,
                fill,
                stroke,
            } => Some((points.len(), *fill, *stroke)),
            _ => None,
        })
        .collect()
}

/// Texts with their place and style.
fn styled_texts(figure: &Figure) -> Vec<(String, f64, f64, TextStyle)> {
    figure
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { x, y, text, style } => Some((text.clone(), *x, *y, *style)),
            _ => None,
        })
        .collect()
}

/// Rectangles filled with `color`.
fn rects_of(figure: &Figure, color: Color) -> Vec<(f64, f64, f64, f64)> {
    rects(figure)
        .into_iter()
        .filter(|r| r.4 == Some(color))
        .map(|r| (r.0, r.1, r.2, r.3))
        .collect()
}

/// The values of `field` in the tooltips of the marks, from left to right
/// (one for each run of marks with the same value).
fn order_along_x(figure: &Figure, field: &str) -> Vec<String> {
    let mut regions: Vec<_> = figure.regions.iter().collect();
    regions.sort_by(|a, b| (a.x + a.width / 2.0).total_cmp(&(b.x + b.width / 2.0)));
    let prefix = format!("{field}: ");
    let mut out: Vec<String> = Vec::new();
    for r in regions {
        let value = r
            .tooltip
            .lines()
            .find_map(|l| l.strip_prefix(&prefix))
            .unwrap_or_else(|| panic!("no {field} in {:?}", r.tooltip))
            .to_string();
        if out.last() != Some(&value) {
            out.push(value);
        }
    }
    out
}

/// Fill colors of the circles of marks of `area` (not those of a legend).
fn mark_fills(figure: &Figure, area: f64) -> Vec<Color> {
    circles(figure)
        .into_iter()
        .filter(|c| (c.2 - area.sqrt() / 2.0).abs() < 1e-9)
        .filter_map(|c| c.3)
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn hex(h: &str) -> Color {
    Color::from_hex(h).unwrap()
}

// The description: what is refused, and what is ignored with a note.

#[test]
fn a_malformed_description_is_refused_with_the_reason() {
    assert_eq!(
        draw(json!(["bar"])).err().unwrap(),
        "the plot description must be a JSON object"
    );
    let cases = [
        (
            json!({"data": values(), "transform": {"filter": "true"}, "mark": "bar"}),
            "'transform' must be an array",
        ),
        (
            json!({"data": values(), "mark": "bar", "encoding": ["x"]}),
            "'encoding' must be an object",
        ),
        (
            json!({"data": values(), "layer": {"mark": "bar"}}),
            "'layer' must be an array of plots",
        ),
        (
            json!({"data": values(), "layer": ["bar"]}),
            "each layer must be an object",
        ),
        (
            json!({"data": values()}),
            "the plot needs a 'mark' (or a 'layer' of plots with marks)",
        ),
        (
            json!({"data": {"values": {"a": 1}}, "mark": "bar"}),
            "data.values must be an array of objects",
        ),
        (
            json!({"data": {"format": "csv"}, "mark": "bar"}),
            "data needs 'values' or 'name'",
        ),
        (
            json!({"data": "profile", "mark": "bar"}),
            "'data' must be an object",
        ),
        (
            json!({"data": values(), "mark": 3}),
            "'mark' must be a name or an object with a type",
        ),
        (
            json!({"data": values(), "mark": {"color": "red"}}),
            "a mark object needs a 'type'",
        ),
        (
            json!({"data": values(), "transform": [3], "mark": "bar"}),
            "transform 1 must be an object",
        ),
    ];
    for (spec, message) in cases {
        assert_eq!(error(spec.clone()), message, "{spec}");
    }
    assert_eq!(
        error(json!({"data": values(), "mark": "pie"})),
        "the mark 'pie' is not supported; use bar, point, circle, square, tick, line, area, \
         rect, rule, text, boxplot or errorbar"
    );
    // The layer that is wrong is named when there are several.
    assert_eq!(
        error(json!({"data": values(), "layer": [{"mark": "bar"}, {"mark": "donut"}]})),
        "layer 2: the mark 'donut' is not supported; use bar, point, circle, square, tick, \
         line, area, rect, rule, text, boxplot or errorbar"
    );
}

#[test]
fn what_is_not_understood_is_ignored_with_a_note() {
    let built = draw(json!({
        "data": values(),
        "config": {"font": "Comic Sans"},
        "usermeta": {"by": "someone"},
        "layer": [
            {
                "mark": "bar",
                "width": 100,
                "title": "Layer",
                "encoding": {
                    "x": {"field": "taxon", "format": ".1f", "condition": {"value": 1}, "wobble": 2},
                    "y": {"field": "abundance"},
                    "href": {"field": "taxon"},
                    "glow": {"field": "taxon"},
                    "order": {"field": "abundance"}
                }
            },
            {
                "mark": {"type": "line", "interpolate": "monotone"},
                "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}
            }
        ]
    }))
    .unwrap();
    for note in [
        "'config' was ignored: plots take STAMP's fonts and style",
        "'usermeta' is not supported and was ignored",
        "'width' of a layer was ignored; give it at the top",
        "'title' of a layer was ignored; give it at the top",
        "the condition of 'x' was ignored",
        "'wobble' of the encoding 'x' was ignored",
        "the encoding 'href' was ignored",
        "the encoding 'glow' is not supported and was ignored",
        "the 'order' encoding was ignored",
        "lines are drawn straight between points ('interpolate' was ignored)",
    ] {
        assert!(
            built.notes.contains(&note.to_string()),
            "{note}: {:?}",
            built.notes
        );
    }
    // 'format' is understood (numbers are formatted STAMP's way) and not
    // mentioned; a note is given once however often it applies.
    assert!(!has_note(&built, "format"), "{:?}", built.notes);
    let mut unique = built.notes.clone();
    unique.dedup();
    assert_eq!(unique.len(), built.notes.len());
    // The plot is drawn all the same: three bars and a line through them.
    assert_eq!(rects_of(&built.figure, DEFAULT_COLOR).len(), 3);
    assert!(!texts(&built.figure).contains(&"Layer".to_string()));
}

#[test]
fn a_bad_encoding_is_refused_with_the_reason() {
    let with_x = |x: Value| {
        error(json!({"data": values(), "mark": "bar",
            "encoding": {"x": x, "y": {"field": "abundance"}}}))
    };
    assert_eq!(
        with_x(json!("taxon")),
        "the encoding 'x' must be an object such as {\"field\": ..., \"type\": ...}"
    );
    assert_eq!(
        with_x(json!({"field": 3})),
        "the field of 'x' must be a name"
    );
    assert_eq!(
        with_x(json!({"field": "taxon", "type": "temporal"})),
        "'x' is temporal: dates are not supported; use quantitative or ordinal"
    );
    assert_eq!(
        with_x(json!({"field": "taxon", "type": "category"})),
        "the type of 'x' must be quantitative, nominal or ordinal"
    );
    assert_eq!(
        with_x(json!({"field": "taxon", "aggregate": 3})),
        "the aggregate of 'x' must be a name"
    );
    assert!(with_x(json!({"field": "taxon", "aggregate": "total"}))
        .starts_with("unknown aggregate 'total' in 'x'; available: count, valid"));
    assert_eq!(
        with_x(json!({"field": "taxon", "title": 3})),
        "the title of 'x' must be text"
    );
    assert_eq!(
        with_x(json!({"field": "taxon", "scale": "log"})),
        "the scale of 'x' must be an object"
    );
    assert_eq!(
        with_x(json!({"field": "taxon", "axis": false})),
        "the axis of 'x' must be an object or null"
    );
    assert_eq!(
        with_x(json!({"field": "taxon", "timeUnit": "month"})),
        "'x' has a timeUnit: dates are not supported"
    );
    assert_eq!(
        with_x(json!({"type": "nominal"})),
        "the encoding 'x' needs a field, a datum, a value or an aggregate"
    );
    let with_channel = |name: &str| {
        let mut encoding = Map::new();
        encoding.insert(name.to_string(), json!({"field": "site"}));
        error(json!({"data": values(), "mark": "bar", "encoding": encoding}))
    };
    for name in ["row", "column", "facet"] {
        assert_eq!(
            with_channel(name),
            format!(
                "'{name}' (small multiples) is not supported: STAMP draws a single panel; use \
                 color or xOffset to compare groups"
            )
        );
    }
    for name in ["theta", "radius", "latitude"] {
        assert_eq!(
            with_channel(name),
            format!("the encoding '{name}' is not supported")
        );
    }
}

#[test]
fn titles_of_axes_and_legends() {
    let spec = |x: Value, color: Value| {
        figure(json!({"data": values(), "mark": "bar", "encoding": {
            "x": x,
            "y": {"field": "abundance", "title": ["Relative", "abundance (%)"]},
            "color": color
        }}))
    };
    // A title of several lines is joined into one; a title of null leaves
    // the axis without one.
    let f = spec(
        json!({"field": "taxon", "title": null}),
        json!({"field": "site"}),
    );
    let t = texts(&f);
    assert!(t.contains(&"Relative abundance (%)".to_string()), "{t:?}");
    assert!(!t.contains(&"taxon".to_string()), "{t:?}");
    // The legend is titled by the field.
    assert!(t.contains(&"site".to_string()), "{t:?}");

    // The axis's own title wins over the channel's; the legend's own title
    // over the field.
    let f = spec(
        json!({"field": "taxon", "title": "Name", "axis": {"title": "Taxon"}}),
        json!({"field": "site", "legend": {"title": "Where"}}),
    );
    let t = texts(&f);
    assert!(t.contains(&"Taxon".to_string()) && !t.contains(&"Name".to_string()));
    assert!(t.contains(&"Where".to_string()) && !t.contains(&"site".to_string()));

    // A legend of null is not drawn; a legend without a title (or that is
    // not an object) keeps the field's.
    let f = spec(
        json!({"field": "taxon"}),
        json!({"field": "site", "legend": null}),
    );
    assert!(!texts(&f).contains(&"site".to_string()));
    for legend in [json!({"orient": "top"}), json!(true)] {
        let f = spec(
            json!({"field": "taxon"}),
            json!({"field": "site", "legend": legend}),
        );
        assert!(texts(&f).contains(&"site".to_string()));
    }
}

#[test]
fn explicit_tooltips() {
    let tooltip = |tooltip: Value| {
        draw(json!({"data": values(), "mark": "bar", "encoding": {
            "x": {"field": "taxon"}, "y": {"field": "abundance"}, "tooltip": tooltip}}))
    };
    // Fields with their titles; a definition without a field, or with an
    // aggregate, is noted.
    let built = tooltip(json!([
        {"field": "site", "title": "Site", "aggregate": "max"},
        {"value": 3},
        "abundance"
    ]))
    .unwrap();
    assert_eq!(built.figure.regions[0].tooltip, "Site: x\nabundance: 3");
    assert!(has_note(&built, "a tooltip without a field was ignored"));
    assert!(has_note(
        &built,
        "aggregates in tooltips were ignored; aggregate in a transform instead"
    ));
    // One definition alone.
    let built = tooltip(json!({"field": "taxon"})).unwrap();
    assert_eq!(built.figure.regions[2].tooltip, "taxon: C");
    // None at all.
    let built = tooltip(Value::Null).unwrap();
    assert!(built.figure.regions.is_empty());
    assert_eq!(rects_of(&built.figure, DEFAULT_COLOR).len(), 3);
    // Something else.
    assert_eq!(
        tooltip(json!(3)).err().unwrap(),
        "a tooltip must be a field definition or a list of them"
    );
}

#[test]
fn fields_of_a_tooltip_are_kept_through_an_aggregate_in_the_encoding() {
    let built = draw(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "site"},
        "color": {"field": "site"},
        "y": {"aggregate": "sum", "field": "abundance"},
        "tooltip": [{"field": "site"}, {"field": "taxon"}, {"field": "nowhere"}]
    }}))
    .unwrap();
    // Grouped by site and taxon (the tooltip's field), not by site alone;
    // a field that does not exist is left out of the grouping and the
    // tooltips.
    let mut tips: Vec<&str> = built
        .figure
        .regions
        .iter()
        .map(|r| r.tooltip.as_str())
        .collect();
    tips.sort();
    assert_eq!(
        tips,
        [
            "site: x\ntaxon: A",
            "site: x\ntaxon: B",
            "site: y\ntaxon: C"
        ]
    );

    // Without the tooltip, one bar for each site, of the sum.
    let built = draw(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "site"},
        "color": {"field": "site"},
        "y": {"aggregate": "sum", "field": "abundance"}
    }}))
    .unwrap();
    let tips: Vec<&str> = built
        .figure
        .regions
        .iter()
        .map(|r| r.tooltip.as_str())
        .collect();
    assert_eq!(
        tips,
        [
            "site: x\nSum of abundance: 10",
            "site: y\nSum of abundance: 5"
        ]
    );
}

#[test]
fn the_first_of_several_detail_fields_groups_lines() {
    let f = figure(
        json!({"data": {"name": "profile"}, "mark": "line", "encoding": {
            "x": {"field": "sample"}, "y": {"field": "count"},
            "detail": [{"field": "feature"}, {"field": "group"}]
        }}),
    );
    let three = lines(&f).into_iter().filter(|(p, _)| p.len() == 3).count();
    assert_eq!(three, 2);
}

#[test]
fn binned_fields_are_not_widened_to_zero() {
    let spec = |bin: Value| {
        figure(json!({
            "data": {"values": [{"a": 10, "b": 20, "n": 3}, {"a": 20, "b": 30, "n": 5}]},
            "mark": "bar",
            "encoding": {
                "x": {"field": "a", "type": "quantitative", "bin": bin},
                "x2": {"field": "b"},
                "y": {"field": "n", "type": "quantitative"}
            }
        }))
    };
    // The labels of the x axis, up to its title.
    let x_labels =
        |f: &Figure| -> Vec<String> { texts(f).into_iter().take_while(|t| t != "a").collect() };
    // Already binned: the axis covers the bins only.
    let binned = spec(json!("binned"));
    assert_eq!(x_labels(&binned).first().map(String::as_str), Some("10"));
    let bars = rects_of(&binned, DEFAULT_COLOR);
    assert_eq!(bars.len(), 2);
    // The bars meet: the first ends where the second begins.
    assert!(close(bars[0].0 + bars[0].2, bars[1].0));
    // Not binned: a quantitative axis includes zero.
    let plain = spec(json!(false));
    assert_eq!(x_labels(&plain).first().map(String::as_str), Some("0"));
}

// Orders of categories.

#[test]
fn categories_are_sorted_as_asked() {
    let data = json!({"values": [
        {"taxon": "B", "abundance": 2, "n": 9},
        {"taxon": "C", "abundance": 5, "n": 2},
        {"taxon": "A", "abundance": 3, "n": 1},
        {"taxon": "C", "abundance": 4, "n": 2}
    ]});
    let order = |sort: Value| {
        let f = figure(json!({"data": data, "mark": "bar", "encoding": {
            "x": {"field": "taxon", "sort": sort}, "y": {"field": "abundance"}}}));
        order_along_x(&f, "taxon")
    };
    assert_eq!(
        order(Value::Null),
        ["B", "C", "A"],
        "in order of appearance"
    );
    assert_eq!(order(json!("ascending")), ["A", "B", "C"]);
    assert_eq!(order(json!("descending")), ["C", "B", "A"]);
    assert_eq!(
        order(json!(["A", "C"])),
        ["A", "C", "B"],
        "given, then the rest"
    );
    // By the sum of the other axis: C 9, A 3, B 2.
    assert_eq!(order(json!("-y")), ["C", "A", "B"]);
    assert_eq!(order(json!("y")), ["B", "A", "C"]);
    assert_eq!(
        order(json!({"encoding": "y", "order": "descending"})),
        ["C", "A", "B"]
    );
    // By another field: n sums to A 1, C 4, B 9.
    assert_eq!(order(json!({"field": "n", "op": "sum"})), ["A", "C", "B"]);
    assert_eq!(
        order(json!({"field": "n", "op": "max", "order": "descending"})),
        ["B", "C", "A"]
    );
    // By the number of rows: C has two; ties keep their order.
    assert_eq!(
        order(json!({"op": "count", "order": "descending"})),
        ["C", "B", "A"]
    );
    assert_eq!(order(json!({"order": "descending"})), ["C", "B", "A"]);
    assert_eq!(order(json!({})), ["A", "B", "C"]);

    let refused = |sort: Value| {
        error(json!({"data": data, "mark": "bar", "encoding": {
            "x": {"field": "taxon", "sort": sort}, "y": {"field": "abundance"}}}))
    };
    assert_eq!(
        refused(json!(3)),
        "'sort' must be a name, an array or an object"
    );
    assert_eq!(
        refused(json!("-size")),
        "the sort refers to the encoding 'size', which has no field"
    );
    assert!(refused(json!({"field": "nope"})).contains("no field 'nope'"));
}

#[test]
fn numbers_as_categories_sort_by_value() {
    let f = figure(json!({
        "data": {"values": [{"k": 10, "v": 1}, {"k": 9, "v": 2}, {"k": 100, "v": 3}]},
        "mark": "bar",
        "encoding": {"x": {"field": "k", "type": "nominal"}, "y": {"field": "v"}}
    }));
    assert_eq!(order_along_x(&f, "k"), ["9", "10", "100"]);
    let f = figure(json!({
        "data": {"values": [{"k": 10, "v": 1}, {"k": 9, "v": 2}, {"k": 100, "v": 3}]},
        "mark": "bar",
        "encoding": {"x": {"field": "k", "type": "ordinal", "sort": "descending"}, "y": {"field": "v"}}
    }));
    assert_eq!(order_along_x(&f, "k"), ["100", "10", "9"]);
}

#[test]
fn a_band_axis_follows_its_domain() {
    let f = figure(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "taxon", "scale": {"domain": ["C", "Z", "A"]}},
        "y": {"field": "abundance"}}}));
    assert_eq!(order_along_x(&f, "taxon"), ["C", "A", "B"]);
    // A reversed axis runs the other way.
    let f = figure(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "taxon", "scale": {"reverse": true}},
        "y": {"field": "abundance"}}}));
    assert_eq!(order_along_x(&f, "taxon"), ["C", "B", "A"]);
}

// Colors.

#[test]
fn every_named_color_scheme_has_all_its_colors() {
    // A mistyped color would be dropped silently from its scheme.
    for (name, count) in [
        ("viridis", 10),
        ("plasma", 6),
        ("inferno", 6),
        ("magma", 6),
        ("blues", 4),
        ("greens", 4),
        ("reds", 4),
        ("oranges", 4),
        ("purples", 4),
        ("greys", 4),
        ("yellowgreenblue", 4),
        ("redblue", 7),
        ("blueorange", 5),
        ("redyellowblue", 7),
    ] {
        assert_eq!(
            sequential_scheme(name).map(|s| s.len()),
            Some(count),
            "{name}"
        );
    }
    for (name, count) in [
        ("tableau10", 10),
        ("category10", 10),
        ("set1", 9),
        ("set2", 8),
        ("set3", 12),
        ("dark2", 8),
        ("paired", 12),
        ("pastel1", 9),
    ] {
        assert_eq!(nominal_scheme(name).map(|s| s.len()), Some(count), "{name}");
    }
    assert!(sequential_scheme("set1").is_none() && nominal_scheme("viridis").is_none());
}

#[test]
fn quantitative_color_schemes_ranges_and_midpoints() {
    let colors = |data: Value, scale: Value| {
        let built = draw(
            json!({"data": {"values": data}, "mark": "circle", "encoding": {
            "x": {"field": "v", "type": "quantitative"},
            "y": {"field": "v", "type": "quantitative"},
            "color": {"field": "v", "type": "quantitative", "scale": scale}}}),
        )
        .unwrap();
        let fills = mark_fills(&built.figure, 30.0);
        (fills, built.notes)
    };
    let three = json!([{"v": 0}, {"v": 5}, {"v": 10}]);
    let (fills, _) = colors(three.clone(), json!({"scheme": "reds"}));
    assert_eq!(fills[0], hex("#fee0d2"));
    assert_eq!(fills[2], hex("#a50f15"));
    // A scheme may be given as an object, in any case.
    let (fills, _) = colors(three.clone(), json!({"scheme": {"name": "Greens"}}));
    assert_eq!((fills[0], fills[2]), (hex("#e5f5e0"), hex("#006d2c")));
    // A range of colors, mixed between.
    let (fills, _) = colors(three.clone(), json!({"range": ["white", "black"]}));
    assert_eq!(
        fills,
        [Color::WHITE, Color::rgb(128, 128, 128), Color::BLACK]
    );
    assert_eq!(
        draw(
            json!({"data": {"values": three}, "mark": "circle", "encoding": {
            "x": {"field": "v"}, "y": {"field": "v"},
            "color": {"field": "v", "type": "quantitative", "scale": {"range": ["red"]}}}})
        )
        .err()
        .unwrap(),
        "the color range must list at least two colors"
    );
    // The middle of a diverging scheme is at domainMid, not halfway
    // between the ends.
    let (fills, _) = colors(
        json!([{"v": -2}, {"v": 0}, {"v": 8}]),
        json!({"scheme": "redblue", "domainMid": 0}),
    );
    assert_eq!(fills, [hex("#b2182b"), hex("#f7f7f7"), hex("#2166ac")]);
    // An unknown scheme falls back to viridis, with a note.
    let (fills, notes) = colors(three, json!({"scheme": "sunset"}));
    assert_eq!(fills[0], hex("#440154"));
    assert!(notes
        .iter()
        .any(|n| n.starts_with("the color scheme 'sunset' is not known; viridis was used")));
}

#[test]
fn a_quantitative_color_of_no_numbers_still_has_a_legend() {
    let built = draw(json!({
        "data": {"values": [{"t": "A", "v": 1, "c": null}, {"t": "B", "v": 2, "c": null}]},
        "mark": "bar",
        "encoding": {
            "x": {"field": "t"}, "y": {"field": "v"},
            "color": {"field": "c", "type": "quantitative", "legend": {"title": "Level"}}
        }
    }))
    .unwrap();
    // The legend runs from 0 to 1.
    let t = texts(&built.figure);
    let legend = &t[t.iter().position(|t| t == "Level").unwrap()..];
    assert_eq!(legend.first().map(String::as_str), Some("Level"));
    assert!(
        legend.contains(&"0.0".to_string()) && legend.contains(&"1.0".to_string()),
        "{t:?}"
    );
    assert!(!crate::svg::to_svg(&built.figure).contains("NaN"));
}

#[test]
fn nominal_color_schemes_domains_and_ranges() {
    let colors = |scale: Value| {
        let built = draw(json!({"data": values(), "mark": "circle", "encoding": {
            "x": {"field": "taxon"}, "y": {"field": "abundance"},
            "color": {"field": "site", "scale": scale}}}))
        .unwrap();
        // Sites of A, B and C: x, x and y.
        (mark_fills(&built.figure, 30.0), built.notes)
    };
    let (fills, _) = colors(json!({"scheme": "set1"}));
    assert_eq!(fills, [hex("#e41a1c"), hex("#e41a1c"), hex("#377eb8")]);
    let (fills, _) = colors(json!({"scheme": {"name": "Dark2"}}));
    assert_eq!(fills[0], hex("#1b9e77"));
    // The domain orders the categories, and so their colors.
    let (fills, _) = colors(json!({"scheme": "set1", "domain": ["y", "x"]}));
    assert_eq!(fills, [hex("#377eb8"), hex("#377eb8"), hex("#e41a1c")]);
    // A range: colors that cannot be read are left out, with a note.
    let (fills, notes) = colors(json!({"range": ["red", "nonsense", "blue"]}));
    assert_eq!(
        fills,
        [
            Color::rgb(255, 0, 0),
            Color::rgb(255, 0, 0),
            Color::rgb(0, 0, 255)
        ]
    );
    assert!(notes.contains(&"colors of the range that could not be read were left out".to_string()));
    // A sequential scheme for categories: its ends for two.
    let (fills, _) = colors(json!({"scheme": "blues"}));
    assert_eq!(fills, [hex("#deebf7"), hex("#deebf7"), hex("#08519c")]);
    // An unknown scheme: STAMP's colors, with a note.
    let (fills, notes) = colors(json!({"scheme": "rainbow"}));
    assert_eq!(
        fills,
        [
            axes::GROUP_COLORS[0],
            axes::GROUP_COLORS[0],
            axes::GROUP_COLORS[1]
        ]
    );
    assert!(notes.iter().any(
        |n| n.starts_with("the color scheme 'rainbow' is not known; STAMP's colors were used")
    ));
    // A range of nothing readable falls back too.
    let (fills, _) = colors(json!({"range": ["nonsense"]}));
    assert_eq!(fills[2], axes::GROUP_COLORS[1]);
}

#[test]
fn a_color_scale_with_no_field_gives_no_color() {
    assert_eq!(ColorScale::None.color(&Cell::Num(1.0)), None);
    let scale = ColorScale::Quantitative {
        low: 0.0,
        high: 10.0,
        mid: None,
        stops: vec![Color::BLACK, Color::WHITE],
    };
    assert_eq!(scale.color(&Cell::Null), None);
    assert_eq!(scale.color(&Cell::Num(20.0)), Some(Color::WHITE), "clamped");
}

#[test]
fn colors_given_by_value_and_by_the_mark() {
    let f = figure(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "taxon"}, "y": {"field": "abundance"}, "color": {"value": "red"}}}));
    assert_eq!(rects_of(&f, Color::rgb(255, 0, 0)).len(), 3);
    let f = figure(json!({"data": values(),
        "mark": {"type": "bar", "fill": "green", "stroke": "black", "strokeWidth": 2},
        "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}}));
    // Filled green and outlined in black, 2 points wide.
    let outlined = f
        .shapes
        .iter()
        .filter(|s| {
            matches!(s, Shape::Rect { fill: Some(c), stroke: Some(st), .. }
                if *c == Color::rgb(0, 128, 0) && st.color == Color::BLACK && st.width == 2.0)
        })
        .count();
    assert_eq!(outlined, 3);
}

#[test]
fn more_css_colors() {
    assert_eq!(parse_color(" #FF8000 "), Some(Color::rgb(255, 128, 0)));
    // Only the color of eight digits is read; its alpha is not.
    assert_eq!(parse_color("#ff800080"), Some(Color::rgb(255, 128, 0)));
    let mut half = Color::rgb(10, 20, 30);
    half.a = 128;
    assert_eq!(parse_color("rgba(10, 20, 30, 0.5)"), Some(half));
    assert_eq!(parse_color("RGB(300, -5, 7)"), Some(Color::rgb(255, 0, 7)));
    assert_eq!(parse_color("rgb(1, 2)"), None);
    assert_eq!(parse_color("Gray"), Some(Color::rgb(128, 128, 128)));
    assert_eq!(parse_color("transparent").map(|c| c.a), Some(0));
}

// Shapes, sizes, opacity and dashes.

#[test]
fn marker_names_follow_vega_lite() {
    for (name, marker) in [
        ("circle", Marker::Circle),
        ("square", Marker::Square),
        ("triangle", Marker::TriangleUp),
        ("triangle-up", Marker::TriangleUp),
        ("triangle-down", Marker::TriangleDown),
        ("triangle-left", Marker::TriangleLeft),
        ("triangle-right", Marker::TriangleRight),
        ("diamond", Marker::Diamond),
        ("cross", Marker::Plus),
        ("stroke", Marker::Cross),
        ("x", Marker::Cross),
        ("hexagon", Marker::Hexagon),
        ("star", Marker::Star),
        ("pentagon", Marker::Pentagon),
    ] {
        assert_eq!(marker_named(name), Some(marker), "{name}");
    }
    assert_eq!(marker_named("arrow"), None);
}

#[test]
fn shapes_by_field_value_and_mark() {
    let point = |shape: Value, mark: Value| {
        figure(json!({"data": values(), "mark": mark, "encoding": {
            "x": {"field": "abundance"}, "y": {"field": "abundance"}, "shape": shape}}))
    };
    let mark_stroked = |f: &Figure| -> (usize, usize, usize) {
        let is_mark = |s: &Option<Stroke>| s.is_some_and(|s| s.color == DEFAULT_COLOR);
        (
            circles(f).iter().filter(|c| is_mark(&c.4)).count(),
            f.shapes
                .iter()
                .filter(|s| matches!(s, Shape::Rect { stroke, .. } if is_mark(stroke)))
                .count(),
            polygons(f).iter().filter(|p| is_mark(&p.2)).count(),
        )
    };
    // By a field: the categories take STAMP's markers in turn (circle,
    // then square), with a legend of them.
    let f = point(json!({"field": "site"}), json!("point"));
    assert_eq!(mark_stroked(&f), (2, 1, 0));
    let t = texts(&f);
    for label in ["site", "x", "y"] {
        assert!(t.contains(&label.to_string()), "{label}: {t:?}");
    }
    let legend_markers = |f: &Figure| {
        f.shapes
            .iter()
            .filter(|s| match s {
                Shape::Circle { stroke, .. }
                | Shape::Rect { stroke, .. }
                | Shape::Polygon { stroke, .. } => {
                    stroke.is_some_and(|s| s.color == Color::grey(0.2))
                }
                _ => false,
            })
            .count()
    };
    assert_eq!(legend_markers(&f), 2);
    // Markers named in the range.
    let f = point(
        json!({"field": "site", "scale": {"range": ["diamond", "nonsense", "triangle-down"]}}),
        json!("point"),
    );
    let p: Vec<usize> = polygons(&f)
        .iter()
        .filter(|p| p.2.is_some_and(|s| s.color == DEFAULT_COLOR))
        .map(|p| p.0)
        .collect();
    assert_eq!(p, [4, 4, 3]);
    // A legend of null is not drawn.
    let f = point(json!({"field": "site", "legend": null}), json!("point"));
    assert_eq!(legend_markers(&f), 0);
    assert!(!texts(&f).contains(&"site".to_string()));
    // One marker for all, by value or by the mark.
    let f = point(json!({"value": "cross"}), json!("point"));
    assert_eq!(mark_stroked(&f), (0, 0, 3));
    assert!(polygons(&f).iter().all(|p| p.0 == 12));
    let f = figure(json!({"data": values(),
        "mark": {"type": "point", "shape": "triangle-down"},
        "encoding": {"x": {"field": "abundance"}, "y": {"field": "abundance"}}}));
    assert_eq!(mark_stroked(&f), (0, 0, 3));
    // An unknown name keeps the mark's own.
    let f = point(json!({"value": "arrow"}), json!("square"));
    assert_eq!(
        rects(&f)
            .iter()
            .filter(|r| r.4 == Some(DEFAULT_COLOR))
            .count(),
        3
    );
}

#[test]
fn one_legend_when_color_and_shape_share_a_field() {
    let f = figure(json!({"data": values(), "mark": "point", "encoding": {
        "x": {"field": "abundance"}, "y": {"field": "abundance"},
        "color": {"field": "site"}, "shape": {"field": "site"}}}));
    let t = texts(&f);
    assert_eq!(t.iter().filter(|t| *t == "site").count(), 1, "{t:?}");
    // The legend's entries are markers in the color of their category:
    // the square of 'y' (larger than the marks of the plot).
    let legend_square = f.shapes.iter().any(|s| {
        matches!(s, Shape::Rect { width, fill: None, stroke: Some(st), .. }
            if close(*width, 40f64.sqrt()) && st.color == axes::GROUP_COLORS[1])
    });
    assert!(legend_square);

    // Different fields: a legend for each.
    let f = figure(json!({"data": values(), "mark": "point", "encoding": {
        "x": {"field": "abundance"}, "y": {"field": "abundance"},
        "color": {"field": "site"}, "shape": {"field": "taxon"}}}));
    let t = texts(&f);
    assert!(t.contains(&"site".to_string()) && t.contains(&"taxon".to_string()));
}

#[test]
fn sizes_by_value_field_and_mark() {
    let radii = |size: Value, mark: Value| {
        let built = draw(json!({"data": values(), "mark": mark, "encoding": {
            "x": {"field": "abundance"}, "y": {"field": "abundance"}, "size": size}}))
        .unwrap();
        let r: Vec<f64> = circles(&built.figure)
            .iter()
            .filter(|c| c.3 == Some(DEFAULT_COLOR))
            .map(|c| c.2)
            .collect();
        (r, built.notes)
    };
    let (r, notes) = radii(json!({"value": 100}), json!("circle"));
    assert!(r.iter().all(|r| close(*r, 5.0)), "{r:?}");
    assert!(notes.is_empty(), "{notes:?}");
    // By a field: areas from 9 to 361 square points, from zero to the
    // largest value (abundances 3, 7 and 5).
    let (r, notes) = radii(json!({"field": "abundance"}), json!("circle"));
    let area = |r: f64| (2.0 * r).powi(2);
    assert!(close(area(r[1]), 361.0));
    assert!(close(area(r[0]), 9.0 + 352.0 * 3.0 / 7.0));
    assert!(notes.contains(&"no legend is drawn for size".to_string()));
    // Not from zero, and into a range given.
    let (r, _) = radii(
        json!({"field": "abundance", "scale": {"zero": false, "range": [4, 100]}}),
        json!("circle"),
    );
    assert!(close(area(r[0]), 4.0) && close(area(r[1]), 100.0) && close(area(r[2]), 52.0));
    // By the mark.
    let (r, _) = radii(
        json!({"value": null}),
        json!({"type": "circle", "size": 64}),
    );
    assert!(r.iter().all(|r| close(*r, 4.0)), "{r:?}");
}

#[test]
fn opacity_by_value_field_and_mark() {
    let alphas_by = |channel: &str, opacity: Option<Value>, mark: Value| {
        let mut encoding = json!({"x": {"field": "abundance"}, "y": {"field": "abundance"}});
        if let Some(o) = opacity {
            encoding[channel] = o;
        }
        let f = figure(json!({"data": values(), "mark": mark, "encoding": encoding}));
        circles(&f)
            .iter()
            .filter_map(|c| c.3)
            .map(|c| c.a)
            .collect::<Vec<u8>>()
    };
    let alphas = |opacity, mark| alphas_by("opacity", opacity, mark);
    assert_eq!(
        alphas(Some(json!({"value": 0.5})), json!("circle")),
        [128; 3]
    );
    // By a field: from 0.3 for the least (3) to 1 for the most (7).
    assert_eq!(
        alphas(Some(json!({"field": "abundance"})), json!("circle")),
        [77, 255, 166]
    );
    // fillOpacity (and strokeOpacity) is opacity.
    assert_eq!(
        alphas_by(
            "fillOpacity",
            Some(json!({"field": "abundance"})),
            json!("circle")
        ),
        [77, 255, 166]
    );
    assert_eq!(
        alphas(None, json!({"type": "circle", "opacity": 0.2})),
        [51; 3]
    );
    // One value: fully opaque.
    let f = figure(
        json!({"data": {"values": [{"a": 1, "o": 4}, {"a": 2, "o": 4}]},
        "mark": "circle", "encoding": {"x": {"field": "a"}, "y": {"field": "a"},
        "opacity": {"field": "o", "type": "quantitative"}}}),
    );
    assert!(circles(&f).iter().all(|c| c.3.unwrap().a == 255));
}

#[test]
fn dashes_by_value_field_and_mark() {
    let f = figure(json!({"data": values(), "layer": [
        {"mark": "point", "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}},
        {"mark": "rule", "encoding": {"y": {"datum": 4}, "strokeDash": {"value": [3]}}}
    ]}));
    assert_eq!(segments_of(&f, Color::BLACK)[0].4.dash, Some((3.0, 3.0)));
    // By a field: the categories in order take solid, then dashed lines.
    let f = figure(
        json!({"data": {"name": "profile"}, "mark": "line", "encoding": {
        "x": {"field": "sample"}, "y": {"field": "count"},
        "strokeDash": {"field": "feature"}}}),
    );
    let dashes: Vec<Option<(f64, f64)>> = lines(&f)
        .into_iter()
        .filter(|(p, _)| p.len() == 3)
        .map(|(_, s)| s.dash)
        .collect();
    assert_eq!(dashes, [None, Some((4.0, 2.0))]);
    assert_eq!(dash_from(&[]), None);
    assert_eq!(dash_from(&[json!(5), json!(1), json!(9)]), Some((5.0, 1.0)));
}

// Bars and rectangles.

#[test]
fn bars_along_a_quantitative_axis_have_a_set_thickness() {
    let data = json!({"values": [{"a": 1, "b": 2}, {"a": 3, "b": 4}]});
    let bars = |mark: Value| {
        rects_of(
            &figure(json!({"data": data, "mark": mark, "encoding": {
                "x": {"field": "a"}, "y": {"field": "b"}}})),
            DEFAULT_COLOR,
        )
    };
    // Horizontal: from zero along x, 5 points high.
    let h = bars(json!({"type": "bar", "orient": "horizontal"}));
    assert!(h.iter().all(|r| close(r.3, 5.0)), "{h:?}");
    assert!(close(h[1].2 / h[0].2, 3.0), "{h:?}");
    // Vertical: from zero along y; as thick as the mark's width.
    let v = bars(json!({"type": "bar", "orient": "vertical", "width": 8}));
    assert!(v.iter().all(|r| close(r.2, 8.0)), "{v:?}");
    assert!(close(v[1].3 / v[0].3, 2.0), "{v:?}");
    let v = bars(json!({"type": "bar", "size": 3}));
    assert!(v.iter().all(|r| close(r.2, 3.0)), "{v:?}");
}

#[test]
fn bar_widths_as_a_share_of_the_band_and_of_the_figure() {
    let width = |top: Value| {
        let mut spec = json!({"data": values(), "mark": "bar", "encoding": {
            "x": {"field": "taxon"}, "y": {"field": "abundance"}}});
        for (k, v) in top.as_object().unwrap() {
            spec[k] = v.clone();
        }
        let bars = rects_of(&figure(spec), DEFAULT_COLOR);
        assert_eq!(bars.len(), 3);
        bars[0].2
    };
    // Three bands in at least 0.6 of the default width (300 points): 60
    // each, of which a bar takes 0.8.
    assert!(close(width(json!({})), 48.0));
    assert!(close(width(json!({"width": 150})), 40.0));
    assert!(close(width(json!({"width": {"step": 30}})), 24.0));
    assert!(close(
        width(json!({"mark": {"type": "bar", "width": {"band": 0.5}}})),
        30.0
    ));
}

#[test]
fn ranged_bars_and_missing_categories() {
    let f = figure(json!({
        "data": {"values": [{"t": "A", "lo": 1, "hi": 3}, {"t": "B", "lo": 2, "hi": 6}]},
        "mark": "bar",
        "encoding": {"x": {"field": "t"}, "y": {"field": "lo"}, "y2": {"field": "hi"}}
    }));
    let bars = rects_of(&f, DEFAULT_COLOR);
    // From lo to hi: B is twice as tall as A, and starts higher.
    assert!(close(bars[1].3 / bars[0].3, 2.0), "{bars:?}");
    assert!(bars[1].1 + bars[1].3 < bars[0].1 + bars[0].3);

    // A bar of a missing category is left out, and not labelled "null".
    let f = figure(json!({
        "data": {"values": [{"t": "A", "v": 1}, {"t": null, "v": 2}, {"t": "B", "v": 3}]},
        "mark": "bar",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v"}}
    }));
    assert_eq!(rects_of(&f, DEFAULT_COLOR).len(), 2);
    assert!(!texts(&f).contains(&"null".to_string()));
}

#[test]
fn rects_span_their_second_position_or_a_whole_band() {
    let f = figure(json!({
        "data": {"values": [{"a": 0, "b": 2, "t": "A"}, {"a": 2, "b": 6, "t": "B"}]},
        "mark": "rect",
        "encoding": {"x": {"field": "a"}, "x2": {"field": "b"}, "y": {"field": "t"}}
    }));
    let r = rects_of(&f, DEFAULT_COLOR);
    assert!(close(r[1].2 / r[0].2, 2.0), "{r:?}");
    // Each fills its band: two bands in 0.6 of the default height.
    assert!(r.iter().all(|r| close(r.3, 220.0 * 0.6 / 2.0)), "{r:?}");
    // The first ends where the second begins.
    assert!(close(r[0].0 + r[0].2, r[1].0));
}

#[test]
fn bars_and_rects_that_cannot_be_drawn_are_explained() {
    assert_eq!(
        error(json!({"data": values(), "mark": "bar", "encoding": {
            "x": {"field": "taxon"}, "y": {"field": "site"}}})),
        "a bar needs one quantitative axis; use the rect mark for a heatmap"
    );
    assert_eq!(
        error(json!({"data": values(), "mark": "rect", "encoding": {
            "x": {"field": "abundance"}, "y": {"field": "taxon"}}})),
        "a rect needs x2 when x is quantitative; for a heatmap give x and y nominal fields"
    );
}

#[test]
fn stacks_unstacked_explicitly_stacked_and_negative() {
    let profile_bars = |stack: Value| {
        let f = figure(
            json!({"data": {"name": "profile"}, "mark": "bar", "encoding": {
            "x": {"field": "sample"},
            "y": {"field": "proportion", "stack": stack},
            "color": {"field": "feature"}}}),
        );
        let mut bars: Vec<(f64, f64, f64, f64)> = axes::GROUP_COLORS[..2]
            .iter()
            .flat_map(|c| rects_of(&f, *c))
            .filter(|r| r.2 > 15.0)
            .collect();
        bars.sort_by(|a, b| a.0.total_cmp(&b.0));
        bars
    };
    // Not stacked: every bar stands on the base.
    let bars = profile_bars(Value::Null);
    assert_eq!(bars.len(), 6);
    assert!(bars.iter().all(|r| close(r.1 + r.3, bars[0].1 + bars[0].3)));
    let bars = profile_bars(json!(false));
    assert!(bars.iter().all(|r| close(r.1 + r.3, bars[0].1 + bars[0].3)));

    // Stacked when asked, though nothing is colored; a missing value is
    // left out of the stack.
    let f = figure(json!({
        "data": {"values": [{"t": "A", "v": 3}, {"t": "A", "v": 2}, {"t": "A", "v": null}, {"t": "B", "v": 1}]},
        "mark": "bar",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v", "stack": true}}
    }));
    let bars = rects_of(&f, DEFAULT_COLOR);
    assert_eq!(bars.len(), 3);
    assert!(close(bars[1].1 + bars[1].3, bars[0].1), "{bars:?}");
    assert!(texts(&f).contains(&"5".to_string()));

    // Negative values stack down from zero, positive ones up.
    let f = figure(json!({
        "data": {"values": [
            {"t": "A", "v": 3, "c": "p"}, {"t": "A", "v": -2, "c": "q"}, {"t": "A", "v": 4, "c": "r"}
        ]},
        "mark": "bar",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v"}, "color": {"field": "c"}}
    }));
    let piece = |i: usize| rects_of(&f, axes::GROUP_COLORS[i])[0];
    let (p, q, r) = (piece(0), piece(1), piece(2));
    assert!(close(p.1 + p.3, q.1), "zero: {p:?} {q:?}");
    assert!(close(r.1 + r.3, p.1), "{p:?} {r:?}");
    assert!(close(q.3 / p.3, 2.0 / 3.0));
}

#[test]
fn bars_stack_at_the_same_number_on_a_quantitative_axis() {
    let f = figure(json!({
        "data": {"values": [
            {"x": 1, "v": 2, "c": "p"}, {"x": 1, "v": 3, "c": "q"}, {"x": 2, "v": 1, "c": "p"}
        ]},
        "mark": "bar",
        "encoding": {"x": {"field": "x"}, "y": {"field": "v"}, "color": {"field": "c"}}
    }));
    let p = rects_of(&f, axes::GROUP_COLORS[0]);
    let q = rects_of(&f, axes::GROUP_COLORS[1]);
    let (p, q) = (p.iter().find(|r| r.2 < 6.0).unwrap(), q[0]);
    assert!(close(p.0, q.0) && close(p.2, 5.0));
    assert!(close(q.1 + q.3, p.1), "{p:?} {q:?}");
}

// Axes and the frame.

#[test]
fn plot_titles_given_as_objects() {
    let title = |title: Value| {
        texts(&figure(
            json!({"title": title, "data": values(), "mark": "bar",
            "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}}),
        ))
    };
    assert!(title(json!({"text": "One"})).contains(&"One".to_string()));
    assert!(title(json!({"text": ["Two", "lines"]})).contains(&"Two lines".to_string()));
    let t = title(json!({"subtitle": "Below"}));
    assert!(!t.contains(&"Below".to_string()));
}

#[test]
fn hidden_axes_draw_nothing_and_take_no_room() {
    let f = figure(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "taxon"}, "y": {"field": "abundance", "axis": null}}}));
    let t = texts(&f);
    assert!(
        !t.contains(&"abundance".to_string()) && !t.contains(&"7".to_string()),
        "{t:?}"
    );
    // The frame starts at the margin: the first bar 0.1 of a band (60) in.
    assert!(close(rects_of(&f, DEFAULT_COLOR)[0].0, 8.0 + 6.0));

    let f = figure(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "taxon", "axis": null}, "y": {"field": "abundance"}}}));
    let t = texts(&f);
    for gone in ["taxon", "A", "B", "C"] {
        assert!(!t.contains(&gone.to_string()), "{t:?}");
    }
    assert!(t.contains(&"abundance".to_string()));
}

#[test]
fn grid_lines_when_asked() {
    let grid = Color::grey(0.9);
    let spec = |axis: Value| {
        figure(json!({"data": values(), "mark": "bar", "encoding": {
            "x": {"field": "taxon", "axis": axis}, "y": {"field": "abundance", "axis": axis}}}))
    };
    let f = spec(json!({"grid": true}));
    let g = segments_of(&f, grid);
    let vertical = g.iter().filter(|s| close(s.0, s.2)).count();
    let horizontal = g.iter().filter(|s| close(s.1, s.3)).count();
    assert_eq!(vertical, 3);
    assert!(horizontal >= 3, "{horizontal}");
    assert!(segments_of(&spec(json!({})), grid).is_empty());
}

#[test]
fn a_reversed_quantitative_axis_hangs_bars_from_the_top() {
    let f = figure(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"field": "taxon"}, "y": {"field": "abundance", "scale": {"reverse": true}}}}));
    let bars = rects_of(&f, DEFAULT_COLOR);
    assert!(bars.iter().all(|r| close(r.1, bars[0].1)), "{bars:?}");
    assert!(!close(bars[0].1 + bars[0].3, bars[1].1 + bars[1].3));
}

#[test]
fn x_labels_turn_as_asked_or_as_they_need() {
    let rotation_of = |names: &[&str], label_angle: Option<f64>| {
        let data: Vec<Value> = names.iter().map(|n| json!({"name": n, "v": 1})).collect();
        let mut x = json!({"field": "name"});
        if let Some(a) = label_angle {
            x["axis"] = json!({"labelAngle": a});
        }
        let f = figure(json!({"data": {"values": data}, "mark": "bar",
            "encoding": {"x": x, "y": {"field": "v"}}}));
        styled_texts(&f)
            .into_iter()
            .find(|t| t.0 == names[0])
            .map(|t| t.3.rotation)
            .unwrap()
    };
    let long = [
        "Bacteroides thetaiotaomicron VPI-5482",
        "Prevotella copri DSM 18205",
    ];
    // Long names stand upright; asked, they lie flat.
    assert_eq!(rotation_of(&long, None), 90.0);
    assert_eq!(rotation_of(&long, Some(0.0)), 0.0);
    assert_eq!(rotation_of(&long, Some(180.0)), 0.0);
    assert_eq!(rotation_of(&["A", "B"], Some(-90.0)), 90.0);
    // Short names that do not fit their bands are slanted.
    let many: Vec<String> = (1..=20).map(|i| format!("Sample {i:02}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(rotation_of(&many, None), 45.0);
    assert_eq!(rotation_of(&["A", "B"], None), 0.0);
}

#[test]
fn quantitative_scale_types_and_domains() {
    let points = |y: Value| {
        draw(json!({
            "data": {"values": [{"t": "A", "v": 3.3}, {"t": "B", "v": 6.7}, {"t": "C", "v": 10}]},
            "mark": "circle",
            "encoding": {"x": {"field": "t"}, "y": y}
        }))
    };
    let ys = |built: &Built| -> Vec<f64> { circles(&built.figure).iter().map(|c| c.1).collect() };
    // symlog and pow are drawn linear.
    let built = points(json!({"field": "v", "scale": {"type": "symlog"}})).unwrap();
    assert!(has_note(
        &built,
        "symlog and pow scales are drawn as linear scales"
    ));
    assert_eq!(
        points(json!({"field": "v", "scale": {"type": "band"}}))
            .err()
            .unwrap(),
        "the scale type 'band' is not supported; use linear, log or sqrt"
    );
    // Without rounding to ticks or zero, the values span the frame.
    let built = points(json!({"field": "v", "scale": {"zero": false, "nice": false}})).unwrap();
    let y = ys(&built);
    assert!(close(y[0] - y[2], 220.0), "{y:?}");
    // A domain, given either way round.
    for domain in [json!([0, 20]), json!([20, 0])] {
        let built = points(json!({"field": "v", "scale": {"domain": domain}})).unwrap();
        let y = ys(&built);
        assert!(close(y[0] - y[2], 220.0 * (10.0 - 3.3) / 20.0), "{y:?}");
        assert!(texts(&built.figure).contains(&"20".to_string()));
    }
    // A logarithmic domain.
    let built =
        points(json!({"field": "v", "scale": {"type": "log", "domain": [1, 1000]}})).unwrap();
    let y = ys(&built);
    assert!(
        close(y[2] - y[0], -220.0 * (10f64.log10() - 3.3f64.log10()) / 3.0),
        "{y:?}"
    );
    assert_eq!(
        points(json!({"field": "v", "scale": {"type": "log", "domain": [0, 10]}}))
            .err()
            .unwrap(),
        "the y axis is logarithmic but its domain starts at 0; it must be above zero"
    );
}

#[test]
fn bars_stand_on_the_end_of_an_axis_that_does_not_reach_zero() {
    let bars = |data: Value, domain: Value| {
        rects_of(
            &figure(
                json!({"data": {"values": data}, "mark": "bar", "encoding": {
                "x": {"field": "t"}, "y": {"field": "v", "scale": {"domain": domain}}}}),
            ),
            DEFAULT_COLOR,
        )
    };
    // Above zero: from the bottom.
    let b = bars(
        json!([{"t": "A", "v": 3}, {"t": "B", "v": 8}]),
        json!([2, 8]),
    );
    assert!(close(b[0].1 + b[0].3, b[1].1 + b[1].3));
    assert!(close(b[0].3, 220.0 / 6.0) && close(b[1].3, 220.0), "{b:?}");
    // Below zero: from the top.
    let b = bars(
        json!([{"t": "A", "v": -4}, {"t": "B", "v": -10}]),
        json!([-10, -1]),
    );
    assert!(close(b[0].1, b[1].1));
    assert!(close(b[0].3, 220.0 / 3.0) && close(b[1].3, 220.0), "{b:?}");
}

#[test]
fn an_axis_with_no_usable_numbers_keeps_a_default_range() {
    // Nothing above zero on a logarithmic axis: 1 to 10, and the marks are
    // left out.
    let built = draw(json!({
        "data": {"values": [{"t": "A", "v": 0}, {"t": "B", "v": 0}]},
        "mark": "point",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v", "scale": {"type": "log"}}}
    }))
    .unwrap();
    let t = texts(&built.figure);
    assert!(
        t.contains(&"1".to_string()) && t.contains(&"10".to_string()),
        "{t:?}"
    );
    assert!(has_note(&built, "2 marks were left out"));
    // No numbers at all: 0 to 1.
    let built = draw(json!({
        "data": {"values": [{"t": "A", "v": null}, {"t": "B", "v": null}]},
        "mark": "point",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v", "type": "quantitative"}}
    }))
    .unwrap();
    let t = texts(&built.figure);
    assert!(
        t.contains(&"0.0".to_string()) && t.contains(&"1.0".to_string()),
        "{t:?}"
    );
    assert!(has_note(&built, "2 marks were left out"));
}

#[test]
fn an_axis_of_categories_and_numbers_is_refused() {
    assert_eq!(
        error(json!({"data": values(), "layer": [
            {"mark": "bar", "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}},
            {"mark": "point", "encoding": {"x": {"field": "abundance"}, "y": {"field": "abundance"}}}
        ]})),
        "the x axis has both categories and numbers; give its fields one type (quantitative or \
         nominal)"
    );
}

#[test]
fn scale_positions() {
    let num = |lo: f64, hi: f64, kind: NumKind| Scale::Num {
        lo,
        hi,
        kind,
        start: 100.0,
        end: 200.0,
    };
    let linear = num(0.0, 10.0, NumKind::Linear);
    assert_eq!(linear.map(&P::Num(5.0, 2.0)), Some(152.0));
    assert_eq!(linear.map(&P::Frac(0.25)), Some(125.0));
    assert_eq!(linear.map(&P::Base), Some(100.0));
    assert_eq!(linear.map(&P::Num(f64::NAN, 0.0)), None);
    assert_eq!(linear.map(&P::Band("a".into(), 0.5)), None);
    // The base is the end of the axis nearest zero.
    assert_eq!(num(2.0, 10.0, NumKind::Linear).map(&P::Base), Some(100.0));
    assert_eq!(num(-10.0, -2.0, NumKind::Linear).map(&P::Base), Some(200.0));
    assert_eq!(num(1.0, 100.0, NumKind::Log).map(&P::Base), Some(100.0));
    assert_eq!(
        num(1.0, 100.0, NumKind::Log).map(&P::Num(10.0, 0.0)),
        Some(150.0)
    );
    assert_eq!(num(1.0, 100.0, NumKind::Log).map(&P::Num(0.0, 0.0)), None);
    // A scale of one value puts everything in the middle.
    assert_eq!(
        num(3.0, 3.0, NumKind::Linear).map(&P::Num(3.0, 0.0)),
        Some(150.0)
    );
    let band = Scale::Band {
        index: HashMap::from([("a".to_string(), 0), ("b".to_string(), 1)]),
        count: 2,
        start: 0.0,
        end: 100.0,
    };
    assert_eq!(band.map(&P::Band("b".into(), 0.5)), Some(75.0));
    assert_eq!(band.map(&P::Band("c".into(), 0.5)), None);
    assert_eq!(band.map(&P::Num(1.0, 0.0)), None);
    assert_eq!(band.map(&P::Frac(1.0)), Some(100.0));
}

// Legends.

#[test]
fn legend_symbols_follow_the_mark() {
    let legend_fills = |mark: &str| {
        let f = figure(json!({"data": values(), "mark": mark, "encoding": {
            "x": {"field": "abundance"}, "y": {"field": "abundance"},
            "text": {"field": "taxon"}, "color": {"field": "site"}}}));
        let side = 40f64.sqrt();
        let squares = f
            .shapes
            .iter()
            .filter(|s| {
                matches!(s, Shape::Rect { width, fill: Some(c), .. }
                if close(*width, side) && *c == axes::GROUP_COLORS[0])
            })
            .count();
        let dots = circles(&f)
            .iter()
            .filter(|c| close(c.2, side / 2.0) && c.3 == Some(axes::GROUP_COLORS[0]))
            .count();
        (squares, dots)
    };
    assert_eq!(legend_fills("square"), (1, 0));
    assert_eq!(legend_fills("circle"), (0, 1));
    assert_eq!(legend_fills("text"), (0, 1));
}

#[test]
fn a_long_legend_is_cut_short() {
    let data: Vec<Value> = (0..65)
        .map(|i| json!({"i": i, "name": format!("c{i:02}")}))
        .collect();
    let f = figure(
        json!({"data": {"values": data}, "mark": "point", "encoding": {
        "x": {"field": "i"}, "y": {"field": "i"}, "color": {"field": "name"}}}),
    );
    let t = texts(&f);
    assert!(t.contains(&"c59".to_string()) && !t.contains(&"c60".to_string()));
    assert!(t.contains(&"and 5 more".to_string()));
}

// Text, rules and ticks.

#[test]
fn text_marks_and_their_style() {
    let styles = |mark: Value, text: Option<Value>| {
        let mut encoding = json!({"x": {"field": "taxon"}, "y": {"field": "abundance"}});
        if let Some(t) = text {
            encoding["text"] = t;
        }
        let built = draw(json!({"data": values(), "mark": mark, "encoding": encoding})).unwrap();
        let marks: Vec<(String, f64, f64, TextStyle)> = styled_texts(&built.figure)
            .into_iter()
            .filter(|t| t.0 == "hi" || t.0 == "★")
            .collect();
        (marks, built.figure.regions)
    };
    let (marks, regions) = styles(
        json!({"type": "text", "text": "hi", "align": "left", "baseline": "top",
               "angle": 30, "fontSize": 14, "dx": 3}),
        None,
    );
    assert_eq!(marks.len(), 3);
    let s = marks[0].3;
    assert_eq!(
        (s.h_align, s.v_align, s.rotation, s.size),
        (HAlign::Left, VAlign::Top, -30.0, 14.0)
    );
    assert_eq!(s.color, Color::BLACK);
    // The tooltip's area begins at the text, which is left-aligned.
    assert!(close(regions[0].x, marks[0].1));
    let (marks, regions) = styles(
        json!({"type": "text", "align": "right", "baseline": "bottom", "color": "red"}),
        Some(json!({"value": "★"})),
    );
    let s = marks[0].3;
    assert_eq!((s.h_align, s.v_align), (HAlign::Right, VAlign::Bottom));
    assert_eq!(s.color, Color::rgb(255, 0, 0));
    assert!(close(regions[0].x + regions[0].width, marks[0].1));
    let (marks, _) = styles(
        json!({"type": "text", "text": "hi", "baseline": "alphabetic"}),
        None,
    );
    assert_eq!(
        (marks[0].3.h_align, marks[0].3.v_align),
        (HAlign::Center, VAlign::Baseline)
    );
    // A mark without text draws nothing.
    let (marks, regions) = styles(json!("text"), None);
    assert!(marks.is_empty() && regions.is_empty());

    // Empty labels are left out.
    let built = draw(json!({
        "data": {"values": [{"t": "A", "v": 1, "l": "one"}, {"t": "B", "v": 2, "l": ""}]},
        "mark": "text",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v"}, "text": {"field": "l"}}
    }))
    .unwrap();
    assert_eq!(built.figure.regions.len(), 1);
    assert_eq!(
        texts(&built.figure).iter().filter(|t| *t == "one").count(),
        1
    );
}

#[test]
fn rules_across_the_plot_between_points_and_across_bands() {
    let data = json!({"values": [{"a": 1, "b": 1}, {"a": 4, "b": 3}]});
    let with_rule = |rule: Value| {
        figure(json!({"data": data, "layer": [
            {"mark": "circle", "encoding": {"x": {"field": "a"}, "y": {"field": "b"}}},
            {"mark": "rule", "encoding": rule}
        ]}))
    };
    // At an x: from the bottom of the plot to its top (once for each row
    // of the data, as in Vega-Lite).
    let f = with_rule(json!({"x": {"datum": 2}}));
    let r = segments_of(&f, Color::BLACK);
    assert_eq!(r.len(), 2);
    assert!(
        close(r[0].0, r[0].2) && close((r[0].1 - r[0].3).abs(), 220.0),
        "{r:?}"
    );
    // From (x, y) to (x2, y): between the points at a = 1 and a = 4.
    let f = with_rule(json!({"x": {"datum": 1}, "x2": {"datum": 4}, "y": {"datum": 2}}));
    let r = segments_of(&f, Color::BLACK);
    let c = circles(&f);
    assert!(close(r[0].0, c[0].0) && close(r[0].2, c[1].0) && close(r[0].1, r[0].3));

    // At a category: across its band (0.8 of 60 points).
    let f = figure(
        json!({"data": values(), "mark": {"type": "rule", "strokeWidth": 2},
        "encoding": {"x": {"field": "taxon"}, "y": {"field": "abundance"}}}),
    );
    let r = segments_of(&f, Color::BLACK);
    assert_eq!(r.len(), 3);
    assert!(r
        .iter()
        .all(|s| close(s.2 - s.0, 48.0) && close(s.1, s.3) && s.4.width == 2.0));
    let f = figure(json!({"data": values(), "mark": "rule",
        "encoding": {"y": {"field": "taxon"}, "x": {"field": "abundance"}}}));
    let r = segments_of(&f, Color::BLACK);
    assert_eq!(r.len(), 3);
    assert!(r
        .iter()
        .all(|s| close(s.0, s.2) && close((s.3 - s.1).abs(), 0.8 * 44.0)));
}

#[test]
fn a_rule_alone_takes_its_axis_from_its_datum() {
    let f = figure(json!({"data": values(), "mark": "rule",
        "encoding": {"y": {"datum": 4, "axis": {"title": "Limit"}}}}));
    let r = segments_of(&f, Color::BLACK);
    assert_eq!(r.len(), 3);
    assert!(close(r[0].2 - r[0].0, 300.0) && close(r[0].1, r[0].3));
    assert!(texts(&f).contains(&"Limit".to_string()));
}

#[test]
fn ticks_lie_across_their_band_or_the_plot() {
    let ticks = |encoding: Value, mark: Value| {
        segments_of(
            &figure(json!({"data": values(), "mark": mark, "encoding": encoding})),
            DEFAULT_COLOR,
        )
    };
    // Along a band: half of it (60 points).
    let t = ticks(
        json!({"x": {"field": "taxon"}, "y": {"field": "abundance"}}),
        json!({"type": "tick", "thickness": 2}),
    );
    assert_eq!(t.len(), 3);
    assert!(t
        .iter()
        .all(|s| close(s.2 - s.0, 30.0) && close(s.1, s.3) && s.4.width == 2.0));
    // Across a band of y (44 points).
    let t = ticks(
        json!({"y": {"field": "taxon"}, "x": {"field": "abundance"}}),
        json!("tick"),
    );
    assert!(t
        .iter()
        .all(|s| close(s.0, s.2) && close((s.3 - s.1).abs(), 22.0)));
    // With one axis only: a fifth of the plot across, in the middle.
    let t = ticks(json!({"x": {"field": "abundance"}}), json!("tick"));
    assert!(t
        .iter()
        .all(|s| close(s.0, s.2) && close((s.3 - s.1).abs(), 44.0)));
    let t = ticks(json!({"y": {"field": "abundance"}}), json!("tick"));
    assert!(t
        .iter()
        .all(|s| close(s.1, s.3) && close((s.2 - s.0).abs(), 60.0)));
}

// Lines and areas.

#[test]
fn lines_down_a_band_axis_and_their_tooltips() {
    let built = draw(
        json!({"data": {"name": "profile"}, "mark": "line", "encoding": {
        "y": {"field": "sample"}, "x": {"field": "count"}, "color": {"field": "feature"}}}),
    )
    .unwrap();
    let three: Vec<Vec<(f64, f64)>> = lines(&built.figure)
        .into_iter()
        .filter(|(p, _)| p.len() == 3)
        .map(|(p, _)| p)
        .collect();
    assert_eq!(three.len(), 2);
    // In order down the axis, not across it.
    assert!(three.iter().all(|p| p[0].1 < p[1].1 && p[1].1 < p[2].1));
    assert_eq!(built.figure.regions.len(), 6);
    assert!(built.figure.regions.iter().any(|r| r.item == "Prevotella"
        && r.tooltip.contains("sample: s2")
        && r.tooltip.contains("count: 40")));

    // No tooltips: no regions.
    let built = draw(
        json!({"data": {"name": "profile"}, "mark": "line", "encoding": {
        "x": {"field": "sample"}, "y": {"field": "count"}, "color": {"field": "feature"},
        "tooltip": null}}),
    )
    .unwrap();
    assert!(built.figure.regions.is_empty());
}

#[test]
fn a_line_skips_rows_without_a_place() {
    let f = figure(json!({
        "data": {"values": [{"s": "a", "v": 1}, {"s": null, "v": 2}, {"s": "b", "v": 3}]},
        "mark": "line",
        "encoding": {"x": {"field": "s"}, "y": {"field": "v"}}
    }));
    let l: Vec<usize> = lines(&f)
        .into_iter()
        .filter(|(_, s)| s.color == DEFAULT_COLOR)
        .map(|(p, _)| p.len())
        .collect();
    assert_eq!(l, [2]);
    // None of its points has a place: it is left out, with a note.
    let built = draw(json!({
        "data": {"values": [{"x": 1, "v": 0}, {"x": 2, "v": 0}]},
        "mark": "line",
        "encoding": {"x": {"field": "x"}, "y": {"field": "v", "scale": {"type": "log"}}, "tooltip": null}
    }))
    .unwrap();
    assert!(lines(&built.figure)
        .iter()
        .all(|(_, s)| s.color != DEFAULT_COLOR));
    assert!(has_note(&built, "1 marks were left out"));
}

#[test]
fn areas_between_two_values_and_overlapping_areas() {
    let ring = |f: &Figure| -> Vec<Vec<(f64, f64)>> {
        f.shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Area { rings, .. } => Some(rings[0].clone()),
                _ => None,
            })
            .collect()
    };
    let data = json!({"values": [{"x": 1, "lo": 1, "hi": 3}, {"x": 2, "lo": 2, "hi": 5}]});
    // Between y and y2: the lower edge follows y2.
    let f = figure(json!({"data": data, "mark": "area", "encoding": {
        "x": {"field": "x"}, "y": {"field": "hi"}, "y2": {"field": "lo"}}}));
    let r = &ring(&f)[0];
    assert_eq!(r.len(), 4);
    assert!(!close(r[2].1, r[3].1), "{r:?}");
    // Down to the base otherwise.
    let f = figure(json!({"data": data, "mark": "area", "encoding": {
        "x": {"field": "x"}, "y": {"field": "hi"}}}));
    let r = &ring(&f)[0];
    assert!(close(r[2].1, r[3].1), "{r:?}");

    // Areas of several groups that are not stacked are see-through.
    let alpha = |stack: Value| {
        let f = figure(
            json!({"data": {"name": "profile"}, "mark": "area", "encoding": {
            "x": {"field": "sample"}, "y": {"field": "count", "stack": stack},
            "color": {"field": "feature"}}}),
        );
        f.shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Area { fill, .. } => Some(fill.a),
                _ => None,
            })
            .collect::<Vec<u8>>()
    };
    assert_eq!(alpha(Value::Null), [153, 153]);
    assert_eq!(alpha(json!(true)), [255, 255]);
}

#[test]
fn areas_are_drawn_along_x_only() {
    let built = draw(
        json!({"data": {"name": "profile"}, "mark": "area", "encoding": {
        "y": {"field": "sample"}, "x": {"field": "count"}}}),
    )
    .unwrap();
    assert!(has_note(&built, "areas are drawn along the x axis only"));
    assert!(!built
        .figure
        .shapes
        .iter()
        .any(|s| matches!(s, Shape::Area { .. })));
    // An area with one placed point cannot be drawn.
    let built = draw(json!({
        "data": {"values": [{"x": 1, "v": 0}, {"x": 2, "v": 5}]},
        "mark": "area",
        "encoding": {"x": {"field": "x"}, "y": {"field": "v", "scale": {"type": "log"}}, "tooltip": null}
    }))
    .unwrap();
    assert!(has_note(&built, "1 marks were left out"));
}

// Box plots and error bars.

#[test]
fn box_plots_lie_along_either_axis() {
    let heights = |encoding: Value, mark: Value| {
        let built =
            draw(json!({"data": {"name": "profile"}, "mark": mark, "encoding": encoding})).unwrap();
        built
            .figure
            .regions
            .iter()
            .filter(|r| r.tooltip.contains("median"))
            .map(|r| (r.width, r.height))
            .collect::<Vec<_>>()
    };
    // Along y: 0.4 of a band of 66 points high.
    for mark in [
        json!("boxplot"),
        json!({"type": "boxplot", "orient": "horizontal"}),
    ] {
        let boxes = heights(
            json!({"y": {"field": "feature"}, "x": {"field": "proportion"}}),
            mark,
        );
        assert_eq!(boxes.len(), 2);
        assert!(boxes.iter().all(|b| close(b.1, 0.4 * 66.0)), "{boxes:?}");
    }
    let boxes = heights(
        json!({"x": {"field": "feature"}, "y": {"field": "proportion"}}),
        json!({"type": "boxplot", "orient": "vertical"}),
    );
    assert!(boxes.iter().all(|b| close(b.0, 0.4 * 90.0)), "{boxes:?}");
}

#[test]
fn box_plots_side_by_side_within_a_band() {
    let built = draw(
        json!({"data": {"name": "profile"}, "mark": "boxplot", "encoding": {
        "x": {"field": "feature"}, "y": {"field": "proportion"},
        "xOffset": {"field": "group"}, "color": {"field": "group"}}}),
    )
    .unwrap();
    let boxes: Vec<_> = built
        .figure
        .regions
        .iter()
        .filter(|r| r.tooltip.contains("median"))
        .collect();
    assert_eq!(boxes.len(), 4);
    // Half as wide as a box alone in its band, and each group in its own
    // place.
    assert!(boxes.iter().all(|b| close(b.width, 0.2 * 90.0)));
    let gut = boxes
        .iter()
        .find(|b| b.tooltip.contains("feature: Bacteroides") && b.tooltip.contains("group: Gut"))
        .unwrap();
    let skin = boxes
        .iter()
        .find(|b| b.tooltip.contains("feature: Bacteroides") && b.tooltip.contains("group: Skin"))
        .unwrap();
    assert!(gut.x + gut.width <= skin.x);
    assert_eq!(gut.item, "Bacteroides");
    // In the groups' colors: two boxes each, and a swatch in the legend.
    assert_eq!(rects_of(&built.figure, Color::rgb(1, 2, 3)).len(), 3);
    assert_eq!(rects_of(&built.figure, Color::rgb(4, 5, 6)).len(), 3);
}

#[test]
fn box_plot_whiskers_and_outliers() {
    let data = json!({"values": [
        {"g": "A", "v": 1, "sample": "s1"}, {"g": "A", "v": 2, "sample": "s2"},
        {"g": "A", "v": 3, "sample": "s3"}, {"g": "A", "v": 4, "sample": "s4"},
        {"g": "A", "v": 100, "sample": "s5"}, {"g": "A", "v": null, "sample": "s6"},
        {"g": null, "v": 3, "sample": "s7"}, {"g": "B", "v": null, "sample": "s8"}
    ]});
    let draw_box = |mark: Value| {
        draw(json!({"data": data, "mark": mark, "encoding": {
            "x": {"field": "g"}, "y": {"field": "v"}}}))
        .unwrap()
    };
    let built = draw_box(json!("boxplot"));
    let tips: Vec<&str> = built
        .figure
        .regions
        .iter()
        .map(|r| r.tooltip.as_str())
        .collect();
    // One box (no box for a missing category or one without values), and
    // the value beyond 1.5 interquartile ranges drawn on its own.
    assert_eq!(tips.len(), 2, "{tips:?}");
    assert!(tips[0].contains(
        "maximum: 100\nthird quartile: 4\nmedian: 3\nfirst quartile: 2\nminimum: 1\nsamples: 5"
    ));
    assert_eq!(tips[1], "s5\nv: 100");
    let outliers: Vec<_> = circles(&built.figure)
        .into_iter()
        .filter(|c| close(c.2, 2.0))
        .collect();
    assert_eq!(outliers.len(), 1);
    let t = texts(&built.figure);
    assert!(
        !t.contains(&"B".to_string()) && !t.contains(&"null".to_string()),
        "{t:?}"
    );

    // Whiskers to the extremes: no outliers.
    let built = draw_box(json!({"type": "boxplot", "extent": "min-max"}));
    assert_eq!(built.figure.regions.len(), 1);
    // Whiskers reach as far as the last value within k interquartile
    // ranges: 100 is within 50.
    let built = draw_box(json!({"type": "boxplot", "extent": 50}));
    assert_eq!(built.figure.regions.len(), 1);
}

#[test]
fn error_bars_of_each_extent() {
    // Bacteroides: 40, 20 and 25; Prevotella: 60, 80 and 75.
    let tooltips = |mark: Value| {
        let built = draw(
            json!({"data": {"name": "profile"}, "mark": mark, "encoding": {
            "x": {"field": "feature"}, "y": {"field": "proportion"}}}),
        )
        .unwrap();
        let tips: Vec<String> = built
            .figure
            .regions
            .iter()
            .map(|r| r.tooltip.clone())
            .collect();
        (tips, built.notes, built.figure)
    };
    let bacteroides = [40.0, 20.0, 25.0];
    let mean = bacteroides.iter().sum::<f64>() / 3.0;
    let sd = (bacteroides.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 2.0).sqrt();
    let f = data::format_number;
    let (tips, _, _) = tooltips(json!("errorbar"));
    assert_eq!(
        tips[0],
        format!(
            "feature: Bacteroides\nmean ± standard error of proportion\nmean: {}, from {} to {}, n = 3",
            f(mean),
            f(mean - sd / 3f64.sqrt()),
            f(mean + sd / 3f64.sqrt())
        )
    );
    let (tips, notes, _) = tooltips(json!({"type": "errorbar", "extent": "ci"}));
    let half = 1.96 * sd / 3f64.sqrt();
    assert!(tips[0].contains(&format!(
        "mean ± 1.96 standard errors of proportion\nmean: {}, from {} to {}",
        f(mean),
        f(mean - half),
        f(mean + half)
    )));
    assert!(notes.iter().any(|n| n.contains("a normal approximation")));
    let (tips, _, _) = tooltips(json!({"type": "errorbar", "extent": "iqr"}));
    assert!(
        tips[0]
            .contains("median and quartiles of proportion\nmedian: 25, from 22.5 to 32.5, n = 3"),
        "{tips:?}"
    );
    // The bar is a line in the color of the mark, with ticks at its ends.
    let (_, _, figure) = tooltips(json!({"type": "errorbar", "color": "red", "ticks": true}));
    assert_eq!(segments_of(&figure, Color::rgb(255, 0, 0)).len(), 6);

    // One value: no spread.
    let built = draw(json!({"data": values(), "mark": "errorbar", "encoding": {
        "x": {"field": "taxon"}, "y": {"field": "abundance"}}}))
    .unwrap();
    assert!(built.figure.regions[0]
        .tooltip
        .ends_with("mean: 3, from 3 to 3, n = 1"));
}

#[test]
fn error_bars_of_values_given() {
    let data = json!({"values": [
        {"t": "A", "m": 5, "lo": 3, "hi": 8, "e": 2, "e2": -1, "c": "p"},
        {"t": "B", "m": 4, "lo": null, "hi": 2, "e": null, "e2": 1, "c": "q"},
        {"t": "C", "m": null, "lo": 1, "hi": null, "e": 1, "e2": 1, "c": "q"}
    ]});
    let tips = |encoding: Value, mark: Value| {
        let f = figure(json!({"data": data, "mark": mark, "encoding": encoding}));
        let tips: Vec<String> = f.regions.iter().map(|r| r.tooltip.clone()).collect();
        (tips, f)
    };
    // From y to y2; rows without both are left out.
    let (t, f) = tips(
        json!({"x": {"field": "t"}, "y": {"field": "lo"}, "y2": {"field": "hi"}}),
        json!("errorbar"),
    );
    assert_eq!(t, ["A\nlo: 3\nfrom 3 to 8"]);
    assert_eq!(segments_of(&f, Color::BLACK).len(), 1);
    // A value and its error, below by yError2 when it is given.
    let (t, _) = tips(
        json!({"x": {"field": "t"}, "y": {"field": "m"}, "yError": {"field": "e"},
               "yError2": {"field": "e2"}}),
        json!("errorbar"),
    );
    assert_eq!(t, ["A\nm: 5\nfrom 4 to 7"]);
    let (t, _) = tips(
        json!({"x": {"field": "t"}, "y": {"field": "m"}, "yError": {"field": "e"}}),
        json!("errorbar"),
    );
    assert_eq!(t, ["A\nm: 5\nfrom 3 to 7"]);
    // Along x, colored by a field, with ticks.
    let (t, f) = tips(
        json!({"y": {"field": "t"}, "x": {"field": "m"}, "xError": {"field": "e"},
               "color": {"field": "c"}}),
        json!({"type": "errorbar", "ticks": true}),
    );
    assert_eq!(t, ["A\nm: 5\nfrom 3 to 7"]);
    let bars = segments_of(&f, axes::GROUP_COLORS[0]);
    assert_eq!(bars.len(), 3);
    assert!(close(bars[0].1, bars[0].3), "horizontal: {bars:?}");
}

#[test]
fn summaries_need_a_value_field() {
    assert_eq!(
        error(json!({"data": {"name": "profile"}, "mark": "boxplot",
            "encoding": {"x": {"field": "feature"}}})),
        "a boxplot needs a quantitative y field"
    );
    assert!(
        error(json!({"data": {"name": "profile"}, "mark": "errorbar",
        "encoding": {"y": {"field": "feature"}, "x": {"aggregate": "count"}}}))
        .contains("needs a quantitative x field")
    );
}

// Limits.

#[test]
fn too_many_marks_are_refused() {
    let mut table = Table::new(vec!["v".to_string()]);
    table.rows = (0..=MAX_MARKS).map(|i| vec![Cell::Num(i as f64)]).collect();
    let tables = HashMap::from([("big".to_string(), Arc::new(table))]);
    let spec = json!({"data": {"name": "big"}, "mark": "tick", "encoding": {"x": {"field": "v"}}});
    assert_eq!(
        draw_with(spec, tables).err().unwrap(),
        "the plot would draw more than 200000 marks; filter or aggregate the data first"
    );
}

#[test]
fn names_of_inline_data_are_not_listed() {
    let spec = json!({"data": {"values": [{"name": "x"}]}, "layer": [{"mark": "bar"}]});
    assert!(data_names(&spec).is_empty());
}

/// A bar with no position along its band axis fills that axis, as in
/// Vega-Lite: the single stacked bar of proportions (`x` an aggregate,
/// `color` the parts) that the refusal of `arc` recommends. (It was once
/// not drawn at all, with nothing to say why.)
#[test]
fn a_bar_without_a_band_axis_is_drawn() {
    let built = draw(json!({"data": values(), "mark": "bar", "encoding": {
        "x": {"aggregate": "sum", "field": "abundance"}, "color": {"field": "taxon"}}}))
    .unwrap();
    // One piece for each taxon, each with its tooltip.
    assert_eq!(built.figure.regions.len(), 3, "{:?}", built.notes);
    // The pieces are side by side along x, each as tall as the others.
    let mut boxes: Vec<_> = built
        .figure
        .regions
        .iter()
        .map(|r| (r.x, r.width, r.height))
        .collect();
    boxes.sort_by(|a, b| a.0.total_cmp(&b.0));
    for pair in boxes.windows(2) {
        assert!(
            (pair[0].0 + pair[0].1 - pair[1].0).abs() < 1e-6,
            "{boxes:?}"
        );
        assert!((pair[0].2 - pair[1].2).abs() < 1e-6, "{boxes:?}");
    }
}

/// A point (or text) whose category is missing is left out, as a bar of
/// a missing category and a point of a missing number are. (It was once
/// drawn in the middle of the axis, where it looked like a mark of the
/// middle category.)
#[test]
fn a_point_of_a_missing_category_is_left_out() {
    let data = json!({"values": [{"t": "A", "v": 1}, {"t": null, "v": 2}, {"t": "B", "v": 3}, {"t": "C", "v": 3}]});
    let built = draw(json!({
        "data": data,
        "mark": "point",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v"}}
    }))
    .unwrap();
    assert_eq!(circles(&built.figure).len(), 3);
    let built = draw(json!({
        "data": data,
        "mark": "text",
        "encoding": {"x": {"field": "t"}, "y": {"field": "v"}, "text": {"field": "v"}}
    }))
    .unwrap();
    assert!(
        !texts(&built.figure).iter().any(|t| t == "2"),
        "the text of the missing category is drawn"
    );
}
