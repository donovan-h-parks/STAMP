//! Scroll bars that settle.
//!
//! egui decides each scroll bar from the frame before: a bar is shown when
//! the content was larger than the room the bars shown then left it. The
//! bars take room of their own, so content a little smaller than the room
//! both ways, but larger than the room less a bar, was given the vertical
//! bar, which made the horizontal one needed and the vertical one not, and
//! so on in turn for as long as the window stayed as it was. Once both were
//! shown they stayed, although neither was needed.
//!
//! Here the bars are worked out from the whole room and the size of the
//! content, which gives the same answer every frame, and drawn as egui
//! draws its own; the scroll area's own bars are hidden.

use eframe::egui;

/// Which scroll bars, `[across, down]`, content of size `content` needs in
/// `room` when a bar takes `bar` of the room across it. Within half a point
/// counts as fitting, as rounding to pixels can make the content that much
/// larger than the room it fills.
pub fn needed(room: egui::Vec2, content: egui::Vec2, bar: f32) -> [bool; 2] {
    let mut across = content.x > room.x + 0.5;
    let mut down = content.y > room.y + 0.5;
    if across && !down {
        down = content.y > room.y - bar + 0.5;
    }
    if down && !across {
        across = content.x > room.x - bar + 0.5;
    }
    [across, down]
}

/// The size content needs, from the size it took in room `given` the frame
/// before: content that filled the room exactly (a separator or a line of
/// text across it) takes what it is given and needs no bar, while content
/// smaller or larger kept its own size.
fn required(content: egui::Vec2, given: egui::Vec2) -> egui::Vec2 {
    let one = |content: f32, given: f32| {
        if (content - given).abs() < 0.5 {
            0.0
        } else {
            content
        }
    };
    egui::vec2(one(content.x, given.x), one(content.y, given.y))
}

/// What a scroll area remembers between frames.
#[derive(Clone, Copy)]
struct Memory {
    /// The size of the content and of the room it was given.
    content: egui::Vec2,
    given: egui::Vec2,
}

/// Show `add` in an area `room` large that scrolls both ways, with the
/// scroll bars it needs and only those. `size` is the size of the content
/// when it is known beforehand (a plot); otherwise the size it took in the
/// last frame is used. Returns what `add` returns.
pub fn show_both<R>(
    ui: &mut egui::Ui,
    id_salt: &str,
    room: egui::Vec2,
    size: Option<egui::Vec2>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let id = ui.make_persistent_id(("scroll-both-ways", id_salt));
    let memory_id = id.with("memory");
    let wanted_id = id.with("wanted");
    let bar = crate::wide_table::bar_room(ui);
    let room = room.max(egui::Vec2::ZERO);
    let content = size.unwrap_or_else(|| {
        ui.data(|d| d.get_temp::<Memory>(memory_id))
            .map_or(egui::Vec2::ZERO, |m| required(m.content, m.given))
    });
    let [across, down] = needed(room, content, bar);
    let whole = egui::Rect::from_min_size(ui.available_rect_before_wrap().min, room);
    let view = egui::Rect::from_min_size(
        whole.min,
        (room - egui::vec2(f32::from(u8::from(down)), f32::from(u8::from(across))) * bar)
            .max(egui::Vec2::ZERO),
    );
    let wanted: [Option<f32>; 2] = ui
        .data_mut(|d| d.remove_temp(wanted_id))
        .unwrap_or_default();
    let mut area = egui::ScrollArea::both()
        .id_salt(id.with("area"))
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    // Without a bar there is nothing to scroll to: an offset kept from
    // when there was would leave the content moved out of view.
    match (across, wanted[0]) {
        (false, _) => area = area.horizontal_scroll_offset(0.0),
        (true, Some(offset)) => area = area.horizontal_scroll_offset(offset),
        _ => {}
    }
    match (down, wanted[1]) {
        (false, _) => area = area.vertical_scroll_offset(0.0),
        (true, Some(offset)) => area = area.vertical_scroll_offset(offset),
        _ => {}
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(id.with("child"))
            .max_rect(view)
            .layout(*ui.layout()),
    );
    let output = area.show(&mut child, add);
    ui.data_mut(|d| {
        d.insert_temp(
            memory_id,
            Memory {
                content: output.content_size,
                given: output.inner_rect.size(),
            },
        )
    });
    let offset = output.state.unclamped_offset();
    let shown = output.state.clamped_offset();
    let mut dragged = [None, None];
    // Content that shrank leaves egui's offset past its end while the
    // scroll area's own bars are hidden; it is brought back next frame.
    for axis in 0..2 {
        let most = (output.content_size[axis] - output.inner_rect.size()[axis]).max(0.0);
        if offset[axis] > most + 0.5 {
            dragged[axis] = Some(most);
        }
    }
    if across {
        let track = egui::Rect::from_x_y_ranges(view.x_range(), view.bottom()..=whole.bottom());
        dragged[0] = bar_along(
            ui,
            id.with("across"),
            track,
            0,
            shown.x,
            output.content_size.x,
            output.inner_rect.width(),
        );
    }
    if down {
        let track = egui::Rect::from_x_y_ranges(view.right()..=whole.right(), view.y_range());
        dragged[1] = bar_along(
            ui,
            id.with("down"),
            track,
            1,
            shown.y,
            output.content_size.y,
            output.inner_rect.height(),
        );
    }
    if dragged.iter().any(Option::is_some) {
        ui.data_mut(|d| d.insert_temp(wanted_id, dragged));
        ui.ctx().request_repaint();
    }
    ui.advance_cursor_after_rect(whole);
    output.inner
}

/// Draw a scroll bar in `area`, along `axis` (0 across, 1 down), at its far
/// edge, for content `content` long seen through a view `view` long,
/// scrolled by `offset`. Returns the offset to scroll to when the bar is
/// dragged or clicked. Nothing is drawn when the content fits.
pub fn bar_along(
    ui: &mut egui::Ui,
    id: egui::Id,
    area: egui::Rect,
    axis: usize,
    offset: f32,
    content: f32,
    view: f32,
) -> Option<f32> {
    let most = content - view;
    if most <= 0.5 || area.size()[axis] <= 0.0 || !ui.is_rect_visible(area) {
        return None;
    }
    let scroll = ui.spacing().scroll;
    // The bar's thickness, at the far edge of the area across it.
    let far = if axis == 1 {
        area.right()
    } else {
        area.bottom()
    };
    let thickness =
        (far - scroll.bar_outer_margin - scroll.bar_width)..=(far - scroll.bar_outer_margin);
    let along_range = if axis == 1 {
        area.y_range()
    } else {
        area.x_range()
    };
    let make = |along: egui::Rangef| {
        if axis == 1 {
            egui::Rect::from_x_y_ranges(thickness.clone(), along)
        } else {
            egui::Rect::from_x_y_ranges(along, thickness.clone())
        }
    };
    let bar = make(along_range);
    let length_of_bar = along_range.span();
    let length = (length_of_bar * view / content)
        .max(scroll.handle_min_length)
        .min(length_of_bar);
    let travel = (length_of_bar - length).max(1.0);
    let handle_at = |offset: f32| {
        let start = along_range.min + travel * (offset / most).clamp(0.0, 1.0);
        make(egui::Rangef::new(start, start + length))
    };
    let handle = handle_at(offset);
    let response = ui.interact(bar, id, egui::Sense::click_and_drag());
    let pointer = response.interact_pointer_pos().map(|p| p[axis]);
    let grab_id = id.with("grab");
    let mut wanted = None;
    if response.drag_started() {
        // Where the button went down, not where the drag was recognised.
        let origin = ui
            .input(|i| i.pointer.press_origin())
            .map(|p| p[axis])
            .or(pointer);
        if let Some(pointer) = origin {
            // Grabbed on the handle, it keeps its place under the pointer;
            // elsewhere, the handle's middle jumps to the pointer.
            let grab = if (handle.min[axis]..=handle.max[axis]).contains(&pointer) {
                pointer - handle.min[axis]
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
            let start = pointer - grab - along_range.min;
            wanted = Some((start / travel * most).clamp(0.0, most));
        }
    } else if response.clicked() {
        // A click beside the handle moves a page that way.
        if let Some(pointer) = pointer {
            if pointer < handle.min[axis] {
                wanted = Some((offset - view).max(0.0));
            } else if pointer > handle.max[axis] {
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

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: f32 = 10.0;

    #[test]
    fn content_that_fits_the_room_needs_no_bar() {
        let room = egui::vec2(400.0, 300.0);
        // Within a bar of the room both ways: the case egui swapped bars
        // over without end.
        assert_eq!(needed(room, egui::vec2(395.0, 295.0), BAR), [false, false]);
        assert_eq!(needed(room, egui::vec2(400.4, 300.4), BAR), [false, false]);
        assert_eq!(needed(room, egui::Vec2::ZERO, BAR), [false, false]);
    }

    #[test]
    fn a_bar_that_takes_the_room_another_needs_brings_that_one_too() {
        let room = egui::vec2(400.0, 300.0);
        // Too tall; the vertical bar leaves too little width.
        assert_eq!(needed(room, egui::vec2(395.0, 500.0), BAR), [true, true]);
        // Too tall; narrow enough to fit beside the bar.
        assert_eq!(needed(room, egui::vec2(380.0, 500.0), BAR), [false, true]);
        // Too wide; the horizontal bar leaves too little height.
        assert_eq!(needed(room, egui::vec2(900.0, 295.0), BAR), [true, true]);
        assert_eq!(needed(room, egui::vec2(900.0, 280.0), BAR), [true, false]);
    }

    #[test]
    fn content_that_filled_its_room_takes_what_it_is_given() {
        let given = egui::vec2(390.0, 300.0);
        assert_eq!(required(given, given), egui::Vec2::ZERO);
        assert_eq!(
            required(egui::vec2(390.2, 700.0), given),
            egui::vec2(0.0, 700.0)
        );
        assert_eq!(
            required(egui::vec2(395.0, 120.0), given),
            egui::vec2(395.0, 120.0)
        );
    }
}
