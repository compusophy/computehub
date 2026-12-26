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
//! `served score SEED TRIES OUT CARDS`: a node as a tab has it (as `strong` makes it) reads each
//! text there is a list for, beside the model. For lists of so many tokens, those under so small
//! a chance left out, it says the bits a byte of the node, of the model by its lists, and of the
//! two summed and multiplied; how many of the tokens that came no list held; and the lists'
//! bytes a byte of text. Beside them, from CARDS (the model's exact chance of each byte, as
//! `strong` reads it): the model, and the two summed. The pair keeps its place only if it keeps
//! most of what that sum gains. A text's first token is given the same chance everywhere: the
//! exact cards began a text by another rule.

#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::{Duration, Instant};

use coder::json::{Json, quote};
use loom::pair::{Bits, Lists, Pair, record, used};
use loom::tape::Use;
use loom::{Node, mix};

const BREAK: &str = "\n\u{c}\n";
/// What a text begins after where the model is shown nothing: a line's end, after whatever token
/// the server says its model begins with. (Never a model's end-of-text token by our own choice:
/// after it Qwen2.5-Coder-0.5B, which begins with none, spent 1,028 bits where it spends 733
/// after nothing and 738 after a line's end.)
const START: &str = "\n";
/// The most tokens asked of the server before each token.
const ASKED: usize = 256;
/// The lists tried: how many tokens named, and the least chance of one named.
const NAMED: [usize; 3] = [16, 32, 64];
const FAINT: [f64; 3] = [1e-3, 1e-4, 1e-5];
/// The share the two-voice sum hands round (`strong` chose it).
const SHARE: f64 = 0.02;
const BYTES: usize = 256;

/// What a server answers a request, or why it did not.
fn post(host: &str, path: &str, body: &str) -> Result<Json, String> {
    let said = |e: std::io::Error| format!("{host}{path}: {e}");
    let mut to = TcpStream::connect(host).map_err(said)?;
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    to.write_all((head + body).as_bytes()).map_err(said)?;
    let mut answer = Vec::new();
    to.read_to_end(&mut answer).map_err(said)?;
    let answer = String::from_utf8_lossy(&answer);
    let (head, body) = answer.split_once("\r\n\r\n").ok_or("no answer")?;
    let first = head.lines().next().unwrap_or("");
    match Json::parse(body) {
        Some(json) if first.contains(" 200") => Ok(json),
        _ => Err(format!("{path}: {first}: {}", body.chars().take(200).collect::<String>())),
    }
}

fn items(json: Option<&Json>) -> &[Json] {
    if let Some(Json::Arr(a)) = json { a } else { &[] }
}

fn number<T: std::str::FromStr>(json: Option<&Json>) -> Result<T, String> {
    json.and_then(Json::text).and_then(|t| t.parse().ok()).ok_or_else(|| "no number".into())
}

/// The tokens `text` is cut into, each one's id and how many bytes it is; `first`: with what the
/// server puts before a text for its model, if anything.
fn cut(host: &str, text: &str, first: bool) -> Result<Vec<(u32, usize)>, String> {
    let body = format!(
        "{{\"content\":{},\"add_special\":{first},\"parse_special\":false,\"with_pieces\":true}}",
        quote(text)
    );
    let answer = post(host, "/tokenize", &body)?;
    let of = |t: &Json| {
        let len = match t.get("piece") {
            Some(Json::Str(s)) => s.len(),
            piece => items(piece).len(),
        };
        Ok((number(t.get("id"))?, len))
    };
    items(answer.get("tokens")).iter().map(of).collect()
}

/// What the model thought likely after `ids`, as `OUT/*.raw` holds it: how long the token that
/// came is, the logarithm of its chance, how many are listed, and each one's length, bytes and
/// logarithm.
fn pass(host: &str, ids: &[u32], came: (u32, usize)) -> Result<Vec<u8>, String> {
    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
    let body = format!(
        "{{\"prompt\":[{}],\"n_predict\":1,\"n_probs\":{ASKED},\"temperature\":-1,\
         \"logit_bias\":[[{},100]],\"cache_prompt\":true,\
         \"response_fields\":[\"completion_probabilities\"]}}",
        ids.join(","),
        came.0
    );
    let answer = post(host, "/completion", &body)?;
    let said = answer.get("completion_probabilities").and_then(|p| p.at(0)).ok_or("no chances")?;
    if number::<u32>(said.get("id"))? != came.0 {
        return Err("the server wrote another token than the one pinned".into());
    }
    let mut out = vec![came.1 as u8];
    out.extend(number::<f64>(said.get("logprob"))?.max(-1e9).to_le_bytes());
    let list = items(said.get("top_logprobs"));
    out.extend((list.len() as u16).to_le_bytes());
    for t in list {
        let word: Result<Vec<u8>, String> =
            items(t.get("bytes")).iter().map(|b| number(Some(b))).collect();
        let word = word?;
        out.push(u8::try_from(word.len()).map_err(|_| "a token over 255 bytes")?);
        out.extend(word);
        out.extend(number::<f64>(t.get("logprob"))?.max(-1e9).to_le_bytes());
    }
    Ok(out)
}

fn lists(host: &str, held: &str, out: &str, primer: Option<&String>) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(out).map_err(said)?;
    let shown = match primer {
        Some(primer) => std::fs::read_to_string(primer).map_err(said)?,
        None => START.into(),
    };
    let before: Vec<u32> = cut(host, &shown, true)?.iter().map(|t| t.0).collect();
    let rest = std::env::var("REST").is_ok_and(|r| r == "1");
    let mut files: Vec<String> = std::fs::read_dir(held)
        .map_err(said)?
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| f.ends_with(".txt") && (f.starts_with("judge-") || f.starts_with("test-")))
        .collect();
    files.sort();
    let (began, mut passes, mut bytes) = (Instant::now(), 0, 0);
    for (i, file) in files.iter().enumerate() {
        let to = Path::new(out).join(format!("{file}.raw"));
        if to.exists() {
            continue;
        }
        let text = std::fs::read_to_string(Path::new(held).join(file)).map_err(said)?;
        let tokens = cut(host, &text, false)?;
        if tokens.iter().map(|t| t.1).sum::<usize>() != text.len() {
            return Err(format!("{file}: its tokens do not make it"));
        }
        let (mut ids, mut raw) = (before.clone(), Vec::new());
        for t in &tokens {
            let at = Instant::now();
            raw.extend(pass(host, &ids, *t)?);
            ids.push(t.0);
            if rest {
                std::thread::sleep(at.elapsed().min(Duration::from_millis(500)));
            }
        }
        std::fs::write(&to, raw).map_err(said)?;
        (passes, bytes) = (passes + tokens.len(), bytes + text.len());
        let each = began.elapsed().as_secs_f64() * 1e3 / passes as f64;
        println!(
            "{}/{} {file}: {passes} passes, {bytes} bytes, {each:.1} ms a pass",
            i + 1,
            files.len()
        );
    }
    Ok(())
}

/// A token as the model gave it: the length of the one that came, its chance, and the likeliest.
struct Said {
    len: usize,
    chance: f64,
    list: Vec<(Vec<u8>, f64)>,
}

fn said(raw: &[u8]) -> Option<Vec<Said>> {
    let (mut at, mut out) = (raw, Vec::new());
    let mut take = |n: usize| {
        let (head, tail) = at.split_at_checked(n)?;
        at = tail;
        Some(head)
    };
    let chance = |b: &[u8]| Some(f64::from_le_bytes(b.try_into().ok()?).exp());
    while let Some(head) = take(1) {
        let (len, p) = (usize::from(head[0]), chance(take(8)?)?);
        let n = u16::from_le_bytes(take(2)?.try_into().ok()?);
        let mut list = Vec::new();
        for _ in 0..n {
            let word = usize::from(take(1)?[0]);
            list.push((take(word)?.to_vec(), chance(take(8)?)?));
        }
        out.push(Said { len, chance: p, list });
    }
    Some(out)
}

/// A held-out text with all that is known of it: the model's tokens, its exact chance of each
/// byte, the node's row before each and its chance of each.
struct Text {
    judged: bool,
    bytes: Vec<u8>,
    tokens: Vec<Said>,
    exact: Vec<f32>,
    rows: Vec<f32>,
    voice: Vec<f32>,
}

fn texts(node: &mut Node, lists: &str, cards: &str) -> Vec<Text> {
    let mut out = Vec::new();
    for (what, kind) in [(Use::Judge, "judge"), (Use::Test, "test")] {
        let chunks: Vec<(u64, Vec<u8>)> =
            node.tape.of(what).map(|(name, chunk)| (*name, chunk.clone())).collect();
        for (name, bytes) in chunks {
            let file = format!("{kind}-{name:016x}.txt");
            let raw = std::fs::read(Path::new(lists).join(format!("{file}.raw"))).ok();
            let card = std::fs::read(Path::new(cards).join(format!("{file}.0.f32"))).ok();
            let (Some(tokens), Some(card)) = (raw.as_deref().and_then(said), card) else {
                continue;
            };
            if card.len() != 4 * bytes.len() {
                continue;
            }
            let chance = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            let mut exact: Vec<f32> =
                card.chunks_exact(4).map(|b| chance(b).max(loom::card::LEAST)).collect();
            // The first token, at the chance the model gives it here.
            if let Some(first) = tokens.first() {
                let each = first.chance.powf(1.0 / first.len as f64) as f32;
                exact[..first.len].fill(each.max(loom::card::LEAST));
            }
            let (mut writer, mut rows, mut voice) = (node.writer(), Vec::new(), Vec::new());
            for b in &bytes {
                let row = &writer.mixed()[..BYTES];
                voice.push(row[usize::from(*b)] / row.iter().sum::<f32>());
                rows.extend_from_slice(row);
                writer.read(*b);
            }
            out.push(Text { judged: what == Use::Judge, bytes, tokens, exact, rows, voice });
        }
    }
    out
}

fn score(seed: &str, tries: usize, lists: &str, cards: &str) -> Result<(), String> {
    let seed = std::fs::read_to_string(seed).map_err(|e| format!("{seed}: {e}"))?;
    let mut node = Node::new("0 lab", loom::member::LIMITS, 7, 1);
    node.looks = true;
    seed.split(BREAK).filter(|t| !t.is_empty()).for_each(|t| node.learn_public(t.as_bytes()));
    (0..tries).for_each(|_| _ = node.propose());
    let texts = texts(&mut node, lists, cards);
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
        "named faint  | list B/B  KB/4KB  unlisted | node   model  summed multiplied | kept of \
         the exact gain (summed, multiplied) | texts the product reads better"
    );
    for named in NAMED {
        for faint in FAINT {
            let mut pair = Pair::default();
            let (mut sums, mut sent, mut escapes, mut better, mut each) =
                ([Bits::default(); 2], [0; 2], [0; 2], [0; 2], Vec::new());
            for t in &texts {
                let (mut records, mut at) = (Vec::new(), 0);
                let k = usize::from(!t.judged);
                for s in &t.tokens {
                    let list = s.list.iter().filter(|x| x.1 >= faint).take(named);
                    let list: Vec<(&[u8], f64)> = list.map(|x| (&x.0[..], x.1)).collect();
                    let came = &t.bytes[at..at + s.len];
                    escapes[k] += usize::from(!list.iter().any(|x| x.0 == came));
                    records.extend(record(s.len as u8, &list));
                    at += s.len;
                }
                sent[k] += records.len();
                each.push(records.len() as f64 / t.bytes.len() as f64 * 4.0);
                let read = Lists::read(&records, t.bytes.len()).map_err(|e| format!("{e:?}"))?;
                let rows = |i: usize, row: &mut [f64]| {
                    let from = &t.rows[i * BYTES..(i + 1) * BYTES];
                    row.iter_mut().zip(from).for_each(|(r, x)| *r = f64::from(*x));
                };
                let bits = pair.read(&t.bytes, &read, rows).map_err(|e| format!("{e:?}"))?;
                better[k] += usize::from(bits.multiplied < bits.model);
                sums[k] += bits;
            }
            each.sort_by(f64::total_cmp);
            for k in 0..2 {
                let (b, n) = (&sums[k], sums[k].bytes.max(1) as f64);
                let tokens: usize =
                    texts.iter().filter(|t| t.judged == (k == 0)).map(|t| t.tokens.len()).sum();
                let gain = exact[k][0] - exact[k][1];
                let kept = |x: f64| 100.0 * (b.model - x) / n / gain;
                println!(
                    "{named:>5} {faint:<6} {} | {:>7.2} {:>7.0} {:>8.2}% | {:.4} {:.4} {:.4} \
                     {:.4} | {:>5.0}% {:>5.0}% | {}/{} {}",
                    ["judged", "tested"][k],
                    sent[k] as f64 / n,
                    each[each.len() / 2],
                    100.0 * escapes[k] as f64 / tokens.max(1) as f64,
                    b.node / n,
                    b.model / n,
                    b.summed / n,
                    b.multiplied / n,
                    kept(b.summed),
                    kept(b.multiplied),
                    better[k],
                    texts.iter().filter(|t| t.judged == (k == 0)).count(),
                    if used(b.node, b.model, b.multiplied) { "used" } else { "not used" }
                );
            }
        }
    }
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| a.get(i).map(String::as_str);
    let done = match (word(0), word(1), word(2), word(3), word(4)) {
        (Some("lists"), Some(host), Some(held), Some(out), _) => lists(host, held, out, a.get(4)),
        (Some("score"), Some(seed), Some(tries), Some(out), Some(cards)) => tries
            .parse()
            .map_err(|_| "TRIES is a number".into())
            .and_then(|n| score(seed, n, out, cards)),
        _ => Err("usage: served lists HOST HELD OUT [PRIMER] | score SEED TRIES OUT CARDS".into()),
    };
    if let Err(e) = done {
        eprintln!("served: {e}");
        std::process::exit(1);
    }
}
