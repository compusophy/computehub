//! A packing: circles in a square, each a center and a radius in whole units ([`SIDE`] to the
//! square's side), so whether they overlap and what they score are exact on every device:
//! [`Pack::check`] multiplies integers and rounds nothing. The score is the sum of the radii.

/// Units to the square's side: every unit count to it is exact in an `f64` too.
pub const SIDE: i64 = 1 << 48;
/// The most circles of a packing.
pub const MOST: usize = 400;
/// A circle's bytes when a packing is sent or kept: its three counts, 6 each. So a find of up to
/// 80 circles fits one network packet with room for who found it, and needs no connection.
pub const BYTES: usize = 18;

/// A circle: its center's x and y and its radius, in units.
pub type Circle = [i64; 3];

/// Why a packing is none: how many circles, circle `.0` leaves the square or has no radius, or
/// circles `.0` and `.1` overlap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Count(usize),
    Wall(usize),
    Overlap(usize, usize),
}

/// Circles in the unit square.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    pub circles: Vec<Circle>,
}

impl Pack {
    /// Its circles' counts, [`BYTES`] a circle, the lowest byte first.
    pub fn bytes(&self) -> Vec<u8> {
        let counts = self.circles.iter().flatten();
        counts.flat_map(|v| v.to_le_bytes().into_iter().take(BYTES / 3)).collect()
    }

    /// The circles `b` says, not checked; `None` if it is no whole number of them, or too many.
    pub fn read(b: &[u8]) -> Option<Pack> {
        if b.is_empty() || b.len() % BYTES != 0 || b.len() / BYTES > MOST {
            return None;
        }
        let count = |b: &[u8]| b.iter().rev().fold(0, |n, d| n << 8 | i64::from(*d));
        let circle = |c: &[u8]| [count(&c[..6]), count(&c[6..12]), count(&c[12..])];
        Some(Pack { circles: b.chunks_exact(BYTES).map(circle).collect() })
    }

    /// Its bytes in hex: the form for a line of text.
    pub fn hex(&self) -> String {
        to_hex(&self.bytes())
    }

    /// The circles `s` says in hex, not checked.
    pub fn from_hex(s: &str) -> Option<Pack> {
        Pack::read(&of_hex(s)?)
    }

    /// The sum of the radii, in units.
    pub fn score(&self) -> i64 {
        self.circles.iter().map(|c| c[2]).sum()
    }

    /// Exactly: every circle in the square with a radius, and no two overlapping.
    pub fn check(&self) -> Result<(), Fault> {
        let c = &self.circles;
        if c.is_empty() || c.len() > MOST {
            return Err(Fault::Count(c.len()));
        }
        // Walls first: they bound every number, so nothing below can overflow.
        for (i, &[x, y, r]) in c.iter().enumerate() {
            let fits = |v: i64| (0..=SIDE).contains(&v) && v >= r && v <= SIDE - r;
            if !(1..=SIDE / 2).contains(&r) || !fits(x) || !fits(y) {
                return Err(Fault::Wall(i));
            }
        }
        for (i, a) in c.iter().enumerate() {
            for (j, b) in c.iter().enumerate().skip(i + 1) {
                if overlap(a, b) {
                    return Err(Fault::Overlap(i, j));
                }
            }
        }
        Ok(())
    }
}

/// Whether two circles overlap: their centers nearer than their radii add up to.
pub fn overlap(a: &Circle, b: &Circle) -> bool {
    let (dx, dy) = (a[0].abs_diff(b[0]), a[1].abs_diff(b[1]));
    let reach = a[2].unsigned_abs() + b[2].unsigned_abs();
    if dx >= reach || dy >= reach {
        return false;
    }
    let square = |v: u64| u128::from(v) * u128::from(v);
    square(dx) + square(dy) < square(reach)
}

/// Bytes as hex, and back.
pub(crate) fn to_hex(b: &[u8]) -> String {
    let digit = |d: u8| char::from(b"0123456789abcdef"[usize::from(d)]);
    b.iter().flat_map(|b| [digit(b >> 4), digit(b & 15)]).collect()
}

pub(crate) fn of_hex(s: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| char::from(c).to_digit(16).map(|d| d as u8);
    let pair = |p: &[u8]| Some(digit(p[0])? << 4 | digit(p[1])?);
    let whole = Some(s.as_bytes()).filter(|b| b.len() % 2 == 0)?;
    whole.chunks_exact(2).map(pair).collect()
}
