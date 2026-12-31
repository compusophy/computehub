//! A language model behind a llama-server, as the lab asks it: what it thought likely before each
//! token of a text (`served` collects it), and those texts with all else that is known of them.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;

use coder::json::{Json, quote};
use loom::Node;
use loom::pair::{Place, SAID, UNSURE, record};
use loom::tape::Use;

/// The tokens asked of the server before each token, unless `ASKED` says another number.
pub const ASKED: usize = 4096;
/// The least chance of one that is kept in the files (a tab keeps all it is sent).
const DUST: f64 = 1e-8;

/// What a server answers a request, or why it did not.
pub fn post(host: &str, path: &str, body: &str) -> Result<Json, String> {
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

pub fn items(json: Option<&Json>) -> &[Json] {
    if let Some(Json::Arr(a)) = json { a } else { &[] }
}

pub fn number<T: std::str::FromStr>(json: Option<&Json>) -> Result<T, String> {
    json.and_then(Json::text).and_then(|t| t.parse().ok()).ok_or_else(|| "no number".into())
}

/// The tokens `text` is cut into, each one's id and how many bytes it is; `first`: with what the
/// server puts before a text for its model, if anything.
pub fn cut(host: &str, text: &str, first: bool) -> Result<Vec<(u32, usize)>, String> {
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
pub fn pass(host: &str, ids: &[u32], came: (u32, usize)) -> Result<Vec<u8>, String> {
    let asked = std::env::var("ASKED").ok().and_then(|n| n.parse().ok()).unwrap_or(ASKED);
    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
    let body = format!(
        "{{\"prompt\":[{}],\"n_predict\":1,\"n_probs\":{asked},\"temperature\":-1,\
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
    let ln = |t: &&Json| number::<f64>(t.get("logprob")).is_ok_and(|p| p >= DUST.ln());
    let list: Vec<&Json> = items(said.get("top_logprobs")).iter().filter(ln).collect();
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

/// What a model thought likely, first to last.
pub type Likely = Vec<(Vec<u8>, f64)>;

/// A token as the model gave it: the length of the one that came, its chance, and the likeliest.
pub struct Said {
    pub len: usize,
    pub chance: f64,
    pub list: Likely,
    /// What it thought likely had the token ended after so many of its bytes.
    pub looks: Vec<(u8, Likely)>,
}

/// The first `n` bytes of `at`, which goes on after them.
fn take<'a>(at: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (head, tail) = at.split_at_checked(n)?;
    *at = tail;
    Some(head)
}

/// One pass of a file, as [`pass`] writes it.
fn one(at: &mut &[u8], least: f64) -> Option<Said> {
    let chance = |b: &[u8]| Some(f64::from_le_bytes(b.try_into().ok()?).exp());
    let (len, p) = (usize::from(take(at, 1)?[0]), chance(take(at, 8)?)?);
    let n = u16::from_le_bytes(take(at, 2)?.try_into().ok()?);
    let mut list = Vec::new();
    for _ in 0..n {
        let word = usize::from(take(at, 1)?[0]);
        let (word, p) = (take(at, word)?, chance(take(at, 8)?)?);
        if p >= least {
            list.push((word.to_vec(), p));
        }
    }
    Some(Said { len, chance: p, list, looks: Vec::new() })
}

/// Every pass of a file, the tokens under the chance `least` left out.
pub fn each(raw: &[u8], least: f64) -> Option<Vec<Said>> {
    let (mut at, mut out) = (raw, Vec::new());
    while !at.is_empty() {
        out.push(one(&mut at, least)?);
    }
    Some(out)
}

/// The passes of a text's file with its looks put where they were made.
pub fn said(raw: &[u8], looks: &[u8], least: f64) -> Option<Vec<Said>> {
    let (mut out, mut at) = (each(raw, least)?, looks);
    while !at.is_empty() {
        let token = u32::from_le_bytes(take(&mut at, 4)?.try_into().ok()?) as usize;
        let place = take(&mut at, 1)?[0];
        out.get_mut(token)?.looks.push((place, one(&mut at, least)?.list));
    }
    Some(out)
}

/// A held-out text with all that is known of it: the model's tokens, its exact chance of each
/// byte, the row the node's weave gives before each, and its chance of each; and, where recall
/// read it, how long the longest run before each byte is that it knew (`known`, or empty).
pub struct Text {
    pub judged: bool,
    pub bytes: Vec<u8>,
    pub tokens: Vec<Said>,
    pub exact: Vec<f32>,
    pub rows: Vec<f64>,
    pub voice: Vec<f32>,
    pub known: Vec<u32>,
}

/// The texts the node holds out that there are lists for, the tokens under the chance `least` left
/// out of those (there are thousands).
pub fn texts(node: &mut Node, lists: &str, cards: &str, least: f64) -> Vec<Text> {
    let mut out = Vec::new();
    for (what, kind) in [(Use::Judge, "judge"), (Use::Test, "test")] {
        let chunks: Vec<(u64, Vec<u8>)> =
            node.tape.of(what).map(|(name, chunk)| (*name, chunk.clone())).collect();
        for (name, bytes) in chunks {
            let file = format!("{kind}-{name:016x}.txt");
            let raw = std::fs::read(Path::new(lists).join(format!("{file}.raw"))).ok();
            let looks = std::fs::read(Path::new(lists).join(format!("{file}.looks")));
            let looks = looks.unwrap_or_default();
            let card = std::fs::read(Path::new(cards).join(format!("{file}.0.f32"))).ok();
            let (Some(tokens), Some(card)) =
                (raw.as_deref().and_then(|r| said(r, &looks, least)), card)
            else {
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
            let (rows, voice) = (Vec::new(), Vec::new());
            let (judged, known) = (what == Use::Judge, Vec::new());
            out.push(Text { judged, bytes, tokens, exact, rows, voice, known });
        }
    }
    let windows: Vec<Vec<u32>> = out.iter().map(|t| loom::tape::tokens(&t.bytes)).collect();
    node.rows_of(&windows, |i, row| {
        let t = &mut out[i];
        t.voice.push(row[usize::from(t.bytes[t.voice.len()])] as f32);
        t.rows.extend_from_slice(row);
    });
    out
}

/// The first `asked` of what the model thought likely.
pub fn first(likely: &Likely, asked: usize) -> Vec<(&[u8], f64)> {
    likely.iter().take(asked).map(|x| (&x.0[..], x.1)).collect()
}

/// A node as a tab has it after `tries` tries of its dice on the texts of the file `seed` (as
/// `strong` makes it). Its cards are kept in `target/tmp/nodes`, so it is made once.
pub fn node(seed: &str, tries: usize) -> Result<Node, String> {
    const BREAK: &str = "\n\u{c}\n";
    let text = std::fs::read_to_string(seed).map_err(|e| format!("{seed}: {e}"))?;
    let mut node = Node::new("0 lab", loom::member::LIMITS, 7, 1);
    node.looks = true;
    text.split(BREAK).filter(|t| !t.is_empty()).for_each(|t| node.learn_public(t.as_bytes()));
    let dir = crate::root().join("target/tmp/nodes");
    let file = dir.join(format!("{:016x}-{tries}", loom::tape::name(text.as_bytes())));
    if let Ok(had) = std::fs::read_to_string(&file) {
        for line in had.lines() {
            let card = loom::member::unhex(line).and_then(|b| loom::Card::read(&b, usize::MAX));
            node.hold(card.ok_or("a card kept in target/tmp/nodes does not read")?);
        }
        return Ok(node);
    }
    (0..tries).for_each(|_| _ = node.propose());
    let cards = node.kept.iter().map(|k| loom::member::hex(&k.card.bytes()) + "\n");
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(&file, cards.collect::<String>()).map_err(|e| e.to_string())?;
    Ok(node)
}

/// What crosses a link for the tokens of `text`, as a tab's model sends it.
pub fn crossing(text: &[u8], tokens: &[Said]) -> Option<Vec<u8>> {
    let (mut records, mut at) = (Vec::new(), 0);
    for s in tokens {
        let list = first(&s.list, ASKED);
        let places = Place::along(&list, text.get(at..at + s.len)?, SAID);
        let looks = s.looks.iter().filter(|l| places[usize::from(l.0)].ends() >= UNSURE);
        let look = |l: &(u8, Likely)| (l.0, Place::of(first(&l.1, ASKED).into_iter(), b"", SAID));
        let looks: Vec<(u8, Place)> = looks.map(look).collect();
        records.extend(record(&places, &looks));
        at += s.len;
    }
    (at == text.len()).then_some(records)
}
