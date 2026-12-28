//! A text written on by the model this tab shares, for a device that writes beside it
//! ([`loom::two`]): its own, or one linked to it and its person's ([`Msg::On`]).
//!
//! The device sends what the model is to go on from. The model writes a run of tokens at a time,
//! its likeliest each time, and says at each what else it might have written ([`Msg::Run`]); the
//! device says how many of them stand and what comes instead of the next ([`Msg::Keep`]), and
//! that asks for another run. So this tab judges nothing: it holds the tokens and asks its
//! server.
//!
//! One text at a time, whoever asked first; what is only read ([`super::read`]) waits meanwhile.
//! It is work a person is waiting for, as a chat is, so the server does not rest between two
//! runs; and it is as short as a long answer: [`RUNS`] runs at most, and a device that says
//! nothing for half a minute is done. The text is kept only until then.

use coder::json::Json;
use loom::two::{FEW, FORM, LISTED, Likely, PAGES, RUN, RUNS, SHORT, Token, pack};

use super::read::{ALIVE, COMPLETION, LATE, TOKENIZE, items, number, tokenize};
use crate::msg::Msg;
use crate::pool::{Act, Pool, dec};

/// No token: what stands is gone on from as it is.
pub const NONE: u32 = u32::MAX;
/// The most bytes a text to go on from may have: the pages, their fences and a program so far.
const LONG: usize = PAGES + loom::two::LONG + 248;
/// The ms a device that asked is waited on for its next word.
const IDLE: u64 = 30_000;
/// The most tokens that are no letter yet, and the text's end after them.
const INSIDE: usize = 4;
/// A request's number has this bit where it is for a run, so that no answer is taken for what
/// [`super::read`] asked.
const MARK: u32 = 1 << 31;

/// A text being written on: who asks (0: this tab's own node) and the ask's name; what it goes on
/// from, until it is cut into tokens; the tokens, how many of them came with it, and where each
/// place written since ends among them (a letter may take several tokens); the tokens of a run, and
/// whether the last was cut: the next is a short one, for what is cut once is often cut again, and
/// all past a cut was written for nothing; whether a run is owed; the runs so far; and when its
/// asker was last heard, and last told anything.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Job {
    link: u32,
    ask: u32,
    text: String,
    ids: Vec<u32>,
    given: usize,
    places: Vec<usize>,
    run: usize,
    cut: bool,
    owed: bool,
    runs: u32,
    heard: u64,
    told: u64,
}

/// The text this tab's model writes on, if one; the request out (its number, when it went, and
/// whether it is for the text there is now); and the last one's number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Runs {
    job: Option<Job>,
    out: Option<(u32, u64, bool)>,
    last: u32,
}

impl Runs {
    /// Whether the model writes for someone: nothing else is asked of its server meanwhile.
    pub(super) fn busy(&self) -> bool {
        self.job.is_some() || self.out.is_some()
    }

    /// Whether request `ask` was for a run.
    pub(super) fn asked(ask: u32) -> bool {
        ask & MARK != 0
    }

    /// The text there is no more: what is out for it is nobody's.
    fn drop(&mut self) {
        self.job = None;
        self.out.iter_mut().for_each(|o| o.2 = false);
    }
}

/// What the model might have written at one place, what it wrote first, then the likeliest.
fn likely(said: &Json) -> Option<Likely> {
    let one = |t: &Json| {
        let bytes: Option<Vec<u8>> =
            items(t.get("bytes")).iter().map(|b| number(Some(b))).collect();
        Some((number::<f64>(t.get("logprob"))?, Token { id: number(t.get("id"))?, bytes: bytes? }))
    };
    let mut list: Vec<(f64, Token)> =
        items(said.get("top_logprobs")).iter().map(one).collect::<Option<_>>()?;
    let wrote: u32 = number(said.get("id"))?;
    let first = |t: &(f64, Token)| t.1.id == wrote;
    list.sort_by(|a, b| first(b).cmp(&first(a)).then(b.0.total_cmp(&a.0)));
    list.first().filter(|t| first(t))?;
    Some(list.into_iter().map(|t| t.1).collect())
}

/// A run as the server wrote it: at each place what it might have written, and the tokens of what
/// it did write. A letter may take several tokens (an emoji, three), and of those the server says
/// the last alone, with the bytes of all: such a place has no other choice, for what else the
/// last might have been is no letter. `None`: it does not say what it wrote so.
fn written(places: &[Json], tokens: &[Json]) -> Option<Vec<(Likely, Vec<u32>)>> {
    let tokens: Vec<u32> = tokens.iter().map(|t| number(Some(t))).collect::<Option<_>>()?;
    let (mut at, mut run) = (0, Vec::with_capacity(places.len()));
    for place in places {
        let mut list = likely(place)?;
        let first = list.first_mut()?;
        let all: Option<Vec<u8>> =
            items(place.get("bytes")).iter().map(|b| number(Some(b))).collect();
        let more = all.filter(|b| b.len() > first.bytes.len() && b.ends_with(&first.bytes));
        let rest = tokens.get(at..)?;
        let ids = match more {
            None => rest.get(..1).filter(|t| t[0] == first.id)?,
            // The nearest that ends so, for the same letter may follow it; but a letter may end
            // in the same token twice, and none begins with one that ends another. (The tokens
            // before the last hold a byte each at least.)
            Some(all) => {
                let rest = &rest[..(all.len() - first.bytes.len() + 1).min(rest.len())];
                let last = |t: &u32| *t == first.id;
                let mut end = rest.iter().skip(1).position(last)? + 1;
                end += rest[end + 1..].iter().take_while(|t| last(t)).count();
                first.bytes = all;
                list.truncate(1);
                &rest[..=end]
            }
        };
        at += ids.len();
        run.push((list, ids.to_vec()));
    }
    // (What is left at the end is a letter that was not written out: it is written anew.)
    Some(run)
}

impl Pool {
    /// Link `link` (0: this tab's own node) asks for `text` to be written on by the model shared
    /// here, and to be told of it in the way `form`; or, with no text, for no more of it.
    pub fn on(&mut self, link: u32, form: u8, ask: u32, text: Vec<u8>, now: u64) {
        let job = self.shared.runs.job.as_ref();
        if job.is_some_and(|j| j.link == link) {
            // (A device writes one text at a time: the last one it asked for.)
            self.shared.runs.drop();
        }
        if text.is_empty() {
            return;
        }
        let text = String::from_utf8(text).ok().filter(|t| t.len() <= LONG);
        let run = match form {
            FORM => RUN,
            SHORT => FEW,
            _ => 0,
        };
        let why = match &text {
            _ if self.shared.model.is_empty() => "That device shares no model now",
            _ if run == 0 => "It runs another version of this page: load both anew",
            None => "Not a text it can go on from",
            _ if self.shared.runs.job.is_some() => {
                "Its model writes for another device: ask again soon"
            }
            _ => "",
        };
        let Some(text) = text.filter(|_| why.is_empty()) else {
            return self.run_says(link, Msg::Run { ask, run: Vec::new(), why: why.into() }, now);
        };
        let (ids, places, given, cut, owed, runs) = (Vec::new(), Vec::new(), 0, false, true, 0);
        let (heard, told) = (now, now);
        let job = Job { link, ask, text, ids, given, places, run, cut, owed, runs, heard, told };
        self.shared.runs.job = Some(job);
        self.tend_runs(now);
    }

    /// Of what was written for link `link`'s `ask`, `kept` tokens stand, then comes `id`; and
    /// another run is asked for.
    pub fn keep(&mut self, link: u32, ask: u32, kept: u32, id: u32, now: u64) {
        let runs = &mut self.shared.runs;
        let Some(job) = runs.job.as_mut().filter(|j| j.link == link && j.ask == ask) else {
            return;
        };
        job.heard = now;
        let kept = kept as usize;
        if job.owed || kept > job.places.len() {
            return;
        }
        if job.runs >= RUNS {
            return self.run_ends("It wrote as long as it may", now);
        }
        job.places.truncate(kept);
        job.ids.truncate(job.places.last().copied().unwrap_or(job.given));
        if id != NONE {
            job.ids.push(id);
            job.places.push(job.ids.len());
        }
        (job.cut, job.owed) = (id != NONE, true);
        self.tend_runs(now);
    }

    /// Says `m` to who asked: a link, or this tab's own node.
    fn run_says(&mut self, link: u32, m: Msg, now: u64) {
        match (link, m) {
            (0, Msg::Run { ask, run, why }) => self.two_run(0, ask, &run, &why, now),
            (_, m) => self.out.push(Act::Send(link, m)),
        }
    }

    /// The run that is owed, if the server is free; a word to an asker that waits; and an asker
    /// that says nothing any more is waited on no longer.
    pub(crate) fn tend_runs(&mut self, now: u64) {
        let runs = &mut self.shared.runs;
        if let Some((_, since, ours)) = runs.out.as_mut().filter(|o| now >= o.1 + LATE) {
            // The server may be at it still: nothing more is asked of it for as long again.
            match std::mem::replace(ours, false) {
                false => runs.out = None,
                true => {
                    *since = now;
                    self.run_ends("Its server did not answer", now);
                }
            }
        }
        let runs = &mut self.shared.runs;
        if runs.job.as_ref().is_some_and(|j| !j.owed && now >= j.heard + IDLE) {
            runs.drop();
        }
        let free = runs.out.is_none() && self.shared.writing.is_none() && self.shared.reads.free();
        let Some(job) = runs.job.as_mut().filter(|j| j.owed) else { return };
        if now >= job.told + ALIVE {
            job.told = now;
            let (link, ask) = (job.link, job.ask);
            self.run_says(link, Msg::Run { ask, run: Vec::new(), why: String::new() }, now);
        }
        let runs = &mut self.shared.runs;
        let Some(job) = runs.job.as_ref().filter(|j| j.owed && free) else { return };
        let (path, body) = match job.ids.is_empty() {
            true => (TOKENIZE, tokenize(&job.text, true)),
            false => {
                let mut body = String::from("{\"prompt\":[");
                for (i, id) in job.ids.iter().enumerate() {
                    if i > 0 {
                        body.push(',');
                    }
                    dec(&mut body, (*id).into());
                }
                body.push_str("],\"temperature\":-1,\"cache_prompt\":true,\"n_predict\":");
                dec(&mut body, if job.cut { FEW.min(job.run) } else { job.run } as u64);
                body.push_str(",\"n_probs\":");
                dec(&mut body, LISTED as u64);
                // (What a draft of its own wrote, a server says no chances of.)
                body.push_str(",\"return_tokens\":true,\"speculative.n_max\":0");
                body.push_str(",\"response_fields\":[\"completion_probabilities\",\"tokens\"]}");
                (COMPLETION, body)
            }
        };
        runs.last = runs.last.wrapping_add(1);
        let ask = runs.last | MARK;
        runs.out = Some((ask, now, true));
        let url = [&self.shared.url, path].concat();
        self.out.push(Act::Gather { url, body, ask });
    }

    /// The server's answer to request `ask`, whole: the text's tokens, or a run.
    pub(super) fn run_came(&mut self, ask: u32, status: u32, body: &str, now: u64) {
        let runs = &mut self.shared.runs;
        let Some((.., ours)) = runs.out.take_if(|o| o.0 == ask) else { return };
        let Some(job) = runs.job.as_mut().filter(|_| ours) else { return self.tend_runs(now) };
        let Some(json) = Json::parse(body).filter(|_| status == 200) else {
            let why = if status == 0 { "Its server is gone" } else { "Its server refused" };
            return self.run_ends(why, now);
        };
        if job.ids.is_empty() {
            let ids = items(json.get("tokens")).iter().map(|t| number(t.get("id")));
            let Some(ids) = ids.collect::<Option<Vec<u32>>>().filter(|ids| !ids.is_empty()) else {
                return self.run_ends("Its server does not cut a text into tokens", now);
            };
            (job.given, job.ids, job.text) = (ids.len(), ids, String::new());
            return self.tend_runs(now);
        }
        let (said, tokens) = (json.get("completion_probabilities"), items(json.get("tokens")));
        let run = match items(said) {
            // It ended inside a letter: there is no more of the text.
            [] if (1..=INSIDE).contains(&tokens.len()) => number(tokens.last()).map(|id| {
                let ids = tokens.iter().filter_map(|t| number(Some(t))).collect();
                vec![(vec![Token { id, bytes: Vec::new() }], ids)]
            }),
            // (A server that says a run and no chances has nothing here to hold a text by.)
            [] => None,
            places => written(places, tokens),
        };
        let Some(run) = run else {
            let why = match tokens.is_empty() {
                true => "Its server does not say which tokens it writes",
                false => "Its server does not say what it thinks likely",
            };
            return self.run_ends(why, now);
        };
        for (_, ids) in &run {
            job.ids.extend(ids);
            job.places.push(job.ids.len());
        }
        let run: Vec<Likely> = run.into_iter().map(|r| r.0).collect();
        (job.owed, job.runs, job.heard, job.told) = (false, job.runs + 1, now, now);
        let (link, ask) = (job.link, job.ask);
        self.run_says(link, Msg::Run { ask, run: pack(&run), why: String::new() }, now);
    }

    /// The text is written on no further, for the reason `why`: said to who asked.
    fn run_ends(&mut self, why: &str, now: u64) {
        let Some(job) = self.shared.runs.job.take() else { return };
        self.shared.runs.drop();
        let (ask, why) = (job.ask, why.into());
        self.run_says(job.link, Msg::Run { ask, run: Vec::new(), why }, now);
    }

    /// No model is shared here now, or another.
    pub(crate) fn runs_stop(&mut self) {
        self.run_ends("It shares that model no more", 0);
    }

    /// Link `link` is gone, and what it asked for with it.
    pub(crate) fn runs_lost(&mut self, link: u32) {
        if self.shared.runs.job.as_ref().is_some_and(|j| j.link == link) {
            self.shared.runs.drop();
        }
    }

    /// When the runs next need waking.
    pub(crate) fn runs_due(&self) -> Option<u64> {
        let runs = &self.shared.runs;
        let late = runs.out.map(|o| o.1 + LATE);
        let job = runs.job.as_ref();
        let next = job.map(|j| if j.owed { j.told + ALIVE } else { j.heard + IDLE });
        late.into_iter().chain(next).min()
    }
}
