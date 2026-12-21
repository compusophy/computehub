//! The colony's member, for development only (never shipped): one member of a true swarm
//! (DESIGN.md, "The colony"; docs/emergence.md; docs/transition.md). No member assigns work and
//! none holds the whole state. Each runs this loop on its own machine with its own model, and all
//! the members share is the medium: a git repository of marks (a task, a claim, an attempt, a note,
//! a goodbye), each a file named by its content's hash, merged by union. The physics: every mark
//! says what it cost its writer; every attempt is graded by `iq`'s checker, which anyone can
//! rerun; a task is done once an attempt passes, and closes after `--cap` attempts.
//!
//! ```text
//! colony seed   --medium DIR --suite S --tasks N [--seed K]        the maker's release
//! colony member --medium DIR --suite S --name N --model M --url U --policy P --until MS
//!               [--ms MS] [--turns T] [--cap C] [--seed K]         one member, until MS
//! colony report --medium DIR [--until MS]                          what the log shows
//! ```
//!
//! `--policy`:
//! - `greedy`: the serial baseline's: the oldest open work first.
//! - `threshold`: the response-threshold rule (DESIGN.md, rule 2). Each kind of work (a make or a
//!   repair, in one of three tier bands) is taken up with probability s²/(s²+θ²): s the most
//!   urgent item's urgency (growing while it waits and with each failed attempt, divided by the
//!   claims already on it), θ this member's own for that kind, moved only by the checker's
//!   verdicts on its own attempts, never below a floor.
//! - `free`: no rule at all. The member's own model chooses each act from the five laws and what
//!   the log shows, and may write notes the others read.
//!
//! The medium's clone is `--medium`; its `origin` (a bare repository) is wherever the members can
//! reach it. `--url` is a llama-server's chat completions.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Mutex, Once, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use coder::json::{Json, quote};
use evals::run::{Answer, At, Feed, Wire};

/// The clone's git is one thread's at a time: the loop's, or the goodbye's.
static GIT: Mutex<()> = Mutex::new(());
/// The request in flight (its curl's process id; 0: none), cut short at the deadline.
static CHILD: AtomicU32 = AtomicU32::new(0);
/// The goodbye as it stands, rewritten after every turn, and whether it was said.
static BYE: Mutex<Option<Bye>> = Mutex::new(None);
static SAID: Once = Once::new();

/// What a member says as it stops: what it did and spent, and the thresholds it ended with.
#[derive(Clone, Debug)]
struct Bye {
    dir: String,
    name: String,
    model: String,
    policy: String,
    acts: u64,
    idles: u64,
    decisions: u64,
    decided: Cost,
    thresholds: String,
}

/// Stops a process by its id.
fn kill(pid: u32) {
    let pid = pid.to_string();
    let _ = if cfg!(windows) {
        Command::new("taskkill").args(["/F", "/PID", &pid]).output()
    } else {
        Command::new("kill").args(["-9", &pid]).output()
    };
}

/// The deadline: the request in flight is cut, the goodbye written (once, whoever gets here
/// first) and the member ends. Work not done by then does not count.
fn goodbye() -> ! {
    SAID.call_once(|| {
        let pid = CHILD.swap(0, SeqCst);
        if pid != 0 {
            kill(pid);
        }
        let bye = BYE.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(b) = bye {
            let mut m = Medium::open(&b.dir, &b.name);
            let body = object(&[
                ("kind", quote("bye")),
                ("by", quote(&b.name)),
                ("model", quote(&b.model)),
                ("t", now_ms().to_string()),
                ("text", quote(&b.policy)),
                ("acts", b.acts.to_string()),
                ("idles", b.idles.to_string()),
                ("decisions", b.decisions.to_string()),
                ("decide", b.decided.json()),
                ("thresholds", b.thresholds.clone()),
            ]);
            m.put(&body, &["bye from ", &b.name].concat());
            eprintln!("{} stops: {} acts, {} idles", b.name, b.acts, b.idles);
        }
    });
    std::process::exit(0)
}

/// Milliseconds since the epoch.
fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn need(args: &[String], name: &str) -> String {
    arg(args, name).unwrap_or_else(|| {
        eprintln!("colony: {name} is needed");
        std::process::exit(2)
    })
}

fn value<T: std::str::FromStr>(args: &[String], name: &str, or: T) -> T {
    match arg(args, name) {
        None => or,
        Some(v) => v.parse().unwrap_or_else(|_| {
            eprintln!("colony: {name} {v} does not read");
            std::process::exit(2)
        }),
    }
}

/// What an act cost its member: tokens in and out, milliseconds, requests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cost {
    input: u64,
    output: u64,
    ms: u64,
    calls: u64,
}

impl Cost {
    fn add(&mut self, o: Cost) {
        self.input += o.input;
        self.output += o.output;
        self.ms += o.ms;
        self.calls += o.calls;
    }

    fn json(&self) -> String {
        format!(
            "{{\"in\":{},\"out\":{},\"ms\":{},\"calls\":{}}}",
            self.input, self.output, self.ms, self.calls
        )
    }

    fn read(j: Option<&Json>) -> Cost {
        let n = |k: &str| j.map_or(0.0, |j| number(j, k)) as u64;
        Cost { input: n("in"), output: n("out"), ms: n("ms"), calls: n("calls") }
    }
}

fn text(j: &Json, k: &str) -> String {
    j.get(k).and_then(Json::text).unwrap_or("").to_string()
}

fn number(j: &Json, k: &str) -> f64 {
    j.get(k).and_then(Json::text).and_then(|t| t.parse().ok()).unwrap_or(0.0)
}

/// One mark as the medium holds it; a member a kind of mark lacks reads as empty or 0.
#[derive(Clone, Debug, Default)]
struct Mark {
    id: String,
    kind: String,
    task: String,
    by: String,
    model: String,
    work: String,
    parent: String,
    claim: String,
    t: u64,
    ttl: u64,
    tier: u8,
    ask: String,
    stage: String,
    code: u64,
    program: String,
    text: String,
    cost: Cost,
    decide: Cost,
    raw: String,
}

impl Mark {
    fn read(id: &str, j: &Json, raw: &str) -> Mark {
        Mark {
            id: id.into(),
            kind: text(j, "kind"),
            task: text(j, "task"),
            by: text(j, "by"),
            model: text(j, "model"),
            work: text(j, "work"),
            parent: text(j, "parent"),
            claim: text(j, "claim"),
            t: number(j, "t") as u64,
            ttl: number(j, "ttl") as u64,
            tier: number(j, "tier") as u8,
            ask: text(j, "ask"),
            stage: text(j, "stage"),
            code: number(j, "code") as u64,
            program: text(j, "program"),
            text: text(j, "text"),
            cost: Cost::read(j.get("cost")),
            decide: Cost::read(j.get("decide")),
            raw: raw.into(),
        }
    }
}

/// A mark's file: its members in order, each value already JSON.
fn object(members: &[(&str, String)]) -> String {
    let mut s = String::from("{");
    for (i, (k, v)) in members.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s += &quote(k);
        s.push(':');
        s += v;
    }
    s.push('}');
    s
}

/// The medium: a clone of the colony's repository, its marks read once each.
struct Medium {
    dir: PathBuf,
    name: String,
    seen: HashSet<String>,
    marks: Vec<Mark>,
}

impl Medium {
    fn open(dir: &str, name: &str) -> Medium {
        let mut m =
            Medium { dir: dir.into(), name: name.into(), seen: HashSet::new(), marks: Vec::new() };
        m.load();
        m
    }

    /// git in the clone, as this member (an identity of its own, set for the command alone).
    fn git(&self, args: &[&str]) -> Result<String, String> {
        let mail = [&self.name, "@colony.invalid"].concat();
        let o = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .env("GIT_AUTHOR_NAME", &self.name)
            .env("GIT_AUTHOR_EMAIL", &mail)
            .env("GIT_COMMITTER_NAME", &self.name)
            .env("GIT_COMMITTER_EMAIL", &mail)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if o.status.success() {
            Ok(String::from_utf8_lossy(&o.stdout).into_owned())
        } else {
            Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
        }
    }

    /// Reads the marks not read yet.
    fn load(&mut self) {
        let Ok(rd) = std::fs::read_dir(self.dir.join("marks")) else { return };
        let mut added = false;
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".json") else { continue };
            if self.seen.contains(id) {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(e.path()) else { continue };
            let Some(j) = Json::parse(raw.trim()) else { continue };
            self.marks.push(Mark::read(id, &j, raw.trim()));
            self.seen.insert(id.to_string());
            added = true;
        }
        if added {
            self.marks.sort_by(|a, b| (a.t, &a.id).cmp(&(b.t, &b.id)));
        }
    }

    /// Takes in the others' marks.
    fn sync(&mut self) {
        let _one = GIT.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(e) = self.git(&["pull", "--rebase", "-q", "origin", "main"]) {
            eprintln!("{}: pull: {e}", self.name);
        }
        self.load();
    }

    /// Writes a mark and sends it: its id, the hash of its bytes.
    fn put(&mut self, body: &str, what: &str) -> String {
        let _one = GIT.lock().unwrap_or_else(PoisonError::into_inner);
        let id = format!("{:016x}", iq::fnv(body.as_bytes()));
        let rel = ["marks/", &id, ".json"].concat();
        let _ = std::fs::create_dir_all(self.dir.join("marks"));
        if let Err(e) = std::fs::write(self.dir.join(&rel), [body, "\n"].concat()) {
            eprintln!("{}: {rel}: {e}", self.name);
            return id;
        }
        let _ = self.git(&["add", &rel]);
        let _ = self.git(&["commit", "-q", "-m", what]);
        for i in 0..20u64 {
            match self.git(&["push", "-q", "origin", "HEAD:main"]) {
                Ok(_) => break,
                Err(e) => {
                    if i == 19 {
                        eprintln!("{}: push: {e}", self.name);
                    }
                    let _ = self.git(&["pull", "--rebase", "-q", "origin", "main"]);
                    sleep(100 * (i + 1));
                }
            }
        }
        self.load();
        id
    }
}

/// The tasks a suite holds, by id, with their checks.
fn suite(path: &str) -> HashMap<String, iq::Task> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("colony: {path}: {e}");
        std::process::exit(2)
    });
    text.lines().filter_map(|l| iq::read_task(l).ok()).map(|t| (t.id.clone(), t)).collect()
}

/// A task as the log shows it now.
#[derive(Clone, Debug, Default)]
struct TaskV {
    id: String,
    tier: u8,
    ask: String,
    solved: bool,
    attempts: Vec<usize>,
    live: Vec<usize>,
    last: u64,
    failed: u32,
}

/// The log read for acting: the tasks in the order they were posted, and the attempts some
/// attempt was made from.
struct View {
    tasks: Vec<TaskV>,
    parents: HashSet<String>,
}

fn view(marks: &[Mark], now: u64) -> View {
    let resolved: HashSet<&str> =
        marks.iter().filter(|m| m.kind == "attempt").map(|m| m.claim.as_str()).collect();
    let parents: HashSet<String> = marks
        .iter()
        .filter(|m| m.kind == "attempt" && !m.parent.is_empty())
        .map(|m| m.parent.clone())
        .collect();
    let mut tasks: Vec<TaskV> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    for m in marks.iter().filter(|m| m.kind == "task") {
        if index.contains_key(&m.task) {
            continue;
        }
        index.insert(m.task.clone(), tasks.len());
        tasks.push(TaskV {
            id: m.task.clone(),
            tier: m.tier,
            ask: m.ask.clone(),
            last: m.t,
            ..TaskV::default()
        });
    }
    for (i, m) in marks.iter().enumerate() {
        let Some(&k) = index.get(&m.task) else { continue };
        let t = &mut tasks[k];
        match m.kind.as_str() {
            "attempt" => {
                t.attempts.push(i);
                t.last = t.last.max(m.t);
                if m.stage == "pass" {
                    t.solved = true;
                } else if m.stage != "ai" {
                    t.failed += 1;
                }
            }
            "claim" if !resolved.contains(m.id.as_str()) && now < m.t + m.ttl => t.live.push(i),
            _ => {}
        }
    }
    View { tasks, parents }
}

/// A piece of work: a make for a task, or a repair of an attempt at it (indices: the view's task,
/// the log's attempt).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Work {
    Make(usize),
    Repair(usize, usize),
}

/// Whether an attempt can be repaired: it does not compile or it faults (a check's failure has no
/// fault to show), no attempt was made from it, and no live claim is on it.
fn repairs(v: &View, marks: &[Mark], cap: usize) -> Vec<Work> {
    let mut out = Vec::new();
    for (k, t) in v.tasks.iter().enumerate() {
        if t.solved || t.attempts.len() >= cap {
            continue;
        }
        for &a in &t.attempts {
            let m = &marks[a];
            let broken = m.stage == "compile" || m.stage == "smoke";
            let claimed = t.live.iter().any(|&c| marks[c].parent == m.id);
            if broken && !m.program.is_empty() && !v.parents.contains(&m.id) && !claimed {
                out.push(Work::Repair(k, a));
            }
        }
    }
    out
}

/// The serial baseline's choice: a task never tried; else a repair, the oldest first; else the
/// open task with the fewest attempts, unclaimed first.
fn greedy(v: &View, marks: &[Mark], cap: usize) -> Option<Work> {
    let open: Vec<usize> = (0..v.tasks.len())
        .filter(|&k| !v.tasks[k].solved && v.tasks[k].attempts.len() < cap)
        .collect();
    let fresh = |&&k: &&usize| v.tasks[k].attempts.is_empty() && v.tasks[k].live.is_empty();
    if let Some(&k) = open.iter().find(fresh) {
        return Some(Work::Make(k));
    }
    let oldest = |w: &Work| if let Work::Repair(_, a) = *w { marks[a].t } else { 0 };
    if let Some(w) = repairs(v, marks, cap).into_iter().min_by_key(oldest) {
        return Some(w);
    }
    let unclaimed = open.iter().filter(|&&k| v.tasks[k].live.is_empty());
    unclaimed
        .min_by_key(|&&k| (v.tasks[k].attempts.len(), k))
        .or_else(|| {
            open.iter().min_by_key(|&&k| (v.tasks[k].attempts.len() + v.tasks[k].live.len(), k))
        })
        .map(|&k| Work::Make(k))
}

/// A tier's band: 1-2, 3-4, 5-6.
fn band(tier: u8) -> u8 {
    (tier.clamp(1, 6) - 1) / 2
}

/// The response-threshold rule's numbers: where θ starts, its floor and ceiling, how far a
/// verdict moves it (a success further than a failure), and the minutes a wait takes to double an
/// item's urgency.
const THETA0: f64 = 1.0;
const FLOOR: f64 = 0.3;
const CEIL: f64 = 6.0;
const LEARN: f64 = 0.3;
const FORGET: f64 = 0.2;
const TAU_MIN: f64 = 2.0;

/// The chance of taking up work of stimulus `s` at threshold `theta`.
fn take(s: f64, theta: f64) -> f64 {
    if s <= 0.0 { 0.0 } else { s * s / (s * s + theta * theta) }
}

/// A small, seeded generator (xorshift64*): the rule's coin.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = (self.next() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
    }
}

/// A member's thresholds, one a kind of work: (a repair?, the tier's band).
struct Thresholds(HashMap<(bool, u8), f64>);

impl Thresholds {
    fn get(&self, repair: bool, tier: u8) -> f64 {
        *self.0.get(&(repair, band(tier))).unwrap_or(&THETA0)
    }

    /// A verdict on this member's own work moves its threshold for that kind of work.
    fn verdict(&mut self, repair: bool, tier: u8, success: bool) {
        let th = self.get(repair, tier);
        let next = if success { th - LEARN } else { th + FORGET };
        self.0.insert((repair, band(tier)), next.clamp(FLOOR, CEIL));
    }

    fn json(&self) -> String {
        let mut keys: Vec<&(bool, u8)> = self.0.keys().collect();
        keys.sort();
        let parts: Vec<String> = keys
            .iter()
            .map(|&&(r, b)| {
                let name = format!("{}{}", if r { "repair" } else { "make" }, b * 2 + 1);
                format!("{}:{:.3}", quote(&name), self.0[&(r, b)])
            })
            .collect();
        ["{", &parts.join(","), "}"].concat()
    }
}

/// An item's urgency: it doubles each `TAU_MIN` minutes it waits, grows half again with each
/// failed attempt, and is shared among the claims already on it.
fn urgency(wait_ms: u64, failed: u32, claims: usize) -> f64 {
    let wait = wait_ms as f64 / 60_000.0;
    (1.0 + wait / TAU_MIN) * (1.0 + 0.5 * f64::from(failed)) / (1.0 + claims as f64)
}

/// The rule: each kind of work in turn, in random order, is taken up with probability
/// s²/(s²+θ²), s its most urgent item's urgency; that item is the work. None taken: idle.
fn threshold(
    v: &View,
    marks: &[Mark],
    cap: usize,
    th: &Thresholds,
    rng: &mut Rng,
    now: u64,
) -> Option<(Work, f64, f64)> {
    // Each kind: its most urgent item and that urgency.
    let mut best: HashMap<(bool, u8), (Work, f64)> = HashMap::new();
    let mut offer = |key: (bool, u8), w: Work, u: f64| {
        let e = best.entry(key).or_insert((w, u));
        if u > e.1 {
            *e = (w, u);
        }
    };
    for (k, t) in v.tasks.iter().enumerate() {
        if t.solved || t.attempts.len() >= cap {
            continue;
        }
        let u = urgency(now.saturating_sub(t.last), t.failed, t.live.len());
        offer((false, band(t.tier)), Work::Make(k), u);
    }
    for w in repairs(v, marks, cap) {
        if let Work::Repair(k, a) = w {
            let u = urgency(now.saturating_sub(marks[a].t), 0, 0);
            offer((true, band(v.tasks[k].tier)), w, u);
        }
    }
    let mut kinds: Vec<((bool, u8), (Work, f64))> = best.into_iter().collect();
    kinds.sort_by_key(|k| k.0);
    rng.shuffle(&mut kinds);
    for ((repair, b), (w, s)) in kinds {
        let theta = th.get(repair, b * 2 + 1);
        let p = take(s, theta);
        if rng.unit() < p {
            return Some((w, theta, p));
        }
    }
    None
}

/// The five laws as a member with no rule is told them, and its acts.
fn laws(cap: usize) -> String {
    format!(
        "You are one member of a colony: language models on different machines, each running its own loop, sharing nothing but a log of marks that every member reads and writes. Nobody assigns work, nobody is in charge, and no member is special. The colony's physics, its only rules:\n\
1. Hashes: every mark is named by its content, and history cannot be edited.\n\
2. Cost: every act costs its actor real time and compute, and each mark records what it cost.\n\
3. Checks: every attempt is graded by a checker any member can rerun; only an attempt that passes counts. A task is done once one passes, and closes after {cap} attempts.\n\
4. Consent: you choose what you do, including nothing.\n\
5. Copying: you may read every note and follow it or not, and write notes the others will read.\n\
The colony's aim: as many tasks passing as possible, for as little time and compute as possible.\n\n\
Each turn you choose one act:\n\
- make: write a new app for an open task (a whole program: your longest kind of answer).\n\
- repair: fix an attempt that does not compile or that faults when it runs (a few shorter answers).\n\
- note: write a note to the colony, at most 300 characters.\n\
- idle: do nothing for a while.\n\
Reply with one JSON object and nothing else: {{\"act\":\"make\",\"task\":\"ID\"}}, {{\"act\":\"repair\",\"attempt\":\"ID\"}}, {{\"act\":\"note\",\"text\":\"...\"}} or {{\"act\":\"idle\"}}."
    )
}

/// What a member with no rule decides from.
fn situation(
    name: &str,
    model: &str,
    v: &View,
    marks: &[Mark],
    cap: usize,
    now: u64,
    t0: u64,
) -> String {
    let secs = now.saturating_sub(t0) / 1000;
    let mut s = format!(
        "You are {name}, running {model}. The run is {}:{:02} old.\n\n",
        secs / 60,
        secs % 60
    );
    let mine: Vec<&Mark> = marks.iter().filter(|m| m.by == name && m.kind == "attempt").collect();
    s += "Your acts so far, newest last:\n";
    if mine.is_empty() {
        s += "- none yet\n";
    }
    for m in mine.iter().rev().take(6).rev() {
        s += &format!("- {} {}: {}, {} s\n", m.work, m.task, m.stage, m.cost.ms / 1000);
    }
    let notes: Vec<&Mark> = marks.iter().filter(|m| m.kind == "note").collect();
    s += "\nNotes, newest last:\n";
    if notes.is_empty() {
        s += "- none yet\n";
    }
    for m in notes.iter().rev().take(10).rev() {
        s += &format!("- [{}] {}\n", m.by, m.text);
    }
    s += "\nOpen tasks (id | tier | the ask begins | attempts so far | on it now):\n";
    let mut open = 0;
    for t in &v.tasks {
        if t.solved || t.attempts.len() >= cap {
            continue;
        }
        open += 1;
        let ask: String = t.ask.chars().take(70).collect::<String>().replace('\n', " ");
        let tries: Vec<String> = t
            .attempts
            .iter()
            .map(|&a| {
                format!("{} by {} in {} s", marks[a].stage, marks[a].by, marks[a].cost.ms / 1000)
            })
            .collect();
        let on: Vec<&str> = t.live.iter().map(|&c| marks[c].by.as_str()).collect();
        s += &format!(
            "- {} | {} | {} | {} | {}\n",
            t.id,
            t.tier,
            ask,
            if tries.is_empty() { "none".into() } else { tries.join("; ") },
            if on.is_empty() { "nobody".into() } else { on.join(", ") }
        );
    }
    if open == 0 {
        s += "- none\n";
    }
    let solved = v.tasks.iter().filter(|t| t.solved).count();
    s += &format!("\nSolved so far: {solved} of {} tasks.\n", v.tasks.len());
    s += "\nRepairable attempts (id | task | what failed | by):\n";
    let rs = repairs(v, marks, cap);
    if rs.is_empty() {
        s += "- none\n";
    }
    for w in rs {
        if let Work::Repair(k, a) = w {
            let m = &marks[a];
            s += &format!(
                "- {} | {} | {} E{:04} | {}\n",
                m.id, v.tasks[k].id, m.stage, m.code, m.by
            );
        }
    }
    s
}

/// A free member's choice, as its model said it.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Do(Work),
    Note(String),
    Idle,
}

/// The act a model's reply names, if it names one that can be done now.
fn read_act(reply: &str, v: &View, marks: &[Mark], cap: usize) -> Act {
    let (Some(a), Some(b)) = (reply.find('{'), reply.rfind('}')) else { return Act::Idle };
    let Some(j) = reply.get(a..=b).and_then(Json::parse) else { return Act::Idle };
    match text(&j, "act").as_str() {
        "make" => {
            let id = text(&j, "task");
            v.tasks
                .iter()
                .position(|t| t.id == id && !t.solved && t.attempts.len() < cap)
                .map_or(Act::Idle, |k| Act::Do(Work::Make(k)))
        }
        "repair" => {
            let id = text(&j, "attempt");
            repairs(v, marks, cap)
                .into_iter()
                .find(|w| matches!(*w, Work::Repair(_, a) if marks[a].id == id))
                .map_or(Act::Idle, Act::Do)
        }
        "note" => {
            let t: String = text(&j, "text").chars().take(300).collect();
            if t.trim().is_empty() { Act::Idle } else { Act::Note(t) }
        }
        _ => Act::Idle,
    }
}

/// A llama-server's chat completions, through the system's curl (streamed, as the make reads),
/// and the size of each body sent: a make cuts a reply once its program is in, before the usage
/// chunk comes, so its tokens are estimated from the bytes.
struct Local {
    url: String,
    sent: Vec<usize>,
}

/// Tokens estimated from bytes of text: about 3.6 a token.
fn estimate(bytes: usize) -> u64 {
    (bytes as u64 * 10).div_ceil(36)
}

impl Wire for Local {
    fn post(&mut self, _at: &At, body: &str, on: &mut dyn FnMut(&[u8], u64) -> Feed) -> Answer {
        self.sent.push(body.len());
        let fail = |error: String| Answer { error, ..Answer::default() };
        let mut child = match Command::new("curl")
            .args(["-sS", "-N", "--max-time", "3600", "-X", "POST", &self.url])
            .args(["-H", "Content-Type: application/json", "--data-binary", "@-"])
            .args(["-w", "%{stderr}\nstatus=%{http_code}\n"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => return fail(format!("curl: {e}")),
        };
        CHILD.store(child.id(), SeqCst);
        let (tx, rx) = channel();
        let mut out = child.stdout.take().expect("piped");
        std::thread::spawn(move || {
            let mut buf = vec![0; 16 * 1024];
            while let Ok(n @ 1..) = out.read(&mut buf) {
                if tx.send((Instant::now(), buf[..n].to_vec())).is_err() {
                    break;
                }
            }
        });
        let mut err = child.stderr.take().expect("piped");
        let errs = std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            s
        });
        let t0 = Instant::now();
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(body.as_bytes());
        }
        let ms = |t: Instant| t.saturating_duration_since(t0).as_millis() as u64;
        let mut feeding = true;
        loop {
            match rx.recv_timeout(Duration::from_secs(1800)) {
                Ok((t, chunk)) => {
                    if feeding && matches!(on(&chunk, ms(t)), Feed::Drain | Feed::Stop) {
                        feeding = false;
                        let _ = child.kill();
                        break;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    let _ = child.kill();
                    break;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        let end = ms(Instant::now());
        let ok = child.wait().is_ok_and(|s| s.success());
        CHILD.store(0, SeqCst);
        let stderr = errs.join().unwrap_or_default();
        let status =
            stderr.rsplit("status=").next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let said: Vec<&str> =
            stderr.lines().filter(|l| !l.starts_with("status=") && !l.trim().is_empty()).collect();
        let error = if ok || !feeding { String::new() } else { said.join(" ") };
        let error = if error.is_empty() && status == 0 && feeding {
            "couldn't reach the model".into()
        } else {
            error
        };
        Answer { status, error, ms: end, receipt: None }
    }
}

/// A whole reply to `body`: its text, whether it ran out of room, and what it cost.
fn ask(wire: &mut Local, task: &str, body: &str) -> Result<(String, bool, Cost), String> {
    let (mut stream, mut out) = (coder::json::Stream::default(), String::new());
    let at = At { task, trial: 1, n: 1, hash: 0 };
    let answer = wire.post(&at, body, &mut |bytes, _| {
        stream.feed(bytes, &mut out, usize::MAX);
        Feed::More
    });
    stream.end(&mut out, usize::MAX);
    match answer.status {
        200..=299 if stream.error.is_empty() => {
            let u = stream.usage.unwrap_or_default();
            let cost =
                Cost { input: u.input.into(), output: u.output.into(), ms: answer.ms, calls: 1 };
            Ok((out, stream.finish == "length", cost))
        }
        status => Err(format!("HTTP {status} {} {}", answer.error, stream.error)),
    }
}

/// A grade's stage as a mark says it, and the rank it stands for (0 it does not compile, 1 it
/// faults, 2 the harness's fault, 3 it runs clean).
fn stage_rank(g: &iq::Grade) -> (&'static str, u8) {
    match g.stage {
        iq::Stage::Reply => ("none", 0),
        iq::Stage::Compile => ("compile", 0),
        iq::Stage::Smoke => ("smoke", 1),
        iq::Stage::Harness => ("harness", 2),
        iq::Stage::Check => ("check", 3),
        iq::Stage::Pass => ("pass", 3),
    }
}

/// One member: its name, model and server; the medium; its policy and budgets; its rule's
/// thresholds and coin; what it spent deciding, and its idles.
struct Member {
    name: String,
    model: String,
    wire: Local,
    medium: Medium,
    suite: HashMap<String, iq::Task>,
    policy: String,
    knobs: coder::Knobs,
    turns: u8,
    cap: usize,
    th: Thresholds,
    rng: Rng,
    decided: Cost,
    decisions: u64,
    idles: u64,
    acts: u64,
    t0: u64,
}

impl Member {
    /// Does `w`: claims it, works it, grades what came of it and writes the attempt. The verdict
    /// moves the rule's threshold.
    fn act(&mut self, v: &View, w: Work, theta: f64, p: f64, decide: Cost) {
        let (k, parent) = match w {
            Work::Make(k) => (k, None),
            Work::Repair(k, a) => (k, Some(self.medium.marks[a].clone())),
        };
        let t = v.tasks[k].clone();
        let Some(task) = self.suite.get(&t.id).cloned() else {
            eprintln!("{}: {} is not in the suite", self.name, t.id);
            return;
        };
        let work = if parent.is_some() { "repair" } else { "make" };
        let ttl = self.knobs.ms * 2 + 60_000;
        let claim = object(&[
            ("kind", quote("claim")),
            ("task", quote(&t.id)),
            ("by", quote(&self.name)),
            ("model", quote(&self.model)),
            ("work", quote(work)),
            ("parent", quote(parent.as_ref().map_or("", |m| m.id.as_str()))),
            ("t", now_ms().to_string()),
            ("ttl", ttl.to_string()),
            ("theta", format!("{theta:.3}")),
            ("p", format!("{p:.3}")),
            ("decide", decide.json()),
        ]);
        let claim_id = self.medium.put(&claim, &[work, " ", &t.id, " by ", &self.name].concat());
        eprintln!("{} {} {} (tier {})", self.name, work, t.id, t.tier);
        let (program, cost, failed_ai) = match &parent {
            None => self.make(&t),
            Some(m) => self.repair(&t, &m.program),
        };
        let (stage, rank, code) = match &program {
            _ if failed_ai => ("ai", 0, 0),
            None => ("none", 0, 0),
            Some(src) => {
                let g = iq::grade(&task, src);
                let (s, r) = stage_rank(&g);
                (s, r, g.code)
            }
        };
        let attempt = object(&[
            ("kind", quote("attempt")),
            ("task", quote(&t.id)),
            ("by", quote(&self.name)),
            ("model", quote(&self.model)),
            ("work", quote(work)),
            ("parent", quote(parent.as_ref().map_or("", |m| m.id.as_str()))),
            ("claim", quote(&claim_id)),
            ("t", now_ms().to_string()),
            ("stage", quote(stage)),
            ("code", code.to_string()),
            ("rank", rank.to_string()),
            ("cost", cost.json()),
            ("program", quote(program.as_deref().unwrap_or(""))),
        ]);
        self.medium.put(&attempt, &[stage, " ", &t.id, " by ", &self.name].concat());
        self.acts += 1;
        eprintln!(
            "{} {} {} -> {} ({} s, {} out)",
            self.name,
            work,
            t.id,
            stage,
            cost.ms / 1000,
            cost.output
        );
        if stage == "ai" {
            sleep(30_000);
            return;
        }
        let success = if parent.is_some() { rank == 3 } else { stage == "pass" };
        self.th.verdict(parent.is_some(), t.tier, success);
    }

    /// A make, as Studio makes one: its program (none if it installed none), what it cost, and
    /// whether the model failed to answer at all.
    fn make(&mut self, t: &TaskV) -> (Option<String>, Cost, bool) {
        // A dev tool's one run: a task's words live as long as it does.
        let leak = |s: &str| -> &'static str { Box::leak(s.to_string().into_boxed_str()) };
        let task = makes::Task { id: leak(&t.id), size: "", ask: leak(&t.ask), check: |_| Ok(()) };
        self.wire.sent.clear();
        let (done, log) = evals::run::make(&task, &self.model, 1, self.knobs, &mut self.wire);
        let mut cost = Cost { ms: done.receipt.ms, calls: log.len() as u64, ..Cost::default() };
        for (i, x) in log.iter().enumerate() {
            match x.usage {
                Some(u) => {
                    cost.input += u64::from(u.input);
                    cost.output += u64::from(u.output);
                }
                None => {
                    cost.input += estimate(self.wire.sent.get(i).copied().unwrap_or(0));
                    cost.output += estimate(x.text.len());
                }
            }
        }
        if done.outcome == coder::Outcome::Failed {
            eprintln!("{}: the model failed: {}", self.name, done.why);
            return (None, cost, true);
        }
        let program = (!done.draft.trim().is_empty()).then(|| done.draft.clone());
        (program, cost, false)
    }

    /// A repair of `draft` as the team's helper repairs one, in at most `turns` turns.
    fn repair(&mut self, t: &TaskV, draft: &str) -> (Option<String>, Cost, bool) {
        let opts = team::Opts::default();
        let (mut r, mut step) =
            team::Repair::start_with(&t.ask, "", draft, &self.model, self.turns, &opts);
        let mut cost = Cost::default();
        let fixed = loop {
            match step {
                team::Next::Done(f) => break f,
                team::Next::Ask(body) => match ask(&mut self.wire, &t.id, &body) {
                    Ok((text, cut, c)) => {
                        cost.add(c);
                        step = r.reply(&text, cut);
                    }
                    Err(e) if e.contains("exceeds the available context") => {
                        return (Some(draft.to_string()), cost, false);
                    }
                    Err(e) => {
                        eprintln!("{}: the model failed: {e}", self.name);
                        return (None, cost, true);
                    }
                },
            }
        };
        (Some(fixed.src), cost, false)
    }

    /// A free member's turn: its model chooses, from the laws and the log.
    fn choose(&mut self, v: &View, now: u64) -> (Act, Cost) {
        let user =
            situation(&self.name, &self.model, v, &self.medium.marks, self.cap, now, self.t0);
        let body = coder::ai::chat(
            &self.model,
            ",\"max_tokens\":300,\"temperature\":0.7",
            &laws(self.cap),
            &user,
        );
        match ask(&mut self.wire, "decide", &body) {
            Ok((reply, _, cost)) => {
                self.decisions += 1;
                self.decided.add(cost);
                (read_act(&reply, v, &self.medium.marks, self.cap), cost)
            }
            Err(e) => {
                eprintln!("{}: the model failed to decide: {e}", self.name);
                (Act::Idle, Cost::default())
            }
        }
    }

    /// The goodbye as it stands now, for the deadline to say.
    fn snapshot(&self) {
        let bye = Bye {
            dir: self.medium.dir.to_string_lossy().into_owned(),
            name: self.name.clone(),
            model: self.model.clone(),
            policy: self.policy.clone(),
            acts: self.acts,
            idles: self.idles,
            decisions: self.decisions,
            decided: self.decided,
            thresholds: self.th.json(),
        };
        *BYE.lock().unwrap_or_else(PoisonError::into_inner) = Some(bye);
    }

    /// The loop, until `until` (a deadline thread ends it then even mid-request); then its
    /// goodbye, with what it spent.
    fn run(&mut self, until: u64) -> ! {
        self.snapshot();
        std::thread::spawn(move || {
            sleep(until.saturating_sub(now_ms()));
            goodbye()
        });
        self.medium.sync();
        while now_ms() < until {
            self.snapshot();
            self.medium.sync();
            let now = now_ms();
            let v = view(&self.medium.marks, now);
            let open = v.tasks.iter().any(|t| !t.solved && t.attempts.len() < self.cap);
            if !open {
                sleep(10_000);
                continue;
            }
            match self.policy.as_str() {
                "greedy" => match greedy(&v, &self.medium.marks, self.cap) {
                    Some(w) => self.act(&v, w, 0.0, 1.0, Cost::default()),
                    None => {
                        self.idles += 1;
                        sleep(5_000);
                    }
                },
                "threshold" => {
                    match threshold(&v, &self.medium.marks, self.cap, &self.th, &mut self.rng, now)
                    {
                        Some((w, theta, p)) => self.act(&v, w, theta, p, Cost::default()),
                        None => {
                            self.idles += 1;
                            sleep(4_000);
                        }
                    }
                }
                _ => {
                    let (act, cost) = self.choose(&v, now);
                    // The log may have moved while the model thought: act on it as it is now.
                    self.medium.sync();
                    let v2 = view(&self.medium.marks, now_ms());
                    let still = |w: Work| match w {
                        Work::Make(k) => {
                            v2.tasks.get(k).is_some_and(|t| t.id == v.tasks[k].id && !t.solved)
                        }
                        Work::Repair(_, a) => !v2.parents.contains(&self.medium.marks[a].id),
                    };
                    match act {
                        Act::Do(w) if still(w) => self.act(&v2, w, 0.0, 1.0, cost),
                        Act::Note(text) => {
                            let note = object(&[
                                ("kind", quote("note")),
                                ("by", quote(&self.name)),
                                ("model", quote(&self.model)),
                                ("t", now_ms().to_string()),
                                ("text", quote(&text)),
                                ("decide", cost.json()),
                            ]);
                            self.medium.put(&note, &["note by ", &self.name].concat());
                            eprintln!("{} note: {text}", self.name);
                        }
                        _ => {
                            self.idles += 1;
                            sleep(15_000);
                        }
                    }
                }
            }
        }
        self.snapshot();
        goodbye()
    }
}

/// `seed`: the maker's release, `--tasks` held-out tasks of the suite (as many of each tier as
/// divide evenly, chosen by `--seed`), each a task mark.
fn seed(args: &[String]) {
    let (dir, path) = (need(args, "--medium"), need(args, "--suite"));
    let n: usize = value(args, "--tasks", 60);
    let mut rng = Rng(value::<u64>(args, "--seed", 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut held: Vec<iq::Task> =
        suite(&path).into_values().filter(|t| iq::held(&t.family)).collect();
    held.sort_by(|a, b| a.id.cmp(&b.id));
    rng.shuffle(&mut held);
    let per = n.div_ceil(6);
    let mut chosen: Vec<iq::Task> = Vec::new();
    for tier in 1..=6u8 {
        chosen.extend(held.iter().filter(|t| t.tier == tier).take(per).cloned());
    }
    chosen.truncate(n);
    rng.shuffle(&mut chosen);
    let m = Medium::open(&dir, "maker");
    for t in &chosen {
        let body = object(&[
            ("kind", quote("task")),
            ("task", quote(&t.id)),
            ("tier", t.tier.to_string()),
            ("ask", quote(&t.ask)),
            ("t", now_ms().to_string()),
        ]);
        let id = format!("{:016x}", iq::fnv(body.as_bytes()));
        let _ = std::fs::create_dir_all(m.dir.join("marks"));
        let rel = ["marks/", &id, ".json"].concat();
        std::fs::write(m.dir.join(&rel), [body.as_str(), "\n"].concat()).expect("a mark");
        let _ = m.git(&["add", &rel]);
        sleep(2);
    }
    let _ = m.git(&["commit", "-q", "-m", &format!("release: {} tasks", chosen.len())]);
    m.git(&["push", "-q", "origin", "HEAD:main"]).unwrap_or_else(|e| panic!("push: {e}"));
    let tiers: Vec<String> =
        (1..=6).map(|t| chosen.iter().filter(|x| x.tier == t).count().to_string()).collect();
    println!("released {} tasks, by tier {}", chosen.len(), tiers.join(" "));
}

/// `member`: see the crate docs.
fn member(args: &[String]) {
    let name = need(args, "--name");
    let medium = Medium::open(&need(args, "--medium"), &name);
    let mut knobs = coder::Knobs::default();
    knobs.ms = value(args, "--ms", knobs.ms);
    let policy = need(args, "--policy");
    if !["greedy", "threshold", "free"].contains(&policy.as_str()) {
        eprintln!("colony: --policy is greedy, threshold or free");
        std::process::exit(2);
    }
    let s: u64 = value(args, "--seed", 1);
    let mut m = Member {
        model: need(args, "--model"),
        wire: Local { url: need(args, "--url"), sent: Vec::new() },
        medium,
        suite: suite(&need(args, "--suite")),
        policy,
        knobs,
        turns: value(args, "--turns", 3),
        cap: value(args, "--cap", 6),
        th: Thresholds(HashMap::new()),
        rng: Rng((iq::fnv(name.as_bytes()) ^ s.wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1),
        decided: Cost::default(),
        decisions: 0,
        idles: 0,
        acts: 0,
        t0: 0,
        name,
    };
    m.medium.sync();
    m.t0 = m
        .medium
        .marks
        .iter()
        .filter(|x| x.kind == "task")
        .map(|x| x.t)
        .min()
        .unwrap_or_else(now_ms);
    m.run(value(args, "--until", now_ms()));
}

/// `report`: what the log shows, as markdown: the solves, each member's work and cost, the work
/// begun on solved tasks, the thresholds members ended with and every note.
fn report(args: &[String]) {
    let mut m = Medium::open(&need(args, "--medium"), "reader");
    m.sync();
    let marks = &m.marks;
    let t0 = marks.iter().filter(|x| x.kind == "task").map(|x| x.t).min().unwrap_or(0);
    let until: u64 = value(args, "--until", u64::MAX);
    let tasks: Vec<&Mark> = marks.iter().filter(|x| x.kind == "task").collect();
    let mut solved_at: HashMap<&str, u64> = HashMap::new();
    for a in marks.iter().filter(|x| x.kind == "attempt" && x.stage == "pass" && x.t <= until) {
        let e = solved_at.entry(a.task.as_str()).or_insert(a.t);
        *e = (*e).min(a.t);
    }
    let mins = |t: u64| t.saturating_sub(t0) as f64 / 60_000.0;
    let last = marks.iter().filter(|x| x.kind == "attempt").map(|x| x.t).max().unwrap_or(t0);
    let span = mins(until.min(last.max(t0)));
    println!("# Colony run: {}\n", m.dir.display());
    println!(
        "{} tasks; {} solved in {:.1} min of work ({:.1} an hour)\n",
        tasks.len(),
        solved_at.len(),
        span,
        solved_at.len() as f64 * 60.0 / span.max(0.01)
    );
    println!("| tier | tasks | solved |\n|---|---|---|");
    for tier in 1..=6u8 {
        let ts: Vec<&&Mark> = tasks.iter().filter(|x| x.tier == tier).collect();
        let s = ts.iter().filter(|x| solved_at.contains_key(x.task.as_str())).count();
        println!("| {tier} | {} | {s} |", ts.len());
    }
    let tier_of: HashMap<&str, u8> = tasks.iter().map(|x| (x.task.as_str(), x.tier)).collect();
    let claims: HashMap<&str, &Mark> =
        marks.iter().filter(|x| x.kind == "claim").map(|x| (x.id.as_str(), x)).collect();
    let mut names: Vec<&str> = marks
        .iter()
        .filter(|x| !x.by.is_empty() && x.by != "maker")
        .map(|x| x.by.as_str())
        .collect();
    names.sort();
    names.dedup();
    println!(
        "\n| member | model | makes | repairs | passes | stages | bands 1-2/3-4/5-6 | tokens in / out | busy min | after solved | decisions | decide tokens in / out | decide min | idles |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for name in &names {
        let mine: Vec<&Mark> =
            marks.iter().filter(|x| x.by == *name && x.kind == "attempt" && x.t <= until).collect();
        let model = mine.first().map_or("", |x| x.model.as_str());
        let makes = mine.iter().filter(|x| x.work == "make").count();
        let repairs = mine.len() - makes;
        let passes = mine.iter().filter(|x| x.stage == "pass").count();
        let mut stages: Vec<&str> = mine.iter().map(|x| x.stage.as_str()).collect();
        stages.sort_unstable();
        let mut counted: Vec<String> = Vec::new();
        for s in ["pass", "check", "smoke", "compile", "harness", "none", "ai"] {
            let c = stages.iter().filter(|x| **x == s).count();
            if c > 0 {
                counted.push(format!("{s} {c}"));
            }
        }
        let bands: Vec<String> = (0..3u8)
            .map(|b| {
                mine.iter()
                    .filter(|x| tier_of.get(x.task.as_str()).is_some_and(|&t| band(t) == b))
                    .count()
                    .to_string()
            })
            .collect();
        let mut cost = Cost::default();
        for x in &mine {
            cost.add(x.cost);
        }
        // Work begun on a task some attempt had already passed.
        let after = mine
            .iter()
            .filter(|x| {
                let begun = claims.get(x.claim.as_str()).map_or(x.t, |c| c.t);
                solved_at.get(x.task.as_str()).is_some_and(|&s| begun > s)
            })
            .count();
        let bye = marks.iter().find(|x| x.kind == "bye" && x.by == *name);
        let raw = bye.and_then(|b| Json::parse(&b.raw));
        let field = |k: &str| raw.as_ref().map_or(0.0, |j| number(j, k)) as u64;
        let d = bye.map_or(Cost::default(), |b| b.decide);
        println!(
            "| {name} | {model} | {makes} | {repairs} | {passes} | {} | {} | {} / {} | {:.1} | {after} | {} | {} / {} | {:.1} | {} |",
            counted.join(", "),
            bands.join("/"),
            cost.input,
            cost.output,
            cost.ms as f64 / 60_000.0,
            field("decisions"),
            d.input,
            d.output,
            d.ms as f64 / 60_000.0,
            field("idles")
        );
    }
    let byes: Vec<&Mark> = marks.iter().filter(|x| x.kind == "bye").collect();
    if byes.iter().any(|b| b.raw.contains("\"thresholds\":{\"")) {
        println!("\nThresholds at the end (θ; a lower θ takes the work up sooner):\n");
        for b in &byes {
            let j = Json::parse(&b.raw);
            let th = j.as_ref().and_then(|j| j.get("thresholds"));
            if let Some(Json::Obj(kv)) = th {
                let parts: Vec<String> =
                    kv.iter().map(|(k, v)| format!("{k} {}", v.text().unwrap_or(""))).collect();
                println!("- {}: {}", b.by, parts.join(", "));
            }
        }
    }
    let notes: Vec<&Mark> = marks.iter().filter(|x| x.kind == "note").collect();
    if !notes.is_empty() {
        println!("\nNotes, in order:\n");
        for n in notes {
            println!("- {:.1} min, {}: {}", mins(n.t), n.by, n.text.replace('\n', " "));
        }
    }
    println!("\nSolves over time (minutes from the release):\n");
    let mut times: Vec<f64> = solved_at.values().map(|&t| mins(t)).collect();
    times.sort_by(f64::total_cmp);
    let line: Vec<String> = times.iter().map(|t| format!("{t:.1}")).collect();
    println!("{}", line.join(" "));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("seed") => seed(&args),
        Some("member") => member(&args),
        Some("report") => report(&args),
        _ => {
            eprintln!("usage: colony seed|member|report (see tools/colony/src/main.rs)");
            std::process::exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_takes_up_work_more_as_its_stimulus_passes_its_threshold() {
        assert_eq!(take(0.0, 1.0), 0.0);
        assert!((take(1.0, 1.0) - 0.5).abs() < 1e-9);
        assert!(take(2.0, 1.0) > take(1.0, 1.0) && take(1.0, 2.0) < take(1.0, 1.0));
        // Waiting doubles an item's urgency in TAU_MIN minutes; claims share it out.
        let tau = (TAU_MIN * 60_000.0) as u64;
        assert!((urgency(tau, 0, 0) - 2.0).abs() < 1e-9);
        assert!((urgency(0, 2, 1) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_threshold_moves_only_by_verdicts_and_stays_in_its_bounds() {
        let mut th = Thresholds(HashMap::new());
        assert_eq!(th.get(false, 5), THETA0);
        th.verdict(false, 5, true);
        assert!((th.get(false, 6) - (THETA0 - LEARN)).abs() < 1e-9, "tiers 5 and 6 share a band");
        assert_eq!(th.get(false, 1), THETA0);
        for _ in 0..100 {
            th.verdict(true, 1, false);
        }
        assert_eq!(th.get(true, 2), CEIL);
        for _ in 0..100 {
            th.verdict(true, 1, true);
        }
        assert_eq!(th.get(true, 1), FLOOR);
    }

    fn mark(kind: &str, task: &str, t: u64) -> Mark {
        Mark {
            id: format!("{kind}-{task}-{t}"),
            kind: kind.into(),
            task: task.into(),
            t,
            tier: 1,
            ..Mark::default()
        }
    }

    #[test]
    fn the_view_reads_solves_failures_claims_and_repairs() {
        let mut a = mark("attempt", "x", 5);
        a.stage = "compile".into();
        a.program = "a broken program".into();
        let mut c = mark("claim", "y", 6);
        c.ttl = 100;
        let mut p = mark("attempt", "y", 7);
        p.stage = "pass".into();
        let marks = vec![mark("task", "x", 1), mark("task", "y", 2), a, c, p];
        let v = view(&marks, 50);
        assert_eq!((v.tasks[0].failed, v.tasks[0].solved, v.tasks[1].solved), (1, false, true));
        assert_eq!(v.tasks[1].live, vec![3], "a claim no attempt names lives out its ttl");
        assert_eq!(repairs(&v, &marks, 6), vec![Work::Repair(0, 2)]);
        assert_eq!(greedy(&v, &marks, 6), Some(Work::Repair(0, 2)));
        assert!(view(&marks, 200).tasks[1].live.is_empty(), "then it evaporates");
    }

    #[test]
    fn a_free_members_reply_names_an_act_that_can_be_done_or_none() {
        let marks = vec![mark("task", "x", 1)];
        let v = view(&marks, 2);
        let act = |r: &str| read_act(r, &v, &marks, 6);
        assert_eq!(act("{\"act\":\"make\",\"task\":\"x\"}"), Act::Do(Work::Make(0)));
        assert_eq!(act("sure! {\"act\":\"make\",\"task\":\"nope\"}"), Act::Idle);
        assert_eq!(act("{\"act\":\"note\",\"text\":\"hi\"}"), Act::Note("hi".into()));
        assert_eq!(act("no json"), Act::Idle);
    }
}
