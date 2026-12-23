//! `mixlab`: which way of mixing reads best, with the cards held still. The loom's mix weighs
//! cards by one number each and adds their chances, so it is never surer than its surest card;
//! a mix that multiplies them (each card's chance raised to a weight, the weights learned as
//! the text is read) can be surer than any, as two witnesses who agree are.
//!
//! `mixlab DIR SUFFIX BYTES METHOD...`: the text is the files under DIR ending in SUFFIX, the
//! first BYTES of them; the cards are a node's plain counts and each METHOD (`loom::method`),
//! counted over the text to learn from. Prints, in bits a byte on the text held out for testing,
//! the counts alone, the mix as it is, and three others: one that multiplies (cold, with the
//! text judged by read first so its weights settle, and with its weights picked by the kind of
//! the last byte), and one that decides a byte a bit at a time as compressors do. Measured
//! 2026-12-22 with 16 methods (`docs/loom.md`): the best of them reads 3% under the mix as it
//! is, and needs every card's chance for every byte to do it.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use loom::method::Method;
use loom::tape::{Tape, Use, tokens};
use loom::{VOCAB, mix};
use tiny::Ngram;

const TEST: usize = 32 << 10;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bytes = a.get(2).and_then(|b| b.parse::<usize>().ok());
    let (Some(bytes), true) = (bytes, a.len() > 3) else {
        eprintln!("usage: mixlab DIR SUFFIX BYTES METHOD...");
        std::process::exit(2);
    };
    let mut tape = Tape::default();
    for text in read(Path::new(&a[0]), &a[1], bytes) {
        text.chunks(loom::tape::CHUNK).for_each(|c| _ = tape.add(c));
    }
    let learn: Vec<&Vec<u8>> = tape.of(Use::Learn).map(|c| c.1).collect();
    let mut counts = Ngram::new(loom::node::ORDER, VOCAB);
    learn.iter().for_each(|c| counts.count(&tokens(c)));
    // The text judged by is read first, unscored: a mix's weights have that long to settle.
    let judged = tape.texts(Use::Judge, loom::node::JUDGE);
    let warm: usize = judged.iter().map(|w| w.len() - 1).sum();
    let test: Vec<Vec<u32>> = judged.into_iter().chain(tape.texts(Use::Test, TEST)).collect();
    let targets: Vec<u32> = test.iter().flat_map(|w| w[1..].iter().copied()).collect();
    // Every card's chance for every token at every place: the counts', then each method's.
    let mut base = vec![0f32; targets.len() * VOCAB];
    let mut rows = base.chunks_exact_mut(VOCAB);
    for w in &test {
        for i in 1..w.len() {
            counts.spread(&w[..i], rows.next().expect("a row a target"));
        }
    }
    let mut cards = vec![("counts".to_string(), base.clone())];
    for text in &a[3..] {
        let Some(m) = Method::parse(text) else {
            eprintln!("no method: {text}");
            std::process::exit(2);
        };
        let counted = m.count(learn.iter().copied());
        cards.push((m.text(), m.spreads(&counted, &test, &base)));
    }
    let n = (targets.len() - warm) as f64;
    println!("{} cards, tested on {} bytes; bits a byte, lower is better\n", cards.len(), n);
    let came = |c: &Vec<f32>, from: usize| -> Vec<f32> {
        let places = targets.iter().enumerate().skip(from);
        places.map(|(t, &y)| c[t * VOCAB + y as usize]).collect()
    };
    let alone: Vec<Vec<f32>> = cards.iter().map(|c| came(&c.1, warm)).collect();
    println!("counts alone                         {:.4}", mix::bits(&[&alone[0]]) / n);
    let tested: Vec<&[f32]> = alone.iter().map(Vec::as_slice).collect();
    println!("added, weight handed round (now)     {:.4}", mix::bits(&tested) / n);
    let whole: Vec<Vec<f32>> = cards.iter().map(|c| came(&c.1, 0)).collect();
    let all: Vec<&[f32]> = whole.iter().map(Vec::as_slice).collect();
    let before: Vec<&[f32]> = whole.iter().map(|c| &c[..warm]).collect();
    let settled = (mix::bits(&all) - mix::bits(&before)) / n;
    println!("the same, the judged text read first {settled:.4}");
    // The kind of the byte before each place: what a mix may pick its weights by.
    let kinds: Vec<usize> =
        test.iter().flat_map(|w| w[..w.len() - 1].iter().map(|&t| kind(t))).collect();
    let one = vec![0usize; targets.len()];
    let rows: Vec<&[f32]> = cards.iter().map(|c| c.1.as_slice()).collect();
    println!("\nbit by bit, a set of weights for each place in a byte:");
    for rate in [0.002, 0.005, 0.015, 0.05] {
        let cold = bitwise(&rows, &targets, rate, (warm, warm)) / n;
        let late = bitwise(&rows, &targets, rate, (0, warm)) / n;
        println!("  rate {rate:<5} cold {cold:.4}   judged text first {late:.4}");
    }
    for even in [false, true] {
        println!(
            "\nmultiplied, beginning as {}:",
            if even { "every card alike" } else { "the counts" }
        );
        for rate in [0.1, 0.3, 1.0, 3.0] {
            let flat = multiplied(&rows, &targets, (&one, 1), (rate, even), (warm, warm)) / n;
            let late = multiplied(&rows, &targets, (&one, 1), (rate, even), (0, warm)) / n;
            let picked = multiplied(&rows, &targets, (&kinds, KINDS), (rate, even), (0, warm)) / n;
            println!(
                "  rate {rate:<4} cold {flat:.4}   judged text first {late:.4}   and by the last \
                 byte's kind {picked:.4}"
            );
        }
    }
}

/// The kinds of a token a mix may pick its weights by: the end token, a letter, a digit, a
/// space, a line's end, a quote, a bracket, any other mark.
const KINDS: usize = 8;

fn kind(t: u32) -> usize {
    match u8::try_from(t) {
        Err(_) => 0,
        Ok(b) if b.is_ascii_alphabetic() || b == b'_' => 1,
        Ok(b) if b.is_ascii_digit() => 2,
        Ok(b' ' | b'\t') => 3,
        Ok(b'\n') => 4,
        Ok(b'"') => 5,
        Ok(b'(' | b')' | b'[' | b']' | b'{' | b'}') => 6,
        Ok(_) => 7,
    }
}

/// The bits a mix that multiplies spends on the text from token `warm` on, reading it from
/// token `start` (what lies between is read unscored, for the weights to settle): each card's
/// chance raised to its weight, the product made a chance again. The weights (a set
/// for each of `sets` kinds of place, picked by `kinds`) begin as the first card alone, or with
/// `even` as every card alike, and move after each token toward what would have read it in
/// fewer bits, each by its own measure of how much it has moved (AdaGrad). `cards` are rows of
/// `VOCAB` chances a place.
fn multiplied(
    cards: &[&[f32]],
    targets: &[u32],
    (kinds, sets): (&[usize], usize),
    (rate, even): (f64, bool),
    (start, warm): (usize, usize),
) -> f64 {
    let n = cards.len();
    let mut w = vec![if even { 1.0 / n as f64 } else { 0.0 }; sets * n];
    if !even {
        (0..sets).for_each(|s| w[s * n] = 1.0);
    }
    let mut moved = vec![1e-6f64; sets * n];
    let (mut logs, mut mixed) = (vec![0f64; n * VOCAB], vec![0f64; VOCAB]);
    let mut bits = 0.0;
    for (t, &y) in targets.iter().enumerate().skip(start) {
        let (set, y) = (kinds[t] * n, y as usize);
        for (i, c) in cards.iter().enumerate() {
            let row = &c[t * VOCAB..(t + 1) * VOCAB];
            for (l, &p) in logs[i * VOCAB..(i + 1) * VOCAB].iter_mut().zip(row) {
                *l = f64::from(p.max(1e-12)).ln();
            }
        }
        mixed.fill(0.0);
        for i in 0..n {
            let wi = w[set + i];
            if wi != 0.0 {
                for (m, l) in mixed.iter_mut().zip(&logs[i * VOCAB..(i + 1) * VOCAB]) {
                    *m += wi * l;
                }
            }
        }
        let top = mixed.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        mixed.iter_mut().for_each(|m| *m = (*m - top).exp());
        let sum: f64 = mixed.iter().sum();
        mixed.iter_mut().for_each(|m| *m /= sum);
        if t >= warm {
            bits -= mixed[y].max(1e-300).log2();
        }
        for i in 0..n {
            let l = &logs[i * VOCAB..(i + 1) * VOCAB];
            let expected: f64 = mixed.iter().zip(l).map(|(m, l)| m * l).sum();
            let g = expected - l[y];
            moved[set + i] += g * g;
            w[set + i] -= rate * g / moved[set + i].sqrt();
        }
    }
    bits
}

/// The bits a mix that decides a byte a bit at a time spends on the text from token `warm` on,
/// reading it from `start`: at each of a byte's 8 bits, each card says how likely a 1 is given
/// the bits before (from its row), and the mix is the logistic of their logits' weighted sum;
/// the weights, a set for each of the 255 places a bit can be in a byte, begin alike and move
/// by the error times the logit. The way the compressors that mix many models do it.
fn bitwise(cards: &[&[f32]], targets: &[u32], rate: f64, (start, warm): (usize, usize)) -> f64 {
    let n = cards.len();
    let mut w = vec![1.0 / n as f64; 256 * n];
    let mut mass = vec![0f64; n * 512];
    let mut logit = vec![0f64; n];
    let mut bits = 0.0;
    for (t, &y) in targets.iter().enumerate().skip(start) {
        let Ok(y) = u8::try_from(y) else { continue };
        for (i, c) in cards.iter().enumerate() {
            let (row, m) = (&c[t * VOCAB..t * VOCAB + 256], &mut mass[i * 512..(i + 1) * 512]);
            for (m, &p) in m[256..].iter_mut().zip(row) {
                *m = f64::from(p.max(1e-12));
            }
            for k in (1..256).rev() {
                m[k] = m[2 * k] + m[2 * k + 1];
            }
        }
        let mut node = 1usize;
        for bit in (0..8).rev().map(|b| usize::from(y >> b & 1)) {
            let set = &mut w[node * n..(node + 1) * n];
            for (i, l) in logit.iter_mut().enumerate() {
                let m = &mass[i * 512..(i + 1) * 512];
                let p = (m[2 * node + 1] / m[node]).clamp(1e-6, 1.0 - 1e-6);
                *l = (p / (1.0 - p)).ln();
            }
            let sum: f64 = set.iter().zip(&logit).map(|(w, l)| w * l).sum();
            let p = (1.0 / (1.0 + (-sum).exp())).clamp(1e-9, 1.0 - 1e-9);
            if t >= warm {
                bits -= if bit == 1 { p.log2() } else { (1.0 - p).log2() };
            }
            let err = bit as f64 - p;
            for (w, l) in set.iter_mut().zip(&logit) {
                *w += rate * err * l;
            }
            node = 2 * node + bit;
        }
    }
    bits
}

/// The files under `dir` ending in `suffix`, in their paths' order, until `most` bytes.
fn read(dir: &Path, suffix: &str, most: usize) -> Vec<Vec<u8>> {
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.to_string_lossy().ends_with(suffix) {
                paths.push(p);
            }
        }
    }
    paths.sort();
    let (mut out, mut size) = (Vec::new(), 0);
    for p in paths {
        let Ok(text) = std::fs::read(&p) else { continue };
        if size + text.len() > most {
            break;
        }
        size += text.len();
        out.push(text);
    }
    out
}
