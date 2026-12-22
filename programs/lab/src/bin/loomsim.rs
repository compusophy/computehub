//! `loomsim`: the loom ([`loom`]) with many nodes on one machine, to measure what a swarm of
//! them does before it is let loose on real devices.
//!
//! Time runs in ticks. Each tick every node present works a slice if it is its turn (a node of
//! speed 1/4 works every fourth tick), every step on all the machine's threads, so nodes never
//! fight over cores; then each tells each other what it kept. Nothing else passes between them
//! and nothing here decides for them: the rules are the nodes' own (`loom::node`).
//!
//! `loomsim DIR SUFFIX BYTES ARM TICKS`: the text is the files under DIR ending in SUFFIX, the
//! first BYTES of them. ARM:
//!
//! - `alone`: one strong node, the measure every other arm is held to.
//! - `pair`: a strong node and a weak one (a quarter of its speed, smaller cards).
//! - `crowd N`: N strong nodes.
//! - `leave N`: N strong nodes; the first, which a maker would run, leaves halfway.
//! - `split N`: N strong nodes that each hold a different part of the text to learn from.
//! - `part N`: one of those nodes alone, the measure `split` is held to.
//!
//! An arm's name may end in `+`: every node also tries a method each tick (`loom::method`: a
//! card that is a way of looking, not a network). Or in `*`: methods only, no network trained.
//! `KEEP=n` in the environment lets a strong node keep n cards.
//!
//! Every tenth of the run it prints each node's bits a byte on text held out for testing (never
//! used to choose anything), the bytes of cards sent so far, and at the end who saved whom how
//! many bits.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use loom::tape::Use;
use loom::{Limits, Node, mix};

const STRONG: Limits = Limits { most: 130_000, keep: 8, judge: loom::node::JUDGE };
const WEAK: Limits = Limits { most: 30_000, keep: 4, judge: loom::node::JUDGE };
/// The steps of a slice, the bytes a report tests on, the threads.
const SLICE: usize = 25;
const TEST: usize = 32 << 10;
const THREADS: usize = 8;

/// A node in the run: every how many ticks it works, when it leaves (0: never).
struct Member {
    node: Node,
    every: u64,
    leaves: u64,
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|x| x.parse::<u64>().ok());
    let named = a.get(3).map(String::as_str).unwrap_or("");
    let arm = named.trim_end_matches(['+', '*']);
    let (methods, nets) = (named.ends_with(['+', '*']), !named.ends_with('*'));
    let (count, ticks) = match (arm, a.len()) {
        ("alone", 5) => (Some(1), n(4)),
        ("pair", 5) => (Some(2), n(4)),
        ("crowd" | "leave" | "split" | "part", 6) => (n(4), n(5)),
        _ => (None, None),
    };
    let (Some(count), Some(ticks), Some(bytes)) = (count, ticks, n(2)) else {
        eprintln!(
            "usage: loomsim DIR SUFFIX BYTES alone|pair TICKS | crowd|leave|split|part N TICKS"
        );
        std::process::exit(2);
    };
    let texts = read(Path::new(&a[0]), &a[1], bytes as usize);
    // The parts the text to learn from is dealt into, and the nodes.
    let parts = if matches!(arm, "split" | "part") { (count as usize).max(1) } else { 1 };
    let count = if arm == "part" { 1 } else { (count as usize).max(1) };
    let mut members: Vec<Member> = (0..count)
        .map(|i| {
            let weak = arm == "pair" && i == 1;
            let keep = std::env::var("KEEP").ok().and_then(|k| k.parse().ok());
            let strong = Limits { keep: keep.unwrap_or(STRONG.keep), ..STRONG };
            let limits = if weak { WEAK } else { strong };
            let mut node = Node::new(&format!("n{i}"), limits, 1 + i as u64, THREADS);
            for (k, t) in texts.iter().enumerate() {
                // Split: text to learn from goes to one node each; text to judge and test by, to all.
                let mine = parts == 1 || k % parts == i;
                for chunk in t.chunks(loom::tape::CHUNK) {
                    if mine || loom::tape::role(loom::tape::name(chunk)) != Use::Learn {
                        node.learn(chunk);
                    }
                }
            }
            let leaves = if arm == "leave" && i == 0 { ticks / 2 } else { 0 };
            Member { node, every: if weak { 4 } else { 1 }, leaves }
        })
        .collect();
    let test = members[0].node.tape.texts(Use::Test, TEST);
    let tested: usize = test.iter().map(|w| w.len() - 1).sum();
    let counted: Vec<Vec<f32>> = members.iter().map(|m| m.node.counted(&test)).collect();
    let size: usize = texts.iter().map(|t| t.len()).sum();
    println!(
        "{named}: {count} nodes, {size} bytes of text, tested on {tested}; bits a byte, lower is better"
    );
    for (i, c) in counted.iter().enumerate() {
        println!("n{i} counts alone {:.4}", mix::bits(&[c]) / tested as f64);
    }

    // What each node has told each other (how far into its `told`), and each node's cards'
    // chances on the test text, by their names (a method reads by its node's own text).
    let mut heard = vec![vec![0usize; count]; count];
    let mut chances: BTreeMap<(usize, u64), Vec<f32>> = BTreeMap::new();
    let mut sent = 0usize;
    for tick in 1..=ticks {
        let here = |m: &Member| m.leaves == 0 || tick <= m.leaves;
        for m in &mut members {
            if here(m) && tick % m.every == 0 {
                if nets {
                    m.node.work(SLICE);
                }
                if methods {
                    m.node.propose();
                }
            }
        }
        for a in 0..count {
            for b in 0..count {
                if a == b || !here(&members[a]) || !here(&members[b]) {
                    continue;
                }
                let news: Vec<_> =
                    members[a].node.news(heard[a][b]).map(|k| k.card.clone()).collect();
                heard[a][b] = members[a].node.told.len();
                for card in news {
                    sent += card.bytes().len();
                    members[b].node.hear(card);
                }
            }
        }
        if tick % (ticks / 10).max(1) == 0 || tick == ticks {
            let mut line = format!("tick {tick}:");
            for (i, m) in members.iter().enumerate() {
                let mut cards: Vec<&[f32]> = vec![&counted[i]];
                for k in &m.node.kept {
                    let read = || m.node.chances(k, &test, &counted[i]);
                    chances.entry((i, k.name)).or_insert_with(read);
                }
                cards.extend(m.node.kept.iter().map(|k| chances[&(i, k.name)].as_slice()));
                let gone = if here(m) { "" } else { " (gone)" };
                line += &format!(
                    " n{i} {:.4} ({} cards){gone}",
                    mix::bits(&cards) / tested as f64,
                    m.node.kept.len()
                );
            }
            println!("{line}; sent {:.1} MB", sent as f64 / 1e6);
        }
    }
    for m in &members {
        let ledger: Vec<String> =
            m.node.ledger.iter().map(|(who, bits)| format!("{who} {bits:.0}")).collect();
        let kept: Vec<String> = m
            .node
            .kept
            .iter()
            .map(|k| match k.card.method() {
                Some(m) => format!("{}:{}", k.card.maker, m.text()),
                None => format!("{}:{}p/{}s", k.card.maker, k.card.params(), k.card.steps),
            })
            .collect();
        println!(
            "{} was saved bits by: {}; keeps {}",
            m.node.who,
            ledger.join(", "),
            kept.join(" ")
        );
    }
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
