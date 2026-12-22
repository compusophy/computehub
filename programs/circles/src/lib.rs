//! Circles, the colony's first problem: circles of any size packed into a square, the sum of
//! their radii as large as can be. Any improvement is exact, small to send and quick to check,
//! and the best anyone has found is known for each size, so a colony can be measured against it.
//!
//! The colony has no center. A [`member::Member`] searches by itself and picks its own work; a
//! [`memory::Memory`] is what a member, and the device it runs on, knows of what was found; a
//! packing ([`pack::Pack`]) is all that passes between them. Those, the optimiser ([`relax`])
//! and the moves ([`search`]) are plain Rust that asks nothing of an operating system: no clock,
//! no file, no thread, no chance but a seed. In the browser the pool program carries packings
//! between tabs ([`answer`] is a member on its console, [`view`] the window); a machine that
//! boots straight into the colony would need only a loop around them: packets in, a slice of
//! work, packets out.

#![forbid(unsafe_code)]

pub mod member;
pub mod memory;
pub mod pack;
pub mod relax;
pub mod search;
#[cfg(test)]
mod tests;
pub mod view;

pub use member::Member;
pub use memory::Memory;
pub use pack::Pack;

/// The ms a member works between two stops to tell what it found and hear what others did.
pub const STOP: u64 = 500;

/// How much work a member does between two stops, in fuel: what its core does in [`STOP`] ms, as
/// near as the last slices tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slice {
    pub fuel: u64,
}

/// A slice's least and most fuel: a slow core still stops every few seconds.
const LEAST: u64 = 200_000;
const MOST: u64 = 400_000_000;

impl Default for Slice {
    fn default() -> Slice {
        Slice { fuel: 1_000_000 }
    }
}

impl Slice {
    /// The last slice took `ms`: the next is longer or shorter, by half at most.
    pub fn took(&mut self, ms: u64) {
        let fuel = self.fuel.saturating_mul(STOP) / ms.max(1);
        self.fuel = fuel.clamp(self.fuel / 2, self.fuel * 2).clamp(LEAST, MOST);
    }
}

/// A member on its console: `line` is the fuel to spend, a seed (the first line's makes the
/// member) and packings found elsewhere, in hex; its answer is the fuel it spent and what it
/// found that beats them. The same lines get the same answers on every device.
pub fn answer(line: &str, member: &mut Option<Member>) -> String {
    let mut words = line.split(' ');
    let mut number = || words.next().and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
    let (fuel, seed) = (number().min(MOST), number());
    let before = member.as_ref().map_or(0, |m| m.walk.fuel());
    let m = member.get_or_insert_with(|| Member::new(&memory::LADDER, seed));
    words.filter_map(Pack::from_hex).for_each(|p| _ = m.hear(&p));
    let finds = m.work(fuel);
    let mut out = (m.walk.fuel() - before).to_string();
    for p in finds {
        out.push(' ');
        out.push_str(&p.hex());
    }
    out
}

/// The program's `work`: echo off, `ready`, then each line answered, until the console ends.
pub fn work() -> std::io::Result<()> {
    use std::io::{BufRead, Write};
    let ctl = std::fs::OpenOptions::new().write(true).open("/dev/consctl");
    ctl.and_then(|mut c| c.write_all(b"echooff"))?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "ready")?;
    out.flush()?;
    let mut member = None;
    for line in std::io::stdin().lock().lines() {
        writeln!(out, "{}", answer(&line?, &mut member))?;
        out.flush()?;
    }
    Ok(())
}
