//! `held`: the text a node judges by and the text it is only tested on, written out a chunk a
//! file, so that anything else that reads text (a model of another kind, on another device)
//! can be scored on the very bytes the loom's figures are of.
//!
//! `held SEED OUT`: parts the file SEED as the page's seed is, cuts each text as a node's
//! tape does, and writes each chunk that is judged on to `OUT/judge-<name>.txt` and each
//! that is tested on to `OUT/test-<name>.txt`; says how many of each, and their bytes. The
//! first 64 KB it learns from go to `OUT/learn.txt`, for a reader that is shown examples.

#![forbid(unsafe_code)]

use std::path::Path;

use loom::tape::{CHUNK, Use, name, role};

const BREAK: &str = "\n\u{c}\n";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (Some(seed), Some(out)) = (a.first(), a.get(1)) else {
        eprintln!("usage: held SEED OUT");
        std::process::exit(2);
    };
    let seed = std::fs::read_to_string(seed).unwrap_or_default();
    let out = Path::new(out);
    if let Err(e) = std::fs::create_dir_all(out) {
        eprintln!("{}: {e}", out.display());
        std::process::exit(1);
    }
    let (mut learn, mut held) = (0usize, [(0usize, 0usize); 2]);
    let mut shown: Vec<u8> = Vec::new();
    for text in seed.split(BREAK).filter(|t| !t.is_empty()) {
        for chunk in text.as_bytes().chunks(CHUNK) {
            let n = name(chunk);
            let (kind, i) = match role(n) {
                Use::Judge => ("judge", 0),
                Use::Test => ("test", 1),
                Use::Learn => {
                    learn += chunk.len();
                    if shown.len() < 64 << 10 {
                        shown.extend_from_slice(chunk);
                        shown.extend_from_slice(b"\n\n");
                    }
                    continue;
                }
            };
            let file = out.join(format!("{kind}-{n:016x}.txt"));
            if let Err(e) = std::fs::write(&file, chunk) {
                eprintln!("{}: {e}", file.display());
                std::process::exit(1);
            }
            held[i] = (held[i].0 + 1, held[i].1 + chunk.len());
        }
    }
    if let Err(e) = std::fs::write(out.join("learn.txt"), &shown) {
        eprintln!("learn.txt: {e}");
        std::process::exit(1);
    }
    println!("learned from: {learn} bytes");
    println!("judged on: {} chunks, {} bytes", held[0].0, held[0].1);
    println!("tested on: {} chunks, {} bytes", held[1].0, held[1].1);
}
