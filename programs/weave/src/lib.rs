//! The weave: how a node of the loom reads.
//!
//! Before each byte a node has rows: its counts' chance for every next byte, then each card's
//! it keeps, a row of [`STRIDE`] each (the 256 bytes, then the end of a text, which is not
//! read). A [`Weave`] is given those rows ([`Rows`]) and gives 256 chances: it makes two rows
//! more of them (their sum, weighed by what each gave lately, and the most any of them gives),
//! raises every row, over a floor of its own, to a weight it learns as it reads, multiplies
//! them all with a learned constant for each byte, and makes the product sum to one. Then it is
//! told the byte that came, and learns: the weights by a plain step and a second-order one,
//! drawn home to their long-run average; the floors and the constants by their slopes. In all
//! it learns 526 numbers with a node's thirteen rows.
//!
//! Its rules:
//!
//! - **Rows and bytes only.** It sees the rows it is given and the bytes it is told, and can
//!   name nothing else: no node, no text, no file. What it reads by is what its caller hands
//!   it, and the compiler holds that boundary.
//! - **A fixed start.** [`Weave::new`] begins from the same numbers every time, so a reading is
//!   a function of the rows and the bytes alone. Only writing may begin where a reading ended
//!   ([`Weave::from`]).
//! - **Never ahead.** It gives a byte's chances before it is told the byte: the bits it spends
//!   are honest held-out bits.
//! - **Nothing stored.** It has no static, no clock and no chance; what it learned is dropped
//!   with it.
//! - **The same bits everywhere.** It uses IEEE's basic operations (add, subtract, multiply,
//!   divide, square root), a floor, and its own logarithm and exponential ([`fx`]), in loops of
//!   a fixed order: the same rows and bytes give the same bits in every browser and natively.
//!
//! It is labx's LEARN, as measured on 2026-12-24 on a node as a tab has it (the page's seed
//! learned, twelve cards kept): over the 68,068 bytes a node judges by, read in one carried
//! run, 1.2748 bits a byte against the loom's mix's 1.4203 (10.2% fewer), and on the first
//! three chunks of a tab's window read from a fresh start, as a tab reads them, 1.3695 against
//! 1.4922 (8.2% fewer). The loom keeps cards by its plain mix and reads and writes by this.

#![forbid(unsafe_code)]

pub mod fx;
mod lin;
#[cfg(test)]
mod tests;
mod weave;

pub use weave::{Learned, Rows, Weave};

/// The bytes a weave gives chances to.
pub const BYTES: usize = 256;
/// A row as the loom gives it: the 256 bytes, then the end of a text (not read).
pub const STRIDE: usize = 257;
/// The least chance a row is taken to give, and the least a floor may be.
pub const LEAST: f64 = 1e-9;
