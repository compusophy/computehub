//! A method: a card that is a small program, not a network. It says what to look at before a
//! byte (the word being written, the first word of the line, how deep the brackets are, the
//! bytes just before) and where to have seen it: in all the text a device learns from, or only
//! earlier in the text being read. Each device counts what followed that sight in its own text,
//! so a method is a few bytes to send and knows, on every device, what that device's text
//! knows: the way to look travels, the knowledge stays.
//!
//! Written, it is its parts joined by `+`, then `@tape` or `@here`: `word+last1@tape` (what
//! follows this much of a word after that byte, anywhere), `prev+word@here` (what followed it
//! earlier in this text: the names already written). A method only sharpens what the device's
//! plain counts say: where it has seen nothing it says what they say, so it cannot do much
//! harm, and it is kept by the rule every card is kept by.

use std::collections::BTreeMap;

use tiny::Rng;

/// The most parts of a method, and the most bytes of its text.
pub const PARTS: usize = 4;
pub const TEXT: usize = 64;
/// The most sights a method's counts hold: past it, new ones are not taken up.
pub const SIGHTS: usize = 400_000;

/// One thing a method looks at before a byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    /// The last 1 to 8 bytes.
    Last(u8),
    /// 1 to 4 bytes, ending 1 to 8 bytes back.
    Skip(u8, u8),
    /// The word being written (letters, digits, `_`), so far.
    Word,
    /// The word before it.
    Prev,
    /// The first word of the line.
    First,
    /// The line so far, its last 24 bytes.
    Line,
    /// How many spaces the line begins with.
    Indent,
    /// How far into the line.
    Column,
    /// How many brackets are open.
    Depth,
    /// Whether a `"` is open on the line.
    Quote,
    /// The last byte that is no space and no part of a word.
    Mark,
}

/// A method: its parts, in order and none twice, and whether it looks only at the text being
/// read (`here`) or at all the text learned from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Method {
    pub parts: Vec<Part>,
    pub here: bool,
}

impl Part {
    fn parse(s: &str) -> Option<Part> {
        let digit = |s: &str, most: u8| s.parse::<u8>().ok().filter(|n| (1..=most).contains(n));
        Some(match s {
            "word" => Part::Word,
            "prev" => Part::Prev,
            "first" => Part::First,
            "line" => Part::Line,
            "indent" => Part::Indent,
            "column" => Part::Column,
            "depth" => Part::Depth,
            "quote" => Part::Quote,
            "mark" => Part::Mark,
            _ => match (s.strip_prefix("last"), s.strip_prefix("skip")) {
                (Some(n), _) => Part::Last(digit(n, 8)?),
                (_, Some(nm)) => {
                    let (n, m) = nm.split_once('.')?;
                    Part::Skip(digit(n, 4)?, digit(m, 8)?)
                }
                _ => return None,
            },
        })
    }

    fn text(self) -> String {
        match self {
            Part::Last(n) => format!("last{n}"),
            Part::Skip(n, m) => format!("skip{n}.{m}"),
            Part::Word => "word".into(),
            Part::Prev => "prev".into(),
            Part::First => "first".into(),
            Part::Line => "line".into(),
            Part::Indent => "indent".into(),
            Part::Column => "column".into(),
            Part::Depth => "depth".into(),
            Part::Quote => "quote".into(),
            Part::Mark => "mark".into(),
        }
    }

    /// A part by chance.
    fn any(rng: &mut Rng) -> Part {
        match rng.below(12) {
            0..=2 => Part::Last(1 + rng.below(5) as u8),
            3 => Part::Skip(1 + rng.below(2) as u8, 1 + rng.below(4) as u8),
            4 => Part::Word,
            5 => Part::Prev,
            6 => Part::First,
            7 => Part::Line,
            8 => Part::Indent,
            9 => Part::Column,
            10 => Part::Depth,
            _ => [Part::Quote, Part::Mark][rng.below(2)],
        }
    }
}

impl Method {
    /// The method `text` writes, if it is one: 1 to [`PARTS`] parts, put in order, none twice.
    pub fn parse(text: &str) -> Option<Method> {
        let (parts, place) = text.split_once('@')?;
        let here = match place {
            "here" => true,
            "tape" => false,
            _ => return None,
        };
        let mut parts: Vec<Part> = parts.split('+').map(Part::parse).collect::<Option<_>>()?;
        parts.sort();
        parts.dedup();
        ((1..=PARTS).contains(&parts.len()) && text.len() <= TEXT).then_some(Method { parts, here })
    }

    /// The method written.
    pub fn text(&self) -> String {
        let parts: Vec<String> = self.parts.iter().map(|p| p.text()).collect();
        parts.join("+") + if self.here { "@here" } else { "@tape" }
    }

    /// The methods a node tries first, each a way of looking that is known to help somewhere.
    pub fn seeds() -> Vec<Method> {
        let texts = [
            "prev+word@here",
            "word@here",
            "word+last1@tape",
            "first+last2@tape",
            "depth+last3@tape",
            "prev+word@tape",
            "line@here",
            "indent+first@tape",
            "mark+word@tape",
            "skip2.2+last1@tape",
        ];
        texts.iter().filter_map(|t| Method::parse(t)).collect()
    }

    /// This method changed a little, by chance: a part more, a part fewer, a part another, or
    /// the other place to look.
    pub fn changed(&self, rng: &mut Rng) -> Method {
        let mut m = self.clone();
        match rng.below(4) {
            0 if m.parts.len() < PARTS => m.parts.push(Part::any(rng)),
            1 if m.parts.len() > 1 => _ = m.parts.remove(rng.below(m.parts.len())),
            2 => m.here = !m.here,
            _ => {
                let at = rng.below(m.parts.len());
                m.parts[at] = Part::any(rng);
            }
        }
        m.parts.sort();
        m.parts.dedup();
        m
    }
}

/// What followed one sight: how often, and how often each byte.
#[derive(Clone, Debug, Default)]
struct Next {
    total: u32,
    by: Vec<(u8, u32)>,
}

/// A method's counts: what followed each sight.
#[derive(Clone, Debug, Default)]
pub struct Counts(BTreeMap<u64, Next>);

impl Counts {
    fn add(&mut self, sight: u64, byte: u8) {
        if self.0.len() >= SIGHTS && !self.0.contains_key(&sight) {
            return;
        }
        let next = self.0.entry(sight).or_default();
        next.total += 1;
        match next.by.binary_search_by_key(&byte, |b| b.0) {
            Ok(at) => next.by[at].1 += 1,
            Err(at) => next.by.insert(at, (byte, 1)),
        }
    }

    /// The chance of `byte` after `sight`, where the plain counts give it `base`: theirs where
    /// the sight is new, else what followed it, the more it was seen the more.
    fn chance(&self, sight: u64, byte: u8, base: f32) -> f32 {
        let Some(next) = self.0.get(&sight) else { return base };
        let kinds = next.by.len() as f32;
        let seen = next.by.binary_search_by_key(&byte, |b| b.0).map_or(0, |at| next.by[at].1);
        (seen as f32 + kinds * base) / (next.total as f32 + kinds)
    }

    /// The chance of every token after `sight`, into `out`, where the plain counts give them
    /// `base`: [`Counts::chance`] of each, all at once (the end token is no byte: only theirs).
    fn spread(&self, sight: u64, base: &[f32], out: &mut [f32]) {
        out.copy_from_slice(base);
        let Some(next) = self.0.get(&sight) else { return };
        let all = next.total as f32 + next.by.len() as f32;
        out.iter_mut().for_each(|p| *p *= next.by.len() as f32 / all);
        for &(b, c) in &next.by {
            out[usize::from(b)] += c as f32 / all;
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

fn wordy(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// A text as a method reads it, a byte at a time: where the line and the word began, the word
/// before and the line's first, the brackets open, whether a quote is, and the last mark.
struct Scan<'a> {
    text: &'a [u8],
    at: usize,
    line: usize,
    word: Option<usize>,
    prev: (usize, usize),
    first: Option<(usize, usize)>,
    depth: u8,
    quote: bool,
    mark: u8,
}

impl<'a> Scan<'a> {
    fn new(text: &'a [u8]) -> Scan<'a> {
        let (at, line, word, prev, first) = (0, 0, None, (0, 0), None);
        Scan { text, at, line, word, prev, first, depth: 0, quote: false, mark: 0 }
    }

    /// The next byte is read.
    fn step(&mut self) {
        let Some(&b) = self.text.get(self.at) else { return };
        if wordy(b) {
            self.word.get_or_insert(self.at);
        } else {
            if let Some(start) = self.word.take() {
                self.prev = (start, self.at);
                self.first.get_or_insert(self.prev);
            }
            match b {
                b'\n' => (self.line, self.first, self.quote) = (self.at + 1, None, false),
                b' ' | b'\t' => {}
                _ => self.mark = b,
            }
            match b {
                b'"' => self.quote = !self.quote,
                b'(' | b'[' | b'{' => self.depth = self.depth.saturating_add(1),
                b')' | b']' | b'}' => self.depth = self.depth.saturating_sub(1),
                _ => {}
            }
        }
        self.at += 1;
    }

    /// What `m` sees here: its parts' sights, hashed together (FNV-1a).
    fn sight(&self, m: &Method) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for &b in bytes.iter().chain(&[0xff]) {
                h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
        };
        let (t, at) = (self.text, self.at);
        let back = |n: usize| &t[at.saturating_sub(n)..at];
        for (k, part) in m.parts.iter().enumerate() {
            eat(&[k as u8]);
            match *part {
                Part::Last(n) => eat(back(n.into())),
                Part::Skip(n, gap) => {
                    let end = at.saturating_sub(gap.into());
                    eat(&t[end.saturating_sub(n.into())..end]);
                }
                Part::Word => eat(self.word.map_or(&[], |w| &t[w..at])),
                Part::Prev => eat(&t[self.prev.0..self.prev.1]),
                Part::First => eat(self.first.map_or(&[], |f| &t[f.0..f.1])),
                Part::Line => eat(&t[self.line.max(at.saturating_sub(24))..at]),
                Part::Indent => {
                    let spaces = t[self.line..at].iter().take_while(|b| **b == b' ').count();
                    eat(&[spaces.min(31) as u8]);
                }
                Part::Column => eat(&[(at - self.line).min(63) as u8]),
                Part::Depth => eat(&[self.depth.min(15)]),
                Part::Quote => eat(&[self.quote.into()]),
                Part::Mark => eat(&[self.mark]),
            }
        }
        h
    }
}

/// The bytes of a window: its tokens but the end token it begins with.
fn bytes(window: &[u32]) -> Vec<u8> {
    window.iter().filter(|t| **t < 256).map(|t| *t as u8).collect()
}

impl Method {
    /// This method's counts over `texts`: what followed each sight in them. A method that looks
    /// only `here` has none to make.
    pub fn count<'a>(&self, texts: impl Iterator<Item = &'a Vec<u8>>) -> Counts {
        let mut counts = Counts::default();
        if self.here {
            return counts;
        }
        for text in texts {
            let mut scan = Scan::new(text);
            for &b in text {
                counts.add(scan.sight(self), b);
                scan.step();
            }
        }
        counts
    }

    /// The chance this method gives each token of each window after its first, in turn: `base`
    /// is what the plain counts give each, `counts` this method's over the text learned from
    /// (for one that looks only `here`, each window is counted as it is read).
    pub fn chances(&self, counts: &Counts, windows: &[Vec<u32>], base: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(base.len());
        let mut base = base.iter().copied();
        for w in windows {
            let text = bytes(w);
            // A window that begins with a byte, not the end token: that byte is only read.
            let skip = usize::from(w.first().is_some_and(|t| *t < 256));
            let mut scan = Scan::new(&text);
            let mut here = Counts::default();
            for (i, &b) in text.iter().enumerate() {
                if i >= skip {
                    let sight = scan.sight(self);
                    let p = base.next().unwrap_or(crate::card::LEAST);
                    let seen = if self.here { &here } else { counts };
                    out.push(seen.chance(sight, b, p).max(crate::card::LEAST));
                    if self.here {
                        here.add(sight, b);
                    }
                } else if self.here {
                    here.add(scan.sight(self), b);
                }
                scan.step();
            }
        }
        out
    }
}

impl Method {
    /// The chance this method gives every token after each token of each window but its last,
    /// in turn, a row of `VOCAB` each: `base` is the plain counts' rows for the same places.
    /// What [`Method::chances`] says of the token that came is in its row.
    pub fn spreads(&self, counts: &Counts, windows: &[Vec<u32>], base: &[f32]) -> Vec<f32> {
        let v = crate::VOCAB;
        let mut out = vec![0.0; base.len()];
        let mut rows = base.chunks_exact(v).zip(out.chunks_exact_mut(v));
        for w in windows {
            let text = bytes(w);
            let skip = usize::from(w.first().is_some_and(|t| *t < 256));
            let mut scan = Scan::new(&text);
            let mut here = Counts::default();
            for (i, &b) in text.iter().enumerate() {
                let sight = scan.sight(self);
                if i >= skip {
                    let Some((base, row)) = rows.next() else { return out };
                    let seen = if self.here { &here } else { counts };
                    seen.spread(sight, base, row);
                }
                if self.here {
                    here.add(sight, b);
                }
                scan.step();
            }
        }
        out
    }
}
