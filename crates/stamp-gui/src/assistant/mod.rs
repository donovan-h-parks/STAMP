//! The assistant: lets a language model see and change the session.
//!
//! - [`describe`] turns the session, results and plot into text, for "Copy
//!   description for AI" and for the tools.
//! - [`tools`] is what a model may ask of STAMP.
//! - On the desktop, `server` answers those requests over the Model Context
//!   Protocol on this computer only, and `launch` starts Claude Code,
//!   OpenCode or Google's Antigravity CLI connected to it, in the panel
//!   `terminal` draws.
//!
//! See `docs/ASSISTANT_PLAN.md`.

pub mod catalogue;
pub mod describe;
pub mod options;
pub mod tools;
pub mod window;

pub mod launch;
pub mod server;
pub mod terminal;

use std::collections::VecDeque;

use eframe::egui;

use crate::StampApp;

/// Tool calls kept in the log.
const MAX_LOG: usize = 500;

/// The assistant's part of the window.
#[derive(Default)]
pub struct State {
    /// Requests not yet answered, oldest first, each with its answer once
    /// a change has been made and the window is catching up with it.
    pub(crate) queue: VecDeque<(Request, Option<tools::Outcome>)>,
    pub(crate) log: Vec<LogEntry>,
    pub(crate) server: Option<server::Server>,
    /// The Assistant window is open.
    pub(crate) show_window: bool,
    /// The assistant programs (or their installers) in the assistant
    /// panel, a tab each, in the order they were opened: at most one per
    /// program.
    pub(crate) tabs: Vec<Tab>,
    /// The tab shown.
    pub(crate) active: usize,
    /// The program last opened (remembered between runs), which the panel
    /// offers to start when no assistant is in it.
    pub(crate) agent: launch::Agent,
    /// The assistant panel is shown.
    pub(crate) show_terminal: bool,
    /// How many times the first request waiting has been put back to wait
    /// for ANCOM ([`tools::ANCOM_PENDING`]).
    pub(crate) deferred: usize,
    /// A start of OpenCode waiting for it to give its version.
    pub(crate) waiting: Option<window::WaitingStart>,
}

/// The most times a request is put back to wait for ANCOM: one frame for
/// its table to be shown, then the run (during which the window is busy
/// and requests wait anyway), with room to spare.
const MAX_DEFERRED: usize = 10;

/// An assistant program in a tab of the assistant panel.
pub(crate) struct Tab {
    pub agent: launch::Agent,
    pub terminal: terminal::Terminal,
}

impl State {
    /// The tab shown, if any.
    pub(crate) fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    /// The tab of `agent`, if it has one.
    pub(crate) fn tab_of(&self, agent: launch::Agent) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.agent == agent)
    }

    /// Close the tab at `index`, ending its program.
    pub(crate) fn close_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.tabs.remove(index);
            if self.active > index || self.active >= self.tabs.len() {
                self.active = self.active.saturating_sub(1);
            }
        }
    }
}

/// Answer the requests waiting, in order, as far as the window is up to
/// date. A request that changes the session is carried out at once and
/// answered once the analyses and the plot have caught up with it.
pub fn serve(app: &mut StampApp, ctx: &egui::Context) {
    window::resume_waiting_start(app, ctx);
    if let Some(server) = &app.assistant.server {
        while let Some(request) = server.next_request() {
            app.assistant.queue.push_back((request, None));
        }
    }
    while !app.assistant.queue.is_empty() {
        if !app.is_settled() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let Some((request, answer)) = app.assistant.queue.pop_front() else {
            return;
        };
        let outcome = match answer {
            Some(mut outcome) => {
                outcome
                    .content
                    .push(tools::Content::Text(tools::settled_summary(app)));
                outcome
            }
            None => {
                let outcome = tools::call(app, &request.tool, &request.args);
                if outcome.is_error
                    && outcome.joined_text() == tools::ANCOM_PENDING
                    && app.assistant.deferred < MAX_DEFERRED
                {
                    // ANCOM has been asked for: answer once it has run.
                    app.assistant.deferred += 1;
                    app.assistant.queue.push_front((request, None));
                    ctx.request_repaint();
                    return;
                }
                app.assistant.deferred = 0;
                if tools::changes(&request.tool) && !outcome.is_error {
                    // Whatever the tool changed, the answer waits for the
                    // plot and tables to be drawn again with it.
                    app.redraw_plot();
                    app.assistant.queue.push_front((request, Some(outcome)));
                    ctx.request_repaint();
                    continue;
                }
                outcome
            }
        };
        app.assistant.log.push(LogEntry::new(&request, &outcome));
        if app.assistant.log.len() > MAX_LOG {
            app.assistant.log.remove(0);
        }
        // The server may have given up waiting.
        let _ = request.reply.send(outcome);
    }
}

/// A request from the model, waiting for the window to answer it.
pub struct Request {
    pub tool: String,
    pub args: serde_json::Value,
    /// Where the answer goes.
    pub reply: std::sync::mpsc::Sender<tools::Outcome>,
}

/// One tool call, as listed in the Assistant window.
#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub tool: String,
    /// The arguments, as JSON.
    pub args: String,
    /// The first line of the answer.
    pub answer: String,
    pub is_error: bool,
}

impl LogEntry {
    pub fn new(request: &Request, outcome: &tools::Outcome) -> LogEntry {
        let text = outcome.joined_text();
        let mut answer = text
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .to_string();
        if outcome
            .content
            .iter()
            .any(|c| matches!(c, tools::Content::Png(_)))
        {
            answer.push_str(" (with an image of the plot)");
        }
        LogEntry {
            tool: request.tool.clone(),
            args: request.args.to_string(),
            answer,
            is_error: outcome.is_error,
        }
    }
}

/// Standard base64 with padding, for images sent to the model.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc_4648() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(super::base64(input.as_bytes()), expected);
        }
    }
}
