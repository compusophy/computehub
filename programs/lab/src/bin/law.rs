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
//! `law news DUMP OUT TEXTS BYTES [WHICH]`: the other half, text newer than a model. DUMP is a
//! wiki's dump of news ([`lab::news`]). The last TEXTS articles of BYTES bytes or more are
//! held out, each from its headline to the end of the line that
//! byte BYTES is on (`OUT/held/judge-NN.txt`), and every article made before the first of them
//! is the library, the newest first (`OUT/library.txt`): its first bytes are the latest news.
//! WHICH may be a year (only articles dated in it or before are held out) or `related`: then
//! only the last article of a story is held out (one that names an earlier article as related
//! news and that no later one names), and the library is every other article: it holds each
//! story so far, and nothing that follows it.
//!
//! `law prose DUMP OUT TEXTS BYTES`: an encyclopedia's dump as prose, without its markup. TEXTS
//! pages of BYTES bytes or more, spread over its last tenth, are held out; the pages before
//! that tenth are the library, in the dump's order.
//!
//! `law code ROOT OUT TEXTS BYTES [FAR...]`: a project's own code, where a memory is nearest.
//! TEXTS of the Rust files under ROOT, spread over it, are held out, each from its start to
//! the end of the line that byte BYTES is on. The library is the project's other files, in no
//! order (by a hash of their paths), and after them the Rust files under each FAR, others'
//! code: its first bytes are the project, and `OUT/far.txt` is the others' code alone.
//!
//! `law rest ROOT OUT TEXTS BYTES`: the same files to go on with, for what is written and not
//! only read. Each held-out text is what follows the first BYTES bytes of a file, BYTES more
//! (`OUT/held/judge-NN.txt`), and what came before it is beside it (`OUT/before/judge-NN.txt`):
//! what a person has typed of a file when they ask for more of it.
//!
//! `law pages OUT near|random|none BYTES [PIECE]`: what a model is shown before each text of
//! `law rest` (`OUT/shown-HOW/judge-NN.txt`, as `served lists` reads them with `PRIMERS`):
//! pieces of the library of PIECE bytes of whole lines (1,024 unless said), BYTES of them: those
//! nearest what came before ([`loom::pages`]), the nearest last, or some drawn blindly, or none;
//! and after them what came before.
//!
//! `law read CORPUS HELD THREADS SIZE... [-- NAME LISTS]...`: for each SIZE (bytes, or with K, M
//! or G), the library is CORPUS's first SIZE bytes, held by recall in shards sorted on THREADS
//! threads. Each text of HELD is read by recall alone; and, for each model NAME whose readings
//! `served lists` (and `looks`) left in LISTS, by the model alone and by the pair, as a tab
//! reads beside a model ([`loom::pair`]). A line a size: what recall spends, and for each model
//! what it spends alone, what the two spend, and how many fewer bits that is. With `each` among
//! the sizes, the same for each text by itself, under each size's line.
//!
//! `law shelve CORPUS DIR THREADS SIZE...`: the same libraries as a shelf on disk
//! (DESIGN.md, "The shelf"): each shard sorted once and kept as a file named by its text, so
//! libraries that begin alike share files, and `DIR/SIZE.shelf` lists a library's shards. The
//! corpus is read as it goes: a library larger than memory is shelved as a small one is.
//!
//! `law sweep DIR HELD THREADS SIZE... [-- NAME LISTS]...`: what `read` measures, beside a
//! library that is never in memory at once. Each shard of `DIR/SIZE.shelf` is opened by itself
//! (THREADS at a time), says what it holds after each run the texts will look at
//! ([`recall::tell`]), and is let go; what they said, added, is read beside. The figures are
//! `read`'s to the last digit, and the memory is a few shards', whatever the library's size.
//!
//! `law wrote CORPUS HELD THREADS SIZE... [-- NAME LISTS]...`: use, not bits. For each SIZE and
//! each model, of the bytes, the tokens and the lines of the held-out texts, the share each way
//! of writing gets right, the text before given ([`lab::lines`]): the model by its likeliest
//! token, the node by its likeliest byte, the two by their product's, and what choosing between
//! the two could reach at most. And of the node alone: the keys it spares a person who writes
//! the texts, offering what it would go on with where it is sure ([`recall::Recall::offer`]). A text of `HELD/../before` is read
//! by recall first, as the model was shown it. A model whose lists were made with pages shown
//! is a model here: its row is what showing does, and its pair's what showing and recall do
//! together. With `each`, a line a text and model: which lines eight of the ways got (`EACH`).
//! With `near`, a SIZE is not the library's first bytes but, for each text, the pieces of it
//! nearest what came before the text ([`loom::pages::nearest`]), so many bytes of them: a
//! library fetched for the text, not held.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::rc::Rc;
use std::sync::{Mutex, mpsc};
use std::time::Instant;

use lab::lines::{Chooser, Keys, OFFERED, SURE, WAYS, hits, stretches};
use lab::model::{Text, crossing, said};
use lab::news::Article;
use loom::pages::{PIECE, fit, near, nearest, pieces};
use loom::pair::{Bits, Lists, Pair};
use recall::index::{Index, Shard};
use recall::{Ask, Held, Recall, Told, tell};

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

/// Of each text's windows of `k` bytes, the hundredths that `library` holds word for word: how
/// much of a text is copied, which a library's worth should not rest on.
fn copied(texts: &[&str], library: &[u8], k: usize) -> Vec<f64> {
    let mut seen: HashMap<&[u8], Vec<(usize, usize)>> = HashMap::new();
    for (t, text) in texts.iter().enumerate() {
        for (i, w) in text.as_bytes().windows(k).enumerate() {
            seen.entry(w).or_default().push((t, i));
        }
    }
    let mut found: Vec<Vec<bool>> =
        texts.iter().map(|t| vec![false; (t.len() + 1).saturating_sub(k)]).collect();
    for w in library.windows(k) {
        for &(t, i) in seen.get(w).map_or(&[][..], |at| at) {
            found[t][i] = true;
        }
    }
    let share = |f: &Vec<bool>| 100.0 * f.iter().filter(|x| **x).count() as f64;
    found.iter().map(|f| share(f) / f.len().max(1) as f64).collect()
}

/// A window this long, found word for word, is a copy and no turn of phrase.
const COPY: usize = 40;

/// `text` from its start to the end of the line that byte `bytes` is on.
fn upto(text: &str, bytes: usize) -> &str {
    let at = (0..=bytes.min(text.len())).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
    &text[..text[at..].find('\n').map_or(text.len(), |p| at + p + 1)]
}

/// Writes the held-out texts (`OUT/held/judge-NN.txt`; each is said with what it is) and the
/// library (`OUT/library.txt`), and says how much of the texts the library holds word for word.
fn keep(out: &str, held: &[(&str, String)], library: &str) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    let texts: Vec<&str> = held.iter().map(|h| h.0).collect();
    let shares = copied(&texts, library.as_bytes(), COPY);
    let dir = Path::new(out).join("held");
    std::fs::create_dir_all(&dir).map_err(said)?;
    for (i, ((text, what), share)) in held.iter().zip(&shares).enumerate() {
        std::fs::write(dir.join(format!("judge-{i:02}.txt")), text).map_err(said)?;
        println!("judge-{i:02}.txt: {} bytes, {share:.1}% copied, {what}", text.len());
    }
    std::fs::write(Path::new(out).join("library.txt"), library).map_err(said)?;
    let sum: usize = texts.iter().map(|t| t.len()).sum();
    println!(
        "{} texts held out, {sum} bytes; of their windows of {COPY} bytes the library",
        texts.len()
    );
    println!("holds {:.1}% word for word", shares.iter().sum::<f64>() / shares.len().max(1) as f64);
    Ok(())
}

fn news(
    dump: &str,
    out: &str,
    texts: usize,
    bytes: usize,
    which: Option<&str>,
) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    let (year, related) = (which.and_then(|w| w.parse::<u32>().ok()), which == Some("related"));
    if which.is_some() && year.is_none() && !related {
        return Err("WHICH is a year, or `related`".into());
    }
    let xml = std::fs::read(dump).map_err(said)?;
    let mut all = lab::news::articles(&String::from_utf8_lossy(&xml));
    drop(xml);
    all.sort_by_key(|a| a.id);
    // An article's story: the earlier articles it names as related news, by their numbers.
    let ids: BTreeMap<String, u64> =
        all.iter().map(|a| (lab::news::name(&a.title), a.id)).collect();
    let story = |a: &Article| -> Vec<u64> {
        let named = a.related.iter().filter_map(|t| ids.get(&lab::news::name(t)).copied());
        named.filter(|id| *id < a.id).collect()
    };
    // Of a story, its last article is held out: one that names an earlier article and that no
    // later one names. The library is then every other article: the story so far, and nothing
    // that follows it.
    let named: BTreeSet<u64> = all.iter().flat_map(&story).collect();
    let fits = |a: &&Article| {
        let dated = year.is_none_or(|y| a.year <= y);
        let last = !story(a).is_empty() && !named.contains(&a.id);
        a.text.len() >= bytes && dated && (!related || last)
    };
    let mut held: Vec<&Article> = all.iter().rev().filter(fits).take(texts).collect();
    held.reverse();
    let first = held.first().ok_or("no article fits")?.id;
    let out_of = |a: &&Article| match related {
        true => held.iter().all(|h| h.id != a.id),
        false => a.id < first,
    };
    let mut library = String::new();
    let mut reach = Vec::new();
    for a in all.iter().rev().filter(out_of) {
        reach.push((library.len(), a.date.as_str()));
        library.push_str(&a.text);
        library.push('\n');
    }
    // Of a story's article: when the story was last told before it.
    let told = |a: &Article| {
        let last = story(a).into_iter().max();
        let then = last.and_then(|id| all.iter().find(|b| b.id == id)).map(|b| b.date.as_str());
        then.map_or(String::new(), |date| format!(" (its story last told {date})"))
    };
    let what = |a: &Article| format!("page {}, {}: {}{}", a.id, a.date, a.title, told(a));
    let cuts: Vec<(&str, String)> = held.iter().map(|a| (upto(&a.text, bytes), what(a))).collect();
    keep(out, &cuts, &library)?;
    println!(
        "the library: {} articles ({}), {} bytes, the newest first",
        reach.len(),
        if related { "all but these" } else { "those made before them" },
        library.len()
    );
    let mut size = 1 << 18;
    while size < 2 * library.len() {
        let last = reach.iter().take_while(|r| r.0 < size).last();
        let held = reach.iter().take_while(|r| r.0 < size).count();
        println!(
            "  its first {:>6} KB: {held} articles, back to {}",
            size.min(library.len()) >> 10,
            last.map_or("", |r| r.1)
        );
        size *= 2;
    }
    Ok(())
}

fn prose(dump: &str, out: &str, texts: usize, bytes: usize) -> Result<(), String> {
    let xml = std::fs::read(dump).map_err(|e| e.to_string())?;
    let pages = lab::news::pages(&String::from_utf8_lossy(&xml));
    drop(xml);
    // Held out: pages long enough, spread over the dump's last tenth.
    let from = pages.len() - pages.len() / 10;
    let stride = ((pages.len() - from) / texts.max(1)).max(1);
    let (mut held, mut next) = (Vec::new(), from);
    for i in 0..texts {
        let begin = next.max(from + i * stride);
        let Some(at) = (begin..pages.len()).find(|j| pages[*j].1.len() >= bytes) else { break };
        let title = pages[at].1.lines().next().unwrap_or_default();
        held.push((upto(&pages[at].1, bytes), format!("page {}: {title}", pages[at].0)));
        next = at + 1;
    }
    let mut library = String::new();
    for page in &pages[..from] {
        library.push_str(&page.1);
        library.push('\n');
    }
    keep(out, &held, &library)?;
    println!(
        "the library: the {from} pages before them, {} bytes, in the dump's order",
        library.len()
    );
    Ok(())
}

/// Every Rust file under `dir`, but in folders that are builds or hidden: its path from
/// `root` and its text, onto `out`.
fn sources(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) -> Result<(), String> {
    let said = |e: std::io::Error| format!("{}: {e}", dir.display());
    let mut entries: Vec<_> = std::fs::read_dir(dir).map_err(said)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
        if path.is_dir() {
            if !name.starts_with('.') && !["target", "dist", "node_modules"].contains(&&name[..]) {
                sources(root, &path, out)?;
            }
        } else if name.ends_with(".rs") {
            let from =
                path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            out.extend(std::fs::read_to_string(&path).ok().map(|text| (from, text)));
        }
    }
    Ok(())
}

/// The files in an order that is no one's neighbour: by a hash of each one's path.
fn mixed(mut files: Vec<(String, String)>) -> Vec<(String, String)> {
    files.sort_by_cached_key(|f| sha::sha256(f.0.as_bytes()));
    files
}

/// `law code`, and with `rest` `law rest`: then a file's first `bytes` are what came before,
/// and what is held out is the `bytes` after them.
fn code(
    root: &str,
    out: &str,
    texts: usize,
    bytes: usize,
    far: &[String],
    rest: bool,
) -> Result<(), String> {
    let mut own = Vec::new();
    sources(Path::new(root), Path::new(root), &mut own)?;
    let whole = if rest { 2 * bytes } else { bytes };
    let before = |text: &str| if rest { upto(text, bytes).len() } else { 0 };
    // Held out: files long enough, spread evenly over the project by their paths. Plain ASCII
    // where they are read: a sign a model cuts into bytes has no chance of its own from the
    // server (it says nothing of half a character), and `served lists` stops there.
    let fits = |f: &(String, String)| {
        let read = upto(&f.1, whole);
        f.1.len() >= whole && read.is_ascii() && read.len() >= before(&f.1) + bytes / 2
    };
    let fitting: Vec<usize> = (0..own.len()).filter(|i| fits(&own[*i])).collect();
    let stride = (fitting.len() / texts.max(1)).max(1);
    let picked: Vec<usize> =
        fitting.iter().skip(stride / 2).step_by(stride).take(texts).copied().collect();
    let part = |i: &usize| (&upto(&own[*i].1, whole)[before(&own[*i].1)..], own[*i].0.clone());
    let held: Vec<(&str, String)> = picked.iter().map(part).collect();
    if rest {
        let dir = Path::new(out).join("before");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        for (n, i) in picked.iter().enumerate() {
            let came = &own[*i].1[..before(&own[*i].1)];
            std::fs::write(dir.join(format!("judge-{n:02}.txt")), came)
                .map_err(|e| e.to_string())?;
        }
    }
    let rest: Vec<(String, String)> = own
        .iter()
        .enumerate()
        .filter(|(i, _)| !picked.contains(i))
        .map(|(_, f)| f.clone())
        .collect();
    let (mut library, mut other) = (String::new(), String::new());
    for file in mixed(rest) {
        library.push_str(&file.1);
        library.push('\n');
    }
    let near = library.len();
    // Code that is not the project's: after it in the library, and by itself.
    let mut others = Vec::new();
    for dir in far {
        sources(Path::new(dir), Path::new(dir), &mut others)?;
    }
    for file in mixed(others) {
        other.push_str(&file.1);
        other.push('\n');
    }
    library.push_str(&other);
    keep(out, &held, &library)?;
    std::fs::write(Path::new(out).join("far.txt"), &other).map_err(|e| e.to_string())?;
    println!(
        "the library: the project's other files first, {near} bytes, then {} bytes of others' code (by itself, far.txt)",
        other.len()
    );
    Ok(())
}

/// `corpus`'s first `size` bytes, to a line's end: a library.
fn library(corpus: &str, size: usize) -> Result<Vec<u8>, String> {
    let mut library = part(corpus, 0, size)?;
    library.truncate(library.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1));
    Ok(library)
}

/// A shard's name on a shelf: of its chunks' bytes, so the same text is the same file.
fn name(group: &[&[u8]]) -> String {
    let mut all = Vec::new();
    for chunk in group {
        all.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        all.extend_from_slice(chunk);
    }
    sha::hex(&sha::sha256(&all)[..12])
}

/// Each thread's answer, or the first failure; a thread that fell is one.
fn joined<T: Send>(
    threads: usize,
    work: impl Fn(usize) -> Result<T, String> + Sync,
) -> Result<Vec<T>, String> {
    let work = &work;
    std::thread::scope(|s| {
        let hands: Vec<_> = (0..threads.max(1)).map(|w| s.spawn(move || work(w))).collect();
        let fell = || Err("a thread fell".to_string());
        hands.into_iter().map(|h| h.join().unwrap_or_else(|_| fell())).collect()
    })
}

/// `corpus`'s first `size` bytes, to a line's end, as [`chunks`] cuts them and
/// [`Index::cut`] puts them into shards, read from the disk as it goes and never in memory at
/// once: `each` is given each shard's number and its chunks, in turn.
fn groups(
    corpus: &str,
    size: usize,
    mut each: impl FnMut(usize, Vec<Vec<u8>>) -> Result<(), String>,
) -> Result<(), String> {
    let said = |e: std::io::Error| format!("{corpus}: {e}");
    let most = recall::index::MOST;
    let mut file = BufReader::new(std::fs::File::open(corpus).map_err(said)?.take(size as u64));
    let (mut group, mut room, mut n) = (Vec::new(), most, 0);
    loop {
        let mut chunk = Vec::with_capacity(CHUNK + 256);
        file.by_ref().take(CHUNK as u64).read_to_end(&mut chunk).map_err(said)?;
        file.read_until(b'\n', &mut chunk).map_err(said)?;
        if chunk.last() != Some(&b'\n') {
            // The library's end: it ends at a line's end.
            chunk.truncate(chunk.iter().rposition(|b| *b == b'\n').map_or(0, |p| p + 1));
        }
        if chunk.is_empty() {
            break;
        }
        if chunk.len() >= most {
            continue;
        }
        if chunk.len() + 1 > room {
            each(n, std::mem::take(&mut group))?;
            (n, room) = (n + 1, most);
        }
        room -= chunk.len() + 1;
        group.push(chunk);
    }
    if !group.is_empty() || n == 0 {
        each(n, group)?;
    }
    Ok(())
}

fn shelve(
    corpus: &str,
    dir: &str,
    threads: usize,
    sizes: &[(String, usize)],
) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(dir).map_err(said)?;
    for (word, size) in sizes {
        let began = Instant::now();
        // One reads the corpus, shard by shard; `threads` sort and keep those not shelved yet.
        let (send, take) = mpsc::sync_channel::<(usize, Vec<Vec<u8>>)>(1);
        let (take, made, failed) = (Mutex::new(take), Mutex::new(Vec::new()), Mutex::new(None));
        let make = |i: usize, group: &[Vec<u8>]| -> Result<(usize, String, bool), String> {
            let chunks: Vec<&[u8]> = group.iter().map(|c| &c[..]).collect();
            let name = name(&chunks);
            let file = Path::new(dir).join(format!("{name}.shard"));
            let new = !file.exists();
            if new {
                let part = Path::new(dir).join(format!("{name}.part"));
                std::fs::write(&part, Shard::new(&chunks).save()).map_err(said)?;
                std::fs::rename(&part, &file).map_err(said)?;
            }
            let bytes: usize = chunks.iter().map(|c| c.len()).sum();
            Ok((i, format!("{name} {} {bytes}", chunks.len()), new))
        };
        let work = || {
            // After a failure the rest is taken and let go, so that the reader is not held.
            while let Some((i, group)) = take.lock().ok().and_then(|t| t.recv().ok()) {
                let failing = failed.lock().is_ok_and(|f| f.is_some());
                match (failing, make(i, &group)) {
                    (true, _) => (),
                    (_, Ok(m)) => made.lock().map(|mut all| all.push(m)).unwrap_or(()),
                    (_, Err(e)) => failed.lock().map(|mut f| *f = Some(e)).unwrap_or(()),
                }
            }
        };
        std::thread::scope(|s| {
            (0..threads.max(1)).for_each(|_| {
                s.spawn(work);
            });
            let gone = |_| "no thread takes".to_string();
            let read = groups(corpus, *size, |i, group| send.send((i, group)).map_err(gone));
            drop(send);
            read
        })?;
        if let Some(e) = failed.lock().ok().and_then(|mut f| f.take()) {
            return Err(e);
        }
        let mut made = made.into_inner().map_err(|_| "a thread fell")?;
        made.sort();
        let lines: Vec<&str> = made.iter().map(|m| m.1.as_str()).collect();
        let shelf = Path::new(dir).join(format!("{word}.shelf"));
        std::fs::write(shelf, lines.join("\n") + "\n").map_err(said)?;
        println!(
            "{word}: {} shards, {} of them new, {:.0} s",
            made.len(),
            made.iter().filter(|m| m.2).count(),
            began.elapsed().as_secs_f64()
        );
    }
    Ok(())
}

/// A library on a shelf: its shards' files, and how many chunks and bytes each holds.
struct Shelf {
    files: Vec<std::path::PathBuf>,
    chunks: Vec<usize>,
    bytes: usize,
}

impl Shelf {
    fn read(dir: &str, word: &str) -> Result<Shelf, String> {
        let list = Path::new(dir).join(format!("{word}.shelf"));
        let text =
            std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?;
        let mut shelf = Shelf { files: Vec::new(), chunks: Vec::new(), bytes: 0 };
        for line in text.lines() {
            let mut words = line.split(' ');
            let (name, n) = (words.next(), words.next().and_then(|w| w.parse().ok()));
            let bytes = words.next().and_then(|w| w.parse::<usize>().ok());
            let (Some(name), Some(n), Some(bytes)) = (name, n, bytes) else {
                return Err(format!("{}: not a shelf's list", list.display()));
            };
            shelf.files.push(Path::new(dir).join(format!("{name}.shard")));
            shelf.chunks.push(n);
            shelf.bytes += bytes;
        }
        Ok(shelf)
    }

    fn open(&self, k: usize) -> Result<Shard, String> {
        let file = self.files.get(k).ok_or("no such shard")?;
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        Shard::open(&bytes).ok_or(format!("{}: not whole", file.display()))
    }

    /// The chunks its weights are learned on: each one's shard, its number there, its text.
    fn warm(&self) -> Result<Vec<(usize, usize, Vec<u8>)>, String> {
        let mut before = vec![0];
        self.chunks.iter().for_each(|n| before.push(before[before.len() - 1] + n));
        let (mut out, mut open) = (Vec::new(), None);
        for i in Held::warms(before[before.len() - 1], self.bytes) {
            let k = before.partition_point(|b| *b <= i).saturating_sub(1);
            if open.as_ref().is_none_or(|o: &(usize, Shard)| o.0 != k) {
                open = Some((k, self.open(k)?));
            }
            let text = open.as_ref().map_or(Vec::new(), |o| o.1.chunk(i - before[k]).to_vec());
            out.push((k, i - before[k], text));
        }
        Ok(out)
    }
}

fn sweep(
    dir: &str,
    held: &str,
    threads: usize,
    sizes: &[(String, usize)],
    lists: &[(String, String)],
    each: bool,
) -> Result<(), String> {
    let (texts, models) = asked(held, lists)?;
    println!(
        "library | shards, seconds to sweep, MB what they said takes | recall alone | each model: alone, the two, fewer"
    );
    for (word, _) in sizes {
        let (shelf, began) = (Shelf::read(dir, word)?, Instant::now());
        let warm = shelf.warm()?;
        // Thread `w` asks shards `w`, `w + threads`, ..., one in memory at a time.
        let ask = |w: usize| -> Result<Told, String> {
            let mut said = Told::default();
            for k in (w..shelf.files.len()).step_by(threads.max(1)) {
                let part = Index::of(vec![shelf.open(k)?]);
                let own = |at: &(usize, usize, Vec<u8>)| (at.0 == k).then_some(at.1);
                let mut asks: Vec<Ask> =
                    warm.iter().map(|at| Ask { text: &at.2, own: own(at) }).collect();
                asks.extend(texts.iter().map(|t| Ask { text: &t.1, own: None }));
                said.add(&tell(&part, &asks));
            }
            Ok(said)
        };
        let mut told = Told::default();
        joined(threads, ask)?.iter().for_each(|said| told.add(said));
        let swept = began.elapsed().as_secs_f64();
        let warm_texts: Vec<&[u8]> = warm.iter().map(|at| &at.2[..]).collect();
        let held = Rc::new(Held::beside(told, &warm_texts));
        let line = format!(
            "{:>7.1} MB | {:>3} {:>6.0} {:>6.0} |",
            shelf.bytes as f64 / (1 << 20) as f64,
            shelf.files.len(),
            swept,
            held.bytes() as f64 / (1 << 20) as f64
        );
        let read = measured(&held, warm.len(), &texts, &models, each)?;
        println!("{line}{read} ({:.0} s)", began.elapsed().as_secs_f64());
    }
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

/// Why a pair cannot read `text` by `lists`, if it cannot: a place the model was unsure a token
/// ended at and that `served looks` could not look past (inside a letter of several bytes).
fn unread(text: &[u8], lists: &Lists) -> Option<String> {
    let even = |_: usize, row: &mut [f64]| row.fill(1.0);
    Pair::default().read(text, lists, even).err().map(|e| format!("{e:?}"))
}

/// The held-out texts of `held`, and each model's reading of them, said in a line a model.
type Texts = Vec<(String, Vec<u8>)>;
fn asked(held: &str, lists: &[(String, String)]) -> Result<(Texts, Vec<Model>), String> {
    let said = |e: std::io::Error| e.to_string();
    let mut files: Vec<String> = std::fs::read_dir(held)
        .map_err(said)?
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| f.starts_with("judge-") && f.ends_with(".txt"))
        .collect();
    files.sort();
    let text = |f: String| std::fs::read(Path::new(held).join(&f)).map(|t| (f, t)).map_err(said);
    let mut texts: Texts = files.into_iter().map(text).collect::<Result<_, _>>()?;
    let mut models: Vec<Model> = lists.iter().map(|(name, dir)| model(name, dir, &texts)).collect();
    // A text one model's lists cannot be read by is no model's: all are judged on the same.
    for j in (0..texts.len()).rev() {
        let fault = |m: &Model| {
            let (lists, _) = m.read[j].as_ref()?;
            let why = unread(&texts[j].1, lists)?;
            Some(format!("{}: {why}", m.name))
        };
        if let Some(why) = models.iter().find_map(fault) {
            println!("{} is left out ({why})", texts[j].0);
            texts.remove(j);
            models.iter_mut().for_each(|m| _ = m.read.remove(j));
        }
    }
    let bytes: usize = texts.iter().map(|t| t.1.len()).sum();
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
    Ok((texts, models))
}

/// What the texts cost beside `held`: by recall alone, and for each model what it spends
/// alone, what the two spend, and how many fewer bits that is. Text `j` is the `base + j`th
/// that `held` was told of, if it was told of any.
fn measured(
    held: &Rc<Held>,
    base: usize,
    texts: &[(String, Vec<u8>)],
    models: &[Model],
    each: bool,
) -> Result<String, String> {
    let bytes: usize = texts.iter().map(|t| t.1.len()).sum();
    let mut recall = Recall::new(held.clone());
    let mut alone = 0.0;
    let row = |t: &(String, Vec<u8>)| format!("    {} {:>5} bytes |", t.0, t.1.len());
    let mut rows: Vec<String> = texts.iter().map(row).collect();
    for (j, (_, text)) in texts.iter().enumerate() {
        recall.of(base + j);
        let before = alone;
        for &b in text {
            alone -= recall.chances()[usize::from(b)].log2();
            recall.came(b);
        }
        recall.end();
        rows[j].push_str(&format!(" {:.3} |", (alone - before) / text.len().max(1) as f64));
    }
    let mut line = format!(" {:.4} |", alone / bytes.max(1) as f64);
    for m in models {
        let (mut pair, mut recall) = (Pair::default(), Recall::new(held.clone()));
        let (mut sum, mut model) = (Bits::default(), 0.0);
        for (j, ((file, text), kept)) in texts.iter().zip(&m.read).enumerate() {
            let Some((lists, own)) = kept else { continue };
            recall.of(base + j);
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
            let n = bits.bytes.max(1) as f64;
            rows[j].push_str(&format!(
                " {} {:.3} {:.3} {:.1}% |",
                m.name,
                own / n,
                bits.multiplied / n,
                100.0 * (1.0 - bits.multiplied / own.max(1e-9))
            ));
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
    if each {
        line.push_str(&format!("\n{}", rows.join("\n")));
    }
    Ok(line)
}

fn read(
    corpus: &str,
    held: &str,
    threads: usize,
    sizes: &[(String, usize)],
    lists: &[(String, String)],
    each: bool,
) -> Result<(), String> {
    let (texts, models) = asked(held, lists)?;
    println!(
        "library | shards, seconds to build, MB it takes | recall alone | each model: alone, the two, fewer"
    );
    for (_, size) in sizes {
        let library = library(corpus, *size)?;
        let began = Instant::now();
        let held = Rc::new(Held::with(&chunks(&library), recall::index::MOST, threads));
        let built = began.elapsed().as_secs_f64();
        let line = format!(
            "{:>7.1} MB | {:>3} {:>6.0} {:>6.0} |",
            library.len() as f64 / (1 << 20) as f64,
            held.shards(),
            built,
            held.bytes() as f64 / (1 << 20) as f64
        );
        drop(library);
        let read = measured(&held, 0, &texts, &models, each)?;
        println!("{line}{read} ({:.0} s)", began.elapsed().as_secs_f64());
    }
    Ok(())
}

/// The texts of the folder `dir` that are held out, by their names.
fn judged(dir: &Path) -> Result<Vec<(String, String)>, String> {
    let said = |e: std::io::Error| format!("{}: {e}", dir.display());
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .map_err(said)?
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter(|f| f.starts_with("judge-") && f.ends_with(".txt"))
        .collect();
    files.sort();
    let text = |f: String| std::fs::read_to_string(dir.join(&f)).map(|t| (f, t)).map_err(said);
    files.into_iter().map(text).collect()
}

/// `law pages`: what a model is shown before each text.
fn pages(out: &str, how: &str, bytes: usize, piece: usize) -> Result<(), String> {
    let said = |e: std::io::Error| e.to_string();
    let library = std::fs::read_to_string(Path::new(out).join("library.txt")).map_err(said)?;
    let all: Vec<&str> =
        pieces(&library, piece).into_iter().filter(|p| !p.trim().is_empty()).collect();
    let dir = Path::new(out).join(format!("shown-{how}"));
    std::fs::create_dir_all(&dir).map_err(said)?;
    println!("{} pieces to choose from", all.len());
    for (name, before) in judged(&Path::new(out).join("before"))? {
        let order: Vec<usize> = match how {
            "near" => nearest(before.as_bytes(), all.iter().map(|p| p.as_bytes()))
                .iter()
                .map(|x| x.0)
                .collect(),
            "random" => {
                let mut order: Vec<usize> = (0..all.len()).collect();
                order.sort_by_cached_key(|i| sha::sha256(format!("{name} {i}").as_bytes()));
                order
            }
            _ => Vec::new(),
        };
        let shown = fit(order.iter().map(|i| all[*i]), bytes);
        let mut text = String::new();
        for page in &shown {
            text.push_str(page.trim_end());
            text.push_str("\n\n");
        }
        let pages = text.len();
        // `served lists` ends what it shows with a line's end of its own.
        text.push_str(before.strip_suffix('\n').unwrap_or(&before));
        std::fs::write(dir.join(&name), text).map_err(said)?;
        println!(
            "{name}: {} pieces, {pages} bytes, before {} of its own",
            shown.len(),
            before.len()
        );
    }
    Ok(())
}

/// A model's reading of a text, to go on from: its tokens with the node's rows beside them,
/// its lists, and the bits it spent alone.
type Reading = Option<(Text, Lists, f64)>;

/// Tokens the model gave under this share of its likeliest's chance are not gone by.
const LEAST: f64 = 1e-3;

/// The ways `law wrote ... each` tells line by line.
const EACH: [&str; 8] = [
    "model",
    "pair, stops too",
    "model, by bytes",
    "the surer one's",
    "the same, runs too",
    "node where it copies",
    "who was right lately",
    "a copy, lately right",
];

/// `law wrote`: the bytes, tokens and lines each way of writing gets right.
fn wrote(
    corpus: &str,
    held: &str,
    threads: usize,
    sizes: &[(String, usize)],
    lists: &[(String, String)],
    (each, nearby): (bool, bool),
) -> Result<(), String> {
    let texts = judged(Path::new(held))?;
    let came = judged(&Path::new(held).with_file_name("before")).unwrap_or_default();
    // With `near`, a library is fetched for each text: the corpus's pieces nearest what came
    // before it.
    let whole = if nearby {
        std::fs::read_to_string(corpus).map_err(|e| e.to_string())?
    } else {
        String::new()
    };
    let all: Vec<&[u8]> = pieces(&whole, PIECE)
        .into_iter()
        .filter(|p| !p.trim().is_empty())
        .map(str::as_bytes)
        .collect();
    let before = |name: &str| came.iter().find(|c| c.0 == name).map_or("", |c| &c.1[..]);
    let reading = |dir: &str, (file, text): &(String, String)| -> Reading {
        let raw = std::fs::read(Path::new(dir).join(format!("{file}.raw"))).ok()?;
        let looks = std::fs::read(Path::new(dir).join(format!("{file}.looks"))).unwrap_or_default();
        let tokens = said(&raw, &looks, 0.0)?;
        let records = crossing(text.as_bytes(), &tokens)?;
        let alone = -tokens.iter().map(|t| t.chance.ln()).sum::<f64>() / std::f64::consts::LN_2;
        let lists = Lists::read(&records, text.len()).ok()?;
        if let Some(why) = unread(text.as_bytes(), &lists) {
            println!("{file}: not read by {dir}: {why}");
            return None;
        }
        let bytes = text.as_bytes().to_vec();
        let (exact, rows, voice, known) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        Some((Text { judged: true, bytes, tokens, exact, rows, voice, known }, lists, alone))
    };
    // A text that one model has no reading of is no model's: all are judged on the same. A
    // model's lists are read one model at a time, here and below: thousands of chances a
    // token, they are gigabytes in memory, and five models' at once hung the laptop.
    let mut read = vec![true; texts.len()];
    for (_, dir) in lists {
        for (j, text) in texts.iter().enumerate() {
            read[j] &= reading(dir, text).is_some();
        }
    }
    for (text, _) in texts.iter().zip(&read).filter(|t| !lists.is_empty() && !*t.1) {
        println!("{} is left out: not every model read it", text.0);
    }
    let bytes: usize = texts.iter().map(|t| t.1.len()).sum();
    println!("{} texts held out, {bytes} bytes", texts.len());
    for (_, size) in sizes {
        // One library for every text, or for each text its own.
        let mut one = None;
        let mut fetched = 0;
        if !nearby {
            let library = library(corpus, *size)?;
            fetched = library.len() * texts.len();
            let held = Held::with(&chunks(&library), recall::index::MOST, threads);
            one = Some(Recall::new(Rc::new(held)));
        }
        // The node's row before each byte, which no model changes: recall reads what came
        // before a text, then the text.
        let mut alone = 0.0;
        let mut rows: Vec<Vec<f64>> = Vec::new();
        // How long the longest run before each byte is that recall knew.
        let mut known: Vec<Vec<u32>> = Vec::new();
        // Of the bytes whose likeliest it gives each of [`SURE`] or more, how many, and right.
        let mut sure = [[0usize; 2]; SURE.len()];
        // What its offers spare a person who writes the texts, so sure; and text by text.
        let mut spared = [Keys::default(); SURE.len()];
        let mut by_text = vec![String::new(); SURE.len()];
        for (name, text) in &texts {
            let mut own;
            let recall = match one.as_mut() {
                Some(recall) => recall,
                None => {
                    let picked: Vec<&[u8]> = near(before(name).as_bytes(), &all, *size)
                        .into_iter()
                        .map(|at| all[at])
                        .collect();
                    fetched += picked.iter().map(|p| p.len()).sum::<usize>();
                    let held = Held::with(&picked, recall::index::MOST, threads);
                    own = Recall::new(Rc::new(held));
                    &mut own
                }
            };
            for &b in before(name).as_bytes() {
                recall.chances();
                recall.came(b);
            }
            let mut row = Vec::with_capacity(text.len() * recall::BYTES);
            let mut runs = Vec::with_capacity(text.len());
            // Where the person stands next, a wrong offer's wrong byte, and the text's tally.
            let mut next = [(0usize, usize::MAX, Keys::default()); SURE.len()];
            for (at, &b) in text.as_bytes().iter().enumerate() {
                if next.iter().any(|n| n.0 <= at) {
                    let offer = recall.offer(SURE[0], OFFERED);
                    for (n, least) in next.iter_mut().zip(SURE).filter(|n| n.0.0 <= at) {
                        let so: Vec<u8> =
                            offer.iter().take_while(|o| o.1 >= least).map(|o| o.0).collect();
                        n.0 = at + n.2.take(text.as_bytes(), at, &so, &mut n.1).max(1);
                    }
                }
                runs.push(recall.longest() as u32);
                let chances = recall.chances();
                alone -= chances[usize::from(b)].log2();
                let top =
                    (0..recall::BYTES).fold(0, |m, i| if chances[i] > chances[m] { i } else { m });
                for (s, least) in sure.iter_mut().zip(SURE) {
                    if chances[top] >= least {
                        *s = [s[0] + 1, s[1] + usize::from(top == usize::from(b))];
                    }
                }
                row.extend_from_slice(chances);
                recall.came(b);
            }
            recall.end();
            rows.push(row);
            known.push(runs);
            for (k, n) in next.iter_mut().enumerate() {
                n.2.bytes = text.len();
                by_text[k].push_str(&format!(" {}/{}", n.2.spared, n.2.bytes));
                spared[k] += n.2;
            }
        }
        println!(
            "{:.1} KB{}: recall alone {:.4} bits a byte",
            fetched as f64 / 1024.0 / texts.len().max(1) as f64,
            if nearby { ", the nearest to each text" } else { "" },
            alone / bytes.max(1) as f64
        );
        for (s, least) in sure.iter().zip(SURE) {
            println!(
                "  the node is {least} sure of {:.1}% of the bytes, and right of {:.1}% of those",
                100.0 * s[0] as f64 / bytes.max(1) as f64,
                100.0 * s[1] as f64 / s[0].max(1) as f64
            );
        }
        // What the node alone spares a person who writes these texts, and how often what it
        // offers is right.
        for (k, least) in SURE.iter().enumerate() {
            let all = spared[k];
            println!(
                "  the node offers where it is {least} sure: {} offers, {:.1}% right, {:.1}% of \
                 the keys spared",
                all.offers,
                100.0 * all.right as f64 / all.offers.max(1) as f64,
                100.0 * all.spared as f64 / all.bytes.max(1) as f64
            );
            if each {
                println!("      keys {least}{}", by_text[k]);
            }
        }
        for (name, dir) in lists {
            let mut kept: Vec<Reading> = (texts.iter().zip(&read))
                .map(|(t, read)| read.then(|| reading(dir, t)).flatten())
                .collect();
            let (mut pair, mut chooser) = (Pair::default(), Chooser::default());
            let (mut sum, mut own) = (Bits::default(), 0.0);
            let (mut right, mut of) = ([[0usize; WAYS.len()]; 3], [0usize; 3]);
            let mut said = String::new();
            for (j, kept) in kept.iter_mut().enumerate() {
                let Some((t, lists, model)) = kept else { continue };
                t.rows.clone_from(&rows[j]);
                t.known.clone_from(&known[j]);
                // What the pair would write, by its weights as they stand before this text.
                let hit = hits(&mut pair.clone(), &mut chooser, t, LEAST);
                let ends = hit.iter().enumerate().filter(|h| h.1.1).map(|h| h.0 + 1);
                let tokens: Vec<(usize, usize)> =
                    std::iter::once(0).chain(ends.clone()).zip(ends).collect();
                let lines = stretches(&t.bytes, |b| b != b'\n');
                let bytes: Vec<(usize, usize)> = (0..hit.len()).map(|i| (i, i + 1)).collect();
                let mut lined = vec![String::new(); EACH.len()];
                for (kind, parts) in [&bytes, &tokens, &lines].into_iter().enumerate() {
                    for &(from, to) in parts {
                        of[kind] += 1;
                        let all = |w: usize| hit[from..to].iter().all(|h| h.0[w]);
                        (0..WAYS.len()).for_each(|w| right[kind][w] += usize::from(all(w)));
                        if kind == 2 {
                            for (l, way) in lined.iter_mut().zip(EACH) {
                                let w = WAYS.iter().position(|x| *x == way).unwrap_or(0);
                                l.push(if all(w) { '1' } else { '0' });
                            }
                        }
                    }
                }
                said.push_str(&format!("      {} {name} {}\n", texts[j].0, lined.join(" ")));
                let rows = |at: usize, row: &mut [f64]| {
                    row.copy_from_slice(&t.rows[at * recall::BYTES..][..recall::BYTES]);
                };
                let bits = pair
                    .read(&t.bytes, lists, rows)
                    .map_err(|e| format!("{}: {e:?}", texts[j].0))?;
                t.rows = Vec::new();
                sum += bits;
                own += *model;
            }
            let n = sum.bytes.max(1) as f64;
            println!(
                "  {name}: alone {:.4}, the two {:.4}, {:.2}% fewer; {} tokens, {} lines",
                own / n,
                sum.multiplied / n,
                100.0 * (1.0 - sum.multiplied / own.max(1e-9)),
                of[1],
                of[2]
            );
            println!("    of its bytes, tokens and lines, right by");
            for (w, way) in WAYS.iter().enumerate() {
                let share = |k: usize| 100.0 * right[k][w] as f64 / of[k].max(1) as f64;
                println!("    {way:<20} {:>5.1}% {:>5.1}% {:>5.1}%", share(0), share(1), share(2));
            }
            if each {
                print!("{said}");
            }
        }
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
        (Some("pages"), Some(out), Some(how @ ("near" | "random" | "none"))) => match number(3) {
            Some(bytes) => pages(out, how, bytes, number(4).unwrap_or(1024)),
            None => Err("BYTES is a number".into()),
        },
        (Some(how @ ("news" | "prose" | "code" | "rest")), Some(dump), Some(out)) => {
            match (number(3), number(4)) {
                (Some(texts), Some(bytes)) if how == "news" => {
                    news(dump, out, texts, bytes, word(5))
                }
                (Some(texts), Some(bytes)) if how == "code" => {
                    code(dump, out, texts, bytes, a.get(5..).unwrap_or_default(), false)
                }
                (Some(texts), Some(bytes)) if how == "rest" => {
                    code(dump, out, texts, bytes, &[], true)
                }
                (Some(texts), Some(bytes)) => prose(dump, out, texts, bytes),
                _ => Err("TEXTS and BYTES are numbers".into()),
            }
        }
        (Some(how @ ("read" | "sweep" | "shelve" | "wrote")), Some(from), Some(to)) => {
            let rest = a.get(4..).unwrap_or_default();
            let cut = rest.iter().position(|w| w == "--").unwrap_or(rest.len());
            let each = rest[..cut].iter().any(|w| w == "each");
            let near = rest[..cut].iter().any(|w| w == "near");
            let said = rest[..cut].iter().filter(|w| *w != "each" && *w != "near");
            let sizes: Option<Vec<(String, usize)>> =
                said.map(|w| Some((w.clone(), size(w)?))).collect();
            let lists: Vec<(String, String)> = rest[cut..]
                .chunks(3)
                .filter_map(|m| Some((m.get(1)?.clone(), m.get(2)?.clone())))
                .collect();
            match (how, number(3), sizes) {
                ("read", Some(threads), Some(sizes)) if !sizes.is_empty() => {
                    read(from, to, threads, &sizes, &lists, each)
                }
                ("sweep", Some(threads), Some(sizes)) if !sizes.is_empty() => {
                    sweep(from, to, threads, &sizes, &lists, each)
                }
                ("wrote", Some(threads), Some(sizes)) if !sizes.is_empty() => {
                    wrote(from, to, threads, &sizes, &lists, (each, near))
                }
                (_, Some(threads), Some(sizes)) if !sizes.is_empty() => {
                    shelve(from, to, threads, &sizes)
                }
                _ => Err("THREADS is a number, and each SIZE one with K, M or G or none".into()),
            }
        }
        _ => Err("usage: law held CORPUS OUT TEXTS BYTES [FROM] | \
                  law news DUMP OUT TEXTS BYTES [YEAR or related] | \
                  law prose DUMP OUT TEXTS BYTES | \
                  law code ROOT OUT TEXTS BYTES [FAR...] | \
                  law rest ROOT OUT TEXTS BYTES | \
                  law pages OUT near|random|none BYTES [PIECE] | \
                  law read CORPUS HELD THREADS SIZE... [-- NAME LISTS]... | \
                  law shelve CORPUS DIR THREADS SIZE... | \
                  law sweep DIR HELD THREADS SIZE... [-- NAME LISTS]... | \
                  law wrote CORPUS HELD THREADS SIZE... [-- NAME LISTS]..."
            .into()),
    };
    if let Err(e) = done {
        eprintln!("law: {e}");
        std::process::exit(1);
    }
}
