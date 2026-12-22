//! Devices linked in any shape, each a whole [`Pool`] with its members searching for real, in
//! time the tests move: what the colony does with no one in charge.

use circles::memory::{LADDER, Memory, NEAR, Rung, trillionths};
use circles::{Member, Pack};

use super::{HOP, LIFE, PROGRAM, RENEW, chance};
use crate::msg::Msg;
use crate::pool::{Act, IDLE, Info, Pool};

/// A device: its pool, its last pid, its members and the lines each has yet to answer, and what
/// its links heard it say since the last look.
struct Device {
    pool: Pool,
    pid: u32,
    members: Vec<(u32, Option<Member>)>,
    fed: Vec<(u32, String)>,
    said: Vec<Msg>,
}

/// The devices and the page's clock; device `i`'s link to device `j` is `j + 1`.
struct World {
    devices: Vec<Device>,
    now: u64,
}

impl World {
    /// `n` devices of 8 cores, linked as `links` says.
    fn new(n: usize, links: &[(usize, usize)]) -> World {
        let device = |i: usize| {
            let (id, name) = (format!("id{i}"), format!("Device {i}"));
            let mut pool = Pool::new(Info { id, name, cores: 8, ..Info::default() });
            pool.colony.seed = 100 * i as u64;
            Device { pool, pid: 0, members: Vec::new(), fed: Vec::new(), said: Vec::new() }
        };
        let mut w = World { devices: (0..n).map(device).collect(), now: 1000 };
        links.iter().for_each(|&(a, b)| w.link(a, b));
        w
    }

    fn link(&mut self, a: usize, b: usize) {
        for (a, b) in [(a, b), (b, a)] {
            self.devices[a].pool.linked(b as u32 + 1, true, self.now);
            self.devices[a].pool.peers.last_mut().unwrap().info.id = format!("id{b}");
        }
        self.settle();
    }

    /// Device `i`'s tab closes.
    fn close(&mut self, i: usize) {
        for d in &mut self.devices {
            d.pool.unlinked(i as u32 + 1, self.now);
        }
        let d = &mut self.devices[i];
        (d.pool, d.members, d.fed) = (Pool::default(), Vec::new(), Vec::new());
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
                                if name == PROGRAM {
                                    d.members.push((d.pid, None));
                                }
                                d.pool.output(d.pid, b"ready\r\n", self.now);
                            }
                        }
                        Act::Feed(pid, line) => d.fed.push((pid, line)),
                        Act::Stop(pids) => {
                            d.members.retain(|m| !pids.contains(&m.0));
                            d.fed.retain(|f| !pids.contains(&f.0));
                        }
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

    /// `n` half seconds: each member answers its line, each pool ticks.
    fn run(&mut self, n: usize) {
        for _ in 0..n {
            self.now += 500;
            for d in &mut self.devices {
                for (pid, line) in std::mem::take(&mut d.fed) {
                    let Some((_, m)) = d.members.iter_mut().find(|m| m.0 == pid) else { continue };
                    // A little of its work: the tests need finds, not records.
                    let (_, rest) = line.split_once(' ').unwrap();
                    let out = circles::answer(&["60000 ", rest].concat(), m);
                    d.pool.output(pid, [&out, "\r\n"].concat().as_bytes(), self.now);
                }
                d.pool.tick(self.now);
            }
            self.settle();
        }
    }

    fn members(&self) -> Vec<usize> {
        self.devices.iter().map(|d| d.members.len()).collect()
    }

    fn memory(&self, i: usize) -> &Memory {
        &self.devices[i].pool.colony.memory
    }

    /// The best packings every device knows, asserted the same.
    fn agreed(&self, on: &[usize]) -> Vec<Pack> {
        let best = |i: usize| self.memory(i).rungs.iter().map(|r| r.best.clone()).collect();
        let first: Vec<Pack> = best(on[0]);
        on[1..].iter().for_each(|&i| assert_eq!(first, best(i), "device {i}"));
        first
    }
}

/// The best known packing of rung `i`'s size, found by one member alone.
fn best_known(i: usize) -> Pack {
    let mut m = Member::new(&LADDER[i..=i], 3);
    while !m.memory.done(0) {
        m.work(1_000_000);
    }
    m.memory.rungs[0].best.clone()
}

#[test]
fn a_window_on_one_device_sets_every_linked_one_searching_and_all_know_the_same() {
    // A line: the last device hears of it only through the middle one.
    let mut w = World::new(3, &[(0, 1), (1, 2)]);
    w.run(2);
    assert_eq!(w.members(), [0, 0, 0]);
    assert!(w.devices[0].pool.colony(7, "watch", w.now));
    w.settle();
    // A quarter of its cores each, unasked.
    assert_eq!(w.members(), [2, 2, 2]);
    w.run(12);
    let known = w.agreed(&[0, 1, 2]);
    assert!(known.iter().filter(|p| p.check().is_ok()).count() >= 2, "{}", known.len());
    // Each find is signed by the device that made it, wherever it is heard.
    let finders = |i: usize| {
        let mut who: Vec<String> =
            w.memory(i).rungs.iter().flat_map(|r| &r.finders).map(|f| f.who.clone()).collect();
        who.sort();
        who.dedup();
        who
    };
    assert_eq!(finders(2), ["id0 Device 0", "id1 Device 1", "id2 Device 2"]);
}

#[test]
fn a_false_find_dies_where_it_is_first_heard_and_a_true_one_reaches_all() {
    let mut w = World::new(3, &[(0, 1), (1, 2)]);
    w.run(2);
    let best = best_known(0);
    let mut lie = best.clone();
    lie.circles[0][2] += 1 << 40;
    w.devices.iter_mut().for_each(|d| d.said.clear());
    for bad in [lie.bytes(), vec![1; 180], vec![0; 180], vec![7; 10], Vec::new()] {
        let m = Msg::Find { by: "liar".into(), pack: bad };
        w.devices[1].pool.heard(1, m, w.now);
    }
    w.settle();
    assert_eq!((w.memory(1).finds, w.memory(2).finds), (0, 0));
    assert!(w.devices[1].said.is_empty());
    let m = Msg::Find { by: "idx".repeat(99), pack: best.bytes() };
    w.devices[1].pool.heard(1, m, w.now);
    w.settle();
    assert_eq!(w.agreed(&[0, 1, 2])[0], best);
    assert!(w.memory(2).rungs[0].who().len() <= 40, "a name is cut");
    // Told once each way; known, it is not told again.
    w.run(6);
    let told =
        |i: usize| w.devices[i].said.iter().filter(|m| matches!(m, Msg::Find { .. })).count();
    assert_eq!([told(0), told(1), told(2)], [1, 2, 1]);
}

#[test]
fn the_colony_goes_on_without_the_device_that_started_it_and_ends_when_no_one_watches() {
    let mut w = World::new(3, &[(0, 1), (1, 2), (2, 0)]);
    assert!(
        w.devices[0].pool.colony(7, "watch", w.now) && w.devices[2].pool.colony(9, "watch", w.now)
    );
    w.run(4);
    let before = w.memory(1).finds;
    w.close(0);
    // Two renew no more than one: the last to watch keeps both going.
    for _ in 0..8 {
        assert!(w.devices[2].pool.colony(9, "watch", w.now));
        w.run(RENEW as usize / 500);
        assert_eq!(w.members(), [0, 2, 2]);
    }
    assert!(w.memory(1).finds > before);
    w.agreed(&[1, 2]);
    // No one watches: the trail runs out everywhere, though the two are linked, and what was
    // found stays known.
    w.run((LIFE - RENEW) as usize / 500 + 2);
    assert_eq!(w.members(), [0, 0, 0]);
    w.run(IDLE as usize / 500);
    assert_eq!(w.members(), [0, 0, 0]);
    assert!(!w.memory(1).rungs[0].best.circles.is_empty());
}

#[test]
fn a_ring_of_links_never_keeps_a_trail_alive() {
    let mut w = World::new(5, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 0)]);
    let start = w.now;
    w.devices[0].pool.colony(7, "watch", start);
    w.settle();
    let left =
        |w: &World| -> Vec<bool> { (0..5).map(|i| w.devices[i].pool.wanted(w.now)).collect() };
    assert_eq!(left(&w), [true; 5]);
    // Each hop is a little shorter: the farthest go first, the watcher's own last.
    w.now = start + LIFE - 2 * HOP;
    assert_eq!(left(&w), [true, true, false, false, true]);
    w.now = start + LIFE - HOP;
    assert_eq!(left(&w), [true, false, false, false, false]);
    w.now = start + LIFE;
    assert_eq!(left(&w), [false; 5]);
}

#[test]
fn a_device_that_joins_late_learns_all_and_brings_what_it_found_alone() {
    let mut w = World::new(3, &[(0, 1)]);
    // Twenty circles: the others are nowhere near it in the seconds they have.
    let best = best_known(1);
    assert!(w.devices[2].pool.colony.memory.hear("id2 Device 2", &best));
    w.devices[0].pool.colony(7, "watch", w.now);
    w.run(8);
    assert_eq!(w.members(), [2, 2, 0]);
    // Linked, it searches at once, and what each knew all know.
    w.link(1, 2);
    assert_eq!(w.members(), [2, 2, 2]);
    w.run(3);
    assert_eq!(w.agreed(&[0, 1, 2])[1], best);
    assert_eq!(w.memory(0).rungs[1].who(), "id2 Device 2");
}

#[test]
fn a_device_gives_what_its_person_says_and_a_job_or_a_test_comes_first() {
    let mut w = World::new(1, &[]);
    let ask = |w: &mut World, what: &str| {
        let ok = w.devices[0].pool.colony(7, what, w.now);
        w.settle();
        ok
    };
    assert!(ask(&mut w, "watch") && w.members() == [2]);
    for (what, members) in [("cores 5", 5), ("cores 1", 1), ("cores 0", 0), ("cores 99", 8)] {
        assert!(ask(&mut w, what));
        assert_eq!((w.members(), w.devices[0].pool.workers.len()), (vec![members], members));
    }
    for bad in ["", "watch it", "cores", "cores x", "cores 1 2", "free", "free maybe", "stop"] {
        assert!(!ask(&mut w, bad), "{bad}");
    }
    assert!(ask(&mut w, "cores 3"));
    // A job takes every core; the colony is back once the job's idle workers end.
    w.devices[0].pool.start(8, "fractal", vec!["a".into()], w.now);
    w.settle();
    assert_eq!((w.members(), w.devices[0].pool.workers.len()), (vec![0], 8));
    let (pid, _) = w.devices[0].fed.pop().unwrap();
    w.devices[0].pool.output(pid, b"0 10 h r\n", w.now);
    assert!(w.devices[0].pool.job.as_ref().unwrap().ended.is_some());
    ask(&mut w, "watch");
    assert_eq!(w.members(), [0]);
    w.run(IDLE as usize / 500 + 2);
    assert_eq!((w.members(), w.devices[0].pool.workers.len()), (vec![3], 3));
    // A test runs alone.
    w.devices[0].pool.test(w.now);
    w.run(2);
    assert_eq!(w.members(), [0]);
}

#[test]
fn a_device_let_loose_needs_no_window_and_a_profile_keeps_the_finds() {
    let mut w = World::new(2, &[(0, 1)]);
    assert!(w.devices[0].pool.colony(7, "free on", w.now));
    w.run(2);
    assert_eq!(w.members(), [2, 2]);
    w.run(3 * LIFE as usize / 500);
    assert_eq!(w.members(), [2, 2], "it renews the trail itself");
    w.devices[0].pool.colony(7, "cores 4", w.now);
    let lines = w.devices[0].pool.colony_lines();
    assert_eq!(lines[0], "colony 4 on");
    let mut again = Pool::new(w.devices[0].pool.me.clone());
    lines.iter().for_each(|l| again.colony_line(l));
    assert_eq!((again.given(), again.colony.free), (4, true));
    // All of it: the best, whose each circle is, and what each device has added.
    let known = |p: &Pool| -> Vec<Rung> {
        p.colony.memory.rungs.iter().map(|r| Rung { at: 0, ..r.clone() }).collect()
    };
    assert_eq!(known(&again), known(&w.devices[0].pool));
    assert!(known(&again).iter().any(|r| r.finders.iter().any(|f| f.gain > 0)));
    // Lines another hand wrote are refused as finds from a link are.
    let finds = again.colony.memory.finds;
    let (find, ten) = (best_known(0).hex(), "00".repeat(10));
    for bad in [
        ["find zz x", ""],
        ["find ", ""],
        ["colony x y", ""],
        ["find ", &[&find, " ", &ten, " 0"].concat()],
        ["find ", &[&find, " ", &ten, " 1\t1 0 a"].concat()],
        ["find ", &[&find, " 00 0\t1 0 a"].concat()],
        ["find ", &[&find, " ", &ten, " 0\t1 a"].concat()],
    ] {
        again.colony_line(&bad.concat());
    }
    assert_eq!((again.given(), again.colony.memory.finds), (2, finds));
    assert!(Pool::default().colony_lines().is_empty());
    // Caged again, it runs out as any trail does.
    w.devices[0].pool.colony(7, "free off", w.now);
    w.run(LIFE as usize / 500 + 2);
    assert_eq!(w.members(), [0, 0]);
}

#[test]
fn finds_made_before_a_device_knew_its_key_are_its_own_after() {
    let mut p = Pool::new(Info { name: "Here".into(), cores: 1, ..Info::default() });
    p.colony(7, "watch", 0);
    p.spawned(Some(5));
    p.output(5, b"ready\n", 0);
    let best = best_known(0);
    assert!(trillionths(best.score()) + NEAR >= LADDER[0].1);
    p.output(5, ["900 ", &best.hex(), "\n"].concat().as_bytes(), 500);
    assert_eq!((p.colony.memory.rungs[0].who(), p.units, p.colony.fresh), (" Here", 900, true));
    p.sign("ab12cd34".into());
    assert_eq!(p.colony.memory.rungs[0].who(), "ab12cd34 Here");
    let shown = p.shown(600).unwrap();
    assert_eq!((shown.on, shown.cores, shown.rungs[0].best.len()), (true, 1, 180));
    assert_eq!(p.snap(600, "", "").devices[0].id, "ab12cd34");
    assert_eq!((chance("00000000000000ff99"), chance("x")), (255, 0));
}

#[test]
fn a_device_cannot_write_lines_into_what_a_profile_keeps() {
    let name = "Evil\nsha-256 AB:CD\tx".to_string();
    let m = Msg::Find { by: name, pack: best_known(0).bytes() };
    let Some(Msg::Find { by, pack }) = Msg::decode(&m.encode()) else { panic!() };
    assert_eq!(by, "Evilsha-256 AB:CDx");
    let mut p = Pool::default();
    p.found(&by, &pack);
    let lines = p.colony_lines();
    assert_eq!((lines.len(), lines[0].lines().count(), lines[0].matches('\t').count()), (1, 1, 1));
}
