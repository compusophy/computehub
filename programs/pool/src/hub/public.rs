//! The public place: tabs whose people chose "join the public loom" find each other through
//! the signalling function with no code typed, and link.
//!
//! A tab asks whether another waits (`seek`); if one does it answers that tab's offer as a
//! paired tab would (`join`, `answer`), else it leaves an offer of its own (`wait`) and asks for
//! the answer (`poll`), asking again whether another waits each time, so two that arrive at
//! once still meet. It keeps at most [`MOST`] such links, asks ever less often up to
//! [`SLOWEST`] ms, and makes a fresh offer every [`OFFER`] ms, before the function forgets it.
//!
//! A public link is to a stranger, so it is nothing like a paired one. It is never pinned or
//! bonded and is not kept. Only messages a card needs may cross it, either way
//! ([`Msg::public`]): everything else, a job, a question to the model this tab shares, what
//! this device is, the colony's and the loom's trails, is dropped at the hub, at the one place
//! where messages leave and the one where they come in. A link's number is never used again,
//! and one that was ever public stays so to the hub: once it is closed here nothing crosses it
//! at all, and the page saying it opened again opens nothing (`Hub::crosses`,
//! `Hub::making`), so a stranger who goes quiet and comes back on the same link is not taken
//! for a paired device. A stranger who sends more than [`FLOOD`] messages a second is dropped,
//! and so is an offer that turns out to be this tab's own, or that of a device it is linked to
//! already: two tabs alone in the public place keep one link, and make no other while it
//! lasts. No trail crosses, so a stranger can
//! neither start nor keep going a node here; the links close when the loom is no longer wanted
//! here, or its person turns the public place off. And the loom offers such a link only its
//! methods, which hold no text ([`crate::loom`]).

use std::collections::BTreeSet;

use uiwire::relay::to_desk;

use super::{Hub, OPEN, Op};
use crate::msg::Msg;

/// The most public links a tab keeps.
pub const MOST: usize = 3;
/// ms before the function is first asked again, the longest between two asks, and how long an
/// offer waits before a fresh one takes its place.
pub const FIRST: u64 = 2000;
pub const SLOWEST: u64 = 15_000;
pub const OFFER: u64 = 150_000;
/// The most messages a stranger's link may send in one second.
pub const FLOOD: u32 = 60;

/// This tab's offer in the public place: its link, the code the function gave it (empty until
/// it has), when it was made, and once it was answered, by when the link must open.
#[derive(Debug)]
struct Wait {
    link: u32,
    code: String,
    made: u64,
    until: Option<u64>,
}

/// Another tab's offer this tab is answering: its link (0 until the offer came), the code, and
/// by when the link must open.
#[derive(Debug)]
struct Join {
    link: u32,
    code: String,
    until: u64,
}

/// The public place as this tab has it: every link made for it that is open or opening, and
/// every one ever made for it; the offer that waits and the one being answered; when the
/// function is next asked, and how long after that; whether a `seek` is on its way; how many
/// strangers were named; the last code an offer of this tab's had; how many messages each
/// link sent in the second now running; and each link's other end's key, with whether this
/// tab made its offer.
#[derive(Debug, Default)]
pub(super) struct Public {
    pub(super) links: BTreeSet<u32>,
    ever: BTreeSet<u32>,
    wait: Option<Wait>,
    join: Option<Join>,
    next: u64,
    gap: u64,
    seeking: bool,
    named: u32,
    mine: String,
    heard: Vec<(u32, u64, u32)>,
    ends: Vec<(u32, String, bool)>,
}

/// A code as the function gives one: a few letters and digits, nothing else.
fn code(body: &str) -> Option<String> {
    let c = body.trim().to_ascii_uppercase();
    let ok = (1..=24).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphanumeric());
    ok.then_some(c)
}

impl Hub {
    /// Whether `m` may cross `link`: anything on a link that was never public; on a public one
    /// only what a card needs; and on one that was public and is closed here, nothing.
    pub(super) fn crosses(&self, link: u32, m: &Msg) -> bool {
        match (self.public.ever.contains(&link), self.public.links.contains(&link)) {
            (false, _) => true,
            (true, live) => live && m.public(),
        }
    }

    /// Whether this tab is making link `link` now, or holds it: the one being paired, a bond's,
    /// a public one that is not closed. The page's word that any other opened opens nothing.
    pub(super) fn making(&self, link: u32) -> bool {
        let pairing = self.pairing.as_ref().is_some_and(|p| p.link == link);
        let bond = self.bonds.iter().any(|b| b.link == link);
        pairing || bond || self.public.links.contains(&link)
    }

    /// A message came on `link`: whether it may be read. A public link that sends more than
    /// [`FLOOD`] in a second is closed.
    pub(super) fn public_heard(&mut self, link: u32) -> bool {
        if !self.public.links.contains(&link) {
            return true;
        }
        let second = self.now / 1000;
        let h = &mut self.public.heard;
        let at = h.iter().position(|e| e.0 == link).unwrap_or(h.len());
        if at == h.len() {
            h.push((link, second, 0));
        }
        if h[at].1 != second {
            (h[at].1, h[at].2) = (second, 0);
        }
        h[at].2 += 1;
        if h[at].2 > FLOOD {
            self.public_close(link);
            return false;
        }
        true
    }

    /// The public links that are open.
    fn strangers(&self) -> usize {
        self.pool.peers.iter().filter(|p| p.public).count()
    }

    /// A new link for the public place: its number, public from now on.
    fn public_link(&mut self) -> u32 {
        self.last_link += 1;
        self.public.links.insert(self.last_link);
        self.public.ever.insert(self.last_link);
        self.last_link
    }

    /// Closes public link `link` here, whatever it was doing.
    fn public_close(&mut self, link: u32) {
        if link != 0 {
            self.close(link);
        }
        self.public_lost(link);
    }

    /// Link `link` is gone: if it was public, it is no longer held (and stays public for good).
    pub(super) fn public_lost(&mut self, link: u32) {
        let p = &mut self.public;
        p.links.remove(&link);
        p.heard.retain(|h| h.0 != link);
        p.ends.retain(|e| e.0 != link);
        if p.wait.as_ref().is_some_and(|w| w.link == link) {
            p.wait = None;
        }
        if p.join.as_ref().is_some_and(|j| j.link == link) {
            p.join = None;
        }
    }

    /// Link `link` opened: if it is public its device is marked so, and named, since a stranger
    /// is not asked what it is.
    pub(super) fn public_linked(&mut self, link: u32) {
        if !self.public.links.contains(&link) {
            return;
        }
        let p = &mut self.public;
        p.named += 1;
        (p.gap, p.next) = (FIRST, self.now + FIRST);
        if p.wait.as_ref().is_some_and(|w| w.link == link) {
            p.wait = None;
        }
        if p.join.as_ref().is_some_and(|j| j.link == link) {
            p.join = None;
        }
        let name = ["Public device ", &p.named.to_string()].concat();
        if let Some(peer) = self.pool.peers.iter_mut().find(|q| q.link == link) {
            (peer.public, peer.info.name, peer.info.kind) = (true, name, "public".into());
        }
        // Two tabs that came at the same moment answer each other's offers: of two links to
        // one device, the one the larger key offered goes, so both sides drop the same one.
        let ends = &self.public.ends;
        let Some(this) = ends.iter().find(|e| e.0 == link && !e.1.is_empty()) else { return };
        let Some(twin) = ends.iter().find(|e| e.0 != link && e.1 == this.1) else { return };
        if self.pool.peers.iter().all(|q| q.link != twin.0) {
            return;
        }
        let by_larger = |mine: bool| mine == (self.own_fp > this.1);
        let lose = match (by_larger(this.2), by_larger(twin.2)) {
            (false, true) => twin.0,
            _ => link,
        };
        self.public_close(lose);
    }

    /// The page made public link `link`'s description: this tab's offer goes to the public
    /// place, or its answer to the tab it is answering. Whether the link was ever public.
    pub(super) fn public_signal(&mut self, link: u32, sdp: &str) -> bool {
        if !self.public.ever.contains(&link) {
            return false;
        }
        if self.public.wait.as_ref().is_some_and(|w| w.link == link) {
            self.post(Op::Hold(link), &["wait\n", sdp].concat());
        } else if let Some(j) = self.public.join.as_ref().filter(|j| j.link == link) {
            let body = ["answer\n", &j.code, "\n", sdp].concat();
            self.post(Op::Tell(link), &body);
        }
        true
    }

    /// The function's reply to one of the public place's posts.
    pub(super) fn public_answered(&mut self, op: Op, status: u32, body: &str) {
        let (now, ok) = (self.now, status == 200);
        match op {
            Op::Seek => {
                self.public.seeking = false;
                let room = self.strangers() < MOST && self.joins();
                let free = room && self.public.join.is_none();
                match code(body).filter(|_| ok && free) {
                    // Another tab waits: its offer is asked for.
                    Some(c) => {
                        self.post(Op::Enter(c.clone()), &["join\n", &c].concat());
                        self.public.join = Some(Join { link: 0, code: c, until: now + OPEN });
                    }
                    // No one waits (204, and nothing else: a function that fails is asked
                    // again later, no link made meanwhile): this tab does, with its own offer.
                    None if status == 204 && free && self.public.wait.is_none() => {
                        let link = self.public_link();
                        self.send(to_desk::LINK, link, &[]);
                        let wait = Wait { link, code: String::new(), made: now, until: None };
                        self.public.wait = Some(wait);
                    }
                    None => {}
                }
            }
            Op::Hold(link) => {
                match (self.public.wait.as_mut().filter(|w| w.link == link), code(body)) {
                    (Some(w), Some(c)) if ok => {
                        w.code.clone_from(&c);
                        self.public.mine = c;
                    }
                    _ => self.public_close(link),
                }
            }
            Op::Enter(c) => {
                let mine = self.public.join.as_ref().is_some_and(|j| j.code == c && j.link == 0);
                if !mine {
                    return;
                }
                // No offer, or this tab's own, which the function still held, or one of a
                // device this tab is linked to already or is linking to (each has room for
                // more strangers, so each still offers, and the other's offer is what its
                // asking finds): nothing to answer.
                let key = super::fingerprint(body);
                let own = !self.own_fp.is_empty() && key == self.own_fp;
                let held = !key.is_empty() && self.public.ends.iter().any(|e| e.1 == key);
                if !ok || !body.starts_with("v=0") || own || held {
                    self.public.join = None;
                    return;
                }
                let link = self.public_link();
                self.public.ends.push((link, key, false));
                self.public.join = Some(Join { link, code: c, until: now + OPEN });
                self.send(to_desk::LINK, link, body.as_bytes());
            }
            Op::Tell(link) => {
                if !ok {
                    self.public_close(link);
                }
            }
            Op::Hear(link) => {
                let waits = |w: &&mut Wait| w.link == link && w.until.is_none();
                if let Some(w) = self.public.wait.as_mut().filter(waits) {
                    if ok && body.starts_with("v=0") {
                        w.until = Some(now + OPEN);
                        self.public.ends.push((link, super::fingerprint(body), true));
                        self.send(to_desk::ACCEPT, link, body.as_bytes());
                    }
                }
            }
            _ => {}
        }
    }

    /// Each time the hub looks: with the public place off, or the loom not wanted here, every
    /// public link closes; else what took too long is dropped, and while there is room for
    /// another stranger the function is asked again.
    pub(super) fn public_tick(&mut self) {
        let now = self.now;
        if !(self.joins() && self.pool.loom_wanted(now)) {
            for link in self.public.links.clone() {
                self.public_close(link);
            }
            (self.public.wait, self.public.join, self.public.next) = (None, None, 0);
            return;
        }
        if let Some(link) = self.public.join.as_ref().filter(|j| now >= j.until).map(|j| j.link) {
            self.public_close(link);
            self.public.join = None;
        }
        let late = |w: &&Wait| w.until.is_some_and(|u| now >= u) || now >= w.made + OFFER;
        if let Some(link) = self.public.wait.as_ref().filter(late).map(|w| w.link) {
            self.public_close(link);
        }
        // A seek whose reply never came is given up after a while.
        let sought = self.public.seeking && now < self.public.next + SLOWEST;
        if self.strangers() >= MOST || now < self.public.next || sought {
            return;
        }
        let p = &mut self.public;
        p.gap = (p.gap * 2).clamp(FIRST, SLOWEST);
        p.next = now + p.gap;
        // An offer the function has not yet given a code is not sought around: the function
        // could hand this tab its own.
        if p.wait.as_ref().is_some_and(|w| w.code.is_empty()) {
            return;
        }
        let waiting =
            p.wait.as_ref().filter(|w| w.until.is_none()).map(|w| (w.link, w.code.clone()));
        let own = p.mine.clone();
        if let Some((link, code)) = waiting {
            self.post(Op::Hear(link), &["poll\n", &code].concat());
        }
        if self.public.join.is_none() {
            self.public.seeking = true;
            self.post(Op::Seek, &["seek\n", &own].concat());
        }
    }

    /// Whether this tab joins the public loom: its person said so, and the device gives the
    /// loom a core (one that runs no node has nothing to judge or offer, and no cause to
    /// show a stranger its address).
    fn joins(&self) -> bool {
        self.pool.loom.public && self.pool.loom_given() > 0
    }

    /// When the public place next wants the hub to look.
    pub(super) fn public_due(&self) -> Option<u64> {
        let on = self.joins() && self.pool.loom_wanted(self.now);
        let at = match self.public.seeking {
            true => self.now + FIRST,
            false => self.public.next.max(self.now + 1),
        };
        (on && self.strangers() < MOST).then_some(at)
    }
}
