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

mod beside;
mod weave;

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
    let snap =
        Snap { at: 5, devices: vec![me.clone()], loom: Some(loom.clone()), ..Snap::default() };
    // Once the node has said its figure: what its weave reads, beside its cards' plain mix and
    // counting alone, each rate by its own bytes. Before, the mix's, as below.
    let figured = Loom { read: 39_000, read_judged: 31_000, ..loom };
    let figured = Snap { at: 4, devices: vec![me], loom: Some(figured), ..Snap::default() };
    assert!(v.event(&Event::Pool { data: figured.encode() }));
    let shown = texts(&v.frame());
    assert!(shown.starts_with("1.258 bits a byte\n"), "{shown}");
    let small = "Counting alone reads the same text at 1.592, its cards' plain mix at 1.435: the \
                 weave saves 21.0%";
    assert!(shown.contains(small) && shown.contains("reads and writes by a weave"), "{shown}");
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

#[test]
fn a_card_that_goes_the_moment_it_comes_was_not_kept_and_no_one_is_credited_for_it() {
    let (strong, weak) = ("see last & 16777215, min(depth, 15) @here", "see prev @tape");
    let weak = || Card { maker: "w".into(), ..sent(weak) };
    let node = |keep: usize| {
        let mut n = Node::new("n", Limits { keep, ..LIMITS }, 1, 1);
        (0..200).for_each(|i| n.learn(&named(i)));
        assert!(n.hear(sent(strong)));
        n
    };
    // With room for both, the weaker way of looking is kept beside the stronger: it saves the
    // node bits past what the rule asks, and its maker is credited with them.
    let mut two = node(2);
    let (bits, told) = (two.bits().0, two.told.len());
    assert!(two.hear(weak()) && two.bits().0 < bits && two.kept.len() == 2);
    assert!(two.ledger["w"] > 0.0 && two.told.len() == told + 1);
    // With room for one it passes the same rule, and is the card the node would miss least: it
    // goes at once. The node holds what it held and reads as it read, so nothing was kept (it
    // said one was), no one saved it anything (its maker was credited), and nothing is told.
    let mut one = node(1);
    let (bits, told, held) = (one.bits().0, one.told.len(), one.kept[0].name);
    assert!(!one.hear(weak()), "a card it does not hold was not kept");
    assert_eq!((one.bits().0, one.kept.len(), one.kept[0].name), (bits, 1, held));
    assert!(!one.ledger.contains_key("w") && one.told.len() == told, "{:?}", one.ledger);
    // The other way round, the stronger takes the weaker one's place and is credited.
    let mut one = Node::new("n", Limits { keep: 1, ..LIMITS }, 1, 1);
    (0..200).for_each(|i| one.learn(&named(i)));
    assert!(one.hear(weak()) && one.hear(sent(strong)));
    assert_eq!((one.kept.len(), one.kept[0].name), (1, held));
    assert!(one.ledger["id9 A stranger"] > 0.0 && one.news(0).count() == 1);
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
fn a_look_cannot_choose_where_its_counts_sit() {
    // A stranger's look that undoes the hash a table once placed sights by: it sees j times the
    // inverse of that hash's multiplier, j the last five and a half bytes read, so every sight's
    // home was place 0 and the table one run, each sight added walking all those before it (a
    // 220-byte card froze a device's loom for minutes over its own text). Where a table puts a
    // sight is no look's to choose now: its runs stay short whatever the look sees.
    let text = "last = last << 8 | b; see ((last & 17592186044415) * 17428512612931826493 - 1 ^ \
                (last & 17592186044415) * 17428512612931826493 - 1 >> 32) * \
                17428512612931826493 ^ 2654435769 @tape";
    let card = sent(text);
    assert_eq!(card.text().as_deref(), Some(text), "it writes itself, so a node would hear it");
    let way = crate::way::Way::of(&card).expect("a way of looking");
    let learned: Vec<Vec<u8>> = (0..16).map(soup).collect();
    let counts = way.count(learned.iter());
    assert!(counts.len() > 1000, "{} sights", counts.len());
    assert!(counts.longest_run() < 64, "a run of {} in {}", counts.longest_run(), counts.len());
    // What it counts is the same however the table placed it: each sight, what followed it.
    let again = way.count(learned.iter());
    assert_eq!(counts.bytes(usize::MAX), again.bytes(usize::MAX));
}

#[test]
fn counts_past_their_room_take_up_the_same_sights_however_tables_placed_them() {
    use crate::method::{Counts, SIGHTS};
    let mut full = Counts::default();
    (0..SIGHTS as u64 - 10).for_each(|i| full.add(i, 1));
    // Two tables of the same hundred sights, each placed by its own chance and filled in
    // another order: folded into one with room for ten, the same ten are taken up.
    let (mut a, mut b) = (Counts::default(), Counts::default());
    for i in 0..100 {
        a.add(1 << 40 | i, 2);
        b.add(1 << 40 | (99 - i), 2);
    }
    let (mut x, mut y) = (full.clone(), full);
    x.fold(&a);
    y.fold(&b);
    assert_eq!((x.len(), y.len()), (SIGHTS, SIGHTS));
    assert!(x.bytes(usize::MAX) == y.bytes(usize::MAX));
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
    // A text it has not seen: the bits a writer's mix spends, given it a byte at a time, are
    // the bits the node's mix spends reading it; and the bits its weave spends, the weave's.
    let unseen = named(977);
    let window = crate::tape::tokens(unseen.as_bytes());
    let windows = std::slice::from_ref(&window);
    let base = node.counted(windows);
    let read: Vec<Vec<f32>> = node.kept.iter().map(|k| node.chances(k, windows, &base)).collect();
    let mut cards: Vec<&[f32]> = vec![&base];
    cards.extend(read.iter().map(Vec::as_slice));
    let reading = mix::bits(&cards);
    let mut w = node.writer();
    let (mut mixed, mut woven) = (0.0, 0.0);
    for b in unseen.bytes() {
        mixed -= f64::from(w.mixed()[usize::from(b)]).log2();
        woven += w.push(b);
    }
    assert!((mixed - reading).abs() < 1e-3 * reading, "{mixed} written, {reading} read");
    assert_eq!(w.text(), unseen.as_bytes());
    // Every next byte has a chance, the end of the text none, and they are all there is.
    let spread = w.spread();
    assert!(spread.len() == crate::VOCAB && spread[..256].iter().all(|p| *p > 0.0));
    assert!(spread[256] == 0.0 && (spread.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    let mixed = w.mixed();
    assert!((mixed.iter().sum::<f32>() - 1.0).abs() < 0.01, "{}", mixed.iter().sum::<f32>());
    assert_eq!(woven.to_bits(), node.reads_of(windows)[0].0.to_bits());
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
    // the language's own parser, whatever the dice. (Text that is no text is no program.)
    let whole = |text: &[u8]| {
        let Ok(text) = std::str::from_utf8(text) else { return false };
        let mut lex = Lex::default();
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
    // Begun as no program begins, it is held to nothing, and still writes, and what it
    // writes is text: bytes no card expects are never drawn.
    for seed in 6..14 {
        let free = wrote(&mut node, b"))) so it goes ", seed);
        let shown = String::from_utf8_lossy(&free).into_owned();
        assert!(free.len() > 20 && !whole(&free), "{shown}");
        let plain = |b: &u8| b.is_ascii_graphic() || b" \n\t".contains(b);
        assert!(std::str::from_utf8(&free).is_ok() && free.iter().all(plain), "{shown:?}");
    }
}

#[test]
fn a_gift_is_text_and_who_gave_it_and_travels_whole_or_not_at_all() {
    use crate::gift::{GIFT, Gift, fits, named};
    let text = soup(1);
    let gift = Gift::new("id7 A giver", &text).expect("a text may be given");
    let bytes = gift.bytes();
    assert_eq!(Gift::read(&bytes), Some(gift.clone()));
    assert_eq!(gift.name(), named(&bytes));
    // Another giver's gift of the same text is another gift, and another text's is too.
    assert_ne!(gift.name(), Gift::new("id8 B", &text).expect("a gift").name());
    assert_ne!(gift.name(), Gift::new("id7 A giver", &soup(2)).expect("a gift").name());
    // A giver's name is cut to a card maker's, at a character.
    let long = Gift::new(&"\u{e9}".repeat(60), &text).expect("a gift");
    assert_eq!(long.maker.chars().count(), crate::card::NAME / 2);
    assert_eq!(Gift::read(&long.bytes()), Some(long));
    // Only text may be given: none, too much, a byte that is no character's, a control
    // character (a line's end and a tab are text).
    let long = |with: &[u8]| [with, &[b'a'; 300][..]].concat();
    assert!(fits(&long(b"a\n\tb")) && !fits(b"") && !fits(&[b' '; 300]));
    assert!(!fits(&vec![b'a'; GIFT + 1]) && !fits(&[b'a'; crate::gift::LEAST - 1]));
    assert!(fits(&[b'a'; crate::gift::LEAST]) && fits(&vec![b'a'; GIFT]));
    assert!(!fits(&long(&[b'a', 0xff])) && !fits(&long(b"a\0b")));
    assert!(!fits(&long(b"a\x1bb")) && !fits(&long(b"a\rb")));
    assert_eq!(Gift::new("x", &long(b"a\0b")), None);
    // Bytes that are no gift: another mark, cut inside the name, a name too long, a name with
    // a control character, a text that may not be given.
    let no = |bytes: &[u8]| assert_eq!(Gift::read(bytes), None, "{bytes:?}");
    no(b"LOM1\x01ab");
    no(&bytes[..8]);
    no(&[b"GFT1\x29".as_slice(), &[b'n'; 41], b"text"].concat());
    no(&[b"GFT1\x02a\n".as_slice(), &text].concat());
    no(b"GFT1\x01a");
    no(b"GFT1\x01atoo short a text to give");
    no(&[b"GFT1\x01a".as_slice(), &text, b"\0"].concat());
    // One chunk in four is held out by every device: a text of such chunks teaches no one.
    let teaches = (0..40).filter(|s| Gift::teaches(&soup(*s))).count();
    assert!((20..40).contains(&teaches), "{teaches}");
}

#[test]
fn a_node_keeps_a_given_text_it_can_read_and_never_judges_by_it() {
    use crate::gift::Gift;
    use crate::node::Taken;
    let mut node = Node::new("n", LIMITS, 3, 1);
    (0..160).for_each(|s| node.learn_public(&soup(s)));
    while node.kept.len() < 2 {
        node.propose();
    }
    let (before, judged) = node.bits();
    let learned = node.learned();
    let gift = |text: &[u8]| Gift::new("id9 A giver", text).expect("a text");
    // Text of the kind the node reads: kept, where any device could learn from it.
    let given: Vec<Gift> = (500..540).map(|s| gift(&soup(s))).collect();
    let weighed = node.weigh(&given[0].text).or_else(|| node.weigh(&given[1].text));
    let weighed = weighed.or_else(|| node.weigh(&given[2].text)).expect("one teaches");
    assert!(weighed.worst < 1.6 && weighed.alone < 0.2 && weighed.together < 0.02, "{weighed:?}");
    let kept: Vec<&Gift> = given.iter().filter(|g| node.take(g) == Taken::Kept).collect();
    let teach = given.iter().filter(|g| Gift::teaches(&g.text)).count();
    assert_eq!(kept.len(), teach, "every text of its kind that teaches is kept");
    assert!(kept.len() >= 20 && node.gifts.len() == kept.len());
    assert!(node.learned() > learned + 20 * 900);
    // It learns from them and never judges by them: the judged text is the same bytes.
    let (after, same) = node.bits();
    assert_eq!(same, judged);
    assert!(after != before);
    // The same gift again is refused: nothing new in it.
    assert_eq!(node.take(kept[0]), Taken::Refused);
    // Noise, and one letter over and over, read at several times the node's own rate.
    let mut rng = tiny::Rng::new(5);
    let noise: Vec<u8> = (0..1500).map(|_| b' ' + rng.below(95) as u8).collect();
    assert!(node.weigh(&noise).is_none_or(|w| w.like() > 2.5));
    assert_eq!(node.take(&gift(&noise)), Taken::Refused);
    assert_eq!(node.take(&gift(&[b'a'; 1500])), Taken::Refused);
    // Noise padded with text the node reads easily: all of it reads well enough, a stretch
    // of it does not, and it is refused.
    let padded = (600..).map(soup).find_map(|text| {
        let padded = [&text[..], &text[..], &text[..], &noise[..600]].concat();
        let w = node.weigh(&padded).filter(|_| Gift::teaches(&padded))?;
        Some((padded, w))
    });
    let (padded, w) = padded.expect("one teaches");
    assert!(w.like() < w.worst && w.worst > crate::node::LIKE, "{w:?}");
    assert_eq!(node.take(&gift(&padded)), Taken::Refused);
    // And noise in a chunk every device holds out, which no one would learn from, before
    // text of the node's kind: all of a gift is read, whatever each chunk of it is for.
    let ridden = (0u64..).find_map(|k| {
        let noise: Vec<u8> =
            (0..4096).map(|i| b' ' + ((i * 7 + k as usize * 13) % 95) as u8).collect();
        let text = [&noise[..], &soup(650 + k)[..]].concat();
        let rides = !Gift::teaches(&noise) && Gift::teaches(&text);
        rides.then_some(text)
    });
    let ridden = ridden.expect("one such");
    let w = node.weigh(&ridden).expect("its last chunk teaches");
    assert!(w.bytes < 1000 && w.worst > crate::node::LIKE, "{w:?}");
    assert_eq!(node.take(&gift(&ridden)), Taken::Refused);
    // The text the node judges by, a byte in thirty-one changed: it reads like the node's
    // own, and tells it what it holds out.
    let held: Vec<Vec<u8>> = node.tape.of(Use::Judge).map(|c| c.1.clone()).collect();
    let near = |text: &[u8]| -> Vec<u8> {
        text.iter().enumerate().map(|(i, b)| if i % 31 == 30 { b'x' } else { *b }).collect()
    };
    let mut told = 0;
    for text in held.iter().map(|t| near(t)).filter(|t| Gift::teaches(t)).take(4) {
        let w = node.weigh(&text).expect("it teaches");
        assert!(w.alone > crate::node::TELLS, "{w:?}");
        assert_eq!(node.take(&gift(&text)), Taken::Refused);
        told += 1;
    }
    assert!(told >= 2);
    // A gift forgotten is taken out of the counts exactly: all forgotten, the node reads as
    // it did before any was given.
    let names: Vec<u64> = node.gifts.keys().copied().collect();
    assert!(names.iter().all(|n| node.forget(*n)) && !node.forget(names[0]));
    assert_eq!(node.learned(), learned);
    let (again, _) = node.bits();
    assert!((again - before).abs() < 1e-6 * before, "{again} {before}");
    // A text a gift brought that the node then gets as its own stays when the gift is
    // forgotten: nothing of it is taken out.
    let twin = kept[1].clone();
    assert_eq!(node.take(&twin), Taken::Kept);
    let with = node.learned();
    node.learn(&twin.text);
    assert_eq!(node.learned(), with, "it was held already");
    // (Its own from now on, it is among what the node's cards are judged by.)
    let bits = node.bits().0;
    assert!(node.forget(twin.name()));
    assert_eq!(node.learned(), with, "its own now");
    assert!((node.bits().0 - bits).abs() < 1e-6 * bits);
}

#[test]
fn a_member_keeps_or_refuses_a_gift_and_forgets_one_when_told() {
    use crate::gift::{Gift, named};
    use crate::member::{answer, hex};
    let mut member = None;
    let text: String = (0..160).map(|s| format!(" p{}", hex(&soup(s)))).collect();
    answer(&format!("1 1 w{}{text}", hex(b"id1 A")), &mut member);
    let learned = |m: &Option<crate::member::Member>| m.as_ref().map_or(0, |m| m.node.learned());
    let before = learned(&member);
    let gifts: Vec<Vec<u8>> = (500..512)
        .filter(|s| Gift::teaches(&soup(*s)))
        .map(|s| Gift::new("id2 B", &soup(s)).expect("a gift").bytes())
        .collect();
    let noise = Gift::new("id2 B", &[b'q'; 1200]).expect("a gift").bytes();
    // (A node told the same text is its own, not every device's, has nothing to judge a
    // gift by, and keeps none: a gift is never judged by a device's own text.)
    let mut own = None;
    answer(&format!("1 1 w{}{}", hex(b"id1 A"), text.replace(" p", " t")), &mut own);
    let said = answer(&format!("1 2 g{}", hex(&gifts[0])), &mut own);
    assert!(said.contains(&format!(" g{:016x},0", named(&gifts[0]))), "{said}");
    let line: String = gifts.iter().chain([&noise]).map(|g| format!(" g{}", hex(g))).collect();
    let said = answer(&format!("1 2{line} gzz g{}", hex(b"no gift")), &mut member);
    // Each gift's word: its name, and whether it was kept; what is no gift is refused.
    for g in &gifts {
        assert!(said.contains(&format!(" g{:016x},1", named(g))), "{said}");
    }
    assert!(said.contains(&format!(" g{:016x},0", named(&noise))));
    assert!(said.contains(&format!(" g{:016x},0", named(b"no gift"))));
    assert!(said.starts_with("0 "), "a line that brings a gift trains nothing: {said}");
    assert!(learned(&member) > before + gifts.len() * 800);
    // One forgotten and given again in the same line is kept: it forgets first.
    let with = learned(&member);
    let said = answer(&format!("1 3 g{} x{:016x}", hex(&gifts[0]), named(&gifts[0])), &mut member);
    assert!(said.contains(&format!(" g{:016x},1", named(&gifts[0]))), "{said}");
    assert_eq!(learned(&member), with);
    // Told to forget them all, it learns from what it did before.
    let forget: String = gifts.iter().map(|g| format!(" x{:016x}", named(g))).collect();
    answer(&format!("1 3{forget} x00 xzz"), &mut member);
    assert_eq!(learned(&member), before);
}

#[test]
fn the_window_lists_the_texts_to_give_and_gives_one_only_when_its_person_is_sure() {
    use crate::gift::{Gift, named};
    use crate::view::{GIVE, HOLD, Listed, NO, STOP, SURE, View};
    use uiwire::pool::{Loom, Snap};
    use uiwire::{Event, Node, Request};
    let string = |s: u64| String::from_utf8(soup(s)).expect("text");
    let teaches = |s: &u64| Gift::teaches(&soup(*s));
    let (app, held) = ((0..).find(teaches).map(string), (0..).find(|s| !teaches(s)).map(string));
    let (app, held) = (app.expect("one teaches"), held.expect("one is held out"));
    let mut v = View::default();
    v.files = vec![Listed::new("apps/todo.app", "", &app), Listed::new("notes.txt", "", &held)];
    let shown = |v: &mut View, loom: Loom| {
        let loom = Loom { on: true, judged: 100, bits: 150, counts: 200, ..loom };
        let snap = Snap { at: 7, loom: Some(loom), ..Snap::default() };
        assert!(v.event(&Event::Pool { data: snap.encode() }));
    };
    // Every text and button of the window, in order; and what it asks the pool.
    fn all(nodes: &[Node], out: &mut Vec<(u32, String)>) {
        for n in nodes {
            match n {
                Node::Scroll { children, .. }
                | Node::Col { children, .. }
                | Node::Row { children, .. } => all(children, out),
                Node::Text { text, .. } => out.push((0, text.clone())),
                Node::Button { id, label, .. } => out.push((*id, label.clone())),
                _ => {}
            }
        }
    }
    let look = |v: &mut View| {
        let f = v.frame();
        let mut out = Vec::new();
        all(&f.nodes, &mut out);
        let what = |r: &Request| match r {
            Request::Colony { what } => Some(what.clone()),
            _ => None,
        };
        (out, f.requests.iter().filter_map(what).collect::<Vec<_>>())
    };
    let has = |seen: &[(u32, String)], id: u32, text: &str| {
        seen.iter().any(|s| s.0 == id && s.1.contains(text))
    };
    shown(&mut v, Loom::default());
    let (seen, _) = look(&mut v);
    assert!(has(&seen, 0, "The public tape") && has(&seen, 0, "keeps no text others gave yet"));
    assert!(has(&seen, 0, &format!("apps/todo.app \u{b7} {} bytes", app.len())));
    assert!(has(&seen, GIVE, "Give") && !has(&seen, GIVE + 1, "Give"));
    assert!(has(&seen, 0, "notes.txt") && has(&seen, 0, "it teaches no one"));
    // Give asks whether; No, and nothing is given. Being sure of a text not asked about, or
    // of one that is not listed, gives nothing either.
    assert!(v.event(&Event::Click { id: GIVE }));
    let (seen, asked) = look(&mut v);
    assert!(has(&seen, 0, "give it to everyone? It cannot be taken back."));
    assert!(has(&seen, SURE, "Give it") && has(&seen, NO, "No") && asked.is_empty());
    assert!(v.event(&Event::Click { id: NO }));
    assert!(!v.event(&Event::Click { id: SURE }) && !v.event(&Event::Click { id: SURE + 1 }));
    assert!(!v.event(&Event::Click { id: SURE + 9 }));
    let (seen, asked) = look(&mut v);
    assert!(has(&seen, GIVE, "Give") && !has(&seen, SURE, "") && asked.is_empty());
    // Asked and sure: the pool is asked to give that text, whole.
    assert!(v.event(&Event::Click { id: GIVE }) && v.event(&Event::Click { id: SURE }));
    assert_eq!(look(&mut v).1, [["loom give ", &app].concat()]);
    // Given, the pool says so by the text's name: the button says Given, and a tap on it
    // has this device stop offering the text.
    let gave = vec![named(app.as_bytes())];
    shown(&mut v, Loom { gave, taped: 3, tape: 5000, givers: 2, ..Loom::default() });
    let (seen, _) = look(&mut v);
    assert!(has(&seen, HOLD, "Given") && !has(&seen, GIVE, ""));
    assert!(has(&seen, 0, "This device keeps 3 texts others gave, 5 KB, from 2 givers."));
    assert!(v.event(&Event::Click { id: HOLD }));
    assert_eq!(look(&mut v).1, [format!("loom hold {:016x}", named(app.as_bytes()))]);
    assert!(!v.event(&Event::Click { id: HOLD + 7 }));
    // A text given before whose file is not here as it was is offered still, and can be
    // stopped.
    let gave = vec![named(app.as_bytes()), 0xabc];
    shown(&mut v, Loom { gave, ..Loom::default() });
    let (seen, _) = look(&mut v);
    assert!(
        has(&seen, 0, "1 text given before, whose file changed or left")
            && has(&seen, STOP, "Stop")
    );
    assert!(v.event(&Event::Click { id: STOP }));
    assert_eq!(look(&mut v).1, ["loom hold 0000000000000abc"]);
    // Give reads the file as it is now: one that changed after the window opened is given
    // as it is, and one that changed between Give and Give it is asked about again.
    let dir = std::env::temp_dir().join(format!("loom-view-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join("draft.app");
    let mut drafts = (900..).filter(teaches).map(string);
    let mut draft = || drafts.next().expect("one teaches");
    let (first, second, third) = (draft(), draft(), draft());
    std::fs::write(&path, &first).expect("a file");
    let path = path.to_string_lossy().into_owned();
    v.files = vec![Listed::new("draft.app", &path, &first)];
    shown(&mut v, Loom::default());
    std::fs::write(&path, &second).expect("a file");
    assert!(v.event(&Event::Click { id: GIVE }));
    let (seen, _) = look(&mut v);
    assert!(has(&seen, 0, &format!("draft.app \u{b7} {} bytes: give it", second.len())));
    std::fs::write(&path, &third).expect("a file");
    assert!(v.event(&Event::Click { id: SURE }));
    let (seen, asked) = look(&mut v);
    assert!(asked.is_empty(), "it changed: not given, asked again");
    assert!(has(&seen, 0, &format!("draft.app \u{b7} {} bytes: give it", third.len())));
    assert!(v.event(&Event::Click { id: SURE }));
    assert_eq!(look(&mut v).1, [["loom give ", &third].concat()]);
    // A file that is no text to give any more leaves the list and is not given.
    assert!(v.event(&Event::Click { id: GIVE }));
    std::fs::write(&path, [0xff, 0xfe]).expect("a file");
    assert!(v.event(&Event::Click { id: SURE }));
    let (seen, asked) = look(&mut v);
    assert!(asked.is_empty() && !has(&seen, 0, "draft.app"));
    std::fs::remove_file(&path).expect("the file");
}

#[test]
fn a_text_given_shows_as_given_however_much_else_the_home_folder_holds() {
    use crate::gift::{Gift, named};
    use crate::view::{GIVE, HOLD, LISTED, STOP, View};
    use uiwire::pool::{Loom, Snap};
    use uiwire::{Event, Node, Request};
    // A folder of files, the window opened on it and told what its person gave before: every
    // text and button it shows, and the texts it gave the node.
    let opened = |name: &str, files: &[(String, String)], gave: Vec<u64>| {
        let dir = std::env::temp_dir().join(format!("loom-home-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        for (file, text) in files {
            std::fs::write(dir.join(file), text).expect("a file");
        }
        let mut v = View::default();
        v.read(&dir.to_string_lossy());
        for (file, _) in files {
            std::fs::remove_file(dir.join(file)).expect("the file");
        }
        std::fs::remove_dir(&dir).expect("the folder, empty");
        let loom = Loom { on: true, judged: 100, bits: 150, counts: 200, gave, ..Loom::default() };
        let snap = Snap { at: 7, loom: Some(loom), ..Snap::default() };
        assert!(v.event(&Event::Pool { data: snap.encode() }));
        fn all(nodes: &[Node], out: &mut Vec<(u32, String)>) {
            for n in nodes {
                match n {
                    Node::Scroll { children, .. }
                    | Node::Col { children, .. }
                    | Node::Row { children, .. } => all(children, out),
                    Node::Text { text, .. } => out.push((0, text.clone())),
                    Node::Button { id, label, .. } => out.push((*id, label.clone())),
                    _ => {}
                }
            }
        }
        let (frame, mut seen) = (v.frame(), Vec::new());
        all(&frame.nodes, &mut seen);
        let fed = |r: &Request| match r {
            Request::Colony { what } => what.strip_prefix("loom text ").map(String::from),
            _ => None,
        };
        (seen, frame.requests.iter().filter_map(fed).collect::<Vec<_>>())
    };
    let has = |seen: &[(u32, String)], id: u32, text: &str| {
        seen.iter().any(|s| s.0 == id && s.1.contains(text))
    };
    let buttons =
        |seen: &[(u32, String)], label: &str| seen.iter().filter(|s| s.1 == label).count();
    let teaches = |s: &u64| Gift::teaches(&soup(*s));
    let mut apps = (0..).filter(teaches).map(|s| String::from_utf8(soup(s)).expect("text"));
    // Four files fill all but 4 KB of what the node is given of a home folder; then an app of
    // 6 KB its person gave before. It was cut to the 4 KB left and listed as that: another
    // text than the one given, so to give, and the one given a text "whose file changed or
    // left", to stop. What may be given is read first, and whole.
    let app: String = apps.by_ref().take(8).collect::<String>().chars().take(6000).collect();
    assert!(Gift::new("", app.as_bytes()).is_some() && Gift::teaches(app.as_bytes()));
    let big = |n: usize| (format!("a{n}"), format!("{n}{}\n", "x".repeat(130_046)));
    let files: Vec<_> = (1..=4).map(big).chain([("b.app".to_string(), app.clone())]).collect();
    let (seen, fed) = opened("cut", &files, vec![named(app.as_bytes())]);
    assert!(has(&seen, 0, "b.app \u{b7} 6,000 bytes") && has(&seen, HOLD, "Given"), "{seen:?}");
    assert!(!has(&seen, 0, "given before") && !has(&seen, STOP, "") && !has(&seen, GIVE, ""));
    assert!(fed.contains(&app), "the pool holds what it gives: the text whole");
    assert_eq!(fed.iter().map(String::len).sum::<usize>(), 512 << 10, "the rest, to its room");
    // Thirty apps, the 28th given before: past the 24 listed it was no file the window knew,
    // so again one "whose file changed or left". Every text given is listed, the others while
    // there is room; one given whose file is gone is still said to be.
    let files: Vec<_> = apps.by_ref().take(30).enumerate().collect();
    let files: Vec<_> = files.into_iter().map(|(i, t)| (format!("app{i:02}.app"), t)).collect();
    let (seen, _) = opened("many", &files, vec![named(files[27].1.as_bytes()), 0xabc]);
    assert!(has(&seen, 0, "app27.app") && has(&seen, HOLD + 27, "Given"), "{seen:?}");
    assert_eq!((buttons(&seen, "Give"), buttons(&seen, "Given")), (LISTED - 1, 1));
    assert!(has(&seen, 0, "1 text given before, whose file changed or left"));
    // More texts to give than the node is given room for: those past it are not read to the
    // node, nor listed, but known to be here: one given is no file that changed or left.
    let small = |(i, t): (usize, String)| (format!("s{i:02}.app"), t.repeat(8));
    let files: Vec<_> = apps.by_ref().take(80).enumerate().map(small).collect();
    assert!(files.iter().all(|f| Gift::new("", f.1.as_bytes()).is_some()));
    let (seen, fed) = opened("full", &files, vec![named(files[79].1.as_bytes())]);
    assert!(fed.len() < 80 && fed.iter().all(|t| files.iter().any(|f| f.1 == *t)), "none cut");
    assert!(!has(&seen, 0, "given before") && !has(&seen, 0, "s79.app"), "{seen:?}");
    let rows = seen.iter().filter(|s| s.0 == 0 && s.1.contains(".app \u{b7} ")).count();
    assert_eq!((rows, buttons(&seen, "Given")), (LISTED, 0));
}

#[test]
fn gifts_cannot_tell_a_node_what_it_holds_out_a_slice_at_a_time() {
    use crate::gift::Gift;
    use crate::node::{ALL, Taken};
    let mut node = Node::new("n", LIMITS, 3, 1);
    (0..160).for_each(|s| node.learn_public(&soup(s)));
    let (before, _) = node.bits();
    // What the node judges by, sixty-four bytes of it in each gift, the rest text of its
    // kind: no one gift tells much, and each is kept, until together they would move the
    // node's own figure by a tenth. Then no more is kept while they are.
    let held: Vec<u8> = node.tape.of(Use::Judge).flat_map(|c| c.1.clone()).collect();
    let slice = |k: usize| {
        let at = (k * 64) % (held.len() - 64);
        [&soup(2000 + k as u64)[..700], &held[at..at + 64]].concat()
    };
    let (mut kept, mut full) = (Vec::new(), 0);
    for k in 0..400 {
        let gift = Gift::new("id9 A stranger", &slice(k)).expect("a text");
        match node.take(&gift) {
            Taken::Kept => kept.push(gift.name()),
            Taken::Full => full += 1,
            Taken::Refused => {}
        }
    }
    assert!(kept.len() > 10 && full > 100, "{} kept, {full} full", kept.len());
    let all = node.weigh(&soup(3000)).or_else(|| node.weigh(&soup(3001)));
    let all = all.or_else(|| node.weigh(&soup(3002))).expect("one teaches");
    assert!(all.together <= ALL + 0.01, "{all:?}");
    // The oldest forgotten, there is room for what they told again.
    let Some(first) = kept.first() else { return };
    (0..kept.len() / 2).for_each(|k| assert!(node.forget(kept[k])));
    assert!(node.gifts.len() == kept.len() - kept.len() / 2 && !node.gifts.contains_key(first));
    let next = (400..500).map(|k| Gift::new("id9 A stranger", &slice(k)).expect("a text"));
    assert!(next.filter(|g| node.take(g) == Taken::Kept).count() > 3);
    // All forgotten, the node reads as it did before any was given.
    let names: Vec<u64> = node.gifts.keys().copied().collect();
    names.iter().for_each(|n| _ = node.forget(*n));
    assert!((node.bits().0 - before).abs() < 1e-6 * before);
}

#[test]
fn a_gift_that_says_a_chunk_twice_is_counted_once_and_forgotten_whole() {
    use crate::gift::Gift;
    use crate::node::Taken;
    let mut node = Node::new("n", LIMITS, 3, 1);
    (0..160).for_each(|s| node.learn_public(&soup(s)));
    let (before, learned) = (node.bits().0, node.learned());
    // A chunk of text of the node's kind, twice over: the gift's two chunks are one.
    let chunk = (700..).find_map(|s| {
        let text: Vec<u8> = (0..5).flat_map(|k| soup(s * 10 + k)).take(4096).collect();
        Some(text).filter(|t| t.len() == 4096 && Gift::teaches(t))
    });
    let chunk = chunk.expect("one teaches");
    let twice = Gift::new("id9 A stranger", &[&chunk[..], &chunk[..]].concat()).expect("a text");
    assert_eq!(node.take(&twice), Taken::Kept);
    assert_eq!(node.learned(), learned + 4096, "counted once");
    assert!(node.forget(twice.name()));
    assert_eq!(node.learned(), learned);
    // Nothing of it is left in the counts: the node reads as before, and takes it again as
    // it did the first time.
    assert!((node.bits().0 - before).abs() < 1e-9 * before);
    let again = node.weigh(&twice.text).expect("it teaches");
    assert_eq!(node.take(&twice), Taken::Kept);
    assert!(node.forget(twice.name()));
    assert_eq!(node.weigh(&twice.text), Some(again));
}

#[test]
fn a_nodes_own_text_never_moves_what_it_does_with_a_gift() {
    use crate::gift::Gift;
    use crate::node::Taken;
    // Two nodes with the text every device starts from; one also holds text of its own, a
    // secret among it. What a node keeps it offers on, so nothing it does with a gift may
    // say what only it holds: both do the same with every gift, to the last bit weighed.
    let secret = b"the vault opens at 4471 on the ninth of each month, tell no one\n";
    let own: Vec<Vec<u8>> =
        (300..340).map(|s| [&soup(s)[..400], &secret[..], &soup(s)[400..]].concat()).collect();
    let mut plain = Node::new("n", LIMITS, 3, 1);
    let mut holder = Node::new("n", LIMITS, 3, 1);
    for s in 0..160 {
        plain.learn_public(&soup(s));
        holder.learn_public(&soup(s));
    }
    own.iter().for_each(|t| holder.learn(t));
    assert!(holder.learned() > plain.learned() + 20_000);
    // Gifts: text of the kind all read; the holder's own texts, whole; the secret said over
    // and over, alone and among such text; and a guess at it that is wrong.
    let wrong = b"the vault opens at 9999 on the first of each month, tell no one\n";
    let among = |what: &[u8], s: u64| [&soup(s)[..500], what, &soup(s)[500..]].concat();
    let mut gifts: Vec<Vec<u8>> = (700..720).map(soup).collect();
    gifts.extend(own.iter().take(6).cloned());
    gifts.extend([secret.repeat(6), wrong.repeat(6)]);
    gifts.extend((800..806).flat_map(|s| [among(secret, s), among(wrong, s)]));
    let mut kept = 0;
    for (k, text) in gifts.iter().enumerate() {
        let gift = Gift::new("id9 A stranger", text).expect("a text");
        assert_eq!(plain.weigh(text), holder.weigh(text), "gift {k}");
        let (a, b) = (plain.take(&gift), holder.take(&gift));
        assert_eq!(a, b, "gift {k}");
        kept += usize::from(a == Taken::Kept);
        let names = |n: &Node| n.gifts.keys().copied().collect::<Vec<_>>();
        assert_eq!(names(&plain), names(&holder));
    }
    assert!(kept > 10, "{kept}");
    // Forgetting them leaves each as it was: the holder with all its own text.
    let (was, holds) = (plain.learned(), holder.learned());
    let names: Vec<u64> = plain.gifts.keys().copied().collect();
    for n in &names {
        assert!(plain.forget(*n) && holder.forget(*n));
    }
    assert!(was - plain.learned() >= holds - holder.learned());
    let own_bytes = |t: &Vec<u8>| -> usize {
        let learn = |c: &&[u8]| role(crate::tape::name(c)) == Use::Learn;
        t.chunks(crate::tape::CHUNK).filter(learn).map(<[u8]>::len).sum()
    };
    assert_eq!(holder.learned() - plain.learned(), own.iter().map(own_bytes).sum::<usize>());
}

#[test]
fn a_node_as_a_tab_has_it_keeps_an_app_given_and_refuses_prose() {
    use crate::gift::{Gift, named};
    use crate::member::{answer, hex};
    // The page's seed, fed as the pool feeds it: the text every device has, a few texts a
    // line.
    let seed = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/tape/seed.txt");
    let seed = std::fs::read_to_string(seed).expect("the page's seed");
    let texts: Vec<&str> = seed.split("\n\u{c}\n").filter(|t| !t.is_empty()).collect();
    let mut member = None;
    let mut said = String::new();
    for (k, some) in texts.chunks(30).enumerate() {
        let words: String = some.iter().map(|t| format!(" p{}", hex(t.as_bytes()))).collect();
        let who = if k == 0 { format!(" w{}", hex(b"id1 A")) } else { String::new() };
        said = answer(&format!("1 {k}{who}{words}"), &mut member);
    }
    let judged: u64 = said.split(' ').nth(2).and_then(|w| w.parse().ok()).unwrap_or(0);
    assert!(judged > 4000, "{said}");
    // A small app of the kind the seed is made of (one of its own, its buttons named anew,
    // so that it is no text any device holds), and a note in prose.
    let anew = |t: &&str| t.replace("button \"", "button \"My ");
    let fresh = |t: &String| t.len() < 2000 && Gift::teaches(t.as_bytes());
    let learns = |t: &&&str| Gift::teaches(t.as_bytes()) && t.contains("button \"");
    let app = texts.iter().filter(learns).map(anew).find(fresh).expect("one teaches");
    let app = app.as_str();
    let note = "Remember to water the plants on Thursday and to call the landlord about the \
                heating before the weekend; the number is on the fridge, under the magnet \
                shaped like a lemon, next to the list of things we never get round to.\n";
    assert!(Gift::teaches(app.as_bytes()), "an app every device holds out teaches no one");
    let gift =
        |text: &str| Gift::new("id2 Windows \u{b7} Chrome", text.as_bytes()).expect("a gift");
    let (app, note) = (gift(app).bytes(), gift(note).bytes());
    let said = answer(&format!("1 99 g{} g{}", hex(&app), hex(&note)), &mut member);
    assert!(said.contains(&format!(" g{:016x},1", named(&app))), "{said}");
    assert!(said.contains(&format!(" g{:016x},0", named(&note))), "{said}");
}

/// A small text of the kind a way of looking helps with: names that differ from text to text.
fn named(i: usize) -> Vec<u8> {
    let name: String = (0..6).map(|k| char::from(b'a' + ((i * 7 + k * 11) % 26) as u8)).collect();
    format!(
        "state {name}{i} = {i};\nlabel {name}{i};\nbutton \"Add\" {{ {name}{i} = {name}{i} + 1; }}\n"
    )
    .into_bytes()
}

/// The words of a member's answer that say what its open node holds, and its word on each
/// gift: all a stranger's tab is ever told by.
fn shown(answer: &str) -> Vec<String> {
    let open = |w: &&str| w.starts_with(['b', 'o', 'd', 'g']);
    answer.split(' ').skip(6).filter(open).map(String::from).collect()
}

/// The names a member's answer says after `kind`: the cards the node (`k`) or the open node
/// (`o`) keeps.
fn says(answer: &str, kind: char) -> Vec<u64> {
    let words = answer.split(' ').skip(6).filter_map(|w| w.strip_prefix(kind));
    words.filter_map(|w| u64::from_str_radix(w.get(..16)?, 16).ok()).collect()
}

/// A way of looking as a stranger signs it.
fn sent(look: &str) -> Card {
    let body = Body::Look(look::Look::parse(look).expect("a look"));
    Card { parent: 0, maker: "id9 A stranger".into(), steps: 0, body }
}

#[test]
fn what_a_device_shows_strangers_says_nothing_of_its_own_text() {
    use crate::gift::Gift;
    use crate::member::{Member, answer, hex};
    use crate::node::FOUND;
    // Two devices with the text every device has. One also holds text of its own, in which a
    // phrase comes over and over. Strangers send both the same cards and give both the same
    // texts, and both join the public loom: in every answer the open node of each says the
    // same, word for word, and so does each on every gift. A stranger is told by that alone.
    let phrase = b"the vault opens at 4471 on the ninth of each month, tell no one\n";
    let own = |i: usize| [&named(i)[..], &phrase.repeat(3)[..], &named(i + 1)[..]].concat();
    let public: String = (0..300).map(|i| format!(" p{}", hex(&named(i)))).collect();
    let private: String = (1000..1200).map(|i| format!(" t{}", hex(&own(i)))).collect();
    let (mut plain, mut holder): (Option<Member>, Option<Member>) = (None, None);
    // Every line asks for the figures: what the open node reads by its weave is in `b`, the
    // same on both; what the node reads by, in `r`, is this device's alone.
    let mut figures = (String::new(), String::new());
    {
        let mut both = |line: &str, more: &str| {
            let line = [line, " v"].concat();
            let a = answer(&line, &mut plain);
            let b = answer(&[&line, more].concat(), &mut holder);
            assert_eq!(shown(&a), shown(&b), "{line:.60}");
            assert!(a.contains(" b"), "{a:.80}");
            let r = |s: &str| s.split(' ').skip(6).find(|w| w.starts_with('r')).map(String::from);
            figures = (r(&a).unwrap_or_default(), r(&b).unwrap_or_default());
        };
        both(&format!("0 5 w{} j{public}", hex(b"id1 A")), &private);
        // Strangers' cards: looks that dice found, and ones that see far back, as a card
        // made to gain where a phrase is would.
        let far = ["see last, prev @tape", "see last, word @tape", "see last, prev, word @here"];
        let looks = FOUND.iter().take(8).chain(&far);
        for (k, look) in looks.enumerate() {
            both(&format!("0 {k} j o{}", hex(&sent(look).bytes())), "");
        }
        // Gifts: text of the kind all read, the holder's own text, and the phrase itself.
        let app = |i: usize| (i..i + 4).flat_map(named).collect::<Vec<u8>>();
        let mut texts: Vec<Vec<u8>> = (0..12).map(|k| app(5000 + 4 * k)).collect();
        texts.extend([own(1000).repeat(2), phrase.repeat(8)]);
        let gift = |t: &Vec<u8>| hex(&Gift::new("id9 A stranger", t).expect("a text").bytes());
        let gifts: String = texts.iter().map(|t| format!(" g{}", gift(t))).collect();
        both(&format!("0 30 j{gifts}"), "");
        // Lines that bring one of them more text of its own, and lines that bring nothing:
        // the open node of each tries ways of looking by its own dice, the same ones.
        for k in 0..30 {
            let more = format!(" t{}", hex(&own(2000 + k)));
            both(&format!("0 {} j", 40 + k), if k % 3 == 0 { &more } else { "" });
        }
    }
    let (mut plain, mut holder) = (plain.expect("a member"), holder.expect("a member"));
    // The open node of each reads alike to the last bit, by its weave, and the nodes do not.
    let (a, b) = (plain.open.reading(), holder.open.reading());
    assert!(a == b && a.bits.to_bits() == b.bits.to_bits() && a.bits > 0.0);
    assert!(figures.0.len() > 4 && figures.0 != figures.1, "{figures:?}");
    // The open node of each holds what every device has and not a byte more, and they keep
    // the same cards, some of them made by their own dice.
    assert_eq!(holder.open.learned(), plain.open.learned());
    assert!(holder.node.learned() > holder.open.learned() + 20_000);
    let names = |n: &Node| n.kept.iter().map(|k| k.name).collect::<Vec<_>>();
    assert_eq!(names(&holder.open), names(&plain.open));
    assert!(plain.open.kept.iter().any(|k| k.card.maker == "id1 A"), "{:?}", names(&plain.open));
    assert_eq!(holder.open.gifts, plain.open.gifts);
    assert!(plain.open.gifts.len() >= 3, "{} gifts kept", plain.open.gifts.len());
    // The nodes themselves read by all they hold, and keep other cards for it: that is what
    // must not show, and does not.
    assert_ne!(names(&holder.node), names(&plain.node));
    assert_eq!(
        holder.node.gifts.keys().collect::<Vec<_>>(),
        plain.open.gifts.keys().collect::<Vec<_>>()
    );
}

#[test]
fn the_open_node_hears_strangers_and_its_own_dice_and_nothing_of_this_devices() {
    use crate::member::{Member, answer, hex, unhex};
    use crate::node::FOUND;
    let public: String = (0..300).map(|i| format!(" p{}", hex(&named(i)))).collect();
    let mut m: Option<Member> = None;
    let first = answer(&format!("0 5 w{}{public}", hex(b"id1 A")), &mut m);
    // Its open node reads the text every device holds out, by its counts alone so far; no
    // figure was asked for.
    let b: Vec<u64> = shown(&first)[0][1..].split(',').filter_map(|n| n.parse().ok()).collect();
    assert!(b.len() == 8 && b[0] == b[2] && b[1] > 1000 && b[3] == 0, "{first:.200}");
    assert_eq!(b[6..], [0, 0], "nor one on text it only tests on");
    // A way of looking a stranger's tab sent: both nodes judge it, each by what it holds.
    let way = sent("see word, last & 255 @here");
    let out = answer(&format!("0 6 o{}", hex(&way.bytes())), &mut m);
    assert!(says(&out, 'o').contains(&way.name()) && says(&out, 'k').contains(&way.name()));
    assert!(!out.contains(" d"), "it is no card this device's open node made: {out}");
    // One that came from this person's own devices is the node's alone: the open node is
    // not given it, since it came by a device's own text.
    let own = sent(FOUND[1]);
    let out = answer(&format!("0 7 c{}", hex(&own.bytes())), &mut m);
    assert!(!says(&out, 'o').contains(&own.name()) && !out.contains(" d"), "{out}");
    assert_eq!(m.as_ref().map(|m| m.open.kept.len()), Some(1));
    // A card that is not written as a card writes itself (a mark in its maker's name that
    // no name has) is no card: the pool names a card by the bytes that came, and could
    // neither offer nor keep one a node knew by another name.
    let mut odd = sent("see word, first @here").bytes();
    odd[21] = 1;
    assert!(Card::read(&odd, 0).is_some_and(|c| c.bytes() != odd));
    let out = answer(&format!("0 8 o{}", hex(&odd)), &mut m);
    assert_eq!(says(&out, 'o'), [way.name()]);
    // A network is no way of looking, whoever sends it: neither node is given it.
    let net = card(3);
    let out = answer(&format!("0 8 o{}", hex(&net.bytes())), &mut m);
    assert!(!says(&out, 'o').contains(&net.name()) && !says(&out, 'k').contains(&net.name()));
    assert_eq!(says(&out, 'o'), [way.name()]);
    // Unless this tab joins the public loom, the open node tries nothing of its own.
    (0..6).for_each(|k| _ = answer(&format!("0 {}", 10 + k), &mut m));
    assert_eq!(m.as_ref().map(|m| m.open.kept.len()), Some(1));
    // Joined, it tries ways of looking by its own dice. What it keeps of them it tells with
    // their bytes, as cards this device made; the node hears them too.
    let (mut made, mut diced) = (Vec::new(), 0);
    for k in 0..90 {
        let out = answer(&format!("0 {} j", 20 + k), &mut m);
        let told = out.split(' ').filter_map(|w| w.strip_prefix('d')).filter_map(unhex);
        for card in told.filter_map(|b| Card::read(&b, 0)) {
            assert!(card.maker == "id1 A" && says(&out, 'o').contains(&card.name()));
            made.push(card.name());
            // (A look that grew from another is no known method: the dice made it.)
            diced += usize::from(card.look().is_some() && card.parent != 0);
        }
    }
    let mut m = m.expect("a member");
    assert!(made.len() >= 2 && diced >= 1, "{} made, {diced} by its dice", made.len());
    assert!(m.open.kept.len() > 1 && m.open.bits().0 < 0.9 * b[0] as f64);
    assert_eq!(m.open.learned(), m.node.learned());
    // Nothing the open node keeps came from the card this person's own device sent.
    assert!(m.open.kept.iter().all(|k| k.name != own.name() && k.card.parent != own.name()));
}

#[test]
fn a_gift_the_open_node_kept_is_learned_from_as_one_the_node_took_itself() {
    use crate::gift::Gift;
    // A node with text of its own that keeps a gift on another's word ends as one that
    // judged it itself: the same counts, the same text learned, the same after forgetting.
    // (Of its own texts, the first that is to learn from: every device holds some out.)
    let own: Vec<Vec<u8>> = (300..340).map(soup).filter(|t| Gift::teaches(t)).collect();
    let node = || {
        let mut n = Node::new("n", Limits { keep: 6, ..LIMITS }, 3, 1);
        n.looks = true;
        (0..160).for_each(|s| n.learn_public(&soup(s)));
        own.iter().for_each(|t| n.learn(t));
        // It keeps ways of looking, which count what a gift brings too.
        (0..14).for_each(|_| _ = n.propose());
        n
    };
    let (mut took, mut kept) = (node(), node());
    assert!(took.kept.len() >= 2, "{}", took.kept.len());
    // Gifts of the kind all read, among them one that is this node's own text already.
    let mut texts: Vec<Vec<u8>> = (700..708).map(soup).collect();
    texts.push(own[0].clone());
    let mut given = 0;
    for text in &texts {
        let gift = Gift::new("id9 A stranger", text).expect("a text");
        let taken = took.take(&gift) == crate::node::Taken::Kept;
        if taken {
            assert!(kept.keep(&gift) && !kept.keep(&gift), "new once");
            given += 1;
        }
        assert!(taken || *text != own[0], "its own text, given, is kept as a gift too");
        assert!(took.counts == kept.counts && took.gifts == kept.gifts);
        assert_eq!((took.learned(), took.bits()), (kept.learned(), kept.bits()));
        // Each way of looking counted the same, whichever way the gift was kept.
        let counted = |n: &Node| n.kept.iter().map(|k| k.counts.len()).collect::<Vec<_>>();
        assert_eq!(counted(&took), counted(&kept));
    }
    assert!(given >= 6, "{given}");
    for name in took.gifts.keys().copied().collect::<Vec<_>>() {
        assert!(took.forget(name) && kept.forget(name));
        assert!(took.counts == kept.counts);
    }
    assert_eq!((took.learned(), took.bits()), (kept.learned(), kept.bits()));
    assert_eq!(took.learned(), node().learned());
}

/// `cargo test --release -p compusophy-loom -- --ignored --nocapture how_long_the_open`: what
/// the open node costs a device, on the page's seed, fed as the pool feeds it: the time of a
/// line with and without it trying ways of looking, the memory of a node with that text,
/// and what the open node reads at after so many lines.
#[test]
#[ignore]
fn how_long_the_open_node_takes() {
    use crate::member::{Member, answer, hex};
    let rss = || {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let line = status.lines().find(|l| l.starts_with("VmRSS:")).unwrap_or("VmRSS: 0 kB");
        line.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1024
    };
    let seed = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/tape/seed.txt");
    let seed = std::fs::read_to_string(seed).expect("the page's seed");
    let texts: Vec<&str> = seed.split("\n\u{c}\n").filter(|t| !t.is_empty()).collect();
    let before = rss();
    let mut alone = Node::new("n", crate::member::LIMITS, 1, 1);
    texts.iter().for_each(|t| alone.learn_public(t.as_bytes()));
    alone.bits();
    println!("{} MB: a node with the seed's {} bytes counted", rss() - before, seed.len());
    drop(alone);
    let (before, start) = (rss(), std::time::Instant::now());
    let mut member: Option<Member> = None;
    for (k, some) in texts.chunks(30).enumerate() {
        let words: String = some.iter().map(|t| format!(" p{}", hex(t.as_bytes()))).collect();
        let who = if k == 0 { format!(" w{}", hex(b"id1 A")) } else { String::new() };
        answer(&format!("1 {k}{who}{words}"), &mut member);
    }
    println!(
        "{} MB, {:.1} s: a member (both nodes) given it",
        rss() - before,
        start.elapsed().as_secs_f64()
    );
    let open = |said: &str| -> Vec<f64> {
        let word = said.split(' ').find_map(|w| w.strip_prefix('b')).unwrap_or("");
        word.split(',').filter_map(|n| n.parse().ok()).collect()
    };
    for (what, word, lines) in [("without", "", 40), ("with", " j", 40), ("with", " j", 200)] {
        let start = std::time::Instant::now();
        let mut said = String::new();
        for k in 0..lines {
            said = answer(&format!("20 {k}{word}"), &mut member);
        }
        let (ms, b) = (start.elapsed().as_secs_f64() * 1e3 / f64::from(lines), open(&said));
        let kept = said.split(' ').filter(|w| w.starts_with('o')).count();
        println!(
            "{ms:>7.1} ms a line of 20 steps {what} the open node's tries, {lines} lines: it \
             reads at {:.3} bits a byte ({:.3} by counts), {kept} cards; {} MB",
            b[0] / b[1],
            b[2] / b[1],
            rss() - before
        );
    }
    let m = member.expect("a member");
    let node: f64 = {
        let mut n = m.node;
        let (bits, bytes) = n.bits();
        bits / bytes as f64
    };
    println!("the node itself, on the same text: {node:.3} bits a byte");
}

#[test]
fn the_window_shows_what_the_open_loom_reads_at() {
    use crate::view::View;
    use uiwire::pool::{Loom, Snap};
    use uiwire::{Event, Node};
    fn texts(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Scroll { children, .. }
                | Node::Col { children, .. }
                | Node::Row { children, .. } => texts(children, out),
                Node::Text { text, .. } => out.push(text.clone()),
                _ => {}
            }
        }
    }
    let shown = |loom: Loom| {
        let mut v = View::default();
        let loom = Loom { on: true, judged: 100, bits: 150, counts: 200, ..loom };
        let snap = Snap { at: 7, loom: Some(loom), ..Snap::default() };
        assert!(v.event(&Event::Pool { data: snap.encode() }));
        let mut out = Vec::new();
        texts(&v.frame().nodes, &mut out);
        out
    };
    let has = |seen: &[String], what: &str| seen.iter().any(|t| t.contains(what));
    // Nothing of it until the open node has text to judge by.
    assert!(!has(&shown(Loom::default()), "The open loom"));
    // Then what it reads at by counting alone, and that it tries nothing until this tab joins.
    let open =
        Loom { open_judged: 5000, open_bits: 12_500, open_counts: 12_500, ..Loom::default() };
    let seen = shown(open.clone());
    assert!(has(&seen, "The open loom") && has(&seen, "keeps no way of looking yet"));
    assert!(has(&seen, "at 2.500 bits a byte") && has(&seen, "Your files never reach it"));
    // Joined, with cards: its figure beside its counts'.
    let seen = shown(Loom { public: true, open_bits: 7500, open_cards: 1, ..open.clone() });
    assert!(has(
        &seen,
        "at 1.500 bits a byte, by 1 way of looking it keeps (counting alone: 2.500)"
    ));
    let seen = shown(Loom { open_bits: 7500, open_cards: 12, ..open.clone() });
    assert!(has(&seen, "by 12 ways of looking it keeps"), "what it kept shows when not joined");
    // Once it has said its figure: what its weave reads, beside its cards' plain mix.
    let read = Loom { open_read: 11_000, open_read_judged: 5000, ..open.clone() };
    let seen = shown(read.clone());
    let alone = "it reads the text every device holds out at 2.200 bits a byte (counting alone: \
                 2.500). It tries its own once this tab joins";
    assert!(has(&seen, alone), "{seen:?}");
    // And, once it has read it, text it only tests on: a figure no card was kept by.
    assert!(!has(&seen, "chooses nothing by"), "{seen:?}");
    let seen = shown(Loom { open_test: 12_000, open_tested: 5000, ..read.clone() });
    assert!(
        has(
            &seen,
            "2.500). It tries its own once this tab joins the public loom. Text it \
                        chooses nothing by, it reads at 2.400."
        ),
        "{seen:?}"
    );
    let seen =
        shown(Loom { public: true, open_bits: 7500, open_cards: 1, open_read: 7000, ..read });
    assert!(has(
        &seen,
        "at 1.400 bits a byte, by 1 way of looking it keeps (their plain mix: 1.500; counting \
         alone: 2.500)."
    ));
    assert!(has(&seen, "reads by a weave of what it keeps"), "{seen:?}");
}

#[test]
fn a_gift_never_moves_what_a_card_is_judged_by() {
    use crate::gift::{GIFT, Gift};
    // Two nodes with the text every device has. One is given what every device holds out,
    // spelled with a space after every byte: the plain counts cannot see through that, so a
    // rule that asks them finds no fault in it (here it is kept whatever the rule says).
    let (mut plain, mut given) = (Node::new("n", LIMITS, 3, 1), Node::new("n", LIMITS, 3, 1));
    for i in 0..300 {
        plain.learn_public(&named(i));
        given.learn_public(&named(i));
    }
    let held: Vec<u8> = given.tape.of(Use::Judge).flat_map(|c| c.1.clone()).collect();
    let spelled: Vec<u8> = held.iter().flat_map(|b| [*b, b' ']).collect();
    let gifts = spelled.chunks(GIFT).filter_map(|part| Gift::new("id9 A stranger", part));
    let kept = gifts.filter(|g| given.take_if(g, |_| true)).count();
    assert!(kept >= 1 && given.learned() > plain.learned() + 2000, "{kept}");
    // And a look written for it: what the last three bytes were, passing over spaces. With
    // the gift among what it counts, it reads the held-out text in far fewer bits: the gift
    // told it.
    let look = sent("r = b == ' ' ? r : r << 8 | b; see r & 16777215 @tape");
    let way = crate::way::Way::of(&look).expect("a way of looking");
    let windows = given.tape.texts(Use::Judge, LIMITS.judge);
    let base = given.counted(&windows);
    let read = |node: &Node| {
        let texts: Vec<Vec<u8>> = node.tape.of(Use::Learn).map(|c| c.1.clone()).collect();
        mix::bits(&[&way.chances(&way.count(texts.iter()), &windows, &base)])
    };
    assert!(read(&given) < 0.7 * read(&plain), "{} of {}", read(&given), read(&plain));
    // A node judges a card by counts no gift is in: both nodes do the same with the look,
    // and the one with the gift reads its judged text no better for it. What a gift taught
    // a way of looking serves what the node reads and writes besides, never its figure.
    let before = (plain.bits().0, given.bits().0);
    assert_eq!(plain.hear(look.clone()), given.hear(look.clone()));
    let after = (plain.bits().0, given.bits().0);
    assert!(
        (before.0 - after.0 - (before.1 - after.1)).abs() < 0.01 * before.0,
        "{before:?} {after:?}"
    );
    assert!(after.1 > 0.97 * after.0, "{after:?}");
    // Forgotten, the gift leaves the node as it was.
    for name in given.gifts.keys().copied().collect::<Vec<_>>() {
        assert!(given.forget(name));
    }
    assert!((given.bits().0 - plain.bits().0).abs() < 1e-6 * after.0);
}

/// The open node's figure on text nothing is chosen by ([`Node::tested`]): of the seed's tested
/// chunks, as much of them as it judges by; the same read twice; another text than the one it
/// judges by; and said past its figure where the pool asks for figures.
#[test]
fn the_open_node_reads_text_it_chooses_nothing_by() {
    use crate::member::{answer, hex};
    let seed = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/tape/seed.txt");
    let seed = std::fs::read_to_string(seed).expect("the page's seed");
    let texts: Vec<&str> = seed.split("\n\u{c}\n").filter(|t| !t.is_empty()).collect();
    let mut node = Node::new("id1 A", crate::member::OPEN, 7, 1);
    texts.iter().for_each(|t| node.learn_public(t.as_bytes()));
    let (bits, bytes, digest) = node.tested();
    let judge = crate::member::OPEN.judge;
    assert!((judge..judge + crate::tape::CHUNK).contains(&bytes), "{bytes}");
    let per = bits / bytes as f64;
    assert!(per > 0.8 && per < 2.5, "{per} bits a byte");
    assert_eq!(node.tested(), (bits, bytes, digest));
    assert_ne!(digest, node.reading().digest);
    // A member says it: the last two numbers of its open node's word.
    let (mut member, mut said) = (None, String::new());
    for (k, some) in texts.chunks(30).enumerate() {
        let words: String = some.iter().map(|t| format!(" p{}", hex(t.as_bytes()))).collect();
        let who = if k == 0 { format!(" w{}", hex(b"id1 A")) } else { String::new() };
        said = answer(&format!("1 {k}{who}{words}"), &mut member);
    }
    let open = |said: &str| -> Vec<u64> {
        let word = said.split(' ').find_map(|w| w.strip_prefix('b')).expect("its open node's");
        word.split(',').map(|n| n.parse().expect("a number")).collect()
    };
    assert_eq!(open(&said)[6..], [0, 0], "none before the pool asks for figures");
    let said = answer("1 99 v", &mut member);
    let figures = open(&said);
    assert_eq!(figures[7], bytes as u64);
    assert!(figures[6] > 0 && figures[6] != figures[3], "{figures:?}");
}

/// The tape teaches no other telling of a text it holds out. Of each chunk a node judges or
/// tests by, the bytes in whole lines (of 12 bytes or more) that one chunk it learns from, of
/// another text, also has: under a quarter. A copy told anew among the learned texts gives a
/// node's recall the held-out text's own lines, and its figure on that text is then no figure
/// for text it has not seen: on 2026-12-29 seven such were found and taken out (the worst
/// shared 79%), and what is left shares 21% at most, two games of dominoes.
#[test]
fn the_tape_teaches_no_other_telling_of_a_text_it_holds_out() {
    use crate::tape::{CHUNK, Use, name, role};
    let seed = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/tape/seed.txt");
    let seed = std::fs::read_to_string(seed).expect("the page's seed");
    let texts: Vec<&str> = seed.split("\n\u{c}\n").filter(|t| !t.is_empty()).collect();
    fn lines(chunk: &[u8]) -> impl Iterator<Item = &[u8]> {
        chunk.split(|b| *b == b'\n').filter(|l| l.trim_ascii().len() >= 12)
    }
    // Each chunk, with its text's place and what its name says it is for.
    let chunks: Vec<(usize, Use, &[u8])> = texts
        .iter()
        .enumerate()
        .flat_map(|(i, t)| t.as_bytes().chunks(CHUNK).map(move |c| (i, role(name(c)), c)))
        .collect();
    let learned: Vec<(usize, std::collections::BTreeSet<&[u8]>)> =
        chunks.iter().filter(|c| c.1 == Use::Learn).map(|c| (c.0, lines(c.2).collect())).collect();
    let held: Vec<_> = chunks.iter().filter(|c| c.1 != Use::Learn).collect();
    assert!(held.len() >= 60 && learned.len() >= 120, "{} held out", held.len());
    let mut worst = (0.0, 0, 0);
    for (i, _, chunk) in held {
        for (j, theirs) in learned.iter().filter(|l| l.0 != *i) {
            let shared: usize =
                lines(chunk).filter(|l| theirs.contains(l)).map(|l| l.len() + 1).sum();
            let part = shared as f64 / chunk.len() as f64;
            if part > worst.0 {
                worst = (part, *i, *j);
            }
        }
    }
    let title = |i: usize| texts[i].lines().next().unwrap_or_default();
    assert!(
        worst.0 < 0.25,
        "{:.0}% of a held-out chunk of {:?} is whole lines of the learned {:?}",
        100.0 * worst.0,
        title(worst.1),
        title(worst.2)
    );
}

#[test]
fn a_node_trains_by_whatever_multiplies_and_keeps_by_the_same_rule() {
    use tiny::{By, Plain};
    // A multiplier that is the crate's own kernel behind the door a GPU comes through: every
    // product of a batch read at once goes to it.
    let mut a = Node::new("a", LIMITS, 1, 1);
    a.mul = Some(Box::new(By::new(Plain)));
    for t in texts(160) {
        a.learn(t.as_bytes());
    }
    let mut last = a.bits().0;
    let mut kept_any = false;
    for _ in 0..6 {
        let kept = a.work(30);
        let now = a.bits().0;
        assert!(if kept { now < last } else { now == last }, "{kept}: {last} to {now}");
        (last, kept_any) = (now, kept_any || kept);
    }
    assert!(kept_any, "a card trained so is kept where it helps");
    let made = a.mul.as_ref().map_or(0, |m| m.made());
    assert!(made > 1000, "{made} products were its multiplier's");
    assert_eq!(a.steps() > 0, a.kept.len() <= LIMITS.keep);
}

#[test]
fn a_gpu_is_timed_against_this_crate_and_said_in_the_window() {
    use crate::member::faster;
    use tiny::{Plain, Product};
    // A clock that says a product elsewhere takes 2 ticks and one here 7: three of each.
    struct There<'a>(&'a std::cell::Cell<u64>);
    impl Product for There<'_> {
        fn abt(&mut self, out: &mut [f32], a: &[f32], b: &[f32], inner: usize) -> bool {
            self.0.set(self.0.get() + 2);
            Plain.abt(out, a, b, inner);
            // (The crate's own product, timed after, adds its 7 below.)
            true
        }
    }
    let ticks = std::cell::Cell::new(0u64);
    let mut calls = 0;
    // The clock is read four times: around the three there, then around the three here.
    let now = || {
        calls += 1;
        match calls {
            1 => ticks.get(),
            2 => ticks.get(),
            3 => 100,
            _ => 121,
        }
    };
    // The first product is not timed (2 ticks), the next three are (6): 21 here by 6 there.
    assert_eq!(faster(&mut There(&ticks), (8, 4, 4), now), 350);
    // A multiplier that cannot multiply is no faster than anything.
    struct Never;
    impl Product for Never {
        fn abt(&mut self, _: &mut [f32], _: &[f32], _: &[f32], _: usize) -> bool {
            false
        }
    }
    assert_eq!(faster(&mut Never, (8, 4, 4), || 0), 0);

    use crate::view::View;
    use uiwire::pool::{Loom, Snap};
    use uiwire::{Event, Node};
    fn texts(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Scroll { children, .. }
                | Node::Col { children, .. }
                | Node::Row { children, .. } => texts(children, out),
                Node::Text { text, .. } => out.push(text.clone()),
                _ => {}
            }
        }
    }
    let shown = |loom: Loom| {
        let mut v = View::default();
        let loom = Loom { on: true, judged: 100, bits: 150, counts: 200, learned: 9, ..loom };
        let snap = Snap { at: 7, loom: Some(loom), ..Snap::default() };
        assert!(v.event(&Event::Pool { data: snap.encode() }));
        let mut out = Vec::new();
        texts(&v.frame().nodes, &mut out);
        out
    };
    let has = |seen: &[String], what: &str| seen.iter().any(|t| t.contains(what));
    // No GPU a program reaches: nothing is said of one.
    assert!(!has(&shown(Loom::default()), "GPU"));
    // One that is faster trains beside the CPU, and its products are counted.
    let seen = shown(Loom { gpu: 345, products: 12_345, ..Loom::default() });
    let said = "Its GPU trains beside its CPU: it multiplies 3.4 times as fast, 12,345 products";
    assert!(has(&seen, said), "{seen:?}");
    // One that is faster and has been given no network yet (its node's lines so far were
    // trained faster by the CPU).
    let seen = shown(Loom { gpu: 150, ..Loom::default() });
    assert!(
        has(&seen, "multiplies 1.5 times as fast as its CPU: it is given the networks"),
        "{seen:?}"
    );
    // One that is slower is said, and left alone.
    let seen = shown(Loom { gpu: 60, ..Loom::default() });
    assert!(
        has(&seen, "multiplies 0.6 times as fast as its CPU: the CPU trains alone"),
        "{seen:?}"
    );
}

#[test]
fn a_line_is_trained_by_whichever_is_faster_on_it_here() {
    use tiny::{By, Plain};
    // A clock that a step by the multiplier moves `there` on and a step by the node `here`.
    // It is read before and after each step of a line's trial, whose order is fixed: three by
    // the multiplier, then two by the node.
    let run = |there: u64, here: u64| {
        let mut a = Node::new("a", LIMITS, 1, 1);
        for t in texts(160) {
            a.learn(t.as_bytes());
        }
        a.mul = Some(Box::new(By::new(Plain)));
        let reads = std::rc::Rc::new(std::cell::Cell::new(0u64));
        let seen = reads.clone();
        a.clock = Some(Box::new(move || {
            let read = seen.get();
            seen.set(read + 1);
            let took = |step: u64| if step < 3 { there } else { here };
            // The steps done, and this one too if it is read after it.
            (0..read / 2 + read % 2).map(took).sum()
        }));
        assert!(a.train(12));
        (a.mul.as_ref().map_or(0, |m| m.made()), reads.get())
    };
    // The multiplier is faster: after its three steps and the node's two, the rest are its.
    let (fast, reads) = run(10, 50);
    // (The clock is read around each of the five steps of the trial, and never after.)
    assert_eq!(reads, 10);
    // The multiplier is slower: only the trial's three steps were its.
    let (slow, _) = run(50, 10);
    assert!(slow > 0 && fast == slow * 10 / 3, "{fast} {slow}");
    // With no clock the multiplier trains every step, as it was given.
    let mut a = Node::new("a", LIMITS, 1, 1);
    for t in texts(160) {
        a.learn(t.as_bytes());
    }
    a.mul = Some(Box::new(By::new(Plain)));
    assert!(a.train(12));
    assert_eq!(a.mul.as_ref().map_or(0, |m| m.made()), slow * 4);
}

#[test]
fn a_device_holds_a_larger_network_only_if_its_multiplier_trains_it_well() {
    use tiny::{By, Plain};
    // A node that may hold every shape, those past the smallest only by its multiplier, each
    // step in a budget of 100. Its clock: the multiplier's steps take `there`, its own `here`.
    let node = |there: u64, here: u64| {
        let all = Limits { most: 400_000, ..LIMITS };
        let mut a = Node::new("a", all, 1, 1);
        for t in texts(160) {
            a.learn(t.as_bytes());
        }
        a.mul = Some(Box::new(By::new(Plain)));
        (a.beyond, a.budget) = (shape(SHAPES[0]).params(), 100);
        let reads = std::rc::Rc::new(std::cell::Cell::new(0u64));
        a.clock = Some(Box::new(move || {
            let read = reads.get();
            reads.set(read + 1);
            // Each line's trial is five steps, each read before and after.
            let took = |step: u64| if step % 5 < 3 { there } else { here };
            (0..read / 2 + read % 2).map(took).sum()
        }));
        a
    };
    let (largest, tab) = (shape(SHAPES[3]).params(), shape(SHAPES[0]).params());
    // The multiplier is faster and in the budget: the largest shape, begun first, is held.
    let mut a = node(50, 90);
    assert!(a.train(8));
    assert_eq!(a.training(), (largest, 0));
    // Faster, but a step is past the budget: each larger shape is tried once, the largest
    // first, found too heavy and begun no more; the node trains what a tab trains.
    let mut a = node(150, 300);
    for _ in 0..4 {
        assert!(a.train(8));
    }
    assert_eq!(a.training(), (tab, 3));
    // In the budget, but the node itself is faster: no gain from the multiplier, the same.
    let mut a = node(90, 50);
    for _ in 0..4 {
        assert!(a.train(8));
    }
    assert_eq!(a.training(), (tab, 3));
}
