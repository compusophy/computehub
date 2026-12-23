//! The loom's window: how many bits a byte this device's mix spends on the text it judges by,
//! beside its counts alone; what it learns from and trains; a text it writes when asked, from
//! a beginning typed here; the cards it keeps and what each grew from; whose cards saved it
//! how many bits; and how much of this device the loom gets.
//! While it shows, it says so every [`RENEW`] ms ([`Request::Colony`], `loom watch`): that is
//! what keeps the loom going. When it opens it reads the text files of the home folder and
//! gives them to the node to learn from: what only this device knows.

use std::fmt::Write;
use std::path::Path;

use uiwire::pool::{self, Snap};
use uiwire::{Event, Frame, Node, Request, Style, Variant};

/// The ms between two words that the window shows.
pub const RENEW: u32 = 20_000;
/// Node ids: whether the loom is let loose, whether this tab joins the public loom, how a text
/// to write begins and the button that asks for it, whether this device shares its text with
/// the devices linked to it, and the cores given (`CORES` + how many).
pub const FREE: u32 = 2;
pub const PUBLIC: u32 = 3;
pub const BEGIN: u32 = 4;
pub const WRITE: u32 = 5;
pub const SHARE: u32 = 6;
pub const CORES: u32 = 1000;
/// The most bytes of the home folder's text given to the node, a file's most, and a request's.
pub const TEXT: usize = 512 << 10;
pub const FILE: usize = 128 << 10;
pub const PART: usize = 48 << 10;

/// The window: the pool as last heard, whether it has started, what to ask next, how a text
/// to write begins as typed here, and, while one is being written, the text shown before it.
#[derive(Debug, Default)]
pub struct View {
    pub snap: Snap,
    started: bool,
    requests: Vec<Request>,
    begin: String,
    writing: Option<String>,
}

fn text(style: Style, text: String) -> Node {
    Node::Text { id: 0, style, text }
}

/// What the language says of a text the node wrote: whether it is a whole program by applang's
/// parser, and whether its names and types check, which the writing is not held to.
fn verdict(wrote: &str) -> String {
    match applang_syntax::compile(wrote) {
        Ok(_) => "A whole program: it parses, and its names and types check.".into(),
        Err(d) if d.code.is_some_and(|c| c >= applang_syntax::codes::DUP_STATE) => {
            format!("It parses as a whole program. It would not run: {}.", d.message)
        }
        Err(d) => format!("Not a whole program: {}.", d.message),
    }
}

/// A count with its thousands apart.
fn count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// A device's name from who it is (its id, a space, its name).
fn name(who: &str) -> &str {
    who.split_once(' ').map_or(who, |w| w.1)
}

/// The text files under `dir` (no folder or file whose name starts with a dot), each cut to
/// [`FILE`] bytes, until [`TEXT`] bytes in all, into `out`.
fn texts(dir: &Path, left: &mut usize, out: &mut Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let (path, hidden) = (e.path(), e.file_name().to_string_lossy().starts_with('.'));
        if hidden || *left == 0 {
            continue;
        }
        if path.is_dir() {
            texts(&path, left, out);
        } else if let Ok(bytes) = std::fs::read(&path) {
            let cut = &bytes[..bytes.len().min(FILE).min(*left)];
            // Text only: a file with a byte that is no text's is left out (a cut may end
            // inside a character, which is dropped).
            let whole = std::str::from_utf8(cut).or_else(|e| match e.error_len() {
                None => std::str::from_utf8(&cut[..e.valid_up_to()]),
                Some(_) => Err(e),
            });
            if let Some(t) = whole.ok().filter(|t| !t.is_empty() && !t.contains('\0')) {
                *left -= t.len();
                out.push(t.to_string());
            }
        }
    }
}

impl View {
    fn ask(&mut self, what: &str) {
        self.requests.push(Request::Colony { what: ["loom ", what].concat() });
    }

    /// Gives the node `texts` to learn from, a request holding at most [`PART`] bytes.
    pub fn feed(&mut self, texts: &[String]) {
        for t in texts {
            let mut rest = t.as_str();
            while !rest.is_empty() {
                let mut cut = rest.len().min(PART);
                while !rest.is_char_boundary(cut) {
                    cut -= 1;
                }
                self.ask(&["text ", &rest[..cut]].concat());
                rest = &rest[cut..];
            }
        }
    }

    /// Handles one event; whether the window changed.
    pub fn event(&mut self, ev: &Event) -> bool {
        match ev {
            Event::Resize { .. } => {
                if !self.started {
                    self.started = true;
                    self.requests.push(Request::Timer { ms: RENEW });
                    self.ask("watch");
                    let (mut left, mut found) = (TEXT, Vec::new());
                    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
                    texts(Path::new(&home), &mut left, &mut found);
                    self.feed(&found);
                }
            }
            Event::Tick { .. } => self.ask("watch"),
            Event::Pool { data } => {
                let Some(s) = Snap::decode(data) else { return false };
                self.snap = s;
                // The text asked for has come when the one shown is another.
                let wrote = self.snap.loom.as_ref().map(|l| &l.wrote);
                if self.writing.as_ref().is_some_and(|before| Some(before) != wrote) {
                    self.writing = None;
                }
            }
            Event::Change { id: BEGIN, text, .. } => self.begin.clone_from(text),
            Event::Click { id: WRITE } | Event::Submit { id: BEGIN } => {
                let shown = self.snap.loom.as_ref().map(|l| l.wrote.clone());
                self.writing = Some(shown.unwrap_or_default());
                self.ask(&["write ", &self.begin].concat());
            }
            Event::Click { id: PUBLIC } => {
                let public = self.snap.loom.as_ref().is_some_and(|l| l.public);
                self.ask(if public { "public off" } else { "public on" });
            }
            Event::Click { id: SHARE } => {
                let share = self.snap.loom.as_ref().is_some_and(|l| l.share);
                self.ask(if share { "share off" } else { "share on" });
            }
            Event::Click { id: FREE } => {
                let free = self.snap.loom.as_ref().is_some_and(|l| l.free);
                self.ask(if free { "free off" } else { "free on" });
            }
            Event::Click { id } if *id >= CORES => self.ask(&format!("cores {}", id - CORES)),
            _ => return false,
        }
        true
    }

    /// What the node reads now, and against its counts alone.
    fn standing(l: &pool::Loom) -> Vec<Node> {
        if l.judged == 0 {
            let wait = if l.cores == 0 { "Give it a core to begin" } else { "Reading its text" };
            return vec![text(Style::Title, "The loom".into()), text(Style::Small, wait.into())];
        }
        let per = |bits: u64| bits as f64 / f64::from(l.judged);
        let saved = 1000 - (l.bits.saturating_mul(1000) / l.counts.max(1)).min(1000);
        let mut small = format!("Counting alone reads the same text at {:.3}", per(l.counts));
        if saved > 0 {
            _ = write!(small, ": the cards save {}.{}%", saved / 10, saved % 10);
        }
        vec![
            text(Style::Title, format!("{:.3} bits a byte", per(l.bits))),
            text(Style::Small, small),
            Node::Meter { id: 0, hue: 6, value: saved as u16 },
        ]
    }

    pub fn frame(&mut self) -> Frame {
        let mut nodes = Vec::new();
        match &self.snap.loom {
            None => nodes.push(text(Style::Title, "The loom".into())),
            Some(l) => {
                nodes.extend(View::standing(l));
                let mut does = format!("Learning from {} bytes", count(l.learned.into()));
                if l.steps > 0 {
                    _ = write!(does, " \u{b7} training a card, {} steps so far", count(l.steps));
                }
                if l.sent + l.got > 0 {
                    let kb = |b: u64| count(b.div_ceil(1024));
                    _ = write!(does, " \u{b7} sent {} KB, got {} KB", kb(l.sent), kb(l.got));
                }
                nodes.push(text(Style::Small, does));
                if l.judged > 0 {
                    nodes.push(text(Style::Body, "What it writes".into()));
                    let (value, hint) = (self.begin.clone(), "How it begins, or nothing".into());
                    let field = Node::Input { id: BEGIN, value, placeholder: hint };
                    let label = if self.writing.is_some() { "Writing" } else { "Write" };
                    let (variant, label) = (Variant::Primary, label.into());
                    let button = Node::Button { id: WRITE, variant, label };
                    nodes.push(Node::Row { id: 0, gap: 6, children: vec![field, button] });
                    if !l.wrote.is_empty() {
                        nodes.push(text(Style::Mono, l.wrote.clone()));
                        nodes.push(text(Style::Small, verdict(&l.wrote)));
                    }
                    nodes.push(text(Style::Small, WRITES.into()));
                }
                if !l.cards.is_empty() {
                    nodes.push(text(Style::Body, "Cards it keeps".into()));
                }
                // A maker is this device when it carries this device's id.
                let me = self.snap.devices.first().map_or("", |d| d.id.as_str());
                let by = |who: &str| match who.split_once(' ') {
                    Some((id, _)) if !id.is_empty() && id == me => "This device".to_string(),
                    _ => name(who).to_string(),
                };
                for c in &l.cards {
                    let parent = l.cards.iter().find(|p| p.name == c.parent);
                    let from = match (c.parent, parent) {
                        (0, _) => "from nothing".into(),
                        (_, Some(p)) => format!("grown from {}'s", by(&p.maker)),
                        _ => "grown from an earlier card".into(),
                    };
                    let line = if c.method.is_empty() {
                        format!(
                            "{} \u{b7} {} weights \u{b7} {} steps \u{b7} {from}",
                            by(&c.maker),
                            count(c.params.into()),
                            count(c.steps.into())
                        )
                    } else if c.method.contains("see ") {
                        // A look's line is its program: its registers' rules and what it sees.
                        let from = match (c.parent, parent) {
                            (0, _) => "",
                            (_, Some(_)) => ", changed from one above or below",
                            _ => ", changed from an earlier one",
                        };
                        format!("{} \u{b7} a program{from}: {}", by(&c.maker), c.method)
                    } else {
                        // A method's line is its own text: how it looks, and where.
                        let from = match (c.parent, parent) {
                            (0, _) => String::new(),
                            (_, Some(p)) if !p.method.contains("see ") => {
                                format!(" \u{b7} changed from {}", p.method)
                            }
                            _ => " \u{b7} changed from an earlier one".into(),
                        };
                        format!("{} \u{b7} a way to look: {}{from}", by(&c.maker), c.method)
                    };
                    nodes.push(text(Style::Small, line));
                }
                let all = l.ledger.iter().map(|e| e.1).sum::<u64>().max(1);
                if !l.ledger.is_empty() {
                    nodes.push(text(Style::Body, "Whose cards saved this device bits".into()));
                }
                for (k, (maker, bits)) in l.ledger.iter().enumerate() {
                    let me = self.snap.devices.first().map_or("", |d| d.id.as_str());
                    let mine = maker.split_once(' ').is_some_and(|w| !w.0.is_empty() && w.0 == me);
                    let who = if mine { "This device" } else { name(maker) };
                    let line = format!("{who} \u{b7} {} bits", count(*bits));
                    nodes.push(text(Style::Small, line));
                    let value = (u128::from(*bits) * 1000 / u128::from(all)) as u16;
                    let hue = pool::TINTS[k % pool::TINTS.len()];
                    nodes.push(Node::Meter { id: 0, hue, value: value.min(1000) });
                }
                nodes.push(text(Style::Small, "Cores this device gives".into()));
                let chip = |g: u16| Node::Button {
                    id: CORES + u32::from(g),
                    variant: if g == l.cores { Variant::On } else { Variant::Chip },
                    label: if g == 0 { "None".into() } else { g.to_string() },
                };
                nodes.push(Node::Row { id: 0, gap: 6, children: vec![chip(0), chip(1)] });
                let label = "Keep going with every window closed".into();
                nodes.push(Node::Toggle { id: FREE, on: l.free, label });
                let label = "Share text with linked devices".into();
                nodes.push(Node::Toggle { id: SHARE, on: l.share, label });
                nodes.push(text(Style::Small, SHARES.into()));
                let label = "Join the public loom".into();
                nodes.push(Node::Toggle { id: PUBLIC, on: l.public, label });
                let s = if l.strangers == 1 { "" } else { "s" };
                let met = match (l.public, l.strangers) {
                    (false, _) => String::new(),
                    (true, 0) => "Looking for other people's devices. ".into(),
                    (true, n) => format!("Linked to {n} other device{s}. "),
                };
                nodes.push(text(Style::Small, [&met, PUBLICLY].concat()));
            }
        }
        nodes.push(text(Style::Small, NOTE.into()));
        let col = Node::Col { id: 0, gap: 10, children: nodes };
        let requests = std::mem::take(&mut self.requests);
        let nodes = vec![Node::Scroll { id: 0, children: vec![col] }];
        Frame { seq: 0, title: "Loom".into(), nodes, requests }
    }
}

const WRITES: &str = "Each byte is drawn from what the mix expects next, by the same counts and \
cards it reads with: it writes as well as it reads, and no better. Begun as a program can \
begin, it is held to the language's grammar a byte at a time, never to its meaning.";

const SHARES: &str = "This device then gives the devices linked to it the text it learns from \
(the text files of its home folder, and what they gave it), and takes theirs, where they \
chose the same: each then reads by what all of them hold. A way of looking travels by \
itself; what a text says only travels with the text. Never to the public loom. It is off \
again when the page loads anew.";

const PUBLICLY: &str = "This tab then links to the tabs of other people who chose the same, \
for as long as the loom runs here. Only ways to look cross, which hold no text: never your \
files, nor a network trained on them. The ways this device keeps cross with their makers' \
names, yours and your linked devices'. The meeting place and the other side can see this \
device's network address and its key, as with any direct link. It is off again when the page \
reloads.";

const NOTE: &str = "A model no one owns. Every device counts the text it holds, trains small \
networks that predict the next byte, and tries ways of looking at a text (the word being \
written, the first word of the line, what this text said before), which it writes as small \
programs and changes by chance; each is a card, and a device's mix weighs its cards by what \
they have predicted. \
None is in charge: a device keeps a card, its own or another's, only if its mix then reads its \
held-out text in fewer bits, credits the maker with the bits saved, and tells its links what \
it kept. Text files in your home folder are read when this opens: what only this device knows.";

/// Runs the window until it closes: a frame after each event that changed it.
pub fn serve<R: std::io::Read, W: std::io::Write>(
    ui: &mut uiwire::client::Client<R, W>,
    v: &mut View,
) -> std::io::Result<()> {
    use std::io::ErrorKind;
    let mut seq = 0u32;
    loop {
        let changed = match ui.next_event() {
            Ok(Event::Close) => return Ok(()),
            Ok(ev) => v.event(&ev),
            Err(e) if e.kind() == ErrorKind::InvalidData => false,
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(e),
        };
        if changed {
            ui.show(&Frame { seq, ..v.frame() })?;
            seq = seq.wrapping_add(1);
        }
    }
}
