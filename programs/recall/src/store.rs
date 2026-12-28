//! One small table for every sight that is no run of bytes: what followed each. 8 bytes a place
//! (the sight's 32 bits, and either the one byte that ever followed with its count or where the
//! bytes that followed are kept); 4 bytes for each (byte, count) of a sight followed by more than
//! one kind, in one arena. Sights of every kind share it: each sight's hash holds its kind.

/// Only one byte ever followed: the byte in the low 8 bits, its count in the next 23.
const DET: u32 = 1 << 31;
const MOST: u32 = (1 << 23) - 1;
/// The most kinds of byte a block of class c holds: 2, 4, 8 ... 256.
const CLASSES: usize = 8;

/// A sight as a table keeps it: 32 bits, never 0.
#[inline]
pub fn key(h: u64) -> u32 {
    let x = (h ^ (h >> 31)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((x >> 32) as u32).max(1)
}

#[derive(Clone, Debug, Default)]
pub struct Store {
    /// The sight in the high half; the low half 0 for a free place.
    slots: Vec<u64>,
    /// Blocks: how often the sight was seen; how many pairs it holds and its class; then the
    /// pairs, count << 8 | byte, in the bytes' order.
    arena: Vec<u32>,
    /// The last block let go of each class (1 + where; 0: none), each pointing at the next.
    free: [u32; CLASSES],
    used: usize,
}

fn block(class: usize) -> usize {
    2 + (2 << class)
}

impl Store {
    /// A table with room for `places` sights to begin with.
    pub fn new(places: usize) -> Store {
        Store { slots: vec![0; places.max(16)], arena: Vec::new(), free: [0; CLASSES], used: 0 }
    }

    fn place(&self, key: u32) -> usize {
        let n = self.slots.len();
        let mut at = ((u64::from(key.wrapping_mul(0x9e37_79b1)) * n as u64) >> 32) as usize;
        loop {
            let s = self.slots[at];
            if s as u32 == 0 || (s >> 32) as u32 == key {
                return at;
            }
            at += 1;
            if at == n {
                at = 0;
            }
        }
    }

    /// Every sight put again into `places` places.
    fn resize(&mut self, places: usize) {
        let old = std::mem::replace(&mut self.slots, vec![0; places]);
        for s in old {
            if s as u32 != 0 {
                let at = self.place((s >> 32) as u32);
                self.slots[at] = s;
            }
        }
    }

    /// Made as small as what it holds allows (it grows again as more is put in).
    pub fn trim(&mut self) {
        let places = self.used + self.used / 4 + 16;
        if places < self.slots.len() {
            self.resize(places);
        }
        self.arena.shrink_to_fit();
    }

    /// A block of `class`, from those let go or new: where it is.
    fn take(&mut self, class: usize) -> usize {
        let head = self.free[class];
        if head != 0 {
            let at = head as usize - 1;
            self.free[class] = self.arena[at];
            return at;
        }
        let at = self.arena.len();
        if self.arena.capacity() - at < block(class) {
            // An eighth more room, not as much again.
            self.arena.reserve_exact((at / 8).max(1024));
        }
        self.arena.resize(at + block(class), 0);
        at
    }

    fn give(&mut self, at: usize, class: usize) {
        self.arena[at] = self.free[class];
        self.free[class] = at as u32 + 1;
    }

    /// `byte` followed the sight `key` once more.
    pub fn add(&mut self, key: u32, byte: u8) {
        if (self.used + 1) * 5 > self.slots.len() * 4 {
            self.resize(self.slots.len() + self.slots.len() / 4 + 16);
        }
        let at = self.place(key);
        let x = self.slots[at] as u32;
        let set = |x: u32| u64::from(key) << 32 | u64::from(x);
        if x == 0 {
            self.slots[at] = set(DET | 1 << 8 | u32::from(byte));
            self.used += 1;
            return;
        }
        if x & DET != 0 {
            let (b, n) = ((x & 255) as u8, (x >> 8) & MOST);
            if n == 0 {
                self.slots[at] = set(DET | 1 << 8 | u32::from(byte));
            } else if b == byte {
                self.slots[at] = set(DET | (n + 1).min(MOST) << 8 | u32::from(b));
            } else {
                let o = self.take(0);
                self.arena[o] = n + 1;
                self.arena[o + 1] = 2;
                let (first, second) = (n << 8 | u32::from(b), 1 << 8 | u32::from(byte));
                let (lo, hi) = if b < byte { (first, second) } else { (second, first) };
                self.arena[o + 2] = lo;
                self.arena[o + 3] = hi;
                self.slots[at] = set(o as u32 + 1);
            }
            return;
        }
        let mut o = x as usize - 1;
        let (len, class) =
            ((self.arena[o + 1] & 0xffff) as usize, (self.arena[o + 1] >> 16) as usize);
        self.arena[o] = self.arena[o].saturating_add(1);
        let pairs = &mut self.arena[o + 2..o + 2 + len];
        match pairs.binary_search_by_key(&byte, |p| *p as u8) {
            Ok(i) => {
                if pairs[i] >> 8 < (1 << 24) - 1 {
                    pairs[i] += 1 << 8;
                }
            }
            Err(i) => {
                if len == 2 << class {
                    // Full: into a block of twice the room.
                    let bigger = self.take(class + 1);
                    self.arena.copy_within(o..o + 2 + len, bigger);
                    self.give(o, class);
                    o = bigger;
                    self.arena[o + 1] = len as u32 | ((class + 1) as u32) << 16;
                    self.slots[at] = set(o as u32 + 1);
                }
                let pairs = &mut self.arena[o + 2..o + 3 + len];
                pairs.copy_within(i..len, i + 1);
                pairs[i] = 1 << 8 | u32::from(byte);
                self.arena[o + 1] += 1;
            }
        }
    }

    /// Takes one `byte` after `key` out again: what [`Store::add`] put in.
    pub fn remove(&mut self, key: u32, byte: u8) {
        let at = self.place(key);
        let x = self.slots[at] as u32;
        if x == 0 {
            return;
        }
        if x & DET != 0 {
            let (b, n) = ((x & 255) as u8, (x >> 8) & MOST);
            if b == byte && n > 0 {
                self.slots[at] =
                    u64::from(key) << 32 | u64::from(DET | (n - 1) << 8 | u32::from(b));
            }
            return;
        }
        let o = x as usize - 1;
        let len = (self.arena[o + 1] & 0xffff) as usize;
        let pairs = &mut self.arena[o + 2..o + 2 + len];
        if let Ok(i) = pairs.binary_search_by_key(&byte, |p| *p as u8) {
            pairs[i] -= 1 << 8;
            if pairs[i] >> 8 == 0 {
                pairs.copy_within(i + 1..len, i);
                self.arena[o + 1] -= 1;
            }
            self.arena[o] -= 1;
        }
    }

    /// The bytes that followed `key` with how often, in the bytes' order, onto `out`: how often
    /// it was seen in all (0: never).
    pub fn pairs(&self, key: u32, out: &mut Vec<(u8, u32)>) -> u32 {
        let x = self.slots[self.place(key)] as u32;
        if x == 0 {
            return 0;
        }
        if x & DET != 0 {
            let n = (x >> 8) & MOST;
            if n > 0 {
                out.push(((x & 255) as u8, n));
            }
            return n;
        }
        let o = x as usize - 1;
        let len = (self.arena[o + 1] & 0xffff) as usize;
        out.extend(self.arena[o + 2..o + 2 + len].iter().map(|p| (*p as u8, p >> 8)));
        self.arena[o]
    }

    /// Empties it (the room is kept).
    pub fn clear(&mut self) {
        if self.used > 0 || !self.arena.is_empty() {
            self.slots.iter_mut().for_each(|s| *s = 0);
            self.arena.clear();
            self.free = [0; CLASSES];
            self.used = 0;
        }
    }

    /// Whether it holds no sight.
    pub fn is_empty(&self) -> bool {
        self.used == 0
    }

    /// The bytes it takes, as built.
    pub fn bytes(&self) -> usize {
        self.slots.capacity() * 8 + self.arena.capacity() * 4
    }
}
