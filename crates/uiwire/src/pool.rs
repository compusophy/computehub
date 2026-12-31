//! The mesh as Activity's Pool page hears it: one [`Event::Pool`](crate::Event::Pool) snapshot,
//! little-endian, a `str` a u32 length and UTF-8:
//!
//! ```text
//! u8 VERSION | u32 at (page ms) | str pairing | str code | u16 n, n device | u8 has job, job
//!         | str serve | str serving | u8 has answer, answer | str testing | u16 m, m bond
//!         | str key | u8 has colony, colony | u8 has loom, loom
//! device: str name | str kind | u16 cores | u32 ram_mb | u32 quota_mb | u8 gpu | u32 up_ms
//!         | u8 known | u16 workers | u16 busy | u32 chunks | u64 units | u32 rtt | u64 tx
//!         | u64 rx | u32 up | u32 down | str model | u32 tok | u32 ctx | u32 cpu1 | u32 cpun
//!         | u32 mem | u32 tested | u8 floor | str id
//! job:    str name | u8 mine | u32 total | u32 done | u32 queued | u32 steals | u32 requeued
//!         | u32 checked | u32 mismatched | u32 ms | u32 used | u32 busy | u16 m, m u32
//!         (chunks by device)
//! answer: str question | str by | str text | u8 done | u32 tok | str why
//! bond:   str name | str kind | str key | u8 state | u32 seen | u16 cores | u32 cpu1 | u32 cpun
//!         | u32 mem | u32 tested | u8 floor
//! colony: u8 on | u8 free | u16 cores | u16 m, m rung
//! rung:   bytes best | bytes owners | u16 k, k (str who | u32 finds | u64 gain)
//! loom:   u8 on | u8 free | u8 public | u8 share | u16 strangers | u16 cores | u64 bits
//!         | u64 counts
//!         | u32 judged | u32 learned
//!         | u64 steps | u64 sent | u64 got | u16 m, m (u64 name | u64 parent | str maker
//!         | u32 steps | u32 params | str method) | u16 k, k (str maker | u64 bits) | str wrote
//!         | u16 g, g u64 gave | u32 taped | u32 tape | u16 givers | u64 open_bits
//!         | u64 open_counts | u32 open_judged | u16 open_cards | u64 read | u32 read_judged
//!         | u64 open_read | u32 open_read_judged | u64 open_test | u32 open_tested
//!         | u32 gpu | u64 products | pair | two
//! pair:   str by | str why | u8 near | u8 own | u32 done | u32 all | u32 passes | u32 ms
//!         | 3 (u32 bytes | u64 node | u64 model | u64 pair): judged, tested, held
//! two:    str by | u16 n, n str more | str why | u8 busy | u16 n, n str page | 2 (str text | u32 tokens | u32 ms
//!         | u32 cuts | u32 backs | u32 mends | u32 left | str ran | u8 done): both,
//!         alone
//! ```
//!
//! Device 0 is this tab, the rest each linked tab in the order it joined. Counts (`chunks`,
//! `units`, `tx`, `rx`) are cumulative, so a reader takes rates from two snapshots; the others
//! are as they are now: 0 for what a device does not say (`ram_mb`, `quota_mb`, `up`, `down`),
//! `u32::MAX` for a link not yet measured (`rtt`).

use crate::{Out, Reader};

/// The format's version, a snapshot's first byte.
pub const VERSION: u8 = 20;
/// A linked device's [`Bond::state`]: not reached (its tab closed, or not found yet), being
/// reached (the link opening), here, or disconnected by this device (the link kept).
pub const OFFLINE: u8 = 0;
pub const CONNECTING: u8 = 1;
pub const ONLINE: u8 = 2;
/// Disconnected here: the link kept (key, secret, what the device last said), no connection
/// tried until Connect.
pub const OFF: u8 = 3;
/// An unknown round trip.
pub const UNKNOWN: u32 = u32::MAX;
/// Each device's canvas color, by its place in a snapshot (cycling): cyan here, then yellow,
/// magenta, green, red and blue, so a device looks the same wherever it is drawn.
pub const TINTS: [u8; 6] = [6, 3, 5, 2, 1, 4];

/// One snapshot: when, what pairing says (empty when nothing is pairing) and the code it shows,
/// the devices and the job; the model server this tab shares (empty: none) and what sharing
/// says (empty when it is well), the answer the pool's model is writing here or wrote last, and
/// what testing this device says (empty when no test runs).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snap {
    pub at: u32,
    pub pairing: String,
    pub code: String,
    pub devices: Vec<Device>,
    pub job: Option<Job>,
    pub serve: String,
    pub serving: String,
    pub answer: Option<Answer>,
    pub testing: String,
    pub bonds: Vec<Bond>,
    /// This device's own key (its DTLS fingerprint, the one its linked devices pinned; empty
    /// until a link has said it), so the two ends of a link can be compared.
    pub key: String,
    /// The colony as this device knows it, once it was wanted here or heard of on a link.
    pub colony: Option<Colony>,
    /// The loom on this device, once it was wanted here or heard of on a link.
    pub loom: Option<Loom>,
}

/// The loom on this device (the pool's `loom`): whether it runs now (someone wants it), is let
/// loose here, and the cores this device gives it; what its node last said: the bits its mix and
/// its counts alone spend on the text it judges by, that text's bytes, the bytes it learns from
/// and the steps of the card it is training; the bytes of cards sent and got on links; the
/// cards it keeps; and the bits each maker's cards saved it. And whether this tab joins the
/// public loom, and how many strangers' tabs it is linked to there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Loom {
    pub on: bool,
    pub free: bool,
    pub public: bool,
    /// Whether this device shares the text it holds with the devices linked to it.
    pub share: bool,
    pub strangers: u16,
    pub cores: u16,
    pub bits: u64,
    pub counts: u64,
    pub judged: u32,
    pub learned: u32,
    pub steps: u64,
    pub sent: u64,
    pub got: u64,
    pub cards: Vec<Card>,
    pub ledger: Vec<(String, u64)>,
    /// The last text the node was asked to write: how it began and what the node wrote after.
    pub wrote: String,
    /// The public tape here: the names of the texts this person gave to it; and of what
    /// others gave, the gifts this device's node keeps, their bytes, and how many givers'
    /// they are.
    pub gave: Vec<u64>,
    pub taped: u32,
    pub tape: u32,
    pub givers: u16,
    /// The open node, which reads by what every device has and nothing of this device's own:
    /// the bits its mix and its counts alone spend on the text every device holds out, that
    /// text's bytes, and the cards it keeps (all a stranger's tab is offered).
    pub open_bits: u64,
    pub open_counts: u64,
    pub open_judged: u32,
    pub open_cards: u16,
    /// The figures, as the window's clock last asked for them (0 before): the bits the
    /// node's weave spends reading the text it judges by, and the bytes read; and the open
    /// node's, on the text every device holds out.
    pub read: u64,
    pub read_judged: u32,
    pub open_read: u64,
    pub open_read_judged: u32,
    /// And the open node's on text it only tests on, which no device chooses anything by: the
    /// bits and the bytes (0 before).
    pub open_test: u64,
    pub open_tested: u32,
    /// This device's GPU beside its CPU: how many times faster it multiplies, in hundredths
    /// (0: it has none a program reaches; 100 or less: it has one, slower, and it is not
    /// used), and the matrix products it has made for the node's training.
    pub gpu: u32,
    pub products: u64,
    pub pair: Pair,
    pub two: Two,
}

/// The last text asked for as this device and a strong model write it together, and as that model
/// writes it alone: who the model is and where (empty: none was near), who the others are that
/// were asked for what may mend it, why it did not go on
/// (empty: it did), whether it is still at it, and how the pages this device set before it begin,
/// the nearest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Two {
    pub by: String,
    pub more: Vec<String>,
    pub why: String,
    pub busy: bool,
    pub pages: Vec<String>,
    pub both: Wrote,
    pub alone: Wrote,
}

/// A text written, its beginning first; the tokens the model wrote for it (those not kept too), in
/// how many ms; the times a token was not one the language allows and the times it was gone back
/// on; after it was run, the pieces of it written anew and those left out, and what came of running
/// it as it stands (empty: it was not run); and whether it is done.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wrote {
    pub text: String,
    pub tokens: u32,
    pub ms: u32,
    pub cuts: u32,
    pub backs: u32,
    pub mends: u32,
    pub left: u32,
    pub ran: String,
    pub done: bool,
}

/// This device's node beside a strong model: who reads for it (a model and its device; empty:
/// none yet), why it did not read the last text it was asked to (empty: it did), whether one
/// could read now (`near`), and whether this device's own texts may be read
/// too (`own`); the bytes of the texts read and of all there are to read, in how many passes of
/// the model and ms; and what they were read in: those cards are judged by that every device
/// has, those it is only tested on, and this device's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pair {
    pub by: String,
    pub why: String,
    pub near: bool,
    pub own: bool,
    pub done: u32,
    pub all: u32,
    pub passes: u32,
    pub ms: u32,
    pub judged: Read,
    pub tested: Read,
    pub held: Read,
}

/// Texts read: their bytes, and the bits spent on them by the node alone, by the model alone, and
/// by the two together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub bytes: u32,
    pub node: u64,
    pub model: u64,
    pub pair: u64,
}

/// A card a node keeps: its name, the card it grew from (0: nothing), who made it (their
/// device's id and, after a space, its name); a network's training steps and parameters, or a
/// method's text (empty for a network).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub name: u64,
    pub parent: u64,
    pub maker: String,
    pub steps: u32,
    pub params: u32,
    pub method: String,
}

/// The colony on this device (the pool's `colony`): whether it runs now (someone wants it), is
/// let loose here (it runs with no one watching), how many cores this device gives it, and each
/// rung of its ladder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Colony {
    pub on: bool,
    pub free: bool,
    pub cores: u16,
    pub rungs: Vec<Rung>,
}

/// A rung: its best packing as the program packs it in bytes (empty: none yet), whose each of its
/// circles is (a place in `finders`), and its finders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rung {
    pub best: Vec<u8>,
    pub owners: Vec<u8>,
    pub finders: Vec<Finder>,
}

/// Who bettered a rung: their device's id ([`Device::id`]) and, after a space, its name; how often,
/// and how much of the way from nothing to the best known that was, in millionths of a halving of
/// what is left.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Finder {
    pub who: String,
    pub finds: u32,
    pub gain: u64,
}

/// A device linked for good (kept for the profile, reached again whenever both are open): its
/// name and kind as it last said, its key (its pinned DTLS fingerprint), whether it is here
/// ([`ONLINE`]), when it was last here (Unix seconds; 0 never), and what it last said it has:
/// cores and what testing measured.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bond {
    pub name: String,
    pub kind: String,
    pub key: String,
    pub state: u8,
    pub seen: u32,
    pub cores: u16,
    pub cpu1: u32,
    pub cpun: u32,
    pub mem: u32,
    pub tested: u32,
    pub floor: bool,
}

/// A device of the pool: its name and kind, what it has (cores, RAM and storage the browser
/// grants in MB, a GPU it can compute on), how long it has been linked (ms), whether its key was
/// pinned before; its workers and how many are busy, the chunks it answered and their fuel; the
/// link's round trip (ms), bytes sent to it and heard from it, and the throughput last measured
/// each way (bytes a second); the model it shares (empty: none), its speed in tenths of a token
/// a second (0: not measured) and its context in tokens (0: unknown); what testing it measured,
/// none of it until then: its CPU's speed on one core and on all at once (mebibytes of SHA-256 a
/// second), the memory a tab could hold (MiB) and when (Unix seconds; 0: never tested), and
/// whether that memory is a floor (the test's own limit stopped it: "at least"); and the id its
/// finds carry (empty from an older tab). This tab's link figures are 0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub kind: String,
    pub cores: u16,
    pub ram_mb: u32,
    pub quota_mb: u32,
    pub gpu: bool,
    pub up_ms: u32,
    pub known: bool,
    pub workers: u16,
    pub busy: u16,
    pub chunks: u32,
    pub units: u64,
    pub rtt: u32,
    pub tx: u64,
    pub rx: u64,
    pub up: u32,
    pub down: u32,
    pub model: String,
    pub tok: u32,
    pub ctx: u32,
    pub cpu1: u32,
    pub cpun: u32,
    pub mem: u32,
    pub tested: u32,
    pub floor: bool,
    pub id: String,
}

/// The job on the pool: the program, whether this tab started it, its chunks in all, answered and
/// waiting; how often a device took chunks from the queue and how many came back to it (a worker
/// or a link gone); answers replayed here to check them and those that differed; ms since it
/// started; for a job helped, how many of the answers here its tab used (the first for their
/// chunk: the rest were taken back and answered there first) and the ms from its start to the
/// last answer here (how long this tab was busy with it); and the chunks each device answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Job {
    pub name: String,
    pub mine: bool,
    pub total: u32,
    pub done: u32,
    pub queued: u32,
    pub steals: u32,
    pub requeued: u32,
    pub checked: u32,
    pub mismatched: u32,
    pub ms: u32,
    pub used: u32,
    pub busy: u32,
    pub per: Vec<u32>,
}

/// An answer from the pool's model: the question, the device whose model answers, what it wrote
/// so far, whether it is done, its speed (tenths of a token a second) and, if it failed, why.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub question: String,
    pub by: String,
    pub text: String,
    pub done: bool,
    pub tok: u32,
    pub why: String,
}

impl Snap {
    pub fn encode(&self) -> Vec<u8> {
        let mut o = Out(Vec::new());
        o.u8(VERSION).u32(self.at).str(&self.pairing).str(&self.code);
        o.u16(self.devices.len() as u16);
        for d in &self.devices {
            o.str(&d.name).str(&d.kind).u16(d.cores).u32(d.ram_mb).u32(d.quota_mb);
            o.u8(d.gpu.into()).u32(d.up_ms).u8(d.known.into()).u16(d.workers).u16(d.busy);
            o.u32(d.chunks).u64(d.units).u32(d.rtt).u64(d.tx).u64(d.rx).u32(d.up).u32(d.down);
            o.str(&d.model).u32(d.tok).u32(d.ctx).u32(d.cpu1).u32(d.cpun).u32(d.mem).u32(d.tested);
            o.u8(d.floor.into()).str(&d.id);
        }
        o.u8(self.job.is_some().into());
        if let Some(j) = &self.job {
            o.str(&j.name).u8(j.mine.into()).u32(j.total).u32(j.done).u32(j.queued);
            o.u32(j.steals).u32(j.requeued).u32(j.checked).u32(j.mismatched);
            o.u32(j.ms).u32(j.used).u32(j.busy);
            j.per.iter().fold(o.u16(j.per.len() as u16), |o, n| o.u32(*n));
        }
        o.str(&self.serve).str(&self.serving).u8(self.answer.is_some().into());
        if let Some(a) = &self.answer {
            o.str(&a.question).str(&a.by).str(&a.text).u8(a.done.into()).u32(a.tok).str(&a.why);
        }
        o.str(&self.testing).u16(self.bonds.len() as u16);
        for b in &self.bonds {
            o.str(&b.name).str(&b.kind).str(&b.key).u8(b.state).u32(b.seen).u16(b.cores);
            o.u32(b.cpu1).u32(b.cpun).u32(b.mem).u32(b.tested).u8(b.floor.into());
        }
        o.str(&self.key).u8(self.colony.is_some().into());
        if let Some(c) = &self.colony {
            o.u8(c.on.into()).u8(c.free.into()).u16(c.cores).u16(c.rungs.len() as u16);
            for r in &c.rungs {
                o.bytes(&r.best).bytes(&r.owners).u16(r.finders.len() as u16);
                r.finders.iter().for_each(|f| _ = o.str(&f.who).u32(f.finds).u64(f.gain));
            }
        }
        o.u8(self.loom.is_some().into());
        if let Some(l) = &self.loom {
            o.u8(l.on.into()).u8(l.free.into()).u8(l.public.into()).u8(l.share.into());
            o.u16(l.strangers);
            o.u16(l.cores).u64(l.bits).u64(l.counts);
            o.u32(l.judged).u32(l.learned).u64(l.steps).u64(l.sent).u64(l.got);
            o.u16(l.cards.len() as u16);
            for c in &l.cards {
                o.u64(c.name).u64(c.parent).str(&c.maker).u32(c.steps).u32(c.params);
                o.str(&c.method);
            }
            o.u16(l.ledger.len() as u16);
            l.ledger.iter().for_each(|(maker, bits)| _ = o.str(maker).u64(*bits));
            o.str(&l.wrote);
            o.u16(l.gave.len() as u16);
            l.gave.iter().for_each(|n| _ = o.u64(*n));
            o.u32(l.taped).u32(l.tape).u16(l.givers);
            o.u64(l.open_bits).u64(l.open_counts).u32(l.open_judged).u16(l.open_cards);
            o.u64(l.read).u32(l.read_judged).u64(l.open_read).u32(l.open_read_judged);
            o.u64(l.open_test).u32(l.open_tested);
            o.u32(l.gpu).u64(l.products);
            let p = &l.pair;
            o.str(&p.by).str(&p.why).u8(p.near.into()).u8(p.own.into());
            o.u32(p.done).u32(p.all).u32(p.passes).u32(p.ms);
            for r in [p.judged, p.tested, p.held] {
                o.u32(r.bytes).u64(r.node).u64(r.model).u64(r.pair);
            }
            let t = &l.two;
            o.str(&t.by).u16(t.more.len() as u16);
            t.more.iter().for_each(|m| _ = o.str(m));
            o.str(&t.why).u8(t.busy.into()).u16(t.pages.len() as u16);
            t.pages.iter().for_each(|p| _ = o.str(p));
            for w in [&t.both, &t.alone] {
                o.str(&w.text).u32(w.tokens).u32(w.ms).u32(w.cuts).u32(w.backs);
                o.u32(w.mends).u32(w.left).str(&w.ran).u8(w.done.into());
            }
        }
        o.0
    }

    /// One snapshot, or `None` if the bytes are malformed, trailing or of another version.
    pub fn decode(b: &[u8]) -> Option<Snap> {
        let mut r = Reader(b);
        r.u8().filter(|v| *v == VERSION)?;
        let (at, pairing, code) = (r.u32()?, r.str()?, r.str()?);
        let mut devices = Vec::new();
        for _ in 0..r.u16()? {
            devices.push(Device {
                name: r.str()?,
                kind: r.str()?,
                cores: r.u16()?,
                ram_mb: r.u32()?,
                quota_mb: r.u32()?,
                gpu: r.bool()?,
                up_ms: r.u32()?,
                known: r.bool()?,
                workers: r.u16()?,
                busy: r.u16()?,
                chunks: r.u32()?,
                units: r.u64()?,
                rtt: r.u32()?,
                tx: r.u64()?,
                rx: r.u64()?,
                up: r.u32()?,
                down: r.u32()?,
                model: r.str()?,
                tok: r.u32()?,
                ctx: r.u32()?,
                cpu1: r.u32()?,
                cpun: r.u32()?,
                mem: r.u32()?,
                tested: r.u32()?,
                floor: r.bool()?,
                id: r.str()?,
            });
        }
        let job = match r.bool()? {
            false => None,
            true => Some(Job {
                name: r.str()?,
                mine: r.bool()?,
                total: r.u32()?,
                done: r.u32()?,
                queued: r.u32()?,
                steals: r.u32()?,
                requeued: r.u32()?,
                checked: r.u32()?,
                mismatched: r.u32()?,
                ms: r.u32()?,
                used: r.u32()?,
                busy: r.u32()?,
                per: (0..r.u16()?).map(|_| r.u32()).collect::<Option<_>>()?,
            }),
        };
        let (serve, serving) = (r.str()?, r.str()?);
        let answer = match r.bool()? {
            false => None,
            true => Some(Answer {
                question: r.str()?,
                by: r.str()?,
                text: r.str()?,
                done: r.bool()?,
                tok: r.u32()?,
                why: r.str()?,
            }),
        };
        let testing = r.str()?;
        let mut bonds = Vec::new();
        for _ in 0..r.u16()? {
            bonds.push(Bond {
                name: r.str()?,
                kind: r.str()?,
                key: r.str()?,
                state: r.u8()?,
                seen: r.u32()?,
                cores: r.u16()?,
                cpu1: r.u32()?,
                cpun: r.u32()?,
                mem: r.u32()?,
                tested: r.u32()?,
                floor: r.bool()?,
            });
        }
        let key = r.str()?;
        let colony = match r.bool()? {
            false => None,
            true => {
                let (on, free, cores) = (r.bool()?, r.bool()?, r.u16()?);
                let rungs = (0..r.u16()?).map(|_| Rung::get(&mut r)).collect::<Option<_>>()?;
                Some(Colony { on, free, cores, rungs })
            }
        };
        let loom = match r.bool()? {
            false => None,
            true => Some(Loom::get(&mut r)?),
        };
        #[rustfmt::skip]
        let snap = Snap { at, pairing, code, devices, job, serve, serving, answer, testing, bonds,
            key, colony, loom };
        r.0.is_empty().then_some(snap)
    }
}

impl Loom {
    fn get(r: &mut Reader<'_>) -> Option<Loom> {
        let (on, free, public, share) = (r.bool()?, r.bool()?, r.bool()?, r.bool()?);
        let strangers = r.u16()?;
        let cores = r.u16()?;
        let (bits, counts, judged, learned) = (r.u64()?, r.u64()?, r.u32()?, r.u32()?);
        let (steps, sent, got) = (r.u64()?, r.u64()?, r.u64()?);
        let card = |r: &mut Reader<'_>| {
            let (name, parent, maker) = (r.u64()?, r.u64()?, r.str()?);
            Some(Card { name, parent, maker, steps: r.u32()?, params: r.u32()?, method: r.str()? })
        };
        let cards = (0..r.u16()?).map(|_| card(r)).collect::<Option<_>>()?;
        let ledger = (0..r.u16()?).map(|_| Some((r.str()?, r.u64()?))).collect::<Option<_>>()?;
        let wrote = r.str()?;
        let gave = (0..r.u16()?).map(|_| r.u64()).collect::<Option<_>>()?;
        let (taped, tape, givers) = (r.u32()?, r.u32()?, r.u16()?);
        let (open_bits, open_counts) = (r.u64()?, r.u64()?);
        let (open_judged, open_cards) = (r.u32()?, r.u16()?);
        let (read, read_judged, open_read, open_read_judged) =
            (r.u64()?, r.u32()?, r.u64()?, r.u32()?);
        let (open_test, open_tested) = (r.u64()?, r.u32()?);
        let (gpu, products) = (r.u32()?, r.u64()?);
        let (by, why, near, own) = (r.str()?, r.str()?, r.bool()?, r.bool()?);
        let (done, all, passes, ms) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        let mut kind =
            || Some(Read { bytes: r.u32()?, node: r.u64()?, model: r.u64()?, pair: r.u64()? });
        let (of, tested, held) = (kind()?, kind()?, kind()?);
        let pair = Pair { by, why, near, own, done, all, passes, ms, judged: of, tested, held };
        let by = r.str()?;
        let more = (0..r.u16()?).map(|_| r.str()).collect::<Option<_>>()?;
        let (why, busy) = (r.str()?, r.bool()?);
        let pages = (0..r.u16()?).map(|_| r.str()).collect::<Option<_>>()?;
        let mut wrote_ = || {
            let (text, tokens, ms) = (r.str()?, r.u32()?, r.u32()?);
            let (cuts, backs, mends, left) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
            let (ran, done) = (r.str()?, r.bool()?);
            Some(Wrote { text, tokens, ms, cuts, backs, mends, left, ran, done })
        };
        let two = Two { by, more, why, busy, pages, both: wrote_()?, alone: wrote_()? };
        #[rustfmt::skip]
        let loom = Loom { on, free, public, share, strangers, cores, bits, counts, judged, learned,
            steps, sent, got, cards, ledger, wrote, gave, taped, tape, givers, open_bits,
            open_counts, open_judged, open_cards, read, read_judged, open_read, open_read_judged,
            open_test, open_tested, gpu, products, pair, two };
        Some(loom)
    }
}

impl Rung {
    fn get(r: &mut Reader<'_>) -> Option<Rung> {
        let (best, owners, n) = (r.bytes()?.to_vec(), r.bytes()?.to_vec(), r.u16()?);
        let finder = |_| Some(Finder { who: r.str()?, finds: r.u32()?, gain: r.u64()? });
        Some(Rung { best, owners, finders: (0..n).map(finder).collect::<Option<_>>()? })
    }
}
