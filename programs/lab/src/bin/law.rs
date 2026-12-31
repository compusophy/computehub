//! `law`: the law the library stands on (DESIGN.md, "The library"). What held-out text costs to
//! read, in bits a byte, beside a library of growing size: by recall alone (all the library
//! holds, indexed), by a model alone, and by the two multiplied. If each doubling of the library
//! still saves bits at the large end, a colony's memory is worth building; if the line goes
//! flat, it is not, and this is where that shows.
//!
//! `law held CORPUS OUT TEXTS BYTES [FROM]`: cuts TEXTS texts of about BYTES bytes from CORPUS,
//! spread over what lies after byte FROM (its last tenth, unless said), each from a line's start
//! to a line's end, and writes them as `OUT/judge-NN.txt`, as `served lists` reads them. A
//! library is only ever what lies before FROM.
//!
//! `law read CORPUS HELD THREADS SIZE... [-- NAME LISTS]...`: for each SIZE (bytes, or with K, M
//! or G), the library is CORPUS's first SIZE bytes, held by recall in shards sorted on THREADS
//! threads. Each text of HELD is read by recall alone; and, for each model NAME whose readings
//! `served lists` (and `looks`) left in LISTS, by the model alone and by the pair, as a tab
//! reads beside a model ([`loom::pair`]). A line a size: what recall spends, and for each model
//! what it spends alone, what the two spend, and how many fewer bits that is.

#![forbid(unsafe_code)]

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use lab::model::{crossing, said};
use loom::pair::{Bits, Lists, Pair};
use recall::{Held, Recall};

/// A library is held as texts of about this many bytes, each ending at a line's end.
const CHUNK: usize = 64 << 10;

fn size(word: &str) -> Option<usize> {
    let unit = word.chars().last().filter(|c| "KMG".contains(*c));
    let digits = &word[..word.len() - unit.map_or(0, char::len_utf8)];
    let shift = match unit {
        Some('K') => 10,
        Some('M') => 20,
        Some('G') => 30,
        _ => 0,
    };
    digits.parse::<usize>().ok().map(|n| n << shift)
}

/// `len` bytes of `path` from byte `from` (fewer at its end).
fn part(path: &str, from: u64, len: usize) -> Result<Vec<u8>, String> {
    let said = |e: std::io::Error| format!("{path}: {e}");
    let mut file = std::fs::File::open(path).map_err(said)?;
    file.seek(SeekFrom::Start(from)).map_err(said)?;
    let mut out = Vec::new();
    file.take(len as u64).read_to_end(&mut out).map_err(said)?;
    Ok(out)
}

fn held(
    corpus: &str,
    out: &str,
    texts: usize,
    bytes: usize,
    from: Option<u64>,
) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    let all = std::fs::metadata(corpus).map_err(said)?.len();
    let from = from.unwrap_or(all - all / 10);
    std::fs::create_dir_all(out).map_err(said)?;
    let stride = (all.saturating_sub(from) / texts.max(1) as u64).max(1);
    for i in 0..texts {
        let at = from + i as u64 * stride;
        // Room for a first line cut and a last one whole.
        let near = part(corpus, at, 4 * bytes + (64 << 10))?;
        let begin = near.iter().position(|b| *b == b'\n').map_or(0, |p| p + 1);
        let mut end = begin;
        while end < near.len() && end - begin < bytes {
            end += near[end..].iter().position(|b| *b == b'\n').map_or(near.len() - end, |p| p + 1);
        }
        let text =
            std::str::from_utf8(&near[begin..end]).map_err(|_| format!("text {i}: not UTF-8"))?;
        let file = Path::new(out).join(format!("judge-{i:02}.txt"));
        std::fs::write(&file, text).map_err(said)?;
        println!("{}: {} bytes from byte {}", file.display(), text.len(), at + begin as u64);
    }
    println!("a library is what lies before byte {from}");
    Ok(())
}

/// `text` as a library holds it: texts of about [`CHUNK`] bytes, each ending at a line's end.
fn chunks(text: &[u8]) -> Vec<&[u8]> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at < text.len() {
        let want = (at + CHUNK).min(text.len());
        let end =
            text[want..].iter().position(|b| *b == b'\n').map_or(text.len(), |p| want + p + 1);
        out.push(&text[at..end]);
        at = end;
    }
    out
}

/// A model's reading of each held-out text: its records, and the bits it spent alone.
struct Model {
    name: String,
    read: Vec<Option<(Lists, f64)>>,
}

fn model(name: &str, lists: &str, texts: &[(String, Vec<u8>)]) -> Model {
    let one = |(file, text): &(String, Vec<u8>)| {
        let raw = std::fs::read(Path::new(lists).join(format!("{file}.raw"))).ok()?;
        let looks =
            std::fs::read(Path::new(lists).join(format!("{file}.looks"))).unwrap_or_default();
        let tokens = said(&raw, &looks, 0.0)?;
        let records = crossing(text, &tokens)?;
        let alone = -tokens.iter().map(|t| t.chance.ln()).sum::<f64>() / std::f64::consts::LN_2;
        Some((Lists::read(&records, text.len()).ok()?, alone))
    };
    Model { name: name.into(), read: texts.iter().map(one).collect() }
}

fn read(
    corpus: &str,
    held: &str,
    threads: usize,
    sizes: &[usize],
    lists: &[(String, String)],
) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    let mut files: Vec<String> = std::fs::read_dir(held)
        .map_err(said)?
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| f.starts_with("judge-") && f.ends_with(".txt"))
        .collect();
    files.sort();
    let text = |f: String| std::fs::read(Path::new(held).join(&f)).map(|t| (f, t)).map_err(said);
    let texts: Vec<(String, Vec<u8>)> = files.into_iter().map(text).collect::<Result<_, _>>()?;
    let bytes: usize = texts.iter().map(|t| t.1.len()).sum();
    let models: Vec<Model> = lists.iter().map(|(name, dir)| model(name, dir, &texts)).collect();
    println!("{} texts held out, {bytes} bytes", texts.len());
    for m in &models {
        let (n, of) = (m.read.iter().flatten().count(), m.read.iter().flatten());
        let (alone, len): (f64, usize) =
            of.zip(&texts).fold((0.0, 0), |a, (r, t)| (a.0 + r.1, a.1 + t.1.len()));
        println!(
            "{}: read {n} of them, alone {:.4} bits a byte",
            m.name,
            alone / len.max(1) as f64
        );
    }
    println!(
        "library | shards, seconds to build, MB it takes | recall alone | each model: alone, the two, fewer"
    );
    for &size in sizes {
        let mut library = part(corpus, 0, size)?;
        // A library ends at a line's end.
        library.truncate(library.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1));
        let began = Instant::now();
        let held = Rc::new(Held::with(&chunks(&library), recall::index::MOST, threads));
        let built = began.elapsed().as_secs_f64();
        let mut line = format!(
            "{:>7.1} MB | {:>3} {:>6.0} {:>6.0} |",
            library.len() as f64 / (1 << 20) as f64,
            held.shards(),
            built,
            held.bytes() as f64 / (1 << 20) as f64
        );
        drop(library);
        let mut recall = Recall::new(held.clone());
        let mut alone = 0.0;
        for (_, text) in &texts {
            for &b in text {
                alone -= recall.chances()[usize::from(b)].log2();
                recall.came(b);
            }
            recall.end();
        }
        line.push_str(&format!(" {:.4} |", alone / bytes.max(1) as f64));
        for m in &models {
            let (mut pair, mut recall) = (Pair::default(), Recall::new(held.clone()));
            let (mut sum, mut model) = (Bits::default(), 0.0);
            for ((file, text), kept) in texts.iter().zip(&m.read) {
                let Some((lists, own)) = kept else { continue };
                let bits = pair
                    .read(text, lists, |at, row| {
                        if let Some(&before) = at.checked_sub(1).and_then(|at| text.get(at)) {
                            recall.came(before);
                        }
                        row.copy_from_slice(recall.chances());
                    })
                    .map_err(|e| format!("{file}: {e:?}"))?;
                if let Some(&last) = text.last() {
                    recall.came(last);
                }
                recall.end();
                sum += bits;
                model += own;
            }
            let n = sum.bytes.max(1) as f64;
            line.push_str(&format!(
                " {} {:.4} {:.4} {:.2}% |",
                m.name,
                model / n,
                sum.multiplied / n,
                100.0 * (1.0 - sum.multiplied / model.max(1e-9))
            ));
        }
        println!("{line} ({:.0} s)", began.elapsed().as_secs_f64());
    }
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let word = |i: usize| a.get(i).map(String::as_str);
    let number = |i: usize| word(i).and_then(|w| w.parse::<usize>().ok());
    let done = match (word(0), word(1), word(2)) {
        (Some("held"), Some(corpus), Some(out)) => match (number(3), number(4)) {
            (Some(texts), Some(bytes)) => {
                held(corpus, out, texts, bytes, word(5).and_then(|w| w.parse().ok()))
            }
            _ => Err("TEXTS and BYTES are numbers".into()),
        },
        (Some("read"), Some(corpus), Some(held)) => {
            let rest = a.get(4..).unwrap_or_default();
            let cut = rest.iter().position(|w| w == "--").unwrap_or(rest.len());
            let sizes: Option<Vec<usize>> = rest[..cut].iter().map(|w| size(w)).collect();
            let lists: Vec<(String, String)> = rest[cut..]
                .chunks(3)
                .filter_map(|m| Some((m.get(1)?.clone(), m.get(2)?.clone())))
                .collect();
            match (number(3), sizes) {
                (Some(threads), Some(sizes)) if !sizes.is_empty() => {
                    read(corpus, held, threads, &sizes, &lists)
                }
                _ => Err("THREADS is a number, and each SIZE one with K, M or G or none".into()),
            }
        }
        _ => Err("usage: law held CORPUS OUT TEXTS BYTES [FROM] | \
                  law read CORPUS HELD THREADS SIZE... [-- NAME LISTS]..."
            .into()),
    };
    if let Err(e) = done {
        eprintln!("law: {e}");
        std::process::exit(1);
    }
}
