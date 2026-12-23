//! What followed each sight: the counts a way of looking makes of a text. A table by sight,
//! made for being filled once, a byte at a time, and then asked: open, with no order kept and
//! nothing asked of an operating system. A sight followed by one kind of byte, as most are,
//! takes no room of its own.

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
#[derive(Clone, Debug, Default)]
pub struct Counts {
    /// The sights and what followed each, by place (a slot nothing followed is free); a sight
    /// is at its home or the next free place after it.
    keys: Vec<u64>,
    slots: Vec<Slot>,
    /// The other bytes that followed a sight, in order, each with how often.
    rest: Vec<Vec<(u8, u32)>>,
    len: usize,
}

impl Counts {
    /// A sight's home among `places` (a power of two, not 0).
    fn home(sight: u64, places: usize) -> usize {
        (sight.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - places.trailing_zeros())) as usize
    }

    /// Where `sight` is, or the free place it would take.
    fn place(&self, sight: u64) -> usize {
        let mask = self.keys.len() - 1;
        let mut at = Counts::home(sight, self.keys.len());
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
        if self.len * 4 >= self.keys.len() * 3 {
            self.grow();
        }
        let at = self.place(sight);
        let slot = &mut self.slots[at];
        if slot.total == 0 {
            if self.len < SIGHTS {
                self.keys[at] = sight;
                *slot = Slot { total: 1, seen: 1, byte, more: 0 };
                self.len += 1;
            }
            return;
        }
        slot.total += 1;
        if slot.byte == byte {
            slot.seen += 1;
            return;
        }
        if slot.more == 0 {
            self.rest.push(Vec::new());
            slot.more = self.rest.len() as u32;
        }
        let rest = &mut self.rest[slot.more as usize - 1];
        match rest.binary_search_by_key(&byte, |b| b.0) {
            Ok(at) => rest[at].1 += 1,
            Err(at) => rest.insert(at, (byte, 1)),
        }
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

    /// The sights counted.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}
