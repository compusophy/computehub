//! A device with only a node, a device of its person's that shares a model, and strangers: what
//! crosses between them for the pair, against a stand-in for the model's server.

use coder::json::Json;
use loom::pair::{FORM, Lists, Pair, Place, SAID, UNSURE, record};

use super::*;
use crate::loom::BREAK;
use crate::pool::Info;

/// The tokens a stand-in model knows besides the 256 bytes, longest first where one begins
/// another: a text is cut by the longest that fits.
const WORDS: [&str; 16] = [
    "button \"Add\" { ",
    "button \"",
    "button",
    "but",
    "label ",
    "la",
    "state ",
    "state",
    "st",
    " + 1; }\n",
    " + 1",
    ";\n",
    " = ",
    "the vault opens at ",
    "the ",
    ", tell no one\n",
];
const SHARED: &str = "http://localhost:8080";

fn word(id: usize) -> Vec<u8> {
    match id.checked_sub(256) {
        Some(k) => WORDS[k].as_bytes().to_vec(),
        None => vec![id as u8],
    }
}

/// `text` cut into the stand-in's tokens.
fn cut(text: &str) -> Vec<usize> {
    let (mut out, mut rest) = (Vec::new(), text.as_bytes());
    while !rest.is_empty() {
        let k = WORDS.iter().position(|w| rest.starts_with(w.as_bytes()));
        let id = k.map_or(usize::from(rest[0]), |k| 256 + k);
        out.push(id);
        rest = &rest[word(id).len()..];
    }
    out
}

/// The stand-in's chances of every token after the tokens `before`: made from the last one
/// alone, some tokens far likelier than others.
fn chances(before: &[usize]) -> Vec<f64> {
    let last = before.last().copied().unwrap_or(0);
    let weigh = |id: usize| {
        let n = (last * 31 + id * 17 + 7) % 97;
        let likely = if id >= 256 { 40.0 } else { 1.0 };
        likely * if n < 9 { 30.0 } else { 0.001 + n as f64 / 97.0 }
    };
    let all: Vec<f64> = (0..256 + WORDS.len()).map(weigh).collect();
    let sum: f64 = all.iter().sum();
    all.iter().map(|x| x / sum).collect()
}

/// What the stand-in thinks likely after `before`: its likeliest tokens first, as its server says.
fn likely(before: &[usize]) -> Vec<(Vec<u8>, f64)> {
    let p = chances(before);
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sort_by(|a, b| p[*b].total_cmp(&p[*a]));
    order.iter().map(|id| (word(*id), p[*id].ln().exp())).collect()
}

/// What the stand-in's server answers a request, as llama-server does; or (`raised`) as one that
/// raises a pinned token before it says its chances.
fn serves(url: &str, body: &str, raised: bool) -> String {
    let body = Json::parse(body).expect("a request is JSON");
    if url == [SHARED, "/tokenize"].concat() {
        let text = body.get("content").and_then(Json::text).unwrap();
        let one = |id: &usize| {
            let bytes: Vec<String> = word(*id).iter().map(u8::to_string).collect();
            format!("{{\"id\":{id},\"piece\":[{}]}}", bytes.join(","))
        };
        let tokens: Vec<String> = cut(text).iter().map(one).collect();
        return format!("{{\"tokens\":[{}]}}", tokens.join(","));
    }
    assert_eq!(url, [SHARED, "/completion"].concat());
    let Some(Json::Arr(prompt)) = body.get("prompt") else { panic!("no prompt") };
    let before: Vec<usize> = prompt.iter().map(|n| n.text().unwrap().parse().unwrap()).collect();
    let mut p = chances(&before);
    let pin = body.get("logit_bias").and_then(|b| b.at(0)).and_then(|b| b.at(0));
    if let Some(pin) = pin.filter(|_| raised) {
        let pin: usize = pin.text().unwrap().parse().unwrap();
        let rest = (1.0 - p[pin]) * (-50f64).exp();
        let sum = p[pin] + rest;
        let one = |(id, x): (usize, f64)| if id == pin { x } else { x * (-50f64).exp() } / sum;
        p = p.into_iter().enumerate().map(one).collect();
    }
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sort_by(|a, b| p[*b].total_cmp(&p[*a]));
    let came = pin.map_or(order[0], |n| n.text().unwrap().parse().unwrap());
    // Of a token that ends inside a letter llama-server says nothing.
    if word(came).last().is_some_and(|b| *b >= 0xc0) {
        return "{}".into();
    }
    let one = |id: &usize| {
        let bytes: Vec<String> = word(*id).iter().map(u8::to_string).collect();
        format!("{{\"id\":{id},\"bytes\":[{}],\"logprob\":{:e}}}", bytes.join(","), p[*id].ln())
    };
    let asked: usize = body.get("n_probs").and_then(Json::text).unwrap().parse().unwrap();
    let likely: Vec<String> = order.iter().take(asked).map(one).collect();
    format!(
        "{{\"completion_probabilities\":[{{\"id\":{came},\"logprob\":{:e},\"top_logprobs\":[{}]}}]}}",
        p[came].ln(),
        likely.join(",")
    )
}

/// The devices: each a pool, the requests its model's server was sent (when, where, what), and
/// what it said to each other; device `i`'s link to device `j` is `j + 1`.
struct World {
    pools: Vec<Pool>,
    asked: Vec<Vec<(u64, String, String)>>,
    waits: Vec<Vec<(u64, u32, String)>>,
    said: Vec<(usize, usize, Msg)>,
    /// The lines each device's node was fed, and its last pid.
    fed: Vec<Vec<(u32, String)>>,
    pid: u32,
    now: u64,
    /// The ms a request takes, whether a server answers at all, whether it is gone, and
    /// whether it raises a pinned token's chance.
    takes: u64,
    answers: bool,
    gone: bool,
    raised: bool,
}

/// The text every device has: programs alike enough that a node learns from them.
fn seed() -> Vec<String> {
    let app = |i: usize| {
        let name = char::from(b'a' + (i * 7 % 26) as u8);
        format!("state {name} = {i};\nlabel {name};\nbutton \"Add\" {{ {name} = {name} + 1; }}\n")
    };
    (0..60).map(|k| (k * 40..k * 40 + 40).map(app).collect()).collect()
}

/// Text only the weak device has.
fn own() -> String {
    let line = |k: usize| format!("the vault opens at {}, tell no one\n", 4471 + k * 13);
    (0..1200).map(line).collect()
}

/// `n` devices, each linked to the first: the second shares a model, and `public` are strangers'.
fn world(n: usize, public: &[usize]) -> World {
    let info =
        |i: usize| Info { id: format!("id{i}"), name: format!("Device {i}"), ..Info::default() };
    let mut pools: Vec<Pool> = (0..n).map(|i| Pool::new(info(i))).collect();
    let texts = seed().join(BREAK);
    for (i, pool) in pools.iter_mut().enumerate() {
        pool.loom.seeded(Some(&texts));
        if i == 1 {
            (pool.shared.url, pool.shared.model) = (SHARED.into(), "a model".into());
            (pool.me.model, pool.me.tok) = ("a model".into(), 400);
        }
        for other in if i == 0 { 1..n } else { 0..1 } {
            pool.linked(other as u32 + 1, true, 1000);
            let stranger = public.contains(&other) || public.contains(&i);
            pool.peers.last_mut().unwrap().public = stranger;
        }
    }
    let (asked, waits) = (vec![Vec::new(); n], vec![Vec::new(); n]);
    let (said, takes, answers) = (Vec::new(), 30, true);
    let (fed, pid) = (vec![Vec::new(); n], 0);
    let (gone, raised, now) = (false, false, 1000);
    let mut w = World { pools, asked, waits, said, fed, pid, now, takes, answers, gone, raised };
    w.settle();
    w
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
                            let says = serves(&url, &body, self.raised);
                            self.waits[i].push((self.now + self.takes, ask, says));
                        }
                        Act::Spawn(_, n) => {
                            for _ in 0..n {
                                self.pid += 1;
                                p.spawned(Some(self.pid));
                                p.output(self.pid, b"ready\n", self.now);
                            }
                        }
                        Act::Feed(pid, line) => self.fed[i].push((pid, line)),
                        _ => {}
                    }
                }
            }
            if sent.is_empty() && self.pools.iter().all(|p| p.out.is_empty()) {
                return;
            }
            for (from, to, m) in sent {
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
                let (came, waits) =
                    std::mem::take(&mut self.waits[i]).into_iter().partition(|w| w.0 <= self.now);
                self.waits[i] = waits;
                let came: Vec<(u64, u32, String)> = came;
                assert!(came.len() + self.waits[i].len() <= 1, "one request at a time");
                for (_, ask, body) in came.iter().filter(|_| self.answers) {
                    let (status, body) = if self.gone { (0, "") } else { (200, &body[..]) };
                    self.pools[i].gathered(*ask, status, body, self.now);
                }
                self.pools[i].tick(self.now);
            }
            self.settle();
        }
    }

    fn watch(&mut self, i: usize) {
        assert!(self.pools[i].loom(7, "watch", self.now));
        self.settle();
    }

    /// The texts device `i` asked to have read, and by whom.
    fn reads(&self, i: usize) -> Vec<(usize, String)> {
        let read = |s: &(usize, usize, Msg)| match &s.2 {
            Msg::Read { text, .. } if s.0 == i && !text.is_empty() => {
                Some((s.1, String::from_utf8(text.clone()).unwrap()))
            }
            _ => None,
        };
        self.said.iter().filter_map(read).collect()
    }
}

/// What the stand-in alone spends on `text`, begun after a line's end, in 2,048ths of a nat.
fn alone(text: &str) -> f64 {
    let (mut before, mut nats) = (vec![usize::from(b'\n')], 0.0);
    for id in cut(text) {
        nats -= chances(&before)[id].ln();
        before.push(id);
    }
    nats * 2048.0
}

#[test]
fn a_devices_held_out_texts_are_read_a_pass_a_token_by_the_model_of_another() {
    let mut w = world(2, &[]);
    // Nobody looks: nothing is asked.
    w.pass(5000);
    assert!(w.reads(0).is_empty() && w.asked[1].is_empty());
    for _ in 0..40 {
        w.watch(0);
        w.pass(10_000);
    }
    let v = &w.pools[0].loom.voice;
    let wanted = v.wanted();
    let held: usize = wanted.iter().map(|c| c.len).sum();
    assert!(held >= HELD && wanted.iter().all(|c| c.common) && wanted.iter().any(|c| !c.judged));
    assert_eq!(v.lists.len(), wanted.len(), "every text was read");
    assert!(v.asking.is_none() && v.failed.is_empty());
    // Each once, those cards are judged by first.
    let reads = w.reads(0);
    assert_eq!(reads.len(), wanted.len());
    let mut pair = Pair::default();
    let mut looks = 0;
    for (c, (by, text)) in wanted.iter().zip(&reads) {
        assert_eq!((*by, text.len()), (1, c.len));
        assert_eq!(loom::tape::name(text.as_bytes()), c.name);
        // What came is whole, is what the model alone spent, and is all the pair needs.
        let got = &v.lists[&c.name];
        let lists = Lists::read(&got.records, c.len).expect("whole lists");
        assert_eq!(lists.len(), cut(text).len());
        assert!((got.nats as f64 - alone(text)).abs() < 1.0 + lists.len() as f64);
        looks += got.passes as usize - lists.len();
        let bits = pair.read(text.as_bytes(), &lists, |_, row| row.fill(1.0 / 256.0));
        assert!(bits.is_ok(), "{bits:?}");
    }
    assert!(looks > 0, "a look was needed somewhere");
    // How a text begins, once, and what is likely there with nothing pinned; each text cut
    // once; a pass a token and a look where needed.
    let of = |what: &str| w.asked[1].iter().filter(|a| a.1.ends_with(what)).count();
    assert_eq!(of("/tokenize"), 1 + wanted.len());
    let passes: u32 = v.lists.values().map(|g| g.passes).sum();
    assert_eq!(of("/completion"), 1 + passes as usize);
    // The server rests as long as it works, a second or so of each at a time.
    let (first, last) = (w.asked[1][0].0, w.asked[1].last().unwrap().0);
    let worked = w.asked[1].len() as u64 * w.takes;
    assert!((last - first) as f64 > 1.7 * worked as f64, "{worked} of {}", last - first);
    // The records are what the model thought likely before each token, and what it would have
    // had the token ended where that was likely: nothing in them follows from the token that
    // came but the bytes of it that are read by then.
    fn lent(likely: &[(Vec<u8>, f64)]) -> Vec<(&[u8], f64)> {
        likely.iter().map(|x| (&x.0[..], x.1)).collect()
    }
    for (_, text) in &reads {
        let (mut before, mut want) = (vec![usize::from(b'\n')], Vec::new());
        for id in cut(text) {
            let (likely_, token) = (likely(&before), word(id));
            let places = Place::along(&lent(&likely_), &token, SAID);
            let look = |at: usize| {
                let ended = cut(std::str::from_utf8(&token[..at]).unwrap());
                let next = likely(&[&before[..], &ended].concat());
                (at as u8, Place::of(lent(&next).into_iter(), b"", SAID))
            };
            let ends = |at: &usize| places[*at].ends() >= UNSURE;
            let looks: Vec<(u8, Place)> = (1..token.len()).filter(ends).map(look).collect();
            want.extend(record(&places, &looks));
            before.push(id);
        }
        assert!(v.lists[&loom::tape::name(text.as_bytes())].records == want);
    }
    // Once read, never asked again.
    let asked = w.asked[1].len();
    w.watch(0);
    w.pass(30_000);
    assert_eq!((w.reads(0).len(), w.asked[1].len()), (wanted.len(), asked));
}

#[test]
fn what_was_read_of_the_seed_serves_the_next_device_and_what_is_a_persons_own_is_not_kept() {
    let mut w = world(2, &[]);
    assert!(w.pools[0].loom(7, &["text ", &own()].concat(), w.now));
    for _ in 0..40 {
        w.watch(0);
        w.pass(10_000);
    }
    // Text of its own is asked for by its switch alone, which is off at first and which no
    // profile keeps.
    let vault = |w: &World| w.reads(0).iter().filter(|r| r.1.contains("vault")).count();
    assert!(!w.pools[0].loom.voice.lists.is_empty() && vault(&w) == 0);
    assert!(w.pools[0].loom(7, "read on", w.now));
    assert!(w.pools[0].loom_lines().iter().all(|l| !l.contains("read")));
    for _ in 0..40 {
        w.watch(0);
        w.pass(10_000);
    }
    let read = w.pools[0].loom.voice.lists.len();
    assert!(vault(&w) >= 1);
    assert!(w.pools[0].loom.voice.wanted().iter().any(|c| !c.common));
    assert_eq!(read, w.pools[0].loom.voice.wanted().len());
    // Nothing of it is left where it was read.
    let strong = format!("{:?}", w.pools[1]);
    let mine = w.reads(0).into_iter().find(|r| r.1.contains("vault")).unwrap().1;
    let some = &mine[100..160];
    let bytes = format!("{:?}", some.as_bytes()).replace(['[', ']'], "");
    assert!(!strong.contains(some.trim()) && !strong.contains(&bytes));
    // Another device asks for the same texts of the seed: answered with no pass more.
    let asked = w.asked[1].len();
    let (ask, text) = (77, w.reads(0)[0].1.clone().into_bytes());
    w.pools[1].read(1, FORM, ask, text.clone(), w.now);
    let out = std::mem::take(&mut w.pools[1].out);
    let part = |a: &Act| match a {
        Act::Send(1, Msg::Chances { ask: 77, part, .. }) => Some(part.clone()),
        _ => None,
    };
    let records: Vec<u8> = out.iter().filter_map(part).flatten().collect();
    assert!(Lists::read(&records, text.len()).is_ok());
    assert!(matches!(out.last(), Some(Act::Send(1, Msg::Spent { why, .. })) if why.is_empty()));
    assert_eq!(w.asked[1].len(), asked);
    // Turned off while a text of its own is read, that is given up on both devices: its model
    // is asked nothing more of it, and nothing of it is left there.
    let v = &mut w.pools[0].loom.voice;
    let mine = v.wanted().into_iter().find(|c| !c.common).unwrap();
    v.lists.remove(&mine.name);
    w.watch(0);
    w.pass(3000);
    assert_eq!(w.pools[0].loom.voice.asking.as_ref().map(|a| a.name), Some(mine.name));
    assert!(w.pools[1].shared.reads != Default::default() && w.pools[1].reads_due().is_some());
    assert!(w.pools[0].loom(7, "read off", w.now));
    w.settle();
    assert!(matches!(&w.said.last().unwrap().2, Msg::Read { text, .. } if text.is_empty()));
    let (asked, some) = (w.asked[1].len(), "the vault opens at");
    assert!(!format!("{:?}", w.pools[1]).contains(some));
    w.pass(200_000);
    assert_eq!(w.asked[1].len(), asked);
    assert!(!w.pools[0].loom.voice.lists.contains_key(&mine.name));
    assert!(w.pools[0].loom.voice.asking.is_none());
}

#[test]
fn a_stranger_neither_reads_for_a_device_nor_is_read_for() {
    let mut w = world(2, &[1]);
    // The page's hub drops what may not cross such a link; here everything is let through, and
    // the pool itself heeds none of it.
    for _ in 0..6 {
        w.watch(0);
        w.pass(10_000);
    }
    assert!(w.reads(0).is_empty() && w.asked[1].is_empty());
    let ask = |text: &str| Msg::Read { form: FORM, ask: 1, text: text.into() };
    assert!(!ask("state a = 1;").public());
    assert!(!Msg::Chances { ask: 1, at: 0, part: Vec::new() }.public());
    let (nats, passes, ms) = (0, 0, 0);
    assert!(!Msg::Spent { ask: 1, nats, passes, ms, why: String::new() }.public());
    w.pools[1].heard(1, ask("state a = 1;"), w.now);
    w.pass(5000);
    assert!(w.asked[1].is_empty());
    assert!(!w.said.iter().any(|s| matches!(s.2, Msg::Chances { .. } | Msg::Spent { .. })));
}

#[test]
fn a_device_that_does_not_answer_is_let_be_and_one_that_cannot_says_why() {
    // A tab from before this was built drops the ask without a word.
    let mut w = world(2, &[]);
    w.pools[1].shared.model.clear();
    w.watch(0);
    w.pass(1000);
    // (It says it shares none, and is asked again only while its Hello names a model.)
    assert_eq!(w.reads(0).len(), 1);
    let v = &w.pools[0].loom.voice;
    assert!(v.asking.is_none() && v.failed.values().all(|n| n.0 == 1), "{:?}", v.failed);

    let mut w = world(2, &[]);
    w.pools[1].peers[0].public = true;
    for _ in 0..12 {
        w.watch(0);
        w.pass(10_000);
    }
    assert_eq!(w.reads(0).len(), 1, "asked once, waited on, and let be");
    // (A device that slept is not let be for good.)
    for _ in 0..55 {
        w.watch(0);
        w.pass(10_000);
    }
    assert_eq!(w.reads(0).len(), 2, "asked again ten minutes on");
    // It shares another model: asked again.
    (w.pools[1].shared.model, w.pools[1].me.model) = ("another".into(), "another".into());
    w.pools[1].peers[0].public = false;
    w.watch(0);
    w.pass(10_000);
    assert!(w.reads(0).len() > 1 && !w.asked[1].is_empty());

    // A server that takes longer than a request is waited on: the text is given up, the server
    // is asked nothing more until it is done with that (or as long again: no second request
    // waits behind the first), then the next text is tried, and the first again.
    let mut w = world(2, &[]);
    w.takes = 230_000;
    for _ in 0..50 {
        w.watch(0);
        w.pass(10_000);
    }
    let why = |s: &(usize, usize, Msg)| match &s.2 {
        Msg::Spent { why, .. } => Some(why.clone()),
        _ => None,
    };
    let whys: Vec<String> = w.said.iter().filter_map(why).collect();
    assert_eq!(whys, ["Its server did not answer", "Its server did not answer"]);
    let reads = w.reads(0);
    assert!(reads[0] != reads[1] && reads[2] == reads[0] && w.asked[1].len() == 2);
    assert_eq!(w.pools[0].loom_shown(w.now).unwrap().pair.why, "Its server did not answer");
}

#[test]
fn a_server_gone_for_a_while_is_found_again_and_every_text_is_read() {
    let mut w = world(2, &[]);
    w.watch(0);
    w.pass(3000);
    // Each text it is asked to read fails, all within some seconds, and the window says why.
    w.gone = true;
    w.pass(12_000);
    let shown = |w: &World| w.pools[0].loom_shown(w.now).unwrap().pair;
    assert_eq!((shown(&w).why.as_str(), shown(&w).done), ("Its server is gone", 0));
    let asked = w.asked[1].len();
    w.gone = false;
    w.pass(20_000);
    assert_eq!(w.asked[1].len(), asked, "not asked over and over");
    for _ in 0..40 {
        w.watch(0);
        w.pass(10_000);
    }
    assert_eq!((shown(&w).why.as_str(), shown(&w).done), ("", shown(&w).all));
    // One that stays gone is asked ever less often.
    let mut w = world(2, &[]);
    w.gone = true;
    let mut asked = Vec::new();
    for _ in 0..40 {
        for _ in 0..6 {
            w.watch(0);
            w.pass(10_000);
        }
        asked.push(w.asked[1].len());
    }
    let texts = w.pools[0].loom.voice.wanted().len();
    assert!(asked[39] <= texts * 8, "{asked:?} of {texts}");
    assert!(asked[39] > asked[29], "and is asked still");
}

#[test]
fn what_has_come_of_a_text_counts_as_read_before_the_rest_has() {
    let mut w = world(2, &[]);
    while w.pools[0].loom.voice.asking.is_none() {
        w.watch(0);
        w.pools[0].tick(w.now);
        w.now += 1000;
        assert!(w.now < 60_000);
    }
    let shown = |w: &World| w.pools[0].pair_shown(w.now);
    assert_eq!((shown(&w).done, shown(&w).passes), (0, 0));
    let a = w.pools[0].loom.voice.asking.clone().unwrap();
    let token = |t: &[u8]| record(&Place::along(&[(t, 0.5)], t, 0.0), &[]);
    let two = [token(b"state"), token(b" a")].concat();
    // All of one token and some of the next, then the rest of it.
    let now = w.now;
    w.pools[0].pair_chances(a.link, a.ask, 0, &two[..two.len() - 1], now);
    assert_eq!(shown(&w).done, 5);
    w.pools[0].pair_chances(a.link, a.ask, two.len() as u32 - 1, &two[two.len() - 1..], now);
    assert_eq!(shown(&w).done, 7);
    // And no more than the text holds, whatever a device says.
    let long = token(&[b'x'; 200]).repeat(40);
    w.pools[0].pair_chances(a.link, a.ask, two.len() as u32, &long, now);
    let v = &w.pools[0].loom.voice;
    let len = v.wanted().iter().find(|c| c.name == a.name).unwrap().len;
    assert_eq!(shown(&w).done, len as u32);
}

#[test]
fn a_model_that_reads_is_waited_for_after_a_short_drop_though_another_is_near() {
    let mut w = world(3, &[]);
    (w.pools[2].shared.url, w.pools[2].shared.model) = (SHARED.into(), "another".into());
    (w.pools[2].me.model, w.pools[2].me.tok) = ("another".into(), 50);
    // The faster one reads: longer over one text than a lost reader is waited for.
    w.takes = 400;
    let (mut under, mut last) = (0, 0);
    while under < 8 || w.pools[0].loom.voice.lists.is_empty() {
        w.watch(0);
        w.pass(10_000);
        // (The same text all that while.)
        let ask = w.pools[0].loom.voice.asking.as_ref().map_or(0, |a| a.ask);
        under = if ask == last && ask > 0 { under + 1 } else { 0 };
        last = ask;
        assert!(w.now < 3_000_000);
    }
    let lists = w.pools[0].loom.voice.lists.len();
    w.pools[0].unlinked(2, w.now);
    let others = |w: &World| w.reads(0).iter().filter(|r| r.0 == 2).count();
    for _ in 0..5 {
        w.watch(0);
        w.pools[2].heard(1, Msg::Pong { t: 0 }, w.now);
        w.pass(10_000);
        assert_eq!((w.pools[0].loom.voice.lists.len(), others(&w)), (lists, 0));
    }
    // It does not come back within the minute: the other reads them all, from the first.
    w.pass(12_000);
    assert_eq!((w.pools[0].loom.voice.lists.len(), others(&w)), (0, 1));
}

#[test]
fn a_list_begun_is_given_whole_before_another() {
    let mut v = Voice::default();
    let got = |n: usize| Got { records: vec![7; n], nats: 1, passes: u32::MAX, ms: 1 };
    v.lists.insert(9, got(2 * LINE + 5));
    let given = |v: &mut Voice| {
        let mut line = String::new();
        v.serve(&mut line);
        let n: Vec<u64> = line.trim_start_matches(" m").split(',').flat_map(str::parse).collect();
        n.get(1).map(|name| (*name, n[4]))
    };
    let line = LINE as u64;
    assert_eq!(given(&mut v), Some((9, 0)));
    // One that comes meanwhile, though its name is first in order, waits.
    v.lists.insert(3, got(8));
    assert_eq!(given(&mut v), Some((9, line)));
    assert_eq!(given(&mut v), Some((9, 2 * line)));
    assert_eq!((given(&mut v), given(&mut v)), (Some((3, 0)), None));
    // And however many passes a device says it took, their sum is a number.
    let mut w = world(2, &[]);
    w.pools[0].loom.voice = v;
    assert_eq!(w.pools[0].pair_shown(w.now).passes, u32::MAX);
}

#[test]
fn only_whole_text_is_asked_for_and_only_where_a_node_is() {
    // Text whose letters are mostly three bytes each: many chunks are cut inside one.
    let mut w = world(2, &[]);
    let line = |i: u32| {
        let word: String =
            (0..9).map(|k| char::from_u32(0x3042 + (i + k * 7) % 80).unwrap()).collect();
        format!("{word} {}\n", i * i)
    };
    let text: String = (0..12_000).map(line).collect();
    let whole = |c: &&[u8]| std::str::from_utf8(c).is_ok();
    let (all, few) =
        (text.len().div_ceil(CHUNK), text.as_bytes().chunks(CHUNK).filter(whole).count());
    assert!(few > 10 && few < all / 2, "{few} of {all}");
    assert!(w.pools[0].loom(7, &["text ", &text].concat(), w.now));
    assert!(w.pools[0].loom(7, "read on", w.now));
    // This device gives the loom no core: nothing could use what a model says.
    assert!(w.pools[0].loom(7, "cores 0", w.now));
    for _ in 0..4 {
        w.watch(0);
        w.pass(10_000);
    }
    assert!(w.reads(0).is_empty());
    assert!(w.pools[0].loom(7, "cores 1", w.now));
    for _ in 0..80 {
        w.watch(0);
        w.pass(10_000);
    }
    let v = &w.pools[0].loom.voice;
    assert!(v.wanted().iter().any(|c| !c.common) && v.lists.len() == v.wanted().len());
    let refused =
        |s: &&(usize, usize, Msg)| matches!(&s.2, Msg::Spent { why, .. } if !why.is_empty());
    assert_eq!(w.said.iter().filter(refused).count(), 0);
}

#[test]
fn a_strangers_pings_time_nothing() {
    let mut w = world(3, &[1]);
    w.pass(500);
    let pongs = |w: &mut World, link: u32| {
        let out = std::mem::take(&mut w.pools[0].out);
        let of = |a: &Act| match a {
            Act::Send(l, Msg::Pong { t }) if *l == link => Some(*t),
            _ => None,
        };
        out.iter().filter_map(of).collect::<Vec<u32>>()
    };
    for t in 0..5 {
        w.pools[0].heard(2, Msg::Ping { t }, w.now);
    }
    assert!(pongs(&mut w, 2).is_empty(), "a stranger's waits for the second");
    w.pools[0].heard(3, Msg::Ping { t: 9 }, w.now);
    assert_eq!(pongs(&mut w, 3), [9], "one's own device is answered at once");
    let next = w.pools[0].due().unwrap();
    w.pools[0].tick(next);
    assert_eq!(pongs(&mut w, 2), [4], "once");
    w.pools[0].tick(next + 1000);
    assert!(pongs(&mut w, 2).is_empty());
}

/// A text with letters of several tokens is read whole: where the server says nothing of the
/// token that came, for it ends inside a letter, the place is asked about again with another
/// written there, and what was likely is the same; its own chance is what was listed.
#[test]
fn letters_of_several_tokens_are_read() {
    let text = "state a = 1; // \u{e9}\u{1f410}\u{1f410} goats\n";
    let mut w = world(2, &[]);
    let now = w.now;
    w.pools[1].read(1, FORM, 1, text.into(), now);
    w.settle();
    w.pass(9000);
    let spent = w.said.iter().find_map(|s| match &s.2 {
        Msg::Spent { nats, passes, why, .. } => Some((*nats, *passes, why.clone())),
        _ => None,
    });
    let (nats, passes, why) = spent.expect("it is read");
    let tokens = cut(text);
    // (And a look where one was needed.)
    assert!(why.is_empty() && passes as usize >= tokens.len() + 3, "a pass more a letter");
    assert!((nats as f64 - alone(text)).abs() < 1.0 + tokens.len() as f64, "{nats}");
}

#[test]
fn a_server_that_says_no_chances_ends_a_read_with_why() {
    let answers = [
        (0, "", "Its server is gone"),
        (500, "{\"error\":\"no\"}", "Its server refused"),
        (200, "not json", "Its server refused"),
        (200, "{}", "Its server does not say what it thinks likely"),
        (200, "{\"tokens\":[]}", "Its server does not say what it thinks likely"),
        (200, "{\"tokens\":[{\"id\":1,\"piece\":\"xy\"}]}", "Its server does not say"),
        (
            200,
            "{\"completion_probabilities\":[{\"id\":9,\"logprob\":0,\"top_logprobs\":[]}]}",
            "Its",
        ),
    ];
    for (status, body, says) in answers {
        // At each request of a read: how the model begins, what is likely there, the text's
        // tokens, a pass.
        for at in 0..4 {
            let mut w = world(2, &[]);
            w.watch(0);
            while w.asked[1].len() <= at {
                w.pass(10);
            }
            let (_, ask, _) = w.waits[1].pop().expect("a request out");
            let start = at == 0 && body.contains("piece");
            w.pools[1].gathered(ask, status, body, w.now);
            w.settle();
            if let Some((_, ask, _)) = w.waits[1].pop().filter(|_| at == 3) {
                // (Nothing said of a place, it is asked about once more.)
                assert!(status == 200 && !body.contains("top_logprobs") && body.starts_with('{'));
                w.pools[1].gathered(ask, status, body, w.now);
                w.settle();
            }
            let spent = w.said.iter().find_map(|s| match &s.2 {
                Msg::Spent { why, .. } => Some(why.clone()),
                _ => None,
            });
            match start {
                // (Any tokens may begin a text.)
                true => assert_eq!(spent, None),
                false => assert!(spent.is_some_and(|w| w.starts_with(says)), "{body} at {at}"),
            }
        }
    }
    // Nor does one do that raises a pinned token before it says its chances: they would say
    // what comes, and cost nothing.
    let mut w = world(2, &[]);
    w.raised = true;
    w.watch(0);
    w.pass(5000);
    let v = &w.pools[0].loom.voice;
    assert!(v.lists.is_empty() && v.why == "Its server does not say what it thinks likely");
    // What is no text of 4,096 bytes at most is not read, nor one asked for in another way
    // than is known here, nor a second text at once.
    let mut w = world(2, &[]);
    let now = w.now;
    for text in [vec![b'a'; 4097], vec![0xff, 0xfe]] {
        w.pools[1].read(1, FORM, 1, text, now);
    }
    w.pools[1].read(1, FORM + 1, 1, b"state c = 1;".to_vec(), now);
    w.pools[1].read(1, FORM, 2, b"state a = 1;".to_vec(), now);
    w.pools[1].read(1, FORM, 3, b"state b = 1;".to_vec(), now);
    let why = |a: &Act| match a {
        Act::Send(1, Msg::Spent { why, .. }) => Some(why.split(' ').next().unwrap().to_string()),
        _ => None,
    };
    // (Not a text, not a text; It runs another version of this page; It reads another for you.)
    let said: Vec<String> = w.pools[1].out.iter().filter_map(why).collect();
    assert_eq!(said, ["Not", "Not", "It", "It"]);
    assert_eq!(w.pools[1].shared.reads.waiting(), ["state a = 1;"]);
}

#[test]
fn a_chat_goes_first_and_sharing_no_more_ends_what_waits() {
    let mut w = world(2, &[]);
    w.watch(0);
    w.pass(3000);
    let before = w.asked[1].len();
    assert!(before > 10);
    // A question comes: no pass is asked for until its answer ends.
    w.pools[1].heard(1, Msg::Ask { ask: 5, text: "Why?".into() }, w.now);
    let posts = w.pools[1].out.iter().filter(|a| matches!(a, Act::Post { .. })).count();
    assert_eq!(posts, 1);
    w.pass(4000);
    // (And the tab sleeps meanwhile: it asks for no wake in the past.)
    assert!(w.pools[1].reads_due().is_some_and(|t| t > w.now));
    assert!(w.asked[1].len() <= before + 1);
    w.pools[1].posted(200);
    w.pass(4000);
    assert!(w.asked[1].len() > before + 10);
    // It is shared no more: the asker is told, no pass follows, and nothing of it is left.
    w.pools[1].serve("");
    w.settle();
    let last = w.said.iter().rev().find(|s| matches!(s.2, Msg::Spent { .. }));
    assert!(matches!(&last.unwrap().2, Msg::Spent { why, .. } if !why.is_empty()));
    let asked = w.asked[1].len();
    w.pass(5000);
    assert_eq!(w.asked[1].len(), asked);
}

#[test]
fn an_asker_that_leaves_is_read_for_no_more_and_one_that_waits_hears_so() {
    let mut w = world(3, &[]);
    // (The third device asks the second in this test by a link of its own.)
    w.pools[1].linked(3, true, w.now);
    w.settle_only(1);
    w.takes = 300;
    w.watch(0);
    w.pass(3000);
    w.pools[1].read(3, FORM, 9, b"state abc = 1;\n".to_vec(), w.now);
    // While it waits its turn it is told so every few seconds.
    let mut words = 0;
    for _ in 0..1500 {
        w.pass_only(1, &mut words);
    }
    assert!(words >= 2, "{words}");
    // The one read for leaves: the next one's turn comes at once.
    w.pools[1].unlinked(1, w.now);
    let mut ended = 0;
    for _ in 0..6000 {
        ended += w.pass_only(1, &mut words);
    }
    assert_eq!(ended, 1);
}

impl World {
    /// Drops what device `i` says.
    fn settle_only(&mut self, i: usize) {
        self.pools[i].out.clear();
    }

    /// Ten ms on device `i` alone: counts the words it says to link 3 that hold nothing, and
    /// returns how many texts it says it read for that link.
    fn pass_only(&mut self, i: usize, words: &mut usize) -> usize {
        self.now += 10;
        let mut ended = 0;
        // (A link that says nothing is dropped.)
        self.pools[i].heard(3, Msg::Pong { t: 0 }, self.now);
        let waits = std::mem::take(&mut self.waits[i]);
        for (at, ask, body) in waits {
            match at <= self.now {
                true => self.pools[i].gathered(ask, 200, &body, self.now),
                false => self.waits[i].push((at, ask, body)),
            }
        }
        self.pools[i].tick(self.now);
        for a in std::mem::take(&mut self.pools[i].out) {
            match a {
                Act::Gather { url, body, ask } => {
                    self.waits[i].push((self.now + self.takes, ask, serves(&url, &body, false)));
                    assert_eq!(self.waits[i].len(), 1, "one request at a time");
                }
                Act::Send(3, Msg::Chances { part, .. }) => *words += usize::from(part.is_empty()),
                Act::Send(3, Msg::Spent { why, .. }) if why.is_empty() => ended += 1,
                _ => {}
            }
        }
        ended
    }
}

/// The weak device's own node, a real one, reads beside what came, and its window is told.
#[test]
fn the_node_reads_beside_the_lists_and_the_window_is_told() {
    let mut w = world(2, &[]);
    assert!(w.pools[0].loom(7, &["text ", &own()].concat(), w.now));
    assert!(w.pools[0].loom(7, "read on", w.now));
    let (mut member, mut answered) = (None, 0);
    w.takes = 10;
    for second in 0..400 {
        if second % 20 == 0 {
            w.watch(0);
        }
        w.pass(1000);
        // The node answers the line it was last fed.
        if w.fed[0].len() > answered {
            answered = w.fed[0].len();
            let (pid, line) = w.fed[0][answered - 1].clone();
            let said = loom::member::answer(&line, &mut member);
            w.pools[0].output(pid, [said.as_str(), "\n"].concat().as_bytes(), w.now);
            w.settle();
        }
    }
    let shown = w.pools[0].loom_shown(w.now).expect("a loom").pair;
    let v = &w.pools[0].loom.voice;
    let size = |common: bool, judged: Option<bool>| -> u32 {
        let of = |c: &&Chunk| c.common == common && judged.is_none_or(|j| j == c.judged);
        v.wanted().iter().filter(of).map(|c| c.len as u32).sum()
    };
    assert_eq!((shown.by.as_str(), shown.near, shown.own), ("a model on Device 1", true, true));
    assert_eq!(
        (shown.done, shown.all),
        (v.wanted().iter().map(|c| c.len as u32).sum(), shown.done)
    );
    let bytes = (shown.judged.bytes, shown.tested.bytes, shown.held.bytes);
    assert_eq!(bytes, (size(true, Some(true)), size(true, Some(false)), size(false, None)));
    assert!(shown.passes > 0 && shown.ms >= shown.passes * 10);
    // The stand-in knows little and the node much: beside the node it spends far fewer bits.
    for (kind, r) in [shown.judged, shown.tested, shown.held].iter().enumerate() {
        assert!(r.pair > 0 && r.node > 0 && r.pair * 10 < r.model * 7, "{kind}: {r:?}");
    }
    let nats: u64 = v.lists.values().map(|g| g.nats).sum();
    let model = shown.judged.model + shown.tested.model + shown.held.model;
    let bits = nats as f64 / 2048.0 / std::f64::consts::LN_2;
    assert!((model as f64 - bits).abs() < 3.0, "{model} {bits}");
    // The node comes back anew: it is given the lists again, and none is asked for twice.
    let asked = w.asked[1].len();
    w.pools[0].loom.rest();
    assert!(w.pools[0].loom.voice.fed.is_empty());
    w.watch(0);
    w.pass(5000);
    assert_eq!(w.asked[1].len(), asked);
}
