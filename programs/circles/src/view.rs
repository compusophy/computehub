//! Circles' window: the ladder of sizes, a tap showing one; how near the best packing known here
//! of that size is to the best known anywhere; the packing, each circle in the color of the device
//! that put it there ([`pool::TINTS`]), filled when it just moved; what each device has added
//! there and does now; and how much of this device the colony gets. It shows the easiest size not
//! done yet, unless one is picked. While it shows, it says so every [`RENEW`] ms
//! ([`Request::Colony`]): that is what keeps the colony going.

use std::collections::VecDeque;
use std::fmt::Write;

use uiwire::pool::{self, Snap};
use uiwire::{Draw, Event, Frame, Node, Request, Shape, Style, Variant};

use crate::memory::{LADDER, NEAR, trillionths};
use crate::pack::{Pack, SIDE};

/// The ms between two words that the window shows.
pub const RENEW: u32 = 20_000;
/// The picture's side in units.
const PX: i64 = 1000;
/// The ms a size just done stays on show before the next takes its place.
const REST: u32 = 5000;
/// The ms a device's speed is taken over: a member tells its work a slice at a time.
const OVER: u32 = 10_000;
/// Node ids: the ladder (a square a size), whether the colony is let loose, and the cores given
/// (`CORES` + how many).
pub const SIZES: u32 = 1;
pub const FREE: u32 = 2;
pub const CORES: u32 = 1000;
/// The colors of a size done, of the one on show, and of a device that is not linked now.
const DONE: u8 = 2;
const SHOWN: u8 = 6;
const AWAY: u8 = 10;

/// The window: the pool as last heard and as heard before that; when each device's work was
/// heard in the last `OVER` ms, and how much it was (its id, its units); the size picked, the
/// one shown if none is and when it was first seen done; whether it has started; and what to ask
/// next.
#[derive(Debug, Default)]
pub struct View {
    pub snap: Snap,
    before: Snap,
    work: VecDeque<(u32, Vec<(String, u64)>)>,
    pub picked: Option<usize>,
    next: usize,
    rested: Option<u32>,
    started: bool,
    requests: Vec<Request>,
}

/// The best packing of rung `i` in `s`, if there is one.
fn best(s: &Snap, i: usize) -> Option<Pack> {
    Pack::read(&s.colony.as_ref()?.rungs.get(i)?.best)
}

/// Its sum of radii in 10^-12 of the side (0: none yet).
fn score(s: &Snap, i: usize) -> u64 {
    best(s, i).map_or(0, |p| trillionths(p.score()))
}

fn done(s: &Snap, i: usize) -> bool {
    score(s, i) + NEAR >= LADDER[i].1
}

fn small(text: String) -> Node {
    Node::Text { id: 0, style: Style::Small, text }
}

impl View {
    fn ask(&mut self, what: &str) {
        self.requests.push(Request::Colony { what: what.into() });
    }

    /// Handles one event; whether the window changed.
    pub fn event(&mut self, ev: &Event) -> bool {
        match ev {
            Event::Resize { .. } => {
                if !self.started {
                    self.started = true;
                    self.requests.push(Request::Timer { ms: RENEW });
                    self.ask("watch");
                }
            }
            Event::Tick { .. } => self.ask("watch"),
            Event::Pool { data } => {
                let Some(s) = Snap::decode(data) else { return false };
                self.before = std::mem::replace(&mut self.snap, s);
                let (now, of) = (self.snap.at, |d: &pool::Device| (d.id.clone(), d.units));
                self.work.push_back((now, self.snap.devices.iter().map(of).collect()));
                while self.work.get(1).is_some_and(|w| now.wrapping_sub(w.0) >= OVER) {
                    self.work.pop_front();
                }
                self.advance();
            }
            Event::Tap { id: SIZES, cell } => {
                let cell = Some(*cell as usize).filter(|c| *c < LADDER.len());
                self.picked = if self.picked == cell { None } else { cell };
            }
            Event::Click { id: FREE } => {
                let free = self.snap.colony.as_ref().is_some_and(|c| c.free);
                self.ask(if free { "free off" } else { "free on" });
            }
            Event::Click { id } if *id >= CORES => self.ask(&format!("cores {}", id - CORES)),
            _ => return false,
        }
        true
    }

    /// The size shown moves on once it has been done a while.
    fn advance(&mut self) {
        let s = &self.snap;
        let open = (0..LADDER.len()).find(|i| !done(s, *i)).unwrap_or(LADDER.len() - 1);
        if self.before.colony.is_none() || !done(s, self.next) {
            (self.next, self.rested) = (open, None);
        } else {
            let since = *self.rested.get_or_insert(s.at);
            if s.at.wrapping_sub(since) >= REST {
                (self.next, self.rested) = (open, None);
            }
        }
    }

    /// The canvas color of the finder `who`: its device's, as every window shows it.
    fn tint(&self, who: &str) -> u8 {
        let id = who.split(' ').next().unwrap_or("");
        let k = self.snap.devices.iter().position(|d| d.id == id);
        k.map_or(AWAY, |k| pool::TINTS[k % pool::TINTS.len()])
    }

    /// The square and rung `i`'s circles in it.
    fn picture(&self, i: usize) -> Node {
        let mut draws = Vec::new();
        let mut draw = |shape, color, at: [i64; 5]| {
            draws.push(Draw { shape, color, at: at.map(|v| v as i16), text: String::new() });
        };
        draw(Shape::Rect, AWAY, [0, 0, PX, PX, 0]);
        draw(Shape::Rect, 0, [2, 2, PX - 4, PX - 4, 0]);
        let rung = self.snap.colony.as_ref().and_then(|c| c.rungs.get(i));
        let (now, was) = (best(&self.snap, i), best(&self.before, i));
        for (k, c) in now.iter().flat_map(|p| &p.circles).enumerate() {
            let who = rung.and_then(|r| r.finders.get(usize::from(*r.owners.get(k)?)));
            let tint = who.map_or(AWAY, |f| self.tint(&f.who));
            let [x, y, r] = c.map(|v| v * PX / SIDE);
            // One that was not there a moment ago is filled: a unit smaller, and never of a
            // size under 0, which is no frame (a radius may be far under a unit of the picture).
            let still = was.as_ref().is_none_or(|w| w.circles.contains(c));
            match still {
                true => draw(Shape::Ring, tint, [x, y, r, (r / 12).clamp(2, 8), 0]),
                false => draw(Shape::Circle, tint, [x, y, (r - 1).max(0), 0, 0]),
            }
        }
        let side = PX as u16;
        Node::Canvas { id: 0, w: side, h: side, draws }
    }

    /// How near rung `i` is to the best known.
    fn standing(&self, i: usize) -> Node {
        let (score, known) = (score(&self.snap, i), LADDER[i].1);
        let decimal = |v: u64| format!("{}.{:012}", v / 1_000_000_000_000, v % 1_000_000_000_000);
        let (style, text) = if score == 0 {
            (Style::Small, "Nothing found yet".into())
        } else if score > known + NEAR {
            (Style::Success, format!("{}: better than the best known", decimal(score)))
        } else if done(&self.snap, i) {
            (Style::Success, format!("{}: the best known", decimal(score)))
        } else {
            let gap = 100.0 * (1.0 - score as f64 / known as f64);
            let places = if gap < 0.1 { 4 } else { 2 };
            let (score, known) = (decimal(score), decimal(known));
            (Style::Small, format!("{score}: {gap:.places$}% under the best known, {known}"))
        };
        Node::Text { id: 0, style, text }
    }

    /// The pairs of circles device `k` weighs a second, in millions, over the last [`OVER`] ms.
    fn speed(&self, k: usize) -> Option<u64> {
        let d = self.snap.devices.get(k)?;
        let then = |w: &(u32, Vec<(String, u64)>)| {
            w.1.iter().find(|u| u.0 == d.id && u.1 <= d.units).map(|u| (w.0, u.1))
        };
        let (at, units) = self.work.iter().find_map(then)?;
        (d.units - units).checked_div(u64::from(self.snap.at.wrapping_sub(at)) * 1000)
    }

    /// Each device's part in rung `i`: its share of the credit there, and its work now.
    fn parts(&self, i: usize) -> Vec<Node> {
        let rung = self.snap.colony.as_ref().and_then(|c| c.rungs.get(i));
        let finders = rung.map_or(&[][..], |r| &r.finders);
        let all = finders.iter().map(|f| f.gain).sum::<u64>().max(1);
        let id = |who: &str| who.split(' ').next().unwrap_or("").to_string();
        let mut nodes = Vec::new();
        let mut row = |hue: u8, name: &str, f: Option<&pool::Finder>, now: &str| {
            let share = f.map_or(0, |f| u128::from(f.gain) * 1000 / u128::from(all)) as u16;
            let mut text = String::from(name);
            if let Some(f) = f {
                let s = if f.finds == 1 { "" } else { "s" };
                _ = write!(text, " \u{b7} {} find{s}, {}% of the credit", f.finds, share / 10);
            }
            nodes.push(small([&text, now].concat()));
            nodes.push(Node::Meter { id: 0, hue, value: share.min(1000) });
        };
        for (k, d) in self.snap.devices.iter().enumerate() {
            let f = finders.iter().find(|f| id(&f.who) == d.id);
            let mut now = String::new();
            if d.workers > 0 {
                let s = if d.workers == 1 { "" } else { "s" };
                _ = write!(now, " \u{b7} {} core{s}", d.workers);
                if let Some(n) = self.speed(k).filter(|n| *n > 0) {
                    _ = write!(now, ", {n} M steps/s");
                }
            }
            row(pool::TINTS[k % pool::TINTS.len()], &d.name, f, &now);
        }
        for f in finders {
            if self.snap.devices.iter().all(|d| d.id != id(&f.who)) {
                let name = f.who.split_once(' ').map_or("Another device", |w| w.1);
                row(AWAY, name, Some(f), " \u{b7} away");
            }
        }
        nodes
    }

    pub fn frame(&mut self) -> Frame {
        let i = self.picked.unwrap_or(self.next).min(LADDER.len() - 1);
        let sizes: Vec<usize> = (0..LADDER.len()).collect();
        let color = |k: &usize| match (*k == i, done(&self.snap, *k)) {
            (true, _) => SHOWN,
            (_, true) => DONE,
            _ => 0,
        };
        let ladder = Node::Grid {
            id: SIZES,
            cols: LADDER.len() as u16,
            cells: sizes.iter().map(color).collect(),
            texts: LADDER.iter().map(|s| s.0.to_string()).collect(),
        };
        let title = format!("{} circles", LADDER[i].0);
        let title = Node::Text { id: 0, style: Style::Title, text: title };
        let mut nodes = vec![ladder, title, self.standing(i), self.picture(i)];
        nodes.extend(self.parts(i));
        if let Some(c) = &self.snap.colony {
            nodes.push(small("Cores this device gives".into()));
            let have = self.snap.devices.first().map_or(1, |d| d.cores.max(1));
            let mut give = vec![0, 1];
            while give.last().is_some_and(|g| g * 2 <= have) {
                give.push(give[give.len() - 1] * 2);
            }
            let chip = |g: &u16| Node::Button {
                id: CORES + u32::from(*g),
                variant: if *g == c.cores { Variant::On } else { Variant::Chip },
                label: if *g == 0 { "None".into() } else { g.to_string() },
            };
            if !give.contains(&c.cores) {
                give.push(c.cores);
                give.sort_unstable();
            }
            nodes.push(Node::Row { id: 0, gap: 6, children: give.iter().map(chip).collect() });
            let label = "Keep going with every window closed".into();
            nodes.push(Node::Toggle { id: FREE, on: c.free, label });
        }
        nodes.push(small(NOTE.into()));
        let col = Node::Col { id: 0, gap: 10, children: nodes };
        let requests = std::mem::take(&mut self.requests);
        let nodes = vec![Node::Scroll { id: 0, children: vec![col] }];
        Frame { seq: 0, title: "Circles".into(), nodes, requests }
    }
}

const NOTE: &str = "Every linked device searches while anyone has this open. None is in charge: \
each picks its own work, checks every find it hears exactly, and passes on what beats its own. \
Each halving of the gap to the best known earns the same credit.";

/// Runs the window until it closes: a frame after each event that changed it.
pub fn serve<R: std::io::Read, W: std::io::Write>(
    ui: &mut uiwire::client::Client<R, W>,
    v: &mut View,
) -> std::io::Result<()> {
    use std::io::ErrorKind;
    let mut seq = 0u32;
    loop {
        let changed = match ui.next_event() {
            Ok(Event::Close) => return Ok(()),
            Ok(ev) => v.event(&ev),
            Err(e) if e.kind() == ErrorKind::InvalidData => false,
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(e),
        };
        if changed {
            ui.show(&Frame { seq, ..v.frame() })?;
            seq = seq.wrapping_add(1);
        }
    }
}
