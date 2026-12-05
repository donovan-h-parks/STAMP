//! Tables wider than the room for them.
//!
//! A table of `egui_extras` scrolls down by itself but not across, so a wide
//! one sits in a horizontal scroll area. Its own vertical scroll bar is then
//! at the right edge of the table, out of sight until the table is scrolled
//! all the way across. Here the table's bar is hidden and one is drawn at
//! the right edge of the room instead, always in view, looking as egui draws
//! its own.

use eframe::egui;
use egui::scroll_area::ScrollAreaOutput;

/// Width taken at the right of the room by the vertical scroll bar.
pub fn bar_room(ui: &egui::Ui) -> f32 {
    let scroll = &ui.spacing().scroll;
    scroll.bar_width + scroll.bar_inner_margin + scroll.bar_outer_margin
}

/// Show a table in a horizontal scroll area filling the room left in `ui`,
/// with its vertical scroll bar at the right edge of the room. `add` builds
/// the table with [`egui_extras::TableBuilder::scroll_bar_visibility`]
/// `AlwaysHidden` and, when given an offset (the bar was dragged), with
/// [`egui_extras::TableBuilder::vertical_scroll_offset`]; it returns what
/// the caller wants back and the output of the table's body. Returns that,
/// and where on the screen the table is shown.
pub fn show<R>(
    ui: &mut egui::Ui,
    id_salt: &str,
    add: impl FnOnce(&mut egui::Ui, Option<f32>) -> (R, ScrollAreaOutput<()>),
) -> (R, egui::Rect) {
    let id = ui.make_persistent_id(("wide-table", id_salt));
    let wanted = ui.data_mut(|d| d.remove_temp::<f32>(id));
    let full = ui.available_rect_before_wrap();
    let room = egui::Rect::from_min_max(
        full.min,
        egui::pos2(
            (full.right() - bar_room(ui)).max(full.left()),
            full.bottom(),
        ),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(room)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let across = egui::ScrollArea::horizontal()
        .id_salt(id.with("across"))
        .show(&mut child, |ui| add(ui, wanted));
    let (result, table) = across.inner;
    let used = child.min_rect();
    let view = table.inner_rect;
    let track = egui::Rect::from_x_y_ranges(room.right()..=full.right(), view.y_range());
    if let Some(offset) = vertical_bar(
        ui,
        id.with("bar"),
        track,
        table.state.clamped_offset().y,
        table.content_size.y,
        view.height(),
    ) {
        ui.data_mut(|d| d.insert_temp(id, offset));
        ui.ctx().request_repaint();
    }
    ui.advance_cursor_after_rect(egui::Rect::from_min_max(
        full.min,
        egui::pos2(full.right(), used.bottom().max(full.top())),
    ));
    (result, across.inner_rect)
}

/// Draw a vertical scroll bar in `area` (its right part, `bar_width` wide)
/// for content `content` high seen through a view `view` high, scrolled
/// down by `offset`. Returns the offset to scroll to when the bar is
/// dragged or clicked. Nothing is drawn when the content fits.
pub fn vertical_bar(
    ui: &mut egui::Ui,
    id: egui::Id,
    area: egui::Rect,
    offset: f32,
    content: f32,
    view: f32,
) -> Option<f32> {
    let most = content - view;
    if most <= 0.5 || area.height() <= 0.0 || !ui.is_rect_visible(area) {
        return None;
    }
    let scroll = ui.spacing().scroll;
    let bar = egui::Rect::from_x_y_ranges(
        (area.right() - scroll.bar_outer_margin - scroll.bar_width)
            ..=(area.right() - scroll.bar_outer_margin),
        area.y_range(),
    );
    let length = (bar.height() * view / content)
        .max(scroll.handle_min_length)
        .min(bar.height());
    let travel = (bar.height() - length).max(1.0);
    let handle_at = |offset: f32| {
        let top = bar.top() + travel * (offset / most).clamp(0.0, 1.0);
        egui::Rect::from_x_y_ranges(bar.x_range(), top..=top + length)
    };
    let handle = handle_at(offset);
    let response = ui.interact(bar, id, egui::Sense::click_and_drag());
    let pointer = response.interact_pointer_pos();
    let grab_id = id.with("grab");
    let mut wanted = None;
    if response.drag_started() {
        // Where the button went down, not where the drag was recognised.
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        if let Some(pointer) = origin {
            // Grabbed on the handle, it keeps its place under the pointer;
            // elsewhere, the handle's middle jumps to the pointer.
            let grab = if handle.contains(pointer) {
                pointer.y - handle.top()
            } else {
                length / 2.0
            };
            ui.data_mut(|d| d.insert_temp(grab_id, grab));
        }
    }
    if response.dragged() {
        if let Some(pointer) = pointer {
            let grab = ui
                .data(|d| d.get_temp::<f32>(grab_id))
                .unwrap_or(length / 2.0);
            let top = pointer.y - grab - bar.top();
            wanted = Some((top / travel * most).clamp(0.0, most));
        }
    } else if response.clicked() {
        // A click beside the handle moves a page that way.
        if let Some(pointer) = pointer {
            if pointer.y < handle.top() {
                wanted = Some((offset - view).max(0.0));
            } else if pointer.y > handle.bottom() {
                wanted = Some((offset + view).min(most));
            }
        }
    }
    let handle = handle_at(wanted.unwrap_or(offset));
    let visuals = ui.visuals();
    let hovered_handle = response.hovered()
        && ui.input(|i| i.pointer.latest_pos().is_some_and(|p| handle.contains(p)));
    let widget = if response.is_pointer_button_down_on() {
        &visuals.widgets.active
    } else if hovered_handle {
        &visuals.widgets.hovered
    } else {
        &visuals.widgets.inactive
    };
    let color = if scroll.foreground_color {
        widget.fg_stroke.color
    } else {
        widget.bg_fill
    };
    let painter = ui.painter();
    painter.rect_filled(bar, widget.corner_radius, visuals.extreme_bg_color);
    painter.rect_filled(handle, widget.corner_radius, color);
    wanted
}
