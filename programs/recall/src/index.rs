//! One index of unbounded length over what a device holds: every place of its text, sorted by
//! the text before it read backwards. The places after any run of bytes, of any length, are one
//! stretch of that array, found by binary search; the stretch for a longer run lies inside the
//! stretch for the shorter one. What followed the run is the bytes at those places.
//!
//! [`Index`] is the text held, sorted once and never changed. [`Here`] is where one text being
//! read stands: its places so far, put in among themselves one at a time, as if the text came
//! after all that is held. A text never matches across its own start: a mark stands before
//! each text, and a run that reaches the mark matches only other texts' beginnings.

use std::cmp::Ordering;

/// A count of every byte is kept at each `BLOCK` places of the sorted array, so that a long
/// stretch is counted from two of them and at most two blocks' bytes.
#[cfg(not(test))]
const BLOCK: usize = 2048;
#[cfg(test)]
const BLOCK: usize = 16;
/// The mark's place in the text holds this byte; `marks` says which zeros are marks.
const MARK: u8 = 0;
/// The mark as a sign: above every byte.
const SIGN: u16 = 256;
/// The longest run looked for (none longer told anything on the texts measured), and so the
/// farthest back two places are told apart by what stands before them.
const MAXD: usize = 512;
/// The most bytes held: places are kept in 3 bytes.
pub const MOST: usize = (1 << 24) - (1 << 20);
/// A long stretch counted once is kept: at least this many places, in this many slots.
const KEPT_FROM: usize = 2 * BLOCK;
const KEPT: usize = 256;

/// A stretch of a sorted array: from `.0` up to but not `.1`.
pub type Span = (u32, u32);

fn len(s: Span) -> u32 {
    s.1 - s.0
}

/// Places, 3 bytes each, with one spare byte at the end so that each can be read as four.
#[derive(Clone, Debug, Default)]
struct Places {
    b: Vec<u8>,
}

impl Places {
    fn from(sorted: &[u32]) -> Places {
        let mut b = Vec::with_capacity(3 * sorted.len() + 1);
        sorted.iter().for_each(|p| b.extend_from_slice(&p.to_le_bytes()[..3]));
        b.push(0);
        Places { b }
    }

    fn len(&self) -> usize {
        self.b.len() / 3
    }

    #[inline]
    fn get(&self, i: usize) -> u32 {
        let b = &self.b[3 * i..3 * i + 4];
        u32::from_le_bytes([b[0], b[1], b[2], 0])
    }
}

/// Places that can be looked at one by one: the packed array or a plain one.
trait Row {
    fn at(&self, i: usize) -> u32;
}

impl Row for Places {
    #[inline]
    fn at(&self, i: usize) -> u32 {
        self.get(i)
    }
}

impl Row for Vec<u32> {
    #[inline]
    fn at(&self, i: usize) -> u32 {
        self[i]
    }
}

/// Whose places are counted.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Src {
    /// Everything held, and the text being read so far.
    Tape,
    /// The text being read so far.
    Here,
}

/// The text held, sorted: the text (a mark before each chunk), which zeros are marks, where
/// each chunk's mark is; its places sorted, the byte at each, the counts at each block, and
/// where the places after each sign and each two signs begin.
#[derive(Clone, Debug, Default)]
pub struct Index {
    buf: Vec<u8>,
    marks: Vec<u64>,
    starts: Vec<u32>,
    sa: Places,
    col: Vec<u8>,
    cum: Vec<u32>,
    first: Vec<u32>,
    second: Vec<(u32, u32)>,
}

/// The order of the places `a` and `b` of a text whose signs `sign` gives: by what stands
/// before each, read backwards as far as its text's mark or [`MAXD`] signs; two with the same
/// signs before them so far, by where they are. Every run of up to [`MAXD`] signs then has its
/// places side by side, and a long run of one byte is not read back to its beginning at every
/// comparison.
fn order(sign: impl Fn(usize) -> u16, a: usize, b: usize) -> Ordering {
    for d in 1..=MAXD {
        let (x, y) = (sign(a - d), sign(b - d));
        if x != y {
            return x.cmp(&y);
        }
        if x == SIGN {
            break;
        }
    }
    a.cmp(&b)
}

impl Index {
    /// The index of `chunks`, each a text, but those that would take it past [`MOST`] bytes.
    pub fn new(chunks: &[&[u8]]) -> Index {
        let mut ix = Index::default();
        let mut sa = Vec::new();
        for chunk in chunks {
            if ix.buf.len() + 1 + chunk.len() > MOST {
                continue;
            }
            let at = ix.buf.len();
            ix.starts.push(at as u32);
            ix.buf.push(MARK);
            ix.marks.resize(at / 64 + 1, 0);
            ix.marks[at / 64] |= 1 << (at % 64);
            ix.buf.extend_from_slice(chunk);
            sa.extend(at as u32 + 1..ix.buf.len() as u32);
        }
        sa.sort_unstable_by(|&a, &b| order(|i| ix.sym(i), a as usize, b as usize));
        ix.sa = Places::from(&sa);
        ix.col = sa.iter().map(|p| ix.buf[*p as usize]).collect();
        drop(sa);
        let n = ix.sa.len();
        ix.cum.reserve_exact((n / BLOCK + 1) * 256);
        let mut run = [0u32; 256];
        ix.cum.extend_from_slice(&run);
        for block in ix.col.chunks_exact(BLOCK) {
            block.iter().for_each(|b| run[usize::from(*b)] += 1);
            ix.cum.extend_from_slice(&run);
        }
        let mut last = u32::MAX;
        for r in 0..n {
            let p = ix.sa.get(r) as usize;
            let a = ix.sym(p - 1);
            while ix.first.len() <= usize::from(a) {
                ix.first.push(r as u32);
            }
            if a == SIGN {
                continue;
            }
            let key = u32::from(a) * 257 + u32::from(ix.sym(p - 2));
            if key != last {
                ix.second.push((key, r as u32));
                last = key;
            }
        }
        ix.first.resize(258, n as u32);
        ix
    }

    /// The sign at `i` of the text held: its byte, or the mark.
    #[inline]
    fn sym(&self, i: usize) -> u16 {
        let b = self.buf[i];
        if b != MARK || self.marks.get(i / 64).is_none_or(|w| w >> (i % 64) & 1 == 0) {
            u16::from(b)
        } else {
            SIGN
        }
    }

    /// How many chunks it holds.
    pub fn chunks(&self) -> usize {
        self.starts.len()
    }

    /// Chunk `i`.
    pub fn chunk(&self, i: usize) -> &[u8] {
        let end = self.starts.get(i + 1).map_or(self.buf.len(), |e| *e as usize);
        &self.buf[self.starts[i] as usize + 1..end]
    }

    /// The places after the sign `a`; after `a` with `b` before it.
    fn after(&self, a: u16) -> Span {
        (self.first[usize::from(a)], self.first[usize::from(a) + 1])
    }

    fn after_two(&self, a: u16, b: u16) -> Span {
        let key = u32::from(a) * 257 + u32::from(b);
        match self.second.binary_search_by_key(&key, |e| e.0) {
            Ok(i) => {
                let end = self.second.get(i + 1).map_or(self.first[usize::from(a) + 1], |e| e.1);
                // The next pair may begin with another first sign: this one's stretch ends
                // where the first sign's does at the latest.
                (self.second[i].1, end.min(self.first[usize::from(a) + 1]))
            }
            Err(_) => (0, 0),
        }
    }

    /// The bytes this takes, as built.
    pub fn bytes(&self) -> usize {
        self.buf.capacity()
            + self.marks.capacity() * 8
            + self.starts.capacity() * 4
            + self.sa.b.capacity()
            + self.col.capacity()
            + self.cum.capacity() * 4
            + self.first.capacity() * 4
            + self.second.capacity() * 8
    }
}

/// The stretches after the last `d` bytes: of the text held, of this text's places read, and
/// (a chunk held read again as if never seen) of its places not read yet.
#[derive(Clone, Copy, Default, Debug)]
struct At {
    held: Span,
    past: Span,
    future: Span,
}

/// Where a text being read stands. A text never seen comes after all that is held (its mark at
/// the end of the held text, its bytes after); a chunk held read again as if never seen is read
/// where it is, its places not read yet kept apart, so that they are not counted.
#[derive(Clone, Debug, Default)]
pub struct Here {
    /// A text never seen: its bytes so far.
    text: Vec<u8>,
    /// This text's places read, and those not read yet, sorted.
    past: Vec<u32>,
    future: Vec<u32>,
    /// Where the text's mark is, and the place about to come.
    start: usize,
    q: usize,
    /// Whether it is a chunk held, read again.
    again: bool,
    /// The stretches for each length from 1 up to `at.len()`; past those, the one place left
    /// (and whether it is of this text), matching up to `deep` bytes.
    at: Vec<At>,
    lone: Option<(u32, bool)>,
    deep: usize,
    acc: Vec<u32>,
    touched: Vec<u8>,
    /// Long stretches of the held places counted before: the stretch, and each byte with how
    /// often.
    kept: Vec<(Span, Vec<(u8, u32)>)>,
}

impl Here {
    /// A text that was never seen begins: its bytes come by [`Here::push`].
    pub fn begin(&mut self, ix: &Index) {
        self.end();
        self.start = ix.buf.len();
        self.q = self.start + 1;
    }

    /// Chunk `i` of `ix` is read again as if never seen: its bytes come by [`Here::step`].
    pub fn again(&mut self, ix: &Index, i: usize) {
        self.end();
        self.again = true;
        self.start = ix.starts[i] as usize;
        self.q = self.start + 1;
        let end = self.q + ix.chunk(i).len();
        let mut future: Vec<u32> = (self.q as u32..end as u32).collect();
        future.sort_unstable_by(|&a, &b| order(|i| ix.sym(i), a as usize, b as usize));
        self.future = future;
    }

    /// The text ended.
    pub fn end(&mut self) {
        self.text.clear();
        self.past.clear();
        self.future.clear();
        self.again = false;
        self.at.clear();
        self.lone = None;
        self.deep = 0;
    }

    /// The sign at place `i`: of the text held, or of the text never seen after it.
    #[inline]
    fn sign(&self, ix: &Index, i: usize) -> u16 {
        let n = ix.buf.len();
        match i.cmp(&n) {
            Ordering::Less => ix.sym(i),
            Ordering::Equal => SIGN,
            Ordering::Greater => u16::from(self.text[i - n - 1]),
        }
    }

    /// The byte at place `p`.
    #[inline]
    fn byte(&self, ix: &Index, p: usize) -> u8 {
        let n = ix.buf.len();
        if p < n { ix.buf[p] } else { self.text[p - n - 1] }
    }

    /// Of the places in `s` of `arr`, all with the same `d - 1` signs before them, those with
    /// the sign `c` as the `d`th back.
    fn narrow<R: Row>(&self, ix: &Index, arr: &R, s: Span, d: usize, c: u16) -> Span {
        let (lo, hi) = (s.0 as usize, s.1 as usize);
        if lo == hi {
            return s;
        }
        let sign = |i: usize| self.sign(ix, arr.at(i) as usize - d);
        if hi - lo == 1 {
            return if sign(lo) == c { s } else { (s.0, s.0) };
        }
        let (mut a, mut b) = (lo, hi);
        while a < b {
            let m = (a + b) / 2;
            if sign(m) < c { a = m + 1 } else { b = m }
        }
        let from = a;
        b = hi;
        while a < b {
            let m = (a + b) / 2;
            if sign(m) <= c { a = m + 1 } else { b = m }
        }
        (from as u32, a as u32)
    }

    /// The places held after a run, all told.
    fn held(&self, a: &At) -> u32 {
        let own = if self.again { 0 } else { len(a.past) };
        len(a.held) + own - len(a.future)
    }

    /// The one place of `a` that is held, and whether it is of this text.
    fn one(&self, ix: &Index, a: &At) -> (u32, bool) {
        if !self.again && len(a.past) == 1 {
            return (self.past[a.past.0 as usize], true);
        }
        // Of the held places, the one that is not yet to come (a chunk read again holds its
        // own places to come among them too).
        let end = self.q + self.future.len();
        let to_come = |p: u32| self.again && (p as usize) >= self.q && (p as usize) < end;
        let p = (a.held.0..a.held.1).map(|r| ix.sa.get(r as usize)).find(|p| !to_come(*p));
        let p = p.unwrap_or(ix.sa.get(a.held.0 as usize));
        (p, self.again && (p as usize) > self.start && (p as usize) < self.q)
    }

    /// Finds the stretches for every length of run before the place about to come.
    pub fn locate(&mut self, ix: &Index) {
        let q = self.q;
        let most = (q - self.start).min(MAXD);
        self.at.clear();
        self.lone = None;
        let mut now = At {
            held: (0, ix.sa.len() as u32),
            past: (0, self.past.len() as u32),
            future: (0, self.future.len() as u32),
        };
        let mut d = 0;
        while d < most {
            d += 1;
            let c = self.sign(ix, q - d);
            let held = match d {
                1 => ix.after(c),
                2 => ix.after_two(self.sign(ix, q - 1), c),
                _ => self.narrow(ix, &ix.sa, now.held, d, c),
            };
            let past = self.narrow(ix, &self.past, now.past, d, c);
            let future = self.narrow(ix, &self.future, now.future, d, c);
            now = At { held, past, future };
            let left = self.held(&now);
            if left == 0 {
                d -= 1;
                break;
            }
            self.at.push(now);
            if left == 1 {
                // One place left: it is followed back byte by byte.
                let (p, own) = self.one(ix, &now);
                self.lone = Some((p, own));
                let p = p as usize;
                while d < most && self.sign(ix, p - d - 1) == self.sign(ix, q - d - 1) {
                    d += 1;
                    if self.sign(ix, q - d) == SIGN {
                        break;
                    }
                }
                break;
            }
        }
        self.deep = d;
    }

    /// How long the longest run before the place about to come is that `src` holds a place
    /// after.
    pub fn longest(&self, src: Src) -> usize {
        if let Some((_, own)) = self.lone {
            if src == Src::Tape || own {
                return self.deep;
            }
        }
        let has = |a: &At| match src {
            Src::Tape => len(a.held) + if self.again { 0 } else { len(a.past) } > len(a.future),
            Src::Here => len(a.past) > 0,
        };
        let mut d = self.at.len();
        while d > 0 && !has(&self.at[d - 1]) {
            d -= 1;
        }
        d
    }

    /// How long the longest run before the place about to come is that anything holds.
    pub fn deep(&self) -> usize {
        self.deep
    }

    /// Adds the bytes at the held places of `s` to `acc`.
    fn add_held(&mut self, ix: &Index, s: Span) {
        let (lo, hi) = (s.0 as usize, s.1 as usize);
        if hi - lo < KEPT_FROM {
            for &b in &ix.col[lo..hi] {
                let c = &mut self.acc[usize::from(b)];
                if *c == 0 {
                    self.touched.push(b);
                }
                *c += 1;
            }
            return;
        }
        // A long stretch: from the blocks' counts and the bytes at its two ends, kept.
        if self.kept.is_empty() {
            self.kept.resize(KEPT, ((0, 0), Vec::new()));
        }
        let hash = (u64::from(s.0) << 32 | u64::from(s.1)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let slot = (hash >> 56) as usize % KEPT;
        if self.kept[slot].0 != s {
            let (bl, bh) = (lo.div_ceil(BLOCK), hi / BLOCK);
            let mut all = [0u32; 256];
            let (a, b) = (&ix.cum[bl * 256..bl * 256 + 256], &ix.cum[bh * 256..bh * 256 + 256]);
            for x in 0..256 {
                all[x] = b[x] - a[x];
            }
            for &b in ix.col[lo..bl * BLOCK].iter().chain(&ix.col[bh * BLOCK..hi]) {
                all[usize::from(b)] += 1;
            }
            let pairs = &mut self.kept[slot];
            pairs.0 = s;
            pairs.1.clear();
            pairs.1.extend((0..256).filter(|x| all[*x] > 0).map(|x| (x as u8, all[x])));
        }
        for &(b, n) in &self.kept[slot].1 {
            let c = &mut self.acc[usize::from(b)];
            if *c == 0 {
                self.touched.push(b);
            }
            *c += n;
        }
    }

    /// What followed the last `d` bytes in `src`: each byte with how often, in the bytes'
    /// order, onto `out`; how often in all. `d` from 1 to [`Here::deep`].
    pub fn hist(&mut self, ix: &Index, d: usize, src: Src, out: &mut Vec<(u8, u32)>) -> u32 {
        if d == 0 || d > self.deep {
            return 0;
        }
        if d > self.at.len() {
            // Only the one place is left.
            let Some((p, own)) = self.lone else { return 0 };
            if src == Src::Here && !own {
                return 0;
            }
            out.push((self.byte(ix, p as usize), 1));
            return 1;
        }
        if self.acc.is_empty() {
            self.acc = vec![0; 256];
        }
        let a = self.at[d - 1];
        if src == Src::Tape {
            self.add_held(ix, a.held);
        }
        // This text's places read: among the held ones already when a chunk is read again.
        if src == Src::Here || !self.again {
            for i in a.past.0..a.past.1 {
                let b = self.byte(ix, self.past[i as usize] as usize);
                let c = &mut self.acc[usize::from(b)];
                if *c == 0 {
                    self.touched.push(b);
                }
                *c += 1;
            }
        }
        if self.again && src == Src::Tape {
            for i in a.future.0..a.future.1 {
                self.acc[usize::from(ix.buf[self.future[i as usize] as usize])] -= 1;
            }
        }
        let mut n = 0;
        self.touched.sort_unstable();
        for &b in &self.touched {
            let c = &mut self.acc[usize::from(b)];
            if *c > 0 {
                out.push((b, *c));
                n += *c;
            }
            *c = 0;
        }
        self.touched.clear();
        n
    }

    /// Where the place `p` goes among `arr`, sorted.
    fn rank(&self, ix: &Index, arr: &[u32], p: usize) -> usize {
        arr.partition_point(|&x| order(|i| self.sign(ix, i), x as usize, p) == Ordering::Less)
    }

    /// The byte that came at the place just looked at, in a text never seen; its place is
    /// among those a later run may match only if it was `given` (a byte drawn is read past, and
    /// no run is matched to it: what is written is not taken for what was seen).
    pub fn push(&mut self, ix: &Index, byte: u8, given: bool) {
        debug_assert!(!self.again);
        let q = self.q;
        self.text.push(byte);
        if given {
            let r = self.rank(ix, &self.past, q);
            self.past.insert(r, q as u32);
        }
        self.q += 1;
    }

    /// The place just looked at, in a chunk held read again, is read.
    pub fn step(&mut self, ix: &Index) {
        debug_assert!(self.again);
        let q = self.q;
        let r = self.rank(ix, &self.future, q);
        debug_assert_eq!(self.future.get(r).copied(), Some(q as u32));
        self.future.remove(r);
        let r = self.rank(ix, &self.past, q);
        self.past.insert(r, q as u32);
        self.q += 1;
    }

    /// The bytes this takes, as it stands.
    pub fn bytes(&self) -> usize {
        self.text.capacity()
            + (self.past.capacity() + self.future.capacity() + self.acc.capacity()) * 4
            + self.at.capacity() * 24
            + self.kept.iter().map(|k| 32 + 8 * k.1.capacity()).sum::<usize>()
    }
}
