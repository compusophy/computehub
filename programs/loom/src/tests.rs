use tiny::{Model, Trainer};

use crate::card::Body;
use crate::method::Method;
use crate::node::{SHAPES, shape};
use crate::tape::{Use, role};
use crate::{Card, Limits, Node, Tape, mix};

/// Texts alike enough to learn from, each its own chunk.
fn texts(n: usize) -> Vec<String> {
    let lines = |i: usize| {
        format!(
            "// Counter {i}: two buttons change one number.\nstate total{i} = {i};\nlabel \
             total{i};\nbutton \"Add\" {{ total{i} = total{i} + {}; }}\nbutton \"Reset\" {{ \
             total{i} = {i}; }}\n",
            i % 7 + 1
        )
    };
    (0..n).map(lines).collect()
}

fn net(seed: u64) -> Model {
    Model::new(shape(SHAPES[0]), seed).expect("a shape of the ladder")
}

fn card(seed: u64) -> Card {
    let model = Model::new(shape(SHAPES[0]), seed).expect("a shape of the ladder");
    Card { parent: 7, maker: "a maker".into(), steps: 3, body: Body::Net(model) }
}

const LIMITS: Limits = Limits { most: 30_000, keep: 2, judge: 8000 };

#[test]
fn a_card_travels_whole_or_not_at_all() {
    let c = card(1);
    let bytes = c.bytes();
    assert_eq!(Card::read(&bytes, 30_000), Some(c.clone()));
    assert_eq!(c.name(), Card::read(&bytes, 30_000).map_or(0, |c| c.name()));
    assert_ne!(c.name(), card(2).name());
    // Too big for the node asked, cut short, or a byte changed: no card.
    assert_eq!(Card::read(&bytes, 1_000), None);
    assert_eq!(Card::read(&bytes[..bytes.len() - 1], 30_000), None);
    let mut bent = bytes.clone();
    bent[bytes.len() / 2] ^= 1;
    assert_eq!(Card::read(&bent, 30_000), None);
}

#[test]
fn a_chunks_use_follows_from_its_name() {
    let mut tape = Tape::default();
    for t in texts(200) {
        tape.add(t.as_bytes());
    }
    assert_eq!(tape.chunks.len(), 200);
    let count = |u| tape.of(u).count();
    assert!(count(Use::Judge) > 5 && count(Use::Test) > 5 && count(Use::Learn) > 100);
    assert!(tape.chunks.keys().all(|&n| crate::tape::name(&tape.chunks[&n]) == n));
    assert_eq!(role(8), Use::Judge);
    // The same text again is nothing new.
    assert!(tape.add(texts(1)[0].as_bytes()).is_empty());
}

#[test]
fn the_mix_beats_its_best_card_where_cards_know_different_things() {
    // One card knows the first half of the text, the other the second.
    let a: Vec<f32> = (0..400).map(|t| if t < 200 { 0.9 } else { 0.01 }).collect();
    let b: Vec<f32> = (0..400).map(|t| if t < 200 { 0.01 } else { 0.9 }).collect();
    let (alone, both) = (mix::bits(&[&a]), mix::bits(&[&a, &b]));
    assert!(both < 0.2 * alone, "{both} of {alone}");
    // A card mixed with itself reads as it does alone; one that knows nothing costs little.
    assert!((mix::bits(&[&a, &a]) - alone).abs() < 1e-6);
    let blank = vec![1.0 / 257.0; 400];
    assert!(mix::bits(&[&a, &blank]) < alone * 1.02);
}

#[test]
fn a_node_only_gets_better_and_a_neighbor_keeps_what_helps() {
    let mut a = Node::new("a", LIMITS, 1, 2);
    for t in texts(160) {
        a.learn(t.as_bytes());
    }
    let mut last = a.bits().0;
    for _ in 0..6 {
        let kept = a.work(30);
        let now = a.bits().0;
        assert!(if kept { now < last } else { now == last }, "{kept}: {last} to {now}");
        last = now;
    }
    assert!(a.kept.len() <= LIMITS.keep);

    // A neighbor that holds only text to judge by: its counts know nothing, so a trained card
    // saves it bits, and it credits the card's maker.
    let mut b = Node::new("b", LIMITS, 2, 2);
    for (_, chunk) in a.tape.of(Use::Judge) {
        b.learn(chunk);
    }
    let before = b.bits().0;
    let mut t = Trainer::new(net(5), 2);
    let windows = a.tape.windows(Use::Learn, 64, 400);
    for step in 0..150 {
        let batch: Vec<Vec<u32>> =
            (0..8).map(|k| windows[(8 * step + k) % windows.len()].clone()).collect();
        t.step(&batch, 2e-3, 1.0);
    }
    let trained = Card { parent: 0, maker: "a".into(), steps: 150, body: Body::Net(t.model) };
    assert!(b.hear(trained.clone()));
    assert!(b.bits().0 < 0.9 * before);
    assert!(b.ledger["a"] > 0.0 && b.news(0).count() == 1);
    // Heard again it is nothing new, and a card that knows nothing is refused.
    assert!(!b.hear(trained));
    assert!(!b.hear(card(9)));
    assert_eq!(b.kept.len(), 1);
}

#[test]
fn a_member_learns_trains_and_says_what_it_keeps() {
    use crate::member::{Member, answer, hex, unhex};
    let numbers = |out: &str| -> Vec<u64> {
        out.split(' ').take(6).map(|w| w.parse().expect("six numbers first")).collect()
    };
    // Its first line names it and brings text: learned, not trained on yet.
    let mut a: Option<Member> = None;
    let mut line = format!("5 7 w{}", hex(b"id0 A"));
    for t in texts(160) {
        line += &format!(" t{}", hex(t.as_bytes()));
    }
    let n = numbers(&answer(&line, &mut a));
    assert_eq!((n[0], n[5]), (0, 0));
    assert!(n[1] == n[3] && n[1] > 0 && n[2] > 1000 && n[4] > 10_000, "{n:?}");
    // Then it trains, as many steps as it is told, and offers its line every OFFER of them.
    let mut made = Vec::new();
    for _ in 0..5 {
        let out = answer("40 8", &mut a);
        assert_eq!(numbers(&out)[0], 40);
        made.extend(out.split(' ').filter_map(|w| w.strip_prefix('c')).filter_map(unhex));
    }
    // Asked to write, it answers with a text: begun as given, gone on by its own mix, ended
    // at a line's end; the same for the same seed.
    let asked = format!("0 11 s{}", hex(b"state "));
    let text = |out: &str| out.split(' ').find_map(|w| w.strip_prefix('s')).and_then(unhex);
    let wrote = text(&answer(&asked, &mut a)).expect("a text");
    assert!(wrote.starts_with(b"state ") && wrote.ends_with(b"\n"), "{wrote:?}");
    assert!(wrote.len() > 20 && wrote.len() <= 6 + crate::member::WRITE);
    assert_eq!(text(&answer(&asked, &mut a)), Some(wrote));
    assert_eq!(text(&answer("0 12", &mut a)), None, "unasked, it writes nothing");
    let node = &a.as_ref().expect("a member").node;
    assert_eq!((node.who.as_str(), node.steps()), ("id0 A", 200));
    // Any card it told is its own, whole, and one it keeps or kept.
    for bytes in &made {
        assert_eq!(Card::read(bytes, 80_000).expect("a card").maker, "id0 A");
    }
    // A member that holds only text to judge by cannot train; given a trained card it keeps
    // it, names it and credits its maker, and does not tell it as its own.
    let mut b: Option<Member> = None;
    let mut line = format!("5 9 w{}", hex(b"id1 B"));
    for (_, chunk) in node.tape.of(Use::Judge) {
        line += &format!(" t{}", hex(chunk));
    }
    assert_eq!(numbers(&answer(&line, &mut b))[4], 0);
    let mut t = Trainer::new(net(5), 1);
    let windows = node.tape.windows(Use::Learn, 64, 400);
    for step in 0..150 {
        let batch: Vec<Vec<u32>> =
            (0..8).map(|k| windows[(8 * step + k) % windows.len()].clone()).collect();
        t.step(&batch, 2e-3, 1.0);
    }
    let body = Body::Net(t.model);
    let trained = Card { parent: 0, maker: "id0 A".into(), steps: 150, body };
    let out = answer(&format!("5 10 c{}", hex(&trained.bytes())), &mut b);
    let n = numbers(&out);
    assert!(n[0] == 0 && n[1] < n[3], "it trained nothing and reads better than its counts");
    let kept = format!(" k{:016x},{:016x},150,{},{},", trained.name(), 0, 23_040, hex(b"id0 A"));
    assert!(out.contains(&kept), "{out}");
    assert!(out.contains(&format!(",{}", hex(b"id0 A"))) && out.contains(" l"));
    assert!(!out.contains(" c"));
    // Bytes that are no card, or no hex, are passed over; a name said later is its name.
    let out = answer(&format!("5 11 c00ff czz t w{}", hex(b"77 B")), &mut b);
    assert!(out.contains(&kept));
    assert_eq!(b.as_ref().expect("a member").node.who, "77 B");
}

#[test]
fn the_window_shows_the_node_and_asks_for_what_is_tapped() {
    use crate::view::{CORES, FREE, PUBLIC, View};
    use uiwire::pool::{Loom, Snap};
    use uiwire::{Event, Node, Request};
    // The window is a column in a scroller: its texts.
    let texts = |f: &uiwire::Frame| {
        let [Node::Scroll { children, .. }] = &f.nodes[..] else { panic!("a scroller") };
        let [Node::Col { children, .. }] = &children[..] else { panic!("a column") };
        let text = |n: &Node| match n {
            Node::Text { text, .. } => Some(text.clone()),
            _ => None,
        };
        children.iter().filter_map(text).collect::<Vec<_>>().join("\n")
    };
    let asks = |f: &uiwire::Frame| -> Vec<String> {
        let what = |r: &Request| match r {
            Request::Colony { what } => Some(what.clone()),
            _ => None,
        };
        f.requests.iter().filter_map(what).collect()
    };
    let mut v = View::default();
    // Text it is given goes on in parts that end between characters.
    v.feed(&["\u{e9}".repeat(40_000)]);
    let parts = asks(&v.frame());
    assert_eq!(parts.len(), 2);
    assert!(parts.iter().all(|p| p.starts_with("loom text \u{e9}")));
    assert_eq!(parts.iter().map(|p| p.len() - "loom text ".len()).sum::<usize>(), 80_000);
    // What the pool says of the loom is shown.
    let card = |name, parent, maker: &str| uiwire::pool::Card {
        name,
        parent,
        maker: maker.into(),
        steps: 2500,
        params: 75_120,
        method: String::new(),
    };
    let way = |name, parent, method: &str| uiwire::pool::Card {
        name,
        parent,
        maker: "id1 Laptop".into(),
        method: method.into(),
        ..Default::default()
    };
    let loom = Loom {
        on: true,
        cores: 1,
        bits: 45_352,
        counts: 50_287,
        judged: 31_597,
        learned: 1_498_072,
        steps: 2600,
        cards: vec![
            card(1, 0, "id0 Desk"),
            card(2, 1, "id1 Laptop"),
            card(3, 9, "id0 Desk"),
            way(4, 0, "word@here"),
            way(5, 4, "last1+word@here"),
        ],
        ledger: vec![("id0 Desk".into(), 3000), ("id1 Laptop".into(), 1000)],
        ..Loom::default()
    };
    let me = uiwire::pool::Device { id: "id0".into(), ..Default::default() };
    let snap = Snap { at: 5, devices: vec![me], loom: Some(loom), ..Snap::default() };
    assert!(v.event(&Event::Pool { data: snap.encode() }));
    let shown = texts(&v.frame());
    for said in [
        "1.435 bits a byte",
        "Counting alone reads the same text at 1.592: the cards save 9.9%",
        "Learning from 1,498,072 bytes \u{b7} training a card, 2,600 steps so far",
        "This device \u{b7} 75,120 weights \u{b7} 2,500 steps \u{b7} from nothing",
        "Laptop \u{b7} 75,120 weights \u{b7} 2,500 steps \u{b7} grown from This device's",
        "grown from an earlier card",
        "Laptop \u{b7} a way to look: word@here",
        "Laptop \u{b7} a way to look: last1+word@here \u{b7} changed from word@here",
        "This device \u{b7} 3,000 bits",
        "Laptop \u{b7} 1,000 bits",
    ] {
        assert!(shown.contains(said), "{said}: {shown}");
    }
    // Taps ask the pool, and the window says it shows every so often.
    assert!(v.event(&Event::Click { id: FREE }) && v.event(&Event::Click { id: CORES }));
    assert!(v.event(&Event::Tick { ms: 0 }) && v.event(&Event::Click { id: PUBLIC }));
    assert!(v.event(&Event::Click { id: crate::view::SHARE }));
    let asked = asks(&v.frame());
    let all = ["loom free on", "loom cores 0", "loom watch", "loom public on", "loom share on"];
    assert_eq!(asked, all);
    // A beginning typed and Write tapped, or Enter: the pool is asked for a text, the button
    // says so until the text shown is another, and the text is shown as it was written.
    use crate::view::{BEGIN, WRITE};
    let button = |f: &uiwire::Frame| {
        let [Node::Scroll { children, .. }] = &f.nodes[..] else { panic!("a scroller") };
        let [Node::Col { children, .. }] = &children[..] else { panic!("a column") };
        let rows = children.iter().filter_map(|n| match n {
            Node::Row { children, .. } => Some(children),
            _ => None,
        });
        let label = |n: &Node| match n {
            Node::Button { id: WRITE, label, .. } => Some(label.clone()),
            _ => None,
        };
        rows.flatten().find_map(label)
    };
    let wrote = |text: &str| {
        let loom = Loom { on: true, judged: 100, bits: 150, counts: 200, ..Loom::default() };
        let loom = Loom { wrote: text.into(), ..loom };
        Snap { at: 7, loom: Some(loom), ..Snap::default() }.encode()
    };
    assert!(v.event(&Event::Pool { data: wrote("") }));
    assert_eq!(button(&v.frame()).as_deref(), Some("Write"));
    assert!(v.event(&Event::Change { id: BEGIN, version: 1, text: "fn ".into() }));
    assert!(v.event(&Event::Click { id: WRITE }));
    let f = v.frame();
    assert_eq!(
        (asks(&f), button(&f).as_deref()),
        (vec!["loom write fn ".to_string()], Some("Writing"))
    );
    assert!(v.event(&Event::Pool { data: wrote("fn scene() {\n  label total;\n") }));
    let f = v.frame();
    assert!(
        texts(&f).contains("What it writes\nfn scene() {\n  label total;\n\n"),
        "{}",
        texts(&f)
    );
    assert!(texts(&f).contains("\nNot a whole program: "), "the language's word on it");
    assert_eq!(button(&f).as_deref(), Some("Write"));
    assert!(v.event(&Event::Submit { id: BEGIN }));
    assert_eq!(asks(&v.frame()), ["loom write fn "]);
    // Joined, it says how many other people's devices it is linked to, and what crosses.
    let joined = Loom { on: true, public: true, strangers: 2, ..Loom::default() };
    let snap = Snap { at: 6, loom: Some(joined), ..Snap::default() };
    assert!(v.event(&Event::Pool { data: snap.encode() }));
    let shown = texts(&v.frame());
    assert!(shown.contains("Linked to 2 other devices. This tab then links"), "{shown}");
    assert!(v.event(&Event::Click { id: PUBLIC }));
    assert_eq!(asks(&v.frame()), ["loom public off"]);
    assert!(!v.event(&Event::Click { id: 77 }));
}

#[test]
fn a_method_is_a_few_bytes_and_one_name_however_it_is_written() {
    let m = Method::parse("word+last2+word+depth@tape").expect("a method");
    assert_eq!(m.text(), "last2+word+depth@tape");
    assert_eq!(Method::parse(&m.text()), Some(m.clone()));
    for no in ["", "word", "word@", "word@moon", "wyrd@tape", "last9@tape", "skip5.1@tape"] {
        assert_eq!(Method::parse(no), None, "{no}");
    }
    assert_eq!(Method::parse("last1+last2+last3+last4+last5@here"), None, "five parts");
    assert!(Method::seeds().len() >= 8);
    // As a card it travels in a few bytes, whole or not at all, and only as it writes itself.
    let card = Card { parent: 3, maker: "id0 A".into(), steps: 0, body: Body::Method(m) };
    let bytes = card.bytes();
    assert!(bytes.len() < 64 && Card::read(&bytes, 0) == Some(card.clone()));
    assert_eq!((card.params(), card.net().is_none()), (0, true));
    let other = [&bytes[..bytes.len() - 21], b"word+last2+depth@tape"].concat();
    assert_eq!(Card::read(&other, 0), None, "its parts out of order");
    // Changed by chance it is still a method, and not always the same one.
    let mut rng = tiny::Rng::new(4);
    let m = card.method().expect("a method");
    let kinds: std::collections::BTreeSet<String> =
        (0..40).map(|_| m.changed(&mut rng).text()).collect();
    assert!(kinds.len() > 10 && kinds.iter().all(|t| Method::parse(t).is_some()));
}

#[test]
fn a_method_knows_what_the_text_it_reads_already_said() {
    // A name that no other text has, written again and again: plain counts cannot know it,
    // the names already written can.
    // (No applang program: the lab's corpus takes up every one it finds in the repo.)
    let text = "set zxqvkw to 1\nshow zxqvkw\nadd zxqvkw to zxqvkw twice\nshow zxqvkw\n";
    let window = crate::tape::tokens(text.as_bytes());
    let base = vec![1.0 / 257.0; text.len()];
    let bits = |p: &[f32]| mix::bits(&[p]);
    let here = Method::parse("word@here").expect("a method");
    let read = here.chances(&Default::default(), std::slice::from_ref(&window), &base);
    assert_eq!(read.len(), text.len());
    assert!(bits(&read) < 0.8 * bits(&base), "{} of {}", bits(&read), bits(&base));
    // One that looks at all the text learned from knows what that text knows, on any device.
    let tape = Method::parse("word+last1@tape").expect("a method");
    let learned: Vec<Vec<u8>> = texts(60).into_iter().map(String::into_bytes).collect();
    let counts = tape.count(learned.iter());
    assert!(counts.len() > 50);
    let unseen = crate::tape::tokens(texts(61)[60].as_bytes());
    let base = vec![1.0 / 257.0; unseen.len() - 1];
    let read = tape.chances(&counts, std::slice::from_ref(&unseen), &base);
    assert!(bits(&read) < 0.3 * bits(&base));
    // Where it has seen nothing, it says what the plain counts say.
    let blank = tape.chances(&Default::default(), std::slice::from_ref(&unseen), &base);
    assert_eq!(blank, base);
}

#[test]
fn a_node_keeps_a_method_that_saves_it_bits_and_passes_it_on() {
    // Texts whose names differ: the names already written are worth knowing.
    let named = |i: usize| {
        let name: String =
            (0..6).map(|k| char::from(b'a' + ((i * 7 + k * 11) % 26) as u8)).collect();
        format!(
            "state {name}{i} = {i};\nlabel {name}{i};\nbutton \"Add\" {{ {name}{i} = {name}{i} + 1; }}\n"
        )
    };
    let mut a = Node::new("a", LIMITS, 1, 1);
    (0..200).for_each(|i| a.learn(named(i).as_bytes()));
    let before = a.bits().0;
    let kept = (0..12).filter(|_| a.propose()).count();
    assert!(kept >= 1 && a.bits().0 < 0.9 * before, "{kept} kept: {} of {before}", a.bits().0);
    assert!(a.kept.iter().all(|k| k.card.method().is_some()) && a.kept.len() <= LIMITS.keep);
    // A neighbor with its own text fills the method with what its own text knows.
    let mut b = Node::new("b", LIMITS, 2, 1);
    (200..400).for_each(|i| b.learn(named(i).as_bytes()));
    let before = b.bits().0;
    let told: Vec<Card> = a.news(0).cloned().collect();
    assert!(told.iter().map(|c| c.bytes().len()).sum::<usize>() < 200);
    assert!(told.into_iter().filter(|c| b.hear(c.clone())).count() >= 1);
    assert!(b.bits().0 < 0.95 * before && b.ledger["a"] > 0.0);
}

/// A text of words, marks, brackets, quotes, indents, tabs and lines short and long, the same
/// for the same seed: nothing in particular, with everything a way of looking looks at.
fn soup(seed: u64) -> Vec<u8> {
    const WORDS: [&str; 12] = [
        "alpha",
        "be",
        "Gamma9",
        "d",
        "_e",
        "zeta_long_name",
        "x1",
        "IF",
        "then",
        "42",
        "q",
        "wyrm",
    ];
    const MARKS: [&str; 16] =
        [" ", " ", " ", "(", ")", "[", "]", "{", "}", "\"", ", ", ";", "\n", "\n  ", "\n\t", " = "];
    let mut rng = tiny::Rng::new(seed);
    let mut out = String::new();
    while out.len() < 900 {
        out += WORDS[rng.below(WORDS.len())];
        for _ in 0..1 + rng.below(2) {
            out += MARKS[rng.below(MARKS.len())];
        }
    }
    out.into_bytes()
}

#[test]
fn a_method_as_a_look_gives_every_byte_the_same_chance() {
    let learned: Vec<Vec<u8>> = (0..30).map(soup).collect();
    let judged = [crate::tape::tokens(&soup(100)), crate::tape::tokens(&soup(101))];
    let base = vec![0.01; judged.iter().map(|w| w.len() - 1).sum()];
    // Every part alone and each seed, in both places; then methods by chance.
    let mut methods = Method::seeds();
    for part in [
        "last1", "last3", "last8", "skip1.1", "skip2.2", "skip4.4", "skip1.8", "skip4.8",
        "skip3.6", "skip4.7", "word", "prev", "first", "line", "indent", "column", "depth",
        "quote", "mark",
    ] {
        methods.extend(["tape", "here"].map(|at| Method::parse(&format!("{part}@{at}")).unwrap()));
    }
    let mut rng = tiny::Rng::new(9);
    let mut m = methods[0].clone();
    for _ in 0..150 {
        m = m.changed(&mut rng);
        methods.push(m.clone());
    }
    let mut long = 0;
    for m in &methods {
        let Some(look) = m.look() else {
            long += 1;
            continue;
        };
        let card = Card { parent: 0, maker: String::new(), steps: 0, body: Body::Look(look) };
        let way = crate::way::Way::of(&card).expect("a way of looking");
        let (mine, its) = (m.count(learned.iter()), way.count(learned.iter()));
        assert_eq!(mine.len(), its.len(), "{}", m.text());
        let (a, b) = (m.chances(&mine, &judged, &base), way.chances(&its, &judged, &base));
        assert!(a == b, "{} is not {}", m.text(), card.text().unwrap_or_default());
        assert!(a != base, "{} saw nothing", m.text());
    }
    assert!(long * 20 < methods.len(), "{long} of {} too long to be looks", methods.len());
}

#[test]
fn a_look_is_a_card_that_travels_only_as_it_writes_itself() {
    let text = "word = wordy ? mix(word, b) : 0; see word, back(1) @here";
    let look = look::Look::parse(text).expect("a look");
    let card = Card { parent: 3, maker: "id0 A".into(), steps: 0, body: Body::Look(look) };
    let bytes = card.bytes();
    assert!(bytes.len() < 100 && Card::read(&bytes, 0) == Some(card.clone()));
    assert_eq!((card.params(), card.text().as_deref(), card.method()), (0, Some(text), None));
    let head = &bytes[..bytes.len() - text.len()];
    // Written another way, with a register nothing sees, past a limit, or no look: no card.
    for no in [
        "word=wordy?mix(word,b):0;see word,back(1)@here",
        "word = wordy ? mix(word, b) : 0; idle = b; see word, back(1) @here",
        "see back(1), back(2), back(3), back(4), back(5) @here",
        "word = wordy ? mix(word, b) : 0; see word, b @here",
        "see nothing",
    ] {
        assert!(
            look::Look::parse(no).is_err()
                || Card::read(&[head, no.as_bytes()].concat(), 0).is_none(),
            "{no}"
        );
    }
    // It reads a text as the method it is like does: the names already written are known.
    let said = "set zxqvkw to 1\nshow zxqvkw\nadd zxqvkw to zxqvkw twice\nshow zxqvkw\n";
    let window = crate::tape::tokens(said.as_bytes());
    let base = vec![1.0 / 257.0; said.len()];
    let way = crate::way::Way::of(&card).expect("a way of looking");
    let read = way.chances(&Default::default(), std::slice::from_ref(&window), &base);
    assert!(mix::bits(&[&read]) < 0.8 * mix::bits(&[&base]));
}

#[test]
fn a_node_that_changes_looks_keeps_programs_and_passes_them_on() {
    let named = |i: usize| {
        let name: String =
            (0..6).map(|k| char::from(b'a' + ((i * 7 + k * 11) % 26) as u8)).collect();
        format!(
            "state {name}{i} = {i};\nlabel {name}{i};\nbutton \"Add\" {{ {name}{i} = {name}{i} + 1; }}\n"
        )
    };
    let mut a = Node::new("a", Limits { keep: 6, ..LIMITS }, 1, 1);
    a.looks = true;
    (0..200).for_each(|i| a.learn(named(i).as_bytes()));
    let before = a.bits().0;
    let kept = (0..60).filter(|_| a.propose()).count();
    assert!(kept >= 2 && a.bits().0 < 0.9 * before, "{kept} kept: {} of {before}", a.bits().0);
    let looks: Vec<String> =
        a.kept.iter().filter(|k| k.card.look().is_some()).filter_map(|k| k.card.text()).collect();
    assert!(!looks.is_empty(), "past the seeds, what it keeps is programs");
    // A neighbor that changes only methods runs them as they come, on its own text.
    let mut b = Node::new("b", LIMITS, 2, 1);
    (200..400).for_each(|i| b.learn(named(i).as_bytes()));
    let before = b.bits().0;
    let told: Vec<Card> = a.news(0).cloned().collect();
    assert!(told.iter().all(|c| c.bytes().len() <= 512));
    assert!(told.into_iter().filter(|c| b.hear(c.clone())).count() >= 1);
    assert!(b.bits().0 < 0.95 * before && b.ledger["a"] > 0.0);
    // The same seed, the same looks: nothing here draws from anything but the node's seed.
    let mut again = Node::new("a", Limits { keep: 6, ..LIMITS }, 1, 1);
    again.looks = true;
    (0..200).for_each(|i| again.learn(named(i).as_bytes()));
    (0..60).for_each(|_| _ = again.propose());
    let texts = |n: &Node| n.kept.iter().filter_map(|k| k.card.text()).collect::<Vec<_>>();
    assert_eq!(texts(&again), texts(&a));
}

/// `cargo test --release -p compusophy-loom -- --ignored --nocapture how_long`: what a count of
/// the seed text costs, for a method, the look it is, and a look the dice made.
#[test]
#[ignore]
fn how_long_a_count_takes() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/tape/seed.txt");
    let text = std::fs::read(path).expect("the seed text");
    let texts: Vec<Vec<u8>> = text.chunks(4096).map(<[u8]>::to_vec).collect();
    let time = |name: &str, card: &Card| {
        let way = crate::way::Way::of(card).expect("a way of looking");
        let start = std::time::Instant::now();
        let counts = way.count(texts.iter());
        println!(
            "{:>7.1} ms, {:>6} sights: {name}",
            start.elapsed().as_secs_f64() * 1e3,
            counts.len()
        );
    };
    let card = |body| Card { parent: 0, maker: String::new(), steps: 0, body };
    for m in [
        "last2@tape",
        "last3+depth@tape",
        "word+last1@tape",
        "prev+word@tape",
        "last3+first+depth+mark@tape",
        "line@tape",
    ] {
        let m = Method::parse(m).expect("a method");
        time(&m.text(), &card(Body::Method(m.clone())));
        time("  as a look", &card(Body::Look(m.look().expect("a look"))));
    }
    let made = "word = wordy ? mix(word, b) : 0; depth = open ? min(depth + 1, 255) : close ? max(depth, 1) - 1 : depth; r = !wordy ? mix(r, b) : 0; r2 = b == ':' ? 0 : wordy && !word ? r : r2; last = last << 8 | b; see r, r2, last, min(depth, 15) @tape";
    time("a look the dice made", &card(Body::Look(look::Look::parse(made).expect("a look"))));
    // The machine alone: every sight of the text, nothing counted.
    let look = look::Look::parse(made).expect("a look");
    let code = look::Code::new(&look);
    let start = std::time::Instant::now();
    let mut sum = 0u64;
    for t in &texts {
        let mut m = look::Machine::new(&code);
        for at in 0..t.len() {
            sum = sum.wrapping_add(m.sight(t, at));
            m.step(t, at);
        }
    }
    println!(
        "{:>7.1} ms: its machine alone, {} steps a byte ({sum})",
        start.elapsed().as_secs_f64() * 1e3,
        code.cost()
    );
}

#[test]
fn the_loom_writes_by_the_mix_it_reads_by() {
    // Texts with names of their own, as a node learns them, with a network and ways kept.
    let named = |i: usize| {
        let name: String =
            (0..6).map(|k| char::from(b'a' + ((i * 7 + k * 11) % 26) as u8)).collect();
        format!(
            "state {name}{i} = {i};\nlabel {name}{i};\nbutton \"Add\" {{ {name}{i} = {name}{i} + 1; }}\n"
        )
    };
    let mut node = Node::new("a", Limits { keep: 6, ..LIMITS }, 3, 1);
    node.looks = true;
    (0..200).for_each(|i| node.learn(named(i).as_bytes()));
    assert!(node.hear(card(5)) || node.work(30) || !node.kept.is_empty() || node.propose());
    (0..40).for_each(|_| _ = node.propose());
    let kinds = |n: &Node| {
        let looks = n.kept.iter().filter(|k| k.card.look().is_some()).count();
        (looks, n.kept.iter().filter(|k| k.card.method().is_some()).count())
    };
    assert!(kinds(&node).0 + kinds(&node).1 >= 2, "ways of looking kept: {:?}", kinds(&node));
    // A text it has not seen: the bits a writer spends, given it a byte at a time, are the
    // bits the node's mix spends reading it.
    let unseen = named(977);
    let window = crate::tape::tokens(unseen.as_bytes());
    let windows = std::slice::from_ref(&window);
    let base = node.counted(windows);
    let read: Vec<Vec<f32>> = node.kept.iter().map(|k| node.chances(k, windows, &base)).collect();
    let mut cards: Vec<&[f32]> = vec![&base];
    cards.extend(read.iter().map(Vec::as_slice));
    let reading = mix::bits(&cards);
    let mut w = node.writer();
    let writing: f64 = unseen.bytes().map(|b| w.push(b)).sum();
    assert!((writing - reading).abs() < 1e-3 * reading, "{writing} written, {reading} read");
    assert_eq!(w.text(), unseen.as_bytes());
    // Every next token has a chance, and they are all the chance there is.
    let spread = w.spread();
    assert!(spread.len() == crate::VOCAB && spread.iter().all(|p| *p > 0.0));
    assert!((spread.iter().sum::<f32>() - 1.0).abs() < 0.01, "{}", spread.iter().sum::<f32>());
    // Begun as its texts begin, it goes on as they go: the likeliest byte each time writes
    // lines of the kind it learned, in the words it learned.
    let mut w = node.writer();
    let begun = "state zebra9 = 9;\nlabel ";
    begun.bytes().for_each(|b| _ = w.push(b));
    let mut rng = tiny::Rng::new(1);
    (0..60).for_each(|_| _ = w.draw(0.0, &mut rng));
    let wrote = String::from_utf8_lossy(&w.text()[begun.len()..]).into_owned();
    let learned = ["state ", "label ", "button "].iter().any(|word| wrote.contains(word));
    assert!(learned && wrote.contains(";\n") && wrote.is_ascii(), "{wrote}");
    // By chance it is another text each time, and the same for the same seed.
    let by_chance = |seed: u64, node: &mut Node| {
        let (mut w, mut rng) = (node.writer(), tiny::Rng::new(seed));
        (0..80).for_each(|_| _ = w.draw(1.0, &mut rng));
        w.text().to_vec()
    };
    assert_eq!(by_chance(7, &mut node), by_chance(7, &mut node));
    assert_ne!(by_chance(7, &mut node), by_chance(8, &mut node));
}

#[test]
fn counts_add_and_travel_and_a_node_takes_what_a_neighbor_lends() {
    use crate::card::Table;
    use crate::way::Way;
    // Two devices' texts, and a look. Counts add: what one counted, lent to the other and
    // folded into its own, gives every byte the chance that counting both texts gives it.
    let (mine, theirs): (Vec<Vec<u8>>, Vec<Vec<u8>>) =
        ((0..12).map(soup).collect(), (50..62).map(soup).collect());
    let look = look::Look::parse("see prev, last & 255 @tape").expect("a look");
    let bare = Card { parent: 0, maker: "b".into(), steps: 0, body: Body::Look(look.clone()) };
    let way = Way::of(&bare).expect("a way of looking");
    let both = way.count(mine.iter().chain(&theirs));
    let (mut own, lent) = (way.count(mine.iter()), way.count(theirs.iter()));
    let whole = Table::of(&lent, usize::MAX).expect("counts as a card carries them");
    assert!(
        whole.len() > 1000 && whole.len() < 40 * lent.len(),
        "{} for {}",
        whole.len(),
        lent.len()
    );
    own.fold(&whole.counts);
    let judged = [crate::tape::tokens(&soup(200))];
    let base = vec![0.01; judged[0].len() - 1];
    assert!(way.chances(&own, &judged, &base) == way.chances(&both, &judged, &base));
    assert_eq!(own.len(), both.len());
    // Cut to a size, the sights seen most often are the ones lent.
    let part = Table::of(&lent, whole.len() / 4).expect("fewer counts");
    assert!(part.len() <= whole.len() / 4 && part.counts.len() * 2 < lent.len());
    // The card travels whole or not at all, and only for a look that reads all the text.
    let card = Card { parent: 9, maker: "id1 B".into(), steps: 0, body: Body::Lent(look, whole) };
    let bytes = card.bytes();
    assert!(Card::read(&bytes, 0) == Some(card.clone()));
    assert_eq!(card.text().as_deref().map(|t| &t[..9]), Some("lent word"));
    assert_eq!(Card::read(&bytes[..bytes.len() - 1], 0), None, "cut short");
    let twice = [&bytes[..], &bytes[bytes.len() - 11..]].concat();
    assert!(Card::read(&twice, 0).is_none(), "a sight said twice");
    let here = look::Look::parse("see prev @here").expect("a look");
    let table = Table::of(&lent, 4000).expect("counts");
    let no = Card { parent: 0, maker: String::new(), steps: 0, body: Body::Lent(here, table) };
    assert_eq!(Card::read(&no.bytes(), 0), None, "a look that reads only the text at hand");
}

#[test]
fn a_node_reads_better_for_what_its_neighbors_lend_and_credits_them() {
    // Three devices, each with text about ten words of its own: what a word means is said
    // only in its owner's text, and the text every device judges by speaks of all thirty.
    let told = |i: usize| {
        let owner = i % 3;
        let line = |j: usize| {
            let word = owner * 10 + (i / 3 + j * 7) % 10;
            let syllable = |k: usize| ["ka", "to", "mi", "ren", "sol", "va", "du"][k % 7];
            let (a, b, c) = (syllable(word), syllable(word * 3 + 1), syllable(word * 5 + 2));
            format!("w{word}x means {a}{b}{c} {}\n", word * 37 % 100)
        };
        (owner, (0..5).map(line).collect::<String>())
    };
    let limits = Limits { keep: 6, ..LIMITS };
    let node = |who: &str, seed: u64, me: usize| {
        let mut n = Node::new(who, limits, seed, 1);
        n.looks = true;
        n.bare();
        (0..900).for_each(|i| {
            let (owner, text) = told(i);
            let learns = role(crate::tape::name(text.as_bytes())) == Use::Learn;
            if !learns || owner == me {
                n.learn(text.as_bytes());
            }
        });
        (0..30).for_each(|_| _ = n.propose());
        n
    };
    let (mut a, mut b, mut c) = (node("a", 1, 0), node("b", 2, 1), node("c", 3, 2));
    // They tell each other the ways they keep: each fills them with its own text.
    for card in b.news(0).chain(c.news(0)).cloned().collect::<Vec<_>>() {
        a.hear(card);
    }
    let alone = a.bits().0;
    // Then b and c lend their counts for the ways they keep, and a takes what helps.
    let (told_b, told_c) = (b.told.len(), c.told.len());
    assert!(b.lend(64 << 10) > 0 && c.lend(64 << 10) > 0);
    assert_eq!(b.lend(64 << 10), 0, "a look is lent for once");
    let lent: Vec<Card> = b.news(told_b).chain(c.news(told_c)).cloned().collect();
    assert!(lent.iter().all(|card| card.lent().is_some() && card.bytes().len() <= 66 << 10));
    let taken = lent.iter().filter(|card| a.hear((*card).clone())).count();
    let with = a.bits().0;
    assert!(taken >= 2 && with < 0.8 * alone, "{taken} taken: {with} of {alone}");
    assert!(a.ledger["b"] > 0.0 && a.ledger["c"] > 0.0, "{:?}", a.ledger);
    // What it took it tells on, whole, as the lender made it; its own it lends apart.
    let passed: Vec<Card> = a.news(0).filter(|card| card.lent().is_some()).cloned().collect();
    assert!(passed.iter().all(|card| lent.contains(card)) && !passed.is_empty());
    let own = a.told.len();
    assert!(a.lend(64 << 10) > 0 && a.news(own).all(|card| card.maker == "a"));
    // A node never takes back what it lent, and new text counts with what was lent.
    assert!(!lent.iter().any(|card| b.hear(card.clone()) && card.maker == "b"));
    let before = a.bits().0;
    a.learn(told(9000).1.as_bytes());
    assert!(a.bits().0 > 0.0 && a.bits().0 < 1.2 * before);
}

#[test]
fn the_looks_dice_found_are_looks_and_a_node_begins_with_them() {
    use crate::node::{FINDER, FOUND};
    let looks: Vec<look::Look> = FOUND.iter().filter_map(|t| look::Look::parse(t).ok()).collect();
    assert_eq!(looks.len(), FOUND.len(), "each one parses");
    assert!(looks.iter().all(|l| l.fits() && l.tidy() == *l));
    let texts: std::collections::BTreeSet<String> = looks.iter().map(look::Look::text).collect();
    assert_eq!(texts.len(), FOUND.len(), "no two are one look");
    // As cards they travel, and to a stranger: none is past what a public link takes.
    let card = |l: &look::Look| Card {
        parent: 0,
        maker: FINDER.into(),
        steps: 0,
        body: Body::Look(l.clone()),
    };
    assert!(
        looks
            .iter()
            .all(|l| Card::read(&card(l).bytes(), 0).is_some() && card(l).bytes().len() <= 512)
    );
    // A node that changes looks tries them after the known methods; one told not to, never.
    let named = |i: usize| {
        let name: String =
            (0..6).map(|k| char::from(b'a' + ((i * 7 + k * 11) % 26) as u8)).collect();
        format!(
            "state {name}{i} = {i};\nlabel {name}{i};\nbutton \"Add\" {{ {name}{i} = {name}{i} + 1; }}\n"
        )
    };
    let node = |bare: bool| {
        let mut n = Node::new("a", Limits { keep: 8, ..LIMITS }, 1, 1);
        n.looks = true;
        if bare {
            n.bare();
        }
        (0..200).for_each(|i| n.learn(named(i).as_bytes()));
        (0..10 + FOUND.len()).for_each(|_| _ = n.propose());
        n
    };
    let (with, without) = (node(false), node(true));
    let found = |n: &Node| n.kept.iter().filter(|k| k.card.maker == FINDER).count();
    assert!(found(&with) >= 1 && found(&without) == 0, "{} kept", found(&with));
    assert!(with.ledger.get(FINDER).is_some_and(|bits| *bits > 0.0));
}

#[test]
fn what_a_node_writes_is_held_to_the_language_where_it_begins_as_a_program() {
    use crate::member::{WRITE, wrote};
    use applang_syntax::prefix::{Lex, parses};
    let named = |i: usize| {
        let name: String =
            (0..6).map(|k| char::from(b'a' + ((i * 7 + k * 11) % 26) as u8)).collect();
        format!(
            "state {name}{i} = {i};\nlabel {name}{i};\nbutton \"Add\" {{ {name}{i} = {name}{i} + 1; }}\n"
        )
    };
    let mut node = Node::new("a", Limits { keep: 6, ..LIMITS }, 3, 1);
    node.looks = true;
    (0..300).for_each(|i| node.learn(named(i).as_bytes()));
    (0..30).for_each(|_| _ = node.propose());
    // From nothing, and from the first words of a program: what it writes parses whole, by
    // the language's own parser, whatever the dice.
    let whole = |text: &[u8]| {
        let (mut lex, text) = (Lex::default(), std::str::from_utf8(text).expect("plain text"));
        lex.feed(text.as_bytes()) && parses(text, &lex, true)
    };
    let begins = [(1, ""), (2, ""), (3, "state "), (4, "label "), (5, "state k = 2;\nbutton ")];
    for (seed, begin) in begins {
        let text = wrote(&mut node, begin.as_bytes(), seed);
        let shown = String::from_utf8_lossy(&text).into_owned();
        assert!(text.starts_with(begin.as_bytes()) && text.len() > begin.len(), "{shown}");
        assert!(text.len() <= begin.len() + WRITE && whole(&text), "{shown}");
        assert_eq!(wrote(&mut node, begin.as_bytes(), seed), text, "the same dice, the same text");
    }
    // Begun as no program begins, it is held to nothing, and still writes.
    let free = wrote(&mut node, b"))) so it goes ", 6);
    assert!(free.len() > 20 && !whole(&free));
}
