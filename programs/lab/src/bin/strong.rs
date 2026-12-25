//! `strong`: whether a node's cards add to a strong model's. The thesis is that any device,
//! however weak, adds to the strongest alone; the loom's own figures so far are of weak cards
//! helping each other. Here language models are cards too (the chance each gave every byte
//! that came, made elsewhere and read from files), and they are joined with a node's cards by
//! more rules than the loom's mix.
//!
//! `strong SEED TRIES CARDS...`: a node as a tab has it learns the texts of the file SEED
//! (parted as the page's seed is) and tries TRIES ways of looking. For the text it is judged
//! on and the text it is only tested on, each chunk named as `held` writes it, each model's
//! card is read from its folder, `CARDS/<kind>-<name>.txt.0.f32` (32-bit floats, a byte
//! each), the strongest model's folder first; a chunk some model has no card for is left out,
//! so a run still being made can be read. Says the bits a byte of the node's counts, its mix,
//! and each model alone; then, by the share of the weight handed round after each byte
//! ([`loom::mix::SHARE`] and smaller ones), of the first model with the node's counts, with
//! all the node's cards as equals, and with the node's own mix as one card (a mix of mixes:
//! the node speaks with one voice beside the model); and of all the models, alone and with
//! that voice. Then where the node's voice saved the first model bits, by how many bits the
//! model had spent on the byte.
//!
//! Then the ways of joining, a family at a time, each way's bits a byte. A way is chosen on
//! the judged text (the one that read it in the fewest bits) and that way alone is reported on
//! the test text: in how many chunks the two read in fewer bits than the model alone, and the
//! saving over the chunks drawn again at random, with putting back, a thousand times (the
//! middle 95% of those).
//!
//! - **Summed** (the loom's mix): each one's chance weighed and added, by share.
//! - **Summed, weights apart**: where the first model's folder also says all it gave before
//!   each byte (`...txt.0.all.f32`, 256 chances a byte), a set of weights for each place a
//!   byte falls in by how sure the model was ([`EDGES`]: the most it gave any byte), so the
//!   node is heard where the model is unsure and costs little where it is sure.
//! - **Multiplied** ([`Pool`]): each one's chances raised to a weight of its own and
//!   multiplied, the weights learned as the text is read, by rate ([`RATES`]), together or
//!   apart by how sure the model was. Of the model with the node's mix, with the node's counts,
//!   and with every card of the node's; and of the node's cards alone, against the node's mix.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

use loom::tape::Use;
use loom::{Node, VOCAB, mix};

const BREAK: &str = "\n\u{c}\n";
const SHARES: [f64; 6] = [0.05, 0.02, 0.01, 0.005, 0.002, 0.001];
/// The steps a mix by product learns its weights by: plain, and scaled (each weight's step
/// divided by the root of the squares of all its slopes so far, so a weight that has moved
/// much moves less).
const RATES: [f64; 4] = [0.0005, 0.001, 0.002, 0.005];
const SCALED: [f64; 5] = [0.005, 0.01, 0.02, 0.05, 0.1];
/// Where a mix that keeps its weights apart by how sure a reader was parts them: the most the
/// reader gave any byte, under the first of these, between two, or at least the last.
const EDGES: [f32; 4] = [0.5, 0.9, 0.99, 0.999];
/// The bytes a model's card gives a chance: a model knows no end of a text.
const BYTES: usize = 256;

/// A model's figures for a chunk, `len` of them: its card (`what` empty: the chance it gave
/// each byte that came) or all it gave before each byte (`what` "all.": 256 a byte).
fn floats(dir: &str, kind: &str, name: u64, what: &str, len: usize) -> Option<Vec<f32>> {
    let file = Path::new(dir).join(format!("{kind}-{name:016x}.txt.0.{what}f32"));
    let raw = std::fs::read(file).ok().filter(|r| r.len() == 4 * len)?;
    let chance = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]).max(loom::card::LEAST);
    Some(raw.chunks_exact(4).map(chance).collect())
}

/// These cards and those, as one list.
fn with<'a>(cards: &[&'a [f32]], more: &[&'a [f32]]) -> Vec<&'a [f32]> {
    [cards, more].concat()
}

/// The place a byte falls in by how sure a reader was before it came.
fn place(sure: f32) -> usize {
    EDGES.iter().filter(|e| sure >= **e).count()
}

/// The bits a mix of `cards` spends on each byte of a text when it keeps a set of weights for
/// each place a byte may fall in (`place`, known before the byte comes), `share` of a set's
/// weight handed round after each byte that fell there: [`mix`]'s rule, a set at a time.
fn apart(cards: &[&[f32]], place: &[usize], share: f64) -> Vec<f32> {
    let n = cards.len();
    let mut sets = vec![vec![1.0 / n as f64; n]; EDGES.len() + 1];
    let mut out = Vec::with_capacity(place.len());
    for (i, at) in place.iter().enumerate() {
        let w = &mut sets[*at];
        let p = |c: &&[f32]| f64::from(c[i]);
        let mix: f64 = w.iter().zip(cards).map(|(w, c)| w * p(c)).sum::<f64>().max(1e-300);
        out.push(-mix.log2() as f32);
        for (w, c) in w.iter_mut().zip(cards) {
            *w = (1.0 - share) * *w * p(c) / mix + share / n as f64;
        }
    }
    out
}

/// A mix by product: each reader's chances for the next byte raised to a weight of its own
/// and multiplied, then made to sum to one. The weights are learned as the text is read: after
/// each byte, each moves by `rate` down the slope of the bits just spent. A set of weights for
/// each place a byte may fall in.
struct Pool {
    rate: f64,
    /// Whether a weight's step is scaled by its slopes so far, and the sum of their squares.
    scaled: bool,
    slopes: Vec<Vec<f64>>,
    sets: Vec<Vec<f64>>,
    /// The bits spent on each byte so far.
    bits: Vec<f32>,
}

impl Pool {
    /// A mix by product whose readers start with the weights `start`, in every one of `places`.
    fn new(start: &[f64], places: usize, rate: f64, scaled: bool) -> Pool {
        let (sets, slopes) = (vec![start.to_vec(); places], vec![vec![1.0; start.len()]; places]);
        Pool { rate, scaled, slopes, sets, bits: Vec::new() }
    }

    /// The byte `came`, which fell in `place`: `logs` is each reader's chance for every byte
    /// before it came, as natural logarithms, a row of [`BYTES`] a reader.
    fn read(&mut self, logs: &[f64], place: usize, came: usize) {
        let place = place.min(self.sets.len() - 1);
        let (w, slopes) = (&mut self.sets[place], &mut self.slopes[place]);
        let mut s = [0.0f64; BYTES];
        for (w, row) in w.iter().zip(logs.chunks_exact(BYTES)) {
            if *w != 0.0 {
                s.iter_mut().zip(row).for_each(|(s, l)| *s += *w * l);
            }
        }
        let top = s.iter().fold(f64::MIN, |a, b| a.max(*b));
        let mut all = 0.0;
        for s in &mut s {
            *s = (*s - top).exp();
            all += *s;
        }
        self.bits.push(-(s[came] / all).max(1e-300).log2() as f32);
        for ((w, g), row) in w.iter_mut().zip(slopes).zip(logs.chunks_exact(BYTES)) {
            let slope = s.iter().zip(row).map(|(p, l)| p * l).sum::<f64>() / all - row[came];
            *g += slope * slope;
            let step = if self.scaled { self.rate / g.sqrt() } else { self.rate };
            *w = (*w - step * slope).clamp(-1.0, 8.0);
        }
    }
}

/// A way of joining by product, and what it is told of each byte: which readers' rows it
/// reads (from the row `from`, as many as it has weights) and whose sureness parts its weights
/// (`by`: 0 no one's, 1 the model's, 2 the node's counts').
struct Joined {
    family: &'static str,
    way: String,
    from: usize,
    by: usize,
    pool: Pool,
}

/// In how many chunks `both` read in fewer bits than `alone` (the bits each spent on every
/// byte of `windows`), the saving in all, and the middle 95% of the saving over the chunks
/// drawn again at random, with putting back, a thousand times.
fn sureness(alone: &[f32], both: &[f32], windows: &[Vec<u32>]) -> String {
    let mut at = 0;
    let mut chunks = Vec::new();
    for w in windows {
        let n = w.len() - 1;
        let sum = |bits: &[f32]| bits[at..at + n].iter().map(|b| f64::from(*b)).sum::<f64>();
        chunks.push((sum(alone), sum(both)));
        at += n;
    }
    let won = chunks.iter().filter(|c| c.1 < c.0).count();
    let saving = |picked: &[(f64, f64)]| {
        let (a, b) = picked.iter().fold((0.0, 0.0), |s, c| (s.0 + c.0, s.1 + c.1));
        100.0 * (1.0 - b / a)
    };
    let mut rng = tiny::Rng::new(7);
    let mut drawn: Vec<f64> = (0..1000)
        .map(|_| {
            let picked: Vec<(f64, f64)> =
                (0..chunks.len()).map(|_| chunks[rng.below(chunks.len())]).collect();
            saving(&picked)
        })
        .collect();
    drawn.sort_by(|a, b| a.total_cmp(b));
    format!(
        "fewer bits in {won} of {} chunks: {:.1}% fewer in all ({:.1}% to {:.1}%)",
        chunks.len(),
        saving(&chunks),
        drawn[25],
        drawn[974],
    )
}

/// Says a family of ways of joining: each way's bits a byte, and of one way how sure its
/// saving over `alone` is: the way that reads this text in the fewest bits where none is
/// `chosen` yet for the family (the judged text: it is chosen there), else the chosen one.
fn family(
    name: &str,
    ways: &[(String, Vec<f32>)],
    alone: &[f32],
    windows: &[Vec<u32>],
    chosen: &mut BTreeMap<String, usize>,
) {
    if ways.is_empty() {
        return;
    }
    let total = |bits: &[f32]| bits.iter().map(|b| f64::from(*b)).sum::<f64>();
    let bytes = alone.len() as f64;
    println!("  {name}:");
    for (way, bits) in ways {
        println!("    {way:<28} {:.4}", total(bits) / bytes);
    }
    let least = (0..ways.len()).min_by(|a, b| total(&ways[*a].1).total_cmp(&total(&ways[*b].1)));
    let (said, at) = match chosen.get(name) {
        Some(at) => ("as chosen on the judged text", *at),
        None => ("the least here, so chosen", least.unwrap_or(0)),
    };
    chosen.entry(name.to_string()).or_insert(at);
    let (way, bits) = &ways[at.min(ways.len() - 1)];
    println!("    {said}: {way}: {:.4}, {}", total(bits) / bytes, sureness(alone, bits, windows));
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (Some(seed), Some(tries)) = (a.first(), a.get(1).and_then(|t| t.parse::<usize>().ok()))
    else {
        eprintln!("usage: strong SEED TRIES CARDS...");
        std::process::exit(2);
    };
    let dirs = &a[2..];
    let seed = std::fs::read_to_string(seed).unwrap_or_default();
    let mut node = Node::new("0 lab", loom::member::LIMITS, 7, 1);
    node.looks = true;
    seed.split(BREAK).filter(|t| !t.is_empty()).for_each(|t| node.learn_public(t.as_bytes()));
    for _ in 0..tries {
        node.propose();
    }
    println!("the node keeps {} cards after {tries} tries", node.kept.len());
    let mut chosen = BTreeMap::new();
    for (what, kind) in [(Use::Judge, "judge"), (Use::Test, "test")] {
        // The chunks every model has a card for, as a card reads them, and those cards.
        let (mut windows, mut theirs) = (Vec::new(), vec![Vec::new(); dirs.len()]);
        let mut chunks: Vec<Vec<u8>> = Vec::new();
        // All the first model gave before each byte, if its folder says so of every chunk.
        let mut all = Some(Vec::new());
        let mut left = 0;
        for (name, chunk) in node.tape.of(what) {
            let cards: Option<Vec<Vec<f32>>> =
                dirs.iter().map(|d| floats(d, kind, *name, "", chunk.len())).collect();
            match cards {
                Some(cards) => {
                    windows.push(loom::tape::tokens(chunk));
                    chunks.push(chunk.clone());
                    theirs.iter_mut().zip(cards).for_each(|(all, c)| all.extend(c));
                    let said = dirs
                        .first()
                        .and_then(|d| floats(d, kind, *name, "all.", BYTES * chunk.len()));
                    all = all.zip(said).map(|(mut all, s)| {
                        all.extend(s);
                        all
                    });
                }
                None => left += 1,
            }
        }
        println!("\n{kind}: {} chunks ({left} more without every model's card)", windows.len());
        if windows.is_empty() {
            continue;
        }
        let all = all.filter(|_| !dirs.is_empty());
        let base = node.counted(&windows);
        let bytes = base.len() as f64;
        let ours: Vec<Vec<f32>> =
            node.kept.iter().map(|k| node.chances(k, &windows, &base)).collect();
        let mut loom: Vec<&[f32]> = vec![&base];
        loom.extend(ours.iter().map(Vec::as_slice));

        // The node reads each chunk as it reads any text, its weights equal at the start: the
        // chance its mix gave each byte, and every way of joining by product reads beside it.
        let rows = node.writer().each().len() / VOCAB;
        let lead = if all.is_some() { 2 } else { 0 };
        let mut joined: Vec<Joined> = Vec::new();
        let plain = RATES.iter().map(|r| (*r, false));
        for (rate, scaled) in plain.chain(SCALED.iter().map(|r| (*r, true))) {
            for (by, how) in [(0, "together"), (1, "apart")] {
                let way = format!("rate {rate}{} {how}", if scaled { " scaled" } else { "" });
                let mut add = |family, from, by, start: Vec<f64>| {
                    let places = if by == 0 { 1 } else { EDGES.len() + 1 };
                    let pool = Pool::new(&start, places, rate, scaled);
                    joined.push(Joined { family, way: way.clone(), from, by, pool });
                };
                let rest = |n: usize| [vec![1.0], vec![0.0; n]].concat();
                add("the node's cards multiplied", lead, 2 * by, vec![1.0 / rows as f64; rows]);
                if all.is_some() {
                    add("first x node's mix", 0, by, vec![0.0, 1.0]);
                    add("first x node's counts", 1, by, rest(1));
                    add("first x node's cards", 1, by, rest(rows));
                }
            }
        }
        let (mut penned, mut sure) = (Vec::new(), Vec::new());
        let mut logs = vec![0.0f64; (lead + rows) * BYTES];
        let mut at = 0;
        for chunk in &chunks {
            let mut writer = node.writer();
            for byte in chunk {
                let each = writer.each();
                let ours = logs[lead * BYTES..].chunks_exact_mut(BYTES);
                for (to, row) in ours.zip(each.chunks_exact(VOCAB)) {
                    to.iter_mut().zip(row).for_each(|(l, p)| *l = f64::from(*p).ln());
                }
                let counts = each[..BYTES].iter().fold(0.0f32, |a, b| a.max(*b));
                let mut model = 0.0f32;
                if let Some(all) = &all {
                    let gave = &all[at * BYTES..(at + 1) * BYTES];
                    model = gave.iter().fold(0.0f32, |a, b| a.max(*b));
                    let voice = writer.mixed();
                    let (v, m) = logs[..2 * BYTES].split_at_mut(BYTES);
                    let log = |p: &f32| f64::from(p.max(loom::card::LEAST)).ln();
                    v.iter_mut().zip(&voice).for_each(|(l, p)| *l = log(p));
                    m.iter_mut().zip(gave).for_each(|(l, p)| *l = log(p));
                }
                sure.push(place(model));
                for j in &mut joined {
                    let n = j.pool.sets[0].len();
                    let place = [0, place(model), place(counts)][j.by];
                    let rows = &logs[j.from * BYTES..(j.from + n) * BYTES];
                    j.pool.read(rows, place, usize::from(*byte));
                }
                penned.push(writer.read(*byte).1 as f32);
                at += 1;
            }
        }
        let voice: Vec<f32> = penned.iter().map(|b| (-b).exp2()).collect();
        let total = |bits: &[f32]| bits.iter().map(|b| f64::from(*b)).sum::<f64>() / bytes;

        println!("  {} bytes", base.len());
        println!("  the node's counts alone   {:.4}", mix::bits(&[&base]) / bytes);
        println!("  the node's mix            {:.4}", mix::bits(&loom) / bytes);
        println!("  the same, a chunk at a time {:.4}", total(&penned));
        let ways = |family: &str| -> Vec<(String, Vec<f32>)> {
            let of = joined.iter().filter(|j| j.family == family);
            of.map(|j| (j.way.clone(), j.pool.bits.clone())).collect()
        };
        let name = "the node's cards multiplied";
        family(name, &ways(name), &penned, &windows, &mut chosen);
        if theirs.is_empty() {
            continue;
        }
        let models: Vec<&[f32]> = theirs.iter().map(Vec::as_slice).collect();
        let first = models[0];
        for (d, c) in dirs.iter().zip(&models) {
            println!("  {d} alone   {:.4}", mix::bits(&[c]) / bytes);
        }
        println!(
            "  share   first+counts  first+node's cards  first+node's mix  all models  all+node's mix"
        );
        for share in SHARES {
            let read = |cards: Vec<&[f32]>| mix::shared(&cards, share) / bytes;
            println!(
                "  {share:<7} {:<13.4} {:<19.4} {:<17.4} {:<11.4} {:.4}",
                read(with(&[first], &[&base])),
                read(with(&[first], &loom)),
                read(with(&[first], &[&voice])),
                read(models.clone()),
                read(with(&models, &[&voice])),
            );
        }
        // Where the node's voice saved the first model bits, by what the model had spent.
        let (alone, both) = (mix::each(&[first]), mix::each(&[first, &voice]));
        println!("  the first model's bits on a byte: bytes, its bits, bits with the node's mix");
        for (lo, hi) in [(0.0, 0.1), (0.1, 1.0), (1.0, 4.0), (4.0, 8.0), (8.0, 99.0)] {
            let at = |b: &&f32| **b >= lo && **b < hi;
            let n = alone.iter().filter(at).count();
            let spent: f32 = alone.iter().filter(at).sum();
            let now: f32 = alone.iter().zip(&both).filter(|p| at(&p.0)).map(|p| *p.1).sum();
            println!("    {lo:>4} to {hi:<4} {n:>7} {spent:>9.0} {now:>9.0}");
        }
        // The ways of joining the first model and the node, a family at a time.
        let none = vec![0; alone.len()];
        let summed = |cards: &[&[f32]], place: &[usize]| -> Vec<(String, Vec<f32>)> {
            SHARES.iter().map(|s| (format!("share {s}"), apart(cards, place, *s))).collect()
        };
        let mut say = |name: &str, ways: Vec<(String, Vec<f32>)>| {
            family(name, &ways, &alone, &windows, &mut chosen);
        };
        say("first + node's mix", summed(&[first, &voice], &none));
        if all.is_none() {
            continue;
        }
        say("first + node's mix, weights apart", summed(&[first, &voice], &sure));
        say("first + node's counts, weights apart", summed(&[first, &base], &sure));
        say("first + node's cards, weights apart", summed(&with(&[first], &loom), &sure));
        for name in ["first x node's mix", "first x node's counts", "first x node's cards"] {
            say(name, ways(name));
        }
        println!("  how sure the first model was: bytes, its bits");
        for at in 0..=EDGES.len() {
            let here = alone.iter().zip(&sure).filter(|p| *p.1 == at);
            let (n, spent) = here.fold((0, 0.0), |s, p| (s.0 + 1, s.1 + f64::from(*p.0)));
            println!("    {at} {n:>7} {spent:>8.0}");
        }
    }
}
