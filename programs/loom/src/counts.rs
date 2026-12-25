//! What followed each sight: the counts a way of looking makes of a text. A table by sight,
//! made for being filled once, a byte at a time, and then asked: open, with no order kept and
//! nothing asked of an operating system. A sight followed by one kind of byte, as most are,
//! takes no room of its own. Where a table puts a sight is drawn by chance, each table its own:
//! a look is anyone's program and sees what it likes, and a look that knew where its sights
//! would sit could crowd them all into one run, each added then walking past every one before
//! it. Nothing it counts or says depends on where they sit.

/// The most sights a way of looking's counts hold: past it, new ones are not taken up.
pub const SIGHTS: usize = 400_000;

/// What followed one sight: how often; the byte that followed it first, and how often; and
/// where the other bytes that followed it are counted (0: none did).
#[derive(Clone, Copy, Debug, Default)]
struct Slot {
    total: u32,
    seen: u32,
    byte: u8,
    more: u32,
}

/// A way of looking's counts: what followed each sight.
#[derive(Clone, Debug)]
pub struct Counts {
    /// The sights and what followed each, by place (a slot nothing followed is free); a sight
    /// is at its home or the next free place after it.
    keys: Vec<u64>,
    slots: Vec<Slot>,
    /// The other bytes that followed a sight, in order, each with how often.
    rest: Vec<Vec<(u8, u32)>>,
    len: usize,
    /// What a sight's home is drawn by: two words no one can foresee (the second odd).
    mix: [u64; 2],
}

impl Default for Counts {
    fn default() -> Counts {
        Counts { keys: Vec::new(), slots: Vec::new(), rest: Vec::new(), len: 0, mix: chance() }
    }
}

/// Two words drawn by chance, the second odd: from the keys std draws once from the system's
/// random bytes for its hash tables, each call its own.
fn chance() -> [u64; 2] {
    use std::hash::BuildHasher;
    let keys = std::collections::hash_map::RandomState::new();
    [keys.hash_one(0u64), keys.hash_one(1u64) | 1]
}

impl Counts {
    /// A sight's home among the places (a power of two, not 0): by this table's own words,
    /// multiplied in (a multiplier no one knows, then one that spreads its high bits down).
    fn home(&self, sight: u64) -> usize {
        let z = (sight ^ self.mix[0]).wrapping_mul(self.mix[1]);
        let z = (z ^ z >> 32).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        (z >> (64 - self.keys.len().trailing_zeros())) as usize
    }

    /// Where `sight` is, or the free place it would take.
    fn place(&self, sight: u64) -> usize {
        let mask = self.keys.len() - 1;
        let mut at = self.home(sight);
        while self.slots[at].total != 0 && self.keys[at] != sight {
            at = (at + 1) & mask;
        }
        at
    }

    /// Twice the places, every sight at its new home.
    fn grow(&mut self) {
        let places = (self.keys.len() * 2).max(1024);
        let keys = std::mem::replace(&mut self.keys, vec![0; places]);
        let slots = std::mem::replace(&mut self.slots, vec![Slot::default(); places]);
        for (key, slot) in keys.into_iter().zip(slots).filter(|s| s.1.total != 0) {
            let at = self.place(key);
            (self.keys[at], self.slots[at]) = (key, slot);
        }
    }

    pub(crate) fn add(&mut self, sight: u64, byte: u8) {
        self.put(sight, byte, 1);
    }

    /// `byte` followed `sight` `times` more.
    fn put(&mut self, sight: u64, byte: u8, times: u32) {
        if self.len * 4 >= self.keys.len() * 3 {
            self.grow();
        }
        let at = self.place(sight);
        let slot = &mut self.slots[at];
        if slot.total == 0 {
            if self.len < SIGHTS && times > 0 {
                self.keys[at] = sight;
                *slot = Slot { total: times, seen: times, byte, more: 0 };
                self.len += 1;
            }
            return;
        }
        slot.total = slot.total.saturating_add(times);
        if slot.byte == byte {
            slot.seen = slot.seen.saturating_add(times);
            return;
        }
        if slot.more == 0 {
            self.rest.push(Vec::new());
            slot.more = self.rest.len() as u32;
        }
        let rest = &mut self.rest[slot.more as usize - 1];
        match rest.binary_search_by_key(&byte, |b| b.0) {
            Ok(at) => rest[at].1 = rest[at].1.saturating_add(times),
            Err(at) => rest.insert(at, (byte, times)),
        }
    }

    /// Every sight counted, with how often it was seen and what followed it how often (the
    /// byte that followed it first, then the others in order).
    fn each(&self) -> impl Iterator<Item = (u64, u32, impl Iterator<Item = (u8, u32)> + '_)> {
        let used = self.keys.iter().zip(&self.slots).filter(|s| s.1.total != 0);
        used.map(|(key, slot)| {
            let rest = slot.more.checked_sub(1).and_then(|at| self.rest.get(at as usize));
            let rest = rest.map_or(&[][..], Vec::as_slice).iter().copied();
            (*key, slot.total, std::iter::once((slot.byte, slot.seen)).chain(rest))
        })
    }

    /// Adds `other`'s counts to these: what followed each sight in two texts is what followed
    /// it in each, added. So what a device counted can be lent, and the text stays with it.
    pub fn fold(&mut self, other: &Counts) {
        if self.len + other.len <= SIGHTS {
            for (sight, _, followed) in other.each() {
                followed.for_each(|(byte, times)| self.put(sight, byte, times));
            }
            return;
        }
        // Not all may find room, and the first come are taken up: first in the sights' own
        // order, never in the order a table happened to place them.
        let mut sights: Vec<u64> = other.each().map(|s| s.0).collect();
        sights.sort_unstable();
        for sight in sights {
            let Some((slot, rest)) = other.find(sight) else { continue };
            for &(byte, times) in std::iter::once(&(slot.byte, slot.seen)).chain(rest) {
                self.put(sight, byte, times);
            }
        }
    }

    /// What followed `sight` in `from`, put here as it is there, if it is not here already:
    /// the byte that followed it first with how often, then each other byte with how often.
    /// The same total and the same bytes with the same counts, so the sight then gives every
    /// token here the chance it gives there ([`Counts::spread`], [`Counts::chance`]).
    pub(crate) fn copy(&mut self, from: &Counts, sight: u64) {
        let Some((slot, rest)) = from.find(sight) else { return };
        if self.find(sight).is_some() {
            return;
        }
        self.put(sight, slot.byte, slot.seen);
        rest.iter().for_each(|&(byte, times)| self.put(sight, byte, times));
    }

    /// These counts as bytes, `most` of them at most: the sights seen most often first (a
    /// sight seen once tells least), each as its 8 bytes, how many kinds of byte followed it
    /// less one, then each kind and how often (7 bits a byte, the low ones first).
    pub fn bytes(&self, most: usize) -> Vec<u8> {
        let mut sights: Vec<(u64, u32)> = self.each().map(|s| (s.0, s.1)).collect();
        sights.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut out = Vec::new();
        for (sight, _) in sights {
            let Some((slot, rest)) = self.find(sight) else { continue };
            let from = out.len();
            out.extend_from_slice(&sight.to_le_bytes());
            out.push(rest.len() as u8);
            for &(byte, mut times) in std::iter::once(&(slot.byte, slot.seen)).chain(rest) {
                out.push(byte);
                while times >= 128 {
                    out.push(times as u8 | 128);
                    times >>= 7;
                }
                out.push(times as u8);
            }
            if out.len() > most {
                out.truncate(from);
                break;
            }
        }
        out
    }

    /// The counts `bytes` are, if they are some as [`Counts::bytes`] writes them: whole, no
    /// sight twice, no byte twice after a sight, nothing counted 0 times.
    pub fn read(bytes: &[u8]) -> Option<Counts> {
        let (mut counts, mut rest) = (Counts::default(), bytes);
        while !rest.is_empty() {
            let (sight, after) = rest.split_first_chunk::<8>()?;
            let sight = u64::from_le_bytes(*sight);
            let (&kinds, mut after) = after.split_first()?;
            if counts.find(sight).is_some() {
                return None;
            }
            let mut seen = [false; 256];
            for _ in 0..=kinds {
                let (&byte, mut tail) = after.split_first()?;
                let (mut times, mut shift) = (0u32, 0);
                loop {
                    let (&b, t) = tail.split_first()?;
                    tail = t;
                    times |= u32::from(b & 127).checked_shl(shift)?;
                    shift += 7;
                    if b < 128 {
                        break;
                    }
                }
                if times == 0 || std::mem::replace(&mut seen[usize::from(byte)], true) {
                    return None;
                }
                counts.put(sight, byte, times);
                after = tail;
            }
            rest = after;
        }
        Some(counts)
    }

    /// What followed `sight`, and the other bytes that did, if it was ever seen.
    fn find(&self, sight: u64) -> Option<(&Slot, &[(u8, u32)])> {
        if self.len == 0 {
            return None;
        }
        let slot = &self.slots[self.place(sight)];
        let rest = slot.more.checked_sub(1).and_then(|at| self.rest.get(at as usize));
        (slot.total != 0).then_some((slot, rest.map_or(&[], Vec::as_slice)))
    }

    /// The chance of `byte` after `sight`, where the plain counts give it `base`: theirs where
    /// the sight is new, else what followed it, the more it was seen the more.
    pub(crate) fn chance(&self, sight: u64, byte: u8, base: f32) -> f32 {
        let Some((slot, rest)) = self.find(sight) else { return base };
        let kinds = (1 + rest.len()) as f32;
        let seen = if slot.byte == byte {
            slot.seen
        } else {
            rest.binary_search_by_key(&byte, |b| b.0).map_or(0, |at| rest[at].1)
        };
        (seen as f32 + kinds * base) / (slot.total as f32 + kinds)
    }

    /// The chance of every token after `sight`, into `out`, where the plain counts give them
    /// `base`: [`Counts::chance`] of each, all at once (the end token is no byte: only theirs).
    pub(crate) fn spread(&self, sight: u64, base: &[f32], out: &mut [f32]) {
        out.copy_from_slice(base);
        let Some((slot, rest)) = self.find(sight) else { return };
        let kinds = (1 + rest.len()) as f32;
        let all = slot.total as f32 + kinds;
        out.iter_mut().for_each(|p| *p *= kinds / all);
        for &(b, c) in rest.iter().chain(&[(slot.byte, slot.seen)]) {
            out[usize::from(b)] += c as f32 / all;
        }
    }

    /// The most places in a row that hold a sight: how far a sight may be from its home.
    #[cfg(test)]
    pub(crate) fn longest_run(&self) -> usize {
        let (mut run, mut most) = (0, 0);
        // Twice round: a run may wrap from the last place to the first.
        for slot in self.slots.iter().chain(&self.slots) {
            run = if slot.total != 0 { run + 1 } else { 0 };
            most = most.max(run);
        }
        most.min(self.slots.len())
    }

    /// The sights counted.
    pub fn len(&self) -> usize {
        self.len
    }

    /// The bytes these counts hold, near enough: their places, and the other bytes that
    /// followed sights.
    pub fn held(&self) -> usize {
        let place = std::mem::size_of::<u64>() + std::mem::size_of::<Slot>();
        let other = std::mem::size_of::<(u8, u32)>();
        let rest =
            self.rest.iter().map(|r| std::mem::size_of::<Vec<(u8, u32)>>() + r.capacity() * other);
        self.keys.len() * place + rest.sum::<usize>()
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
