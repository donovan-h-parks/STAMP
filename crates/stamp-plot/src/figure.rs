//! The backend-neutral description of a plot.
//!
//! Coordinates are in points (1/72 inch) from the top-left corner, with y
//! increasing downwards.

use crate::text;

/// An RGBA color.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const RED: Color = Color::rgb(255, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color { r, g, b, a: 255 }
    }

    /// A shade of grey from 0 (black) to 1 (white).
    pub fn grey(level: f64) -> Color {
        let v = (level.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color::rgb(v, v, v)
    }

    /// Parse `#rrggbb` or `rrggbb`.
    pub fn from_hex(hex: &str) -> Option<Color> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let channel = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Color::rgb(channel(0)?, channel(2)?, channel(4)?))
    }

    /// `#rrggbb`
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// The same color, see-through: `opacity` runs from 0 (invisible) to 1
    /// (solid).
    pub fn with_opacity(self, opacity: f64) -> Color {
        Color {
            a: (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
            ..self
        }
    }
}

/// How a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f64,
    /// Lengths of dashes and gaps; `None` for a solid line.
    pub dash: Option<(f64, f64)>,
}

impl Stroke {
    pub fn solid(color: Color, width: f64) -> Stroke {
        Stroke {
            color,
            width,
            dash: None,
        }
    }

    pub fn dashed(color: Color, width: f64, dash: f64, gap: f64) -> Stroke {
        Stroke {
            color,
            width,
            dash: Some((dash, gap)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VAlign {
    /// The anchor is at the top of capital letters.
    Top,
    /// The anchor is at the middle of capital letters.
    Middle,
    /// The anchor is on the baseline.
    Baseline,
    /// The anchor is below the descenders.
    Bottom,
}

/// Appearance and alignment of a piece of text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextStyle {
    /// Font size in points.
    pub size: f64,
    pub color: Color,
    pub h_align: HAlign,
    pub v_align: VAlign,
    /// Rotation about the anchor, in degrees counter-clockwise.
    pub rotation: f64,
}

impl TextStyle {
    pub fn new(size: f64) -> TextStyle {
        TextStyle {
            size,
            color: Color::BLACK,
            h_align: HAlign::Left,
            v_align: VAlign::Baseline,
            rotation: 0.0,
        }
    }

    pub fn align(mut self, h: HAlign, v: VAlign) -> TextStyle {
        self.h_align = h;
        self.v_align = v;
        self
    }

    pub fn color(mut self, color: Color) -> TextStyle {
        self.color = color;
        self
    }

    pub fn rotated(mut self, degrees: f64) -> TextStyle {
        self.rotation = degrees;
        self
    }

    /// Vertical distance from the anchor down to the baseline, before
    /// rotation.
    pub fn baseline_offset(&self) -> f64 {
        self.baseline_offset_in(crate::axes::fonts().family)
    }

    /// As [`TextStyle::baseline_offset`], for text set in `font`. A figure's
    /// text is set in [`Figure::font`], whatever font is in force when the
    /// figure is drawn or saved.
    pub fn baseline_offset_in(&self, font: text::PlotFont) -> f64 {
        match self.v_align {
            VAlign::Top => font.ascent(self.size),
            VAlign::Middle => font.cap_height(self.size) / 2.0,
            VAlign::Baseline => 0.0,
            VAlign::Bottom => -font.descent(self.size),
        }
    }
}

/// A drawing primitive.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A connected series of line segments.
    Line {
        points: Vec<(f64, f64)>,
        stroke: Stroke,
    },
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        fill: Option<Color>,
        stroke: Option<Stroke>,
    },
    Circle {
        cx: f64,
        cy: f64,
        radius: f64,
        fill: Option<Color>,
        stroke: Option<Stroke>,
    },
    Polygon {
        points: Vec<(f64, f64)>,
        fill: Option<Color>,
        stroke: Option<Stroke>,
    },
    Text {
        x: f64,
        y: f64,
        text: String,
        style: TextStyle,
    },
    /// A filled area without an outline: an outer ring followed by holes,
    /// any of them concave (the land of a map). `triangles` holds indices
    /// into the rings' points taken one after another, three to a
    /// triangle, for painters that cannot fill concave shapes themselves;
    /// [`Figure::area`] works them out.
    Area {
        rings: Vec<Vec<(f64, f64)>>,
        triangles: Vec<u32>,
        fill: Color,
    },
}

impl Shape {
    /// The left, top, right and bottom of a marker-like shape (a circle,
    /// polygon or rectangle); None for lines, areas and text.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        match self {
            Shape::Circle { cx, cy, radius, .. } => {
                Some((cx - radius, cy - radius, cx + radius, cy + radius))
            }
            Shape::Rect {
                x,
                y,
                width,
                height,
                ..
            } => Some((*x, *y, x + width, y + height)),
            Shape::Polygon { points, .. } if !points.is_empty() => Some(points.iter().fold(
                (
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ),
                |(l, t, r, b), &(x, y)| (l.min(x), t.min(y), r.max(x), b.max(y)),
            )),
            _ => None,
        }
    }
}

/// What the item of a [`Region`] is, so that a sample and a feature of the
/// same name can be told apart when one is clicked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ItemKind {
    /// A feature, or anything else that is not one sample (a group, a pair
    /// of samples, a test).
    #[default]
    Feature,
    /// One sample: the item is its name, as in the profile and the
    /// metadata.
    Sample,
    /// An entry of a legend: the item is its name (a group, for legends of
    /// groups), and clicking it selects the samples of that group.
    Legend,
}

/// How a sample selected elsewhere (in the Metadata table) is marked on
/// screen in an area that stands for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// A ring round a point.
    Ring,
    /// An outline round a bar or strip.
    Outline,
    /// Not marked here: all but one of the areas along a curve, so that a
    /// curve is marked once.
    None,
}

/// The radius, in points, of the dot above a highlighted sample's bar.
pub const HIGHLIGHT_DOT: f64 = 3.0;

/// The red outline, and the white line inside it, round a highlighted area.
fn highlight_outline(x: f64, y: f64, width: f64, height: f64) -> [Shape; 2] {
    let rect = |inset: f64, color: Color, stroke: f64| Shape::Rect {
        x: x - inset,
        y: y - inset,
        width: width + 2.0 * inset,
        height: height + 2.0 * inset,
        fill: None,
        stroke: Some(Stroke::solid(color, stroke)),
    };
    [rect(0.5, Color::WHITE, 1.0), rect(2.0, Color::RED, 2.0)]
}

/// How far, in points, the centre of that dot is beyond the end of the
/// bar.
pub const HIGHLIGHT_DOT_GAP: f64 = 5.0;

/// The largest area, in points across, taken for a point (a marker)
/// rather than a bar or strip: a sample's area this size or smaller, and
/// square, is marked with a ring.
const POINT_AREA: f64 = 40.0;

/// An area of the figure that belongs to one data item, for tooltips and
/// selection.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The feature (or other item) this area shows.
    pub item: String,
    /// Whether `item` is a feature (or other item) or a sample.
    pub kind: ItemKind,
    /// Text to show when the area is pointed at.
    pub tooltip: String,
    /// How a sample selected elsewhere is marked here on screen.
    pub mark: Mark,
    /// For a sample's bar: the centre of the red dot that highlights the
    /// sample, just beyond the end of its bar ([`Figure::dot_last`]);
    /// highlighted samples without one are ringed or outlined.
    pub dot: Option<(f64, f64)>,
    /// The area outlined when the item is highlighted, if larger than the
    /// area pointed at: the whole column of a heatmap's sample, whose strip
    /// alone stands for it ([`Figure::outline_last`]).
    pub outline: Option<(f64, f64, f64, f64)>,
    /// The samples the area stands for, which clicking it selects: those
    /// of an entry of a legend ([`Figure::legend_members`]; empty for a
    /// group's entry, whose samples are the group's), or all the samples at
    /// a map's place ([`Figure::members_last`]). Empty for an area of one
    /// item.
    pub members: Vec<String>,
}

impl Region {
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }
}

/// A complete plot: shapes in drawing order on a page of fixed size.
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    /// Width and height in points.
    pub width: f64,
    pub height: f64,
    pub background: Color,
    pub shapes: Vec<Shape>,
    pub regions: Vec<Region>,
    /// The areas of the entries of its legends ([`ItemKind::Legend`]), kept
    /// apart from `regions`, which hold the data the figure shows.
    pub legend: Vec<Region>,
    /// The font of all its text: the one in force when it was made.
    pub font: crate::text::PlotFont,
    /// The width and height in points that the plot's settings set, which
    /// the figure is held to ([`crate::axes::fitted`]): it is no larger.
    /// `None` for a width or height that follows what is drawn, and for a
    /// figure that was not fitted.
    pub set_size: (Option<f64>, Option<f64>),
    /// The color of a border along the edges of the figure, shown on
    /// screen to mark where the figure ends ([`Figure::border`]). It is
    /// not one of `shapes`, and the SVG, PNG and PDF written of a figure
    /// leave it out.
    pub border: Option<Color>,
}

impl Figure {
    /// Move everything drawn (and every region) by (`dx`, `dy`).
    pub fn translate(&mut self, dx: f64, dy: f64) {
        let shift = |points: &mut Vec<(f64, f64)>| {
            for (x, y) in points.iter_mut() {
                *x += dx;
                *y += dy;
            }
        };
        for shape in &mut self.shapes {
            match shape {
                Shape::Line { points, .. } | Shape::Polygon { points, .. } => shift(points),
                Shape::Rect { x, y, .. } | Shape::Text { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                Shape::Circle { cx, cy, .. } => {
                    *cx += dx;
                    *cy += dy;
                }
                Shape::Area { rings, .. } => rings.iter_mut().for_each(shift),
            }
        }
        for region in self.regions.iter_mut().chain(&mut self.legend) {
            region.x += dx;
            region.y += dy;
            if let Some((x, y)) = &mut region.dot {
                *x += dx;
                *y += dy;
            }
            if let Some((x, y, _, _)) = &mut region.outline {
                *x += dx;
                *y += dy;
            }
        }
    }

    /// The same figure on no background: an image of it is transparent
    /// wherever nothing is drawn (the plot areas, legends and labels keep
    /// their own colors).
    pub fn without_background(mut self) -> Figure {
        self.background.a = 0;
        self
    }

    /// Whether the figure has a background (see
    /// [`Figure::without_background`]).
    pub fn has_background(&self) -> bool {
        self.background.a != 0
    }

    /// Whether any text of the figure has characters that only the bundled
    /// fallback font has (see [`crate::text::FALLBACK_FAMILY`]).
    pub fn needs_fallback_font(&self) -> bool {
        self.shapes.iter().any(|shape| match shape {
            Shape::Text { text, .. } => self.font.needs_fallback(text),
            _ => false,
        })
    }

    /// Replace colors throughout the figure. `map` is given each color
    /// and whether it is the fill of a shape (as opposed to a line, an
    /// outline or text), and returns the color to use instead.
    pub fn map_colors(&mut self, map: impl Fn(Color, bool) -> Color) {
        for shape in &mut self.shapes {
            match shape {
                Shape::Line { stroke, .. } => stroke.color = map(stroke.color, false),
                Shape::Rect { fill, stroke, .. }
                | Shape::Circle { fill, stroke, .. }
                | Shape::Polygon { fill, stroke, .. } => {
                    if let Some(fill) = fill {
                        *fill = map(*fill, true);
                    }
                    if let Some(stroke) = stroke {
                        stroke.color = map(stroke.color, false);
                    }
                }
                Shape::Text { style, .. } => style.color = map(style.color, false),
                Shape::Area { fill, .. } => *fill = map(*fill, true),
            }
        }
    }

    pub fn new(width: f64, height: f64) -> Figure {
        Figure {
            width,
            height,
            background: Color::WHITE,
            shapes: Vec::new(),
            regions: Vec::new(),
            legend: Vec::new(),
            font: crate::axes::fonts().family,
            set_size: (None, None),
            border: None,
        }
    }

    /// A figure of the size in inches its plot's settings ask for (with
    /// the room [`crate::axes::fitted`] adds while it fits the plot to its
    /// margins).
    pub fn with_size_inches(width: f64, height: f64) -> Figure {
        Figure::new(
            crate::axes::set_width(width),
            crate::axes::set_height(height),
        )
    }

    pub fn line(&mut self, points: &[(f64, f64)], stroke: Stroke) {
        self.shapes.push(Shape::Line {
            points: points.to_vec(),
            stroke,
        });
    }

    pub fn rect(
        &mut self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        fill: Option<Color>,
        stroke: Option<Stroke>,
    ) {
        self.shapes.push(Shape::Rect {
            x,
            y,
            width,
            height,
            fill,
            stroke,
        });
    }

    pub fn circle(
        &mut self,
        cx: f64,
        cy: f64,
        radius: f64,
        fill: Option<Color>,
        stroke: Option<Stroke>,
    ) {
        self.shapes.push(Shape::Circle {
            cx,
            cy,
            radius,
            fill,
            stroke,
        });
    }

    /// A filled area: `rings[0]` is its outline and any further rings are
    /// holes in it. Rings of fewer than three points are ignored.
    pub fn area(&mut self, rings: Vec<Vec<(f64, f64)>>, fill: Color) {
        let rings: Vec<Vec<(f64, f64)>> = rings.into_iter().filter(|r| r.len() >= 3).collect();
        if rings.is_empty() {
            return;
        }
        let mut holes = Vec::new();
        let mut count = 0u32;
        for ring in &rings {
            if count > 0 {
                holes.push(count);
            }
            count += ring.len() as u32;
        }
        let mut triangles = Vec::new();
        earcut::Earcut::new().earcut(
            rings.iter().flatten().map(|&(x, y)| [x, y]),
            &holes,
            &mut triangles,
        );
        self.shapes.push(Shape::Area {
            rings,
            triangles,
            fill,
        });
    }

    pub fn text(&mut self, x: f64, y: f64, text: impl Into<String>, style: TextStyle) {
        self.shapes.push(Shape::Text {
            x,
            y,
            text: text.into(),
            style,
        });
    }

    /// An area that shows a feature (or another item that is not a
    /// sample).
    pub fn region(&mut self, x: f64, y: f64, width: f64, height: f64, item: &str, tooltip: String) {
        self.regions.push(Region {
            x,
            y,
            width,
            height,
            item: item.to_string(),
            kind: ItemKind::Feature,
            tooltip,
            mark: if width <= POINT_AREA && (width - height).abs() < 0.5 {
                Mark::Ring
            } else {
                Mark::Outline
            },
            dot: None,
            outline: None,
            members: Vec::new(),
        });
    }

    /// An area that shows one sample, named `sample` as in the profile.
    pub fn sample_region(
        &mut self,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        sample: &str,
        tooltip: String,
    ) {
        self.region(x, y, width, height, sample, tooltip);
        if let Some(region) = self.regions.last_mut() {
            region.kind = ItemKind::Sample;
        }
    }

    /// The area of an entry of a legend, named `name`: clicking a group's
    /// entry selects its samples. Not marked, and without a tooltip.
    pub fn legend_region(&mut self, x: f64, y: f64, width: f64, height: f64, name: &str) {
        self.legend.push(Region {
            x,
            y,
            width,
            height,
            item: name.to_string(),
            kind: ItemKind::Legend,
            tooltip: String::new(),
            mark: Mark::None,
            dot: None,
            outline: None,
            members: Vec::new(),
        });
    }

    /// The samples the area added last stands for, when more than its own
    /// item (a map's marker, where several samples share a place).
    pub fn members_last(&mut self, samples: Vec<String>) {
        if let Some(region) = self.regions.last_mut() {
            region.members = samples;
        }
    }

    /// Give the entries of a legend drawn since the legend had `first`
    /// areas the samples they stand for: `entries` holds, in the order they
    /// were drawn, each entry's name and samples.
    pub fn legend_members(&mut self, first: usize, entries: Vec<(String, Vec<String>)>) {
        let mut entries = entries.into_iter();
        for region in self.legend.iter_mut().skip(first) {
            if let Some((_, samples)) = entries.by_ref().find(|(name, _)| *name == region.item) {
                region.members = samples;
            }
        }
    }

    /// Highlight the sample of the area added last, its bar, with a red
    /// dot centred at (`x`, `y`), just beyond the end of the bar.
    pub fn dot_last(&mut self, x: f64, y: f64) {
        if let Some(region) = self.regions.last_mut() {
            region.dot = Some((x, y));
        }
    }

    /// Outline this area (x, y, width, height) rather than the area added
    /// last when its item is highlighted.
    pub fn outline_last(&mut self, x: f64, y: f64, width: f64, height: f64) {
        if let Some(region) = self.regions.last_mut() {
            region.outline = Some((x, y, width, height));
        }
    }

    /// Outline an area as highlighted items are outlined: in red, with a
    /// thin white line inside to set it off from what it surrounds.
    pub fn outline_highlighted(&mut self, x: f64, y: f64, width: f64, height: f64) {
        self.shapes.extend(highlight_outline(x, y, width, height));
    }

    /// How a selected item is marked on screen in the area added last.
    pub fn mark_last(&mut self, mark: Mark) {
        if let Some(region) = self.regions.last_mut() {
            region.mark = mark;
        }
    }

    /// Make every area a feature's (or another item's) rather than a
    /// sample's: for plots whose marks a caller knows stand for something
    /// else, such as pairs of samples.
    pub fn regions_not_samples(&mut self) {
        for region in &mut self.regions {
            region.kind = ItemKind::Feature;
        }
    }

    /// Highlight the samples named in red, in the areas that stand for
    /// them: a red ring round a point, with the point and anything else
    /// drawn within its area drawn again above whatever covers it, or a red
    /// outline round a bar or strip. Unlike the marks of a selection,
    /// which only the screen shows, these are part of the figure and of
    /// the images saved of it.
    pub fn highlight_samples(&mut self, samples: &[String]) {
        self.highlight(ItemKind::Sample, samples);
    }

    /// Highlight the features named as [`Figure::highlight_samples`]
    /// highlights samples, in their areas (a red outline round a row of
    /// the group heatmap): for plots that do not draw highlighted features
    /// themselves.
    pub fn highlight_features(&mut self, features: &[String]) {
        self.highlight(ItemKind::Feature, features);
    }

    fn highlight(&mut self, kind: ItemKind, items: &[String]) {
        if items.is_empty() {
            return;
        }
        let items: std::collections::HashSet<&str> = items.iter().map(String::as_str).collect();
        let white = |width| Some(Stroke::solid(Color::WHITE, width));
        let red = |width| Some(Stroke::solid(Color::RED, width));
        let mut added = Vec::new();
        for region in self
            .regions
            .iter()
            .filter(|r| r.kind == kind && items.contains(r.item.as_str()))
        {
            let (x, y, width, height) =
                region
                    .outline
                    .unwrap_or((region.x, region.y, region.width, region.height));
            if let Some((cx, cy)) = region.dot {
                added.push(Shape::Circle {
                    cx,
                    cy,
                    radius: HIGHLIGHT_DOT,
                    fill: Some(Color::RED),
                    stroke: None,
                });
                continue;
            }
            match region.mark {
                Mark::Ring => {
                    let within = |(left, top, right, bottom): (f64, f64, f64, f64)| {
                        left >= x - 0.5
                            && top >= y - 0.5
                            && right <= x + width + 0.5
                            && bottom <= y + height + 0.5
                    };
                    added.extend(
                        self.shapes
                            .iter()
                            .filter(|shape| shape.bounds().is_some_and(within))
                            .cloned(),
                    );
                    let (cx, cy, radius) = (x + width / 2.0, y + height / 2.0, width / 2.0);
                    added.push(Shape::Circle {
                        cx,
                        cy,
                        radius: radius + 0.75,
                        fill: None,
                        stroke: white(1.5),
                    });
                    added.push(Shape::Circle {
                        cx,
                        cy,
                        radius: radius + 2.5,
                        fill: None,
                        stroke: red(2.0),
                    });
                }
                Mark::Outline => added.extend(highlight_outline(x, y, width, height)),
                Mark::None => {}
            }
        }
        self.shapes.extend(added);
    }

    /// The topmost region containing a point: an entry of a legend, which
    /// is drawn over the data, or else the last region of the data.
    pub fn region_at(&self, x: f64, y: f64) -> Option<&Region> {
        let inside = |r: &&Region| r.contains(x, y);
        (self.legend.iter().rev().find(inside)).or_else(|| self.regions.iter().rev().find(inside))
    }

    /// A small figure carrying only a message, for when there is nothing to
    /// plot.
    /// Give the figure a border one point wide along its edges, for the
    /// screen only: it shows where the figure ends, and is no part of the
    /// images saved of the figure.
    pub fn border(&mut self, color: Color) {
        self.border = Some(color);
    }

    /// The border as a shape, for a painter that shows it: a rectangle
    /// just inside the edges, to be drawn over everything else.
    pub fn border_shape(&self) -> Option<Shape> {
        const WIDTH: f64 = 1.0;
        self.border.map(|color| Shape::Rect {
            x: WIDTH / 2.0,
            y: WIDTH / 2.0,
            width: self.width - WIDTH,
            height: self.height - WIDTH,
            fill: None,
            stroke: Some(Stroke::solid(color, WIDTH)),
        })
    }

    pub fn message(text: &str) -> Figure {
        // Not `with_size_inches`: a message is the same size whatever room
        // the plot it stands for was being given.
        let mut figure = Figure::new(6.0 * 72.0, 4.0 * 72.0);
        let style = TextStyle::new(8.0).align(HAlign::Center, VAlign::Middle);
        // One line of text for each line of the message, centred together.
        let lines: Vec<&str> = text.lines().collect();
        let spacing = 8.0 * 1.4;
        let first = figure.height / 2.0 - spacing * (lines.len().max(1) - 1) as f64 / 2.0;
        for (i, &line) in lines.iter().enumerate() {
            let y = first + spacing * i as f64;
            figure.text(figure.width / 2.0, y, line, style);
        }
        figure
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The border lies just inside the edges, one point wide, and leaves
    /// the figure as it was: it is for the screen, not one of the shapes,
    /// and the SVG, PNG and PDF written of the figure are the same with
    /// it and without.
    #[test]
    fn a_border_is_shown_on_screen_and_left_out_of_saved_images() {
        let mut plain = Figure::new(200.0, 100.0);
        plain.rect(10.0, 10.0, 50.0, 50.0, Some(Color::BLACK), None);
        assert_eq!(plain.border_shape(), None);
        let mut figure = plain.clone();
        let color = Color::rgb(10, 20, 30);
        figure.border(color);
        assert_eq!((figure.width, figure.height), (200.0, 100.0));
        assert_eq!(figure.shapes, plain.shapes);
        assert_eq!(
            figure.border_shape(),
            Some(Shape::Rect {
                x: 0.5,
                y: 0.5,
                width: 199.0,
                height: 99.0,
                fill: None,
                stroke: Some(Stroke::solid(color, 1.0)),
            })
        );
        let svg = crate::svg::to_svg(&figure);
        assert!(!svg.contains("#0a141e"), "{svg}");
        use crate::export::{export, Format};
        for format in [Format::Svg, Format::Png, Format::Pdf] {
            assert_eq!(
                export(&figure, format, 100.0).unwrap(),
                export(&plain, format, 100.0).unwrap(),
                "{format:?}"
            );
        }
    }

    #[test]
    fn colors() {
        assert_eq!(Color::from_hex("#80b1d3"), Some(Color::rgb(128, 177, 211)));
        assert_eq!(Color::from_hex("FDB462"), Some(Color::rgb(253, 180, 98)));
        assert_eq!(Color::rgb(128, 177, 211).to_hex(), "#80b1d3");
        assert_eq!(Color::from_hex("#12"), None);
        assert_eq!(Color::from_hex("#zzzzzz"), None);
        assert_eq!(Color::grey(0.9), Color::rgb(230, 230, 230));
    }

    #[test]
    fn concave_areas_are_triangulated() {
        let mut figure = Figure::new(10.0, 10.0);
        // An L shape, and a square with a square hole.
        figure.area(
            vec![vec![
                (0.0, 0.0),
                (2.0, 0.0),
                (2.0, 1.0),
                (1.0, 1.0),
                (1.0, 2.0),
                (0.0, 2.0),
            ]],
            Color::BLACK,
        );
        figure.area(
            vec![
                vec![(0.0, 0.0), (3.0, 0.0), (3.0, 3.0), (0.0, 3.0)],
                vec![(1.0, 1.0), (1.0, 2.0), (2.0, 2.0), (2.0, 1.0)],
            ],
            Color::BLACK,
        );
        figure.area(vec![vec![(0.0, 0.0), (1.0, 1.0)]], Color::BLACK);
        assert_eq!(figure.shapes.len(), 2);
        let area = |shape: &Shape| -> f64 {
            let Shape::Area {
                rings, triangles, ..
            } = shape
            else {
                panic!("not an area")
            };
            let points: Vec<(f64, f64)> = rings.iter().flatten().copied().collect();
            triangles
                .chunks(3)
                .map(|t| {
                    let (a, b, c) = (
                        points[t[0] as usize],
                        points[t[1] as usize],
                        points[t[2] as usize],
                    );
                    ((b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)).abs() / 2.0
                })
                .sum()
        };
        assert!((area(&figure.shapes[0]) - 3.0).abs() < 1e-12);
        assert!((area(&figure.shapes[1]) - 8.0).abs() < 1e-12);
    }

    #[test]
    fn opacity_scales_the_alpha_channel() {
        assert_eq!(Color::RED.with_opacity(0.5).a, 128);
    }

    #[test]
    fn regions() {
        let mut figure = Figure::new(100.0, 50.0);
        figure.region(0.0, 0.0, 100.0, 50.0, "all", String::new());
        figure.region(10.0, 10.0, 20.0, 20.0, "inner", String::new());
        assert_eq!(figure.region_at(15.0, 15.0).unwrap().item, "inner");
        assert_eq!(figure.region_at(50.0, 40.0).unwrap().item, "all");
        assert!(figure.region_at(150.0, 40.0).is_none());
        assert_eq!(figure.regions[0].kind, ItemKind::Feature);
        figure.sample_region(60.0, 0.0, 10.0, 10.0, "S1", "S1".to_string());
        let sample = figure.region_at(65.0, 5.0).unwrap();
        assert_eq!(
            (sample.item.as_str(), sample.kind),
            ("S1", ItemKind::Sample)
        );
        figure.regions_not_samples();
        assert_eq!(figure.regions[2].kind, ItemKind::Feature);
    }

    #[test]
    fn text_baselines() {
        let style = TextStyle::new(10.0);
        assert_eq!(style.baseline_offset(), 0.0);
        assert!(style.align(HAlign::Left, VAlign::Top).baseline_offset() > 7.0);
        assert!(style.align(HAlign::Left, VAlign::Bottom).baseline_offset() < 0.0);
    }
}
