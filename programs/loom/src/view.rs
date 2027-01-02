//! The loom's window: how many bits a byte this device's weave spends on the text it judges
//! by, beside its cards' plain mix and its counts alone; what it reads in beside a strong model
//! of its person's ([`crate::pair`]); what it learns from and trains; a text it writes when
//! asked, from a beginning typed here; the cards it keeps and what each grew from; whose cards
//! saved it how many bits; and how much of this device the loom gets.
//! While it shows, it says so every [`RENEW`] ms ([`Request::Colony`], `loom watch`): that is
//! what keeps the loom going. When it opens it reads the text files of the home folder and
//! gives them to the node to learn from: what only this device knows. Its person may give
//! one of them to the public tape ([`crate::gift`]): a tap, then a second to say they are
//! sure, since what was given cannot be taken back.

use std::fmt::Write;
use std::path::{Path, PathBuf};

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
/// And for the public tape: not giving after all; no longer giving the texts given before
/// whose files changed or are gone; and, each with the place of a text in the window's list
/// added, giving it (asks whether), being sure, and giving it no longer.
pub const NO: u32 = 7;
pub const STOP: u32 = 8;
/// Whether the models of this person's devices may read this device's own texts too.
pub const READ: u32 = 9;
/// [`WRITE`]'s button while a model of this person's is near: what is typed then goes to the
/// device that shares it, so what presses for a person asks them first.
pub const TOGETHER: u32 = 10;
pub const GIVE: u32 = 2000;
pub const SURE: u32 = 3000;
pub const HOLD: u32 = 4000;
/// The most texts the window lists to give that are not given (one given is always listed),
/// and the most it keeps to list: the ids of [`GIVE`], [`SURE`] and [`HOLD`] are that far apart.
pub const LISTED: usize = 24;
const ROOM: usize = 1000;
/// The most bytes of the home folder's text given to the node, a file's most, and a request's;
/// and the most files of the home folder the window looks at.
pub const TEXT: usize = 512 << 10;
pub const FILE: usize = 128 << 10;
pub const PART: usize = 48 << 10;
const FILES: usize = 4096;

/// The window: the pool as last heard, whether it has started, what to ask next, how a text
/// to write begins as typed here, and, while one is being written, the text shown before it;
/// the texts of the home folder that may be given to the public tape, the names of those there
/// was no room to read to the node (they are here, and not listed), and the one its person is
/// asked about.
#[derive(Debug, Default)]
pub struct View {
    pub snap: Snap,
    started: bool,
    requests: Vec<Request>,
    begin: String,
    writing: Option<String>,
    pub files: Vec<Listed>,
    more: Vec<u64>,
    asking: Option<usize>,
}

/// A text of the home folder that may be given: its name under the home folder, its path
/// (empty: not to be read again), its text as last read, and that text's name as the pool
/// names what it gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub path: String,
    text: String,
    named: u64,
}

impl Listed {
    pub fn new(name: &str, path: &str, text: &str) -> Listed {
        let named = crate::gift::named(text.as_bytes());
        Listed { name: name.into(), path: path.into(), text: text.into(), named }
    }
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
/// What this device's GPU does beside its CPU, if a program reaches one.
fn gpu(l: &pool::Loom) -> Option<String> {
    let times = format!("{}.{}", l.gpu / 100, l.gpu % 100 / 10);
    match l.gpu {
        0 => None,
        1..=100 => Some(format!(
            "This device's GPU multiplies {times} times as fast as its CPU: the CPU trains alone"
        )),
        _ if l.products == 0 => Some(format!(
            "Its GPU multiplies {times} times as fast as its CPU: it is given the networks it \
             trains faster, none yet"
        )),
        _ => Some(format!(
            "Its GPU trains beside its CPU: it multiplies {times} times as fast, {} products so far",
            count(l.products)
        )),
    }
}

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

/// The files under `dir` (no folder or file whose name starts with a dot), [`FILES`] at most,
/// into `out`: each one's path, by name, a folder's where the folder is.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let (path, hidden) = (e.path(), e.file_name().to_string_lossy().starts_with('.'));
        if hidden || out.len() >= FILES {
            continue;
        }
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// The text of the file at `path`, its first `most` bytes: none if it is no text (a file with
/// a byte that is no text's is left out; a cut may end inside a character, which is dropped).
fn cut(path: &Path, most: usize) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let cut = &bytes[..bytes.len().min(most)];
    let whole = std::str::from_utf8(cut).or_else(|e| match e.error_len() {
        None => std::str::from_utf8(&cut[..e.valid_up_to()]),
        Some(_) => Err(e),
    });
    whole.ok().filter(|t| !t.is_empty() && !t.contains('\0')).map(String::from)
}

/// The text of the file at `path` if, whole, it may be given: read only if it is short enough.
fn gift(path: &Path) -> Option<String> {
    let short = std::fs::metadata(path).is_ok_and(|m| m.len() <= crate::gift::GIFT as u64);
    let text =
        short.then(|| std::fs::read(path).ok()).flatten().and_then(|b| String::from_utf8(b).ok());
    text.filter(|t| crate::Gift::new("", t.as_bytes()).is_some())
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

    /// Reads the text files of the folder `home` for the node to learn from, [`TEXT`] bytes of
    /// them in all, and lists those that may be given. Those come first, and whole: cut to the
    /// room left, as another file is, one would be listed and named as another text than its
    /// file's, and the text its person gave would show as not given, and as one whose file
    /// changed or left. One there is no room for is not read to the node nor listed, only known
    /// to be here. Then the other files, each cut to [`FILE`] bytes and to the room left.
    pub fn read(&mut self, home: &str) {
        let (mut paths, mut left, mut texts, mut rest) = (Vec::new(), TEXT, Vec::new(), Vec::new());
        (self.files, self.more) = (Vec::new(), Vec::new());
        files(Path::new(home), &mut paths);
        // A text that may be given goes by its name under the home folder.
        let short = |path: &str| {
            let under = path.strip_prefix(home).unwrap_or(path);
            under.trim_start_matches('/').to_string()
        };
        for path in paths {
            match gift(&path) {
                Some(text) if text.len() <= left && self.files.len() < ROOM => {
                    left -= text.len();
                    let path = path.to_string_lossy();
                    self.files.push(Listed::new(&short(&path), &path, &text));
                    texts.push(text);
                }
                Some(text) => self.more.push(crate::gift::named(text.as_bytes())),
                None => rest.push(path),
            }
        }
        for path in rest {
            if let Some(text) = Some(left).filter(|l| *l > 0).and_then(|l| cut(&path, FILE.min(l)))
            {
                left -= text.len();
                texts.push(text);
            }
        }
        self.feed(&texts);
    }

    /// Reads the listed file `k` again: whether it is still a text that may be given. One that
    /// is not leaves the list; a file with no path is as it was.
    fn again(&mut self, k: usize) -> bool {
        let Some(file) = self.files.get_mut(k) else { return false };
        if file.path.is_empty() {
            return true;
        }
        let text = std::fs::read(&file.path).ok().and_then(|b| String::from_utf8(b).ok());
        match text.filter(|t| crate::Gift::new("", t.as_bytes()).is_some()) {
            Some(text) => *file = Listed::new(&file.name, &file.path, &text),
            None => {
                self.files.remove(k);
                return false;
            }
        }
        true
    }

    /// The names of the texts given before that are no file here as it is now, listed or not:
    /// their files changed or are gone, and this device offers them still.
    fn old(&self, l: &pool::Loom) -> Vec<u64> {
        let listed = |name: &u64| self.files.iter().any(|f| f.named == *name);
        let here = |name: &u64| listed(name) || self.more.contains(name);
        l.gave.iter().filter(|n| !here(n)).copied().collect()
    }

    /// Handles one event; whether the window changed.
    pub fn event(&mut self, ev: &Event) -> bool {
        match ev {
            Event::Resize { .. } => {
                if !self.started {
                    self.started = true;
                    self.requests.push(Request::Timer { ms: RENEW });
                    self.ask("watch");
                    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
                    self.read(&home);
                }
            }
            Event::Tick { .. } => self.ask("watch"),
            Event::Pool { data } => {
                let Some(s) = Snap::decode(data) else { return false };
                self.snap = s;
                // The text asked for has come when the one shown is another, and the model near,
                // if one is, is done with its own.
                let wrote = self.snap.loom.as_ref().map(|l| &l.wrote);
                let busy = self.snap.loom.as_ref().is_some_and(|l| l.two.busy);
                if self.writing.as_ref().is_some_and(|before| Some(before) != wrote && !busy) {
                    self.writing = None;
                }
            }
            Event::Change { id: BEGIN, text, .. } => self.begin.clone_from(text),
            // (A button that is there no more is no press: what it would do is another thing.)
            Event::Click { id: WRITE | TOGETHER } | Event::Submit { id: BEGIN } => {
                let gone = if self.near() { WRITE } else { TOGETHER };
                if matches!(ev, Event::Click { id } if *id == gone) {
                    return false;
                }
                let shown = self.snap.loom.as_ref().map(|l| l.wrote.clone());
                self.writing = Some(shown.unwrap_or_default());
                self.ask(&[if self.near() { "together " } else { "write " }, &self.begin].concat());
            }
            Event::Click { id: PUBLIC } => {
                let public = self.snap.loom.as_ref().is_some_and(|l| l.public);
                self.ask(if public { "public off" } else { "public on" });
            }
            Event::Click { id: SHARE } => {
                let share = self.snap.loom.as_ref().is_some_and(|l| l.share);
                self.ask(if share { "share off" } else { "share on" });
            }
            Event::Click { id: READ } => {
                let own = self.snap.loom.as_ref().is_some_and(|l| l.pair.own);
                self.ask(if own { "read off" } else { "read on" });
            }
            Event::Click { id: NO } => self.asking = None,
            Event::Click { id: STOP } => {
                // The texts given before that are no file here as it is now.
                let old = self.snap.loom.as_ref().map_or(Vec::new(), |l| self.old(l));
                old.iter().for_each(|name| self.ask(&format!("hold {name:016x}")));
            }
            Event::Click { id } if (GIVE..GIVE + ROOM as u32).contains(id) => {
                // The file as it is now, not as it was when the window opened.
                let k = (id - GIVE) as usize;
                self.asking = self.again(k).then_some(k);
            }
            Event::Click { id } if (SURE..SURE + ROOM as u32).contains(id) => {
                // Only the text its person was just asked about is given, and only as they
                // were shown it: if the file changed since, they are asked again.
                let k = (id - SURE) as usize;
                let Some(before) = self.files.get(k).filter(|_| self.asking == Some(k)) else {
                    return false;
                };
                let before = before.text.clone();
                if !self.again(k) {
                    self.asking = None;
                } else if self.files[k].text == before {
                    self.ask(&["give ", &before].concat());
                    self.asking = None;
                }
            }
            Event::Click { id } if (HOLD..HOLD + ROOM as u32).contains(id) => {
                let Some(file) = self.files.get((id - HOLD) as usize) else { return false };
                self.ask(&format!("hold {:016x}", file.named));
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

    /// What the node reads now: by its weave once it has said a figure, beside its cards'
    /// plain mix (what it keeps them by) and its counts alone; before, by the mix.
    fn standing(l: &pool::Loom) -> Vec<Node> {
        if l.judged == 0 {
            let wait = if l.cores == 0 { "Give it a core to begin" } else { "Reading its text" };
            return vec![text(Style::Title, "The loom".into()), text(Style::Small, wait.into())];
        }
        let per = |bits: u64| bits as f64 / f64::from(l.judged);
        let mut small = format!("Counting alone reads the same text at {:.3}", per(l.counts));
        let (title, saved) = match l.read_judged {
            0 => {
                let saved = 1000 - (l.bits.saturating_mul(1000) / l.counts.max(1)).min(1000);
                if saved > 0 {
                    _ = write!(small, ": the cards save {}.{}%", saved / 10, saved % 10);
                }
                (per(l.bits), saved)
            }
            // Each rate by its own bytes: the figure was read when the window's clock last
            // asked, the rest at the node's last word.
            read => {
                let by = |bits: u64, bytes: u32| u128::from(bits) * u128::from(bytes.max(1));
                let ratio = by(l.read, l.judged) * 1000 / by(l.counts, read).max(1);
                let saved = 1000 - ratio.min(1000) as u64;
                _ = write!(small, ", its cards' plain mix at {:.3}", per(l.bits));
                if saved > 0 {
                    _ = write!(small, ": the weave saves {}.{}%", saved / 10, saved % 10);
                }
                (l.read as f64 / f64::from(read), saved)
            }
        };
        vec![
            text(Style::Title, format!("{title:.3} bits a byte")),
            text(Style::Small, small),
            Node::Meter { id: 0, hue: 6, value: saved as u16 },
        ]
    }

    /// The node beside a strong model of this person's: what each reads held-out text in alone,
    /// and the two together.
    fn beside(p: &pool::Pair) -> Vec<Node> {
        let mut nodes = vec![text(Style::Body, "Beside a strong model".into())];
        let small = |s: String| text(Style::Small, s);
        if p.by.is_empty() && !p.near {
            nodes.push(small(ALONE.into()));
            return nodes;
        }
        let per = |bits: u64, r: &pool::Read| bits as f64 / f64::from(r.bytes.max(1));
        let each = |r: &pool::Read| {
            format!(
                "{:.3} bits a byte; that model alone, shown nothing first, {:.3}; this \
                 device's node alone, {:.3}",
                per(r.pair, r),
                per(r.model, r),
                per(r.node, r)
            )
        };
        // Text nothing was chosen by leads, once some is read.
        let (first, on) = match p.tested.bytes {
            0 => (&p.judged, "it judges cards by"),
            _ => (&p.tested, "it is only tested on"),
        };
        if first.bytes > 0 {
            let bytes = count(first.bytes.into());
            nodes.push(small(format!(
                "This device and {}, together: {}. On {bytes} bytes {on}.",
                p.by,
                each(first)
            )));
            let better = first.node.min(first.model).max(1);
            let saved = 1000 - (first.pair.saturating_mul(1000) / better).min(1000);
            // (As a node asks of a card: a gain under two in a thousand is none.)
            nodes.push(small(match saved {
                0..=2 => "Together they read no better than the better of the two.".into(),
                _ => format!(
                    "Together they spend {}.{}% fewer bits than the better of the two.",
                    saved / 10,
                    saved % 10
                ),
            }));
            nodes.push(Node::Meter { id: 0, hue: 3, value: saved as u16 });
        }
        if p.tested.bytes > 0 && p.judged.bytes > 0 {
            nodes.push(small(format!("On the text it judges cards by: {}.", each(&p.judged))));
        }
        if p.held.bytes > 0 {
            let bytes = count(p.held.bytes.into());
            let each = each(&p.held);
            nodes.push(small(format!("On {bytes} bytes only this device holds: {each}.")));
        }
        if p.done < p.all && !p.by.is_empty() {
            let (done, all) = (count(p.done.into()), count(p.all.into()));
            nodes.push(small(format!("{} has read {done} of {all} bytes so far.", p.by)));
        }
        if !p.why.is_empty() {
            nodes.push(small(format!(
                "It did not read the last text: {}. Asked again soon.",
                p.why
            )));
        }
        if p.passes > 0 {
            let (min, s) = (p.ms / 60_000, p.ms / 1000 % 60);
            let passes = count(p.passes.into());
            nodes.push(small(format!("It took {passes} passes of that model, {min} min {s} s.")));
        }
        let label = "Let my devices' models read my files too".into();
        nodes.push(Node::Toggle { id: READ, on: p.own, label });
        nodes.push(small(READS.into()));
        nodes
    }

    /// What is not gone on from, where more is typed than is.
    fn long(&self) -> Option<String> {
        let (model, node) = (crate::two::BEGUN, crate::member::BEGIN);
        let first = match self.near() && self.begin.len() > model {
            true => format!("the model from the first {} bytes of that, and ", count(model as u64)),
            false => String::new(),
        };
        (self.begin.len() > node).then(|| {
            format!("It goes on from less: {first}this device's node from the first {node} bytes.")
        })
    }

    /// Whether a model of this person's is near, to write with.
    fn near(&self) -> bool {
        self.snap.loom.as_ref().is_some_and(|l| l.pair.near)
    }

    /// A text this device and a strong model wrote together, then that model's alone.
    fn two(t: &pool::Two) -> Vec<Node> {
        let small = |s: String| text(Style::Small, s);
        let s = |n: u32| if n == 1 { "" } else { "s" };
        let and = |all: &[String]| match all {
            [one] => one.clone(),
            [some @ .., last] => [&some.join(", "), " and ", last].concat(),
            [] => String::new(),
        };
        let mut nodes = vec![text(Style::Body, format!("This device and {}, together", t.by))];
        if !t.more.is_empty() {
            nodes.push(small(
                ["What is wrong with it was tried by ", &and(&t.more), " too."].concat(),
            ));
        }
        nodes.push(small(match &t.pages[..] {
            [] => "It has no page near this one that it may show that model first.".into(),
            [one] => format!("It showed that model a page it holds first: {one}."),
            some => format!(
                "It showed that model {} pages it holds first: {}.",
                some.len(),
                some.join("; ")
            ),
        }));
        let of = |w: &pool::Wrote| {
            if w.text.is_empty() {
                return vec![small(if t.busy { "Writing" } else { "Nothing came" }.into())];
            }
            let mut said = match (w.done, t.busy) {
                (true, _) if w.ran.is_empty() => verdict(&w.text),
                (true, _) => w.ran.clone(),
                (false, true) if !w.ran.is_empty() => ["Mending it. ", &w.ran].concat(),
                (false, true) => "Still writing.".into(),
                (false, false) => "It broke off.".into(),
            };
            let tenths = w.ms / 100;
            _ = write!(
                said,
                " The model{} wrote {} token{} in {}.{} s.",
                if t.more.is_empty() || std::ptr::eq(w, &t.alone) { "" } else { "s" },
                count(w.tokens.into()),
                s(w.tokens),
                tenths / 10,
                tenths % 10
            );
            if w.cuts > 0 {
                _ = write!(said, " This device refused {} token{}.", w.cuts, s(w.cuts));
            }
            if w.backs > 0 {
                _ = write!(said, " It went back {} time{}.", w.backs, s(w.backs));
            }
            if w.mends + w.left > 0 {
                let (new, out) = (w.mends, w.left);
                said.push_str(" Once it was run,");
                if new > 0 {
                    let was = if new == 1 { "was" } else { "were" };
                    _ = write!(said, " {new} piece{} {was} written anew", s(new));
                }
                if new > 0 && out > 0 {
                    said.push_str(" and");
                }
                if out > 0 {
                    _ = write!(said, " {out} left out");
                }
                said.push('.');
            }
            vec![text(Style::Mono, w.text.clone()), small(said)]
        };
        nodes.extend(of(&t.both));
        if t.both.done {
            nodes.push(text(Style::Body, "That model alone".into()));
            nodes.extend(of(&t.alone));
        }
        if !t.why.is_empty() {
            nodes.push(small(format!("It stopped: {}.", t.why)));
        }
        nodes.push(small(BESIDE.into()));
        nodes
    }

    /// The open loom here: what this device's open node reads the text every device holds
    /// out at, by what every device has, and how many ways of looking it keeps for that.
    fn open(l: &pool::Loom) -> Vec<Node> {
        if l.open_judged == 0 {
            return Vec::new();
        }
        let per = |bits: u64| bits as f64 / f64::from(l.open_judged);
        let s = if l.open_cards == 1 { "" } else { "s" };
        let read = l.open_read as f64 / f64::from(l.open_read_judged.max(1));
        let reads = match (l.open_read_judged > 0, l.open_cards, l.public) {
            // It has tried nothing: it tries its own once this tab joins.
            (false, 0, false) => format!(
                "The open loom here keeps no way of looking yet: by counting alone it reads \
                 the text every device holds out at {:.3} bits a byte. It tries its own once \
                 this tab joins the public loom.",
                per(l.open_counts)
            ),
            (false, ..) => format!(
                "The open loom here reads the text every device holds out at {:.3} bits a \
                 byte, by {} way{s} of looking it keeps (counting alone: {:.3}).",
                per(l.open_bits),
                l.open_cards,
                per(l.open_counts)
            ),
            // Its figure, by its weave.
            (true, 0, false) => format!(
                "The open loom here keeps no way of looking yet: it reads the text every device \
                 holds out at {read:.3} bits a byte (counting alone: {:.3}). It tries its own \
                 once this tab joins the public loom.",
                per(l.open_counts)
            ),
            (true, ..) => format!(
                "The open loom here reads the text every device holds out at {read:.3} bits a \
                 byte, by {} way{s} of looking it keeps (their plain mix: {:.3}; counting \
                 alone: {:.3}).",
                l.open_cards,
                per(l.open_bits),
                per(l.open_counts)
            ),
        };
        let mut reads = reads;
        if l.open_tested > 0 {
            // (Beside the figure its cards were kept by, one they never met.)
            let tested = l.open_test as f64 / f64::from(l.open_tested);
            _ = write!(reads, " Text it chooses nothing by, it reads at {tested:.3}.");
        }
        let title = text(Style::Body, "The open loom".into());
        vec![title, text(Style::Small, reads), text(Style::Small, OPENLY.into())]
    }

    /// The public tape: what this device keeps of others' gifts, and the texts of the home
    /// folder its person may give, each with whether it is given.
    fn tape(&self, l: &pool::Loom) -> Vec<Node> {
        let mut nodes = vec![text(Style::Body, "The public tape".into())];
        let s = |n: u32| if n == 1 { "" } else { "s" };
        let kept = match l.taped {
            0 => "This device keeps no text others gave yet.".into(),
            n => format!(
                "This device keeps {} text{} others gave, {} KB, from {} giver{}.",
                count(n.into()),
                s(n),
                count(u64::from(l.tape).div_ceil(1024)),
                l.givers,
                s(l.givers.into())
            ),
        };
        nodes.push(text(Style::Small, kept));
        if self.files.is_empty() {
            nodes.push(text(Style::Small, NOTHING.into()));
        }
        // Given before, and no file here as it is now: offered still, until stopped.
        let old = self.old(l).len();
        if old > 0 {
            let s = if old == 1 { "" } else { "s" };
            let label = format!(
                "{old} text{s} given before, whose file{s} changed or left: still offered by \
                 this device."
            );
            let stop = Node::Button { id: STOP, variant: Variant::Chip, label: "Stop".into() };
            let row = vec![text(Style::Small, label), stop];
            nodes.push(Node::Row { id: 0, gap: 6, children: row });
        }
        // Every text given is listed, so that its person can stop giving it; the others while
        // there is room, and the one being asked about.
        let given = |f: &Listed| l.gave.contains(&f.named);
        let mut room = LISTED.saturating_sub(self.files.iter().filter(|f| given(f)).count());
        for (k, listed) in self.files.iter().enumerate() {
            let given = given(listed);
            if !given && room == 0 && self.asking != Some(k) {
                continue;
            }
            room -= usize::from(!given && room > 0);
            let (k, name, file) = (k as u32, &listed.name, &listed.text);
            let label = format!("{name} \u{b7} {} bytes", count(file.len() as u64));
            let button = |id: u32, variant: Variant, label: &str| Node::Button {
                id,
                variant,
                label: label.into(),
            };
            // A text every device holds out teaches no one: it is not to give.
            let row = if !crate::Gift::teaches(file.as_bytes()) {
                vec![text(Style::Small, [&label, HELD].concat())]
            } else if given {
                vec![text(Style::Small, label), button(HOLD + k, Variant::On, "Given")]
            } else if self.asking == Some(k as usize) {
                let sure = button(SURE + k, Variant::Primary, "Give it");
                let ask = format!("{label}: give it to everyone? It cannot be taken back.");
                vec![text(Style::Small, ask), sure, button(NO, Variant::Chip, "No")]
            } else {
                vec![text(Style::Small, label), button(GIVE + k, Variant::Chip, "Give")]
            };
            nodes.push(Node::Row { id: 0, gap: 6, children: row });
        }
        nodes.push(text(Style::Small, TAPES.into()));
        nodes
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
                nodes.extend(gpu(l).map(|said| text(Style::Small, said)));
                if l.judged > 0 {
                    nodes.extend(View::beside(&l.pair));
                    nodes.push(text(Style::Body, "What it writes".into()));
                    let (value, hint) = (self.begin.clone(), "How it begins, or nothing".into());
                    let field = Node::Input { id: BEGIN, value, placeholder: hint };
                    let label = if self.writing.is_some() { "Writing" } else { "Write" };
                    let (variant, label) = (Variant::Primary, label.into());
                    let id = if self.near() { TOGETHER } else { WRITE };
                    let button = Node::Button { id, variant, label };
                    nodes.push(Node::Row { id: 0, gap: 6, children: vec![field, button] });
                    nodes.extend(self.long().map(|s| text(Style::Small, s)));
                    let two = !l.two.by.is_empty();
                    if two {
                        nodes.extend(View::two(&l.two));
                    }
                    if !l.wrote.is_empty() {
                        if two {
                            nodes.push(text(Style::Body, "This device's node alone".into()));
                        }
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
                nodes.extend(View::open(l));
                nodes.extend(self.tape(l));
            }
        }
        nodes.push(text(Style::Small, NOTE.into()));
        let col = Node::Col { id: 0, gap: 10, children: nodes };
        let requests = std::mem::take(&mut self.requests);
        let nodes = vec![Node::Scroll { id: 0, children: vec![col] }];
        Frame { seq: 0, title: "Loom".into(), nodes, requests }
    }
}

const WRITES: &str = "Each byte is drawn from what the weave expects next, by the same counts, \
cards and recall it reads with, the weave going on from where its reading of the held-out text \
ended: it writes as well as it reads, and no better. It learns from how the text begins, never from \
what it draws. Begun as a program can begin, it is held to the language's grammar a byte at a \
time, never to its meaning.";

const BESIDE: &str = "The model writes. This device finds the pages \
nearest what you typed among those it holds and shows them to it first; a program it also \
holds to the language as it is written, and once it is whole compiles and runs, as a person \
would try it; where it is wrong, every model your devices share writes that piece anew, and where \
it does not use what it names or show what was asked, what comes after it, each its own way: one \
with which the program does better is kept. What is there twice, or helped by nothing, is left \
out. What you typed and those pages go to your devices that share a model and to no other: pages \
every device has, and your own files (and what your other devices gave this one) only by the \
switch above, and only to the first of them that writes.";

const ALONE: &str = "A language model on this device, or on one linked to it, can read beside \
this node: share one in Pool. It gives each token its chances, the node each byte, and the \
two are multiplied, so a small device can better a model it could never run.";

const READS: &str = "While this window shows, that model reads the text every device holds out, \
once, and says what it thought likely at each token; this device's node joins that with its own \
chances. By this switch it reads a few pages of your own files too, and of what your other \
devices gave this one (those the node learns nothing from), and is shown the ones nearest what you ask to be written, sent to the one device \
that writes with it first and to no other: those that mend beside it see only pages every device has. That tab forgets them once \
they are read; the model's own server may hold the last one until it reads something else. Never \
a stranger's device. It is off again when the page loads anew.";

const SHARES: &str = "This device then gives the devices linked to it the text it learns from \
(the text files of its home folder, and what they gave it), and takes theirs, where they \
chose the same: each then reads by what all of them hold, and Studio offers how a line of \
code goes on by their programs. A way of looking travels by \
itself; what a text says only travels with the text. Never to the public loom. It is off \
again when the page loads anew.";

const PUBLICLY: &str = "This tab then links to the tabs of other people who chose the same, \
for as long as the loom runs here. Two things cross. Ways to look, which hold no text, with \
their makers' names: those of the open loom, below. And the public tape: texts someone gave \
to everyone, one at a time. Never a file you did not give, nor a network trained on your \
files. The meeting place, the service that tells a device its own address (a server of \
Google's) and the other side see this device's network address, and the first and the last \
its key, as with any direct link. It is off again when the page reloads. Unless the loom \
keeps going with every window closed, by the switch above: then, each time this page \
loads and with no window open, this device joins again by itself and shows its address \
so, until either switch is turned off, in every tab of this profile that is open.";

const OPENLY: &str = "Beside the loom above, which reads by everything this device holds, \
this device runs a second one that is given only what every device has: the text all start \
from, the public tape, and the ways of looking strangers send. It keeps a way of looking by \
the same rule, reads by a weave of what it keeps as the loom above does, tries its own by its \
own dice while this tab joins the public loom, and what it keeps is all another person's \
device is ever told. Your files never reach it, so nothing \
it keeps or makes can say what is in them. Since every device judges it by the same text, \
its figure can be set beside any other device's. What it finds the loom above tries too.";

const TAPES: &str = "A text you give goes, with this device's name and id, to every device \
of the public loom that can read it, for its node to learn from, and from those to others: \
it cannot be taken back. Tapping Given stops this device offering it. No one decides what \
is on the tape. A device keeps a text others gave only if every stretch of it reads about \
as well as the text every device starts from (at most 1.6 times the bits a byte), so noise and \
text of another kind stop at the first device unless cut fine and mixed with text of that \
kind; and only if what it keeps would not tell what every device holds out to judge by. \
It judges that by the text all start from and the tape, never by your files: what a device \
keeps it offers on, and that must say nothing of what only you hold. It learns from what \
it keeps and never judges by it: what strangers give can move its own figure by a tenth \
at most. It keeps 256 KB, the oldest making way.";

const NOTHING: &str = "No text in your home folder can be given: a text file of 200 bytes \
to 8 KB, such as an app made in Studio.";

const HELD: &str = " \u{b7} every device holds this one out to judge by: it teaches no one";

const NOTE: &str = "A model no one owns. Every device counts the text it holds, trains small \
networks that predict the next byte, and tries ways of looking at a text (the word being \
written, the first word of the line, what this text said before), which it writes as small \
programs and changes by chance; each is a card. A device reads and writes by a weave of its \
cards and its recall (what followed any run of bytes in all it holds, at any length): their \
chances multiplied, each raised to a weight it learns as it reads. \
None is in charge: a device keeps a card, its own or another's, only if its cards' plain mix \
then reads its held-out text in fewer bits, credits the maker with the bits saved, and tells \
its links what it kept. Text files in your home folder are read when this opens: what only this device knows.";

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
