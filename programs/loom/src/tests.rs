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

const LIMITS: Limits = Limits { most: 30_000, keep: 2 };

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
