//! The tape: the text the loom reads, in chunks named by their hash. What a chunk is for
//! follows from its name alone, so every node agrees with no one to say: most are learned from,
//! one in eight is only judged on (cards are kept or refused by it) and one in eight only
//! tested on (never used to choose anything: what a run reports).

use std::collections::BTreeMap;

use tiny::EOS;

/// The most bytes of a chunk: a longer text is cut.
pub const CHUNK: usize = 4096;

/// What a chunk is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Learn,
    Judge,
    Test,
}

/// A chunk's name: the first 8 bytes of its SHA-256.
pub fn name(chunk: &[u8]) -> u64 {
    let h = sha::sha256(chunk);
    u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]])
}

/// What the chunk named `name` is for.
pub fn role(name: u64) -> Use {
    match name % 8 {
        0 => Use::Judge,
        1 => Use::Test,
        _ => Use::Learn,
    }
}

/// The chunks a node holds, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tape {
    pub chunks: BTreeMap<u64, Vec<u8>>,
}

impl Tape {
    /// Takes in `text`, cut into chunks: the names of those that are new here.
    pub fn add(&mut self, text: &[u8]) -> Vec<u64> {
        let mut new = Vec::new();
        for chunk in text.chunks(CHUNK) {
            let n = name(chunk);
            if self.chunks.insert(n, chunk.to_vec()).is_none() {
                new.push(n);
            }
        }
        new
    }

    /// The chunks for `what`, by name.
    pub fn of(&self, what: Use) -> impl Iterator<Item = (&u64, &Vec<u8>)> {
        self.chunks.iter().filter(move |c| role(*c.0) == what)
    }

    /// Up to `most` windows of the chunks for `what`, in their names' order: each chunk after an
    /// end token, cut every `ctx` tokens, a window holding one more so each token is predicted
    /// once.
    pub fn windows(&self, what: Use, ctx: usize, most: usize) -> Vec<Vec<u32>> {
        let mut out = Vec::new();
        for (_, chunk) in self.of(what) {
            let seq = tokens(chunk);
            let mut at = 0;
            while at + 1 < seq.len() && out.len() < most {
                out.push(seq[at..(at + ctx + 1).min(seq.len())].to_vec());
                at += ctx;
            }
        }
        out
    }
}

impl Tape {
    /// The chunks for `what`, whole, in their names' order, each as a card reads it, until
    /// they hold `bytes`.
    pub fn texts(&self, what: Use, bytes: usize) -> Vec<Vec<u32>> {
        let (mut out, mut held) = (Vec::new(), 0);
        for (_, chunk) in self.of(what) {
            if held >= bytes {
                break;
            }
            held += chunk.len();
            out.push(tokens(chunk));
        }
        out
    }
}

/// A chunk as a card reads it: an end token, then its bytes.
pub fn tokens(chunk: &[u8]) -> Vec<u32> {
    std::iter::once(EOS).chain(chunk.iter().map(|&b| u32::from(b))).collect()
}
