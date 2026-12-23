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
//! ([`crate::hub::public`]). Such a link is offered, and gives, only methods (a few bytes that
//! say how to look at a text, with no text in them), never a network, which is trained on this
//! device's text and may remember it; and a card of more than [`PUBLIC`] bytes is not taken
//! from one. And the public tape crosses it ([`tape`]): texts people gave on purpose, one at
//! a time, and nothing else a device holds.
//!
//! The trail is the colony's ([`crate::colony`]), on a message of its own: a window that shows
//! the loom, or a device let loose, renews it; it spreads from link to link, shorter at each;
//! and the node works while it lasts here and no job or test wants the cores. A device's workers
//! run one program at a time: the loom's node while its trail lasts, else the colony's members.

pub mod tape;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use uiwire::pool;

use crate::colony::{HOP, LIFE, RENEW};
use crate::msg::Msg;
use crate::pool::{Act, Pool, dec, num};

/// The program whose `work` is a node.
pub const PROGRAM: &str = "loom";
/// The line a profile keeps of the loom: `loom <cores, or -> <on or off>`, what this device
/// gives and whether it is let loose.
pub const GIVES: &str = "loom ";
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
/// The most characters of how a text to write begins, and of a text the node wrote.
const WRITE: usize = 200;
const WROTE: usize = 1200;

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
/// its steps, when it began, the name it was last told is its own, and the last seed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loom {
    pub window: u32,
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
    fed: usize,
    /// Whether this device shares the text it holds with the devices linked to it, giving and
    /// taking: asked for anew each time the page loads. Each text's name, as a link asks for
    /// it; the names of the seed's texts, which every device has; what each link was told this
    /// device holds, or told it holds itself; and the texts coming.
    pub share: bool,
    names: Vec<u64>,
    seeds: BTreeSet<u64>,
    shown: BTreeMap<u32, BTreeSet<u64>>,
    reading: Fetch,
    /// The public tape here: what this person gave, and what its node keeps of others' gifts.
    pub tape: tape::Tape,
    pub cards: Vec<(u64, Vec<u8>)>,
    inbox: VecDeque<Vec<u8>>,
    /// Cards from strangers' tabs, judged after this person's own devices' and at most
    /// [`STRANGERS`] waiting; and how many each stranger's link has offered.
    strangers: VecDeque<Vec<u8>>,
    offers: BTreeMap<u32, u32>,
    judging: Vec<(u64, Vec<u8>)>,
    seen: BTreeSet<u64>,
    getting: Fetch,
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

    /// A node starts: it is given the text from the first, and to judge, the cards the last one
    /// kept or was judging, then those still waiting.
    pub(crate) fn rest(&mut self) {
        (self.fed, self.steps) = (0, 0);
        self.who.clear();
        let kept = self.cards.iter().map(|c| c.1.clone());
        let judging = std::mem::take(&mut self.judging).into_iter().map(|c| c.1);
        self.inbox = kept.chain(judging).chain(std::mem::take(&mut self.inbox)).collect();
        self.tape.rest();
    }

    /// Text for the node: kept if it is new and there is room.
    pub(crate) fn text(&mut self, text: &[u8]) {
        let held: usize = self.texts.iter().map(Vec::len).sum();
        if !text.is_empty() && held + text.len() <= TEXT && self.named.insert(sha::sha256(text)) {
            self.texts.push(text.to_vec());
            self.names.push(name(text));
            // A text this person gave is here to give again.
            self.tape.stale |= self.tape.gave.contains(&name(text));
        }
    }

    /// The seed text came, or could not be had.
    pub fn seeded(&mut self, body: Option<&str>) {
        self.seed = Seed::Done;
        for text in body.unwrap_or("").split(BREAK) {
            self.seeds.insert(name(text.as_bytes()));
            self.text(text.as_bytes());
            self.seeded |= !text.is_empty();
        }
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
                self.loom.window = window;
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
            // A text for the node to write on from: how it begins, cut to what the node takes.
            ("write", begin) => {
                self.loom.write = Some(begin.chars().take(WRITE).collect());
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
            // A stranger's offers are counted, and wait their turn when their queue is full.
            let offers = l.offers.entry(link).or_default();
            *offers += 1;
            if *offers > OFFERS || l.strangers.len() >= STRANGERS {
                return;
            }
        }
        l.told.entry(link).or_default().insert(name);
        let most = if public { PUBLIC } else { CARD };
        let fits = (1..=most).contains(&(len as usize));
        // Asked for unless it is held, was judged, or is on its way; after what the link is
        // sending now, if it is sending. A name is held to be seen only once its card came
        // whole (`loom_part`), so no one can spoil it by offering it.
        if fits && !l.seen.contains(&name) && l.getting.offered(link, name, len, now) {
            self.out.push(Act::Send(link, Msg::Get { name }));
        }
    }

    /// `link` asks for the card `name`: sent in parts, if this device's node keeps it.
    pub(crate) fn loom_get(&mut self, link: u32, name: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        let Some((_, card)) = self.loom.cards.iter().find(|c| c.0 == name) else { return };
        // A stranger gets a method and nothing else: by what the node said of the card, and by
        // its size, which no network has.
        if public && !(self.loom.method(name) && card.len() <= PUBLIC) {
            return;
        }
        for (i, part) in card.chunks(PART).enumerate() {
            let at = (i * PART) as u32;
            self.out.push(Act::Send(link, Msg::Part { name, at, part: part.to_vec() }));
        }
        self.loom.said.sent += card.len() as u64;
    }

    /// A part of the card `link` is sending: taken if it is the next one. Whole, the card goes
    /// to the node to judge if its bytes have the name it was offered by; then the next card
    /// the link offered is asked for.
    pub(crate) fn loom_part(&mut self, link: u32, name: u64, at: u32, part: &[u8], now: u64) {
        let l = &mut self.loom;
        let Some(done) = l.getting.part(link, name, at, part, now) else { return };
        if let Some(card) = done {
            l.said.got += card.len() as u64;
            if self::name(&card) == name && l.seen.insert(name) {
                let public = self.peers.iter().any(|p| p.link == link && p.public);
                match public {
                    true => l.strangers.push_back(card),
                    false => l.inbox.push_back(card),
                }
            }
        }
        self.loom_next(link, now);
    }

    /// Asks `link` for the next card it offered that this device still lacks: a stranger's
    /// only while there is room for it to wait to be judged.
    fn loom_next(&mut self, link: u32, now: u64) {
        let public = self.peers.iter().any(|p| p.link == link && p.public);
        if public && self.loom.strangers.len() >= STRANGERS {
            return;
        }
        let Loom { getting, seen, .. } = &mut self.loom;
        if let Some(name) = getting.next(link, now, |n| !seen.contains(&n)) {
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
            l.text(&text);
        }
        self.loom_read(link, now);
    }

    /// `link` is gone: what it was sending is dropped.
    pub(crate) fn loom_unlinked(&mut self, link: u32) {
        self.loom.getting.gone(link);
        self.loom.reading.gone(link);
        self.loom.told.remove(&link);
        self.loom.shown.remove(&link);
        self.loom.next.remove(&link);
        self.loom.offers.remove(&link);
        self.loom.tape.gone(link);
    }

    /// Offers each link heard from the cards this device's node keeps that it was not offered,
    /// if it was offered none for [`TELL`] ms.
    pub(crate) fn loom_offer(&mut self, now: u64) {
        // A link that never sent what it was asked for is asked for the next thing.
        for link in self.loom.getting.stalled(now) {
            self.loom_next(link, now);
        }
        for link in self.loom.reading.stalled(now) {
            self.loom_read(link, now);
        }
        // And a link with cards waiting that sends none (a stranger's, held back for room),
        // or texts (they waited on a link that never sent them).
        for link in self.loom.getting.idle() {
            self.loom_next(link, now);
        }
        for link in self.loom.reading.idle() {
            self.loom_read(link, now);
        }
        self.tape_tend(now);
        let l = &mut self.loom;
        for p in self.peers.iter().filter(|p| p.open) {
            let next = l.next.entry(p.link).or_default();
            if now < *next {
                continue;
            }
            let told = l.told.entry(p.link).or_default();
            for (name, card) in &l.cards {
                // A stranger is offered only methods: they hold no text.
                let may = !p.public || (card.len() <= PUBLIC && method(&l.said, *name));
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
            self.loom_offer(now);
        }
        let who = self.signed();
        let l = &mut self.loom;
        l.chance = l.chance.wrapping_add(1);
        let mut next = String::new();
        dec(&mut next, l.steps.max(1));
        next.push(' ');
        dec(&mut next, l.chance);
        // Its name, at first and whenever it changes (a link said this device's id).
        if l.who != who {
            next.push_str(" w");
            next.push_str(&sha::hex(who.as_bytes()));
            l.who = who;
        }
        let mut room = LINE;
        while let Some(text) = l.texts.get(l.fed).filter(|t| t.len() <= room || room == LINE) {
            // The text every device starts from is said to be so: a given text is judged by
            // it, never by this device's own.
            let seed = l.names.get(l.fed).is_some_and(|n| l.seeds.contains(n));
            next.push_str(if seed { " p" } else { " t" });
            next.push_str(&sha::hex(text));
            (l.fed, room) = (l.fed + 1, room.saturating_sub(text.len()));
        }
        // A text to write, once the node has its text.
        if room == LINE {
            if let Some(begin) = l.write.take() {
                next.push_str(" s");
                next.push_str(&sha::hex(begin.as_bytes()));
            }
        }
        // A card to judge, once the text is all given: the node judges by that text.
        if room == LINE {
            if let Some(card) = l.inbox.pop_front().or_else(|| l.strangers.pop_front()) {
                next.push_str(" c");
                next.push_str(&sha::hex(&card));
                l.judging.push((name(&card), card));
            }
        }
        // Gifts of the public tape to judge, and to forget: once the text is all given, the
        // seed among it (a gift is judged by that) and the node has said it has text to judge
        // by, since a node with nothing to read by refuses every text.
        if room == LINE && l.seeded && l.said.judged > 0 {
            l.tape.serve(&mut next);
        }
        l.since = now;
        self.out.push(Act::Feed(pid, next));
    }

    /// The node's answer: what it reads now, the cards it keeps (those it made come with their
    /// bytes) and whom its ledger credits. The next slice is as many steps as fill [`SLICE`] ms.
    fn loom_said(&mut self, line: &str, now: u64) {
        let l = &mut self.loom;
        let before: Vec<Vec<u8>> = l.ways().cloned().collect();
        let mut words = line.split(' ');
        let mut n = || words.next().and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
        let (trained, bits, judged, counts, learned, steps) = (n(), n(), n(), n(), n(), n());
        if trained > 0 {
            (self.chunks, self.units) = (self.chunks + 1, self.units + trained);
            let took = now.saturating_sub(l.since).max(1);
            let fit = (trained * SLICE / took).clamp(trained / 2, trained * 2);
            l.steps = fit.clamp(1, STEPS);
        }
        let (mut cards, mut ledger, mut made) = (Vec::new(), Vec::new(), Vec::new());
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
                // Its word on a gift of the public tape: kept or not.
                "g" => {
                    let name = u64::from_str_radix(part(), 16).unwrap_or(0);
                    l.tape.judged(name, part(), judged > 0, now);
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
        // The cards the node keeps, with their bytes: those kept before, those it was given to
        // judge and those it made.
        let mut held = std::mem::take(&mut l.cards);
        held.append(&mut l.judging);
        held.extend(made.into_iter().map(|c| (name(&c), c)));
        for c in &cards {
            if let Some(k) = held.iter().position(|h| h.0 == c.name) {
                l.seen.insert(c.name);
                l.cards.push(held.swap_remove(k));
            }
        }
        let (judged, learned) = (judged.min(u32::MAX.into()) as u32, learned as u32);
        let (sent, got) = (l.said.sent, l.said.got);
        #[rustfmt::skip]
        let said = pool::Loom { bits, counts, judged, learned, steps, sent, got, cards, ledger,
            wrote: l.wrote.clone(), ..pool::Loom::default() };
        l.said = said;
        // The ways of looking kept are other ones: the profile's lines are to be kept anew.
        if !l.ways().eq(before.iter()) {
            l.fresh = true;
        }
    }

    /// Each second: a device let loose renews the trail, and the links are offered what is new.
    pub(crate) fn loom_tend(&mut self, now: u64) {
        if self.loom.free && now >= self.loom.renew {
            self.loom_want(now);
        }
        self.loom_offer(now);
    }

    /// What this profile keeps of the loom, a line each: what it gives (nothing it has never
    /// been asked for), and the ways of looking its node keeps.
    pub fn loom_lines(&self) -> Vec<String> {
        let l = &self.loom;
        let mut lines = Vec::new();
        if l.free || l.cores.is_some() {
            let cores = l.cores.map_or("-".into(), |n| n.to_string());
            lines.push([GIVES, &cores, if l.free { " on" } else { " off" }].concat());
        }
        lines.extend(l.ways().map(|card| [KEPT, &sha::hex(card)].concat()));
        lines.extend(l.tape.gave());
        lines
    }

    /// A line this profile kept of the loom, as it starts: a card goes to the node to judge.
    pub fn loom_line(&mut self, line: &str) {
        if self.loom.tape.line(line) {
        } else if let Some(l) = line.strip_prefix(GIVES) {
            let (cores, free) = l.split_once(' ').unwrap_or((l, ""));
            (self.loom.cores, self.loom.free) = (cores.parse().ok(), free == "on");
        } else if let Some(card) = line.strip_prefix(KEPT).and_then(unhex) {
            if (1..=PUBLIC).contains(&card.len()) && !self.loom.inbox.contains(&card) {
                self.loom.inbox.push_back(card);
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
            givers, ..l.said.clone() };
        Some(shown)
    }
}

#[cfg(test)]
mod tests;
