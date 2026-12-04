//! Drawing a [`Figure`] with egui, so that plots are sharp at any zoom and
//! can respond to the pointer.

use eframe::egui::{self, epaint, Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use stamp_plot::figure::{Color, Figure, HAlign, ItemKind, Mark, Shape};
use stamp_plot::text::PlotFont;

/// Name of the egui font family holding a plot font.
pub fn plot_font_family(font: PlotFont) -> FontFamily {
    FontFamily::Name(format!("stamp-plot-{}", font.key()).into())
}

/// Name of the egui font holding the bundled fallback font, which draws
/// the characters the other fonts lack (Chinese, Japanese and Korean).
pub const FALLBACK_FONT: &str = "stamp-fallback";

/// Register the plot fonts with egui, each as a family of its own, and the
/// fallback font as the last font of every family that shows names from the
/// data: the plot fonts and the interface's own (tables, tooltips, dialogs).
/// Call once at start-up.
pub fn install_plot_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // The same bytes as the plot exports use, so the font is in the program
    // once. egui centres a fallback font's line on the line of the font it
    // stands in for; this font's taller line would put its baseline about
    // 0.05 em below theirs, so it is raised by as much.
    fonts.font_data.insert(
        FALLBACK_FONT.to_owned(),
        std::sync::Arc::new(
            egui::FontData::from_static(stamp_plot::text::fallback_data()).tweak(egui::FontTweak {
                y_offset_factor: -0.05,
                ..Default::default()
            }),
        ),
    );
    for font in PlotFont::ALL {
        let name = format!("stamp-plot-{}", font.key());
        fonts.font_data.insert(
            name.clone(),
            std::sync::Arc::new(egui::FontData::from_static(font.data())),
        );
        fonts
            .families
            .insert(plot_font_family(font), vec![name, FALLBACK_FONT.to_owned()]);
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push(FALLBACK_FONT.to_owned());
    }
    crate::icons::add_to_fonts(&mut fonts);
    crate::assistant::terminal::add_to_fonts(&mut fonts);
    ctx.set_fonts(fonts);
}

fn color32(color: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

/// What the pointer did on a figure this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FigureResponse {
    /// The item under the pointer.
    pub hovered: Option<String>,
    /// The item that was clicked.
    pub clicked: Option<String>,
    /// Whether the item hovered (and clicked) is a feature or a sample.
    pub kind: ItemKind,
    /// Where the figure was drawn, and the whole area it was centred in.
    pub placement: Option<(Rect, Rect)>,
}

/// Show a figure at `scale` screen points per figure point, with tooltips for
/// its regions. The figure is centred in `space`, the room it has been given;
/// where it is larger than that room it takes the size it needs. The
/// samples and features selected (`marked`) are marked wherever the figure
/// shows them ([`mark_items`]).
pub fn show(
    ui: &mut egui::Ui,
    figure: &Figure,
    scale: f32,
    space: Vec2,
    marked: &Marked,
) -> FigureResponse {
    let size = Vec2::new(figure.width as f32 * scale, figure.height as f32 * scale);
    let (area, response) = ui.allocate_exact_size(space.max(size), Sense::click());
    // Whole pixels keep the plot's lines crisp.
    let rect = Rect::from_min_size((area.min + (area.size() - size) / 2.0).round(), size);
    let mut outcome = FigureResponse {
        placement: Some((rect, area)),
        ..Default::default()
    };
    if !ui.is_rect_visible(rect) {
        return outcome;
    }
    let painter = ui.painter_at(rect);
    paint(&painter, rect.min, scale, figure);
    mark_items(&painter, rect.min, scale, figure, marked);

    if let Some(pointer) = response.hover_pos() {
        let local = (pointer - rect.min) / scale;
        if let Some(region) = figure.region_at(f64::from(local.x), f64::from(local.y)) {
            outcome.hovered = Some(region.item.clone());
            outcome.kind = region.kind;
            if response.clicked() {
                outcome.clicked = Some(region.item.clone());
            }
            if !region.tooltip.is_empty() {
                response.on_hover_text_at_pointer(region.tooltip.clone());
            }
        }
    }
    outcome
}

/// Paint a figure with its top-left corner at `origin`.
pub fn paint(painter: &egui::Painter, origin: Pos2, scale: f32, figure: &Figure) {
    let page = Rect::from_min_size(
        origin,
        Vec2::new(figure.width as f32 * scale, figure.height as f32 * scale),
    );
    painter.rect_filled(page, 0.0, color32(figure.background));
    for shape in &figure.shapes {
        paint_shape(painter, origin, scale, figure, shape);
    }
}

/// The samples and features selected in the tables, which a figure marks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Marked<'a> {
    pub samples: &'a [String],
    pub features: &'a [String],
}

impl Marked<'_> {
    /// Nothing marked.
    pub const NONE: Marked<'static> = Marked {
        samples: &[],
        features: &[],
    };
}

/// Mark the samples and features selected on a figure painted with its
/// top-left corner at `origin`, in each area that stands for one of them.
/// A point gets a red ring, with a thin white edge inside so that it shows
/// against a red group, and the shapes within the point are painted again
/// so that its marker is on top of any others; a bar, strip or row gets a
/// red outline. Only on screen: the figure, and the images saved of it,
/// are unchanged.
pub fn mark_items(
    painter: &egui::Painter,
    origin: Pos2,
    scale: f32,
    figure: &Figure,
    marked: &Marked,
) {
    const RED: Color32 = Color32::from_rgb(220, 0, 0);
    if marked.samples.is_empty() && marked.features.is_empty() {
        return;
    }
    let samples: std::collections::HashSet<&str> =
        marked.samples.iter().map(String::as_str).collect();
    let features: std::collections::HashSet<&str> =
        marked.features.iter().map(String::as_str).collect();
    let regions = figure.regions.iter().filter(|r| match r.kind {
        ItemKind::Sample => samples.contains(r.item.as_str()),
        ItemKind::Feature => features.contains(r.item.as_str()),
    });
    for region in regions {
        let rect = Rect::from_min_size(
            Pos2::new(
                origin.x + region.x as f32 * scale,
                origin.y + region.y as f32 * scale,
            ),
            Vec2::new(region.width as f32 * scale, region.height as f32 * scale),
        );
        if region.mark == Mark::Ring {
            let within = |(left, top, right, bottom): (f64, f64, f64, f64)| {
                left >= region.x - 0.5
                    && top >= region.y - 0.5
                    && right <= region.x + region.width + 0.5
                    && bottom <= region.y + region.height + 0.5
            };
            for shape in &figure.shapes {
                if bounds(shape).is_some_and(within) {
                    paint_shape(painter, origin, scale, figure, shape);
                }
            }
            let radius = rect.width() / 2.0;
            painter.circle_stroke(
                rect.center(),
                radius + 1.0,
                Stroke::new(2.0, Color32::WHITE),
            );
            painter.circle_stroke(rect.center(), radius + 3.25, Stroke::new(2.5, RED));
        } else if region.mark == Mark::Outline {
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(1.0, Color32::WHITE),
                egui::StrokeKind::Outside,
            );
            painter.rect_stroke(
                rect.expand(1.0),
                0.0,
                Stroke::new(2.5, RED),
                egui::StrokeKind::Outside,
            );
        }
    }
}

/// The left, top, right and bottom of a marker-like shape (a circle,
/// polygon or rectangle); None for lines, areas and text.
fn bounds(shape: &Shape) -> Option<(f64, f64, f64, f64)> {
    match shape {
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

/// Paint one of a figure's shapes, the figure's top-left corner at `origin`.
fn paint_shape(painter: &egui::Painter, origin: Pos2, scale: f32, figure: &Figure, shape: &Shape) {
    let at = |x: f64, y: f64| Pos2::new(origin.x + x as f32 * scale, origin.y + y as f32 * scale);
    let stroke =
        |s: &stamp_plot::Stroke| Stroke::new((s.width as f32 * scale).max(0.5), color32(s.color));
    match shape {
        Shape::Line {
            points,
            stroke: line,
        } => {
            let points: Vec<Pos2> = points.iter().map(|&(x, y)| at(x, y)).collect();
            match line.dash {
                Some((dash, gap)) => {
                    painter.extend(epaint::Shape::dashed_line(
                        &points,
                        stroke(line),
                        dash as f32 * scale,
                        gap as f32 * scale,
                    ));
                }
                None => {
                    painter.add(epaint::Shape::line(points, stroke(line)));
                }
            }
        }
        Shape::Rect {
            x,
            y,
            width,
            height,
            fill,
            stroke: outline,
        } => {
            let rect = Rect::from_min_size(
                at(*x, *y),
                Vec2::new(*width as f32 * scale, *height as f32 * scale),
            );
            if let Some(fill) = fill {
                painter.rect_filled(rect, 0.0, color32(*fill));
            }
            if let Some(outline) = outline {
                painter.rect_stroke(rect, 0.0, stroke(outline), egui::StrokeKind::Middle);
            }
        }
        Shape::Circle {
            cx,
            cy,
            radius,
            fill,
            stroke: outline,
        } => {
            let (centre, r) = (at(*cx, *cy), *radius as f32 * scale);
            if let Some(fill) = fill {
                painter.circle_filled(centre, r, color32(*fill));
            }
            if let Some(outline) = outline {
                painter.circle_stroke(centre, r, stroke(outline));
            }
        }
        Shape::Polygon {
            points,
            fill,
            stroke: outline,
        } => {
            let points: Vec<Pos2> = points.iter().map(|&(x, y)| at(x, y)).collect();
            if let Some(fill) = fill {
                // Polygons here are star-shaped about their centre, so a
                // triangle fan fills them even when they are not convex.
                let n = points.len() as f32;
                let centre = Pos2::new(
                    points.iter().map(|p| p.x).sum::<f32>() / n,
                    points.iter().map(|p| p.y).sum::<f32>() / n,
                );
                let mut mesh = epaint::Mesh::default();
                let fill = color32(*fill);
                mesh.colored_vertex(centre, fill);
                for point in &points {
                    mesh.colored_vertex(*point, fill);
                }
                for i in 0..points.len() as u32 {
                    mesh.add_triangle(0, 1 + i, 1 + (i + 1) % points.len() as u32);
                }
                painter.add(epaint::Shape::mesh(mesh));
            }
            if let Some(outline) = outline {
                painter.add(epaint::Shape::closed_line(points, stroke(outline)));
            }
        }
        Shape::Area {
            rings,
            triangles,
            fill,
        } => {
            let fill = color32(*fill);
            let mut mesh = epaint::Mesh::default();
            for &(x, y) in rings.iter().flatten() {
                mesh.colored_vertex(at(x, y), fill);
            }
            for &[a, b, c] in triangles.as_chunks::<3>().0 {
                mesh.add_triangle(a, b, c);
            }
            painter.add(epaint::Shape::mesh(mesh));
        }
        Shape::Text {
            x,
            y,
            text: content,
            style,
        } => {
            let size = style.size as f32 * scale;
            let font = FontId::new(size, plot_font_family(figure.font));
            let galley = painter.layout_no_wrap(content.clone(), font, color32(style.color));

            // Where the text's top-left corner sits relative to its
            // anchor, before rotation. Widths come from the same metrics
            // as the exported files, in the figure's own font; egui
            // places the top of a row at the font's ascender line.
            let width = figure.font.width(content, style.size) as f32 * scale;
            let dx = match style.h_align {
                HAlign::Left => 0.0,
                HAlign::Center => -width / 2.0,
                HAlign::Right => -width,
            };
            let ascender = figure.font.line_ascender(style.size) as f32 * scale;
            let dy = style.baseline_offset_in(figure.font) as f32 * scale - ascender;

            // Counter-clockwise degrees to egui's clockwise radians.
            let angle = -(style.rotation as f32).to_radians();
            let (sin, cos) = angle.sin_cos();
            let offset = Vec2::new(dx * cos - dy * sin, dx * sin + dy * cos);
            let shape = epaint::TextShape::new(at(*x, *y) + offset, galley, color32(style.color))
                .with_angle(angle);
            painter.add(shape);
        }
    }
}
