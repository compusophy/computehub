//! The public tape as this device carries it: texts people gave on purpose, for every node to
//! learn from.
//!
//! Nothing is on it that no one gave. A person gives a text in the loom's window, one at a
//! time ([`Pool::loom`], `give`); from then on this device offers it, as a gift that says who
//! gave it, to the strangers' tabs it is linked to while it joins the public loom
//! ([`Msg::Gave`]), and gives it to one that asks ([`Msg::Take`], [`Msg::Gift`]). The text a
//! device shares with its person's own devices travels by other messages, which never cross
//! a public link.
//!
//! A gift that comes from a stranger's tab is checked against its name and handed to this
//! device's node, which keeps it or not by its own rule (the `loom` program's `Node::take`:
//! every stretch of it text of the kind all read, that does not tell what is held out,
//! alone or with the gifts kept). The node judges that by the text every device starts from
//! and the gifts kept, never by this device's own text: what it keeps this device offers on
//! in turn, and that must say nothing of what only this device holds. So a text many nodes
//! can read spreads and one none can stops where it was first refused. No one decides what
//! the tape is: it is what the devices that are there keep.
//!
//! What strangers can use up is a stranger's share, whoever they are and however often they
//! come back. A device keeps [`TAPE`] bytes of gifts and [`KEPT`] gifts, the oldest making
//! way for a new one once it has stayed [`STAY`] ms, so the tape turns over no faster than
//! that whatever is sent, and only for a gift that is kept: one the node would keep if the
//! gifts kept told less has the oldest set aside while the node tries, and what was set
//! aside comes back if it is not kept after all. [`TASTING`] gifts wait for the node or are
//! on their way at most; [`GIVES`] gifts are asked of a link each [`STAY`] ms, and
//! [`ASKED`] of all links together; a link is told of [`TOLD`] gifts each [`TELL`] ms, is
//! sent only what it was told of, each once, and all links together are sent [`SENT`] bytes
//! each [`STAY`] ms. What is over waits its turn: an offer is not lost for coming at a bad
//! moment. A profile keeps what it gave (the texts' names) and the gifts its node keeps,
//! which a new node judges anew when the page loads again.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{Fetch, PART, TELL, name};
use crate::msg::Msg;
use crate::pool::{Act, Pool};

/// A line a profile keeps of a text its person gave: `gave `, then the text's name in hex.
pub const GAVE: &str = "gave ";
/// A line a profile keeps of a gift its node keeps: `tape `, then the gift in hex.
pub const TAPED: &str = "tape ";
/// The most bytes of a text given, and the fewest; and the most of a gift: the text, a mark,
/// how long its giver's name is, and the name ([`WHO`] bytes at most).
pub const GIVEN: usize = 8 << 10;
pub const LEAST: usize = 200;
pub const WHO: usize = 40;
pub const GIFT: usize = GIVEN + 5 + WHO;
/// The most bytes of others' gifts a device keeps, and the most gifts; the ms a gift kept
/// stays at least; and the most gifts in [`STAY`] ms that others may make way for while the
/// node tries whether it would then keep them. (On the laptop the same gifts were worth
/// 3.8% on programs never seen with 128 KB kept, 6.7% with 256 KB and 8.7% with all 391 KB
/// of them: docs/loom.md. A profile keeps them in the page's storage, and both of a
/// device's nodes count them.)
pub const TAPE: usize = 256 << 10;
pub const KEPT: usize = 192;
pub const STAY: u64 = 600_000;
pub const TRIED: u32 = 8;
/// The most strangers' gifts that wait for the node or are on their way; the most gifts asked
/// of one link each [`STAY`] ms, and of all links; the most bytes of gifts sent to all links
/// each [`STAY`] ms; and the most texts a person gives.
pub const TASTING: usize = 4;
pub const GIVES: u32 = 48;
pub const ASKED: u32 = 96;
pub const SENT: usize = 1 << 20;
pub const MINE: usize = 64;
/// The most names remembered of what one link said it has.
const HAS: usize = 256;
/// The most names remembered of gifts the node refused, and the most gifts it is given in one
/// line.
const TASTED: usize = 4096;
const AT_ONCE: usize = 4;
/// The most gifts a link is told of at a time: fewer in [`STAY`] ms than it may be asked for,
/// so no offer of a device that keeps to this is over a link's share.
pub const TOLD: usize = 2;
const MARK: &[u8; 4] = b"GFT1";

/// The public tape here: the names of the texts this person gave, and those texts as gifts
/// signed by this device as it is named (made anew when either changes); the gifts its node
/// keeps, oldest first, each with when it was kept; those a node kept before, for a new node
/// to judge anew; strangers' gifts that wait for the node; those the node is judging (and
/// whether it kept each before); the names of gifts it refused; the names it is to forget;
/// the gifts coming on links; what each link was told of, when it is next told, what it was
/// sent, and what it said it has itself; how many gifts each link was asked for since when,
/// and all links together; and the bytes sent to all links since when.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tape {
    pub gave: BTreeSet<u64>,
    mine: Vec<(u64, Vec<u8>)>,
    signed: String,
    pub(super) stale: bool,
    kept: VecDeque<(u64, Vec<u8>, u64)>,
    again: VecDeque<(u64, Vec<u8>)>,
    tasting: VecDeque<(u64, Vec<u8>)>,
    weighing: Vec<(u64, Vec<u8>, bool)>,
    tasted: BTreeSet<u64>,
    forget: Vec<u64>,
    taking: Fetch,
    told: BTreeMap<u32, BTreeSet<u64>>,
    next: BTreeMap<u32, u64>,
    sent: BTreeMap<u32, BTreeSet<u64>>,
    has: BTreeMap<u32, BTreeSet<u64>>,
    heeded: BTreeMap<u32, (u32, u64)>,
    asked: (u32, u64),
    out: (usize, u64),
    /// How often the node said of a gift that the gifts it keeps tell too much for it; the
    /// gifts set aside for each such gift meanwhile (they come back if it is not kept after
    /// all); and how many gifts had others set aside since when.
    full: BTreeMap<u64, u8>,
    aside: BTreeMap<u64, Vec<(u64, Vec<u8>)>>,
    tried: (u32, u64),
    /// Whether the gifts a profile keeps changed since they were last kept.
    pub fresh: bool,
}

/// Whether `text` may be given: [`LEAST`] to [`GIVEN`] bytes of text, no control character
/// but a line's end and a tab (as the `loom` program's `gift::fits` says, which every node
/// asks).
pub fn fits(text: &str) -> bool {
    let plain = |c: char| !c.is_control() || c == '\n' || c == '\t';
    let sized = (LEAST..=GIVEN).contains(&text.len());
    !text.trim().is_empty() && sized && text.chars().all(plain)
}

/// Who gave the gift `bytes`, as it says.
fn giver(bytes: &[u8]) -> &[u8] {
    let len = usize::from(bytes.get(4).copied().unwrap_or(0));
    bytes.get(5..5 + len).unwrap_or(&[])
}

impl Tape {
    /// The bytes of others' gifts the node keeps.
    pub fn bytes(&self) -> usize {
        self.kept.iter().map(|k| k.1.len()).sum()
    }

    /// The gifts the node keeps, and how many givers' they are.
    pub fn kept(&self) -> (usize, usize) {
        let givers: BTreeSet<&[u8]> = self.kept.iter().map(|k| giver(&k.1)).collect();
        (self.kept.len(), givers.len())
    }

    /// Whether the gift `name` is here: this person's, kept, or on its way to the node.
    fn holds(&self, name: u64) -> bool {
        let named = |n: &u64| *n == name;
        self.mine.iter().map(|g| &g.0).any(named)
            || self.kept.iter().map(|g| &g.0).any(named)
            || self.again.iter().map(|g| &g.0).any(named)
            || self.tasting.iter().map(|g| &g.0).any(named)
            || self.weighing.iter().map(|g| &g.0).any(named)
            || self.aside.values().flatten().map(|g| &g.0).any(named)
    }

    /// These, with no gift asked of any link yet.
    #[cfg(test)]
    pub(super) fn unasked(mut self) -> Tape {
        (self.asked, self.heeded) = Default::default();
        self
    }

    /// Whether the node is judging the gift `name`.
    #[cfg(test)]
    pub(super) fn weighs(&self, name: u64) -> bool {
        self.weighing.iter().any(|w| w.0 == name)
    }

    /// Whether a stranger's gift may be asked for at `now`: few wait for the node, and there
    /// is room to keep it, or the oldest kept has stayed long enough to make way.
    fn room(&self, now: u64) -> bool {
        let waits = self.tasting.len() + self.weighing.iter().filter(|w| !w.2).count();
        let old = self.kept.front().is_some_and(|k| now >= k.2 + STAY);
        let fits = self.bytes() + GIFT <= TAPE && self.kept.len() < KEPT;
        waits + self.taking.coming.len() < TASTING && (fits || old)
    }

    /// Whether one more gift may be asked of `link` at `now`, counting it if so: a link's
    /// share, and all links' together, which no coming and going renews.
    fn ask(&mut self, link: u32, now: u64) -> bool {
        if now >= self.asked.1 + STAY {
            self.asked = (0, now);
        }
        let heeded = self.heeded.entry(link).or_insert((0, now));
        if now >= heeded.1 + STAY {
            *heeded = (0, now);
        }
        if heeded.0 >= GIVES || self.asked.0 >= ASKED {
            return false;
        }
        (heeded.0, self.asked.0) = (heeded.0 + 1, self.asked.0 + 1);
        true
    }

    /// The gift `name` with its bytes, if this device gives it: its person's or one kept.
    fn gift(&self, name: u64) -> Option<&Vec<u8>> {
        let kept = self.kept.iter().map(|k| (&k.0, &k.1));
        self.mine.iter().map(|m| (&m.0, &m.1)).chain(kept).find(|g| *g.0 == name).map(|g| g.1)
    }

    /// The texts this person gave, as gifts signed `who`: made anew when what was given, the
    /// texts held (`names` and `texts`, side by side) or the device's name changed.
    fn sign(&mut self, who: &str, names: &[u64], texts: &[Vec<u8>]) {
        let who: String = who.chars().filter(|c| !c.is_control()).collect();
        let mut cut = who.len().min(WHO);
        while !who.is_char_boundary(cut) {
            cut -= 1;
        }
        let who = &who[..cut];
        if !self.stale && self.signed == who {
            return;
        }
        // (A text given when a shorter one could be is no gift now: no node would read it.)
        let sized = |t: &(&u64, &Vec<u8>)| (LEAST..=GIVEN).contains(&t.1.len());
        let given = names.iter().zip(texts).filter(|t| self.gave.contains(t.0)).filter(sized);
        let gift = |text: &Vec<u8>| [MARK, &[who.len() as u8][..], who.as_bytes(), text].concat();
        self.mine = given.map(|t| gift(t.1)).map(|g| (name(&g), g)).collect();
        (self.signed, self.stale) = (who.into(), false);
    }

    /// A node starts: what the last one kept, or was judging anew, is judged anew, first;
    /// what it was judging for the first time waits again.
    pub(super) fn rest(&mut self) {
        let (before, new): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.weighing).into_iter().partition(|w| w.2);
        let kept = self.kept.drain(..).map(|k| (k.0, k.1));
        let before = before.into_iter().map(|w| (w.0, w.1));
        let again = std::mem::take(&mut self.again);
        self.again = kept.chain(before).chain(again).collect();
        new.into_iter().rev().for_each(|w| self.tasting.push_front((w.0, w.1)));
        // What was set aside for a gift the last node was trying is kept as before.
        let aside = std::mem::take(&mut self.aside).into_values().flatten();
        self.again.extend(aside);
        self.full.clear();
        self.forget.clear();
    }

    /// What the node is given next of the tape, as words of its line: gifts to judge (those
    /// kept before first, [`AT_ONCE`] at most) and the names of those to forget.
    pub(super) fn serve(&mut self, line: &mut String) {
        for _ in 0..AT_ONCE {
            let again = self.again.pop_front().map(|g| (g.0, g.1, true));
            let next = again.or_else(|| self.tasting.pop_front().map(|g| (g.0, g.1, false)));
            let Some(gift) = next else { break };
            line.push_str(" g");
            line.push_str(&sha::hex(&gift.1));
            self.weighing.push(gift);
        }
        for name in self.forget.drain(..) {
            line.push_str(" x");
            line.push_str(&sha::hex(&name.to_be_bytes()));
        }
    }

    /// The node's word on the gift `name` at `now` (`can`: whether it has text to judge by).
    /// `1`, kept: it joins the tape, the oldest making way if enough of them have stayed
    /// [`STAY`] ms; if not, this one is not kept after all, and may come again. `2`, the gifts
    /// kept tell too much for it: the oldest is set aside if it has stayed, and the gift is
    /// judged again, twice at most; kept then, what was set aside has made way for it; not
    /// kept, what was set aside comes back, and the gift is not asked for again. Else
    /// refused: not asked for again. A node with nothing to judge by refuses nothing: what
    /// was kept before waits for one that can.
    pub(super) fn judged(&mut self, name: u64, word: &str, can: bool, now: u64) {
        let Some(at) = self.weighing.iter().position(|w| w.0 == name) else { return };
        let (name, bytes, before) = self.weighing.swap_remove(at);
        let stayed = |k: &(u64, Vec<u8>, u64)| before || now >= k.2 + STAY;
        if now >= self.tried.1 + STAY {
            self.tried = (0, now);
        }
        match word {
            "1" => {
                // The oldest that have stayed, as many as it takes: all of them or none.
                let over = (self.bytes() + bytes.len()).saturating_sub(TAPE);
                let most = self.kept.len().saturating_sub(KEPT - 1);
                let (mut freed, mut go) = (0, 0);
                for k in &self.kept {
                    if (freed >= over && go >= most) || !stayed(k) {
                        break;
                    }
                    (freed, go) = (freed + k.1.len(), go + 1);
                }
                if freed < over || go < most {
                    self.forget.push(name);
                    return self.back(name, false);
                }
                self.forget.extend(self.kept.drain(..go).map(|k| k.0));
                self.kept.push_back((name, bytes, now));
                self.aside.remove(&name);
                self.full.remove(&name);
                self.fresh = true;
            }
            "2" if can => {
                let tries = self.full.entry(name).or_default();
                *tries += 1;
                let first = *tries == 1;
                let may = *tries <= 2 && (!first || before || self.tried.0 < TRIED);
                if may && self.kept.front().is_some_and(stayed) {
                    self.tried.0 += u32::from(first);
                    if let Some(k) = self.kept.pop_front() {
                        self.forget.push(k.0);
                        self.aside.entry(name).or_default().push((k.0, k.1));
                    }
                    match before {
                        true => self.again.push_front((name, bytes)),
                        false => self.tasting.push_front((name, bytes)),
                    }
                    self.fresh = true;
                } else {
                    self.back(name, true);
                }
            }
            _ if !can => {
                if before {
                    self.again.push_back((name, bytes));
                }
                self.back(name, false);
            }
            _ => {
                self.fresh |= before;
                self.back(name, true);
            }
        }
        if self.full.len() > TASTED {
            self.full.clear();
        }
    }

    /// The gift `name` is not kept: what was set aside for it comes back, to be judged anew
    /// before anything else; and, `tasted`, it is not asked for again.
    fn back(&mut self, name: u64, tasted: bool) {
        self.full.remove(&name);
        for gift in self.aside.remove(&name).unwrap_or_default().into_iter().rev() {
            self.again.push_front(gift);
            self.fresh = true;
        }
        if tasted {
            if self.tasted.len() >= TASTED {
                self.tasted.clear();
            }
            self.tasted.insert(name);
        }
    }

    /// This tab leaves the public loom: what strangers were sending is dropped. What the
    /// node kept it keeps.
    pub(super) fn left(&mut self) {
        (self.taking, self.tasting) = (Fetch::default(), VecDeque::new());
        (self.told, self.next, self.sent, self.has, self.heeded) = Default::default();
    }

    /// `link` is gone.
    pub(super) fn gone(&mut self, link: u32) {
        self.taking.gone(link);
        self.told.remove(&link);
        self.next.remove(&link);
        self.sent.remove(&link);
        self.has.remove(&link);
        self.heeded.remove(&link);
    }

    /// The names of the texts this person gave, a line each: what a profile keeps of them,
    /// beside what it gives the loom.
    pub(super) fn gave(&self) -> impl Iterator<Item = String> {
        self.gave.iter().map(|n| [GAVE, &sha::hex(&n.to_be_bytes())].concat())
    }

    /// The gifts a profile keeps, a line each: every one the node keeps or a new node has yet
    /// to judge anew. They are kept apart from a profile's other lines (they are many times
    /// larger, and change by themselves).
    pub fn lines(&self) -> Vec<String> {
        let kept = self.kept.iter().map(|k| &k.1);
        let before = self.weighing.iter().filter(|w| w.2).map(|w| &w.1);
        let aside = self.aside.values().flatten().map(|a| &a.1);
        let gifts = kept.chain(aside).chain(before).chain(self.again.iter().map(|a| &a.1));
        gifts.map(|g| [TAPED, &sha::hex(g)].concat()).collect()
    }

    /// A line a profile kept of the tape, as it starts: whether it was one.
    pub(super) fn line(&mut self, line: &str) -> bool {
        if let Some(hex) = line.strip_prefix(GAVE) {
            if let Ok(n) = u64::from_str_radix(hex, 16) {
                self.stale |= self.gave.len() < MINE && self.gave.insert(n);
            }
        } else if let Some(gift) = line.strip_prefix(TAPED).and_then(super::unhex) {
            let held: usize = self.again.iter().map(|a| a.1.len()).sum();
            let n = name(&gift);
            let sized = (5 + LEAST..=GIFT).contains(&gift.len());
            if sized && held + gift.len() <= TAPE && !self.holds(n) {
                self.again.push_back((n, gift));
            }
        } else {
            return false;
        }
        true
    }
}

impl Pool {
    /// The window gives the text `text` to the public tape: held for the node if it was not,
    /// and given from now on. Whether it was (it fits, there is room, and few enough are).
    pub(super) fn tape_give(&mut self, text: &str) -> bool {
        if !fits(text) {
            return false;
        }
        let l = &mut self.loom;
        l.text(text.as_bytes());
        let n = name(text.as_bytes());
        let t = &mut l.tape;
        if !l.names.contains(&n) || (t.gave.len() >= MINE && !t.gave.contains(&n)) {
            return false;
        }
        t.stale |= t.gave.insert(n);
        l.fresh = true;
        true
    }

    /// The window no longer gives the text named `hex`: this device stops offering it. Who
    /// took it keeps it.
    pub(super) fn tape_hold(&mut self, hex: &str) -> bool {
        let Ok(n) = u64::from_str_radix(hex, 16) else { return false };
        let who = self.signed();
        let l = &mut self.loom;
        if l.tape.gave.remove(&n) {
            (l.tape.stale, l.fresh) = (true, true);
            // At once: a link that asks for it in this same moment is sent nothing.
            l.tape.sign(&who, &l.names, &l.texts);
        }
        true
    }

    /// Whether `link` is a stranger's tab and this tab joins the public loom: the tape
    /// crosses no other link, either way.
    fn tape_crosses(&self, link: u32) -> bool {
        self.loom.public && self.peers.iter().any(|p| p.link == link && p.public)
    }

    /// `link` has the gift `name`, of `len` bytes: asked for, if it is new here, there is room
    /// for it and the links' shares are not used up; when they are not, else.
    pub(crate) fn tape_gave(&mut self, link: u32, name: u64, len: u32, now: u64) {
        if !self.tape_crosses(link) {
            return;
        }
        let t = &mut self.loom.tape;
        // What a link has it need not be told of.
        let has = t.has.entry(link).or_default();
        if has.len() < HAS {
            has.insert(name);
        }
        let fits = (5 + LEAST..=GIFT).contains(&(len as usize));
        if !fits || t.tasted.contains(&name) || t.holds(name) {
            return;
        }
        t.taking.later(link, name, len);
        self.tape_next(link, now);
    }

    /// Asks `link` for the next gift it offered that is still new here, while there is room
    /// and the links' shares last.
    fn tape_next(&mut self, link: u32, now: u64) {
        let t = &mut self.loom.tape;
        let waits = t.taking.waiting.get(&link).is_some_and(|w| !w.is_empty());
        if !waits || t.taking.coming.contains_key(&link) || !t.room(now) {
            return;
        }
        // The share is counted only for a gift that is asked for.
        let mut taking = std::mem::take(&mut t.taking);
        let wanted = |t: &Tape, n: u64| !t.tasted.contains(&n) && !t.holds(n);
        let coming: BTreeSet<u64> = taking.coming.values().map(|c| c.0).collect();
        let free = |w: &(u64, u32)| wanted(t, w.0) && !coming.contains(&w.0);
        let any = taking.waiting.get(&link).is_some_and(|w| w.iter().any(free));
        let next = match any && t.ask(link, now) {
            true => taking.next(link, now, |n| wanted(t, n)),
            false => None,
        };
        t.taking = taking;
        if let Some(name) = next {
            self.out.push(Act::Send(link, Msg::Take { name }));
        }
    }

    /// `link` asks for the gift `name`: sent, once, if this device told it of that gift and
    /// all links' share of what is sent lasts.
    pub(crate) fn tape_take(&mut self, link: u32, name: u64, now: u64) {
        if !self.tape_crosses(link) {
            return;
        }
        let l = &mut self.loom;
        let told = l.tape.told.get(&link).is_some_and(|t| t.contains(&name));
        let Some(gift) = l.tape.gift(name).filter(|_| told).cloned() else { return };
        // All links' share of what is sent, which no coming and going renews.
        let t = &mut l.tape;
        if now >= t.out.1 + STAY {
            t.out = (0, now);
        }
        if t.sent.get(&link).is_some_and(|s| s.contains(&name)) {
            return;
        }
        // Over the share: not sent now, and told again later, when there is share for it.
        if t.out.0 + gift.len() > SENT {
            t.told.entry(link).or_default().remove(&name);
            return;
        }
        t.sent.entry(link).or_default().insert(name);
        t.out.0 += gift.len();
        for (i, part) in gift.chunks(PART).enumerate() {
            let at = (i * PART) as u32;
            self.out.push(Act::Send(link, Msg::Gift { name, at, part: part.to_vec() }));
        }
        l.said.sent += gift.len() as u64;
    }

    /// A part of the gift `link` is sending. Whole and rightly named, it waits for the node's
    /// word; then the next gift the link offered is asked for.
    pub(crate) fn tape_gift(&mut self, link: u32, name: u64, at: u32, part: &[u8], now: u64) {
        if !self.tape_crosses(link) {
            return;
        }
        let l = &mut self.loom;
        let Some(done) = l.tape.taking.part(link, name, at, part, now) else { return };
        if let Some(gift) = done.filter(|g| self::name(g) == name) {
            l.said.got += gift.len() as u64;
            let t = &mut l.tape;
            if !t.tasted.contains(&name) && !t.holds(name) && t.tasting.len() < 2 * TASTING {
                t.tasting.push_back((name, gift));
            }
        }
        self.tape_next(link, now);
    }

    /// Each time the links are offered what is new: a link that never sent the gift it was
    /// asked for, or has gifts waiting and sends none, is asked for the next; and each
    /// stranger's tab not told for [`TELL`] ms is told of the gifts this device has (its
    /// person's, and those its node keeps) that it was not told of, [`TOLD`] at a time.
    pub(super) fn tape_tend(&mut self, now: u64) {
        let stalled = self.loom.tape.taking.stalled(now);
        let idle = self.loom.tape.taking.idle();
        for link in stalled.into_iter().chain(idle) {
            self.tape_next(link, now);
        }
        if !self.loom.public {
            return;
        }
        let who = self.signed();
        let l = &mut self.loom;
        l.tape.sign(&who, &l.names, &l.texts);
        let t = &mut l.tape;
        if now >= t.out.1 + STAY {
            t.out = (0, now);
        }
        // No gift is told of while the links' share of what is sent has no room for one.
        let share = t.out.0 + GIFT <= SENT;
        for p in self.peers.iter().filter(|p| share && p.open && p.public) {
            if now < t.next.get(&p.link).copied().unwrap_or(0) {
                continue;
            }
            let told = t.told.entry(p.link).or_default();
            let has = t.has.get(&p.link);
            let kept = t.kept.iter().map(|k| (k.0, k.1.len()));
            let mut said = 0;
            for (name, len) in t.mine.iter().map(|m| (m.0, m.1.len())).chain(kept) {
                let new = has.is_none_or(|h| !h.contains(&name));
                if said < TOLD && new && told.insert(name) {
                    self.out.push(Act::Send(p.link, Msg::Gave { name, len: len as u32 }));
                    said += 1;
                }
            }
            if said > 0 {
                t.next.insert(p.link, now + TELL);
            }
        }
    }
}
