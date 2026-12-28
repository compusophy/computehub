//! The loom writing. A node reads a text by giving each byte that came a chance; here it gives
//! every byte that could come next a chance, by the same counts, the same cards and the same
//! weave, and a text is written by drawing from them, a byte at a time. What it writes is what
//! it has learned to expect: nothing here knows more than the reading does, and the bits a
//! writer spends on a text it is given are the bits the node's weave spends reading it.
//!
//! A byte given teaches the weave, as in a reading; a byte drawn teaches it nothing (only its
//! sum row's share moves, as for any byte): a writer that learned from what it expects would
//! only expect it more, and write it over and over. The cards' plain mix, which the node keeps
//! them by, is beside it ([`Writer::mixed`]).
//!
//! A writer's rows are the node's counts' and then each card's it keeps, in their names'
//! order ([`Node::order`]), and last its recall's, which only the weave reads. A judging writer
//! (`Node::judging`) reads a text the node judges by with the rows its figure is read by
//! ([`Node::reading`]): its ways of looking by the counts no gift is in, its networks a context
//! block at a time.

use recall::Recall;
use tiny::{Acts, EOS, Model, Rng};
use weave::{Rows, Weave};

use crate::card::{Body, LEAST};
use crate::counts::Counts;
use crate::node::{Node, Reading};
use crate::way::{Place, Way};
use crate::{VOCAB, mix};

/// The most bytes a writer draws again in the place of one refused.
pub const REFUSALS: usize = 24;

/// The least chance the cards' plain mix gives a byte for a writer to draw it. The weave
/// hedges where a text surprises it (after `))) so it goes ` it gave the bytes past 127 a
/// fifth of its chances, where the mix gave them 0.002%), and would else write bytes that
/// no card expects and no text holds.
pub const EXPECTED: f32 = 1e-5;

/// A card the node keeps, where the text being written stands: a network, its working room,
/// and where the block its last forward pass read begins (a judging writer's, which reads a
/// text it knows a context at a time); or a way of looking.
enum Pen<'a> {
    Net(&'a Model, Box<Acts>, Option<usize>),
    Way(Box<Looking<'a>>),
}

/// A way of looking where the text being written stands: its place in the text, what it has
/// counted of this text so far, and its counts over the text the node learns from.
struct Looking<'a> {
    way: Way<'a>,
    place: Place,
    here: Counts,
    tape: &'a Counts,
}

/// A text being written (or read) by a node's weave, a byte at a time.
pub struct Writer<'a> {
    node: &'a Node,
    /// The text so far, and as a card reads it: after an end token.
    text: Vec<u8>,
    tokens: Vec<u32>,
    pens: Vec<Pen<'a>>,
    /// The mix's weights, as [`mix`] moves them: the node's counts first, then each card.
    weights: Vec<f64>,
    /// Each one's chance for every next token, a row of [`VOCAB`] each (the counts, each card,
    /// the recall), and what each way of looking saw, for the place the text stands at (none:
    /// not worked out yet).
    rows: Vec<f32>,
    sights: Vec<u64>,
    fresh: bool,
    /// The node's weave, as it reads the text; and whether it was given this place's rows.
    weave: Weave,
    woven: bool,
    /// The node's recall, as it reads the text.
    recall: Recall,
    /// The text a judging writer reads, known whole.
    given: Option<&'a [u32]>,
}

/// A way of looking at the start of a text, by the counts `tape`.
fn looking<'a>(way: Way<'a>, tape: &'a Counts) -> Pen<'a> {
    let (place, here) = (way.start(), Counts::default());
    Pen::Way(Box::new(Looking { way, place, here, tape }))
}

impl Node {
    /// Every card this node keeps as a pen, in their names' order: a judging writer's ways of
    /// looking read the counts no gift is in, a live writer's all the counts.
    fn pens(&self, judging: bool) -> Vec<Pen<'_>> {
        let pen = |i: usize| {
            let k = &self.kept[i];
            let tape = if judging { &k.seen } else { &k.counts };
            match &k.card.body {
                Body::Net(model) => Pen::Net(model, Box::new(Acts::new(&model.cfg)), None),
                Body::Method(m) => looking(Way::Method(m), tape),
                Body::Look(l) | Body::Lent(l, _) => looking(Way::Look(look::Code::new(l)), tape),
            }
        };
        self.order().into_iter().map(pen).collect()
    }

    /// A live writer at the start of a text, reading and writing by `weave` and `recall` (the
    /// node settled).
    pub(crate) fn live(&self, weave: Weave, recall: Recall) -> Writer<'_> {
        Writer::new(self, self.pens(false), weave, recall, None)
    }

    /// A judging writer: one that reads `window` (a text this node judges by: an end token,
    /// then its bytes) with the rows its figure is read by ([`Node::reading`]), its recall going
    /// on from `recall`. It moves no weights of the mix: it is stepped along the text
    /// ([`Writer::step`]) and asked for its rows.
    pub(crate) fn judging<'a>(&'a self, window: &'a [u32], recall: Recall) -> Writer<'a> {
        Writer::new(self, self.pens(true), Weave::new(0), recall, Some(window))
    }

    /// A writer of this node's weave, at the start of a text, the weave and the recall at their
    /// fixed starts.
    pub fn writer(&mut self) -> Writer<'_> {
        self.settle();
        let recall = Recall::new(self.held());
        self.live(Weave::new(self.rows()), recall)
    }

    /// A writer whose weave begins where `reading` ended, if that was this node's reading of
    /// what it holds now (the same [`Node::key`]: not another node's, though it keep the same
    /// cards, nor one made before this node learned, kept, let go or was given anything);
    /// else at its fixed start, as [`Node::writer`]'s. Its recall goes on likewise from where
    /// that reading left it, if this node made it last.
    pub fn writer_from(&mut self, reading: &Reading) -> Writer<'_> {
        self.settle();
        let weave = match reading.key == self.key() {
            true => Weave::from(&reading.learned),
            false => Weave::new(self.rows()),
        };
        let recall = match self.recall_after(reading) {
            Some(recall) => recall,
            None => Recall::new(self.held()),
        };
        self.live(weave, recall)
    }
}

impl<'a> Writer<'a> {
    fn new(
        node: &'a Node,
        pens: Vec<Pen<'a>>,
        weave: Weave,
        recall: Recall,
        given: Option<&'a [u32]>,
    ) -> Self {
        let n = pens.len() + 1;
        Writer {
            node,
            text: Vec::new(),
            tokens: vec![EOS],
            sights: vec![0; pens.len()],
            pens,
            weights: vec![1.0 / n as f64; n],
            rows: vec![0.0; (n + 1) * VOCAB],
            fresh: false,
            weave,
            woven: false,
            recall,
            given,
        }
    }

    /// The text so far.
    pub fn text(&self) -> &[u8] {
        &self.text
    }

    /// Works out every card's chances for the next token, where the text stands.
    fn look(&mut self) {
        if self.fresh {
            return;
        }
        let (rest, recall) = self.rows.split_at_mut(self.pens.len() * VOCAB + VOCAB);
        let p = self.recall.chances();
        recall.iter_mut().zip(p).for_each(|(o, p)| *o = (*p as f32).max(LEAST));
        recall[VOCAB - 1] = LEAST;
        let (base, rest) = rest.split_at_mut(VOCAB);
        self.node.counts.spread(&self.tokens, base);
        base.iter_mut().for_each(|p| *p = p.max(LEAST));
        let pens = self.pens.iter_mut().zip(rest.chunks_exact_mut(VOCAB));
        for ((pen, row), sight) in pens.zip(&mut self.sights) {
            match pen {
                Pen::Net(model, acts, block) => {
                    // As a card reads a long text: a context at a time. A text known whole
                    // is read a block at once, as the card's chances on it are made; else
                    // the block so far, again at every token.
                    let (n, ctx) = (self.tokens.len(), model.cfg.ctx.max(1));
                    let from = (n - 1) / ctx * ctx;
                    match self.given {
                        Some(text) if *block != Some(from) => {
                            let end = (from + ctx).min(text.len().saturating_sub(1)).max(from);
                            model.forward(acts, text.get(from..end).unwrap_or(&[]), None);
                            *block = Some(from);
                        }
                        Some(_) => {}
                        None => _ = model.forward(acts, &self.tokens[from..], None),
                    }
                    let at = (n - 1 - from) * VOCAB;
                    match acts.probs().get(at..at + VOCAB) {
                        Some(probs) => row.copy_from_slice(probs),
                        None => row.fill(LEAST),
                    }
                }
                Pen::Way(l) => {
                    *sight = l.way.sight(&mut l.place, &self.text);
                    let seen = if l.way.here() { &l.here } else { l.tape };
                    seen.spread(*sight, base, row);
                }
            }
            row.iter_mut().for_each(|p| *p = if p.is_finite() { p.max(LEAST) } else { LEAST });
        }
        self.fresh = true;
    }

    /// The chance each one gives every next token, where the text stands: the node's counts
    /// first, then each card it keeps in their names' order, then its recall, a row of [`VOCAB`]
    /// each (the 256 bytes, then the end of the text, which the recall gives none). What the
    /// weave is made of, and but the last the mix, and what `lab`'s `strong` joins by other
    /// rules.
    pub fn each(&mut self) -> &[f32] {
        self.look();
        &self.rows
    }

    /// The chance the weave gives every next token, where the text stands: the 256 bytes, then
    /// the end of the text, which it gives none. What a text is drawn from.
    pub fn spread(&mut self) -> Vec<f32> {
        self.look();
        let q = self.weave.chances(Rows::dense(&self.rows));
        self.woven = true;
        let mut out = vec![0.0f32; VOCAB];
        out.iter_mut().zip(q).for_each(|(o, q)| *o = *q as f32);
        out
    }

    /// The chance the cards' plain mix gives every next token, where the text stands: the 256
    /// bytes, then the end of the text. What the node keeps cards by.
    pub fn mixed(&mut self) -> Vec<f32> {
        self.look();
        let mut out = vec![0.0f32; VOCAB];
        for (w, row) in self.weights.iter().zip(self.rows.chunks_exact(VOCAB)) {
            out.iter_mut().zip(row).for_each(|(o, p)| *o += (*w * f64::from(*p)) as f32);
        }
        out
    }

    /// `byte` is the next byte, given: the bits the weave spent on it, which it learns from.
    /// The mix's weights move by the chance each card gave it, as when the node reads.
    pub fn push(&mut self, byte: u8) -> f64 {
        self.read(byte).0
    }

    /// `byte` is the next byte, given: the bits the weave spent on it, which learns from it,
    /// and the bits the mix spent, whose weights move.
    pub fn read(&mut self, byte: u8) -> (f64, f64) {
        self.weave_here();
        let woven = self.weave.came(byte);
        let mixed = self.mix(byte);
        self.step(byte);
        (woven, mixed)
    }

    /// `byte` is the next byte, drawn: the bits the weave spent on it, which it learns nothing
    /// from but its sum row's share. The mix's weights move.
    pub fn write(&mut self, byte: u8) -> f64 {
        self.weave_here();
        let bits = self.weave.wrote(byte);
        self.mix(byte);
        self.go(byte, false);
        bits
    }

    /// The weave given this place's rows, once.
    fn weave_here(&mut self) {
        self.look();
        if !self.woven {
            self.weave.chances(Rows::dense(&self.rows));
            self.woven = true;
        }
    }

    /// The bits the mix spends on `byte`, here: every card's weight moves by the chance it
    /// gave it.
    fn mix(&mut self, byte: u8) -> f64 {
        self.look();
        let n = self.weights.len();
        let gave = |i: usize| f64::from(self.rows[i * VOCAB + usize::from(byte)]);
        let all: f64 = (0..n).map(|i| self.weights[i] * gave(i)).sum::<f64>().max(1e-300);
        let moved: Vec<f64> = (0..n)
            .map(|i| (1.0 - mix::SHARE) * self.weights[i] * gave(i) / all + mix::SHARE / n as f64)
            .collect();
        self.weights = moved;
        -all.log2()
    }

    /// `byte` is the next byte, given: the text, every way of looking and the recall go on past
    /// it, the recall learning from it, and nothing else moves (a judging writer is stepped so).
    pub(crate) fn step(&mut self, byte: u8) {
        self.go(byte, true);
    }

    /// `byte` is the next byte: the text, every way of looking and the recall go on past it, the
    /// recall learning from it if it was `given`.
    fn go(&mut self, byte: u8, given: bool) {
        self.look();
        if given {
            self.recall.came(byte)
        } else {
            self.recall.wrote(byte)
        }
        self.text.push(byte);
        self.tokens.push(u32::from(byte));
        for (pen, sight) in self.pens.iter_mut().zip(&self.sights) {
            if let Pen::Way(l) = pen {
                if l.way.here() {
                    l.here.add(*sight, byte);
                }
                l.way.step(&mut l.place, &self.text);
            }
        }
        (self.fresh, self.woven) = (false, false);
    }

    /// The text ended: the weave and the recall as they stand, for the next text to go on from.
    pub(crate) fn into_parts(mut self) -> (Weave, Recall) {
        self.weave.end();
        self.recall.end();
        (self.weave, self.recall)
    }

    /// The weave as it stands.
    #[cfg(test)]
    pub(crate) fn weave(&self) -> &Weave {
        &self.weave
    }

    /// The next byte, drawn from the weave's chances and written: the likeliest at `heat` 0,
    /// else by chance, each byte's chance raised to 1 / `heat` (under 1: surer; over 1:
    /// wilder). It teaches the weave nothing.
    pub fn draw(&mut self, heat: f32, rng: &mut Rng) -> u8 {
        self.draw_where(heat, rng, &mut |_, _| true).unwrap_or(0)
    }

    /// [`Writer::draw`], among the bytes `allowed` lets follow the text so far: a byte it
    /// refuses is drawn again without it, [`REFUSALS`] times; then every byte left is judged
    /// and the likeliest it allows is written. None, and nothing written, if it allows none:
    /// a dead end. Only a byte the cards' plain mix gives at least [`EXPECTED`] (or, where it
    /// gives none that much, its likeliest) is drawn; the others are judged last, where
    /// `allowed` lets none of those follow.
    pub fn draw_where(
        &mut self,
        heat: f32,
        rng: &mut Rng,
        allowed: &mut dyn FnMut(&[u8], u8) -> bool,
    ) -> Option<u8> {
        let (spread, mixed) = (self.spread(), self.mixed());
        let least = mixed[..256].iter().fold(0.0f32, |a, b| a.max(*b)).min(EXPECTED);
        let expected = |b: usize| mixed[b] >= least;
        let sharpen = |p: &f32| match heat <= 0.0 {
            true => f64::from(*p),
            false => f64::from(*p).powf(1.0 / f64::from(heat)),
        };
        let weighed: Vec<f64> = spread[..256].iter().map(sharpen).collect();
        let mut left: Vec<f64> =
            (0..256).map(|b| if expected(b) { weighed[b] } else { 0.0 }).collect();
        for _ in 0..REFUSALS {
            let all: f64 = left.iter().sum();
            if all <= 0.0 {
                break;
            }
            let most = (0..256).max_by(|&a, &b| left[a].total_cmp(&left[b])).unwrap_or(0);
            let mut at = if heat <= 0.0 { 0.0 } else { rng.unit() * all };
            let pick = left.iter().position(|p| {
                at -= p;
                at < 0.0
            });
            let byte = if heat <= 0.0 { most } else { pick.unwrap_or(most) } as u8;
            if allowed(&self.text, byte) {
                self.write(byte);
                return Some(byte);
            }
            left[usize::from(byte)] = 0.0;
        }
        // Every byte left is judged, the likeliest first; then those no card expects.
        let mut rest: Vec<usize> = (0..256).filter(|b| left[*b] > 0.0).collect();
        rest.sort_by(|a, b| left[*b].total_cmp(&left[*a]));
        let mut unexpected: Vec<usize> =
            (0..256).filter(|b| !expected(*b) && weighed[*b] > 0.0).collect();
        unexpected.sort_by(|a, b| weighed[*b].total_cmp(&weighed[*a]));
        let mut judged = rest.into_iter().chain(unexpected);
        let byte = judged.find(|b| allowed(&self.text, *b as u8))? as u8;
        self.write(byte);
        Some(byte)
    }
}
