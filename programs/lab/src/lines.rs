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
/// ([`SURE`]), and elsewhere the model's, by bytes. The last is no way of writing but their
/// ceiling: the node's byte or the model's, whichever is right, which no choosing between the
/// two byte by byte can pass.
pub const WAYS: [&str; 10] = [
    "model",
    "node",
    "pair",
    "pair, stops too",
    "model, by bytes",
    "the same, stops too",
    "node if 0.5 sure",
    "node if 0.8 sure",
    "node if 0.95 sure",
    "whichever is right",
];

/// For each byte of a text, whether each way would have written it; and whether a token of the
/// model's own cut ends after it.
pub type Hits = Vec<([bool; WAYS.len()], bool)>;

fn best(row: &[f64]) -> usize {
    (0..row.len()).max_by(|a, b| row[*a].total_cmp(&row[*b])).unwrap_or(0)
}

/// What each way would have written at each byte of `t`, whose `rows` are the node's. Of what
/// the model listed at a place, only what has `least` of the likeliest's chance is gone by: only
/// that crosses a link. `pair` learns what follows each token, and nothing of what came.
pub fn hits(pair: &mut Pair, t: &Text, least: f64) -> Hits {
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

/// `text` in pieces of whole lines, each of `most` bytes at most unless one line is longer: all
/// of it, in order.
pub fn pieces(text: &str, most: usize) -> Vec<&str> {
    let (mut out, mut from, mut at) = (Vec::new(), 0, 0);
    for line in text.split_inclusive('\n') {
        if at > from && at + line.len() - from > most {
            out.push(&text[from..at]);
            from = at;
        }
        at += line.len();
    }
    if at > from {
        out.push(&text[from..at]);
    }
    out
}
