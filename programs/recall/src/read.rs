//! The reader: rows of chances from the index and a few small tables, joined by a product whose
//! weights are learned as it reads (labx's infini, as measured on 2026-12-28).
//!
//! Before each byte it looks at 34 sights: the last 1 to 48 bytes, the word, the words before,
//! the line, the line above, the bracket open, and the longest run, each in all that is held
//! and in the text so far, looked up in the index; and the token, the words around it, the
//! line's first word and shape, its marks, its indent, the call it is in, the bytes above,
//! looked up in a table of their own. Each sight seen gives a row: the logarithm of how often
//! each byte followed it, over a share for a byte never seen that is learned by how often the
//! sight was seen and how many kinds followed; and a second row, what it adds to the blend of
//! the shortest runs. The rows are multiplied, each to a weight chosen by how often its sight
//! was seen, how many kinds followed, how it stands to the next longer run, and by six things
//! of where the text stands (how many runs were seen, whether in a string, a comment or a word,
//! the line's first word, the word's length, the kind of the last byte). The weights move down
//! the slope of the bits each byte cost, each by its own step (AdaGrad).

use weave::fx;

use crate::index::{Here, Index, Src};
use crate::scan::{NONE, Scan, mix, wordy};
use crate::store::{Store, key};

/// The bytes it gives chances to.
pub const BYTES: usize = 256;
/// What a weight, a sum of squared slopes, a count of escapes is kept as.
type W = f32;
/// The weights' rate, where each starts, how much the first guess of an unseen byte's share
/// weighs, and the least chance a byte is given (of one in all).
const RATE: f64 = 0.02;
const W0: f64 = 0.2;
const K_ESC: f64 = 2.0;
const FLOOR: f64 = 1e-12;
/// The bytes of what is held read before reading, to learn the weights from: chunks spread
/// evenly over all that is held, about this many bytes of them.
pub const WARM: usize = 65_536;

/// How far back a sight that is a run looks.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Depth {
    /// The last k bytes.
    O(u16),
    /// The longest run held a place after.
    Longest,
    /// Back to the beginning of the word being written and the byte before it; between words,
    /// the run of other bytes so far.
    Word,
    /// Back to the beginning of the word before, and the byte before it.
    Prev,
    /// Back to the beginning of the word before that, and the byte before it.
    Prev2,
    /// The line so far, and the line end before it.
    Line,
    /// The line above and this line so far.
    Above,
    /// Back to the bracket last opened and not closed, and the word before it.
    Open,
}

/// A sight that is no run of bytes: it keeps a table.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tab {
    /// How far the line is indented, and the line above, and how it ended.
    Ind,
    /// The bytes above and above right, and the last byte.
    Abv,
    /// Whether in a string or a comment, and the last three bytes.
    St3,
    /// Indent, brackets open, and the word (or run) so far.
    Dw,
    /// The word before the bracket last opened and not closed, the commas since, and the word
    /// (or run) so far.
    Call,
    /// The line's first word and the word (or run) so far.
    Wf,
    /// The line's first word, the line's shape so far, and the word (or run) so far.
    Shape,
    /// The marks of the line so far, and the word (or run) so far.
    Marks,
    /// The word (or run) so far.
    Tok,
    /// The line so far (its last 32 bytes).
    Line,
    /// The word before, what stood between, and the word so far.
    Wp,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Run(Src, Depth),
    /// A table counted over all that is held and the text so far (`true`), or over the text so
    /// far only.
    Table(Tab, bool),
}

/// A sight: what it is, its sets of weights by how long its run is (1 or 6), and for a table,
/// the longest word it is looked at in (between words it always is).
#[derive(Clone, Copy, Debug)]
struct Kind {
    what: What,
    classes: usize,
    upto: u32,
}

const fn run(src: Src, depth: Depth, classes: usize) -> Kind {
    Kind { what: What::Run(src, depth), classes, upto: u32::MAX }
}

const fn tab(t: Tab, all: bool, upto: u32) -> Kind {
    Kind { what: What::Table(t, all), classes: 1, upto }
}

use Depth::{Above, Longest, O, Open, Prev, Prev2, Word};
use Src::{Here as Now, Tape};

/// Every sight, in the order its weights are kept.
const KINDS: [Kind; 34] = [
    run(Tape, O(1), 1),
    run(Tape, O(2), 1),
    run(Tape, O(4), 1),
    run(Tape, O(6), 1),
    run(Tape, O(12), 1),
    run(Tape, O(24), 1),
    run(Tape, O(48), 1),
    run(Now, O(1), 1),
    run(Now, O(2), 1),
    run(Now, O(4), 1),
    run(Now, O(6), 1),
    run(Tape, Word, 6),
    run(Tape, Prev, 6),
    run(Tape, Prev2, 6),
    run(Tape, Depth::Line, 6),
    run(Tape, Above, 6),
    run(Tape, Open, 6),
    run(Now, Word, 6),
    run(Now, Prev, 6),
    run(Now, Depth::Line, 6),
    run(Tape, Longest, 6),
    run(Now, Longest, 6),
    tab(Tab::Tok, false, u32::MAX),
    tab(Tab::Wp, false, u32::MAX),
    tab(Tab::Line, false, u32::MAX),
    tab(Tab::Wf, false, u32::MAX),
    tab(Tab::Marks, false, u32::MAX),
    tab(Tab::Call, false, u32::MAX),
    tab(Tab::Ind, true, u32::MAX),
    tab(Tab::St3, true, u32::MAX),
    tab(Tab::Call, true, 1),
    tab(Tab::Dw, true, 1),
    tab(Tab::Abv, true, 1),
    tab(Tab::Shape, true, 1),
];

/// The sets of weights a run of `d` bytes is weighed by, of `classes`.
fn dclass(d: usize, classes: usize) -> usize {
    match (classes, d) {
        (6, 0..=2) => 0,
        (6, 3..=4) => 1,
        (6, 5..=8) => 2,
        (6, 9..=16) => 3,
        (6, 17..=32) => 4,
        (6, _) => 5,
        _ => 0,
    }
}

// Buckets: how often a sight was seen (n) and how many kinds of byte followed it (m).

/// For the share of a byte never seen after the sight: 15 by 9.
const EN: usize = 15;
const EM: usize = 9;
fn en(n: u32) -> usize {
    match n {
        0..=1 => 0,
        2 => 1,
        3 => 2,
        4 => 3,
        5..=6 => 4,
        7..=8 => 5,
        9..=12 => 6,
        13..=16 => 7,
        17..=24 => 8,
        25..=32 => 9,
        33..=64 => 10,
        65..=128 => 11,
        129..=256 => 12,
        257..=1024 => 13,
        _ => 14,
    }
}
fn em(m: usize) -> usize {
    match m {
        0..=1 => 0,
        2 => 1,
        3 => 2,
        4 => 3,
        5..=6 => 4,
        7..=9 => 5,
        10..=14 => 6,
        15..=22 => 7,
        _ => 8,
    }
}

/// For a row's weight: 7 by 4.
const WN: usize = 7;
const WM: usize = 4;
fn wn(n: u32) -> usize {
    match n {
        0..=1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=8 => 3,
        9..=16 => 4,
        17..=64 => 5,
        _ => 6,
    }
}
fn wm(m: usize) -> usize {
    match m {
        0..=1 => 0,
        2 => 1,
        3..=4 => 2,
        _ => 3,
    }
}
/// How a run stands to the next longer one of its source: 3 ways.
const REL: usize = 3;
const WB: usize = REL * WN * WM;
const EB: usize = REL * EN * EM;

/// What chooses among sets of weights, and how many states each has: how many of the runs of a
/// set length over all that is held were seen (0 to 7), and of the text so far (0 to 4);
/// whether in a comment, a string, a word; the line's first word, as one of 16; how long the
/// word being written is (up to 6); the kind of the last byte.
const SELS: [usize; 6] = [8, 5, 6, 17, 7, 10];

/// The rows: the plain counts of bytes, a row for each set of each sight, the blend of the
/// shortest runs, and what each sight's set adds to the blend.
const CLASSES: usize = {
    let mut k = 0;
    let mut i = 0;
    while i < KINDS.len() {
        k += KINDS[i].classes;
        i += 1;
    }
    k
};
const ROWS: usize = 2 + 2 * CLASSES;
const BLEND: usize = 1 + CLASSES;

/// The weights and what they learned from: each row's weight in each bucket, and in each state
/// of each chooser; the sums of their squared slopes; and how often each sight's guess of a byte
/// never seen was given and how often it came.
#[derive(Clone, Debug)]
pub struct Weights {
    wa: Vec<W>,
    ws: Vec<W>,
    ga: Vec<W>,
    gs: Vec<W>,
    esc: Vec<[W; 2]>,
}

impl Weights {
    fn new() -> Weights {
        let sets: usize = SELS.iter().sum();
        Weights {
            wa: vec![W0 as W; ROWS * WB],
            ws: vec![0.0; sets * ROWS],
            ga: vec![0.0; ROWS * WB],
            gs: vec![0.0; sets * ROWS],
            esc: vec![[0.0; 2]; (KINDS.len() + 1) * EB],
        }
    }

    fn bytes(&self) -> usize {
        (self.wa.len() + self.ws.len() + self.ga.len() + self.gs.len() + 2 * self.esc.len()) * 4
    }
}

/// All that is held: the index, the tables counted over it, the counts of its bytes and what
/// they give, and the weights learned by reading some of it again.
#[derive(Clone, Debug)]
pub struct Held {
    ix: Index,
    tape: Store,
    c0: [u32; BYTES],
    chunks: u32,
    /// The counts' logarithms (each byte one half more); the blend's shortest order, and its
    /// logarithms.
    l0: [f64; BYTES],
    p0: [f64; BYTES],
    lp0: [f64; BYTES],
    /// The logarithms of 0 to 4095 (that of 0 is 1's).
    lnint: Vec<f64>,
    start: Weights,
}

/// What the sight `k` sees before the byte at `scan.at` of `t`.
fn sight(scan: &Scan, k: Tab, t: &[u8]) -> u64 {
    let at = scan.at;
    let sym = |back: usize| -> u64 { if at >= back { u64::from(t[at - back]) } else { 256 } };
    let tok = scan.tok();
    match k {
        Tab::Tok => mix(0x400, tok),
        Tab::Wp => mix(mix(mix(0x500, scan.prev), scan.gap), scan.word),
        Tab::Line => {
            let from = scan.line.max(at.saturating_sub(32));
            t[from..at].iter().fold(0xb00, |h, &b| mix(h, u64::from(b)))
        }
        Tab::Wf => mix(mix(0x700, scan.first), tok),
        Tab::Ind => {
            let h = mix(0xc00, u64::from(scan.indent.min(40)));
            let h = mix(h, u64::from(scan.indent_above.min(40)));
            let h = mix(h, u64::from(scan.tail_above));
            if scan.blank { mix(h, 1) } else { mix(mix(h, 2), sym(1)) }
        }
        Tab::Abv => {
            let col = at - scan.line;
            let above = |c: usize| match scan.line > 0 && c < scan.above_len {
                true => u64::from(t[scan.above + c]),
                false => 257,
            };
            mix(mix(mix(0xd00, above(col)), above(col + 1)), sym(1))
        }
        Tab::St3 => {
            let state = u64::from(scan.comment) * 2 + u64::from(scan.quote);
            (1..=3).fold(mix(0xe00, state), |h, j| mix(h, sym(j)))
        }
        Tab::Dw => {
            let h = mix(0xf00, u64::from(scan.indent.min(31)));
            mix(mix(h, u64::from(scan.depth.min(15))), tok)
        }
        Tab::Marks => mix(mix(0x1300, scan.marks), tok),
        Tab::Shape => mix(mix(mix(0x1600, scan.first), scan.shape), tok),
        Tab::Call => {
            let d = (scan.depth as usize).min(7);
            let h = match scan.depth {
                0 => 0x1800,
                _ => mix(mix(0x1801, scan.callee[d]), u64::from(scan.commas[d])),
            };
            mix(h, tok)
        }
    }
}

impl Held {
    /// All that `chunks` hold (each a text, of less than [`crate::index::MOST`] bytes),
    /// indexed and counted, and the weights learned by reading about [`WARM`] bytes of them
    /// again, each as if never seen and with all else held.
    pub fn new(chunks: &[&[u8]]) -> Held {
        Held::with(chunks, crate::index::MOST, 1)
    }

    /// [`Held::new`] of text of any length: indexed in shards of `most` bytes at most (as many
    /// as [`crate::index::MOST`]), sorted on `threads` threads. What it then reads is the same
    /// to the bit however the text is cut into shards, and whatever the threads: a library's
    /// counts add.
    pub fn with(chunks: &[&[u8]], most: usize, threads: usize) -> Held {
        let ix = Index::with(chunks, most, threads);
        let lnint = (0..4096u32).map(|i| fx::ln(f64::from(i.max(1)))).collect();
        let mut held = Held {
            ix,
            tape: Store::new(1024),
            c0: [0; BYTES],
            chunks: 0,
            l0: [0.0; BYTES],
            p0: [0.0; BYTES],
            lp0: [0.0; BYTES],
            lnint,
            start: Weights::new(),
        };
        let n = held.ix.chunks();
        for i in 0..n {
            let chunk = held.ix.chunk(i).to_vec();
            held.count(&chunk, true);
        }
        held.refresh();
        let all: usize = (0..n).map(|i| held.ix.chunk(i).len()).sum();
        let mut r = Reader::new(&held);
        for i in (0..n).step_by((all / WARM).max(1)) {
            let chunk = held.ix.chunk(i).to_vec();
            held.count(&chunk, false);
            held.refresh();
            r.again(&held, i);
            for &b in &chunk {
                r.came(&held, b, true);
            }
            r.end();
            held.count(&chunk, true);
            held.refresh();
        }
        held.tape.trim();
        held.start = r.w;
        held
    }

    /// Counts `chunk` into the counts of bytes and the tables over all that is held, or takes it
    /// out again (`add` false).
    fn count(&mut self, chunk: &[u8], add: bool) {
        let mut scan = Scan::start();
        for &b in chunk {
            for k in KINDS.iter().filter(|k| scan.word_len <= k.upto) {
                if let What::Table(t, true) = k.what {
                    let key = key(sight(&scan, t, chunk));
                    match add {
                        true => self.tape.add(key, b),
                        false => self.tape.remove(key, b),
                    }
                }
            }
            let c = &mut self.c0[usize::from(b)];
            *c = if add { *c + 1 } else { c.saturating_sub(1) };
            scan.step(chunk);
        }
        self.chunks = if add { self.chunks + 1 } else { self.chunks.saturating_sub(1) };
    }

    /// The counts' rows, from the counts.
    fn refresh(&mut self) {
        let counted: f64 = self.c0.iter().map(|c| f64::from(*c)).sum();
        let n = counted + 0.5 * BYTES as f64;
        for (l, c) in self.l0.iter_mut().zip(&self.c0) {
            *l = fx::ln((f64::from(*c) + 0.5) / n);
        }
        // The blend's shortest order, as `tiny::Ngram::spread` has it: every byte counted and
        // one end token a text, over 257 tokens.
        let total = counted + f64::from(self.chunks);
        let kinds =
            self.c0.iter().filter(|c| **c > 0).count() as f64 + f64::from(self.chunks.min(1));
        let all = (total + kinds).max(1.0);
        for x in 0..BYTES {
            self.p0[x] = match total > 0.0 {
                true => kinds / all / 257.0 + f64::from(self.c0[x]) / all,
                false => 1.0 / 257.0,
            };
            self.lp0[x] = fx::ln(self.p0[x]);
        }
    }

    /// The bytes it takes, as built.
    pub fn bytes(&self) -> usize {
        self.ix.bytes() + self.tape.bytes() + self.lnint.capacity() * 8 + self.start.bytes()
    }

    /// How many shards its index is in.
    pub fn shards(&self) -> usize {
        self.ix.shards()
    }

    /// The bytes it holds.
    pub fn held(&self) -> usize {
        (0..self.ix.chunks()).map(|i| self.ix.chunk(i).len()).sum()
    }

    fn ln_of(&self, c: f64) -> f64 {
        let i = c as usize;
        if c == i as f64 && i < self.lnint.len() { self.lnint[i] } else { fx::ln(c) }
    }
}

/// A sight looked at: how often it was seen, where what followed it is in the lists, how it
/// stands to the next longer run, its row (1 and up), how long its run is, and where its
/// escapes are counted.
#[derive(Clone, Copy, Debug)]
struct Hit {
    n: u32,
    from: usize,
    to: usize,
    rel: usize,
    row: usize,
    depth: usize,
    esc: usize,
}

/// A row that gave something: its row, its bucket, where its escapes are counted (none:
/// `usize::MAX`), and where what it added to each byte is.
#[derive(Clone, Copy, Debug)]
struct Act {
    row: usize,
    wb: usize,
    eb: usize,
    from: usize,
    to: usize,
}

/// One reading: its weights, where the text stands, and room for the byte about to come.
#[derive(Clone, Debug)]
pub struct Reader {
    pub(crate) w: Weights,
    here: Here,
    /// The tables of the text so far, and the text's part of the tables over all held.
    near: Store,
    more: Store,
    scan: Scan,
    text: Vec<u8>,
    begun: bool,
    again: bool,
    given: bool,
    /// Each sight's first row, and the runs of a set length over all held and over the text,
    /// shortest first.
    base: [usize; KINDS.len()],
    chain: [Vec<usize>; 2],
    // From the chances given to the byte that then comes.
    lists: Vec<(u8, u32)>,
    spare: Vec<(u8, u32)>,
    memo: Vec<(usize, Src, usize, usize, u32)>,
    hits: Vec<Hit>,
    keys: Vec<(u32, bool)>,
    order: Vec<usize>,
    act: Vec<Act>,
    deltas: Vec<(u8, f64)>,
    sel: [usize; SELS.len()],
    pr0: [f64; BYTES],
    lr0: [f64; BYTES],
    ex: [f64; BYTES],
    touched: Vec<u8>,
    p: [f64; BYTES],
}

impl Reader {
    /// A reading of `held` from its weights' start.
    pub fn new(held: &Held) -> Reader {
        let mut base = [0; KINDS.len()];
        let mut at = 1;
        for (b, k) in base.iter_mut().zip(&KINDS) {
            *b = at;
            at += k.classes;
        }
        let chain = [Tape, Now].map(|src| {
            let mut c: Vec<(u16, usize)> = (0..KINDS.len())
                .filter_map(|i| match KINDS[i].what {
                    What::Run(s, O(n)) if s == src => Some((n, i)),
                    _ => None,
                })
                .collect();
            c.sort_unstable();
            c.into_iter().map(|c| c.1).collect()
        });
        Reader {
            w: held.start.clone(),
            here: Here::default(),
            near: Store::new(1024),
            more: Store::new(1024),
            scan: Scan::start(),
            text: Vec::new(),
            begun: false,
            again: false,
            given: false,
            base,
            chain,
            lists: Vec::new(),
            spare: Vec::new(),
            memo: Vec::new(),
            hits: Vec::new(),
            keys: Vec::new(),
            order: Vec::new(),
            act: Vec::new(),
            deltas: Vec::new(),
            sel: [0; SELS.len()],
            pr0: [0.0; BYTES],
            lr0: [0.0; BYTES],
            ex: [0.0; BYTES],
            touched: Vec::new(),
            p: [0.0; BYTES],
        }
    }

    /// Chunk `i` of what is held is read again, as if never seen.
    fn again(&mut self, held: &Held, i: usize) {
        self.end();
        self.here.again(&held.ix, i);
        (self.begun, self.again) = (true, true);
    }

    /// The text being read so far.
    pub fn text(&self) -> &[u8] {
        &self.text
    }

    /// What followed the last `d` bytes in `src`, onto the lists (once for each `d` and `src`).
    fn look(&mut self, held: &Held, d: usize, src: Src) -> (u32, usize, usize) {
        if d == 0 || d > self.here.deep() {
            return (0, 0, 0);
        }
        if let Some(m) = self.memo.iter().find(|m| m.0 == d && m.1 == src) {
            return (m.4, m.2, m.3);
        }
        let from = self.lists.len();
        let n = self.here.hist(&held.ix, d, src, &mut self.lists);
        let to = self.lists.len();
        self.memo.push((d, src, from, to, n));
        (n, from, to)
    }

    /// What followed the sight `key` in its table, onto the lists: over all held (with this
    /// text's part), or in this text only.
    fn tabled(&mut self, held: &Held, key: u32, all: bool) -> u32 {
        if !all {
            return self.near.pairs(key, &mut self.lists);
        }
        let from = self.lists.len();
        let mut n = held.tape.pairs(key, &mut self.lists);
        if self.more.is_empty() {
            return n;
        }
        self.spare.clear();
        n += self.more.pairs(key, &mut self.spare);
        if self.spare.is_empty() {
            return n;
        }
        // Both in the bytes' order: merged, each byte once.
        let ours: Vec<(u8, u32)> = self.lists.drain(from..).collect();
        let (mut i, mut j) = (0, 0);
        while i < ours.len() || j < self.spare.len() {
            let (a, b) = (ours.get(i), self.spare.get(j));
            let next = match (a, b) {
                (Some(x), Some(y)) if x.0 == y.0 => {
                    (i, j) = (i + 1, j + 1);
                    (x.0, x.1 + y.1)
                }
                (Some(x), Some(y)) if x.0 < y.0 => {
                    i += 1;
                    *x
                }
                (Some(x), None) => {
                    i += 1;
                    *x
                }
                (_, Some(y)) => {
                    j += 1;
                    *y
                }
                (None, None) => break,
            };
            self.lists.push(next);
        }
        n
    }

    /// How far back `depth` looks, where the text stands.
    fn reach(&self, src: Src, depth: Depth) -> usize {
        let at = self.text.len();
        let s = &self.scan;
        let back = |from: usize| if from == NONE { 0 } else { at - from + 1 };
        let d = match depth {
            O(n) => usize::from(n),
            Longest => self.here.longest(src),
            Word => back(if s.in_word { s.word_start } else { s.gap_start }),
            Prev => back(s.prev_start),
            Prev2 => back(s.prev2_start),
            Depth::Line => back(s.line),
            Above => {
                if s.line > 0 {
                    back(s.above)
                } else {
                    0
                }
            }
            Open => {
                let o = s.open_at[(s.depth as usize).min(7)];
                if s.depth == 0 || o == NONE {
                    0
                } else {
                    // With the word before the bracket, if one stands there.
                    let mut from = o;
                    while from > 0 && wordy(self.text[from - 1]) && o - from < 24 {
                        from -= 1;
                    }
                    back(from)
                }
            }
        };
        d.min(at + 1)
    }

    /// Looks every sight up, where the text stands.
    fn gather(&mut self, held: &Held) {
        self.here.locate(&held.ix);
        self.lists.clear();
        self.memo.clear();
        self.hits.clear();
        self.keys.clear();
        for (i, k) in KINDS.iter().enumerate() {
            let (n, from, to, d) = match k.what {
                What::Run(src, depth) => {
                    let d = self.reach(src, depth);
                    let (n, from, to) = self.look(held, d, src);
                    (n, from, to, d)
                }
                What::Table(t, all) => {
                    let from = self.lists.len();
                    let mut n = 0;
                    if self.scan.word_len > k.upto {
                        self.keys.push((0, all));
                    } else {
                        let key = key(sight(&self.scan, t, &self.text));
                        self.keys.push((key, all));
                        n = self.tabled(held, key, all);
                    }
                    (n, from, self.lists.len(), 0)
                }
            };
            let row = self.base[i] + dclass(d, k.classes);
            self.hits.push(Hit { n, from, to, rel: 0, row, depth: d, esc: i + 1 });
        }
        self.blend(held);
        // The runs of each source, shortest first: how each stands to the next longer one.
        for src in [Tape, Now] {
            self.order.clear();
            for (i, k) in KINDS.iter().enumerate() {
                if matches!(k.what, What::Run(s, _) if s == src) && self.hits[i].n > 0 {
                    self.order.push(i);
                }
            }
            let hits = &self.hits;
            self.order.sort_by_key(|&i| (hits[i].depth, i));
            for w in 1..self.order.len() {
                let (i, up) = (self.order[w - 1], self.order[w]);
                self.hits[i].rel = if self.hits[up].n >= self.hits[i].n { 2 } else { 1 };
            }
        }
        let seen = |c: &[usize]| c.iter().filter(|&&i| self.hits[i].n > 0).count();
        let s = &self.scan;
        self.sel = [
            seen(&self.chain[0]),
            seen(&self.chain[1]),
            s.state(),
            if s.first == 0 { 0 } else { 1 + (s.first >> 40) as usize % 16 },
            (s.word_len as usize).min(6),
            match self.text.last() {
                None => 0,
                Some(b'a'..=b'z' | b'_') => 1,
                Some(b'A'..=b'Z') => 2,
                Some(b'0'..=b'9') => 3,
                Some(b' ' | b'\t') => 4,
                Some(b'\n') => 5,
                Some(b'"') => 6,
                Some(b'(' | b'[' | b'{') => 7,
                Some(b')' | b']' | b'}') => 8,
                Some(_) => 9,
            },
        ];
    }

    /// The blend: the chance of each byte by the shortest runs blended as `tiny::Ngram::spread`
    /// blends them (each longer run seen n times with m kinds of byte after it gives what it
    /// counted n parts in n + m, and the shorter ones the rest), over 257 tokens, floored.
    fn blend(&mut self, held: &Held) {
        let mut seen = [(0.0, 0.0, 0usize, 0usize); 2];
        let mut orders = 0;
        for k in 1..=2 {
            if k > self.text.len() + 1 {
                break;
            }
            let (n, from, to) = self.look(held, k, Tape);
            if n == 0 {
                break;
            }
            let all = f64::from(n) + (to - from) as f64;
            seen[orders] = ((to - from) as f64 / all, 1.0 / all, from, to);
            orders += 1;
        }
        let mut left = 1.0;
        for &(part, inv, from, to) in seen[..orders].iter().rev() {
            for &(b, c) in &self.lists[from..to] {
                let x = usize::from(b);
                if self.ex[x] == 0.0 {
                    self.touched.push(b);
                }
                self.ex[x] += f64::from(c) * inv * left;
            }
            left *= part;
        }
        let (ln_left, least) = (fx::ln(left), fx::ln(1e-9));
        for x in 0..BYTES {
            self.pr0[x] = (held.p0[x] * left).max(1e-9);
            self.lr0[x] = (held.lp0[x] + ln_left).max(least);
        }
        for &b in &self.touched {
            let x = usize::from(b);
            self.pr0[x] = (held.p0[x] * left + self.ex[x]).max(1e-9);
            self.lr0[x] = fx::ln(self.pr0[x]);
            self.ex[x] = 0.0;
        }
        self.touched.clear();
    }

    /// Row `row`'s weight in bucket `wb`, where the text stands.
    fn weight(&self, row: usize, wb: usize) -> f64 {
        let mut w = f64::from(self.w.wa[row * WB + wb]);
        let mut set = 0;
        for (sel, size) in self.sel.iter().zip(SELS) {
            w += f64::from(self.w.ws[(set + sel) * ROWS + row]);
            set += size;
        }
        w
    }

    /// Every weight of `row` in bucket `wb` moves down the slope `g`.
    fn bump(&mut self, row: usize, wb: usize, g: f64) {
        let step = |w: &mut W, sum: &mut W| {
            let all = f64::from(*sum) + g * g;
            *sum = all as W;
            *w = (f64::from(*w) - RATE * g / (all + 1e-12).sqrt()).clamp(-2.0, 6.0) as W;
        };
        step(&mut self.w.wa[row * WB + wb], &mut self.w.ga[row * WB + wb]);
        let mut set = 0;
        for (sel, size) in self.sel.iter().zip(SELS) {
            let at = (set + sel) * ROWS + row;
            step(&mut self.w.ws[at], &mut self.w.gs[at]);
            set += size;
        }
    }

    /// The chance of each next byte, where the text stands: 256 that sum to one.
    pub fn chances(&mut self, held: &Held) -> &[f64; BYTES] {
        if self.given {
            return &self.p;
        }
        if !self.begun {
            self.here.begin(&held.ix);
            self.begun = true;
        }
        self.gather(held);
        let mut s = [0.0f64; BYTES];
        let (w0, wb) = (self.weight(0, 0), self.weight(BLEND, 0));
        for ((s, l), b) in s.iter_mut().zip(&held.l0).zip(&self.lr0) {
            *s = w0 * l + wb * b;
        }
        self.act.clear();
        self.deltas.clear();
        for h in 0..self.hits.len() {
            let hit = self.hits[h];
            if hit.n == 0 {
                continue;
            }
            let m = hit.to - hit.from;
            let eb = hit.esc * EB + hit.rel * EN * EM + en(hit.n) * EM + em(m);
            let wb = hit.rel * WN * WM + wn(hit.n) * WM + wm(m);
            let (n, mf) = (f64::from(hit.n), m as f64);
            let [esc, vis] = self.w.esc[eb].map(f64::from);
            let e = ((esc + K_ESC * mf / (n + mf)) / (vis + K_ESC)).clamp(1e-6, 1.0 - 1e-6);
            let base =
                fx::ln(1.0 - e) - fx::ln(e) + held.ln_of((BYTES - m).max(1) as f64) - held.ln_of(n);
            // The sight's own row.
            let w = self.weight(hit.row, wb);
            let from = self.deltas.len();
            for i in hit.from..hit.to {
                let (b, c) = self.lists[i];
                let delta = base + held.ln_of(f64::from(c));
                s[usize::from(b)] += w * delta;
                self.deltas.push((b, delta));
            }
            self.act.push(Act { row: hit.row, wb, eb, from, to: self.deltas.len() });
            // What it adds to the blend: ln(1 + c / (m r)) for each byte it counted, r the
            // blend's chance of it; nothing for the others.
            let row = BLEND + hit.row;
            let w = self.weight(row, wb);
            let from = self.deltas.len();
            for i in hit.from..hit.to {
                let (b, c) = self.lists[i];
                let delta = fx::ln(1.0 + f64::from(c) / (mf * self.pr0[usize::from(b)]));
                s[usize::from(b)] += w * delta;
                self.deltas.push((b, delta));
            }
            self.act.push(Act { row, wb, eb: usize::MAX, from, to: self.deltas.len() });
        }
        let top = s.iter().fold(f64::MIN, |a, b| a.max(*b));
        let mut all = 0.0;
        for s in &mut s {
            // (A byte so far under the likeliest is left to the floor below.)
            *s = if *s - top < -60.0 { 0.0 } else { fx::exp(*s - top) };
            all += *s;
        }
        for (p, s) in self.p.iter_mut().zip(&s) {
            *p = (s / all + FLOOR) / (1.0 + FLOOR * BYTES as f64);
        }
        self.given = true;
        &self.p
    }

    /// `byte` came, after the chances, and the text goes on. Given (`teach`), the weights move
    /// and it is counted where the text is; drawn, it is only read past: what is written is not
    /// taken for what was seen, or a reader would write what it wrote again and again.
    pub fn came(&mut self, held: &Held, byte: u8, teach: bool) {
        self.chances(held);
        let c = usize::from(byte);
        if teach {
            let slope = |l: &[f64; BYTES], p: &[f64; BYTES]| {
                p.iter().zip(l).map(|(p, l)| p * l).sum::<f64>() - l[c]
            };
            let (g0, gb) = (slope(&held.l0, &self.p), slope(&self.lr0, &self.p));
            self.bump(0, 0, g0);
            self.bump(BLEND, 0, gb);
            for i in 0..self.act.len() {
                let a = self.act[i];
                let (mut g, mut hit) = (0.0, false);
                for &(b, d) in &self.deltas[a.from..a.to] {
                    g += self.p[usize::from(b)] * d;
                    if b == byte {
                        g -= d;
                        hit = true;
                    }
                }
                self.bump(a.row, a.wb, g);
                if let Some(e) = self.w.esc.get_mut(a.eb) {
                    e[1] += 1.0;
                    if !hit {
                        e[0] += 1.0;
                    }
                }
            }
        }
        for &(key, all) in self.keys.iter().filter(|k| teach && k.0 != 0) {
            if all { self.more.add(key, byte) } else { self.near.add(key, byte) }
        }
        match self.again {
            true => self.here.step(&held.ix),
            false => self.here.push(&held.ix, byte, teach),
        }
        self.text.push(byte);
        self.scan.step(&self.text);
        self.given = false;
    }

    /// The text ended: the next begins, the weights as they are.
    pub fn end(&mut self) {
        self.here.end();
        self.near.clear();
        self.more.clear();
        self.scan = Scan::start();
        self.text.clear();
        (self.begun, self.again, self.given) = (false, false, false);
    }

    /// The bytes it takes, as it stands.
    pub fn bytes(&self) -> usize {
        self.w.bytes() + self.here.bytes() + self.near.bytes() + self.more.bytes()
    }
}
