//! A node beside a strong model's lists: what the member says of the two, and what the window
//! makes of it.

use super::*;
use crate::beside::Reader;
use crate::member::{Member, answer, hex};
use crate::pair::{Bits, Lists, Place, SAID, record};
use crate::tape::{Use, name, role};

/// A model's lists for `text`, two bytes a token: it thinks the token that came as likely as
/// not, a wrong one a little, and its first byte alone somewhat (so that no look is needed).
fn lists(text: &[u8]) -> Vec<u8> {
    let one = |t: &[u8]| {
        let mut likely = vec![(t, 0.5), (&b"zz"[..], 0.2)];
        likely.extend((t.len() > 1).then_some((&t[..1], 0.05)));
        record(&Place::along(&likely, t, SAID), &[])
    };
    text.chunks(2).flat_map(one).collect()
}

/// The word that gives a node reader `by`'s lists for `text`, on which the model spent `nats`.
fn word(by: u32, text: &[u8], nats: u64) -> String {
    let l = lists(text);
    format!(" m{by},{},{nats},{},0,{}", name(text), l.len(), hex(&l))
}

/// What the answer says of the pair.
fn pair(answer: &str) -> Option<Vec<u64>> {
    let said = answer.split(' ').skip(6).find_map(|w| w.strip_prefix('v'))?;
    Some(said.split(',').map(|n| n.parse().expect("a number")).collect())
}

#[test]
fn a_member_reads_beside_a_models_lists_and_nothing_else_of_it_changes() {
    let public: String = (0..300).map(|i| format!(" p{}", hex(&named(i)))).collect();
    let mine: Vec<Vec<u8>> = (1000..1060).map(named).collect();
    let own: String = mine.iter().map(|t| format!(" t{}", hex(t))).collect();
    let (mut with, mut without): (Option<Member>, Option<Member>) = (None, None);
    let mut both = |line: &str, more: &str| {
        let (a, b) = (answer(&[line, more].concat(), &mut with), answer(line, &mut without));
        // Whatever a model says, the rest of the answer is word for word what it would have
        // been: what the open node and the node hold, keep and say.
        let rest = |s: &str| {
            s.split(' ').skip(6).filter(|w| !w.starts_with('v')).map(String::from).collect()
        };
        let (rest_a, rest_b): (Vec<String>, Vec<String>) = (rest(&a), rest(&b));
        assert_eq!(rest_a, rest_b, "{line:.60}");
        assert_eq!(pair(&b), None);
        a
    };
    both(&format!("0 5 w{} j{public}{own}", hex(b"id1 A")), "");
    let held = |texts: &[Vec<u8>], of: Use| -> Vec<Vec<u8>> {
        texts.iter().filter(|t| role(name(t)) == of).take(3).cloned().collect()
    };
    let common: Vec<Vec<u8>> = (0..300).map(named).collect();
    let kinds = [held(&common, Use::Judge), held(&common, Use::Test), held(&mine, Use::Judge)];
    assert!(kinds.iter().all(|k| !k.is_empty()));
    let all: Vec<&Vec<u8>> = kinds.iter().flatten().collect();
    let words: String = all.iter().map(|t| word(4, t, 2048 * 100)).collect();
    // No figure until one is asked for; then a text a line, and after the last the figures of
    // each kind of text.
    assert_eq!(pair(&both("0 6", &words)), None);
    assert_eq!(pair(&both("0 7 v", "")), None);
    for _ in 1..all.len() {
        assert_eq!(pair(&both("0 7", "")), None);
    }
    let said = pair(&both("0 7", "")).expect("figures");
    assert_eq!(said.len(), 13);
    assert_eq!(said[0], 4);
    let mut other = without_lists(&public, &own);
    let texts: Vec<Vec<u8>> = {
        // (Read in the order of their names within each kind.)
        let sorted = |k: &Vec<Vec<u8>>| {
            let mut k = k.clone();
            k.sort_by_key(|t| name(t));
            k
        };
        kinds.iter().flat_map(sorted).collect()
    };
    let read: Vec<Lists> =
        texts.iter().map(|t| Lists::read(&lists(t), t.len()).expect("lists")).collect();
    let given: Vec<(&[u8], &Lists)> = texts.iter().map(|t| &t[..]).zip(&read).collect();
    // (Each is read by the node as it is at its line: its dice go on meanwhile.)
    let mut reader = Reader::default();
    let mut bits = Vec::new();
    for (text, lists) in &given {
        let node = &mut other.as_mut().expect("a member").node;
        bits.push(reader.read(node, text, lists).expect("bits"));
        answer("0 7", &mut other);
    }
    let mut at = 0;
    for (kind, said) in kinds.iter().zip(said[1..].chunks(4)) {
        let mut sum = Bits::default();
        bits[at..at + kind.len()].iter().for_each(|b| sum += *b);
        at += kind.len();
        let bytes: usize = kind.iter().map(Vec::len).sum();
        let model = kind.len() as f64 * 100.0 / std::f64::consts::LN_2;
        let want = [bytes as f64, sum.node, model, sum.multiplied].map(|x| x.round() as u64);
        assert_eq!(said, want);
        assert!(said[3] < said[1], "a model right half the time helps this node: {said:?}");
    }
    // Another model's lists are never read with the last one's.
    assert_eq!(pair(&both("0 8 v", &word(5, all[0], 2048))), None);
    let said = pair(&both("0 8", "")).expect("figures");
    assert_eq!((said[0], said[1], said[5], said[9]), (5, all[0].len() as u64, 0, 0));
    // Lists of a text it does not hold, that do not fit theirs, or a part with none before it,
    // are none; what was said stands.
    let odd = [
        word(5, b"a text nobody holds", 9),
        format!(" m5,{},9,3,0,{}", name(all[1]), hex(&[9, 9, 9])),
        format!(" m5,{},9,400,200,{}", name(all[1]), hex(&lists(all[1])[200..])),
        " m5,1,2".into(),
        " mx".into(),
        " m5,1,2,3,0,zz".into(),
    ];
    let again = pair(&both("0 9 v", &odd.concat())).expect("figures");
    assert_eq!(again, said);
    // However much a model says it spent, its sum is a number.
    let most: String = kinds[0].iter().map(|t| word(6, t, u64::MAX)).collect();
    both("0 10 v", &most);
    let read = kinds[0].iter().map(|_| pair(&both("0 10", ""))).last().flatten();
    assert!(
        read.is_some_and(|r| (r[0], r[3]) == (6, (u64::MAX as f64 / 2048.0 / 2f64.ln()) as u64))
    );
}

/// A line that reads a text beside a model's lists trains nothing, and none reads two: a text
/// takes about what a slice of training does, so when a line ends (and a stranger is asked for
/// its next card) does not say that a model is near.
#[test]
fn a_text_read_beside_a_model_takes_a_slices_place() {
    let public: String = (0..300).map(|i| format!(" p{}", hex(&named(i)))).collect();
    let mut m: Option<Member> = None;
    answer(&format!("1 5 w{}{public}", hex(b"id1 A")), &mut m);
    let trained = |line: &str, m: &mut Option<Member>| {
        let said = answer(line, m);
        (said.split(' ').next().map(|n| n.parse::<u32>().expect("a number")), pair(&said).is_some())
    };
    let held: Vec<Vec<u8>> =
        (0..300).map(named).filter(|t| role(name(t)) != Use::Learn).take(3).collect();
    let words: String = held.iter().map(|t| word(4, t, 9)).collect();
    assert_eq!(trained(&["2 6 v", &words].concat(), &mut m), (Some(2), false));
    assert_eq!(trained("2 7", &mut m), (Some(0), false));
    assert_eq!(trained("2 8 v", &mut m), (Some(0), false), "asked for again, it goes on");
    assert_eq!(trained("2 9", &mut m), (Some(0), true));
    // Then it trains again; lists that did not change are read again ten askings on.
    for k in 0..8 {
        assert_eq!(trained(&format!("2 {k} v"), &mut m), (Some(2), true));
    }
    assert_eq!(trained("2 30 v", &mut m), (Some(2), true));
    assert_eq!(trained("2 31", &mut m).0, Some(0));
}

/// A member that was given the same and no lists.
fn without_lists(public: &str, own: &str) -> Option<Member> {
    let mut m: Option<Member> = None;
    answer(&format!("0 5 w{} j{public}{own}", hex(b"id1 A")), &mut m);
    answer("0 6", &mut m);
    answer("0 7 v", &mut m);
    m
}

#[test]
fn the_window_shows_a_node_beside_a_model_and_asks_before_a_persons_own_files() {
    use crate::view::{READ, View};
    use uiwire::pool::{Loom, Pair, Read, Snap};
    use uiwire::{Event, Request};
    fn texts(nodes: &[uiwire::Node], out: &mut Vec<String>) {
        use uiwire::Node::{Col, Meter, Row, Scroll, Text, Toggle};
        for n in nodes {
            match n {
                Scroll { children, .. } | Col { children, .. } | Row { children, .. } => {
                    texts(children, out);
                }
                Text { text, .. } => out.push(text.clone()),
                Meter { value, .. } => out.push(format!("meter {value}")),
                Toggle { id, on, .. } if *id == READ => out.push(format!("read {on}")),
                _ => {}
            }
        }
    }
    let shown = |pair: Pair| {
        let mut v = View::default();
        let loom = Loom { on: true, judged: 100, bits: 150, counts: 200, pair, ..Loom::default() };
        let snap = Snap { at: 7, loom: Some(loom), ..Snap::default() };
        assert!(v.event(&Event::Pool { data: snap.encode() }));
        let mut out = Vec::new();
        texts(&v.frame().nodes, &mut out);
        v.event(&Event::Click { id: READ });
        let asked = v
            .frame()
            .requests
            .iter()
            .any(|r| matches!(r, Request::Colony { what } if what.starts_with("loom read ")));
        (out, asked)
    };
    let has = |seen: &[String], what: &str| seen.iter().any(|t| t.contains(what));
    // No model near: how to have one, and no switch.
    let (seen, _) = shown(Pair::default());
    assert!(has(&seen, "Beside a strong model") && has(&seen, "share one in Pool"));
    assert!(!has(&seen, "read false"));
    // One that has read some of what cards are judged by.
    let judged = Read { bytes: 4000, node: 5200, model: 3600, pair: 3000 };
    let by = "a model on Desk".to_string();
    let half = Pair {
        by,
        near: true,
        done: 4000,
        all: 9000,
        passes: 1200,
        ms: 61_000,
        judged,
        ..Pair::default()
    };
    let (seen, asked) = shown(half.clone());
    assert!(has(&seen, "This device and a model on Desk, together: 0.750 bits a byte"), "{seen:?}");
    assert!(has(&seen, "that model alone, shown nothing first, 0.900"));
    assert!(has(&seen, "this device's node alone, 1.300. On 4,000 bytes it judges cards by."));
    assert!(has(&seen, "16.7% fewer bits than the better of the two") && has(&seen, "meter 167"));
    assert!(has(&seen, "has read 4,000 of 9,000 bytes so far"));
    assert!(has(&seen, "1,200 passes of that model, 1 min 1 s"));
    assert!(has(&seen, "read false") && asked && !has(&seen, "did not read"));
    // A text it did not read, and why.
    let why = "Its server is gone".to_string();
    let (seen, _) = shown(Pair { why, ..half.clone() });
    assert!(has(&seen, "It did not read the last text: Its server is gone. Asked again soon."));
    // All of it read: the text nothing was chosen by leads, and a person's own is apart.
    let tested = Read { bytes: 5000, node: 5000, model: 4000, pair: 3995 };
    let held = Read { bytes: 2000, node: 1000, model: 3000, pair: 900 };
    let (seen, _) = shown(Pair { tested, held, own: true, done: 9000, ..half });
    assert!(has(&seen, "together: 0.799 bits a byte") && has(&seen, "it is only tested on"));
    assert!(has(&seen, "no better than the better of the two"));
    assert!(has(&seen, "On the text it judges cards by: 0.750"));
    assert!(has(&seen, "On 2,000 bytes only this device holds: 0.450"));
    assert!(has(&seen, "read true") && !has(&seen, "so far"));
}
