//! Devices linked, each a whole [`Pool`], their nodes' answers scripted: what the pool carries
//! for the loom and when a node runs. (The node itself is tested in the `loom` program.)

use super::{CARD, GIVES, KEPT, PART, PROGRAM, Seed, TELL, name};
use crate::colony::{HOP, LIFE};
use crate::msg::Msg;
use crate::pool::{Act, Info, Pool};

/// A device: its pool, its last pid, its workers (pid, program), the lines fed to them, and
/// what its links heard it say.
struct Device {
    pool: Pool,
    pid: u32,
    workers: Vec<(u32, String)>,
    fed: Vec<(u32, String)>,
    said: Vec<Msg>,
}

/// The devices and the page's clock; device `i`'s link to device `j` is `j + 1`.
struct World {
    devices: Vec<Device>,
    now: u64,
}

impl World {
    fn new(n: usize, links: &[(usize, usize)]) -> World {
        let device = |i: usize| {
            let (id, name) = (format!("id{i}"), format!("Device {i}"));
            let pool = Pool::new(Info { id, name, cores: 8, ..Info::default() });
            Device { pool, pid: 0, workers: Vec::new(), fed: Vec::new(), said: Vec::new() }
        };
        let mut w = World { devices: (0..n).map(device).collect(), now: 1000 };
        for &(a, b) in links {
            for (a, b) in [(a, b), (b, a)] {
                w.devices[a].pool.linked(b as u32 + 1, true, w.now);
            }
            w.settle();
        }
        w
    }

    /// Carries out what every pool asks until none asks more.
    fn settle(&mut self) {
        loop {
            let mut sent = Vec::new();
            for (i, d) in self.devices.iter_mut().enumerate() {
                for a in std::mem::take(&mut d.pool.out) {
                    match a {
                        Act::Send(link, m) => sent.push((i, link as usize - 1, m)),
                        Act::Spawn(name, n) => {
                            for _ in 0..n {
                                d.pid += 1;
                                d.pool.spawned(Some(d.pid));
                                d.workers.push((d.pid, name.clone()));
                                d.pool.output(d.pid, b"ready\r\n", self.now);
                            }
                        }
                        Act::Feed(pid, line) => d.fed.push((pid, line)),
                        Act::Stop(pids) => d.workers.retain(|w| !pids.contains(&w.0)),
                        _ => {}
                    }
                }
            }
            if sent.is_empty() && self.devices.iter().all(|d| d.pool.out.is_empty()) {
                return;
            }
            for (from, to, m) in sent {
                let heard = Msg::decode(&m.encode()).expect("what is sent decodes");
                self.devices[to].pool.heard(from as u32 + 1, heard, self.now);
                self.devices[from].said.push(m);
            }
        }
    }

    /// A second passes on every device.
    fn tick(&mut self) {
        self.now += 1000;
        for d in &mut self.devices {
            d.pool.tick(self.now);
        }
        self.settle();
    }

    /// Device `i`'s node answers `line`.
    fn answer(&mut self, i: usize, line: &str) {
        let d = &mut self.devices[i];
        let pid = d.workers.last().expect("a node").0;
        d.pool.output(pid, [line, "\r\n"].concat().as_bytes(), self.now);
        self.settle();
    }

    fn programs(&self, i: usize) -> Vec<&str> {
        self.devices[i].workers.iter().map(|w| w.1.as_str()).collect()
    }
}

fn hex(bytes: &[u8]) -> String {
    sha::hex(bytes)
}

/// A node's answer that keeps `cards` (it made them all): it read 4,000 bytes in `bits`.
fn keeps(bits: u64, cards: &[&[u8]]) -> String {
    let mut line = format!("20 {bits} 4000 6400 30000 120");
    for c in cards {
        line += &format!(" k{:016x},{:016x},120,23040,{}", name(c), 0, hex(b"id0 Device 0"));
        line += &format!(" c{}", hex(c));
    }
    line + &format!(" l300,{}", hex(b"id0 Device 0"))
}

#[test]
fn a_node_runs_while_the_loom_is_wanted_and_before_the_colonys_members() {
    let mut w = World::new(2, &[(0, 1)]);
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    // The trail reached the link: each device runs one node, and wants the seed text.
    assert_eq!((w.programs(0), w.programs(1)), (vec![PROGRAM], vec![PROGRAM]));
    assert_eq!(w.devices[1].pool.loom.seed, Seed::Wanted);
    assert!(w.devices[0].said.contains(&Msg::Loom { left: (LIFE - HOP) as u32 }));
    // The colony wanted too: the loom's node keeps the cores while its trail lasts.
    assert!(w.devices[0].pool.colony(8, "watch", w.now));
    w.settle();
    assert_eq!(w.programs(0), vec![PROGRAM]);
    // Given no core, the colony's members take them; given it again, the node comes back.
    assert!(w.devices[0].pool.loom(7, "cores 0", w.now));
    w.settle();
    assert!(!w.programs(0).is_empty() && w.programs(0).iter().all(|p| *p == "circles"));
    assert!(w.devices[0].pool.loom(7, "cores 1", w.now));
    w.settle();
    assert_eq!(w.programs(0), vec![PROGRAM]);
    assert!(!w.devices[0].pool.loom(7, "cores many", w.now));
    assert!(!w.devices[0].pool.loom(7, "dance", w.now));
}

#[test]
fn the_node_is_given_its_name_the_text_and_then_cards_to_judge() {
    let mut w = World::new(1, &[]);
    let p = &mut w.devices[0].pool;
    assert!(p.loom(7, "text state n = 0;", w.now));
    assert!(p.loom(7, "text state n = 0;", w.now), "the same text again is nothing new");
    assert!(p.loom(7, "watch", w.now));
    w.settle();
    let line = w.devices[0].fed.pop().expect("its first line").1;
    let who = hex(b"id0 Device 0");
    assert_eq!(line, format!("1 1 w{who} t{}", hex(b"state n = 0;")));
    // It trained 20 steps in half a second: the next slice is twice as long, and no text or
    // name is said twice.
    w.now += 500;
    w.answer(0, "20 5000 4000 6400 30000 20");
    assert_eq!(w.devices[0].fed.pop().expect("its next line").1, "40 2");
    // A link says this device's id: the node is told its name again.
    w.devices[0].pool.sign("4fc0".into());
    w.answer(0, "0 5000 4000 6400 30000 20");
    let line = w.devices[0].fed.pop().expect("its next line").1;
    assert_eq!(line, format!("40 3 w{}", hex(b"4fc0 Device 0")));
    let said = &w.devices[0].pool.loom.said;
    assert_eq!((said.bits, said.judged, said.counts, said.learned), (5000, 4000, 6400, 30000));
    assert_eq!(w.devices[0].pool.units, 20);
}

#[test]
fn a_card_kept_is_offered_asked_for_sent_in_parts_and_given_to_the_other_node() {
    let mut w = World::new(2, &[(0, 1)]);
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    w.devices.iter_mut().for_each(|d| d.fed.clear());
    // Device 0's node keeps a card of three parts.
    let card: Vec<u8> = (0..2 * PART + 100).map(|i| (i * 7 % 251) as u8).collect();
    w.answer(0, &keeps(3700, &[&card]));
    let (n, len) = (name(&card), card.len() as u32);
    assert_eq!(w.devices[0].pool.loom.cards, vec![(n, card.clone())]);
    let said = &w.devices[0].said;
    assert!(said.contains(&Msg::Have { name: n, len }));
    assert_eq!(said.iter().filter(|m| matches!(m, Msg::Part { .. })).count(), 3);
    assert!(w.devices[1].said.contains(&Msg::Get { name: n }));
    assert_eq!(w.devices[0].pool.loom.said.sent, u64::from(len));
    assert_eq!(w.devices[1].pool.loom.said.got, u64::from(len));
    // Device 1's node is given it to judge with its next line; it keeps it, and device 1 offers
    // it to no one who has it.
    w.answer(1, "0 0 0 0 0 0");
    let line = w.devices[1].fed.pop().expect("its next line").1;
    assert!(line.ends_with(&format!(" c{}", hex(&card))), "{}", &line[..40]);
    let kept = format!("20 3600 4000 6400 30000 0 k{n:016x},{:016x},120,23040,{}", 0, hex(b"x"));
    w.answer(1, &kept);
    assert_eq!(w.devices[1].pool.loom.cards, vec![(n, card.clone())]);
    assert!(!w.devices[1].said.iter().any(|m| matches!(m, Msg::Have { .. })));
    // What the window shows: the card, its maker, and the ledger.
    let shown = w.devices[0].pool.loom_shown(w.now).expect("the loom was wanted");
    assert_eq!((shown.on, shown.cores, shown.bits), (true, 1, 3700));
    assert_eq!(
        (shown.cards[0].maker.as_str(), shown.cards[0].method.as_str()),
        ("id0 Device 0", "")
    );
    assert_eq!(shown.ledger, vec![("id0 Device 0".to_string(), 300)]);
    // A method is told by its text.
    let way = format!(
        "0 3600 4000 6400 30000 0 k{:016x},{:016x},0,0,{},{}",
        9,
        0,
        hex(b"x"),
        hex(b"word@here")
    );
    w.answer(1, &way);
    let shown = w.devices[1].pool.loom_shown(w.now).expect("the loom was wanted");
    assert_eq!(shown.cards[0].method, "word@here");
    // A card its node keeps next is offered only once the link has waited: a line that gains
    // makes many, and one its child replaced meanwhile is never sent.
    let (soon, later) = (vec![1u8; 200], vec![2u8; 200]);
    w.devices[0].said.clear();
    w.answer(0, &keeps(3690, &[&card, &soon]));
    w.answer(0, &keeps(3680, &[&card, &later]));
    assert!(!w.devices[0].said.iter().any(|m| matches!(m, Msg::Have { .. })));
    (0..TELL / 1000).for_each(|_| w.tick());
    let have = |m: &&Msg| matches!(m, Msg::Have { .. });
    let offered: Vec<&Msg> = w.devices[0].said.iter().filter(have).collect();
    assert_eq!(offered, [&Msg::Have { name: name(&later), len: 200 }]);
    // The node dropped the card: the device holds it no longer, and a link that asks gets none.
    w.devices[0].said.clear();
    w.answer(0, "20 3900 4000 6400 30000 140");
    assert!(w.devices[0].pool.loom.cards.is_empty());
    w.devices[0].pool.heard(2, Msg::Get { name: n }, w.now);
    w.settle();
    assert!(!w.devices[0].said.iter().any(|m| matches!(m, Msg::Part { .. })));
}

#[test]
fn only_a_card_asked_for_whole_and_rightly_named_reaches_the_node() {
    let mut w = World::new(2, &[(0, 1)]);
    let (now, card) = (w.now, vec![9u8; 1000]);
    let n = name(&card);
    let p = &mut w.devices[1].pool;
    // Parts nobody asked for, a card too big, and one offered under another's name.
    p.heard(1, Msg::Part { name: n, at: 0, part: card.clone() }, now);
    p.heard(1, Msg::Have { name: 5, len: CARD as u32 + 1 }, now);
    p.heard(1, Msg::Have { name: n + 1, len: 1000 }, now);
    p.heard(1, Msg::Part { name: n + 1, at: 0, part: card.clone() }, now);
    assert_eq!(p.loom.said.got, 1000);
    // A part out of turn ends the transfer; so does the link going.
    p.heard(1, Msg::Have { name: n, len: 1000 }, now);
    p.heard(1, Msg::Part { name: n, at: 10, part: card[10..].to_vec() }, now);
    p.heard(1, Msg::Part { name: n, at: 0, part: card.clone() }, now);
    let other = vec![3u8; 500];
    p.heard(1, Msg::Have { name: name(&other), len: 500 }, now);
    p.heard(1, Msg::Part { name: name(&other), at: 0, part: other[..100].to_vec() }, now);
    p.unlinked(1, now);
    assert_eq!(p.loom.said.got, 1000);
    // None of it was given to a node: nothing waits to be judged.
    p.out.clear();
    assert!(p.loom(7, "watch", now));
    w.settle();
    w.answer(1, "0 0 0 0 0 0");
    assert!(w.devices[1].fed.iter().all(|f| !f.1.contains(" c")));
}

#[test]
fn a_node_that_comes_back_is_given_the_text_and_its_cards_again() {
    let mut w = World::new(1, &[]);
    assert!(w.devices[0].pool.loom(7, "text label 1;", w.now));
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    let card = vec![4u8; 300];
    w.answer(0, &keeps(3700, &[&card]));
    // No one renews the trail: the node ends. Watched again, a new one starts from the text and
    // judges the cards the device still holds.
    (0..100).for_each(|_| w.tick());
    assert!(w.programs(0).is_empty());
    assert!(w.devices[0].pool.loom_shown(w.now).is_some_and(|l| !l.on));
    w.devices[0].fed.clear();
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    let first = w.devices[0].fed.remove(0).1;
    assert!(first.contains(" w") && first.ends_with(&format!(" t{}", hex(b"label 1;"))));
    w.answer(0, "0 0 0 0 0 0");
    assert!(w.devices[0].fed.pop().expect("a line").1.ends_with(&format!(" c{}", hex(&card))));
}

#[test]
fn a_profile_keeps_what_it_gives_the_loom() {
    let mut p = Pool::default();
    assert!(p.loom_lines().is_empty(), "nothing it was never asked for");
    assert!(p.loom(7, "free on", 0) && p.loom(7, "cores 0", 0));
    assert_eq!(p.loom_lines(), vec![format!("{GIVES}0 on")]);
    assert!(p.loom.fresh);
    let mut q = Pool::default();
    p.loom_lines().iter().for_each(|l| q.loom_line(l));
    assert_eq!((q.loom.cores, q.loom.free, q.loom_given()), (Some(0), true, 0));
    q.loom_line("loom - off");
    assert_eq!((q.loom.cores, q.loom.free, q.loom_given()), (None, false, 1));
    // Let loose, a device renews the trail itself.
    let mut w = World::new(1, &[]);
    assert!(w.devices[0].pool.loom(7, "free on", w.now));
    (0..200).for_each(|_| w.tick());
    assert_eq!(w.programs(0), vec![PROGRAM]);
}

#[test]
fn a_text_asked_for_goes_to_the_node_once_and_what_it_wrote_stays_shown() {
    let mut w = World::new(1, &[]);
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    w.devices[0].fed.clear();
    // Asked while the node works a slice: the beginning goes with its next line.
    assert!(w.devices[0].pool.loom(7, "write state score", w.now));
    w.answer(0, "20 5000 4000 6400 30000 20");
    let line = w.devices[0].fed.pop().expect("its next line").1;
    assert!(line.ends_with(&format!(" s{}", hex(b"state score"))), "{line}");
    // The node's answer brings the text: shown with its lines, and nothing else that is no
    // character; the next line asks for none. (No applang program here: the lab's corpus takes
    // up every one it finds in the repo.)
    let text = hex(b"one two\nthree \x07four\n");
    w.answer(0, &format!("20 5000 4000 6400 30000 20 s{text}"));
    assert!(!w.devices[0].fed.pop().expect("its next line").1.contains(" s"));
    let shown = |w: &World| w.devices[0].pool.loom_shown(w.now).map(|l| l.wrote);
    assert_eq!(shown(&w).as_deref(), Some("one two\nthree four\n"));
    // It stays shown while the node goes on, until another is written; no beginning is one too.
    w.answer(0, "20 5000 4000 6400 30000 20");
    assert_eq!(shown(&w).as_deref(), Some("one two\nthree four\n"));
    assert!(w.devices[0].pool.loom(7, "write", w.now));
    w.answer(0, "20 5000 4000 6400 30000 20");
    assert!(w.devices[0].fed.pop().expect("its next line").1.ends_with(" s"));
    w.answer(0, &format!("20 5000 4000 6400 30000 20 s{}", hex(b"five six\n")));
    assert_eq!(shown(&w).as_deref(), Some("five six\n"));
}

#[test]
fn the_ways_of_looking_a_node_keeps_outlast_its_tab() {
    let mut w = World::new(1, &[]);
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    // The node keeps a way of looking and a network, both its own.
    let (way, net) = (b"LOM1 a way of looking".to_vec(), vec![7u8; 3000]);
    let who = hex(b"id0 Device 0");
    let kept = |c: &[u8], text: &str| {
        format!(" k{:016x},{:016x},0,0,{who},{} c{}", name(c), 0, hex(text.as_bytes()), hex(c))
    };
    let line = ["20 5000 4000 6400 30000 20", &kept(&way, "see word @here"), &kept(&net, "")];
    w.answer(0, &line.concat());
    // The profile keeps the way, not the network, and is told there is news to keep.
    let p = &mut w.devices[0].pool;
    assert_eq!(p.loom_lines(), vec![format!("{KEPT}{}", hex(&way))]);
    assert!(p.loom.fresh);
    p.loom.fresh = false;
    w.answer(0, &line.concat());
    assert!(!w.devices[0].pool.loom.fresh, "the same ways kept are no news");
    // The page loads again: the lines kept go to the new pool, and its node is given the card
    // to judge, once, after its name and text.
    let lines = w.devices[0].pool.loom_lines();
    let mut again = World::new(1, &[]);
    for l in lines.iter().chain(&lines).chain(&["card zz".to_string(), "card ".to_string()]) {
        again.devices[0].pool.loom_line(l);
    }
    assert!(again.devices[0].pool.loom(7, "watch", again.now));
    again.settle();
    let first = again.devices[0].fed.pop().expect("its first line").1;
    assert!(first.ends_with(&format!(" c{}", hex(&way))), "{first}");
    again.answer(0, "20 5000 4000 6400 30000 20");
    assert!(!again.devices[0].fed.pop().expect("its next line").1.contains(" c"));
}
