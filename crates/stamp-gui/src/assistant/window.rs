//! The assistant's menu, panels, windows and status-bar controls.

use eframe::egui;

use super::describe;
use super::launch::Agent;
use crate::icons;
use crate::layout::Frame;
use crate::StampApp;

/// The Assistant menu.
pub(crate) fn menu(app: &mut StampApp, ui: &mut egui::Ui) {
    let wizard = egui::Button::new(icons::label(icons::SLIDERS, "Analysis wizard..."))
        .shortcut_text(ui.ctx().format_shortcut(&crate::app::shortcut::WIZARD));
    if ui
        .add(wizard)
        .on_hover_text("A few questions that lead to the test and plots for your data")
        .clicked()
    {
        app.show_wizard(true);
    }
    ui.separator();
    let sharing = app.assistant.server.is_some();
    for agent in Agent::ALL {
        if ui
            .button(icons::label(
                icons::TERMINAL,
                &format!("Open {}", agent.name()),
            ))
            .on_hover_text(format!(
                "Ask {}, in a panel of its own, about your data and plots, and have it \
                 change them. Needs {}. It reads your data and results; see What is shared \
                 in the documentation.",
                agent.name(),
                agent.accounts()
            ))
            .clicked()
        {
            show_agent(app, ui.ctx(), agent);
        }
    }
    ui.separator();
    let activity = egui::Button::new(icons::label(icons::PULSE, "Chat activity"))
        .selected(app.assistant.show_window);
    if ui
        .add(activity)
        .on_hover_text("Every request the assistant has made of STAMP")
        .clicked()
    {
        app.assistant.show_window = !app.assistant.show_window;
    }
    if ui
        .add_enabled(
            sharing,
            egui::Button::new(icons::label(icons::PLUGS, "Stop sharing")),
        )
        .on_hover_text(
            "Stop letting the assistant reach this session. The program keeps running, but \
             can no longer read or change anything in STAMP.",
        )
        .clicked()
    {
        app.assistant_stop_sharing();
    }
    ui.separator();
    let copy = ui
        .button(icons::label(
            icons::CLIPBOARD_TEXT,
            "Copy description for AI",
        ))
        .on_hover_text(
            "Copy a description of the data, the analysis, the plot and the top results, \
             to paste into a chat with Claude, ChatGPT or Gemini",
        );
    if copy.clicked() {
        let text = describe::everything(app);
        ui.ctx().copy_text(text);
        app.show_notice(
            "A description of the session, the plot and the top results is on the clipboard.\n\
             Paste it into a chat with an AI assistant and ask your question. To include the \
             plot itself, also use Edit > Copy image and paste that too.",
        );
    }
    ui.separator();
    if ui
        .add_enabled(
            app.can_undo_assistant_change(),
            egui::Button::new(icons::label(
                icons::ARROW_COUNTER_CLOCKWISE,
                "Undo assistant's last change",
            )),
        )
        .on_hover_text(
            "Put back the analysis and plot as they were before the assistant's last change, \
             or before the analysis wizard last set up an analysis",
        )
        .clicked()
    {
        app.undo_assistant_change();
    }
}

/// The assistant's part of the status bar: that an assistant is connected,
/// and an Undo button for its changes.
pub(crate) fn status(app: &mut StampApp, ui: &mut egui::Ui) {
    if let Some(server) = &app.assistant.server {
        let text = if server.clients() > 0 {
            "Assistant connected"
        } else {
            "Sharing with assistant"
        };
        if ui
            .link(text)
            .on_hover_text("STAMP is sharing this session with an AI assistant. Click for details.")
            .clicked()
        {
            app.assistant.show_window = true;
        }
        ui.separator();
    }
    if app.can_undo_assistant_change() {
        if ui
            .small_button("Undo assistant's last change")
            .on_hover_text(
                "Put back the analysis and plot as they were before the assistant's last \
                 change",
            )
            .clicked()
        {
            app.undo_assistant_change();
        }
        ui.separator();
    }
}

/// The assistant's windows.
pub(crate) fn windows(app: &mut StampApp, ctx: &egui::Context) {
    activity_window(app, ctx);
}

/// The panel of `agent`.
pub fn frame_of(agent: Agent) -> Frame {
    match agent {
        Agent::OpenCode => Frame::OpenCode,
        Agent::ClaudeCode => Frame::ClaudeCode,
        Agent::Antigravity => Frame::Antigravity,
    }
}

/// The assistant program whose panel `frame` is, if it is one.
pub fn agent_of(frame: Frame) -> Option<Agent> {
    Agent::ALL
        .into_iter()
        .find(|agent| frame_of(*agent) == frame)
}

/// Assistant > Open Claude Code (or another assistant): its panel, in
/// front, if it is already running, otherwise [`start_agent`].
pub fn show_agent(app: &mut StampApp, ctx: &egui::Context, agent: Agent) {
    let running = app
        .assistant
        .panel(agent)
        .terminal
        .as_ref()
        .is_some_and(|terminal| !terminal.has_exited());
    if running {
        app.assistant.agent = agent;
        app.open_frame(frame_of(agent));
        return;
    }
    start_agent(app, ctx, agent);
}

/// Run `agent` in its panel (replacing what ran there before), after its
/// installer if it is not installed. What is shared is described in the
/// documentation (the assistant page).
pub fn start_agent(app: &mut StampApp, ctx: &egui::Context, agent: Agent) {
    let install = agent.find().is_none();
    if let Err(message) = open_agent(app, ctx, agent, install) {
        app.show_notice(message);
    }
}

/// Start sharing (if not already), prepare the working folder for `agent`
/// and run it in its panel, or its installer first when `install` is set.
pub fn open_agent(
    app: &mut StampApp,
    ctx: &egui::Context,
    agent: Agent,
    install: bool,
) -> Result<(), String> {
    if wait_for_version(app, ctx, agent, install, false) {
        return Ok(());
    }
    open_agent_now(app, ctx, agent, install)
}

/// A start of OpenCode waiting for it to give its version.
pub(crate) struct WaitingStart {
    agent: Agent,
    install: bool,
    /// In the computer's own terminal rather than the panel.
    outside: bool,
    program: std::path::PathBuf,
}

/// True if the start of `agent` waits for its version: OpenCode is asked
/// it on a thread of its own (it can take seconds, longer while it updates
/// itself) rather than holding up the window, and the start goes on once
/// it has answered ([`resume_waiting_start`]).
fn wait_for_version(
    app: &mut StampApp,
    ctx: &egui::Context,
    agent: Agent,
    install: bool,
    outside: bool,
) -> bool {
    if agent != Agent::OpenCode || install {
        return false;
    }
    let Some(program) = agent.find() else {
        return false;
    };
    let waker = ctx.clone();
    if super::launch::ask_opencode_version(&program, move || waker.request_repaint()) {
        return false;
    }
    app.assistant.waiting = Some(WaitingStart {
        agent,
        install,
        outside,
        program,
    });
    true
}

/// Go on with a start that waited for OpenCode's version, once it is over.
/// Called each frame.
pub(crate) fn resume_waiting_start(app: &mut StampApp, ctx: &egui::Context) {
    let Some(start) = &app.assistant.waiting else {
        return;
    };
    let waker = ctx.clone();
    if !super::launch::ask_opencode_version(&start.program, move || waker.request_repaint()) {
        return;
    }
    let Some(start) = app.assistant.waiting.take() else {
        return;
    };
    let started = if start.outside {
        open_agent_outside_now(app, ctx, start.agent)
    } else {
        open_agent_now(app, ctx, start.agent, start.install)
    };
    if let Err(message) = started {
        app.show_notice(message);
    }
}

fn open_agent_now(
    app: &mut StampApp,
    ctx: &egui::Context,
    agent: Agent,
    install: bool,
) -> Result<(), String> {
    let name = agent.name();
    let server = start_sharing(app, ctx)?;
    let (url, token) = (server.url(), server.token().to_string());
    let folder = super::launch::working_folder()
        .ok_or_else(|| format!("STAMP could not find a folder to run {name} in."))?;
    let found = if install {
        None
    } else {
        Some(
            agent
                .find()
                .ok_or_else(|| format!("{name} was not found."))?,
        )
    };
    let written = match &found {
        Some(program) => agent.prepare(&folder, &url, &token, program),
        None => agent.prepare_install(&folder, &url, &token),
    };
    let script = written.map_err(|e| {
        format!(
            "Could not prepare {name}'s folder {}: {e}",
            folder.display()
        )
    })?;
    let (program, args) = match &found {
        Some(program) => agent.command(program),
        None => super::launch::script_command(&script),
    };
    let label = if install {
        format!("Installing {name}")
    } else {
        name.to_string()
    };
    run_in_panel(app, ctx, agent, &label, &program, &args, &folder)
        .map_err(|e| format!("Could not start {name}: {e}"))
}

/// Run `program` in the panel of `agent`, in `folder` (ending what ran in
/// the panel before), and show the panel in front.
pub fn run_in_panel(
    app: &mut StampApp,
    ctx: &egui::Context,
    agent: Agent,
    label: &str,
    program: &str,
    args: &[String],
    folder: &std::path::Path,
) -> std::io::Result<()> {
    let terminal =
        super::terminal::Terminal::spawn(ctx, label, program, args, folder, Default::default())?;
    app.assistant.panel_mut(agent).terminal = Some(terminal);
    app.assistant.agent = agent;
    app.open_frame(frame_of(agent));
    Ok(())
}

/// Open `agent` in the computer's own terminal instead of its panel.
pub fn open_agent_outside(
    app: &mut StampApp,
    ctx: &egui::Context,
    agent: Agent,
) -> Result<(), String> {
    if wait_for_version(app, ctx, agent, false, true) {
        return Ok(());
    }
    open_agent_outside_now(app, ctx, agent)
}

fn open_agent_outside_now(
    app: &mut StampApp,
    ctx: &egui::Context,
    agent: Agent,
) -> Result<(), String> {
    let name = agent.name();
    let server = start_sharing(app, ctx)?;
    let (url, token) = (server.url(), server.token().to_string());
    let folder = super::launch::working_folder()
        .ok_or_else(|| format!("STAMP could not find a folder to run {name} in."))?;
    let written = match agent.find() {
        Some(program) => agent.prepare(&folder, &url, &token, &program),
        None => agent.prepare_install(&folder, &url, &token),
    };
    let script = written.map_err(|e| {
        format!(
            "Could not prepare {name}'s folder {}: {e}",
            folder.display()
        )
    })?;
    super::launch::open_terminal(&script, name)
}

/// The height of the row of buttons beneath a panel's terminal, with the
/// room above and below it.
const BUTTON_ROW: f32 = 30.0;

/// The panel of an assistant program (OpenCode, Claude Code, Google
/// Antigravity): its terminal, and beneath it, at the right, the buttons
/// Separate terminal and Restart. The panels start as tabs on the right of the
/// window and can be moved like any frame. Closing a panel's tab hides it
/// and leaves the program running; a program ends when it is quit in its
/// terminal (`/exit`), and the panel then says so beside the buttons.
pub(crate) fn panel(app: &mut StampApp, ui: &mut egui::Ui, agent: Agent) {
    let ctx = ui.ctx().clone();
    let name = agent.name();
    let mut restart = false;
    let mut outside = false;
    let whole = ui.available_rect_before_wrap();
    let (above, below) = whole.split_top_bottom_at_y((whole.max.y - BUTTON_ROW).max(whole.min.y));
    ui.scope_builder(egui::UiBuilder::new().max_rect(above), |ui| {
        let waiting = app
            .assistant
            .waiting
            .as_ref()
            .is_some_and(|start| start.agent == agent && !start.outside);
        match &mut app.assistant.panel_mut(agent).terminal {
            Some(terminal) => terminal.show(ui),
            None => {
                egui::Frame::new().inner_margin(6).show(ui, |ui| {
                    if waiting {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Asking {name} for its version..."));
                        });
                    } else {
                        ui.label(format!("{name} is not running. Restart starts it."));
                    }
                });
            }
        }
    });
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(below.shrink2(egui::vec2(6.0, 0.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
        |ui| {
            // At the right of the panel, Separate terminal then Restart:
            // drawn from the right, so the last of them first.
            let terminal = app.assistant.panel(agent).terminal.as_ref();
            restart = ui
                .button("Restart")
                .on_hover_text(match terminal {
                    Some(_) => format!("End {name} and start it again"),
                    None => format!("Start {name}"),
                })
                .clicked();
            outside = ui
                .button("Separate terminal")
                .on_hover_text(format!(
                    "Open {name} in the computer's own terminal instead, and close this panel"
                ))
                .clicked();
            if terminal.is_some_and(|terminal| terminal.has_exited()) {
                ui.weak(format!("{name} has ended"));
            }
        },
    );
    ui.advance_cursor_after_rect(whole);
    // What ran in the panel is replaced once the program starts again.
    if restart {
        start_agent(app, &ctx, agent);
    }
    if outside {
        match open_agent_outside(app, &ctx, agent) {
            // It runs outside now: the one in the panel ends, and the
            // panel closes.
            Ok(()) => {
                let panel = app.assistant.panel_mut(agent);
                panel.terminal = None;
                panel.shown = false;
            }
            Err(message) => app.show_notice(message),
        }
    }
}

/// Start the server if it is not running, and return it.
pub fn start_sharing<'a>(
    app: &'a mut StampApp,
    ctx: &egui::Context,
) -> Result<&'a super::server::Server, String> {
    if app.assistant.server.is_none() {
        let waker = ctx.clone();
        let server = super::server::Server::start(move || waker.request_repaint())
            .map_err(|e| format!("Could not start sharing: {e}"))?;
        app.assistant.server = Some(server);
    }
    Ok(app.assistant.server.as_ref().expect("just started"))
}

fn activity_window(app: &mut StampApp, ctx: &egui::Context) {
    let mut open = app.assistant.show_window;
    let mut stop = false;
    let mut reopen = false;
    egui::Window::new("Chat activity")
        .open(&mut open)
        .default_size([520.0, 360.0])
        .show(ctx, |ui| {
            match &app.assistant.server {
                Some(server) => {
                    ui.label(format!(
                        "Sharing this session at {} ({}).",
                        server.url(),
                        if server.clients() > 0 {
                            "connected"
                        } else {
                            "not connected yet"
                        }
                    ));
                    ui.horizontal(|ui| {
                        stop = ui.button("Stop sharing").clicked();
                        reopen = ui
                            .button(format!("Open {} again", app.assistant.agent.name()))
                            .clicked();
                    });
                }
                None => {
                    ui.label("Not sharing. Open an assistant from the Assistant menu to start.");
                }
            }
            if let Some(folder) = super::launch::working_folder() {
                ui.label(format!("STAMP's assistant folder: {}", folder.display()));
            }
            ui.separator();
            ui.label(egui::RichText::new("What the assistant asked for, latest first").strong());
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if app.assistant.log.is_empty() {
                        ui.label("Nothing yet.");
                    }
                    for entry in app.assistant.log.iter().rev() {
                        let heading = if entry.args == "{}" || entry.args == "null" {
                            entry.tool.clone()
                        } else {
                            format!("{} {}", entry.tool, entry.args)
                        };
                        let color = if entry.is_error {
                            ui.visuals().error_fg_color
                        } else {
                            ui.visuals().strong_text_color()
                        };
                        ui.label(egui::RichText::new(heading).monospace().color(color));
                        ui.label(&entry.answer);
                        ui.add_space(4.0);
                    }
                });
        });
    app.assistant.show_window = open;
    if stop {
        app.assistant_stop_sharing();
    }
    if reopen {
        let agent = app.assistant.agent;
        show_agent(app, ctx, agent);
    }
}
