//! This device's node beside a strong model ([`loom::pair`]): which of the texts it holds out
//! are read by a model that this tab, or a device linked to it and its person's, shares; what
//! came of them; and what the node then said of the two together.
//!
//! The device asks, a text at a time, while a window shows the loom: the texts every device
//! holds out, and, only where its person said so (`read on`, asked for anew each time the page
//! loads), those of its own. It never waits: its node reads, trains and judges as if no model
//! were there, and a text whose lists have not come is left out of the figures, which say how
//! many bytes they are of. A stranger's device is neither asked nor answered, and what a
//! model said reaches the device's own node alone, never the open one that strangers hear.

use std::collections::BTreeMap;

use loom::pair::{FORM, Lists, said_from};
use loom::tape::{CHUNK, Use, role};
use uiwire::pool::Read;

use super::name;
use crate::msg::Msg;
use crate::pool::{Act, Pool, dec};

/// The bytes read of each kind of text: enough of them once they reach this.
const HELD: usize = 5000;
/// The most bytes of the lists of one text, and of them in one line to the node.
const LISTS: usize = 4 << 20;
const LINE: usize = 192 << 10;
/// The ms a device that reads for this one is waited on, hearing nothing (it says something
/// every [`crate::model::read::ALIVE`]), and those until one that said nothing is asked again.
const SILENT: u64 = 20_000;
const QUIET: u64 = 600_000;
/// The ms until a text that was not read is asked for again: twice as long each time it fails
/// anew, up to eight times this. (A server started again is found within the first of them.)
const AGAIN: u64 = 60_000;
/// The most characters shown of why a text was not read.
const WHY: usize = 80;
/// The ms a reader whose lists are here is waited for once it is gone, before another begins
/// them all again.
const AWAY: u64 = 60_000;

/// A chunk of the texts held here that a node holds out: its name, the text it is of, where it
/// begins there and its length; whether every device has it; whether cards are judged by it, or
/// nothing is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chunk {
    name: u64,
    text: usize,
    at: usize,
    len: usize,
    common: bool,
    judged: bool,
}

/// A text being read for this device: by whom (a link; 0: here), the ask's name, the text's,
/// whether every device has it, its records so far, the bytes of it they say, and when
/// something was last heard.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Asking {
    link: u32,
    ask: u32,
    name: u64,
    common: bool,
    records: Vec<u8>,
    /// The bytes of text the whole tokens of the records say, and where those tokens end.
    read: usize,
    whole: usize,
    heard: u64,
}

/// What a model said of a text: its records, what it alone spent on the text (in 2,048ths of a
/// nat), its passes and their ms.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Got {
    records: Vec<u8>,
    nats: u64,
    passes: u32,
    ms: u32,
}

/// Who reads: the device (its id; empty: this one), the model, and the two as a window says them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct By {
    id: String,
    pub(super) model: String,
    pub(super) said: String,
}

/// The pair here: whether this device's own texts may be read too; the chunks held out of the
/// first `mapped` texts; the text being read; whose lists these are, a number that is another
/// for another reader, when that one was last here, and the lists; how far the node was given
/// each; the devices that did not answer (each with the model it then shared, and when); how often
/// each text failed since one was last read and when it did last, and why that was; the last
/// ask; and what the node said: of the texts it judges by, of those it is
/// only tested on, of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Voice {
    pub own: bool,
    chunks: Vec<Chunk>,
    mapped: usize,
    asking: Option<Asking>,
    by: By,
    number: u32,
    here: u64,
    lists: BTreeMap<u64, Got>,
    fed: BTreeMap<u64, usize>,
    silent: BTreeMap<u32, (String, u64)>,
    failed: BTreeMap<u64, (u8, u64)>,
    why: String,
    last: u32,
    said: [Read; 3],
}

impl Voice {
    /// A node starts: it is given every list again.
    pub(super) fn rest(&mut self) {
        self.fed.clear();
    }

    /// The chunks to be read, in turn: of each kind the first by name, until they hold [`HELD`].
    fn wanted(&self) -> Vec<Chunk> {
        let mut out = Vec::new();
        for (common, judged) in [(true, true), (true, false), (false, true), (false, false)] {
            let mut held = 0;
            let kind = |c: &&Chunk| c.common == common && c.judged == judged;
            for c in self.chunks.iter().filter(kind).filter(|_| common || self.own) {
                if held < HELD {
                    out.push(*c);
                }
                held += c.len;
            }
        }
        out
    }

    /// What the node is given next of the lists: a word of its line ([`loom::member`]).
    pub(super) fn serve(&mut self, line: &mut String) {
        let fed = |fed: &BTreeMap<u64, usize>, n: &u64| fed.get(n).copied().unwrap_or(0);
        let left = |l: &(&u64, &Got)| fed(&self.fed, l.0) < l.1.records.len();
        // (One begun is given whole before another: the node takes in one at a time.)
        let begun = self.lists.iter().find(|l| left(l) && fed(&self.fed, l.0) > 0);
        let next = begun.or_else(|| self.lists.iter().find(left));
        let Some((name, got)) = next else { return };
        let at = fed(&self.fed, name);
        let part = &got.records[at..got.records.len().min(at + LINE)];
        line.push_str(" m");
        for n in [self.number.into(), *name, got.nats, got.records.len() as u64, at as u64] {
            dec(line, n);
            line.push(',');
        }
        line.push_str(&sha::hex(part));
        self.fed.insert(*name, at + part.len());
    }

    /// What the node said of the pair (`v`: whose lists, then for each kind of text its bytes and
    /// the bits spent on it by the node, by the model and by both): heeded if it is of these.
    pub(super) fn heard(&mut self, said: &str) {
        let n: Vec<u64> = said.split(',').map(|n| n.parse().unwrap_or(0)).collect();
        if n.len() != 13 || n[0] != u64::from(self.number) {
            return;
        }
        for (r, n) in self.said.iter_mut().zip(n[1..].chunks_exact(4)) {
            let bytes = n[0].min(u32::MAX.into()) as u32;
            *r = Read { bytes, node: n[1], model: n[2], pair: n[3] };
        }
    }

    /// Whether these lists are what `by` read.
    fn these(&self, by: &By) -> bool {
        (&by.id, &by.model) == (&self.by.id, &self.by.model)
    }

    /// `link` is gone.
    pub(super) fn gone(&mut self, link: u32) {
        self.silent.remove(&link);
        self.asking.take_if(|a| a.link == link);
    }
}

impl super::Loom {
    /// Whether `text` is one every device has: a chunk of the seed's that nodes hold out.
    pub(crate) fn common(&mut self, text: &[u8]) -> bool {
        self.map();
        let name = name(text);
        self.voice.chunks.iter().any(|c| c.common && c.name == name)
    }

    /// Finds what is held out of the texts that came since it last looked.
    fn map(&mut self) {
        let v = &mut self.voice;
        if v.mapped == self.texts.len() {
            return;
        }
        for (i, text) in self.texts.iter().enumerate().skip(v.mapped) {
            let common = self.names.get(i).is_some_and(|n| self.seeds.contains(n));
            for (k, chunk) in text.chunks(CHUNK).enumerate() {
                let name = loom::tape::name(chunk);
                let judged = role(name) == Use::Judge;
                // (A chunk cut inside a letter is no text a model can be given.)
                let whole = role(name) != Use::Learn && std::str::from_utf8(chunk).is_ok();
                if whole && !v.chunks.iter().any(|c| c.name == name) {
                    let (at, len) = (k * CHUNK, chunk.len());
                    v.chunks.push(Chunk { name, text: i, at, len, common, judged });
                }
            }
        }
        v.chunks.sort_by_key(|c| c.name);
        v.mapped = self.texts.len();
    }
}

impl Pool {
    /// Who could read for this device now: this tab's own model, or one shared by a device of
    /// its person's that has not gone silent; the one whose lists are here first, then the
    /// fastest. Each with its link.
    pub(super) fn readers(&self, now: u64) -> Vec<(u32, By)> {
        let v = &self.loom.voice;
        let mut out = Vec::new();
        if !self.shared.model.is_empty() {
            let model = self.shared.model.clone();
            let said = [&model, " on this device"].concat();
            out.push((self.shared.tok, 0, By { id: String::new(), model, said }));
        }
        for p in self.peers.iter().filter(|p| !p.public && !p.info.model.is_empty()) {
            let (model, id) = (p.info.model.clone(), p.info.id.clone());
            if v.silent.get(&p.link).is_none_or(|s| s.0 != model || now >= s.1 + QUIET) {
                let said = [&model, " on ", &p.info.name].concat();
                out.push((p.info.tok, p.link, By { id, model, said }));
            }
        }
        out.sort_by_key(|(tok, _, by)| (!v.these(by), std::cmp::Reverse(*tok)));
        out.into_iter().map(|(_, link, by)| (link, by)).collect()
    }

    /// Whether this device's own texts may be read too, from now. Once they may not, the one
    /// being read is given up where it is read too.
    pub(crate) fn pair_own(&mut self, on: bool, now: u64) {
        self.loom.voice.own = on;
        if !on {
            self.two_own(now);
        }
        let own = |a: &mut Asking| !on && !a.common;
        if let Some(Asking { link, ask, .. }) = self.loom.voice.asking.take_if(own) {
            self.pair_ask(link, ask, Vec::new(), now);
        }
    }

    /// Asks link `link` (0: this tab's own model) to read `text`, or no more (none).
    fn pair_ask(&mut self, link: u32, ask: u32, text: Vec<u8>, now: u64) {
        match link {
            0 => self.read(0, FORM, ask, text, now),
            _ => self.out.push(Act::Send(link, Msg::Read { form: FORM, ask, text })),
        }
    }

    /// Each second: a device that reads for this one and says nothing is given up, and the next
    /// text is asked for, while a window shows the loom and a node here can use what comes.
    pub(crate) fn pair_tend(&mut self, now: u64) {
        let v = &mut self.loom.voice;
        if let Some(a) = v.asking.take_if(|a| now >= a.heard + SILENT) {
            // (A tab from before this was built drops the ask without a word.)
            let peer = self.peers.iter().find(|p| p.link == a.link);
            let model = peer.map_or(String::new(), |p| p.info.model.clone());
            self.loom.voice.silent.insert(a.link, (model, now));
        }
        let first = self.readers(now).into_iter().next();
        let v = &mut self.loom.voice;
        let other = !first.as_ref().is_some_and(|f| v.these(&f.1));
        if !other {
            v.here = now;
        }
        let watched = self.loom.watched.is_some_and(|t| now < t + super::WATCHED);
        let able = watched && self.loom.seeded && self.loom_given() > 0;
        let Some((link, by)) = first.filter(|_| able && self.loom.voice.asking.is_none()) else {
            return;
        };
        self.loom.map();
        let v = &mut self.loom.voice;
        if other && !v.lists.is_empty() && now < v.here + AWAY {
            return;
        }
        let rested = |(n, at): &(u8, u64)| now >= at + (AGAIN << (n - 1).min(3));
        let lacks = |v: &Voice, c: &Chunk| {
            !v.lists.contains_key(&c.name) && v.failed.get(&c.name).is_none_or(rested)
        };
        let Some(mut next) = v.wanted().into_iter().find(|c| lacks(v, c)) else { return };
        if other {
            // Its lists are not to be read with the last one's.
            v.number += 1;
            (v.by, v.said, v.here) = (by, Default::default(), now);
            v.lists.clear();
            v.fed.clear();
            v.failed.clear();
            v.why.clear();
            let Some(first) = v.wanted().into_iter().next() else { return };
            next = first;
        }
        let Some(text) = self.loom.texts.get(next.text) else { return };
        let text = text[next.at..next.at + next.len].to_vec();
        v.last += 1;
        let (ask, name, common) = (v.last, next.name, next.common);
        let records = Vec::new();
        let (read, whole) = (0, 0);
        v.asking = Some(Asking { link, ask, name, common, records, read, whole, heard: now });
        self.pair_ask(link, ask, text, now);
    }

    /// Records of the text asked for as `ask`, from byte `at` of them on, from link `link`.
    pub(crate) fn pair_chances(&mut self, link: u32, ask: u32, at: u32, part: &[u8], now: u64) {
        let v = &mut self.loom.voice;
        let Some(a) = v.asking.as_mut().filter(|a| a.link == link && a.ask == ask) else { return };
        a.heard = now;
        if at as usize == a.records.len() && a.records.len() + part.len() <= LISTS {
            a.records.extend_from_slice(part);
            // (Only what came since the last whole token is read: a device that sends its
            // records a byte at a time costs this one no more than one that sends them at once.)
            let (more, whole) = said_from(&a.records, a.whole);
            (a.read, a.whole) = (a.read + more, whole);
        }
    }

    /// The text asked for as `ask` is read, or will not be (`why`), says link `link`: what its
    /// model alone spent on it, in how many passes and ms. Lists that are not whole are none.
    pub(crate) fn pair_spent(
        &mut self,
        link: u32,
        ask: u32,
        nats: u64,
        (passes, ms): (u32, u32),
        why: &str,
        now: u64,
    ) {
        let v = &mut self.loom.voice;
        let Some(a) = v.asking.take_if(|a| a.link == link && a.ask == ask) else { return };
        let len = v.chunks.iter().find(|c| c.name == a.name).map_or(0, |c| c.len);
        let whole = Lists::read(&a.records, len).is_ok();
        if why.is_empty() && whole && !a.records.is_empty() {
            v.lists.insert(a.name, Got { records: a.records, nats, passes, ms });
            // (Whatever failed may be tried anew: that model reads.)
            v.failed.clear();
            v.why.clear();
            return self.pair_tend(now);
        }
        let (n, at) = v.failed.entry(a.name).or_default();
        (*n, *at) = (n.saturating_add(1), now);
        v.why = match why {
            "" => "What it sent of a text was not whole".into(),
            why => why.chars().take(WHY).collect(),
        };
    }

    /// The pair as the loom's window shows it.
    pub(super) fn pair_shown(&self, now: u64) -> uiwire::pool::Pair {
        let v = &self.loom.voice;
        let size = |c: &Chunk| c.len as u32;
        let wanted = v.wanted();
        // (A long text on a slow device takes minutes: what has come of it counts.)
        let read = |c: &Chunk| match &v.asking {
            _ if v.lists.contains_key(&c.name) => size(c),
            Some(a) if a.name == c.name => size(c).min(a.read as u32),
            _ => 0,
        };
        let near = !self.readers(now).is_empty();
        let [judged, tested, own] = v.said;
        uiwire::pool::Pair {
            by: if v.lists.is_empty() && v.asking.is_none() {
                String::new()
            } else {
                v.by.said.clone()
            },
            near,
            own: v.own,
            done: wanted.iter().map(read).sum(),
            all: wanted.iter().map(size).sum(),
            why: v.why.clone(),
            passes: v.lists.values().fold(0, |n, g| n.saturating_add(g.passes)),
            ms: v.lists.values().fold(0, |n, g| n.saturating_add(g.ms)),
            judged,
            tested,
            held: own,
        }
    }
}

#[cfg(test)]
impl Voice {
    /// As though a model had read every text held out here, for tests: it thought each byte as
    /// likely as not.
    pub(super) fn all_read(&mut self, texts: &[Vec<u8>]) {
        (self.own, self.number) = (true, self.number + 1);
        for c in &self.chunks {
            let text = &texts[c.text][c.at..c.at + c.len];
            let one = |b: &u8| {
                let places = loom::pair::Place::along(&[(&[*b], 0.5)], &[*b], 0.0);
                loom::pair::record(&places, &[])
            };
            let records = text.iter().flat_map(one).collect();
            self.lists.insert(c.name, Got { records, nats: 9, passes: 1, ms: 1 });
        }
    }
}

#[cfg(test)]
mod tests;
