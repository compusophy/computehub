//! A way of looking, read along a text: a [`Method`]'s scan or a look's machine ([`look`]).
//! Either gives one sight before each byte, and what a device counts after a sight, and the
//! chances it then gives, are the same for both.

use look::{Code, Machine};

use crate::card::{Body, Card, LEAST};
use crate::method::{Counts, Method, Scan, bytes};

/// A card's way of looking, ready to read text.
pub enum Way<'a> {
    Method(&'a Method),
    Look(Code),
}

/// A way of looking at one place in one text.
enum Reader<'a> {
    Scan(Scan<'a>, &'a Method),
    Machine(Machine<'a>, &'a [u8], usize),
}

impl Reader<'_> {
    /// What is seen before the next byte.
    fn sight(&mut self) -> u64 {
        match self {
            Reader::Scan(scan, method) => scan.sight(method),
            Reader::Machine(machine, text, at) => machine.sight(text, *at),
        }
    }

    /// The next byte is read.
    fn step(&mut self) {
        match self {
            Reader::Scan(scan, _) => scan.step(),
            Reader::Machine(machine, text, at) => {
                machine.step(text, *at);
                *at += 1;
            }
        }
    }
}

impl<'a> Way<'a> {
    /// The way `card` looks, if it is a method or a look (a network has none).
    pub fn of(card: &'a Card) -> Option<Way<'a>> {
        match &card.body {
            Body::Net(_) => None,
            Body::Method(m) => Some(Way::Method(m)),
            Body::Look(l) => Some(Way::Look(Code::new(l))),
        }
    }

    /// Whether it looks only at the text being read, not at all the text learned from.
    pub fn here(&self) -> bool {
        match self {
            Way::Method(m) => m.here,
            Way::Look(code) => code.here,
        }
    }

    fn reader<'t>(&'t self, text: &'t [u8]) -> Reader<'t> {
        match self {
            Way::Method(m) => Reader::Scan(Scan::new(text), m),
            Way::Look(code) => Reader::Machine(Machine::new(code), text, 0),
        }
    }

    /// Its counts over `texts`: what followed each sight in them. One that looks only `here`
    /// has none to make.
    pub fn count<'t>(&self, texts: impl Iterator<Item = &'t Vec<u8>>) -> Counts {
        let mut counts = Counts::default();
        if self.here() {
            return counts;
        }
        for text in texts {
            let mut reader = self.reader(text);
            for &b in text {
                counts.add(reader.sight(), b);
                reader.step();
            }
        }
        counts
    }

    /// The chance it gives each token of each window after its first, in turn: `base` is what
    /// the plain counts give each, `counts` its own over the text learned from (for one that
    /// looks only `here`, each window is counted as it is read).
    pub fn chances(&self, counts: &Counts, windows: &[Vec<u32>], base: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(base.len());
        let mut base = base.iter().copied();
        for w in windows {
            let text = bytes(w);
            // A window that begins with a byte, not the end token: that byte is only read.
            let skip = usize::from(w.first().is_some_and(|t| *t < 256));
            let mut reader = self.reader(&text);
            let mut here = Counts::default();
            for (i, &b) in text.iter().enumerate() {
                let sight = reader.sight();
                if i >= skip {
                    let p = base.next().unwrap_or(LEAST);
                    let seen = if self.here() { &here } else { counts };
                    out.push(seen.chance(sight, b, p).max(LEAST));
                }
                if self.here() {
                    here.add(sight, b);
                }
                reader.step();
            }
        }
        out
    }

    /// The chance it gives every token after each token of each window but its last, in turn,
    /// a row of `VOCAB` each: `base` is the plain counts' rows for the same places. What
    /// [`Way::chances`] says of the token that came is in its row.
    pub fn spreads(&self, counts: &Counts, windows: &[Vec<u32>], base: &[f32]) -> Vec<f32> {
        let v = crate::VOCAB;
        let mut out = vec![0.0; base.len()];
        let mut rows = base.chunks_exact(v).zip(out.chunks_exact_mut(v));
        for w in windows {
            let text = bytes(w);
            let skip = usize::from(w.first().is_some_and(|t| *t < 256));
            let mut reader = self.reader(&text);
            let mut here = Counts::default();
            for (i, &b) in text.iter().enumerate() {
                let sight = reader.sight();
                if i >= skip {
                    let Some((base, row)) = rows.next() else { return out };
                    let seen = if self.here() { &here } else { counts };
                    seen.spread(sight, base, row);
                }
                if self.here() {
                    here.add(sight, b);
                }
                reader.step();
            }
        }
        out
    }
}
