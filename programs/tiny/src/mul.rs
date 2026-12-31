//! Who multiplies. A network's matrix products are most of its arithmetic, so they go through
//! [`Mul`]: [`Plain`] is this crate's own kernels, every sum in a fixed order; [`By`] gives the
//! products to anything that can multiply two matrices ([`Product`]: a device's GPU, say) and
//! keeps the rest here. [`Dev`] is such a multiplier behind a file a program opens.
//!
//! A product made elsewhere need not sum in this crate's order, so its bits are its own: what
//! is trained through [`By`] is as good a network, and not the same bytes.

use std::io::{Read, Write};

use crate::ops;

/// A network's matrix products, forward and backward, as this crate's kernels define them.
pub trait Mul {
    /// `out` (rows of `oc`) = `inp` (rows of `ic`) times `w` (`oc` rows of `ic`) transposed,
    /// plus `b` if any.
    fn forward(&mut self, out: &mut [f32], inp: &[f32], w: &[f32], b: Option<&[f32]>, ic: usize);

    /// `dinp` = `dout` times `w` (overwritten); `dout` transposed times `inp` added to `dw`,
    /// and `dout`'s column sums to `db`.
    fn back(
        &mut self,
        d: (&mut [f32], &mut [f32], Option<&mut [f32]>),
        dout: &[f32],
        inp: &[f32],
        w: &[f32],
        ic: usize,
    );

    /// The products made elsewhere than in this crate so far.
    fn made(&self) -> u64 {
        0
    }
}

/// This crate's kernels: the same inputs give the same bits.
#[derive(Clone, Copy, Debug, Default)]
pub struct Plain;

impl Mul for Plain {
    fn forward(&mut self, out: &mut [f32], inp: &[f32], w: &[f32], b: Option<&[f32]>, ic: usize) {
        ops::matmul(out, inp, w, b, ic);
    }

    fn back(
        &mut self,
        d: (&mut [f32], &mut [f32], Option<&mut [f32]>),
        dout: &[f32],
        inp: &[f32],
        w: &[f32],
        ic: usize,
    ) {
        ops::matmul_back(d, dout, inp, w, ic);
    }
}

/// Something that multiplies: `out` (rows of `b`'s row count) = `a` (rows of `inner`) times
/// `b` (rows of `inner`) transposed. `false` if it could not: nothing of `out` is then to be
/// read, and the caller multiplies itself.
pub trait Product {
    fn abt(&mut self, out: &mut [f32], a: &[f32], b: &[f32], inner: usize) -> bool;
}

/// [`Product`] by this crate's own kernel: what any other is measured against.
pub fn abt(out: &mut [f32], a: &[f32], b: &[f32], inner: usize) {
    ops::matmul(out, a, b, None, inner);
}

impl Product for Plain {
    fn abt(&mut self, out: &mut [f32], a: &[f32], b: &[f32], inner: usize) -> bool {
        abt(out, a, b, inner);
        true
    }
}

/// The products of fewer multiply-adds than this stay here: handing one over costs more.
pub const LEAST: usize = 1 << 16;

/// [`Mul`] by a [`Product`]: each product of `least` multiply-adds or more ([`LEAST`] unless
/// set) is asked of it, and made here if it says it could not. How many it made and how many
/// it refused are counted.
#[derive(Debug)]
pub struct By<P> {
    pub product: P,
    pub least: usize,
    pub made: u64,
    pub refused: u64,
    a: Vec<f32>,
    b: Vec<f32>,
    out: Vec<f32>,
}

impl<P: Product> By<P> {
    pub fn new(product: P) -> By<P> {
        let (a, b, out) = (Vec::new(), Vec::new(), Vec::new());
        By { product, least: LEAST, made: 0, refused: 0, a, b, out }
    }

    /// One product, if it is large enough and the multiplier makes it.
    fn ask(&mut self, out: &mut [f32], a: &[f32], b: &[f32], inner: usize) -> bool {
        if inner == 0 || a.len() / inner * b.len() < self.least {
            return false;
        }
        let made = self.product.abt(out, a, b, inner);
        if made {
            self.made += 1;
        } else {
            self.refused += 1;
        }
        made
    }
}

/// `m` (rows of `cols`) transposed into `out` (rows of `m`'s row count).
fn transpose(out: &mut Vec<f32>, m: &[f32], cols: usize) {
    let rows = m.len() / cols.max(1);
    out.clear();
    out.resize(m.len(), 0.0);
    for (r, row) in m.chunks_exact(cols.max(1)).enumerate() {
        for (c, x) in row.iter().enumerate() {
            out[c * rows + r] = *x;
        }
    }
}

impl<P: Product> Mul for By<P> {
    fn forward(&mut self, out: &mut [f32], inp: &[f32], w: &[f32], b: Option<&[f32]>, ic: usize) {
        if !self.ask(out, inp, w, ic) {
            return ops::matmul(out, inp, w, b, ic);
        }
        if let Some(b) = b {
            for row in out.chunks_exact_mut(b.len().max(1)) {
                for (o, b) in row.iter_mut().zip(b) {
                    *o += b;
                }
            }
        }
    }

    fn back(
        &mut self,
        (dinp, dw, db): (&mut [f32], &mut [f32], Option<&mut [f32]>),
        dout: &[f32],
        inp: &[f32],
        w: &[f32],
        ic: usize,
    ) {
        let oc = w.len() / ic.max(1);
        let rows = dout.len() / oc.max(1);
        // dinp = dout times w: w's columns are the rows it is multiplied by.
        let (mut a, mut b, mut out) = (
            std::mem::take(&mut self.a),
            std::mem::take(&mut self.b),
            std::mem::take(&mut self.out),
        );
        transpose(&mut b, w, ic);
        let mut made = self.ask(dinp, dout, &b, oc);
        if made {
            // dw += dout transposed times inp: both by their columns, over the rows.
            transpose(&mut a, dout, oc);
            transpose(&mut b, inp, ic);
            out.clear();
            out.resize(dw.len(), 0.0);
            made = self.ask(&mut out, &a, &b, rows);
        }
        if made {
            for (d, o) in dw.iter_mut().zip(&out) {
                *d += o;
            }
            if let Some(db) = db {
                for d in dout.chunks_exact(oc.max(1)) {
                    for (b, g) in db.iter_mut().zip(d) {
                        *b += g;
                    }
                }
            }
        } else {
            ops::matmul_back((dinp, dw, db), dout, inp, w, ic);
        }
        (self.a, self.b, self.out) = (a, b, out);
    }

    fn made(&self) -> u64 {
        self.made
    }
}

/// The one request a multiplier behind a file knows: `a` times `b` transposed.
pub const ABT: u32 = 1;
/// The most numbers a request may bring or its answer hold.
pub const MOST: usize = 1 << 24;

/// A multiplier behind a file, as compusophyOS's `/dev/gpu` is: one write is a whole request
/// (four `u32`s, little-endian: [`ABT`], `a`'s rows, `b`'s rows, `inner`; then `a` and `b`,
/// each `f32` little-endian, row after row), and reading then gives the product, row after row.
/// A write that is refused, or cut short, is a product not made.
#[derive(Debug)]
pub struct Dev<F> {
    file: F,
    bytes: Vec<u8>,
}

impl<F: Read + Write> Dev<F> {
    pub fn new(file: F) -> Dev<F> {
        Dev { file, bytes: Vec::new() }
    }

    /// Whether the multiplier answers, and rightly: a product small enough to know by heart.
    pub fn works(&mut self) -> bool {
        let (a, b, mut out) =
            ([1.0, 2.0, 3.0, 4.0, -1.0, 0.5, 0.0, 2.0], [0.5, -1.0, 2.0, 1.0], [0f32; 2]);
        self.abt(&mut out, &a, &b, 4) && out == [8.5, 1.0]
    }
}

impl<F: Read + Write> Product for Dev<F> {
    fn abt(&mut self, out: &mut [f32], a: &[f32], b: &[f32], inner: usize) -> bool {
        if inner == 0 || a.len() % inner != 0 || b.len() % inner != 0 {
            return false;
        }
        let (rows, cols) = (a.len() / inner, b.len() / inner);
        if a.len() + b.len() > MOST || out.len() != rows * cols || out.len() > MOST {
            return false;
        }
        let bytes = &mut self.bytes;
        bytes.clear();
        bytes.reserve(16 + 4 * (a.len() + b.len()));
        for n in [ABT, rows as u32, cols as u32, inner as u32] {
            bytes.extend_from_slice(&n.to_le_bytes());
        }
        for x in a.iter().chain(b) {
            bytes.extend_from_slice(&x.to_le_bytes());
        }
        if self.file.write(bytes).ok() != Some(bytes.len()) {
            return false;
        }
        bytes.clear();
        bytes.resize(4 * out.len(), 0);
        if self.file.read_exact(bytes).is_err() {
            return false;
        }
        for (o, x) in out.iter_mut().zip(bytes.chunks_exact(4)) {
            *o = f32::from_le_bytes([x[0], x[1], x[2], x[3]]);
        }
        true
    }
}

/// What a multiplier behind a file answers to `request`, made here: for a device that has no
/// other, and for this crate's tests. `None` if it is no request.
pub fn answer(request: &[u8]) -> Option<Vec<u8>> {
    let word = |i: usize| {
        let b = request.get(4 * i..4 * i + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let (rows, cols, inner) = (word(1)?, word(2)?, word(3)?);
    let numbers = rows.checked_add(cols)?.checked_mul(inner)?;
    let fits = numbers <= MOST && rows.checked_mul(cols)? <= MOST && inner > 0;
    if word(0)? != ABT as usize || !fits || request.len() != 16 + 4 * numbers {
        return None;
    }
    let read = |bytes: &[u8]| -> Vec<f32> {
        bytes.chunks_exact(4).map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect()
    };
    let (a, b) = request[16..].split_at(4 * rows * inner);
    let mut out = vec![0f32; rows * cols];
    abt(&mut out, &read(a), &read(b), inner);
    Some(out.iter().flat_map(|x| x.to_le_bytes()).collect())
}
