//! This device and a strong model write a text together ([`loom::two`]), beside what that model
//! writes alone: what the loom's window shows when a text is asked for and a device of its
//! person's shares a model.
//!
//! The device finds the pages nearest what was typed among the texts it holds: those every device
//! has, and its own only where its person said so (the same switch the reading beside a model
//! goes by). They are set before the model, which writes a run of tokens at a time; the device
//! goes along each and says how many stand. Then the model is asked for the same text with none
//! of that. A stranger's device is neither asked nor answered, and a gift of the public tape is
//! never set before a model: what a stranger wrote is for a node to count, not for a model to
//! follow.

use loom::pages::{cut, fit, nearest};
use loom::two::{BEGUN, FORM, Next, PAGES, Two, first, prompt, unpack};
use uiwire::pool::{self, Wrote};

use crate::model::run::NONE;
use crate::msg::Msg;
use crate::pool::{Act, Pool};

/// The ms the device that shares the model is waited on, hearing nothing (it says something
/// every [`crate::model::read::ALIVE`]).
const SILENT: u64 = 20_000;
/// The most characters shown of how a page begins, and of why nothing came.
const NAME: usize = 48;
const WHY: usize = 80;

/// A text being written: on which link (0: this tab's own model), the ask's name, how it stands,
/// whether it is the model's alone, whether the model was shown a text of this device's own, how
/// it begins, and when it was begun and last heard of.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Job {
    link: u32,
    ask: u32,
    two: Two,
    alone: bool,
    own: bool,
    begin: String,
    began: u64,
    heard: u64,
}

/// The text being written, the last ask, and what the window shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Duet {
    job: Option<Job>,
    last: u32,
    pub shown: pool::Two,
}

impl Duet {
    /// `link` is gone.
    pub(super) fn gone(&mut self, link: u32) {
        if self.job.take_if(|j| j.link == link).is_some() {
            self.shown.busy = false;
            self.shown.why = "That device is gone".into();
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
        let Some((link, by)) = self.readers(now).into_iter().next() else { return };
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
        let text = prompt(&some, begin);
        let names = some.iter().rev().map(|p| called(p)).collect();
        self.loom.duet.shown = pool::Two { by: by.said, pages: names, ..pool::Two::default() };
        self.two_begin(link, begin, text, false, now);
        self.loom.duet.job.iter_mut().for_each(|j| j.own = own);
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
        let (ask, begin, two) = (d.last, begin.to_string(), Two::new(begin, !alone, !alone));
        d.job = Some(Job { link, ask, two, alone, own: false, begin, began: now, heard: now });
        d.shown.busy = true;
        self.two_ask(link, ask, text, now);
    }

    fn two_ask(&mut self, link: u32, ask: u32, text: String, now: u64) {
        let text = text.into_bytes();
        match link {
            0 => self.on(0, FORM, ask, text, now),
            _ => self.out.push(Act::Send(link, Msg::On { form: FORM, ask, text })),
        }
    }

    /// The text being written is wanted no more: the device that writes it is told so.
    pub(super) fn two_stop(&mut self, now: u64) {
        self.loom.duet.shown.busy = false;
        if let Some(job) = self.loom.duet.job.take() {
            self.two_ask(job.link, job.ask, String::new(), now);
        }
    }

    /// Link `link` (0: this tab's own model) wrote `run` for `ask`; or, with nothing, is at it;
    /// or will write no more (`why`).
    pub(crate) fn two_run(&mut self, link: u32, ask: u32, run: &[u8], why: &str, now: u64) {
        let d = &mut self.loom.duet;
        let Some(job) = d.job.as_mut().filter(|j| j.link == link && j.ask == ask) else { return };
        job.heard = now;
        let run = match (why, run) {
            ("", []) => return,
            ("", run) => unpack(run).ok_or("What it sent was not whole"),
            (why, _) => Err(why),
        };
        let next = match run {
            Ok(run) => job.two.along(run),
            Err(why) => {
                d.shown.why = why.chars().take(WHY).collect();
                return self.two_stop(now);
            }
        };
        let done = next == Next::Done;
        let wrote = Wrote {
            text: job.two.text(),
            tokens: job.two.wrote as u32,
            ms: now.saturating_sub(job.began).min(u32::MAX.into()) as u32,
            cuts: job.two.cuts,
            backs: job.two.backs,
            done,
        };
        let (kept, id) = match next {
            Next::Cut { kept, id } => (kept as u32, id),
            _ => (job.two.len() as u32, NONE),
        };
        *(if job.alone { &mut d.shown.alone } else { &mut d.shown.both }) = wrote;
        if !done {
            return match link {
                0 => self.keep(0, ask, kept, id, now),
                _ => self.out.push(Act::Send(link, Msg::Keep { ask, kept, id })),
            };
        }
        let (alone, begin) = (job.alone, std::mem::take(&mut job.begin));
        self.two_stop(now);
        if !alone {
            let text = prompt(&[], &begin);
            self.two_begin(link, &begin, text, true, now);
        }
    }

    /// Each second: a device that says nothing is waited on no longer.
    pub(super) fn two_tend(&mut self, now: u64) {
        let d = &mut self.loom.duet;
        if d.job.as_ref().is_some_and(|j| now >= j.heard + SILENT) {
            // (A tab from before this was built drops the ask without a word.)
            d.shown.why = "It did not answer: load this page anew on both devices".into();
            self.two_stop(now);
        }
    }
}

#[cfg(test)]
mod tests;
