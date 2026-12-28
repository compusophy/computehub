//! A program two wrote is run, and where it is wrong only that is written anew.
//!
//! What a model writes reads well and may still do nothing, or stop at the first click: it
//! cannot run what it writes. The weak device can. Once a program is whole the device compiles
//! it, runs it as a person and a clock would ([`applang::smoke`]), and looks for what was named
//! and is never read ([`unread`]), and for what was asked to show and is never said
//! ([`unsaid`]): of the 1,698 right programs this project holds, 4 have any of the first and 29
//! any of the second.
//! What is wrong names a place, and all else is kept: the model is asked for the one statement
//! that is wrong, for the state or function that is missing, or for what comes after the end
//! ([`Mend::next_for`]), after a line of comment that says what is wanted. What it wrote is put in its
//! place, with and without what stood there, and kept if the program then comes farther
//! ([`Mend::wrote`]); if not, the model's next likeliest way to begin is asked for. Running costs
//! the device little and the model nothing, and a statement is a tenth of a program.
//!
//! Any number of models may be at one program at once ([`Mend::with`]). None
//! is told what another tries: each goes through its own likeliest ways, several devices with
//! the same model share them out, and the first that brings the program farther is what all go on
//! from. But the likeliest way of the first of them that is here, which wrote the program, is
//! waited for ([`Mend::wrote`]): what it would write is not lost to what another wrote sooner.

use applang::{Class, codes, highlight};

use crate::two::{FORM, LONG, SHORT};

/// The times a model is asked, and the times for one wrong; and what says it is not here.
pub const TRIES: u32 = 16;
const EACH: u32 = 4;
const GONE: u32 = u32::MAX;
/// The seeds a program is run with, the steps after which no other is tried, and those after
/// which it is mended no more: the device does nothing else while it runs one.
const SEEDS: u64 = 3;
const STEPS: u64 = 5_000_000;
const SPENT: u64 = 60_000_000;
/// The most bytes of a line, and of what was wrong with it, a comment says.
const LINE: usize = 120;
const WHY: usize = 160;

/// What is wrong with a program, as far as a device can see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// It does not compile (or stopped when it was run: `ran`), and where, and why.
    At { ran: bool, code: u16, at: usize, why: String },
    /// It shows nothing.
    Blank,
    /// These were named, and nothing reads them; these were asked for, and it never says them.
    Lacks { unread: Vec<String>, unsaid: Vec<String> },
}

/// How far the program `text` came: a greater one is better. First, that it has something to
/// show; then whether it parses, compiles, shows it, runs, and how little of it nothing reads.
type Came = (bool, u8, usize);

fn came(text: &str, wrong: &Option<Wrong>) -> Came {
    let first = |p: &Part| words(&text[p.from..p.to]).first().map_or("", |w| w.0);
    let shows =
        |p: &Part| p.deep == 0 && !matches!(first(p), "state" | "saved" | "fn" | "every" | "on");
    let (far, less) = match wrong {
        Some(Wrong::At { ran: false, code, .. }) => (u8::from(*code >= codes::DUP_STATE), 0),
        Some(Wrong::Blank) => (2, 0),
        Some(Wrong::At { .. }) => (3, 0),
        Some(Wrong::Lacks { unread, unsaid }) => (4, usize::MAX - unread.len() - unsaid.len()),
        None => (5, 0),
    };
    (parts(text).iter().any(shows), far, less)
}

/// What is wrong with the program `text`, if a device can see that anything is.
pub fn wrong(text: &str) -> Option<Wrong> {
    run(text, &mut 0)
}

/// [`wrong`], the steps it takes added to `spent`.
fn run(text: &str, spent: &mut u64) -> Option<Wrong> {
    let at = |ran, d: applang::Diag, why: String| {
        let at = d.span.map_or(text.len(), |s| s.start);
        Some(Wrong::At { ran, code: d.code.unwrap_or(0), at, why })
    };
    for seed in 1..=SEEDS {
        let program = match applang::compile(text) {
            Ok(program) => program,
            Err(d) => return at(false, d.clone(), d.message),
        };
        let ran = applang::smoke(program, seed);
        *spent += ran.spent;
        if let Some(fault) = ran.fault {
            if fault.diag.code == Some(codes::SHOWS_NOTHING) {
                return Some(Wrong::Blank);
            }
            let zero = fault.diag.span.filter(|_| fault.diag.code == Some(codes::DIV_BY_ZERO));
            let by = zero.and_then(|s| divisor(text, s.start, s.end));
            let why = by.map_or(fault.diag.message.clone(), |by| [by, " is zero"].concat());
            return at(true, fault.diag, why);
        }
        if ran.spent > STEPS {
            break;
        }
    }
    let all = |names: Vec<&str>| names.into_iter().map(str::to_string).collect::<Vec<_>>();
    // (A text longer than is mended is not looked through.)
    let looked = if text.len() > LONG { "" } else { text };
    let (unread, unsaid) = (all(unread(looked)), all(unsaid(looked)));
    (unread.len() + unsaid.len() > 0).then_some(Wrong::Lacks { unread, unsaid })
}

/// What the division that is bytes `from` to `to` of `text` divides by.
fn divisor(text: &str, from: usize, to: usize) -> Option<&str> {
    let (mut deep, mut by) = (0u32, None);
    for (word, at, _) in words(text).iter().filter(|w| (from..to).contains(&w.1)) {
        match *word {
            "(" | "[" => deep += 1,
            ")" | "]" => deep = deep.saturating_sub(1),
            "/" | "%" if deep == 0 => by = Some(at + 1),
            _ => {}
        }
    }
    let by = text.get(by?..to)?.trim();
    // (Said without the brackets it stands in, if they are one another's.)
    let within = by.strip_prefix('(').and_then(|b| b.strip_suffix(')')).filter(|b| {
        let mut open = 0i32;
        b.chars().all(|c| {
            open += i32::from(c == '(') - i32::from(c == ')');
            open >= 0
        })
    });
    Some(within.unwrap_or(by))
}

/// What a person is told of the program `text`, run.
pub fn says(wrong: Option<&Wrong>) -> String {
    match wrong {
        None => "It runs.".into(),
        Some(Wrong::Blank) => "It runs, and shows nothing.".into(),
        Some(Wrong::Lacks { unread, unsaid }) => {
            let mut out = String::from("It runs.");
            for (what, names) in [(" Nothing in it uses ", unread), (" It never says ", unsaid)] {
                if !names.is_empty() {
                    out.extend([what, &names.join(", "), "."]);
                }
            }
            out
        }
        Some(Wrong::At { ran: true, why, .. }) => ["It stops when it is run: ", why, "."].concat(),
        Some(Wrong::At { why, .. }) => ["It would not run: ", why, "."].concat(),
    }
}

/// A token of a program, not a comment: its text, where it begins, and what it is.
type Word<'a> = (&'a str, usize, Class);

fn words(text: &str) -> Vec<Word<'_>> {
    let read = highlight(text).into_iter().filter(|t| t.1 != Class::Comment);
    read.map(|(s, class)| (text.get(s.start..s.end).unwrap_or(""), s.start, class)).collect()
}

/// The states and functions `text` names that nothing in it reads: one that is only ever set is
/// not read, nor one that is only read where nothing goes.
pub fn unread(text: &str) -> Vec<&str> {
    let words = words(text);
    let word = |at: usize| words.get(at).map_or("", |w| w.0);
    let named = |at: usize| at > 0 && matches!(word(at - 1), "state" | "fn");
    let name = |at: &usize| words[*at].2 == Class::Name;
    let all: Vec<&str> =
        (0..words.len()).filter(name).filter(|at| named(*at)).map(|at| words[at].0).collect();
    let find = |name: &str| all.iter().position(|n| *n == name);
    // Where each is read: which it is, and the function it is read in, if in one.
    let fns: Vec<(Part, usize)> =
        parts(text).into_iter().filter_map(|p| Some((p, find(p.named?)?))).collect();
    let sets = |at: usize| matches!(word(at + 1), "=" | "+=" | "-=" | "*=" | "/=" | "%=");
    let reads = (0..words.len()).filter(name).filter(|at| !named(*at) && !sets(*at));
    let reads = reads.filter_map(|at| {
        let within = fns.iter().find(|(p, _)| (p.from..p.to).contains(&words[at].1));
        Some((find(words[at].0)?, within.map(|f| f.1)))
    });
    let reads: Vec<(usize, Option<usize>)> = reads.collect();
    // What is read outside any function, or in one that is, until there is no more of it.
    let mut read = vec![false; all.len()];
    loop {
        let more = |r: &&(usize, Option<usize>)| !read[r.0] && r.1.is_none_or(|f| read[f]);
        let Some((name, _)) = reads.iter().find(more) else { break };
        read[*name] = true;
    }
    // (A name said twice is read if it is anywhere.)
    let known = |name: &&str| find(name).is_some_and(|at| read[at]);
    all.iter().filter(|name| !known(name)).copied().collect()
}

/// The words that say what is to show, and those after which an example stands.
const SHOWS: [&str; 15] = [
    "label", "labels", "labelled", "labeled", "say", "says", "show", "shows", "shown", "showing",
    "called", "named", "reads", "button", "buttons",
];
const LIKE: [&str; 3] = ["like", "example", "such"];

/// What the comment `text` begins with asks to be shown, and nothing in `text` says: the words
/// with a capital, within a sentence, after a word that says what shows ("a label says Ready").
/// One all in capitals stands for something else (NAME), and one in brackets or after "like" is
/// an example.
pub fn unsaid(text: &str) -> Vec<&str> {
    let words = words(text);
    let asked = text.get(..words.first().map_or(text.len(), |w| w.1)).unwrap_or("");
    let said = words.iter().filter(|w| w.2 == Class::Str).map(|w| w.0.to_ascii_lowercase());
    let said = said.collect::<Vec<_>>().join(" ");
    let mut out: Vec<&str> = Vec::new();
    // Whether a word begins a sentence; whether what shows, or an example, was named before it in
    // its part of one; and the brackets open.
    let (mut begins, mut shows, mut like, mut open) = (true, false, false, 0u32);
    let mut rest = asked;
    while let Some(c) = rest.chars().next() {
        let long = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
        let (word, after) = rest.split_at(long.max(c.len_utf8()));
        rest = after;
        match c {
            '.' | '!' | '?' | ';' if rest.is_empty() || rest.starts_with(char::is_whitespace) => {
                (begins, shows, like, open) = (c != ';', false, false, 0);
            }
            // (A line may begin another sentence.)
            '\n' => begins = true,
            '(' => open += 1,
            ')' => open = open.saturating_sub(1),
            _ if long == 0 => {}
            _ => {
                let is = |all: &[&str]| all.iter().any(|w| w.eq_ignore_ascii_case(word));
                let name = c.is_ascii_uppercase() && word.bytes().any(|b| b.is_ascii_lowercase());
                let asks = name && !begins && shows && !like && open == 0;
                if asks && !said.contains(&word.to_ascii_lowercase()) && !out.contains(&word) {
                    out.push(word);
                }
                (begins, shows, like) = (false, shows || is(&SHOWS), like || is(&LIKE));
            }
        }
    }
    out
}

/// A statement of a program: where it begins and ends, the braces it is in, and the function it
/// declares, if it is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Part<'a> {
    from: usize,
    to: usize,
    deep: usize,
    named: Option<&'a str>,
}

/// The statements of `text`, in the order they end: each after those in it. In a piece of a
/// program, those that begin in it.
fn parts(text: &str) -> Vec<Part<'_>> {
    let words = words(text);
    // For each brace open, the word its statement under way begins with, and the brackets open.
    let mut open: Vec<(Option<usize>, u32)> = vec![(None, 0)];
    let mut out = Vec::new();
    for (i, (word, at, _)) in words.iter().enumerate() {
        if *word == "}" && open.len() > 1 {
            open.pop();
        }
        let deep = open.len() - 1;
        let Some((begun, round)) = open.last_mut() else { return out };
        let first = *begun.get_or_insert(i);
        let ends = *word == ";" || words.get(i + 1).is_none_or(|w| w.0 != "else");
        match *word {
            "(" | "[" => *round += 1,
            ")" | "]" => *round = round.saturating_sub(1),
            "{" => open.push((None, 0)),
            ";" | "}" if *round == 0 && ends => {
                let named = (words[first].0 == "fn").then(|| words.get(first + 1)).flatten();
                let (from, to) = (words[first].1, at + word.len());
                out.push(Part { from, to, deep, named: named.map(|w| w.0) });
                *begun = None;
            }
            _ => {}
        }
    }
    out
}

/// How much of `piece`, the bytes of a statement being written, that statement is, if it is
/// whole: none of it, where the piece closes what is around it. One that ends in a brace is
/// whole once what follows is not its `else`.
pub fn whole(piece: &str) -> Option<usize> {
    if words(piece).first().is_some_and(|w| w.0 == "}") {
        return Some(0);
    }
    let end = parts(piece).into_iter().find(|p| p.deep == 0)?.to;
    (piece[..end].ends_with(';') || !"else".starts_with(piece[end..].trim())).then_some(end)
}

/// The statement of `text` that `at` is in: the smallest that begins its line.
fn within(text: &str, at: usize) -> Option<Part<'_>> {
    let line = |p: &Part| text[..p.from].rsplit('\n').next().is_some_and(|l| l.trim().is_empty());
    parts(text).into_iter().find(|p| (p.from..p.to).contains(&at) && (p.deep == 0 || line(p)))
}

/// Where in `text`, at `begun` or after it, a function is first called that is `name` or calls it.
fn called(text: &str, name: &str, begun: usize) -> Option<usize> {
    let words = words(text);
    let fns: Vec<(Part, &str)> = parts(text).iter().filter_map(|p| Some((*p, p.named?))).collect();
    let mut names = vec![name];
    let calls = |names: &[&str], from: usize, to: usize| {
        // (A function's own name, where it is declared, is no call of it.)
        let call = |at: &usize| {
            let (is, next) = (words[*at], words.get(at + 1).map_or("", |w| w.0));
            let fn_ = *at > 0 && words[at - 1].0 == "fn";
            (from..to).contains(&is.1) && next == "(" && !fn_ && names.contains(&is.0)
        };
        (0..words.len()).find(call).map(|at| words[at].1)
    };
    loop {
        let more = fns
            .iter()
            .find(|(p, name)| !names.contains(name) && calls(&names, p.from, p.to).is_some());
        match more {
            Some((_, name)) => names.push(name),
            None => return calls(&names, begun, text.len()),
        }
    }
}

/// What a model is asked to write: what comes after `begin`; the one statement that begins at
/// byte `from` of it, or if there is none all that is to come; and which way to begin, 0 the
/// likeliest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub begin: String,
    pub from: Option<usize>,
    pub way: usize,
    /// The bytes of the program what is written goes in place of.
    place: (usize, usize),
    /// What stands between the program and what is written, and is part of it.
    head: String,
    /// The program it is for, by how often that had changed; and which of whose ways it is.
    turn: u32,
    kind: usize,
    nth: u32,
}

impl Ask {
    /// The way the runs of it are to be said: one statement is short.
    pub fn form(&self) -> u8 {
        if self.from.is_some() { SHORT } else { FORM }
    }
}

/// A program that comes farther than the one being mended, `to` the end of what it changed there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Better {
    far: Came,
    wrong: Option<Wrong>,
    text: String,
    to: usize,
    /// Which model wrote the piece.
    by: usize,
}

/// A program being mended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mend {
    text: String,
    /// How much of it is as a person began it, and is left so (but for a state it lacks).
    begun: usize,
    /// What is wrong with it now, the times each model was asked for that ([`GONE`]: it is not
    /// here any more), how many are at it, and how often the program has changed.
    wrong: Option<Wrong>,
    asked: Vec<u32>,
    out: u32,
    turn: u32,
    /// The ways of each model that were asked for and will not be written; the first
    /// model that is here, while its likeliest is being written; and the best that others wrote
    /// meanwhile.
    again: Vec<Vec<u32>>,
    first: Option<usize>,
    held: Option<Better>,
    /// What was wrong before, each with the line it was at: not to come back to.
    seen: Vec<String>,
    /// The steps its running took.
    spent: u64,
    /// The times a model was asked, and those that helped; and what was left out.
    pub tries: u32,
    pub helped: u32,
    pub left: u32,
    /// The model whose piece was put in last (a piece held back for the first model's may be put
    /// in when another's comes, so it need not be the one that came last).
    pub by: Option<usize>,
}

impl Mend {
    /// For the program `text`, whose first `begun` bytes are as they were begun, and one model.
    pub fn new(text: &str, begun: usize) -> Mend {
        Mend::with(1, text, begun)
    }

    /// For `kinds` models, each named by its number.
    pub fn with(kinds: usize, text: &str, begun: usize) -> Mend {
        let mut spent = 0;
        let wrong = run(text, &mut spent);
        let seen = vec![seen(text, &wrong)];
        let (asked, again) = (vec![0; kinds.max(1)], vec![Vec::new(); kinds.max(1)]);
        #[rustfmt::skip]
        let mend = Mend {
            text: text.into(), begun, wrong, asked, out: 0, turn: 0, again, first: None,
            held: None, seen, spent, tries: 0, helped: 0, left: 0, by: None,
        };
        mend
    }

    /// The program as it stands.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// What is wrong with it as it stands.
    pub fn wrong(&self) -> Option<&Wrong> {
        self.wrong.as_ref()
    }

    /// How many are at it: until none is, what cannot be mended is not known.
    pub fn out(&self) -> u32 {
        self.out
    }

    /// Whether `ask` is for the program as it stands.
    pub fn is_for(&self, ask: &Ask) -> bool {
        ask.turn == self.turn
    }

    /// What was asked for in `ask` will not be written: another device that has the model may.
    pub fn lost(&mut self, ask: &Ask) {
        if !self.is_for(ask) {
            return;
        }
        (self.out, self.tries) = (self.out - 1, self.tries - 1);
        if self.asked[ask.kind] != GONE {
            self.again[ask.kind].push(ask.nth);
        }
        self.settle(ask, None);
    }

    /// No device has model `kind` any more.
    pub fn gone(&mut self, kind: usize) {
        self.asked.iter_mut().skip(kind).take(1).for_each(|n| *n = GONE);
        self.again.iter_mut().skip(kind).take(1).for_each(Vec::clear);
    }

    /// The steps running it may take: each model has as many as one alone.
    fn most(&self) -> u64 {
        SPENT * self.asked.len() as u64
    }

    /// What model `kind` is to write next, if it can be of help: another way than any it was asked
    /// for, though that is being written still.
    pub fn next_for(&mut self, kind: usize) -> Option<Ask> {
        if self.text.len() > LONG || self.held.is_some() {
            return None;
        }
        // (Declared twice, one of them can go; else only what no way of writing it helped.)
        let twice = |w: &Option<Wrong>| match w {
            Some(Wrong::At { code: codes::DUP_STATE, why, .. }) => why.contains("declared twice"),
            _ => false,
        };
        while self.spent < self.most()
            && self.left < TRIES
            && self.out == 0
            && self.again.iter().all(Vec::is_empty)
            && (twice(&self.wrong) && self.asked.iter().all(|n| [0, GONE].contains(n))
                || self.asked.iter().all(|n| *n >= EACH))
            && self.without()
        {}
        let (wrong, asked) = (self.wrong.clone()?, *self.asked.get(kind)?);
        let most = TRIES * self.asked.len() as u32;
        let again = self.again[kind].iter().min().copied();
        if self.tries >= most || again.is_none() && asked >= EACH || self.spent >= self.most() {
            return None;
        }
        let nth = again.unwrap_or(asked) as usize;
        let ask = match &wrong {
            Wrong::Blank => self.after("What it shows:", "label", nth),
            // (After the program's end, and once: a model asked again and again uses a name in a
            // line that is of no use; and all that was written is not to be written anew for it,
            // for that may lose what works.)
            Wrong::Lacks { .. } if nth > 0 => return None,
            Wrong::Lacks { unread, unsaid } => {
                let list = |what: &str, names: &[String]| match names {
                    [] => String::new(),
                    names => [what, &names.join(", "), ". "].concat(),
                };
                let note =
                    [list("Not used yet: ", unread), list("Not shown yet: ", unsaid)].concat();
                self.after(note.trim_end(), "", 0)
            }
            Wrong::At { ran, code, at, why } => self.at(*ran, *code, *at, why, nth)?,
        };
        if ask.begin.len() > LONG {
            return None;
        }
        match again {
            Some(nth) => self.again[kind].retain(|n| *n != nth),
            None => self.asked[kind] += 1,
        }
        (self.tries, self.out) = (self.tries + 1, self.out + 1);
        if nth == 0 && self.asked.iter().position(|n| *n != GONE) == Some(kind) {
            self.first = Some(kind);
        }
        Some(Ask { turn: self.turn, kind, nth: nth as u32, ..ask })
    }

    /// For what comes after the program's end, and begins with `word`.
    fn after(&self, note: &str, word: &str, way: usize) -> Ask {
        // (Blanks a person typed are theirs too.)
        let end = self.text.trim_end().len().max(self.begun);
        let text = &self.text[..end];
        let gap = match (text.ends_with("\n\n"), text.ends_with('\n')) {
            (true, _) => "",
            (_, true) => "\n",
            _ => "\n\n",
        };
        let begin = [text, gap, "// ", note, "\n", word].concat();
        let (place, head) = ((end, self.text.len()), [gap, word].concat());
        Ask { begin, from: None, way, place, head, turn: 0, kind: 0, nth: 0 }
    }

    /// For the statement `at` is in, or for what is missing there.
    fn at(&self, ran: bool, code: u16, at: usize, why: &str, nth: usize) -> Option<Ask> {
        let text = &self.text;
        let at = at.min(text.len());
        let line = said(text.get(within(text, at)?.from..)?.lines().next()?, LINE);
        // A name that nothing declares: the first two times it is to be declared.
        let name = why.split('`').nth(1).filter(|_| code == codes::UNKNOWN_NAME);
        if let (Some(name), true) = (name, nth < 2) {
            let after = text.get(at..)?.trim_start_matches(name);
            // A function goes before what calls it, but after what was begun; the states come
            // first: after the last one, or before all else, in what was begun if it is there.
            let part = within_top(text, at)?;
            let (to, head) = match after.starts_with('(') {
                true if part.from < self.begun => (self.line_after(part.to).max(self.begun), "fn "),
                true => (part.from, "fn "),
                false => (self.states(), "state "),
            };
            let rest = match (head, after.starts_with("()")) {
                ("state ", _) => " =",
                (_, true) => "() ",
                _ => "(",
            };
            let head = [head, name, rest].concat();
            let (before, gap) = (text.get(..to)?, self.gap(to));
            let begin = [before, gap, "// Used below: ", &line, "\n", &head].concat();
            let (from, head) = (Some(begin.len() - head.len()), [gap, &head].concat());
            return Some(Ask {
                begin,
                from,
                way: nth,
                place: (to, to),
                head,
                turn: 0,
                kind: 0,
                nth: 0,
            });
        }
        let nth = nth - if name.is_some() { 2 } else { 0 };
        // A fault in what was begun comes of what was written: where that first calls it.
        let at = match at < self.begun {
            true => called(text, within_top(text, at)?.named?, self.begun)?,
            false => at,
        };
        let part = within(text, at).filter(|p| p.from >= self.begun)?;
        let start = text[..part.from].rfind('\n').map_or(0, |i| i + 1);
        let indent = text.get(start..part.from).filter(|s| s.trim().is_empty()).unwrap_or("");
        let why = said(why, WHY);
        let note = match code {
            codes::INDEX_OUT_OF_RANGE if ran => ["Only if there is one (", &why, "):"].concat(),
            codes::DIV_BY_ZERO if ran => {
                let by = why.strip_suffix(" is zero").unwrap_or("what it divides by");
                ["Only if ", by, " is not zero:"].concat()
            }
            _ => ["Not ", &line, " (", &why, "):"].concat(),
        };
        // The likeliest way with the comment, and then the others, without it and with it.
        let (noted, way) = [(true, 0), (false, 1), (true, 1), (false, 2)][nth.min(3)];
        let note = if noted { ["// ", &note, "\n", indent].concat() } else { String::new() };
        let begin = [text.get(..part.from)?, &note].concat();
        let from = Some(begin.len());
        let (place, head) = ((part.from, part.to), String::new());
        Some(Ask { begin, from, way, place, head, turn: 0, kind: 0, nth: 0 })
    }

    /// Where another state goes: after the line of the last one, or right after that where more
    /// follows on its line; before all else, where there is none.
    fn states(&self) -> usize {
        let top: Vec<Part> = parts(&self.text).into_iter().filter(|p| p.deep == 0).collect();
        let is = |p: &&Part| {
            let first = words(&self.text[p.from..p.to]).first().map_or("", |w| w.0);
            matches!(first, "state" | "saved")
        };
        let Some(last) = top.iter().rfind(is) else {
            return top.first().map_or(self.begun, |p| p.from);
        };
        let line = self.line_after(last.to);
        if words(&self.text[last.to..line]).is_empty() { line } else { last.to }
    }

    /// What ends the line before byte `at`, if it is not ended.
    fn gap(&self, at: usize) -> &'static str {
        let ended = self.text.get(..at).is_none_or(|t| t.is_empty() || t.ends_with('\n'));
        if ended { "" } else { "\n" }
    }

    /// The byte after the line `at` is in.
    fn line_after(&self, at: usize) -> usize {
        let rest = self.text.get(at..).unwrap_or("");
        at + rest.find('\n').map_or(rest.len(), |n| n + 1)
    }

    /// The model wrote `piece` for `ask`: it is put in its place, or not. (What was asked for
    /// before the program changed has no place any more; and nothing, where it knew no other way
    /// to begin, is no way to write what is wrong, but would take it out.) While the first model's
    /// likeliest way is being written, what others wrote that helps is held: that way is taken
    /// if it comes as far, and the best of the others at once if not.
    pub fn wrote(&mut self, ask: &Ask, piece: &str) {
        if !self.is_for(ask) {
            return;
        }
        self.out -= 1;
        let better = self.with_piece(ask, piece).map(|b| Better { by: ask.kind, ..b });
        self.settle(ask, better);
    }

    fn with_piece(&mut self, ask: &Ask, piece: &str) -> Option<Better> {
        if words(piece).is_empty() {
            return None;
        }
        let (from, to) = ask.place;
        let (before, was, after) = self.cut(from, to)?;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let indent = before.get(start..).filter(|s| s.trim().is_empty()).unwrap_or("");
        let gap = if from == to { "\n" } else { "" };
        let piece = if ask.from.is_some() { piece.trim_end() } else { piece };
        let mut ways = vec![[before, &ask.head, piece, gap, after].concat()];
        // (Where what stood there runs after it, it made that right; but nothing runs after it
        // where it goes away.)
        let goes = matches!(words(piece).first(), Some(("return" | "break" | "continue", ..)));
        if ask.from.is_some() && from < to && !goes {
            ways.insert(0, [before, piece, "\n", indent, was, after].concat());
        }
        self.better(ways, from, to)
    }

    /// What was asked for in `ask` came to `better`, or to nothing: the program is the best there
    /// is now, unless the first model's likeliest way may still be better.
    fn settle(&mut self, ask: &Ask, better: Option<Better>) {
        self.first = self.first.filter(|kind| (ask.kind, ask.nth) != (*kind, 0));
        let best = match (better, self.held.take()) {
            // (As far, the one that has just come is the first's.)
            (Some(b), Some(held)) => {
                let waits = self.first.is_some() && held.far == b.far;
                if held.far > b.far || waits { held } else { b }
            }
            (Some(b), None) => b,
            (None, Some(held)) => held,
            (None, None) => return,
        };
        if self.first.is_some() {
            self.held = Some(best);
        } else {
            self.helped += 1;
            self.put(best);
        }
    }

    fn cut(&self, from: usize, to: usize) -> Option<(&str, &str, &str)> {
        Some((self.text.get(..from)?, self.text.get(from..to)?, self.text.get(to..)?))
    }

    /// What the device can do by itself: a statement that is wrong is left out.
    fn without(&mut self) -> bool {
        let Some(Wrong::At { at, .. }) = self.wrong else { return false };
        let part = within(&self.text, at).filter(|p| p.from >= self.begun);
        let Some((from, to)) = part.map(|p| (p.from, p.to)) else { return false };
        let Some((before, _, after)) = self.cut(from, to) else { return false };
        let way = [before, after].concat();
        // (What a model said over and over is wrong as it was before, until all of it is gone.)
        self.seen.clear();
        let better = self.better(vec![way], from, to);
        let took = better.is_some();
        better.into_iter().for_each(|b| self.put(b));
        self.left += u32::from(took);
        took
    }

    /// The best of the programs `ways`, each another in place of bytes `from` to `to`, if it comes
    /// farther. One that does not compile is never better than one that does, nor one that does
    /// not parse than one that does, whatever it would show; and what is too long to be looked
    /// through is not known to be better.
    fn better(&mut self, ways: Vec<String>, from: usize, to: usize) -> Option<Better> {
        // (The first of the best; none is run after one that is right.)
        let mut best: Option<Better> = None;
        let was = came(&self.text, &self.wrong);
        for text in ways.into_iter().filter(|w| *w != self.text && w.len() <= LONG) {
            let wrong = run(&text, &mut self.spent);
            let (far, right) = (came(&text, &wrong), wrong.is_none());
            if far.1 >= was.1.min(2) && best.as_ref().is_none_or(|b| far > b.far) {
                best = Some(Better { far, wrong, text, to, by: 0 });
            }
            if right {
                break;
            }
        }
        let b = best?;
        // (As far as before is farther only where something else is wrong, elsewhere.)
        let end = b.text.len().saturating_sub(self.text.len() - to);
        let other = |w: &Wrong| matches!(w, Wrong::At { at, .. } if !(from..end).contains(at));
        let is = seen(&b.text, &b.wrong);
        let moved = b.wrong.as_ref().is_some_and(other) && !self.seen.contains(&is);
        (b.far > was || b.far == was && moved).then_some(b)
    }

    /// The program is `b` now: all that is asked for is for that one.
    fn put(&mut self, b: Better) {
        // (What was put into what was begun is as though it was begun.)
        if b.to < self.begun {
            self.begun = (self.begun + b.text.len()).saturating_sub(self.text.len());
        }
        self.seen.push(seen(&b.text, &b.wrong));
        (self.text, self.wrong, self.by) = (b.text, b.wrong, Some(b.by));
        self.asked.iter_mut().filter(|n| **n != GONE).for_each(|n| *n = 0);
        self.again.iter_mut().for_each(Vec::clear);
        (self.out, self.turn, self.first) = (0, self.turn + 1, None);
    }
}

/// What the one model is to write next, if it can be of help.
impl Iterator for Mend {
    type Item = Ask;

    fn next(&mut self) -> Option<Ask> {
        self.next_for(0)
    }
}

/// The part of the program `at` is in, not of any other.
fn within_top(text: &str, at: usize) -> Option<Part<'_>> {
    parts(text).into_iter().find(|p| p.deep == 0 && (p.from..p.to).contains(&at))
}

/// What was wrong, to be known again wherever it stands.
fn seen(text: &str, wrong: &Option<Wrong>) -> String {
    let Some(Wrong::At { at, why, .. }) = wrong else { return String::new() };
    let start = text.get(..*at).and_then(|t| t.rfind('\n')).map_or(0, |i| i + 1);
    [why, "\n", text.get(start..).and_then(|t| t.lines().next()).unwrap_or("").trim()].concat()
}

/// The first `most` bytes of `text` in one line, without the mark that ends a program's fence.
fn said(text: &str, most: usize) -> String {
    let one: String = text.chars().filter(|c| *c != '`' && !c.is_control()).collect();
    crate::two::first(&one, most).trim().to_string()
}

#[cfg(test)]
mod tests;
