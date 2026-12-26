use crate::hub::fingerprint;
use crate::msg::{MAX, Msg};
use crate::pool::{Act, CHECK, Info, PROBE, PROBE_BYTES, Pool, dec, num};

/// A tab for the tests: its pool, its next pid, the lines fed to its workers not yet answered,
/// what its job's window heard, the answer each worker gives (`None`: the right one), the
/// program each worker started runs, and every line ever fed with its worker's program.
struct Tab {
    pool: Pool,
    pid: u32,
    fed: Vec<(u32, String)>,
    told: Vec<(u32, u8, String)>,
    wrong: Option<u32>,
    runs: Vec<(u32, String)>,
    ran: Vec<(String, String)>,
}

fn tab(name: &str, cores: u16) -> Tab {
    let me = Info { name: name.into(), kind: "computer".into(), cores, ..Info::default() };
    let (pool, fed, told, runs, ran) = (Pool::new(me), vec![], vec![], vec![], vec![]);
    Tab { pool, pid: 100, fed, told, wrong: None, runs, ran }
}

/// A worker's answer to `line` (`<index> <input>`): fuel 10, the hash `h<input>`, the result.
fn answer(line: &str, wrong: bool) -> String {
    let (i, input) = num(line);
    let mut out = String::new();
    dec(&mut out, i.unwrap());
    let h = if wrong { "bad" } else { input };
    [out.as_str(), " 10 h", h, " r", input, "\n"].concat()
}

/// Carries out `t`'s acts: messages to `other` (each side calls the other link 1), workers
/// started and ready at once, lines fed kept for [`work`], posts to a model's server left for
/// [`serve`] (and what it says of itself, unasked here).
fn acts(t: &mut Tab, other: &mut Vec<Msg>) {
    let mut posts = Vec::new();
    while !t.pool.out.is_empty() {
        for a in std::mem::take(&mut t.pool.out) {
            match a {
                Act::Send(1, m) => other.push(m),
                Act::Send(..) => {}
                Act::Spawn(name, n) => {
                    for _ in 0..n {
                        t.pid += 1;
                        t.runs.push((t.pid, name.clone()));
                        t.pool.spawned(Some(t.pid));
                        t.pool.output(t.pid, b"re", 0);
                        t.pool.output(t.pid, b"ady\r\n", 0);
                    }
                }
                Act::Feed(pid, line) => {
                    let program = t.runs.iter().find(|r| r.0 == pid).map(|r| r.1.clone());
                    t.ran.push((program.unwrap_or_default(), line.clone()));
                    t.fed.push((pid, line));
                }
                Act::Stop(pids) => t.fed.retain(|f| !pids.contains(&f.0)),
                Act::Unlink(_) => {}
                Act::Done { index, node, out, .. } => t.told.push((index, node, out)),
                a @ Act::Post { .. } => posts.push(a),
                Act::Get(_) | Act::Gather { .. } => {}
            }
        }
    }
    t.pool.out.extend(posts);
}

/// Every worker of `t` answers its line at `now`.
fn work(t: &mut Tab, now: u64) {
    for (pid, line) in std::mem::take(&mut t.fed) {
        let wrong = t.wrong == Some(pid);
        t.pool.output(pid, answer(&line, wrong).as_bytes(), now);
    }
}

/// Messages both ways until neither tab says more.
fn talk(a: &mut Tab, b: &mut Tab, now: u64) {
    let (mut to_a, mut to_b) = (Vec::new(), Vec::new());
    loop {
        acts(a, &mut to_b);
        acts(b, &mut to_a);
        if to_a.is_empty() && to_b.is_empty() {
            break;
        }
        to_b.drain(..).for_each(|m| b.pool.heard(1, m, now));
        to_a.drain(..).for_each(|m| a.pool.heard(1, m, now));
    }
}

fn lines(n: u32) -> Vec<String> {
    (0..n).map(|i| ["c", &i.to_string()].concat()).collect()
}

#[test]
fn every_message_comes_back_whole_and_nothing_malformed_does() {
    let all = [
        Msg::Hello {
            name: "Linux \u{b7} Firefox".into(),
            kind: "computer".into(),
            cores: 8,
            ram_mb: 0,
            quota_mb: 9,
            gpu: false,
            model: "qwen2.5-3b-instruct".into(),
            tok: 95,
            ctx: 4096,
            cpu1: 250,
            cpun: 900,
            mem: 8192,
            tested: 1_791_500_000,
            floor: true,
        },
        Msg::Stats { workers: 8, busy: 3, chunks: 40, units: 1 << 40 },
        Msg::Ping { t: 7 },
        Msg::Pong { t: 7 },
        Msg::Probe { last: true, back: 9, fill: vec![0; 5] },
        Msg::Heard { bytes: 1, ms: 2 },
        Msg::Job { job: 3, name: "fractal".into() },
        Msg::Want { job: 3, n: 12 },
        Msg::Give { job: 3, chunks: vec![(0, "a".into()), (5, String::new())] },
        Msg::Done { job: 3, index: 5, out: "10 ab r".into() },
        Msg::End { job: 3, used: 9 },
        Msg::Ask { ask: 2, text: "Why is the sky blue?".into() },
        Msg::Words { ask: 2, text: "Rayleigh".into() },
        Msg::Answered { ask: 2, tok: 95, why: String::new() },
        Msg::Bond { nonce: "ab".repeat(32) },
        Msg::Unbond,
    ];
    for m in &all {
        let b = m.encode();
        assert_eq!(Msg::decode(&b).as_ref(), Some(m));
        assert_eq!(Msg::decode(&[&b[..], &[0]].concat()), None, "trailing");
        // A Hello without its last byte is one from before `floor` was said: none.
        let short = Msg::decode(&b[..b.len() - 1]);
        match m {
            Msg::Hello { .. } => assert!(matches!(short, Some(Msg::Hello { floor: false, .. }))),
            _ => assert_eq!(short, None, "cut short"),
        }
    }
    // An unknown kind, a count past the bytes, a message over the cap.
    assert_eq!(Msg::decode(&[99]), None);
    let mut give = Msg::Give { job: 1, chunks: vec![] }.encode();
    give[5] = 200;
    assert_eq!(Msg::decode(&give), None);
    assert_eq!(
        Msg::decode(&Msg::Probe { last: false, back: 0, fill: vec![0; MAX] }.encode()),
        None
    );
}

#[test]
fn a_job_alone_runs_on_every_core_and_answers_each_chunk_once() {
    let mut a = tab("A", 3);
    a.pool.start(7, "fractal", lines(7), 0);
    talk(&mut a, &mut tab("-", 1), 0);
    // Three workers, each fed its chunk once it said it was ready.
    assert_eq!((a.pool.workers.len(), a.fed.len()), (3, 3));
    assert!(a.fed.iter().map(|f| f.1.as_str()).eq(["0 c0", "1 c1", "2 c2"]));
    for now in 1..4 {
        work(&mut a, now);
        talk(&mut a, &mut tab("-", 1), now);
    }
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!((j.done, j.ended, a.pool.chunks, a.pool.units), (7, Some(3), 7, 70));
    assert!(a.told.iter().all(|t| t.1 == 0) && a.told.len() == 7);
    assert_eq!(a.told[0].2, "10 hc0 rc0");
    // A stray line is no answer; idle workers end after a while.
    a.pool.output(101, b"hello\n", 4);
    a.pool.tick(40_000);
    assert!(matches!(a.pool.out.last(), Some(Act::Stop(p)) if p.len() == 3));
}

#[test]
fn two_tabs_share_a_job_steal_its_tail_and_check_each_others_answers() {
    let (mut a, mut b) = (tab("A", 2), tab("B", 2));
    a.pool.linked(1, false, 0);
    b.pool.linked(1, true, 0);
    talk(&mut a, &mut b, 0);
    assert_eq!(a.pool.peers[0].info.name, "B");
    let n = 2 * CHECK + 4;
    a.pool.start(7, "fractal", lines(n), 0);
    talk(&mut a, &mut b, 0);
    // B asked for its idle workers' worth and half as many again, and works on two of them.
    assert_eq!((b.fed.len(), a.fed.len()), (2, 2));
    let snap = a.pool.snap(0, "", "");
    assert_eq!(snap.job.as_ref().map(|j| (j.total, j.queued)), Some((n, n - 2 - 3)));
    // B's workers answer; A's sit on theirs. B keeps asking and takes the rest.
    for now in 1..20 {
        work(&mut b, now);
        talk(&mut a, &mut b, now);
    }
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!(j.done, n - 2, "A's two are still out");
    // A answers: its two, then its idle workers replay B's every CHECK-th chunk (8 and 16).
    work(&mut a, 30);
    talk(&mut a, &mut b, 30);
    work(&mut a, 31);
    talk(&mut a, &mut b, 31);
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!((j.done, j.checked, j.mismatched), (n, 2, 0));
    let snap = a.pool.snap(32, "", "");
    assert_eq!(snap.job.unwrap().per, [2, n - 2]);
    assert!(a.told.iter().filter(|t| t.1 == 1).count() == (n - 2) as usize);
    // B heard the end: it helps no more, and keeps a record of what it answered.
    let record = b.pool.snap(32, "", "").job.unwrap();
    assert_eq!((record.mine, record.done, record.used, record.queued), (false, n - 2, n - 2, 0));
    assert!(0 < record.busy && record.busy < record.ms, "busy to its last answer, not the end");
    b.pool.tick(33);
    assert!(!b.pool.out.iter().any(|a| matches!(a, Act::Send(_, Msg::Want { .. }))));
    b.pool.out.clear();

    // A new job: B's worker 0 answers wrong. A's workers steal B's tail once the queue is
    // empty; B answers first, so A's answers, second, check B's: one differs.
    a.pool.start(8, "fractal", lines(4), 40);
    b.wrong = Some(b.pool.workers[0].pid);
    talk(&mut a, &mut b, 40);
    work(&mut a, 41);
    talk(&mut a, &mut b, 41);
    let j = a.pool.job.as_ref().unwrap();
    assert!(j.steals > 0 && j.done == 2, "{j:?}");
    work(&mut b, 42);
    talk(&mut a, &mut b, 42);
    work(&mut a, 43);
    talk(&mut a, &mut b, 43);
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!((j.done, j.mismatched), (4, 1));
}

#[test]
fn a_give_of_long_chunks_stays_under_the_message_cap() {
    let mut a = tab("A", 1);
    a.pool.linked(1, false, 0);
    // Half a message, then nearly a whole one: they go in two Gives, not one too long to decode.
    let sizes = [32_000, 63_000, 20_000, 20_000, 20_000, 1];
    a.pool.start(7, "iq", sizes.iter().map(|&n| "t".repeat(n)).collect(), 0);
    let job = a.pool.job.as_ref().unwrap().id;
    let mut per = Vec::new();
    for now in 1..6 {
        a.pool.out.clear();
        a.pool.heard(1, Msg::Want { job, n: 8 }, now);
        let Some(Act::Send(1, give)) = a.pool.out.pop() else { panic!("no Give") };
        let bytes = give.encode();
        assert!(bytes.len() <= MAX && Msg::decode(&bytes).as_ref() == Some(&give));
        let Msg::Give { chunks, .. } = give else { panic!("{give:?}") };
        per.push(chunks.len());
    }
    assert_eq!(per, [1, 1, 4, 0, 0]);
}

#[test]
fn a_gone_link_or_worker_gives_its_chunks_back_and_a_new_link_hears_the_job() {
    let (mut a, mut b) = (tab("A", 1), tab("B", 4));
    a.pool.linked(1, false, 0);
    b.pool.linked(1, false, 0);
    a.pool.start(7, "fractal", lines(10), 0);
    talk(&mut a, &mut b, 0);
    let out = a.pool.snap(0, "", "").job.unwrap().queued;
    assert_eq!(out, 10 - 1 - 6);
    a.pool.unlinked(1, 1);
    let j = a.pool.snap(1, "", "").job.unwrap();
    assert_eq!((j.queued, j.requeued), (9, 6));
    // A worker gone: its chunk too, to the queue's front.
    let pid = a.pool.workers[0].pid;
    a.pool.ended(pid, 2);
    let j = a.pool.snap(2, "", "").job.unwrap();
    assert_eq!((j.queued, j.requeued), (10, 7));
    // A link silent too long is closed and dropped.
    a.pool.linked(9, false, 2);
    a.pool.tick(2 + crate::pool::SILENT);
    assert!(a.pool.out.contains(&Act::Unlink(9)) && a.pool.peers.iter().all(|p| p.link != 9));
    a.pool.out.clear();
    // A link made now hears the job and helps.
    let mut c = tab("C", 1);
    a.pool.linked(1, false, 3);
    c.pool.linked(1, false, 3);
    talk(&mut a, &mut c, 3);
    assert_eq!(c.fed.len(), 1);
}

#[test]
fn a_chunk_answered_while_it_waits_again_is_given_out_to_no_one_and_counted_once() {
    let (mut a, mut to_b) = (tab("A", 2), Vec::new());
    a.pool.linked(1, false, 0);
    a.pool.start(7, "fractal", lines(5), 0);
    acts(&mut a, &mut to_b);
    let job = a.pool.job.as_ref().unwrap().id;
    // Its two workers hold chunks 0 and 1; the linked tab leases 2, 3 and 4.
    a.pool.heard(1, Msg::Want { job, n: 3 }, 1);
    acts(&mut a, &mut to_b);
    let (first, second) = (a.fed[0].clone(), a.fed[1].clone());
    // The second worker answers chunk 1, takes chunk 2 back from the linked tab and ends: chunk
    // 2 waits again, at the queue's front. The linked tab answers it all the same.
    a.pool.output(second.0, answer(&second.1, false).as_bytes(), 2);
    acts(&mut a, &mut to_b);
    assert_eq!(a.fed.last(), Some(&(second.0, "2 c2".to_string())));
    a.pool.ended(second.0, 3);
    assert_eq!(a.pool.snap(3, "", "").job.map(|j| (j.done, j.queued, j.requeued)), Some((1, 1, 1)));
    a.pool.heard(1, Msg::Done { job, index: 2, out: "10 hc2 rc2".into() }, 4);
    assert_eq!(a.pool.snap(4, "", "").job.map(|j| (j.done, j.queued)), Some((2, 0)));
    // Answered, it waits no more. The linked tab, asking for more, is given none of it ...
    a.pool.out.clear();
    a.pool.heard(1, Msg::Want { job, n: 1 }, 5);
    assert_eq!(a.pool.out, [Act::Send(1, Msg::Give { job, chunks: vec![] })]);
    // ... and this tab's worker, idle again, takes back the chunk out longest elsewhere.
    a.pool.output(first.0, answer(&first.1, false).as_bytes(), 6);
    acts(&mut a, &mut to_b);
    assert_eq!(a.fed.last(), Some(&(first.0, "3 c3".to_string())));
    // A second answer to it is a check and no more: the job ends when every chunk is answered,
    // not one early with chunk 4 never heard of again.
    a.pool.heard(1, Msg::Done { job, index: 2, out: "10 hc2 rc2".into() }, 7);
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!((j.done, j.checked, j.mismatched, j.ended), (3, 1, 0, None));
    work(&mut a, 8);
    a.pool.heard(1, Msg::Done { job, index: 4, out: "10 hc4 rc4".into() }, 9);
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!((j.done, j.ended), (5, Some(9)));
}

#[test]
fn a_tabs_workers_take_no_chunk_of_a_job_of_another_program_than_they_run() {
    // A helps a linked tab's IQ suite: its one worker has a line of it, and one more is leased.
    let (mut a, mut to_b) = (tab("A", 1), Vec::new());
    a.pool.linked(1, false, 0);
    a.pool.heard(1, Msg::Job { job: 1, name: "iq".into() }, 0);
    acts(&mut a, &mut to_b);
    a.pool.heard(1, Msg::Give { job: 1, chunks: vec![(0, "t0".into()), (1, "t1".into())] }, 1);
    acts(&mut a, &mut to_b);
    assert_eq!(a.ran, [("iq".to_string(), "0 t0".to_string())]);
    // Its person opens Fractal: a job of this tab's own, of another program. The workers are
    // that job's now. The suite's line that waited is fed to none of them (a fractal worker
    // answers what is no tile `0 - `, and that went to the suite's tab as the line's answer),
    // and no more of the suite is asked for: this tab helps it no longer.
    to_b.clear();
    a.pool.start(7, "fractal", lines(2), 2);
    for now in 3..6 {
        acts(&mut a, &mut to_b);
        work(&mut a, now);
    }
    a.pool.tick(2000);
    acts(&mut a, &mut to_b);
    let of = |program: &str| -> Vec<&str> {
        a.ran.iter().filter(|r| r.0 == program).map(|r| r.1.as_str()).collect()
    };
    assert_eq!((of("iq"), of("fractal")), (vec!["0 t0"], vec!["0 c0", "1 c1"]));
    assert!(!to_b.iter().any(|m| matches!(m, Msg::Done { .. } | Msg::Want { .. })), "{to_b:?}");
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!((j.done, j.ended, a.pool.program.as_str()), (2, Some(4), "fractal"));
    assert!(!a.pool.busy(), "its own job done, and no other helped");
}

#[test]
fn a_linked_tabs_job_of_another_program_waits_until_this_tabs_own_is_done() {
    let (mut a, mut to_b) = (tab("A", 2), Vec::new());
    a.pool.linked(1, false, 0);
    a.pool.start(7, "iq", lines(2), 0);
    acts(&mut a, &mut to_b);
    let (first, second) = (a.fed[0].clone(), a.fed[1].clone());
    assert_eq!((first.1.as_str(), second.1.as_str()), ("0 c0", "1 c1"));
    // A linked tab opens Fractal while this tab's workers are at its own job's lines. They stay
    // (stopped, their lines were out for good: the job never ended, and the device was busy
    // with it for ever), nothing is asked of the other tab yet, a tile it sends unasked waits
    // too, and the Pool page still shows this tab's own job.
    to_b.clear();
    a.pool.heard(1, Msg::Job { job: 1, name: "fractal".into() }, 0);
    a.pool.heard(1, Msg::Give { job: 1, chunks: vec![(5, "tile".into())] }, 0);
    assert!(a.pool.out.is_empty(), "{:?}", a.pool.out);
    let pids: Vec<u32> = a.pool.workers.iter().map(|w| w.pid).collect();
    assert_eq!((a.pool.program.as_str(), pids), ("iq", vec![first.0, second.0]));
    let shown = a.pool.snap(1, "", "").job.map(|j| (j.name, j.mine, j.total));
    assert_eq!(shown, Some(("iq".into(), true, 2)));
    // A worker of the suite's goes idle with the suite's queue empty: the tile is not its to
    // take (its answer to what is no line of the suite would go back as the tile's).
    a.fed.retain(|f| f.0 != second.0);
    a.pool.output(second.0, answer(&second.1, false).as_bytes(), 2);
    acts(&mut a, &mut to_b);
    assert!(a.fed.len() == 1 && a.ran.len() == 2 && to_b.is_empty(), "{:?} {to_b:?}", a.ran);
    // Its own job done, every line answered by a worker of the suite's, the workers turn to
    // the job that waited: the old end, new ones start, take the tile and ask for more.
    work(&mut a, 3);
    acts(&mut a, &mut to_b);
    let j = a.pool.job.as_ref().unwrap();
    assert_eq!((j.done, j.requeued, j.ended), (2, 0, Some(3)));
    assert_eq!((a.pool.program.as_str(), a.pool.workers.len()), ("fractal", 2));
    assert!(a.pool.workers.iter().all(|w| w.pid != first.0 && w.pid != second.0));
    assert!(to_b.iter().any(|m| matches!(m, Msg::Want { job: 1, .. })), "{to_b:?}");
    work(&mut a, 4);
    acts(&mut a, &mut to_b);
    let ran: Vec<(&str, &str)> = a.ran.iter().map(|r| (r.0.as_str(), r.1.as_str())).collect();
    assert_eq!(ran, [("iq", "0 c0"), ("iq", "1 c1"), ("fractal", "5 tile")]);
    assert!(to_b.contains(&Msg::Done { job: 1, index: 5, out: "10 htile rtile".into() }));
    let shown = a.pool.snap(5, "", "").job.map(|j| (j.name, j.mine, j.done));
    assert_eq!(shown, Some(("fractal".into(), false, 1)));
}

#[test]
fn a_chunk_is_answered_to_the_device_that_gave_it_and_to_no_other() {
    // C helps A's job 1: its one worker is at A's tile 5. Every device numbers its jobs from
    // 1, so B's first job is job 1 too, and of the same program: C helps B from now, and its
    // worker, which no one stopped, finishes A's tile.
    let (mut c, mut to_a) = (tab("C", 1), Vec::new());
    c.pool.linked(1, false, 0);
    c.pool.linked(2, false, 0);
    c.pool.heard(1, Msg::Job { job: 1, name: "fractal".into() }, 0);
    acts(&mut c, &mut to_a);
    c.pool.heard(1, Msg::Give { job: 1, chunks: vec![(5, "a5".into())] }, 0);
    acts(&mut c, &mut to_a);
    assert_eq!(c.fed, [(101, "5 a5".to_string())]);
    c.pool.heard(2, Msg::Job { job: 1, name: "fractal".into() }, 2);
    c.pool.out.clear();
    // Its answer is A's tile: it went to B as B's tile 5, drawn from A's view and counted as
    // clean. It goes to no one now (A takes the tile back as it does any left out).
    c.pool.output(101, b"5 10 ha5 ra5\n", 3);
    let done = |a: &Act| matches!(a, Act::Send(_, Msg::Done { .. }));
    assert!(!c.pool.out.iter().any(done), "{:?}", c.pool.out);
    // Nor does a worker that ends at A's tile leave it among the tiles B gave: of B's two,
    // the one it held goes back, and A's is not fed again as B's.
    let (mut c, mut to_a) = (tab("C", 2), Vec::new());
    c.pool.linked(1, false, 0);
    c.pool.linked(2, false, 0);
    c.pool.heard(1, Msg::Job { job: 1, name: "fractal".into() }, 0);
    acts(&mut c, &mut to_a);
    c.pool.heard(1, Msg::Give { job: 1, chunks: vec![(5, "a5".into())] }, 0);
    acts(&mut c, &mut to_a);
    c.pool.heard(2, Msg::Job { job: 1, name: "fractal".into() }, 2);
    c.pool.heard(2, Msg::Give { job: 1, chunks: vec![(7, "b7".into())] }, 2);
    acts(&mut c, &mut to_a);
    assert_eq!(c.fed, [(101, "5 a5".to_string()), (102, "7 b7".to_string())]);
    let _ = (c.pool.ended(101, 3), c.pool.ended(102, 3));
    let leased = c.pool.snap(3, "", "").job.map(|j| (j.mine, j.queued));
    assert_eq!(leased, Some((false, 1)), "B's tile waits again, A's does not wait as B's");
}

#[test]
fn measuring_a_link_times_a_run_each_way_and_pings_time_the_round_trip() {
    let (mut a, mut b) = (tab("A", 1), tab("B", 1));
    a.pool.linked(1, false, 0);
    b.pool.linked(1, false, 0);
    talk(&mut a, &mut b, 0);
    a.pool.measure();
    let runs = PROBE_BYTES / PROBE;
    let (mut to_a, mut to_b) = (Vec::new(), Vec::new());
    acts(&mut a, &mut to_b);
    assert_eq!(to_b.iter().filter(|m| matches!(m, Msg::Probe { .. })).count(), runs as usize);
    // B hears the run over 100 ms: 63 messages after the first.
    let n = to_b.len();
    for (k, m) in to_b.drain(..).enumerate() {
        b.pool.heard(1, m, 1000 + (k as u64 * 100 / (n as u64 - 1)));
    }
    acts(&mut b, &mut to_a);
    let want = u64::from(PROBE_BYTES - PROBE) * 1000 / 100;
    assert_eq!(u64::from(b.pool.peers[0].down), want);
    // A hears what B measured, then B's run back, over 50 ms.
    let n = to_a.len();
    for (k, m) in to_a.drain(..).enumerate() {
        a.pool.heard(1, m, 2000 + (k as u64 * 50 / (n as u64 - 2).max(1)));
    }
    assert_eq!(u64::from(a.pool.peers[0].up), want);
    assert!(a.pool.peers[0].down > 0);
    // A ping is answered as it came; its round trip is the clock's difference.
    a.pool.tick(5000);
    acts(&mut a, &mut to_b);
    to_b.drain(..).for_each(|m| b.pool.heard(1, m, 5010));
    acts(&mut b, &mut to_a);
    to_a.drain(..).for_each(|m| a.pool.heard(1, m, 5023));
    assert_eq!(a.pool.peers[0].rtt, 23);
    assert_eq!(b.pool.peers[0].stats.0, 0, "A has no workers yet");
}

#[test]
fn a_description_gives_its_fingerprint() {
    let sdp = "v=0\r\na=group:BUNDLE 0\r\na=fingerprint:sha-256 AB:CD:EF\r\na=setup:actpass\r\n";
    assert_eq!(fingerprint(sdp), "sha-256 AB:CD:EF");
    assert_eq!(fingerprint("v=0\r\n"), "");
    // Said twice it is still one key; two that differ are no key at all.
    let twice = "v=0\r\na=fingerprint:sha-256 AB\r\nm=x\r\na=fingerprint:sha-256 AB\r\n";
    let two = "v=0\r\na=fingerprint:sha-256 AB\r\nm=x\r\na=fingerprint:sha-256 CD\r\n";
    assert_eq!((fingerprint(twice).as_str(), fingerprint(two).as_str()), ("sha-256 AB", ""));
}

/// Frames as the desktop sends them, at `now`.
fn frame(op: u8, a: u32, b: u32, now: u32, data: &str) -> uiwire::relay::Frame {
    uiwire::relay::Frame { op, a, b, now, data: data.as_bytes().to_vec() }
}

/// What the hub asked of the desktop since the last call, as (op, a, data).
fn asked(h: &mut crate::Hub) -> Vec<(u8, u32, String)> {
    let (mut out, bytes) = (Vec::new(), std::mem::take(&mut h.out));
    let mut b = &bytes[..];
    while let Some((f, n)) = uiwire::relay::Frame::take(b) {
        out.push((f.op, f.a, String::from_utf8_lossy(&f.data).into_owned()));
        b = &b[n..];
    }
    out
}

#[test]
fn pairing_shows_a_code_polls_for_the_answer_and_pins_the_device_once_linked() {
    use uiwire::relay::{to_desk as d, to_pool as p};
    let agent = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/141.0";
    let mut h = crate::Hub::default();
    h.frame(frame(p::INFO, 0, 0, 0, &["16 8192 1 0 \n", agent, "\nsha-256 OLD"].concat()));
    assert_eq!(
        (h.pool.me.name.as_str(), h.pool.me.cores, h.pool.me.gpu),
        ("Windows \u{b7} Chrome", 16, true)
    );
    // Show a code: an offer is made; once described it is posted; the code comes back.
    h.frame(frame(p::ASK, 9, 1, 10, ""));
    h.pump();
    let made = asked(&mut h);
    assert_eq!(made[0], (d::LINK, 1, String::new()));
    // This tab's own key, heard in its description, is kept; then the offer is posted.
    h.frame(frame(p::SIGNAL, 1, 0, 20, "v=0\r\na=fingerprint:sha-256 MINE\r\n"));
    let posted = asked(&mut h);
    assert_eq!(posted[0], (d::PINS, 0, "sha-256 OLD\nkey sha-256 MINE".into()));
    assert_eq!(posted[1].0, d::POST);
    h.frame(frame(p::HTTP, 1, 200, 30, "K7000"));
    h.pump();
    let said = asked(&mut h);
    assert_eq!(h.note, "Enter this code on the other device");
    let wake = said.iter().find(|s| s.0 == d::WAKE).map(|s| s.1);
    assert_eq!(wake, Some(crate::hub::POLL as u32));
    // Polled: no answer yet (204), then the answer, which is accepted.
    h.frame(frame(p::TICK, 0, 0, 30 + crate::hub::POLL as u32, ""));
    h.pump();
    let polls = asked(&mut h);
    assert!(polls.iter().any(|s| s.0 == d::POST && s.2 == "/api/signal\npoll\nK7000"), "{polls:?}");
    h.frame(frame(p::HTTP, 2, 204, 1600, ""));
    h.frame(frame(p::HTTP, 3, 200, 1700, "v=0\r\na=fingerprint:sha-256 NEW\r\n"));
    // Post 3 was never asked for: dropped. The poll is asked again, and answered.
    h.frame(frame(p::TICK, 0, 0, 3100, ""));
    h.pump();
    let again = asked(&mut h);
    let post = again.iter().find(|s| s.0 == d::POST).map(|s| s.1).unwrap();
    h.frame(frame(p::HTTP, post, 200, 3200, "v=0\r\na=fingerprint:sha-256 NEW\r\n"));
    assert_eq!(asked(&mut h)[0], (d::ACCEPT, 1, "v=0\r\na=fingerprint:sha-256 NEW\r\n".into()));
    // Linked: the new key pinned with the old, the device in the pool, pairing done.
    h.frame(frame(p::LINKED, 1, 0, 3300, ""));
    let pins = asked(&mut h);
    let kept = "sha-256 OLD\nsha-256 NEW\nkey sha-256 MINE";
    assert!(pins.iter().any(|s| s.0 == d::PINS && s.2 == kept), "{pins:?}");
    assert!(h.note.is_empty() && h.pool.peers.len() == 1 && !h.pool.peers[0].known);
}

#[test]
fn a_job_asked_for_starts_workers_and_tells_its_window_each_answer() {
    use uiwire::relay::{to_desk as d, to_pool as p};
    let mut h = crate::Hub::default();
    h.frame(frame(p::INFO, 0, 0, 0, "2 0 0 0\nagent\n"));
    // A job of three chunks from process 9; and one whose program is no word, dropped.
    h.frame(frame(p::ASK, 9, 3, 1, "fractal\na\nb\nc"));
    h.frame(frame(p::ASK, 8, 3, 1, "../x\na"));
    h.pump();
    let spawn = asked(&mut h);
    assert!(spawn.iter().any(|s| *s == (d::SPAWN, 2, "fractal".into())), "{spawn:?}");
    for pid in [20, 21] {
        h.frame(frame(p::SPAWNED, pid, 0, 2, ""));
        h.frame(frame(p::OUT, pid, 0, 2, "ready\r\n"));
    }
    h.pump();
    let fed = asked(&mut h);
    assert!(
        fed.contains(&(d::FEED, 20, "0 a\n".into()))
            && fed.contains(&(d::FEED, 21, "1 b\n".into()))
    );
    h.frame(frame(p::OUT, 20, 0, 3, "0 5 h r\n"));
    h.pump();
    let told = asked(&mut h);
    let done = uiwire::Event::Done { index: 0, node: 0, out: "5 h r".into() }.encode();
    assert!(told.iter().any(|s| s.0 == d::TELL && s.1 == 9 && s.2.as_bytes() == done), "{told:?}");
    assert!(told.contains(&(d::FEED, 20, "2 c\n".into())));
}

/// A stream as llama-server wrote one (its ids cut): a role, then words, then the end with its
/// timings, then `[DONE]`.
const STREAM: &str = concat!(
    "data: {\"choices\":[{\"finish_reason\":null,\"index\":0,\"delta\":{\"role\":\"assistant\",",
    "\"content\":null}}],\"model\":\"C:\\\\models\\\\qwen2.5-coder-0.5b-instruct-q8_0.gguf\",",
    "\"object\":\"chat.completion.chunk\"}\n\n",
    "data: {\"choices\":[{\"finish_reason\":null,\"index\":0,\"delta\":{\"content\":\"Hello\"}}]}\n\n",
    "data: {\"choices\":[{\"finish_reason\":null,\"index\":0,\"delta\":{\"content\":\"! How\"}}]}\n\n",
    "data: {\"choices\":[{\"finish_reason\":\"length\",\"index\":0,\"delta\":{}}],",
    "\"timings\":{\"prompt_n\":6,\"predicted_n\":6,\"predicted_per_second\":56.130372144367314}}\n\n",
    "data: [DONE]\n\n",
);

#[test]
fn a_servers_stream_reads_in_pieces_of_any_size_and_only_a_local_one_is_shared() {
    use crate::model::{Reading, local, why};
    for size in [1, 7, 64, STREAM.len()] {
        let (mut r, mut said) = (Reading::default(), String::new());
        STREAM.as_bytes().chunks(size).for_each(|c| said.push_str(&r.feed(c)));
        said.push_str(&r.end());
        assert_eq!((said.as_str(), r.text.as_str()), ("Hello! How", "Hello! How"), "{size}");
        assert_eq!((r.model.as_str(), r.tok), ("qwen2.5-coder-0.5b-instruct-q8_0", 561));
        assert_eq!(why(200, &r), "");
    }
    // An error's body, not a stream; no answer at all; another status.
    let mut r = Reading::default();
    r.feed(b"{\"error\":{\"code\":400,\"message\":\"the request exceeds the context\"}}");
    r.end();
    assert_eq!(why(400, &r), "the request exceeds the context");
    assert!(why(0, &Reading::default()).contains("CORS"));
    assert_eq!(why(503, &Reading::default()), "HTTP 503");
    let near = [
        "http://localhost:8080",
        "http://127.0.0.1:8081/",
        "https://localhost",
        "http://[::1]:8080",
    ];
    near.iter().for_each(|u| assert!(local(u), "{u}"));
    let far = [
        "http://localhost.evil.example",
        "http://192.168.1.2:8080",
        "file:///x",
        "http://localhost:80 x",
    ];
    far.iter().chain(&["localhost:8080"]).for_each(|u| assert!(!local(u), "{u}"));
}

/// Carries out a tab's post to its model's server: its body, then how it ended.
fn serve(t: &mut Tab, stream: &str, status: u32) {
    let post = t.pool.out.iter().position(|a| matches!(a, Act::Post { .. }));
    let Some(Act::Post { url, body }) = post.map(|i| t.pool.out.remove(i)) else {
        panic!("no post")
    };
    assert!(url.ends_with("/v1/chat/completions") && body.contains("\"stream\":true"), "{body}");
    t.pool.part(stream.as_bytes());
    t.pool.posted(status);
}

#[test]
fn a_tab_shares_its_model_once_checked_and_a_linked_tab_asks_it_and_hears_it_write() {
    let (mut a, mut b) = (tab("A", 2), tab("B", 2));
    a.pool.linked(1, false, 0);
    b.pool.linked(1, true, 0);
    // B shares its server: checked first, then said in its Hello.
    b.pool.serve("http://localhost:8080/");
    let asks = "Reaching http://localhost:8080. If your browser asks, let this page";
    assert_eq!(b.pool.shared.note, asks);
    serve(&mut b, STREAM, 200);
    assert!(b.pool.shared.note.is_empty() && b.pool.me.tok == 561);
    talk(&mut a, &mut b, 1);
    let model = a.pool.peers[0].info.model.clone();
    assert_eq!(model, "qwen2.5-coder-0.5b-instruct-q8_0");
    let snap = a.pool.snap(1, "", "");
    assert_eq!((snap.devices[1].model.as_str(), snap.devices[1].tok), (model.as_str(), 561));
    // A asks the pool's model: B's writes, a piece at a time, back to A.
    a.pool.question("Say hi.");
    talk(&mut a, &mut b, 2);
    let (head, tail) = STREAM.split_at(STREAM.find("! How").unwrap());
    let post = b.pool.out.iter().position(|x| matches!(x, Act::Post { .. })).unwrap();
    b.pool.out.remove(post);
    b.pool.part(head.as_bytes());
    talk(&mut a, &mut b, 3);
    let answer = &a.pool.asking.as_ref().unwrap().answer;
    assert_eq!((answer.text.as_str(), answer.by.as_str(), answer.done), ("Hello", "B", false));
    assert!(a.pool.answering());
    // Another tab's question while B writes: refused, and said so.
    b.pool.write(2, 1, "Me too?");
    let busy = |a: Option<&Act>| matches!(a, Some(Act::Send(2, Msg::Answered { why, .. })) if why.contains("busy"));
    assert!(busy(b.pool.out.last()));
    b.pool.out.pop();
    b.pool.part(tail.as_bytes());
    b.pool.posted(200);
    talk(&mut a, &mut b, 4);
    let answer = a.pool.asking.as_ref().unwrap().answer.clone();
    let got = (answer.text.as_str(), answer.done, answer.tok, answer.why.as_str());
    assert_eq!(got, ("Hello! How", true, 561, ""));
    assert_eq!(a.pool.snap(4, "", "").answer, Some(answer));
    // Asked again, B goes before answering: the answer says so.
    a.pool.question("And again?");
    talk(&mut a, &mut b, 5);
    a.pool.unlinked(1, 6);
    let answer = &a.pool.asking.as_ref().unwrap().answer;
    assert!(answer.done && answer.why.contains("left"), "{answer:?}");
    // B finishes it unheard: an end that comes late changes nothing.
    serve(&mut b, STREAM, 200);
    a.pool.finished(1, a.pool.last_ask, 561, String::new());
    assert!(a.pool.asking.as_ref().unwrap().answer.why.contains("left"));
    // B stops sharing while it writes: the answer still comes whole; new questions are refused.
    b.pool.out.clear();
    b.pool.unlinked(1, 6);
    a.pool.linked(1, false, 6);
    b.pool.linked(1, true, 6);
    talk(&mut a, &mut b, 6);
    a.pool.question("Once more?");
    talk(&mut a, &mut b, 7);
    b.pool.serve("");
    talk(&mut a, &mut b, 8);
    assert!(a.pool.peers[0].info.model.is_empty());
    serve(&mut b, STREAM, 200);
    talk(&mut a, &mut b, 9);
    let answer = &a.pool.asking.as_ref().unwrap().answer;
    assert_eq!((answer.text.as_str(), answer.done, answer.why.as_str()), ("Hello! How", true, ""));
    b.pool.write(1, 99, "And now?");
    let refused = |x: Option<&Act>| matches!(x, Some(Act::Send(1, Msg::Answered { why, .. })) if why.contains("no model"));
    assert!(refused(b.pool.out.last()));
    b.pool.out.clear();
    // Shared anew while it writes: the new server is checked once the answer ends.
    b.pool.serve("http://localhost:8080");
    serve(&mut b, STREAM, 200);
    talk(&mut a, &mut b, 10);
    a.pool.question("Last one?");
    talk(&mut a, &mut b, 11);
    b.pool.serve("http://localhost:8081");
    let posts = |t: &Tab| t.pool.out.iter().filter(|x| matches!(x, Act::Post { .. })).count();
    assert_eq!(posts(&b), 1, "the answer's post alone");
    serve(&mut b, STREAM, 200);
    let check = b.pool.out.iter().find(|x| matches!(x, Act::Post { .. }));
    assert!(
        matches!(check, Some(Act::Post { url, .. }) if url.starts_with("http://localhost:8081"))
    );
    serve(&mut b, STREAM, 200);
    assert_eq!((b.pool.shared.url.as_str(), b.pool.me.tok), ("http://localhost:8081", 561));
    talk(&mut a, &mut b, 12);
    // B goes quiet mid-answer: A gives up after QUIET, keeping what came.
    a.pool.question("Quiet?");
    talk(&mut a, &mut b, 13);
    let post = b.pool.out.iter().position(|x| matches!(x, Act::Post { .. })).unwrap();
    b.pool.out.remove(post);
    b.pool.part(head.as_bytes());
    talk(&mut a, &mut b, 14);
    a.pool.tick(14 + crate::model::QUIET);
    let answer = &a.pool.asking.as_ref().unwrap().answer;
    let gave_up = answer.done && answer.text == "Hello" && answer.why.contains("stopped answering");
    assert!(gave_up, "{answer:?}");
    b.pool.posted(0);
    a.pool.unlinked(1, 30_000);
    // With no model in the pool, asking says so at once; a server elsewhere is never shared.
    a.pool.question("Anyone?");
    assert!(a.pool.asking.as_ref().unwrap().answer.why.contains("No device"));
    a.pool.serve("http://192.168.1.2:8080");
    assert!(a.pool.shared.note.starts_with("Only a server on this device"));
    assert!(a.pool.out.iter().all(|x| !matches!(x, Act::Post { .. })));
    // Asked while its own model is checked: asked once the check is done.
    let mut c = tab("C", 1);
    c.pool.serve("http://localhost:8080");
    c.pool.question("Early?");
    assert!(!c.pool.asking.as_ref().unwrap().answer.done);
    serve(&mut c, STREAM, 200);
    serve(&mut c, STREAM, 200);
    let answer = &c.pool.asking.as_ref().unwrap().answer;
    assert_eq!((answer.text.as_str(), answer.done, answer.by.as_str()), ("Hello! How", true, "C"));
    // A server that fails its check is not shared, and the Hello says no model.
    b.pool.serve("http://localhost:9");
    serve(&mut b, "", 0);
    let note = &b.pool.shared.note;
    assert!(note.starts_with("Could not share http://localhost:9: the server did not answer"));
    assert!(matches!(b.pool.hello(), Msg::Hello { model, .. } if model.is_empty()));
}

#[test]
fn the_model_shared_is_kept_with_the_pins_and_shared_again_when_the_pool_starts() {
    use uiwire::relay::{to_desk as d, to_pool as p};
    let mut h = crate::Hub::default();
    h.frame(frame(p::INFO, 0, 0, 0, "2 0 0 0\nagent\nsha-256 OLD"));
    h.frame(frame(p::ASK, 9, 5, 1, "http://localhost:8080"));
    h.pump();
    let said = asked(&mut h);
    let kept = (d::PINS, 0, "sha-256 OLD\nserve http://localhost:8080".into());
    assert!(said.contains(&kept), "{said:?}");
    let check = said.iter().find(|s| s.0 == d::POST).map(|s| (s.1, s.2.clone())).unwrap();
    let url = "http://localhost:8080/v1/chat/completions\n{\"messages\"";
    assert!(check.1.starts_with(url), "{check:?}");
    // Its answer comes in parts: the pool reads them as they come.
    h.frame(frame(p::PART, check.0, 0, 2, &STREAM[..40]));
    h.frame(frame(p::PART, check.0, 0, 2, &STREAM[40..]));
    h.frame(frame(p::HTTP, check.0, 200, 3, ""));
    assert_eq!(h.pool.me.model, "qwen2.5-coder-0.5b-instruct-q8_0");
    // Checked: what the server says of itself is asked for (a post with no body is a get), and
    // its context comes into the Hello.
    h.pump();
    let said = asked(&mut h);
    let props = said.iter().find(|s| s.0 == d::POST).map(|s| (s.1, s.2.clone())).unwrap();
    assert_eq!(props.1, "http://localhost:8080/props\n");
    let body = "{\"default_generation_settings\":{\"params\":{},\"n_ctx\":4096},\"total_slots\":1}";
    h.frame(frame(p::PART, props.0, 0, 4, &body[..20]));
    h.frame(frame(p::HTTP, props.0, 200, 4, &body[20..]));
    assert!(matches!(h.pool.hello(), Msg::Hello { ctx: 4096, .. }));
    assert_eq!(h.pool.snap(4, "", "").devices[0].ctx, 4096);
    // Another start: the pins as they were, the model shared again.
    let mut h = crate::Hub::default();
    h.frame(frame(p::INFO, 0, 0, 0, "2 0 0 0\nagent\nsha-256 OLD\nserve http://localhost:8080"));
    h.pump();
    let again = asked(&mut h);
    assert!(again.iter().any(|s| s.0 == d::POST && s.2.starts_with("http://localhost:8080/v1/")));
    assert_eq!(h.pool.shared.url, "http://localhost:8080");
    // Stopping forgets it.
    h.frame(frame(p::ASK, 9, 5, 4, ""));
    assert!(asked(&mut h).contains(&(d::PINS, 0, "sha-256 OLD".into())));
}

/// Every line fed to the test's workers since the last call, as (pid, line), and the acts.
fn fed(t: &mut Tab) -> (Vec<(u32, String)>, Vec<Act>) {
    let out = std::mem::take(&mut t.pool.out);
    let lines = out.iter().filter_map(|a| match a {
        Act::Feed(pid, l) => Some((*pid, l.clone())),
        _ => None,
    });
    (lines.collect(), out)
}

/// Worker `pid` answers `line` at `now`.
fn says(t: &mut Tab, pid: u32, line: &str, now: u64) {
    t.pool.output(pid, [line, "\n"].concat().as_bytes(), now);
}

#[test]
fn testing_this_device_times_the_cpu_keeps_it_then_takes_memory_until_a_step_slows() {
    use crate::test::{CPU_MIB, REST};
    let mut t = tab("A", 2);
    t.pool.clock = 1_791_500_000;
    t.pool.test(0);
    t.pool.test.as_mut().unwrap().memory = true;
    assert!(matches!(&t.pool.out[..], [Act::Spawn(p, 2)] if p == "gauge"));
    assert_eq!(t.pool.test.as_ref().unwrap().cap, 2048, "a computer whose browser says nothing");
    t.pool.out.clear();
    t.pool.spawned(Some(201));
    t.pool.spawned(Some(202));
    says(&mut t, 201, "ready", 1);
    says(&mut t, 202, "ready", 1);
    // Warm-up on each in turn, then one core alone.
    assert_eq!(fed(&mut t).0, [(201, "0 cpu 4".into())]);
    says(&mut t, 201, "0 4 h ok", 10);
    assert_eq!(fed(&mut t).0, [(202, "1 cpu 4".into())]);
    says(&mut t, 202, "1 4 h ok", 12);
    let (one, _) = fed(&mut t);
    assert_eq!(one, [(201, ["0 cpu ", &CPU_MIB.to_string()].concat())]);
    says(&mut t, 201, "0 16 h ok 100", 112);
    // 16 MiB in 100 ms, as the worker timed it: 160 MiB/s on one core. Then both at once, each
    // timing itself: 160 and 80 MiB/s, 240 in all.
    let (all, _) = fed(&mut t);
    assert_eq!(all.len(), 2);
    says(&mut t, 202, "1 16 h ok 100", 200);
    says(&mut t, 201, "0 16 h ok 200", 412);
    // The CPU's figures are this tab's, told and kept, before any memory is taken.
    let me = t.pool.me.measured;
    assert_eq!((me.cpu1, me.cpun, me.mem, me.tested), (160, 240, 0, 1_791_500_000));
    assert!(fed(&mut t).0.is_empty());
    assert_eq!(t.pool.due(), Some(412 + REST));
    t.pool.tick(411 + REST);
    assert!(fed(&mut t).0.is_empty());
    t.pool.tick(412 + REST);
    // Memory: steps on the first worker until it is full, then the next. The first steps' limit
    // is a second; then twice the usual step, at least 150 ms. The worker times each step.
    let mut now = 412 + REST;
    let mut take = |t: &mut Tab, answer: &str, ms: u64| {
        let (lines, _) = fed(t);
        let (pid, line) = lines.last().cloned().unwrap();
        now += ms;
        says(t, pid, &[&line[..1], " ", answer].concat(), now);
        (pid, line.get(2..).unwrap_or("").to_string())
    };
    assert_eq!(take(&mut t, "64 - ok 40", 41), (201, "ram 64 1000".into()));
    assert_eq!(take(&mut t, "128 - ok 40", 41), (201, "ram 64 1000".into()));
    assert_eq!(take(&mut t, "128 - no", 5), (201, "ram 64 1000".into()), "full: the next");
    assert_eq!(take(&mut t, "64 - ok 50", 51), (202, "ram 64 1000".into()));
    assert_eq!(take(&mut t, "128 - ok 60", 61), (202, "ram 64 1000".into()));
    // The usual step is 50 ms: the limit is 150.
    assert_eq!(take(&mut t, "192 - ok 100", 101), (202, "ram 64 150".into()));
    assert_eq!(take(&mut t, "200 - slow 151", 152), (202, "ram 64 150".into()));
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.contains("a slow step"), "{}", test.note);
    // The slow step is not counted; every worker ends, its memory freed.
    assert_eq!(test.measured.mem, 320);
    assert!(t.pool.out.iter().any(|a| matches!(a, Act::Stop(p) if p.len() == 2)));
    let me = t.pool.me.measured;
    assert_eq!((me.cpu1, me.cpun, me.mem, me.tested), (160, 240, 320, 1_791_500_000));
    let hello = t.pool.hello();
    assert!(matches!(hello, Msg::Hello { cpu1: 160, mem: 320, tested: 1_791_500_000, .. }));
    let snap = t.pool.snap(now, "", "");
    assert_eq!((snap.devices[0].cpun, snap.devices[0].mem), (240, 320));
    assert!(snap.testing.starts_with("Tested: 320 MB of memory usable"), "{}", snap.testing);
    assert_eq!(t.pool.due(), None);
}

/// A one-core test through its CPU half (160 MiB/s) and its rest, on a computer whose browser
/// says `ram_mb`: the first memory step fed, at the time returned.
fn to_memory(ram_mb: u32) -> (Tab, u64) {
    let mut t = tab("A", 1);
    t.pool.me.ram_mb = ram_mb;
    t.pool.test(0);
    t.pool.test.as_mut().unwrap().memory = true;
    t.pool.spawned(Some(201));
    says(&mut t, 201, "ready", 1);
    says(&mut t, 201, "0 4 h ok 2", 2);
    says(&mut t, 201, "0 16 h ok 100", 100);
    says(&mut t, 201, "0 16 h ok 100", 200);
    let now = 200 + crate::test::REST;
    t.pool.tick(now);
    assert!(fed(&mut t).0.last().is_some_and(|l| l.1.starts_with("0 ram 64 ")));
    (t, now)
}

#[test]
fn a_fresh_worker_refused_memory_is_the_browsers_limit_and_a_job_waits_for_no_test() {
    let (mut t, now) = to_memory(0);
    says(&mut t, 201, "0 0 - no", now + 10);
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.contains("browser's limit"), "{}", test.note);
    assert!(test.note.starts_with("Tested the CPU; memory not measured"), "{}", test.note);
    assert_eq!((t.pool.me.measured.cpu1, t.pool.me.measured.mem), (160, 0));
    // A job runs: no test until it ends.
    let mut b = tab("B", 1);
    b.pool.start(7, "fractal", lines(3), 0);
    b.pool.test(1);
    assert!(b.pool.test.as_ref().unwrap().note.starts_with("Busy with a job"));
}

#[test]
fn memory_stops_at_the_cap_and_the_pools_own_timers_end_a_step_that_hangs() {
    use crate::test::{FIRST, GRACE, MOST, SMALL, TIME, cap};
    // A quarter of what the browser says, at most 2 GB, in whole steps; when it says nothing,
    // 2 GB on a computer, 512 MB on a phone or tablet.
    assert_eq!((cap(0, true), cap(0, false)), (MOST, SMALL));
    assert_eq!(
        [cap(32_768, true), cap(4096, false), cap(1000, true), cap(100, true)],
        [2048, 1024, 192, 64]
    );
    // At the cap: a gigabyte said, 256 MB taken.
    let (mut t, mut now) = to_memory(1024);
    for held in [64, 128, 192, 256] {
        now += 31;
        says(&mut t, 201, &["0 ", &held.to_string(), " - ok 30"].concat(), now);
    }
    let test = t.pool.test.as_ref().unwrap();
    // The test's own limit stopped it: a floor, told as one.
    let note =
        "Tested: at least 256 MB of memory usable, stopped by the test's cap (it takes no more)";
    assert_eq!((test.over, test.note.as_str(), t.pool.me.measured.mem), (true, note, 256));
    assert!(t.pool.me.measured.floor && matches!(t.pool.hello(), Msg::Hello { floor: true, .. }));
    assert!(t.pool.out.iter().any(|a| matches!(a, Act::Stop(p) if p == &[201])));
    // A step that never answers: the pool's timer ends it, a second past its limit.
    let (mut t, now) = to_memory(0);
    assert_eq!(t.pool.due(), Some(now + FIRST + GRACE));
    t.pool.tick(now + FIRST + GRACE - 1);
    assert!(!t.pool.test.as_ref().unwrap().over);
    t.pool.tick(now + FIRST + GRACE);
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.contains("did not answer in time"), "{}", test.note);
    assert!(fed(&mut t).1.iter().any(|a| matches!(a, Act::Stop(p) if p == &[201])));
    says(&mut t, 201, "0 64 - ok 2400", now + 2400);
    assert_eq!((t.pool.me.measured.cpu1, t.pool.me.measured.mem), (160, 0), "late: not counted");
    // Quick steps slowly carried: the memory half ends at its time.
    let (mut t, start) = to_memory(0);
    let mut now = start;
    while !t.pool.test.as_ref().unwrap().over {
        now += 1000;
        let held = t.pool.test.as_ref().unwrap().measured.mem + 64;
        says(&mut t, 201, &["0 ", &held.to_string(), " - ok 30"].concat(), now);
    }
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.note.ends_with("stopped by the test's time"), "{}", test.note);
    assert_eq!((now - start, test.measured.mem), (TIME, 8 * 64));
}

#[test]
fn what_testing_measured_is_kept_with_the_pins_and_comes_back() {
    use uiwire::relay::{to_desk as d, to_pool as p};
    let mut h = crate::Hub::default();
    h.frame(frame(p::INFO, 0, 0, 0, "2 0 0 0\nagent\nsha-256 OLD\ntested 250 900 8192 1791500000"));
    let m = h.pool.me.measured;
    assert_eq!((m.cpu1, m.cpun, m.mem, m.tested), (250, 900, 8192, 1_791_500_000));
    assert_eq!(h.pins, ["sha-256 OLD"]);
    // A new test's figures are kept once it ends.
    h.pool.me.measured.tested = 1_791_600_000;
    h.pump();
    let kept = asked(&mut h);
    let line = "sha-256 OLD\ntested 250 900 8192 1791600000 0";
    assert!(kept.iter().any(|s| s.0 == d::PINS && s.2 == line), "{kept:?}");
}

#[test]
fn a_linked_devices_job_waits_for_a_test_under_way_and_takes_no_core_from_it() {
    let mut t = tab("A", 1);
    t.pool.linked(1, false, 0);
    t.pool.clock = 7;
    t.pool.test(0);
    t.pool.test.as_mut().unwrap().memory = false;
    t.pool.spawned(Some(201));
    says(&mut t, 201, "ready", 1);
    says(&mut t, 201, "0 4 h ok 10", 2);
    // A linked device opens Fractal while this one's core is being timed. No worker of the
    // job's starts beside the test's (they did, and took its chunks: the figures came out low,
    // were told to every link and kept as measured), and nothing is asked of that device;
    // not then, and not when the pool next looks (the hub has it look after every act).
    t.pool.out.clear();
    t.pool.heard(1, Msg::Job { job: 1, name: "fractal".into() }, 3);
    t.pool.assign(4);
    assert!(t.pool.out.is_empty() && t.pool.workers.is_empty(), "{:?}", t.pool.out);
    // The test goes to its end, its figures the device's alone.
    says(&mut t, 201, "0 16 h ok 100", 120);
    says(&mut t, 201, "0 16 h ok 100", 240);
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.starts_with("Tested the CPU"), "{}", test.note);
    assert_eq!((t.pool.me.measured.cpu1, t.pool.me.measured.cpun), (160, 160));
    // Then the workers are the job's: one starts, and asks for chunks.
    let mut to_b = Vec::new();
    t.pool.assign(241);
    acts(&mut t, &mut to_b);
    assert_eq!((t.pool.program.as_str(), t.pool.workers.len()), ("fractal", 1));
    assert!(to_b.contains(&Msg::Want { job: 1, n: 1 }), "{to_b:?}");
}

#[test]
fn with_the_memory_half_off_a_test_measures_the_cpu_and_takes_no_memory() {
    let mut t = tab("A", 1);
    t.pool.clock = 7;
    t.pool.test(0);
    t.pool.test.as_mut().unwrap().memory = false;
    t.pool.spawned(Some(201));
    says(&mut t, 201, "ready", 1);
    says(&mut t, 201, "0 4 h ok 10", 2);
    says(&mut t, 201, "0 16 h ok 100", 120);
    says(&mut t, 201, "0 16 h ok 100", 240);
    let (lines, acts) = fed(&mut t);
    assert!(lines.iter().all(|l| !l.1.contains("ram")), "{lines:?}");
    assert!(acts.iter().any(|a| matches!(a, Act::Stop(p) if p == &[201])));
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.starts_with("Tested the CPU"), "{}", test.note);
    let me = t.pool.me.measured;
    assert_eq!((me.cpu1, me.cpun, me.mem, me.tested), (160, 160, 0, 7));
}

/// A fill test on a two-core tab, its workers ready: (the tab, the time).
fn filling(prev: crate::test::Measured) -> (Tab, u64) {
    let mut t = tab("A", 2);
    (t.pool.me.measured, t.pool.clock) = (prev, 9);
    t.pool.test_memory(0);
    t.pool.spawned(Some(201));
    t.pool.spawned(Some(202));
    says(&mut t, 201, "ready", 1);
    says(&mut t, 202, "ready", 1);
    (t, 1)
}

/// One round: each step fed answered ok in 40 ms, then the touch of the oldest pages in `us`.
fn round(t: &mut Tab, now: &mut u64, us: u64) {
    let (lines, _) = fed(t);
    let steps: Vec<(u32, String)> =
        lines.into_iter().filter(|l| l.1.contains(" ram 128 ")).collect();
    assert_eq!(steps.len(), 2, "both workers step at once");
    for (pid, line) in steps {
        *now += 40;
        says(t, pid, &[&line[..1], " 128 - ok 40"].concat(), *now);
    }
    let (touch, _) = fed(t);
    assert_eq!(touch, [(201, "0 touch 64".to_string())], "the oldest memory's pages");
    *now += 1;
    says(t, 201, &["0 128 - touch ", &us.to_string()].concat(), *now);
}

#[test]
fn measuring_all_memory_fills_in_rounds_until_the_oldest_pages_slow() {
    use crate::test::Measured;
    let prev = Measured { cpu1: 200, cpun: 1600, mem: 2048, tested: 5, floor: true };
    let (mut t, mut now) = filling(prev);
    // Four clean rounds (the pages' usual 30 us), then one whose touch takes 5 ms: swapping.
    for us in [30, 25, 35, 40] {
        round(&mut t, &mut now, us);
    }
    assert_eq!(t.pool.test.as_ref().unwrap().measured.mem, 4 * 2 * 128);
    // A touch past the line, then two more of fresh pages: their middle decides. Once a spike.
    round(&mut t, &mut now, 1500);
    for us in [20, 25] {
        let (again, _) = fed(&mut t);
        assert_eq!(again, [(201, "0 touch 64".to_string())]);
        says(&mut t, 201, &["0 128 - touch ", &us.to_string()].concat(), now);
    }
    assert!(!t.pool.test.as_ref().unwrap().over, "a spike is not swapping");
    // Then for good: 5 ms, 4 ms, 6 ms.
    round(&mut t, &mut now, 5000);
    for us in [4000, 6000] {
        let (again, _) = fed(&mut t);
        assert_eq!(again, [(201, "0 touch 64".to_string())]);
        says(&mut t, 201, &["0 128 - touch ", &us.to_string()].concat(), now);
    }
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.contains("old pages slowing"), "{}", test.note);
    assert!(test.note.contains("0.030 ms usually, 6.000 ms at most"), "{}", test.note);
    // What was held before the round that showed it; the CPU's figures kept; a real figure, not
    // a floor, so it replaces the quick test's floor though it is less.
    let me = t.pool.me.measured;
    assert_eq!((me.cpu1, me.cpun, me.mem, me.floor, me.tested), (200, 1600, 1280, false, 9));
    assert!(t.pool.out.iter().any(|a| matches!(a, Act::Stop(p) if p.contains(&201))));
}

#[test]
fn a_fill_that_runs_out_of_time_is_a_floor_and_a_touch_that_never_answers_is_cut_off() {
    use crate::test::Measured;
    use crate::test::fill::FILL_TIME;
    // Rounds slow to come: at the test's time, at least what it holds.
    let (mut t, mut now) = filling(Measured::default());
    round(&mut t, &mut now, 30);
    now += FILL_TIME;
    round(&mut t, &mut now, 30);
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.contains("at least 512 MB"), "{}", test.note);
    assert_eq!((t.pool.me.measured.mem, t.pool.me.measured.floor), (512, true));
    // A touch out and no answer: the pool's timer ends it at what was held before the round.
    let (mut t, mut now) = filling(Measured::default());
    round(&mut t, &mut now, 30);
    let (lines, _) = fed(&mut t);
    for (pid, line) in lines.into_iter().filter(|l| l.1.contains(" ram ")) {
        now += 40;
        says(&mut t, pid, &[&line[..1], " 256 - ok 40"].concat(), now);
    }
    let due = t.pool.due().unwrap();
    t.pool.tick(due);
    let test = t.pool.test.as_ref().unwrap();
    assert!(test.over && test.note.contains("old pages not answering"), "{}", test.note);
    assert_eq!(t.pool.me.measured.mem, 256);
}

#[test]
fn a_quick_tests_floor_never_hides_a_full_measure() {
    use crate::test::Measured;
    let mut t = tab("A", 1);
    t.pool.me.measured = Measured { cpu1: 1, cpun: 1, mem: 10_240, tested: 5, floor: false };
    t.pool.clock = 9;
    t.pool.test(0);
    t.pool.test.as_mut().unwrap().memory = true;
    t.pool.me.ram_mb = 1024;
    t.pool.spawned(Some(201));
    says(&mut t, 201, "ready", 1);
    says(&mut t, 201, "0 4 h ok 2", 2);
    says(&mut t, 201, "0 16 h ok 100", 100);
    says(&mut t, 201, "0 16 h ok 100", 200);
    t.pool.tick(200 + crate::test::REST);
    let mut now = 200 + crate::test::REST;
    // The quick test's cap (2 GB here) reached: a floor, below the 10 GB measured before.
    while !t.pool.test.as_ref().unwrap().over {
        now += 31;
        let held = t.pool.test.as_ref().unwrap().measured.mem + 64;
        says(&mut t, 201, &["0 ", &held.to_string(), " - ok 30"].concat(), now);
    }
    let me = t.pool.me.measured;
    assert_eq!((me.cpu1, me.mem, me.floor, me.tested), (160, 10_240, false, 9));
}

#[test]
fn a_fill_waits_for_the_workers_it_started_before_saying_it_ran_out() {
    use crate::test::Measured;
    let (mut t, mut now) = filling(Measured::default());
    // Both first workers full (refused once they hold some): more were asked for at once.
    round(&mut t, &mut now, 30);
    let (lines, _) = fed(&mut t);
    for (pid, line) in lines.into_iter().filter(|l| l.1.contains(" ram ")) {
        now += 5;
        says(&mut t, pid, &[&line[..1], " 128 - no"].concat(), now);
    }
    // The round is in: its touch answered, none is free and the new ones are still starting.
    let (touch, _) = fed(&mut t);
    assert_eq!(touch, [(201, "0 touch 64".to_string())]);
    says(&mut t, 201, "0 128 - touch 30", now + 1);
    assert!(!t.pool.test.as_ref().unwrap().over, "workers still starting: wait for them");
    t.pool.spawned(Some(203));
    assert!(!t.pool.test.as_ref().unwrap().over, "a worker spawned, not ready yet: wait");
    says(&mut t, 203, "ready", now + 50);
    let (lines, _) = fed(&mut t);
    assert!(lines.iter().any(|l| l.0 == 203 && l.1.contains(" ram 128 ")), "{lines:?}");
}

#[test]
fn a_window_that_says_it_shows_the_pool_is_sent_its_snapshots_for_a_while() {
    use uiwire::relay::{to_desk as d, to_pool as p};
    let mut h = crate::Hub::default();
    h.frame(frame(p::INFO, 0, 0, 0, "2 0 0 0\nagent\n"));
    // The snapshots told to process 5 since the last call.
    let told = |h: &mut crate::Hub| {
        let (bytes, mut n) = (std::mem::take(&mut h.out), 0);
        let mut b = &bytes[..];
        while let Some((f, used)) = uiwire::relay::Frame::take(b) {
            let ev = uiwire::Event::decode(&f.data);
            let snap = matches!(ev, Some(uiwire::Event::Pool { .. }));
            n += usize::from(f.op == d::TELL && f.a == 5 && snap);
            b = &b[used..];
        }
        n
    };
    // Nobody watches: none is sent, whatever changes (here the page's quota).
    h.frame(frame(p::QUOTA, 256, 0, 500, ""));
    h.pump();
    assert_eq!(told(&mut h), 0);
    // Pool's window (process 5) says it shows (Link `open`): one at once, then each change.
    h.frame(frame(p::ASK, 5, 7, 1000, "open"));
    h.pump();
    assert_eq!(told(&mut h), 1);
    h.frame(frame(p::QUOTA, 512, 0, 3000, ""));
    h.pump();
    assert_eq!(told(&mut h), 1);
    // Said again, as its timer does while it shows, it lasts from then.
    let view = crate::hub::VIEW as u32;
    h.frame(frame(p::ASK, 5, 7, 20_000, "open"));
    h.frame(frame(p::QUOTA, 1024, 0, 20_000 + view - 1, ""));
    h.pump();
    assert_eq!(told(&mut h), 1);
    // No such word for that long (the window closed, or hidden): no more.
    h.frame(frame(p::QUOTA, 2048, 0, 20_000 + view, ""));
    h.pump();
    assert_eq!(told(&mut h), 0);
    // What else it asks of a link is no such word.
    h.frame(frame(p::ASK, 5, 7, 20_001 + view, "connect sha-256 AB"));
    h.pump();
    assert_eq!(told(&mut h), 0);
}
