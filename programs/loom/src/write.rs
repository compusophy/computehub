//! The loom writing. A node reads a text by giving each byte that came a chance; here it gives
//! every byte that could come next a chance, by the same counts, the same cards and the same
//! mix, and a text is written by drawing from them, a byte at a time. What it writes is what
//! it has learned to expect: nothing here knows more than the reading does, and the bits a
//! writer spends on a text it is given are the bits the node's mix spends reading it.

use tiny::{Acts, EOS, Model, Rng};

use crate::card::{Body, LEAST};
use crate::counts::Counts;
use crate::node::Node;
use crate::way::{Place, Way};
use crate::{VOCAB, mix};

/// The most bytes a writer draws again in the place of one refused.
pub const REFUSALS: usize = 24;

/// A card the node keeps, where the text being written stands: a network and its working
/// room, or a way of looking.
enum Pen<'a> {
    Net(&'a Model, Box<Acts>),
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

/// A text being written (or read) by a node's mix, a byte at a time.
pub struct Writer<'a> {
    node: &'a Node,
    /// The text so far, and as a card reads it: after an end token.
    text: Vec<u8>,
    tokens: Vec<u32>,
    pens: Vec<Pen<'a>>,
    /// The mix's weights, as [`mix`] moves them: the node's counts first, then each card.
    weights: Vec<f64>,
    /// Each one's chance for every next token, a row of [`VOCAB`] each, and what each way of
    /// looking saw, for the place the text stands at (none: not worked out yet).
    rows: Vec<f32>,
    sights: Vec<u64>,
    fresh: bool,
}

impl Node {
    /// A writer of this node's mix, at the start of a text.
    pub fn writer(&mut self) -> Writer<'_> {
        self.settle();
        let node = &*self;
        let pens: Vec<Pen> = node
            .kept
            .iter()
            .filter_map(|k| match (&k.card.body, Way::of(&k.card)) {
                (Body::Net(model), _) => Some(Pen::Net(model, Box::new(Acts::new(&model.cfg)))),
                (_, Some(way)) => {
                    let (place, here) = (way.start(), Counts::default());
                    Some(Pen::Way(Box::new(Looking { way, place, here, tape: &k.counts })))
                }
                _ => None,
            })
            .collect();
        let n = pens.len() + 1;
        Writer {
            node,
            text: Vec::new(),
            tokens: vec![EOS],
            sights: vec![0; pens.len()],
            pens,
            weights: vec![1.0 / n as f64; n],
            rows: vec![0.0; n * VOCAB],
            fresh: false,
        }
    }
}

impl Writer<'_> {
    /// The text so far.
    pub fn text(&self) -> &[u8] {
        &self.text
    }

    /// Works out every card's chances for the next token, where the text stands.
    fn look(&mut self) {
        if self.fresh {
            return;
        }
        let (base, rest) = self.rows.split_at_mut(VOCAB);
        self.node.counts.spread(&self.tokens, base);
        base.iter_mut().for_each(|p| *p = p.max(LEAST));
        let pens = self.pens.iter_mut().zip(rest.chunks_exact_mut(VOCAB));
        for ((pen, row), sight) in pens.zip(&mut self.sights) {
            match pen {
                Pen::Net(model, acts) => {
                    // As a card reads a long text: a context at a time.
                    let (n, ctx) = (self.tokens.len(), model.cfg.ctx.max(1));
                    let from = (n - 1) / ctx * ctx;
                    model.forward(acts, &self.tokens[from..], None);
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
    /// first, then each card it keeps, a row of [`VOCAB`] each (the 256 bytes, then the end of
    /// the text). What the mix is made of, for joining them by another rule.
    pub fn each(&mut self) -> &[f32] {
        self.look();
        &self.rows
    }

    /// The chance the mix gives every next token, where the text stands: the 256 bytes, then
    /// the end of the text.
    pub fn spread(&mut self) -> Vec<f32> {
        self.look();
        let mut out = vec![0.0f32; VOCAB];
        for (w, row) in self.weights.iter().zip(self.rows.chunks_exact(VOCAB)) {
            out.iter_mut().zip(row).for_each(|(o, p)| *o += (*w * f64::from(*p)) as f32);
        }
        out
    }

    /// `byte` is the next byte, written or given: the bits the mix spent on it. Every card's
    /// weight moves by the chance it gave it, as when the node reads.
    pub fn push(&mut self, byte: u8) -> f64 {
        self.look();
        let n = self.weights.len();
        let gave = |i: usize| f64::from(self.rows[i * VOCAB + usize::from(byte)]);
        let all: f64 = (0..n).map(|i| self.weights[i] * gave(i)).sum::<f64>().max(1e-300);
        let moved: Vec<f64> = (0..n)
            .map(|i| (1.0 - mix::SHARE) * self.weights[i] * gave(i) / all + mix::SHARE / n as f64)
            .collect();
        self.weights = moved;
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
        self.fresh = false;
        -all.log2()
    }

    /// The next byte, drawn and written: the likeliest at `heat` 0, else by chance, each
    /// byte's chance raised to 1 / `heat` (under 1: surer; over 1: wilder).
    pub fn draw(&mut self, heat: f32, rng: &mut Rng) -> u8 {
        self.draw_where(heat, rng, &mut |_, _| true).unwrap_or(0)
    }

    /// [`Writer::draw`], among the bytes `allowed` lets follow the text so far: a byte it
    /// refuses is drawn again without it, [`REFUSALS`] times; then every byte left is judged
    /// and the likeliest it allows is written. None, and nothing written, if it allows none:
    /// a dead end.
    pub fn draw_where(
        &mut self,
        heat: f32,
        rng: &mut Rng,
        allowed: &mut dyn FnMut(&[u8], u8) -> bool,
    ) -> Option<u8> {
        let spread = self.spread();
        let sharpen = |p: &f32| match heat <= 0.0 {
            true => f64::from(*p),
            false => f64::from(*p).powf(1.0 / f64::from(heat)),
        };
        let mut left: Vec<f64> = spread[..256].iter().map(sharpen).collect();
        for _ in 0..REFUSALS {
            let all: f64 = left.iter().sum();
            if all <= 0.0 {
                return None;
            }
            let most = (0..256).max_by(|&a, &b| left[a].total_cmp(&left[b])).unwrap_or(0);
            let mut at = if heat <= 0.0 { 0.0 } else { rng.unit() * all };
            let pick = left.iter().position(|p| {
                at -= p;
                at < 0.0
            });
            let byte = if heat <= 0.0 { most } else { pick.unwrap_or(most) } as u8;
            if allowed(&self.text, byte) {
                self.push(byte);
                return Some(byte);
            }
            left[usize::from(byte)] = 0.0;
        }
        // Every byte left is judged, the likeliest first.
        let mut rest: Vec<usize> = (0..256).filter(|b| left[*b] > 0.0).collect();
        rest.sort_by(|a, b| left[*b].total_cmp(&left[*a]));
        let byte = rest.into_iter().find(|b| allowed(&self.text, *b as u8))? as u8;
        self.push(byte);
        Some(byte)
    }
}
