use uiwire::pool::{Colony, Device, Finder, Rung, Snap};
use uiwire::{Event, Node, Request, Shape};

use crate::memory::{CLIMB, GAIN, LADDER, Memory, NEAR, climbed, trillionths};
use crate::pack::{Fault, Pack, SIDE};
use crate::relax::Flat;
use crate::search::Walk;
use crate::view::{CORES, FREE, SIZES, View};
use crate::{Member, Slice, answer};

/// Ten equal circles in two rows of five, all touching.
fn rows() -> Pack {
    let r = SIDE / 10;
    let row = |y: i64| (0..5).map(move |i| [i * 2 * r + r, y, r]);
    Pack { circles: row(r).chain(row(3 * r)).collect() }
}

/// `p` with every radius `less` units smaller.
fn less(p: &Pack, less: i64) -> Pack {
    Pack { circles: p.circles.iter().map(|&[x, y, r]| [x, y, r - less]).collect() }
}

#[test]
fn a_packing_is_checked_to_the_last_unit_and_reads_back_the_same() {
    let p = rows();
    assert_eq!((p.check(), p.score()), (Ok(()), SIDE / 10 * 10));
    let with = |i: usize, k: usize, by: i64| {
        let mut q = p.clone();
        q.circles[i][k] += by;
        q.check()
    };
    // One unit too many, of a length no float could tell apart.
    assert_eq!(with(0, 2, 1), Err(Fault::Wall(0)));
    assert_eq!(with(1, 0, 1), Err(Fault::Overlap(1, 2)));
    assert_eq!(with(3, 2, i64::MAX / 2), Err(Fault::Wall(3)));
    assert_eq!(with(3, 0, i64::MIN / 2), Err(Fault::Wall(3)));
    assert_eq!(Pack::default().check(), Err(Fault::Count(0)));
    assert_eq!(Pack::read(&p.bytes()), Some(p.clone()));
    assert_eq!(Pack::from_hex(&p.hex()), Some(p.clone()));
    for bad in ["", "0", "zz", "00", &p.hex()[2..], &"00".repeat(18 * 401)] {
        assert_eq!(Pack::from_hex(bad), None, "{bad}");
    }
    // A find of 80 circles fits an Ethernet packet beside its headers and finder.
    const { assert!(80 * crate::pack::BYTES <= 1500 - 28 - 32) };
}

#[test]
fn a_memory_keeps_what_is_checked_and_better_and_knows_whose_it_is() {
    let mut m = Memory::default();
    let (low, high) = (less(&rows(), 1 << 30), rows());
    assert!(m.hear("a", &low));
    assert!(!m.hear("b", &low), "no better");
    assert!(!m.hear("b", &less(&low, -(GAIN / 10 - 1))), "too little better");
    let mut lie = high.clone();
    lie.circles[0][2] += SIDE / 4;
    assert!(!m.hear("liar", &lie), "overlaps");
    assert!(!m.hear("b", &Pack { circles: high.circles[1..].to_vec() }), "nine: not on the ladder");
    assert_eq!((m.finds, m.news(0).count(), m.news(1).count()), (1, 1, 0));
    // b moves one circle well away; the rest are still a's.
    let mut moved = high.clone();
    moved.circles[0][0] = SIDE / 2;
    moved.circles[0][1] = SIDE * 9 / 10;
    assert!(m.hear("b", &moved));
    let r = &m.rungs[0];
    assert_eq!((r.owners[0], &r.owners[1..]), (1, &[0; 9][..]));
    let who: Vec<_> = r.finders.iter().map(|f| (f.who.as_str(), f.finds, f.gain)).collect();
    let up = |p: &Pack| climbed(trillionths(p.score()), LADDER[0].1);
    assert!(up(&low) > 1_000_000 && up(&high) > up(&low));
    assert_eq!(who, [("a", 1, up(&low)), ("b", 1, up(&high) - up(&low))]);
    assert_eq!((m.finds, m.news(1).count()), (2, 1));
    assert_eq!(trillionths(SIDE), 1_000_000_000_000);
    assert!(!m.done(0));
}

#[test]
fn each_halving_of_what_is_left_counts_the_same_and_the_best_known_is_all_of_it() {
    let known = 1 << 40;
    let at = |left: u64| climbed(known - left, known);
    let halves = [known, known / 2, known / 4, known / 1024];
    assert_eq!(halves.map(at), [0, 1_000_000, 2_000_000, 10_000_000]);
    // log2(3) is 1.584962500, log2(100) 6.643856190.
    assert_eq!((at(known / 3), at(known / 100)), (1_584_962, 6_643_856));
    assert_eq!([at(known >> 20), at(2000), at(NEAR), at(0)], [CLIMB; 4]);
    let past = [climbed(known + NEAR, known), climbed(known + NEAR + 1, known)];
    assert_eq!(past, [CLIMB, 2 * CLIMB]);
    let steps: Vec<u64> = (1..=40).rev().map(|i| at(known / 40 * i)).collect();
    assert!(steps.windows(2).all(|w| w[0] < w[1]), "never down");
}

#[test]
fn a_walk_never_believes_a_score_its_circles_do_not_have() {
    // Starts on which a circle flung by a deep overlap once landed, unseen, on another.
    for (n, seed) in [(20, 1), (20, 28), (20, 58), (32, 57)] {
        let mut w = Walk::new(n, seed);
        while w.fuel() < 900_000 {
            let real = w.best.pack().map_or(0.0, |p| p.score() as f64 / SIDE as f64);
            assert!(w.top / (n as f64).sqrt() < real + 1e-6, "{n} {seed}: {} {real}", w.top);
            w.step();
        }
    }
}

#[test]
fn a_member_alone_reaches_the_best_known_and_the_same_seed_does_the_same() {
    let ladder = &LADDER[..1];
    let run = |seed| {
        let mut m = Member::new(ladder, seed);
        let mut finds = Vec::new();
        while !m.memory.done(0) && m.walk.fuel() < 400_000_000 {
            finds.extend(m.work(1_000_000));
        }
        (m.memory.rungs[0].best.clone(), finds)
    };
    let (best, finds) = run(3);
    assert!(trillionths(best.score()) + NEAR >= ladder[0].1, "{}", trillionths(best.score()));
    // Each find told is a packing better than the last.
    assert!(finds.iter().all(|p| p.check().is_ok()));
    assert!(finds.windows(2).all(|w| w[1].score() >= w[0].score() + GAIN));
    assert_eq!(finds.last(), Some(&best));
    assert_eq!(run(3), (best, finds));
}

#[test]
fn a_member_takes_a_better_find_and_leaves_a_size_once_it_is_done() {
    let mut m = Member::new(&LADDER, 1);
    // One that builds on the best goes on from what it hears; one on its own line does not.
    let mut other = Member::new(&LADDER[2..3], 9);
    let find = other.work(30_000_000).pop().unwrap();
    for (follows, want) in [(true, true), (false, false)] {
        (m.rung, m.follows, m.memory) = (2, follows, Memory::default());
        m.walk.afresh(26);
        m.walk.top = 0.0;
        assert!(m.hear(&find));
        assert_eq!(m.walk.at == Flat::new(&find), want);
        assert!(!m.hear(&find), "known");
    }
    // Once its size is as good as the best known it goes to another.
    let ten = {
        let mut m = Member::new(&LADDER[..1], 3);
        while !m.memory.done(0) {
            m.work(1_000_000);
        }
        m.memory.rungs[0].best.clone()
    };
    let mut m = Member::new(&LADDER, 1);
    (m.rung, m.follows) = (0, true);
    m.walk.afresh(10);
    assert!(m.hear(&ten));
    assert!(m.rung != 0 && m.walk.at.len() == LADDER[m.rung].0, "{}", m.rung);
}

#[test]
fn a_member_on_its_console_answers_each_line_with_its_fuel_and_finds() {
    let (mut a, mut b) = (None, None);
    let first = answer("3000000 5", &mut a);
    assert_eq!(first, answer("3000000 5", &mut b), "the same lines, the same answers");
    let mut words = first.split(' ');
    let fuel: u64 = words.next().unwrap().parse().unwrap();
    assert!((3_000_000..9_000_000).contains(&fuel), "{fuel}");
    let finds: Vec<Pack> = words.map(|w| Pack::from_hex(w).unwrap()).collect();
    assert!(!finds.is_empty() && finds.iter().all(|p| p.check().is_ok()));
    // Another member hears them; a line that is no work is answered too.
    let mut c = None;
    let line = ["0 6 ", &finds[0].hex(), " nonsense"].concat();
    answer(&line, &mut c);
    let known = c.unwrap().memory.rungs;
    assert!(known.iter().any(|r| r.best.score() >= finds[0].score()));
    assert_eq!(answer("", &mut a), "0");
    // A slice grows and shrinks to take its time, by half at most.
    let mut s = Slice::default();
    s.took(1);
    assert_eq!(s.fuel, 2_000_000);
    s.took(700);
    assert_eq!(s.fuel, 2_000_000 * crate::STOP / 700);
    (0..40).for_each(|_| s.took(u64::MAX));
    assert_eq!(s.fuel, 200_000);
}

fn snap(at: u32, best: Option<&Pack>) -> Event {
    let mut rungs = vec![Rung::default(); LADDER.len()];
    if let Some(p) = best {
        let finder = |who: &str, gain| Finder { who: who.into(), finds: 2, gain };
        let owners = (0..10).map(|i| u8::from(i > 4)).collect();
        let finders = vec![finder("aa Here", 3), finder("gone There", 1)];
        rungs[0] = Rung { best: p.bytes(), owners, finders };
    }
    let colony = Some(Colony { on: true, free: false, cores: 2, rungs });
    let units = u64::from(at) * 5000;
    let me = Device {
        name: "Here".into(),
        id: "aa".into(),
        cores: 8,
        workers: 2,
        units,
        ..Device::default()
    };
    Event::Pool { data: Snap { at, devices: vec![me], colony, ..Snap::default() }.encode() }
}

/// The nodes of the window's column, and what it asked.
fn shown(v: &mut View) -> (Vec<Node>, Vec<Request>) {
    let f = v.frame();
    assert!(f.encode_checked().is_some());
    let Node::Scroll { children, .. } = &f.nodes[0] else { panic!() };
    let Node::Col { children, .. } = &children[0] else { panic!() };
    (children.clone(), f.requests)
}

#[test]
fn the_window_says_it_watches_and_shows_the_packing_and_who_found_it() {
    let mut v = View::default();
    assert!(v.event(&Event::Resize { w: 440, h: 720 }));
    let watch = Request::Colony { what: "watch".into() };
    assert_eq!(shown(&mut v).1, [Request::Timer { ms: crate::view::RENEW }, watch.clone()]);
    assert!(v.event(&Event::Tick { ms: 20_000 }));
    assert_eq!(shown(&mut v).1, [watch]);
    let low = less(&rows(), 1 << 40);
    assert!(v.event(&snap(1000, Some(&low))) && v.event(&snap(2000, Some(&rows()))));
    let (nodes, _) = shown(&mut v);
    let Node::Canvas { draws, .. } = &nodes[3] else { panic!("{:?}", nodes[3]) };
    // The square, then each circle: just moved, so filled; the first five this device's cyan,
    // the rest a device's that is not linked.
    assert_eq!(draws.len(), 12);
    let looks: Vec<_> = draws[2..].iter().map(|d| (d.shape, d.color)).collect();
    assert_eq!(looks, [[(Shape::Circle, 6); 5], [(Shape::Circle, 10); 5]].concat());
    let text = format!("{nodes:?}");
    for want in [
        "10 circles",
        "% under the best known",
        "2 finds, 75% of the credit",
        "5 M steps/s",
        "away",
    ] {
        assert!(text.contains(want), "{want}: {text}");
    }
    // Still there at the next look: rings.
    v.event(&snap(3000, Some(&rows())));
    let (nodes, _) = shown(&mut v);
    let Node::Canvas { draws, .. } = &nodes[3] else { panic!() };
    assert!(draws[2..].iter().all(|d| d.shape == Shape::Ring));
}

#[test]
fn a_circle_too_small_to_see_that_just_moved_still_makes_a_frame() {
    // A packing every device takes: a radius may be one unit, far under a thousandth of the
    // side, which is one unit of the picture.
    let mut tiny = rows();
    tiny.circles[0] = [SIDE / 2, SIDE / 8 * 7, SIDE / 2000];
    assert_eq!(tiny.check(), Ok(()));
    let (mut v, low) = (View::default(), less(&rows(), 1 << 40));
    assert!(v.event(&snap(1000, Some(&low))) && v.event(&snap(2000, Some(&tiny))));
    // New to the picture, so filled: a disc of no size, which draws nothing, not of size -1,
    // which is no frame (the window's program ended on it).
    let (nodes, _) = shown(&mut v);
    let Node::Canvas { draws, .. } = &nodes[3] else { panic!("{:?}", nodes[3]) };
    assert_eq!((draws[2].shape, draws[2].at), (Shape::Circle, [500, 875, 0, 0, 0]));
    // And one unit of the picture wide draws nothing either, as before.
    tiny.circles[0][2] = SIDE / 1000;
    assert!(v.event(&snap(3000, Some(&tiny))));
    let (nodes, _) = shown(&mut v);
    let Node::Canvas { draws, .. } = &nodes[3] else { panic!("{:?}", nodes[3]) };
    assert_eq!((draws[2].shape, draws[2].at), (Shape::Circle, [500, 875, 0, 0, 0]));
}

#[test]
fn the_window_shows_the_size_picked_or_the_next_to_do_and_sets_what_this_device_gives() {
    let mut m = Member::new(&LADDER[..1], 3);
    while !m.memory.done(0) {
        m.work(1_000_000);
    }
    let ten = m.memory.rungs[0].best.clone();
    let title = |v: &mut View| match &shown(v).0[1] {
        Node::Text { text, .. } => text.clone(),
        n => panic!("{n:?}"),
    };
    let mut v = View::default();
    v.event(&snap(1000, None));
    assert_eq!(title(&mut v), "10 circles");
    // Done: it rests on show a while, then the next.
    v.event(&snap(2000, Some(&ten)));
    v.event(&snap(5000, Some(&ten)));
    assert_eq!(title(&mut v), "10 circles");
    assert!(format!("{:?}", shown(&mut v).0).contains("1.591012852634: the best known"));
    v.event(&snap(7000, Some(&ten)));
    assert_eq!(title(&mut v), "20 circles");
    // Opened later, it starts at the next to do. A tap picks one; another lets it go.
    let mut v = View::default();
    v.event(&snap(1000, Some(&ten)));
    assert_eq!(title(&mut v), "20 circles");
    v.event(&Event::Tap { id: SIZES, cell: 0 });
    assert_eq!(title(&mut v), "10 circles");
    v.event(&Event::Tap { id: SIZES, cell: 0 });
    assert_eq!(title(&mut v), "20 circles");
    shown(&mut v);
    v.event(&Event::Click { id: CORES + 4 });
    v.event(&Event::Click { id: FREE });
    let ask = |what: &str| Request::Colony { what: what.into() };
    assert_eq!(shown(&mut v).1, [ask("cores 4"), ask("free on")]);
    assert!(!v.event(&Event::Close) && !v.event(&Event::Pool { data: vec![1, 2] }));
}
