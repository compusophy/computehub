//! The node's counts and weave in Rust, reading what `node.seed` reads and writing what it
//! writes: for timing the two side by side (built for wasm32-wasip1, run in V8).

use std::io::{Read, Write};

fn word(b: &[u8], at: &mut usize) -> usize {
    let w = u32::from_le_bytes([b[*at], b[*at + 1], b[*at + 2], b[*at + 3]]) as usize;
    *at += 4;
    w
}

fn texts(b: &[u8], at: &mut usize) -> Vec<Vec<u32>> {
    let n = word(b, at);
    (0..n)
        .map(|_| {
            let len = word(b, at);
            let t = std::iter::once(256).chain(b[*at..*at + len].iter().map(|&x| u32::from(x)));
            let t = t.collect();
            *at += len;
            t
        })
        .collect()
}

fn main() {
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input).expect("input");
    let mut at = 0;
    let (learn, judge) = (texts(&input, &mut at), texts(&input, &mut at));
    let mut counts = tiny::Ngram::new(7, 257);
    learn.iter().for_each(|t| counts.count(t));
    let (mut wv, mut bits, mut row) = (weave::Weave::new(1), 0.0f64, vec![0f32; 257]);
    for w in &judge {
        for j in 1..w.len() {
            counts.spread(&w[..j], &mut row);
            wv.chances(weave::Rows::dense(&row));
            bits += wv.came(w[j] as u8);
        }
        wv.end();
    }
    let line = format!("bits {} digest {}\n", bits.to_bits() as i64, wv.digest() as i64);
    std::io::stdout().write_all(line.as_bytes()).expect("output");
}
