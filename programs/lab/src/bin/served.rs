//! `served`: the pair ([`loom::pair`]) with a real model, offline: the lists a model's server
//! gives for the held-out texts, then what a node reads beside them. It is the gate the pair
//! passes before anything of it is put on a link or in a window.
//!
//! `served lists HOST HELD OUT [PRIMER]`: reads each `HELD/judge-*.txt` and `test-*.txt` (as
//! `held` writes them) through the llama-server at HOST (`127.0.0.1:8095`), a pass a token, the
//! token that came pinned so that its own chance is always said, and writes what the model
//! thought likely before each token to `OUT/<file>.raw`. A text already there is passed over, so
//! a run cut short goes on. PRIMER is a text the model is shown first. With `REST=1` it rests
//! after each pass as long as the pass took.
//!
//! `served looks HOST HELD OUT [PRIMER]`: for the texts already read so, a pass more at each place
//! inside a token where the list gave the token [`LOOKED`] or more to end, as though it had
//! (`OUT/<file>.looks`): what the pair needs to read a byte before it is told of a stop.
//!
//! `served score SEED TRIES OUT CARDS`: a node as a tab has it (as `strong` makes it) reads each
//! text there is a list for, beside the model. For lists of so many tokens, those under so small
//! a chance left out, it says the bits a byte of the node, of the model by its lists, and of the
//! two summed and multiplied; how many of the tokens that came no list held; and the lists'
//! bytes a byte of text. Beside them, from CARDS (the model's exact chance of each byte, as
//! `strong` reads it): the model, and the two summed. The pair keeps its place only if it keeps
//! most of what that sum gains. A text's first token is given the same chance everywhere: the
//! exact cards began a text by another rule.
//!
//! `served records SEED LISTS OUT`: for each text SEED's node holds out that LISTS has, what would
//! cross a link for it (`OUT/<file>.rec`: the records of [`loom::pair`], as a tab is sent them)
//! and each token that came, its length and the logarithm of its chance (`OUT/<file>.came`: the
//! model alone). A few dozen bytes a byte of text where the lists take thousands, so a reading
//! can be kept in the repository and made again by anyone: `evals/pair/`.
//!
//! `served beside SEED TRIES RECORDS [MORE...]`: a node as a tab has it reads each text there are
//! records for beside the model, by the reader a tab runs ([`loom::beside::Reader`]: its weave
//! with its recall's row). It says the bits a byte of the node, of the model's whole tokens and
//! of the two, and how many fewer the two spend than the model alone. MORE: files the node holds
//! as its own text, by 4 KB, a part that shares 32 bytes with a text it is judged on left out.

#![forbid(unsafe_code)]

use std::fmt::Write as _;
use std::path::Path;
use std::time::{Duration, Instant};

use lab::model::{ASKED, Likely, Said, Text, cut, each, first, pass, said, texts};
use loom::pair::{Bits, Lists, Pair, Place, SAID, record, used};
use loom::tape::Use;
use loom::{Node, mix};

const BREAK: &str = "\n\u{c}\n";
/// What a text begins after where the model is shown nothing: a line's end, after whatever token
/// the server says its model begins with. (Never a model's end-of-text token by our own choice:
/// after it Qwen2.5-Coder-0.5B, which begins with none, spent 1,028 bits where it spends 733
/// after nothing and 738 after a line's end.)
const START: &str = "\n";
/// The least chance of a stop looked at, and those the pair is tried with (over 1: no looks).
const LOOKED: f64 = 0.02;
const UNSURE: [f64; 2] = [2.0, loom::pair::UNSURE];
/// The share the two-voice sum hands round (`strong` chose it).
const SHARE: f64 = 0.02;
const BYTES: usize = 256;

/// Reads the held-out texts: `looks`, only the places a look is needed at.
fn lists(
    host: &str,
    held: &str,
    out: &str,
    primer: Option<&String>,
    looks: bool,
) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(out).map_err(said)?;
    let shown = match primer {
        Some(primer) => std::fs::read_to_string(primer).map_err(said)?,
        None => START.into(),
    };
    let mut before: Vec<u32> = cut(host, &shown, true)?.iter().map(|t| t.0).collect();
    // A folder with a text for each to be shown before it (`writes pages` makes one).
    let own = std::env::var("PRIMERS").ok();
    let rest = std::env::var("REST").is_ok_and(|r| r == "1");
    let mut files: Vec<String> = std::fs::read_dir(held)
        .map_err(said)?
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| f.ends_with(".txt") && (f.starts_with("judge-") || f.starts_with("test-")))
        .collect();
    files.sort();
    let (began, mut passes, mut bytes) = (Instant::now(), 0, 0);
    for (i, file) in files.iter().enumerate() {
        let had = Path::new(out).join(format!("{file}.raw"));
        let to = if looks { Path::new(out).join(format!("{file}.looks")) } else { had.clone() };
        if to.exists() {
            continue;
        }
        let read = if looks { std::fs::read(&had).ok().and_then(|r| each(&r, 0.0)) } else { None };
        if looks && read.is_none() {
            continue;
        }
        let text = std::fs::read_to_string(Path::new(held).join(file)).map_err(said)?;
        if let Some(own) = &own {
            let shown = std::fs::read_to_string(Path::new(own).join(file)).map_err(said)?;
            before = cut(host, &(shown + START), true)?.iter().map(|t| t.0).collect();
        }
        let tokens = cut(host, &text, false)?;
        if tokens.iter().map(|t| t.1).sum::<usize>() != text.len() {
            return Err(format!("{file}: its tokens do not make it"));
        }
        let (mut ids, mut raw, mut from) = (before.clone(), Vec::new(), 0);
        for (i, t) in tokens.iter().enumerate() {
            let at = Instant::now();
            if let Some(read) = &read {
                for s in 1..t.1 {
                    let word = &text.as_bytes()[from..from + s];
                    let likely = first(&read[i].list, usize::MAX);
                    let stop = Place::of(likely.into_iter(), word, SAID).ends();
                    let Ok(word) = std::str::from_utf8(word) else {
                        continue;
                    };
                    let one = if stop >= LOOKED { cut(host, word, false)? } else { continue };
                    if let [one] = one[..] {
                        ids.push(one.0);
                        raw.extend((i as u32).to_le_bytes());
                        raw.push(s as u8);
                        raw.extend(pass(host, &ids, (one.0, 1))?);
                        ids.pop();
                        passes += 1;
                    }
                }
            } else {
                raw.extend(pass(host, &ids, *t)?);
                passes += 1;
            }
            ids.push(t.0);
            from += t.1;
            if rest {
                std::thread::sleep(at.elapsed().min(Duration::from_millis(500)));
            }
        }
        std::fs::write(&to, raw).map_err(said)?;
        bytes += text.len();
        let each = began.elapsed().as_secs_f64() * 1e3 / passes as f64;
        println!(
            "{}/{} {file}: {passes} passes, {bytes} bytes, {each:.1} ms a pass",
            i + 1,
            files.len()
        );
    }
    Ok(())
}

/// What the pair reads the texts in one way: how many tokens the server is asked for, the least
/// chance at a place that is sent, and the least chance of a stop looked at. `exact` and `whole`: the exact figures and
/// the model's whole tokens, judged and tested.
fn try_way(
    (asked, least, unsure): (usize, f64, f64),
    texts: &[Text],
    exact: [[f64; 2]; 2],
    whole: [f64; 2],
) -> Result<String, String> {
    let mut out = String::new();
    let mut pair = Pair::default();
    pair.unsure = unsure;
    let mut sums = [Bits::default(); 2];
    let ([mut sent, mut escapes, mut better], mut passes) = ([[0; 2]; 3], [0; 2]);
    for t in texts {
        let (mut records, mut at) = (Vec::new(), 0);
        let k = usize::from(!t.judged);
        for s in &t.tokens {
            let list = first(&s.list, asked);
            let came = &t.bytes[at..at + s.len];
            let places = Place::along(&list, came, least);
            let looks = s.looks.iter().filter(|l| places[usize::from(l.0)].ends() >= unsure);
            let look =
                |l: &(u8, Likely)| (l.0, Place::of(first(&l.1, asked).into_iter(), b"", least));
            let looks: Vec<(u8, Place)> = looks.map(look).collect();
            escapes[k] += usize::from(!list.iter().any(|x| x.0 == came));
            passes[k] += 1 + looks.len();
            records.extend(record(&places, &looks));
            at += s.len;
        }
        sent[k] += records.len();
        let read = Lists::read(&records, t.bytes.len()).map_err(|e| format!("{e:?}"))?;
        let rows = |i: usize, row: &mut [f64]| {
            row.copy_from_slice(&t.rows[i * BYTES..(i + 1) * BYTES]);
        };
        let bits = pair.read(&t.bytes, &read, rows).map_err(|e| format!("{e:?}"))?;
        let alone: f64 = t.tokens.iter().map(|s| -s.chance.log2()).sum();
        better[k] += usize::from(bits.multiplied < alone);
        sums[k] += bits;
    }
    for (k, judged) in [true, false].into_iter().enumerate() {
        let (b, n) = (&sums[k], sums[k].bytes.max(1) as f64);
        let of = || texts.iter().filter(|t| t.judged == judged);
        let tokens = of().map(|t| t.tokens.len()).sum::<usize>().max(1) as f64;
        let pair = b.multiplied / n;
        let _ = writeln!(
            out,
            "{asked:>4} {least:<7} {unsure:<3} {} | {:>6.1} {:.3} {:>5.2}% | {:.4} {:.4} \
                     {:.4} {pair:.4} | {:>5.2}% fewer, {:>3.0}% | {}/{} {}",
            ["judged", "tested"][k],
            sent[k] as f64 / n,
            passes[k] as f64 / tokens,
            100.0 * escapes[k] as f64 / tokens,
            b.node / n,
            b.model / n,
            b.summed / n,
            100.0 * (1.0 - pair / whole[k]),
            100.0 * (whole[k] - pair) / (exact[k][0] - exact[k][1]),
            better[k],
            of().count(),
            if used(b.node / n, whole[k], pair) { "used" } else { "not used" }
        );
    }
    Ok(out)
}

fn score(seed: &str, tries: usize, lists: &str, cards: &str) -> Result<(), String> {
    let seed = std::fs::read_to_string(seed).map_err(|e| format!("{seed}: {e}"))?;
    let mut node = Node::new("0 lab", loom::member::LIMITS, 7, 1);
    node.looks = true;
    seed.split(BREAK).filter(|t| !t.is_empty()).for_each(|t| node.learn_public(t.as_bytes()));
    (0..tries).for_each(|_| _ = node.propose());
    let texts = texts(&mut node, lists, cards, 0.0);
    println!("the node keeps {} cards after {tries} tries; {} texts", node.kept.len(), texts.len());

    // The exact figures: the model alone, and summed with the node's voice.
    let mut exact = [[0.0; 2]; 2];
    let mut whole = [0.0; 2];
    for (k, judged) in [true, false].into_iter().enumerate() {
        let of = || texts.iter().filter(|t| t.judged == judged);
        let model: Vec<f32> = of().flat_map(|t| t.exact.clone()).collect();
        let voice: Vec<f32> = of().flat_map(|t| t.voice.clone()).collect();
        let bytes = model.len().max(1) as f64;
        exact[k] = [mix::bits(&[&model]) / bytes, mix::shared(&[&model, &voice], SHARE) / bytes];
        whole[k] =
            -of().flat_map(|t| &t.tokens).map(|s| s.chance.max(1e-300).log2()).sum::<f64>() / bytes;
        println!(
            "{}: {} texts, {} bytes; the exact model {:.4}, summed with the node {:.4} \
             ({:.1}% fewer); whole tokens {:.4}",
            ["judged", "tested"][k],
            of().count(),
            model.len(),
            exact[k][0],
            exact[k][1],
            100.0 * (1.0 - exact[k][1] / exact[k][0]),
            whole[k]
        );
    }

    println!(
        "The honest gain is on the model's whole tokens. asked, the least chance sent, \
         unsure | bytes of lists a byte, passes a token, tokens unlisted | node, by lists, summed, multiplied | the \
         product's gain, of the exact sum's | texts it reads better than whole tokens"
    );
    // `CUTS` in the environment: ways to try, each `asked,least,unsure`.
    let mut ways: Vec<(usize, f64, f64)> = UNSURE.map(|u| (ASKED, SAID, u)).to_vec();
    if let Ok(cuts) = std::env::var("CUTS") {
        let one = |c: &str| {
            let n: Vec<f64> = c.split(',').filter_map(|n| n.parse().ok()).collect();
            let [asked, least, unsure] = n[..] else { return None };
            Some((asked as usize, least, unsure))
        };
        ways = cuts.split_whitespace().filter_map(one).collect();
    }
    for some in ways.chunks(3) {
        let said: Vec<Result<String, String>> = std::thread::scope(|s| {
            let one = |w: &(usize, f64, f64)| {
                let (w, texts) = (*w, &texts);
                s.spawn(move || try_way(w, texts, exact, whole))
            };
            let all: Vec<_> = some.iter().map(one).collect();
            all.into_iter().map(|t| t.join().unwrap_or(Err("a panic".into()))).collect()
        });
        for said in said {
            print!("{}", said?);
        }
    }
    Ok(())
}

/// The texts a node holds out, each with the name `held` gives its file, in the names' order.
fn held(node: &Node) -> Vec<(String, Vec<u8>)> {
    let of = |what, kind: &'static str| {
        node.tape
            .of(what)
            .map(move |(name, chunk)| (format!("{kind}-{name:016x}.txt"), chunk.clone()))
    };
    let mut all: Vec<(String, Vec<u8>)> =
        of(Use::Judge, "judge").chain(of(Use::Test, "test")).collect();
    all.sort();
    all
}

/// A node that has learned the texts of the file `seed` and tried nothing.
fn learned(seed: &str) -> Result<Node, String> {
    let seed = std::fs::read_to_string(seed).map_err(|e| format!("{seed}: {e}"))?;
    let mut node = Node::new("0 lab", loom::member::LIMITS, 7, 1);
    seed.split(BREAK).filter(|t| !t.is_empty()).for_each(|t| node.learn_public(t.as_bytes()));
    Ok(node)
}

/// What crosses a link for the tokens of `text`, as a tab's model sends it.
fn crossing(text: &[u8], tokens: &[Said]) -> Option<Vec<u8>> {
    let (mut records, mut at) = (Vec::new(), 0);
    for s in tokens {
        let list = first(&s.list, ASKED);
        let places = Place::along(&list, text.get(at..at + s.len)?, SAID);
        let looks =
            s.looks.iter().filter(|l| places[usize::from(l.0)].ends() >= loom::pair::UNSURE);
        let look = |l: &(u8, Likely)| (l.0, Place::of(first(&l.1, ASKED).into_iter(), b"", SAID));
        let looks: Vec<(u8, Place)> = looks.map(look).collect();
        records.extend(record(&places, &looks));
        at += s.len;
    }
    (at == text.len()).then_some(records)
}

fn records(seed: &str, lists: &str, out: &str) -> Result<(), String> {
    let wrote = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(out).map_err(wrote)?;
    for (file, text) in held(&learned(seed)?) {
        let Ok(raw) = std::fs::read(Path::new(lists).join(format!("{file}.raw"))) else { continue };
        let looks =
            std::fs::read(Path::new(lists).join(format!("{file}.looks"))).unwrap_or_default();
        let tokens = said(&raw, &looks, 0.0).ok_or(format!("{file}: its lists do not read"))?;
        let rec = crossing(&text, &tokens).ok_or(format!("{file}: its lists do not fit it"))?;
        let came = |s: &Said| [&[s.len as u8][..], &s.chance.ln().to_le_bytes()].concat();
        let came: Vec<u8> = tokens.iter().flat_map(came).collect();
        std::fs::write(Path::new(out).join(format!("{file}.rec")), &rec).map_err(wrote)?;
        std::fs::write(Path::new(out).join(format!("{file}.came")), &came).map_err(wrote)?;
        println!(
            "{file}: {} bytes, {} tokens, {} bytes of records",
            text.len(),
            tokens.len(),
            rec.len()
        );
    }
    Ok(())
}

/// A held-out text with what was kept of a model's reading of it: its records, as they cross a
/// link, and the tokens that came.
struct Kept {
    file: String,
    text: Vec<u8>,
    rec: Vec<u8>,
    came: Vec<u8>,
}

fn beside(seed: &str, tries: usize, records: &str, more: &[String]) -> Result<(), String> {
    let mut node = lab::model::node(seed, tries)?;
    let kept = |(file, text): (String, Vec<u8>)| {
        let rec = std::fs::read(Path::new(records).join(format!("{file}.rec"))).ok()?;
        let came = std::fs::read(Path::new(records).join(format!("{file}.came"))).ok()?;
        Some(Kept { file, text, rec, came })
    };
    let texts: Vec<Kept> = held(&node).into_iter().filter_map(kept).collect();
    // The device's own text, but what a text it is judged on also holds.
    let judged = |part: &[u8]| {
        texts.iter().any(|t| t.text.windows(32).any(|w| part.windows(32).any(|p| p == w)))
    };
    let (mut own, mut left) = (0, 0);
    for file in more {
        let text = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
        for part in text.chunks(4096) {
            match judged(part) {
                true => left += 1,
                false => {
                    node.learn(part);
                    own += part.len();
                }
            }
        }
    }
    println!(
        "the node keeps {} cards after {tries} tries and holds {own} bytes of its own ({left} parts \
         left out); {} texts",
        node.kept.len(),
        texts.len()
    );
    println!(
        "text | bytes | node, the model's whole tokens, the two (bits a byte) | fewer than the model"
    );
    let mut reader = loom::beside::Reader::default();
    let (mut sum, mut alone, mut better) = (Bits::default(), 0.0, 0);
    for Kept { file, text, rec, came } in &texts {
        let lists = Lists::read(rec, text.len()).map_err(|e| format!("{file}: {e:?}"))?;
        let bits = reader
            .read(&mut node, text, &lists)
            .ok_or(format!("{file}: its records do not fit"))?;
        let chance = |c: &[u8]| c[1..].try_into().map(f64::from_le_bytes).unwrap_or(0.0);
        let model: f64 = -came.chunks_exact(9).map(chance).sum::<f64>() / std::f64::consts::LN_2;
        let n = text.len().max(1) as f64;
        println!(
            "{file} | {} | {:.4} {:.4} {:.4} | {:.2}%",
            text.len(),
            bits.node / n,
            model / n,
            bits.multiplied / n,
            100.0 * (1.0 - bits.multiplied / model)
        );
        better += usize::from(bits.multiplied < model);
        alone += model;
        sum += bits;
    }
    let n = sum.bytes.max(1) as f64;
    println!(
        "all | {} | {:.4} {:.4} {:.4} | {:.2}% fewer, {better} of {} texts better",
        sum.bytes,
        sum.node / n,
        alone / n,
        sum.multiplied / n,
        100.0 * (1.0 - sum.multiplied / alone),
        texts.len()
    );
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| a.get(i).map(String::as_str);
    let done = match (word(0), word(1), word(2), word(3), word(4)) {
        (Some(what @ ("lists" | "looks")), Some(host), Some(held), Some(out), _) => {
            lists(host, held, out, a.get(4), what == "looks")
        }
        (Some("score"), Some(seed), Some(tries), Some(out), Some(cards)) => tries
            .parse()
            .map_err(|_| "TRIES is a number".into())
            .and_then(|n| score(seed, n, out, cards)),
        (Some("records"), Some(seed), Some(lists), Some(out), _) => records(seed, lists, out),
        (Some("beside"), Some(seed), Some(tries), Some(records), _) => tries
            .parse()
            .map_err(|_| "TRIES is a number".into())
            .and_then(|n| beside(seed, n, records, &a[4..])),
        _ => Err("usage: served lists|looks HOST HELD OUT [PRIMER] | score SEED TRIES OUT CARDS \
                  | records SEED LISTS OUT | beside SEED TRIES RECORDS [MORE...]"
            .into()),
    };
    if let Err(e) = done {
        eprintln!("served: {e}");
        std::process::exit(1);
    }
}
