//! A node of the loom: the text it holds, its own counts of it, the cards it keeps, and its
//! rules. It asks no one and answers to no one.
//!
//! - **Keep** ([`Node::hear`]): a card, its own or one heard, is kept only if the node's mix
//!   then reads the judged text in fewer bits, by more than [`MARGIN`], and in fewer than it
//!   would with any card it keeps weighed twice (a card more is a weight more: saying again
//!   what a kept card says is no news); in its parent's place if that reads as well. Its maker
//!   is credited with the bits saved. Past what the node can hold, the card it would miss
//!   least goes.
//! - **Tell** ([`Node::news`]): what it kept, to each neighbor that has not heard.
//! - **Lend** ([`Node::lend`]): for a way of looking it keeps, what its own text said after
//!   that look's sights, as a card to tell. Counts add, so a neighbor that takes it knows, for
//!   that look, what both texts know; it is taken by the rule every card is kept by, and the
//!   lender credited with the bits it saved.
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

use std::collections::{BTreeMap, BTreeSet};

use look::Look;
use tiny::{Config, Model, Ngram, Rng, Trainer};

use crate::card::{Body, Card, Table};
use crate::method::{Counts, Method};
use crate::tape::{Tape, Use, tokens};
use crate::way::Way;
use crate::{VOCAB, mix};

/// The least part of its bits a card must save to be kept.
pub const MARGIN: f64 = 0.002;
/// The steps a line may train with nothing kept before it is dropped.
pub const RIPEN: usize = 600;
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

/// A card a node keeps, with the chance it gave each byte of the judged text, a way of
/// looking's counts (over this node's text, and what cards lent it), and the other cards whose
/// lent counts for the same look are folded into them.
#[derive(Clone, Debug)]
pub struct Kept {
    pub name: u64,
    pub card: Card,
    judged: Vec<f32>,
    pub(crate) counts: Counts,
    pub with: Vec<(u64, Card)>,
}

/// The line a node is working: the card it goes on from, the training, the card's steps since
/// nothing, the line's own, and those since anything of it was kept.
struct Line {
    from: u64,
    trainer: Trainer,
    steps: u64,
    since: usize,
    idle: usize,
}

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
    settled: bool,
    line: Option<Line>,
    seeds: Vec<Method>,
    /// How many of the looks that dice found ([`FOUND`]) this node has tried.
    found: usize,
    rng: Rng,
    threads: usize,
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
            settled: true,
            line: None,
            seeds: Method::seeds(),
            found: 0,
            rng: Rng::new(seed),
            threads,
        }
    }

    /// Takes in `text`: its chunks to learn from are counted at once.
    pub fn learn(&mut self, text: &[u8]) {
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
        for i in 0..self.kept.len() {
            let mut counts = self.count(&self.kept[i].card);
            let lent = self.kept[i].with.iter().filter_map(|w| w.1.lent());
            lent.for_each(|table| counts.fold(&table.counts));
            let judged = self.read(&self.kept[i].card, &counts, &self.judge, &self.own);
            (self.kept[i].counts, self.kept[i].judged) = (counts, judged);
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

    /// A way of looking's counts over the text this node learns from, and with them the
    /// counts the card lends (a network has none).
    fn count(&self, card: &Card) -> Counts {
        let texts = self.learn.iter().map(|n| &self.tape.chunks[n]).chain(&self.lent);
        let mut counts = Way::of(card).map_or_else(Counts::default, |w| w.count(texts));
        if let Some(table) = card.lent() {
            counts.fold(&table.counts);
        }
        counts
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

    /// The bits this node's mix spends on the judged text, and that text's bytes.
    pub fn bits(&mut self) -> (f64, usize) {
        self.settle();
        (self.spend(None, None), self.own.len())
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
        let counts = self.count(&card);
        let judged = self.read(&card, &counts, &self.judge, &self.own);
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
        *self.ledger.entry(card.maker.clone()).or_default() += before - after;
        self.kept.push(Kept { name, card, judged, counts, with: Vec::new() });
        while self.kept.len() > self.limits.keep.max(1) {
            // The card whose absence costs the fewest bits.
            let cost = |k: usize| self.spend(None, Some(k));
            let least = (0..self.kept.len()).min_by(|&a, &b| cost(a).total_cmp(&cost(b)));
            self.kept.remove(least.unwrap_or(0));
        }
        if self.kept.iter().any(|k| k.name == name) {
            self.told.push(name);
        }
        true
    }

    /// Counts lent by `card` (named `name`) for the look of the card kept at `k`, which holds
    /// lent counts already: folded into them if this node's mix then reads the judged text in
    /// fewer bits, by more than [`MARGIN`]; the lender is credited. Whether they were.
    fn fold(&mut self, k: usize, name: u64, card: Card) -> bool {
        let Some(table) = card.lent() else { return false };
        let mut counts = self.kept[k].counts.clone();
        counts.fold(&table.counts);
        let judged = self.read(&self.kept[k].card, &counts, &self.judge, &self.own);
        let before = self.spend(None, None);
        let after = self.spend(Some(&judged), Some(k));
        if before - after < MARGIN * before {
            return false;
        }
        *self.ledger.entry(card.maker.clone()).or_default() += before - after;
        let kept = &mut self.kept[k];
        (kept.counts, kept.judged) = (counts, judged);
        kept.with.push((name, card));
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
            line.trainer.step(&batch, LR * warm * cool, 1.0);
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
        let nets = self.kept.iter().filter(|k| k.card.net().is_some());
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
                });
            }
        }
        let most = self.limits.most;
        let shapes: Vec<Config> =
            SHAPES.iter().map(|s| shape(*s)).filter(|c| c.params() <= most).collect();
        let cfg = *shapes.get(self.rng.below(shapes.len().max(1)))?;
        let model = Model::new(cfg, self.rng.next_u64()).ok()?;
        let trainer = Trainer::new(model, self.threads);
        Some(Line { from: 0, trainer, steps: 0, since: 0, idle: 0 })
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
