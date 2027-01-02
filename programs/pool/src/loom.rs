//! This device in the loom (the `loom` program): its node, a worker that counts the text it is
//! given, trains cards and judges every card it hears; the text held for it; the cards it keeps,
//! which this device tells its links; and the trail that says someone wants the loom to run.
//!
//! No device is in charge. A node keeps a card only if its own mix then reads its held-out text
//! in fewer bits, so the pool neither judges nor agrees on anything: it carries. What the node
//! keeps is offered to each link by name ([`Msg::Have`]), every [`TELL`] ms at most, so a card
//! its own child replaced meanwhile is never sent; a link that lacks it asks ([`Msg::Get`]) and
//! gets it in parts ([`Msg::Part`]), checks the bytes against the name, and hands the card to
//! its own node to judge. A device that joins, or comes back, is offered all
//! its links keep, and the loom goes on when the one that started it leaves.
//!
//! A person may also join the public loom: their tab then links to strangers' tabs
//! ([`crate::hub::public`]). Such a link is offered, and gives, only ways of looking (a few
//! bytes that say how to look at a text, with no text in them), never a network, which is
//! trained on this device's text and may remember it; and a card of more than [`PUBLIC`]
//! bytes is not taken from one. And the public tape crosses it ([`tape`]): texts people gave
//! on purpose, one at a time, and nothing else a device holds.
//!
//! What a stranger is told must say nothing of what only this device holds, and which cards
//! a node keeps says what its text is like: a card written to gain only where a phrase comes
//! often would be kept where it does. So the worker runs two nodes (the `loom` program's
//! `Member`). The open node is given the text every device has, the gifts of the tape and
//! the cards strangers sent, and never this device's own text nor a card that came by it;
//! the cards it keeps ([`Loom::open`]) are all a stranger's tab is offered or given. The
//! other reads by everything, and what it keeps goes to this person's own devices alone.
//! The two sides share no memory here either: which names were seen, and what is on its way,
//! is kept apart for strangers' links, so not even what a stranger's offer is answered with
//! follows from a card this device holds for itself.
//!
//! The trail is the colony's ([`crate::colony`]), on a message of its own: a window that shows
//! the loom, or a device let loose, renews it; it spreads from link to link, shorter at each;
//! and the node works while it lasts here and no job or test wants the cores. A device's workers
//! run one program at a time: the loom's node while its trail lasts, else the colony's members.

pub mod pair;
pub mod tape;
pub mod two;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use loom::two::first;
use uiwire::pool;

use crate::colony::{HOP, LIFE, RENEW};
use crate::msg::Msg;
use crate::pool::{Act, Pool, dec, num};

/// The program whose `work` is a node.
pub const PROGRAM: &str = "loom";
/// The line a profile keeps of the loom: `loom <cores, or -> <on or off>`, what this device
/// gives and whether it is let loose; and then ` public` where a device let loose joins the
/// public loom, which it does again by itself when the page loads anew: a device that goes
/// on with no one watching is there for whoever joins, and holds the tape meanwhile.
pub const GIVES: &str = "loom ";
/// What that line ends in where a device let loose joins the public loom.
const JOINS: &str = " public";
/// A line a profile keeps of a way of looking its node keeps: `card `, then the card in hex.
/// When the page loads again the node judges it anew, by the rule every card is kept by, so
/// what a device found is not lost with its tab. A network is too large to keep so.
pub const KEPT: &str = "card ";
/// The file of text every node starts from, beside the page.
pub const SEED: &str = "tape/seed.txt";
/// What parts two texts in that file.
pub const BREAK: &str = "\n\u{c}\n";
/// The most bytes of a card, of one part of it on a link, of text held for the node, and of
/// text in one line to it.
pub const CARD: usize = 400 << 10;
/// The most bytes of a card taken from a stranger's tab (a method is under a hundred), the most
/// cards a stranger's tab may offer while its link lasts, and the most of strangers' cards that
/// wait to be judged: what a stranger sends can use up only this, never what this person's own
/// devices send each other.
pub const PUBLIC: usize = 512;
pub const OFFERS: u32 = 256;
pub const STRANGERS: usize = 16;
pub const PART: usize = 48 << 10;
pub const TEXT: usize = 2 << 20;
/// The most things a link may have waiting to be asked for, and the ms a link is waited on
/// for the one it is sending before the next is asked for.
const WAITING: usize = 64;
const STALL: u64 = 20_000;
/// The most bytes of text an ask is answered with: a message of a link, and what the measure of
/// the ask says is worth a megabyte held blindly (`docs/loom.md`, "What to ask for").
pub const NEAR: usize = 64 << 10;
/// The most texts a link is told of at a time, and the name that asks for all of them: a
/// device that begins to share text says it lacks `ALL`, and is told anew what its link holds.
const TOLD: usize = 32;
const ALL: u64 = 0;
const LINE: usize = 64 << 10;
/// The ms between two offers to a link: a line that gains makes a card every few seconds, and
/// only the ones that last are worth a link's bytes.
pub const TELL: u64 = 30_000;
/// The ms a slice of the node's training should take, and the most steps of one.
const SLICE: u64 = 1000;
const STEPS: u64 = 500;
/// The most characters of a maker's name and of a method's or a look's text, and the most cards
/// and makers a node's answer names.
const NAME: usize = 40;
const METHOD: usize = 400;
const SHOWN: usize = 32;
/// The most characters of a text the node wrote.
const WROTE: usize = 1200;

/// A line a profile keeps of a card its open node keeps: `open `, then the card in hex. When
/// the page loads again both nodes judge it anew.
pub const OPEN: &str = "open ";
/// The ms between two lines that ask the node for its figures (`v`: a reading by its weave,
/// and the open node's), and how long after a window last said it shows the loom they are
/// asked for: a little over two of its words. The clock is the window's: a figure is never
/// asked for at a node's word, and never with no window to show it.
pub const FIGURE: u64 = 30_000;
pub const WATCHED: u64 = 45_000;
/// The most names remembered of the cards strangers' tabs sent.
const MET: usize = 8192;

/// The seed text: not wanted yet, wanted (the hub fetches it), being fetched, or here (or not
/// to be had).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seed {
    #[default]
    No,
    Wanted,
    Asked,
    Done,
}

/// The loom here: the window that shows it; when the trail ends and when this device, let
/// loose, next renews it; the cores given (`None`: one) and whether it is let loose; whether
/// what a profile keeps of it changed; the seed text; the texts held for the node, their names
/// and how many it was given; the cards it keeps, by name, with their bytes; those heard on
/// links it has not judged, and those it is judging; every name this device has held or asked
/// for; what each link is sending, the names each was offered or offered, and when each is next
/// offered any; the node's last answer; the bytes of cards sent and got; and the node's slice:
/// its steps, when it began, the name it was last told is its own, and the last seed. And when
/// a window last said it shows the loom, when the node was last asked for its figures, and
/// whether the line it works on asked for them or for a text (its answer is then longer than
/// a slice, and says nothing of how long one takes).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loom {
    pub window: u32,
    watched: Option<u64>,
    figured: Option<u64>,
    figuring: bool,
    until: u64,
    renew: u64,
    pub cores: Option<u16>,
    pub free: bool,
    /// Whether this tab joins the public loom: asked for anew each time the page loads.
    pub public: bool,
    pub fresh: bool,
    pub seed: Seed,
    /// Whether the seed text is here (it may be not to be had): a given text is judged by it.
    seeded: bool,
    texts: Vec<Vec<u8>>,
    named: BTreeSet<[u8; 32]>,
    /// How far the node was given this device's own texts, and the texts every device has:
    /// each kind by itself, so that neither waits on the other.
    fed: usize,
    shared: usize,
    /// Whether this device shares the text it holds with the devices linked to it, giving and
    /// taking: asked for anew each time the page loads. Each text's name, as a link asks for
    /// it; the names of the seed's texts, which every device has; what each link was told this
    /// device holds, or told it holds itself; and the texts coming.
    pub share: bool,
    names: Vec<u64>,
    seeds: BTreeSet<u64>,
    /// The names of the texts held that came from linked devices, and from nowhere here: what
    /// an asker on this device is told of ([`Pool::near`]), since its own it reads itself.
    theirs: BTreeSet<u64>,
    shown: BTreeMap<u32, BTreeSet<u64>>,
    reading: Fetch,
    /// The public tape here: what this person gave, and what its node keeps of others' gifts.
    pub tape: tape::Tape,
    /// This device's node beside a strong model of its person's.
    pub voice: pair::Voice,
    /// The text this device and such a model write together.
    pub duet: two::Duet,
    pub cards: Vec<(u64, Vec<u8>)>,
    inbox: VecDeque<Vec<u8>>,
    /// Cards for both nodes, each with the stranger's link it came on (0: one the open node
    /// kept before), a link's share of [`STRANGERS`] waiting at most; and how many each
    /// stranger's link has offered.
    strangers: VecDeque<(u32, Vec<u8>)>,
    offers: BTreeMap<u32, u32>,
    judging: Vec<(u64, Vec<u8>)>,
    /// The names of the cards a node kept before (a profile's, or the last node's) that
    /// wait to be judged anew, the node's and the open node's: a profile keeps them
    /// meanwhile, so that one saved before the new node has judged them loses none.
    again: BTreeSet<u64>,
    anew: BTreeSet<u64>,
    seen: BTreeSet<u64>,
    getting: Fetch,
    /// The strangers' side, which shares nothing with the other: the cards the open node
    /// keeps, with their bytes, all a stranger's tab is offered or given; the strangers'
    /// cards both nodes are judging; the names of the cards that came whole from strangers'
    /// tabs or that the open node kept; and what strangers' links are sending.
    pub open: Vec<(u64, Vec<u8>)>,
    trying: Vec<(u64, Vec<u8>)>,
    met: BTreeSet<u64>,
    meeting: Fetch,
    /// The cards each stranger's link was given: each once.
    handed: BTreeMap<u32, BTreeSet<u64>>,
    told: BTreeMap<u32, BTreeSet<u64>>,
    next: BTreeMap<u32, u64>,
    pub said: pool::Loom,
    /// How a text the window asked the node to write begins (until the node is told), and the
    /// last text it wrote.
    write: Option<String>,
    wrote: String,
    steps: u64,
    since: u64,
    who: String,
    pub chance: u64,
}

/// A card's name from its bytes, as the `loom` program names it: the first 8 bytes of their
/// SHA-256, never 0.
pub fn name(card: &[u8]) -> u64 {
    let h = sha::sha256(card);
    u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]).max(1)
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| char::from(c).to_digit(16).map(|d| d as u8);
    let pair = |p: &[u8]| Some(digit(p[0])? << 4 | digit(*p.get(1)?)?);
    s.as_bytes().chunks(2).map(pair).collect()
}

/// A maker's name or a way of looking's text out of a node's answer: no control character, `most`
/// characters at most.
fn label(hex: &str, most: usize) -> String {
    let bytes = unhex(hex).unwrap_or_default();
    String::from_utf8_lossy(&bytes).chars().filter(|c| !c.is_control()).take(most).collect()
}

/// Whether the card `name` is a way of looking (a method or a look: a few bytes that hold no
/// text), by what the node last said of it. One that lends counts is none: it says what a
/// device's text said.
fn method(said: &pool::Loom, name: u64) -> bool {
    let way = |c: &&pool::Card| !c.method.is_empty() && !c.method.starts_with("lent ");
    said.cards.iter().filter(way).any(|c| c.name == name)
}

/// Things fetched from links by name, one at a time on each link: the one coming on each (its
/// name, its length and the bytes so far), when it was asked for, and those the link offered
/// meanwhile, in turn. A device that offers several at once gives them all, one after another.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Fetch {
    coming: BTreeMap<u32, (u64, u32, Vec<u8>)>,
    asked: BTreeMap<u32, u64>,
    waiting: BTreeMap<u32, VecDeque<(u64, u32)>>,
}

impl Fetch {
    /// `link` offers `name`, of `len` bytes, at `now`: whether it is to be asked for at once.
    /// If the link is sending another, or the thing is coming on another link (which may
    /// never send it), it waits its turn.
    fn offered(&mut self, link: u32, name: u64, len: u32, now: u64) -> bool {
        if self.coming.contains_key(&link) || self.coming.values().any(|c| c.0 == name) {
            self.later(link, name, len);
            return false;
        }
        self.coming.insert(link, (name, len, Vec::new()));
        self.asked.insert(link, now);
        true
    }

    /// `link` offers `name`, of `len` bytes, and it is not to be asked for yet: it waits its
    /// turn.
    fn later(&mut self, link: u32, name: u64, len: u32) {
        // (Not what this link is sending now: offering that again would have it asked for
        // again when it stalls, and never of a link that would send it.)
        let coming = self.coming.get(&link).is_some_and(|c| c.0 == name);
        let waiting = self.waiting.entry(link).or_default();
        if !coming && waiting.len() < WAITING && !waiting.iter().any(|w| w.0 == name) {
            waiting.push_back((name, len));
        }
    }

    /// A part of `name` from `link`, from `at` on, at `now`: taken if it is the next one of
    /// what is coming (a part of anything else is not heeded: a late one of what the link was
    /// no longer waited on for). Once the link is done with it, the bytes if they came whole,
    /// else none (a part out of turn, or more than was offered); until then, nothing, and the
    /// link is waited on anew.
    fn part(
        &mut self,
        link: u32,
        name: u64,
        at: u32,
        part: &[u8],
        now: u64,
    ) -> Option<Option<Vec<u8>>> {
        let (_, len, got) = self.coming.get_mut(&link).filter(|c| c.0 == name)?;
        // A part is [`PART`] bytes, or the rest: a link cannot hold a name by sending it a
        // byte, or nothing, at a time.
        let ends = got.len() + part.len() == *len as usize;
        let whole = part.len() == PART && got.len() + part.len() < *len as usize;
        let fits = at as usize == got.len() && (ends || whole);
        if fits {
            got.extend_from_slice(part);
            if got.len() < *len as usize {
                self.asked.insert(link, now);
                return None;
            }
        }
        self.asked.remove(&link);
        let whole = self.coming.remove(&link).map(|c| c.2);
        Some(whole.filter(|_| fits))
    }

    /// The links that send nothing and have something waiting.
    fn idle(&self) -> Vec<u32> {
        let waits = self.waiting.iter().filter(|w| !w.1.is_empty()).map(|w| *w.0);
        waits.filter(|l| !self.coming.contains_key(l)).collect()
    }

    /// The next thing `link` offered that is still `wanted`: to be asked for at `now`.
    fn next(&mut self, link: u32, now: u64, wanted: impl Fn(u64) -> bool) -> Option<u64> {
        if self.coming.contains_key(&link) {
            return None;
        }
        let waiting = self.waiting.get_mut(&link)?;
        // What is no longer wanted is dropped; what is coming on another link waits on.
        waiting.retain(|w| wanted(w.0));
        let at = waiting.iter().position(|w| !self.coming.values().any(|c| c.0 == w.0))?;
        let (name, len) = waiting.remove(at)?;
        self.coming.insert(link, (name, len, Vec::new()));
        self.asked.insert(link, now);
        Some(name)
    }

    /// The links waited on too long at `now`: what was coming on them is dropped.
    fn stalled(&mut self, now: u64) -> Vec<u32> {
        let late = self.asked.iter().filter(|a| now >= *a.1 + STALL).map(|a| *a.0);
        let late: Vec<u32> = late.collect();
        for link in &late {
            self.coming.remove(link);
            self.asked.remove(link);
        }
        late
    }

    /// `link` is gone.
    fn gone(&mut self, link: u32) {
        self.coming.remove(&link);
        self.asked.remove(&link);
        self.waiting.remove(&link);
    }
}

impl Loom {
    /// Whether the card `name` is a method.
    fn method(&self, name: u64) -> bool {
        method(&self.said, name)
    }

    /// The ways of looking the node keeps, as cards: what a profile keeps of them.
    fn ways(&self) -> impl Iterator<Item = &Vec<u8>> {
        let way = |c: &&(u64, Vec<u8>)| self.method(c.0) && c.1.len() <= PUBLIC;
        self.cards.iter().filter(way).map(|c| &c.1)
    }

    /// The cards a profile keeps, the node's and the open node's: the ways of looking each
    /// keeps and, of those a node kept before, the ones that wait to be judged anew.
    fn kept(&self) -> (Vec<&Vec<u8>>, Vec<&Vec<u8>>) {
        let mut names = BTreeSet::new();
        let again = |c: &&Vec<u8>| c.len() <= PUBLIC && self.again.contains(&name(c));
        let waits = self.judging.iter().map(|c| &c.1).chain(&self.inbox).filter(again);
        let ways = self.ways().chain(waits).filter(|c| names.insert(name(c))).collect();
        let mut names = BTreeSet::new();
        let anew = |c: &&Vec<u8>| self.anew.contains(&name(c));
        let waits = self.trying.iter().map(|c| &c.1).chain(self.strangers.iter().map(|s| &s.1));
        let open = self.open.iter().map(|c| &c.1).chain(waits.filter(anew));
        (ways, open.filter(|c| names.insert(name(c))).collect())
    }

    /// A node starts: it is given the text from the first, and to judge, the cards the last one
    /// kept or was judging, then those still waiting, each once.
    pub(crate) fn rest(&mut self) {
        (self.fed, self.shared, self.steps) = (0, 0, 0);
        self.who.clear();
        // A new node's figures come at its first line a window is there for.
        (self.figured, self.figuring) = (None, false);
        let way = |c: &&(u64, Vec<u8>)| self.method(c.0) && c.1.len() <= PUBLIC;
        let ways: Vec<u64> = self.cards.iter().filter(way).map(|c| c.0).collect();
        self.again.extend(ways);
        let mut once = BTreeSet::new();
        let kept = self.cards.iter().map(|c| c.1.clone());
        let judging = std::mem::take(&mut self.judging).into_iter().map(|c| c.1);
        let inbox = kept.chain(judging).chain(std::mem::take(&mut self.inbox));
        self.inbox = inbox.filter(|c| once.insert(name(c))).collect();
        // And for both nodes, what the open one kept or was judging.
        self.anew.extend(self.open.iter().map(|c| c.0));
        let mut once = BTreeSet::new();
        let open = self.open.iter().map(|c| (0, c.1.clone()));
        let trying = std::mem::take(&mut self.trying).into_iter().map(|c| (0, c.1));
        let strangers = open.chain(trying).chain(std::mem::take(&mut self.strangers));
        self.strangers = strangers.filter(|c| once.insert(name(&c.1))).collect();
        self.tape.rest();
        self.voice.rest();
    }

    /// Text of this device's own for the node: kept if it is new and there is room.
    pub(crate) fn text(&mut self, text: &[u8]) {
        self.hold(text, false);
    }

    /// A linked device's text: held as this device's own is, and remembered as theirs.
    fn lent(&mut self, text: &[u8]) {
        if self.hold(text, false) {
            self.theirs.insert(name(text));
        }
    }

    /// Text for the node, of this device's own or (`seed`) of what every device has: kept if
    /// it is new and there is room among its kind, [`TEXT`] bytes of each. The two kinds
    /// share no room: however much a device holds of its own, the text every device has is
    /// all here.
    fn hold(&mut self, text: &[u8], seed: bool) -> bool {
        let kind = |n: &&u64| self.seeds.contains(n) == seed;
        let held = self.names.iter().zip(&self.texts).filter(|t| kind(&t.0));
        let held: usize = held.map(|t| t.1.len()).sum();
        let new = !text.is_empty() && held + text.len() <= TEXT;
        let new = new && self.named.insert(sha::sha256(text));
        if new {
            self.texts.push(text.to_vec());
            self.names.push(name(text));
            // A text this person gave is here to give again.
            self.tape.stale |= self.tape.gave.contains(&name(text));
        }
        new
    }

    /// The seed text came, or could not be had.
    pub fn seeded(&mut self, body: Option<&str>) {
        self.seed = Seed::Done;
        for text in body.unwrap_or("").split(BREAK) {
            self.seeds.insert(name(text.as_bytes()));
            self.hold(text.as_bytes(), true);
            self.seeded |= !text.is_empty();
        }
        // (All of it is given the node as the text every device has: also a text this device
        // held as its own already, a file that is one of the seed's. Until now no text was of
        // that kind, so none was passed over.)
    }

    /// The texts of one kind the node was not given yet, from `at` on, as words of its line
    /// (`seed`: those every device has, said to be so, since a given text and a stranger's
    /// card are judged by them and never by this device's own): as many as fit [`LINE`]
    /// bytes, one at least. How far the node was given them then.
    fn feed(&self, seed: bool, mut at: usize, line: &mut String) -> usize {
        let kind = |k: &usize| self.names.get(*k).is_some_and(|n| self.seeds.contains(n)) == seed;
        let mut room = LINE;
        while let Some(k) = (at..self.texts.len()).find(kind) {
            let text = &self.texts[k];
            if text.len() > room && room < LINE {
                break;
            }
            line.push_str(if seed { " p" } else { " t" });
            line.push_str(&sha::hex(text));
            (at, room) = (k + 1, room.saturating_sub(text.len()));
        }
        at
    }
}

impl Pool {
    /// The cores this device gives the loom: one node, or none.
    pub fn loom_given(&self) -> u16 {
        self.loom.cores.unwrap_or(1).min(1)
    }

    /// Whether the loom is wanted here at `now`.
    pub fn loom_wanted(&self, now: u64) -> bool {
        now < self.loom.until
    }

    /// What the loom's window asks at `now` ([`uiwire::Request::Colony`], after `loom `);
    /// whether it was understood.
    pub fn loom(&mut self, window: u32, what: &str, now: u64) -> bool {
        let (word, rest) = what.split_once(' ').unwrap_or((what, ""));
        match (word, rest) {
            ("watch", "") => {
                (self.loom.window, self.loom.watched) = (window, Some(now));
                self.loom_want(now);
            }
            ("cores", n) => match num(n) {
                (Some(n), "") => {
                    self.loom.cores = Some(n.min(1) as u16);
                    self.loom.fresh = true;
                }
                _ => return false,
            },
            ("free", on @ ("on" | "off")) => {
                (self.loom.free, self.loom.renew) = (on == "on", now);
                self.loom.fresh = true;
            }
            ("public", on @ ("on" | "off")) => {
                self.loom.public = on == "on";
                if on == "off" {
                    self.loom.tape.left();
                }
                // (A device let loose keeps whether it joins.)
                self.loom.fresh |= self.loom.free;
            }
            // A text given to the public tape, by its person and on purpose; or no longer.
            ("give", text) => return self.tape_give(text),
            ("hold", name) => return self.tape_hold(name),
            // Sharing text from now: each link that is no stranger's is told so, and tells
            // anew what it holds if it shares too. Or no longer: what was coming is dropped.
            ("share", on @ ("on" | "off")) => {
                self.loom.share = on == "on";
                self.loom.reading = Fetch::default();
                let links = self.peers.iter().filter(|p| !p.public && on == "on").map(|p| p.link);
                self.out.extend(links.map(|l| Act::Send(l, Msg::Lacks { name: ALL })));
            }
            ("text", text) => self.loom.text(text.as_bytes()),
            // Whether this device's own held-out texts may be read too by the model of one of
            // its person's devices, which sees them to do so.
            ("read", on @ ("on" | "off")) => self.pair_own(on == "on", now),
            // A text for the node to write on from: how it begins, cut to what the node takes.
            // And by another word for a model of this person's, with this device and alone: that
            // one sends it off this device, so a press of the button that does not is never it.
            (op @ ("write" | "together"), begin) => {
                self.two_stop(now);
                self.loom.duet.shown = pool::Two::default();
                if op == "together" {
                    self.two_write(begin, now);
                }
                self.loom.write = Some(first(begin, loom::member::BEGIN).into());
                self.loom_want(now);
            }
            _ => return false,
        }
        self.staff(now);
        true
    }

    /// Someone here wants the loom: the trail is renewed, and the seed text asked for once.
    fn loom_want(&mut self, now: u64) {
        (self.loom.until, self.loom.renew) = (now + LIFE, now + RENEW);
        if self.loom.seed == Seed::No {
            self.loom.seed = Seed::Wanted;
        }
        self.loom_trail(now, |_| true);
    }

    /// Tells the links `to` picks what is left of the loom's trail, less a hop.
    pub(crate) fn loom_trail(&mut self, now: u64, to: impl Fn(u32) -> bool) {
        let left = self.loom.until.saturating_sub(now + HOP) as u32;
        if left > 0 {
            let links = self.peers.iter().map(|p| p.link).filter(|l| to(*l));
            self.out.extend(links.map(|l| Act::Send(l, Msg::Loom { left })));
        }
    }

    /// The loom's trail heard on `link`: taken up, and passed on, if it outlasts this device's.
    pub(crate) fn loom_trailed(&mut self, link: u32, left: u32, now: u64) {
        let until = now + u64::from(left).min(LIFE - HOP);
        if until > self.loom.until {
            let news = until > self.loom.until + HOP / 3;
            self.loom.until = until;
            if self.loom.seed == Seed::No {
                self.loom.seed = Seed::Wanted;
            }
            if news {
                self.loom_trail(now, |l| l != link);
            }
            self.staff(now);
        }
    }

    /// `link` keeps the card `name`, of `len` bytes: asked for, if this device never held it and
    /// the link is sending nothing else.
    pub(crate) fn loom_have(&mut self, link: u32, name: u64, len: u32, now: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        let l = &mut self.loom;
        if public {
            // A stranger's offers are counted.
            let offers = l.offers.entry(link).or_default();
            *offers += 1;
            if *offers > OFFERS {
                return;
            }
        }
        l.told.entry(link).or_default().insert(name);
        let most = if public { PUBLIC } else { CARD };
        let fits = (1..=most).contains(&(len as usize));
        // Asked for unless it is held, was judged, or is on its way; after what the link is
        // sending now, if it is sending. A name is held to be seen only once its card came
        // whole (`loom_part`), so no one can spoil it by offering it.
        if public {
            // A stranger's offer is answered by what strangers sent alone: that this device
            // holds a card of that name for itself must not show. It waits its turn, and is
            // asked for while its link has room among the cards that wait to be judged.
            if fits && !l.met.contains(&name) {
                l.meeting.later(link, name, len);
            }
            return self.loom_next(link, now);
        }
        if fits && !l.seen.contains(&name) && l.getting.offered(link, name, len, now) {
            self.out.push(Act::Send(link, Msg::Get { name }));
        }
    }

    /// Whether one more card of the stranger's link `link` may wait to be judged: each link
    /// its share of [`STRANGERS`], so that one that sends much holds up no other.
    fn loom_room(&self, link: u32) -> bool {
        let links = self.peers.iter().filter(|p| p.public).count().max(1);
        let waits = self.loom.strangers.iter().filter(|s| s.0 == link).count();
        waits < (STRANGERS / links).max(1) && self.loom.strangers.len() < 2 * STRANGERS
    }

    /// `link` asks for the card `name`: sent in parts, if this device's node keeps it.
    pub(crate) fn loom_get(&mut self, link: u32, name: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        // A stranger gets what the open node keeps and nothing else: ways of looking judged
        // by what every device has, of a size no network has; what it was told of, once.
        let l = &mut self.loom;
        let held = if public { &l.open } else { &l.cards };
        let Some(card) = held.iter().find(|c| c.0 == name).map(|c| &c.1) else { return };
        if public {
            let told = l.told.get(&link).is_some_and(|t| t.contains(&name));
            let new = told && card.len() <= PUBLIC;
            if !new || !l.handed.entry(link).or_default().insert(name) {
                return;
            }
        }
        for (i, part) in card.chunks(PART).enumerate() {
            let at = (i * PART) as u32;
            self.out.push(Act::Send(link, Msg::Part { name, at, part: part.to_vec() }));
        }
        l.said.sent += card.len() as u64;
    }

    /// A part of the card `link` is sending: taken if it is the next one. Whole, the card goes
    /// to the node to judge if its bytes have the name it was offered by; then the next card
    /// the link offered is asked for.
    pub(crate) fn loom_part(&mut self, link: u32, name: u64, at: u32, part: &[u8], now: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        let l = &mut self.loom;
        let fetch = if public { &mut l.meeting } else { &mut l.getting };
        let Some(done) = fetch.part(link, name, at, part, now) else { return };
        if let Some(card) = done {
            l.said.got += card.len() as u64;
            let named = self::name(&card) == name;
            // A stranger's card goes to both nodes, one of this person's devices' to the
            // node alone: the open node is given nothing that came by this device's own text.
            if named && public {
                if l.met.len() >= MET {
                    l.met.clear();
                }
                if l.met.insert(name) {
                    l.strangers.push_back((link, card));
                }
            } else if named && l.seen.insert(name) {
                l.inbox.push_back(card);
            }
        }
        self.loom_next(link, now);
    }

    /// Asks `link` for the next card it offered that this device still lacks: a stranger's
    /// only while there is room for it to wait to be judged.
    fn loom_next(&mut self, link: u32, now: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        if public && !self.loom_room(link) {
            return;
        }
        let Loom { getting, seen, meeting, met, .. } = &mut self.loom;
        let (fetch, seen) = if public { (meeting, met) } else { (getting, seen) };
        if let Some(name) = fetch.next(link, now, |n| !seen.contains(&n)) {
            self.out.push(Act::Send(link, Msg::Get { name }));
        }
    }

    /// `link` holds the text `name`, of `len` bytes: asked for, where this device shares text,
    /// the link is no stranger's, and the text is not held here.
    pub(crate) fn loom_holds(&mut self, link: u32, name: u64, len: u32, now: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        let l = &mut self.loom;
        if public {
            return;
        }
        // Where this device does not share text, nothing is kept of what a link holds: when
        // it begins to, it says so, and the link tells it anew.
        if !l.share {
            return;
        }
        l.shown.entry(link).or_default().insert(name);
        let fits = (1..=PART).contains(&(len as usize));
        if fits && !l.names.contains(&name) && l.reading.offered(link, name, len, now) {
            self.out.push(Act::Send(link, Msg::Lacks { name }));
        }
    }

    /// Asks `link` for the next text it said it holds that this device lacks, where this
    /// device shares text.
    fn loom_read(&mut self, link: u32, now: u64) {
        let Loom { reading, names, share, .. } = &mut self.loom;
        if !*share {
            return;
        }
        if let Some(name) = reading.next(link, now, |n| !names.contains(&n)) {
            self.out.push(Act::Send(link, Msg::Lacks { name }));
        }
    }

    /// `link` asks for the text `name`: sent, where this device shares text and the link is
    /// no stranger's.
    pub(crate) fn loom_lacks(&mut self, link: u32, name: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        let l = &mut self.loom;
        // The link shares text from now: it is told anew what this device holds, at once.
        if name == ALL && !public {
            l.shown.remove(&link);
            l.next.remove(&link);
            return;
        }
        let at = l.names.iter().position(|n| *n == name).filter(|_| l.share && !public);
        let Some(text) = at.and_then(|at| l.texts.get(at)) else { return };
        for (i, part) in text.chunks(PART).enumerate() {
            let at = (i * PART) as u32;
            self.out.push(Act::Send(link, Msg::Piece { name, at, part: part.to_vec() }));
        }
        l.said.sent += text.len() as u64;
    }

    /// What linked devices share that is nearest `query`: whole texts, the nearest first, [`NEAR`]
    /// bytes at most. Only what came from them and is no seed's, only text that is a string, and
    /// only while this device shares text: switched off, nothing of theirs is told.
    pub(crate) fn near(&self, query: &[u8]) -> Vec<String> {
        let l = &self.loom;
        let theirs: Vec<&[u8]> = (l.names.iter().zip(&l.texts))
            .filter(|(n, _)| l.share && l.theirs.contains(n) && !l.seeds.contains(n))
            .map(|(_, text)| text.as_slice())
            .collect();
        let mut room = NEAR;
        loom::pages::nearest(query, theirs.iter().copied())
            .into_iter()
            .filter_map(|(at, _)| {
                let text = std::str::from_utf8(theirs.get(at)?).ok()?;
                room = room.checked_sub(text.len())?;
                Some(text.to_string())
            })
            .collect()
    }

    /// A part of the text `link` is sending. Whole and rightly named, it is held for the node
    /// to learn from; then the next text the link said it holds is asked for.
    pub(crate) fn loom_piece(&mut self, link: u32, name: u64, at: u32, part: &[u8], now: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        let l = &mut self.loom;
        if public || !l.share {
            return;
        }
        let Some(done) = l.reading.part(link, name, at, part, now) else { return };
        if let Some(text) = done.filter(|t| self::name(t) == name) {
            l.said.got += text.len() as u64;
            l.lent(&text);
        }
        self.loom_read(link, now);
    }

    /// `link` is gone: what it was sending is dropped.
    pub(crate) fn loom_unlinked(&mut self, link: u32, now: u64) {
        self.loom.getting.gone(link);
        self.loom.meeting.gone(link);
        self.loom.handed.remove(&link);
        self.loom.reading.gone(link);
        self.loom.told.remove(&link);
        self.loom.shown.remove(&link);
        self.loom.next.remove(&link);
        self.loom.offers.remove(&link);
        self.loom.tape.gone(link);
        self.loom.voice.gone(link);
        self.two_fails(link, "That device is gone", true, now);
    }

    /// Offers each link heard from the cards this device's node keeps that it was not offered,
    /// if it was offered none for [`TELL`] ms. Strangers' links only with `all`, which is
    /// each second and never at a node's answer: when a line of this device's ends follows
    /// from all it holds, and a stranger is not to read the moment from what it is asked.
    pub(crate) fn loom_offer(&mut self, now: u64, all: bool) {
        // A link that never sent what it was asked for is asked for the next thing.
        let mut stalled = self.loom.getting.stalled(now);
        let mut idle = self.loom.getting.idle();
        if all {
            stalled.extend(self.loom.meeting.stalled(now));
            idle.extend(self.loom.meeting.idle());
        }
        // And a link with cards waiting that sends none (a stranger's, held back for room),
        // or texts (they waited on a link that never sent them).
        for link in stalled.into_iter().chain(idle) {
            self.loom_next(link, now);
        }
        for link in self.loom.reading.stalled(now) {
            self.loom_read(link, now);
        }
        for link in self.loom.reading.idle() {
            self.loom_read(link, now);
        }
        if all {
            self.tape_tend(now);
        }
        let l = &mut self.loom;
        for p in self.peers.iter().filter(|p| p.open && (all || !p.public)) {
            let next = l.next.entry(p.link).or_default();
            if now < *next {
                continue;
            }
            let told = l.told.entry(p.link).or_default();
            // A stranger is offered what the open node keeps: ways of looking, which hold
            // no text, judged by what every device has and never by this device's own.
            let held = if p.public { &l.open } else { &l.cards };
            for (name, card) in held {
                let may = !p.public || card.len() <= PUBLIC;
                if may && told.insert(*name) {
                    let have = Msg::Have { name: *name, len: card.len() as u32 };
                    self.out.push(Act::Send(p.link, have));
                    *next = now + TELL;
                }
            }
            // The text this device holds that is not the seed's, where it shares text: never
            // to a stranger, and [`TOLD`] texts at a time, so none is offered to a link that
            // has no room to remember it.
            let shown = l.shown.entry(p.link).or_default();
            let mut said = 0;
            for (name, text) in l.names.iter().zip(&l.texts).filter(|_| l.share && !p.public) {
                if said < TOLD && !l.seeds.contains(name) && shown.insert(*name) {
                    let holds = Msg::Holds { name: *name, len: text.len() as u32 };
                    self.out.push(Act::Send(p.link, holds));
                    (*next, said) = (now + TELL, said + 1);
                }
            }
        }
    }

    /// The node's line at `now`: it is ready, or its slice is done (see the `loom` program's
    /// `member`). It gets its next: steps, a seed, then text it has not been given and a card
    /// it has not judged.
    pub(crate) fn loom_member(&mut self, pid: u32, line: &str, now: u64) {
        let Some(k) = self.workers.iter().position(|w| w.pid == pid) else { return };
        if line == "ready" {
            self.workers[k].ready = true;
            self.loom.rest();
        } else {
            self.loom_said(line, now);
            self.loom_offer(now, false);
        }
        let who = self.signed();
        let l = &mut self.loom;
        l.chance = l.chance.wrapping_add(1);
        let mut next = String::new();
        dec(&mut next, l.steps.max(1));
        next.push(' ');
        dec(&mut next, l.chance);
        // The figures, on the window's clock: while a window shows the loom, once in
        // FIGURE ms, once the open node has text to judge by (a public fact).
        let watched = l.watched.is_some_and(|t| now < t + WATCHED);
        let due = l.figured.is_none_or(|t| now >= t + FIGURE);
        let figures = watched && due && l.said.open_judged > 0;
        if figures {
            next.push_str(" v");
            l.figured = Some(now);
        }
        // Its name, at first and whenever it changes (a link said this device's id).
        if l.who != who {
            next.push_str(" w");
            next.push_str(&sha::hex(who.as_bytes()));
            l.who = who;
        }
        // A line has two sides, and neither waits on the other: what the strangers' side is
        // given, and when, follows from nothing this device holds for itself, so that what
        // it then asks of a stranger says nothing of it either.
        let (own, shared) = (l.fed, l.shared);
        l.shared = l.feed(true, shared, &mut next);
        l.fed = l.feed(false, own, &mut next);
        // (Whether each kind of text was all given before this line.)
        let (own, shared) = (l.fed == own, l.shared == shared);
        // This device's side, once the node has all its text: a text to write; and a card of
        // its person's devices to judge, once it said it has text to judge by (a node with
        // none refuses every card, and the card would be lost).
        let mut write = false;
        if own && shared {
            if let Some(begin) = l.write.take() {
                next.push_str(" s");
                next.push_str(&sha::hex(begin.as_bytes()));
                write = true;
            }
            let card = if l.said.judged > 0 { l.inbox.pop_front() } else { None };
            if let Some(card) = card {
                next.push_str(" c");
                next.push_str(&sha::hex(&card));
                l.judging.push((name(&card), card));
            }
            l.voice.serve(&mut next);
        }
        // The strangers' side, once the text every device has is all given and the open node
        // said it has text to judge by: a stranger's card for both nodes, and gifts of the
        // public tape to judge and to forget.
        if shared && l.seeded && l.said.open_judged > 0 {
            if let Some((_, card)) = l.strangers.pop_front() {
                next.push_str(" o");
                next.push_str(&sha::hex(&card));
                l.trying.push((name(&card), card));
            }
            l.tape.serve(&mut next);
        }
        // Where this tab joins the public loom, the open node tries ways of looking too.
        if l.public {
            next.push_str(" j");
        }
        (l.since, l.figuring) = (now, figures || write);
        self.out.push(Act::Feed(pid, next));
    }

    /// The node's answer: what it reads now, the cards it keeps (those it made come with their
    /// bytes) and whom its ledger credits, and its figures. The next slice is as many steps as
    /// fill [`SLICE`] ms, but after a line that asked for figures or a text: a reading takes
    /// longer than a slice, and would only halve the next.
    fn loom_said(&mut self, line: &str, now: u64) {
        let l = &mut self.loom;
        let lines = |l: &Loom| -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
            let (ways, open) = l.kept();
            (ways.into_iter().cloned().collect(), open.into_iter().cloned().collect())
        };
        let before = lines(l);
        // (What is judged with this answer waits to be judged anew no longer.)
        let judged_now: Vec<u64> = l.judging.iter().map(|c| c.0).collect();
        let tried_now: Vec<u64> = l.trying.iter().map(|c| c.0).collect();
        let mut words = line.split(' ');
        let mut n = || words.next().and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
        let (trained, bits, judged, counts, learned, steps) = (n(), n(), n(), n(), n(), n());
        let figured = std::mem::take(&mut l.figuring);
        if trained > 0 {
            (self.chunks, self.units) = (self.chunks + 1, self.units + trained);
            let took = now.saturating_sub(l.since).max(1);
            let fit = (trained * SLICE / took).clamp(trained / 2, trained * 2);
            if !figured {
                l.steps = fit.clamp(1, STEPS);
            }
        }
        let (mut cards, mut ledger, mut made) = (Vec::new(), Vec::new(), Vec::new());
        // The open node's: what it reads at, the names of the cards it keeps, those its dice
        // made; and the node's word on each gift. And the figures: the node's reading, and the
        // open node's (its reading's digest is for tests).
        let (mut open, mut opened, mut found) = ((0, 0, 0, 0, 0), Vec::new(), Vec::new());
        let mut open_test = (0, 0);
        let mut read = (0, 0);
        let mut gpu = (0, 0);
        let mut gifts = Vec::new();
        for w in words {
            let Some((kind, rest)) = w.split_at_checked(1) else { continue };
            let mut parts = rest.split(',');
            let mut part = || parts.next().unwrap_or("");
            match kind {
                "k" if cards.len() < SHOWN => {
                    let hex = |s: &str| u64::from_str_radix(s, 16).unwrap_or(0);
                    let (name, parent) = (hex(part()), hex(part()));
                    let (steps, params) = (num(part()).0, num(part()).0);
                    let (steps, params) = (steps.unwrap_or(0) as u32, params.unwrap_or(0) as u32);
                    let (maker, method) = (label(part(), NAME), label(part(), METHOD));
                    cards.push(pool::Card { name, parent, maker, steps, params, method });
                }
                "c" => made.extend(unhex(rest).filter(|c| c.len() <= CARD)),
                "l" if ledger.len() < SHOWN => {
                    let bits = num(part()).0.unwrap_or(0);
                    ledger.push((label(part(), NAME), bits));
                }
                "b" => {
                    let mut n = || num(part()).0.unwrap_or(0);
                    open = (n(), n(), n(), n(), n());
                    // (Past the reading's digest, which is for tests.)
                    n();
                    open_test = (n(), n());
                }
                "r" => {
                    let mut n = || num(part()).0.unwrap_or(0);
                    read = (n(), n());
                }
                // Its GPU beside its CPU: how many times faster, and the products it made.
                "u" => {
                    let mut n = || num(part()).0.unwrap_or(0);
                    gpu = (n().min(u32::MAX.into()) as u32, n());
                }
                "o" if opened.len() < SHOWN => {
                    opened.push(u64::from_str_radix(part(), 16).unwrap_or(0));
                }
                "d" => found.extend(unhex(rest).filter(|c| c.len() <= PUBLIC)),
                "v" => l.voice.heard(rest),
                // Its word on a gift of the public tape: kept or not.
                "g" => {
                    let name = u64::from_str_radix(part(), 16).unwrap_or(0);
                    gifts.push((name, part().to_string()));
                }
                // What it wrote: shown as text, its lines kept and nothing else that is no
                // character.
                "s" => {
                    let bytes = unhex(rest).unwrap_or_default();
                    let text = String::from_utf8_lossy(&bytes);
                    let shown = text.chars().filter(|c| *c == '\n' || !c.is_control());
                    l.wrote = shown.take(WROTE).collect();
                }
                _ => {}
            }
        }
        // A gift is judged by the open node: whether that has text to judge by.
        for (name, word) in gifts {
            l.tape.judged(name, &word, open.1 > 0, now);
        }
        // The cards the node keeps, with their bytes: those kept before, those it was given to
        // judge and those it or the open node made.
        let mut held = std::mem::take(&mut l.cards);
        held.append(&mut l.judging);
        held.extend(l.trying.iter().cloned());
        let made = made.into_iter().chain(found.iter().cloned());
        held.extend(made.map(|c| (name(&c), c)));
        for c in &cards {
            if let Some(k) = held.iter().position(|h| h.0 == c.name) {
                l.seen.insert(c.name);
                l.cards.push(held.swap_remove(k));
            }
        }
        // And those the open node keeps: kept before, strangers' it was given to judge, and
        // those its own dice made. Nothing the node alone was given is among them.
        let mut held = std::mem::take(&mut l.open);
        held.append(&mut l.trying);
        held.extend(found.into_iter().map(|c| (name(&c), c)));
        for n in &opened {
            if let Some(k) = held.iter().position(|h| h.0 == *n) {
                if l.met.len() >= MET {
                    l.met.clear();
                }
                l.met.insert(*n);
                l.open.push(held.swap_remove(k));
            }
        }
        judged_now.iter().for_each(|n| _ = l.again.remove(n));
        tried_now.iter().for_each(|n| _ = l.anew.remove(n));
        let (judged, learned) = (judged.min(u32::MAX.into()) as u32, learned as u32);
        let (sent, got) = (l.said.sent, l.said.got);
        let (open_bits, open_counts) = (open.0, open.2);
        let (open_judged, open_cards) = (open.1.min(u32::MAX.into()) as u32, opened.len() as u16);
        let bytes = |n: u64| n.min(u32::MAX.into()) as u32;
        let (read, read_judged) = (read.0, bytes(read.1));
        let (open_read, open_read_judged) = (open.3, bytes(open.4));
        let (open_test, open_tested) = (open_test.0, bytes(open_test.1));
        #[rustfmt::skip]
        let said = pool::Loom { bits, counts, judged, learned, steps, sent, got, cards, ledger,
            wrote: l.wrote.clone(), open_bits, open_judged, open_counts, open_cards, read,
            read_judged, open_read, open_read_judged, open_test, open_tested,
            gpu: gpu.0, products: gpu.1,
            ..pool::Loom::default() };
        l.said = said;
        // The cards a profile keeps are other ones: its lines are to be kept anew.
        if lines(l) != before {
            l.fresh = true;
        }
    }

    /// Each second: a device let loose renews the trail, and the links are offered what is new.
    pub(crate) fn loom_tend(&mut self, now: u64) {
        if self.loom.free && now >= self.loom.renew {
            self.loom_want(now);
        }
        self.loom_offer(now, true);
        self.pair_tend(now);
        self.two_tend(now);
    }

    /// What this profile keeps of the loom, a line each: what it gives (nothing it has never
    /// been asked for), and the ways of looking its node keeps.
    pub fn loom_lines(&self) -> Vec<String> {
        let l = &self.loom;
        let mut lines = Vec::new();
        if l.free || l.cores.is_some() {
            let cores = l.cores.map_or("-".into(), |n| n.to_string());
            let free = if l.free { " on" } else { " off" };
            let joins = if l.free && l.public { JOINS } else { "" };
            lines.push([GIVES, &cores, free, joins].concat());
        }
        let (ways, open) = l.kept();
        lines.extend(ways.into_iter().map(|card| [KEPT, &sha::hex(card)].concat()));
        lines.extend(open.into_iter().map(|card| [OPEN, &sha::hex(card)].concat()));
        lines.extend(l.tape.gave());
        lines
    }

    /// A line this profile kept of the loom, as it starts: a card goes to the node to judge.
    pub fn loom_line(&mut self, line: &str) {
        if self.loom.tape.line(line) {
        } else if let Some(l) = line.strip_prefix(GIVES) {
            let (cores, free) = l.split_once(' ').unwrap_or((l, ""));
            // Whether it joins the public loom is kept only of a device let loose: else that
            // is asked for anew each time the page loads.
            let (free, joins) = match free.strip_suffix(JOINS) {
                Some(free) => (free, free == "on"),
                None => (free, false),
            };
            (self.loom.cores, self.loom.free) = (cores.parse().ok(), free == "on");
            self.loom.public = joins;
        } else if let Some(card) = line.strip_prefix(KEPT).and_then(unhex) {
            if (1..=PUBLIC).contains(&card.len()) && !self.loom.inbox.contains(&card) {
                self.loom.again.insert(name(&card));
                self.loom.inbox.push_back(card);
            }
        } else if let Some(card) = line.strip_prefix(OPEN).and_then(unhex) {
            // What the open node kept before: for both nodes to judge anew, as a stranger's.
            let l = &mut self.loom;
            let fits = (1..=PUBLIC).contains(&card.len()) && l.strangers.len() < 2 * STRANGERS;
            if fits && !l.strangers.iter().any(|s| s.1 == card) {
                l.anew.insert(name(&card));
                l.strangers.push_back((0, card));
            }
        }
    }

    /// The loom as its window shows it, once it was wanted here or heard of.
    pub(crate) fn loom_shown(&self, now: u64) -> Option<pool::Loom> {
        let l = &self.loom;
        if l.until == 0 && !l.free {
            return None;
        }
        let (on, free, cores) = (self.loom_wanted(now), l.free, self.loom_given());
        let strangers = self.peers.iter().filter(|p| p.public).count() as u16;
        let (public, share) = (l.public, l.share);
        let gave = l.tape.gave.iter().copied().collect();
        let ((taped, givers), tape) = (l.tape.kept(), l.tape.bytes() as u32);
        let (taped, givers) = (taped as u32, givers as u16);
        #[rustfmt::skip]
        let shown = pool::Loom { on, free, cores, public, share, strangers, gave, taped, tape,
            givers, pair: self.pair_shown(now), two: l.duet.shown.clone(), ..l.said.clone() };
        Some(shown)
    }
}

#[cfg(test)]
mod tests;
