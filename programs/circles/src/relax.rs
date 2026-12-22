//! The optimiser: circles pushed to grow until they press on each other and the walls, all at
//! once, some of them held still. In `f64`, scaled so that a circle's diameter is about 1 (the
//! square's side is the root of the count); only `+ - * /` and `sqrt`, so a run is the same on
//! every device. What it finds becomes whole numbers ([`Flat::pack`]) and is checked as such.
//!
//! It climbs the sum of the radii less a price on overlap (an augmented Lagrangian: each contact
//! keeps the force it carries, so the overlap goes to nothing without the price going to
//! infinity), by gradient steps with momentum.

use crate::pack::{Circle, MOST, Pack, SIDE};

/// Circles as the optimiser holds them, the square `side` wide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flat {
    pub side: f64,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub r: Vec<f64>,
}

impl Flat {
    /// `p` as floats.
    pub fn new(p: &Pack) -> Flat {
        let side = (p.circles.len() as f64).sqrt();
        let k = side / SIDE as f64;
        let col = |i: usize| p.circles.iter().map(|c| c[i] as f64 * k).collect();
        Flat { side, x: col(0), y: col(1), r: col(2) }
    }

    pub fn len(&self) -> usize {
        self.x.len()
    }

    pub fn is_empty(&self) -> bool {
        self.x.is_empty()
    }

    /// The sum of the radii.
    pub fn sum(&self) -> f64 {
        self.r.iter().sum()
    }

    /// As whole numbers, each radius cut to fit exactly; `None` if a circle has no room.
    pub fn pack(&self) -> Option<Pack> {
        let k = SIDE as f64 / self.side;
        let unit = |v: f64| ((v * k) as i64).clamp(0, SIDE);
        let n = self.len();
        let mut c: Vec<Circle> =
            (0..n).map(|i| [unit(self.x[i]), unit(self.y[i]), unit(self.r[i])]).collect();
        for a in &mut c {
            a[2] = a[2].min(a[0]).min(a[1]).min(SIDE - a[0]).min(SIDE - a[1]);
        }
        for i in 0..n {
            for j in i + 1..n {
                let (dx, dy) = (c[i][0].abs_diff(c[j][0]), c[i][1].abs_diff(c[j][1]));
                let reach = (c[i][2] + c[j][2]).unsigned_abs();
                if dx >= reach || dy >= reach {
                    continue;
                }
                let square = u128::from(dx) * u128::from(dx) + u128::from(dy) * u128::from(dy);
                if square < u128::from(reach) * u128::from(reach) {
                    // The room there is, rounded down: a unit off at most, then to the exact one.
                    let mut room = (square as f64).sqrt() as u64;
                    while u128::from(room) * u128::from(room) > square {
                        room -= 1;
                    }
                    let over = (reach - room) as i64;
                    c[i][2] -= over / 2;
                    c[j][2] -= over - over / 2;
                }
            }
        }
        let p = Pack { circles: c };
        p.check().is_ok().then_some(p)
    }
}

/// How a relaxation goes: the price of overlap and the steps at it, stage by stage; then
/// `rounds` of the last price with the contacts' forces kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub stages: &'static [(f64, u32)],
    pub rounds: u32,
    pub steps: u32,
}

/// The optimiser's room, kept between runs, and its fuel: the pairs of circles it has weighed.
#[derive(Clone, Debug, Default)]
pub struct Relax {
    pairs: Vec<(u32, u32)>,
    force: Vec<f64>,
    wall: Vec<[f64; 4]>,
    v: Vec<[f64; 3]>,
    g: Vec<[f64; 3]>,
    free: Vec<bool>,
    ids: Vec<u32>,
    pub fuel: u64,
}

/// The steps between two looks at which circles are near which.
const LOOK: u32 = 40;
/// How much of the last step the next keeps, a step's length over the price, how far apart two
/// circles may start and still be weighed, and the least radius.
const KEEP: f64 = 0.9;
const STEP: f64 = 0.15;
const SKIN: f64 = 0.7;
const LEAST: f64 = 0.02;

impl Relax {
    /// The circles whose centers are within `reach` of a point of `at`: the ones to move.
    pub fn near(&mut self, f: &Flat, at: &[[f64; 2]], reach: f64) {
        self.fuel += (f.len() * at.len()) as u64 / 2;
        self.free.clear();
        self.free.extend((0..f.len()).map(|i| {
            at.iter().any(|p| {
                let (dx, dy) = (f.x[i] - p[0], f.y[i] - p[1]);
                dx * dx + dy * dy <= reach * reach
            })
        }));
    }

    /// Every circle is to move.
    pub fn all(&mut self, f: &Flat) {
        self.free.clear();
        self.free.resize(f.len(), true);
    }

    fn list(&mut self, f: &Flat) {
        self.ids.clear();
        self.ids.extend((0..f.len()).filter(|i| self.free[*i]).map(|i| i as u32));
        self.pairs.clear();
        self.fuel += (self.ids.len() * f.len()) as u64 / 4;
        for &i in &self.ids {
            let a = i as usize;
            let (x, y, r) = (f.x[a], f.y[a], f.r[a] + SKIN);
            for b in 0..f.len() {
                if b == a || (self.free[b] && b < a) {
                    continue;
                }
                let (dx, dy, reach) = (f.x[b] - x, f.y[b] - y, r + f.r[b]);
                if dx * dx + dy * dy < reach * reach {
                    self.pairs.push((i, b as u32));
                }
            }
        }
        self.force.clear();
        self.force.resize(self.pairs.len(), 0.0);
        self.wall.clear();
        self.wall.resize(f.len(), [0.0; 4]);
    }

    /// Steps at price `mu`, the contacts keeping the forces they have.
    fn steps(&mut self, f: &mut Flat, mu: f64, steps: u32) {
        let step = STEP / mu;
        for _ in 0..steps {
            for &i in &self.ids {
                self.g[i as usize] = [0.0, 0.0, 1.0];
            }
            for (&(i, j), &had) in self.pairs.iter().zip(&self.force) {
                let (a, b) = (i as usize, j as usize);
                let (dx, dy, s) = (f.x[a] - f.x[b], f.y[a] - f.y[b], f.r[a] + f.r[b]);
                let square = dx * dx + dy * dy;
                if had == 0.0 && square >= s * s {
                    continue;
                }
                let d = square.sqrt().max(1e-9);
                let push = mu * (s - d) + had;
                if push <= 0.0 {
                    continue;
                }
                let (px, py) = (push * dx / d, push * dy / d);
                let g = &mut self.g[a];
                *g = [g[0] + px, g[1] + py, g[2] - push];
                if self.free[b] {
                    let g = &mut self.g[b];
                    *g = [g[0] - px, g[1] - py, g[2] - push];
                }
            }
            for &i in &self.ids {
                let i = i as usize;
                let (r, w, g) = (f.r[i], self.wall[i], &mut self.g[i]);
                let walls = [
                    (r - f.x[i], 0, 1.0),
                    (r - (f.side - f.x[i]), 0, -1.0),
                    (r - f.y[i], 1, 1.0),
                    (r - (f.side - f.y[i]), 1, -1.0),
                ];
                for (k, (over, axis, way)) in walls.into_iter().enumerate() {
                    let push = mu * over + w[k];
                    if push > 0.0 {
                        g[axis] += push * way;
                        g[2] -= push;
                    }
                }
                let (v, g) = (&mut self.v[i], self.g[i]);
                // Momentum that points against the push is dropped, circle by circle.
                let with = v[0] * g[0] + v[1] * g[1] + v[2] * g[2];
                let keep = if with < 0.0 { 0.0 } else { KEEP };
                for k in 0..3 {
                    v[k] = v[k] * keep + step * g[k];
                }
                f.x[i] += v[0];
                f.y[i] += v[1];
                f.r[i] = (f.r[i] + v[2]).max(LEAST);
            }
        }
        self.fuel += u64::from(steps) * (self.pairs.len() + self.ids.len()) as u64;
    }

    /// The contacts take on the force they carry at price `mu`; the overlap left.
    fn hold(&mut self, f: &Flat, mu: f64) -> f64 {
        let mut left = 0.0f64;
        for (&(i, j), force) in self.pairs.iter().zip(&mut self.force) {
            let (a, b) = (i as usize, j as usize);
            let (dx, dy, s) = (f.x[a] - f.x[b], f.y[a] - f.y[b], f.r[a] + f.r[b]);
            let over = s - (dx * dx + dy * dy).sqrt();
            *force = (*force + mu * over).max(0.0);
            left = left.max(over);
        }
        for &i in &self.ids {
            let i = i as usize;
            let r = f.r[i];
            let over = [r - f.x[i], r - (f.side - f.x[i]), r - f.y[i], r - (f.side - f.y[i])];
            for (w, o) in self.wall[i].iter_mut().zip(over) {
                *w = (*w + mu * o).max(0.0);
                left = left.max(o);
            }
        }
        left
    }

    /// Runs `plan` on the circles chosen ([`Relax::near`], [`Relax::all`]); the overlap left.
    pub fn run(&mut self, f: &mut Flat, plan: &Plan) -> f64 {
        debug_assert!(f.len() <= MOST);
        self.v.clear();
        self.v.resize(f.len(), [0.0; 3]);
        self.g.resize(f.len(), [0.0; 3]);
        let mut last = 1.0;
        for &(mu, steps) in plan.stages {
            let mut to_go = steps;
            while to_go > 0 {
                let now = to_go.min(LOOK);
                self.list(f);
                self.steps(f, mu, now);
                to_go -= now;
            }
            // The next price is higher: so much momentum would overshoot.
            self.v.iter_mut().for_each(|v| *v = [0.0; 3]);
            last = mu;
        }
        let mut left = self.hold(f, last);
        for _ in 0..plan.rounds {
            if left < 1e-13 {
                break;
            }
            self.steps(f, last, plan.steps);
            left = self.hold(f, last);
        }
        left
    }

    /// [`Relax::settle`] with every circle near another looked for anew. Under a high price a
    /// deep overlap flings a circle far, onto one it was not near when the run last looked: until
    /// this, the two overlap unseen and the sum is of circles that do not fit.
    pub fn sure(&mut self, f: &mut Flat) {
        self.list(f);
        self.settle(f);
    }

    /// Cuts the radii of the circles that moved so that none overlaps one it was near when the
    /// run last looked, as near as floats tell.
    pub fn settle(&mut self, f: &mut Flat) {
        for &i in &self.ids {
            let i = i as usize;
            let room = f.x[i].min(f.y[i]).min(f.side - f.x[i]).min(f.side - f.y[i]);
            f.r[i] = f.r[i].min(room).max(0.0);
        }
        for &(i, j) in &self.pairs {
            let (a, b) = (i as usize, j as usize);
            let (dx, dy) = (f.x[a] - f.x[b], f.y[a] - f.y[b]);
            let over = f.r[a] + f.r[b] - (dx * dx + dy * dy).sqrt();
            if over > 0.0 {
                if self.free[b] {
                    f.r[a] -= over / 2.0;
                    f.r[b] -= over / 2.0;
                } else {
                    f.r[a] -= over;
                }
            }
        }
        self.fuel += self.pairs.len() as u64;
    }
}
