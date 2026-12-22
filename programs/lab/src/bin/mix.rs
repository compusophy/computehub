//! `mix`: do predictors of different kinds add up? The test of the loom in miniature.
//!
//! A card is anything that gives each next token a chance: here the transformer (`tiny`) and
//! counts of the training tokens read at several orders. The loom mixes the cards' chances
//! token by token, trusting each card by how it has predicted so far, and never looks ahead.
//! Mixing chances needs nothing of a card but the chance it gave the token that came, so cards
//! of any kind, size and maker mix; mixing weights (`crowd`) needs the same model on every
//! device.
//!
//! `mix DIR WEIGHTS ORDER [PROGRAMS]`: DIR as `crowd prep` leaves it (the training stream and the
//! held-out windows), WEIGHTS a file `lab train` kept, ORDER the longest count's. Prints each
//! card's held-out loss and each mixer's, in nats a token. With PROGRAMS, the first that many
//! held-out programs go to DIR/cards/ for cards made elsewhere (another model, another
//! tokenizer) to be mixed in: each one's text (`NNN.txt`) and a line a token (`NNN.tsv`: its
//! bytes' count, then the chance each card here gave it), and two training programs to show
//! such a card the language (`shots.txt`).

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use tiny::{Ngram, Session};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let order = a.get(2).and_then(|o| o.parse::<usize>().ok()).filter(|&o| o >= 2);
    let dump = a.get(3).map(|k| k.parse::<usize>().ok());
    let code = match (a.len(), order, dump) {
        (3, Some(order), _) => run(Path::new(&a[0]), Path::new(&a[1]), order, 0),
        (4, Some(order), Some(Some(k))) => run(Path::new(&a[0]), Path::new(&a[1]), order, k),
        _ => {
            eprintln!("usage: mix DIR WEIGHTS ORDER [PROGRAMS]");
            2
        }
    };
    std::process::exit(code);
}

fn fail(e: &str) -> i32 {
    eprintln!("{e}");
    1
}

fn unwords(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// A card: its name and the chance it gave each token that came, over every window in turn.
type Card = (String, Vec<f64>);

fn run(dir: &Path, weights: &Path, order: usize, dump: usize) -> i32 {
    let (Ok(stream), Ok(held), Ok(weights)) =
        (fs::read(dir.join("stream.u32")), fs::read(dir.join("held.u32")), fs::read(weights))
    else {
        return fail("needs DIR/stream.u32, DIR/held.u32 (`crowd prep`) and the weights");
    };
    let (stream, held) = (unwords(&stream), unwords(&held));
    let Ok((model, tok, _)) = tiny::load(&weights) else { return fail("the weights do not read") };
    let mut seqs: Vec<Vec<u32>> = Vec::new();
    let mut at = 0;
    while at < held.len() {
        let n = held[at] as usize;
        seqs.push(held[at + 1..(at + 1 + n).min(held.len())].to_vec());
        at += 1 + n;
    }
    let vocab = model.cfg.vocab;
    if stream.iter().chain(seqs.iter().flatten()).any(|&t| t as usize >= vocab) {
        return fail("the weights' tokens are not DIR's");
    }

    // The transformer's chances, windows shared out over the threads.
    let threads = 4;
    let mut per: Vec<Vec<f64>> = vec![Vec::new(); seqs.len()];
    std::thread::scope(|sc| {
        let (model, seqs) = (&model, &seqs);
        let hands: Vec<_> = (0..threads)
            .map(|w| {
                sc.spawn(move || {
                    let mut out = Vec::new();
                    let mut s = Session::new(model);
                    for (i, seq) in seqs.iter().enumerate().skip(w).step_by(threads) {
                        s.reset();
                        let mut ps = Vec::with_capacity(seq.len());
                        for pair in seq.windows(2) {
                            ps.push(chance(s.feed(pair[0]), pair[1]));
                        }
                        out.push((i, ps));
                    }
                    out
                })
            })
            .collect();
        for h in hands {
            for (i, ps) in h.join().unwrap_or_default() {
                per[i] = ps;
            }
        }
    });
    let mut cards: Vec<Card> = vec![("tiny".into(), per.concat())];

    // The counts: one count of the longest order, read at each order.
    let mut g = Ngram::train(&stream, order, vocab);
    for n in 2..=order {
        g.at_order(n);
        let mut ps = Vec::new();
        for s in &seqs {
            for i in 1..s.len() {
                ps.push(g.prob(&s[..i], s[i]));
            }
        }
        cards.push((format!("{n}-gram"), ps));
    }
    let tokens = cards[0].1.len();
    if cards.iter().any(|c| c.1.len() != tokens) {
        return fail("a window was lost");
    }
    if dump > 0 {
        if let Err(e) = cards_out(&dir.join("cards"), &tok, (&stream, &seqs), &cards, dump) {
            return fail(&e.to_string());
        }
    }
    println!("{tokens} held-out tokens in {} windows; nats a token, lower is better\n", seqs.len());
    let alone: Vec<f64> = cards.iter().map(|c| mean(&c.1)).collect();
    for (c, l) in cards.iter().zip(&alone) {
        println!("{:>8} alone {l:.4}", c.0);
    }
    let best = (0..cards.len()).min_by(|&a, &b| alone[a].total_cmp(&alone[b])).unwrap_or(0);
    println!("\nthe best card alone: {} at {:.4}\n", cards[best].0, alone[best]);

    // Each mix: tiny with the best count; then every card.
    let pair: Vec<&[f64]> = vec![&cards[0].1, &cards[best.max(1)].1];
    let all: Vec<&[f64]> = cards.iter().map(|c| c.1.as_slice()).collect();
    for (what, set) in
        [(format!("tiny + {}", cards[best.max(1)].0), &pair), ("every card".into(), &all)]
    {
        println!("{what}:");
        println!("  trust by all it has seen (Bayes)        {:.4}", online(set, 0.0));
        for share in [0.001, 0.01, 0.05] {
            let l = online(set, share);
            println!("  the same, a share {share} handed round    {l:.4}");
        }
    }

    // Fixed weights for the pair, fitted on the first half and scored on the second.
    let half = tokens / 2;
    let fit = |lam: f64, from: usize, to: usize| {
        let sum: f64 =
            (from..to).map(|t| -(lam * pair[0][t] + (1.0 - lam) * pair[1][t]).ln()).sum();
        sum / (to - from).max(1) as f64
    };
    let grid = (0..=20).map(|i| f64::from(i) / 20.0);
    let lam = grid.min_by(|&a, &b| fit(a, 0, half).total_cmp(&fit(b, 0, half))).unwrap_or(0.0);
    println!("\nfixed weights, fitted on the first half and scored on the second half:");
    println!(
        "  tiny alone {:.4}, {} alone {:.4}",
        fit(1.0, half, tokens),
        cards[best.max(1)].0,
        fit(0.0, half, tokens)
    );
    println!("  {lam:.2} of tiny and {:.2} of the count: {:.4}", 1.0 - lam, fit(lam, half, tokens));
    0
}

/// The first `programs` held-out programs for cards made elsewhere (see the top), into `dir`.
fn cards_out(
    dir: &Path,
    tok: &tiny::Tokenizer,
    (stream, seqs): (&[u32], &[Vec<u32>]),
    cards: &[Card],
    programs: usize,
) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    // Two training programs of a middling length, as the stream has them.
    let shots: Vec<String> = stream
        .split(|&t| t == tiny::EOS)
        .filter(|p| (150..450).contains(&p.len()))
        .take(2)
        .map(|p| tok.decode(p))
        .collect();
    fs::write(dir.join("shots.txt"), shots.join("\n\u{0}\n"))?;
    // A program is the windows from one that starts at an end token to the next that does.
    let (mut at, mut n) = (0usize, 0usize);
    let (mut text, mut rows) = (Vec::new(), String::new());
    for (w, s) in seqs.iter().enumerate() {
        for &t in s.iter().skip(1) {
            let piece = tok.piece(t);
            text.extend_from_slice(piece);
            rows += &piece.len().to_string();
            for c in cards {
                rows += &format!("\t{:e}", c.1[at]);
            }
            rows.push('\n');
            at += 1;
        }
        if seqs.get(w + 1).is_none_or(|next| next.first() == Some(&tiny::EOS)) {
            fs::write(dir.join(format!("{n:03}.txt")), &text)?;
            fs::write(dir.join(format!("{n:03}.tsv")), &rows)?;
            text.clear();
            rows.clear();
            n += 1;
            if n == programs {
                break;
            }
        }
    }
    let names: Vec<&str> = cards.iter().map(|c| c.0.as_str()).collect();
    fs::write(dir.join("cards.txt"), names.join("\n"))
}

/// The chance the softmax of `logits` gives `token`.
fn chance(logits: &[f32], token: u32) -> f64 {
    let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let sum: f64 = logits.iter().map(|&l| f64::from(l - max).exp()).sum();
    f64::from(logits.get(token as usize).copied().unwrap_or(f32::NEG_INFINITY) - max).exp() / sum
}

fn mean(p: &[f64]) -> f64 {
    -p.iter().map(|x| x.max(1e-300).ln()).sum::<f64>() / p.len().max(1) as f64
}

/// The mix's loss reading the tokens in turn, the cards' weights starting equal. A card's
/// weight is multiplied by the chance it gave the token that came (Bayes), and a `share` of all
/// the weight is then handed round equally, so a card that fell behind can come back: with no
/// share the mix ends as its best card, with one it follows whichever card is best just now.
fn online(cards: &[&[f64]], share: f64) -> f64 {
    let n = cards.len();
    let tokens = cards.first().map_or(0, |c| c.len());
    let mut each: Vec<_> = cards.iter().map(|c| c.iter()).collect();
    let mut w = vec![1.0 / n as f64; n];
    let mut loss = 0.0;
    for _ in 0..tokens {
        let p: Vec<f64> = each.iter_mut().map(|c| c.next().copied().unwrap_or(0.0)).collect();
        let mix: f64 = w.iter().zip(&p).map(|(w, p)| w * p).sum::<f64>().max(1e-300);
        loss -= mix.ln();
        for (w, p) in w.iter_mut().zip(&p) {
            *w = (1.0 - share) * *w * p / mix + share / n as f64;
        }
    }
    loss / tokens.max(1) as f64
}
