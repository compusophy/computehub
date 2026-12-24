//! The weave itself: what it holds, the chances it gives, and how it learns from each byte.
//!
//! With `R` rows from the node (its counts, then each card) and `N = R + 2`:
//!
//! ```text
//! row R      (the sum)   p(b) = sum_i v_i p_i(b)                 v: see step 10
//! row R + 1  (the most)  p(b) = max_i p_i(b), made to sum to one over b
//! l_i(b) = ln(p_i(b) + f_i)                                       f_i: row i's floor
//! q(b)   = exp(k_b + sum_i w_i l_i(b)), made to sum to one       the chances given
//! ```
//!
//! and after the byte `c` came, with everything on the right as it was when `q` was given
//! (but `P` in step 8, which is step 7's):
//!
//! ```text
//!  5. h_i(b) = f_i / (p_i(b) + f_i)
//!     f_i   <- f_i exp(-FLOORS w_i (sum_b q(b) h_i(b) - h_i(c))), kept in LEAST..=MOST
//!  6. k_b   <- k_b - CONSTANTS (q(b) - [b = c])
//!  7. at one byte in EVERY (t mod EVERY = 0), with m_i = sum_b q(b) l_i(b):
//!     P     <- FADE P + EVERY sum_b q(b) (l(b) - m)(l(b) - m)' + (1 - FADE) RIDGE I
//!  8. g_i    = m_i - l_i(c);  x = P^-1 g  (Cholesky; not used where it fails)
//!     w_i   <- w_i - PLAIN g_i - SECOND x_i, kept in -1..=8
//!  9. a_i   <- a_i + max(1 / (t + 1), 1 - AVERAGE) (w_i - a_i)
//!     w_i   <- w_i + HOME (a_i - w_i)                             once t >= AFTER
//! 10. v_i   <- (1 - SHARE) v_i p_i(c) / (sum_j v_j p_j(c)) + SHARE / R
//! 11. t     <- t + 1
//! ```
//!
//! At a text's end `v_i <- 1 / R` and, once `t >= AFTER`, `w <- a`. They start as: `w_i = 1 / R`
//! for the node's rows and 0 for the two made rows; `a = w`; `f_i = FLOOR`; `k_b = 0`;
//! `P = FROM I`; `v_i = 1 / R`; `t = 0`.

use crate::{BYTES, LEAST, STRIDE, fx, lin};

/// The plain step's rate.
const PLAIN: f64 = 0.001;
/// How much of the second-order step is taken.
const SECOND: f64 = 8.0;
/// What the summed curvature keeps of itself a byte, and so between two workings out of it
/// ([`EVERY`] bytes apart): `KEEP^16`, by four squarings.
const KEEP: f64 = 0.999;
const FADE: f64 = {
    let a = KEEP * KEEP;
    let b = a * a;
    let c = b * b;
    c * c
};
/// What the curvature starts from (`FROM I`), and what holds it up (`RIDGE I`, faded in).
const FROM: f64 = 400.0;
const RIDGE: f64 = 100.0;
/// The curvature is worked out at one byte in this many.
const EVERY: u64 = 16;
/// What the weights' long-run average keeps of itself a byte, how far the weights go back to
/// it each byte, and the bytes read before they do (and before they go all the way at a
/// text's end).
const AVERAGE: f64 = 0.9998;
const HOME: f64 = 0.008;
const AFTER: u64 = 2000;
/// Where every floor starts, the rate its logarithm is learned at, and the most it may be (the
/// least is [`LEAST`]).
const FLOOR: f64 = 1e-5;
const FLOORS: f64 = 1.0;
const MOST: f64 = 0.1;
/// The rate the constants are learned at.
const CONSTANTS: f64 = 0.03;
/// The share of the sum row's weight handed round after each byte.
const SHARE: f64 = 0.2;
/// The least and the most a weight may be.
const LOW: f64 = -1.0;
const HIGH: f64 = 8.0;
/// The least chance the bits of a byte are taken from.
const TINY: f64 = 1e-300;
/// The least chance a row gives, as the rows are given.
const LEAST_ROW: f32 = LEAST as f32;
/// The digest's start and step: FNV-1a's.
const BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x100_0000_01b3;

/// The rows a weave is given before a byte. Made only by its constructors, so another kind of
/// row (flat, relative, a few pushes) can come without changing any caller.
#[derive(Clone, Copy, Debug)]
pub struct Rows<'a> {
    rows: &'a [f32],
}

impl<'a> Rows<'a> {
    /// `rows`: rows of [`STRIDE`] each, the node's counts first, then each card; as many as
    /// it holds whole.
    pub fn dense(rows: &'a [f32]) -> Rows<'a> {
        Rows { rows }
    }

    /// How many rows there are.
    fn count(&self) -> usize {
        self.rows.len() / STRIDE
    }

    /// Row `i`'s chances for the 256 bytes.
    fn row(&self, i: usize) -> Option<&'a [f32]> {
        self.rows.get(i * STRIDE..i * STRIDE + BYTES)
    }
}

/// What a weave learned: its weights, their averages, its floors, its constants, its curvature
/// and the bytes it read. Made only by [`Weave::learned`], for a writer to begin from
/// ([`Weave::from`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Learned {
    pub(crate) own: usize,
    pub(crate) w: Vec<f64>,
    pub(crate) a: Vec<f64>,
    pub(crate) f: Vec<f64>,
    pub(crate) k: Vec<f64>,
    pub(crate) p: Vec<f64>,
    pub(crate) t: u64,
}

/// A weave over a node's rows (see the module): what it learned, and its room for the byte about
/// to come.
#[derive(Clone, Debug)]
pub struct Weave {
    /// The node's rows `R` (all it multiplies: `R + 2`).
    own: usize,
    w: Vec<f64>,
    a: Vec<f64>,
    f: Vec<f64>,
    k: Vec<f64>,
    /// The curvature, `N` by `N`, by rows.
    p: Vec<f64>,
    t: u64,
    /// The sum row's weights for the text being read.
    v: Vec<f64>,
    /// For the byte about to come: every row as given, cleaned, then the two made rows; their
    /// logarithms; the chances given; each row's mean logarithm under them.
    rows: Vec<f32>,
    l: Vec<f64>,
    q: [f64; BYTES],
    m: Vec<f64>,
    /// Room for the curvature and the solve.
    d: Vec<f64>,
    chol: Vec<f64>,
    g: Vec<f64>,
    x: Vec<f64>,
    /// Whether chances were given since the last byte.
    given: bool,
    digest: u64,
}

/// A row's chance as the weave takes it: one that is no number, or under [`LEAST`], is that.
fn clean(p: f32) -> f32 {
    if p.is_finite() && p >= LEAST_ROW { p } else { LEAST_ROW }
}

/// Where row `i` of `BYTES` each begins and ends.
fn at(i: usize) -> std::ops::Range<usize> {
    i * BYTES..(i + 1) * BYTES
}

impl Weave {
    /// A weave at the fixed start, for a node of `rows` rows (none reads as one that says
    /// nothing).
    pub fn new(rows: usize) -> Weave {
        let own = rows.max(1);
        let n = own + 2;
        let start = 1.0 / own as f64;
        let mut w = vec![start; n];
        w[own..].fill(0.0);
        let mut p = vec![0.0; n * n];
        (0..n).for_each(|i| p[i * n + i] = FROM);
        Weave {
            own,
            a: w.clone(),
            w,
            f: vec![FLOOR; n],
            k: vec![0.0; BYTES],
            p,
            t: 0,
            v: vec![start; own],
            rows: vec![0.0; n * BYTES],
            l: vec![0.0; n * BYTES],
            q: [0.0; BYTES],
            m: vec![0.0; n],
            d: vec![0.0; n],
            chol: vec![0.0; n * n],
            g: vec![0.0; n],
            x: vec![0.0; n],
            given: false,
            digest: BASIS,
        }
    }

    /// The node's rows it is sized for.
    pub fn rows(&self) -> usize {
        self.own
    }

    /// The chance of each next byte, before it comes, from the node's `rows` (rows that are
    /// another number than the weave's begin it again at the fixed start).
    pub fn chances(&mut self, rows: Rows<'_>) -> &[f64; BYTES] {
        if rows.count().max(1) != self.own {
            *self = Weave::new(rows.count());
        }
        let (own, n) = (self.own, self.own + 2);
        for i in 0..own {
            let out = &mut self.rows[at(i)];
            match rows.row(i) {
                Some(row) => out.iter_mut().zip(row).for_each(|(o, p)| *o = clean(*p)),
                None => out.fill(LEAST_ROW),
            }
        }
        // 1, 2. The rows summed, as weighed for this text, and the most any of them gives.
        let (mut sum, mut most) = ([0.0f64; BYTES], [0.0f64; BYTES]);
        for (row, v) in self.rows.chunks_exact(BYTES).take(own).zip(&self.v) {
            for ((s, m), p) in sum.iter_mut().zip(most.iter_mut()).zip(row) {
                let p = f64::from(*p);
                *s += v * p;
                *m = m.max(p);
            }
        }
        let mut whole = 0.0;
        most.iter().for_each(|m| whole += m);
        let (_, made) = self.rows.split_at_mut(own * BYTES);
        let (by_sum, by_most) = made.split_at_mut(BYTES);
        by_sum.iter_mut().zip(&sum).for_each(|(o, s)| *o = *s as f32);
        by_most.iter_mut().zip(&most).for_each(|(o, m)| *o = (m / whole) as f32);
        // 3. Every row's logarithm, over its floor.
        let rows = self.rows.chunks_exact(BYTES);
        for ((l, row), f) in self.l.chunks_exact_mut(BYTES).zip(rows).zip(&self.f) {
            l.iter_mut().zip(row).for_each(|(l, p)| *l = fx::ln(f64::from(*p) + f));
        }
        // 4. The product: each byte's constant, then every row by its weight, in turn.
        let mut s = [0.0f64; BYTES];
        s.copy_from_slice(&self.k);
        for (l, w) in self.l.chunks_exact(BYTES).zip(&self.w).take(n) {
            s.iter_mut().zip(l).for_each(|(s, l)| *s += w * l);
        }
        let top = s.iter().fold(f64::MIN, |a, b| a.max(*b));
        let mut all = 0.0;
        for (q, s) in self.q.iter_mut().zip(&s) {
            *q = fx::exp(s - top);
            all += *q;
        }
        self.q.iter_mut().for_each(|q| *q /= all);
        self.given = true;
        &self.q
    }

    /// The bits the last chances given spent on `byte`, which came; and the weave learns from
    /// it (see the module). With no chances given since the last byte: 8, and nothing learned.
    pub fn came(&mut self, byte: u8) -> f64 {
        let Some(bits) = self.spent(byte) else { return 8.0 };
        self.digest = (self.digest ^ bits.to_bits()).wrapping_mul(PRIME);
        let c = usize::from(byte);
        self.floors(c);
        // 6. The constants.
        for (b, (k, q)) in self.k.iter_mut().zip(&self.q).enumerate() {
            *k -= CONSTANTS * (q - f64::from(u8::from(b == c)));
            if !k.is_finite() {
                *k = 0.0;
            }
        }
        // Each row's mean logarithm under the chances given: for the curvature and the slope.
        for (m, l) in self.m.iter_mut().zip(self.l.chunks_exact(BYTES)) {
            let mut sum = 0.0;
            self.q.iter().zip(l).for_each(|(q, l)| sum += q * l);
            *m = sum;
        }
        if self.t % EVERY == 0 {
            self.curvature();
        }
        self.weights(c);
        self.share(c);
        self.t += 1;
        bits
    }

    /// The same bits, for a byte that was drawn, not given: only the sum row's weights move
    /// (step 10), so nothing drawn teaches the weave. With no chances given: 8.
    pub fn wrote(&mut self, byte: u8) -> f64 {
        let Some(bits) = self.spent(byte) else { return 8.0 };
        self.share(usize::from(byte));
        bits
    }

    /// A text ended: the sum row's weights start equal again, and once 2,000 bytes have been
    /// read, the weights go home to their long-run average.
    pub fn end(&mut self) {
        self.v.fill(1.0 / self.own as f64);
        if self.t >= AFTER {
            self.w.copy_from_slice(&self.a);
        }
        self.given = false;
    }

    /// What the weave has learned, for a writer to begin from.
    pub fn learned(&self) -> Learned {
        Learned {
            own: self.own,
            w: self.w.clone(),
            a: self.a.clone(),
            f: self.f.clone(),
            k: self.k.clone(),
            p: self.p.clone(),
            t: self.t,
        }
    }

    /// FNV-1a over the bits of every byte that came ([`Weave::came`]), as an f64's bits: two
    /// readings with one digest spent the same bits on every byte.
    pub fn digest(&self) -> u64 {
        self.digest
    }

    /// The bits the chances given spent on `byte`, if any were given since the last byte; they
    /// are given no longer.
    fn spent(&mut self, byte: u8) -> Option<f64> {
        if !std::mem::replace(&mut self.given, false) {
            return None;
        }
        Some(-fx::log2(self.q[usize::from(byte)].max(TINY)))
    }

    /// Step 5: each floor, down the slope of the bits just spent on `c`.
    fn floors(&mut self, c: usize) {
        let rows = self.rows.chunks_exact(BYTES);
        for ((f, row), w) in self.f.iter_mut().zip(rows).zip(&self.w) {
            let at = *f;
            let mut held = 0.0;
            self.q.iter().zip(row).for_each(|(q, p)| held += q * (at / (f64::from(*p) + at)));
            let slope = w * (held - at / (f64::from(row[c]) + at));
            let next = (at * fx::exp(-FLOORS * slope)).clamp(LEAST, MOST);
            *f = if next.is_finite() { next } else { FLOOR };
        }
    }

    /// Step 7: the curvature, faded, the chances' spread of the rows' logarithms added, held up.
    fn curvature(&mut self) {
        let (n, times) = (self.own + 2, EVERY as f64);
        self.p.iter_mut().for_each(|p| *p *= FADE);
        for (b, &q) in self.q.iter().enumerate() {
            for ((d, l), m) in self.d.iter_mut().zip(self.l.chunks_exact(BYTES)).zip(&self.m) {
                *d = l[b] - m;
            }
            for (i, di) in self.d.iter().enumerate() {
                let x = times * q * di;
                let row = &mut self.p[i * n..i * n + i + 1];
                row.iter_mut().zip(&self.d).for_each(|(p, dj)| *p += x * dj);
            }
        }
        for i in 0..n {
            self.p[i * n + i] += (1.0 - FADE) * RIDGE;
            for j in 0..i {
                self.p[j * n + i] = self.p[i * n + j];
            }
        }
    }

    /// Steps 8 and 9: the weights, by the plain step and the second-order step down the slope
    /// of the bits just spent on `c`; then their long-run average, and home toward it.
    fn weights(&mut self, c: usize) {
        let n = self.own + 2;
        for ((g, m), l) in self.g.iter_mut().zip(&self.m).zip(self.l.chunks_exact(BYTES)) {
            *g = m - l[c];
        }
        let solved = lin::solve(&self.p, &self.g, n, &mut self.chol, &mut self.x);
        let part = (1.0 / (self.t + 1) as f64).max(1.0 - AVERAGE);
        let (own, start, home) = (self.own, 1.0 / self.own as f64, self.t >= AFTER);
        let each = self.w.iter_mut().zip(self.a.iter_mut()).zip(self.g.iter().zip(&self.x));
        for (i, ((w, a), (g, x))) in each.enumerate() {
            let mut by = PLAIN * g;
            if solved {
                by += SECOND * x;
            }
            *w = (*w - by).clamp(LOW, HIGH);
            *a += part * (*w - *a);
            if home {
                *w += HOME * (*a - *w);
            }
            // (Never on rows that are numbers: so that no number that is none can stay.)
            let first = if i < own { start } else { 0.0 };
            if !w.is_finite() {
                *w = first;
            }
            if !a.is_finite() {
                *a = first;
            }
        }
    }

    /// Step 10: the sum row's weights, each by the chance its row gave `c`, then a share handed
    /// round, as the loom's mix moves its own.
    fn share(&mut self, c: usize) {
        let own = self.own;
        let rows = &self.rows;
        let gave = |i: usize| f64::from(rows[i * BYTES + c]);
        let mut all = 0.0;
        for (i, v) in self.v.iter().enumerate() {
            all += v * gave(i);
        }
        let all = f64::max(all, TINY);
        for (i, v) in self.v.iter_mut().enumerate() {
            *v = (1.0 - SHARE) * *v * gave(i) / all + SHARE / own as f64;
        }
    }
}

impl From<&Learned> for Weave {
    /// A weave that begins where a reading ended (for writing only: a reading always begins at
    /// the fixed start).
    fn from(learned: &Learned) -> Weave {
        let mut weave = Weave::new(learned.own);
        let n = weave.own + 2;
        let whole = [&learned.w, &learned.a, &learned.f].iter().all(|v| v.len() == n);
        if weave.own == learned.own && whole && learned.k.len() == BYTES && learned.p.len() == n * n
        {
            weave.w.clone_from(&learned.w);
            weave.a.clone_from(&learned.a);
            weave.f.clone_from(&learned.f);
            weave.k.clone_from(&learned.k);
            weave.p.clone_from(&learned.p);
            weave.t = learned.t;
        }
        weave
    }
}
