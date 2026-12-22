//! Dev only: colonies of real members in simulated time, to measure what a device adds. Each
//! member has a speed; its clock is the fuel it has spent over that speed; it tells and listens
//! when a slice of work ends, and hears only what was told before its own clock.
//!
//! `colony SIZE CLOCK SEEDS FIRST ARM...`: `SIZE` circles (0: the whole ladder), at most `CLOCK`
//! million pairs of a member of speed 1, `SEEDS` runs from seed `FIRST`. An arm is
//! `<name>=<members>x<speed>[+<members>x<speed>...][,apart]` (`apart`: its members never hear
//! each other). Arms share seeds, so member `i` of one run draws the same chances in each. Runs
//! end once every rung is as good as the best known. For each arm: the runs that got there, the
//! clocks spent for one that did, how much sooner that is than the first arm (its 95% interval,
//! by resampling the seeds), the mean gap to the best known (%) at a twelfth, a quarter, half and
//! all of the clock, and how much smaller the last is than the first arm's (its interval too).
//! With `RAW` set, each run's time as well.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use circles::memory::{LADDER, Memory, Step, trillionths};
use circles::pack::Pack;
use circles::search::Rng;
use circles::{Member, Slice};

struct Arm {
    name: String,
    speeds: Vec<f64>,
    apart: bool,
}

fn arm(s: &str) -> Option<Arm> {
    let (name, rest) = s.split_once('=')?;
    let (groups, how) = rest.split_once(',').unwrap_or((rest, ""));
    let mut speeds = Vec::new();
    for g in groups.split('+') {
        let (n, v) = g.split_once('x')?;
        speeds.extend(std::iter::repeat_n(v.parse::<f64>().ok()?, n.parse().ok()?));
    }
    Some(Arm { name: name.into(), speeds, apart: how == "apart" })
}

/// A run: when every rung was done, in clocks (more than 1: never), and the mean gap over the
/// rungs at each tick of the clock.
struct Run {
    done: f64,
    gaps: Vec<f64>,
}

const TICKS: usize = 24;

fn run(ladder: &'static [Step], clock: f64, seed: u64, arm: &Arm) -> Run {
    let member = |i: usize| Member::new(ladder, seed * 1000 + i as u64);
    let mut members: Vec<(Member, f64, usize)> =
        (0..arm.speeds.len()).map(|i| (member(i), 0.0, 0)).collect();
    let (mut all, mut told) = (Memory::new(ladder), Vec::<(f64, usize, Pack)>::new());
    let mut out = Run { done: 2.0, gaps: vec![100.0; TICKS] };
    loop {
        let next = members.iter().enumerate().min_by(|a, b| a.1.1.total_cmp(&b.1.1));
        let Some((i, now)) = next.map(|(i, m)| (i, m.1)) else { return out };
        if now >= clock || out.done <= 1.0 {
            return out;
        }
        let (m, at, heard) = &mut members[i];
        // What was told before this member's own clock, as over a link.
        while !arm.apart && told.get(*heard).is_some_and(|t| t.0 <= now) {
            if told[*heard].1 != i {
                m.hear(&told[*heard].2);
            }
            *heard += 1;
        }
        let before = m.walk.fuel();
        let finds = m.work((Slice::default().fuel as f64 * arm.speeds[i]) as u64);
        *at += (m.walk.fuel() - before) as f64 / arm.speeds[i];
        let at = *at;
        for p in finds {
            all.hear("", &p);
            // In the order of their times, so each listener's place in the list holds.
            let place = told.iter().rposition(|t| t.0 <= at).map_or(0, |k| k + 1);
            told.insert(place, (at, i, p));
            members.iter_mut().filter(|m| m.2 > place).for_each(|m| m.2 = place);
        }
        let gap = |i: usize| {
            let (score, best) = (trillionths(all.rungs[i].best.score()), ladder[i].1);
            100.0 * (1.0 - score as f64 / best as f64)
        };
        let mean = (0..ladder.len()).map(gap).sum::<f64>() / ladder.len() as f64;
        let tick = (at / clock * TICKS as f64) as usize;
        out.gaps.iter_mut().skip(tick).for_each(|g| *g = g.min(mean));
        if (0..ladder.len()).all(|i| all.done(i)) {
            out.done = out.done.min(at / clock);
        }
    }
}

/// Clocks spent for each run that got there: those that never did count what they spent.
fn cost(runs: &[Run], pick: &[usize]) -> f64 {
    let spent: f64 = pick.iter().map(|&i| runs[i].done.min(1.0)).sum();
    spent / pick.iter().filter(|&&i| runs[i].done <= 1.0).count().max(1) as f64
}

/// The gaps the runs ended with, added up.
fn left(runs: &[Run], pick: &[usize]) -> f64 {
    pick.iter().map(|&i| runs[i].gaps[TICKS - 1]).sum()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize| a.get(i).and_then(|s| s.parse::<usize>().ok()).expect("a number");
    let (size, clock, seeds, first) = (num(0), num(1) as f64 * 1e6, num(2), num(3) as u64);
    let ladder: &'static [Step] = match LADDER.iter().position(|s| s.0 == size) {
        Some(i) => &LADDER[i..=i],
        None => &LADDER,
    };
    let arms: Vec<Arm> = a[4..].iter().map(|s| arm(s).expect("an arm")).collect();
    let jobs: Vec<(usize, usize)> =
        (0..seeds).flat_map(|s| (0..arms.len()).map(move |k| (k, s))).collect();
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let start = std::time::Instant::now();
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| {
                while let Some(&(k, seed)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let r = run(ladder, clock, first + seed as u64, &arms[k]);
                    done.lock().expect("no run panics").push((k, seed, r));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no run panics");
    done.sort_by_key(|d| (d.0, d.1));
    let mut by: Vec<Vec<Run>> = arms.iter().map(|_| Vec::new()).collect();
    done.into_iter().for_each(|(k, _, r)| by[k].push(r));
    let secs = start.elapsed().as_secs();
    println!(
        "{size} circles, {} M pairs a clock, {seeds} seeds from {first}, {secs} s",
        clock / 1e6
    );
    let every: Vec<usize> = (0..seeds).collect();
    for (arm, runs) in arms.iter().zip(&by) {
        let mut rng = Rng(7);
        let sooner = |pick: &[usize]| cost(&by[0], pick) / cost(runs, pick);
        let closer = |pick: &[usize]| {
            let first = left(&by[0], pick);
            100.0 * (first - left(runs, pick)) / first.max(1e-9)
        };
        let (mut ratios, mut shares) = (Vec::new(), Vec::new());
        for _ in 0..2000 {
            let pick: Vec<usize> = every.iter().map(|_| rng.below(seeds)).collect();
            ratios.push(sooner(&pick));
            shares.push(closer(&pick));
        }
        ratios.sort_by(f64::total_cmp);
        shares.sort_by(f64::total_cmp);
        let gap = |t: usize| runs.iter().map(|r| r.gaps[t]).sum::<f64>() / seeds as f64;
        println!(
            "{:12} speed {:5.2}: {:4} there, {:.4} clocks each, x{:.3} ({:.3} to {:.3}) sooner; gap {}, {:.1}% ({:.1} to {:.1}) smaller",
            arm.name,
            arm.speeds.iter().sum::<f64>(),
            runs.iter().filter(|r| r.done <= 1.0).count(),
            cost(runs, &every),
            sooner(&every),
            ratios[50],
            ratios[1949],
            [1, 5, 11, 23].map(|t| format!("{:.3}", gap(t))).join(" "),
            closer(&every),
            shares[50],
            shares[1949],
        );
        if std::env::var_os("RAW").is_some() {
            let times: Vec<String> = runs.iter().map(|r| format!("{:.4}", r.done)).collect();
            println!("RAW {} {}", arm.name, times.join(" "));
        }
    }
}
