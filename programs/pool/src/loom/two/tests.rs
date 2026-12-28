//! A device with only a node and one of its person's that shares a model write a text: what
//! crosses between them, against a stand-in for the model's server.

use coder::json::Json;
use loom::two::{FEW, LISTED, RUN, SHORT};

use super::*;
use crate::loom::BREAK;
use crate::pool::Info;

const SHARED: &str = "http://localhost:8080";
const BEGIN: &str = "// Goats: count them.\nstate goats = 0;";
/// A page every device has, one only the weak device has, and one that is near nothing.
const SEEDS: [&str; 2] = [
    "// Goats of the farm\nstate goats = 0;\nbutton \"One\" { goats += 1; }\n",
    "zzzz qqqq xxxx zzzz qqqq xxxx zzzz qqqq xxxx zzzz qqqq xxxx",
];
const OWN: &str = "// Goats: my own count them\nstate goats = 7;\nlabel goats;\n";
/// What the stand-in writes: a word a token, what else it might have after a `|`. Shown a page
/// it knows the name; shown none, it does not.
const KNOWS: [&str; 9] =
    ["\n", "button", " \"One\"", " =>| {", " goats", " += 1;", " }", "\n", "```"];
const GUESSES: [&str; 9] =
    ["\n", "button", " \"One\"", " {", " sheep| goats", " += 1;", " }", "\n", "```"];
/// What it writes when it is told that nothing uses the goats it counts.
const MENDS: [&str; 5] = ["label", " goats", ";", "\n", "```"];
/// What it writes of a herd: its first, which is not there; and told so, what asks first.
const HERD: [&str; 7] = ["\n", "label \"\" +", " herd[", "0", "];", "\n", "```"];
const GUARDS: [&str; 7] =
    ["if len(herd)", " > 0 {", " label \"\" +", " herd[0];", " }", "\n", "```"];

/// The devices, each a pool; what each one's server was asked and is yet to answer (when, its
/// number, what); and what they said to each other. Device `i`'s link to device `j` is `j + 1`.
struct World {
    pools: Vec<Pool>,
    asked: Vec<Vec<(u64, String, String)>>,
    waits: Vec<Vec<(u64, u32, String)>>,
    said: Vec<(usize, usize, Msg)>,
    now: u64,
    /// The ms a request takes; what the server answers instead, its status before it; the most
    /// tokens it writes at a time; and the kinds of message that are lost on the way.
    takes: u64,
    broken: Option<(u32, &'static str)>,
    /// (Of one device alone: its server takes that long.)
    slow: Option<(usize, u64)>,
    run: usize,
    lost: fn(&Msg) -> bool,
}

/// `n` devices, each linked to the first; the second shares a model, and `public` are strangers'.
fn world(n: usize, public: &[usize]) -> World {
    let info =
        |i: usize| Info { id: format!("id{i}"), name: format!("Device {i}"), ..Info::default() };
    let mut pools: Vec<Pool> = (0..n).map(|i| Pool::new(info(i))).collect();
    for (i, pool) in pools.iter_mut().enumerate() {
        pool.loom.cores = Some(0);
        pool.loom.seeded(Some(&SEEDS.join(BREAK)));
        if i == 1 {
            shares(pool);
        }
        for other in if i == 0 { 1..n } else { 0..1 } {
            pool.linked(other as u32 + 1, true, 1000);
            let stranger = public.contains(&other) || public.contains(&i);
            pool.peers.last_mut().unwrap().public = stranger;
        }
    }
    let (asked, waits) = (vec![Vec::new(); n], vec![Vec::new(); n]);
    let (said, now, takes, broken) = (Vec::new(), 1000, 40, None);
    let (slow, run) = (None, RUN);
    let mut w = World { pools, asked, waits, said, now, takes, broken, slow, run, lost: |_| false };
    w.settle();
    w
}

fn shares(pool: &mut Pool) {
    (pool.shared.url, pool.shared.model) = (SHARED.into(), "a model".into());
    (pool.me.model, pool.me.tok) = ("a model".into(), 400);
}

/// What it writes of a text about letters: a goat takes three tokens, the last of them the one
/// before it again, a thumb two, and one may follow another of its kind.
const LETTERS: [&str; 10] = [
    " baa",
    " \u{1f410}",
    " \u{1f410}",
    "\u{1f410}",
    " \u{1f44d}",
    " \u{1f44d}",
    " eat",
    " \u{2603}",
    ".",
    "",
];

/// The tokens of `word`, the `k`th of what the stand-in writes, each its id and its bytes.
fn tokens(k: usize, word: &str) -> Vec<(usize, Vec<u8>)> {
    let (id, b) = (1000 + k * 10, word.as_bytes());
    match b {
        [first @ .., x] if word.ends_with('\u{1f44d}') => {
            vec![(id + 7, first.to_vec()), (id + 8, vec![*x])]
        }
        [first @ .., x, y] if !word.is_ascii() => {
            let last = id + 8 + usize::from(x != y);
            vec![(id + 7, first.to_vec()), (id + 8, vec![*x]), (last, vec![*y])]
        }
        _ => vec![(id, b.to_vec())],
    }
}

/// What llama-server answers. A text's tokens are its bytes; what it writes are the words above.
/// Of a letter's tokens it says the last alone, with the bytes of all.
fn serves(url: &str, body: &str, most: usize) -> String {
    let body = Json::parse(body).expect("a request is JSON");
    if url == [SHARED, "/tokenize"].concat() {
        let text = body.get("content").and_then(Json::text).unwrap();
        let one = |b: u8| format!("{{\"id\":{b},\"piece\":[{b}]}}");
        let tokens: Vec<String> = text.bytes().map(one).collect();
        return format!("{{\"tokens\":[{}]}}", tokens.join(","));
    }
    assert_eq!(url, [SHARED, "/completion"].concat());
    let count = |k: &str| body.get(k).and_then(Json::text).unwrap().parse::<usize>().unwrap();
    assert!([RUN, FEW].contains(&count("n_predict")) && count("n_probs") == LISTED);
    assert_eq!(count("speculative.n_max"), 0);
    let Some(Json::Arr(prompt)) = body.get("prompt") else { panic!("no prompt") };
    let ids: Vec<usize> = prompt.iter().map(|n| n.text().unwrap().parse().unwrap()).collect();
    let given: Vec<u8> = ids.iter().filter(|i| **i < 256).map(|i| *i as u8).collect();
    let text = String::from_utf8(given.clone()).expect("the text it was given");
    let words: &[&str] = match (text.contains("goats += 1;"), text.contains("Letters")) {
        (_, true) => &LETTERS,
        _ if text.contains("Dull") => &HERD,
        _ if text.ends_with("0 items):\n") => &GUARDS,
        _ if text.contains("Herd") => &HERD,
        _ if text.ends_with("// Not used yet: goats.\n") => &MENDS,
        (true, _) => &KNOWS,
        _ => &GUESSES,
    };
    // Every token it would write: its place among the words, the likeliest there, and, where a
    // word is whole with it, what it says of it.
    let list = |b: &[u8]| b.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    let mut all: Vec<(usize, Option<String>)> = Vec::new();
    for w in words {
        // (A word said twice is the same tokens twice.)
        let k = words.iter().position(|x| x == w).unwrap();
        let mut others = w.split('|');
        let word = others.next().unwrap();
        let mut some = tokens(k, word);
        let (id, last) = some.pop().unwrap();
        all.extend(some.into_iter().map(|t| (t.0, None)));
        let others = others.enumerate().map(|(i, w)| (1001 + k * 10 + i, w.as_bytes().to_vec()));
        let one = |(i, (id, b)): (usize, (usize, Vec<u8>))| {
            format!("{{\"id\":{id},\"bytes\":[{}],\"logprob\":-{i}.5}}", list(&b))
        };
        let some: Vec<String> =
            std::iter::once((id, last)).chain(others).enumerate().map(one).collect();
        let whole = list(word.as_bytes());
        let said = some.join(",");
        let said = format!("{{\"id\":{id},\"bytes\":[{whole}],\"top_logprobs\":[{said}]}}");
        all.push((id, Some(said)));
    }
    if text.contains("Broken") {
        // It ends inside the first goat: the last token of that is the text's end instead.
        all.truncate(3);
        all.push((1019, None));
    }
    // What it was given to go on from is what it wrote, or another choice there.
    let wrote = &ids[given.len()..];
    for (id, (was, _)) in wrote.iter().zip(&all) {
        assert!(id == was || id / 10 == was / 10 && id % 10 < 7, "{wrote:?}");
    }
    let run = &all[wrote.len().min(all.len())..];
    let run = &run[..run.len().min(most)];
    let said: Vec<&str> = run.iter().filter_map(|t| t.1.as_deref()).collect();
    let ids: Vec<String> = run.iter().map(|t| t.0.to_string()).collect();
    format!("{{\"completion_probabilities\":[{}],\"tokens\":[{}]}}", said.join(","), ids.join(","))
}

impl World {
    /// Everything said reaches its device, and requests wait on the server.
    fn settle(&mut self) {
        loop {
            let mut sent = Vec::new();
            for (i, p) in self.pools.iter_mut().enumerate() {
                for a in std::mem::take(&mut p.out) {
                    match a {
                        Act::Send(link, m) => sent.push((i, link as usize - 1, m)),
                        Act::Gather { url, body, ask } => {
                            self.asked[i].push((self.now, url.clone(), body.clone()));
                            let says = serves(&url, &body, self.run);
                            let slow = self.slow.filter(|s| s.0 == i).map(|s| s.1);
                            let at = self.now + slow.unwrap_or(self.takes);
                            self.waits[i].push((at, ask, says));
                        }
                        _ => {}
                    }
                }
            }
            if sent.is_empty() && self.pools.iter().all(|p| p.out.is_empty()) {
                return;
            }
            for (from, to, m) in sent.into_iter().filter(|s| !(self.lost)(&s.2)) {
                let heard = Msg::decode(&m.encode()).expect("what is sent decodes");
                self.pools[to].heard(from as u32 + 1, heard, self.now);
                self.said.push((from, to, m));
            }
        }
    }

    /// `ms` pass, ten at a time.
    fn pass(&mut self, ms: u64) {
        for _ in 0..ms / 10 {
            self.now += 10;
            for i in 0..self.pools.len() {
                let (came, waits): (Vec<_>, Vec<_>) =
                    std::mem::take(&mut self.waits[i]).into_iter().partition(|w| w.0 <= self.now);
                self.waits[i] = waits;
                assert!(came.len() + self.waits[i].len() <= 1, "one request at a time");
                for (_, ask, body) in &came {
                    let (status, body) = self.broken.unwrap_or((200, body));
                    self.pools[i].gathered(*ask, status, body, self.now);
                }
                self.pools[i].tick(self.now);
            }
            self.settle();
        }
    }

    fn write(&mut self, i: usize, begin: &str) {
        assert!(self.pools[i].loom(7, &["together ", begin].concat(), self.now));
        self.settle();
    }

    fn shown(&self, i: usize) -> &pool::Two {
        &self.pools[i].loom.duet.shown
    }

    /// What each text begun on device `i` was to go on from.
    fn sent(&self, i: usize) -> Vec<String> {
        let on = |s: &(usize, usize, Msg)| match &s.2 {
            Msg::On { text, .. } if s.0 == i && !text.is_empty() => {
                Some(String::from_utf8(text.clone()).unwrap())
            }
            _ => None,
        };
        self.said.iter().filter_map(on).collect()
    }

    /// Whether device `i` was sent a text to go on from.
    fn told(&self, i: usize) -> bool {
        let on = |m: &Msg| matches!(m, Msg::On { text, .. } if !text.is_empty());
        self.said.iter().any(|s| s.1 == i && on(&s.2))
    }

    /// Nothing is held or asked on device `i` for anyone.
    fn at_rest(&self, i: usize) -> bool {
        self.pools[i].shared.runs == crate::model::run::Runs::default()
            || self.pools[i].runs_due().is_none()
    }
}

/// The text `BEGIN` goes on to where the name is right; and that, mended: they are shown.
fn right() -> String {
    [BEGIN, "\nbutton \"One\" { goats += 1; }\n"].concat()
}

fn mended() -> String {
    [&right(), "\nlabel goats;\n"].concat()
}

/// The two write a program that the model alone gets wrong: it is shown the page every device
/// has, cut where the language has no place for a word, and compiled; then the model writes with
/// nothing shown and nothing held. Whatever a run holds, and whether the model is here or on
/// another device.
#[test]
fn the_two_write_beside_the_model_alone() {
    for (run, here) in [(1, false), (3, false), (RUN, false), (RUN, true)] {
        let mut w = world(2, &[]);
        w.run = run;
        let by = if here { "a model on this device" } else { "a model on Device 1" };
        if here {
            shares(&mut w.pools[0]);
            w.pools[0].shared.tok = 900;
        }
        w.write(0, BEGIN);
        assert!(w.shown(0).busy);
        w.pass(8000);
        let shown = w.shown(0);
        assert_eq!((shown.by.as_str(), shown.why.as_str(), shown.busy), (by, "", false));
        assert_eq!(shown.pages, ["Goats of the farm"]);
        // (It ran, but nothing in it read what it counts: the model wrote what does.)
        assert_eq!((shown.both.text.clone(), shown.both.done), (mended(), true));
        assert_eq!((shown.both.mends, shown.both.ran.as_str()), (1, "It runs."));
        assert_eq!((shown.both.cuts, shown.both.backs), (1, 0));
        assert!(shown.both.ms > 0 && shown.both.tokens as usize >= KNOWS.len());
        // Alone it writes what it guesses, and it is not put right.
        assert_eq!(shown.alone.text, right().replace("goats += 1", "sheep += 1"));
        assert_eq!((shown.alone.mends, &shown.alone.ran[..19]), (0, "It would not run: `"));
        assert_eq!((shown.alone.done, shown.alone.cuts, shown.alone.backs), (true, 0, 0));
        if !here {
            let page = ["```\n", SEEDS[0].trim_end(), "\n```\n\n```\n"].concat();
            let more = "\n// Not used yet: goats.\n";
            let sent = [[&page, BEGIN].concat(), [&page, &*right(), more].concat()];
            assert_eq!(w.sent(0), [&sent[..], &[["```\n", BEGIN].concat()]].concat());
        }
        assert!(w.at_rest(usize::from(!here)), "its text is let go");
    }
}

/// A program that stops when it is run has the one statement it stops at written anew, in short
/// runs, and nothing past that statement; the model alone is not told.
#[test]
fn a_program_that_stops_is_mended_where_it_stops() {
    let begin = "// Herd: the first of it.\nstate herd = [0; 0];\nlabel \"Herd\";";
    let was = "\nlabel \"\" + herd[0];\n";
    for run in [1, 2, RUN] {
        let mut w = world(2, &[]);
        w.run = run;
        w.write(0, begin);
        w.pass(8000);
        let shown = w.shown(0);
        let is = "\nif len(herd) > 0 { label \"\" + herd[0]; }\n";
        assert_eq!(shown.both.text, [begin, is].concat(), "{run}");
        assert_eq!((shown.both.ran.as_str(), shown.both.mends), ("It runs.", 1));
        assert_eq!(shown.alone.text, [begin, was].concat());
        assert!(shown.alone.ran.starts_with("It stops when it is run: index 0 is outside"));
        let sent = w.sent(0);
        let note = "// Only if there is one (index 0 is outside herd, which has 0 items):\n";
        assert!(sent.len() == 3 && sent[1].ends_with(&["\"Herd\";\n", note].concat()));
        let few = |a: &&(u64, String, String)| a.2.contains("\"n_predict\":16,");
        let runs = w.asked[1].iter().filter(few).count();
        assert_eq!(runs, 7usize.div_ceil(run.min(FEW)), "each of its words is asked for once");
        assert!(w.at_rest(1));
    }
}

/// What goes wrong while a program is mended leaves it whole as it was, and what came of running
/// it is said.
#[test]
fn a_program_that_is_not_mended_is_whole() {
    for (gone, alone) in [(false, true), (true, false)] {
        let mut w = world(2, &[]);
        w.write(0, BEGIN);
        while w.sent(0).len() < 2 {
            w.pass(10);
        }
        assert!(w.shown(0).busy && !w.shown(0).both.done);
        assert_eq!(w.shown(0).both.ran, "It runs. Nothing in it uses goats.");
        if gone {
            w.pools[0].unlinked(2, w.now);
        } else {
            // The device that has the model knows no such way to be asked, as one from before.
            w.pools[0].two_run(2, 2, &[], "It runs another version of this page", w.now);
        }
        w.settle();
        assert_eq!((w.shown(0).both.done, w.shown(0).both.text.clone()), (true, right()));
        w.pass(8000);
        let shown = w.shown(0);
        assert_eq!((shown.busy, shown.alone.done, shown.why.is_empty()), (false, alone, alone));
    }
}

/// Its own files are set before the model only by its person's word, and the word can be taken
/// back.
#[test]
fn own_pages_are_shown_only_by_ones_word() {
    let mut w = world(2, &[]);
    assert!(w.pools[0].loom(7, &["text ", OWN].concat(), w.now));
    for (word, shown) in [("", false), ("read on", true), ("read off", false)] {
        if !word.is_empty() {
            assert!(w.pools[0].loom(7, word, w.now));
        }
        w.said.clear();
        w.write(0, BEGIN);
        w.pass(8000);
        let sent = w.sent(0);
        assert_eq!(sent.len(), 3);
        let own = [0, 1, 2].map(|i| sent[i].contains("my own"));
        assert_eq!(own, [shown, shown, false]);
        assert_eq!(w.shown(0).pages.iter().any(|p| p.contains("my own")), shown);
        assert!(!sent[0].contains("zzzz"), "a page that shares nothing is not shown");
    }
}

/// Turned off in the middle, its own files are before the model no more: the text it was shown
/// them for is given up, and why is said; one it was shown none for goes on.
#[test]
fn own_pages_are_taken_back_in_the_middle() {
    for (own, goes_on) in [(OWN, false), ("Nothing near, all of it.", true)] {
        let mut w = world(2, &[]);
        w.run = 1;
        assert!(w.pools[0].loom(7, &["text ", own].concat(), w.now));
        assert!(w.pools[0].loom(7, "read on", w.now));
        w.write(0, BEGIN);
        w.pass(300);
        assert!(w.shown(0).busy && !w.shown(0).both.done);
        let asked = w.asked[1].len();
        assert!(w.pools[0].loom(7, "read off", w.now));
        w.settle();
        assert_eq!(w.shown(0).busy, goes_on);
        w.pass(8000);
        assert!(w.at_rest(1));
        let why = if goes_on { "" } else { "Your own files are not to be read any more" };
        assert_eq!((w.shown(0).why.as_str(), w.shown(0).alone.done), (why, goes_on));
        assert_eq!(w.asked[1].len() > asked, goes_on, "the model is asked nothing more");
    }
}

/// So too while a program is mended: what it came to stands, and nothing more is asked.
#[test]
fn own_pages_are_taken_back_while_a_program_is_mended() {
    let mut w = world(2, &[]);
    assert!(w.pools[0].loom(7, &["text ", OWN].concat(), w.now));
    assert!(w.pools[0].loom(7, "read on", w.now));
    w.write(0, BEGIN);
    while w.sent(0).len() < 2 {
        w.pass(10);
    }
    assert!(w.sent(0)[1].contains("my own") && w.sent(0)[1].ends_with("Not used yet: goats.\n"));
    assert!(w.pools[0].loom(7, "read off", w.now));
    w.settle();
    let asked = w.asked[1].len();
    w.pass(8000);
    let shown = w.shown(0);
    assert_eq!(shown.why, "Your own files are not to be read any more");
    assert_eq!((shown.both.done, shown.both.text.clone(), shown.busy), (true, right(), false));
    assert_eq!((w.asked[1].len(), w.sent(0).len(), w.at_rest(1)), (asked, 2, true));
}

/// A press of the button that shows while no model is near sends nothing, though one is near by
/// then; and it takes the text the two wrote before off the window.
#[test]
fn a_text_for_this_device_alone_is_never_sent() {
    let mut w = world(2, &[]);
    w.write(0, BEGIN);
    w.pass(8000);
    w.said.clear();
    assert!(w.pools[0].loom(7, "write my secret", w.now));
    w.settle();
    w.pass(1000);
    assert_eq!((w.shown(0), w.sent(0).len()), (&pool::Two::default(), 0));
    assert_eq!(w.pools[0].loom.write.as_deref(), Some("my secret"));
}

/// A letter that takes several tokens is written whole, wherever a run ends; what the model is
/// given to go on from holds each of them.
#[test]
fn letters_of_several_tokens_are_written_whole() {
    for run in [3, 4, 5, RUN] {
        let mut w = world(2, &[]);
        w.run = run;
        w.write(0, "Letters:");
        w.pass(8000);
        let goats = " \u{1f410} \u{1f410}\u{1f410}";
        let want = ["Letters: baa", goats, " \u{1f44d} \u{1f44d} eat \u{2603}."].concat();
        let want = want.as_str();
        let shown = w.shown(0);
        assert_eq!((shown.both.text.as_str(), shown.alone.text.as_str()), (want, want), "{run}");
        assert!(shown.both.done && shown.why.is_empty());
    }
}

/// A model that ends inside a letter has ended: what stands is the text, and the model alone is
/// asked after it.
#[test]
fn a_text_ended_inside_a_letter_is_done() {
    for run in [2, RUN] {
        let mut w = world(2, &[]);
        w.run = run;
        w.write(0, "Broken Letters:");
        w.pass(8000);
        let shown = w.shown(0);
        let want = "Broken Letters: baa";
        assert_eq!((shown.both.text.as_str(), shown.alone.text.as_str()), (want, want), "{run}");
        assert!(shown.both.done && shown.alone.done && shown.why.is_empty(), "{}", shown.why);
        assert!(w.at_rest(1));
    }
}

/// How a text begins is cut to what a model is given, never inside a letter; and to what the
/// node takes.
#[test]
fn a_long_beginning_is_cut_between_letters() {
    let mut w = world(2, &[]);
    w.write(0, &["a", &"\u{e9}".repeat(BEGUN)].concat());
    w.pass(300);
    let want = ["a", &"\u{e9}".repeat(BEGUN / 2 - 1)].concat();
    assert!(w.sent(0).iter().all(|s| *s == want) && !w.sent(0).is_empty());
    let node = ["a", &"\u{e9}".repeat(loom::member::BEGIN / 2 - 1)].concat();
    assert_eq!(w.pools[0].loom.write, Some(node));
}

/// A stranger's device is not asked, nor answered, nor heard: whatever it sends.
#[test]
fn no_stranger_writes_or_is_written_for() {
    let mut w = world(3, &[1, 2]);
    w.write(0, BEGIN);
    w.pass(3000);
    assert_eq!((w.shown(0), w.sent(0).len()), (&pool::Two::default(), 0));
    // A stranger asks this person's model, and answers what this device asked another.
    shares(&mut w.pools[0]);
    let (form, ask, text) = (FORM, 1, b"what do you hold?".to_vec());
    w.pools[2].out.push(Act::Send(1, Msg::On { form, ask, text }));
    w.pools[2].out.push(Act::Send(1, Msg::Keep { ask, kept: 0, id: NONE }));
    w.settle();
    w.pass(100);
    assert!(w.asked[0].is_empty());
    let mut w = world(3, &[2]);
    w.write(0, BEGIN);
    let run = Msg::Run { ask: 1, run: vec![0], why: "gone".into() };
    assert!(!run.public());
    w.pools[2].out.push(Act::Send(1, run));
    w.settle();
    assert_eq!((w.shown(0).busy, w.shown(0).why.as_str()), (true, ""));
    let mine = |s: &(usize, usize, Msg)| {
        s.1 == 2 && matches!(s.2, Msg::On { .. } | Msg::Keep { .. } | Msg::Run { .. })
    };
    w.pass(8000);
    assert!(!w.said.iter().any(mine), "nothing of it reached the stranger");
    assert_eq!(w.shown(0).both.text, mended());
}

/// What was written stands when the other device leaves, stops sharing, breaks or is of another
/// version, and why is said; and nothing is waited on for ever.
#[test]
fn what_goes_wrong_is_said() {
    let begun = |run: usize| {
        let mut w = world(2, &[]);
        w.run = run;
        w.write(0, BEGIN);
        w.pass(300);
        w
    };
    let why = |w: &World| (w.shown(0).busy, w.shown(0).why.clone());
    let mut w = begun(1);
    assert!(w.shown(0).both.text.len() > BEGIN.len() && !w.shown(0).both.done);
    let before = w.shown(0).both.clone();
    w.pools[0].unlinked(2, w.now);
    w.pools[1].unlinked(1, w.now);
    assert_eq!(why(&w), (false, "That device is gone".into()));
    assert_eq!(w.shown(0).both, before);
    w.pass(200);
    assert!(w.at_rest(1));

    let mut w = begun(1);
    w.pools[1].serve("");
    w.settle();
    assert_eq!(why(&w), (false, "It shares that model no more".into()));
    w.pass(200);
    assert!(w.at_rest(1));

    for (broken, said) in [
        ((0, ""), "Its server is gone"),
        ((500, "{}"), "Its server refused"),
        ((200, "{\"content\":\"hi\"}"), "Its server does not say which tokens it writes"),
        ((200, "{\"tokens\":[1,2,3,4,5]}"), "Its server does not say what it thinks likely"),
        (
            (200, "{\"completion_probabilities\":[{\"id\":4}],\"tokens\":[4]}"),
            "Its server does not say what it thinks likely",
        ),
    ] {
        let mut w = begun(1);
        w.broken = Some(broken);
        w.pass(500);
        assert_eq!(why(&w), (false, said.into()));
        assert!(w.at_rest(1));
    }

    // A tab from before this was built says nothing; a server that never answers is said so.
    let mut w = world(2, &[]);
    w.lost = |m| matches!(m, Msg::On { .. });
    w.write(0, BEGIN);
    w.pass(SILENT - 1000);
    assert!(w.shown(0).busy);
    w.pass(3000);
    assert_eq!(why(&w), (false, "It did not answer: load this page anew on both devices".into()));
    let mut w = world(2, &[]);
    w.takes = 1 << 40;
    w.write(0, BEGIN);
    w.pass(crate::model::read::LATE - 1000);
    assert!(w.shown(0).busy, "it is told that the model is at it");
    w.pass(3000);
    assert_eq!(why(&w), (false, "Its server did not answer".into()));
    // It may be at it still, so nothing more is asked of it for as long again.
    let asked = w.asked[1].len();
    w.pools[1].on(1, FORM, 9, b"a".to_vec(), w.now);
    w.settle();
    assert_eq!(w.asked[1].len(), asked);
    w.waits[1].clear();
    w.pass(crate::model::read::LATE + 1000);
    assert_eq!(w.asked[1].len(), asked + 1);

    // A run that is not whole, and another form.
    let mut w = world(2, &[]);
    w.write(0, BEGIN);
    w.pools[0].two_run(2, 1, &[9, 9], "", w.now);
    assert_eq!(why(&w), (false, "What it sent was not whole".into()));
    let mut w = world(2, &[]);
    w.pools[1].on(1, SHORT + 1, 5, b"a".to_vec(), w.now);
    w.pools[1].on(1, FORM, 6, vec![b'a'; 1 << 15], w.now);
    w.pools[1].on(1, FORM, 7, vec![0xff], w.now);
    let no = |a: &Act| matches!(a, Act::Send(1, Msg::Run { why, .. }) if !why.is_empty());
    assert_eq!(w.pools[1].out.iter().filter(|a| no(a)).count(), 3);
    w.settle();
    assert!(w.asked[1].is_empty() && w.at_rest(1));
}

/// A text asked for anew takes the place of the one being written, another device waits its
/// turn, and a device that asks and leaves off is not held to for ever.
#[test]
fn one_text_at_a_time() {
    let mut w = world(3, &[]);
    w.run = 1;
    w.write(0, BEGIN);
    w.pass(200);
    w.write(0, "// Goats again\nstate goats = 0;");
    assert!(w.shown(0).both.text.is_empty());
    w.pass(8000);
    assert!(w.shown(0).both.text.starts_with("// Goats again") && w.shown(0).alone.done);
    // Another of this person's devices asks while the first is at it.
    w.write(0, BEGIN);
    w.pools[1].linked(3, true, w.now);
    let text = b"```\nstate a = 0;".to_vec();
    w.pools[1].on(3, FORM, 1, text.clone(), w.now);
    let said = "Its model writes for another device: ask again soon";
    let no = |a: &Act| matches!(a, Act::Send(3, Msg::Run { why, .. }) if why == said);
    assert!(w.pools[1].out.iter().any(no));
    w.pools[1].out.clear();
    w.pass(8000);
    // It asks, is given a run and says no more.
    w.pools[1].on(3, FORM, 2, text, w.now);
    let ask = |p: &Pool| p.out.iter().any(|a| matches!(a, Act::Gather { .. }));
    assert!(ask(&w.pools[1]));
    w.pools[1].out.retain(|a| !matches!(a, Act::Send(3, _)));
    for _ in 0..3 {
        let now = w.now;
        let gathered = w.pools[1].out.drain(..).filter_map(|a| match a {
            Act::Gather { url, body, ask } => Some((ask, serves(&url, &body, 1))),
            _ => None,
        });
        let gathered: Vec<_> = gathered.collect();
        gathered.iter().for_each(|(ask, body)| w.pools[1].gathered(*ask, 200, body, now));
    }
    w.pools[1].out.clear();
    assert!(!w.at_rest(1));
    // Words that are not of it move nothing: another's, another ask's, more than was written.
    let before = w.pools[1].shared.runs.clone();
    w.pools[1].keep(1, 2, 0, NONE, w.now);
    w.pools[1].keep(3, 9, 0, NONE, w.now);
    w.pools[1].keep(3, 2, 2, NONE, w.now);
    assert_eq!(w.pools[1].shared.runs, before);
    w.now += 31_000;
    w.pools[1].tend_runs(w.now);
    assert!(w.at_rest(1));
}

/// What a page is called is one line, however it begins.
#[test]
fn a_page_is_called_by_its_first_line() {
    assert_eq!(called("\n\n// Goats: count\u{7} them\nstate a = 0;"), "Goats: count them");
    assert_eq!(called("# Notes"), "Notes");
    assert_eq!(called(""), "");
    let long = called(&"word ".repeat(40));
    assert_eq!((long.chars().count(), long.ends_with('\u{2026}')), (NAME + 1, true));
}

/// This tab's own model shared no more, or another server named, while a program is written or
/// mended: what was typed is asked of neither, and the other device goes on with it.
#[test]
fn a_model_shared_no_more_is_asked_nothing() {
    for (url, mending) in [("", true), ("http://example.com", true), ("", false)] {
        let mut w = world(2, &[]);
        shares(&mut w.pools[0]);
        w.pools[0].shared.tok = 900;
        w.write(0, BEGIN);
        while mending && w.shown(0).both.ran.is_empty() {
            w.pass(10);
        }
        assert!(w.shown(0).busy);
        let asked = w.asked[0].len();
        w.pools[0].serve(url);
        w.settle();
        w.pass(8000);
        assert_eq!((w.asked[0].len(), w.shown(0).busy), (asked, false), "{url}");
        assert_eq!((w.shown(0).both.done, w.sent(0).is_empty()), (true, false), "{url}");
    }
}

/// While a program is mended: a device that falls silent is waited on so long and no longer, runs
/// for what was asked before are let go, and a text asked for anew takes its place.
#[test]
fn a_program_being_mended_is_left_as_any_text_is() {
    let begun = || {
        let mut w = world(2, &[]);
        w.write(0, BEGIN);
        while w.sent(0).len() < 2 {
            w.pass(10);
        }
        w
    };
    let run = loom::two::pack(&[vec![loom::two::Token { id: 1, bytes: b"zzz".to_vec() }]]);
    let mut w = begun();
    w.lost = |m| matches!(m, Msg::Run { .. });
    w.pass(SILENT + 3000);
    assert!(!w.shown(0).busy && w.shown(0).both.done && w.shown(0).both.text == right());
    let before = w.shown(0).clone();
    (0..9).for_each(|ask| w.pools[0].two_run(2, ask, &run, "", w.now));
    assert_eq!(*w.shown(0), before);
    let mut w = begun();
    w.write(0, "// Goats again\nstate goats = 0;");
    w.pools[0].two_run(2, 2, &run, "", w.now);
    assert!(!w.shown(0).both.text.contains("zzz") && !w.shown(0).both.done);
    w.pass(8000);
    assert!(w.shown(0).both.text.starts_with("// Goats again") && w.shown(0).alone.done);
    assert!(w.at_rest(1));
}

/// Four devices, three that share a model: the second and the third the same one, the fourth
/// another, each less strong than the one before.
fn herd() -> World {
    let mut w = world(4, &[]);
    for (i, model) in [(2, "a model"), (3, "b model")] {
        shares(&mut w.pools[i]);
        (w.pools[i].shared.model, w.pools[i].me.model) = (model.into(), model.into());
        w.pools[i].me.tok = 400 - i as u32;
        w.pools[i].said_model();
    }
    w.settle();
    w
}

/// Whether device `i` has a text to go on from.
fn at_it(w: &World, i: usize) -> bool {
    w.pools[0].loom.duet.job.iter().flat_map(|j| &j.hands).any(|h| h.link == i as u32 + 1)
}

fn until(w: &mut World, is: impl Fn(&World) -> bool) {
    for _ in 0..3000 {
        if is(w) {
            return;
        }
        w.pass(10);
    }
    panic!("it never came to that: {:?}", w.shown(0));
}

/// One writes, and what is wrong every model is asked to mend at once: two devices with the same
/// one each another way, another model its own likeliest. The first that helps ends it for all.
#[test]
fn every_model_mends_what_one_wrote() {
    let mut w = herd();
    w.slow = Some((1, 900));
    w.write(0, BEGIN);
    assert!(at_it(&w, 1) && !at_it(&w, 2) && !at_it(&w, 3), "the strongest writes, alone");
    until(&mut w, |w| at_it(w, 3));
    // (What is lacking has one way: another device with the same model has nothing to try.)
    assert!(at_it(&w, 1) && !at_it(&w, 2));
    let sent = w.sent(0);
    assert_eq!((sent.len(), &sent[1]), (3, &sent[2]), "each model its likeliest way");
    assert!(sent[1].ends_with(&[&right(), "\n// Not used yet: goats.\n"].concat()), "{}", sent[1]);
    until(&mut w, |w| w.shown(0).both.done);
    let shown = w.shown(0).clone();
    assert_eq!(
        (&*shown.both.text, &*shown.both.ran, shown.both.mends),
        (&*mended(), "It runs.", 1)
    );
    assert_eq!(shown.by, "a model on Device 1");
    assert_eq!(shown.more, ["b model on Device 3"]);
    // The others were told: only the first is at anything, the text it writes alone.
    assert!(at_it(&w, 1) && !at_it(&w, 2) && !at_it(&w, 3));
    w.pass(9000);
    assert!(w.shown(0).alone.done && !w.shown(0).busy && w.shown(0).why.is_empty());
    assert!((1..4).all(|i| w.at_rest(i)));
    assert_eq!(w.shown(0).both, shown.both, "what is done stays");
}

/// Its own files go to the one device asked to write first and to no other: a device that mends
/// beside it, or writes in its place, is shown only the pages every device holds.
#[test]
fn own_pages_go_to_one_device_alone() {
    let mut w = herd();
    assert!(w.pools[0].loom(7, &["text ", OWN].concat(), w.now));
    assert!(w.pools[0].loom(7, "read on", w.now));
    w.slow = Some((1, 900));
    w.write(0, BEGIN);
    until(&mut w, |w| at_it(w, 3));
    let sent = w.sent(0);
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(sent[0].contains("my own") && sent[1].contains("my own"), "{}", sent[1]);
    assert!(!sent[2].contains("my own") && sent[2].contains("Goats of the farm"), "{}", sent[2]);
    // The first goes in the middle of writing: the next begins anew, shown none of them.
    let mut w = herd();
    assert!(w.pools[0].loom(7, &["text ", OWN].concat(), w.now));
    assert!(w.pools[0].loom(7, "read on", w.now));
    w.run = 1;
    w.write(0, BEGIN);
    w.pass(200);
    w.pools[0].unlinked(2, w.now);
    w.settle();
    let sent = w.sent(0);
    assert!(sent.len() >= 2 && sent[0].contains("my own"), "{sent:?}");
    assert!(sent[1..].iter().all(|s| !s.contains("my own")), "{sent:?}");
}

/// Two devices with the same model share its ways out: none is tried twice.
#[test]
fn devices_with_one_model_share_its_ways_out() {
    let mut w = herd();
    w.write(0, "// Herd: the first of it.\nstate herd = [0; 0];\nlabel \"Herd\";");
    until(&mut w, |w| at_it(w, 3));
    assert!(at_it(&w, 1) && at_it(&w, 2));
    let (sent, note) = (w.sent(0), "// Only if there is one (");
    let noted: Vec<bool> = sent[1..].iter().map(|s| s.contains(note)).collect();
    assert_eq!(noted, [true, false, true], "{sent:?}");
    until(&mut w, |w| w.shown(0).both.done);
    assert_eq!((&*w.shown(0).both.ran, w.shown(0).both.mends), ("It runs.", 1));
    w.pass(9000);
    assert!((1..4).all(|i| w.at_rest(i)) && !w.shown(0).busy);
}

/// What none of them can write right goes, once none is at it: one that left in the middle, too.
#[test]
fn what_no_model_mends_is_left_out() {
    let begin =
        "// Dull herd: the first of it.\nstate herd = [0; 0];\nlabel \"Herd: \" + len(herd);";
    for gone in [None, Some(2), Some(3)] {
        let mut w = herd();
        w.write(0, begin);
        until(&mut w, |w| at_it(w, 3));
        gone.iter().for_each(|i| w.pools[0].unlinked(i + 1, w.now));
        until(&mut w, |w| w.shown(0).both.done);
        let both = w.shown(0).both.clone();
        assert_eq!((&*both.text, &*both.ran), (&*[begin, "\n\n"].concat(), "It runs."));
        assert_eq!((both.mends, both.left), (0, 1), "{gone:?}");
        w.pass(9000);
        assert!(w.shown(0).alone.done && !w.shown(0).busy);
    }
}

/// A device gone, or silent, while a program is mended: the others mend it. If it is the one that
/// wrote it, nothing is written alone.
#[test]
fn a_program_is_mended_by_whoever_is_left() {
    for (gone, silent) in [(3, false), (2, false), (1, false), (1, true)] {
        let mut w = herd();
        w.slow = Some((1, 900));
        w.write(0, BEGIN);
        until(&mut w, |w| at_it(w, 3));
        // (Nothing helps before the one that goes is gone.)
        for i in (1..4).filter(|_| gone != 1) {
            w.waits[i].retain(|_| i == 1);
        }
        match silent {
            true => w.slow = Some((1, SILENT * 9)),
            false => w.pools[0].unlinked(gone as u32 + 1, w.now),
        }
        if silent {
            w.lost = |m| matches!(m, Msg::Run { run, why, .. } if run.is_empty() && why.is_empty());
        }
        until(&mut w, |w| w.shown(0).both.done);
        assert_eq!(
            (&*w.shown(0).both.text, w.shown(0).both.mends),
            (&*mended(), 1),
            "{gone} {silent}"
        );
        w.pass(SILENT + 12_000);
        let shown = w.shown(0);
        assert_eq!((shown.busy, shown.alone.done), (false, gone != 1), "{gone} {silent}");
        assert_eq!(shown.why.is_empty(), gone != 1, "{}", shown.why);
    }
}

/// A stranger's model is asked nothing, whatever there is to mend.
#[test]
fn a_strangers_model_mends_nothing() {
    let mut w = herd();
    w.pools[0].peers.iter_mut().filter(|p| p.link == 4).for_each(|p| p.public = true);
    w.write(0, BEGIN);
    w.pass(9000);
    assert_eq!((&*w.shown(0).both.text, &*w.shown(0).more), (&*mended(), &[][..]));
    assert!(w.asked[3].is_empty());
}

/// A device that leaves in the middle of a try: another that has its model makes it.
#[test]
fn a_twin_tries_what_was_not_tried() {
    let mut w = herd();
    w.pools[0].unlinked(4, w.now);
    w.write(0, BEGIN);
    until(&mut w, |w| w.sent(0).len() == 2);
    assert!(at_it(&w, 1) && !at_it(&w, 2));
    w.pools[0].unlinked(2, w.now);
    w.settle();
    assert_eq!(w.sent(0)[1], w.sent(0)[2]);
    until(&mut w, |w| w.shown(0).both.done);
    assert_eq!((&*w.shown(0).both.text, &*w.shown(0).both.ran), (&*mended(), "It runs."));
}

/// A device that shares its model no more while a program is written is sent nothing of it, nor is
/// a server this tab's person has named since; and neither is said to have tried.
#[test]
fn who_shares_no_more_is_sent_nothing() {
    let mut w = herd();
    w.run = 1;
    w.write(0, BEGIN);
    w.pass(100);
    w.pools[3].serve("");
    w.settle();
    until(&mut w, |w| !w.shown(0).busy);
    assert!(!w.told(3) && w.shown(0).more.is_empty(), "{:?}", w.shown(0).more);
    // (Nor is what was typed before for the same one shared again: sharing was stopped.)
    for model in ["", "new model", "old model"] {
        let mut w = world(2, &[]);
        shares(&mut w.pools[0]);
        w.pools[0].shared.model = "old model".into();
        w.pools[0].shared.tok = 1;
        w.run = 1;
        w.write(0, BEGIN);
        w.pass(100);
        assert!(at_it(&w, 1) && w.shown(0).both.ran.is_empty());
        w.pools[0].serve("");
        // (As a server named and found leaves it.)
        (w.pools[0].shared.url, w.pools[0].shared.model) = (SHARED.into(), model.into());
        until(&mut w, |w| !w.shown(0).busy);
        assert!(w.asked[0].is_empty() && w.shown(0).more.is_empty(), "{:?}", w.shown(0).more);
        assert_eq!(&*w.shown(0).both.text, &*mended());
    }
}

/// One whose model writes for another just now is not said to have tried; and if it was to write
/// the program, the next strongest does, then writes it alone.
#[test]
fn a_busy_device_is_passed_over() {
    for busy in [1, 3] {
        let mut w = herd();
        w.slow = Some((2, 900));
        w.pools[busy].on(3, FORM, 99, b"a".to_vec(), w.now);
        w.pools[busy].out.clear();
        w.write(0, BEGIN);
        until(&mut w, |w| w.shown(0).both.done);
        let shown = w.shown(0);
        let by = if busy == 1 { "a model on Device 2" } else { "a model on Device 1" };
        assert_eq!((&*shown.by, &*shown.both.text), (by, &*mended()));
        let more: &[&str] = if busy == 1 { &["b model on Device 3"] } else { &[] };
        assert!(shown.more == more && shown.why.is_empty(), "{:?} {}", shown.more, shown.why);
        w.pass(9000);
        assert!(w.shown(0).alone.done && !w.shown(0).busy);
        assert!(w.asked[busy].is_empty() && w.at_rest(0));
    }
    // And a device that goes in the middle of writing it: the next begins it anew.
    let mut w = herd();
    w.run = 1;
    w.write(0, BEGIN);
    w.pass(200);
    assert!(at_it(&w, 1) && w.shown(0).both.text.len() > BEGIN.len());
    w.pools[0].unlinked(2, w.now);
    until(&mut w, |w| w.shown(0).both.done);
    assert_eq!((&*w.shown(0).by, &*w.shown(0).both.text), ("a model on Device 2", &*mended()));
}

/// A model whose only device left while the program was written is not waited on: what cannot be
/// mended goes all the same.
#[test]
fn a_model_gone_before_is_not_waited_on() {
    let mut w = herd();
    (w.pools[2].shared.model, w.pools[2].me.model) = ("c model".into(), "c model".into());
    w.pools[2].said_model();
    w.settle();
    w.write(0, "// Dull herd.\nstate herd = [0; 0];\nlabel \"Herd: \" + len(herd);");
    w.pools[0].unlinked(3, w.now);
    until(&mut w, |w| w.shown(0).both.done);
    assert_eq!((w.shown(0).both.left, &*w.shown(0).both.ran), (1, "It runs."));
}

/// Whom it is asked of next is looked at again each time: one that shares its model no more does
/// not go on with what another left, and one that shares another model does not write it alone.
#[test]
fn who_is_next_is_looked_at_again() {
    let mut w = herd();
    w.run = 1;
    w.write(0, BEGIN);
    w.pass(100);
    w.pools[2].serve("");
    w.settle();
    w.pools[0].unlinked(2, w.now);
    until(&mut w, |w| w.shown(0).both.done);
    assert_eq!((&*w.shown(0).by, w.told(2)), ("b model on Device 3", false));
    let mut w = world(2, &[]);
    w.write(0, "Letters:");
    w.pools[1].shared.model = "c model".into();
    w.pools[1].said_model();
    w.settle();
    until(&mut w, |w| !w.shown(0).busy);
    let shown = w.shown(0);
    assert!(shown.both.done && !shown.alone.done && w.sent(0).len() == 1, "{shown:?}");
    assert_eq!(shown.why, "That device shares that model no more");
}

/// What the one that wrote is worth alone, no other says.
#[test]
fn no_other_writes_it_alone() {
    let mut w = herd();
    w.write(0, BEGIN);
    until(&mut w, |w| w.shown(0).both.done && at_it(w, 1));
    w.pools[0].unlinked(2, w.now);
    w.settle();
    assert!(!w.shown(0).busy && !w.shown(0).alone.done && !at_it(&w, 2) && !at_it(&w, 3));
    assert_eq!(w.shown(0).why, "That device is gone");
}

/// A device that leaves in the middle of writing, and the next is busy: what was written stands,
/// said of the one that wrote it, with why it ended there. Where the next writes it, the tokens and
/// the time are that one's.
#[test]
fn what_was_written_stands() {
    let begun = |busy: bool| {
        let mut w = herd();
        w.pools[0].unlinked(4, w.now);
        w.run = 1;
        if busy {
            w.pools[2].on(4, FORM, 99, b"a".to_vec(), w.now);
            w.pools[2].out.clear();
        }
        w.write(0, BEGIN);
        w.pass(200);
        w
    };
    let mut w = begun(true);
    let had = w.shown(0).both.clone();
    assert!(had.text.len() > BEGIN.len() && had.tokens > 0);
    w.pools[0].unlinked(2, w.now);
    w.settle();
    let shown = w.shown(0);
    assert_eq!((&shown.both, shown.busy), (&had, false));
    assert_eq!((&*shown.by, &*shown.why), ("a model on Device 1", "That device is gone"));
    let mut w = begun(false);
    w.pools[0].unlinked(2, w.now);
    w.settle();
    assert_eq!((&w.shown(0).both, &*w.shown(0).by), (&had, "a model on Device 1"), "none yet");
    until(&mut w, |w| w.shown(0).both.done);
    let mut alone = herd();
    alone.pools[0].unlinked(4, alone.now);
    alone.pools[0].unlinked(2, alone.now);
    alone.run = 1;
    alone.write(0, BEGIN);
    until(&mut alone, |w| w.shown(0).both.done);
    assert_eq!((&w.shown(0).both, &w.shown(0).by), (&alone.shown(0).both, &alone.shown(0).by));
    // Where none wrote anything, the last asked and why it did not are said.
    let mut w = begun(true);
    w.write(0, BEGIN);
    w.pools[0].unlinked(2, w.now);
    w.settle();
    let shown = w.shown(0);
    assert_eq!((&*shown.by, &*shown.both.text), ("a model on Device 2", ""));
    assert!(shown.why.contains("another device"), "{}", shown.why);
}

/// After a cut a short run is asked for: what is past the next one is written for nothing.
#[test]
fn after_a_cut_the_run_is_short() {
    let mut w = world(2, &[]);
    w.run = 2;
    w.write(0, BEGIN);
    until(&mut w, |w| w.shown(0).both.done);
    let keeps: Vec<bool> = w
        .said
        .iter()
        .filter_map(|s| match &s.2 {
            Msg::Keep { id, .. } => Some(*id != NONE),
            _ => None,
        })
        .collect();
    let few = |a: &(u64, String, String)| a.2.contains("\"n_predict\":16,");
    let runs: Vec<bool> =
        w.asked[1].iter().filter(|a| a.2.contains("n_predict")).map(few).collect();
    // (The first text's: what is asked for to mend it is asked in runs of its own.)
    let n = keeps.iter().position(|cut| *cut).expect("a cut") + 1;
    assert!(n < keeps.len() && !runs[0], "{keeps:?}");
    assert_eq!(runs[1..=n + 1], keeps[..=n], "{runs:?}");
}
