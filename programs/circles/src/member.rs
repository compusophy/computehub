//! A member of the colony: it searches by itself, hears of better finds, tells its own, and
//! decides alone what to work on. Nobody hands it anything.
//!
//! Its rule: work a line until it stalls (no gain for a while). A member whose own line fell
//! short of the best it knows then builds on that best; one that built on the best, or holds it,
//! starts a line of its own from nothing, of a size not done yet, the easiest as likely as all
//! the harder ones together. So at any time some explore and some build on what is known, most
//! press on where the colony stands and some run ahead; who does which is nobody's decision.

use crate::memory::{Memory, Step};
use crate::pack::Pack;
use crate::relax::Flat;
use crate::search::{Rng, Walk};

/// The fuel without a gain after which a line of `n` circles has stalled: a try costs about `n`
/// and there are about `n` places to try.
pub fn stall(n: usize) -> u64 {
    30_000 * (n * n) as u64
}

/// One member: what it knows, the rung it is on, its line there and whether that line builds on
/// the best known, how good the line was when last kept, and its finds not told yet.
#[derive(Clone, Debug)]
pub struct Member {
    pub memory: Memory,
    pub rung: usize,
    pub walk: Walk,
    pub follows: bool,
    rng: Rng,
    kept: f64,
    finds: Vec<Pack>,
}

impl Member {
    /// A member on `ladder`, all it will ever draw by chance set by `seed`.
    pub fn new(ladder: &'static [Step], seed: u64) -> Member {
        let mut rng = Rng(seed ^ 0x5eed);
        let (memory, follows) = (Memory::new(ladder), rng.draw() & 1 == 0);
        let rung = pick(&memory, &mut rng);
        let walk = Walk::new(ladder[rung].0, seed);
        Member { memory, rung, walk, follows, rng, kept: 0.0, finds: Vec::new() }
    }

    /// Works until `fuel` more is spent: what it found that beats all it knows, one a size.
    pub fn work(&mut self, fuel: u64) -> Vec<Pack> {
        let until = self.walk.fuel() + fuel;
        while self.walk.fuel() < until {
            self.walk.step();
            if self.walk.idle() > stall(self.walk.at.len()) {
                self.turn();
            }
        }
        self.keep();
        std::mem::take(&mut self.finds)
    }

    /// The line's best goes into the member's memory, a find to tell if it beats what is there.
    fn keep(&mut self) {
        if self.walk.top <= self.kept {
            return;
        }
        self.walk.polish();
        self.kept = self.walk.top;
        let Some(p) = self.walk.best.pack() else { return };
        if self.memory.hear("", &p) {
            self.finds.retain(|f| f.circles.len() != p.circles.len());
            self.finds.push(p);
        }
    }

    /// Its line stalled, or its rung is done: what next.
    fn turn(&mut self) {
        self.keep();
        let best = &self.memory.rungs[self.rung].best;
        let short = Flat::new(best).sum() > self.walk.top + 1e-9;
        if short && !self.follows && !self.memory.done(self.rung) {
            self.follows = true;
            self.walk.go(Flat::new(best));
        } else {
            self.follows = false;
            self.rung = pick(&self.memory, &mut self.rng);
            self.walk.afresh(self.memory.ladder[self.rung].0);
        }
        self.kept = 0.0;
    }

    /// Another's find: taken in if it beats what this member knows. One that builds on the best
    /// of that size goes on from it.
    pub fn hear(&mut self, p: &Pack) -> bool {
        if !self.memory.hear("", p) {
            return false;
        }
        if p.circles.len() == self.walk.at.len() {
            if self.memory.done(self.rung) {
                self.turn();
            } else if self.follows {
                self.walk.go(Flat::new(p));
                self.kept = self.walk.top;
            }
        }
        true
    }
}

/// A rung not done yet, the first as likely as all those after it, and so on up (any, once all
/// are done: the best known may yet be beaten).
fn pick(m: &Memory, rng: &mut Rng) -> usize {
    let open: Vec<usize> = (0..m.rungs.len()).filter(|i| !m.done(*i)).collect();
    let mut k = 0;
    while k + 1 < open.len() && rng.draw() & 1 == 0 {
        k += 1;
    }
    open.get(k).copied().unwrap_or_else(|| rng.below(m.rungs.len()))
}
