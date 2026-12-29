//! The node in Rust (tiny's counts, the recall, the weave, as the loom's node reads), reading
//! what `node.seed` reads and writing what it writes: to time the two side by side (built for
//! wasm32-wasip1, run in V8) and hold one to the other.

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
    let rows = word(&input, &mut at);
    let (learn, judge) = (texts(&input, &mut at), texts(&input, &mut at));
    let mut counts = tiny::Ngram::new(7, 257);
    learn.iter().for_each(|t| counts.count(t));
    // The recall holds the chunks' bytes, as the loom's node's does.
    let bytes: Vec<Vec<u8>> =
        learn.iter().map(|t| t[1..].iter().map(|&b| b as u8).collect()).collect();
    let mut recall = (rows == 2).then(|| {
        let held: Vec<&[u8]> = bytes.iter().map(Vec::as_slice).collect();
        recall::Recall::new(std::rc::Rc::new(recall::Held::new(&held)))
    });
    let least = 1e-9f32;
    let (mut wv, mut bits, mut row) = (weave::Weave::new(rows), 0.0f64, vec![0f32; rows * 257]);
    for w in &judge {
        for j in 1..w.len() {
            counts.spread(&w[..j], &mut row[..257]);
            row[..257].iter_mut().for_each(|p| *p = p.max(least));
            if let Some(r) = recall.as_mut() {
                let p = r.chances();
                row[257..513].iter_mut().zip(p).for_each(|(o, p)| *o = (*p as f32).max(least));
                row[513] = least;
            }
            wv.chances(weave::Rows::dense(&row));
            bits += wv.came(w[j] as u8);
            if let Some(r) = recall.as_mut() {
                r.came(w[j] as u8);
            }
        }
        wv.end();
        if let Some(r) = recall.as_mut() {
            r.end();
        }
    }
    let line = format!("bits {} digest {}\n", bits.to_bits() as i64, wv.digest() as i64);
    std::io::stdout().write_all(line.as_bytes()).expect("output");
}
