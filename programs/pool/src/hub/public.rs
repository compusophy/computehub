//! The public place: tabs whose people chose "join the public loom" find each other through
//! the signalling function with no code typed, and link.
//!
//! A tab asks whether another waits (`seek`); if one does it answers that tab's offer as a
//! paired tab would (`join`, `answer`); and, one waiting or none, it leaves an offer of its own
//! (`wait`) and asks for the answer (`poll`), asking again whether another waits each time. So
//! two that arrive at once still meet, and a tab whose every answer comes to nothing (offers
//! whose tabs have gone, or a stranger's that no one reads the answers to) can still be found.
//! It keeps at most [`MOST`] such links, open or opening: it takes no answer to its offer, and
//! answers no offer, that would begin one more. It asks ever less often up to
//! [`SLOWEST`] ms, and lets an offer stand [`OFFER`] ms, until the function has forgotten it
//! (it keeps one three minutes): no code is then given out whose offer its tab has closed,
//! only one whose tab has gone.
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
//! lasts (an offer of a device a link to which is still opening is passed over, and read
//! again: that link may come to nothing). An offer this tab answered, the answer read, and no
//! link came of is not answered again, whoever's it is by its key: this tab offers instead,
//! and the other answers (between some browsers and networks a link forms in one direction
//! only). An answer no one read was no try: the offer's tab had gone, or had no more room. A
//! key is what an offer says, and anyone can say another's: so that is forgotten when an
//! offer of this tab's own stands its whole time unanswered, and after [`VAIN`] ms at most.
//! An offer read and left is not asked for again while it waits (the function is told which,
//! [`LEFT`] at most), and this tab then waits with its own, as when no one waits. No trail
//! crosses, so a stranger can neither start nor keep going a node here; the links close when
//! the loom is no longer wanted here, or its person turns the public place off. And the loom
//! offers such a link only its methods, which hold no text ([`crate::loom`]).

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
pub const OFFER: u64 = 200_000;
/// ms a tab waits to offer again after the function said it holds enough offers from its
/// address.
pub const ENOUGH: u64 = 60_000;
/// The most messages a stranger's link may send in one second.
pub const FLOOD: u32 = 60;
/// The longest an offer answered in vain keeps its device's other offers from being answered
/// here, in ms, and the most such devices remembered.
pub const VAIN: u64 = 600_000;
const VAINS: usize = 32;
/// The most codes of offers read and left that are remembered, and the longest key read.
pub const LEFT: usize = 8;
const KEY: usize = 256;

/// This tab's offer in the public place: its link, the code the function gave it (empty until
/// it has), when it was made, once it was answered, by when the link must open, and how many
/// times running the function knew no such code.
#[derive(Debug)]
struct Wait {
    link: u32,
    code: String,
    made: u64,
    until: Option<u64>,
    lost: u8,
}

/// Another tab's offer this tab is answering: its link (0 until the offer came), the code, by
/// when the link must open, whether the page made an answer to it, and whether the function
/// took that answer.
#[derive(Debug)]
struct Join {
    link: u32,
    code: String,
    until: u64,
    signed: bool,
    told: bool,
}

/// The public place as this tab has it: every link made for it that is open or opening, and
/// every one ever made for it; the offer that waits and the one being answered; when the
/// function is next asked, and how long after that; whether a `seek` is on its way; how many
/// strangers were named; the last code an offer of this tab's had; how many messages each
/// link sent in the second now running; each link's other end's key, with whether this
/// tab made its offer; the keys whose offers this tab answered in vain, each with when
/// that is forgotten at the latest; and the codes of the offers it read and left.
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
    vain: Vec<(String, u64)>,
    left: Vec<String>,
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

    /// The public links that are open or opening: this tab's offer once it took an answer to
    /// it, and another's offer once this tab makes its link to answer it. An offer that only
    /// waits is no link yet. [`MOST`] is the most of these, so no more than [`MOST`] ever open.
    fn taken(&self) -> usize {
        let wait = self.public.wait.as_ref().is_some_and(|w| w.until.is_some());
        let join = self.public.join.as_ref().is_some_and(|j| j.link != 0);
        self.strangers() + usize::from(wait) + usize::from(join)
    }

    /// A new link for the public place: its number, public from now on.
    fn public_link(&mut self) -> u32 {
        self.last_link += 1;
        self.public.links.insert(self.last_link);
        self.public.ever.insert(self.last_link);
        self.last_link
    }

    /// This tab's own offer for the public place: a new link, whose description the page
    /// makes and the function then keeps.
    fn public_offer(&mut self) {
        let link = self.public_link();
        self.send(to_desk::LINK, link, &[]);
        let (code, made) = (String::new(), self.now);
        self.public.wait = Some(Wait { link, code, made, until: None, lost: 0 });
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
        // Gone while this tab was still answering its offer, the answer taken: the function
        // is asked whether that answer was read. (One it did not take was no try.)
        let join = p.join.as_ref().filter(|j| link != 0 && j.link == link);
        let code = join.filter(|j| j.told).map(|j| j.code.clone());
        // Gone before the page made an answer: no description a browser takes. Left.
        let unread = join.filter(|j| !j.signed).map(|j| j.code.clone());
        let making = join.is_some() || p.wait.as_ref().is_some_and(|w| w.link == link);
        let key = p.ends.iter().find(|e| e.0 == link && !e.2 && !e.1.is_empty());
        if let (Some(code), Some(key)) = (code, key.map(|e| e.1.clone())) {
            self.post(Op::Tried(key), &["join\n", &code].concat());
        }
        let p = &mut self.public;
        p.ends.retain(|e| e.0 != link);
        // A link that was open is gone: an offer left for being its device's may be wanted
        // now.
        if !making {
            p.left.clear();
        }
        if let Some(code) = unread {
            p.left.push(code);
            let over = p.left.len().saturating_sub(LEFT);
            p.left.drain(..over);
        }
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
        } else if let Some(j) = self.public.join.as_mut().filter(|j| j.link == link) {
            j.signed = true;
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
                let room = self.taken() < MOST && self.joins();
                let free = room && self.public.join.is_none();
                let found = code(body).filter(|_| ok && free);
                let left = found.as_ref().is_some_and(|c| self.public.left.contains(c));
                match found {
                    // Another tab waits: its offer is asked for. And this tab waits too, with
                    // its own, if it does not yet: an offer answered may come to nothing (its
                    // tab gone, or a stranger's that no one reads the answers to), and a tab
                    // that only ever answered could be found by no one.
                    Some(c) if !left => {
                        self.post(Op::Enter(c.clone()), &["join\n", &c].concat());
                        let (until, signed, told) = (now + OPEN, false, false);
                        self.public.join = Some(Join { link: 0, code: c, until, signed, told });
                        if self.public.wait.is_none() {
                            self.public_offer();
                        }
                    }
                    // No one waits (204, and nothing else: a function that fails is asked
                    // again later, no link made meanwhile), or one whose offer this tab read
                    // and left: this tab waits too, with its own offer.
                    _ if (left || status == 204) && free && self.public.wait.is_none() => {
                        self.public_offer();
                    }
                    _ => {}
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
                // The function holds enough offers from this address already (tabs behind one
                // router, or pages loaded again within its time): no new offer for a minute,
                // where else one was made, and refused, at every look.
                if status == 429 {
                    self.public.next = self.public.next.max(now + ENOUGH);
                }
            }
            Op::Enter(c) => {
                let mine = self.public.join.as_ref().is_some_and(|j| j.code == c && j.link == 0);
                if !mine {
                    return;
                }
                // No offer (one says one key, and no long one), or this tab's own, which the
                // function still held, or one of a device this tab is linked to already or
                // is linking to (each has room for more strangers, so each still offers, and
                // the other's offer is what its asking finds), or one of a device whose
                // offer this tab answered in vain: nothing to answer.
                let key = super::fingerprint(body);
                let sound = body.starts_with("v=0") && (1..=KEY).contains(&key.len());
                let own = !self.own_fp.is_empty() && key == self.own_fp;
                let held = self.public.ends.iter().any(|e| e.1 == key);
                let vain = self.public.vain.iter().any(|v| v.0 == key && now < v.1);
                if !ok || !sound || own || held || vain {
                    self.public.join = None;
                    // Read and left: not asked for again while it waits there, and this tab
                    // waits with its own offer, for a device it left to answer, or another.
                    // (One left only for a link to its device that is still opening is read
                    // again: that link may come to nothing, and this offer be the way then.)
                    if ok {
                        let open = |e: &(u32, String, bool)| {
                            e.1 == key && self.pool.peers.iter().any(|q| q.link == e.0)
                        };
                        let opening = held && !self.public.ends.iter().any(open);
                        let l = &mut self.public.left;
                        if !sound || own || vain || !opening {
                            l.push(c);
                        }
                        let over = l.len().saturating_sub(LEFT);
                        l.drain(..over);
                        let room = self.taken() < MOST && self.joins();
                        if room && self.public.wait.is_none() {
                            self.public_offer();
                        }
                    }
                    return;
                }
                // No more room since it was asked for (an answer to this tab's own offer was
                // taken meanwhile): not answered now, and read again when there is.
                if self.taken() >= MOST {
                    self.public.join = None;
                    return;
                }
                let link = self.public_link();
                self.public.ends.push((link, key, false));
                let (until, signed, told) = (now + OPEN, false, false);
                self.public.join = Some(Join { link, code: c, until, signed, told });
                self.send(to_desk::LINK, link, body.as_bytes());
            }
            Op::Tell(link) => {
                // Taken: from now a link that does not come was answered in vain. Not taken
                // (another answered first, or the function failed): nothing was tried.
                if !ok {
                    self.public_close(link);
                } else if let Some(j) = self.public.join.as_mut().filter(|j| j.link == link) {
                    j.told = true;
                }
            }
            // The offer's tab read the answer this tab gave, and no link came of it: answered
            // in vain. (410: it waits there unread, no one tried. 404: this instance of the
            // function knows nothing of it, which says nothing.)
            Op::Tried(key) => {
                if status == 409 {
                    let v = &mut self.public.vain;
                    v.retain(|v| v.0 != key);
                    v.push((key, now + VAIN));
                    let over = v.len().saturating_sub(VAINS);
                    v.drain(..over);
                }
            }
            Op::Hear(link) => {
                let waits = |w: &&mut Wait| w.link == link && w.until.is_none();
                let room = self.taken() < MOST;
                if let Some(w) = self.public.wait.as_mut().filter(waits) {
                    if ok && body.starts_with("v=0") && !room {
                        // Answered once this tab had begun a link that fills it: not taken.
                        self.public_close(link);
                    } else if ok && body.starts_with("v=0") {
                        w.until = Some(now + OPEN);
                        self.public.ends.push((link, super::fingerprint(body), true));
                        self.send(to_desk::ACCEPT, link, body.as_bytes());
                    } else {
                        // The function knows no such code, twice running: the instance
                        // that held the offer is gone, and no one can find it. Offered anew.
                        w.lost = if status == 404 { w.lost + 1 } else { 0 };
                        if w.lost >= 2 {
                            self.public_close(link);
                        }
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
            // Turned off: nothing was answered in vain, and nothing of it is remembered.
            let p = &mut self.public;
            (p.wait, p.join, p.next) = (None, None, 0);
            (p.vain, p.left) = (Vec::new(), Vec::new());
            for link in self.public.links.clone() {
                self.public_close(link);
            }
            return;
        }
        if let Some(link) = self.public.join.as_ref().filter(|j| now >= j.until).map(|j| j.link) {
            self.public_close(link);
            self.public.join = None;
        }
        // An offer answered has until then to open, however long it stood before.
        let late = |w: &&Wait| now >= w.until.unwrap_or(w.made + OFFER);
        let over = self.public.wait.as_ref().filter(late).map(|w| (w.link, w.until.is_none()));
        if let Some((link, unanswered)) = over {
            // It stood its whole time and no one answered: whoever this tab had stopped
            // answering it answers again (what stopped it was a key an offer said), and
            // reads again what it left.
            if unanswered {
                (self.public.vain, self.public.left) = (Vec::new(), Vec::new());
            }
            self.public_close(link);
        }
        // A seek whose reply never came is given up after a while. (With every link it may
        // have open or opening, the function is asked nothing: an answer to its offer is not
        // read while it could not be taken.)
        let sought = self.public.seeking && now < self.public.next + SLOWEST;
        if self.taken() >= MOST || now < self.public.next || sought {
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
            // With the codes of the offers read and left, for the function to pass over.
            let left = self.public.left.iter().flat_map(|c| ["\n", c.as_str()]);
            let body: String = ["seek\n", &own].into_iter().chain(left).collect();
            self.post(Op::Seek, &body);
        }
    }

    /// Whether this tab joins the public loom: its person said so, and the device gives the
    /// loom a core (one that runs no node has nothing to judge or offer, and no cause to
    /// show a stranger its address).
    fn joins(&self) -> bool {
        self.pool.loom.public && self.pool.loom_given() > 0
    }

    /// When the public place next wants the hub to look. With every place taken or being
    /// taken nothing is asked of the function (`public_tick` returns before `next` moves),
    /// so the hub looks again a first gap on, for the links still opening to open or time
    /// out, never at the next millisecond over and over.
    pub(super) fn public_due(&self) -> Option<u64> {
        let on = self.joins() && self.pool.loom_wanted(self.now);
        let at = match self.public.seeking || self.taken() >= MOST {
            true => self.now + FIRST,
            false => self.public.next.max(self.now + 1),
        };
        (on && self.strangers() < MOST).then_some(at)
    }
}
