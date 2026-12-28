//! This device and a strong model write a text together ([`loom::two`]), beside what that model
//! writes alone: what the loom's window shows when a text is asked for and a device of its
//! person's shares a model.
//!
//! The device finds the pages nearest what was typed among the texts it holds: those every device
//! has, and its own only where its person said so (the same switch the reading beside a model
//! goes by). They are set before the model, which writes a run of tokens at a time; the device
//! goes along each and says how many stand. A program that is whole it runs, and has the model
//! write anew what is wrong with it ([`loom::mend`]): that model and any other that a device of
//! this person's shares, all at once, each going through its own likeliest ways; the first that
//! helps is what the others go on from, and none is told of another. Then the first model is asked
//! for the same text with none of that. A stranger's device is neither asked nor answered, and a gift of the public tape is
//! never set before a model: what a stranger wrote is for a node to count, not for a model to
//! follow.

use loom::mend::{Ask, Mend, says, wrong};
use loom::pages::{cut, fit, nearest};
use loom::two::{BEGUN, FORM, Next, PAGES, Two, first, program, prompt, unpack};
use uiwire::pool;

use crate::model::run::NONE;
use crate::msg::Msg;
use crate::pool::{Act, Peer, Pool};

/// The ms the device that shares the model is waited on, hearing nothing (it says something
/// every [`crate::model::read::ALIVE`]).
const SILENT: u64 = 20_000;
/// The most characters shown of how a page begins, and of why nothing came.
const NAME: usize = 48;
const WHY: usize = 80;

/// A text being written: the device whose model writes it, the models at it now (that one, until a
/// program is mended), whether it is the model's alone, whether a model was shown a text of this device's own, how it begins and what is
/// set before that, the program it came to, what was spent on it by those at it no more, and when
/// it was begun.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Job {
    link: u32,
    hands: Vec<Hand>,
    alone: bool,
    own: bool,
    begin: String,
    front: String,
    /// The one device that may be shown this device's own pages (the first asked to write, as
    /// the switch that lets them be read says), and what every other is shown in their place:
    /// the nearest pages every device holds.
    first: u32,
    open: String,
    mend: Option<Box<Mend>>,
    past: Spent,
    began: u64,
}

/// A model at a text: on which link (0: this tab's own), the ask's name, what it wrote for that,
/// what that is to mend, and when it was last heard of.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Hand {
    link: u32,
    ask: u32,
    two: Two,
    on: Option<Ask>,
    heard: u64,
}

/// A device that shares a model, as one text goes: its link, that model, how many servers this
/// device had named (for its own: one named since is another), which of the models it is (two
/// devices may have the same), who it is to a person, and whether it is asked to mend.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Helper {
    link: u32,
    model: String,
    named: u32,
    kind: usize,
    said: String,
    mends: bool,
}

/// What a text took so far: the model's tokens, and the times one was refused and gone back on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Spent {
    tokens: u32,
    cuts: u32,
    backs: u32,
}

impl Spent {
    fn and(self, two: &Two) -> Spent {
        Spent {
            tokens: self.tokens + two.wrote as u32,
            cuts: self.cuts + two.cuts,
            backs: self.backs + two.backs,
        }
    }
}

impl Job {
    fn spent(&self) -> Spent {
        self.hands.iter().fold(self.past, |all, h| all.and(&h.two))
    }

    /// The hand at `at` is at it no more.
    fn drop(&mut self, at: usize) -> Hand {
        let hand = self.hands.remove(at);
        self.past = self.past.and(&hand.two);
        hand
    }
}

/// The text being written and the devices that may be asked, as `Pool::readers` has them (the
/// first writes it), why the one that wrote it is not among them any more, and why what stands
/// goes no further; the last ask, and what the window shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Duet {
    job: Option<Job>,
    helpers: Vec<Helper>,
    lost: String,
    why: String,
    last: u32,
    pub shown: pool::Two,
}

impl Duet {
    /// `job` is written no further: a program that was to be mended is whole as it is.
    fn left(&mut self, job: &Job) {
        self.shown.busy = false;
        self.shown.both.done |= job.mend.is_some();
    }

    /// Link `link` is asked to mend no more, and nothing at all if it is `gone`; and its model is
    /// counted on no more, if no other has it.
    fn without(&mut self, link: u32, gone: bool) {
        let Some(at) = self.helpers.iter().position(|h| h.link == link) else { return };
        let kind = self.helpers[at].kind;
        self.helpers[at].mends = false;
        if gone {
            self.helpers.remove(at);
        }
        let mend = self.job.as_mut().and_then(|j| j.mend.as_mut());
        let any = self.helpers.iter().any(|h| h.kind == kind && h.mends);
        if let Some(mend) = mend.filter(|_| !any) {
            mend.gone(kind);
        }
    }
}

/// What a page is called: how its first line begins, without a comment's mark.
fn called(page: &str) -> String {
    let line = page.trim_start().lines().next().unwrap_or("");
    let line = line.trim_start_matches(['/', '#', '*', ' ']);
    let mut name: String = line.chars().filter(|c| !c.is_control()).take(NAME).collect();
    if line.chars().count() > NAME {
        name.push('\u{2026}');
    }
    name
}

impl Pool {
    /// The window asks for a text that begins with `begin` (cut to what a model is given):
    /// written with the model of a device of this person's, if one is near, then by that model
    /// alone.
    pub(super) fn two_write(&mut self, begin: &str, now: u64) {
        let begin = first(begin, BEGUN);
        let mut helpers: Vec<Helper> = Vec::new();
        let mut kinds = 0;
        for (link, by) in self.readers(now) {
            let known = helpers.iter().find(|h| h.model == by.model).map(|h| h.kind);
            let kind = known.unwrap_or(kinds);
            kinds += usize::from(known.is_none());
            let named = self.shared.named;
            let (model, said) = (by.model, by.said);
            helpers.push(Helper { link, model, named, kind, said, mends: true });
        }
        let Some(Helper { link, said, .. }) = helpers.first().cloned() else { return };
        let own = self.loom.voice.own;
        let l = &self.loom;
        let seed = |i: usize| l.names.get(i).is_some_and(|n| l.seeds.contains(n));
        let texts = l.texts.iter().enumerate().filter(|(i, _)| own || seed(*i));
        let texts = texts.filter_map(|(i, t)| Some((std::str::from_utf8(t).ok()?, !seed(i))));
        let pages: Vec<(&str, bool)> =
            texts.flat_map(|(t, own)| cut(t).into_iter().map(move |p| (p, own))).collect();
        let near = nearest(begin.as_bytes(), pages.iter().map(|p| p.0.as_bytes()));
        let some = fit(near.iter().map(|(i, _)| pages[*i].0), PAGES);
        // (Whether any that is shown is this device's own: what the switch can take back.)
        let own = near.iter().any(|(i, _)| {
            let (page, own) = pages[*i];
            own && some.iter().any(|p| std::ptr::eq(*p, page))
        });
        // What a device other than the first is shown: its own pages go to that one alone.
        let open = fit(near.iter().filter(|(i, _)| !pages[*i].1).map(|(i, _)| pages[*i].0), PAGES);
        let open = prompt(&open, begin);
        let open = open.strip_suffix(begin).unwrap_or("").to_string();
        let text = prompt(&some, begin);
        let names = some.iter().rev().map(|p| called(p)).collect();
        self.loom.duet.shown = pool::Two { by: said, pages: names, ..pool::Two::default() };
        (self.loom.duet.helpers, self.loom.duet.lost) = (helpers, String::new());
        self.two_begin(link, begin, text, false, now);
        if let Some(job) = self.loom.duet.job.as_mut() {
            job.own = own;
            if own {
                job.open = open;
            }
        }
    }

    /// This device's own texts are to be set before no model from now: one that was shown some
    /// writes no more.
    pub(super) fn two_own(&mut self, now: u64) {
        if self.loom.duet.job.as_ref().is_some_and(|j| j.own) {
            self.loom.duet.shown.why = "Your own files are not to be read any more".into();
            self.two_stop(now);
        }
    }

    /// Asks link `link`'s model to go on from `text`, for a text that begins with `begin`.
    fn two_begin(&mut self, link: u32, begin: &str, text: String, alone: bool, now: u64) {
        let d = &mut self.loom.duet;
        d.last = d.last.wrapping_add(1);
        let (ask, two) = (d.last, Two::new(begin, !alone, !alone));
        let front = text.strip_suffix(begin).unwrap_or("").to_string();
        let hands = vec![Hand { link, ask, two, on: None, heard: now }];
        let (own, begin, mend, past) = (false, begin.to_string(), None, Spent::default());
        let (first, open) = (link, front.clone());
        let job =
            Job { link, hands, alone, own, begin, front, first, open, mend, past, began: now };
        d.job = Some(job);
        (d.shown.busy, d.why) = (true, String::new());
        self.two_ask(link, FORM, ask, text, now);
    }

    fn two_ask(&mut self, link: u32, form: u8, ask: u32, text: String, now: u64) {
        let text = text.into_bytes();
        match link {
            0 => self.on(0, form, ask, text, now),
            _ => self.out.push(Act::Send(link, Msg::On { form, ask, text })),
        }
    }

    /// Hand `at` wrote what it was asked for: what the two write is a program that is run now, or
    /// a piece of one, put in its place.
    fn two_wrote(&mut self, at: usize, now: u64) {
        let d = &mut self.loom.duet;
        let Some(job) = d.job.as_mut() else { return };
        let hand = job.drop(at);
        match (&mut job.mend, &hand.on) {
            (Some(mend), Some(ask)) => mend.wrote(ask, hand.two.written()),
            _ if job.alone || !program(job.begin.as_bytes()) => {}
            _ => {
                let kinds = d.helpers.iter().map(|h| h.kind + 1).max().unwrap_or(1);
                let mut mend = Mend::with(kinds, &hand.two.text(), job.begin.len());
                let any = |kind: usize| d.helpers.iter().any(|h| h.kind == kind && h.mends);
                (0..kinds).filter(|kind| !any(*kind)).for_each(|kind| mend.gone(kind));
                job.mend = Some(Box::new(mend));
            }
        }
        // (It lets go of what it wrote.)
        let mends = job.mend.is_some();
        self.two_ask(hand.link, FORM, hand.ask, String::new(), now);
        if mends { self.two_more(now) } else { self.two_done(now) }
    }

    /// A device that shares the model it did no more is asked nothing else.
    fn two_still(&mut self) {
        let has = |h: &&Helper| match h.link {
            0 => self.shared.model == h.model && self.shared.named == h.named,
            link => {
                let is = |p: &Peer| p.link == link && !p.public && p.info.model == h.model;
                self.peers.iter().any(is)
            }
        };
        let d = &self.loom.duet;
        let not: Vec<u32> = d.helpers.iter().filter(|h| !has(h)).map(|h| h.link).collect();
        not.into_iter().for_each(|link| self.loom.duet.without(link, true));
    }

    /// Each device that is at nothing is asked for what may mend the program, if its model has
    /// another way; where none is at it and none has, it is as good as it gets. What is being
    /// written for a program that is no more is let go of first.
    fn two_more(&mut self, now: u64) {
        self.two_still();
        let d = &mut self.loom.duet;
        let Some(job) = d.job.as_mut() else { return };
        let Some(mend) = job.mend.as_mut() else { return };
        let old = |h: &Hand| h.on.as_ref().is_none_or(|ask| !mend.is_for(ask));
        let mut free = Vec::new();
        while let Some(at) = job.hands.iter().position(old) {
            let hand = job.hands.remove(at);
            job.past = job.past.and(&hand.two);
            free.push((hand.link, FORM, hand.ask, String::new()));
        }
        let mut asks = Vec::new();
        for h in d.helpers.iter().filter(|h| h.mends) {
            if job.hands.iter().any(|x| x.link == h.link) {
                continue;
            }
            let Some(on) = mend.next_for(h.kind) else { continue };
            d.last = d.last.wrapping_add(1);
            let (link, ask, two) = (h.link, d.last, Two::mending(&on));
            let front = if link == job.first { &job.front } else { &job.open };
            asks.push((link, on.form(), ask, [&**front, &on.begin].concat()));
            job.hands.push(Hand { link, ask, two, on: Some(on), heard: now });
        }
        let both = &mut d.shown.both;
        both.text = mend.text().into();
        (both.mends, both.left, both.ran) = (mend.helped, mend.left, says(mend.wrong()));
        let done = job.hands.is_empty();
        for (link, form, ask, text) in free.into_iter().chain(asks) {
            self.two_ask(link, form, ask, text, now);
        }
        if done {
            self.two_done(now);
        }
    }

    /// Link `link` writes no more of what it was asked for (`why`), and is asked nothing else if it
    /// is `gone`: what it was to mend is left to the others, if there are any, and the program as
    /// it is, if not; and what it was to write with this device, the next of them writes.
    pub(super) fn two_fails(&mut self, link: u32, why: &str, gone: bool, now: u64) {
        self.two_still();
        let d = &mut self.loom.duet;
        d.without(link, gone);
        let Some(job) = d.job.as_mut() else { return };
        let why: String = why.chars().take(WHY).collect();
        if gone && job.link == link {
            d.lost.clone_from(&why);
        }
        let Some(at) = job.hands.iter().position(|h| h.link == link) else { return };
        let hand = job.drop(at);
        if let Some(mend) = &mut job.mend {
            hand.on.iter().for_each(|ask| mend.lost(ask));
            return self.two_more(now);
        }
        // (What stands is what the last that wrote any wrote: who it was and why it ended there
        // are said of that one, and of the last asked if none did.)
        let none = d.shown.both.tokens == 0;
        if job.alone || none || hand.two.wrote > 0 {
            d.why = why;
        }
        let next = d.helpers.iter().find(|h| h.mends && !job.alone).cloned();
        let Some(Helper { link, said, .. }) = next else {
            d.shown.why = std::mem::take(&mut d.why);
            return self.two_stop(now);
        };
        if none {
            d.shown.by = said;
        }
        d.last = d.last.wrapping_add(1);
        let (ask, two) = (d.last, Two::new(&job.begin, true, true));
        let front = if link == job.first { &job.front } else { &job.open };
        let text = [&**front, &job.begin].concat();
        (job.link, job.past, job.began, d.lost) = (link, Spent::default(), now, String::new());
        job.hands.push(Hand { link, ask, two, on: None, heard: now });
        self.two_ask(link, FORM, ask, text, now);
    }

    /// The text being written is wanted no more: the device that writes it is told so.
    pub(super) fn two_stop(&mut self, now: u64) {
        self.loom.duet.shown.busy = false;
        if let Some(job) = self.loom.duet.job.take() {
            self.loom.duet.left(&job);
            for h in job.hands {
                self.two_ask(h.link, FORM, h.ask, String::new(), now);
            }
        }
    }

    /// Link `link` (0: this tab's own model) wrote `run` for `ask`; or, with nothing, is at it;
    /// or will write no more (`why`).
    pub(crate) fn two_run(&mut self, link: u32, ask: u32, run: &[u8], why: &str, now: u64) {
        let d = &mut self.loom.duet;
        let Some(job) = d.job.as_mut() else { return };
        let Some(at) = job.hands.iter().position(|h| h.link == link && h.ask == ask) else {
            return;
        };
        let hand = &mut job.hands[at];
        hand.heard = now;
        let run = match (why, run) {
            ("", []) => return,
            ("", run) => unpack(run).ok_or("What it sent was not whole"),
            (why, _) => Err(why),
        };
        let next = match run {
            Ok(run) => hand.two.along(run),
            Err(why) => {
                self.two_ask(link, FORM, ask, String::new(), now);
                return self.two_fails(link, why, false, now);
            }
        };
        // (Who mends is said once it has written something: one asked may be busy.)
        let who = d.helpers.iter().find(|h| h.link == link && link != job.link);
        if let Some(h) = who.filter(|h| !d.shown.more.contains(&h.said)) {
            d.shown.more.push(h.said.clone());
        }
        let (kept, id) = match next {
            Next::On => (hand.two.len() as u32, NONE),
            Next::Cut { kept, id } => (kept as u32, id),
            Next::Done => (0, NONE),
        };
        let Spent { tokens, cuts, backs } = job.spent();
        let ms = now.saturating_sub(job.began).min(u32::MAX.into()) as u32;
        let shown = if job.alone { &mut d.shown.alone } else { &mut d.shown.both };
        (shown.tokens, shown.ms, shown.cuts, shown.backs) = (tokens, ms, cuts, backs);
        if job.mend.is_none() {
            shown.text = job.hands[at].two.text();
            let by = d.helpers.iter().find(|h| h.link == link && !job.alone);
            by.into_iter().for_each(|h| d.shown.by.clone_from(&h.said));
        }
        match link {
            _ if next == Next::Done => self.two_wrote(at, now),
            0 => self.keep(0, ask, kept, id, now),
            _ => self.out.push(Act::Send(link, Msg::Keep { ask, kept, id })),
        }
    }

    /// The text being written is written: if it is what the two wrote, the model is asked to
    /// write it alone.
    fn two_done(&mut self, now: u64) {
        self.two_still();
        let d = &mut self.loom.duet;
        let Some(job) = d.job.as_mut() else { return };
        let (link, alone, begin) = (job.link, job.alone, std::mem::take(&mut job.begin));
        let shown = if alone { &mut d.shown.alone } else { &mut d.shown.both };
        shown.done = true;
        if alone && program(begin.as_bytes()) {
            shown.ran = says(wrong(&shown.text).as_ref());
        }
        // (By the one that wrote it, if that is still here: what another writes alone says nothing
        // of what it is worth to be more.)
        let here = d.helpers.iter().any(|h| h.link == link);
        self.two_stop(now);
        if !alone && here {
            self.two_begin(link, &begin, prompt(&[], &begin), true, now);
        } else if !alone {
            let d = &mut self.loom.duet;
            d.shown.why = match std::mem::take(&mut d.lost) {
                why if why.is_empty() => "That device shares that model no more".into(),
                why => why,
            };
        }
    }

    /// Each second: a device that says nothing is waited on no longer.
    pub(super) fn two_tend(&mut self, now: u64) {
        let silent = |h: &&Hand| now >= h.heard + SILENT;
        let hands = self.loom.duet.job.iter().flat_map(|j| &j.hands);
        let silent: Vec<(u32, u32)> = hands.filter(silent).map(|h| (h.link, h.ask)).collect();
        for (link, ask) in silent {
            self.two_ask(link, FORM, ask, String::new(), now);
            // (A tab from before this was built drops the ask without a word.)
            self.two_fails(
                link,
                "It did not answer: load this page anew on both devices",
                true,
                now,
            );
        }
    }
}

#[cfg(test)]
mod tests;
