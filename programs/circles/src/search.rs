//! Ways to search: each takes a packing, changes it in one place or all over, lets the circles
//! there settle again ([`crate::relax`]), and says what the packing would score.

use crate::relax::{Flat, Plan, Relax};

/// A small generator of numbers (splitmix64): the same from the same seed on every device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rng(pub u64);

impl Rng {
    /// Any of 2^64, each as likely.
    pub fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Below `n` (0 for none).
    pub fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.draw()) * n as u128) >> 64) as usize
    }

    /// From 0 to 1.
    pub fn unit(&mut self) -> f64 {
        (self.draw() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A point within 1 of the origin.
    pub fn disc(&mut self) -> [f64; 2] {
        loop {
            let p = [self.unit() * 2.0 - 1.0, self.unit() * 2.0 - 1.0];
            if p[0] * p[0] + p[1] * p[1] <= 1.0 {
                return p;
            }
        }
    }
}

/// A way to search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Two circles that touch turn a quarter around each other.
    Flip,
    /// A circle leaves its place for one elsewhere.
    Hop,
    /// The circles of a small patch are thrown about.
    Shake,
    /// A patch turns as a whole.
    Turn,
}

pub const KINDS: [Kind; 4] = [Kind::Flip, Kind::Hop, Kind::Shake, Kind::Turn];

/// Settling: a patch roughly, enough to tell whether it may do; all the circles, near enough to
/// judge by; all to the last digits a float tells; and circles thrown in.
const ROUGH: Plan = Plan { stages: &[(20.0, 40), (100.0, 30), (1000.0, 30)], rounds: 0, steps: 0 };
const WHOLE: Plan = Plan { stages: &[(100.0, 40), (1000.0, 40)], rounds: 1, steps: 40 };
const FINE: Plan = Plan { stages: &[(300.0, 100)], rounds: 40, steps: 100 };
const FRESH: Plan =
    Plan { stages: &[(5.0, 200), (20.0, 200), (100.0, 200), (1000.0, 200)], rounds: 3, steps: 80 };

/// How far around a change circles move while a patch settles (in diameters, as all below).
const REACH: f64 = 2.6;
/// A patch that lacks more than this once settled is given up: the rest could not make it good.
const MARGIN: f64 = 0.15;
/// How far below where it stands a walk steps: it has to go down to get over a ridge.
const SLACK: f64 = 0.08;
/// This near its best a try is settled to the last digits before it is judged.
const NEAR: f64 = 0.01;
/// The most rounds of settling a find takes before it is told.
const POLISH: u32 = 5;

/// The fuel without a gain after which a walk goes back to its best, for `n` circles.
fn back(n: usize) -> u64 {
    8_000 * (n * n) as u64
}

/// `n` circles thrown in and settled.
pub fn fresh(n: usize, rng: &mut Rng, relax: &mut Relax) -> Flat {
    let side = (n as f64).sqrt();
    let mut col = |k: f64, at: f64| (0..n).map(|_| at + rng.unit() * k).collect::<Vec<f64>>();
    let mut f = Flat { side, x: col(side, 0.0), y: col(side, 0.0), r: vec![0.1; n] };
    relax.all(&f);
    relax.run(&mut f, &FRESH);
    relax.sure(&mut f);
    f
}

/// Changes `f` by `kind`: the points it was changed at, or `None` if there was nothing to do.
pub fn change(f: &mut Flat, kind: Kind, rng: &mut Rng, relax: &mut Relax) -> Option<Vec<[f64; 2]>> {
    let n = f.len();
    let i = rng.below(n);
    let at = |f: &Flat, i: usize| [f.x[i], f.y[i]];
    match kind {
        Kind::Flip => {
            let near: Vec<usize> = (0..n)
                .filter(|&j| {
                    let (dx, dy, s) = (f.x[i] - f.x[j], f.y[i] - f.y[j], f.r[i] + f.r[j] + 0.1);
                    j != i && dx * dx + dy * dy < s * s
                })
                .collect();
            relax.fuel += n as u64 / 2;
            let j = *near.get(rng.below(near.len()))?;
            let mid = [(f.x[i] + f.x[j]) / 2.0, (f.y[i] + f.y[j]) / 2.0];
            let (hx, hy) = ((f.x[i] - f.x[j]) / 2.0, (f.y[i] - f.y[j]) / 2.0);
            (f.x[i], f.y[i]) = (mid[0] - hy * 0.8, mid[1] + hx * 0.8);
            (f.x[j], f.y[j]) = (mid[0] + hy * 0.8, mid[1] - hx * 0.8);
            f.r[i] *= 0.8;
            f.r[j] *= 0.8;
            Some(vec![mid])
        }
        Kind::Hop => {
            let from = at(f, i);
            let to = [rng.unit() * f.side, rng.unit() * f.side];
            (f.x[i], f.y[i], f.r[i]) = (to[0], to[1], 0.1);
            Some(vec![from, to])
        }
        Kind::Shake => {
            let c = at(f, i);
            let reach = 0.8 + rng.unit() * 1.2;
            let far = 0.3 + rng.unit() * 0.5;
            for j in 0..n {
                let (dx, dy) = (f.x[j] - c[0], f.y[j] - c[1]);
                if dx * dx + dy * dy <= reach * reach {
                    let p = rng.disc();
                    f.x[j] = (f.x[j] + p[0] * far).clamp(0.05, f.side - 0.05);
                    f.y[j] = (f.y[j] + p[1] * far).clamp(0.05, f.side - 0.05);
                    f.r[j] *= 0.8;
                }
            }
            Some(vec![c])
        }
        Kind::Turn => {
            let c = [rng.unit() * f.side, rng.unit() * f.side];
            let reach = 1.2 + rng.unit() * 1.5;
            // A direction, as its cosine and sine.
            let p = rng.disc();
            let d = (p[0] * p[0] + p[1] * p[1]).sqrt().max(1e-3);
            let (cos, sin) = (p[0] / d, p[1] / d);
            for j in 0..n {
                let (dx, dy) = (f.x[j] - c[0], f.y[j] - c[1]);
                if dx * dx + dy * dy <= reach * reach {
                    f.x[j] = (c[0] + dx * cos - dy * sin).clamp(0.05, f.side - 0.05);
                    f.y[j] = (c[1] + dx * sin + dy * cos).clamp(0.05, f.side - 0.05);
                    f.r[j] *= 0.9;
                }
            }
            Some(vec![c])
        }
    }
}

/// A walk: where it stands, the best it has seen, and its fuel at its last gain.
#[derive(Clone, Debug)]
pub struct Walk {
    pub at: Flat,
    pub sum: f64,
    pub best: Flat,
    pub top: f64,
    relax: Relax,
    rng: Rng,
    since: u64,
    home: u64,
    pub tries: u64,
}

impl Walk {
    pub fn new(n: usize, seed: u64) -> Walk {
        let (mut rng, mut relax) = (Rng(seed), Relax::default());
        let at = fresh(n, &mut rng, &mut relax);
        let sum = at.sum();
        let (best, top) = (at.clone(), sum);
        Walk { at, sum, best, top, relax, rng, since: 0, home: 0, tries: 0 }
    }

    /// The pairs of circles weighed so far.
    pub fn fuel(&self) -> u64 {
        self.relax.fuel
    }

    /// The fuel since the last gain.
    pub fn idle(&self) -> u64 {
        self.relax.fuel - self.since
    }

    /// Walks on from `f`, its best from now.
    pub fn go(&mut self, f: Flat) {
        self.sum = f.sum();
        (self.best, self.top) = (f.clone(), self.sum);
        self.at = f;
        (self.since, self.home) = (self.relax.fuel, self.relax.fuel);
    }

    /// Walks on from `n` circles thrown in anew.
    pub fn afresh(&mut self, n: usize) {
        let f = fresh(n, &mut self.rng, &mut self.relax);
        self.go(f);
    }

    /// Its best settled to the last digit a float tells.
    pub fn polish(&mut self) {
        for _ in 0..POLISH {
            let mut f = self.best.clone();
            self.relax.all(&f);
            self.relax.run(&mut f, &FINE);
            self.relax.sure(&mut f);
            let gain = f.sum() - self.top;
            if gain > 0.0 {
                (self.best, self.top) = (f, self.top + gain);
            }
            if gain < 1e-11 {
                return;
            }
        }
    }

    /// One try, taken if it scores no less than `SLACK` below where the walk stands.
    pub fn step(&mut self) {
        if self.relax.fuel - self.home > back(self.at.len()) {
            (self.at, self.sum) = (self.best.clone(), self.top);
            self.home = self.relax.fuel;
        }
        self.tries += 1;
        let kind = KINDS[self.rng.below(KINDS.len())];
        let mut f = self.at.clone();
        let Some(at) = change(&mut f, kind, &mut self.rng, &mut self.relax) else { return };
        self.relax.near(&f, &at, REACH);
        self.relax.run(&mut f, &ROUGH);
        self.relax.settle(&mut f);
        if f.sum() < self.sum - SLACK - MARGIN {
            return;
        }
        self.relax.all(&f);
        self.relax.run(&mut f, &WHOLE);
        let mut fine = f.clone();
        self.relax.settle(&mut f);
        if f.sum() <= self.sum - SLACK {
            return;
        }
        self.relax.sure(&mut f);
        let mut sum = f.sum();
        if sum > self.top - NEAR && !self.same(&f) {
            self.relax.run(&mut fine, &FINE);
            self.relax.sure(&mut fine);
            if fine.sum() > sum {
                (sum, f) = (fine.sum(), fine);
            }
        }
        if sum <= self.sum - SLACK {
            return;
        }
        (self.at, self.sum) = (f, sum);
        if sum > self.top + 1e-7 {
            (self.best, self.top) = (self.at.clone(), sum);
            (self.since, self.home) = (self.relax.fuel, self.relax.fuel);
        }
    }

    /// Whether `f` is the best packing again, as far as it is settled: each circle where one is.
    fn same(&mut self, f: &Flat) -> bool {
        let b = &self.best;
        self.relax.fuel += (f.len() * f.len()) as u64 / 8;
        (0..f.len()).all(|i| {
            (0..b.len()).any(|j| {
                let (dx, dy, dr) = (f.x[i] - b.x[j], f.y[i] - b.y[j], f.r[i] - b.r[j]);
                dx.abs() < 0.03 && dy.abs() < 0.03 && dr.abs() < 0.03
            })
        })
    }
}
