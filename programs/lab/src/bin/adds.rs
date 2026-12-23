//! `adds`: what a node's cards add to a large model.
//!
//! The loom's claim is that a weak device adds to the strongest. Here the strongest is a
//! large open model, served by llama-server, and the weak device is a node of the loom: its
//! counts and the ways of looking its dice found. Both read the same held-out text; the model
//! gives each token a chance, spread evenly over the token's bytes, and the node's mix weighs
//! the model as it weighs any card, by what it has predicted so far.
//!
//! `adds DIR SUFFIX BYTES TRIES HOST:PORT TEST`: a node learns the first BYTES of the files
//! under DIR ending in SUFFIX and tries ways of looking TRIES times; then the first TEST bytes
//! of the text held out for testing are read by the model at HOST:PORT (shown two texts the
//! node learned from first, then each test text a token at a time), by the node, and by both
//! mixed: every card of the node's beside the model, and the node's whole mix as one card
//! beside it (a loom is itself a card). It prints each one's bits a byte. `KEEP=n` and `SEED=n` in the environment are the
//! node's cards and its dice.

#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::path::Path;

use coder::json::{Json, quote};
use loom::tape::Use;
use loom::{Limits, Node, mix};

/// The chances asked for at each place: a token past these is taken to have half the least.
const TOP: usize = 64;

/// What the server at `host` answers a POST of `body` to `path`.
fn post(host: &str, path: &str, body: &str) -> Option<Json> {
    let mut s = std::net::TcpStream::connect(host).ok()?;
    write!(
        s,
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .ok()?;
    let mut reply = Vec::new();
    s.read_to_end(&mut reply).ok()?;
    let reply = String::from_utf8_lossy(&reply);
    let (head, body) = reply.split_once("\r\n\r\n")?;
    let body = if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        let (mut rest, mut whole) = (body, String::new());
        while let Some((len, after)) = rest.split_once("\r\n") {
            let len = usize::from_str_radix(len.trim(), 16).ok().filter(|l| *l > 0)?;
            whole += after.get(..len)?;
            rest = after.get(len + 2..)?;
        }
        whole
    } else {
        body.to_string()
    };
    Json::parse(body.trim())
}

/// `text` as the model's tokens: each one's id and how many bytes it is.
fn tokens(host: &str, text: &str) -> Option<Vec<(u64, usize)>> {
    let body = format!("{{\"content\":{},\"with_pieces\":true}}", quote(text));
    let json = post(host, "/tokenize", &body)?;
    let Json::Arr(list) = json.get("tokens")? else { return None };
    let token = |t: &Json| {
        let len = match t.get("piece")? {
            Json::Str(piece) => piece.len(),
            Json::Arr(bytes) => bytes.len(),
            _ => return None,
        };
        Some((t.get("id")?.text()?.parse().ok()?, len))
    };
    let out: Vec<(u64, usize)> = list.iter().map(token).collect::<Option<_>>()?;
    (out.iter().map(|t| t.1).sum::<usize>() == text.len()).then_some(out)
}

/// The chance the model gives the token `next` after the tokens `before`, and whether it was
/// among the chances it named.
fn chance(host: &str, before: &[u64], next: u64) -> Option<(f64, bool)> {
    let ids: Vec<String> = before.iter().map(u64::to_string).collect();
    let body = format!(
        "{{\"prompt\":[{}],\"n_predict\":1,\"n_probs\":{TOP},\"cache_prompt\":true,\"temperature\":0}}",
        ids.join(",")
    );
    let json = post(host, "/completion", &body)?;
    let Json::Arr(top) = json.get("completion_probabilities")?.at(0)?.get("top_logprobs")? else {
        return None;
    };
    let read = |t: &Json| {
        let id: u64 = t.get("id")?.text()?.parse().ok()?;
        Some((id, t.get("logprob")?.text()?.parse::<f64>().ok()?))
    };
    let named: Vec<(u64, f64)> = top.iter().filter_map(read).collect();
    let least = named.iter().map(|n| n.1).fold(0.0, f64::min);
    Some(match named.iter().find(|n| n.0 == next) {
        Some((_, log)) => (log.exp(), true),
        None => ((least - std::f64::consts::LN_2).exp(), false),
    })
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a.get(i).and_then(|x| x.parse::<u64>().ok());
    let (Some(bytes), Some(tries), Some(host), Some(most)) = (n(2), n(3), a.get(4), n(5)) else {
        eprintln!("usage: adds DIR SUFFIX BYTES TRIES HOST:PORT TEST");
        std::process::exit(2);
    };
    let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
    let keep = env("KEEP").unwrap_or(8) as usize;
    let limits = Limits { most: 130_000, keep, judge: loom::node::JUDGE };
    let mut node = Node::new("n0", limits, env("SEED").unwrap_or(0) * 1000 + 1, 1);
    node.looks = true;
    for t in lab::files(Path::new(&a[0]), &a[1], bytes as usize) {
        t.chunks(loom::tape::CHUNK).for_each(|c| node.learn(c));
    }
    (0..tries).for_each(|_| _ = node.propose());
    let test = node.tape.texts(Use::Test, most as usize);
    let tested: usize = test.iter().map(|w| w.len() - 1).sum();
    println!(
        "{} bytes learned, {tries} tries, {} cards; {tested} bytes tested",
        node.learned(),
        node.kept.len()
    );
    // Two texts the node learned from, to show the model the language.
    let shown: Vec<String> = node
        .tape
        .of(Use::Learn)
        .take(2)
        .map(|c| String::from_utf8_lossy(&c.1[..c.1.len().min(1500)]).into_owned())
        .collect();
    let shots = shown.join("\n\n") + "\n\n";
    let Some(prefix) = tokens(host, &shots) else {
        eprintln!("adds: no model answers at {host}");
        std::process::exit(1);
    };
    let prefix: Vec<u64> = prefix.iter().map(|t| t.0).collect();
    // The model's chance for each byte of each test text, in turn: a token's chance spread
    // evenly over its bytes.
    let (mut model, mut unnamed, mut read) = (Vec::new(), 0, 0);
    for window in &test {
        let text: Vec<u8> = window.iter().skip(1).map(|t| *t as u8).collect();
        let text = String::from_utf8_lossy(&text).into_owned();
        let Some(toks) = tokens(host, &text).filter(|_| text.len() == window.len() - 1) else {
            eprintln!("adds: a test text the model's tokens do not cover");
            std::process::exit(1);
        };
        let mut before = prefix.clone();
        for (id, len) in toks {
            let Some((p, named)) = chance(host, &before, id) else {
                eprintln!("adds: the model stopped answering");
                std::process::exit(1);
            };
            unnamed += usize::from(!named);
            let each = p.powf(1.0 / len.max(1) as f64).max(1e-9) as f32;
            model.extend(std::iter::repeat_n(each, len));
            before.push(id);
            read += len;
            if read % 1000 < len {
                eprintln!("  {read} of {tested} bytes read by the model");
            }
        }
    }
    let counted = node.counted(&test);
    let cards: Vec<Vec<f32>> = node.kept.iter().map(|k| node.chances(k, &test, &counted)).collect();
    let per = |cards: &[&[f32]]| mix::bits(cards) / tested as f64;
    let mut ours: Vec<&[f32]> = vec![&counted];
    ours.extend(cards.iter().map(Vec::as_slice));
    let mut all = ours.clone();
    all.push(&model);
    println!(
        "the model alone          {:.4} bits a byte ({unnamed} tokens past its {TOP} named)",
        per(&[&model])
    );
    println!("the node's counts alone  {:.4}", per(&[&counted]));
    println!("the node, counts + cards {:.4}", per(&ours));
    println!("the model + counts       {:.4}", per(&[&model, &counted]));
    println!(
        "the model + every card   {:.4} (each card of the node's beside the model)",
        per(&all)
    );
    // A loom is itself a card: the node's whole mix as one, beside the model.
    let own: Vec<f32> = mix::each(&ours).iter().map(|bits| 2f32.powf(-bits)).collect();
    println!("the model + the node     {:.4} (the node's mix as one card)", per(&[&model, &own]));
}
