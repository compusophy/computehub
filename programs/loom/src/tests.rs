use tiny::{Model, Trainer};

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

fn card(seed: u64) -> Card {
    let model = Model::new(shape(SHAPES[0]), seed).expect("a shape of the ladder");
    Card { parent: 7, maker: "a maker".into(), steps: 3, model }
}

const LIMITS: Limits = Limits { most: 30_000, keep: 2, judge: 64 };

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
    let mut t = Trainer::new(card(5).model, 2);
    let windows = a.tape.windows(Use::Learn, 64, 400);
    for step in 0..150 {
        let batch: Vec<Vec<u32>> =
            (0..8).map(|k| windows[(8 * step + k) % windows.len()].clone()).collect();
        t.step(&batch, 2e-3, 1.0);
    }
    let trained = Card { parent: 0, maker: "a".into(), steps: 150, model: t.model };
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
    let mut t = Trainer::new(card(5).model, 1);
    let windows = node.tape.windows(Use::Learn, 64, 400);
    for step in 0..150 {
        let batch: Vec<Vec<u32>> =
            (0..8).map(|k| windows[(8 * step + k) % windows.len()].clone()).collect();
        t.step(&batch, 2e-3, 1.0);
    }
    let trained = Card { parent: 0, maker: "id0 A".into(), steps: 150, model: t.model };
    let out = answer(&format!("5 10 c{}", hex(&trained.bytes())), &mut b);
    let n = numbers(&out);
    assert!(n[0] == 0 && n[1] < n[3], "it trained nothing and reads better than its counts");
    let kept = format!(" k{:016x},{:016x},150,{},{}", trained.name(), 0, 23_040, hex(b"id0 A"));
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
    use crate::view::{CORES, FREE, View};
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
    };
    let loom = Loom {
        on: true,
        cores: 1,
        bits: 45_352,
        counts: 50_287,
        judged: 31_597,
        learned: 1_498_072,
        steps: 2600,
        cards: vec![card(1, 0, "id0 Desk"), card(2, 1, "id1 Laptop"), card(3, 9, "id0 Desk")],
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
        "This device \u{b7} 3,000 bits",
        "Laptop \u{b7} 1,000 bits",
    ] {
        assert!(shown.contains(said), "{said}: {shown}");
    }
    // Taps ask the pool, and the window says it shows every so often.
    assert!(v.event(&Event::Click { id: FREE }) && v.event(&Event::Click { id: CORES }));
    assert!(v.event(&Event::Tick { ms: 0 }));
    assert_eq!(asks(&v.frame()), ["loom free on", "loom cores 0", "loom watch"]);
    assert!(!v.event(&Event::Click { id: 77 }));
}
