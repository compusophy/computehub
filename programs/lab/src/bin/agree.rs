//! `agree`: whether a device that runs no model can tell which of several models' programs is right,
//! by running them all and seeing which do the same.
//!
//! `agree ANSWERS...`: each file holds a model's answers to the IQ suite's tasks (`iq score` reads
//! the same). For every task the first of them answers, the program of every answer is run as a
//! person would run it (each button once and three times, each two buttons, numbers typed, keys,
//! squares tapped, time let pass; each from a fresh start: [`does`]), and two programs are as near
//! as what they then say is the same ([`near`]). A line is printed for each program: its task, its
//! file, how the task's own check grades it, whether a device sees anything wrong with it
//! ([`loom::mend::wrong`]), and how near it is to each of the others. No rule for choosing is here:
//! what the lines are worth is worked out from them.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use applang::{App, Event, Limits, Node};

/// The most buttons, keys and squares tried.
const BUTTONS: usize = 6;
const KEYS: usize = 8;
const SEED: u64 = 1;

/// What a person does to a program: clicks the button that says this, types this in every input,
/// presses a key, taps a square, lets so many seconds pass.
#[derive(Clone, Debug)]
enum Do {
    Click(String),
    Type(&'static str),
    Key(String),
    Tap(usize),
    Wait(u32),
}

/// What a program says after what was done, by what was done.
type Does = BTreeMap<String, BTreeSet<String>>;

fn walk<'a>(nodes: &'a [Node], f: &mut impl FnMut(&'a Node)) {
    for n in nodes {
        f(n);
        if let Node::Row { children } | Node::Col { children } = n {
            walk(children, f);
        }
    }
}

/// `text` in small letters, without what is no letter or number.
fn plain(text: &str) -> String {
    let read = |c: char| if c.is_alphanumeric() || c == '-' { c } else { ' ' };
    let text: String = text.to_lowercase().chars().map(read).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The words a screen says: those of its labels and buttons, what is typed, and what each square
/// or shape of text holds.
fn says(nodes: &[Node]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut add = |text: &str| out.extend(plain(text).split(' ').map(str::to_string));
    walk(nodes, &mut |n| match n {
        Node::Label { text } | Node::Button { text, .. } => add(text),
        Node::Input { value, .. } => add(value),
        Node::Grid { cells, texts, .. } => {
            for (i, c) in cells.iter().enumerate().filter(|c| *c.1 > 0) {
                add(&format!("s{i}c{c}"));
            }
            texts.iter().enumerate().for_each(|(i, t)| add(&format!("s{i}t{t}")));
        }
        Node::Canvas { draws, .. } => draws.iter().filter(|d| !d.text.is_empty()).for_each(|d| {
            if d.shape == applang::Shape::Text {
                add(&d.text);
            }
        }),
        _ => {}
    });
    out.remove("");
    out
}

/// What the program shows once `all` of it is done, from a fresh start; nothing if any of it cannot
/// be done, or it stops.
fn after(src: &str, all: &[Do]) -> Option<BTreeSet<String>> {
    let mut app = App::new(applang::compile(src).ok()?, Limits::default(), SEED);
    let mut now = app.render().ok()?;
    for one in all {
        let mut events = Vec::new();
        walk(&now, &mut |n| match (one, n) {
            (Do::Click(want), Node::Button { text, id }) if events.is_empty() => {
                if plain(text) == *want {
                    events.push(Event::Click { id: *id });
                }
            }
            (Do::Type(text), Node::Input { state, .. }) => {
                events.push(Event::Input { state: state.clone(), text: text.to_string() });
            }
            (Do::Tap(at), Node::Grid { id: Some(id), cells, .. })
                if events.is_empty() && *at < cells.len() =>
            {
                events.push(Event::Tap { id: *id, cell: *at as u32 });
            }
            _ => {}
        });
        match one {
            Do::Key(name) => events.push(Event::Key { name: name.clone() }),
            Do::Wait(n) => events.extend((0..*n * 2).map(|_| Event::Tick { ms: 500 })),
            _ => {}
        }
        if events.is_empty() {
            return None;
        }
        for e in &events {
            app.handle(e).ok()?;
            now = app.render().ok()?;
        }
    }
    Some(says(&now))
}

/// What the program `src` does.
fn does(src: &str) -> Does {
    let mut out = Does::new();
    let Ok(program) = applang::compile(src) else { return out };
    let keys: Vec<String> = program.keys().iter().map(|k| k.key.clone()).take(KEYS).collect();
    let mut app = App::new(program, Limits::default(), SEED);
    let Ok(first) = app.render() else { return out };
    let (mut buttons, mut typed, mut board) = (Vec::new(), false, 0);
    walk(&first, &mut |n| match n {
        Node::Button { text, .. } => buttons.push(plain(text)),
        Node::Input { .. } => typed = true,
        Node::Grid { id: Some(_), cells, .. } => board = board.max(cells.len()),
        _ => {}
    });
    let mut seen = BTreeSet::new();
    buttons.retain(|b| seen.insert(b.clone()));
    buttons.truncate(BUTTONS);
    let click = |b: &String| Do::Click(b.clone());
    let mut ways: Vec<Vec<Do>> = vec![vec![], vec![Do::Wait(1)], vec![Do::Wait(5)]];
    for b in &buttons {
        ways.push(vec![click(b)]);
        ways.push(vec![click(b), click(b), click(b)]);
        ways.push(vec![click(b), Do::Wait(3)]);
        ways.extend(buttons.iter().filter(|c| *c != b).map(|c| vec![click(b), click(c)]));
        if typed {
            ways.extend(["12", "3", "cat"].map(|t| vec![Do::Type(t), click(b)]));
            ways.push(vec![Do::Type("12"), click(b), Do::Type("5"), click(b)]);
        }
    }
    if typed {
        ways.extend(["12", "3", "cat"].map(|t| vec![Do::Type(t)]));
    }
    for k in &keys {
        ways.push(vec![Do::Key(k.clone())]);
        ways.push(vec![Do::Key(k.clone()), Do::Key(k.clone())]);
    }
    if board > 0 {
        let some = [0, 1, board / 2, board - 1];
        ways.extend(some.map(|at| vec![Do::Tap(at)]));
        ways.extend(some.map(|at| vec![Do::Tap(at), Do::Tap((at + 1) % board)]));
    }
    for way in ways {
        out.insert(format!("{way:?}"), after(src, &way).unwrap_or_default());
    }
    out
}

/// How much two sets share, of all there is in either.
fn share(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    let all = a.union(b).count();
    if all == 0 { 1.0 } else { a.intersection(b).count() as f64 / all as f64 }
}

/// How near two programs are, 0 to 1: over all that was done to either, how much of what they then
/// say is the same, and of what they say that they did not at first; nothing where it was done to
/// one alone.
fn near(a: &Does, b: &Does) -> f64 {
    let first = format!("{:?}", Vec::<Do>::new());
    let new = |d: &Does, k: &String| match (d.get(k), d.get(&first)) {
        (Some(s), Some(f)) => s.difference(f).cloned().collect(),
        _ => BTreeSet::new(),
    };
    let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    let one = |k: &&String| match (a.get(*k), b.get(*k)) {
        (Some(x), Some(y)) if **k == first => share(x, y),
        (Some(x), Some(y)) => (share(x, y) + share(&new(a, k), &new(b, k))) / 2.0,
        _ => 0.0,
    };
    keys.iter().map(one).sum::<f64>() / keys.len().max(1) as f64
}

fn main() -> Result<(), String> {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    let suite = read(&lab::root().join(iq::suite::SUITE).to_string_lossy())?;
    let suite = iq::suite::read_suite(&suite).map_err(|e| e.to_string())?;
    let mut answers = Vec::new();
    for f in &files {
        answers.push(iq::suite::read_answers(&read(f)?).map_err(|e| e.to_string())?);
    }
    let tasks: BTreeSet<&str> =
        answers.first().into_iter().flatten().map(|a| a.task.as_str()).collect();
    for task in suite.iter().filter(|t| tasks.contains(t.id.as_str())) {
        let mut all = Vec::new();
        for (file, some) in answers.iter().enumerate() {
            for a in some.iter().filter(|a| a.task == task.id) {
                let src = coder::edits::program(&a.reply).map_or("", |p| p.0);
                all.push((file, src, does(src)));
            }
        }
        for (i, (file, src, mine)) in all.iter().enumerate() {
            let grade = match src.is_empty() {
                true => "reply",
                false => iq::grade(task, src).stage.name(),
            };
            let wrong = match loom::mend::wrong(src) {
                None => "right",
                Some(loom::mend::Wrong::At { ran: false, .. }) => "compile",
                Some(loom::mend::Wrong::At { .. }) => "stops",
                Some(loom::mend::Wrong::Blank) => "blank",
                Some(loom::mend::Wrong::Lacks { .. }) => "unread",
            };
            let to = |other: &(usize, &str, Does)| format!("{:.3}", near(mine, &other.2));
            let row: Vec<String> = all.iter().map(to).collect();
            println!("{} {i} {file} {grade} {wrong} {} {}", task.id, task.tier, row.join(","));
        }
    }
    Ok(())
}
