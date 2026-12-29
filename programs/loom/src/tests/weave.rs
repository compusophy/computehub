//! The node's reading by its weave ([`Node::reading`]): what it reads in, by which rows, and
//! that it is made of what the node holds now and of nothing a gift taught a way of looking.

use weave::Weave;

use super::{LIMITS, card, named, sent};
use crate::card::Card;
use crate::gift::Gift;
use crate::node::FOUND;
use crate::tape::Use;
use crate::{Limits, Node, VOCAB};

/// The node of the writer's test: texts with names of their own, as a node learns them, with
/// the ways of looking and the network it keeps of forty tries.
fn named_node() -> Node {
    let mut node = Node::new("a", Limits { keep: 6, ..LIMITS }, 3, 1);
    node.looks = true;
    (0..200).for_each(|i| node.learn(&named(i)));
    assert!(node.hear(card(5)) || node.work(30) || !node.kept.is_empty() || node.propose());
    (0..40).for_each(|_| _ = node.propose());
    node
}

/// The windows a node judges by, as it holds them.
fn judged(node: &Node) -> Vec<Vec<u32>> {
    node.tape.texts(Use::Judge, node.limits.judge)
}

/// The bits a product of `node`'s judging rows spends on what it judges, each row raised to
/// the same weight (one over their number), learning nothing.
fn equal_product(node: &mut Node) -> f64 {
    let held = node.held();
    let node = &*node;
    let mut bits = 0.0;
    for w in &judged(node) {
        let mut j = node.judging(w, recall::Recall::new(held.clone()));
        for &t in &w[1..] {
            let rows = j.each().to_vec();
            let n = rows.len() / VOCAB;
            let s: Vec<f64> = (0..256)
                .map(|b| (0..n).map(|r| f64::from(rows[r * VOCAB + b]).ln() / n as f64).sum())
                .collect();
            let top = s.iter().fold(f64::MIN, |a, b| a.max(*b));
            let all: f64 = s.iter().map(|s| (s - top).exp()).sum();
            bits -= ((s[t as usize] - top).exp() / all).log2();
            j.step(t as u8);
        }
    }
    bits
}

#[test]
fn the_weave_reads_in_fewer_bits_than_the_mix() {
    let mut node = named_node();
    let (mix, bytes) = node.bits();
    let reading = node.reading();
    let product = equal_product(&mut node);
    // (0.789 of the mix's bits, and 0.567 of a product's whose weights learn nothing.)
    assert_eq!(reading.bytes, bytes);
    assert!(reading.bits <= 0.9 * mix, "{} against the mix's {mix}", reading.bits);
    assert!(reading.bits <= 0.9 * product, "{} against a product's {product}", reading.bits);
}

#[test]
fn the_judged_rows_are_the_rows_a_writer_makes_where_no_gift_is() {
    // Ways of looking at all the text learned from and at the text at hand alone, and a
    // network whose context is shorter than a judged text: no gift.
    let build = |network: bool| {
        let mut node = Node::new("a", Limits { keep: 8, ..LIMITS }, 3, 1);
        node.looks = true;
        (0..200).for_each(|i| node.learn(&named(i)));
        for look in [FOUND[0], FOUND[1], FOUND[2], FOUND[3], FOUND[6]] {
            node.hold(sent(look));
        }
        if network {
            node.hold(card(5));
        }
        node.bits();
        node
    };
    let mut node = build(true);
    let held = node.held();
    let here = node.kept.iter().filter(|k| k.card.look().is_some_and(|l| l.here)).count();
    assert!(here >= 2 && node.kept.iter().any(|k| k.card.net().is_some()));
    let net = 1 + node.order().iter().position(|&i| node.kept[i].card.net().is_some()).unwrap();
    let (mut bytes, mut worst) = (0, 0.0f32);
    for w in &judged(&node) {
        let recall = || recall::Recall::new(held.clone());
        let (mut judging, mut live) =
            (node.judging(w, recall()), node.live(Weave::new(1), recall()));
        for &t in &w[1..] {
            let (a, b) = (judging.each().to_vec(), live.each().to_vec());
            for (r, (a, b)) in a.chunks_exact(VOCAB).zip(b.chunks_exact(VOCAB)).enumerate() {
                if r == net {
                    let apart = a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max);
                    worst = worst.max(apart);
                } else {
                    assert!(a == b, "row {r} at byte {bytes}");
                }
            }
            judging.step(t as u8);
            live.step(t as u8);
            bytes += 1;
        }
    }
    // (Natively they are the same to the last bit.)
    assert!(bytes > 1000 && worst <= 1e-6, "the network's rows are {worst} apart");
    // Without the network: the reading is what live writers read with one weave carried from
    // text to text, to the last bit, and what the lab's reads say.
    let mut node = build(false);
    let reading = node.reading();
    let held = node.held();
    let (mut weave, mut recall) = (Weave::new(node.rows()), recall::Recall::new(held));
    let mut bits = 0.0;
    for w in &judged(&node) {
        let mut writer = node.live(weave, recall);
        w[1..].iter().for_each(|&t| bits += writer.read(t as u8).0);
        (weave, recall) = writer.into_parts();
    }
    assert_eq!(bits.to_bits(), reading.bits.to_bits());
    let windows = judged(&node);
    let read: f64 = node.reads_of(&windows).iter().map(|r| r.0).sum();
    assert!((read - reading.bits).abs() <= 1e-12 * reading.bits, "{read} {}", reading.bits);
}

#[test]
fn a_gift_never_moves_what_the_weave_reads_by() {
    use crate::gift::GIFT;
    // As a gift never moves what a card is judged by (see that test): what every device holds
    // out, spelled with a space after every byte, kept whatever the rule says; and a look
    // written for it, which passes over spaces, held by both nodes.
    let (mut plain, mut given) = (Node::new("n", LIMITS, 3, 1), Node::new("n", LIMITS, 3, 1));
    for i in 0..300 {
        plain.learn_public(&named(i));
        given.learn_public(&named(i));
    }
    let held: Vec<u8> = given.tape.of(Use::Judge).flat_map(|c| c.1.clone()).collect();
    let spelled: Vec<u8> = held.iter().flat_map(|b| [*b, b' ']).collect();
    let gifts = spelled.chunks(GIFT).filter_map(|part| Gift::new("id9 A stranger", part));
    assert!(gifts.filter(|g| given.take_if(g, |_| true)).count() >= 1);
    let look = sent("r = b == ' ' ? r : r << 8 | b; see r & 16777215 @tape");
    plain.hold(look.clone());
    given.hold(look);
    // The figure: the gift reaches it only by the counts' row.
    let (a, b) = (plain.reading().bits, given.reading().bits);
    // What a live writer reads, by all the text learned from: the gift told the look.
    let windows = judged(&plain);
    let live = |n: &mut Node| n.reads_of(&windows).iter().map(|r| r.0).sum::<f64>();
    let (c, d) = (live(&mut plain), live(&mut given));
    // (1.026 and 0.686 of the bits without the gift.)
    assert!(b > 0.97 * a, "the figure {b} with the gift, {a} without");
    assert!(d < 0.85 * c, "a writer's {d} with the gift, {c} without");
    // Forgotten, the gift leaves the figure as it was.
    for name in given.gifts.keys().copied().collect::<Vec<_>>() {
        assert!(given.forget(name));
    }
    let b = given.reading().bits;
    assert!((b - a).abs() <= 1e-9 * a, "{b} after forgetting, {a} never given");
}

#[test]
fn a_gift_moves_the_weave_little_more_than_the_counts() {
    use crate::node::Taken;
    // Honest gifts: apps of the kind every device reads, which teach the counts something of
    // the judged text. What the weave reads it at moves by little more than what the counts
    // alone read it at (the recall holds no gift); and a writer's weave, whose ways of looking
    // read the gifts too, reads otherwise than the figure, where before the gifts the two read
    // alike to the last bit (see above).
    let mut node = Node::new("n", Limits { keep: 6, ..LIMITS }, 3, 1);
    node.looks = true;
    (0..100).for_each(|i| node.learn_public(&named(i)));
    FOUND.iter().take(6).for_each(|look| node.hold(sent(look)));
    let windows = judged(&node);
    let live = |n: &mut Node| n.reads_of(&windows).iter().map(|r| r.0).sum::<f64>();
    let (read, counts, by_all) = (node.reading().bits, node.counts_bits(), live(&mut node));
    let app = |i: usize| (i..i + 4).flat_map(named).collect::<Vec<u8>>();
    let gift = |k: usize| Gift::new("id9 A stranger", &app(5000 + 4 * k)).expect("a text");
    let kept = (0..24).filter(|&k| node.take(&gift(k)) == Taken::Kept).count();
    let (read2, counts2, by_all2) = (node.reading().bits, node.counts_bits(), live(&mut node));
    let (moved, by_counts) = ((read2 - read) / read, (counts2 - counts) / counts);
    let by_writer = (by_all2 - by_all) / by_all;
    // (Fifteen kept: the counts' bits 2.41% fewer; the weave's 1.88% more, a writer's 1.36%
    // more. These texts are made of a few words over and over, and the recall reads them at
    // 0.31 bits a byte, so the weave is the recall's but for a little: a counts' row that knows
    // more of what the recall knows already only takes from it.)
    println!("{kept} gifts kept: the weave moved {moved}, the counts {by_counts}");
    println!("a writer's weave moved {by_writer}");
    assert!(kept >= 4 && by_counts.abs() > 0.002, "{kept} kept, the counts moved {by_counts}");
    assert!(moved.abs() <= 2.0 * by_counts.abs() + 0.002, "{moved} against {by_counts}");
    assert!((by_all - read).abs() <= 1e-9 * read, "{by_all} against {read}");
    assert!((by_all2 - read2).abs() > 1e-4 * read2, "{by_all2} against {read2}");
}

#[test]
fn the_figure_hangs_on_the_set_not_the_order() {
    let node = |looks: &[&str]| {
        let mut n = Node::new("n", Limits { keep: 8, ..LIMITS }, 3, 1);
        (0..200).for_each(|i| n.learn(&named(i)));
        looks.iter().for_each(|l| n.hold(sent(l)));
        n
    };
    let five = [FOUND[0], FOUND[1], FOUND[2], FOUND[4], FOUND[5]];
    let mut turned = five;
    turned.reverse();
    turned.swap(1, 3);
    let (mut a, mut b) = (node(&five), node(&turned));
    let names = |n: &Node| n.kept.iter().map(|k| k.name).collect::<Vec<_>>();
    assert_ne!(names(&a), names(&b));
    assert_eq!(a.key(), b.key());
    let (x, y) = (a.reading(), b.reading());
    assert_eq!((x.bits.to_bits(), x.digest), (y.bits.to_bits(), y.digest));
    assert_eq!(x, y);
    // And another set is another key.
    assert_ne!(node(&five[..4]).key(), a.key());
}

#[test]
fn a_reading_is_made_of_what_the_node_holds_now() {
    // A node that keeps, swaps a card into its parent's place, lets one go for room, keeps a
    // gift, forgets it and learns new text, against a node built afresh to hold the same at
    // each step: their readings, to the last bit.
    let public: Vec<Vec<u8>> = (0..240).map(named).collect();
    let own: Vec<Vec<u8>> = (600..660).map(named).collect();
    let limits = Limits { keep: 3, ..LIMITS };
    let afresh = |own: &[Vec<u8>], gifts: &[Gift], cards: &[Card]| {
        let mut n = Node::new("n", limits, 3, 1);
        public.iter().for_each(|t| n.learn_public(t));
        own.iter().for_each(|t| n.learn(t));
        gifts.iter().for_each(|g| assert!(n.take_if(g, |_| true)));
        cards.iter().for_each(|c| n.hold(c.clone()));
        n
    };
    let cards = |n: &Node| n.kept.iter().map(|k| k.card.clone()).collect::<Vec<_>>();
    let same = |node: &mut Node, own: &[Vec<u8>], gifts: &[Gift], what: &str| {
        let mut other = afresh(own, gifts, &cards(node));
        let (x, y) = (node.reading(), other.reading());
        assert_eq!((x.bits.to_bits(), x.digest), (y.bits.to_bits(), y.digest), "{what}");
        assert_eq!(node.key(), other.key(), "{what}");
    };
    let mut node = afresh(&own[..30], &[], &[]);
    // Kept: a look at the word being written, in the text at hand.
    let weak = sent("see word @here");
    assert!(node.hear(weak.clone()));
    same(&mut node, &own[..30], &[], "a card kept");
    // A card grown from it that reads far better takes its place.
    let strong = Card { parent: weak.name(), ..sent("see last & 65535 @here") };
    assert!(node.hear(strong.clone()));
    assert!(node.kept.iter().all(|k| k.name != weak.name()), "{:?}", cards(&node));
    same(&mut node, &own[..30], &[], "a card in its parent's place");
    // More than it can hold: the one it would miss least goes.
    let held = node.kept.len();
    let kept = FOUND.iter().filter(|l| node.hear(sent(l))).count();
    assert!(held + kept > 3 && node.kept.len() == 3, "{held} held, {kept} kept");
    same(&mut node, &own[..30], &[], "a card let go");
    // A gift kept, which every way of looking counts from then on.
    let gift = Gift::new("id9 A stranger", &(7000..7004).flat_map(named).collect::<Vec<_>>());
    let gift = gift.expect("a text");
    assert!(node.take_if(&gift, |_| true));
    same(&mut node, &own[..30], std::slice::from_ref(&gift), "a gift kept");
    assert!(node.forget(gift.name()));
    same(&mut node, &own[..30], &[], "a gift forgotten");
    own[30..].iter().for_each(|t| node.learn(t));
    same(&mut node, &own, &[], "new text");
}

#[test]
fn the_key_moves_with_all_a_reading_is_made_of() {
    use crate::card::{Body, Table};
    use crate::way::Way;
    // Each of these moves what a node reads by while the cards it keeps and the chunks it
    // holds stay as they were: a text held as a gift, not as its own; a gift's chunk its own
    // text too; a text lent it; counts lent for a card it keeps, folded into it. Each time its
    // key moves as well: the open node is read anew only where its key moved, and a writer
    // begins warm only from a reading of the same key.
    let look = sent(FOUND[2]);
    let given: Vec<u8> = (7000..7004).flat_map(named).collect();
    let gift = Gift::new("id9 A stranger", &given).expect("a text");
    let node = |lent: Vec<Vec<u8>>| {
        let mut n = Node::new("n", Limits { keep: 6, ..LIMITS }, 3, 1);
        (0..240).for_each(|i| n.learn_public(&named(i)));
        n.lent = lent;
        n
    };
    let state = |n: &mut Node| (n.reading().digest, n.key());
    let chunks = |n: &Node| n.tape.chunks.keys().copied().collect::<Vec<u64>>();
    let moved = |a: (u64, u64), b: (u64, u64), what: &str| {
        assert_ne!(a.0, b.0, "{what}: the reading did not move");
        assert_ne!(a.1, b.1, "{what}: the reading moved and the key did not");
    };
    // The same text as its own, and as a gift kept: the same chunks, the same card.
    let (mut own, mut gifted) = (node(Vec::new()), node(Vec::new()));
    own.learn(&given);
    assert!(gifted.take_if(&gift, |_| true));
    own.hold(look.clone());
    gifted.hold(look.clone());
    assert_eq!(chunks(&own), chunks(&gifted));
    moved(state(&mut own), state(&mut gifted), "a gift, not its own text");
    // Then that text its own too: the gift is kept, and its chunk is read as its own.
    let before = (state(&mut gifted), chunks(&gifted), gifted.gifts.clone());
    gifted.learn(&given);
    assert_eq!((chunks(&gifted), gifted.gifts.clone()), (before.1, before.2));
    moved(before.0, state(&mut gifted), "a gift's chunk its own too");
    // A text lent it, which its ways of looking count with its own.
    let mut lent = node(vec![(8000..8040).flat_map(named).collect()]);
    lent.learn(&given);
    lent.hold(look.clone());
    assert_eq!(chunks(&lent), chunks(&own));
    moved(state(&mut own), state(&mut lent), "a text lent");
    // A card with counts lent, and more lent for its look by another, folded into it.
    let way = Way::of(&look).expect("a way of looking");
    let Body::Look(seeing) = &look.body else { unreachable!("a look") };
    let lends = |texts: Vec<Vec<u8>>, maker: &str| {
        let table = Table::of(&way.count(texts.iter()), usize::MAX).expect("counts");
        let body = Body::Lent(seeing.clone(), table);
        Card { parent: 0, maker: maker.into(), steps: 0, body }
    };
    let mut folding = node(Vec::new());
    folding.learn(&given);
    folding.hold(lends((9000..9040).map(named).collect(), "id1 B"));
    let before = state(&mut folding);
    let judged: Vec<Vec<u8>> = folding.tape.of(Use::Judge).map(|c| c.1.clone()).collect();
    assert!(folding.hear(lends(judged, "id2 C")));
    assert!(folding.kept.len() == 1 && folding.kept[0].with.len() == 1);
    moved(before, state(&mut folding), "counts lent, folded into a card");
}

#[test]
fn reading_and_writing_change_nothing_kept() {
    // Two nodes with one seed try the same ways of looking; one also reads and writes after
    // each try. They end alike, to the last bit of what the mix reads.
    let node = || {
        let mut n = Node::new("n", Limits { keep: 6, ..LIMITS }, 5, 1);
        n.looks = true;
        (0..200).for_each(|i| n.learn(&named(i)));
        n
    };
    // (Twenty-six tries go by no dice: the known methods, then the looks dice found.)
    let (mut quiet, mut busy) = (node(), node());
    for k in 0..50 {
        assert_eq!(quiet.propose(), busy.propose(), "try {k}");
        busy.reading();
        crate::member::wrote(&mut busy, b"state ", k);
    }
    let names = |n: &Node| n.kept.iter().map(|k| k.name).collect::<Vec<_>>();
    assert!(quiet.kept.len() >= 2, "{} kept", quiet.kept.len());
    assert_eq!(names(&quiet), names(&busy));
    assert_eq!((&quiet.told, &quiet.ledger), (&busy.told, &busy.ledger));
    assert_eq!(quiet.bits().0.to_bits(), busy.bits().0.to_bits());
    assert_eq!(quiet.reading(), busy.reading());
}

#[test]
fn the_weave_writes_by_what_it_reads_and_learns_only_what_it_is_given() {
    let mut node = named_node();
    // A text it has not seen, given a byte at a time to a writer from the fixed start: the
    // bits its weave spends are the bits the node's weave spends reading it.
    let unseen = named(1999);
    let window = vec![crate::tape::tokens(&unseen)];
    let read = node.reads_of(&window)[0].0;
    let mut w = node.writer();
    let given: f64 = unseen.iter().map(|b| w.push(*b)).sum();
    assert_eq!(given.to_bits(), read.to_bits());
    // Every next byte has a chance, the end of the text none, and they are all there is.
    let spread = w.spread();
    assert!(spread[..256].iter().all(|p| *p > 0.0) && spread[256] == 0.0);
    assert!((spread.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{}", spread.iter().sum::<f32>());
    // What it draws teaches its weave nothing.
    let learned = w.weave().learned();
    let mut rng = tiny::Rng::new(4);
    (0..200).for_each(|_| _ = w.draw(0.75, &mut rng));
    assert_eq!(w.weave().learned(), learned);
    assert!(w.text().len() == unseen.len() + 200);
    // One seed writes one text, two seeds two.
    let text = |node: &mut Node, seed: u64| crate::member::wrote(node, b"state ", seed);
    let (a, b) = (text(&mut node, 1), text(&mut node, 2));
    assert_eq!(text(&mut node, 1), a);
    assert_ne!(a, b);
}

#[test]
fn writing_starts_warm_only_from_its_own_cards() {
    let mut node = named_node();
    let reading = node.reading();
    let write = |w: &mut crate::Writer, seed: u64| {
        b"state ".iter().for_each(|b| _ = w.push(*b));
        let mut rng = tiny::Rng::new(seed);
        (0..120).for_each(|_| _ = w.draw(0.75, &mut rng));
        w.text().to_vec()
    };
    // From the reading of the cards it keeps, it writes otherwise than from nothing.
    let warm = write(&mut node.writer_from(&reading), 3);
    let cold = write(&mut node.writer(), 3);
    assert_ne!(warm, cold);
    // A card kept since, one let go, or one in another's place (as many cards, other rows):
    // the reading is of other cards, and it writes from nothing.
    node.hold(sent(FOUND[9]));
    assert_eq!(write(&mut node.writer_from(&reading), 3), write(&mut node.writer(), 3));
    node.kept.pop();
    assert_eq!(write(&mut node.writer_from(&reading), 3), warm);
    let held = node.kept.len();
    let gone = node.kept.remove(0);
    assert_eq!(write(&mut node.writer_from(&reading), 3), write(&mut node.writer(), 3));
    node.hold(sent(FOUND[9]));
    assert!(node.kept.len() == held && node.kept.iter().all(|k| k.name != gone.name));
    assert_eq!(write(&mut node.writer_from(&reading), 3), write(&mut node.writer(), 3));
    // The cards it read by again: warm again.
    node.kept.pop();
    node.kept.insert(0, gone);
    assert_eq!(write(&mut node.writer_from(&reading), 3), warm);
    // Nor from a reading of the same cards by another node, over other text, nor from its
    // own made before it learned more: that weave learned on other rows.
    let mut other = Node::new("b", Limits { keep: 6, ..LIMITS }, 3, 1);
    other.looks = true;
    (300..500).for_each(|i| other.learn(&named(i)));
    node.kept.iter().for_each(|k| other.hold(k.card.clone()));
    let theirs = other.reading();
    assert_eq!(write(&mut node.writer_from(&theirs), 3), write(&mut node.writer(), 3));
    (500..520).for_each(|i| node.learn(&named(i)));
    assert_eq!(write(&mut node.writer_from(&reading), 3), write(&mut node.writer(), 3));
    let now = node.reading();
    assert_ne!(write(&mut node.writer_from(&now), 3), write(&mut node.writer(), 3));
}

#[test]
fn a_figure_is_made_only_when_asked() {
    use crate::member::{Member, answer, hex};
    let public: String = (0..200).map(|i| format!(" p{}", hex(&named(i)))).collect();
    let own: String = (1000..1060).map(|i| format!(" t{}", hex(&named(i)))).collect();
    let word = |out: &str, kind: char| {
        out.split(' ').skip(6).find(|w| w.starts_with(kind)).map(String::from).unwrap_or_default()
    };
    let open = |out: &str| word(out, 'b').split(',').skip(3).collect::<Vec<_>>().join(",");
    let mut m: Option<Member> = None;
    let passes = |m: &Option<Member>| m.as_ref().map_or((9, 9), |m| m.passes);
    // Lines that bring text, train, try ways of looking and keep cards make no figure: what
    // is said is the figures last made, none yet.
    let first = answer(&format!("0 5 w{}{public}{own}", hex(b"id1 A")), &mut m);
    for k in 0..8 {
        let out = answer(&format!("20 {} j", 6 + k), &mut m);
        assert_eq!((word(&out, 'r').as_str(), open(&out).as_str()), ("r0,0", "0,0,0,0,0"));
    }
    assert!(word(&first, 'r') == "r0,0" && passes(&m) == (0, 0));
    // Asked: both nodes read. Asked again with nothing new to the open node: the node reads
    // again, never skipped; the open node, whose key is all public, does not.
    let a = answer("0 20 v", &mut m);
    assert_eq!(passes(&m), (1, 1));
    assert!(word(&a, 'r') != "r0,0" && !open(&a).starts_with("0,"), "{a:.300}");
    let b = answer("0 21 v", &mut m);
    assert_eq!((passes(&m), open(&b)), ((2, 1), open(&a)));
    // A way of looking a stranger sent, which the open node keeps: it reads again.
    let way = sent(FOUND[3]);
    let c = answer(&format!("0 22 v o{}", hex(&way.bytes())), &mut m);
    assert!(super::says(&c, 'o').contains(&way.name()), "{c:.300}");
    assert_eq!(passes(&m), (3, 2));
    assert_ne!(open(&c), open(&b));
    // A text to write: the node reads first. A line that asks nothing says what was last read.
    let d = answer(&format!("0 23 s{}", hex(b"state ")), &mut m);
    assert!(passes(&m) == (4, 2) && d.contains(" s"));
    let e = answer("0 24", &mut m);
    assert_eq!((word(&e, 'r'), open(&e), passes(&m)), (word(&d, 'r'), open(&c), (4, 2)));
    // Once the node keeps a card it did not read with, the figure last read is of other cards:
    // none is said until it reads again.
    let names = |m: &Option<Member>| {
        let mut n: Vec<u64> =
            m.as_ref().map(|m| m.node.kept.iter().map(|k| k.name).collect()).unwrap_or_default();
        n.sort_unstable();
        n
    };
    let before = names(&m);
    let mut line = 25;
    for look in FOUND.iter().skip(4) {
        let way = sent(look);
        for text in [format!(" o{}", hex(&way.bytes())), String::new()] {
            let out = answer(&format!("0 {line}{text}"), &mut m);
            line += 1;
            if names(&m) != before {
                assert_eq!(word(&out, 'r'), "r0,0", "{out:.300}");
            }
        }
        if names(&m) != before {
            break;
        }
    }
    assert_ne!(names(&m), before, "the node kept no card it was sent");
    let g = answer(&format!("0 {line} v"), &mut m);
    assert!(word(&g, 'r') != "r0,0", "{g:.300}");
}

/// `cargo test --release -p compusophy-loom -- --ignored --nocapture how_long_a_reading`: what
/// a reading costs on the page's seed, natively, and its bits as they stand, with the ways of
/// looking `TRIES` (40) tries keep.
#[test]
#[ignore]
fn how_long_a_reading_takes() {
    let seed = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/tape/seed.txt");
    let seed = std::fs::read_to_string(seed).expect("the page's seed");
    let tries = std::env::var("TRIES").ok().and_then(|t| t.parse().ok()).unwrap_or(40);
    let mut node = Node::new("n", crate::member::LIMITS, 7, 1);
    node.looks = true;
    seed.split("\n\u{c}\n").filter(|t| !t.is_empty()).for_each(|t| node.learn_public(t.as_bytes()));
    (0..tries).for_each(|_| _ = node.propose());
    let (mix, bytes) = node.bits();
    let start = std::time::Instant::now();
    let reading = node.reading();
    let took = start.elapsed().as_secs_f64();
    println!(
        "{:.1} us a byte, {} bytes, {} cards: {:.4} bits a byte (the mix {:.4}); {:#018x} {:#018x}",
        took * 1e6 / bytes as f64,
        bytes,
        node.kept.len(),
        reading.bits / bytes as f64,
        mix / bytes as f64,
        reading.bits.to_bits(),
        reading.digest
    );
    let (bits, bytes, _) = node.tested();
    println!("on the text it only tests on: {:.4} bits a byte, {bytes} bytes", bits / bytes as f64);
}
