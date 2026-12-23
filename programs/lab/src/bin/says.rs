//! `says`: what a node of the loom writes.
//!
//! `says DIR SUFFIX BYTES TRIES HEAT [BEGIN]`: a node learns the first BYTES of the files under
//! DIR ending in SUFFIX, tries ways of looking TRIES times (the known methods, then looks by
//! dice), and writes: three texts of 600 bytes, each begun as a text held out for testing
//! begins (its first line), or all begun with BEGIN. HEAT 0 writes the likeliest byte each
//! time; 0.7 draws by chance, surer than the chances say. It prints the bits a byte the node
//! reads the test text at, then each text, what was given first between `[` and `]`.
//! `KEEP=n` and `SEED=n` in the environment are the node's cards and its dice.

#![forbid(unsafe_code)]

use std::path::Path;

use loom::tape::Use;
use loom::{Limits, Node, mix};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|x| x.parse::<u64>().ok());
    let heat = a.get(4).and_then(|h| h.parse::<f32>().ok());
    let (Some(bytes), Some(tries), Some(heat)) = (n(2), n(3), heat) else {
        eprintln!("usage: says DIR SUFFIX BYTES TRIES HEAT [BEGIN]");
        std::process::exit(2);
    };
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let keep = env("KEEP").unwrap_or(8) as usize;
    let limits = Limits { most: 130_000, keep, judge: loom::node::JUDGE };
    let mut node = Node::new("n0", limits, env("SEED").unwrap_or(0) * 1000 + 1, 1);
    node.looks = true;
    for t in lab::files(Path::new(&a[0]), &a[1], bytes as usize) {
        t.chunks(loom::tape::CHUNK).for_each(|c| node.learn(c));
    }
    (0..tries).for_each(|_| _ = node.propose());
    let test = node.tape.texts(Use::Test, 32 << 10);
    let tested: usize = test.iter().map(|w| w.len() - 1).sum();
    let counted = node.counted(&test);
    let cards: Vec<Vec<f32>> = node.kept.iter().map(|k| node.chances(k, &test, &counted)).collect();
    let mut all: Vec<&[f32]> = vec![&counted];
    all.extend(cards.iter().map(Vec::as_slice));
    println!(
        "{} bytes learned, {tries} tries, {} cards: {:.4} bits a byte on the test text",
        node.learned(),
        node.kept.len(),
        mix::bits(&all) / tested as f64
    );
    // How each of three test texts begins: its first line.
    let begins: Vec<Vec<u8>> = test
        .iter()
        .step_by((test.len() / 3).max(1))
        .take(3)
        .map(|w| {
            let text: Vec<u8> = w.iter().skip(1).map(|t| *t as u8).collect();
            let line = text.iter().position(|b| *b == b'\n').map_or(text.len(), |at| at + 1);
            a.get(5).map_or(text[..line].to_vec(), |b| b.replace("\\n", "\n").into_bytes())
        })
        .collect();
    let mut rng = tiny::Rng::new(env("SEED").unwrap_or(0) + 11);
    for begin in begins {
        let mut w = node.writer();
        let given: f64 = begin.iter().map(|b| w.push(*b)).sum();
        (0..600).for_each(|_| _ = w.draw(heat, &mut rng));
        let wrote = String::from_utf8_lossy(&w.text()[begin.len()..]).into_owned();
        println!(
            "\n----- given {} bytes ({:.2} bits a byte), then written:\n[{}]{wrote}",
            begin.len(),
            given / begin.len().max(1) as f64,
            String::from_utf8_lossy(&begin)
        );
    }
}
