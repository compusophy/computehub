//! `finish`: what a weak device adds when a strong model writes a program: the model alone, and
//! with a device beside it that finds it pages and holds what it writes to the language
//! ([`loom::two`], as the loom's window runs it).
//!
//! `finish HOST TASKS OUT ARM...`: for TASKS of the IQ suite's held-out tasks (the same ones every
//! time: in the order of their names' hashes, tiers up to `TIER`, 3 unless said), the model behind
//! the llama-server at HOST is given what was asked and the first half of a program that does it
//! (`BEGUN`: that share of it, 0.5 unless said), and writes the rest, its likeliest token each
//! time. The whole goes to `OUT/ARM.jsonl`, which `iq score` grades: does it compile, run clean,
//! pass the task's own check? A task already there is passed over. An arm is some of:
//!
//! - `m`: nothing (the model alone);
//! - `g`: the program is held to the language as it is written;
//! - `c`: that, and it is compiled once whole, and gone back on where a name or a type is wrong;
//! - `s`: the model is first shown the programs the device holds that are nearest what is begun
//!   ([`loom::pages`]): of the tasks trained on, no family held out, and none that shares more
//!   than a third of what the whole program holds;
//! - `r`: as many at random, to say what the choosing is worth;
//! - `x`: once whole, it is run and mended ([`loom::mend`]); as it was before is beside it, in
//!   `OUT/ARM-was.jsonl`.
//!
//! `finish HOST mend IN OUT` mends what such a file holds, and `finish right` says which of the
//! suite's own programs a device would call wrong. HOST may be several, all at one program at
//! once: `A,B` where B has another model, `A+B` where it has the same. The first writes.
//!
//! `finish HOST facts FILE NOTES...`: whether the model says what only the device's own texts, NOTES,
//! say. A line of FILE is how a sentence begins and, after ` | `, the fact that ends it; the model
//! goes on from the beginning, shown nothing, pages of NOTES chosen blindly, and those nearest.
//!
//! `finish HOST say BEGIN`: what the two write on from BEGIN, as it stands after each run, then
//! mended: to see what the window was seen to do.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::io::Write as _;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

use coder::json::{Json, quote};
use iq::Task;
use lab::model::{items, number, post};
use loom::mend::Mend;
use loom::pages::{cut, fit, nearest, shared};
use loom::two::{FEW, LISTED, Likely, Next, PAGES, RUN, Token, Two, prompt};

/// What the device does.
#[derive(Default)]
struct Arm {
    shown: bool,
    random: bool,
    held: bool,
    checked: bool,
    mended: bool,
}

/// What the model might have written at one place, what it wrote first.
fn listed(said: &Json) -> Result<Likely, String> {
    let one = |t: &Json| {
        let bytes: Result<Vec<u8>, String> =
            items(t.get("bytes")).iter().map(|b| number(Some(b))).collect();
        Ok((number::<f64>(t.get("logprob"))?, Token { id: number(t.get("id"))?, bytes: bytes? }))
    };
    let mut list: Vec<(f64, Token)> =
        items(said.get("top_logprobs")).iter().map(one).collect::<Result<_, String>>()?;
    let wrote: u32 = number(said.get("id"))?;
    list.sort_by(|a, b| (b.1.id == wrote).cmp(&(a.1.id == wrote)).then(b.0.total_cmp(&a.0)));
    Ok(list.into_iter().map(|t| t.1).collect())
}

/// The next run of tokens the model would write after `ids`.
fn ask(host: &str, ids: &[u32], run: usize) -> Result<Vec<Likely>, String> {
    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
    let body = format!(
        "{{\"id_slot\":{},\"prompt\":[{}],\"n_predict\":{run},\"n_probs\":{LISTED},\
         \"temperature\":-1,\"cache_prompt\":true,\
         \"response_fields\":[\"completion_probabilities\"]}}",
        std::env::var("SLOT").unwrap_or("-1".into()),
        ids.join(",")
    );
    let answer = post(host, "/completion", &body)?;
    items(answer.get("completion_probabilities")).iter().map(listed).collect()
}

fn tokens(host: &str, text: &str) -> Result<Vec<u32>, String> {
    let body =
        format!("{{\"content\":{},\"add_special\":true,\"parse_special\":false}}", quote(text));
    items(post(host, "/tokenize", &body)?.get("tokens")).iter().map(|t| number(Some(t))).collect()
}

/// What the programs cost: the requests, the tokens the model wrote, where they were cut and
/// gone back on.
#[derive(Clone, Copy, Default)]
struct Cost {
    requests: usize,
    tokens: usize,
    cuts: u32,
    backs: u32,
}

/// The first `share` of a program: whole lines, about that much of its bytes.
fn begun(program: &str, share: f64) -> &str {
    let ends = program.match_indices('\n').map(|(at, _)| at + 1);
    let want = (program.len() as f64 * share) as usize;
    let near = ends.min_by_key(|at| at.abs_diff(want)).filter(|_| share > 0.0);
    &program[..near.unwrap_or(0)]
}

/// The program the model writes on from `begin` after `pages`, with what the arm's device does.
fn write(
    host: &str,
    pages: &[&str],
    begin: &str,
    arm: &Arm,
    cost: &mut Cost,
) -> Result<String, String> {
    let host = host.split([',', '+']).next().unwrap_or(host);
    go(host, pages, begin, Two::new(begin, arm.held, arm.checked), RUN, cost, &|| false)
}

/// The text `two` comes to, the model asked for `most` tokens at a time, until it is to `stop`.
fn go(
    host: &str,
    pages: &[&str],
    begin: &str,
    mut two: Two,
    most: usize,
    cost: &mut Cost,
    stop: &dyn Fn() -> bool,
) -> Result<String, String> {
    let mut ids = tokens(host, &prompt(pages, begin))?;
    let start = ids.len();
    let says = std::env::args().nth(2).is_some_and(|w| w == "say");
    // (After a cut a short run, as a tab asks for.)
    let mut now = most;
    loop {
        let run = ask(host, &ids, now)?;
        cost.requests += 1;
        ids.extend(run.iter().filter_map(|l| Some(l.first()?.id)));
        match two.along(run) {
            Next::On => now = most,
            Next::Cut { kept, id } => {
                now = FEW.min(most);
                ids.truncate(start + kept);
                ids.push(id);
            }
            Next::Done => break,
        }
        if says {
            println!("{} {} {:?}", two.wrote, two.cuts, two.written());
        }
        if stop() {
            break;
        }
    }
    cost.tokens += two.wrote;
    cost.cuts += two.cuts;
    cost.backs += two.backs;
    Ok(two.text())
}

/// Whether `text` has `fact` in it, whole: 8 is not in 18, 81, 1.8 or 8,000.
fn says(text: &str, fact: &str) -> bool {
    let more = |mut chars: Box<dyn Iterator<Item = char> + '_>| match chars.next() {
        Some('.' | ',') => chars.next().is_some_and(|c| c.is_ascii_digit()),
        next => next.is_some_and(|c| c.is_ascii_alphanumeric()),
    };
    text.match_indices(fact).any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + fact.len()..]);
        !more(Box::new(before.chars().rev())) && !more(Box::new(after.chars()))
    })
}

/// `finish HOST facts FILE NOTES...`: see the top. The runs a fact is looked for in, and the bytes
/// of them.
const SOON: (usize, usize) = (2, 120);

fn facts(host: &str, file: &str, notes: &[String]) -> Result<(), String> {
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    let texts = notes.iter().map(|n| read(n)).collect::<Result<Vec<_>, _>>()?;
    let pages: Vec<&str> = texts.iter().flat_map(|t| cut(t)).collect();
    let facts = read(file)?;
    let facts: Vec<(&str, &str)> = facts.lines().filter_map(|l| l.split_once(" | ")).collect();
    let ways = ["nothing", "blindly", "nearest"];
    let (mut right, mut there) = ([0; 3], 0);
    for (begin, fact) in &facts {
        let mut said = String::new();
        for (i, way) in ways.iter().enumerate() {
            let mut order: Vec<usize> = match i {
                2 => nearest(begin.as_bytes(), pages.iter().map(|p| p.as_bytes()))
                    .into_iter()
                    .map(|x| x.0)
                    .collect(),
                _ => (0..pages.len()).collect(),
            };
            if i == 1 {
                order.sort_by_key(|i| iq::fnv(format!("{begin} {i}").as_bytes()));
            }
            let some = fit(order.iter().map(|i| pages[*i]).take_while(|_| i > 0), PAGES);
            let mut ids = tokens(host, &prompt(&some, begin))?;
            let mut two = Two::new(begin, false, false);
            for _ in 0..SOON.0 {
                let run = ask(host, &ids, RUN)?;
                ids.extend(run.iter().filter_map(|l| Some(l.first()?.id)));
                if two.along(run) != Next::On {
                    break;
                }
            }
            let text = two.text();
            let text = loom::two::first(&text[begin.len()..], SOON.1);
            let hit = says(text, fact);
            right[i] += usize::from(hit);
            there += usize::from(i == 2 && some.iter().any(|p| p.contains(fact)));
            said += &format!("\n  {} {way}: {:?}", if hit { "right" } else { "     " }, text);
        }
        println!("{begin} | {fact}{said}");
    }
    let n = facts.len();
    println!("{n} facts, {} pages; a page shown had the fact's words for {there}", pages.len());
    ways.iter().zip(right).for_each(|(w, r)| println!("{w}: {r}"));
    Ok(())
}

/// The program `text`, whose first `begun` bytes were given, mended by the device and the model
/// ([`loom::mend`]); what was asked and what came of it is printed under `id`.
fn mended(
    host: &str,
    pages: &[&str],
    (id, text, begun): (&str, &str, usize),
    cost: &mut Cost,
) -> Result<String, String> {
    let kinds: Vec<&str> = host.split(',').collect();
    let mut hosts: Vec<(usize, &str)> = Vec::new();
    for (kind, all) in kinds.iter().enumerate() {
        hosts.extend(all.split('+').map(|h| (kind, h)));
    }
    let mut mend = Mend::with(kinds.len(), text, begun);
    let first = mend.wrong().cloned();
    let (began, turn) = (Instant::now(), AtomicU32::new(0));
    std::thread::scope(|all| -> Result<(), String> {
        let (say, hear) = std::sync::mpsc::channel();
        let mut idle: Vec<usize> = (0..hosts.len()).collect();
        loop {
            idle.sort_unstable();
            let mut rest = Vec::new();
            for i in idle.drain(..) {
                let (kind, host) = hosts[i];
                let Some(on) = mend.next_for(kind) else {
                    rest.push(i);
                    continue;
                };
                let (say, turn, now) = (say.clone(), &turn, turn.load(Ordering::Relaxed));
                all.spawn(move || {
                    let most = if on.from.is_some() { FEW } else { RUN };
                    let (mut cost, one) = (Cost::default(), Instant::now());
                    let stop = || turn.load(Ordering::Relaxed) != now;
                    let two = Two::mending(&on);
                    let text = go(host, pages, &on.begin, two, most, &mut cost, &stop);
                    _ = say.send((i, on, text, cost, one.elapsed().as_secs_f64()));
                });
            }
            idle = rest;
            if idle.len() == hosts.len() {
                return Ok(());
            }
            let (i, on, text, one, took) = hear.recv().map_err(|e| e.to_string())?;
            idle.push(i);
            cost.tokens += one.tokens;
            cost.requests += one.requests;
            if !mend.is_for(&on) {
                continue;
            }
            let text = text?;
            let (helped, piece) = (mend.helped, text.get(on.begin.len()..).unwrap_or(""));
            mend.wrote(&on, piece);
            let better = mend.helped > helped;
            turn.fetch_add(u32::from(better), Ordering::Relaxed);
            let tail: Vec<&str> = on.begin.lines().rev().take(2).collect();
            println!(
                "  {id} by {i} way {}, {took:.1} s: {}\n    {}[{piece}] {}",
                on.way,
                tail.last().unwrap_or(&""),
                tail.first().unwrap_or(&""),
                match (better, mend.by) {
                    // (A piece held back may be put in when another comes: whose it is.)
                    (true, Some(by)) => format!("HELPED, model {by}'s piece: {:?}", mend.wrong()),
                    (true, None) => format!("HELPED: {:?}", mend.wrong()),
                    _ => "no".into(),
                }
            );
        }
    })?;
    println!(
        "== {id}: {first:?} -> {:?}, {} tries, {} helped, {:.0} s",
        mend.wrong(),
        mend.tries,
        mend.helped,
        began.elapsed().as_secs_f64()
    );
    Ok(mend.text().to_string())
}

/// The suite's tasks.
fn suite() -> Result<Vec<Task>, String> {
    let suite = std::fs::read_to_string(lab::root().join(iq::suite::SUITE));
    iq::suite::read_suite(&suite.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// What was asked, as a program begins with it.
fn asked(t: &Task) -> String {
    format!("// {}\n", t.ask.replace('\n', " "))
}

/// The programs of the tasks trained on nearest `begin`, none near `t`'s own.
fn near<'a>(suite: &'a [Task], t: &Task, begin: &str) -> Vec<&'a str> {
    let held = suite.iter().filter(|t| !iq::held(&t.family)).map(|t| t.reference.as_str());
    let held: Vec<&str> = held.collect();
    let near = nearest(begin.as_bytes(), held.iter().map(|p| p.as_bytes()));
    let twin = |p: &&str| 3.0 * shared(t.reference.as_bytes(), p.as_bytes()) > 1.0;
    fit(near.into_iter().map(|x| held[x.0]).filter(|p| !twin(p)), PAGES)
}

/// A line of what `iq score` reads.
fn row(id: &str, name: &str, program: &str) -> String {
    let reply = format!("```app\n{}\n```\n", program.trim_end());
    let (id, name, reply) = (quote(id), quote(name), quote(&reply));
    format!("{{\"task\":{id},\"model\":{name},\"reply\":{reply}}}\n")
}

/// `finish HOST mend IN OUT`: the programs of IN that `finish` wrote are mended.
fn mend(host: &str, from: &str, to: &str) -> Result<(), String> {
    let (suite, mut cost, mut out) = (suite()?, Cost::default(), String::new());
    for l in std::fs::read_to_string(from).map_err(|e| e.to_string())?.lines() {
        let line = Json::parse(l).ok_or("a line of IN")?;
        let text = |k: &str| Some(line.get(k)?.text()?.to_string());
        let (id, reply) = (text("task").unwrap_or_default(), text("reply").unwrap_or_default());
        let t = suite.iter().find(|t| t.id == id).ok_or("no such task")?;
        let ask = asked(t);
        let begin = [&ask, begun(&t.reference, 0.5)].concat();
        let body = reply.trim_start_matches("```app\n").trim_end_matches("```\n");
        let (text, pages) = ([&ask, body].concat(), near(&suite, t, &begin));
        let text = mended(host, &pages, (&id, &text, begin.len()), &mut cost)?;
        out += &row(&id, "mend", text.strip_prefix(&ask).unwrap_or(&text));
        std::fs::write(to, &out).map_err(|e| e.to_string())?;
    }
    println!("{} tokens, {} requests", cost.tokens, cost.requests);
    Ok(())
}

/// `finish right`: of the suite's own programs, what was asked set before each, those a device
/// would say are wrong, and how long it takes to say.
fn right() -> Result<(), String> {
    let (suite, began, mut most, mut said) = (suite()?, Instant::now(), 0.0f64, 0);
    for t in &suite {
        let one = Instant::now();
        let wrong = loom::mend::wrong(&[&asked(t), t.reference.as_str()].concat());
        most = most.max(one.elapsed().as_secs_f64());
        said += usize::from(wrong.is_some());
        wrong.iter().for_each(|w| println!("{}: {w:?}", t.id));
    }
    let each = began.elapsed().as_secs_f64() / suite.len() as f64;
    println!("{said} of {}; {:.1} ms each, {:.0} at most", suite.len(), each * 1e3, most * 1e3);
    Ok(())
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let [host, word, from, to] = &a[..] {
        if word == "mend" {
            return mend(host, from, to);
        }
    }
    if let [host, word, file, notes @ ..] = &a[..] {
        if word == "facts" {
            return facts(host, file, notes);
        }
    }
    if let [host, word, begin] = &a[..] {
        if word == "say" {
            // (The pages a tab has that was given nothing more.)
            let seed = std::fs::read_to_string("web/tape/seed.txt").map_err(|e| e.to_string())?;
            let held: Vec<&str> = seed.split("\n\u{c}\n").flat_map(loom::pages::cut).collect();
            let near = nearest(begin.as_bytes(), held.iter().map(|p| p.as_bytes()));
            let pages = fit(near.into_iter().map(|x| held[x.0]), PAGES);
            let (arm, mut cost) =
                (Arm { held: true, checked: true, ..Arm::default() }, Cost::default());
            let program = write(host, &pages, begin, &arm, &mut cost)?;
            println!("{program}\n== {} tokens, {} cuts", cost.tokens, cost.cuts);
            let program = mended(host, &pages, ("it", &program, begin.len()), &mut cost)?;
            println!("{program}\n== {} tokens", cost.tokens);
            return Ok(());
        }
    }
    if a == ["right"] {
        return right();
    }
    let [host, most, out, arms @ ..] = &a[..] else {
        return Err("usage: finish HOST TASKS OUT ARM...".into());
    };
    let env = |k: &str, or: &str| std::env::var(k).unwrap_or(or.into());
    let suite = suite()?;
    let tier: u8 = env("TIER", "3").parse().map_err(|_| "TIER is a number")?;
    let share: f64 = env("BEGUN", "0.5").parse().map_err(|_| "BEGUN is a share")?;
    let mut tasks: Vec<&Task> =
        suite.iter().filter(|t| iq::held(&t.family) && t.tier <= tier).collect();
    // (A program too long to be finished in the room there is, or too short to be cut.)
    tasks.retain(|t| (400..2400).contains(&t.reference.len()));
    tasks.sort_by_key(|t| iq::fnv(t.id.as_bytes()));
    // (`8+24`: the 24 after the first 8.)
    let (past, most) = most.split_once('+').unwrap_or(("0", most));
    let (past, most): (usize, usize) =
        past.parse().ok().zip(most.parse().ok()).ok_or("TASKS is a number")?;
    tasks.drain(..past.min(tasks.len()));
    tasks.truncate(most);
    let held: Vec<&str> =
        suite.iter().filter(|t| !iq::held(&t.family)).map(|t| t.reference.as_str()).collect();
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    for name in arms {
        let has = |k: char| name.contains(k);
        let arm = Arm {
            shown: has('s') || has('r'),
            random: has('r'),
            held: has('g') || has('c'),
            checked: has('c'),
            mended: has('x'),
        };
        let file = format!("{out}/{name}.jsonl");
        let had = std::fs::read_to_string(&file).unwrap_or_default();
        let done: BTreeSet<String> = had
            .lines()
            .filter_map(|l| Some(Json::parse(l)?.get("task")?.text()?.to_string()))
            .collect();
        let mut to = std::fs::OpenOptions::new().create(true).append(true).open(&file);
        let to = to.as_mut().map_err(|e| e.to_string())?;
        let (began, mut cost, mut made) = (Instant::now(), Cost::default(), 0);
        // (What was spent before anything was mended, and by the program before.)
        let (mut first, mut spent) = (Cost::default(), Cost::default());
        for t in tasks.iter().filter(|t| !done.contains(&t.id)) {
            let ask = asked(t);
            let begin = [&ask, begun(&t.reference, share)].concat();
            let pages = match (arm.shown, arm.random) {
                (true, true) => {
                    let mut order: Vec<usize> = (0..held.len()).collect();
                    order.sort_by_key(|i| iq::fnv(format!("{} {i}", t.id).as_bytes()));
                    let twin = |p: &&str| 3.0 * shared(t.reference.as_bytes(), p.as_bytes()) > 1.0;
                    fit(order.into_iter().map(|i| held[i]).filter(|p| !twin(p)), PAGES)
                }
                (true, false) => near(&suite, t, &begin),
                _ => Vec::new(),
            };
            let mut program = write(host, &pages, &begin, &arm, &mut cost)?;
            let say = |to: &mut std::fs::File, program: &str| {
                let line = row(&t.id, name, program.strip_prefix(&ask).unwrap_or(program));
                to.write_all(line.as_bytes()).map_err(|e| e.to_string())
            };
            if arm.mended {
                // (As it was before that, beside it: one run says what mending is worth.)
                let was = format!("{out}/{name}-was.jsonl");
                let was = std::fs::OpenOptions::new().create(true).append(true).open(was);
                say(&mut was.map_err(|e| e.to_string())?, &program)?;
                first.requests += cost.requests - spent.requests;
                first.tokens += cost.tokens - spent.tokens;
                program = mended(host, &pages, (&t.id, &program, begin.len()), &mut cost)?;
                spent = Cost { ..cost };
            }
            say(to, &program)?;
            made += 1;
        }
        println!(
            "{name}: {made} programs, {} tokens, {} requests, {} cuts, {} backs, {:.0} s",
            cost.tokens,
            cost.requests,
            cost.cuts,
            cost.backs,
            began.elapsed().as_secs_f64()
        );
        if arm.mended {
            println!("  of them {} tokens, {} requests unmended", first.tokens, first.requests);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::says;

    #[test]
    fn a_fact_is_said_whole_or_not() {
        for text in ["8", " 8.", "it is 8, or", "(8)", "K = 8 links"] {
            assert!(says(text, "8"), "{text}");
        }
        for text in ["18", "81", "1.8", "8,000", "8B", "eight", ""] {
            assert!(!says(text, "8"), "{text}");
        }
        assert!(says("a cell without a color is -1.", "-1") && says("about 1 GB of it", "1 GB"));
    }
}
