//! `group`: does a strong model read better with weak devices beside it than with its own
//! device alone? The pilot of the plan "many devices against the best one".
//!
//! A collection is a folder of text files. A run deals its files, by whole file, to four
//! devices (a strong one and three weak), and sets others aside to be scored; near copies of
//! what a device may learn from are not scored. The strong device has a large model, served by
//! llama-server, which is shown the parts of the strong device's own text closest to each
//! file's beginning. Every device has a node of the loom. Six setups:
//!
//! 1. the best alone: the strong device, with every try the group has;
//! 2. the group: each device's node, on its own text, is a voice beside the model;
//! 3. sharing off: the strong device with its own tries;
//! 4. nothing new: as 2, but the weak devices hold copies of the strong one's text;
//! 5. ways only: the strong device hears the ways of looking the weak ones kept;
//! 6. all the text on the strong device, shown to its model and learned by its node.
//!
//! ```text
//! group read  HOST:PORT DIR RUN KB TEST_KB OUT own|all   the model reads the scored files
//! group nodes DIR RUN KB TEST_KB OUT                      the nodes learn, and read them
//! group score OUT...                                      every setup's bits, and what differs
//! ```
//!
//! KB is what each device has read, TEST_KB what is scored. `lab::token` says how the model
//! and the voices are joined: a fair predictor, scored by the model's own tokens.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use coder::json::{Json, quote};
use lab::token::{self, Blend, Place, Voice};
use loom::{Limits, Node};
use tiny::Rng;

/// The tokens the model names at a place; how many it is asked for when the one that came is
/// not among them: some, then a number past any model's.
const NAMED: usize = 100;
const MORE: [usize; 2] = [2000, 1_000_000];
/// The most bytes of a file a device has, and of one that is scored; the bytes of a scored
/// file that are only read; the least a scored file has.
const FILE: usize = 24 << 10;
const SCORED: usize = 4 << 10;
const BEGUN: usize = 512;
const LEAST: usize = 1500;
/// The bytes of a part the model may be shown, and how many it is shown.
const PART: usize = 2 << 10;
const PARTS: usize = 5;
/// Each device's tries: the strong one's, the laptop's, two old machines'.
const TRIES: [usize; 4] = [4000, 540, 320, 160];
const LIMITS: Limits = Limits { most: 0, keep: 12, judge: loom::node::JUDGE };

/// `text`'s first `most` bytes, cut at a character's end.
fn cut(text: &str, most: usize) -> &str {
    let mut end = most.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// A run's texts: what each device has, and what is scored.
struct Deal {
    devices: Vec<Vec<String>>,
    scored: Vec<String>,
}

/// Deals the files of `dir`: `run` is the dice, `kb` each device's, `test` what is scored.
fn deal(dir: &str, run: u64, kb: usize, test: usize) -> Deal {
    let files = lab::files(Path::new(dir), "", usize::MAX);
    let mut files: Vec<String> =
        files.into_iter().filter_map(|f| String::from_utf8(f).ok()).collect();
    let mut rng = Rng::new(run * 7919 + 17);
    for i in (1..files.len()).rev() {
        files.swap(i, rng.below(i + 1));
    }
    // In how many files each line long enough to say something is.
    let lines = |f: &str| -> BTreeSet<String> {
        f.lines().map(str::trim).filter(|l| l.len() >= 25).map(String::from).collect()
    };
    let mut held: HashMap<String, usize> = HashMap::new();
    files.iter().for_each(|f| lines(f).into_iter().for_each(|l| *held.entry(l).or_default() += 1));
    let copied = |f: &str| {
        let own = lines(cut(f, SCORED));
        let twice = own.iter().filter(|l| held.get(*l).is_some_and(|n| *n > 1)).count();
        own.is_empty() || twice * 2 > own.len()
    };
    let (mut scored, mut rest, mut size) = (Vec::new(), Vec::new(), 0);
    for f in files {
        if size < test << 10 && f.len() >= LEAST && !copied(&f) {
            let f = cut(&f, SCORED);
            size += f.len();
            scored.push(f.to_string());
        } else {
            rest.push(cut(&f, FILE).to_string());
        }
    }
    // Each file to the device that has least: what one has at 16 KB it still has at 128.
    let (mut devices, mut sizes) = (vec![Vec::new(); 4], [0usize; 4]);
    for f in rest {
        let least = (0..4).min_by_key(|d| sizes[*d]).unwrap_or(0);
        let f = cut(&f, (kb << 10).saturating_sub(sizes[least]));
        if f.is_empty() {
            break;
        }
        sizes[least] += f.len();
        devices[least].push(f.to_string());
    }
    if sizes.iter().any(|s| *s + 4 < kb << 10) || size < test << 10 {
        eprintln!("group: {dir} is too small: devices {sizes:?}, scored {size}");
        std::process::exit(1);
    }
    Deal { devices, scored }
}

fn words(text: &str) -> BTreeSet<&str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.len() > 2).collect()
}

/// The parts of `texts` closest to `begun`: those that share its rarest words.
fn closest(texts: &[String], begun: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for t in texts {
        let mut rest = t.as_str();
        while !rest.is_empty() {
            let part = cut(rest, PART);
            parts.push(part);
            rest = &rest[part.len()..];
        }
    }
    let each: Vec<BTreeSet<&str>> = parts.iter().map(|p| words(p)).collect();
    let mut held: HashMap<&str, usize> = HashMap::new();
    each.iter().flatten().for_each(|w| *held.entry(w).or_default() += 1);
    let asked = words(begun);
    let near = |p: &BTreeSet<&str>| -> f64 {
        p.intersection(&asked).map(|w| (parts.len() as f64 / held[w] as f64).ln()).sum()
    };
    let mut order: Vec<(f64, usize)> = each.iter().map(near).zip(0..).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    // The closest last, next to the file.
    let shown: Vec<&str> = order.iter().take(PARTS).rev().map(|o| parts[o.1]).collect();
    shown.join("\n\n") + "\n\n"
}

/// What the server at `host` answers a POST of `body` to `path`.
fn post(host: &str, path: &str, body: &str) -> Option<Json> {
    let mut s = std::net::TcpStream::connect(host).ok()?;
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(&[head.as_bytes(), body.as_bytes()].concat()).ok()?;
    let mut reply = Vec::new();
    s.read_to_end(&mut reply).ok()?;
    let reply = String::from_utf8_lossy(&reply);
    let (head, body) = reply.split_once("\r\n\r\n")?;
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        eprintln!("group: a reply in parts");
        return None;
    }
    Json::parse(body.trim())
}

fn number<T: std::str::FromStr>(j: Option<&Json>) -> Option<T> {
    j?.text()?.parse().ok()
}

/// `text` as the model's tokens: each one's id and bytes.
fn tokens(host: &str, text: &str) -> Option<Vec<(u64, Vec<u8>)>> {
    let body = format!("{{\"content\":{},\"with_pieces\":true}}", quote(text));
    let json = post(host, "/tokenize", &body)?;
    let Json::Arr(list) = json.get("tokens")? else { return None };
    let token = |t: &Json| {
        let bytes = match t.get("piece")? {
            Json::Str(piece) => piece.as_bytes().to_vec(),
            Json::Arr(b) => b.iter().map(|b| number(Some(b))).collect::<Option<_>>()?,
            _ => return None,
        };
        Some((number(t.get("id"))?, bytes))
    };
    let out: Vec<(u64, Vec<u8>)> = list.iter().map(token).collect::<Option<_>>()?;
    (out.iter().flat_map(|t| &t.1).eq(text.as_bytes())).then_some(out)
}

/// The `named` likeliest tokens after `before`: each one's id, bytes and chance (its log).
fn after(host: &str, before: &str, named: usize) -> Option<Vec<(u64, Vec<u8>, f32)>> {
    let body = format!(
        "{{\"prompt\":[{before}],\"n_predict\":1,\"n_probs\":{named},\"cache_prompt\":true,\
         \"temperature\":0}}"
    );
    let json = post(host, "/completion", &body)?;
    let Json::Arr(top) = json.get("completion_probabilities")?.at(0)?.get("top_logprobs")? else {
        return None;
    };
    let read = |t: &Json| {
        let Json::Arr(bytes) = t.get("bytes")? else { return None };
        let bytes = bytes.iter().map(|b| number(Some(b))).collect::<Option<_>>()?;
        Some((number(t.get("id"))?, bytes, number(t.get("logprob"))?))
    };
    top.iter().map(read).collect()
}

/// The model reads the scored files: what it says at each place, to `out`.
fn reads(host: &str, deal: &Deal, all: bool, out: &str) {
    let texts: Vec<String> = match all {
        true => deal.devices.concat(),
        false => deal.devices[0].clone(),
    };
    let start = Instant::now();
    let (mut places, mut past) = (Vec::new(), 0);
    let stop = |why: &str| -> ! {
        eprintln!("group: {why}");
        std::process::exit(1)
    };
    for file in &deal.scored {
        let shown = closest(&texts, cut(file, BEGUN));
        let (Some(shown), Some(own)) = (tokens(host, &shown), tokens(host, file)) else {
            stop("no model answers, or its tokens are not the text's bytes")
        };
        let ids: Vec<String> = shown.iter().map(|t| t.0.to_string()).collect();
        let (mut before, mut at) = (ids.join(","), 0);
        for (id, bytes) in own {
            let scored = at >= BEGUN;
            at += bytes.len();
            if scored {
                let Some(top) = after(host, &before, NAMED) else { stop("the model stopped") };
                let named: Vec<&(u64, Vec<u8>, f32)> =
                    top.iter().filter(|t| !t.1.is_empty()).collect();
                let here = named.iter().position(|t| t.0 == id);
                let came = here.map(|h| named[h].2).or_else(|| {
                    past += 1;
                    MORE.iter().find_map(|more| {
                        let more = after(host, &before, *more)?;
                        more.iter().find(|t| t.0 == id).map(|t| t.2)
                    })
                });
                let Some(came) = came else { stop("the model does not name a token that came") };
                let named = named.iter().map(|t| (t.1.clone(), t.2)).collect();
                places.push(Place { came, at: here, bytes, scored, named });
            } else {
                places.push(Place { bytes, ..Place::default() });
            }
            before += &format!(",{id}");
        }
        // A file's end: a place of no bytes.
        places.push(Place::default());
    }
    let (n, bytes, bits) = own_bits(&places);
    println!(
        "{out}: {n} tokens, {bytes} bytes scored, {:.4} bits a byte, {past} past the named, {:.0} s",
        bits / bytes as f64,
        start.elapsed().as_secs_f64()
    );
    std::fs::write(out, token::write(&places)).expect("written");
}

/// The places scored, their bytes, and the model's own bits.
fn own_bits(places: &[Place]) -> (usize, usize, f64) {
    let scored: Vec<&Place> = places.iter().filter(|p| p.scored).collect();
    let bits = scored.iter().map(|p| -f64::from(p.came) / std::f64::consts::LN_2).sum();
    (scored.len(), scored.iter().map(|p| p.bytes.len()).sum(), bits)
}

fn grown(texts: &[String], tries: usize, seed: u64, who: &str) -> Node {
    let mut node = Node::new(who, LIMITS, seed, 1);
    node.looks = true;
    texts.iter().for_each(|t| node.learn(t.as_bytes()));
    (0..tries).for_each(|_| _ = node.propose());
    node
}

/// What `node` says at every scored place.
fn voice(node: &mut Node, places: &[Place]) -> Vec<Voice> {
    let mut out = Vec::new();
    let mut file = 0;
    while file < places.len() {
        let end = file + places[file..].iter().position(|p| p.bytes.is_empty()).unwrap_or(0);
        let mut w = node.writer();
        for p in &places[file..end] {
            if p.scored {
                let mut runs: Vec<&[u8]> = p.named.iter().map(|n| n.0.as_slice()).collect();
                runs.push(&p.bytes);
                let said = w.ahead(&runs).expect("a node with no network");
                out.push(said.iter().map(|c| c.max(1e-37).ln() as f32).collect());
            }
            p.bytes.iter().for_each(|b| _ = w.push(*b));
        }
        file = end + 1;
    }
    out
}

fn keep(out: &str, name: &str, voice: &[Voice]) {
    let bytes: Vec<u8> = voice.iter().flatten().flat_map(|c| c.to_le_bytes()).collect();
    std::fs::write(format!("{out}/{name}.voice"), bytes).expect("written");
}

/// Every setup's nodes learn and say what they say.
fn nodes(deal: &Deal, run: u64, out: &str) {
    let start = Instant::now();
    let model = |name: &str| {
        let bytes = std::fs::read(format!("{out}/{name}.model")).ok();
        bytes.and_then(|b| token::read(&b)).unwrap_or_else(|| {
            eprintln!("group: the model has not read for {out}");
            std::process::exit(1)
        })
    };
    let (own, all) = (model("own"), model("all"));
    let (strong, whole) = (&deal.devices[0], deal.devices.concat());
    let every: usize = TRIES.iter().sum();
    let mut jobs: Vec<(String, &[String], usize, u64)> = vec![
        ("best".into(), strong, every, 0),
        ("all".into(), &whole, every, 0),
        ("device0".into(), strong, TRIES[0], 0),
    ];
    for d in 1..4 {
        jobs.push((format!("device{d}"), &deal.devices[d], TRIES[d], d as u64));
        jobs.push((format!("copy{d}"), strong, TRIES[d], d as u64));
    }
    let (next, grew) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some((name, texts, tries, d)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let mut node = grown(texts, *tries, run * 1000 + d + 1, name);
                    let said = voice(&mut node, if name == "all" { &all } else { &own });
                    keep(out, name, &said);
                    let (bits, judged) = node.bits();
                    eprintln!(
                        "  {name}: {:.3} bits a byte judged, {} cards, {:.0} s",
                        bits / judged.max(1) as f64,
                        node.kept.len(),
                        start.elapsed().as_secs_f64()
                    );
                    if name.starts_with("device") {
                        grew.lock().expect("whole").insert(*d, node);
                    }
                }
            });
        }
    });
    // Ways only: the strong device hears what the others kept, and fills it from its own text.
    let mut grew = grew.into_inner().expect("whole");
    let mut first = grew.remove(&0).expect("the strong device");
    let heard: Vec<_> = grew.values().flat_map(|n| n.kept.iter().map(|k| k.card.clone())).collect();
    let kept = heard.into_iter().filter(|c| first.hear(c.clone())).count();
    keep(out, "ways", &voice(&mut first, &own));
    println!("{out}: {kept} ways heard and kept, {:.0} s", start.elapsed().as_secs_f64());
}

/// The blends tried: which one is used on a collection is chosen by how the best alone reads
/// the others.
const BLENDS: [Blend; 8] = [
    Blend::Add(0.05),
    Blend::Add(0.02),
    Blend::Add(0.005),
    Blend::Add(0.001),
    Blend::Multiply(0.002),
    Blend::Multiply(0.005),
    Blend::Multiply(0.01),
    Blend::Multiply(0.03),
];
/// Every setup scored: its name, what the model read, and the voices beside it.
const SETUPS: [(&str, &str, &[&str]); 8] = [
    ("model, own text shown", "own", &[]),
    ("1 best alone", "own", &["best"]),
    ("2 group", "own", &["device0", "device1", "device2", "device3"]),
    ("3 sharing off", "own", &["device0"]),
    ("4 nothing new", "own", &["device0", "copy1", "copy2", "copy3"]),
    ("5 ways only", "own", &["ways"]),
    ("6 all text", "all", &["all"]),
    ("model, all text shown", "all", &[]),
];

/// A run's bits a byte, by setup and blend; none if it is not whole.
fn scores(out: &str) -> Option<Vec<Vec<f64>>> {
    let mut models: BTreeMap<&str, Vec<Place>> = BTreeMap::new();
    for name in ["own", "all"] {
        let places = token::read(&std::fs::read(format!("{out}/{name}.model")).ok()?)?;
        models.insert(name, places.into_iter().filter(|p| p.scored).collect());
    }
    let mut voices: BTreeMap<&str, Vec<Voice>> = BTreeMap::new();
    for (_, model, names) in SETUPS {
        for name in names {
            let bytes = std::fs::read(format!("{out}/{name}.voice")).ok()?;
            let mut said =
                bytes.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]));
            let at = |p: &Place| said.by_ref().take(p.named.len() + 1).collect::<Voice>();
            voices.insert(name, models[model].iter().map(at).collect());
        }
    }
    let score = |(_, model, names): &(&str, &str, &[&str])| {
        let places = &models[model];
        let bytes = own_bits(places).1 as f64;
        let said: Vec<&[Voice]> = names.iter().map(|n| voices[n].as_slice()).collect();
        BLENDS.iter().map(|b| token::bits(places, &said, *b).iter().sum::<f64>() / bytes).collect()
    };
    Some(SETUPS.iter().map(score).collect())
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

/// The mean of `v`, half its 95% interval, and the chance of a mean as far from 0 were every
/// sign a coin's.
fn tested(v: &[f64]) -> (f64, f64, f64) {
    // Student's t at 97.5%, by the numbers less one.
    const T: [f64; 15] = [
        12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160,
        2.145, 2.131,
    ];
    let (n, m) = (v.len(), mean(v));
    let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n.max(2) - 1) as f64).sqrt();
    let t = T.get(n.wrapping_sub(2)).copied().unwrap_or(2.0);
    let flips = 1u32 << n.min(16);
    let far = (0..flips).filter(|f| {
        let sum: f64 =
            v.iter().enumerate().map(|(i, x)| if f >> i & 1 == 1 { -x } else { *x }).sum();
        sum.abs() >= (m * n as f64).abs() - 1e-12
    });
    (m, t * sd / (n as f64).sqrt(), far.count() as f64 / f64::from(flips))
}

/// `score`: folders named `COLLECTION.rRUN`.
fn score(outs: &[String]) {
    let mut by: BTreeMap<String, Vec<Vec<Vec<f64>>>> = BTreeMap::new();
    let (next, found) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(out) = outs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match scores(out) {
                        Some(got) => found.lock().expect("whole").push((out.clone(), got)),
                        None => eprintln!("group: {out} is not whole, and left out"),
                    }
                }
            });
        }
    });
    let mut found = found.into_inner().expect("whole");
    found.sort_by(|a, b| a.0.cmp(&b.0));
    for (out, got) in found {
        let name = out.rsplit('/').next().unwrap_or(&out);
        by.entry(name.rsplit_once(".r").map_or(name, |n| n.0).into()).or_default().push(got);
    }
    let names: Vec<&String> = by.keys().collect();
    // Each collection's blend: the one that serves the best alone best on the others.
    let log = |name: &str, setup: usize, blend: usize| {
        mean(&by[name].iter().map(|r| r[setup][blend].ln()).collect::<Vec<_>>())
    };
    let pick = |own: &str| {
        let others = |b: usize| -> f64 {
            let rest = names.iter().filter(|n| n.as_str() != own || names.len() == 1);
            rest.map(|n| log(n, 1, b)).sum()
        };
        (0..BLENDS.len()).min_by(|&a, &b| others(a).total_cmp(&others(b))).unwrap_or(0)
    };
    println!("bits a byte, the mean of a collection's runs\n");
    print!("| collection | runs | blend |");
    SETUPS.iter().for_each(|s| print!(" {} |", s.0));
    println!("\n|{}", "---|".repeat(SETUPS.len() + 3));
    let picked: Vec<usize> = names.iter().map(|n| pick(n)).collect();
    for (name, &b) in names.iter().zip(&picked) {
        print!("| {name} | {} | {:?} |", by[*name].len(), BLENDS[b]);
        for s in 0..SETUPS.len() {
            print!(" {:.4} |", mean(&by[*name].iter().map(|r| r[s][b]).collect::<Vec<_>>()));
        }
        println!();
    }
    println!(
        "\n| fewer bits (%) | mean | 95% interval | sign-flip p | each collection |\n|---|---|---|---|---|"
    );
    for (a, b) in [(1, 0), (2, 1), (2, 3), (2, 4), (4, 1), (5, 1), (6, 1), (6, 2), (7, 0)] {
        // Of logs, as a saving in percent: near enough for savings this small.
        let v: Vec<f64> = names
            .iter()
            .zip(&picked)
            .map(|(n, &k)| 100.0 * (log(n, b, k) - log(n, a, k)))
            .collect();
        let (m, half, p) = tested(&v);
        let each: Vec<String> = v.iter().map(|x| format!("{x:.2}")).collect();
        println!(
            "| {} under {} | {m:.2} | {:.2} to {:.2} | {p:.4} | {} |",
            SETUPS[a].0,
            SETUPS[b].0,
            m - half,
            m + half,
            each.join(" ")
        );
    }
    println!(
        "\nevery blend: the best alone under the model, and the group under the best alone (%)"
    );
    for (k, blend) in BLENDS.iter().enumerate() {
        let gain = |a: usize, b: usize| -> f64 {
            mean(&names.iter().map(|n| 100.0 * (log(n, b, k) - log(n, a, k))).collect::<Vec<_>>())
        };
        println!("{blend:?}: {:.2} {:.2}", gain(1, 0), gain(2, 1));
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|x| x.parse::<usize>().ok());
    match (a.first().map(String::as_str), a.len()) {
        (Some("read"), 8) => {
            if let (Some(run), Some(kb), Some(test)) = (n(3), n(4), n(5)) {
                std::fs::create_dir_all(&a[6]).expect("a folder");
                let deal = deal(&a[2], run as u64, kb, test);
                return reads(&a[1], &deal, a[7] == "all", &format!("{}/{}.model", a[6], a[7]));
            }
        }
        (Some("nodes"), 6) => {
            if let (Some(run), Some(kb), Some(test)) = (n(2), n(3), n(4)) {
                return nodes(&deal(&a[1], run as u64, kb, test), run as u64, &a[5]);
            }
        }
        (Some("score"), 2..) => return score(&a[1..]),
        _ => {}
    }
    eprintln!(
        "usage: group read HOST:PORT DIR RUN KB TEST_KB OUT own|all | nodes DIR RUN KB TEST_KB OUT | \
         score OUT..."
    );
    std::process::exit(2);
}
