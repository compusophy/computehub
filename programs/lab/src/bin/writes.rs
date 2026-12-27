//! `writes`: the pair writing, offline: a node and a real model choosing each token together
//! ([`loom::pair::Pair::next`]), beside that model alone.
//!
//! `writes hits SEED TRIES OUT CARDS`: over the held-out texts whose lists `served` collected in OUT,
//! what each would have written next at every place, the text before it given: the share of the
//! tokens, words and whole lines each gets right. A line is right only if every token of it is, so
//! this is what a person who asks for the rest of a line gets, and it needs no pass of the model.
//! With `SKIP=0.25` in the environment, only of what comes after the first quarter of each text.
//! The pair first reads the judged texts, as a tab's does, and is asked about the tested ones with
//! its weights as they then stand (and the other way round).
//!
//! `writes pages SEED HELD OUT BYTES near|random`: for each held-out text in HELD (as `held` writes
//! them), the texts of SEED held out nowhere that are nearest its first quarter
//! ([`loom::pages`]), or some at random, up to BYTES of them, the nearest last: what a model is
//! shown before it. A text that shares more than a third of what is held out is a twin of it, and
//! is not shown: finding the same thing written twice would say nothing.
//!
//! `writes alone HELD OUT...`: what the model alone spends on each text of HELD that every OUT
//! has lists for, a column an OUT: bits a byte, then the share of the lines it gets right by its
//! likeliest token each time, the text before given. With `SKIP`, as above.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::path::Path;

use lab::model::{Text, first, texts};
use loom::pages::{nearest, shared};
use loom::pair::{Lists, Pair, Place, SAID, record};
use loom::tape::Use;

const BYTES: usize = 256;

/// The ways of writing compared.
const WAYS: [&str; 6] =
    ["model", "node", "pair", "pair, stops too", "model, by bytes", "the same, stops too"];

/// For each byte of a text, whether each way would have written it; and whether a token of the
/// model's own cut ends after it.
type Hits = Vec<([bool; WAYS.len()], bool)>;

fn best(row: &[f64]) -> usize {
    (0..row.len()).max_by(|a, b| row[*a].total_cmp(&row[*b])).unwrap_or(0)
}

/// Reads `t` with `pair`, which learns.
fn read(pair: &mut Pair, t: &Text) {
    let (mut records, mut at) = (Vec::new(), 0);
    for s in &t.tokens {
        let list = first(&s.list, usize::MAX);
        records.extend(record(&Place::along(&list, &t.bytes[at..at + s.len], SAID), &[]));
        at += s.len;
    }
    let unsure = std::mem::replace(&mut pair.unsure, 2.0);
    let rows = |i: usize, row: &mut [f64]| row.copy_from_slice(&t.rows[i * BYTES..][..BYTES]);
    if let Ok(lists) = Lists::read(&records, t.bytes.len()) {
        let _ = pair.read(&t.bytes, &lists, rows);
    }
    pair.unsure = unsure;
}

/// What each way would have written at each byte of `t`.
fn hits(pair: &mut Pair, t: &Text, least: f64) -> Hits {
    let (mut out, mut at): (Hits, usize) = (Vec::new(), 0);
    let mut row = vec![0.0; BYTES];
    for (i, s) in t.tokens.iter().enumerate() {
        let all = first(&s.list, usize::MAX);
        if i > 0 {
            let before = t.tokens[i - 1].len;
            pair.followed(&t.bytes[at - before..at], &all);
        }
        // Only what is likely beside the likeliest crosses a link.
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
            let hit = [
                likeliest == came,
                best(node) == byte,
                pair_,
                pair_ && (j == 0 || stop <= 0.5),
                best(&model) == byte && model[byte] > 0.0,
                best(&model) == byte && model[byte] > 0.0 && (j == 0 || ends(&came[..j]) <= 0.5),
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

/// The runs of bytes of `text` that `part` keeps together, none of only blanks.
fn stretches(text: &[u8], part: impl Fn(u8) -> bool) -> Vec<(usize, usize)> {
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

/// The pages each held-out text would be begun after.
fn pages(seed: &str, held: &str, out: &str, most: usize, near: bool) -> std::io::Result<()> {
    let seed = std::fs::read_to_string(seed)?;
    // Each as a node holds it: a chunk at a time, and none it holds out.
    let texts: Vec<&str> = seed
        .split("\n\u{c}\n")
        .flat_map(|t| t.as_bytes().chunks(loom::tape::CHUNK))
        .filter(|t| !t.is_empty() && loom::tape::role(loom::tape::name(t)) == Use::Learn)
        .filter_map(|t| std::str::from_utf8(t).ok())
        .collect();
    println!("{} texts to choose from", texts.len());
    std::fs::create_dir_all(out)?;
    for f in std::fs::read_dir(held)?.flatten() {
        let name = f.file_name().into_string().unwrap_or_default();
        if !name.starts_with("judge-") && !name.starts_with("test-") {
            continue;
        }
        let text = std::fs::read(f.path())?;
        let mut order: Vec<usize> = match near {
            true => nearest(&text[..text.len() / 4], texts.iter().map(|t| t.as_bytes()))
                .iter()
                .map(|x| x.0)
                .collect(),
            false => (0..texts.len()).collect(),
        };
        order.retain(|i| 3.0 * shared(&text, texts[*i].as_bytes()) <= 1.0);
        if !near {
            let by = |i: &usize| loom::tape::name(format!("{name} {i}").as_bytes());
            order.sort_by_key(by);
        }
        let (mut some, mut size) = (Vec::new(), 0);
        for i in order {
            if size + texts[i].len() <= most {
                size += texts[i].len();
                some.push(texts[i].trim_end());
            }
        }
        some.reverse();
        std::fs::write(Path::new(out).join(&name), some.join("\n\n") + "\n\n")?;
    }
    Ok(())
}

/// The model's bits, the bytes they are for, the lines and those its likeliest tokens get right,
/// of what comes after the first `skip` of `text`.
fn spent(text: &[u8], tokens: &[lab::model::Said], skip: f64) -> [f64; 4] {
    let start = (text.len() as f64 * skip) as usize;
    let (mut out, mut at, mut right) = ([0.0; 4], 0, vec![false; text.len()]);
    for t in tokens {
        let token = &text[at..(at + t.len).min(text.len())];
        let hit = t.list.first().is_some_and(|l| l.0 == token);
        right[at..at + token.len()].fill(hit);
        if at >= start {
            out[0] -= t.chance.max(1e-300).log2();
            out[1] += t.len as f64;
        }
        at += t.len;
    }
    for (from, to) in stretches(text, |b| b != b'\n') {
        if from >= start {
            out[2] += 1.0;
            out[3] += f64::from(u8::from(right[from..to].iter().all(|r| *r)));
        }
    }
    out
}

/// `writes alone`: a line a text, then the sums.
fn alone(held: &str, outs: &[String], skip: f64) -> std::io::Result<()> {
    let mut sums = vec![[0.0; 4]; outs.len()];
    let say = |all: &[[f64; 4]]| {
        let one = |s: &[f64; 4]| format!("  {:6.3} {:5.1}%", s[0] / s[1], 100.0 * s[3] / s[2]);
        all.iter().map(one).collect::<String>()
    };
    let mut names: Vec<_> = std::fs::read_dir(held)?.flatten().map(|f| f.file_name()).collect();
    names.sort();
    for name in names.iter().filter_map(|n| n.to_str()) {
        let text = std::fs::read(Path::new(held).join(name))?;
        let lists = |out: &String| {
            let raw = std::fs::read(Path::new(out).join(format!("{name}.raw"))).ok()?;
            Some(spent(&text, &lab::model::each(&raw, 1e-6)?, skip))
        };
        let Some(all) = outs.iter().map(lists).collect::<Option<Vec<_>>>() else { continue };
        println!("{name} {:6}{}", all[0][1], say(&all));
        for (sum, one) in sums.iter_mut().zip(&all) {
            sum.iter_mut().zip(one).for_each(|(s, o)| *s += o);
        }
    }
    println!("all {:6} bytes, {} lines{}", sums[0][1], sums[0][2], say(&sums));
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| a.get(i).map(String::as_str);
    if let (Some("pages"), Some(seed), Some(held), Some(out), Some(most), Some(how)) =
        (word(0), word(1), word(2), word(3), word(4).and_then(|n| n.parse().ok()), word(5))
    {
        return pages(seed, held, out, most, how == "near").unwrap_or_else(|e| panic!("{e}"));
    }
    let skip: f64 = std::env::var("SKIP").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if let (Some("alone"), Some(held), Some(outs)) = (word(0), word(1), a.get(2..)) {
        return alone(held, outs, skip).unwrap_or_else(|e| panic!("{e}"));
    }
    let (Some("hits"), Some(seed), Some(tries), Some(lists), Some(cards)) =
        (word(0), word(1), word(2).and_then(|n| n.parse::<usize>().ok()), word(3), word(4))
    else {
        eprintln!("usage: writes hits SEED TRIES OUT CARDS");
        std::process::exit(2);
    };
    let mut node = lab::model::node(seed, tries).unwrap_or_else(|e| panic!("{e}"));
    let texts = texts(&mut node, lists, cards, 1e-6);
    let least = std::env::var("LEAST").ok().and_then(|l| l.parse().ok()).unwrap_or(1e-3);
    println!(
        "{} cards kept; {} texts; tokens under {least} of the likeliest left out",
        node.kept.len(),
        texts.len()
    );
    let half = |judged: bool| -> String {
        let mut said = String::new();
        let mut pair = Pair::default();
        texts.iter().filter(|t| t.judged != judged).for_each(|t| read(&mut pair, t));
        let mut right = [[0usize; WAYS.len()]; 3];
        let mut of = [0usize; 3];
        let mut only = [0usize; 2];
        let (mut bits, mut bytes) = (0.0, 0);
        for t in texts.iter().filter(|t| t.judged == judged) {
            let start = (t.bytes.len() as f64 * skip) as usize;
            let mut at = 0;
            for s in &t.tokens {
                if at >= start {
                    (bits, bytes) = (bits - s.chance.max(1e-300).log2(), bytes + s.len);
                }
                at += s.len;
            }
            let hit = hits(&mut pair, t, least);
            let mut from = 0;
            let mut parts: Vec<(usize, (usize, usize))> = Vec::new();
            for (i, h) in hit.iter().enumerate() {
                if h.1 {
                    parts.push((0, (from, i + 1)));
                    from = i + 1;
                }
            }
            parts.extend(
                stretches(&t.bytes, |b| b.is_ascii_alphanumeric() || b == b'_')
                    .into_iter()
                    .map(|r| (1, r)),
            );
            parts.extend(stretches(&t.bytes, |b| b != b'\n').into_iter().map(|r| (2, r)));
            for (kind, (from, to)) in parts.into_iter().filter(|p| p.1.0 >= start) {
                of[kind] += 1;
                let all: Vec<bool> =
                    (0..WAYS.len()).map(|w| hit[from..to].iter().all(|h| h.0[w])).collect();
                right[kind].iter_mut().zip(&all).for_each(|(r, a)| *r += usize::from(*a));
                if kind == 2 {
                    only[0] += usize::from(all[3] && !all[0]);
                    only[1] += usize::from(all[0] && !all[3]);
                }
            }
        }
        let what = if judged { "judged" } else { "tested" };
        let each = bits / f64::from(bytes.max(1) as u32);
        let _ = writeln!(
            said,
            "{what}: {of:?} tokens, words, lines; the model alone, {each:.3} bits a byte"
        );
        for (w, way) in WAYS.iter().enumerate() {
            let share = |k: usize| 100.0 * right[k][w] as f64 / of[k].max(1) as f64;
            let _ = writeln!(
                said,
                "  {way:<16} {:>5.1}% {:>5.1}% {:>5.1}%",
                share(0),
                share(1),
                share(2)
            );
        }
        let _ = writeln!(
            said,
            "  lines right by the pair (stops too) and not the model: {}; the other way: {}",
            only[0], only[1]
        );
        said
    };
    std::thread::scope(|s| {
        let both = [true, false].map(|judged| s.spawn(move || half(judged)));
        both.into_iter().for_each(|t| print!("{}", t.join().unwrap_or_default()));
    });
}
