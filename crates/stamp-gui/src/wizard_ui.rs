//! The window of the analysis wizard: the questions of `wizard.rs` as
//! cards, each with a small drawing of what it means and an "i" button for
//! a longer explanation. Every choice is always drawn; those the loaded
//! data cannot support are greyed and say why. The same window shows the
//! tests "at a glance": a table with a row for each test.

use eframe::egui;
use egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};

use crate::app::{alphabetical, name_order, StampApp};
use crate::icons;
use crate::plots::PlotKind;
use crate::session::Mode;
use crate::wizard::{
    Availability, Choice, Comparison, Data, Design, Facts, Goal, Picture, Question, Setting, Step,
    GLANCE,
};

/// Size of a card.
const CARD: egui::Vec2 = vec2(236.0, 172.0);
/// Size of the description on a card, in points.
const SMALL: f32 = 11.5;
/// Height of the drawing at the top of a card.
const PICTURE: f32 = 56.0;

/// Colours of the drawings: two groups, two more, and a neutral ink.
const BLUE: Color32 = Color32::from_rgb(86, 148, 204);
const ORANGE: Color32 = Color32::from_rgb(235, 140, 60);
const GREEN: Color32 = Color32::from_rgb(110, 170, 90);
const PURPLE: Color32 = Color32::from_rgb(150, 120, 190);
const RED: Color32 = Color32::from_rgb(210, 80, 70);

/// The wizard, in a window in front of the others, which stays open when
/// a recommendation is set up so that its other plots can be shown.
pub fn show(app: &mut StampApp, ctx: &egui::Context) {
    if !app.show_wizard {
        return;
    }
    let mut open = true;
    egui::Window::new("Analysis wizard")
        .open(&mut open)
        .order(egui::Order::Foreground)
        .default_size([780.0, 720.0])
        .min_width(520.0)
        .resizable(true)
        .collapsible(false)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| contents(app, ui));
        });
    if !open {
        app.show_wizard(false);
    }
}

fn contents(app: &mut StampApp, ui: &mut egui::Ui) {
    // "Adjust for" here and in the Statistics panel are one choice.
    app.sync_wizard_adjust_for();
    let facts = app.wizard_facts();
    ui.horizontal(|ui| {
        ui.selectable_value(&mut app.wizard.glance, false, "Step by step")
            .on_hover_text("A sequence of questions leading to a recommended analysis");
        ui.selectable_value(&mut app.wizard.glance, true, "At a glance")
            .on_hover_text(
                "All tests in one table: the question each answers, what it does and what it \
                 assumes",
            );
    });
    ui.separator();
    if app.wizard.glance {
        glance(app, ui, &facts);
        ui.add_space(8.0);
        ui.separator();
        if ui.button("Close").clicked() {
            app.show_wizard(false);
        }
        return;
    }
    trail(app, ui);
    ui.separator();
    let step = app.wizard.step();
    ui.add_space(4.0);
    ui.label(RichText::new(step.heading()).heading().strong());
    match step {
        Step::Result => result(app, ui, &facts),
        _ => {
            let hint = match step {
                Step::Design => Some(
                    "This decides whether each subject is compared with itself, the groups \
                     are compared with each other, or the comparison is adjusted for \
                     another variable that differs between the groups.",
                ),
                Step::Data => {
                    Some("Choose the description closest to your data and your question.")
                }
                _ => None,
            };
            if let Some(hint) = hint {
                ui.label(RichText::new(hint).weak());
            }
            ui.add_space(4.0);
            explanation(app, ui);
            if step == Step::Comparison {
                data_summary(app, ui, &facts);
            }
            if step == Step::Data {
                subject_field(app, ui, &facts);
                covariate_fields(app, ui, &facts);
            }
            cards(app, ui, step, &facts);
        }
    }
    ui.add_space(8.0);
    ui.separator();
    ui.horizontal(|ui| {
        if ui
            .add_enabled(step != Step::Comparison, egui::Button::new("Back"))
            .clicked()
        {
            app.wizard.back();
        }
        if ui
            .add_enabled(step != Step::Comparison, egui::Button::new("Start over"))
            .clicked()
        {
            app.wizard.restart();
        }
        if ui.button("Close").clicked() {
            app.show_wizard(false);
        }
    });
}

/// How many samples are loaded and, if some are left out of the analyses
/// (switched off, or not kept by the sample filter), how many take part:
/// "Loaded: 158 samples (157 active)."
pub fn loaded_label(app: &StampApp, facts: &Facts) -> String {
    let active = app.session.metadata.as_ref().map(|metadata| {
        metadata
            .samples()
            .iter()
            .filter(|sample| metadata.is_active(sample))
            .count()
    });
    match active {
        Some(active) if active != facts.samples => {
            format!("Loaded: {} samples ({active} active).", facts.samples)
        }
        _ => format!("Loaded: {} samples.", facts.samples),
    }
}

/// Width and height of the drawing of a test in the table.
const GLANCE_PICTURE: egui::Vec2 = vec2(60.0, 40.0);
/// How much of its place in the table a drawing takes.
const GLANCE_SCALE: f32 = 0.95;
/// Width of the column that names the test.
const GLANCE_TEST: f32 = 168.0;

/// The tests at a glance: a row for each, under what it is for, with when
/// to use it, what it does and what it assumes. Tests the loaded data
/// cannot support are greyed and say why; the others lead to their
/// recommendation.
fn glance(app: &mut StampApp, ui: &mut egui::Ui, facts: &Facts) {
    ui.add_space(4.0);
    if facts.samples > 0 {
        if app.wizard.setting_info.is_some() {
            explanation(app, ui);
        }
        data_summary(app, ui, facts);
        ui.add_space(12.0);
    }

    let gap = 10.0;
    let column =
        ((ui.available_width() - GLANCE_PICTURE.x - GLANCE_TEST - 4.0 * gap) / 3.0).max(110.0);
    let cell = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.allocate_ui_with_layout(
            vec2(width, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 2.0;
                add(ui);
            },
        );
    };
    let text = |ui: &mut egui::Ui, text: RichText| {
        ui.add(egui::Label::new(text.size(SMALL)).wrap());
    };
    let visuals = ui.visuals().clone();
    let mut follow = None;
    for (index, goal) in Goal::ALL.into_iter().enumerate() {
        ui.add_space(6.0);
        // What the tests below are for, over the drawing and the name of
        // each; beside the first, the headings of the other columns.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            cell(ui, GLANCE_PICTURE.x + gap + GLANCE_TEST, &mut |ui| {
                ui.label(
                    RichText::new(goal.heading())
                        .strong()
                        .color(visuals.selection.stroke.color),
                );
            });
            if index == 0 {
                for heading in ["Use it when", "What it does", "What it assumes"] {
                    cell(ui, column, &mut |ui| {
                        text(ui, RichText::new(heading).strong())
                    });
                }
            }
        });
        ui.separator();
        // Every other row of a section is shaded, to keep the eye on its
        // row across the columns.
        let shade = visuals
            .window_fill
            .lerp_to_gamma(visuals.text_color(), 0.05);
        for (place, row) in GLANCE.iter().filter(|row| row.goal == goal).enumerate() {
            let availability = row.comparison(facts);
            let available = availability.is_ok();
            let dim = |text: &str| {
                let text = RichText::new(text);
                if available {
                    text
                } else {
                    text.weak()
                }
            };
            // The shading goes behind the row, whose height is known only
            // once it is laid out.
            let band = ui.painter().add(egui::Shape::Noop);
            let shaded = place % 2 == 1;
            let laid_out = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let (picture, _) = ui.allocate_exact_size(GLANCE_PICTURE, Sense::hover());
                // Drawn a little smaller than its place, and not cut off at
                // the edges of it: dots and outlines reach past the points
                // they are centred on.
                draw_picture(
                    &ui.painter_at(picture.expand(4.0)),
                    Rect::from_center_size(picture.center(), GLANCE_PICTURE * GLANCE_SCALE),
                    row.picture(),
                    &Pens::new(
                        visuals.text_color(),
                        if shaded { shade } else { visuals.window_fill },
                        if available { 1.0 } else { 0.3 },
                    ),
                );
                cell(ui, GLANCE_TEST, &mut |ui| {
                    ui.add(egui::Label::new(dim(row.test).strong()).wrap());
                    match &availability {
                        Ok(_) => {
                            ui.add_space(6.0);
                            if ui
                                .small_button("Show")
                                .on_hover_text("Show recommendations for this test")
                                .clicked()
                            {
                                follow = Some(row);
                            }
                        }
                        Err(reason) => {
                            text(ui, RichText::new(reason).color(visuals.warn_fg_color));
                        }
                    }
                });
                for words in [row.when, row.does, row.assumes] {
                    cell(ui, column, &mut |ui| text(ui, dim(words)));
                }
            });
            if shaded {
                let across = ui.max_rect().x_range();
                let down = laid_out.response.rect.y_range().expand(4.0);
                ui.painter().set(
                    band,
                    egui::Shape::rect_filled(Rect::from_x_y_ranges(across, down), 2.0, shade),
                );
            }
            ui.add_space(8.0);
        }
    }
    if let Some(row) = follow {
        app.wizard.follow(row, facts);
    }
}

/// The answers so far; clicking one returns to its question.
fn trail(app: &mut StampApp, ui: &mut egui::Ui) {
    let steps = app.wizard.steps();
    let current = app.wizard.step();
    let mut go_to = None;
    ui.horizontal_wrapped(|ui| {
        for (index, step) in steps.iter().enumerate() {
            if index > 0 {
                ui.weak("\u{203A}");
            }
            let text = match app.wizard.answer(*step) {
                Some(answer) => format!("{}. {}: {}", index + 1, step.name(), short(answer)),
                None => format!("{}. {}", index + 1, step.name()),
            };
            if *step == current {
                ui.label(RichText::new(text).strong());
            } else if ui
                .link(text)
                .on_hover_text("Return to this question")
                .clicked()
            {
                go_to = Some(*step);
            }
        }
    });
    if let Some(step) = go_to {
        app.wizard.go_to(step);
    }
}

/// A choice in a few words, for the trail of answers.
fn short(choice: Choice) -> &'static str {
    match choice {
        Choice::Design(Design::Independent) => "Different subjects",
        Choice::Design(Design::Matched) => "The same subjects",
        Choice::Design(Design::Adjusted) => "Another variable differs",
        Choice::Data(Data::Typical) => "Most data",
        Choice::Data(Data::SmallOrExtreme) => "Small groups or extreme samples",
        Choice::Data(Data::MostlyAbsent) => "Features absent from most samples",
        Choice::Data(Data::Presence) => "Found in more samples",
        Choice::Data(Data::Dominated) => "A few features dominate",
        other => other.title(),
    }
}

/// What is loaded, and the group field, which decides what can be compared.
fn data_summary(app: &mut StampApp, ui: &mut egui::Ui, facts: &Facts) {
    if facts.samples == 0 {
        return;
    }
    let fields: Vec<String> = app
        .session
        .metadata
        .as_ref()
        .map(|m| alphabetical(m.fields().to_vec()))
        .unwrap_or_default();
    let levels: Vec<String> = app
        .session
        .tree
        .as_ref()
        .map(|tree| tree.hierarchy_headings().to_vec())
        .unwrap_or_default();
    ui.label(loaded_label(app, facts));
    if levels.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            let level = app.session.profile_level.clone();
            let depth = levels.iter().position(|l| *l == level).unwrap_or(0);
            // "Entire sample", or a level above the profile level.
            const ENTIRE: &str = "Entire sample";
            let mut parents = vec![ENTIRE.to_string()];
            parents.extend(levels[..depth].iter().cloned());
            let parent = app
                .session
                .parent_level
                .clone()
                .unwrap_or_else(|| ENTIRE.to_string());
            ui.label("Parent level:");
            if let Some(chosen) = pick(ui, "wizard-parent-level", &parent, &parents) {
                app.wizard_will_change();
                let chosen = (chosen != ENTIRE).then_some(chosen);
                app.set_profile_level(&level, chosen.as_deref());
            }
            setting_info(app, ui, Setting::ParentLevel);
            ui.add_space(8.0);
            ui.label("Profile level:");
            if let Some(chosen) = pick(ui, "wizard-profile-level", &level, &levels) {
                app.wizard_will_change();
                // The parent level must stay above the profile level.
                let depth = levels.iter().position(|l| *l == chosen).unwrap_or(0);
                let parent = app
                    .session
                    .parent_level
                    .clone()
                    .filter(|p| levels[..depth].contains(p));
                app.set_profile_level(&chosen, parent.as_deref());
            }
            setting_info(app, ui, Setting::ProfileLevel);
        });
    }
    ui.horizontal_wrapped(|ui| {
        if fields.is_empty() {
            ui.weak("No metadata: only two samples can be compared.");
            return;
        }
        ui.label("Group field:");
        let mut field = facts.group_field.clone().unwrap_or_default();
        let before = field.clone();
        egui::ComboBox::from_id_salt("wizard-group-field")
            .selected_text(field.clone())
            .show_ui(ui, |ui| {
                for name in &fields {
                    ui.selectable_value(&mut field, name.clone(), name);
                }
            });
        if field != before {
            app.wizard_will_change();
            app.session.set_group_field(&field);
        }
        setting_info(app, ui, Setting::GroupField);
        let groups: Vec<String> = facts
            .groups
            .iter()
            .map(|(name, size)| format!("{name} ({size})"))
            .collect();
        ui.weak(match groups.len() {
            0 => "No groups with samples.".to_string(),
            n if n > 6 => format!("{n} groups."),
            _ => format!("Groups: {}.", groups.join(", ")),
        });
    });
    ui.add_space(4.0);
}

/// The field that says which samples came from the same subject, for a
/// matched design.
fn subject_field(app: &mut StampApp, ui: &mut egui::Ui, facts: &Facts) {
    if app.wizard.design != Some(Design::Matched) {
        return;
    }
    let Some(comparison) = app.wizard.comparison else {
        return;
    };
    let mut fields = facts.matching_fields(comparison).to_vec();
    fields.sort_by(|(a, _), (b, _)| name_order(a, b));
    ui.horizontal(|ui| {
        ui.label("Subjects are named by:");
        let mut field = app.wizard.subject_field.clone().unwrap_or_default();
        egui::ComboBox::from_id_salt("wizard-subject-field")
            .selected_text(field.clone())
            .show_ui(ui, |ui| {
                for (name, subjects) in fields {
                    ui.selectable_value(
                        &mut field,
                        name.clone(),
                        format!("{name} ({subjects} subjects matched)"),
                    );
                }
            });
        if Some(&field) != app.wizard.subject_field.as_ref() && !field.is_empty() {
            app.wizard.subject_field = Some(field);
        }
    });
    ui.add_space(4.0);
}

/// The fields an adjusted design is adjusted for.
fn covariate_fields(app: &mut StampApp, ui: &mut egui::Ui, facts: &Facts) {
    if app.wizard.design != Some(Design::Adjusted) {
        return;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Adjust for:");
        changed = crate::app::adjust_for_control(
            ui,
            "wizard-adjust-for",
            &facts.covariates_for(app.wizard.comparison),
            &mut app.wizard.covariates,
        );
    });
    if changed {
        app.wizard_adjust_for_changed();
    }
    ui.add_space(4.0);
}

/// The cards of a step, as many to a row as fit.
fn cards(app: &mut StampApp, ui: &mut egui::Ui, step: Step, facts: &Facts) {
    let choices = app.wizard.choices(step, facts);
    let suggested = match (step, app.wizard.comparison, app.wizard.design) {
        (Step::Data, Some(comparison), Some(design)) => facts.suggested(comparison, design),
        _ => None,
    };
    let spacing = 10.0;
    let per_row = (((ui.available_width() + spacing) / (CARD.x + spacing)).floor() as usize).max(1);
    let mut chosen = None;
    let mut explain = None;
    for row in choices.chunks(per_row) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = spacing;
            for (choice, availability) in row {
                let note = suggested
                    .as_ref()
                    .filter(|(data, _)| Choice::Data(*data) == *choice)
                    .map(|(_, reason)| reason.as_str());
                match card(
                    ui,
                    *choice,
                    availability,
                    note,
                    app.wizard.info == Some(*choice),
                ) {
                    Clicked::Card => chosen = Some(*choice),
                    Clicked::Info => explain = Some(*choice),
                    Clicked::Nothing => {}
                }
            }
        });
        ui.add_space(spacing);
    }
    if let Some(choice) = explain {
        app.wizard.info = if app.wizard.info == Some(choice) {
            None
        } else {
            Some(choice)
        };
        app.wizard.setting_info = None;
    }
    if let Some(choice) = chosen {
        app.wizard.choose(choice, facts);
    }
}

enum Clicked {
    Nothing,
    Card,
    Info,
}

/// One choice: its drawing, name, a line of description, and either the
/// reason it cannot be chosen or a note that the data suggest it.
fn card(
    ui: &mut egui::Ui,
    choice: Choice,
    availability: &Availability,
    note: Option<&str>,
    explained: bool,
) -> Clicked {
    let available = availability.is_available();
    let sense = if available {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(CARD, sense);
    let visuals = ui.visuals().clone();
    let hovered = available && response.hovered();
    let fill = if hovered {
        visuals.widgets.hovered.weak_bg_fill
    } else if available {
        visuals.widgets.inactive.weak_bg_fill
    } else {
        // Flat against the window, where the choices that can be made
        // stand out from it.
        visuals.window_fill
    };
    let stroke = if hovered {
        Stroke::new(1.5, visuals.selection.stroke.color)
    } else if note.is_some() && available {
        Stroke::new(1.5, GREEN)
    } else {
        visuals.widgets.noninteractive.bg_stroke
    };
    ui.painter()
        .rect(rect, 8.0, fill, stroke, StrokeKind::Inside);
    if available {
        response
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand);
    }

    let inner = rect.shrink(10.0);
    let picture = Rect::from_min_size(inner.min, vec2(inner.width(), PICTURE));
    let fade = if available { 1.0 } else { 0.3 };
    draw(
        &ui.painter_at(picture),
        picture,
        choice,
        &Pens::new(visuals.text_color(), fill, fade),
    );

    let text = Rect::from_min_max(pos2(inner.left(), picture.bottom() + 6.0), inner.max);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.spacing_mut().item_spacing.y = 2.0;
    let label = |text: RichText| egui::Label::new(text).wrap().selectable(false);
    let dim = |text: RichText| if available { text } else { text.weak() };
    child.add(label(dim(RichText::new(choice.title()).strong())));
    match availability {
        Availability::Yes => {
            child.add(label(RichText::new(choice.summary()).size(SMALL)));
            if let Some(note) = note {
                child.add(label(RichText::new(note).size(SMALL).color(GREEN)));
            }
        }
        Availability::No(reason) => {
            child.add(label(
                RichText::new(reason)
                    .size(SMALL)
                    .color(visuals.warn_fg_color),
            ));
        }
    }

    // The "i" button, in the corner; it works for greyed choices too.
    let corner = Rect::from_min_size(
        pos2(rect.right() - 28.0, rect.top() + 6.0),
        vec2(22.0, 22.0),
    );
    let info = ui
        .put(
            corner,
            egui::Button::new(RichText::new(icons::INFO).size(16.0))
                .frame(false)
                .selected(explained),
        )
        .on_hover_ui(|ui| explanation_tip(ui, choice.title(), choice.info()));
    if info.clicked() {
        Clicked::Info
    } else if available && response.clicked() {
        Clicked::Card
    } else {
        Clicked::Nothing
    }
}

/// The longer explanation of the choice whose "i" was clicked.
fn explanation(app: &mut StampApp, ui: &mut egui::Ui) {
    let (title, text) = match (app.wizard.setting_info, app.wizard.info) {
        (Some(setting), _) => (setting.title(), setting.info()),
        (None, Some(choice)) => (choice.title(), choice.info()),
        (None, None) => return,
    };
    let mut close = false;
    egui::Frame::group(ui.style())
        .fill(ui.visuals().faint_bg_color)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(icons::label(icons::INFO, title)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    close = ui.small_button("Close").clicked();
                });
            });
            ui.label(text);
        });
    ui.add_space(6.0);
    if close {
        app.wizard.info = None;
        app.wizard.setting_info = None;
    }
}

/// The tooltip of an "i" button: the explanation it opens, in full.
fn explanation_tip(ui: &mut egui::Ui, title: &str, text: &str) {
    ui.set_max_width(380.0);
    ui.label(RichText::new(title).strong());
    ui.label(text);
}

/// The "i" button of a setting of the first page: its explanation when
/// pointed at, and shown in full above the choices when clicked.
fn setting_info(app: &mut StampApp, ui: &mut egui::Ui, setting: Setting) {
    let shown = app.wizard.setting_info == Some(setting);
    let info = ui
        .add(
            egui::Button::new(RichText::new(icons::INFO).size(14.0))
                .frame(false)
                .selected(shown),
        )
        .on_hover_ui(|ui| explanation_tip(ui, setting.title(), setting.info()));
    if info.clicked() {
        app.wizard.setting_info = (!shown).then_some(setting);
        app.wizard.info = None;
    }
}

/// Where the answers lead: what will be set, why, the plots, and the
/// button that sets it up.
fn result(app: &mut StampApp, ui: &mut egui::Ui, facts: &Facts) {
    let Some(recommendation) = app.wizard.recommendation(facts) else {
        ui.label("The loaded data no longer support this path. Go back and choose again.");
        return;
    };
    ui.add_space(2.0);
    ui.label(
        RichText::new(&recommendation.heading)
            .size(20.0)
            .strong()
            .color(ui.visuals().selection.stroke.color),
    );
    ui.add_space(6.0);

    let mut show_plot: Option<Option<PlotKind>> = None;
    if ui
        .add(egui::Button::new(
            RichText::new("Set up this analysis").strong(),
        ))
        .on_hover_text(
            "Applies these settings in the Statistics panel, runs the analysis and shows the \
             first plot",
        )
        .clicked()
    {
        show_plot = Some(None);
    }
    // An adjusted test of the features with no field chosen yet: what the
    // button sets up instead, said rather than done silently.
    let unadjusted = (app.wizard.needs_covariates() && !recommendation.change.sets_design)
        .then(|| app.wizard.without_adjustment(facts));
    match &unadjusted {
        Some(Some(plain)) => {
            ui.label(
                RichText::new(format!(
                    "No field to adjust for is chosen, so this sets up {}, not adjusted. \
                     Choose a field under Adjust for to adjust.",
                    plain.heading
                ))
                .color(ui.visuals().warn_fg_color),
            );
        }
        Some(None) => {
            ui.label(
                RichText::new("Choose a field to adjust for (Adjust for, below).")
                    .color(ui.visuals().warn_fg_color),
            );
        }
        None => {}
    }
    ui.add_space(6.0);

    // The single-feature plots show the feature chosen here.
    let one_feature = recommendation
        .plots
        .iter()
        .any(|(plot, _)| plot.uses_selected_feature(recommendation.mode));
    section(ui, "Data used", |ui| {
        data_used(app, ui, facts, recommendation.mode, one_feature);
    });
    // The data compared are chosen above; the rest is shown as it will be
    // set.
    let shown = match &unadjusted {
        Some(Some(plain)) => plain,
        _ => &recommendation,
    };
    let settings: Vec<&(&str, String)> = shown
        .settings
        .iter()
        .filter(|(label, _)| !DATA_ROWS.contains(label))
        .collect();
    if !settings.is_empty() {
        section(ui, "What will be set", |ui| {
            egui::Grid::new("wizard-settings")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    for (label, value) in settings {
                        ui.weak(format!("{label}:"));
                        ui.label(value);
                        ui.end_row();
                    }
                });
        });
    }

    section(ui, "Why", |ui| {
        ui.label(&recommendation.why);
        if let Some(caution) = recommendation.caution {
            ui.add_space(4.0);
            ui.label(RichText::new(caution).color(ui.visuals().warn_fg_color));
        }
    });

    section(ui, "Plots to look at", |ui| {
        egui::Grid::new("wizard-plots")
            .num_columns(3)
            .spacing([12.0, 3.0])
            .show(ui, |ui| {
                for (plot, purpose) in &recommendation.plots {
                    if ui.add(egui::Button::new("Show").small()).clicked() {
                        show_plot = Some(Some(*plot));
                    }
                    ui.label(RichText::new(plot.name()).strong());
                    ui.label(*purpose);
                    ui.end_row();
                }
            });
    });

    if !recommendation.alternatives.is_empty() {
        section(ui, "Alternatives", |ui| {
            for alternative in &recommendation.alternatives {
                ui.label(format!("\u{2022} {alternative}"));
            }
        });
    }
    if let Some(report) = recommendation.report {
        section(ui, "What to report", |ui| {
            ui.label(report);
        });
    }
    if let Some(plot) = show_plot {
        app.apply_wizard(plot);
    }
}

/// Rows of a recommendation's settings that [`data_used`] lets the user
/// choose instead of showing.
const DATA_ROWS: [&str; 5] = [
    "Samples",
    "Groups",
    "Numeric field",
    "Samples paired by",
    "Adjust for",
];

/// The data an analysis of `mode` uses, each a choice among those the
/// loaded data allow: the two samples, the two groups (and the field that
/// pairs them), the groups compared (and the field that names their
/// subjects), or the numeric field; and, when a recommended plot shows one
/// feature, that feature. Choosing changes the Statistics panel (or the
/// feature selected in the Feature table) at once, as the group field and
/// profile level of the first page do, and the recommendation follows.
fn data_used(app: &mut StampApp, ui: &mut egui::Ui, facts: &Facts, mode: Mode, one_feature: bool) {
    let comparison = app.wizard.comparison;
    let matched = app.wizard.design == Some(Design::Matched);
    let adjusted = app.wizard.design == Some(Design::Adjusted);
    let feature = one_feature && !facts.features.is_empty();
    // A row for each choice: its name, then its control. The names take
    // the width of the longest of those shown, so that the controls line
    // up; a control that wraps onto further lines (the group tick boxes)
    // makes its own row taller without reaching into the next.
    const PAIRED: &str = "Samples paired by:";
    let mut labels: Vec<&str> = match mode {
        Mode::TwoSamples => vec!["Sample 1:", "Sample 2:"],
        Mode::TwoGroups => vec!["Group 1:", "Group 2:"],
        Mode::MultipleGroups => vec!["Groups:"],
        Mode::Correlation => vec!["Numeric field:"],
    };
    if matches!(mode, Mode::TwoGroups | Mode::MultipleGroups) && matched {
        labels.push(PAIRED);
    }
    if mode != Mode::TwoSamples && adjusted {
        labels.push("Adjust for:");
    }
    if feature {
        labels.push("Feature:");
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let width = labels
        .iter()
        .map(|label| {
            ui.painter()
                .layout_no_wrap(label.to_string(), font.clone(), Color32::PLACEHOLDER)
                .size()
                .x
        })
        .fold(0.0, f32::max);
    match mode {
        Mode::TwoSamples => {
            let names = active_samples(app);
            let (first, second) = (
                app.session.samples.sample1.clone(),
                app.session.samples.sample2.clone(),
            );
            data_row(ui, width, "Sample 1:", |ui| {
                let others: Vec<String> = names.iter().filter(|n| **n != second).cloned().collect();
                if let Some(chosen) = pick(ui, "wizard-sample1", &first, &others) {
                    app.wizard_will_change();
                    app.session.samples.sample1 = chosen;
                    app.session.invalidate(Mode::TwoSamples);
                }
            });
            data_row(ui, width, "Sample 2:", |ui| {
                let others: Vec<String> = names.iter().filter(|n| **n != first).cloned().collect();
                if let Some(chosen) = pick(ui, "wizard-sample2", &second, &others) {
                    app.wizard_will_change();
                    app.session.samples.sample2 = chosen;
                    app.session.invalidate(Mode::TwoSamples);
                }
            });
        }
        Mode::TwoGroups => {
            let Some((first, second)) = facts.two_groups.clone() else {
                return;
            };
            let names: Vec<String> = alphabetical(facts.groups.iter().map(|(n, _)| n.clone()));
            data_row(ui, width, "Group 1:", |ui| {
                let others: Vec<String> = names.iter().filter(|n| **n != second).cloned().collect();
                if let Some(chosen) = pick(ui, "wizard-group1", &first, &others) {
                    app.wizard_will_change();
                    app.session.groups.group1 = chosen;
                    app.session.groups.group2 = Some(second.clone());
                    app.session.invalidate(Mode::TwoGroups);
                }
            });
            data_row(ui, width, "Group 2:", |ui| {
                let others: Vec<String> = names.iter().filter(|n| **n != first).cloned().collect();
                if let Some(chosen) = pick(ui, "wizard-group2", &second, &others) {
                    app.wizard_will_change();
                    app.session.groups.group2 = Some(chosen);
                    app.session.invalidate(Mode::TwoGroups);
                }
            });
            if matched {
                subject_row(app, ui, facts, Comparison::TwoGroups, width, PAIRED);
            }
            covariate_row(app, ui, facts, width);
        }
        Mode::MultipleGroups => {
            data_row(ui, width, "Groups:", |ui| group_ticks(app, ui, comparison));
            if matched {
                subject_row(app, ui, facts, Comparison::MultipleGroups, width, PAIRED);
            }
            covariate_row(app, ui, facts, width);
        }
        Mode::Correlation => {
            data_row(ui, width, "Numeric field:", |ui| {
                let field = app.session.correlation.field.clone().unwrap_or_default();
                let fields = alphabetical(facts.numeric_fields.iter().cloned());
                if let Some(chosen) = pick(ui, "wizard-numeric-field", &field, &fields) {
                    app.wizard_will_change();
                    app.session.set_correlation_field(Some(chosen));
                }
            });
            covariate_row(app, ui, facts, width);
        }
    }
    if feature {
        data_row(ui, width, "Feature:", |ui| {
            let feature = app.session.selected_feature.clone().unwrap_or_default();
            if let Some(chosen) = pick_searching(ui, "wizard-feature", &feature, &facts.features) {
                app.wizard_will_change();
                app.select_feature(&chosen);
            }
        });
    }
}

/// A row of the data used: `label` in a column `width` wide, then its
/// control in the rest of the line, on as many lines as it needs.
fn data_row(ui: &mut egui::Ui, width: f32, label: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let height = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(
            vec2(width, height),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(vec2(width, height));
                ui.weak(label);
            },
        );
        ui.vertical(control);
    });
}

/// The samples the two-sample analysis can compare: those not switched off
/// in the metadata table, in alphabetical order, as the Statistics panel
/// offers them.
fn active_samples(app: &StampApp) -> Vec<String> {
    let metadata = app.session.metadata.as_ref();
    let mut names: Vec<String> = app
        .session
        .tree
        .as_ref()
        .map(|t| t.sample_names().to_vec())
        .unwrap_or_default();
    names.sort_by(|a, b| name_order(a, b));
    names
        .into_iter()
        .filter(|name| metadata.is_none_or(|m| !m.contains(name) || m.is_active(name)))
        .collect()
}

/// A tick box for each group, as in the group list: unticking one switches
/// its samples off everywhere. While three or more groups are compared, the
/// last three cannot be unticked, so that the comparison stays possible.
fn group_ticks(app: &mut StampApp, ui: &mut egui::Ui, comparison: Option<Comparison>) {
    let Some(grouping) = app.session.grouping() else {
        return;
    };
    // Every group, as in the group list: unticking one switches its
    // samples off, and ticking it switches them on again.
    let groups: Vec<(String, usize)> = grouping
        .names()
        .map(|name| {
            let size = grouping.samples(name).map_or(0, <[String]>::len);
            (name.to_string(), size)
        })
        .collect();
    let minimum = if comparison == Some(Comparison::MultipleGroups) {
        3
    } else {
        2
    };
    let ticked = groups
        .iter()
        .filter(|(name, _)| app.session.multi.active_groups.contains(name))
        .count();
    ui.horizontal_wrapped(|ui| {
        for (name, size) in &groups {
            let mut active = app.session.multi.active_groups.contains(name);
            let enabled = !active || ticked > minimum;
            let response = ui
                .add_enabled(
                    enabled,
                    egui::Checkbox::new(&mut active, format!("{name} ({size})")),
                )
                .on_disabled_hover_text(format!("The comparison needs at least {minimum} groups"));
            if response.changed() {
                app.wizard_will_change();
                app.session.set_group_ticked(name, active);
            }
        }
    });
}

/// The fields an adjusted design is adjusted for, in the grid of the data
/// used.
fn covariate_row(app: &mut StampApp, ui: &mut egui::Ui, facts: &Facts, width: f32) {
    if app.wizard.design != Some(Design::Adjusted) {
        return;
    }
    let mut changed = false;
    data_row(ui, width, "Adjust for:", |ui| {
        changed = crate::app::adjust_for_control(
            ui,
            "wizard-adjust-for-row",
            &facts.covariates_for(app.wizard.comparison),
            &mut app.wizard.covariates,
        );
    });
    if changed {
        app.wizard_adjust_for_changed();
    }
}

/// The field that pairs or matches the samples, among those that do.
fn subject_row(
    app: &mut StampApp,
    ui: &mut egui::Ui,
    facts: &Facts,
    comparison: Comparison,
    width: f32,
    label: &str,
) {
    let fields: Vec<String> = alphabetical(
        facts
            .matching_fields(comparison)
            .iter()
            .map(|(name, _)| name.clone()),
    );
    data_row(ui, width, label, |ui| {
        let field = app.wizard.subject_field.clone().unwrap_or_default();
        if let Some(chosen) = pick(ui, "wizard-subject-row", &field, &fields) {
            app.wizard.subject_field = Some(chosen);
        }
    });
}

/// A drop-down box of `options` showing `current`: the option chosen, if
/// it differs.
fn pick(ui: &mut egui::Ui, id: &str, current: &str, options: &[String]) -> Option<String> {
    let mut chosen = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for option in options {
                if ui.selectable_label(option == current, option).clicked() && option != current {
                    chosen = Some(option.clone());
                }
            }
        });
    chosen
}

/// As [`pick`], for long lists: a search box at the top of the list keeps
/// the options that contain what is typed (in any case), and Enter chooses
/// the first of them.
fn pick_searching(
    ui: &mut egui::Ui,
    id: &str,
    current: &str,
    options: &[String],
) -> Option<String> {
    let search_id = ui.scope_id().with((id, "search"));
    let mut search: String = ui.data_mut(|d| d.get_temp(search_id).unwrap_or_default());
    let mut chosen = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .height(f32::INFINITY)
        .show_ui(ui, |ui| {
            ui.set_min_width(260.0);
            let edit = ui.add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text("Search")
                    .desired_width(f32::INFINITY),
            );
            // Typing goes to the search box as soon as the list opens.
            if !edit.has_focus() {
                edit.request_focus();
            }
            let needle = search.to_lowercase();
            let matching: Vec<&String> = options
                .iter()
                .filter(|option| needle.is_empty() || option.to_lowercase().contains(&needle))
                .collect();
            if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                if let Some(first) = matching.first() {
                    chosen = Some((*first).clone());
                    ui.close();
                }
            }
            ui.separator();
            if matching.is_empty() {
                ui.weak("Nothing matches.");
            }
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for option in matching {
                        if ui
                            .selectable_label(option == current, option.as_str())
                            .clicked()
                        {
                            chosen = Some(option.clone());
                        }
                    }
                });
        });
    if chosen.is_some() {
        search.clear();
    }
    ui.data_mut(|d| d.insert_temp(search_id, search));
    chosen.filter(|option| option != current)
}

/// A part of the result page: a heading that folds its contents away, as
/// the sections of the Statistics frame do. Open to begin with.
fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(4.0);
    egui::CollapsingHeader::new(RichText::new(title).heading())
        .default_open(true)
        .show(ui, add);
}

/// How a drawing is made: the colour of its lines, and how much it is
/// faded (for a choice that cannot be made).
struct Pens {
    ink: Color32,
    fade: f32,
    /// The colour of the card behind the drawing.
    background: Color32,
}

impl Pens {
    /// Pens for a drawing on `background`, with lines the colour of the
    /// text, at a strength from 0 to 1.
    fn new(text: Color32, background: Color32, fade: f32) -> Pens {
        let mut pens = Pens {
            ink: Color32::BLACK,
            fade,
            background,
        };
        pens.ink = pens.color(text);
        pens
    }

    /// A colour of the drawing, faded towards the card if the choice
    /// cannot be made. Opaque, so that shapes that overlap do not show.
    fn color(&self, color: Color32) -> Color32 {
        self.mix(color, self.fade)
    }

    /// `color` at a strength from 0 (the card's own colour) to 1.
    fn mix(&self, color: Color32, strength: f32) -> Color32 {
        let channel = |from: u8, to: u8| {
            (from as f32 + (to as f32 - from as f32) * strength.clamp(0.0, 1.0)).round() as u8
        };
        Color32::from_rgb(
            channel(self.background.r(), color.r()),
            channel(self.background.g(), color.g()),
            channel(self.background.b(), color.b()),
        )
    }

    fn line(&self) -> Stroke {
        Stroke::new(1.2, self.ink)
    }
}

/// A point of a drawing, from fractions of its rectangle.
fn at(rect: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        rect.left() + x * rect.width(),
        rect.top() + y * rect.height(),
    )
}

/// A column of dots at `x`, at the heights `ys`.
fn dots(painter: &egui::Painter, rect: Rect, x: f32, ys: &[f32], color: Color32) {
    for y in ys {
        painter.circle_filled(at(rect, x, *y), 3.6, color);
    }
}

/// The two axes of a small plot.
fn axes(painter: &egui::Painter, rect: Rect, pens: &Pens) {
    painter.line_segment([at(rect, 0.12, 0.05), at(rect, 0.12, 0.92)], pens.line());
    painter.line_segment([at(rect, 0.12, 0.92), at(rect, 0.92, 0.92)], pens.line());
}

/// A stacked bar from the bottom of the drawing, of the given shares.
fn stacked(painter: &egui::Painter, rect: Rect, x: f32, shares: &[(f32, Color32)], pens: &Pens) {
    let mut top = 0.92;
    for (share, color) in shares {
        let height = share * 0.84;
        painter.rect_filled(
            Rect::from_min_max(at(rect, x - 0.07, top - height), at(rect, x + 0.07, top)),
            0.0,
            pens.color(*color),
        );
        top -= height;
    }
}

/// The drawing of every test of the "At a glance" table, six to a row at
/// the size they have in the table, each with the name of its test
/// beneath: for looking at them together. Returns where each was drawn.
pub fn picture_sheet(ui: &mut egui::Ui) -> Vec<Rect> {
    let cell = GLANCE_PICTURE + vec2(70.0, 40.0);
    let origin = ui.max_rect().min + vec2(12.0, 12.0);
    let pens = Pens::new(ui.visuals().text_color(), ui.visuals().panel_fill, 1.0);
    let mut drawn = Vec::new();
    for (index, row) in GLANCE.iter().enumerate() {
        let corner = origin + vec2((index % 6) as f32 * cell.x, (index / 6) as f32 * cell.y);
        let rect = Rect::from_min_size(corner + vec2(35.0, 0.0), GLANCE_PICTURE);
        draw_picture(
            &ui.painter_at(rect.expand(4.0)),
            Rect::from_center_size(rect.center(), GLANCE_PICTURE * GLANCE_SCALE),
            row.picture(),
            &pens,
        );
        ui.painter().text(
            pos2(rect.center().x, rect.bottom() + 6.0),
            egui::Align2::CENTER_TOP,
            row.test,
            egui::FontId::proportional(9.0),
            ui.visuals().text_color(),
        );
        drawn.push(rect);
    }
    drawn
}

/// A sample marked as differing in another variable: a green outline.
fn marked(painter: &egui::Painter, rect: Rect, x: f32, y: f32, pens: &Pens) {
    painter.circle_stroke(at(rect, x, y), 4.2, Stroke::new(1.4, pens.color(GREEN)));
}

/// The drawing beside a test of the "At a glance" table.
fn draw_picture(painter: &egui::Painter, rect: Rect, picture: Picture, pens: &Pens) {
    match picture {
        Picture::Choice(choice) => draw(painter, rect, choice, pens),
        Picture::Groups {
            columns,
            design,
            data,
        } => draw_groups(painter, rect, columns, design, data, pens),
        Picture::Question { question, adjusted } => {
            draw(painter, rect, Choice::Question(question), pens);
            if !adjusted {
                return;
            }
            // The samples that differ in the other variable.
            let samples: &[(f32, f32)] = match question {
                Question::Follow => &[(0.56, 0.4), (0.66, 0.44), (0.74, 0.22), (0.3, 0.78)],
                Question::Communities => &[
                    (0.22, 0.3),
                    (0.66, 0.4),
                    (0.8, 0.3),
                    (0.64, 0.72),
                    (0.78, 0.78),
                ],
                _ => &[],
            };
            for (x, y) in samples {
                marked(painter, rect, *x, *y, pens);
            }
        }
        Picture::Distances => {
            axes(painter, rect, pens);
            let purple = pens.color(PURPLE);
            // A pair of samples for each point: the further apart in the
            // variable, the further apart in composition.
            for (x, y) in [
                (0.2, 0.8),
                (0.24, 0.66),
                (0.32, 0.74),
                (0.36, 0.58),
                (0.44, 0.64),
                (0.48, 0.46),
                (0.54, 0.56),
                (0.6, 0.38),
                (0.66, 0.48),
                (0.72, 0.28),
                (0.78, 0.4),
                (0.84, 0.2),
            ] {
                painter.circle_filled(at(rect, x, y), 2.2, purple);
            }
            painter.line_segment(
                [at(rect, 0.18, 0.8), at(rect, 0.88, 0.2)],
                Stroke::new(1.5, pens.color(ORANGE)),
            );
        }
    }
}

/// Groups of samples as columns of dots. `columns` is two or four;
/// matched groups have each subject's samples joined by a line; adjusted
/// groups have the samples that differ in the other variable outlined,
/// more of them in some groups than in others. The data decide where the
/// dots are: evenly spread, few with one far from the rest, or filled
/// where the feature is present and hollow where it is absent.
fn draw_groups(
    painter: &egui::Painter,
    rect: Rect,
    columns: usize,
    design: Design,
    data: Data,
    pens: &Pens,
) {
    const SPREAD: [f32; 5] = [0.18, 0.34, 0.5, 0.66, 0.82];
    // Where each subject of a matched design lies in each group.
    const MATCHED: [[f32; 5]; 4] = [
        SPREAD,
        [0.3, 0.2, 0.62, 0.5, 0.86],
        [0.22, 0.4, 0.46, 0.7, 0.76],
        [0.36, 0.24, 0.6, 0.56, 0.9],
    ];
    const FEW: [[f32; 3]; 4] = [
        [0.62, 0.74, 0.86],
        [0.58, 0.72, 0.1],
        [0.5, 0.64, 0.78],
        [0.66, 0.78, 0.9],
    ];
    // In how many samples of each group the feature is present.
    const PRESENT: [usize; 4] = [4, 1, 3, 2];
    // Whether a sample of a group differs in the other variable: one of
    // the first group and every other one of the second, and so on, so
    // that the groups differ in it and the outlines stay apart.
    let differs = |group: usize, sample: usize, samples: usize| match group {
        0 => sample == samples - 1,
        1 => sample.is_multiple_of(2),
        2 => sample == samples / 2,
        _ => sample % 2 == 1,
    };
    let colors = [
        pens.color(BLUE),
        pens.color(ORANGE),
        pens.color(GREEN),
        pens.color(PURPLE),
    ];
    let xs: &[f32] = if columns > 2 {
        &[0.2, 0.4, 0.6, 0.8]
    } else {
        &[0.36, 0.64]
    };
    let heights = |group: usize| -> Vec<f32> {
        match data {
            Data::SmallOrExtreme => FEW[group].to_vec(),
            _ if design == Design::Matched && data != Data::Presence => MATCHED[group].to_vec(),
            _ => SPREAD.to_vec(),
        }
    };
    if design == Design::Matched {
        for group in 1..xs.len() {
            let (before, after) = (heights(group - 1), heights(group));
            for (from, to) in before.iter().zip(&after) {
                painter.line_segment(
                    [at(rect, xs[group - 1], *from), at(rect, xs[group], *to)],
                    pens.line(),
                );
            }
        }
    }
    for (group, x) in xs.iter().enumerate() {
        // Adjusted groups are told apart by the green outlines, so the
        // third and fourth keep to blue and orange.
        let color = if design == Design::Adjusted {
            colors[group % 2]
        } else {
            colors[group]
        };
        for (sample, y) in heights(group).iter().enumerate() {
            if data == Data::Presence && sample >= PRESENT[group] {
                painter.circle_stroke(at(rect, *x, *y), 3.2, Stroke::new(1.2, color));
            } else {
                painter.circle_filled(at(rect, *x, *y), 3.6, color);
            }
            if design == Design::Adjusted && differs(group, sample, heights(group).len()) {
                marked(painter, rect, *x, *y, pens);
            }
        }
    }
}

/// The drawing of a choice.
fn draw(painter: &egui::Painter, rect: Rect, choice: Choice, pens: &Pens) {
    let (blue, orange, green, purple, red) = (
        pens.color(BLUE),
        pens.color(ORANGE),
        pens.color(GREEN),
        pens.color(PURPLE),
        pens.color(RED),
    );
    const COLUMN: [f32; 5] = [0.18, 0.34, 0.5, 0.66, 0.82];
    match choice {
        Choice::Comparison(Comparison::TwoSamples) => {
            painter.circle_filled(at(rect, 0.36, 0.5), 9.0, blue);
            painter.circle_filled(at(rect, 0.64, 0.5), 9.0, orange);
        }
        Choice::Comparison(Comparison::TwoGroups) | Choice::Design(Design::Independent) => {
            dots(painter, rect, 0.36, &COLUMN, blue);
            dots(painter, rect, 0.64, &COLUMN, orange);
        }
        Choice::Comparison(Comparison::MultipleGroups) => {
            for (x, color) in [(0.2, blue), (0.4, orange), (0.6, green), (0.8, purple)] {
                dots(painter, rect, x, &COLUMN, color);
            }
        }
        Choice::Comparison(Comparison::Variable) => {
            painter.line_segment([at(rect, 0.08, 0.7), at(rect, 0.92, 0.7)], pens.line());
            painter.line_segment([at(rect, 0.92, 0.7), at(rect, 0.87, 0.6)], pens.line());
            painter.line_segment([at(rect, 0.92, 0.7), at(rect, 0.87, 0.8)], pens.line());
            for step in 0..7 {
                let x = 0.14 + 0.11 * step as f32;
                let shade = 0.35 + 0.65 * step as f32 / 6.0;
                painter.circle_filled(at(rect, x, 0.42), 4.0, pens.mix(blue, shade));
            }
        }
        Choice::Design(Design::Adjusted) => {
            // Two groups, and a variable (rings) more common in the second.
            dots(painter, rect, 0.36, &COLUMN, blue);
            dots(painter, rect, 0.64, &COLUMN, orange);
            let ring = Stroke::new(1.4, green);
            for (x, ys) in [(0.36, &COLUMN[4..]), (0.64, &COLUMN[1..])] {
                for y in ys {
                    painter.circle_stroke(at(rect, x, *y), 6.0, ring);
                }
            }
        }
        Choice::Design(Design::Matched) => {
            for (left, right) in COLUMN.iter().zip([0.3, 0.2, 0.62, 0.5, 0.86]) {
                painter.line_segment([at(rect, 0.36, *left), at(rect, 0.64, right)], pens.line());
                painter.circle_filled(at(rect, 0.36, *left), 3.6, blue);
                painter.circle_filled(at(rect, 0.64, right), 3.6, orange);
            }
        }
        Choice::Question(Question::Differ) => {
            painter.line_segment([at(rect, 0.2, 0.92), at(rect, 0.8, 0.92)], pens.line());
            painter.rect_filled(
                Rect::from_min_max(at(rect, 0.3, 0.62), at(rect, 0.44, 0.92)),
                0.0,
                blue,
            );
            painter.rect_filled(
                Rect::from_min_max(at(rect, 0.56, 0.3), at(rect, 0.7, 0.92)),
                0.0,
                orange,
            );
            // The bracket and star of a significant difference.
            painter.line_segment([at(rect, 0.37, 0.2), at(rect, 0.37, 0.12)], pens.line());
            painter.line_segment([at(rect, 0.37, 0.12), at(rect, 0.63, 0.12)], pens.line());
            painter.line_segment([at(rect, 0.63, 0.12), at(rect, 0.63, 0.2)], pens.line());
            painter.text(
                at(rect, 0.5, 0.1),
                egui::Align2::CENTER_CENTER,
                "*",
                egui::FontId::proportional(15.0),
                pens.ink,
            );
        }
        Choice::Question(Question::Follow) => {
            axes(painter, rect, pens);
            painter.line_segment(
                [at(rect, 0.18, 0.8), at(rect, 0.88, 0.18)],
                Stroke::new(1.5, orange),
            );
            for (x, y) in [
                (0.2, 0.72),
                (0.3, 0.78),
                (0.38, 0.55),
                (0.48, 0.6),
                (0.56, 0.4),
                (0.66, 0.44),
                (0.74, 0.22),
                (0.84, 0.28),
            ] {
                painter.circle_filled(at(rect, x, y), 3.2, blue);
            }
        }
        Choice::Question(Question::Together) => {
            // A small symmetric matrix of correlations.
            let values: [[f32; 4]; 4] = [
                [1.0, 0.8, -0.6, -0.3],
                [0.8, 1.0, -0.4, -0.7],
                [-0.6, -0.4, 1.0, 0.7],
                [-0.3, -0.7, 0.7, 1.0],
            ];
            let side = rect.height() / 4.0;
            let left = rect.center().x - 2.0 * side;
            for (row, cells) in values.iter().enumerate() {
                for (column, value) in cells.iter().enumerate() {
                    let color: Color32 = if *value > 0.0 { red } else { blue };
                    painter.rect_filled(
                        Rect::from_min_size(
                            pos2(left + column as f32 * side, rect.top() + row as f32 * side),
                            vec2(side - 1.0, side - 1.0),
                        ),
                        0.0,
                        pens.mix(color, value.abs()),
                    );
                }
            }
        }
        Choice::Question(Question::Communities) => {
            for (x, y) in [
                (0.22, 0.3),
                (0.3, 0.5),
                (0.2, 0.62),
                (0.36, 0.28),
                (0.34, 0.7),
            ] {
                painter.circle_filled(at(rect, x, y), 3.6, blue);
            }
            for (x, y) in [
                (0.66, 0.4),
                (0.74, 0.6),
                (0.8, 0.3),
                (0.64, 0.72),
                (0.78, 0.78),
            ] {
                painter.circle_filled(at(rect, x, y), 3.6, orange);
            }
            // Within the drawing, however small it is.
            let radius = (0.4 * rect.height()).min(22.0);
            painter.circle_stroke(at(rect, 0.28, 0.48), radius, Stroke::new(1.0, blue));
            painter.circle_stroke(at(rect, 0.73, 0.56), radius, Stroke::new(1.0, orange));
        }
        Choice::Question(Question::Diversity) => {
            for (x, top, bottom, low, high, color) in [
                (0.36, 0.5, 0.78, 0.9, 0.38, blue),
                (0.64, 0.18, 0.5, 0.66, 0.06, orange),
            ] {
                painter.line_segment([at(rect, x, high), at(rect, x, low)], pens.line());
                painter.rect(
                    Rect::from_min_max(at(rect, x - 0.08, top), at(rect, x + 0.08, bottom)),
                    0.0,
                    color,
                    pens.line(),
                    StrokeKind::Inside,
                );
                let middle = (top + bottom) / 2.0;
                painter.line_segment(
                    [at(rect, x - 0.08, middle), at(rect, x + 0.08, middle)],
                    pens.line(),
                );
            }
        }
        Choice::Question(Question::MadeOf) => {
            stacked(
                painter,
                rect,
                0.36,
                &[(0.45, BLUE), (0.3, ORANGE), (0.15, GREEN), (0.1, PURPLE)],
                pens,
            );
            stacked(
                painter,
                rect,
                0.64,
                &[(0.2, BLUE), (0.25, ORANGE), (0.4, GREEN), (0.15, PURPLE)],
                pens,
            );
        }
        Choice::Question(Question::Depth) => {
            axes(painter, rect, pens);
            // A curve that climbs and levels off.
            let points: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let x = i as f32 / 20.0;
                    at(
                        rect,
                        0.12 + 0.78 * x,
                        0.92 - 0.76 * (1.0 - (-4.0 * x).exp()),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(points, Stroke::new(1.8, blue)));
        }
        Choice::Data(Data::Typical) => {
            dots(painter, rect, 0.3, &[0.5, 0.62, 0.74, 0.86], blue);
            dots(painter, rect, 0.4, &[0.44, 0.56, 0.68, 0.8], blue);
            dots(painter, rect, 0.6, &[0.2, 0.32, 0.44, 0.56], orange);
            dots(painter, rect, 0.7, &[0.14, 0.26, 0.38, 0.5], orange);
        }
        Choice::Data(Data::SmallOrExtreme) => {
            dots(painter, rect, 0.36, &[0.7, 0.78, 0.86], blue);
            dots(painter, rect, 0.64, &[0.66, 0.76, 0.1], orange);
        }
        Choice::Data(Data::MostlyAbsent) => {
            painter.line_segment([at(rect, 0.1, 0.86), at(rect, 0.9, 0.86)], pens.line());
            for (index, x) in [0.16, 0.26, 0.36, 0.46, 0.56, 0.66, 0.76, 0.86]
                .iter()
                .enumerate()
            {
                let y = match index {
                    2 => 0.3,
                    6 => 0.5,
                    _ => 0.86,
                };
                painter.circle_filled(at(rect, *x, y), 3.6, if index < 4 { blue } else { orange });
            }
        }
        Choice::Data(Data::Presence) => {
            // Present (filled) in most samples of one group, few of the other.
            for (x, color, present) in [(0.36, blue, 4), (0.64, orange, 1)] {
                for (row, y) in COLUMN.iter().enumerate() {
                    if row < present {
                        painter.circle_filled(at(rect, x, *y), 4.0, color);
                    } else {
                        painter.circle_stroke(at(rect, x, *y), 3.6, Stroke::new(1.2, color));
                    }
                }
            }
        }
        Choice::Data(Data::Dominated) => {
            stacked(
                painter,
                rect,
                0.36,
                &[(0.8, BLUE), (0.1, ORANGE), (0.06, GREEN), (0.04, PURPLE)],
                pens,
            );
            stacked(
                painter,
                rect,
                0.64,
                &[(0.6, BLUE), (0.2, ORANGE), (0.12, GREEN), (0.08, PURPLE)],
                pens,
            );
        }
    }
}
