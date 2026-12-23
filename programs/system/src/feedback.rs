//! Feedback: what to fix, what to build, what to keep, straight to compusophy.

use icons::Glyph;
use uiwire::{Event, Frame, Key, Node, REVEAL, Request, Style, Variant, mods};

use crate::{Disk, View, center, group, space, text};

/// The kinds as (chip, what is sent).
pub(crate) const KINDS: [(&str, &str); 3] = [("Bug", "bug"), ("Idea", "idea"), ("Love", "love")];
const INTRO: &str = "Tell compusophy what broke, what to build next, or what you love.";
const HINT: &str = "What happened, or what would make it better?";
const CONTEXT: &str = "Include what\u{2019}s open and recent events";
const CONTEXT_NOTE: &str = "The build, your browser and screen size, the theme, the apps open \
and the last 50 events. Never your files.";
const SEND: &str = "Send";
/// What the window says once a report is sent, and its way back to the form. The thanks are
/// true whether the report goes at once or waits in the page's outbox, as the app cannot know
/// which.
pub(crate) const SENT: &str = "Sent";
pub(crate) const THANKS: &str = "Thank you \u{2014} it goes when it can";
pub(crate) const ANOTHER: &str = "Write another";
/// The most characters shown of what was sent: its first line's.
const SHOWN: usize = 80;
/// The most text sent, in bytes, and from how many on the count shows (past the most, in the
/// error color, and Send waits for less).
pub(crate) const MAX: usize = 8000;
pub(crate) const NEAR: usize = 7000;
/// Node ids: kind `i` is `KIND + i`; the context switch, Send, and Write another; the text is
/// `AREA` plus the reports sent, so a fresh one starts empty.
pub(crate) const KIND: u32 = 1;
pub(crate) const BOX: u32 = 11;
pub(crate) const GO: u32 = 12;
pub(crate) const AGAIN: u32 = 13;
pub(crate) const AREA: u32 = 100;
/// The column's widest.
const MAX_W: u16 = 610;

/// Feedback: chips for the kind (Bug, Idea, Love), a text that wraps and grows, a switch to
/// include the desktop's context, and Send, which hands it all to the page
/// ([`Request::Feedback`]); Ctrl+Enter sends too. Sent, the form gives way to a page that says
/// so: the mark brought in, the thanks, what was sent, and Write another. Nothing there takes
/// the keyboard, so a phone's goes away and covers none of it (feedback #30, #31: the text
/// vanished, the keyboard closed and came back over a line of thanks). Near 8,000 bytes a count shows
/// beside Send and in the title, which stays in view however far a long text has grown; past
/// it, nothing is cut: Send waits for a shorter text.
#[derive(Debug)]
pub struct Feedback {
    /// An index into [`KINDS`]: Idea at first.
    pub(crate) kind: usize,
    /// The text as the desktop last said, and the reports sent.
    pub(crate) text: String,
    pub(crate) sent: u32,
    pub(crate) context: bool,
    /// What was just sent, while the window says so: its kind and its first line.
    pub(crate) last: Option<(usize, String)>,
    requests: Vec<Request>,
    framed: bool,
}

impl Default for Feedback {
    fn default() -> Feedback {
        let (text, requests) = (String::new(), Vec::new());
        #[rustfmt::skip]
        let f = Feedback { kind: 1, text, sent: 0, context: true, last: None, requests,
            framed: false };
        f
    }
}

impl Feedback {
    fn area(&self) -> u32 {
        AREA.wrapping_add(self.sent)
    }

    /// Sends the text, if there is any and not too much, and says so; whether it went. The
    /// keyboard is let go: the page that follows has nothing to type in.
    fn send(&mut self) -> bool {
        let text = self.text.trim();
        if text.is_empty() || text.len() > MAX || self.last.is_some() {
            return false;
        }
        let (kind, context) = (KINDS[self.kind].1.to_string(), self.context);
        self.requests.push(Request::Feedback { kind, text: text.to_string(), context });
        let line: String = text.lines().next().unwrap_or("").chars().take(SHOWN).collect();
        let more = if line.len() < text.len() { "\u{2026}" } else { "" };
        self.last = Some((self.kind, [&line, more].concat()));
        (self.text, self.sent) = (String::new(), self.sent.wrapping_add(1));
        self.requests.push(Request::Focus { id: 0 });
        true
    }

    /// The page a sent report leaves: the mark brought in, that it was sent, what was, and the
    /// way back.
    fn sent(&self, kind: usize, line: &str) -> Vec<Node> {
        let said = [KINDS[kind].0, ": ", line].concat();
        let words =
            vec![text(Style::Title, SENT), text(Style::Body, THANKS), text(Style::Small, &said)];
        vec![
            space(34),
            center(Node::Glyph { glyph: Glyph::Mark as u8 | REVEAL, size: 89 }),
            space(13),
            Node::Center { id: 0, gap: 8, children: words },
            space(13),
            center(Node::Button { id: AGAIN, variant: Variant::Primary, label: ANOTHER.into() }),
        ]
    }
}

impl View for Feedback {
    fn event(&mut self, ev: &Event, _: &mut dyn Disk) -> bool {
        match *ev {
            Event::Resize { .. } => !self.framed,
            Event::Click { id } if (KIND..KIND + 3).contains(&id) => {
                let kind = (id - KIND) as usize;
                std::mem::replace(&mut self.kind, kind) != kind
            }
            Event::Click { id: BOX } => {
                self.context = !self.context;
                true
            }
            Event::Click { id: GO } => self.send(),
            // Back to the form, a fresh one, the keyboard in it: it was asked for.
            Event::Click { id: AGAIN } if self.last.is_some() => {
                self.last = None;
                self.requests.push(Request::Focus { id: self.area() });
                true
            }
            Event::Key { key: Key::Enter, mods: m, .. } if m & (mods::CTRL | mods::META) != 0 => {
                self.send()
            }
            // Every Change gets a frame: the desktop sends the next one then.
            Event::Change { id, ref text, .. } => {
                if id == self.area() && self.last.is_none() {
                    self.text.clone_from(text);
                }
                true
            }
            _ => false,
        }
    }

    fn frame(&mut self) -> Frame {
        if let Some((kind, line)) = &self.last {
            let pane = center(Node::Pane { id: 0, w: MAX_W, children: self.sent(*kind, line) });
            self.framed = true;
            let requests = std::mem::take(&mut self.requests);
            return Frame { seq: 0, title: "Feedback".into(), requests, nodes: vec![pane] };
        }
        let chip = |(i, (label, _)): (usize, &(&str, &str))| {
            let variant = if i == self.kind { Variant::On } else { Variant::Chip };
            Node::Button { id: KIND + i as u32, variant, label: label.to_string() }
        };
        let chips = KINDS.iter().enumerate().map(chip).collect();
        let (value, placeholder) = (self.text.clone(), HINT.to_string());
        let note = vec![space(8), text(Style::Small, CONTEXT_NOTE)];
        let context = vec![
            Node::Toggle { id: BOX, on: self.context, label: CONTEXT.into() },
            Node::Row { id: 0, gap: 0, children: note },
        ];
        // Send at the right, in the accent once there is something to send; in the rest of the
        // row the count near the most, its first line level with Send's label.
        let n = self.text.trim().len();
        let variant = if n == 0 || n > MAX { Variant::Normal } else { Variant::Primary };
        let count = [&group(n), " of ", &group(MAX), " bytes"].concat();
        let said = match n {
            _ if n > MAX => Some(text(Style::Error, &["Too long to send: ", &count].concat())),
            _ if n >= NEAR => Some(text(Style::Small, &count)),
            _ => None,
        };
        let said = said.into_iter().flat_map(|said| [space(7), said]).collect();
        let end = vec![
            Node::Col { id: 0, gap: 0, children: said },
            Node::Button { id: GO, variant, label: SEND.into() },
        ];
        let column = vec![
            space(5),
            text(Style::Small, INTRO),
            Node::Row { id: 0, gap: 8, children: chips },
            Node::Area { id: self.area(), value, placeholder },
            Node::Col { id: 0, gap: 0, children: context },
            Node::Row { id: 0, gap: 13, children: end },
        ];
        let pane = center(Node::Pane { id: 0, w: MAX_W, children: column });
        let title = match n {
            _ if n > MAX => ["Feedback \u{2014} too long: ", &count].concat(),
            _ if n >= NEAR => ["Feedback \u{2014} ", &count].concat(),
            _ => "Feedback".into(),
        };
        let first = [Request::Focus { id: self.area() }];
        let first = (!std::mem::replace(&mut self.framed, true)).then_some(first);
        let requests = first.into_iter().flatten().chain(std::mem::take(&mut self.requests));
        Frame { seq: 0, title, requests: requests.collect(), nodes: vec![pane] }
    }
}
