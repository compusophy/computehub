//! This device in the colony ([`circles`]): what it knows of what was found, its members (the
//! pool's workers, each a searcher that picks its own work), how many cores it gives them, and
//! the trail that says someone wants the colony to run.
//!
//! No device is in charge and none holds what the others lack. A find, a member's or one heard on
//! a link, goes into this device's memory if it checks out and beats what is there; whatever is
//! new there is then told to each link and each member that has not heard it yet
//! ([`Memory::news`]): the one rule, between a device and its members as between devices. So a
//! device that joins, or comes back, learns the best of every size and brings its own, and the
//! colony goes on when the one that started it leaves.
//!
//! The trail is how it starts and stops with no one to say so. A window that shows the colony, or
//! a device let loose, renews it every [`RENEW`] ms for [`LIFE`]; it spreads from link to link,
//! [`HOP`] ms shorter at each, so no ring of links can keep it alive; and a device's members work
//! while the trail lasts here and no job or test wants the cores.

use circles::memory::{Finder, Rung};
use circles::{Memory, Pack, Slice};

use crate::loom;
use crate::msg::Msg;
use crate::pool::{Act, MAX_WORKERS, Pool, dec, num};

/// The program whose `work` is a member.
pub const PROGRAM: &str = "circles";
/// How long a trail lasts unless renewed, how often it is, and what each link takes off it (ms).
pub const LIFE: u64 = 90_000;
pub const RENEW: u64 = 20_000;
pub const HOP: u64 = 15_000;
/// The most characters of a finder's name.
const NAME: usize = 40;
/// The lines a profile keeps of the colony: `colony <cores, or -> <on or off>`, what this device
/// gives and whether it is let loose; and `find <rung>`, the best of a size and who found what
/// of it ([`Rung::line`]).
pub const GIVES: &str = "colony ";
pub const FIND: &str = "find ";

/// The colony here: its memory; the window that shows it; when the trail ends and when this
/// device, let loose, next renews it; the cores given (`None`: a quarter of them, at least one)
/// and whether it is let loose; the last member's seed; and whether what a profile keeps of it
/// changed since it was kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Colony {
    pub memory: Memory,
    pub window: u32,
    until: u64,
    renew: u64,
    pub cores: Option<u16>,
    pub free: bool,
    pub seed: u64,
    pub fresh: bool,
}

/// A member as this device sees it: the finds it has heard (as [`Memory::finds`] counts them),
/// when its slice began, and how long the next should be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hearing {
    pub heard: u64,
    since: u64,
    slice: Slice,
}

/// A seed from a [`crate::hub::bond::nonce`]: its first 16 hex digits.
pub fn chance(nonce: &str) -> u64 {
    nonce.get(..16).and_then(|h| u64::from_str_radix(h, 16).ok()).unwrap_or(0)
}

impl Pool {
    /// The name this device's finds carry: its id (from its key; none until a link has said it),
    /// then its name.
    pub(crate) fn signed(&self) -> String {
        [&self.me.id, " ", &self.me.name].concat().chars().take(NAME).collect()
    }

    /// This device's id is `id`: the finds it made before it knew are signed with it too.
    pub(crate) fn sign(&mut self, id: String) {
        let was = self.signed();
        self.me.id = id;
        let now = self.signed();
        self.colony.memory.rename(&was, &now);
    }

    /// The cores this device gives the colony.
    pub fn given(&self) -> u16 {
        let cores = self.me.cores.clamp(1, MAX_WORKERS);
        self.colony.cores.unwrap_or(cores.div_ceil(4)).min(cores)
    }

    /// Whether the colony is wanted here at `now`.
    pub fn wanted(&self, now: u64) -> bool {
        now < self.colony.until
    }

    /// What Circles' window asks at `now` ([`uiwire::Request::Colony`]); whether it was understood.
    pub fn colony(&mut self, window: u32, what: &str, now: u64) -> bool {
        let (word, rest) = what.split_once(' ').unwrap_or((what, ""));
        match (word, rest) {
            ("watch", "") => {
                self.colony.window = window;
                self.want(now);
            }
            ("cores", n) => match num(n) {
                (Some(n), "") => {
                    self.colony.cores = Some(n.min(u64::from(MAX_WORKERS)) as u16);
                    self.colony.fresh = true;
                }
                _ => return false,
            },
            ("free", on @ ("on" | "off")) => {
                (self.colony.free, self.colony.renew) = (on == "on", now);
                self.colony.fresh = true;
            }
            _ => return false,
        }
        self.staff(now);
        true
    }

    /// Someone here wants the colony: the trail is renewed.
    fn want(&mut self, now: u64) {
        (self.colony.until, self.colony.renew) = (now + LIFE, now + RENEW);
        self.trail(now, |_| true);
    }

    /// Tells the links `to` picks what is left of the trail, less a hop: all but the one it came
    /// from, or one just heard for the first time.
    pub(crate) fn trail(&mut self, now: u64, to: impl Fn(u32) -> bool) {
        let left = self.colony.until.saturating_sub(now + HOP) as u32;
        if left > 0 {
            let links = self.peers.iter().map(|p| p.link).filter(|l| to(*l));
            self.out.extend(links.map(|l| Act::Send(l, Msg::Trail { left })));
        }
    }

    /// A trail heard on `link`: taken up, and passed on, if it outlasts this device's own.
    pub(crate) fn trailed(&mut self, link: u32, left: u32, now: u64) {
        let until = now + u64::from(left).min(LIFE - HOP);
        if until > self.colony.until {
            // Renewed a little later than the last: the links know it still lasts.
            let news = until > self.colony.until + HOP / 3;
            self.colony.until = until;
            if news {
                self.trail(now, |l| l != link);
            }
            self.staff(now);
        }
    }

    /// A find heard on a link: kept if it checks out and beats what this device knows.
    pub(crate) fn found(&mut self, by: &str, pack: &[u8]) {
        let by: String = by.chars().take(NAME).collect();
        if let Some(p) = Pack::read(pack) {
            self.colony.fresh |= self.colony.memory.hear(&by, &p);
        }
    }

    /// Tells each link heard from what it has not been told yet: at once for a find just made,
    /// all this device knows for one that just linked.
    pub(crate) fn tell(&mut self) {
        let m = &self.colony.memory;
        for p in self.peers.iter_mut().filter(|p| p.open && p.heard < m.finds) {
            for r in m.news(p.heard) {
                let find = Msg::Find { by: r.who().into(), pack: r.best.bytes() };
                self.out.push(Act::Send(p.link, find));
            }
            p.heard = m.finds;
        }
    }

    /// Member `pid`'s line at `now`: it is ready, or its slice is done (its fuel, then what it
    /// found, in hex). It gets its next: fuel, a seed, and the finds it has not heard.
    pub(crate) fn member(&mut self, pid: u32, line: &str, now: u64) {
        let Some(k) = self.workers.iter().position(|w| w.pid == pid) else { return };
        if line == "ready" {
            self.workers[k].ready = true;
        } else {
            let (fuel, finds) = num(line);
            let Some(fuel) = fuel else { return };
            (self.chunks, self.units) = (self.chunks + 1, self.units + fuel);
            let h = &mut self.workers[k].hearing;
            h.slice.took(now.saturating_sub(h.since));
            let me = self.signed();
            for p in finds.split(' ').filter_map(Pack::from_hex) {
                self.colony.fresh |= self.colony.memory.hear(&me, &p);
            }
            self.tell();
        }
        self.colony.seed = self.colony.seed.wrapping_add(1);
        let h = &mut self.workers[k].hearing;
        let mut next = String::new();
        dec(&mut next, h.slice.fuel);
        next.push(' ');
        dec(&mut next, self.colony.seed);
        for r in self.colony.memory.news(h.heard) {
            next.push(' ');
            next.push_str(&r.best.hex());
        }
        (h.heard, h.since) = (self.colony.memory.finds, now);
        self.out.push(Act::Feed(pid, next));
    }

    /// Each second: a device let loose renews the trail, and the members are as many as they
    /// should be.
    pub(crate) fn tend(&mut self, now: u64) {
        if self.colony.free && now >= self.colony.renew {
            self.want(now);
        }
        self.tell();
        self.loom_tend(now);
        self.staff(now);
    }

    /// Whether the workers are the colony's members, or the loom's node.
    pub fn members(&self) -> bool {
        self.program == PROGRAM || self.program == loom::PROGRAM
    }

    /// As many members as this device gives while a trail lasts; none once it ends, nor while a
    /// job or a test has the cores (their idle workers end first). A device's workers run one
    /// program: the loom's node while its trail lasts and it is given a core, else the colony's
    /// members; when that changes the workers of the other end first.
    pub(crate) fn staff(&mut self, now: u64) {
        let free = !self.busy();
        let node = free && self.loom_wanted(now) && self.loom_given() > 0;
        let (want, give) = match (node, free && self.wanted(now)) {
            (true, _) => (loom::PROGRAM, self.loom_given()),
            (_, true) => (PROGRAM, self.given()),
            _ => ("", 0),
        };
        if self.members() && !want.is_empty() && self.program != want {
            let gone: Vec<u32> = self.workers.drain(..).map(|w| w.pid).collect();
            if !gone.is_empty() {
                self.out.push(Act::Stop(gone));
            }
            self.program.clear();
        }
        let wanted = !want.is_empty();
        if self.program.is_empty() && wanted {
            self.program = want.into();
        }
        if !self.members() {
            return;
        }
        let give = usize::from(give);
        if give < self.workers.len() {
            let gone = self.workers.split_off(give);
            self.out.push(Act::Stop(gone.into_iter().map(|w| w.pid).collect()));
        }
        self.hire(give);
        if !wanted {
            self.program.clear();
        }
    }

    /// What this profile keeps of the colony, a line each: nothing it has never been asked for.
    pub fn colony_lines(&self) -> Vec<String> {
        let c = &self.colony;
        let mut lines = Vec::new();
        if c.free || c.cores.is_some() {
            let cores = c.cores.map_or("-".into(), |n| n.to_string());
            lines.push([GIVES, &cores, if c.free { " on" } else { " off" }].concat());
        }
        lines.extend(c.memory.news(0).map(|r| [FIND, &r.line()].concat()));
        lines
    }

    /// A line this profile kept of the colony, as it starts.
    pub fn colony_line(&mut self, line: &str) {
        if let Some(l) = line.strip_prefix(GIVES) {
            let (cores, free) = l.split_once(' ').unwrap_or((l, ""));
            (self.colony.cores, self.colony.free) = (cores.parse().ok(), free == "on");
        } else if let Some(r) = line.strip_prefix(FIND).and_then(Rung::parse) {
            self.colony.memory.restore(r);
        }
    }

    /// The colony as its window shows it, once it was wanted here or heard of.
    pub(crate) fn shown(&self, now: u64) -> Option<uiwire::pool::Colony> {
        let c = &self.colony;
        if c.until == 0 && c.memory.finds == 0 {
            return None;
        }
        let finder =
            |f: &Finder| uiwire::pool::Finder { who: f.who.clone(), finds: f.finds, gain: f.gain };
        let rung = |r: &Rung| uiwire::pool::Rung {
            best: r.best.bytes(),
            owners: r.owners.clone(),
            finders: r.finders.iter().map(finder).collect(),
        };
        let rungs = c.memory.rungs.iter().map(rung).collect();
        Some(uiwire::pool::Colony {
            on: self.wanted(now),
            free: c.free,
            cores: self.given(),
            rungs,
        })
    }
}

#[cfg(test)]
mod tests;
