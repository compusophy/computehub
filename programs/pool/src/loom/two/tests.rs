//! A device with only a node and one of its person's that shares a model write a text: what
//! crosses between them, against a stand-in for the model's server.

use coder::json::Json;
use loom::two::{LISTED, RUN};

use super::*;
use crate::loom::BREAK;
use crate::pool::Info;

const SHARED: &str = "http://localhost:8080";
const BEGIN: &str = "// Goats: count them. state goats = 0;";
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
    let mut w = World { pools, asked, waits, said, now, takes, broken, run: RUN, lost: |_| false };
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
    assert_eq!((count("n_predict"), count("n_probs")), (RUN, LISTED));
    assert_eq!(count("speculative.n_max"), 0);
    let Some(Json::Arr(prompt)) = body.get("prompt") else { panic!("no prompt") };
    let ids: Vec<usize> = prompt.iter().map(|n| n.text().unwrap().parse().unwrap()).collect();
    let given: Vec<u8> = ids.iter().filter(|i| **i < 256).map(|i| *i as u8).collect();
    let text = String::from_utf8(given.clone()).expect("the text it was given");
    let words: &[&str] = match (text.contains("goats += 1;"), text.contains("Letters")) {
        (_, true) => &LETTERS,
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
                            self.waits[i].push((self.now + self.takes, ask, says));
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

    /// Nothing is held or asked on device `i` for anyone.
    fn at_rest(&self, i: usize) -> bool {
        self.pools[i].shared.runs == crate::model::run::Runs::default()
            || self.pools[i].runs_due().is_none()
    }
}

/// The text `BEGIN` goes on to where the name is right, and as the model alone guesses it.
fn right() -> String {
    [BEGIN, "\nbutton \"One\" { goats += 1; }\n"].concat()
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
        assert_eq!((shown.both.text.clone(), shown.both.done), (right(), true));
        assert_eq!((shown.both.cuts, shown.both.backs), (1, 0));
        assert!(shown.both.ms > 0 && shown.both.tokens as usize >= KNOWS.len());
        // Alone it writes what it guesses, and it is not put right.
        assert_eq!(shown.alone.text, right().replace("goats += 1", "sheep += 1"));
        assert_eq!((shown.alone.done, shown.alone.cuts, shown.alone.backs), (true, 0, 0));
        if !here {
            let page = ["```\n", SEEDS[0].trim_end(), "\n```\n\n```\n", BEGIN].concat();
            assert_eq!(w.sent(0), [page, ["```\n", BEGIN].concat()]);
        }
        assert!(w.at_rest(usize::from(!here)), "its text is let go");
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
        assert_eq!(sent.len(), 2);
        assert_eq!((sent[0].contains("my own"), sent[1].contains("my own")), (shown, false));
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
    assert_eq!(w.shown(0).both.text, right());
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
    w.pools[1].on(1, FORM + 1, 5, b"a".to_vec(), w.now);
    w.pools[1].on(1, FORM, 6, vec![b'a'; 1 << 14], w.now);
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
    w.write(0, "// Goats again state goats = 0;");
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
