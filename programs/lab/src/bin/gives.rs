//! `gives`: what a text given to the public tape is worth to a node, and what the rule a
//! node takes one by lets through ([`loom::Node::take`]).
//!
//! `gives SEED DIR SUFFIX COUNT TRIES [OTHER...]`: a node as a tab has it learns the texts of
//! the file SEED (parted as the page's seed is), tries TRIES ways of looking, and is then
//! shown COUNT texts from the files under DIR ending in SUFFIX that the seed does not hold,
//! each as a gift, and what is no gift worth taking: pieces of the files OTHER (text of
//! another kind), letters by chance, one letter over and over, a gift's lines in another
//! order, its bytes back to front, and the text the node judges by, whole and with every
//! thirty-first byte changed. For each: the bits a byte the node's counts spend on it, how
//! many times what they spend on the node's own held-out text that is, and what learning it
//! would save them there, in all and for each byte learned.
//!
//! Then nodes made the same way take the gifts in turn, each by one rule (none; all; those it
//! reads at no more than `LIKE` times the bits a byte its counts spend on its own held-out
//! text; those of them that save its counts no more than `TELLS` bits a byte learned), the
//! others mixed in among them, and each node reads text it never chose by: the seed's test
//! text, and texts of DIR no node was given.

#![forbid(unsafe_code)]

use std::path::Path;

use loom::gift::{GIFT, Gift};
use loom::node::{Taken, Weighed};
use loom::tape::{Use, tokens};
use loom::{Node, mix};

const BREAK: &str = "\n\u{c}\n";
const PIECE: usize = 3000;

/// A node as a tab has it, with the seed's texts and `tries` ways of looking tried.
fn node(seed: &[&str], tries: usize) -> Node {
    let mut node = Node::new("0 lab", loom::member::LIMITS, 7, 1);
    node.looks = true;
    seed.iter().for_each(|t| node.learn_public(t.as_bytes()));
    for _ in 0..tries {
        node.propose();
    }
    node
}

/// The bits a byte `node`'s mix spends on `windows`.
fn reads(node: &Node, windows: &[Vec<u32>]) -> f64 {
    let base = node.counted(windows);
    let cards: Vec<Vec<f32>> = node.kept.iter().map(|k| node.chances(k, windows, &base)).collect();
    let mut all: Vec<&[f32]> = vec![&base];
    all.extend(cards.iter().map(Vec::as_slice));
    mix::bits(&all) / base.len().max(1) as f64
}

fn shuffled(text: &str, rng: &mut tiny::Rng) -> String {
    let mut lines: Vec<&str> = text.lines().collect();
    for i in (1..lines.len()).rev() {
        lines.swap(i, rng.below(i + 1));
    }
    lines.join("\n") + "\n"
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|x| x.parse::<usize>().ok());
    let (Some(count), Some(tries)) = (n(3), n(4)) else {
        eprintln!("usage: gives SEED DIR SUFFIX COUNT TRIES [OTHER...]");
        std::process::exit(2);
    };
    let seed = std::fs::read_to_string(&a[0]).unwrap_or_default();
    let seed: Vec<&str> = seed.split(BREAK).filter(|t| !t.is_empty()).collect();
    let all = lab::files(Path::new(&a[1]), &a[2], usize::MAX);
    let fresh = |t: &&Vec<u8>| {
        let text = std::str::from_utf8(t).unwrap_or("");
        loom::gift::fits(t) && t.len() <= GIFT && !seed.contains(&text)
    };
    let fresh: Vec<&Vec<u8>> = all.iter().filter(fresh).collect();
    // Spread over the folder: every so-many-th, the first COUNT to give, as many to test on.
    let step = (fresh.len() / (2 * count).max(1)).max(1);
    let picked: Vec<&Vec<u8>> = fresh.iter().step_by(step).copied().collect();
    let (gifts, unseen) = picked.split_at(count.min(picked.len()));
    let unseen: Vec<Vec<u32>> = unseen.iter().take(count).map(|t| tokens(t)).collect();
    println!(
        "seed {} texts, {} of {} fresh texts given, {} bytes to test on",
        seed.len(),
        gifts.len(),
        fresh.len(),
        unseen.iter().map(Vec::len).sum::<usize>()
    );

    let mut first = node(&seed, tries);
    let (bits, judged) = first.bits();
    println!(
        "the node: {:.3} bits a byte on {judged} judged, {} cards",
        bits / judged as f64,
        first.kept.len()
    );
    let mut rng = tiny::Rng::new(11);
    // What is no gift worth taking.
    let mut others: Vec<(String, Vec<u8>)> = Vec::new();
    for path in a.iter().skip(5) {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let name =
            Path::new(path).file_name().map_or(String::new(), |f| f.to_string_lossy().into());
        let mut at = 0;
        for k in 0..4 {
            let mut end = (at + PIECE).min(text.len());
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            if end > at {
                others.push((format!("{name}#{k}"), text.as_bytes()[at..end].to_vec()));
            }
            at = end;
        }
    }
    for k in 0..4 {
        let chance: Vec<u8> = (0..PIECE).map(|_| b' ' + rng.below(95) as u8).collect();
        others.push((format!("chance#{k}"), chance));
    }
    others.push(("one letter".into(), vec![b'a'; PIECE]));
    others.push(("one line".into(), "state count: int = 0\n".repeat(PIECE / 21).into_bytes()));
    for (k, g) in gifts.iter().take(4).enumerate() {
        let text = std::str::from_utf8(g).unwrap_or("");
        others.push((format!("lines mixed#{k}"), shuffled(text, &mut rng).into_bytes()));
        others.push((format!("back to front#{k}"), g.iter().rev().copied().collect()));
    }
    // The text the node judges by: the answers, whole, and with every 31st byte changed.
    for (k, w) in first.tape.texts(Use::Judge, 16 << 10).iter().take(3).enumerate() {
        let text: Vec<u8> = w.iter().skip(1).map(|t| *t as u8).collect();
        let near: Vec<u8> =
            text.iter().enumerate().map(|(i, b)| if i % 31 == 30 { b'x' } else { *b }).collect();
        others.push((format!("the judged#{k}"), text));
        others.push((format!("near the judged#{k}"), near));
    }
    others.retain(|o| loom::gift::fits(&o.1));

    let line = |what: &str, len: usize, w: Option<Weighed>| match w {
        None => println!("{what:22} {len:5}  nothing to learn from"),
        Some(w) => println!(
            "{what:22} {len:5} {:5} {:6.3} {:6.2} {:6.2} {:6.2} {:9.2} {:7.3} {:7.3} {:?}",
            w.bytes,
            w.reads / w.bytes.max(1) as f64,
            w.like(),
            w.worst,
            w.best,
            w.wide.0 - w.wide.1,
            w.tells(),
            w.alone,
            w.verdict()
        ),
    };
    println!(
        "{:22} {:>5} {:>5} {:>6} {:>6} {:>6} {:>6} {:>9} {:>7} {:>7} by the rule",
        "text", "bytes", "news", "reads", "times", "worst", "best", "counts", "a byte", "stretch"
    );
    let mut saved: Vec<(f64, f64, bool)> = Vec::new();
    let mut stretch: Vec<(f64, f64, f64)> = Vec::new();
    for (k, g) in gifts.iter().enumerate() {
        let w = first.weigh(g);
        if k < 40 {
            line(&format!("gift#{k}"), g.len(), w);
        }
        if let Some(w) = w {
            saved.push((w.like(), w.tells(), w.verdict() == Taken::Kept));
            stretch.push((w.worst, w.best, w.alone));
        }
    }
    for (what, text) in &others {
        line(what, text.len(), first.weigh(text));
    }
    // How a gift reads against the node's own held-out text, and what it saves for each
    // byte learned: the two a rule can go by.
    let quantiles = |mut by: Vec<f64>| {
        by.sort_by(f64::total_cmp);
        let at = |q: f64| by.get(((by.len() as f64 - 1.0) * q) as usize).copied().unwrap_or(0.0);
        [0.0, 0.1, 0.5, 0.9, 0.95, 0.99, 1.0].map(at)
    };
    println!(
        "{} gifts with something to learn; least, 10%, half, 90%, 95%, 99%, most:",
        saved.len()
    );
    println!(
        "  read at, times the node's own rate: {:.2?}",
        quantiles(saved.iter().map(|s| s.0).collect())
    );
    println!(
        "  counts save, bits a byte learned:   {:.3?}",
        quantiles(saved.iter().map(|s| s.1).collect())
    );
    let of = |f: fn(&(f64, f64, f64)) -> f64| quantiles(stretch.iter().map(f).collect());
    println!("  its worst stretch, times the node's:  {:.2?}", of(|s| s.0));
    println!("  its best stretch, times the node's:   {:.2?}", of(|s| s.1));
    println!("  saved on a held-out stretch, a byte:  {:.3?}", of(|s| s.2));
    println!("  kept by the rule: {} of them", saved.iter().filter(|s| s.2).count());
    let env =
        |name: &str, or: f64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (like, cap) = (env("LIKE", loom::node::LIKE), env("TELLS", loom::node::TELLS));
    let reads_like = move |w: &Weighed| w.worst <= like;
    let tells = move |w: &Weighed| w.alone > cap || w.together > loom::node::ALL;

    // Each rule in turn, the others mixed in among the gifts.
    type Rule<'a> = (&'static str, Box<dyn Fn(&Weighed) -> bool + 'a>);
    let rules: [Rule; 4] = [
        ("none", Box::new(|_| false)),
        ("all", Box::new(|_| true)),
        ("like", Box::new(reads_like)),
        ("rule", Box::new(move |w| reads_like(w) && !tells(w))),
    ];
    let test = first.tape.texts(Use::Test, 32 << 10);
    // As a device does it: the node's own rule, 256 KB kept (or `ROOM` KB, to measure what
    // more or less room is worth), the oldest making way.
    let room = std::env::var("ROOM").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(256);
    {
        let mut node = node(&seed, tries);
        let mut held = std::collections::VecDeque::new();
        let (mut ways, mut most, mut kept, mut junk) = (0, 0f64, 0, 0);
        let mut give = |node: &mut Node, who: &str, text: &[u8]| -> bool {
            let Some(gift) = Gift::new(who, text) else { return false };
            loop {
                let together = node.weigh(text).map_or(0.0, |w| w.together);
                match node.take(&gift) {
                    Taken::Kept => {
                        held.push_back((gift.name(), text.len()));
                        most = most.max(together);
                        while held.iter().map(|h| h.1).sum::<usize>() > room << 10 {
                            node.forget(held.pop_front().map_or(0, |h| h.0));
                        }
                        return true;
                    }
                    Taken::Full if !held.is_empty() => {
                        node.forget(held.pop_front().map_or(0, |h| h.0));
                        ways += 1;
                    }
                    _ => return false,
                }
            }
        };
        let mut other = others.iter();
        for (k, g) in gifts.iter().enumerate() {
            kept += usize::from(give(&mut node, "1 giver", g));
            if k % 3 == 2 {
                if let Some((_, text)) = other.next() {
                    junk += usize::from(give(&mut node, "2 other", text));
                }
            }
        }
        let (bits, judged) = node.bits();
        println!(
            "a tape  kept {kept:3} gifts and {junk:2} others in turn, {ways} made way for what \
             the rest told, the most all saved together {most:.3}: judged {:.3}, test {:.3}, \
             unseen {:.3}, learning from {}",
            bits / judged as f64,
            reads(&node, &test),
            reads(&node, &unseen),
            node.learned()
        );
    }
    for (name, rule) in rules {
        let mut node = node(&seed, tries);
        let (mut kept, mut junk, mut bytes) = (0, 0, 0);
        let mut other = others.iter();
        for (k, g) in gifts.iter().enumerate() {
            let Some(gift) = Gift::new("1 giver", g) else { continue };
            if node.take_if(&gift, &rule) {
                (kept, bytes) = (kept + 1, bytes + g.len());
            }
            if k % 3 == 2 {
                let Some((_, text)) = other.next() else { continue };
                let Some(gift) = Gift::new("2 other", text) else { continue };
                junk += usize::from(node.take_if(&gift, &rule));
            }
        }
        let (bits, judged) = node.bits();
        println!(
            "{name:7} kept {kept:3} gifts ({bytes} bytes) and {junk:2} others: judged {:.3}, \
             test {:.3}, unseen {:.3}, learning from {}",
            bits / judged as f64,
            reads(&node, &test),
            reads(&node, &unseen),
            node.learned()
        );
    }
}
