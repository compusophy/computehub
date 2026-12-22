//! `crowd`: one model trained by a crowd of devices with no one in charge, and the test of
//! whether a weak device adds to a strong one.
//!
//! Each member trains its own copy of the model on its own draw of the corpus, at whatever speed
//! it has. Now and then it leaves its weights in a shared place and takes the mean of its own
//! with the latest each other member left there (gossip averaging). Nobody hands out work and
//! nobody waits for anybody: a member that leaves stops being averaged in, and one that joins
//! starts from the same first weights as all.
//!
//! - `crowd prep DIR [VOCAB]`: the corpus's training stream, its held-out windows and the first
//!   weights, which every member starts from, into DIR.
//! - `crowd member DIR NAME THREADS SEED MINUTES SYNC [alone]`: a member that trains for MINUTES,
//!   averaging every SYNC of its own steps (never, with `alone`), and keeps its weights every
//!   minute in DIR/snap/ for judging afterwards, so judging costs it nothing.
//! - `crowd judge DIR WINDOWS`: the held-out loss of every kept snapshot, on the first WINDOWS
//!   held-out windows.
//! - `crowd sim DIR alone N` | `crowd sim DIR add|mean N R`: the test without devices fighting
//!   over one machine's cores. Time runs in a strong member's steps: it takes N; a weak member, R
//!   times slower, one each R of them, every step on all the machine's threads, the members in
//!   turn. `add` takes in the others' own steps' changes, which keeps all the work each member
//!   did; `mean`, the mean of the weights, the old rule. Prints both members' held-out loss on
//!   80 windows at each quarter.
//!
//! All members of a run share DIR; on one machine that is a folder, across machines what the
//! mesh relays. The schedule is by time: every member's rate warms up over the first twentieth of
//! its minutes and falls a cosine to a tenth by the end.

#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;
use std::time::Instant;

use tiny::{Config, Model, Rng, Tokenizer, Trainer};

const LR: f32 = 3e-3;
const BATCH: usize = 8;
const SEED: u64 = 1729;
/// The same shape `lab train` trains (see `programs/lab/data/results.md`).
const SHAPE: (usize, usize, usize, usize) = (1024, 128, 4, 4);

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let s = |i: usize| a.get(i).map(String::as_str).unwrap_or("");
    let n = |i: usize| s(i).parse::<u64>().ok();
    let code = match (s(0), a.len()) {
        ("prep", 2 | 3) => prep(Path::new(s(1)), n(2).unwrap_or(512) as usize),
        ("member", 7 | 8) => match (n(3), n(4), n(5), n(6)) {
            (Some(t), Some(seed), Some(min), Some(sync)) => {
                member(Path::new(s(1)), s(2), (t as usize, seed), (min, sync), s(7) == "alone")
            }
            _ => usage(),
        },
        ("judge", 3) => n(2).map_or_else(usage, |w| judge(Path::new(s(1)), w as usize)),
        ("sim", 4) if s(2) == "alone" => {
            n(3).map_or_else(usage, |n| sim(Path::new(s(1)), None, n, 1))
        }
        ("sim", 5) => match (s(2), n(3), n(4)) {
            ("add", Some(n), Some(r)) if r > 0 => sim(Path::new(s(1)), Some(Rule::Add), n, r),
            ("mean", Some(n), Some(r)) if r > 0 => sim(Path::new(s(1)), Some(Rule::Mean), n, r),
            _ => usage(),
        },
        _ => usage(),
    };
    std::process::exit(code);
}

fn usage() -> i32 {
    eprintln!(
        "usage: crowd prep DIR [VOCAB] | member DIR NAME THREADS SEED MINUTES SYNC [alone] | \
         judge DIR WINDOWS | sim DIR alone N | sim DIR add|mean N R"
    );
    2
}

fn prep(dir: &Path, vocab: usize) -> i32 {
    let c = lab::corpus::Corpus::build(&lab::root(), 8);
    let texts: Vec<&str> = c.train().map(|p| p.text.as_str()).collect();
    let tok = Tokenizer::train(&texts, vocab);
    let (ctx, dim, layers, heads) = SHAPE;
    let cfg = Config { vocab: tok.vocab(), ctx, dim, layers, heads };
    let Ok(model) = Model::new(cfg, SEED) else { return 1 };
    let stream = lab::stream(&c, &tok, SEED);
    let held: Vec<u32> = lab::held(&c, &tok, ctx)
        .iter()
        .flat_map(|w| std::iter::once(w.len() as u32).chain(w.iter().copied()))
        .collect();
    let first = match tiny::save(&model, &tok, "the crowd's first weights") {
        Ok(b) => b,
        Err(e) => return fail(&e.to_string()),
    };
    let wrote = fs::create_dir_all(dir.join("snap"))
        .and_then(|_| fs::create_dir_all(dir.join("w")))
        .and_then(|_| fs::write(dir.join("first.bin"), first))
        .and_then(|_| fs::write(dir.join("stream.u32"), words(&stream)))
        .and_then(|_| fs::write(dir.join("held.u32"), words(&held)));
    match wrote {
        Ok(()) => {
            println!("{} tokens to train on, {} held out; {cfg:?}", stream.len(), held.len());
            0
        }
        Err(e) => fail(&e.to_string()),
    }
}

fn fail(e: &str) -> i32 {
    eprintln!("{e}");
    1
}

fn words(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn unwords(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}

/// Weights as left in the shared place: steps taken, then the parameters.
fn put(path: &Path, steps: u64, params: &[f32]) -> std::io::Result<()> {
    let mut b = steps.to_le_bytes().to_vec();
    b.extend(params.iter().flat_map(|p| p.to_le_bytes()));
    let part = path.with_extension("part");
    fs::write(&part, b)?;
    fs::rename(part, path)
}

fn get(path: &Path, len: usize) -> Option<(u64, Vec<f32>)> {
    let b = fs::read(path).ok()?;
    if b.len() != 8 + 4 * len {
        return None;
    }
    let steps = u64::from_le_bytes(b[..8].try_into().ok()?);
    let p = b[8..].chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
    Some((steps, p.collect()))
}

fn rate(done: f64) -> f32 {
    let warm = 0.05;
    if done < warm {
        return LR * (done / warm) as f32;
    }
    let d = ((done - warm) / (1.0 - warm)).min(1.0) as f32;
    LR * (0.1 + 0.45 * (1.0 + (std::f32::consts::PI * d).cos()))
}

fn member(
    dir: &Path,
    name: &str,
    (threads, seed): (usize, u64),
    (minutes, sync): (u64, u64),
    alone: bool,
) -> i32 {
    let (first, stream) = match (fs::read(dir.join("first.bin")), fs::read(dir.join("stream.u32")))
    {
        (Ok(f), Ok(s)) => (f, unwords(&s)),
        _ => return fail("run `crowd prep` first"),
    };
    let Ok((model, _, _)) = tiny::load(&first) else { return fail("first.bin does not read") };
    let ctx = model.cfg.ctx;
    let mut t = Trainer::new(model, threads);
    let mut rng = Rng::new(seed);
    let (start, all) = (Instant::now(), minutes as f64 * 60.0);
    let (mut steps, mut kept, mut heard) = (0u64, 0u64, std::collections::BTreeMap::new());
    let mine = dir.join("w").join(format!("{name}.w"));
    loop {
        let secs = start.elapsed().as_secs_f64();
        // A snapshot each minute, for judging afterwards.
        if secs >= kept as f64 * 60.0 {
            let snap = dir.join("snap").join(format!("{name}-{kept:03}.w"));
            if let Err(e) = put(&snap, steps, &t.model.params) {
                return fail(&e.to_string());
            }
            kept += 1;
        }
        if secs >= all {
            break;
        }
        let windows: Vec<Vec<u32>> = (0..BATCH)
            .map(|_| {
                let at = rng.below(stream.len().saturating_sub(ctx + 1).max(1));
                stream[at..(at + ctx + 1).min(stream.len())].to_vec()
            })
            .collect();
        let s = t.step(&windows, rate(secs / all), 1.0);
        steps += 1;
        if steps % sync == 0 {
            if let Err(e) = put(&mine, steps, &t.model.params) {
                return fail(&e.to_string());
            }
            let mut others = Vec::new();
            if !alone {
                for e in fs::read_dir(dir.join("w")).into_iter().flatten().flatten() {
                    let p = e.path();
                    let theirs = p.file_stem().map(|s| s.to_string_lossy().into_owned());
                    if p == mine || p.extension().is_none_or(|x| x != "w") {
                        continue;
                    }
                    let Some(who) = theirs else { continue };
                    if let Some((at, w)) = get(&p, t.model.params.len()) {
                        // Only weights left since this member last took them in.
                        if heard.get(&who) != Some(&at) {
                            heard.insert(who, at);
                            others.push(w);
                        }
                    }
                }
            }
            let k = others.len() as f32 + 1.0;
            for (i, p) in t.model.params.iter_mut().enumerate() {
                let sum: f32 = others.iter().map(|w| w[i]).sum();
                *p = (*p + sum) / k;
            }
            println!(
                "{name} step {steps} {:.1} min loss {:.4}, averaged with {}",
                secs / 60.0,
                s.loss,
                others.len()
            );
        }
    }
    println!("{name}: {steps} steps in {minutes} minutes on {threads} threads");
    0
}

/// The first `windows` held-out windows.
fn held(dir: &Path, windows: usize) -> Option<Vec<Vec<u32>>> {
    let held = unwords(&fs::read(dir.join("held.u32")).ok()?);
    let mut seqs = Vec::new();
    let mut at = 0;
    while at < held.len() && seqs.len() < windows {
        let n = held[at] as usize;
        seqs.push(held.get(at + 1..(at + 1 + n).min(held.len()))?.to_vec());
        at += 1 + n;
    }
    Some(seqs)
}

fn judge(dir: &Path, windows: usize) -> i32 {
    let (Ok(first), Some(seqs)) = (fs::read(dir.join("first.bin")), held(dir, windows)) else {
        return fail("run `crowd prep` first");
    };
    let Ok((model, _, _)) = tiny::load(&first) else { return fail("first.bin does not read") };
    let mut t = Trainer::new(model, 8);
    let mut snaps: Vec<_> =
        fs::read_dir(dir.join("snap")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    snaps.sort();
    for p in snaps {
        let Some((steps, w)) = get(&p, t.model.params.len()) else { continue };
        t.model.params = w;
        let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        println!("{name} steps {steps} held {:.4}", t.eval(&seqs));
    }
    0
}

/// How a member takes in the others' work.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// Add each other member's own steps' changes since it last heard them: all the work done
    /// counts, whoever did it.
    Add,
    /// The mean of its weights and the latest each other left.
    Mean,
}

/// A member in the simulation: its model and optimizer, its draw of the corpus, the sum of its
/// own steps' changes, and what it last took in from each other member (when and what).
struct Sim {
    t: Trainer,
    rng: Rng,
    own: Vec<f32>,
    heard: Vec<Option<(u64, Vec<f32>)>>,
}

/// What each member last left: when it left it, and its own changes (`Add`) or its weights.
type Left = Vec<Option<(u64, Vec<f32>)>>;

fn sim(dir: &Path, rule: Option<Rule>, n: u64, r: u64) -> i32 {
    let (Ok(first), Ok(stream), Some(seqs)) =
        (fs::read(dir.join("first.bin")), fs::read(dir.join("stream.u32")), held(dir, 80))
    else {
        return fail("run `crowd prep` first");
    };
    let stream = unwords(&stream);
    let Ok((model, _, _)) = tiny::load(&first) else { return fail("first.bin does not read") };
    let ctx = model.cfg.ctx;
    let size = model.params.len();
    let count = if rule.is_some() { 2 } else { 1 };
    let mut ms: Vec<Sim> = (0..count)
        .map(|i| Sim {
            t: Trainer::new(model.clone(), 8),
            rng: Rng::new(1 + i as u64),
            own: vec![0.0; size],
            heard: vec![None; count],
        })
        .collect();
    let mut left: Left = vec![None; count];
    // The strong member takes in and leaves every 4 of its steps; the weak, every one of its own.
    let every = [4, 1];
    for time in 1..=n {
        let lr = rate((time - 1) as f64 / n as f64);
        for i in 0..count {
            if i == 1 && time % r != 0 {
                continue;
            }
            let m = &mut ms[i];
            let windows: Vec<Vec<u32>> = (0..BATCH)
                .map(|_| {
                    let at = m.rng.below(stream.len().saturating_sub(ctx + 1).max(1));
                    stream[at..(at + ctx + 1).min(stream.len())].to_vec()
                })
                .collect();
            let before = m.t.model.params.clone();
            m.t.step(&windows, lr, 1.0);
            for ((o, a), b) in m.own.iter_mut().zip(&m.t.model.params).zip(&before) {
                *o += a - b;
            }
            let steps = if i == 0 { time } else { time / r };
            if let Some(rule) = rule.filter(|_| steps % every[i] == 0) {
                take_in(m, i, rule, &left);
                let mine = if rule == Rule::Add { m.own.clone() } else { m.t.model.params.clone() };
                left[i] = Some((time, mine));
            }
        }
        if time % (n / 4).max(1) == 0 || time == n {
            let held: Vec<String> =
                ms.iter_mut().map(|m| format!("{:.4}", m.t.eval(&seqs))).collect();
            let arm = match rule {
                None => "alone",
                Some(Rule::Add) => "add",
                Some(Rule::Mean) => "mean",
            };
            println!("{arm} time {time} of {n}: held {}", held.join(" "));
        }
    }
    0
}

/// Member `me` takes in what each other member left since it last heard from it.
fn take_in(m: &mut Sim, me: usize, rule: Rule, left: &Left) {
    let mut others = Vec::new();
    for (j, l) in left.iter().enumerate() {
        let Some((when, theirs)) = l else { continue };
        let new = m.heard[j].as_ref().is_none_or(|h| h.0 != *when);
        if j == me || !new {
            continue;
        }
        if rule == Rule::Add {
            let zero = vec![0.0; theirs.len()];
            let before = m.heard[j].as_ref().map_or(&zero, |h| &h.1);
            for ((p, a), b) in m.t.model.params.iter_mut().zip(theirs).zip(before) {
                *p += a - b;
            }
        } else {
            others.push(theirs);
        }
        m.heard[j] = Some((*when, theirs.clone()));
    }
    if !others.is_empty() {
        let k = others.len() as f32 + 1.0;
        for (i, p) in m.t.model.params.iter_mut().enumerate() {
            *p = (*p + others.iter().map(|w| w[i]).sum::<f32>()) / k;
        }
    }
}
