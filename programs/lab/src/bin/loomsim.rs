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
//! - `lend N`: as `split`, and every node's ways of looking also count what the others hold,
//!   as if each lent the others all its counts (counts add); its plain counts stay its own.
//!   The most that lending can give. `LEND=n` in the environment has the nodes of any arm
//!   really lend: every 50 ticks each makes a card of n bytes of counts at most for each way
//!   of looking it keeps, and tells it as it tells any card.
//!
//! An arm's name may end in `+`: every node also tries a method each tick (`loom::method`: a
//! card that is a way of looking, not a network). Or in `*`: methods only, no network trained.
//! Or in `~`: as `*`, and what a node keeps it changes as looks (`look`: programs), not as
//! methods. `KEEP=n` in the environment lets a strong node keep n cards, `JUDGE=n` has it judge by
//! n bytes of text, `SEED=n` gives the nodes other dice, and `GIVEN=file` has every node hear
//! the looks in that file, a line each, before it tries anything of its own. `BARE=1` has the
//! nodes try none of the looks dice found before (`loom::node::FOUND`): their own dice alone,
//! as the runs in docs/loom.md up to 2026-12-23 were. An arm of ways only
//! ends by reading the test text with every method kept as the look it is, which must give the
//! same bits.
//!
//! Every tenth of the run it prints each node's bits a byte on text held out for testing (never
//! used to choose anything), by its cards' plain mix (and with `WEAVE=1`, by its weave beside
//! it: `Node::reads_of`, carried from text to text), the bytes of cards sent so far, and at the
//! end who saved whom how many bits.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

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
    let arm = named.trim_end_matches(['+', '*', '~']);
    let (methods, nets) = (named.ends_with(['+', '*', '~']), !named.ends_with(['*', '~']));
    let looks = named.ends_with('~');
    let (count, ticks) = match (arm, a.len()) {
        ("alone", 5) => (Some(1), n(4)),
        ("pair", 5) => (Some(2), n(4)),
        ("crowd" | "leave" | "split" | "part" | "lend", 6) => (n(4), n(5)),
        _ => (None, None),
    };
    let (Some(count), Some(ticks), Some(bytes)) = (count, ticks, n(2)) else {
        eprintln!(
            "usage: loomsim DIR SUFFIX BYTES alone|pair TICKS | crowd|leave|split|part|lend N TICKS"
        );
        std::process::exit(2);
    };
    let texts = lab::files(Path::new(&a[0]), &a[1], bytes as usize);
    // The parts the text to learn from is dealt into, and the nodes.
    let parts = if matches!(arm, "split" | "part" | "lend") { (count as usize).max(1) } else { 1 };
    let count = if arm == "part" { 1 } else { (count as usize).max(1) };
    let mut members: Vec<Member> = (0..count)
        .map(|i| {
            let weak = arm == "pair" && i == 1;
            let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse().ok());
            let (keep, judge) = (env("KEEP").unwrap_or(STRONG.keep), env("JUDGE"));
            let strong = Limits { keep, judge: judge.unwrap_or(STRONG.judge), ..STRONG };
            let limits = if weak { WEAK } else { strong };
            let seed = std::env::var("SEED").ok().and_then(|s| s.parse::<u64>().ok());
            let seed = seed.unwrap_or(0) * 1000 + 1 + i as u64;
            let mut node = Node::new(&format!("n{i}"), limits, seed, THREADS);
            node.looks = looks;
            if std::env::var("BARE").is_ok() {
                node.bare();
            }
            for (k, t) in texts.iter().enumerate() {
                // Split: text to learn from goes to one node each; text to judge and test by, to all.
                let mine = parts == 1 || k % parts == i;
                for chunk in t.chunks(loom::tape::CHUNK) {
                    if mine || loom::tape::role(loom::tape::name(chunk)) != Use::Learn {
                        node.learn(chunk);
                    } else if arm == "lend" {
                        node.lent.push(chunk.to_vec());
                    }
                }
            }
            // Looks given from the start, as a link might give them.
            let given = std::env::var("GIVEN").ok().and_then(|f| std::fs::read_to_string(f).ok());
            for look in
                given.iter().flat_map(|g| g.lines()).filter_map(|l| look::Look::parse(l).ok())
            {
                let body = loom::card::Body::Look(look.tidy());
                node.hear(loom::Card { parent: 0, maker: "given".into(), steps: 0, body });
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
    let lend = std::env::var("LEND").ok().and_then(|l| l.parse::<usize>().ok());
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
                if let Some(most) = lend.filter(|_| tick % 50 == 0) {
                    m.node.lend(most);
                }
            }
        }
        for a in 0..count {
            for b in 0..count {
                if a == b || !here(&members[a]) || !here(&members[b]) {
                    continue;
                }
                let news: Vec<_> = members[a].node.news(heard[a][b]).cloned().collect();
                heard[a][b] = members[a].node.told.len();
                for card in news {
                    sent += card.bytes().len();
                    members[b].node.hear(card);
                }
            }
        }
        if tick % (ticks / 10).max(1) == 0 || tick == ticks {
            let weave = std::env::var("WEAVE").is_ok_and(|w| w == "1");
            let woven: Vec<Option<f64>> = members
                .iter_mut()
                .map(|m| weave.then(|| m.node.reads_of(&test).iter().map(|r| r.0).sum::<f64>()))
                .collect();
            let mut line = format!("tick {tick}:");
            for (i, m) in members.iter().enumerate() {
                let mut cards: Vec<&[f32]> = vec![&counted[i]];
                for k in &m.node.kept {
                    let read = || m.node.chances(k, &test, &counted[i]);
                    chances.entry((i, k.name)).or_insert_with(read);
                }
                cards.extend(m.node.kept.iter().map(|k| chances[&(i, k.name)].as_slice()));
                let gone = if here(m) { "" } else { " (gone)" };
                let by =
                    woven[i].map_or(String::new(), |w| format!(", weave {:.4}", w / tested as f64));
                line += &format!(
                    " n{i} {:.4}{by} ({} cards){gone}",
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
            .map(|k| match k.card.text() {
                Some(text) => format!("\n  {}: {text}", k.card.maker),
                None => format!("\n  {}: {}p/{}s", k.card.maker, k.card.params(), k.card.steps),
            })
            .collect();
        println!("{} was saved bits by: {}; keeps{}", m.node.who, ledger.join(", "), kept.concat());
    }
    if !nets {
        same(&members[0].node, &test, &counted[0], tested);
    }
    // What the first node's cards would read with another share of the weight handed round.
    let node = &members[0].node;
    let read: Vec<Vec<f32>> =
        node.kept.iter().map(|k| node.chances(k, &test, &counted[0])).collect();
    let mut cards: Vec<&[f32]> = vec![&counted[0]];
    cards.extend(read.iter().map(Vec::as_slice));
    let shares = [0.02, 0.05, 0.07, 0.1, 0.15, 0.2, 0.3];
    let each = shares.map(|s| format!("{s}: {:.4}", mix::shared(&cards, s) / tested as f64));
    println!("with the share handed round at {}", each.join(", "));
}

/// Reads the test text with every method `node` keeps as itself and as the look it is: the
/// bits of both mixes, which must be the same, and how long each reading took.
fn same(node: &Node, test: &[Vec<u32>], counted: &[f32], tested: usize) {
    use loom::card::Body;
    use loom::way::Way;
    let learn: Vec<&Vec<u8>> = node.tape.of(Use::Learn).map(|c| c.1).collect();
    let (mut as_methods, mut as_looks) = (vec![counted.to_vec()], vec![counted.to_vec()]);
    let (mut slow, mut fast) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for k in &node.kept {
        let Some(look) = k.card.method().and_then(|m| m.look()) else { continue };
        let card = loom::Card { body: Body::Look(look), ..k.card.clone() };
        let read = |c: &loom::Card| {
            let start = std::time::Instant::now();
            let way = Way::of(c).expect("a way of looking");
            let counts = way.count(learn.iter().copied());
            (way.chances(&counts, test, counted), start.elapsed())
        };
        let ((a, t), (b, u)) = (read(&k.card), read(&card));
        as_methods.push(a);
        as_looks.push(b);
        (fast, slow) = (fast + t, slow + u);
    }
    let bits = |cards: &[Vec<f32>]| {
        mix::bits(&cards.iter().map(Vec::as_slice).collect::<Vec<_>>()) / tested as f64
    };
    println!(
        "{} methods kept, read as methods {:.6} in {:.2}s, as the looks they are {:.6} in {:.2}s: {}",
        as_methods.len() - 1,
        bits(&as_methods),
        fast.as_secs_f64(),
        bits(&as_looks),
        slow.as_secs_f64(),
        if as_methods == as_looks { "the same, byte for byte" } else { "NOT THE SAME" }
    );
}
