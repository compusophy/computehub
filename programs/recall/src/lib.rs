//! Recall: how a node of the loom remembers what it holds.
//!
//! A device's best gift to a colony is what only it holds: its own text, which no model was
//! trained on. Counts of a few bytes back, and the cards a node keeps, see only a little of it.
//! Recall sees all of it, at every length: every place of the text held is sorted by the text
//! before it, read backwards ([`index`]), so what followed any run of bytes, from one byte to
//! the longest that was ever seen before, is one stretch of that array, found by binary search.
//! Beside the runs it keeps a few small tables of what a run cannot see: the line's indent, the
//! call a word is in, the bytes above. Before each byte every sight gives a row, and the rows
//! are multiplied, each to a weight it learns as it reads ([`read`]).
//!
//! [`Held`] is all a node holds, indexed and counted once, with the weights learned by reading
//! some of it again ([`read::WARM`] bytes, each chunk as if never seen, with all else held). A
//! [`Recall`] is one reading of it: it gives the chance of each next byte, is told the byte, and
//! learns; what it reads is never added to what is held.
//!
//! Its rules are the weave's:
//!
//! - **Bytes only.** It sees the text it holds and the bytes it is told: no node, no file.
//! - **A fixed start.** Two [`Held`] of the same chunks in the same order are the same, and a
//!   [`Recall`] begins from the weights its [`Held`] learned: a reading is a function of the
//!   text held and the bytes read.
//! - **Never ahead.** It gives a byte's chances before it is told the byte.
//! - **Nothing stored.** No static, no clock, no chance.
//! - **The same bits everywhere.** IEEE's basic operations, a floor, and the weave's own
//!   logarithm and exponential ([`weave::fx`]), in loops of a fixed order: the same text gives
//!   the same chances in every browser and natively.
//!
//! Measured on 2026-12-28 beside a 7B model's recorded chances (the node of the page's seed,
//! twelve cards): as one more row of the node's weave, the two read held-out programs the model
//! was shown nothing of in 21.5% fewer bits than the model alone, where the weave before it gave
//! 17.8%; shown the seed's nearest pages, 4.0% where it gave 3.0%; this project's own notes,
//! the model shown others of them and the device holding the rest of the docs, 0.66% where it
//! gave 0.05%. The first two are read again by `served beside` over `evals/pair/`; every row
//! is in `docs/loom.md`.

#![forbid(unsafe_code)]

pub mod index;
pub mod read;
mod scan;
mod store;
#[cfg(test)]
mod tests;

use std::rc::Rc;

pub use read::{Ask, BYTES, Held, Told, tell};

/// One reading of what a node holds: the chance of each next byte, and what it learns.
#[derive(Clone, Debug)]
pub struct Recall {
    held: Rc<Held>,
    reader: read::Reader,
}

impl Recall {
    /// A reading of `held`, from the weights it learned.
    pub fn new(held: Rc<Held>) -> Recall {
        let reader = read::Reader::new(&held);
        Recall { held, reader }
    }

    /// The chance of each next byte, where the text stands: 256 that sum to one.
    pub fn chances(&mut self) -> &[f64; BYTES] {
        self.reader.chances(&self.held)
    }

    /// How long the longest run before this place is that it has seen a place after, in what it
    /// holds or in this text so far: how much of what was just read it knows byte for byte. A
    /// long one says it is reading a copy.
    pub fn longest(&mut self) -> usize {
        self.reader.chances(&self.held);
        self.reader.longest(&self.held)
    }

    /// What it would go on with, where the text stands: its likeliest byte and that byte's
    /// chance, again and again, for as long as the chance is `least` or more; `most` bytes at
    /// most, and to a line's end at most. It is what a person writing beside it is offered.
    /// Nothing is learned by it, and the reading stands where it stood.
    pub fn offer(&mut self, least: f64, most: usize) -> Vec<(u8, f64)> {
        let top = |chances: &[f64; BYTES]| {
            (0..BYTES).fold(0, |m, i| if chances[i] > chances[m] { i } else { m })
        };
        let mut out = Vec::new();
        // Most places it is not so sure: then nothing is copied to look ahead with.
        let chances = self.chances();
        if most == 0 || chances[top(chances)] < least {
            return out;
        }
        let mut ahead = self.clone();
        while out.len() < most {
            let chances = ahead.chances();
            let byte = top(chances);
            if chances[byte] < least {
                break;
            }
            out.push((byte as u8, chances[byte]));
            ahead.wrote(byte as u8);
            if byte == usize::from(b'\n') {
                break;
            }
        }
        out
    }

    /// The text about to be read is the `j`th of those its [`Held`] was told of
    /// ([`Held::beside`]): what the library said of it is counted with what is held, until the
    /// text ends.
    pub fn of(&mut self, j: usize) {
        self.reader.of = Some(j);
    }

    /// `byte` came, given: it learns from it, and the text goes on.
    pub fn came(&mut self, byte: u8) {
        self.reader.came(&self.held, byte, true);
    }

    /// `byte` came, drawn: the text goes on past it, and nothing is learned or counted of it (a
    /// reader that took what it wrote for what it saw would write it again and again).
    pub fn wrote(&mut self, byte: u8) {
        self.reader.came(&self.held, byte, false);
    }

    /// The text ended: the next begins, from the weights as they are.
    pub fn end(&mut self) {
        self.reader.end();
    }

    /// The text being read so far.
    pub fn text(&self) -> &[u8] {
        self.reader.text()
    }

    /// What it reads.
    pub fn held(&self) -> &Rc<Held> {
        &self.held
    }

    /// The bytes it takes beside what it holds, as it stands.
    pub fn bytes(&self) -> usize {
        self.reader.bytes()
    }
}
