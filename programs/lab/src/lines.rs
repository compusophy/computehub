//! Lines: what each way of writing would have written at every place of a text, the text before
//! it given, and a text by its lines.
//!
//! Bits say how likely a reader held what came; a person who asks for the rest of a line gets
//! what the writer thought likeliest, and a line is right only if every token of it is. So this
//! counts lines: it is what going on from a line's start by the likeliest token each time would
//! write, and it needs no pass of the model beyond its lists.

use loom::pair::Pair;

use crate::model::{Text, first};

const BYTES: usize = 256;

/// How sure of a byte the node is to be to write it by itself, in the ways that let it: its
/// likeliest byte's chance.
pub const SURE: [f64; 3] = [0.5, 0.8, 0.95];

/// The ways of writing compared. Three let the node write: its byte where it is so sure
/// ([`SURE`]), and elsewhere the model's, by bytes. Two choose between the node's byte and the
/// model's where they differ: the surer one's; the one's that was right more often when each
/// was so sure ([`Chooser`]); the same, told also how long a run the node knows before the
/// place; the node's wherever that run is [`COPY`] bytes or more, for then it reads a copy;
/// the one's that was right at the last places they differed ([`LATELY`]); and the node's where
/// both hold, a copy and lately right. The last is no way of writing but their ceiling:
/// whichever is right, which no choosing between the two byte by byte can pass.
pub const WAYS: [&str; 16] = [
    "model",
    "node",
    "pair",
    "pair, stops too",
    "model, by bytes",
    "the same, stops too",
    "node if 0.5 sure",
    "node if 0.8 sure",
    "node if 0.95 sure",
    "the surer one's",
    "by who was right",
    "the same, runs too",
    "node where it copies",
    "who was right lately",
    "a copy, lately right",
    "whichever is right",
];

/// What is kept, at each place the two differ, of the tally of who was right at those before
/// it: the last ten or so count.
pub const LATELY: f64 = 0.9;

/// How long a run the node is to know before a place to be taken to be reading a copy.
pub const COPY: u32 = 32;

/// Where a band of how long a run the node knows before a place ends.
const RUNS: [u32; 5] = [8, 16, 32, 64, 128];

/// Where a band of how sure a writer is of its likeliest byte ends.
const BANDS: [f64; 6] = [0.3, 0.5, 0.7, 0.85, 0.95, 0.99];

/// Whose byte to write where the node's and the model's differ, learned from who was right: for
/// each band of how sure each was, the times the node's byte came and the times the model's
/// did. It learns as it reads, a byte after it chose.
#[derive(Clone)]
pub struct Chooser {
    seen: Vec<[u32; 2]>,
    /// The times the node's byte came less the times the model's did, at the places they
    /// differed, the later counting more ([`LATELY`]).
    lately: f64,
}

impl Default for Chooser {
    fn default() -> Chooser {
        let sure = BANDS.len() + 1;
        Chooser { seen: vec![[0; 2]; (RUNS.len() + 2) * sure * sure], lately: 0.0 }
    }
}

impl Chooser {
    /// The band of a place: how sure each is, and how long a run the node knows before it
    /// (`run`), if that is told.
    fn band(run: Option<u32>, node: f64, model: f64) -> usize {
        let sure = |s: f64| BANDS.iter().filter(|b| s >= **b).count();
        let run = run.map_or(0, |r| 1 + RUNS.iter().filter(|x| r >= **x).count());
        (run * (BANDS.len() + 1) + sure(node)) * (BANDS.len() + 1) + sure(model)
    }

    /// Whether to write the node's byte, the node `node` sure of its own and the model `model`
    /// of its: whose was right more often in this band when they differed, and where that is
    /// even, the surer one's.
    pub fn node(&self, run: Option<u32>, node: f64, model: f64) -> bool {
        let [n, m] = self.seen[Self::band(run, node, model)];
        if n == m { node > model } else { n > m }
    }

    /// The two differed in this band, and the node's byte `knows` came or did not, and the
    /// model's.
    pub fn learn(&mut self, run: Option<u32>, node: f64, model: f64, knows: bool, by_bytes: bool) {
        let seen = &mut self.seen[Self::band(run, node, model)];
        *seen = [seen[0] + u32::from(knows), seen[1] + u32::from(by_bytes)];
    }
}

/// For each byte of a text, whether each way would have written it; and whether a token of the
/// model's own cut ends after it.
pub type Hits = Vec<([bool; WAYS.len()], bool)>;

fn best(row: &[f64]) -> usize {
    (0..row.len()).max_by(|a, b| row[*a].total_cmp(&row[*b])).unwrap_or(0)
}

/// What each way would have written at each byte of `t`, whose `rows` are the node's. Of what
/// the model listed at a place, only what has `least` of the likeliest's chance is gone by: only
/// that crosses a link. `pair` learns what follows each token, and nothing of what came;
/// `chooser` learns who was right, after it chose.
pub fn hits(pair: &mut Pair, chooser: &mut Chooser, t: &Text, least: f64) -> Hits {
    let (mut out, mut at): (Hits, usize) = (Vec::new(), 0);
    let mut row = vec![0.0; BYTES];
    for (i, s) in t.tokens.iter().enumerate() {
        let all = first(&s.list, usize::MAX);
        if i > 0 {
            let before = t.tokens[i - 1].len;
            pair.followed(&t.bytes[at - before..at], &all);
        }
        let top = all.iter().filter(|x| !x.0.is_empty()).fold(0.0f64, |m, x| m.max(x.1));
        let list: Vec<_> =
            all.iter().copied().filter(|x| !x.0.is_empty() && x.1 >= least * top).collect();
        let came = &t.bytes[at..at + s.len];
        let likeliest = list.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(&b""[..], |x| x.0);
        for j in 0..s.len {
            let (byte, node) = (usize::from(came[j]), &t.rows[(at + j) * BYTES..][..BYTES]);
            let stop = pair.next(&list, &came[..j], node, &mut row);
            let pair_ = best(&row) == byte && row[byte] > 0.0;
            // The model alone, a byte at a time: the same walk by its own chances.
            let place = |b: usize| -> f64 {
                let on = |x: &&(&[u8], f64)| {
                    x.0.starts_with(&came[..j]) && x.0.get(j) == Some(&(b as u8))
                };
                list.iter().filter(on).map(|x| x.1).sum()
            };
            let model: Vec<f64> = (0..BYTES).map(place).collect();
            // By the model alone, the chance that the token is `word` where it begins with it.
            let ends = |word: &[u8]| -> f64 {
                let on = list.iter().filter(|x| x.0.starts_with(word));
                let own = list.iter().filter(|x| x.0 == word).map(|x| x.1).sum::<f64>();
                own / on.map(|x| x.1).sum::<f64>().max(1e-300)
            };
            let by_bytes = best(&model) == byte && model[byte] > 0.0;
            let (knows, top) = (best(node) == byte, node[best(node)]);
            let sure = |least: f64| if top >= least { knows } else { by_bytes };
            // How sure the model is of its own likeliest byte here, and whether the two differ.
            let own = model[best(&model)] / model.iter().sum::<f64>().max(1e-300);
            let differ = best(&model) != best(node);
            let surer = if differ && top > own { knows } else { by_bytes };
            let run = t.known.get(at + j).copied();
            let choose = |run: Option<u32>| -> bool {
                if differ && chooser.node(run, top, own) { knows } else { by_bytes }
            };
            let (chose, by_runs) = (choose(None), choose(run));
            let copies = differ && run.unwrap_or(0) >= COPY;
            let lately = chooser.lately;
            let recent = differ && (lately > 0.0 || (lately == 0.0 && top > own));
            let both = if copies && lately >= 0.0 { knows } else { by_bytes };
            let (copies, recent) =
                (if copies { knows } else { by_bytes }, if recent { knows } else { by_bytes });
            if differ {
                let came = f64::from(u8::from(knows)) - f64::from(u8::from(by_bytes));
                chooser.lately = LATELY * lately + came;
                chooser.learn(None, top, own, knows, by_bytes);
                chooser.learn(run, top, own, knows, by_bytes);
            }
            let hit = [
                likeliest == came,
                knows,
                pair_,
                pair_ && (j == 0 || stop <= 0.5),
                by_bytes,
                by_bytes && (j == 0 || ends(&came[..j]) <= 0.5),
                sure(SURE[0]),
                sure(SURE[1]),
                sure(SURE[2]),
                surer,
                chose,
                by_runs,
                copies,
                recent,
                both,
                knows || by_bytes,
            ];
            out.push((hit, j + 1 == s.len));
        }
        // The stop after the token's last byte.
        let node = t.rows.get((at + s.len) * BYTES..).and_then(|r| r.get(..BYTES));
        if let (Some(node), Some(last)) = (node, out.last_mut()) {
            last.0[3] &= pair.next(&list, came, node, &mut row) > 0.5;
            let own = list.iter().filter(|x| x.0 == came).map(|x| x.1).sum::<f64>();
            let on = list.iter().filter(|x| x.0.starts_with(came)).map(|x| x.1).sum::<f64>();
            last.0[5] &= own > 0.5 * on;
        }
        at += s.len;
    }
    out
}

/// The fewest bytes of an offer, and the most.
pub const OFFER: usize = 3;
const OFFERED: usize = 120;

/// What a person writing a text is spared by a node that offers what comes next: the offers it
/// made, those that were right, the keys they spared, and the bytes of the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub offers: usize,
    pub right: usize,
    pub spared: usize,
    pub bytes: usize,
}

impl std::ops::AddAssign for Keys {
    fn add_assign(&mut self, k: Keys) {
        self.offers += k.offers;
        self.right += k.right;
        self.spared += k.spared;
        self.bytes += k.bytes;
    }
}

/// A person writes `text` a key a byte, beside a node whose rows are `rows` (256 chances before
/// each byte). Where they stand the node offers its likeliest bytes for as long as each has
/// `least` or more, to the line's end at most. An offer of [`OFFER`] bytes or more that is right
/// to its end is taken with one key and spares the rest; one with a wrong byte in it is passed
/// over, and counted once however long it stays and however short it may have been (so the
/// share of offers that are right is no less than said). The node's rows are those along the
/// true text, which is what it sees as the person goes on.
pub fn keys(text: &[u8], rows: &[f64], least: f64) -> Keys {
    let mut keys = Keys { bytes: text.len(), ..Keys::default() };
    let (mut at, mut missed) = (0, usize::MAX);
    while at < text.len() {
        let (mut to, mut wrong) = (at, false);
        while to < text.len() && to - at < OFFERED {
            let row = &rows[to * BYTES..][..BYTES];
            let top = best(row);
            if row[top] < least {
                break;
            }
            if top != usize::from(text[to]) {
                wrong = true;
                break;
            }
            to += 1;
            if text[to - 1] == b'\n' {
                break;
            }
        }
        if wrong {
            keys.offers += usize::from(missed != to);
            missed = to;
            at += 1;
        } else if to - at >= OFFER {
            keys.offers += 1;
            keys.right += 1;
            keys.spared += to - at - 1;
            at = to;
        } else {
            at += 1;
        }
    }
    keys
}

/// The runs of bytes of `text` that `part` keeps together, none of only blanks: its lines, by
/// what is no line's end; its words, by what a word is made of.
pub fn stretches(text: &[u8], part: impl Fn(u8) -> bool) -> Vec<(usize, usize)> {
    let (mut out, mut from) = (Vec::new(), 0);
    for at in 0..=text.len() {
        if at == text.len() || !part(text[at]) {
            if text[from..at].iter().any(|b| !b.is_ascii_whitespace()) {
                out.push((from, at));
            }
            from = at + 1;
        }
    }
    out
}
