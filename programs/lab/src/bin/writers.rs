//! `writers`: who writes looks a node keeps, the dice or a model?
//!
//! A look ([`look`]) is a card of the loom that is a program, and anything may write one: the
//! node's own dice, a person, a model. The node keeps a card by one rule whoever wrote it (its
//! own mix must then read its judged text in fewer bits), and its ledger credits the maker. So
//! a model's worth to the loom can be measured like anyone's: the bits its looks saved.
//!
//! `writers DIR SUFFIX BYTES SECONDS WHO [HOST:PORT]`: a node learns the first BYTES of the
//! files under DIR ending in SUFFIX, tries the methods every node knows, then for SECONDS:
//!
//! - `dice`: it changes what it keeps by chance, a try after a try.
//! - `model`: a model served at HOST:PORT (llama-server's chat completions) is shown what a
//!   look is, a sample of the text, the looks kept and the places the node still guesses
//!   worst, and asked for new looks; the node only waits and judges them.
//! - `both`: the dice go on while the model thinks, as two devices would.
//!
//! Every 30 seconds it prints the bits a byte on text held out for testing (never used to
//! choose anything), and at the end who saved how many bits, what was tried and what is kept.
//! `KEEP=n`, `JUDGE=n` and `SEED=n` in the environment are the cards the node keeps, the bytes
//! it judges by and its dice; `TOKENS=n` the most the model may write in one answer.

#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use coder::json::{Json, quote};
use loom::card::Body;
use loom::tape::Use;
use loom::{Card, Limits, Node, mix};

const TEST: usize = 32 << 10;
/// The looks asked for at a time, the bytes of text shown, and the worst places shown.
const ASKED: usize = 8;
const SAMPLE: usize = 1500;
const WORST: usize = 16;

const WHAT: &str = "You write \"looks\": tiny programs that say what to look at before each \
byte of a text. A device counts what byte followed each thing a look saw, and so predicts the \
next byte. A good look sees something that tells what comes next.

A look is register rules and then one `see` line, all on ONE line, separated by `;`:
  NAME = RULE; NAME = RULE; see THING, THING @tape

- A register is a whole number that starts at 0. At every byte read, all registers change at \
once, each by its rule; a rule reads the registers as they were before this byte.
- In a rule, `b` is the byte being read. `wordy` (letter, digit or _), `letter`, `digit`, \
`upper`, `lower`, `blank` (space or tab), `nl` (newline), `open` (one of ( [ {) and `close` \
(one of ) ] }) say what kind of byte `b` is, as 1 or 0. `back(k)` is the byte k bytes before b.
- Operators: `c ? x : y`, `||`, `&&`, `==`, `!=`, `<`, `<=`, `>`, `>=`, `|`, `^`, `&`, `<<`, \
`>>`, `+`, `-`, `*`, `!x`. Functions: `min(x, y)`, `max(x, y)`, `mix(x, y)` (a hash of two \
numbers: hash a run of bytes with `r = cond ? mix(r, b) : 0`). A byte is written 'a' or '\\n' \
or '\"'. Numbers are 64-bit, never negative, and wrap. There are no loops, no `if`, no other \
functions, and no strings: only one byte in quotes ('a', '\\n', '\\t'). You need no strings: \
seeing `word` or `first` already tells every word apart.
- These registers exist already and need no rule: `word` (a hash of the word being written, 0 \
outside a word), `prev` (the word before it), `first` (the line's first word), `col` (bytes \
into the line), `ind` (spaces the line begins with), `depth` (brackets open), `quote` (1 \
inside a \"), `mark` (the last byte that is no space and no part of a word), `last` (the last \
8 bytes: `last & 255` is the byte just read, `last & 65535` the last two). Any other register \
you read needs its own rule.
- `see` lists 1 to 4 things. They may read registers and `back(k)` with k at least 1, but \
NOT `b` and not the kinds of byte: the next byte is not read yet. It ends with `@tape` \
(counted over all the text learned from) or `@here` (counted only earlier in the same text: \
good for the names a text has already used).
- At most 12 registers and 400 characters. Coarse sights are seen often: use min(x, 15) on \
counts.

Examples:
  see prev, word @here
  see last & 65535, min(depth, 15) @tape
  incomment = nl ? 0 : b == '/' && back(1) == '/' ? 1 : incomment; see incomment, word @tape
  marks = !wordy ? mix(marks, b) : 0; commas = open ? 0 : b == ',' ? min(commas + 1, 15) : commas; see marks, commas @tape
  before = wordy && !word ? back(1) : before; see before, word @tape
";

/// Asks the model at `host` (llama-server) `prompt`: what it wrote, if it answered.
fn ask(host: &str, prompt: &str) -> Option<String> {
    // The tokens it may write: more for a model that thinks first (`TOKENS=n`).
    let most = std::env::var("TOKENS").ok().and_then(|t| t.parse::<u32>().ok()).unwrap_or(900);
    let body = format!(
        "{{\"messages\":[{{\"role\":\"user\",\"content\":{}}}],\"temperature\":0.9,\"max_tokens\":{most}}}",
        quote(prompt)
    );
    let mut s = std::net::TcpStream::connect(host).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(600))).ok()?;
    write!(
        s,
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()?;
    let mut reply = Vec::new();
    s.read_to_end(&mut reply).ok()?;
    let reply = String::from_utf8_lossy(&reply);
    let (head, body) = reply.split_once("\r\n\r\n")?;
    // A body sent in chunks: each after a line with its length in hex.
    let body = if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        let (mut rest, mut whole) = (body, String::new());
        while let Some((len, after)) = rest.split_once("\r\n") {
            let len = usize::from_str_radix(len.trim(), 16).ok().filter(|l| *l > 0)?;
            whole += after.get(..len)?;
            rest = after.get(len + 2..)?;
            if rest.starts_with('0') {
                break;
            }
        }
        whole
    } else {
        body.to_string()
    };
    let json = Json::parse(body.trim())?;
    let said = json.get("choices")?.at(0)?.get("message")?.get("content")?.text()?;
    Some(said.to_string())
}

/// What the model is asked: what a look is, the text, what is kept, where the node guesses
/// worst, and what it wrote before that was no look.
fn prompt(node: &mut Node, wrong: &[String]) -> String {
    let (text, bits) = node.costs();
    let shown = String::from_utf8_lossy(text.get(..SAMPLE).unwrap_or(&text)).into_owned();
    let mut worst: Vec<usize> = (0..bits.len()).collect();
    worst.sort_by(|a, b| bits[*b].total_cmp(&bits[*a]));
    // Spread over the text: no two of them within 40 bytes.
    let mut places: Vec<usize> = Vec::new();
    for at in worst {
        if places.len() < WORST && places.iter().all(|p| p.abs_diff(at) > 40) {
            places.push(at);
        }
    }
    places.sort_unstable();
    let before = |at: usize| String::from_utf8_lossy(&text[at.saturating_sub(48)..at]).into_owned();
    let worst: String = places
        .iter()
        .map(|&at| format!("  {:?} -> {:?}\n", before(at), char::from(text[at])))
        .collect();
    let kept: String =
        node.kept.iter().filter_map(|k| k.card.text()).map(|t| format!("  {t}\n")).collect();
    let mut out = format!(
        "{WHAT}\nA sample of the text:\n<<<\n{shown}\n>>>\n\nThe ways of looking kept now (a \
         short one like last2+first@tape is an older way to write `see last & 65535, first \
         @tape`):\n{kept}\nWhere the next byte is still guessed worst (the text before it, \
         then the byte):\n{worst}"
    );
    if !wrong.is_empty() {
        out += "\nThese that you wrote before are not looks:\n";
        wrong.iter().for_each(|w| out += &format!("  {w}\n"));
    }
    out += &format!(
        "\nWrite {ASKED} new looks, one on each line, with no numbering and no explanation. \
         Each must see something the kept ones do not: think what would have told you the \
         bytes that were guessed worst."
    );
    out
}

/// The looks in what a model wrote, a line each, and the lines that are not looks with why.
fn looks(said: &str) -> (Vec<look::Look>, Vec<String>) {
    let (mut found, mut wrong) = (Vec::new(), Vec::new());
    for line in said.lines() {
        let line = line.trim().trim_matches('`').trim();
        let line = line.trim_start_matches(|c: char| c.is_ascii_digit() || ".-*) ".contains(c));
        if !line.contains("see ") {
            continue;
        }
        match look::Look::parse(line) {
            Ok(l) => found.push(l.tidy()),
            Err(e) => wrong.push(format!("{line}\n    ({})", e.message)),
        }
    }
    (found, wrong)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|x| x.parse::<u64>().ok());
    let who = a.get(4).map(String::as_str).unwrap_or("");
    let host = a.get(5).cloned().unwrap_or_default();
    let (Some(bytes), Some(seconds)) = (n(2), n(3)) else {
        eprintln!("usage: writers DIR SUFFIX BYTES SECONDS dice|model|both [HOST:PORT]");
        std::process::exit(2);
    };
    if !matches!(who, "dice" | "model" | "both") || (who != "dice" && host.is_empty()) {
        eprintln!("usage: writers DIR SUFFIX BYTES SECONDS dice|model|both [HOST:PORT]");
        std::process::exit(2);
    }
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let limits = Limits {
        most: 130_000,
        keep: env("KEEP").unwrap_or(8) as usize,
        judge: env("JUDGE").map_or(loom::node::JUDGE, |j| j as usize),
    };
    let mut node = Node::new("dice", limits, env("SEED").unwrap_or(0) * 1000 + 1, 1);
    node.looks = true;
    for t in lab::files(Path::new(&a[0]), &a[1], bytes as usize) {
        t.chunks(loom::tape::CHUNK).for_each(|c| node.learn(c));
    }
    let test = node.tape.texts(Use::Test, TEST);
    let tested: usize = test.iter().map(|w| w.len() - 1).sum();
    let counted = node.counted(&test);
    let read = |node: &Node| {
        let cards: Vec<Vec<f32>> =
            node.kept.iter().map(|k| node.chances(k, &test, &counted)).collect();
        let mut all: Vec<&[f32]> = vec![&counted];
        all.extend(cards.iter().map(Vec::as_slice));
        mix::bits(&all) / tested as f64
    };
    println!("{who}: {} bytes learned, tested on {tested}; bits a byte", node.learned());
    // The methods every node knows, first.
    (0..10).for_each(|_| _ = node.propose());
    let start = Instant::now();
    let (said, heard) = mpsc::channel::<Option<String>>();
    let (mut waiting, mut wrong): (bool, Vec<String>) = (false, Vec::new());
    // Tries and kept, the dice's and the model's; the model's answers and its lines no look.
    let (mut dice, mut model, mut answers, mut bad) = ((0u32, 0u32), (0u32, 0u32), 0u32, 0u32);
    let mut reported = 0;
    let known = node.ledger.get("dice").copied().unwrap_or(0.0);
    println!("after the known methods: {:.4} ({} cards)", read(&node), node.kept.len());
    while start.elapsed().as_secs() < seconds {
        if who != "dice" && !waiting {
            let (prompt, host, said) = (prompt(&mut node, &wrong), host.clone(), said.clone());
            std::thread::spawn(move || said.send(ask(&host, &prompt)));
            waiting = true;
        }
        let reply = match who {
            "dice" => None,
            "model" => heard.recv_timeout(Duration::from_secs(5)).ok(),
            _ => heard.try_recv().ok(),
        };
        match reply {
            Some(reply) => {
                waiting = false;
                answers += 1;
                let (found, no) = looks(&reply.unwrap_or_default());
                bad += no.len() as u32;
                wrong = no.into_iter().take(3).collect();
                for l in found {
                    let body = Body::Look(l);
                    let card = Card { parent: 0, maker: "model".into(), steps: 0, body };
                    model = (model.0 + 1, model.1 + u32::from(node.hear(card)));
                }
            }
            None if who != "model" => dice = (dice.0 + 1, dice.1 + u32::from(node.propose())),
            None => {}
        }
        let at = start.elapsed().as_secs();
        if at / 30 > reported {
            reported = at / 30;
            println!(
                "{at:>4}s {:.4} ({} cards); dice {} kept of {}; model {} kept of {} in {answers} answers, {bad} lines no look",
                read(&node),
                node.kept.len(),
                dice.1,
                dice.0,
                model.1,
                model.0
            );
        }
    }
    let ledger: Vec<String> = node.ledger.iter().map(|(w, b)| format!("{w} {b:.0}")).collect();
    println!(
        "end: {:.4}; bits saved by: {} (the known methods, tried first: {known:.0} of the dice's)",
        read(&node),
        ledger.join(", ")
    );
    for k in &node.kept {
        println!("  {}: {}", k.card.maker, k.card.text().unwrap_or_default());
    }
    if !wrong.is_empty() {
        println!("the last lines that were no looks:\n  {}", wrong.join("\n  "));
    }
}
