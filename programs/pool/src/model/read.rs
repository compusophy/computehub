//! A text read by the model this tab shares, for a device whose node reads beside it
//! ([`loom::pair`]): its own, or one linked to it and its person's ([`Msg::Read`]).
//!
//! The model reads the text a token at a time, a request each to its server: what it thought
//! likely after the tokens before, with the token that came pinned, so that its own chance is
//! always said. Where that list gave the token a chance to end sooner than it did, a request more
//! asks what would have followed (a *look*). Each token's record goes to the asker as it comes
//! ([`Msg::Chances`]); at the end, what the model alone spent on the whole text ([`Msg::Spent`]).
//! Only that sum: the chance of the token that came is never sent, since a list that held it
//! only because it came would tell the asker what comes next.
//!
//! Texts are read one at a time, in turn, one request out at a time, and none while a chat is
//! being answered. The server rests half the time: a person's own machine, never run hard. A
//! text asked for is given to nothing here but this tab's own model, and kept only until it is
//! read; the lists of a text every device has (the loom's seed) are kept, for the next device
//! that asks.

use std::collections::{BTreeMap, VecDeque};

use coder::json::{Json, put};
use loom::pair::{FORM, Place, SAID, UNSURE, record};
use loom::tape::CHUNK;

use super::run::Runs;
use crate::msg::Msg;
use crate::pool::{Act, Pool, dec};

/// Where llama-server cuts a text into tokens, and where it goes on from tokens.
pub const TOKENIZE: &str = "/tokenize";
pub const COMPLETION: &str = "/completion";
/// What a text begins after: a line's end, after whatever the server says its model begins with.
const START: &str = "\n";
/// The likeliest tokens asked for at each place.
const ASKED: u32 = 4096;
/// The most texts that wait to be read.
const WAITING: usize = 8;
/// The bytes of records sent at a time, at the least but for a text's last (a message holds
/// [`crate::msg::MAX`], and a token's record is far smaller than the rest of that).
const PART: usize = 24 << 10;
/// The ms the server works before it rests as long, those between two words to an asker that
/// is sent nothing, and those a request is waited on.
const WORK: u64 = 1000;
pub const ALIVE: u64 = 5000;
pub const LATE: u64 = 120_000;
/// The most texts of the seed whose lists are kept.
const KEPT: usize = 32;

/// The most a chance may differ (its logarithm) between a request that pins a token and one that
/// does not: a server that raised the pinned one before it said its chances would give it nearly
/// one, and the rest nearly none.
const SAME: f64 = 0.5;

/// What was asked of the server for the text being read: how its model begins, what it thinks
/// likely there with no token pinned, the text's tokens, what it thought likely at the next one,
/// or had that ended after so many bytes; or something for a text nobody waits for now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Start,
    Plain,
    Cut,
    Next,
    Look(u8),
    Gone,
}

/// A text to read: who asks for it (0: this tab's own node) and the ask's name; its tokens
/// (each one's id and length; none until it is cut); the one being read and its first byte;
/// what was thought likely there and what the looks found, and the looks still to make (a
/// place, and the token that would have ended there); the records not sent and how many bytes
/// were, those all together where they are kept; and what the model alone spent (in 2,048ths of
/// a nat), the requests and their ms; and whether the place is asked about anew, the plain token
/// written there: a server says nothing of a token that ends inside a letter.
#[derive(Clone, Debug, PartialEq)]
struct Job {
    link: u32,
    ask: u32,
    text: String,
    tokens: Vec<(u32, u8)>,
    at: usize,
    from: usize,
    places: Vec<Place>,
    looked: Vec<(u8, Place)>,
    looks: Vec<(u8, u32)>,
    records: Vec<u8>,
    sent: u32,
    whole: Option<Vec<u8>>,
    nats: u64,
    passes: u32,
    ms: u64,
    anew: bool,
}

/// What a text's reading came to: its records, what the model alone spent on it, the requests
/// and their ms.
#[derive(Clone, Debug, PartialEq)]
struct Done {
    records: Vec<u8>,
    nats: u64,
    passes: u32,
    ms: u32,
}

/// The texts this tab's model reads: those waiting (the first is being read); the request out
/// (its number, what it asks and when it went) and the last one's number; how the model
/// begins, and the token it thinks likeliest there, with that chance's logarithm; the ms the server worked since it last rested, and until when it rests; when those
/// who wait were last told so; and what was read of the seed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reads {
    jobs: VecDeque<Job>,
    out: Option<(u32, Asked, u64)>,
    last: u32,
    start: Option<Vec<u32>>,
    plain: Option<(u32, f64)>,
    worked: u64,
    rest: u64,
    alive: u64,
    kept: BTreeMap<u64, Done>,
}

impl Eq for Reads {}

impl Reads {
    /// Whether no request is out.
    pub(super) fn free(&self) -> bool {
        self.out.is_none()
    }
}

/// What the server says of one place: the token it wrote and that one's chance (its logarithm),
/// and the likeliest, each its id, its bytes and its logarithm.
struct Said {
    id: u32,
    ln: f64,
    likely: Vec<(u32, Vec<u8>, f64)>,
}

pub(super) fn number<T: std::str::FromStr>(j: Option<&Json>) -> Option<T> {
    j?.text()?.parse().ok()
}

pub(super) fn items(j: Option<&Json>) -> &[Json] {
    if let Some(Json::Arr(a)) = j { a } else { &[] }
}

fn said(body: &Json) -> Option<Said> {
    let said = body.get("completion_probabilities")?.at(0)?;
    let one = |t: &Json| {
        let bytes: Option<Vec<u8>> =
            items(t.get("bytes")).iter().map(|b| number(Some(b))).collect();
        Some((number(t.get("id"))?, bytes?, number::<f64>(t.get("logprob"))?))
    };
    let likely: Option<Vec<_>> = items(said.get("top_logprobs")).iter().map(one).collect();
    let likely = likely.filter(|l| !l.is_empty())?;
    Some(Said { id: number(said.get("id"))?, ln: number(said.get("logprob"))?, likely })
}

/// The tokens a text was cut into: each one's id and its length in bytes.
fn cut(body: &Json) -> Option<Vec<(u32, u8)>> {
    let one = |t: &Json| {
        let len = match t.get("piece") {
            Some(Json::Str(s)) => s.len(),
            piece => items(piece).len(),
        };
        Some((number(t.get("id"))?, u8::try_from(len).ok()?))
    };
    items(body.get("tokens")).iter().map(one).collect()
}

impl Said {
    /// The same of token `id`, where another was written: unlisted, its chance is put at the
    /// least of those that are, which is more than it had (so the model is never wronged).
    fn of(self, id: u32) -> Said {
        let listed = self.likely.iter().find(|t| t.0 == id).map(|t| t.2);
        let least = self.likely.iter().map(|t| t.2).fold(0.0, f64::min);
        Said { id, ln: listed.unwrap_or(least), ..self }
    }

    /// The tokens thought likely and their chances.
    fn likely(&self) -> Vec<(&[u8], f64)> {
        self.likely.iter().map(|t| (&t.1[..], t.2.exp().min(1.0))).collect()
    }
}

impl Job {
    /// The ids the model is given before the place asked about, after `start`.
    fn prompt(&self, start: &[u32], ended: Option<u32>) -> String {
        let mut out = String::from("[");
        let before = self.tokens.iter().take(self.at).map(|t| t.0);
        for (i, id) in start.iter().copied().chain(before).chain(ended).enumerate() {
            if i > 0 {
                out.push(',');
            }
            dec(&mut out, id.into());
        }
        out.push(']');
        out
    }

    /// The next token's list came: its record, unless it needs looks first.
    fn heard(&mut self, p: &Said) {
        self.nats += (-p.ln * 2048.0 + 0.5).clamp(0.0, 1e9) as u64;
        let len = usize::from(self.tokens[self.at].1);
        let word = &self.text.as_bytes()[self.from..self.from + len];
        self.places = Place::along(&p.likely(), word, SAID);
        for at in 1..len {
            // (A chance to end there is some likely token's, and that one's id is known.)
            let ended = p.likely.iter().find(|t| t.1 == word[..at]).map(|t| t.0);
            if let Some(id) = ended.filter(|_| self.places[at].ends() >= UNSURE) {
                self.looks.push((at as u8, id));
            }
        }
        self.looks.reverse();
        self.told();
    }

    /// The token's record, once every look it needs is made; then the next token.
    fn told(&mut self) {
        if !self.looks.is_empty() {
            return;
        }
        let len = self.tokens[self.at].1;
        let record = record(&self.places, &self.looked);
        if let Some(whole) = &mut self.whole {
            whole.extend_from_slice(&record);
        }
        self.records.extend(record);
        self.looked.clear();
        (self.at, self.from) = (self.at + 1, self.from + usize::from(len));
    }
}

impl Pool {
    /// Link `link` (0: this tab's own node) asks for `text` to be read by the model shared here,
    /// and to be told of it in the way `form`; or, with no text, for no more of what it asked.
    pub fn read(&mut self, link: u32, form: u8, ask: u32, text: Vec<u8>, now: u64) {
        if text.is_empty() {
            self.reads_lost(link);
            return self.tend_reads(now);
        }
        let r = &mut self.shared.reads;
        let text = String::from_utf8(text).ok().filter(|t| (1..=CHUNK).contains(&t.len()));
        let why = match &text {
            _ if self.shared.model.is_empty() => "That device shares no model now",
            _ if form != FORM => "It runs another version of this page: load both anew",
            None => "Not a text of 4,096 bytes at most",
            _ if r.jobs.iter().any(|j| j.link == link) => "It reads another text for you",
            _ if r.jobs.len() >= WAITING => "It has too much to read",
            _ => "",
        };
        let Some(text) = text.filter(|_| why.is_empty()) else {
            let (nats, passes, ms, why) = (0, 0, 0, why.into());
            return self.read_says(link, Msg::Spent { ask, nats, passes, ms, why }, now);
        };
        let name = crate::loom::name(text.as_bytes());
        if let Some(done) = r.kept.get(&name).cloned() {
            for (i, part) in done.records.chunks(PART).enumerate() {
                let at = (i * PART) as u32;
                self.read_says(link, Msg::Chances { ask, at, part: part.to_vec() }, now);
            }
            let (nats, passes, ms, why) = (done.nats, done.passes, done.ms, String::new());
            return self.read_says(link, Msg::Spent { ask, nats, passes, ms, why }, now);
        }
        // (The lists of a text of this person's own are kept nowhere here.)
        let whole = self.loom.common(text.as_bytes()).then(Vec::new);
        r.jobs.push_back(Job {
            link,
            ask,
            text,
            tokens: Vec::new(),
            at: 0,
            from: 0,
            places: Vec::new(),
            looked: Vec::new(),
            looks: Vec::new(),
            records: Vec::new(),
            sent: 0,
            whole,
            nats: 0,
            passes: 0,
            anew: false,
            ms: 0,
        });
        self.read_says(link, Msg::Chances { ask, at: 0, part: Vec::new() }, now);
        self.tend_reads(now);
    }

    /// Says `m` to who asked: a link, or this tab's own node.
    fn read_says(&mut self, link: u32, m: Msg, now: u64) {
        match (link, m) {
            (0, Msg::Chances { ask, at, part }) => self.pair_chances(0, ask, at, &part, now),
            (0, Msg::Spent { ask, nats, passes, ms, why }) => {
                self.pair_spent(0, ask, nats, (passes, ms), &why, now);
            }
            (_, m) => self.out.push(Act::Send(link, m)),
        }
    }

    /// The first text's next request, if the server is free and rested; and a word to each
    /// asker that has heard nothing for [`ALIVE`] ms, so that it goes on waiting.
    pub(crate) fn tend_reads(&mut self, now: u64) {
        let r = &mut self.shared.reads;
        if let Some((_, asked, since)) = r.out.as_mut().filter(|o| now >= o.2 + LATE) {
            // The server may be at it still: nothing more is asked of it for as long again.
            match std::mem::replace(asked, Asked::Gone) {
                Asked::Gone => r.out = None,
                _ => {
                    *since = now;
                    self.read_ends("Its server did not answer", now);
                }
            }
        }
        let r = &mut self.shared.reads;
        if !r.jobs.is_empty() && now >= r.alive + ALIVE {
            r.alive = now;
            let waits: Vec<_> = r.jobs.iter().map(|j| (j.link, j.ask, j.sent)).collect();
            for (link, ask, at) in waits {
                self.read_says(link, Msg::Chances { ask, at, part: Vec::new() }, now);
            }
        }
        let busy = self.shared.writing.is_some() || self.shared.due || self.shared.runs.busy();
        let r = &mut self.shared.reads;
        let Some(job) = r.jobs.front().filter(|_| r.out.is_none() && !busy && now >= r.rest) else {
            return;
        };
        let (asked, path, body) = match &r.start {
            None => (Asked::Start, TOKENIZE, tokenize(START, true)),
            Some(_) if r.plain.is_some() && job.tokens.is_empty() => {
                (Asked::Cut, TOKENIZE, tokenize(&job.text, false))
            }
            Some(start) => {
                let look = job.looks.last();
                let mut body = String::from("{\"prompt\":");
                body.push_str(&job.prompt(start, look.map(|l| l.1)));
                body.push_str(",\"n_predict\":1,\"temperature\":-1,\"cache_prompt\":true,");
                body.push_str("\"n_probs\":");
                dec(&mut body, ASKED.into());
                // The token that came is the one written, so its chance is said.
                let pin = match r.plain {
                    Some((plain, _)) if job.anew => Some(plain),
                    Some(_) if look.is_none() => Some(job.tokens[job.at].0),
                    _ => None,
                };
                if let Some(pin) = pin {
                    body.push_str(",\"logit_bias\":[[");
                    dec(&mut body, pin.into());
                    body.push_str(",100]]");
                }
                body.push_str(",\"response_fields\":[\"completion_probabilities\"]}");
                let next = if r.plain.is_some() { Asked::Next } else { Asked::Plain };
                (look.map_or(next, |l| Asked::Look(l.0)), COMPLETION, body)
            }
        };
        r.last = r.last.wrapping_add(1);
        r.out = Some((r.last, asked, now));
        let url = [&self.shared.url, path].concat();
        self.out.push(Act::Gather { url, body, ask: r.last });
    }

    /// The server's answer to request `ask`, whole.
    pub fn gathered(&mut self, ask: u32, status: u32, body: &str, now: u64) {
        if Runs::asked(ask) {
            self.run_came(ask, status, body, now);
            return self.tend_reads(now);
        }
        let r = &mut self.shared.reads;
        let Some((_, asked, since)) = r.out.filter(|o| o.0 == ask) else { return };
        r.out = None;
        // Work a while, then rest as long. (By the second, not by the request: a page that is
        // not in front is woken no more often than that.)
        r.worked += now - since;
        if r.worked >= WORK {
            (r.rest, r.worked) = (now + r.worked, 0);
        }
        if asked == Asked::Gone {
            return self.tend_reads(now);
        }
        let json = Json::parse(body).filter(|_| status == 200);
        let Some(json) = json else {
            let why = if status == 0 { "Its server is gone" } else { "Its server refused" };
            return self.read_ends(why, now);
        };
        let Some(job) = r.jobs.front_mut() else { return };
        job.ms += now - since;
        let none = json.get("completion_probabilities").is_none_or(|p| p.at(0).is_none());
        if none && !job.anew && matches!(asked, Asked::Next | Asked::Look(_)) {
            (job.anew, job.passes) = (true, job.passes + 1);
            return self.tend_reads(now);
        }
        let anew = std::mem::take(&mut job.anew);
        let took = match asked {
            Asked::Start => cut(&json)
                .filter(|t| !t.is_empty())
                .map(|t| r.start = Some(t.iter().map(|t| t.0).collect())),
            Asked::Plain => said(&json).map(|p| {
                let first = p.likely.iter().map(|t| (t.0, t.2));
                r.plain = first.max_by(|a, b| a.1.total_cmp(&b.1));
            }),
            Asked::Cut => cut(&json)
                .filter(|t| t.iter().map(|t| usize::from(t.1)).sum::<usize>() == job.text.len())
                .filter(|t| t.iter().all(|t| t.1 > 0))
                .map(|t| job.tokens = t),
            Asked::Next => {
                let came = |p: &Said| job.tokens.get(job.at).is_some_and(|t| t.0 == p.id);
                // A text's first token is asked for where nothing was pinned once: what the
                // server says there is to be the same, whichever token is.
                let same = |p: &Said| {
                    let was = r.plain.filter(|_| job.at == 0);
                    let now = |id| p.likely.iter().find(|t| t.0 == id).map(|t| t.2);
                    was.is_none_or(|(id, ln)| now(id).is_some_and(|n| (n - ln).abs() < SAME))
                };
                let p = match (said(&json), r.plain, job.tokens.get(job.at)) {
                    (Some(p), Some((plain, _)), Some(t)) if anew && p.id == plain => {
                        Some(p.of(t.0))
                    }
                    (p, ..) => p,
                };
                let p = p.filter(came).filter(same);
                job.passes += 1;
                p.map(|p| job.heard(&p))
            }
            Asked::Look(at) => {
                job.passes += 1;
                said(&json).map(|p| {
                    job.looks.pop();
                    let next = Place::of(p.likely().into_iter(), b"", SAID);
                    job.looked.push((at, next));
                    job.told();
                })
            }
            Asked::Gone => None,
        };
        if took.is_none() {
            return self.read_ends("Its server does not say what it thinks likely", now);
        }
        let ended = !job.tokens.is_empty() && job.at == job.tokens.len();
        if ended || job.records.len() >= PART {
            let (link, ask) = (job.link, job.ask);
            for part in std::mem::take(&mut job.records).chunks(crate::loom::PART) {
                let Some(job) = self.shared.reads.jobs.front_mut() else { break };
                let at = job.sent;
                job.sent += part.len() as u32;
                self.read_says(link, Msg::Chances { ask, at, part: part.to_vec() }, now);
            }
        }
        if ended {
            self.read_ends("", now);
        }
        self.tend_reads(now);
    }

    /// The first text is read, or will not be (`why`): said to who asked, and the next one's turn.
    fn read_ends(&mut self, why: &str, now: u64) {
        let r = &mut self.shared.reads;
        let Some(job) = r.jobs.pop_front() else { return };
        let (nats, passes, ms) = (job.nats, job.passes, job.ms.min(u32::MAX.into()) as u32);
        if let Some(records) = job.whole.filter(|_| why.is_empty() && r.kept.len() < KEPT) {
            let name = crate::loom::name(job.text.as_bytes());
            r.kept.insert(name, Done { records, nats, passes, ms });
        }
        let why = why.into();
        self.read_says(job.link, Msg::Spent { ask: job.ask, nats, passes, ms, why }, now);
    }

    /// No model is shared here now, or another: what waits to be read is refused, and nothing
    /// is kept of what the last one read.
    pub(crate) fn reads_stop(&mut self) {
        let (last, out) = (self.shared.reads.last, self.shared.reads.out);
        let out = out.map(|o| (o.0, Asked::Gone, o.2));
        let new = Reads { last, out, ..Reads::default() };
        let reads = std::mem::replace(&mut self.shared.reads, new);
        for job in reads.jobs {
            let (nats, passes, ms, why) = (0, 0, 0, "It shares that model no more".to_string());
            self.read_says(job.link, Msg::Spent { ask: job.ask, nats, passes, ms, why }, 0);
        }
    }

    /// Link `link` is gone: what it asked for is not read.
    pub(crate) fn reads_lost(&mut self, link: u32) {
        // (The request out for it is still the server's work: the next waits until it is done.)
        let r = &mut self.shared.reads;
        if let Some(out) = r.out.as_mut().filter(|_| r.jobs.front().is_some_and(|j| j.link == link))
        {
            out.1 = Asked::Gone;
        }
        r.jobs.retain(|j| j.link != link);
    }

    /// When the reads next need waking.
    pub(crate) fn reads_due(&self) -> Option<u64> {
        let r = &self.shared.reads;
        let busy = self.shared.writing.is_some() || self.shared.due || self.shared.runs.busy();
        let next = match r.out {
            Some(o) => Some(o.2 + LATE),
            None => (!r.jobs.is_empty() && !busy).then_some(r.rest),
        };
        let alive = (!r.jobs.is_empty()).then_some(r.alive + ALIVE);
        next.into_iter().chain(alive).min()
    }
}

/// A request to cut `text` into tokens, `first` with what the model begins a text with.
pub(super) fn tokenize(text: &str, first: bool) -> String {
    let mut out = String::from("{\"content\":");
    put(&mut out, text);
    let rest = if first { "true" } else { "false" };
    out.push_str(",\"add_special\":");
    out.push_str(rest);
    out.push_str(",\"parse_special\":false,\"with_pieces\":true}");
    out
}

#[cfg(test)]
impl Reads {
    /// The texts that wait or are being read, for tests.
    pub fn waiting(&self) -> Vec<&str> {
        self.jobs.iter().map(|j| j.text.as_str()).collect()
    }
}
