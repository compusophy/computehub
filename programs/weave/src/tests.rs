//! The weave's tests: its logarithm and exponential (W1); the weave against a slow transcription
//! of its rules (W2), which can also leave any rule out, so that each test below shows it fails
//! without the rule it names (W3 to W5); a reading as a function of its rows and bytes (W6); its
//! bits as they stand (W7); and whatever it is given (W8).

use crate::{BYTES, Rows, STRIDE, Weave, fx, lin};

/// Dice for the tests: splitmix64.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// The distance between two numbers in steps of the last place (0 and -0 are one place).
fn ulps(a: f64, b: f64) -> u64 {
    let key = |x: f64| {
        let bits = x.to_bits() as i64;
        if bits < 0 { i64::MIN - bits } else { bits }
    };
    key(a).abs_diff(key(b))
}

#[test]
fn fx_gives_the_same_bits_everywhere() {
    // As they stand: these move only when fx is changed on purpose.
    #[rustfmt::skip]
    let lns: [(f64, u64); 8] = [
        (2.0, 0x3fe6_2e42_fefa_39ef), (0.5, 0xbfe6_2e42_fefa_39ef),
        (1e-9, 0xc034_b927_f32b_ffb8), (0.1, 0xc002_6bb1_bbb5_5515),
        (1.1, 0x3fb8_663f_793c_46cc), (3e-10, 0xc035_ed5f_82f7_da2a),
        (1.0, 0), (f64::MIN_POSITIVE, 0xc086_232b_dd7a_bcd2),
    ];
    #[rustfmt::skip]
    let exps: [(f64, u64); 8] = [
        (-745.0, 1), (-700.0, 0x00d1_4f2b_0fb9_307f), (-30.5, 0x3d2f_f386_4232_b407),
        (-1.0, 0x3fd7_8b56_362c_ef38), (0.0, 0x3ff0_0000_0000_0000),
        (1.0, 0x4005_bf0a_8b14_576a), (8.0, 0x40a7_49ea_7d47_0c6e), (-1e-20, 0x3ff0_0000_0000_0000),
    ];
    for (x, bits) in lns {
        assert_eq!(fx::ln(x).to_bits(), bits, "ln {x}: {:#018x}", fx::ln(x).to_bits());
    }
    for (x, bits) in exps {
        assert_eq!(fx::exp(x).to_bits(), bits, "exp {x}: {:#018x}", fx::exp(x).to_bits());
    }
    // Within 4 places of the platform's own over their whole range, and back again: exp(ln x)
    // within 2 (1 + |ln x|) places of x, which is what any logarithm good to its last place
    // allows (one place off in ln x is |ln x| places of x after exp: the platform's own pair is
    // 16 places off at 1e-9, 0.88 per 1 + |ln x|, and these 0.91).
    let n = 100_000;
    let (mut worst_ln, mut worst_exp, mut worst_back) = (0, 0, 0.0f64);
    for i in 0..n {
        let x = 10f64.powf(-12.0 + 15.0 * i as f64 / (n - 1) as f64);
        worst_ln = worst_ln.max(ulps(fx::ln(x), x.ln()));
        let y = -745.0 + 753.0 * i as f64 / (n - 1) as f64;
        worst_exp = worst_exp.max(ulps(fx::exp(y), y.exp()));
        let z = 10f64.powf(-9.0 + (1.2f64.log10() + 9.0) * i as f64 / (n - 1) as f64);
        let back = ulps(fx::exp(fx::ln(z)), z) as f64 / (1.0 + z.ln().abs());
        worst_back = worst_back.max(back);
    }
    assert!(worst_ln <= 4 && worst_exp <= 4, "ln {worst_ln}, exp {worst_exp} places off");
    assert!(worst_back <= 2.0, "exp(ln x) {worst_back} places off for each 1 + |ln x|");
    // Subnormal numbers, in and out, and the edges.
    for x in [f64::MIN_POSITIVE / 4.0, 5e-324, 1e-310, f64::MAX] {
        assert!(ulps(fx::ln(x), x.ln()) <= 4, "ln {x}");
    }
    for y in [-745.13, -744.0, -720.5, -708.4, 709.0, 709.78] {
        assert!(ulps(fx::exp(y), y.exp()) <= 4, "exp {y}: {} {}", fx::exp(y), y.exp());
    }
    assert_eq!((fx::ln(0.0), fx::ln(-0.0)), (f64::NEG_INFINITY, f64::NEG_INFINITY));
    assert!(fx::ln(-1.0).is_nan() && fx::ln(f64::NAN).is_nan());
    assert_eq!(fx::ln(f64::INFINITY), f64::INFINITY);
    assert!(fx::exp(f64::NAN).is_nan());
    assert_eq!((fx::exp(710.0), fx::exp(-746.0)), (f64::INFINITY, 0.0));
    assert_eq!((fx::exp(f64::INFINITY), fx::exp(f64::NEG_INFINITY)), (f64::INFINITY, 0.0));
    // (log2 is ln times log2 e: a place off, at most.)
    assert!(ulps(fx::log2(8.0), 3.0) <= 1 && ulps(fx::log2(0.5), -1.0) <= 1);
}

/// A seeded stream of rows and bytes, as a node of 13 rows would give them: each row u^8 made
/// to sum to one and floored at 1e-9, a fresh one every byte, and the byte drawn by the chances
/// of one of the rows, the first ones most often.
struct Stream {
    dice: Dice,
    rows: Vec<f32>,
}

impl Stream {
    const ROWS: usize = 13;
    /// A text ends after every so many bytes.
    const TEXT: usize = 1700;

    fn new(seed: u64) -> Stream {
        Stream { dice: Dice(seed), rows: vec![0.0; Stream::ROWS * STRIDE] }
    }

    /// The next byte's rows (in `self.rows`), and the byte.
    fn next(&mut self) -> u8 {
        for row in self.rows.chunks_exact_mut(STRIDE) {
            let mut u = [0.0f64; BYTES];
            let mut sum = 0.0;
            for u in &mut u {
                let x = self.dice.unit();
                let x2 = x * x;
                let x4 = x2 * x2;
                *u = x4 * x4;
                sum += *u;
            }
            row.iter_mut().zip(&u).for_each(|(p, u)| *p = ((u / sum) as f32).max(1e-9));
            row[BYTES] = 1e-9;
        }
        let j = self.dice.below(Stream::ROWS).min(self.dice.below(Stream::ROWS));
        let row = &self.rows[j * STRIDE..j * STRIDE + BYTES];
        let mut at = self.dice.unit() * row.iter().map(|p| f64::from(*p)).sum::<f64>();
        for (b, p) in row.iter().enumerate() {
            at -= f64::from(*p);
            if at < 0.0 {
                return b as u8;
            }
        }
        255
    }
}

/// What a test reads with: the weave, or the transcription.
trait Reads {
    fn chances(&mut self, rows: &[f32]) -> Vec<f64>;
    fn came(&mut self, byte: u8) -> f64;
    fn end(&mut self);
}

impl Reads for Weave {
    fn chances(&mut self, rows: &[f32]) -> Vec<f64> {
        Weave::chances(self, Rows::dense(rows)).to_vec()
    }
    fn came(&mut self, byte: u8) -> f64 {
        Weave::came(self, byte)
    }
    fn end(&mut self) {
        Weave::end(self)
    }
}

/// Rules the transcription can leave out (or, for the curvature, work out a byte late): to
/// show that a test fails without the rule it names.
#[derive(Clone, Copy, Debug, Default)]
struct Off {
    made: bool,
    floors: bool,
    constants: bool,
    curvature: bool,
    solve: bool,
    homing: bool,
    ends: bool,
}

/// The weave's rules written out a second time, plainly and slowly, from their description (the
/// plan's section 2.1), sharing nothing with the weave but `fx` and `lin`; or (`lab`) with the
/// arithmetic labx measured LEARN by (`learn/src/exact.rs`): the platform's own logarithm and
/// exponential, and `KEEP^16` as a power.
struct Slow {
    r: usize,
    lab: bool,
    w: Vec<f64>,
    a: Vec<f64>,
    f: Vec<f64>,
    k: Vec<f64>,
    p: Vec<Vec<f64>>,
    t: u64,
    v: Vec<f64>,
    rows: Vec<Vec<f32>>,
    l: Vec<Vec<f64>>,
    q: Vec<f64>,
    off: Off,
}

impl Slow {
    fn new(r: usize, off: Off) -> Slow {
        let n = if off.made { r } else { r + 2 };
        let w: Vec<f64> = (0..n).map(|i| if i < r { 1.0 / r as f64 } else { 0.0 }).collect();
        let p = (0..n).map(|i| (0..n).map(|j| if i == j { 400.0 } else { 0.0 }).collect());
        #[rustfmt::skip]
        let slow = Slow { r, lab: false, a: w.clone(), w, f: vec![1e-5; n], k: vec![0.0; 256],
            p: p.collect(), t: 0, v: vec![1.0 / r as f64; r], rows: Vec::new(), l: Vec::new(),
            q: Vec::new(), off };
        slow
    }

    fn n(&self) -> usize {
        self.w.len()
    }

    fn ln(&self, x: f64) -> f64 {
        if self.lab { x.ln() } else { fx::ln(x) }
    }

    fn exp(&self, x: f64) -> f64 {
        if self.lab { x.exp() } else { fx::exp(x) }
    }
}

impl Reads for Slow {
    fn chances(&mut self, given: &[f32]) -> Vec<f64> {
        let (r, n) = (self.r, self.n());
        let clean = |p: f32| if p.is_finite() && p >= 1e-9 { p } else { 1e-9 };
        let mut rows: Vec<Vec<f32>> =
            (0..r).map(|i| (0..256).map(|b| clean(given[i * 257 + b])).collect()).collect();
        if !self.off.made {
            // 1. The sum row: the rows by this text's weights, in f64, kept as f32.
            let mut sum = vec![0.0f32; 256];
            for (b, s) in sum.iter_mut().enumerate() {
                let mut all = 0.0f64;
                for (row, v) in rows.iter().zip(&self.v) {
                    all += v * f64::from(row[b]);
                }
                *s = all as f32;
            }
            // 2. The most row: the most any row gives, made to sum to one.
            let mut most = vec![0.0f64; 256];
            for (b, m) in most.iter_mut().enumerate() {
                for row in &rows {
                    *m = m.max(f64::from(row[b]));
                }
            }
            let whole: f64 = most.iter().sum();
            rows.push(sum);
            rows.push(most.iter().map(|m| (m / whole) as f32).collect());
        }
        // 3. The logarithms, over each row's floor.
        self.l = (0..n)
            .map(|i| (0..256).map(|b| self.ln(f64::from(rows[i][b]) + self.f[i])).collect())
            .collect();
        // 4. The product, made to sum to one.
        let mut s = vec![0.0; 256];
        for (b, s) in s.iter_mut().enumerate() {
            *s = self.k[b];
            for i in 0..n {
                *s += self.w[i] * self.l[i][b];
            }
        }
        let top = s.iter().fold(f64::MIN, |a, b| a.max(*b));
        let e: Vec<f64> = s.iter().map(|s| self.exp(s - top)).collect();
        let all: f64 = e.iter().sum();
        self.q = e.iter().map(|e| e / all).collect();
        self.rows = rows;
        self.q.clone()
    }

    fn came(&mut self, byte: u8) -> f64 {
        let (r, n, c) = (self.r, self.n(), usize::from(byte));
        let q = self.q[c].max(1e-300);
        let bits = if self.lab { -q.log2() } else { -fx::log2(q) };
        // 5. The floors.
        if !self.off.floors {
            for i in 0..n {
                let f = self.f[i];
                let h: Vec<f64> = (0..256).map(|b| f / (f64::from(self.rows[i][b]) + f)).collect();
                let held: f64 = (0..256).map(|b| self.q[b] * h[b]).sum();
                let by = -self.w[i] * (held - h[c]);
                assert!((-8.0..=8.0).contains(&by), "a floor's step is {by}");
                self.f[i] = (f * self.exp(by)).clamp(1e-9, 0.1);
            }
        } else {
            self.f = vec![1e-9; n];
        }
        // 6. The constants.
        if !self.off.constants {
            for b in 0..256 {
                self.k[b] -= 0.03 * (self.q[b] - if b == c { 1.0 } else { 0.0 });
            }
        }
        // 7. The curvature, at one byte in 16.
        let m: Vec<f64> =
            (0..n).map(|i| (0..256).map(|b| self.q[b] * self.l[i][b]).sum()).collect();
        // (0.999^16, by four squarings; the lab took it as a power.)
        let keep4 = (0.999 * 0.999) * (0.999 * 0.999);
        let fade = if self.lab { 0.999f64.powf(16.0) } else { (keep4 * keep4) * (keep4 * keep4) };
        if self.t % 16 == u64::from(self.off.curvature) {
            for i in 0..n {
                for j in 0..=i {
                    let mut s = 0.0;
                    for b in 0..256 {
                        s += 16.0 * self.q[b] * (self.l[i][b] - m[i]) * (self.l[j][b] - m[j]);
                    }
                    let ridge = if i == j { (1.0 - fade) * 100.0 } else { 0.0 };
                    self.p[i][j] = fade * self.p[i][j] + s + ridge;
                    self.p[j][i] = self.p[i][j];
                }
            }
        }
        // 8. The weights: the plain step, and the second-order one where the solve holds.
        let g: Vec<f64> = (0..n).map(|i| m[i] - self.l[i][c]).collect();
        let flat: Vec<f64> = self.p.iter().flatten().copied().collect();
        let (mut chol, mut x) = (vec![0.0; n * n], vec![0.0; n]);
        let solved = !self.off.solve && lin::solve(&flat, &g, n, &mut chol, &mut x);
        // 9. The long-run average, and home toward it.
        let part = f64::max(1.0 / (self.t + 1) as f64, 1.0 - 0.9998);
        for i in 0..n {
            let step = 0.001 * g[i] + if solved { 8.0 * x[i] } else { 0.0 };
            self.w[i] = (self.w[i] - step).clamp(-1.0, 8.0);
            self.a[i] += part * (self.w[i] - self.a[i]);
            if self.t >= 2000 && !self.off.homing {
                self.w[i] += 0.008 * (self.a[i] - self.w[i]);
            }
        }
        // 10. The sum's weights.
        let gave: Vec<f64> = (0..r).map(|i| f64::from(self.rows[i][c])).collect();
        let all = (0..r).map(|i| self.v[i] * gave[i]).sum::<f64>().max(1e-300);
        for (v, gave) in self.v.iter_mut().zip(&gave) {
            *v = (1.0 - 0.2) * *v * gave / all + 0.2 / r as f64;
        }
        // 11.
        self.t += 1;
        bits
    }

    fn end(&mut self) {
        if !self.off.ends {
            self.v = vec![1.0 / self.r as f64; self.r];
            if self.t >= 2000 {
                self.w.clone_from(&self.a);
            }
        }
    }
}

/// The bits `reader` spends on each of the first `bytes` of the stream `seed`, a text ending
/// every [`Stream::TEXT`] bytes.
fn read(reader: &mut dyn Reads, seed: u64, bytes: usize) -> Vec<f64> {
    let mut stream = Stream::new(seed);
    let mut bits = Vec::with_capacity(bytes);
    for i in 0..bytes {
        let byte = stream.next();
        reader.chances(&stream.rows);
        bits.push(reader.came(byte));
        if (i + 1) % Stream::TEXT == 0 {
            reader.end();
        }
    }
    bits
}

#[test]
fn the_weave_is_learn() {
    // The weave and its slow transcription read the same stream: the same bits on every byte,
    // and the same weights, floors and constants at the end.
    let bytes = 20_000;
    let mut weave = Weave::new(Stream::ROWS);
    let mut slow = Slow::new(Stream::ROWS, Off::default());
    let (fast, plain) = (read(&mut weave, 7, bytes), read(&mut slow, 7, bytes));
    let apart = fast.iter().zip(&plain).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(apart < 1e-9, "the weave and its transcription differ by {apart} bits on a byte");
    let learned = weave.learned();
    let off =
        |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(off(&learned.w, &slow.w) < 1e-9 && off(&learned.k, &slow.k) < 1e-9);
    assert!(learned.f.iter().zip(&slow.f).all(|(a, b)| (a - b).abs() <= 1e-9 * b));
    // (Rows of u^8 are nearly flat: knowing nothing costs 8 bits a byte, and it learns.)
    let mean = fast.iter().sum::<f64>() / bytes as f64;
    assert!(mean < 7.9, "it learns: {mean} bits a byte");
    // And with the arithmetic the lab measured LEARN by, the platform's own logarithm and
    // exponential: the same bits, far past the fourth decimal the lab's figures give (2e-14
    // apart on a byte at most, natively).
    let mut lab = Slow::new(Stream::ROWS, Off::default());
    lab.lab = true;
    let measured = read(&mut lab, 7, bytes);
    let apart = fast.iter().zip(&measured).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(apart < 1e-9, "{apart} bits on a byte apart from the lab's arithmetic");
    // Each rule left out, or the curvature worked out a byte late, reads otherwise: the
    // transcription is no copy of the weave that would pass whatever the weave did.
    let all = Off::default();
    #[rustfmt::skip]
    let outs = [
        ("made rows", Off { made: true, ..all }), ("floors", Off { floors: true, ..all }),
        ("constants", Off { constants: true, ..all }),
        ("curvature", Off { curvature: true, ..all }),
        ("solve", Off { solve: true, ..all }), ("homing", Off { homing: true, ..all }),
        ("ends", Off { ends: true, ..all }),
    ];
    for (rule, off) in outs {
        let without = read(&mut Slow::new(Stream::ROWS, off), 7, 4000);
        let most = fast.iter().zip(&without).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(most > 1e-6, "without its {rule} the transcription reads as the weave does");
    }
}

/// The bits `reader` spends on each byte of `text`, given the rows `rows` makes for each.
fn bits_of(
    reader: &mut dyn Reads,
    text: &[u8],
    rows: &mut dyn FnMut(usize) -> Vec<f32>,
) -> Vec<f64> {
    let mut out = Vec::new();
    for (i, &byte) in text.iter().enumerate() {
        reader.chances(&rows(i));
        out.push(reader.came(byte));
    }
    out
}

/// A row that gives `byte` the chance `p`, the bytes `never` 1e-9, and the rest what is left.
fn row(byte: u8, p: f32, never: &[u8]) -> Vec<f32> {
    let rest = (1.0 - p) / (255 - never.len()) as f32;
    let mut row = vec![rest; STRIDE];
    never.iter().for_each(|n| row[usize::from(*n)] = 1e-9);
    row[usize::from(byte)] = p;
    row
}

#[test]
fn a_floor_holds_up_a_row_that_says_never() {
    // A row that is sure: it gives the byte it expects 0.9, thirty others what is left, and the
    // rest 1e-9: never. Three bytes in four the byte it expects comes; the fourth is one it
    // said never to, any of them (no constant can learn which). Raised to a weight, it cannot
    // be leaned on for the first without the second costing its weight times 30 bits. A floor
    // under it can: the weave leans on it and the byte it said never to still costs under 12
    // bits; without floors, more. (The plan's flat second row is left out: the most row, the
    // most of a flat row and this one, would be this row held up by 1/256, a floor of its own.)
    let mut dice = Dice(9);
    let (mut rows, mut text) = (Vec::new(), Vec::new());
    for i in 0..800 {
        let mut order: Vec<u8> = (0..=255).collect();
        for k in (1..256).rev() {
            order.swap(k, dice.below(k + 1));
        }
        let mut r = vec![1e-9f32; STRIDE];
        r[usize::from(order[0])] = 0.9;
        order[1..31].iter().for_each(|o| r[usize::from(*o)] = 0.1 / 30.0);
        let never = &order[31..];
        text.push(if i % 4 == 3 { never[dice.below(never.len())] } else { order[0] });
        rows.push(r);
    }
    let mut rows = |i: usize| rows[i].clone();
    let never = |bits: &[f64]| bits.iter().skip(3).step_by(4).skip(100).sum::<f64>() / 100.0;
    let with = bits_of(&mut Weave::new(1), &text, &mut rows);
    let off = Off { floors: true, ..Off::default() };
    let without = bits_of(&mut Slow::new(1, off), &text, &mut rows);
    let all = |bits: &[f64]| bits.iter().sum::<f64>() / 800.0;
    assert!(
        never(&with) < 12.0 && never(&without) > 12.0,
        "a byte said never to costs {} bits with floors, {} without ({} and {} bits a byte)",
        never(&with),
        never(&without),
        all(&with),
        all(&without)
    );
}

#[test]
fn the_constants_learn_what_no_row_says() {
    // Two rows that say nothing, and a text that is 'q' half the time: only the constants can
    // learn that. A product of rows that say nothing says nothing: 8 bits for every byte.
    let mut dice = Dice(3);
    let text: Vec<u8> =
        (0..2500).map(|_| if dice.below(2) == 0 { b'q' } else { dice.below(256) as u8 }).collect();
    let mut flat = |_| vec![1.0 / 256.0; 2 * STRIDE];
    let q = |bits: &[f64]| {
        let late = bits.iter().zip(&text).skip(2000).filter(|(_, b)| **b == b'q');
        let (sum, n) = late.fold((0.0, 0), |a, (bits, _)| (a.0 + bits, a.1 + 1));
        sum / f64::from(n)
    };
    let with = q(&bits_of(&mut Weave::new(2), &text, &mut flat));
    let off = Off { constants: true, ..Off::default() };
    let without = q(&bits_of(&mut Slow::new(2, off), &text, &mut flat));
    assert!(with < 3.0 && without > 7.99, "'q' costs {with} bits, {without} without constants");
}

/// The bits a plain product of rows spends on `text`: every row raised to a weight that starts
/// equal and moves down the slope of the bits at `rate`, as the reference of labx reads.
fn product(text: &[u8], rows: &mut dyn FnMut(usize) -> Vec<f32>, n: usize, rate: f64) -> f64 {
    let mut w = vec![1.0 / n as f64; n];
    let mut bits = 0.0;
    for (i, &byte) in text.iter().enumerate() {
        let given = rows(i);
        let logs: Vec<Vec<f64>> = (0..n)
            .map(|r| (0..256).map(|b| f64::from(given[r * STRIDE + b].max(1e-9)).ln()).collect())
            .collect();
        let s: Vec<f64> = (0..256).map(|b| (0..n).map(|r| w[r] * logs[r][b]).sum()).collect();
        let top = s.iter().fold(f64::MIN, |a, b| a.max(*b));
        let e: Vec<f64> = s.iter().map(|s| (s - top).exp()).collect();
        let all: f64 = e.iter().sum();
        let p: Vec<f64> = e.iter().map(|e| e / all).collect();
        bits -= p[usize::from(byte)].log2();
        for r in 0..n {
            let slope =
                (0..256).map(|b| p[b] * logs[r][b]).sum::<f64>() - logs[r][usize::from(byte)];
            w[r] = (w[r] - rate * slope).clamp(-1.0, 8.0);
        }
    }
    bits
}

#[test]
fn the_made_rows_let_the_product_say_or() {
    // Row A knows one stretch of the text, row B the other: stretches of 50 bytes, A's then
    // B's, each byte one the dice chose, which no constant can learn. A product is an "and":
    // it gives what both rows give, and here one of them is always wrong. The sum row follows
    // whichever row is right just now.
    let mut dice = Dice(5);
    let picks: Vec<(u8, u8)> =
        (0..2000).map(|_| (dice.below(256) as u8, dice.below(256) as u8)).collect();
    let text: Vec<u8> =
        picks.iter().enumerate().map(|(i, p)| if (i / 50) % 2 == 0 { p.0 } else { p.1 }).collect();
    let mut rows = |i: usize| {
        let (a, b) = picks[i];
        [row(a, 0.5, &[]), row(b, 0.5, &[])].concat()
    };
    let plain = product(&text, &mut rows, 2, 0.001);
    let with: f64 = bits_of(&mut Weave::new(2), &text, &mut rows).iter().sum();
    let off = Off { made: true, ..Off::default() };
    let without: f64 = bits_of(&mut Slow::new(2, off), &text, &mut rows).iter().sum();
    let (with, without) = (with / plain, without / plain);
    assert!(with < BOUND_OR && without > BOUND_OR, "{with} of a product's bits, {without} without");
}

/// W5's bound, as a part of a plain product's bits. Calibrated once: the weave reads that text at
/// 0.127 of what a plain product spends, and without its made rows at 0.646 (its floors and its
/// second-order step make a product of the two rows say "one of these two", but never which).
const BOUND_OR: f64 = 0.4;

#[test]
fn a_reading_is_a_pure_function() {
    // Two weaves from the fixed start read one stream alike, to the last bit; and one made
    // after another has read reads it alike too: nothing is kept outside a weave.
    let mut first = Weave::new(Stream::ROWS);
    let a = read(&mut first, 11, 5000);
    let mut second = Weave::new(Stream::ROWS);
    let b = read(&mut second, 11, 5000);
    let mut third = Weave::new(Stream::ROWS);
    let c = read(&mut third, 11, 5000);
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    assert!(bits(&a) == bits(&b) && bits(&b) == bits(&c));
    assert!(first.digest() == second.digest() && second.digest() == third.digest());
    assert!(first.learned() == second.learned() && second.learned() == third.learned());
    // And a weave begun from what one learned is that weave, but for the sum row's weights,
    // which a text's end sets equal again.
    first.end();
    let mut again = Weave::from(&first.learned());
    assert_eq!(again.learned(), first.learned());
    let mut stream = Stream::new(13);
    for _ in 0..300 {
        let byte = stream.next();
        let (p, q) = (
            first.chances(Rows::dense(&stream.rows)).to_vec(),
            again.chances(Rows::dense(&stream.rows)).to_vec(),
        );
        assert_eq!(bits(&p), bits(&q));
        assert_eq!(first.came(byte).to_bits(), again.came(byte).to_bits());
    }
}

#[test]
fn golden() {
    // The stream of W2, 8,192 bytes from the fixed start: the bits in all and the digest, as
    // they stand. They move only when the weave is changed on purpose.
    let mut weave = Weave::new(Stream::ROWS);
    let bits = read(&mut weave, 7, 8192);
    let total: f64 = bits.iter().sum();
    assert_eq!(
        (total.to_bits(), weave.digest()),
        (GOLDEN_TOTAL, GOLDEN_DIGEST),
        "{:#018x} {:#018x} ({total})",
        total.to_bits(),
        weave.digest()
    );
}

const GOLDEN_TOTAL: u64 = 0x40ef_3a3d_e4a7_dbdf;
const GOLDEN_DIGEST: u64 = 0x001e_740a_78e9_634f;

#[test]
fn whatever_it_is_given() {
    let sound = |q: &[f64], what: &str| {
        let sum: f64 = q.iter().sum();
        assert!(q.iter().all(|p| p.is_finite() && *p > 0.0), "{what}: a chance that is none");
        assert!((sum - 1.0).abs() < 1e-12, "{what}: chances that sum to {sum}");
    };
    let mut dice = Dice(17);
    // Each kind of row: how many rows, how many bytes, the rows before byte i, and the byte.
    type Make = Box<dyn FnMut(usize, &mut Dice) -> (Vec<f32>, u8)>;
    let cases: Vec<(&str, usize, usize, Make)> = vec![
        (
            "rows all equal",
            13,
            3000,
            Box::new(|i, d: &mut Dice| {
                let one = row((i % 7) as u8, 0.6, &[]);
                ((0..13).flat_map(|_| one.clone()).collect(), d.below(256) as u8)
            }),
        ),
        (
            "one-hot over 1e-9",
            13,
            3000,
            Box::new(|i, d: &mut Dice| {
                let rows = (0..13).flat_map(|r| {
                    let mut one = vec![1e-9; STRIDE];
                    one[(i * 7 + r * 31) % 256] = 1.0;
                    one
                });
                (rows.collect(), d.below(256) as u8)
            }),
        ),
        (
            "all 1e-9",
            13,
            3000,
            Box::new(|_, d: &mut Dice| (vec![1e-9; 13 * STRIDE], d.below(256) as u8)),
        ),
        (
            "NaN and infinities",
            13,
            3000,
            Box::new(|i, d: &mut Dice| {
                let mut rows = vec![1.0 / 256.0; 13 * STRIDE];
                for k in 0..40 {
                    let at = (i * 131 + k * 977) % rows.len();
                    rows[at] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0][k % 4];
                }
                (rows, d.below(256) as u8)
            }),
        ),
        (
            "one row",
            1,
            3000,
            Box::new(|i, d: &mut Dice| (row((i % 5) as u8, 0.7, &[]), d.below(256) as u8)),
        ),
        (
            "31 rows",
            31,
            3000,
            Box::new(|i, _: &mut Dice| {
                let rows = (0..31).flat_map(|r| row(((i + r) % 256) as u8, 0.3, &[]));
                (rows.collect(), (i % 256) as u8)
            }),
        ),
        (
            "always surprised",
            13,
            20_000,
            Box::new(|i, _: &mut Dice| {
                let say = (i % 256) as u8;
                ((0..13).flat_map(|_| row(say, 1.0, &[])).collect(), say.wrapping_add(1))
            }),
        ),
    ];
    for (what, r, bytes, mut make) in cases {
        let mut weave = Weave::new(r);
        for i in 0..bytes {
            let (rows, byte) = make(i, &mut dice);
            let q = weave.chances(Rows::dense(&rows)).to_vec();
            sound(&q, what);
            let bits = weave.came(byte);
            assert!(bits.is_finite() && bits >= 0.0, "{what}: {bits} bits");
            if i % 1000 == 999 {
                weave.end();
            }
        }
        assert_eq!(weave.rows(), r);
    }
    // A drawn byte teaches nothing: only the sum row's weights move.
    let mut weave = Weave::new(Stream::ROWS);
    read(&mut weave, 19, 3000);
    let (learned, digest) = (weave.learned(), weave.digest());
    let mut stream = Stream::new(23);
    for _ in 0..200 {
        let byte = stream.next();
        weave.chances(Rows::dense(&stream.rows));
        assert!(weave.wrote(byte).is_finite());
    }
    assert_eq!((weave.learned(), weave.digest()), (learned.clone(), digest));
    // A byte with no chances given since the last: 8 bits, and nothing learned.
    assert_eq!(weave.came(7), 8.0);
    assert_eq!(Weave::new(4).came(1), 8.0);
    assert_eq!((weave.learned(), weave.digest()), (learned, digest));
    // No rows at all read as one that says nothing; rows of another number begin it again.
    let mut none = Weave::new(0);
    sound(none.chances(Rows::dense(&[])), "no rows");
    assert_eq!(none.rows(), 1);
    let q = none.chances(Rows::dense(&vec![0.5; 3 * STRIDE])).to_vec();
    sound(&q, "three rows");
    assert_eq!((none.rows(), none.learned()), (3, Weave::new(3).learned()));
    // A matrix that is not positive definite is no solve.
    let (mut l, mut x) = ([0.0; 4], [0.0; 2]);
    assert!(!lin::solve(&[1.0, 2.0, 2.0, 1.0], &[1.0, 1.0], 2, &mut l, &mut x));
    assert!(!lin::solve(&[f64::NAN, 0.0, 0.0, 1.0], &[1.0, 1.0], 2, &mut l, &mut x));
    assert!(lin::solve(&[4.0, 2.0, 2.0, 3.0], &[2.0, 1.0], 2, &mut l, &mut x));
    assert!((x[0] - 0.5).abs() < 1e-15 && x[1].abs() < 1e-15, "{x:?}");
}
