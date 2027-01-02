//! Devices linked, each a whole [`Pool`], their nodes' answers scripted: what the pool carries
//! for the loom and when a node runs. (The node itself is tested in the `loom` program.)

use super::{CARD, GIVES, KEPT, PART, PROGRAM, Seed, TELL, name, tape};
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
    /// And to which device it said each.
    told: Vec<(usize, Msg)>,
    /// How many gifts a test counted this device asking for.
    asked: usize,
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
            let (workers, fed, said) = (Vec::new(), Vec::new(), Vec::new());
            Device { pool, pid: 0, workers, fed, said, told: Vec::new(), asked: 0 }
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
                self.devices[from].told.push((to, m.clone()));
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
    // Device 1's node is given it to judge once it has said it has text to judge by; it keeps
    // it, and device 1 offers it to no one who has it.
    assert!(w.devices[1].fed.iter().all(|f| !f.1.contains(" c")), "a node with no text yet");
    w.answer(1, "0 0 4000 0 0 0");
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
    w.answer(0, "0 0 4000 0 0 0");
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
    // Whether it joins the public loom is kept of a device let loose, and of no other: that
    // one joins again by itself when the page loads anew.
    p.loom.fresh = false;
    assert!(!q.loom.public && p.loom(7, "public on", 0) && p.loom.fresh);
    assert_eq!(p.loom_lines(), vec![format!("{GIVES}0 on public")]);
    let mut q = Pool::default();
    p.loom_lines().iter().for_each(|l| q.loom_line(l));
    assert_eq!((q.loom.cores, q.loom.free, q.loom.public), (Some(0), true, true));
    p.loom.fresh = false;
    assert!(p.loom(7, "public off", 0) && p.loom.fresh);
    assert_eq!(p.loom_lines(), vec![format!("{GIVES}0 on")]);
    assert!(p.loom(7, "public on", 0) && p.loom(7, "free off", 0));
    assert_eq!(p.loom_lines(), vec![format!("{GIVES}0 off")], "not let loose: not kept");
    let mut q = Pool::default();
    q.loom_line("loom 1 off public");
    assert_eq!((q.loom.free, q.loom.public), (false, false), "nor read where it is not");
    q.loom.fresh = false;
    assert!(q.loom(7, "public on", 0) && !q.loom.fresh, "nothing to keep of it");
    // Only the line as a pool writes it says so, and the last line read is the one that
    // holds: nothing else in a profile turns a switch on, and none stays on by an old line.
    for odd in ["loom 1 on public public", "loom 1 on public ", "loom 1 on  public", "loom public"]
    {
        let mut q = Pool::default();
        q.loom_line(odd);
        assert_eq!((q.loom.free, q.loom.public), (false, false), "{odd}");
    }
    let mut q = Pool::default();
    ["loom - on public", "loom 1 on"].iter().for_each(|l| q.loom_line(l));
    assert_eq!((q.loom.cores, q.loom.free, q.loom.public), (Some(1), true, false));
    // A device that loaded so and is told to leave, or is let loose no longer, keeps that.
    let mut q = Pool::default();
    q.loom_line("loom 1 on public");
    assert!(q.loom.public && q.loom(7, "public off", 0) && q.loom.fresh);
    assert_eq!(q.loom_lines(), vec![format!("{GIVES}1 on")]);
    let mut q = Pool::default();
    q.loom_line("loom 1 on public");
    assert!(q.loom(7, "free off", 0) && q.loom.fresh);
    assert_eq!(q.loom_lines(), vec![format!("{GIVES}1 off")]);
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
    // (Not before the node says it has text to judge by: one with none would refuse the
    // card, and the profile lose it.)
    let first = again.devices[0].fed.pop().expect("its first line").1;
    assert!(!first.contains(" c"), "{first}");
    again.answer(0, "0 0 0 0 0 0");
    assert!(!again.devices[0].fed.pop().expect("a line").1.contains(" c"));
    again.answer(0, "20 5000 4000 6400 30000 20");
    let next = again.devices[0].fed.pop().expect("its next line").1;
    assert!(next.ends_with(&format!(" c{}", hex(&way))), "{next}");
    again.answer(0, "20 5000 4000 6400 30000 20");
    assert!(!again.devices[0].fed.pop().expect("its next line").1.contains(" c"));
}

#[test]
fn every_card_offered_at_once_is_fetched_one_after_another() {
    let mut w = World::new(2, &[(0, 1)]);
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    // Device 0's node keeps three cards at once: all three are offered together.
    let cards: Vec<Vec<u8>> = (1..=3u8).map(|k| vec![k; 300 + usize::from(k)]).collect();
    let all: Vec<&[u8]> = cards.iter().map(Vec::as_slice).collect();
    w.answer(0, &keeps(3700, &all));
    let asked = |w: &World| {
        let get = |m: &Msg| matches!(m, Msg::Get { .. });
        w.devices[1].said.iter().filter(|m| get(m)).count()
    };
    assert_eq!(asked(&w), 3, "each is asked for once the one before it came");
    let got: usize = cards.iter().map(Vec::len).sum();
    assert_eq!(w.devices[1].pool.loom.said.got, got as u64);
    // A card asked for that never comes holds the link for a while only: the next is asked.
    let (lost, next) = (vec![9u8; 100], vec![8u8; 100]);
    let p = &mut w.devices[1].pool;
    p.heard(1, Msg::Have { name: name(&lost), len: 100 }, w.now);
    p.heard(1, Msg::Have { name: name(&next), len: 100 }, w.now);
    w.settle();
    assert_eq!(asked(&w), 4, "the first of the two is asked for, the other waits");
    (0..25).for_each(|_| w.tick());
    assert_eq!(asked(&w), 5);
    assert!(w.devices[1].said.contains(&Msg::Get { name: name(&next) }));
}

#[test]
fn linked_devices_that_both_say_so_share_the_text_they_hold_and_no_other_does() {
    let mut w = World::new(3, &[(0, 1), (0, 2)]);
    for d in 0..3 {
        assert!(w.devices[d].pool.loom(7, "watch", w.now));
        w.devices[d].pool.loom.seeded(Some("the seed every device has"));
    }
    w.settle();
    // Device 0 holds two texts of its own; it and device 1 share, device 2 does not.
    assert!(w.devices[0].pool.loom(7, "text what only the first device read", w.now));
    assert!(w.devices[0].pool.loom(7, "text and a second text of its own", w.now));
    assert!(w.devices[0].pool.loom(7, "share on", w.now));
    assert!(w.devices[1].pool.loom(7, "share on", w.now));
    (0..=TELL / 1000).for_each(|_| w.tick());
    let fed = |w: &mut World, d: usize| {
        w.answer(d, "0 0 0 0 0 0");
        w.devices[d].fed.iter().map(|f| f.1.clone()).collect::<Vec<_>>().join(" ")
    };
    let (first, second) =
        (hex(b"what only the first device read"), hex(b"and a second text of its own"));
    let got = fed(&mut w, 1);
    assert!(got.contains(&format!(" t{first}")) && got.contains(&format!(" t{second}")), "{got}");
    assert!(!fed(&mut w, 2).contains(&first), "a device that did not say so is given none");
    // A device that says so later says it to its links, which tell it anew what they hold.
    assert!(w.devices[2].pool.loom(7, "share on", w.now));
    w.settle();
    w.tick();
    assert!(fed(&mut w, 2).contains(&first), "asked for once it shares");
    assert!(w.devices[2].pool.loom(7, "share off", w.now));
    // The seed is no news to anyone, and what a device was given it does not offer back.
    let holds = |w: &World, d: usize| {
        w.devices[d].said.iter().filter(|m| matches!(m, Msg::Holds { .. })).count()
    };
    // (Two texts told to two links, and again to each link when it said it shares.)
    assert_eq!((holds(&w, 0), holds(&w, 1), holds(&w, 2)), (8, 0, 0));
    // A text is given to no one who did not say it shares, whatever they ask; none of it is
    // for a stranger (the hub drops these messages on a public link: `Msg::public`).
    let text = name(b"what only the first device read");
    w.devices[0].said.clear();
    w.devices[0].pool.heard(3, Msg::Lacks { name: text }, w.now);
    w.settle();
    assert!(w.devices[0].said.iter().any(|m| matches!(m, Msg::Piece { .. })), "it shares: sent");
    assert!(w.devices[0].pool.loom(7, "share off", w.now));
    w.devices[0].said.clear();
    w.devices[0].pool.heard(3, Msg::Lacks { name: text }, w.now);
    w.settle();
    assert!(!w.devices[0].said.iter().any(|m| matches!(m, Msg::Piece { .. })));
    let texts = [Msg::Holds { name: 1, len: 2 }, Msg::Lacks { name: 1 }];
    assert!(texts.iter().all(|m| !m.public() && Msg::decode(&m.encode()).as_ref() == Some(m)));
    let piece = Msg::Piece { name: 1, at: 0, part: vec![1, 2] };
    assert!(!piece.public() && Msg::decode(&piece.encode()) == Some(piece));
}

#[test]
fn an_asker_is_told_the_nearest_of_what_linked_devices_share_and_nothing_else() {
    let mut w = World::new(2, &[(0, 1)]);
    for d in 0..2 {
        assert!(w.devices[d].pool.loom(7, "watch", w.now));
        w.devices[d].pool.loom.seeded(Some("state sheep = 0;\nthe seed says sheep too\n"));
        assert!(w.devices[d].pool.loom(7, "share on", w.now));
    }
    w.settle();
    let (sheep, ducks) = ("state sheep = 0;\nbutton \"count\" {}\n", "label ducks;\n");
    let mine = "state sheep = 0;\nthis device's own sheep\n";
    assert!(w.devices[0].pool.loom(7, &format!("text {ducks}"), w.now));
    assert!(w.devices[0].pool.loom(7, &format!("text {sheep}"), w.now));
    assert!(w.devices[1].pool.loom(7, &format!("text {mine}"), w.now));
    (0..=2 * TELL / 1000).for_each(|_| w.tick());
    // The other device's text, the one near it alone: not the ducks (nothing shared), not
    // what this device holds of its own, not the seed every device has.
    assert_eq!(w.devices[1].pool.near(b"state sheep = "), [sheep]);
    assert_eq!(w.devices[0].pool.near(b"this device's own sheep"), [mine]);
    assert!(w.devices[1].pool.near(b"zzzzzzzzzz").is_empty());
    // No more of theirs once this device shares no longer.
    assert!(w.devices[1].pool.loom(7, "share off", w.now));
    assert!(w.devices[1].pool.near(b"state sheep = ").is_empty());
}

#[test]
fn a_slow_link_a_late_part_and_many_texts_lose_nothing() {
    let mut w = World::new(2, &[(0, 1)]);
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    // A card of three parts on a slow link: each part that comes has the link waited on anew,
    // and a late part of something no longer waited for does not spoil what is coming.
    let (slow, next) = (vec![5u8; 2 * PART + 10], vec![6u8; 50]);
    let p = &mut w.devices[1].pool;
    p.heard(1, Msg::Have { name: name(&slow), len: slow.len() as u32 }, w.now);
    p.heard(1, Msg::Have { name: name(&next), len: 50 }, w.now);
    let mut at = 0;
    for part in slow.chunks(PART) {
        (0..15).for_each(|_| w.tick());
        let piece = Msg::Part { name: name(&slow), at: at as u32, part: part.to_vec() };
        w.devices[1].pool.heard(1, Msg::Part { name: 77, at: 0, part: vec![1] }, w.now);
        w.devices[1].pool.heard(1, piece, w.now);
        at += part.len();
    }
    w.settle();
    assert_eq!(w.devices[1].pool.loom.said.got, slow.len() as u64, "45 s, and it came whole");
    assert!(w.devices[1].said.contains(&Msg::Get { name: name(&next) }), "then the next");
    // A hundred texts: told of some at a time, all of them given in the end.
    for d in 0..2 {
        assert!(w.devices[d].pool.loom(7, "share on", w.now));
    }
    for i in 0..100 {
        assert!(w.devices[0].pool.loom(7, &format!("text a text numbered {i} of its own"), w.now));
    }
    (0..5 * TELL / 1000).for_each(|_| w.tick());
    let got =
        |w: &World| w.devices[1].said.iter().filter(|m| matches!(m, Msg::Lacks { .. })).count();
    assert_eq!(got(&w), 101, "each asked for once, after saying it shares");
    // Sharing no longer, nothing more is asked for, whatever is said to be held.
    assert!(w.devices[1].pool.loom(7, "share off", w.now));
    w.devices[1].pool.heard(1, Msg::Holds { name: 5, len: 9 }, w.now);
    (0..30).for_each(|_| w.tick());
    assert_eq!(got(&w), 101);
}

/// A gift as the `loom` program writes one: a mark, how long its giver's name is, the name,
/// the text.
fn gift(who: &str, text: &[u8]) -> Vec<u8> {
    [b"GFT1".as_slice(), &[who.len() as u8], who.as_bytes(), text].concat()
}

/// Devices that all want the loom, have the seed and join the public loom, every link
/// between them a stranger's.
fn strangers(n: usize, links: &[(usize, usize)]) -> World {
    let mut w = World::new(n, links);
    for d in &mut w.devices {
        assert!(d.pool.loom(7, "watch", w.now) && d.pool.loom(7, "public on", w.now));
        d.pool.loom.seeded(Some("the seed every device has"));
        d.pool.peers.iter_mut().for_each(|p| p.public = true);
    }
    w.settle();
    w
}

/// What every device does each second for the links of strangers, with no second passing: a
/// stranger is asked and told then, never at the moment a node answers.
fn tend(w: &mut World) {
    let now = w.now;
    w.devices.iter_mut().for_each(|d| d.pool.loom_tend(now));
    w.settle();
}

/// What device `d`'s node was fed, after it answers once more.
fn fed(w: &mut World, d: usize, answer: &str) -> String {
    w.answer(d, answer);
    w.devices[d].fed.iter().map(|f| f.1.clone()).collect::<Vec<_>>().join(" ")
}

fn count(w: &World, d: usize, what: &str) -> usize {
    w.devices[d].said.iter().filter(|m| format!("{m:?}").starts_with(what)).count()
}

#[test]
fn a_text_given_reaches_a_strangers_node_and_what_that_keeps_goes_on() {
    let mut w = strangers(3, &[(0, 1), (1, 2)]);
    // Device 0's person gives a text; the device offers it as a gift that says who gave it.
    let text = &"state n: int = 0\nbutton(\"More\") { n = n + 1 }\n".repeat(5);
    assert!(w.devices[0].pool.loom(7, &["give ", text].concat(), w.now));
    let given = gift("id0 Device 0", text.as_bytes());
    let named = name(&given);
    (0..3).for_each(|_| w.tick());
    let gave = Msg::Gave { name: named, len: given.len() as u32 };
    assert!(w.devices[0].said.contains(&gave), "{:?}", w.devices[0].said);
    assert!(w.devices[1].said.contains(&Msg::Take { name: named }));
    let part = Msg::Gift { name: named, at: 0, part: given.clone() };
    assert!(w.devices[0].said.contains(&part));
    // The stranger's node is given it to judge, once its text is all given; it keeps it.
    let line = fed(&mut w, 1, "0 0 4000 0 0 0 b0,4000,0");
    assert!(line.contains(&format!(" g{}", hex(&given))), "{line}");
    // (A node whose seed text has not come is given no gift: it could read none.)
    let mut early = strangers(2, &[(0, 1)]);
    early.devices[1].pool.loom.seeded = false;
    assert!(early.devices[0].pool.loom(7, &["give ", text].concat(), early.now));
    (0..3).for_each(|_| early.tick());
    assert!(!fed(&mut early, 1, "0 0 4000 0 0 0 b0,4000,0").contains(&hex(&given)));
    early.devices[1].pool.loom.seeded(None);
    assert!(
        !fed(&mut early, 1, "0 0 4000 0 0 0 b0,4000,0").contains(&hex(&given)),
        "not to be had"
    );
    early.devices[1].pool.loom.seeded(Some("the seed every device has"));
    assert!(fed(&mut early, 1, "0 0 4000 0 0 0 b0,4000,0").contains(&hex(&given)));
    let shown = |w: &World, d: usize| {
        let l = w.devices[d].pool.loom_shown(w.now).expect("the loom is wanted");
        (l.taped, l.tape, l.givers)
    };
    assert_eq!(shown(&w, 1), (0, 0, 0), "not kept until the node says so");
    w.answer(1, &format!("0 0 4000 0 0 0 b0,4000,0 g{named:016x},1"));
    assert_eq!(shown(&w, 1), (1, given.len() as u32, 1));
    // What its node keeps it offers on: the third device takes it from the second, which
    // never offers it back to the one that told it.
    (0..=TELL / 1000).for_each(|_| w.tick());
    assert_eq!(count(&w, 1, "Gave"), 1);
    assert!(w.devices[2].said.contains(&Msg::Take { name: named }));
    assert!(fed(&mut w, 2, "0 0 4000 0 0 0 b0,4000,0").contains(&hex(&given)));
    // The third node refuses it: it is not kept there, not offered on, and not asked for
    // when it is offered again.
    w.answer(2, &format!("0 0 4000 0 0 0 b0,4000,0 g{named:016x},0"));
    assert_eq!(shown(&w, 2), (0, 0, 0));
    let takes = count(&w, 2, "Take");
    w.devices[2].pool.heard(2, gave.clone(), w.now);
    w.settle();
    assert_eq!((count(&w, 2, "Take"), count(&w, 2, "Gave")), (takes, 0));
    // A gift crosses a public link and is nothing a card's messages are.
    for m in [gave, Msg::Take { name: named }, part] {
        assert!(m.public() && Msg::decode(&m.encode()) == Some(m));
    }
}

#[test]
fn only_what_a_person_gave_is_ever_offered_and_only_to_the_public_loom() {
    // Device 0 is linked to a stranger's tab (1) and to its person's own device (2).
    let mut w = World::new(3, &[(0, 1), (0, 2)]);
    for d in 0..3 {
        assert!(w.devices[d].pool.loom(7, "watch", w.now));
        w.devices[d].pool.loom.seeded(Some("the seed every device has"));
    }
    w.devices[0].pool.peers[0].public = true;
    w.devices[1].pool.peers[0].public = true;
    // It holds text of its own, and one text its person gave: before it joins the public
    // loom nothing is offered to anyone.
    let p = &mut w.devices[0].pool;
    assert!(p.loom(7, "text a note that was never given", w.now));
    assert!(p.loom(7, "give a text that was given, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more", w.now));
    assert!(!p.loom(7, "give ", w.now) && !p.loom(7, "give too short a text", w.now));
    assert!(!p.loom(7, &["give a\u{1b}b", &"a".repeat(300)].concat(), w.now));
    assert!(!p.loom(7, &["give ", &"a".repeat(tape::GIVEN + 1)].concat(), w.now));
    (0..=TELL / 1000).for_each(|_| w.tick());
    assert_eq!(count(&w, 0, "Gave"), 0);
    // It joins, and the stranger's tab does: the one gift is offered, to the stranger alone.
    assert!(w.devices[0].pool.loom(7, "public on", w.now));
    assert!(w.devices[1].pool.loom(7, "public on", w.now));
    (0..=TELL / 1000).for_each(|_| w.tick());
    let given = gift("id0 Device 0", b"a text that was given, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more");
    let gave: Vec<&Msg> =
        w.devices[0].said.iter().filter(|m| matches!(m, Msg::Gave { .. })).collect();
    assert_eq!(gave, [&Msg::Gave { name: name(&given), len: given.len() as u32 }]);
    assert_eq!(count(&w, 1, "Take"), 1);
    assert_eq!(count(&w, 2, "Take") + count(&w, 2, "Lacks"), 0, "its own device: no gift");
    // The stranger asks for the note by its name, as a gift and as a text, and for the gift
    // a second time: nothing more is sent.
    let note = name(b"a note that was never given");
    let noted = name(&gift("id0 Device 0", b"a note that was never given"));
    let sent = w.devices[0].pool.loom.said.sent;
    for m in [
        Msg::Take { name: note },
        Msg::Take { name: noted },
        Msg::Lacks { name: note },
        Msg::Take { name: name(&given) },
    ] {
        w.devices[0].pool.heard(2, m, w.now);
    }
    w.settle();
    assert_eq!((count(&w, 0, "Gift"), count(&w, 0, "Piece")), (1, 0));
    assert_eq!(w.devices[0].pool.loom.said.sent, sent);
    // A gift's messages on a link that is no stranger's, or with the public loom off, are
    // not heeded: the person's own device is sent no gift and its offers are not taken up.
    w.devices[0].pool.heard(3, Msg::Take { name: name(&given) }, w.now);
    w.devices[0].pool.heard(3, Msg::Gave { name: 77, len: 100 }, w.now);
    assert!(w.devices[0].pool.loom(7, "public off", w.now));
    w.devices[0].pool.heard(2, Msg::Gave { name: 78, len: 100 }, w.now);
    w.settle();
    assert_eq!((count(&w, 0, "Gift"), count(&w, 0, "Take")), (1, 0));
    // Its person holds the text back: it is no longer offered. Who took it keeps it.
    assert!(w.devices[0].pool.loom(
        7,
        &format!("hold {:016x}", name(b"a text that was given, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more")),
        w.now
    ));
    assert!(w.devices[0].pool.loom(7, "public on", w.now));
    (0..=TELL / 1000).for_each(|_| w.tick());
    assert_eq!(count(&w, 0, "Gave"), 1, "told once, before it was held back");
    assert!(w.devices[0].pool.loom_lines().iter().all(|l| !l.starts_with(tape::GAVE)));
}

/// A gift of nearly the most bytes, another for each `k`.
fn big(k: usize) -> Vec<u8> {
    let text = [format!("{k:04} ").into_bytes(), vec![b'a'; tape::GIVEN - 5]].concat();
    gift("id9 A stranger", &text)
}

/// Device `d`'s link `link` says it has the gifts `which`, and sends each when asked.
fn offers(w: &mut World, d: usize, link: u32, which: std::ops::Range<usize>) {
    for k in which {
        let g = big(k);
        w.devices[d].pool.heard(link, Msg::Gave { name: name(&g), len: g.len() as u32 }, w.now);
    }
    w.settle();
}

/// Device `d`'s links send whatever of `which` it has asked them for, its node says `word` of
/// every gift it was given, and so on until nothing more is asked for.
fn serves(w: &mut World, d: usize, which: std::ops::Range<usize>, word: u8) {
    for _ in 0..3 * which.len() {
        let asked: Vec<(usize, u64)> = std::mem::take(&mut w.devices[d].said)
            .into_iter()
            .filter_map(|m| match m {
                Msg::Take { name } => Some(name),
                _ => None,
            })
            .filter_map(|n| which.clone().find(|k| name(&big(*k)) == n).map(|k| (k, n)))
            .collect();
        for (k, n) in &asked {
            // Whichever link asked: every link is tried, and only the one waited on takes it.
            let links: Vec<u32> = w.devices[d].pool.peers.iter().map(|p| p.link).collect();
            for link in links {
                let part = Msg::Gift { name: *n, at: 0, part: big(*k) };
                w.devices[d].pool.heard(link, part, w.now);
            }
        }
        w.devices[d].asked += asked.len();
        w.settle();
        tend(w);
        w.answer(d, "0 0 4000 0 0 0 b0,4000,0");
        let said: String = which
            .clone()
            .map(|k| name(&big(k)))
            .filter(|n| w.devices[d].pool.loom.tape.weighs(*n))
            .map(|n| format!(" g{n:016x},{word}"))
            .collect();
        w.answer(d, &["0 0 4000 0 0 0 b0,4000,0", &said].concat());
        tend(w);
        if asked.is_empty() && said.is_empty() {
            break;
        }
    }
}

#[test]
fn what_strangers_give_uses_up_only_a_strangers_share_and_none_of_it_is_lost() {
    let mut w = strangers(2, &[(0, 1)]);
    // A link offers sixty gifts at once: one comes at a time, four are on their way or wait
    // for the node at most, and the rest wait their turn.
    offers(&mut w, 0, 2, 0..60);
    assert_eq!(count(&w, 0, "Take"), 1);
    for k in 0..60 {
        let g = big(k);
        w.devices[0].pool.heard(2, Msg::Gift { name: name(&g), at: 0, part: g }, w.now);
        w.settle();
    }
    assert_eq!(count(&w, 0, "Take"), tape::TASTING, "no more are asked for than may wait");
    // The node refuses each, and the next is asked for, until the link's share for ten
    // minutes is used up.
    serves(&mut w, 0, 0..60, 0);
    assert_eq!(w.devices[0].asked, tape::GIVES as usize);
    // Ten minutes on the share is new, and what waited is asked for: no offer was lost.
    let later = |w: &mut World| {
        // (Second by second: a link that says nothing for long is gone, and the loom is
        // wanted only while someone says so.)
        for k in 0..=tape::STAY / 1000 {
            if k % 20 == 0 {
                (0..2).for_each(|d| assert!(w.devices[d].pool.loom(7, "watch", w.now)));
            }
            w.tick();
            if count(w, 0, "Take") > 0 {
                break;
            }
        }
    };
    later(&mut w);
    assert_eq!(count(&w, 0, "Take"), 1, "asked again by itself");
    serves(&mut w, 0, 0..60, 0);
    assert_eq!(w.devices[0].asked, 60);
    // Bytes that are not the gift named, a gift too long, and one never asked for: dropped.
    let wrong = big(70);
    let named = name(&wrong);
    later(&mut w);
    let pool = &mut w.devices[0].pool;
    pool.heard(2, Msg::Gave { name: named, len: wrong.len() as u32 }, w.now);
    pool.heard(2, Msg::Gift { name: named, at: 0, part: big(71) }, w.now);
    pool.heard(2, Msg::Gave { name: 5, len: tape::GIFT as u32 + 1 }, w.now);
    pool.heard(2, Msg::Gift { name: name(&big(72)), at: 0, part: big(72) }, w.now);
    w.settle();
    let line = fed(&mut w, 0, "0 0 4000 0 0 0 b0,4000,0");
    assert!(!line.contains(&hex(&big(71)[..40])) && !line.contains(&hex(&big(72)[..40])));
    // A link cannot hold a gift's name by sending it a byte, or nothing, at a time: the gift
    // is asked of whoever offers it next.
    let slow = big(80);
    let (named, len) = (name(&slow), slow.len() as u32);
    offers(&mut w, 0, 2, 80..81);
    w.devices[0].pool.heard(2, Msg::Gift { name: named, at: 0, part: Vec::new() }, w.now);
    w.devices[0].pool.heard(2, Msg::Gift { name: named, at: 0, part: slow[..1].to_vec() }, w.now);
    w.devices[0].pool.heard(2, Msg::Gift { name: named, at: 1, part: slow[1..].to_vec() }, w.now);
    w.settle();
    assert!(!fed(&mut w, 0, "0 0 4000 0 0 0 b0,4000,0").contains(&hex(&slow[..40])));
    w.devices[0].pool.heard(2, Msg::Gave { name: named, len }, w.now);
    w.devices[0].pool.heard(2, Msg::Gift { name: named, at: 0, part: slow.clone() }, w.now);
    w.settle();
    assert!(fed(&mut w, 0, "0 0 4000 0 0 0 b0,4000,0").contains(&hex(&slow[..40])));
}

#[test]
fn a_stranger_that_comes_and_goes_or_comes_as_many_gets_no_new_share() {
    // Three strangers' tabs, each offering more than a link's share.
    let mut w = strangers(5, &[(0, 1), (0, 2), (0, 3)]);
    for link in 2..=4 {
        offers(&mut w, 0, link, (link as usize * 100)..(link as usize * 100 + 60));
    }
    serves(&mut w, 0, 200..460, 0);
    assert_eq!(w.devices[0].asked, tape::ASKED as usize, "all links together");
    // One goes and comes back as a new link, offering more: nothing is asked of it.
    w.devices[0].pool.unlinked(4, w.now);
    w.devices[0].pool.linked(5, true, w.now);
    w.devices[4].pool.linked(1, true, w.now);
    for d in [0, 4] {
        w.devices[d].pool.peers.iter_mut().for_each(|p| p.public = true);
    }
    w.settle();
    w.devices[0].said.clear();
    offers(&mut w, 0, 5, 500..560);
    assert_eq!(count(&w, 0, "Take"), 0);
    // It asks for a gift this device never told it of, by a name it says it has itself: the
    // device has that gift, and sends it only to a link it told.
    let mine = "a text this device's person gave, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more";
    assert!(w.devices[0].pool.loom(7, &["give ", mine].concat(), w.now));
    let given = gift("id0 Device 0", mine.as_bytes());
    let pool = &mut w.devices[0].pool;
    pool.heard(5, Msg::Gave { name: name(&given), len: given.len() as u32 }, w.now);
    pool.heard(5, Msg::Take { name: name(&given) }, w.now);
    w.settle();
    assert_eq!(count(&w, 0, "Gift"), 0, "not told by this device: not sent");
    (0..=TELL / 1000).for_each(|_| w.tick());
    // (A link that said it has a gift is not told of it: three other links were.)
    let told = Msg::Gave { name: name(&given), len: given.len() as u32 };
    assert_eq!(w.devices[0].said.iter().filter(|m| **m == told).count(), 2);
    // Each of the two asked for it and was sent it; asked again, neither is sent it twice.
    assert_eq!(count(&w, 0, "Gift"), 2);
    w.devices[0].pool.heard(2, Msg::Take { name: name(&given) }, w.now);
    w.devices[0].pool.heard(3, Msg::Take { name: name(&given) }, w.now);
    w.settle();
    assert_eq!(count(&w, 0, "Gift"), 2, "told, asked twice: sent once");
}

#[test]
fn the_oldest_gifts_make_way_once_they_have_stayed_and_a_profile_keeps_the_tape() {
    let mut w = strangers(2, &[(0, 1)]);
    // The node keeps gifts until the tape is full.
    let take = |w: &mut World, k: usize, kept: bool| {
        let g = big(k);
        let named = name(&g);
        w.devices[0].pool.heard(2, Msg::Gave { name: named, len: g.len() as u32 }, w.now);
        w.devices[0].pool.heard(2, Msg::Gift { name: named, at: 0, part: g }, w.now);
        w.settle();
        w.answer(0, "0 0 4000 0 0 0 b0,4000,0");
        w.answer(0, &format!("0 0 4000 0 0 0 b0,4000,0 g{named:016x},{}", u8::from(kept)));
    };
    let full = tape::TAPE / tape::GIFT;
    (0..full).for_each(|k| take(&mut w, k, true));
    assert_eq!(w.devices[0].pool.loom.tape.kept().0, full);
    // Full, and nothing has stayed ten minutes: another is not even asked for.
    let takes = count(&w, 0, "Take");
    take(&mut w, full, true);
    assert_eq!((count(&w, 0, "Take"), w.devices[0].pool.loom.tape.kept().0), (takes, full));
    // Ten minutes on, a new link's gift is taken: the oldest makes way, and the node is told
    // to forget it.
    w.now += tape::STAY;
    w.devices[0].pool.loom.tape.gone(2);
    take(&mut w, full + 1, true);
    let line = fed(&mut w, 0, "0 0 4000 0 0 0 b0,4000,0");
    assert!(line.contains(&format!(" x{:016x}", name(&big(0)))), "the oldest is forgotten");
    assert!(w.devices[0].pool.loom.tape.bytes() <= tape::TAPE);
    assert!(!w.devices[0].pool.loom.tape.lines().contains(&[tape::TAPED, &hex(&big(0))].concat()));
    // The profile keeps the gifts kept and the names of the texts its person gave; a pool
    // that starts with those lines has its node judge the gifts anew, and keeps them in its
    // lines meanwhile.
    assert!(w.devices[0].pool.loom(7, "give a text of its own, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more", w.now));
    let mut lines = w.devices[0].pool.loom_lines();
    let gave = format!("{}{:016x}", tape::GAVE, name(b"a text of its own, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more"));
    assert!(lines.contains(&gave) && lines.iter().all(|l| !l.starts_with(tape::TAPED)));
    // (The gifts are lines of their own, kept apart: they are many times larger.)
    let taped = w.devices[0].pool.loom.tape.lines();
    assert!(taped.len() == full && taped.iter().all(|l| l.starts_with(tape::TAPED)));
    assert!(w.devices[0].pool.loom.tape.fresh, "to be kept");
    lines.extend(taped);
    let mut again = strangers(2, &[(0, 1)]);
    lines.iter().for_each(|l| again.devices[0].pool.loom_line(l));
    assert_eq!(again.devices[0].pool.loom.tape.kept().0, 0, "kept once a node says so");
    again.devices[0].pool.loom.rest();
    assert_eq!(again.devices[0].pool.loom.tape.lines().len(), full);
    // A node that says it has no text to judge by is given none of them, and none is lost:
    // it would refuse every one.
    fed(&mut again, 0, "0 0 0 0 0 0");
    assert_eq!(fed(&mut again, 0, "0 0 0 0 0 0").matches(" g").count(), 0);
    assert_eq!(again.devices[0].pool.loom.tape.lines().len(), full);
    again.devices[0].fed.clear();
    let line = fed(&mut again, 0, "0 0 4000 0 0 0 b0,4000,0");
    assert_eq!(line.matches(" g").count(), 4, "four at a time: {}", &line[..line.len().min(80)]);
    assert!(line.contains(&hex(&big(1))));
    assert_eq!(again.devices[0].pool.loom.tape.lines().len(), full);
    // One the new node refuses is kept no longer.
    again.answer(
        0,
        &format!("0 0 4000 0 0 0 b0,4000,0 g{:016x},0 g{:016x},1", name(&big(1)), name(&big(2))),
    );
    assert_eq!(again.devices[0].pool.loom.tape.lines().len(), full - 1);
    assert_eq!(again.devices[0].pool.loom.tape.kept().0, 1);
    // The text it gave is given again once the window hands it over, as the same gift.
    let mine = gift("id0 Device 0", b"a text of its own, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more");
    let gave = |w: &World| {
        w.devices[0].said.iter().any(|m| match m {
            Msg::Gave { name: n, .. } => *n == name(&mine),
            _ => false,
        })
    };
    assert!(!gave(&again), "the text is not here yet");
    assert!(again.devices[0].pool.loom(7, "text a text of its own, long enough to be one, said so over and over and over and over, and over and over and over and over, and over and over and over and over, and over and over and over and over, and once more", again.now));
    (0..=TELL / 1000).for_each(|_| again.tick());
    assert!(gave(&again));
    assert!(
        again.devices[0].said.contains(&Msg::Gave { name: name(&mine), len: mine.len() as u32 })
    );
}

#[test]
fn when_the_gifts_kept_tell_too_much_for_another_the_oldest_makes_way_twice_at_most() {
    let mut w = strangers(2, &[(0, 1)]);
    let take = |w: &mut World, k: usize, word: u8| -> String {
        let g = big(k);
        let named = name(&g);
        w.devices[0].pool.heard(2, Msg::Gave { name: named, len: g.len() as u32 }, w.now);
        w.devices[0].pool.heard(2, Msg::Gift { name: named, at: 0, part: g }, w.now);
        w.settle();
        w.answer(0, "0 0 4000 0 0 0 b0,4000,0");
        w.devices[0].fed.clear();
        fed(w, 0, &format!("0 0 4000 0 0 0 b0,4000,0 g{named:016x},{word}"))
    };
    (0..4).for_each(|k| _ = take(&mut w, k, 1));
    assert_eq!(w.devices[0].pool.loom.tape.kept().0, 4);
    // The node would keep a fifth if the gifts it keeps told it less (2). None has stayed
    // ten minutes: none makes way, and the gift is let go; it may come again.
    let line = take(&mut w, 4, 2);
    assert!(!line.contains(" x") && !line.contains(&hex(&big(4)[..40])), "{line}");
    assert_eq!(w.devices[0].pool.loom.tape.kept().0, 4);
    // Ten minutes on: the oldest is set aside, the node is told to forget it, and is given
    // the gift again in the same line; and once more. A third time the gift is let go, and
    // what was set aside for it comes back: a gift that is not kept makes way for nothing.
    w.now += tape::STAY;
    let forgot = |k: usize| format!(" x{:016x}", name(&big(k)));
    let line = take(&mut w, 5, 2);
    assert!(line.contains(&forgot(0)) && line.contains(&hex(&big(5)[..40])), "{line}");
    w.devices[0].fed.clear();
    let line = fed(&mut w, 0, &format!("0 0 4000 0 0 0 b0,4000,0 g{:016x},2", name(&big(5))));
    assert!(line.contains(&forgot(1)) && line.contains(&hex(&big(5)[..40])), "{line}");
    w.devices[0].fed.clear();
    // (Set aside, they are a profile's still: a tab that closes now loses none of them.)
    assert_eq!(w.devices[0].pool.loom.tape.lines().len(), 4);
    let line = fed(&mut w, 0, &format!("0 0 4000 0 0 0 b0,4000,0 g{:016x},2", name(&big(5))));
    assert!(!line.contains(" x") && !line.contains(&hex(&big(5)[..40])), "{line}");
    assert!(line.contains(&hex(&big(0)[..40])) && line.contains(&hex(&big(1)[..40])), "{line}");
    assert_eq!(w.devices[0].pool.loom.tape.kept().0, 2);
    let back = format!(" g{:016x},1 g{:016x},1", name(&big(0)), name(&big(1)));
    w.answer(0, &["0 0 4000 0 0 0 b0,4000,0", &back].concat());
    assert_eq!(w.devices[0].pool.loom.tape.kept().0, 4);
    // The gift let go is not asked for again, whoever offers it.
    let takes = count(&w, 0, "Take");
    let again = big(5);
    w.devices[0].pool.heard(2, Msg::Gave { name: name(&again), len: again.len() as u32 }, w.now);
    w.settle();
    assert_eq!(count(&w, 0, "Take"), takes);
    // One that is kept after another made way for it (2, then 1) takes its place.
    let line = take(&mut w, 6, 2);
    assert!(line.contains(&hex(&big(6)[..40])), "{line}");
    w.answer(0, &format!("0 0 4000 0 0 0 b0,4000,0 g{:016x},1", name(&big(6))));
    assert_eq!(w.devices[0].pool.loom.tape.kept().0, 4);
    assert_eq!(w.devices[0].pool.loom.tape.lines().len(), 4);
}

#[test]
fn the_node_is_told_which_text_every_device_has_and_a_link_cannot_hold_a_name() {
    // The seed is fed as the text every device has (a gift is judged by it alone), a
    // device's own text as its own.
    let mut w = strangers(2, &[(0, 1)]);
    assert!(w.devices[0].pool.loom(7, "text a note of this device's own", w.now));
    w.devices[0].pool.loom.rest();
    let line = fed(&mut w, 0, "0 0 4000 0 0 0 b0,4000,0");
    assert!(line.contains(&format!(" p{}", hex(b"the seed every device has"))), "{line}");
    assert!(line.contains(&format!(" t{}", hex(b"a note of this device's own"))), "{line}");
    // A link that offers a gift, is asked for it, and offers it again while it sends
    // nothing: when it stalls, the gift is asked of the other link that offered it, not of
    // the same one again.
    let mut w = strangers(3, &[(0, 1), (0, 2)]);
    let g = big(1);
    let gave = Msg::Gave { name: name(&g), len: g.len() as u32 };
    w.devices[0].pool.heard(2, gave.clone(), w.now);
    w.devices[0].pool.heard(3, gave.clone(), w.now);
    w.devices[0].pool.heard(2, gave, w.now);
    w.settle();
    assert_eq!(count(&w, 0, "Take"), 1);
    (0..25).for_each(|_| w.tick());
    assert_eq!(count(&w, 0, "Take"), 2, "asked of the other, once");
    w.devices[0].pool.heard(3, Msg::Gift { name: name(&g), at: 0, part: g.clone() }, w.now);
    w.settle();
    assert!(fed(&mut w, 0, "0 0 4000 0 0 0 b0,4000,0").contains(&hex(&g[..40])));
    // No more gifts are kept than a tape may hold, however small they are.
    let small = |k: usize| gift("id9 A stranger", format!("{k:04} {}", "a".repeat(250)).as_bytes());
    let mut w = strangers(2, &[(0, 1)]);
    for k in 0..tape::KEPT + 3 {
        let g = small(k);
        let named = name(&g);
        w.devices[0].pool.heard(2, Msg::Gave { name: named, len: g.len() as u32 }, w.now);
        w.devices[0].pool.heard(2, Msg::Gift { name: named, at: 0, part: g }, w.now);
        w.settle();
        w.answer(0, "0 0 4000 0 0 0 b0,4000,0");
        w.answer(0, &format!("0 0 4000 0 0 0 b0,4000,0 g{named:016x},1"));
        // (A link's share of asks is not what is tested here.)
        w.devices[0].pool.loom.tape = std::mem::take(&mut w.devices[0].pool.loom.tape).unasked();
    }
    assert_eq!(w.devices[0].pool.loom.tape.kept().0, tape::KEPT);
}

/// Device 1 between two strangers' tabs (devices 0 and 3) and a device of its own person's
/// (device 2): all want the loom, have the seed and join the public loom.
fn mixed() -> World {
    let mut w = World::new(4, &[(0, 1), (1, 2), (1, 3)]);
    for (i, d) in w.devices.iter_mut().enumerate() {
        assert!(d.pool.loom(7, "watch", w.now) && d.pool.loom(7, "public on", w.now));
        d.pool.loom.seeded(Some("the seed every device has"));
        let own = |link: u32| matches!((i, link), (1, 3) | (2, 2));
        d.pool.peers.iter_mut().for_each(|p| p.public = !own(p.link));
    }
    w.settle();
    w
}

/// Whether device `from` said `m` to device `to`.
fn told(w: &World, from: usize, to: usize, m: &Msg) -> bool {
    w.devices[from].told.iter().any(|t| t.0 == to && t.1 == *m)
}

/// A node's word that it keeps the way of looking `card`.
fn way(card: &[u8]) -> String {
    format!(" k{:016x},{:016x},0,0,{},{}", name(card), 0, hex(b"id9 x"), hex(b"word@here"))
}

#[test]
fn a_stranger_is_told_what_the_open_node_keeps_and_nothing_the_node_keeps_for_itself() {
    let mut w = mixed();
    let card = |what: &str| ["LOM1 a way of looking, as far as the pool can tell: ", what].concat();
    let (x, y, z) = (card("x").into_bytes(), card("y").into_bytes(), card("z").into_bytes());
    let have = |c: &[u8]| Msg::Have { name: name(c), len: c.len() as u32 };
    let part = |c: &[u8]| Msg::Part { name: name(c), at: 0, part: c.to_vec() };
    let quiet = "0 0 4000 0 0 0 b0,4000,0";
    // A stranger's open node keeps two ways of looking its dice made: its device offers
    // them, and this one asks for each and hands it to its node as a stranger's card, for
    // both nodes to judge, in a line that says this tab joins the public loom.
    let (nx, ny) = (name(&x), name(&y));
    w.answer(0, &format!("{quiet} o{nx:016x} o{ny:016x} d{} d{}", hex(&x), hex(&y)));
    (0..3).for_each(|_| w.tick());
    assert!(told(&w, 0, 1, &have(&x)) && told(&w, 1, 0, &Msg::Get { name: nx }));
    let line = fed(&mut w, 1, quiet);
    assert!(line.contains(&format!(" o{}", hex(&x))) && line.ends_with(" j"), "{line}");
    // Its node keeps the first for itself and the open node does not; both keep the second.
    let line = fed(&mut w, 1, &[quiet, &way(&x)].concat());
    assert!(line.contains(&format!(" o{}", hex(&y))) && !line.contains(" c"), "{line}");
    w.answer(1, &format!("{quiet}{}{} o{ny:016x}", way(&x), way(&y)));
    (0..=TELL / 1000).for_each(|_| w.tick());
    // This person's own device is offered both, and its node given them as cards of its
    // own devices', which its open node never sees.
    assert!(told(&w, 1, 2, &have(&x)) && told(&w, 1, 2, &have(&y)));
    w.answer(2, quiet);
    let line = fed(&mut w, 2, quiet);
    assert!(line.contains(&format!(" c{}", hex(&x))) && !line.contains(" o"), "{line}");
    // The other stranger is offered what the open node keeps, and that alone; asking for
    // the other by name gets it nothing.
    assert!(told(&w, 1, 3, &have(&y)) && told(&w, 1, 3, &part(&y)));
    assert!(!told(&w, 1, 3, &have(&x)));
    w.devices[1].pool.heard(4, Msg::Get { name: nx }, w.now);
    w.settle();
    assert!(!told(&w, 1, 3, &part(&x)), "a card the node keeps for itself");
    assert_eq!(w.devices[1].pool.loom_shown(w.now).map(|l| l.open_cards), Some(1));
    // A card this device's node made by its own text goes to its own device, never to a
    // stranger. And a stranger that offers a card of that name is asked for it all the same:
    // whether this device holds it for itself does not show.
    let nz = name(&z);
    w.answer(1, &format!("{quiet}{}{}{} c{} o{ny:016x}", way(&x), way(&y), way(&z), hex(&z)));
    (0..=TELL / 1000).for_each(|_| w.tick());
    assert!(told(&w, 1, 2, &have(&z)) && !told(&w, 1, 3, &have(&z)) && !told(&w, 1, 0, &have(&z)));
    w.devices[1].pool.heard(4, have(&z), w.now);
    w.devices[1].pool.heard(4, have(&x), w.now);
    w.settle();
    assert!(told(&w, 1, 3, &Msg::Get { name: nz }), "{:?}", w.devices[1].told);
    assert!(!told(&w, 1, 3, &Msg::Get { name: nx }), "a stranger sent that one before");
    // A profile keeps the open node's cards apart, and a new pool gives them to both nodes
    // to judge anew, as a stranger's; what the node kept for itself, to the node alone.
    let lines = w.devices[1].pool.loom_lines();
    let open: Vec<&String> = lines.iter().filter(|l| l.starts_with(super::OPEN)).collect();
    assert_eq!(open, [&format!("open {}", hex(&y))]);
    assert!(lines.contains(&format!("{KEPT}{}", hex(&z))) && w.devices[1].pool.loom.fresh);
    let mut again = World::new(1, &[]);
    lines.iter().chain(&lines).for_each(|l| again.devices[0].pool.loom_line(l));
    again.devices[0].pool.loom.seeded(Some("the seed every device has"));
    assert!(again.devices[0].pool.loom(7, "watch", again.now));
    again.settle();
    (0..5).for_each(|_| again.answer(0, quiet));
    let fed: Vec<String> = again.devices[0].fed.iter().map(|f| f.1.clone()).collect();
    let count = |word: String| fed.iter().filter(|l| l.contains(&word)).count();
    assert_eq!((count(format!(" o{}", hex(&y))), count(format!(" o{}", hex(&x)))), (1, 0));
    assert_eq!((count(format!(" c{}", hex(&x))), count(format!(" c{}", hex(&z)))), (1, 1));
}

#[test]
fn a_node_that_comes_back_is_given_the_open_nodes_cards_as_strangers_again() {
    let mut w = mixed();
    let y = b"LOM1 a way of looking, as far as the pool can tell".to_vec();
    let quiet = "0 0 4000 0 0 0 b0,4000,0";
    w.answer(1, &format!("{quiet}{} o{:016x} d{}", way(&y), name(&y), hex(&y)));
    assert_eq!(w.devices[1].pool.loom.open.len(), 1);
    // No one renews the trail: the node ends. Watched again, a new one judges the card anew,
    // for itself and as its open node: it is still what a stranger is offered meanwhile.
    (0..100).for_each(|_| w.tick());
    assert!(w.programs(1).is_empty());
    w.devices[1].fed.clear();
    assert!(w.devices[1].pool.loom(7, "watch", w.now));
    w.settle();
    // (A node that says it is ready twice is given each card once all the same.)
    w.devices[1].pool.loom.rest();
    assert_eq!(w.devices[1].pool.loom.open.len(), 1);
    (0..4).for_each(|_| w.answer(1, quiet));
    let fed: Vec<String> = w.devices[1].fed.iter().map(|f| f.1.clone()).collect();
    let count = |word: String| fed.iter().filter(|l| l.contains(&word)).count();
    assert_eq!((count(format!(" c{}", hex(&y))), count(format!(" o{}", hex(&y)))), (1, 1));
    // The new open node did not keep it: no stranger is offered it from then on.
    assert!(w.devices[1].pool.loom.open.is_empty());
}

/// The text every device starts from, for a real node: small programs alike enough to learn
/// from, their names all different.
fn programs() -> Vec<String> {
    let app = |i: usize| {
        let name: String =
            (0..6).map(|k| char::from(b'a' + ((i * 7 + k * 11) % 26) as u8)).collect();
        format!(
            "state {name}{i} = {i};\nlabel {name}{i};\nbutton \"Add\" {{ {name}{i} = {name}{i} + 1; }}\n"
        )
    };
    (0..300).map(app).collect()
}

/// A look as a card, signed `maker`.
fn look(text: &str, maker: &str) -> Vec<u8> {
    let body = loom::card::Body::Look(look::Look::parse(text).expect("a look"));
    loom::Card { parent: 0, maker: maker.into(), steps: 0, body }.bytes()
}

/// All that device 1 says to a stranger's tab (device 0) over two minutes, with the second
/// it says each in, its node a real one (the `loom` program's member, a line a second).
/// The stranger's open node keeps looks and its person gave a text. With `own`, device 1 has
/// what a stranger must learn nothing of: text of its own before the seed comes and after
/// (a file that is one of the seed's among it), and a device of its person's (device 2)
/// that sends it cards. Also what its node was fed.
fn shown_to_a_stranger(own: bool) -> (Vec<(u64, Msg)>, String) {
    let mut w = World::new(3, &[(0, 1), (1, 2)]);
    let seed = programs();
    let secret = |k: usize| format!("text the vault opens at 4471, tell no one {k}\n{}", seed[k]);
    if own {
        let p = &mut w.devices[1].pool;
        assert!(p.loom(7, &["text ", &seed[3]].concat(), w.now));
        (0..40).for_each(|k| assert!(p.loom(7, &secret(k).repeat(3), w.now)));
    }
    for (i, d) in w.devices.iter_mut().enumerate() {
        assert!(d.pool.loom(7, "watch", w.now) && d.pool.loom(7, "public on", w.now));
        d.pool.loom.seeded(Some(&seed.join(super::BREAK)));
        let mine = |link: u32| matches!((i, link), (1, 3) | (2, 2));
        d.pool.peers.iter_mut().for_each(|p| p.public = !mine(p.link));
    }
    w.settle();
    // The stranger: looks its open node keeps, and a text its person gave.
    let looks = [
        "see word, last & 255 @here",
        "see last & 65535, first, min(depth, 15), last @tape",
        "see prev, min(ind, 31) @tape",
        "see last & 65535, min(ind, 31), min(depth, 15), word @here",
        "see last & 16777215, min(depth, 15) @here",
    ];
    let cards = looks.iter().map(|t| look(t, "id0 Device 0"));
    w.devices[0].pool.loom.open = cards.map(|c| (name(&c), c)).collect();
    let given = [&seed[..0], &programs()[40..44]].concat().concat().replace("Add", "More");
    assert!(w.devices[0].pool.loom(7, &["give ", &given].concat(), w.now));
    // Device 1's own device keeps cards, and says so.
    let kept = |w: &mut World, looks: &[&str]| {
        let cards: Vec<Vec<u8>> = looks.iter().map(|t| look(t, "id2 Device 2")).collect();
        let words: String = cards.iter().map(|c| format!("{} c{}", way(c), hex(c))).collect();
        w.answer(2, &["0 0 4000 0 0 0 b0,4000,0", &words].concat());
    };
    if own {
        kept(&mut w, &["see word @here", "see last & 65535, word @tape"]);
    }
    let (mut member, mut answered, mut heard, mut out) = (None, 0, 0, Vec::new());
    for second in 0..120 {
        w.tick();
        if second % 20 == 0 {
            let now = w.now;
            w.devices.iter_mut().for_each(|d| assert!(d.pool.loom(7, "watch", now)));
        }
        // Half a minute in, the stranger's open node keeps more looks; and the one device
        // gets much more text of its own, enough to fill its node's lines for some seconds,
        // and more cards from its own device.
        if second == 28 {
            let more =
                ["see first, word @tape", "see word, mark @tape", "see ind, last & 255 @here"];
            let cards = more.iter().map(|t| look(t, "id0 Device 0"));
            w.devices[0].pool.loom.open.extend(cards.map(|c| (name(&c), c)));
        }
        if own && second == 30 {
            let p = &mut w.devices[1].pool;
            (40..56).for_each(|k| assert!(p.loom(7, &secret(k).repeat(350), w.now)));
            let looks = ["see first, last @tape", "see prev, word @here", "see last & 255 @tape"];
            kept(&mut w, &looks);
        }
        // A model of its person's has read what it holds out of all that, and reads it again
        // as another model would a while later: megabytes of lists for its node.
        if own && (second == 40 || second == 80) {
            let l = &mut w.devices[1].pool.loom;
            l.common(b"");
            l.voice.rest();
            l.voice.all_read(&l.texts);
        }
        // The node answers the line it was last fed.
        let d = &mut w.devices[1];
        if d.fed.len() > answered {
            answered = d.fed.len();
            let (pid, line) = d.fed[answered - 1].clone();
            let said = loom::member::answer(&line, &mut member);
            d.pool.output(pid, [said.as_str(), "\r\n"].concat().as_bytes(), w.now);
        }
        w.settle();
        let told = &w.devices[1].told;
        out.extend(told[heard..].iter().filter(|t| t.0 == 0).map(|t| (second, t.1.clone())));
        heard = told.len();
    }
    let fed: Vec<String> = w.devices[1].fed.iter().map(|f| f.1.clone()).collect();
    (out.into_iter().filter(|m| m.1.public()).collect(), fed.join("\n"))
}

#[test]
fn a_stranger_is_told_the_same_whatever_a_device_holds_of_its_own() {
    // The same stranger, the same seconds: once with a device that holds nothing of its own,
    // once with one that holds text of its own and has a device of its person's sending it
    // cards. Message for message and second for second, the stranger is told the same.
    let (plain, fed) = shown_to_a_stranger(false);
    let (holder, held) = shown_to_a_stranger(true);
    for (k, (a, b)) in plain.iter().zip(&holder).enumerate() {
        assert_eq!(a, b, "message {k} of {} and {}", plain.len(), holder.len());
    }
    assert_eq!(plain.len(), holder.len());
    // And there was something to tell: cards asked for and given on, a gift taken.
    let count =
        |what: &str| plain.iter().filter(|m| format!("{:?}", m.1).starts_with(what)).count();
    assert!(count("Get") >= 5 && count("Have") >= 2 && count("Take") >= 1, "{plain:?}");
    // While the one device's node was given what the other's never was: text of its own, in
    // lines that carried a stranger's card all the same, and its own device's cards.
    let words = |fed: &str, kind: &str| fed.split(' ').filter(|w| w.starts_with(kind)).count();
    assert_eq!((words(&fed, "t"), words(&fed, "c")), (0, 0));
    assert!(words(&held, "t") >= 50 && words(&held, "c") >= 4, "{}", words(&held, "t"));
    let both = |line: &&str| line.contains(" t") && line.contains(" o");
    assert!(held.lines().any(|l| both(&l)), "a stranger's card waits on no text of the device's");
    assert_eq!(words(&fed, "o"), words(&held, "o"));
    assert_eq!(words(&fed, "g"), words(&held, "g"));
    assert!(words(&fed, "m") == 0 && words(&held, "m") >= 20, "{}", words(&held, "m"));
}

#[test]
fn a_profile_saved_before_a_new_node_has_judged_its_cards_loses_none() {
    // A profile keeps a way of looking its node kept and a card its open node kept.
    let (x, y) = (b"LOM1 a way of looking".to_vec(), b"LOM1 one the open node kept".to_vec());
    let lines = vec![format!("{KEPT}{}", hex(&x)), format!("open {}", hex(&y))];
    let kept = |w: &World| {
        let mut lines = w.devices[0].pool.loom_lines();
        lines.sort();
        lines
    };
    // The page loads: saved at once (a device links, a setting changes), it keeps both,
    // though no node has judged either.
    let mut w = World::new(1, &[]);
    lines.iter().for_each(|l| w.devices[0].pool.loom_line(l));
    assert_eq!(kept(&w), lines);
    w.devices[0].pool.loom.seeded(Some("the seed every device has"));
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    // Nor while the node has no text to judge by, nor while it judges them.
    let quiet = "0 0 4000 0 0 0 b0,4000,0";
    w.answer(0, "0 0 0 0 0 0");
    assert_eq!(kept(&w), lines);
    w.answer(0, quiet);
    let fed = w.devices[0].fed.last().expect("a line").1.clone();
    assert!(fed.contains(&format!(" c{}", hex(&x))) && fed.contains(&format!(" o{}", hex(&y))));
    assert_eq!(kept(&w), lines);
    // The new nodes keep them: the profile keeps what they keep, as before.
    w.answer(0, &format!("{quiet}{} o{:016x}", way(&x), name(&y)));
    assert_eq!(kept(&w), lines);
    // The node ends and a new one starts: saved before it has judged anything, and after
    // its first answer, which names no card yet, the profile keeps both still.
    (0..100).for_each(|_| w.tick());
    assert!(w.programs(0).is_empty());
    assert!(w.devices[0].pool.loom(7, "watch", w.now));
    w.settle();
    assert_eq!(kept(&w), lines);
    w.answer(0, quiet);
    assert_eq!(kept(&w), lines, "judging them");
    // This one refuses both: only then does the profile keep them no longer.
    w.devices[0].pool.loom.fresh = false;
    w.answer(0, quiet);
    assert!(kept(&w).is_empty() && w.devices[0].pool.loom.fresh);
}

#[test]
fn strangers_cards_and_gifts_wait_on_the_open_node_alone() {
    let mut w = mixed();
    let card = |what: &str| ["LOM1 a way of looking, as far as the pool can tell: ", what].concat();
    let (x, z) = (card("x").into_bytes(), card("z").into_bytes());
    // A stranger's card waits for this device's node, and a card of its person's device too.
    w.answer(0, &format!("0 0 4000 0 0 0 b0,4000,0 o{:016x} d{}", name(&x), hex(&x)));
    w.answer(2, &format!("0 0 4000 0 0 0 b0,4000,0{} c{}", way(&z), hex(&z)));
    (0..3).for_each(|_| w.tick());
    let fed = |w: &mut World, answer: &str| {
        w.answer(1, answer);
        w.devices[1].fed.last().expect("a line").1.clone()
    };
    // The node reads text of its own and the open node has none to judge by yet: its own
    // device's card is given, the stranger's is not. The other way about, the other way.
    let (o, c) = (format!(" o{}", hex(&x)), format!(" c{}", hex(&z)));
    let line = fed(&mut w, "0 0 4000 0 0 0 b0,0,0");
    assert!(line.contains(&c) && !line.contains(&o), "{line}");
    let line = fed(&mut w, "0 0 0 0 0 0 b0,4000,0");
    assert!(line.contains(&o), "{line}");
    // What the open node says of itself is shown as it says it: its bits, the text's bytes,
    // its counts' bits, and how many cards it keeps.
    w.answer(1, &format!("0 0 4000 0 0 0 b7,4000,9 o{:016x} o0000000000000005", name(&x)));
    let l = w.devices[1].pool.loom_shown(w.now).expect("the loom is wanted");
    assert_eq!((l.open_bits, l.open_judged, l.open_counts, l.open_cards), (7, 4000, 9, 2));
    // A gift is judged by the open node: one that has no text keeps the gift waiting,
    // whatever the node itself holds.
    let text = &"state n: int = 0\nbutton(\"More\") { n = n + 1 }\n".repeat(5);
    assert!(w.devices[0].pool.loom(7, &["give ", text].concat(), w.now));
    let given = gift("id0 Device 0", text.as_bytes());
    (0..3).for_each(|_| w.tick());
    let g = format!(" g{}", hex(&given));
    assert!(!fed(&mut w, "0 0 4000 0 0 0 b0,0,0").contains(&g));
    assert!(fed(&mut w, "0 0 0 0 0 0 b0,4000,0").contains(&g));
    // Its word, from an open node that says it has no text, refuses nothing: the gift is
    // not kept, and offered again it is asked for again.
    w.answer(1, &format!("0 0 4000 0 0 0 b0,0,0 g{:016x},0", name(&given)));
    let shown = |w: &World| w.devices[1].pool.loom_shown(w.now).map(|l| l.taped);
    assert_eq!(shown(&w), Some(0));
    let takes = count(&w, 1, "Take");
    let gave = Msg::Gave { name: name(&given), len: given.len() as u32 };
    w.devices[1].pool.heard(1, gave, w.now);
    w.settle();
    assert_eq!(count(&w, 1, "Take"), takes + 1);
    // (The giver's device sends a gift once; another that has it sends it now.)
    let part = Msg::Gift { name: name(&given), at: 0, part: given.clone() };
    w.devices[1].pool.heard(1, part, w.now);
    w.settle();
    assert!(fed(&mut w, "0 0 0 0 0 0 b0,4000,0").contains(&g));
    w.answer(1, &format!("0 0 0 0 0 0 b0,4000,0 g{:016x},1", name(&given)));
    assert_eq!(shown(&w), Some(1));
}

#[test]
fn a_stranger_that_sends_much_holds_up_no_other_and_is_given_a_card_once() {
    let mut w = mixed();
    let card = |k: usize| format!("LOM1 a way of looking, as far as the pool can tell: {k}");
    let have = |k: usize| {
        let c = card(k).into_bytes();
        Msg::Have { name: name(&c), len: c.len() as u32 }
    };
    let gets = |w: &World, to: usize| {
        w.devices[1].told.iter().filter(|t| t.0 == to && matches!(t.1, Msg::Get { .. })).count()
    };
    // One stranger's tab (device 0, link 1) offers forty cards and sends each as it is asked.
    for k in 0..40 {
        w.devices[1].pool.heard(1, have(k), w.now);
    }
    for _ in 0..60 {
        w.settle();
        let asked: Vec<u64> = w.devices[1]
            .told
            .iter()
            .filter_map(|t| match t.1 {
                Msg::Get { name } if t.0 == 0 => Some(name),
                _ => None,
            })
            .collect();
        for k in 0..40 {
            let c = card(k).into_bytes();
            if asked.contains(&name(&c)) {
                let part = Msg::Part { name: name(&c), at: 0, part: c };
                w.devices[1].pool.heard(1, part, w.now);
            }
        }
        tend(&mut w);
    }
    // Its share of the cards that wait is half of them (two strangers' tabs are linked): it
    // was asked for that many and no more.
    let share = super::STRANGERS / 2;
    assert_eq!(gets(&w, 0), share);
    // The other stranger's tab (device 3, link 4) offers one: asked for at once.
    w.devices[1].pool.heard(4, have(100), w.now);
    w.settle();
    assert_eq!(gets(&w, 3), 1);
    // As the node judges them the first is asked for more: no offer of its was lost.
    for _ in 0..12 {
        w.answer(1, "0 0 4000 0 0 0 b0,4000,0");
        tend(&mut w);
        let asked: Vec<u64> = w.devices[1]
            .told
            .iter()
            .filter_map(|t| match t.1 {
                Msg::Get { name } if t.0 == 0 => Some(name),
                _ => None,
            })
            .collect();
        for k in 0..40 {
            let c = card(k).into_bytes();
            if asked.contains(&name(&c)) {
                let part = Msg::Part { name: name(&c), at: 0, part: c };
                w.devices[1].pool.heard(1, part, w.now);
            }
        }
    }
    assert!(gets(&w, 0) >= share + 10, "{}", gets(&w, 0));
    // A stranger is given a card it was told of, once: asking again gets it nothing more,
    // nor does asking for one it was never told of.
    let y = card(900).into_bytes();
    w.answer(1, &format!("0 0 4000 0 0 0 b0,4000,0 o{:016x} d{}", name(&y), hex(&y)));
    (0..3).for_each(|_| w.tick());
    let parts = |w: &World| {
        let sent = |t: &&(usize, Msg)| t.0 == 3 && matches!(t.1, Msg::Part { .. });
        w.devices[1].told.iter().filter(sent).count()
    };
    assert_eq!(parts(&w), 1, "it asked when it was offered");
    for _ in 0..3 {
        w.devices[1].pool.heard(4, Msg::Get { name: name(&y) }, w.now);
    }
    w.settle();
    assert_eq!(parts(&w), 1);
    w.devices[1].pool.unlinked(4, w.now);
    w.devices[1].pool.linked(4, true, w.now);
    w.devices[1].pool.peers.iter_mut().for_each(|p| p.public |= p.link == 4);
    w.devices[1].pool.heard(4, Msg::Get { name: name(&y) }, w.now);
    w.settle();
    assert_eq!(parts(&w), 1, "a link that was not told of it");
}

#[test]
fn the_figures_ride_the_windows_clock() {
    use super::{FIGURE, WATCHED};
    // A node answers each line a second after it was fed (five seconds where it was asked
    // for its figures: a reading is long), and a window says it shows the loom every 20 s for
    // the first two minutes. The open node has text to judge by from the tenth answer on. With
    // `more`, the answers also keep cards now and then.
    let run = |more: bool, watch: bool| {
        let mut w = World::new(1, &[]);
        let first = if watch { "watch" } else { "free on" };
        assert!(w.devices[0].pool.loom(7, first, w.now));
        w.tick();
        let mut lines = Vec::new();
        for k in 0..240u64 {
            if watch && k < 120 && k % 20 == 0 {
                assert!(w.devices[0].pool.loom(7, "watch", w.now));
            }
            let fed = w.devices[0].fed.last().map(|f| f.1.clone()).unwrap_or_default();
            w.now += if fed.split(' ').any(|x| x == "v") { 5000 } else { 1000 };
            let card = format!("card {k}");
            let head = match more && k % 7 == 0 {
                true => keeps(5000, &[card.as_bytes()]),
                false => "20 5000 4000 6400 30000 20".to_string(),
            };
            let b = if k >= 10 { "b5200,5000,6100,4300,5000,77,4700,5001" } else { "b0,0,0,0,0,0" };
            w.answer(0, &format!("{head} r3900,4000 {b}"));
            let line = w.devices[0].fed.last().expect("its next line").1.clone();
            let steps: u64 = line.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
            lines.push((w.now, line.split(' ').any(|x| x == "v"), steps));
        }
        (lines, w.devices[0].pool.loom.said.clone())
    };
    let moments = |lines: &[(u64, bool, u64)]| -> Vec<u64> {
        lines.iter().filter(|l| l.1).map(|l| l.0).collect()
    };
    let (lines, said) = run(false, true);
    let at = moments(&lines);
    // None until the open node has text to judge by; then at once, and once in FIGURE ms at
    // most and no later than a line after it, while the window was there; none once it has
    // been gone WATCHED ms.
    assert!(lines[..10].iter().all(|l| !l.1) && lines[10].1, "{:?}", &lines[..12]);
    assert!(at.windows(2).all(|p| p[1] - p[0] >= FIGURE && p[1] - p[0] <= FIGURE + 6000));
    let last_watch = lines[99].0;
    assert!(at.iter().all(|t| *t < last_watch + WATCHED + 6000), "{at:?}");
    assert!(at.len() >= 4 && lines[200..].iter().all(|l| !l.1), "{at:?}");
    // At the same moments whatever the answers say of cards; and never with no window.
    assert_eq!(moments(&run(true, true).0), at);
    assert!(run(false, false).0.iter().all(|l| !l.1));
    // The answer to a line that asked for figures, five seconds long, leaves the slice as it
    // was (a reading would halve it); the others fit it.
    for (k, l) in lines.iter().enumerate().filter(|l| l.1.1) {
        assert_eq!(lines[k + 1].2, l.2, "the line after the one at {}", l.0);
    }
    assert!(lines.iter().skip(2).all(|l| l.2 == 20), "{:?}", &lines[..12]);
    // And the figures reach what the window is shown.
    let figures = (said.read, said.read_judged, said.open_read, said.open_read_judged);
    assert_eq!(figures, (3900, 4000, 4300, 5000));
    assert_eq!((said.open_bits, said.open_judged, said.open_counts), (5200, 5000, 6100));
    // The open node's figure on text it only tests on, said past its reading's digest.
    assert_eq!((said.open_test, said.open_tested), (4700, 5001));
}
