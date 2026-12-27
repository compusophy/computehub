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
//! - `r`: as many at random, to say what the choosing is worth.
//!
//! `finish HOST facts FILE NOTES...`: whether the model says what only the device's own texts, NOTES,
//! say. A line of FILE is how a sentence begins and, after ` | `, the fact that ends it; the model
//! goes on from the beginning, shown nothing, pages of NOTES chosen blindly, and those nearest.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::io::Write as _;
use std::time::Instant;

use coder::json::{Json, quote};
use iq::Task;
use lab::model::{items, number, post};
use loom::pages::{cut, fit, nearest, shared};
use loom::two::{LISTED, Likely, Next, PAGES, RUN, Token, Two, prompt};

/// What the device does.
struct Arm {
    shown: bool,
    random: bool,
    held: bool,
    checked: bool,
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
fn ask(host: &str, ids: &[u32]) -> Result<Vec<Likely>, String> {
    let ids: Vec<String> = ids.iter().map(u32::to_string).collect();
    let body = format!(
        "{{\"id_slot\":{},\"prompt\":[{}],\"n_predict\":{RUN},\"n_probs\":{LISTED},\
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
#[derive(Default)]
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
    let mut ids = tokens(host, &prompt(pages, begin))?;
    let start = ids.len();
    let mut two = Two::new(begin, arm.held, arm.checked);
    loop {
        let run = ask(host, &ids)?;
        cost.requests += 1;
        ids.extend(run.iter().filter_map(|l| Some(l.first()?.id)));
        match two.along(run) {
            Next::On => {}
            Next::Cut { kept, id } => {
                ids.truncate(start + kept);
                ids.push(id);
            }
            Next::Done => break,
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
                let run = ask(host, &ids)?;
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

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if let [host, word, file, notes @ ..] = &a[..] {
        if word == "facts" {
            return facts(host, file, notes);
        }
    }
    let [host, most, out, arms @ ..] = &a[..] else {
        return Err("usage: finish HOST TASKS OUT ARM...".into());
    };
    let env = |k: &str, or: &str| std::env::var(k).unwrap_or(or.into());
    let suite = std::fs::read_to_string(lab::root().join(iq::suite::SUITE));
    let suite = iq::suite::read_suite(&suite.map_err(|e| e.to_string())?);
    let suite = suite.map_err(|e| e.to_string())?;
    let tier: u8 = env("TIER", "3").parse().map_err(|_| "TIER is a number")?;
    let share: f64 = env("BEGUN", "0.5").parse().map_err(|_| "BEGUN is a share")?;
    let mut asked: Vec<&Task> =
        suite.iter().filter(|t| iq::held(&t.family) && t.tier <= tier).collect();
    // (A program too long to be finished in the room there is, or too short to be cut.)
    asked.retain(|t| (400..2400).contains(&t.reference.len()));
    asked.sort_by_key(|t| iq::fnv(t.id.as_bytes()));
    asked.truncate(most.parse().map_err(|_| "TASKS is a number")?);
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
        for t in asked.iter().filter(|t| !done.contains(&t.id)) {
            let ask = format!("// {}\n", t.ask.replace('\n', " "));
            let begin = [&ask, begun(&t.reference, share)].concat();
            let mut order: Vec<usize> = match arm.random {
                true => (0..held.len()).collect(),
                false => {
                    let near = nearest(begin.as_bytes(), held.iter().map(|p| p.as_bytes()));
                    near.into_iter().map(|x| x.0).collect()
                }
            };
            if arm.random {
                order.sort_by_key(|i| iq::fnv(format!("{} {i}", t.id).as_bytes()));
            }
            let twin = |p: &&str| 3.0 * shared(t.reference.as_bytes(), p.as_bytes()) > 1.0;
            let some = order.into_iter().map(|i| held[i]).take_while(|_| arm.shown);
            let pages = fit(some.filter(|p| !twin(p)), PAGES);
            let program = write(host, &pages, &begin, &arm, &mut cost)?;
            let program = program.strip_prefix(&ask).unwrap_or(&program);
            let reply = format!("```app\n{}\n```\n", program.trim_end());
            let line = format!(
                "{{\"task\":{},\"model\":{},\"reply\":{}}}\n",
                quote(&t.id),
                quote(name),
                quote(&reply)
            );
            to.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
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
