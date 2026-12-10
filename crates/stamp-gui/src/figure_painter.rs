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
    let shapes = &figure.shapes;
    let mut next = 0;
    while next < shapes.len() {
        let run = shapes[next..]
            .iter()
            .take_while(|shape| {
                matches!(
                    shape,
                    Shape::Rect {
                        fill: Some(_),
                        stroke: None,
                        ..
                    }
                )
            })
            .count();
        if run >= MESH_RUN {
            painter.add(rect_mesh(origin, scale, &shapes[next..next + run]));
            next += run;
        } else {
            for shape in &shapes[next..next + run.max(1)] {
                paint_shape(painter, origin, scale, figure, shape);
            }
            next += run.max(1);
        }
    }
    // The border of the figure, which only the screen shows, over the rest.
    if let Some(border) = figure.border_shape() {
        paint_shape(painter, origin, scale, figure, &border);
    }
}

/// Filled rectangles in a row at least this long are painted as one mesh
/// (the cells of a large heatmap: the distance heatmap of 540 samples has
/// some 200,000), which egui draws far faster than as many shapes; they
/// lose only the soft edge egui gives each shape, which cells that touch
/// do not need.
const MESH_RUN: usize = 1000;

/// One mesh of filled rectangles, without outlines.
fn rect_mesh(origin: Pos2, scale: f32, shapes: &[Shape]) -> epaint::Mesh {
    let mut mesh = epaint::Mesh::default();
    mesh.reserve_triangles(2 * shapes.len());
    mesh.reserve_vertices(4 * shapes.len());
    for shape in shapes {
        if let Shape::Rect {
            x,
            y,
            width,
            height,
            fill: Some(fill),
            ..
        } = shape
        {
            let rect = Rect::from_min_size(
                Pos2::new(origin.x + *x as f32 * scale, origin.y + *y as f32 * scale),
                Vec2::new(*width as f32 * scale, *height as f32 * scale),
            );
            mesh.add_colored_rect(rect, color32(*fill));
        }
    }
    mesh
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
/// so that its marker is on top of any others; a sample's bar in the bar
/// and composition plots gets a red dot above it, as highlighting draws;
/// another bar, strip or row gets a red outline. Only on screen: the figure, and the images saved of it,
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
        ItemKind::Legend => false,
    });
    for region in regions {
        let (x, y, width, height) =
            region
                .outline
                .unwrap_or((region.x, region.y, region.width, region.height));
        let rect = Rect::from_min_size(
            Pos2::new(origin.x + x as f32 * scale, origin.y + y as f32 * scale),
            Vec2::new(width as f32 * scale, height as f32 * scale),
        );
        // A sample's bar (bar and composition plots): a dot above the bar,
        // as highlighting draws it.
        if let Some((x, y)) = region.dot {
            let centre = Pos2::new(origin.x + x as f32 * scale, origin.y + y as f32 * scale);
            let radius = stamp_plot::figure::HIGHLIGHT_DOT as f32 * scale;
            painter.circle_filled(centre, radius + 1.0, Color32::WHITE);
            painter.circle_filled(centre, radius, RED);
            continue;
        }
        if region.mark == Mark::Ring {
            let within = |(left, top, right, bottom): (f64, f64, f64, f64)| {
                left >= region.x - 0.5
                    && top >= region.y - 0.5
                    && right <= region.x + region.width + 0.5
                    && bottom <= region.y + region.height + 0.5
            };
            for shape in &figure.shapes {
                if shape.bounds().is_some_and(within) {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The meshes painted, by their number of vertices.
    fn meshes(figure: &Figure) -> Vec<usize> {
        let ctx = egui::Context::default();
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            paint(ui.painter(), Pos2::ZERO, 1.0, figure);
        });
        output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                epaint::Shape::Mesh(mesh) => Some(mesh.vertices.len()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn many_cells_in_a_row_are_painted_as_one_mesh() {
        let cells = |figure: &mut Figure, count: usize| {
            for i in 0..count {
                let (x, y) = ((i % 50) as f64, (i / 50) as f64);
                figure.rect(
                    x,
                    y,
                    1.0,
                    1.0,
                    Some(Color::rgb((i % 256) as u8, 0, 0)),
                    None,
                );
            }
        };
        let mut many = Figure::new(100.0, 100.0);
        cells(&mut many, 1500);
        // An outlined rectangle is painted on its own, after the mesh.
        many.rect(
            0.0,
            0.0,
            5.0,
            5.0,
            None,
            Some(stamp_plot::Stroke::solid(Color::BLACK, 1.0)),
        );
        assert!(meshes(&many).contains(&6000), "{:?}", meshes(&many));
        let mut few = Figure::new(100.0, 100.0);
        cells(&mut few, MESH_RUN - 1);
        assert!(!meshes(&few).iter().any(|&v| v >= 4 * (MESH_RUN - 1)));
    }
}
