//! `weaves`: what a node of the loom reads by its weave, against its cards' plain mix.
//!
//! `weaves SEED [DIR]`: a node as a tab has it (the loom's member limits, ways of looking
//! changed as looks) learns the texts of SEED (the page's seed, `web/tape/seed.txt`: texts
//! parted by a line that is a form feed) as the text every device has, then tries ways of
//! looking `TRIES` times (240) by the dice `DICE` (7): the node labx measured. It prints:
//!
//! - the window, the text a tab judges by: what the node's weave reads it at
//!   (`Node::reading`) against its cards' plain mix (`Node::bits`, what it keeps cards by), in
//!   bits a byte, and the saving; the reading's bits as an f64's, and its digest, in hex (the
//!   same on every device); and the microseconds a byte the reading took;
//! - every chunk held out to judge by, then every one held out to test by, read as labx read
//!   them (`Node::reads_of`): by one weave carried from chunk to chunk, and by the mix fresh
//!   at each, a figure for each part;
//! - the bytes each kept way of looking's counts for the window hold (`Kept::seen`).
//!
//! With DIR: three made-up devices, each with SEED as the text every device has and a quarter
//! of the files under DIR as its own, and the window's lines for each.

#![forbid(unsafe_code)]

use std::path::Path;
use std::time::Instant;

use loom::tape::{Use, tokens};
use loom::{Node, member};

fn env(name: &str, or: u64) -> u64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// A node as labx built its own: the text every device has, then `own`, then `tries` tries.
fn node(who: &str, public: &[&str], own: &[Vec<u8>], dice: u64, tries: u64) -> Node {
    let mut node = Node::new(who, member::LIMITS, dice, 1);
    node.looks = true;
    public.iter().for_each(|t| node.learn_public(t.as_bytes()));
    own.iter().for_each(|t| node.learn(t));
    (0..tries).for_each(|_| _ = node.propose());
    node
}

/// What the node's weave reads the window at, against its cards' plain mix.
fn window(who: &str, node: &mut Node) {
    let (mix, bytes) = node.bits();
    let start = Instant::now();
    let reading = node.reading();
    let us = start.elapsed().as_secs_f64() * 1e6 / bytes.max(1) as f64;
    let per = |bits: f64| bits / bytes.max(1) as f64;
    println!(
        "{who}, {} cards: the window, {bytes} bytes: the weave {:.4} bits a byte, the mix {:.4}: \
         {:.2}% fewer",
        node.kept.len(),
        per(reading.bits),
        per(mix),
        100.0 * (1.0 - reading.bits / mix)
    );
    println!(
        "  the reading's bits {:#018x}, its digest {:#018x}; {us:.1} us a byte",
        reading.bits.to_bits(),
        reading.digest
    );
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let Some(seed) = a.first().and_then(|p| std::fs::read_to_string(p).ok()) else {
        eprintln!("usage: weaves SEED [DIR]  (DICE=7 TRIES=240 in the environment)");
        std::process::exit(2);
    };
    let public: Vec<&str> = seed.split("\n\u{c}\n").filter(|t| !t.is_empty()).collect();
    let (dice, tries) = (env("DICE", 7), env("TRIES", 240));
    let start = Instant::now();
    let mut n = node("0 lab", &public, &[], dice, tries);
    println!(
        "the node: {} texts, {} bytes learned, {tries} tries by the dice {dice} ({:.0} s)",
        public.len(),
        n.learned(),
        start.elapsed().as_secs_f64()
    );
    window("the node", &mut n);
    // Every chunk held out, as labx read them: the judged ones, then the test ones.
    let judged: Vec<Vec<u32>> = n.tape.of(Use::Judge).map(|c| tokens(c.1)).collect();
    let tested: Vec<Vec<u32>> = n.tape.of(Use::Test).map(|c| tokens(c.1)).collect();
    let all: Vec<Vec<u32>> = judged.iter().chain(&tested).cloned().collect();
    let start = Instant::now();
    let reads = n.reads_of(&all);
    let took = start.elapsed().as_secs_f64();
    let (j, t) = reads.split_at(judged.len());
    for (part, windows, reads) in [("judged", &judged, j), ("test", &tested, t)] {
        let bytes: usize = windows.iter().map(|w| w.len() - 1).sum();
        let (woven, mixed) = reads.iter().fold((0.0, 0.0), |s, r| (s.0 + r.0, s.1 + r.1));
        println!(
            "  {part}: {} chunks, {bytes} bytes: the weave {:.4}, the mix {:.4}: {:.2}% fewer",
            windows.len(),
            woven / bytes as f64,
            mixed / bytes as f64,
            100.0 * (1.0 - woven / mixed)
        );
    }
    let bytes: usize = all.iter().map(|w| w.len() - 1).sum();
    println!("  ({:.1} us a byte, the weave and the mix with the rows)", took * 1e6 / bytes as f64);
    // What each way of looking reads the window by.
    let mut held = 0;
    for i in n.order() {
        let (seen, card) = (n.kept[i].seen(), &n.kept[i].card);
        if !seen.is_empty() {
            held += seen.held();
            let text = card.text().unwrap_or_default();
            println!("  {:>8} bytes, {:>5} sights: {text}", seen.held(), seen.len());
        }
    }
    println!("  {held} bytes in all for the window's ways of looking");
    // Made-up devices: the text every device has, and a quarter of DIR's files each.
    if let Some(dir) = a.get(1) {
        let files = lab::files(Path::new(dir), "", usize::MAX);
        for d in 0..3u64 {
            let own: Vec<Vec<u8>> = files.iter().skip(d as usize).step_by(4).cloned().collect();
            let mut n = node(&format!("{} device", d + 1), &public, &own, dice + d, tries);
            let kb = own.iter().map(Vec::len).sum::<usize>().div_ceil(1024);
            window(&format!("device {}, {} files ({kb} KB) of its own", d + 1, own.len()), &mut n);
        }
    }
}
