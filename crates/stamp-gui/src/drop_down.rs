//! Drop-down lists that can be searched.
//!
//! egui's combo box lists its choices and nothing more, which is hard to use
//! once there are hundreds of them (a list of samples, the values of a
//! metadata field). [`show`] opens a long list with a search box above it:
//! typing keeps the choices that contain what is typed, and Enter takes the
//! first of them. Only the rows in view are drawn, so the list costs the
//! same however long it is. A short list is the plain combo box.

use eframe::egui;
use egui::{Id, Key, PopupCloseBehavior, ScrollArea, TextStyle, TextWrapMode};

/// A list of more choices than this opens with a search box.
pub const SEARCH_FROM: usize = 10;

/// The most height of a searched list; the rest is scrolled to.
const LIST_HEIGHT: f32 = 320.0;

/// The least and the most width of a searched list. It is as wide as its
/// longest choice needs within these, so that it does not change width as
/// the choices in view change.
const LIST_WIDTH: std::ops::RangeInclusive<f32> = 160.0..=480.0;

/// Which of `names` to list for what is `typed`, by place: those that
/// contain it, in any case, with the ones that start with it first and
/// each of the two in the order of the list. Everything, in order, when
/// nothing is typed.
pub fn matching<S: AsRef<str>>(names: &[S], typed: &str) -> Vec<usize> {
    let needle = typed.trim().to_lowercase();
    if needle.is_empty() {
        return (0..names.len()).collect();
    }
    let mut starting = Vec::new();
    let mut containing = Vec::new();
    for (place, name) in names.iter().enumerate() {
        match name.as_ref().to_lowercase().find(&needle) {
            Some(0) => starting.push(place),
            Some(_) => containing.push(place),
            None => {}
        }
    }
    starting.extend(containing);
    starting
}

/// What a drop-down list is of.
pub struct Choices<'a, S> {
    /// The name of each choice, which is what the search looks through.
    pub names: &'a [S],
    /// The choice made now, by place: a long list opens scrolled to it.
    pub current: Option<usize>,
    /// The places with a line above them, which divide the list into
    /// groups. The lines are drawn while nothing is typed.
    pub breaks: &'a [usize],
    /// Whether a choice closes the list. A list of boxes to tick stays
    /// open.
    pub closes: bool,
}

impl<'a, S> Choices<'a, S> {
    /// A list of `names` with `current` chosen, which a choice closes.
    pub fn new(names: &'a [S], current: Option<usize>) -> Choices<'a, S> {
        Choices {
            names,
            current,
            breaks: &[],
            closes: true,
        }
    }
}

/// What happened to a drop-down list this frame.
pub struct Shown {
    /// The box itself, for hover text.
    pub response: egui::Response,
    /// The place of the choice taken with Enter in the search box.
    pub entered: Option<usize>,
}

/// What is typed in the search box of the list `id`, kept while it is open.
#[derive(Clone, Default)]
struct Typed {
    text: String,
    /// The width the longest choice needs, measured as the list opens;
    /// `None` until then.
    width: Option<f32>,
}

/// Shows `combo`, a box that drops a list of `choices`, drawing each
/// choice in view with `row`, which is given its place. `row` acts on a
/// click itself; `closes` says whether [`show`] then closes the list.
/// `id` keeps what is typed, and is the list's own.
pub fn show<S: AsRef<str>>(
    combo: egui::ComboBox,
    ui: &mut egui::Ui,
    id: Id,
    choices: &Choices<'_, S>,
    row: impl FnMut(&mut egui::Ui, usize) -> egui::Response,
) -> Shown {
    show_with(combo, ui, id, choices, row, |_| {})
}

/// As [`show`], with `below` drawn under the list, where it stays in view
/// as the list scrolls.
pub fn show_with<S: AsRef<str>>(
    combo: egui::ComboBox,
    ui: &mut egui::Ui,
    id: Id,
    choices: &Choices<'_, S>,
    mut row: impl FnMut(&mut egui::Ui, usize) -> egui::Response,
    below: impl FnOnce(&mut egui::Ui),
) -> Shown {
    let names = choices.names;
    if names.len() <= SEARCH_FROM {
        let response = combo
            .show_ui(ui, |ui| {
                for place in 0..names.len() {
                    if place > 0 && choices.breaks.contains(&place) {
                        ui.separator();
                    }
                    row(ui, place);
                }
                below(ui);
            })
            .response;
        return Shown {
            response,
            entered: None,
        };
    }
    let id = id.with("drop-down-search");
    let mut entered = None;
    let combo = combo
        // The list scrolls under the search box, not with it.
        .height(f32::INFINITY)
        // A click in the search box, or on the scroll bar, is not a choice.
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let mut typed: Typed = ui.data(|d| d.get_temp(id)).unwrap_or_default();
            let spacing = ui.spacing().clone();
            let opening = typed.width.is_none();
            let width = *typed.width.get_or_insert_with(|| {
                let font = TextStyle::Button.resolve(ui.style());
                let longest = names
                    .iter()
                    .map(|name| {
                        let name = name.as_ref().to_string();
                        ui.painter()
                            .layout_no_wrap(name, font.clone(), egui::Color32::PLACEHOLDER)
                            .size()
                            .x
                    })
                    .fold(0.0, f32::max);
                // Room for a tick box before the name and the scroll bar
                // after it.
                longest
                    + 2.0 * spacing.button_padding.x
                    + spacing.icon_width
                    + spacing.icon_spacing
                    + spacing.scroll.bar_width
                    + spacing.scroll.bar_inner_margin
            });
            ui.set_min_width(width.clamp(*LIST_WIDTH.start(), *LIST_WIDTH.end()));
            let edit = ui.add(
                egui::TextEdit::singleline(&mut typed.text)
                    .hint_text("Search")
                    .desired_width(f32::INFINITY),
            );
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            // Typing goes to the search box from the moment the list opens.
            if !edit.has_focus() {
                edit.request_focus();
            }
            let searching = !typed.text.trim().is_empty();
            let listed = matching(names, &typed.text);
            if enter && searching {
                entered = listed.first().copied();
            }
            ui.separator();
            let row_height = spacing
                .interact_size
                .y
                .max(ui.text_style_height(&TextStyle::Button) + 2.0 * spacing.button_padding.y);
            // The list keeps the height of all its choices (or the most
            // shown at once) however few are listed for what is typed. A
            // pop-up is measured as it opens and cannot grow afterwards, so
            // a list that shrank to its matches would stay that short once
            // the search was cleared; and a list that opens upwards would
            // move the search box with every letter.
            let all =
                names.len() as f32 * (row_height + spacing.item_spacing.y) - spacing.item_spacing.y;
            let height = all.min(LIST_HEIGHT);
            let mut area = ScrollArea::vertical()
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false]);
            if edit.changed() {
                // Other choices are listed: from their top.
                area = area.vertical_scroll_offset(0.0);
            } else if opening {
                // The choice made now in view, a few rows down.
                let above = choices.current.map_or(0, |place| place.saturating_sub(3));
                area = area
                    .vertical_scroll_offset(above as f32 * (row_height + spacing.item_spacing.y));
            }
            // The groups of a list are of different heights where a line
            // divides them, so such a list is drawn whole.
            let lines = !searching && choices.breaks.iter().any(|&place| place > 0);
            let mut clicked = false;
            if listed.is_empty() {
                area.show(ui, |ui| ui.weak("Nothing matches"));
            } else if lines {
                area.show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                    for &place in &listed {
                        if place > 0 && choices.breaks.contains(&place) {
                            ui.separator();
                        }
                        clicked |= row(ui, place).clicked();
                    }
                });
            } else {
                area.show_rows(ui, row_height, listed.len(), |ui, rows| {
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                    for &place in &listed[rows] {
                        clicked |= row(ui, place).clicked();
                    }
                });
            }
            below(ui);
            if choices.closes && (clicked || entered.is_some()) {
                ui.close();
            }
            if entered.is_some() {
                // The search starts again, for the next box to tick.
                typed.text.clear();
            }
            ui.data_mut(|d| d.insert_temp(id, typed));
        });
    if combo.inner.is_none() {
        // Closed: it opens again with nothing typed.
        ui.data_mut(|d| d.remove::<Typed>(id));
    }
    Shown {
        response: combo.response,
        entered,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_keeps_the_names_that_contain_it_with_those_that_start_with_it_first() {
        let names = [
            "Deep cutting",
            "Core",
            "Shallow cutting",
            "cutting fluid",
            "Produced water",
        ];
        // Nothing typed: the list as it is.
        assert_eq!(matching(&names, ""), vec![0, 1, 2, 3, 4]);
        assert_eq!(matching(&names, "  "), vec![0, 1, 2, 3, 4]);
        // In any case; the name that starts with it before those that
        // contain it, which keep the order of the list.
        assert_eq!(matching(&names, "CUT"), vec![3, 0, 2]);
        assert_eq!(matching(&names, "c"), vec![1, 3, 0, 2, 4]);
        // Spaces around what is typed are not part of it; those inside are.
        assert_eq!(matching(&names, " produced w "), vec![4]);
        assert!(matching(&names, "glacier").is_empty());
    }
}
