//! A node of the loom: the text it holds, its own counts of it, the cards it keeps, and its
//! rules. It asks no one and answers to no one.
//!
//! - **Keep** ([`Node::hear`]): a card, its own or one heard, is kept only if the node's mix
//!   then reads the judged text in fewer bits, by more than [`MARGIN`], and in fewer than it
//!   would with any card it keeps weighed twice (a card more is a weight more: saying again
//!   what a kept card says is no news); in its parent's place if that reads as well. Its maker
//!   is credited with the bits saved. Past what the node can hold, the card it would miss
//!   least goes: if that is the card just come, it was not kept, and no one is credited.
//! - **Tell** ([`Node::news`]): what it kept, to each neighbor that has not heard.
//! - **Lend** ([`Node::lend`]): for a way of looking it keeps, what its own text said after
//!   that look's sights, as a card to tell. Counts add, so a neighbor that takes it knows, for
//!   that look, what both texts know; it is taken by the rule every card is kept by, and the
//!   lender credited with the bits it saved.
//! - **Take** ([`Node::take`]): a text someone gave to the public tape ([`crate::gift`]) is
//!   kept only if every stretch of it reads about as well as the text every device holds
//!   out ([`LIKE`]: text of the kind all read), learning it would not tell what is held out
//!   ([`TELLS`]), and all the gifts kept would not together ([`ALL`]). One text moves the
//!   bits too little to be judged by them, as a card is; whether it can be read tells it
//!   from noise. It is judged by what every device has, the text all start from and the
//!   gifts kept, never by this node's own text: what a node keeps it offers on, and that
//!   must say nothing of what only it holds. Kept, it is learned from as the node's own
//!   text is, and never judged by.
//! - **Work**: it trains a network further ([`Node::train`]), half the time the best it knows
//!   and half the time a new one, and offers the child to itself by the rule above
//!   ([`Node::offer`]); a network has to ripen before it can add anything, so a line is dropped,
//!   and another begun, only after [`RIPEN`] steps with nothing kept. And it tries a way of
//!   looking ([`Node::propose`]): a method known to help somewhere, or one it keeps changed a
//!   little by chance (as a method, or as a look: a program, which can become what no method
//!   is), offered by the same rule.
//!
//! A card that only repeats what the node's cards know saves no bits and is refused (one that
//! reads the judged text exactly as a kept card does is refused outright: the mix would weigh
//! the same reading twice), so what is kept differs: who learns what, and which ways of
//! looking last, is nobody's decision.
//!
//! **The mix keeps; the weave reads.** All of the above is by the plain mix of the node's
//! counts and cards ([`mix`]): what it keeps, whom it credits, what it tells. What it reads
//! and writes by is a weave of the same and one row more ([`weave`]): their chances multiplied,
//! each raised to a weight it learns as it reads. The row more is its recall ([`recall`]): all
//! the text it learns from, indexed so that what followed any run of bytes, of any length, is
//! counted, never what a stranger gave ([`Node::held`]). Its figure is the bits that weave
//! spends on the judged text ([`Node::reading`]), read from the same start every time, so that
//! it is made of what the node holds now and nothing else. Its ways of looking read that text
//! by counts no gift is in, as the mix's do ([`Kept`]); only its counts' row knows the gifts
//! kept, which the gift rule holds to a tenth ([`ALL`]).

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use look::Look;
use recall::{Held, Recall};
use tiny::{Config, Model, Mul, Ngram, Rng, Trainer};
use weave::{Learned, Rows, Weave};

use crate::card::{Body, Card, Table};
use crate::gift::Gift;
use crate::method::{Counts, Method};
use crate::tape::{CHUNK, Tape, Use, tokens};
use crate::way::Way;
use crate::{VOCAB, mix};

/// The least part of its bits a card must save to be kept.
pub const MARGIN: f64 = 0.002;
/// The most bytes a node's recall holds: indexing all of it takes about 2 seconds a megabyte on
/// an old laptop, natively.
pub const RECALLED: usize = 4 << 20;
/// The steps a line may train with nothing kept before it is dropped.
pub const RIPEN: usize = 600;
/// The bytes of held-out text a given text is judged by: all a node holds out to judge by, up
/// to this. A card is tried against a few thousand bytes because a try reads them with every
/// card; a text is tried against the counts alone, which read ten times as much as quickly.
pub const WIDE: usize = 64 << 10;
/// The counts' order: what follows each run of up to 6 bytes.
pub const ORDER: usize = 7;
/// The bytes of text a node judges by, unless its limits say fewer.
pub const JUDGE: usize = 16 << 10;
/// A training step: this many windows of [`CTX`] tokens at most, at this rate once [`WARM`]
/// steps into a line, falling as the card's steps since nothing pass [`COOL`].
pub const CTX: usize = 128;
pub const BATCH: usize = 8;
pub const LR: f32 = 2e-3;
pub const WARM: usize = 20;
pub const COOL: f32 = 3000.0;
/// The shapes a new network may have (context, width, layers, heads), smallest first: a node
/// starts one that fits it.
pub const SHAPES: [(usize, usize, usize, usize); 4] =
    [(64, 32, 1, 2), (128, 48, 2, 4), (128, 64, 2, 4), (128, 96, 3, 4)];

/// Looks that dice found: what one node on a laptop kept after 40,000 tries on 1.5 MB of
/// programs (docs/loom.md), written by the registers every device knows. A node that changes
/// looks tries them after the known methods, each by the rule every card is kept by: what one
/// device found, every device starts from. Their maker's name, as a card says it.
#[rustfmt::skip]
pub const FOUND: [&str; 16] = [
    "see last & 16777215, min(depth, 15) @here",
    "see prev, min(ind, 31) @tape",
    "see last & 65535, first, min(depth, 15), min(ind, 31) @tape",
    "see word, last & 255 @here",
    "see last & 65535, min(ind, 31), min(depth, 15), word @here",
    "see last & 65535, first, min(depth, 15), last @tape",
    "r = wordy && !word ? r << 8 | last : r; see last & 65535, min(ind, 31), r & 16777215, word @tape",
    "r = !letter ? mix(r, b) : 0; r2 = b == ':' ? mix(r2, b) : r2; see r, r2, min(depth, 15), word @tape",
    "word = wordy ? mix(word, back(1)) : 0; r = !lower ? mix(r, b) : 0; see word, last & 255, r @here",
    "last = last << 7 | b; r = !nl ? last : r; r2 = nl ? 0 : wordy ? r : r2; see last & 16777215, r, r2 @tape",
    "word = wordy(back(1)) ? mix(word, b) : 0; see last & 65535, word @here",
    "r = nl ? 0 : letter ? min(r + 1, 255) : r; see last & 16777215, min(depth, 15), min(col, 63), min(r, 15) @tape",
    "r = !letter ? mix(r, b) : 0; r2 = open ? 0 : !wordy && word ? r2 << 8 | first : r2; see r, first, r2 & 16777215, word @tape",
    "r = nl ? 0 : !blank ? r << 8 | mark : r; r2 = !wordy ? mix(r2, b) : 0; see r2, min(depth, 15), mark, r & 16777215 @tape",
    "r2 = open ? 0 : !wordy && word ? r2 << 8 | first : r2; see last & 65535, min(ind, 31), min(depth, 15), r2 & 16777215 @tape",
    "r = b == '(' ? 0 : !wordy && ind ? mix(r, b) : r; see last & 65535, r, min(depth, 15), min(ind, 31) @tape",
];
pub const FINDER: &str = "0 a laptop's dice";

/// What a node can hold: the most parameters of a network, the most cards, and the bytes of
/// text it judges by (fewer: quicker, and more often wrong).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub most: usize,
    pub keep: usize,
    pub judge: usize,
}

/// A given text, and the held-out text it is judged by, are each read in stretches of this
/// many bytes: what holds for a text as a whole can be made to hold by padding it, what holds
/// for every stretch of it cannot.
pub const STRETCH: usize = 512;
/// A given text is kept only if the counts spend on every stretch of it at most [`LIKE`]
/// times the bits a byte they spend on the held-out text: all of it is text of the kind
/// every device reads. Programs' worst stretches read at 0.4 to 2.0 times (nineteen in
/// twenty under 1.53); long prose and other languages at 2.2 and up, a few plain sentences
/// at 1.7 to 1.9, which is why this is not 2.
pub const LIKE: f64 = 1.6;
/// And only if learning it would move what those counts spend on any stretch of the held-out
/// text by at most [`TELLS`] bits a byte, either way: a text that saves more tells what is
/// held out, by copying it or by being its twin, and a node that learned it could no longer
/// judge by that text; one that costs as much is there to spoil the reading.
pub const TELLS: f64 = 0.3;
/// And only if all the gifts a node keeps would then, together, move what the counts spend on
/// the text a node judges cards by, and on all that is held out, by at most this part of it,
/// either way. A slice of the held-out text in each of many gifts tells it as surely as one
/// copy; so what strangers give can move a node's figure by a tenth and no more, however
/// much of it there is and whoever sends it. Gifts given in good faith stay far under it (a
/// tape full of them saved 6% at most: docs/loom.md).
pub const ALL: f64 = 0.1;

/// What a given text would do at a node, by the counts of what every device has (the text
/// all start from, and the gifts kept), never by the node's own text: the bytes of it to
/// learn from; the bits those counts spend on them before learning them; the bytes of
/// held-out text it is judged by, with the bits the counts spend on them before and after;
/// how many times the bits a byte spent on the held-out text they spend on the stretch of
/// the gift they read worst, and best; the most bits a byte learning it would move any
/// stretch of the held-out text, either way; and the part of their bits that every gift
/// kept would move with it, on the text a node judges cards by or on all that is held out,
/// whichever is more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weighed {
    pub bytes: usize,
    pub reads: f64,
    pub held: usize,
    pub wide: (f64, f64),
    pub worst: f64,
    pub best: f64,
    pub alone: f64,
    pub together: f64,
}

/// What a node does with a given text: keeps it; refuses it; or would keep it if the gifts it
/// keeps told it less of what it holds out (the oldest may make way, as when there is no room).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Kept,
    Refused,
    Full,
}

impl Weighed {
    /// How many times the bits a byte the counts spend on the held-out text they spend on
    /// what there is to learn of this one, all of it.
    pub fn like(&self) -> f64 {
        let own = self.wide.0 / self.held.max(1) as f64;
        self.reads / self.bytes.max(1) as f64 / own.max(f64::MIN_POSITIVE)
    }

    /// The bits learning it would save the counts on the held-out text, for each byte learned.
    pub fn tells(&self) -> f64 {
        (self.wide.0 - self.wide.1) / self.bytes.max(1) as f64
    }

    /// What a node does with a text that would do this: see [`LIKE`] and [`TELLS`].
    pub fn verdict(&self) -> Taken {
        if self.worst > LIKE || self.alone > TELLS {
            Taken::Refused
        } else if self.together > ALL {
            Taken::Full
        } else {
            Taken::Kept
        }
    }
}

/// The bits spent on each stretch of a text, from the chance each of its bytes was given, with
/// the stretch's bytes; a last stretch of under half is part of the one before.
fn stretches(chances: &[f32]) -> Vec<(f64, usize)> {
    let bit = |p: &f32| -weave::fx::log2(f64::from(*p).max(1e-300));
    let bits = |c: &[f32]| c.iter().map(bit).sum::<f64>();
    let mut out: Vec<(f64, usize)> = chances.chunks(STRETCH).map(|c| (bits(c), c.len())).collect();
    if out.len() > 1 && out.last().is_some_and(|l| l.1 < STRETCH / 2) {
        let last = out.pop().unwrap_or_default();
        if let Some(before) = out.last_mut() {
            (before.0, before.1) = (before.0 + last.0, before.1 + last.1);
        }
    }
    out
}

/// A card a node keeps, with the chance it gave each byte of the judged text, a way of
/// looking's counts (over this node's text, and what cards lent it, and from the gifts kept
/// on), those of them the judged text sees, from before any gift was (what the node's
/// reading reads it by: [`Way::seen`]), and the other cards whose lent counts for the same
/// look are folded into them. A network, or a look at the text at hand alone, has no counts.
#[derive(Clone, Debug)]
pub struct Kept {
    pub name: u64,
    pub card: Card,
    judged: Vec<f32>,
    pub(crate) counts: Counts,
    pub(crate) seen: Counts,
    pub with: Vec<(u64, Card)>,
}

impl Kept {
    /// What the judged text sees of this card's counts, from before any gift was: what the
    /// node's reading reads it by (none for a network, or a look at the text at hand alone).
    pub fn seen(&self) -> &Counts {
        &self.seen
    }
}

/// A node's figure ([`Node::reading`]): the bits its weave spends on the text it judges by,
/// that text's bytes, and the digest of the bits it spent on each byte ([`Weave::digest`]: two
/// readings with one digest spent the same on every byte); and, for a writer to begin where
/// it ended ([`Node::writer_from`]), the key of what the node held ([`Node::key`]) and what
/// its weave learned.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub bits: f64,
    pub bytes: usize,
    pub digest: u64,
    pub(crate) key: u64,
    pub(crate) learned: Learned,
}

/// FNV-1a: `key` with the bytes of `n` added.
fn fnv(key: u64, n: u64) -> u64 {
    n.to_le_bytes().iter().fold(key, |k, b| (k ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

/// The line a node is working: the card it goes on from, the training, the card's steps since
/// nothing, the line's own, and those since anything of it was kept; and, for a node with a
/// multiplier and a clock, who trains it ([`TRIAL`]): not yet known, the multiplier, or the
/// node itself, with the steps tried and the time each of the two took over those timed.
struct Line {
    from: u64,
    trainer: Trainer,
    steps: u64,
    since: usize,
    idle: usize,
    by: Option<bool>,
    tried: usize,
    took: [u64; 2],
}

/// A line's first steps say who trains it, on a node that has a multiplier and a clock: these
/// many by the multiplier, the first not timed (a GPU's first makes its textures), then as
/// many timed by the node itself; whichever took less trains the rest of the line. Every one
/// of them is a step of the line like any other.
pub const TRIAL: [usize; 2] = [3, 2];

pub struct Node {
    pub who: String,
    pub tape: Tape,
    pub limits: Limits,
    pub kept: Vec<Kept>,
    /// The bits each maker's cards saved this node when it kept them.
    pub ledger: BTreeMap<String, f64>,
    /// The names of the cards kept, in the order they were: what there is to tell.
    pub told: Vec<u64>,
    /// Whether this node changes what it keeps as looks (programs) or as methods.
    pub looks: bool,
    /// Text other devices hold, as far as their counts of it go: a way of looking counts it
    /// with this node's own, and nothing else here reads it. It stands for the counts those
    /// devices would lend (counts add: a look's counts over two texts are its counts over
    /// each, added), before lending is built: the lab measures with it what lending is worth.
    pub lent: Vec<Vec<u8>>,
    seen: BTreeSet<u64>,
    /// The cards this node lends its counts by, and the looks it has lent for.
    lending: Vec<(u64, Card)>,
    lent_for: BTreeSet<String>,
    pub(crate) counts: Ngram,
    counted: BTreeSet<u64>,
    learn: Vec<u64>,
    judge: Vec<Vec<u32>>,
    own: Vec<f32>,
    /// The names of the chunks of the text every device starts from ([`Node::learn_public`]).
    public: BTreeSet<u64>,
    /// The held-out text a given text is judged by (what every device holds out of the text
    /// all start from), and the bits the counts of what every device has spend on each
    /// stretch of it, with the gifts kept and with none (none: to be read anew).
    wide: Vec<Vec<u32>>,
    wide_now: Option<Vec<(f64, usize)>>,
    wide_base: Option<Vec<(f64, usize)>>,
    /// The gifts this node keeps, by name, and the names of the chunks each is learned from;
    /// and those of these chunks that are also of this node's own text, which forgetting the
    /// gift leaves.
    pub gifts: BTreeMap<u64, Vec<u64>>,
    own_too: BTreeSet<u64>,
    settled: bool,
    line: Option<Line>,
    seeds: Vec<Method>,
    /// How many of the looks that dice found ([`FOUND`]) this node has tried.
    found: usize,
    rng: Rng,
    threads: usize,
    /// Who makes a network's matrix products as this node trains: none, the node itself, on
    /// its threads and to the bit; else a multiplier this device has that is faster at them
    /// (its GPU), a whole batch read in one pass. What is trained so is as good a card and
    /// other bytes, and is kept by the same rule. With a clock too (any that counts on:
    /// microseconds, say), a line is trained by whichever of the two is faster on it here
    /// ([`TRIAL`]): a device's GPU helps on some shapes of network and not on others, and
    /// only the device can tell.
    pub mul: Option<Box<dyn Mul>>,
    pub clock: Option<Box<dyn FnMut() -> u64>>,
    /// A network of more parameters than `beyond` (0: no such bound) is one this device holds
    /// only by its multiplier: a line of one goes on past its trial only if the multiplier
    /// trained it faster than the node itself, in `budget` of the clock's count a step at
    /// most. One that did not is too heavy here, and no line of its shape begins again. While
    /// a larger shape is not too heavy, a new line is the largest: what a device with a GPU
    /// can train and one without cannot is what it has to give.
    pub beyond: usize,
    pub budget: u64,
    heavy: BTreeSet<usize>,
    /// What it learns from, as its recall holds it, by the names of the chunks it holds; and
    /// its last figure, with its recall as the reading left it, made again only when what it
    /// holds changed ([`Node::key`]).
    recall: Option<(u64, Rc<Held>)>,
    last: Option<(Reading, Recall)>,
}

impl Node {
    /// A node named `who`, all it will ever draw by chance set by `seed`, training on `threads`.
    pub fn new(who: &str, limits: Limits, seed: u64, threads: usize) -> Node {
        Node {
            who: who.into(),
            tape: Tape::default(),
            limits,
            kept: Vec::new(),
            ledger: BTreeMap::new(),
            told: Vec::new(),
            looks: false,
            lent: Vec::new(),
            seen: BTreeSet::new(),
            lending: Vec::new(),
            lent_for: BTreeSet::new(),
            counts: Ngram::new(ORDER, VOCAB),
            counted: BTreeSet::new(),
            learn: Vec::new(),
            judge: Vec::new(),
            own: Vec::new(),
            public: BTreeSet::new(),
            wide: Vec::new(),
            wide_now: None,
            wide_base: None,
            gifts: BTreeMap::new(),
            own_too: BTreeSet::new(),
            settled: true,
            line: None,
            seeds: Method::seeds(),
            found: 0,
            rng: Rng::new(seed),
            threads,
            mul: None,
            clock: None,
            beyond: 0,
            budget: 0,
            heavy: BTreeSet::new(),
            recall: None,
            last: None,
        }
    }

    /// Takes in `text` that every device has (the text all start from): learned from as any,
    /// and what a given text is judged by, which this node's own text never is.
    pub fn learn_public(&mut self, text: &[u8]) {
        self.learn(text);
        self.public.extend(text.chunks(CHUNK).map(crate::tape::name));
        self.settled = false;
    }

    /// Takes in `text`: its chunks to learn from are counted at once.
    pub fn learn(&mut self, text: &[u8]) {
        // A chunk a gift brought is also this node's own from now on: forgetting the gift
        // leaves it. It stays the gift's while that is kept, counted with what every device
        // has: whether a node holds a text of its own changes nothing a gift is judged by.
        if !self.gifts.is_empty() {
            let gifted: BTreeSet<u64> = self.gifts.values().flatten().copied().collect();
            let own = text.chunks(CHUNK).map(crate::tape::name).filter(|n| gifted.contains(n));
            let before = self.own_too.len();
            self.own_too.extend(own);
            // (Its own, it is among what this node's cards are judged by: all is read again.)
            self.settled &= self.own_too.len() == before;
        }
        for name in self.tape.add(text) {
            if crate::tape::role(name) == Use::Learn && self.counted.insert(name) {
                self.counts.count(&tokens(&self.tape.chunks[&name]));
                self.learn.push(name);
            }
            self.settled = false;
        }
    }

    /// After new text: the judged text and every chance given on it, again, and every kept
    /// method's counts.
    pub(crate) fn settle(&mut self) {
        if self.settled {
            return;
        }
        self.judge = self.tape.texts(Use::Judge, self.limits.judge);
        self.own = self.counted(&self.judge);
        // What every device holds out of the text all start from, in its names' order.
        let (mut wide, mut held) = (Vec::new(), 0);
        for (_, chunk) in self.tape.of(Use::Judge).filter(|c| self.public.contains(c.0)) {
            if held >= WIDE {
                break;
            }
            held += chunk.len();
            wide.push(tokens(chunk));
        }
        (self.wide, self.wide_now, self.wide_base) = (wide, None, None);
        for i in 0..self.kept.len() {
            let (counts, seen, judged) = self.weigh_card(&self.kept[i].card, &self.kept[i].with);
            let kept = &mut self.kept[i];
            (kept.counts, kept.seen, kept.judged) = (counts, seen, judged);
        }
        self.settled = true;
    }

    /// The chance this node's counts give each token of each window after its first, in turn.
    pub fn counted(&self, windows: &[Vec<u32>]) -> Vec<f32> {
        let mut out = Vec::new();
        for w in windows {
            for i in 1..w.len() {
                out.push((self.counts.prob(&w[..i], w[i]) as f32).max(crate::card::LEAST));
            }
        }
        out
    }

    /// A way of looking's counts, those of them the judged text sees, and the chance it gives
    /// each byte of the judged text.
    ///
    /// The counts are over all the text this node learns from, with those the card lends and
    /// those the cards `with` lend (a network has none). The judged text is read by those
    /// counts but for what gifts brought: a card is kept, and this node's figure made, by
    /// nothing a stranger gave. A gift is held to tell little of the held-out text as the
    /// plain counts read it ([`TELLS`], [`ALL`]), and a way of looking reads otherwise: a
    /// text written for one could tell it all of it (the held-out text with a space after
    /// every letter, for a look that passes over spaces). So what the judged text sees of
    /// the counts is kept from before the gifts are folded in, for the node's reading.
    fn weigh_card(&self, card: &Card, with: &[(u64, Card)]) -> (Counts, Counts, Vec<f32>) {
        let gifted: BTreeSet<u64> = self.gifts.values().flatten().copied().collect();
        let given = |n: &&u64| gifted.contains(*n) && !self.own_too.contains(*n);
        let (gifts, own): (Vec<&u64>, Vec<&u64>) = self.learn.iter().partition(given);
        let texts = own.iter().map(|n| &self.tape.chunks[*n]).chain(&self.lent);
        let way = Way::of(card);
        let mut counts = way.as_ref().map_or_else(Counts::default, |w| w.count(texts));
        let lent = card.lent().into_iter().chain(with.iter().filter_map(|w| w.1.lent()));
        lent.for_each(|table| counts.fold(&table.counts));
        let judged = self.read(card, &counts, &self.judge, &self.own);
        let seen = way.as_ref().map_or_else(Counts::default, |w| w.seen(&counts, &self.judge));
        if let Some(way) = way.filter(|_| !gifts.is_empty()) {
            counts.fold(&way.count(gifts.iter().map(|n| &self.tape.chunks[*n])));
        }
        (counts, seen, judged)
    }

    /// The chance `card` gives each token of each window after its first, in turn: `counts` its
    /// own over this node's text if it is a way of looking, `base` what the node's plain counts
    /// give.
    fn read(&self, card: &Card, counts: &Counts, windows: &[Vec<u32>], base: &[f32]) -> Vec<f32> {
        match (&card.body, Way::of(card)) {
            (Body::Net(model), _) => crate::card::chances(model, windows),
            (_, Some(way)) => way.chances(counts, windows, base),
            _ => Vec::new(),
        }
    }

    /// The chance a card this node keeps gives each token of `windows` after each one's first:
    /// `base` is [`Node::counted`] of them.
    pub fn chances(&self, kept: &Kept, windows: &[Vec<u32>], base: &[f32]) -> Vec<f32> {
        self.read(&kept.card, &kept.counts, windows, base)
    }

    /// The bits this node's mix spends on the judged text: its counts and the cards it keeps,
    /// but for card `without`, and with `extra`.
    fn spend(&self, extra: Option<&[f32]>, without: Option<usize>) -> f64 {
        let mut cards: Vec<&[f32]> = vec![&self.own];
        let kept = self.kept.iter().enumerate().filter(|k| Some(k.0) != without);
        cards.extend(kept.map(|k| k.1.judged.as_slice()));
        cards.extend(extra);
        mix::bits(&cards)
    }

    /// The bits this node's mix spends on the judged text, and that text's bytes: what it keeps
    /// cards by.
    pub fn bits(&mut self) -> (f64, usize) {
        self.settle();
        (self.spend(None, None), self.own.len())
    }

    /// The cards this node keeps, by their places in [`Node::kept`], in their names' order: the
    /// order a reading's rows and every writer's pens go in, so that what a node reads by is
    /// a function of which cards it keeps, not of when each came.
    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.kept.len()).collect();
        order.sort_by_key(|&i| self.kept[i].name);
        order
    }

    /// The rows this node's weave multiplies: its counts', each card's it keeps, and its
    /// recall's.
    pub(crate) fn rows(&self) -> usize {
        2 + self.kept.len()
    }

    /// What its recall holds: every chunk it learns from but those only a gift brought (what a
    /// stranger gave is never recalled), in their names' order, as many as [`RECALLED`] bytes
    /// hold. Made again only when those change: indexing them and reading some of them again to
    /// learn its weights takes seconds.
    pub fn held(&mut self) -> Rc<Held> {
        let gifted: BTreeSet<u64> = self.gifts.values().flatten().copied().collect();
        let own = |n: &&u64| !gifted.contains(*n) || self.own_too.contains(*n);
        let mut names: Vec<u64> = self.learn.iter().filter(own).copied().collect();
        names.sort_unstable();
        let mut room = RECALLED;
        names.retain(|n| {
            let len = self.tape.chunks[n].len() + 1;
            let fits = len <= room;
            room -= if fits { len } else { 0 };
            fits
        });
        let key = names.iter().fold(0xcbf2_9ce4_8422_2325, |k, n| fnv(k, *n));
        if let Some((had, held)) = &self.recall {
            if *had == key {
                return held.clone();
            }
        }
        let chunks: Vec<&[u8]> = names.iter().map(|n| &self.tape.chunks[n][..]).collect();
        let held = Rc::new(Held::new(&chunks));
        self.recall = Some((key, held.clone()));
        held
    }

    /// This node's figure: the bits its weave spends on the judged text, given its counts'
    /// row, then each card's in their names' order, then its recall's, before each byte, and
    /// learning from each byte as it comes (see the top). The weave and the recall begin at
    /// their fixed starts, the chunks go in their names' order, and nothing of it is kept: it is
    /// made of what the node holds now (the last is given again while that is so). Its ways of
    /// looking read by the counts no gift is in, its networks a context at a time, as the
    /// chances it keeps cards by are made.
    pub fn reading(&mut self) -> Reading {
        self.settle();
        let key = self.key();
        if let Some(last) = self.last.as_ref().filter(|r| r.0.key == key) {
            return last.0.clone();
        }
        let held = self.held();
        let (bits, weave, recall) = self.follow(&self.judge, &held, |_, _| ());
        let (digest, learned) = (weave.digest(), weave.learned());
        let reading = Reading { bits, bytes: self.own.len(), digest, key, learned };
        self.last = Some((reading.clone(), recall));
        reading
    }

    /// What this node's weave spends on text it only tests on: the chunks of the text all
    /// start from whose names say so ([`Use::Test`]), by which no card was ever kept or refused
    /// and nothing here was ever chosen, read as [`Node::reading`] reads the judged text and as
    /// much of them. The bits, the bytes and the digest: a figure for text no choice has seen,
    /// the same on every device that keeps the same cards. Made of what the node holds now;
    /// nothing of it is kept, and no rule reads it.
    pub fn tested(&mut self) -> (f64, usize, u64) {
        self.settle();
        let (mut windows, mut bytes) = (Vec::new(), 0);
        for (_, chunk) in self.tape.of(Use::Test).filter(|c| self.public.contains(c.0)) {
            if bytes >= self.limits.judge {
                break;
            }
            bytes += chunk.len();
            windows.push(tokens(chunk));
        }
        let held = self.held();
        let (bits, weave, _) = self.follow(&windows, &held, |_, _| ());
        (bits, bytes, weave.digest())
    }

    /// The recall as this node's reading of what it holds now left it, if that is `reading`.
    pub(crate) fn recall_after(&self, reading: &Reading) -> Option<Recall> {
        let last = self.last.as_ref().filter(|r| r.0 == *reading && reading.key == self.key());
        last.map(|r| r.1.clone())
    }

    /// Reads `windows` by the weave and a recall of `held`, from their fixed starts, as judging
    /// writers' rows give them: `row` is given each byte's window and the weave's row before it.
    /// The bits spent, and the weave and the recall as they ended.
    fn follow(
        &self,
        windows: &[Vec<u32>],
        held: &Rc<Held>,
        mut row: impl FnMut(usize, &[f64]),
    ) -> (f64, Weave, Recall) {
        let (mut weave, mut bits) = (Weave::new(self.rows()), 0.0);
        let mut recall = Recall::new(held.clone());
        for (i, w) in windows.iter().enumerate() {
            let mut judging = self.judging(w, recall);
            for &t in w.get(1..).unwrap_or(&[]) {
                row(i, weave.chances(Rows::dense(judging.each())));
                bits += weave.came(t as u8);
                judging.step(t as u8);
            }
            weave.end();
            recall = judging.into_parts().1;
        }
        (bits, weave, recall)
    }

    /// Whether the chunk `name` is of the text every device has.
    pub(crate) fn common(&self, name: u64) -> bool {
        self.public.contains(&name)
    }

    /// For each of `windows` in turn, the bits this node's weave spends on it, carried from
    /// window to window from its fixed start, and the bits its plain mix spends, from fresh at
    /// each: as a live writer reads them (every way of looking by all the text the node
    /// learns from, gifts too; its recall never holds a gift). For the lab and tests; each window begins with an end token,
    /// as [`Tape::texts`] gives them.
    pub fn reads_of(&mut self, windows: &[Vec<u32>]) -> Vec<(f64, f64)> {
        self.settle();
        let held = self.held();
        let (mut weave, mut recall) = (Weave::new(self.rows()), Recall::new(held));
        let mut out = Vec::with_capacity(windows.len());
        for w in windows {
            let mut writer = self.live(weave, recall);
            let mut read = (0.0, 0.0);
            for &t in w.iter().skip(1) {
                let (woven, mixed) = writer.read(t as u8);
                read = (read.0 + woven, read.1 + mixed);
            }
            (weave, recall) = writer.into_parts();
            out.push(read);
        }
        out
    }

    /// For each byte of each of `windows` in turn, its window and the row this node's weave
    /// gives before it comes, read as its figure is. For the lab.
    pub fn rows_of(&mut self, windows: &[Vec<u32>], row: impl FnMut(usize, &[f64])) {
        self.settle();
        let held = self.held();
        self.follow(windows, &held, row);
    }

    /// What this node's reading is made of, as one number (FNV-1a): the cards it keeps, in
    /// their names' order, each with the cards whose lent counts it holds; the names of the
    /// chunks it holds; the gifts it keeps; which of their chunks are its own too; the texts
    /// lent it; and how much held-out text it judges by. Two nodes with one key make the same
    /// reading: so a writer begins where
    /// a reading of the same key ended ([`Node::writer_from`]), and the open node's reading is
    /// made only when its key changed ([`crate::member`]).
    pub fn key(&self) -> u64 {
        let mut parts = Vec::new();
        let order = self.order();
        parts.push(order.len() as u64);
        for k in order.iter().map(|&i| &self.kept[i]) {
            parts.extend([k.name, k.with.len() as u64]);
            parts.extend(k.with.iter().map(|w| w.0));
        }
        parts.push(self.tape.chunks.len() as u64);
        parts.extend(self.tape.chunks.keys());
        parts.push(self.gifts.len() as u64);
        parts.extend(self.gifts.keys());
        parts.push(self.own_too.len() as u64);
        parts.extend(&self.own_too);
        parts.push(self.lent.len() as u64);
        parts.extend(self.lent.iter().map(|t| crate::tape::name(t)));
        parts.push(self.limits.judge as u64);
        parts.into_iter().fold(0xcbf2_9ce4_8422_2325, fnv)
    }

    /// Keeps `card` by no rule, as a node that kept it holds it: for tests, and the lab, which
    /// makes a node once and holds its cards again.
    pub fn hold(&mut self, card: Card) {
        self.settle();
        let name = card.name();
        let (counts, seen, judged) = self.weigh_card(&card, &[]);
        self.seen.insert(name);
        self.kept.push(Kept { name, card, judged, counts, seen, with: Vec::new() });
    }

    /// The judged text as bytes, and the bits this node's mix spends on each: where it still
    /// guesses worst, for whoever would write a card to help there.
    pub fn costs(&mut self) -> (Vec<u8>, Vec<f32>) {
        self.settle();
        let mut cards: Vec<&[f32]> = vec![&self.own];
        cards.extend(self.kept.iter().map(|k| k.judged.as_slice()));
        let text = self.judge.iter().flat_map(|w| w.iter().skip(1).map(|t| *t as u8)).collect();
        (text, mix::each(&cards))
    }

    /// A card, this node's own or one heard: whether it was kept (see the top).
    pub fn hear(&mut self, card: Card) -> bool {
        self.settle();
        let fits = match &card.body {
            Body::Net(model) => model.cfg.vocab == VOCAB && model.cfg.params() <= self.limits.most,
            Body::Method(_) => true,
            Body::Look(l) | Body::Lent(l, _) => l.fits(),
        };
        let name = card.name();
        if !fits || self.judge.is_empty() || !self.seen.insert(name) {
            return false;
        }
        // Counts lent for a look this node already holds lent counts for go into those.
        let same = |k: &Kept| k.card.lent().is_some() && k.card.look() == card.look();
        if let (Some(_), Some(k)) = (card.lent(), self.kept.iter().position(same)) {
            return self.fold(k, name, card);
        }
        let (counts, seen, judged) = self.weigh_card(&card, &[]);
        // A card that gives every judged byte the chance a kept card gives it is that card
        // written another way: twice in the mix it would only be weighed twice.
        if self.kept.iter().any(|k| k.judged == judged) {
            return false;
        }
        let before = self.spend(None, None);
        // A card more is a weight more for what it says. What weighing a kept card twice would
        // save is no news: a card more has to save more than that.
        let again = self.kept.iter().map(|k| self.spend(Some(&k.judged), None));
        let twice = again.fold(before, f64::min);
        let added = self.spend(Some(&judged), None);
        // In its parent's place: the card it grew from, or, for a look that comes with counts
        // lent, a card this node keeps that looks the same way with its own counts alone.
        let bare = |k: &Kept| card.lent().is_some() && k.card.way().as_ref() == card.look();
        let parent = self.kept.iter().position(|k| k.name == card.parent || bare(k));
        let swapped = parent.map(|k| self.spend(Some(&judged), Some(k)));
        let (after, out, held) = match swapped {
            Some(s) if s <= added + MARGIN * before => (s, parent, before),
            _ => (added, None, twice),
        };
        if held - after < MARGIN * before {
            return false;
        }
        if let Some(k) = out {
            self.kept.remove(k);
        }
        self.kept.push(Kept { name, card, judged, counts, seen, with: Vec::new() });
        while self.kept.len() > self.limits.keep.max(1) {
            // The card whose absence costs the fewest bits.
            let cost = |k: usize| self.spend(None, Some(k));
            let least = (0..self.kept.len()).min_by(|&a, &b| cost(a).total_cmp(&cost(b)));
            self.kept.remove(least.unwrap_or(0));
        }
        // That may be the card itself: then the node holds what it held, nothing was kept and
        // no one saved it anything.
        let Some(kept) = self.kept.iter().find(|k| k.name == name) else { return false };
        *self.ledger.entry(kept.card.maker.clone()).or_default() += before - after;
        self.told.push(name);
        true
    }

    /// This node's own text as the counts read it: every chunk it learns from that is neither
    /// of the text every device starts from nor a gift's.
    fn private(&self) -> Vec<(u64, Vec<u32>)> {
        let gifted: BTreeSet<u64> = self.gifts.values().flatten().copied().collect();
        let own = |n: &&u64| !self.public.contains(n) && !gifted.contains(n);
        let chunks = self.learn.iter().filter(own);
        chunks.filter_map(|n| Some((*n, tokens(self.tape.chunks.get(n)?)))).collect()
    }

    /// The bits the counts spend on each stretch of the held-out text a given text is judged
    /// by. Only with this node's own text taken out of the counts ([`Node::take_by`]).
    fn wide_now(&mut self) -> Vec<(f64, usize)> {
        if self.wide_now.is_none() {
            self.wide_now = Some(stretches(&self.counted(&self.wide)));
        }
        self.wide_now.clone().unwrap_or_default()
    }

    /// The same with no gift counted either: what the text every device starts from says, by
    /// itself, of what is held out of it. The gifts are taken out of the counts for the
    /// reading and put back.
    fn wide_base(&mut self) -> Vec<(f64, usize)> {
        if self.wide_base.is_none() {
            let names = self.gifts.values().flatten();
            let gifts: Vec<Vec<u32>> =
                names.filter_map(|n| self.tape.chunks.get(n)).map(|c| tokens(c)).collect();
            gifts.iter().for_each(|g| self.counts.uncount(g));
            self.wide_base = Some(stretches(&self.counted(&self.wide)));
            gifts.iter().for_each(|g| self.counts.count(g));
        }
        self.wide_base.clone().unwrap_or_default()
    }

    /// Every chunk of `text` that is not of the text every device starts from nor a gift's,
    /// once; and those of them no device holds out, which are to learn from.
    fn fresh<'t>(&self, text: &'t [u8]) -> (Vec<&'t [u8]>, Vec<Vec<u8>>) {
        let gifted: BTreeSet<u64> = self.gifts.values().flatten().copied().collect();
        let mut seen = BTreeSet::new();
        let mut fresh = |c: &&[u8]| {
            let name = crate::tape::name(c);
            !self.public.contains(&name) && !gifted.contains(&name) && seen.insert(name)
        };
        let new: Vec<&[u8]> = text.chunks(CHUNK).filter(|c| fresh(c)).collect();
        let learns = |c: &&&[u8]| crate::tape::role(crate::tape::name(c)) == Use::Learn;
        let learn = new.iter().filter(learns).map(|c| c.to_vec()).collect();
        (new, learn)
    }

    /// What `text` would do here if it were learned from, with nothing kept of it: `None`
    /// where there is nothing in it to learn (every chunk of it is of the text every device
    /// starts from, a gift's, or held out by every device) or nothing to judge it by.
    pub fn weigh(&mut self, text: &[u8]) -> Option<Weighed> {
        self.settle();
        let private = self.private();
        private.iter().for_each(|s| self.counts.uncount(&s.1));
        let weighed = self.weighed(text).map(|w| w.0);
        private.iter().for_each(|s| self.counts.count(&s.1));
        weighed
    }

    /// [`Node::weigh`], the chunks of the text to learn from, and the bits the counts would
    /// then spend on each stretch of the held-out text. Only with this node's own text taken
    /// out of the counts: nothing here may depend on it, since what a node keeps it offers
    /// on, and a stranger could read from that what the node's own text says.
    #[allow(clippy::type_complexity)]
    fn weighed(&mut self, text: &[u8]) -> Option<(Weighed, Vec<Vec<u8>>, Vec<(f64, usize)>)> {
        if self.wide.is_empty() {
            return None;
        }
        // All that is new in it is read, and what no device holds out of that is to learn from.
        let (new, learn) = self.fresh(text);
        if learn.is_empty() {
            return None;
        }
        let seqs: Vec<Vec<u32>> = learn.iter().map(|c| tokens(c)).collect();
        let all = |s: &[(f64, usize)]| s.iter().fold((0.0, 0), |a, s| (a.0 + s.0, a.1 + s.1));
        let (reads, bytes) = all(&stretches(&self.counted(&seqs)));
        let read = stretches(&self.counted(&new.iter().map(|c| tokens(c)).collect::<Vec<_>>()));
        let (now, base) = (self.wide_now(), self.wide_base());
        seqs.iter().for_each(|s| self.counts.count(s));
        let after = stretches(&self.counted(&self.wide));
        seqs.iter().for_each(|s| self.counts.uncount(s));
        let (wide, held) = all(&now);
        // Each stretch of the text against the rate of the held-out text, and each stretch
        // of the held-out text before and after.
        let own = (wide / held.max(1) as f64).max(f64::MIN_POSITIVE);
        let rates = read.iter().map(|s| s.0 / s.1.max(1) as f64 / own);
        let (worst, best) = rates.fold((0.0, f64::INFINITY), |a, r| (r.max(a.0), r.min(a.1)));
        let moved = now.iter().zip(&after).map(|(n, a)| ((n.0 - a.0) / a.1.max(1) as f64).abs());
        let alone = moved.fold(0.0, f64::max);
        // What all the gifts would move with it, of the bits spent with none, saving and
        // costing apart (one does not buy room for the other): on the stretches a node
        // judges cards by (the first of what is held out), and on all.
        let part = |n: usize| {
            let n = n.min(base.len()).min(after.len());
            let (mut less, mut more) = (0.0, 0.0);
            for (b, a) in base[..n].iter().zip(&after[..n]) {
                less += (b.0 - a.0).max(0.0);
                more += (a.0 - b.0).max(0.0);
            }
            less.max(more) / all(&base[..n]).0.max(f64::MIN_POSITIVE)
        };
        let together = part(self.limits.judge.div_ceil(STRETCH).max(1)).max(part(base.len()));
        let wide = (wide, all(&after).0);
        let weighed = Weighed { bytes, reads, held, wide, worst, best, alone, together };
        Some((weighed, learn, after))
    }

    /// A text given to the public tape: what this node does with it. It keeps it if every
    /// stretch of it is text of the kind every device reads ([`LIKE`]), it does not tell
    /// what is held out ([`TELLS`]), and the gifts kept would not with it ([`ALL`]): see
    /// [`Weighed::verdict`]. All of that is judged by the text every device starts from and
    /// the gifts kept, never by this node's own text, which what it keeps and offers on must
    /// say nothing of. Kept, its chunks no device holds out are learned from as the node's
    /// own are; it is never judged by, so no one can choose what a node judges by, by giving
    /// it text.
    pub fn take(&mut self, gift: &Gift) -> Taken {
        self.take_by(std::slice::from_ref(gift), Weighed::verdict)[0]
    }

    /// [`Node::take`] of each of `gifts` in turn.
    pub fn take_all(&mut self, gifts: &[Gift]) -> Vec<Taken> {
        self.take_by(gifts, Weighed::verdict)
    }

    /// [`Node::take`] by another rule, for measuring one: `keep` says whether a text that
    /// would do so much is kept. Whether it was.
    pub fn take_if(&mut self, gift: &Gift, mut keep: impl FnMut(&Weighed) -> bool) -> bool {
        let rule = |w: &Weighed| if keep(w) { Taken::Kept } else { Taken::Refused };
        self.take_by(std::slice::from_ref(gift), rule)[0] == Taken::Kept
    }

    /// Judges each of `gifts` in turn by `rule`, and keeps those it says to. This node's own
    /// text is taken out of the counts for the judging, once for them all, and put back.
    fn take_by(&mut self, gifts: &[Gift], mut rule: impl FnMut(&Weighed) -> Taken) -> Vec<Taken> {
        self.settle();
        let mut verdicts = vec![Taken::Refused; gifts.len()];
        let private = self.private();
        private.iter().for_each(|s| self.counts.uncount(&s.1));
        let mut learned: Vec<Vec<u8>> = Vec::new();
        for (k, gift) in gifts.iter().enumerate() {
            let name = gift.name();
            if self.gifts.contains_key(&name) {
                continue;
            }
            let Some((w, learn, after)) = self.weighed(&gift.text) else { continue };
            verdicts[k] = rule(&w);
            if verdicts[k] != Taken::Kept {
                continue;
            }
            // Counted from now on, with what every device has (this node's own text is out
            // of the counts here).
            self.wide_now = Some(after);
            learned.extend(self.learns(name, learn, false));
        }
        // This node's own text again, but for what is a gift's now and counted already.
        let own = private.iter().filter(|s| !self.own_too.contains(&s.0));
        own.for_each(|s| self.counts.count(&s.1));
        self.relearn(&learned);
        verdicts
    }

    /// The chunks `learn` of the gift `name` are learned from, from now on: counted, and
    /// held. A chunk this node holds as its own already is the gift's too while the gift is
    /// kept (forgetting the gift leaves it), and is counted once: not again where this node's
    /// own text is in the counts (`own`). Those not held before, which every way of looking
    /// is yet to count.
    fn learns(&mut self, name: u64, learn: Vec<Vec<u8>>, own: bool) -> Vec<Vec<u8>> {
        let (mut names, mut new) = (Vec::new(), Vec::new());
        for chunk in learn {
            let n = crate::tape::name(&chunk);
            names.push(n);
            let held = self.tape.chunks.contains_key(&n);
            if !(held && own) {
                self.counts.count(&tokens(&chunk));
            }
            if held {
                self.own_too.insert(n);
                continue;
            }
            self.tape.chunks.insert(n, chunk.clone());
            self.counted.insert(n);
            self.learn.push(n);
            new.push(chunk);
        }
        self.gifts.insert(name, names);
        new
    }

    /// Every way of looking counts the chunks `learned` of a gift too, for what it reads
    /// and writes from now on, and the plain counts read the judged text again. What each
    /// card reads the judged text at stays as it was: by counts no gift is in
    /// ([`Node::weigh_card`]).
    fn relearn(&mut self, learned: &[Vec<u8>]) {
        if learned.is_empty() {
            return;
        }
        self.own = self.counted(&self.judge);
        for i in 0..self.kept.len() {
            if let Some(way) = Way::of(&self.kept[i].card).filter(|w| !w.here()) {
                let more = way.count(learned.iter());
                self.kept[i].counts.fold(&more);
            }
        }
    }

    /// Keeps a gift that another node judged and kept: the open node of this device
    /// ([`crate::member`]), which holds what every device has and nothing of this device's
    /// own, so that its word says nothing of what only this device holds. Nothing is judged
    /// here: the gift's chunks no device holds out are learned from, as [`Node::take`] would
    /// have them. Whether it was new here.
    pub fn keep(&mut self, gift: &Gift) -> bool {
        self.settle();
        let name = gift.name();
        let learn = self.fresh(&gift.text).1;
        if self.gifts.contains_key(&name) || learn.is_empty() {
            return false;
        }
        let new = self.learns(name, learn, true);
        self.wide_now = None;
        self.relearn(&new);
        true
    }

    /// Forgets the gift `name`: its chunks are no longer learned from, and what they said is
    /// taken out of the counts. Whether this node kept it.
    pub fn forget(&mut self, name: u64) -> bool {
        let Some(chunks) = self.gifts.remove(&name) else { return false };
        for n in chunks {
            // What is also this node's own text stays, as its own.
            if self.own_too.remove(&n) {
                continue;
            }
            if let Some(chunk) = self.tape.chunks.remove(&n) {
                self.counts.uncount(&tokens(&chunk));
            }
            self.counted.remove(&n);
            self.learn.retain(|l| *l != n);
        }
        // Every way of looking counts its text anew, and all is read again.
        (self.settled, self.wide_now) = (false, None);
        true
    }

    /// Counts lent by `card` (named `name`) for the look of the card kept at `k`, which holds
    /// lent counts already: folded into them if this node's mix then reads the judged text in
    /// fewer bits, by more than [`MARGIN`]; the lender is credited. Whether they were.
    fn fold(&mut self, k: usize, name: u64, card: Card) -> bool {
        if card.lent().is_none() {
            return false;
        }
        let mut with = self.kept[k].with.clone();
        with.push((name, card.clone()));
        let (counts, seen, judged) = self.weigh_card(&self.kept[k].card, &with);
        let before = self.spend(None, None);
        let after = self.spend(Some(&judged), Some(k));
        if before - after < MARGIN * before {
            return false;
        }
        *self.ledger.entry(card.maker.clone()).or_default() += before - after;
        let kept = &mut self.kept[k];
        (kept.counts, kept.seen, kept.judged, kept.with) = (counts, seen, judged, with);
        self.told.push(name);
        true
    }

    /// Lends this node's counts: for each way of looking it keeps that reads all its text, and
    /// whose look it has not lent for, a card with the look and what this node's own text said
    /// after its sights, in `most` bytes at most. The cards are to tell ([`Node::news`]), not
    /// to keep: what a node counted is no news to it. How many were made.
    pub fn lend(&mut self, most: usize) -> usize {
        self.settle();
        let mut made = 0;
        for k in 0..self.kept.len() {
            let Some(look) = self.kept[k].card.way().filter(|l| !l.here) else { continue };
            if !self.lent_for.insert(look.text()) {
                continue;
            }
            // Its own text alone: counts another device lent are that device's to lend.
            let way = Way::Look(look::Code::new(&look));
            let own = way.count(self.learn.iter().map(|n| &self.tape.chunks[n]));
            let Some(table) = Table::of(&own, most).filter(|t| !t.is_empty()) else { continue };
            let (parent, maker) = (self.kept[k].name, self.who.clone());
            let card = Card { parent, maker, steps: 0, body: Body::Lent(look, table) };
            let name = card.name();
            self.seen.insert(name);
            self.lending.push((name, card));
            self.told.push(name);
            made += 1;
        }
        // Those lent longest ago make room: twice what the node keeps are held to tell.
        let most = 2 * self.limits.keep.max(1);
        let over = self.lending.len().saturating_sub(most);
        self.lending.drain(..over);
        made
    }

    /// The cards kept or lent since the first `heard` of [`Node::told`] that are held still.
    pub fn news(&self, heard: usize) -> impl Iterator<Item = &Card> {
        let names = self.told.get(heard..).unwrap_or(&[]);
        names.iter().filter_map(|n| self.card(*n))
    }

    /// The card named `name`, if this node keeps it, holds its lent counts or lends by it.
    fn card(&self, name: u64) -> Option<&Card> {
        let kept = self.kept.iter().find(|k| k.name == name).map(|k| &k.card);
        let with = || self.kept.iter().flat_map(|k| &k.with).find(|w| w.0 == name).map(|w| &w.1);
        let lending = || self.lending.iter().find(|l| l.0 == name).map(|l| &l.1);
        kept.or_else(with).or_else(lending)
    }

    /// Trains this node's line `steps` further, beginning one if it has none: whether it could
    /// (it needs text to learn from, and a shape that fits).
    pub fn train(&mut self, steps: usize) -> bool {
        self.settle();
        if self.learn.is_empty() {
            return false;
        }
        let Some(mut line) = self.line.take().or_else(|| self.start()) else { return false };
        let ctx = line.trainer.model.cfg.ctx;
        for _ in 0..steps {
            let batch: Vec<Vec<u32>> = (0..BATCH).map(|_| self.window(ctx)).collect();
            let warm = ((line.since + 1) as f32 / WARM as f32).min(1.0);
            let cool = 1.0 / (1.0 + line.steps as f32 / COOL);
            let rate = LR * warm * cool;
            // Who trains this step: no multiplier, the node; one and no clock, the multiplier;
            // both, whoever the line's trial chose, and in the trial each in turn.
            let by = match line.by {
                _ if self.mul.is_none() => false,
                Some(by) => by,
                None => self.clock.is_none() || line.tried < TRIAL[0],
            };
            // (The clock is read only while a line's trial lasts.)
            let began = self.clock.as_mut().filter(|_| line.by.is_none()).map(|now| now());
            match self.mul.as_deref_mut().filter(|_| by) {
                Some(mul) => line.trainer.step_by(&batch, rate, 1.0, mul),
                None => line.trainer.step(&batch, rate, 1.0),
            };
            if let (None, Some(began), Some(now)) = (line.by, began, self.clock.as_mut()) {
                let took = now().saturating_sub(began);
                if line.tried > 0 {
                    line.took[usize::from(!by)] += took;
                }
                line.tried += 1;
                if line.tried == TRIAL[0] + TRIAL[1] {
                    // Two steps each: the multiplier's first was not counted.
                    let by = line.took[0] < line.took[1];
                    line.by = Some(by);
                    let params = line.trainer.model.cfg.params();
                    let slow = line.took[0] / TRIAL[1] as u64 > self.budget;
                    if self.beyond > 0 && params > self.beyond && (!by || slow) {
                        // Too heavy here: the line ends, and its shape begins no more.
                        self.heavy.insert(params);
                        return true;
                    }
                }
            }
            (line.since, line.steps) = (line.since + 1, line.steps + 1);
        }
        line.idle += steps;
        self.line = Some(line);
        true
    }

    /// Offers this node's line as it stands, by the rule every card is kept by: whether the
    /// child was kept. A line that has trained [`RIPEN`] steps with nothing kept is dropped.
    pub fn offer(&mut self) -> bool {
        let Some(mut line) = self.line.take() else { return false };
        let body = Body::Net(line.trainer.model.clone());
        let card = Card { parent: line.from, maker: self.who.clone(), steps: line.steps, body };
        let name = card.name();
        let kept = self.hear(card);
        if kept {
            (line.from, line.idle) = (name, 0);
        }
        if line.idle < RIPEN {
            self.line = Some(line);
        }
        kept
    }

    /// [`Node::train`], then [`Node::offer`].
    pub fn work(&mut self, steps: usize) -> bool {
        self.train(steps) && self.offer()
    }

    /// Tries a way of looking: a method known to help somewhere while any is untried, else one
    /// this node keeps (or one of those) changed a little by chance, as a look if this node
    /// changes looks; offered by the rule every card is kept by. Whether it was kept.
    pub fn propose(&mut self) -> bool {
        self.settle();
        if self.learn.is_empty() {
            return false;
        }
        if self.looks && self.seeds.is_empty() {
            // The looks dice found before, then this node's own dice.
            let Some(text) = FOUND.get(self.found) else { return self.program() };
            self.found += 1;
            let Ok(look) = Look::parse(text) else { return false };
            let body = Body::Look(look);
            return self.hear(Card { parent: 0, maker: FINDER.into(), steps: 0, body });
        }
        let (method, parent) = match self.seeds.pop() {
            Some(m) => (m, 0),
            None => {
                let kept: Vec<(&Method, u64)> =
                    self.kept.iter().filter_map(|k| Some((k.card.method()?, k.name))).collect();
                let all = Method::seeds();
                match kept.get(self.rng.below(kept.len() + 1)) {
                    Some((m, name)) => (m.changed(&mut self.rng), *name),
                    None => (all[self.rng.below(all.len())].changed(&mut self.rng), 0),
                }
            }
        };
        let body = Body::Method(method);
        self.hear(Card { parent, maker: self.who.clone(), steps: 0, body })
    }

    /// Tries a look: a way of looking this node keeps, a method's as the look it is, changed a
    /// little by chance (it may take a thing to see from another it keeps); or a known one
    /// changed. Whether it was kept.
    fn program(&mut self) -> bool {
        let look =
            |k: &Kept| Some((k.card.look().cloned().or_else(|| k.card.method()?.look())?, k.name));
        let kept: Vec<(Look, u64)> = self.kept.iter().filter_map(look).collect();
        let pool: Vec<Look> = kept.iter().map(|k| k.0.clone()).collect();
        let rng = &mut self.rng;
        let at = rng.below(kept.len() + 1);
        let mut dice = |n: usize| rng.below(n.max(1));
        let (look, parent) = match kept.get(at) {
            Some((look, name)) => (look.changed(&mut dice, &pool), *name),
            None => {
                let known = Look::known();
                let from = &known[dice(known.len())];
                (from.changed(&mut dice, &pool), 0)
            }
        };
        let body = Body::Look(look);
        self.hear(Card { parent, maker: self.who.clone(), steps: 0, body })
    }

    /// This node tries none of the looks dice found before ([`FOUND`]): its own dice alone,
    /// as the lab measures them.
    pub fn bare(&mut self) {
        self.found = FOUND.len();
    }

    /// The parameters of the network this node's line is training (0: no line), and how many
    /// shapes it found too heavy for this device ([`Node::beyond`]).
    pub fn training(&self) -> (usize, usize) {
        (self.line.as_ref().map_or(0, |l| l.trainer.model.cfg.params()), self.heavy.len())
    }

    /// The steps of the card this node's line is training, since nothing (0: no line).
    pub fn steps(&self) -> u64 {
        self.line.as_ref().map_or(0, |l| l.steps)
    }

    /// The bits this node's counts alone spend on the judged text.
    pub fn counts_bits(&mut self) -> f64 {
        self.settle();
        mix::bits(&[&self.own])
    }

    /// The bytes this node has to learn from.
    pub fn learned(&self) -> usize {
        self.learn.iter().map(|n| self.tape.chunks[n].len()).sum()
    }

    /// A new line: half the time from the kept network that reads the judged text best alone,
    /// else from nothing, in a shape that fits this node (none: no shape does).
    fn start(&mut self) -> Option<Line> {
        let alone = |k: &&Kept| mix::bits(&[&k.judged]);
        let heavy = &self.heavy;
        let nets = self.kept.iter().filter(|k| k.card.net().is_some());
        let nets = nets.filter(|k| !heavy.contains(&k.card.params()));
        let best = nets.min_by(|a, b| alone(a).total_cmp(&alone(b)));
        if let Some((k, model)) = best.and_then(|k| Some((k, k.card.net()?))) {
            if self.rng.below(2) == 0 {
                let trainer = Trainer::new(model.clone(), self.threads);
                return Some(Line {
                    from: k.name,
                    trainer,
                    steps: k.card.steps,
                    since: 0,
                    idle: 0,
                    by: None,
                    tried: 0,
                    took: [0, 0],
                });
            }
        }
        let most = self.limits.most;
        let fits = |c: &Config| c.params() <= most && !self.heavy.contains(&c.params());
        let shapes: Vec<Config> = SHAPES.iter().map(|s| shape(*s)).filter(fits).collect();
        // The largest it holds by its multiplier, if any; else any that fits, by chance.
        let large = shapes.iter().rev().find(|c| self.beyond > 0 && c.params() > self.beyond);
        let cfg = match large {
            Some(cfg) => *cfg,
            None => *shapes.get(self.rng.below(shapes.len().max(1)))?,
        };
        let model = Model::new(cfg, self.rng.next_u64()).ok()?;
        let trainer = Trainer::new(model, self.threads);
        Some(Line {
            from: 0,
            trainer,
            steps: 0,
            since: 0,
            idle: 0,
            by: None,
            tried: 0,
            took: [0, 0],
        })
    }

    /// A window of `ctx` tokens and one more, anywhere in a chunk to learn from.
    fn window(&mut self, ctx: usize) -> Vec<u32> {
        let name = self.learn[self.rng.below(self.learn.len())];
        let seq = tokens(&self.tape.chunks[&name]);
        let at = self.rng.below(seq.len().saturating_sub(ctx + 1) + 1);
        seq[at..(at + ctx + 1).min(seq.len())].to_vec()
    }
}

/// The config of a shape.
pub fn shape((ctx, dim, layers, heads): (usize, usize, usize, usize)) -> Config {
    Config { vocab: VOCAB, ctx, dim, layers, heads }
}
