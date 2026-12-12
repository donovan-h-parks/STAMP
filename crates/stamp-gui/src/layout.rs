//! The arrangement of the main window: frames that can be moved around the
//! plot by dragging their tabs, using `egui_tiles`.
//!
//! The plot stays in the middle. The other frames can be put to any side
//! of it or of each other, or tabbed together: Data (the profile and the
//! groups), Statistics, Plot (the settings of the plot shown; v2's
//! Configure plot), Features, the tables along the bottom, and a panel for
//! each assistant program (OpenCode, Claude Code, Google Antigravity).
//! Until 9 December 2026 the tabs read Profile and groups, Configure plot,
//! Feature table, Metadata table and so on, as older notes still call
//! them. Which frames are shown is decided by
//! the window's own flags (the View menu); the layout only follows them.
//! See `docs/design/LAYOUT_PLAN.md`.

use eframe::egui;
use egui_tiles::{Container, Tile, TileId, Tiles, Tree};

/// Identifies the layout of a version of STAMP. A remembered layout made
/// under another number is replaced by the default. **Increase it whenever
/// a frame is added or removed, or the default layout changes.**
///
/// 2: Profile and groups and Statistics as tabs on the left, the Feature
///    table and the assistant on the right (was Profile and groups on the
///    left, the Feature table and Properties on the right, the assistant
///    along the bottom).
/// 3: the left frame as wide as the analysis buttons need (was a share of
///    the window's width).
/// 4: the Profile table added, as a tab along the bottom.
/// 5: the Community table added, as a tab along the bottom.
/// 6: the ANCOM table added, as a tab along the bottom.
/// 7: the tabs along the bottom in the order Metadata, Profile, Results,
///    Community, ANCOM (the Profile table was after the Results table).
/// 8: the tables along the bottom a third less tall (147 of 780 points,
///    were 220), so that the plot has more room.
/// 9: the left frame wider by a scroll bar, now that scroll bars take room
///    of their own (the analysis buttons wrapped onto two rows).
/// 10: a panel for each assistant program (OpenCode, Claude Code, Google
///    Antigravity), tabbed together on the right, in place of the one
///    Assistant panel that held them as tabs of its own.
pub const LAYOUT_VERSION: u32 = 10;

/// The gap between frames, in points.
const GAP: f32 = 2.0;

/// The share of a row or column a frame dropped at its edge (or between two
/// of its frames) is given, and that the drop preview shows.
pub const EDGE_DROP_SHARE: f32 = 1.0 / 3.0;

/// How thick egui_tiles' drop zones at the edges of a row or column are, in
/// points (its `preview_thickness`), with some room to spare.
const EDGE_ZONE: f32 = 12.5;

/// A part of the window that has a place in the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Frame {
    /// The plot and the bar of controls beneath it: fixed.
    Plot,
    Profile,
    /// The analysis, its test and filters (v2's Properties; layouts saved
    /// before it was renamed call it that).
    #[serde(alias = "Properties")]
    Statistics,
    Features,
    Metadata,
    Results,
    /// The table of the profile's values, a row per feature and a column
    /// per sample.
    ProfileTable,
    /// The table of the community analysis.
    Community,
    /// The table of ANCOM.
    Ancom,
    ConfigurePlot,
    /// The panel OpenCode runs in. Each assistant program has a panel of
    /// its own, shown while it is open: its terminal, and beneath it the
    /// buttons Separate terminal and Restart.
    OpenCode,
    /// The panel Claude Code runs in.
    ClaudeCode,
    /// The panel Google's Antigravity CLI runs in.
    Antigravity,
}

impl Frame {
    pub const ALL: [Frame; 13] = [
        Frame::Plot,
        Frame::Profile,
        Frame::Statistics,
        Frame::Features,
        Frame::Metadata,
        Frame::Results,
        Frame::ProfileTable,
        Frame::Community,
        Frame::Ancom,
        Frame::ConfigurePlot,
        Frame::OpenCode,
        Frame::ClaudeCode,
        Frame::Antigravity,
    ];

    /// The panels of the assistant programs, in the order of the
    /// Assistant menu.
    pub const ASSISTANTS: [Frame; 3] = [Frame::OpenCode, Frame::ClaudeCode, Frame::Antigravity];

    /// The name on its tab and in the View menu: one word where it can
    /// be, so the tables are named for what they hold.
    pub fn title(self) -> &'static str {
        match self {
            Frame::Plot => "Plot",
            Frame::Profile => "Data",
            Frame::Statistics => "Statistics",
            Frame::Features => "Features",
            Frame::Metadata => "Metadata",
            Frame::Results => "Results",
            Frame::ProfileTable => "Profile",
            Frame::Community => "Community",
            Frame::Ancom => "ANCOM",
            Frame::ConfigurePlot => "Plot",
            // The names of the programs, as the Assistant menu gives them
            // (`assistant::launch::Agent::name`).
            Frame::OpenCode => "OpenCode",
            Frame::ClaudeCode => "Claude Code",
            Frame::Antigravity => "Google Antigravity",
        }
    }

    /// Whether the frame can be moved and closed (all but the plot).
    pub fn is_movable(self) -> bool {
        self != Frame::Plot
    }
}

/// The layout STAMP starts with: Data, Statistics and Plot (the settings
/// of the plot) as tabs on the left; the
/// plot, then the Feature table, then the panels of the assistant programs
/// as tabs (each hidden until its program is opened) to its right; the
/// Metadata table, the Results table,
/// the Profile table, the Community table and the ANCOM table as tabs along
/// the bottom.
pub fn default_tree() -> Tree<Frame> {
    let mut tiles = Tiles::default();
    let tabs = |tiles: &mut Tiles<Frame>, frames: &[Frame]| {
        let children = frames.iter().map(|f| tiles.insert_pane(*f)).collect();
        tiles.insert_tab_tile(children)
    };
    let left = tabs(
        &mut tiles,
        &[Frame::Profile, Frame::Statistics, Frame::ConfigurePlot],
    );
    let plot = tabs(&mut tiles, &[Frame::Plot]);
    let features = tabs(&mut tiles, &[Frame::Features]);
    let assistant = tabs(&mut tiles, &Frame::ASSISTANTS);
    let bottom = tabs(
        &mut tiles,
        &[
            Frame::Metadata,
            Frame::ProfileTable,
            Frame::Results,
            Frame::Community,
            Frame::Ancom,
        ],
    );
    let top = tiles.insert_horizontal_tile(vec![left, plot, features, assistant]);
    // Widths and heights in points of a 1280 by 800 window with every frame
    // shown (only their proportions matter): the side frames as wide as
    // their controls, and the assistant wide enough for its terminal. A
    // hidden frame's width goes to the plot, so with the assistant hidden
    // the plot is 685 wide.
    set_shares(
        &mut tiles,
        top,
        &[
            (left, 325.0),
            (plot, 245.0),
            (features, 270.0),
            (assistant, 440.0),
        ],
    );
    let root = tiles.insert_vertical_tile(vec![top, bottom]);
    set_shares(&mut tiles, root, &[(top, 633.0), (bottom, 147.0)]);
    Tree::new(egui::Id::unique("stamp-layout"), root, tiles)
}

/// Make the frame holding `frame` `width` points wide, in a row of frames
/// `row_width` points wide, by changing its share of the row; the other
/// frames of the row keep their proportions. Used when the default layout
/// is first drawn, since shares are proportions of the window's width.
pub fn set_frame_width(tree: &mut Tree<Frame>, frame: Frame, width: f32, row_width: f32) {
    let Some(tabs) = tile_of(tree, frame).and_then(|tile| tree.tiles.parent_of(tile)) else {
        return;
    };
    let Some(row) = tree.tiles.parent_of(tabs) else {
        return;
    };
    let visible: Vec<TileId> = match tree.tiles.get(row) {
        Some(Tile::Container(Container::Linear(linear)))
            if linear.dir == egui_tiles::LinearDir::Horizontal =>
        {
            linear
                .children
                .iter()
                .copied()
                .filter(|c| tree.tiles.is_visible_in_layout(*c))
                .collect()
        }
        _ => return,
    };
    if !visible.contains(&tabs) {
        return;
    }
    // egui_tiles divides the row, less the gaps between frames, among the
    // frames shown in proportion to their shares.
    let gaps = GAP * visible.len().saturating_sub(1) as f32;
    let room = row_width - gaps;
    if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(row) {
        let others: f32 = visible
            .iter()
            .filter(|c| **c != tabs)
            .map(|c| linear.shares[*c])
            .sum();
        if room > width && others > 0.0 {
            linear
                .shares
                .set_share(tabs, width * others / (room - width));
        }
    }
}

/// Set the sizes of a row's or column's children, given in points, as
/// shares around 1.0 (a frame of average size), the scale egui_tiles gives a
/// frame dropped into the row: it then gets an ordinary size.
fn set_shares(tiles: &mut Tiles<Frame>, container: TileId, sizes: &[(TileId, f32)]) {
    let mean = sizes.iter().map(|(_, size)| size).sum::<f32>() / sizes.len().max(1) as f32;
    if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(container) {
        for (child, size) in sizes {
            linear.shares.set_share(*child, size / mean);
        }
    }
}

/// The tile holding `frame`.
pub fn tile_of(tree: &Tree<Frame>, frame: Frame) -> Option<TileId> {
    tree.tiles.find_pane(&frame)
}

/// Whether a layout (remembered from an earlier run) holds every frame
/// exactly once, and so can be used.
pub fn is_complete(tree: &Tree<Frame>) -> bool {
    tree.root().is_some()
        && Frame::ALL.iter().all(|frame| {
            tree.tiles
                .tiles()
                .filter(|tile| matches!(tile, Tile::Pane(f) if f == frame))
                .count()
                == 1
        })
}

/// The children of each row and column, with whether each takes room.
fn linear_children(tree: &Tree<Frame>) -> Vec<(TileId, Vec<(TileId, bool)>)> {
    tree.tiles
        .iter()
        .filter_map(|(id, tile)| match tile {
            Tile::Container(Container::Linear(linear)) => Some((
                *id,
                linear
                    .children
                    .iter()
                    .map(|c| (*c, tree.tiles.is_visible_in_layout(*c)))
                    .collect(),
            )),
            _ => None,
        })
        .collect()
}

/// The plot's tile and the containers it is in.
fn plot_path(tree: &Tree<Frame>) -> Vec<TileId> {
    let mut path = Vec::new();
    let mut tile = tile_of(tree, Frame::Plot);
    while let Some(id) = tile {
        path.push(id);
        tile = tree.tiles.parent_of(id);
    }
    path
}

/// Show the frames `shown` says are shown and hide the others. A frame that
/// has just been shown is brought to the front of its tabs if
/// `bring_forward` (not when STAMP starts), and tabs whose
/// open tab is hidden open a shown one instead. The room of a frame that is
/// hidden goes to the plot (to the part of its row or column that holds
/// the plot), and comes back when it is shown again.
pub fn sync_visibility(tree: &mut Tree<Frame>, bring_forward: bool, shown: impl Fn(Frame) -> bool) {
    let before = linear_children(tree);
    let mut appeared = Vec::new();
    for frame in Frame::ALL {
        let Some(tile) = tile_of(tree, frame) else {
            continue;
        };
        let visible = shown(frame);
        if visible && bring_forward && !tree.tiles.is_visible(tile) {
            appeared.push(tile);
        }
        tree.tiles.set_visible(tile, visible);
    }
    for tile in appeared {
        tree.make_active(|id, _| id == tile);
    }
    let path = plot_path(tree);
    for (container, children) in before {
        let Some(plot_child) = children.iter().map(|(c, _)| *c).find(|c| path.contains(c)) else {
            continue;
        };
        let now: Vec<(TileId, bool)> = children
            .iter()
            .map(|(c, _)| (*c, tree.tiles.is_visible_in_layout(*c)))
            .collect();
        if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(container) {
            for ((child, was), (_, is)) in children.iter().zip(&now) {
                if *child == plot_child || was == is {
                    continue;
                }
                let share = linear.shares[*child];
                let plot = linear.shares[plot_child];
                let moved = if *is { -share } else { share };
                linear
                    .shares
                    .set_share(plot_child, (plot + moved).max(0.05));
            }
        }
    }
    let visible: Vec<TileId> = tree
        .tiles
        .tile_ids()
        .filter(|id| tree.tiles.is_visible(*id))
        .collect();
    for tile in tree.tiles.tiles_mut() {
        if let Tile::Container(Container::Tabs(tabs)) = tile {
            let active_visible = tabs.active.is_some_and(|a| visible.contains(&a));
            if !active_visible {
                if let Some(first) = tabs.children.iter().find(|c| visible.contains(c)) {
                    tabs.active = Some(*first);
                }
            }
        }
    }
}

/// Where a frame dropped at the edge of a row or column (or between two of
/// its frames) goes, given the row or column's rectangle and egui_tiles'
/// preview of the drop, a thin strip along that edge: a band
/// [`EDGE_DROP_SHARE`] of the row's width (the column's height) at that
/// edge, or centred on the strip between two frames. `None` for other
/// previews (onto a frame's half, or among tabs), which already show the
/// room the frame will take.
pub fn edge_band(parent: egui::Rect, preview: egui::Rect) -> Option<egui::Rect> {
    let inside = parent.expand(1.0).contains_rect(preview);
    let across = preview.width() <= EDGE_ZONE && (preview.height() - parent.height()).abs() < 1.0;
    let down = preview.height() <= EDGE_ZONE && (preview.width() - parent.width()).abs() < 1.0;
    if !inside || across == down {
        return None;
    }
    // Along the axis of the row (x) or column (y).
    let place = |start: f32, end: f32, low: f32, high: f32| {
        let size = (end - start) * EDGE_DROP_SHARE;
        let centre = (low + high) / 2.0;
        let low = if low - start < 1.0 {
            start
        } else if end - high < 1.0 {
            end - size
        } else {
            (centre - size / 2.0).clamp(start, end - size)
        };
        (low, low + size)
    };
    Some(if across {
        let (left, right) = place(
            parent.left(),
            parent.right(),
            preview.left(),
            preview.right(),
        );
        egui::Rect::from_x_y_ranges(left..=right, parent.y_range())
    } else {
        let (top, bottom) = place(
            parent.top(),
            parent.bottom(),
            preview.top(),
            preview.bottom(),
        );
        egui::Rect::from_x_y_ranges(parent.x_range(), top..=bottom)
    })
}

/// Give `tile`, just dropped into a row or column, [`EDGE_DROP_SHARE`] of
/// it, as the drop preview showed (egui_tiles gives it the share of an
/// average frame, unrelated to the preview).
pub fn give_dropped_share(tree: &mut Tree<Frame>, tile: TileId) {
    let Some(parent) = tree.tiles.parent_of(tile) else {
        return;
    };
    let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get(parent) else {
        return;
    };
    // The frames the row is shared with: not hidden ones, nor the tabs the
    // frame was dragged out of if it was alone there (removed once the
    // tree is next tidied).
    let others: f32 = linear
        .children
        .iter()
        .filter(|child| **child != tile && tree.tiles.is_visible_in_layout(**child))
        .filter(|child| {
            !matches!(tree.tiles.get(**child),
                Some(Tile::Container(container)) if container.num_children() == 0)
        })
        .map(|child| linear.shares[*child])
        .sum();
    if others <= 0.0 {
        return;
    }
    let share = others * EDGE_DROP_SHARE / (1.0 - EDGE_DROP_SHARE);
    if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(parent) {
        linear.shares.set_share(tile, share);
    }
}

/// Stop egui_tiles easing its drop preview from one place to the next, so
/// that the preview painted is the drop the pointer would make (see
/// [`edge_band`]). Called before the tree is drawn while `dragged` is
/// dragged; the key is egui_tiles' own.
pub fn unsmooth_drop_preview(ctx: &egui::Context, dragged: TileId) {
    let key = egui::Id::unique((dragged, "smoothed_preview_rect"));
    ctx.data_mut(|data| data.remove::<egui::Rect>(key));
}

/// How the frames are drawn and what the tabs allow. Frame contents are
/// drawn by `draw` (the window's own code).
pub struct Behavior<'a> {
    pub draw: &'a mut dyn FnMut(Frame, &mut egui::Ui),
    /// Frames whose tab was closed this frame.
    pub closed: Vec<Frame>,
    /// The tabs container that holds only the plot, whose tab bar is not
    /// shown.
    pub plot_tabs: Option<TileId>,
    /// Whether the drop preview painted last was at the edge of a row or
    /// column ([`edge_band`]).
    pub edge_preview: std::cell::Cell<bool>,
    /// Whether a frame was dropped in its new place this frame.
    pub dropped: bool,
}

impl<'a> Behavior<'a> {
    pub fn new(draw: &'a mut dyn FnMut(Frame, &mut egui::Ui), plot_tabs: Option<TileId>) -> Self {
        Behavior {
            draw,
            closed: Vec::new(),
            plot_tabs,
            edge_preview: std::cell::Cell::new(false),
            dropped: false,
        }
    }
}

impl egui_tiles::Behavior<Frame> for Behavior<'_> {
    fn pane_ui(
        &mut self,
        ui: &mut egui::Ui,
        _tile_id: TileId,
        frame: &mut Frame,
    ) -> egui_tiles::UiResponse {
        // egui_tiles leaves the background to the frame.
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, ui.visuals().panel_fill);
        (self.draw)(*frame, ui);
        egui_tiles::UiResponse::None
    }

    fn tab_title_for_pane(&mut self, frame: &Frame) -> egui::WidgetText {
        frame.title().into()
    }

    fn is_tab_closable(&self, tiles: &Tiles<Frame>, tile_id: TileId) -> bool {
        tiles.get_pane(&tile_id).is_some_and(|f| f.is_movable())
    }

    /// Closing a tab hides its frame (the View menu shows it again); the
    /// frame keeps its place.
    fn on_tab_close(&mut self, tiles: &mut Tiles<Frame>, tile_id: TileId) -> bool {
        if let Some(frame) = tiles.get_pane(&tile_id) {
            self.closed.push(*frame);
        }
        false
    }

    fn is_tile_draggable(&self, tiles: &Tiles<Frame>, tile_id: TileId) -> bool {
        match tiles.get(tile_id) {
            Some(Tile::Pane(frame)) => frame.is_movable(),
            // Containers are moved by moving their frames.
            _ => false,
        }
    }

    fn is_tab_bar_visible(&self, tile_id: TileId, _tabs: &egui_tiles::Tabs) -> bool {
        Some(tile_id) != self.plot_tabs
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        egui_tiles::SimplificationOptions {
            // Every frame has a tab to drag it by.
            all_panes_must_have_tabs: true,
            ..Default::default()
        }
    }

    /// The keys go to the frames (Claude Code needs Ctrl+Tab and the like).
    fn cycle_tabs_with_keyboard(&self) -> bool {
        false
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        GAP
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        22.0
    }

    fn on_edit(&mut self, edit_action: egui_tiles::EditAction) {
        if matches!(edit_action, egui_tiles::EditAction::TileDropped) {
            self.dropped = true;
        }
    }

    /// A drop at the edge of a row or column was previewed as a strip a few
    /// points thick, hard to see and unlike the room the frame then took
    /// (W-6): it is shown as the band the frame will take
    /// ([`edge_band`]), filled clearly in the color of selections.
    fn paint_drag_preview(
        &self,
        visuals: &egui::Visuals,
        painter: &egui::Painter,
        parent_rect: Option<egui::Rect>,
        preview_rect: egui::Rect,
    ) {
        let stroke = egui::Stroke::new(2.0, visuals.selection.stroke.color);
        let fill = visuals.selection.bg_fill.gamma_multiply(0.75);
        let band = parent_rect.and_then(|parent| edge_band(parent, preview_rect));
        self.edge_preview.set(band.is_some());
        if let Some(parent) = parent_rect {
            painter.rect_stroke(
                parent,
                1.0,
                visuals.selection.stroke,
                egui::StrokeKind::Inside,
            );
        }
        painter.rect(
            band.unwrap_or(preview_rect),
            1.0,
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );
    }
}

/// Whether `frame` is the open tab of its tabs (or not in tabs at all),
/// and so is every set of tabs that holds it, so that it is in view when
/// it is shown.
pub fn is_in_front(tree: &Tree<Frame>, frame: Frame) -> bool {
    let Some(mut tile) = tile_of(tree, frame) else {
        return false;
    };
    while let Some(parent) = tree.tiles.parent_of(tile) {
        if let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get(parent) {
            if tabs.active != Some(tile) {
                return false;
            }
        }
        tile = parent;
    }
    true
}

/// Open the tab of `frame`, and those of the tabs that hold it, leaving
/// the open tab of every other set of tabs as it is (egui_tiles'
/// `make_active` can change those too).
pub fn bring_to_front(tree: &mut Tree<Frame>, frame: Frame) {
    let Some(mut tile) = tile_of(tree, frame) else {
        return;
    };
    while let Some(parent) = tree.tiles.parent_of(tile) {
        if let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get_mut(parent) {
            tabs.active = Some(tile);
        }
        tile = parent;
    }
}

/// The tabs container of the plot, while it holds the plot alone.
pub fn plot_tabs(tree: &Tree<Frame>) -> Option<TileId> {
    let plot = tile_of(tree, Frame::Plot)?;
    let parent = tree.tiles.parent_of(plot)?;
    match tree.tiles.get(parent) {
        Some(Tile::Container(Container::Tabs(tabs))) if tabs.children.len() == 1 => Some(parent),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names on the tabs and in the View menu are short: the tables
    /// are named for what they hold, and each assistant's panel for its
    /// program.
    #[test]
    fn the_panels_have_short_names() {
        let titles: Vec<&str> = Frame::ALL.iter().map(|frame| frame.title()).collect();
        assert_eq!(
            titles,
            [
                "Plot",
                "Data",
                "Statistics",
                "Features",
                "Metadata",
                "Results",
                "Profile",
                "Community",
                "ANCOM",
                "Plot",
                "OpenCode",
                "Claude Code",
                "Google Antigravity",
            ]
        );
        // Only the plot itself, whose tab is not shown while it is alone
        // in its place, shares a name (with the panel of its settings).
        let movable: Vec<&str> = Frame::ALL
            .iter()
            .filter(|frame| frame.is_movable())
            .map(|frame| frame.title())
            .collect();
        let mut unique = movable.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), movable.len());
    }

    #[test]
    fn the_default_layout_holds_every_frame_once() {
        let tree = default_tree();
        assert!(is_complete(&tree));
        assert!(plot_tabs(&tree).is_some());
        let mut missing = default_tree();
        let tile = tile_of(&missing, Frame::Results).unwrap();
        missing.remove_recursively(tile);
        assert!(!is_complete(&missing));
    }

    #[test]
    fn hidden_frames_leave_their_tabs_on_a_shown_one() {
        let mut tree = default_tree();
        sync_visibility(&mut tree, true, |f| f != Frame::Metadata);
        let bottom = tree
            .tiles
            .parent_of(tile_of(&tree, Frame::Metadata).unwrap())
            .unwrap();
        let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get(bottom) else {
            panic!("the bottom frames are tabs");
        };
        assert_ne!(tabs.active, tile_of(&tree, Frame::Metadata));
        // Shown again, it comes to the front.
        sync_visibility(&mut tree, true, |_| true);
        let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get(bottom) else {
            panic!("the bottom frames are tabs");
        };
        assert_eq!(tabs.active, tile_of(&tree, Frame::Metadata));
    }

    #[test]
    fn a_hidden_frame_gives_its_room_to_the_plot() {
        let mut tree = default_tree();
        let plot_tabs = tree
            .tiles
            .parent_of(tile_of(&tree, Frame::Plot).unwrap())
            .unwrap();
        let row = tree.tiles.parent_of(plot_tabs).unwrap();
        let share = |tree: &Tree<Frame>, tile| match tree.tiles.get(row) {
            Some(Tile::Container(Container::Linear(linear))) => linear.shares[tile],
            _ => panic!("the plot is in a row"),
        };
        sync_visibility(&mut tree, true, |_| true);
        let plot = share(&tree, plot_tabs);
        let features = tree
            .tiles
            .parent_of(tile_of(&tree, Frame::Features).unwrap())
            .unwrap();
        let room = share(&tree, features);
        sync_visibility(&mut tree, true, |f| f != Frame::Features);
        assert_eq!(share(&tree, plot_tabs), plot + room);
        sync_visibility(&mut tree, true, |_| true);
        assert_eq!(share(&tree, plot_tabs), plot);
    }

    /// A drop at an edge of a row or column is shown as a third of it at
    /// that edge, or centred between two frames; other previews are left
    /// as egui_tiles draws them.
    #[test]
    fn edge_drops_are_previewed_as_the_room_they_take() {
        use egui::{pos2, Rect};
        let row = Rect::from_min_max(pos2(0.0, 30.0), pos2(900.0, 630.0));
        // egui_tiles' strip at the left edge of a row.
        let strip = Rect::from_min_max(pos2(0.0, 30.0), pos2(12.0, 630.0));
        let band = edge_band(row, strip).unwrap();
        assert_eq!(
            band,
            Rect::from_min_max(pos2(0.0, 30.0), pos2(300.0, 630.0))
        );
        // At the right edge.
        let strip = Rect::from_min_max(pos2(888.0, 30.0), pos2(900.0, 630.0));
        assert_eq!(edge_band(row, strip).unwrap().left(), 600.0);
        // Between two frames: centred on the gap.
        let strip = Rect::from_center_size(pos2(450.0, 330.0), egui::vec2(12.0, 600.0));
        let band = edge_band(row, strip).unwrap();
        assert_eq!((band.left(), band.right()), (300.0, 600.0));
        // At the top of a column.
        let strip = Rect::from_min_max(pos2(0.0, 30.0), pos2(900.0, 42.0));
        let band = edge_band(row, strip).unwrap();
        assert_eq!((band.top(), band.bottom()), (30.0, 230.0));
        assert_eq!(band.x_range(), row.x_range());
        // Half of a frame, or a place among tabs: not an edge.
        let half = Rect::from_min_max(pos2(0.0, 30.0), pos2(450.0, 630.0));
        assert_eq!(edge_band(row, half), None);
        let among_tabs = Rect::from_min_max(pos2(100.0, 30.0), pos2(106.0, 52.0));
        assert_eq!(edge_band(row, among_tabs), None);
    }

    /// A frame dropped at the edge of a row takes a third of it.
    #[test]
    fn a_frame_dropped_at_an_edge_takes_a_third() {
        let mut tree = default_tree();
        let results = tile_of(&tree, Frame::Results).unwrap();
        let root = tree.root().unwrap();
        // Dropped at the top of the window, as egui_tiles inserts it.
        let bottom = tree.tiles.parent_of(results).unwrap();
        if let Some(Tile::Container(Container::Tabs(tabs))) = tree.tiles.get_mut(bottom) {
            tabs.children.retain(|c| *c != results);
        }
        if let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get_mut(root) {
            linear.children.insert(0, results);
        }
        give_dropped_share(&mut tree, results);
        let Some(Tile::Container(Container::Linear(linear))) = tree.tiles.get(root) else {
            panic!("the root is a column");
        };
        let total: f32 = linear.children.iter().map(|c| linear.shares[*c]).sum();
        let share = linear.shares[results] / total;
        assert!((share - EDGE_DROP_SHARE).abs() < 1e-6, "{share}");
    }

    #[test]
    fn layouts_are_saved_and_read_back() {
        let tree = default_tree();
        let text = serde_json::to_string(&tree).unwrap();
        let back: Tree<Frame> = serde_json::from_str(&text).unwrap();
        assert!(is_complete(&back));
        assert_eq!(back, tree);
    }
}
