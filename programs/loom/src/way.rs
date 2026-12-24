//! A way of looking, read along a text: a [`Method`]'s scan or a look's machine ([`look`]).
//! Either gives one sight before each byte, and what a device counts after a sight, and the
//! chances it then gives, are the same for both.

use look::{Code, State};

use crate::card::{Body, Card, LEAST};
use crate::method::{Counts, Method, Scan, bytes};

/// A card's way of looking, ready to read text.
pub enum Way<'a> {
    Method(&'a Method),
    Look(Code),
}

/// Where a way of looking is in a text: what it remembers of what it has read. It holds
/// nothing of the way or the text, so it can be kept beside a text that grows.
#[derive(Clone, Debug)]
pub struct Place(At);

#[derive(Clone, Debug)]
enum At {
    Scan(Scan),
    Machine(State, usize),
}

impl<'a> Way<'a> {
    /// The way `card` looks, if it is a method or a look (a network has none).
    pub fn of(card: &'a Card) -> Option<Way<'a>> {
        match &card.body {
            Body::Net(_) => None,
            Body::Method(m) => Some(Way::Method(m)),
            Body::Look(l) | Body::Lent(l, _) => Some(Way::Look(Code::new(l))),
        }
    }

    /// Whether it looks only at the text being read, not at all the text learned from.
    pub fn here(&self) -> bool {
        match self {
            Way::Method(m) => m.here,
            Way::Look(code) => code.here,
        }
    }

    /// The start of a text.
    pub fn start(&self) -> Place {
        match self {
            Way::Method(_) => Place(At::Scan(Scan::default())),
            Way::Look(_) => Place(At::Machine(State::default(), 0)),
        }
    }

    /// What is seen before the next byte of `text`, at `place` in it.
    pub fn sight(&self, place: &mut Place, text: &[u8]) -> u64 {
        match (self, &mut place.0) {
            (Way::Method(m), At::Scan(scan)) => scan.sight(text, m),
            (Way::Look(code), At::Machine(state, at)) => code.sight(state, text, *at),
            _ => 0,
        }
    }

    /// The next byte of `text` is read.
    pub fn step(&self, place: &mut Place, text: &[u8]) {
        match (self, &mut place.0) {
            (Way::Method(_), At::Scan(scan)) => scan.step(text),
            (Way::Look(code), At::Machine(state, at)) => {
                code.step(state, text, *at);
                *at += 1;
            }
            _ => {}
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
            let mut place = self.start();
            for &b in text {
                counts.add(self.sight(&mut place, text), b);
                self.step(&mut place, text);
            }
        }
        counts
    }

    /// What `counts` holds for the sights this way sees in `windows`, and for no other, each
    /// as it is there ([`Counts::copy`]): all that reading those windows by `counts` asks of
    /// them ([`Way::chances`], or a writer's rows), so it reads them alike. One that looks
    /// only `here` has none.
    pub fn seen(&self, counts: &Counts, windows: &[Vec<u32>]) -> Counts {
        let mut seen = Counts::default();
        if self.here() {
            return seen;
        }
        for w in windows {
            let text = bytes(w);
            let mut place = self.start();
            for _ in 0..text.len() {
                seen.copy(counts, self.sight(&mut place, &text));
                self.step(&mut place, &text);
            }
        }
        seen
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
            let mut place = self.start();
            let mut here = Counts::default();
            for (i, &b) in text.iter().enumerate() {
                let sight = self.sight(&mut place, &text);
                if i >= skip {
                    let p = base.next().unwrap_or(LEAST);
                    let seen = if self.here() { &here } else { counts };
                    out.push(seen.chance(sight, b, p).max(LEAST));
                }
                if self.here() {
                    here.add(sight, b);
                }
                self.step(&mut place, &text);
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
            let mut place = self.start();
            let mut here = Counts::default();
            for (i, &b) in text.iter().enumerate() {
                let sight = self.sight(&mut place, &text);
                if i >= skip {
                    let Some((base, row)) = rows.next() else { return out };
                    let seen = if self.here() { &here } else { counts };
                    seen.spread(sight, base, row);
                }
                if self.here() {
                    here.add(sight, b);
                }
                self.step(&mut place, &text);
            }
        }
        out
    }
}
