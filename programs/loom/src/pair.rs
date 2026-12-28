//! The pair: a node and a strong model reading one text together, a byte at a time.
//!
//! A language model gives chances to tokens, a node to bytes. A device that runs a model reads
//! a chunk of text once, a pass a token, and sends what the model thought likely at each
//! ([`Lists`]): made from the tokens before it alone. A device with only a node joins that with
//! its node's own row before every byte, so a phone's few megabytes of counts can better a model
//! it could never run.
//!
//! **How a token is read a byte at a time.** The text's cut into tokens is told as it goes: before
//! each byte but the first, whether the token stopped there or goes on (a flag), and then the
//! byte. For both, only sums over the tokens the model thought likely are of use, those that begin
//! with the bytes read so far: how many of them end there, and how many go on with each byte.
//! So those sums are what is sent, for each place in the token that came ([`Place`]), never the
//! tokens: thousands of them count, in a few hundred bytes. What they leave out is an escape: its
//! bytes are drawn from the node's row, and it stops after each with chance 0.4. So every text
//! and every cut keeps a chance, and nothing is looked at before it is told: the chances of all
//! texts under all cuts sum to one, which the tests add up in a small world. What a reader spends
//! is therefore honest: the bits a file would take.
//!
//! **Where a stop is unsure**, the flag need not come first. Where the model alone gives the token
//! a chance of [`UNSURE`] or more to end at the bytes so far, the model has said both what goes on
//! and what would follow a stop (where the token does go on, that takes a pass more: a *look*), so
//! the byte is read by the two weighed together, and the flag is told after it, when the byte
//! has all but said it.
//!
//! **The two joins**, both read at once ([`Bits`]):
//!
//! - *summed*: the flag and the byte as one symbol, the model's chance and the node's weighed by
//!   what each gave lately, as the loom's mix weighs cards ([`crate::mix`]);
//! - *multiplied*: the two rows raised to weights learned as the text is read and made to sum to
//!   one, the flag moved by which answer the node's row fits better.
//!
//! Beside a far stronger model the sum can cost more than it saves and the product does not
//! (`docs/loom.md`, "byte by byte"); which one a device reads by is measured, never assumed
//! ([`used`]). The pair stands beside the node, never in its mix: a node keeps cards, credits
//! them and tells of them as if no model were there, so it is no worse when the model leaves.
//!
//! Its floats are the weave's ([`weave::fx`]): the same lists and rows give the same bits on
//! every device.

use std::collections::BTreeMap;

use weave::fx::{exp, ln, log2};

use crate::node::MARGIN;

/// The chance an escape stops after each byte it made.
const STOP: f64 = 0.4;
/// The even row's share in the model's rows.
const FLOOR: f64 = 1e-5;
/// The least chance that a token is none a model said.
const REST: f64 = 1e-6;
/// The least chance a node's row is taken to give.
const LEAST: f64 = 1e-9;
/// The least an escape weighs beside what is still listed. Only shares of what is left are used,
/// so this keeps them defined and takes nothing from the sums to one.
const FAINT: f64 = 1e-100;
/// A flag's chance stays this far from 0 and 1.
const SURE: f64 = 1e-6;
/// The part of the summed join's weight handed round after each byte.
const SHARE: f64 = 0.02;
/// The product's weights at the start (the model's, the node's), how fast they learn, and what
/// they are held within.
const START: [f64; 2] = [1.0, 0.3];
const RATE: f64 = 0.01;
const HELD: (f64, f64) = (-1.0, 8.0);
/// The product's flag: a constant, the model's own say, and the node's lean; its rate; what
/// each of the last two is held within.
const FLAG_START: [f64; 3] = [0.0, 1.0, 1.0];
const FLAG_RATE: f64 = 0.02;
const SAY: f64 = 20.0;
/// The number of this way of saying what a model thought likely: another one's records are not
/// to be read, nor asked for.
pub const FORM: u8 = 1;
/// The least chance, by the model alone, that a token ends at the bytes read of it for the model to
/// be asked what would follow.
pub const UNSURE: f64 = 0.1;
/// The least chance at a place that is sent.
pub const SAID: f64 = 3e-5;
/// A chance is sent as its natural logarithm in this many parts of one, a byte ([`NONE`]: no
/// chance).
const PARTS: f64 = 24.0;
const NONE: u8 = 255;

/// What is wrong with lists that came, and at which token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub token: usize,
    pub why: Why,
}

/// The ways lists are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A record ends before all it says it holds.
    Short,
    /// A token of no bytes came.
    Empty,
    /// The tokens' lengths do not make the text's.
    Lengths,
    /// A place's bytes are not in order, or a token ends before it begins.
    Order,
    /// A token goes on where the model was unsure, and what would follow a stop was not looked at.
    Unlooked,
}

/// What a model thought likely at one place in a token, by the tokens it named that begin with the
/// bytes before: that the token ends there, and that it goes on with each byte (in order, those
/// too unlikely left out); and how much of all that is not said. Each a chance as it is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    lost: u8,
    stop: u8,
    on: Vec<(u8, u8)>,
}

fn parts(p: f64) -> u8 {
    let n = if p > 0.0 { -ln(p) * PARTS + 0.5 } else { f64::from(NONE) };
    n.clamp(0.0, f64::from(NONE)) as u8
}

fn chance(parts: u8) -> f64 {
    if parts == NONE { 0.0 } else { exp(-f64::from(parts) / PARTS) }
}

impl Place {
    /// The place after the bytes `read` of a token, by what a model thought likely there: tokens
    /// (one of no bytes is a special one, which no text holds) and their chances. Those under
    /// `said` ([`SAID`]) of what is left there are not sent.
    pub fn of<'a>(likely: impl Iterator<Item = (&'a [u8], f64)>, read: &[u8], said: f64) -> Place {
        let (mut special, mut stop, mut on) = (0.0, 0.0, [0.0; 256]);
        for (word, p) in likely {
            if word.is_empty() {
                special += p;
            } else if let Some(rest) = word.strip_prefix(read) {
                *rest.first().map_or(&mut stop, |b| &mut on[usize::from(*b)]) += p;
            }
        }
        let sum = stop + on.iter().sum::<f64>();
        // (A token that was none of those may begin in any way: said of the start alone.)
        let all = if read.is_empty() { (1.0 - special).max(sum) } else { sum };
        let part = |p: f64| if p >= said * all { parts(p / all) } else { NONE };
        let mut each: Vec<(u8, u8)> = (0..=255).zip(on.map(part)).collect();
        each.retain(|x| x.1 != NONE);
        if each.len() == 256 {
            // (A record counts to 255.)
            let least = (0..256).max_by_key(|i| each[*i].1);
            least.map(|i| each.remove(i));
        }
        let kept: f64 = each.iter().map(|x| on[usize::from(x.0)]).sum();
        let stop = (part(stop), if part(stop) == NONE { 0.0 } else { stop });
        let lost = if all > 0.0 { 1.0 - (kept + stop.1) / all } else { 1.0 };
        Place { lost: parts(lost), stop: stop.0, on: each }
    }

    /// The places of the token `token`: its start, after each of its bytes, and its end.
    pub fn along(likely: &[(&[u8], f64)], token: &[u8], said: f64) -> Vec<Place> {
        let after = |n| Place::of(likely.iter().copied(), &token[..n], said);
        (0..=token.len()).map(after).collect()
    }

    /// What its chances sum to as they were sent.
    fn sum(&self) -> f64 {
        chance(self.stop) + self.on.iter().map(|x| chance(x.1)).sum::<f64>()
    }

    /// The share it does not say.
    fn lost(&self) -> f64 {
        let (lost, sum) = (chance(self.lost), self.sum());
        if sum > 0.0 { lost / (lost + sum) } else { 1.0 }
    }

    /// The chance by the model alone that the token ends here: at [`UNSURE`] or more the pair
    /// needs a look, unless the token did end.
    pub fn ends(&self) -> f64 {
        let sum = self.sum();
        if sum > 0.0 { chance(self.stop) / sum } else { 0.0 }
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend([self.lost, self.stop, self.on.len().min(255) as u8]);
        self.on.iter().take(255).for_each(|x| out.extend([x.0, x.1]));
    }
}

/// The model's say at one token: the places of the token that came, its start first and its end
/// last, and its looks: what would have followed had the token ended after so many of its bytes.
#[derive(Clone, Debug)]
struct Token {
    places: Vec<Place>,
    looks: BTreeMap<usize, Place>,
}

impl Token {
    fn len(&self) -> usize {
        self.places.len() - 1
    }
}

/// A model's lists for one text, a token at a time.
#[derive(Clone, Debug)]
pub struct Lists {
    tokens: Vec<Token>,
    bytes: usize,
}

/// One token's record, as it crosses a link: how many bytes it is, its places (one more than
/// that), how many looks, and each one's place in the token and what would have followed. A place
/// is the chance it leaves unsaid, that of a stop, how many bytes it names, and each one and its
/// chance: a logarithm in 24ths, a byte (255: none).
pub fn record(places: &[Place], looks: &[(u8, Place)]) -> Vec<u8> {
    let mut out = vec![places.len().saturating_sub(1) as u8];
    places.iter().for_each(|p| p.write(&mut out));
    out.push(looks.len() as u8);
    for (at, place) in looks {
        out.push(*at);
        place.write(&mut out);
    }
    out
}

/// The bytes of text said by the whole tokens at the front of `records`, the rest not come yet.
pub fn said(records: &[u8]) -> usize {
    said_from(records, 0).0
}

/// The bytes of text said by the whole tokens of `records` from `from` on (where the whole
/// tokens before it end), and where these end: records that come in parts are read once each.
pub fn said_from(records: &[u8], from: usize) -> (usize, usize) {
    let mut sent = Sent(records.get(from..).unwrap_or(&[]));
    let (mut bytes, mut end) = (0, from);
    while let Ok(token) = sent.token() {
        bytes += token.len();
        end = records.len() - sent.0.len();
    }
    (bytes, end)
}

/// Bytes that came, read from the front.
struct Sent<'a>(&'a [u8]);

impl<'a> Sent<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Why> {
        let (head, tail) = self.0.split_at_checked(n).ok_or(Why::Short)?;
        self.0 = tail;
        Ok(head)
    }

    fn byte(&mut self) -> Result<usize, Why> {
        Ok(usize::from(self.take(1)?[0]))
    }

    fn place(&mut self) -> Result<Place, Why> {
        let (lost, stop, n) = (self.take(1)?[0], self.take(1)?[0], self.byte()?);
        let on: Vec<(u8, u8)> = self.take(2 * n)?.chunks_exact(2).map(|x| (x[0], x[1])).collect();
        match on.windows(2).all(|x| x[0].0 < x[1].0) {
            true => Ok(Place { lost, stop, on }),
            false => Err(Why::Order),
        }
    }

    fn token(&mut self) -> Result<Token, Why> {
        let len = self.byte()?;
        if len == 0 {
            return Err(Why::Empty);
        }
        let mut places = Vec::with_capacity(len + 1);
        for _ in 0..=len {
            places.push(self.place()?);
        }
        let mut looks = BTreeMap::new();
        for _ in 0..self.byte()? {
            let at = self.byte()?;
            looks.insert(at, self.place()?);
        }
        match looks.values().chain(&places[..1]).all(|p| p.stop == NONE) {
            true => Ok(Token { places, looks }),
            false => Err(Why::Order),
        }
    }
}

impl Lists {
    /// The lists `records` hold for a text of `bytes` bytes, whole, or what is wrong with them.
    pub fn read(records: &[u8], bytes: usize) -> Result<Lists, Fault> {
        let (mut tokens, mut sent, mut left) = (Vec::new(), Sent(records), bytes);
        while !sent.0.is_empty() {
            let fault = |why| Fault { token: tokens.len(), why };
            let token = sent.token().map_err(fault)?;
            left = left.checked_sub(token.len()).ok_or(fault(Why::Lengths))?;
            tokens.push(token);
        }
        if left > 0 {
            return Err(Fault { token: tokens.len(), why: Why::Lengths });
        }
        Ok(Lists { tokens, bytes })
    }

    /// How many tokens the text was cut into.
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }
}

/// The bits a text cost each way it was read: by the node alone, by what the model said (what that
/// leaves out drawn from the node's row), and by the two joined either way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bits {
    pub node: f64,
    pub model: f64,
    pub summed: f64,
    pub multiplied: f64,
    pub bytes: usize,
}

impl std::ops::AddAssign for Bits {
    fn add_assign(&mut self, b: Bits) {
        self.node += b.node;
        self.model += b.model;
        self.summed += b.summed;
        self.multiplied += b.multiplied;
        self.bytes += b.bytes;
    }
}

/// Whether a device should read by the pair: only if it reads the judged text in fewer bits than
/// the better of the two alone, by more than a node asks of a card ([`MARGIN`]).
pub fn used(node: f64, model: f64, pair: f64) -> bool {
    pair < (1.0 - MARGIN) * node.min(model)
}

/// What the model gave the first byte after each token so far: the stand-in for its row after a
/// stop where that was not looked at.
#[derive(Clone, Debug)]
struct Guess {
    by: BTreeMap<Vec<u8>, (f64, Vec<f64>)>,
    all: (f64, Vec<f64>),
}

impl Guess {
    fn new(size: usize) -> Guess {
        Guess { by: BTreeMap::new(), all: (0.0, vec![0.0; size]) }
    }

    /// The mean of the rows after `token`, with one more as they are after any token, which has
    /// one more that is even.
    fn row(&self, token: &[u8], out: &mut [f64]) {
        let even = 1.0 / out.len() as f64;
        for (o, x) in out.iter_mut().zip(&self.all.1) {
            *o = (x + even) / (self.all.0 + 1.0);
        }
        if let Some((n, sum)) = self.by.get(token) {
            for (o, x) in out.iter_mut().zip(sum) {
                *o = (x + *o) / (n + 1.0);
            }
        }
    }

    fn learn(&mut self, token: &[u8], next: &Place) {
        let size = self.all.1.len();
        let lost = next.lost().max(REST);
        let scale = (1.0 - lost) / next.sum().max(LEAST);
        let own = self.by.entry(token.to_vec()).or_insert_with(|| (0.0, vec![0.0; size]));
        for (n, sum) in [own, &mut self.all].map(|x| (&mut x.0, &mut x.1)) {
            *n += 1.0;
            sum.iter_mut().for_each(|x| *x += lost / size as f64);
            next.on.iter().for_each(|x| sum[usize::from(x.0)] += scale * chance(x.1));
        }
    }
}

/// The token being read: its places, how many bytes of it are read, and of what is left, the
/// share of the tokens the model said and that of the escape.
struct Open<'a> {
    places: &'a [Place],
    read: usize,
    model: f64,
    escape: f64,
}

impl<'a> Open<'a> {
    fn new(places: &'a [Place]) -> Open<'a> {
        let mut open = Open { places, read: 0, model: 1.0, escape: 0.0 };
        open.lose();
        open
    }

    fn here(&self) -> &'a Place {
        &self.places[self.read]
    }

    /// What the model leaves unsaid of this place goes on as the escape does.
    fn lose(&mut self) {
        let lost = self.here().lost().max(if self.read == 0 { REST } else { 0.0 });
        self.escape += self.model * lost;
        self.model *= 1.0 - lost;
    }

    /// Before the next byte: what gives the token ending here, and what gives each next byte
    /// (`on`), the escape's drawn from the node's row.
    fn next(&self, node: &[f64], on: &mut [f64]) -> f64 {
        // At a token's start it has no byte yet, so it cannot end.
        let (ends, goes) = if self.read == 0 { (0.0, 1.0) } else { (STOP, 1.0 - STOP) };
        on.iter_mut().zip(node).for_each(|(o, n)| *o = goes * self.escape * n);
        let (here, scale) = (self.here(), self.scale());
        here.on.iter().for_each(|x| on[usize::from(x.0)] += scale * chance(x.1));
        ends * self.escape + scale * chance(here.stop)
    }

    /// What a chance sent for this place is multiplied by, to be a share of what is left.
    fn scale(&self) -> f64 {
        let sum = self.here().sum();
        if sum > 0.0 { self.model / sum } else { 0.0 }
    }

    /// The token goes on with `byte`; `on` is what gave each byte.
    fn push(&mut self, byte: u8, node: &[f64], on: &[f64]) {
        let b = usize::from(byte);
        let goes = if self.read == 0 { 1.0 } else { 1.0 - STOP };
        let said = self.here().on.iter().find(|x| x.0 == byte).map_or(0.0, |x| chance(x.1));
        self.model = self.scale() * said / on[b];
        self.escape = (goes * self.escape * node[b] / on[b]).max(FAINT);
        self.read += 1;
        self.lose();
    }
}

/// A node and a model reading together. What it learns (the two joins' weights, what follows each
/// token) goes on from one text to the next.
#[derive(Clone, Debug)]
pub struct Pair {
    guess: Guess,
    /// The summed join's weight for the model; the node's is the rest.
    sum: f64,
    product: [f64; 2],
    flag: [f64; 3],
    /// [`UNSURE`]; another only to measure what another would read.
    pub unsure: f64,
}

impl Default for Pair {
    fn default() -> Pair {
        Pair::over(weave::BYTES)
    }
}

impl Pair {
    /// A pair that has read nothing, over texts of `size` symbols: a byte's 256, or fewer in the
    /// small worlds the tests add up.
    fn over(size: usize) -> Pair {
        let guess = Guess::new(size);
        Pair { guess, sum: 0.5, product: START, flag: FLAG_START, unsure: UNSURE }
    }

    /// Reads `text` by a model's `lists` for it and the node's `rows`: `rows(at, row)` writes the
    /// node's chance for each value of byte `at`, made from the bytes before it (they are made to
    /// sum to one here). The bits it cost each way, or what does not fit.
    pub fn read(
        &mut self,
        text: &[u8],
        lists: &Lists,
        mut rows: impl FnMut(usize, &mut [f64]),
    ) -> Result<Bits, Fault> {
        if lists.bytes != text.len() {
            return Err(Fault { token: lists.len(), why: Why::Lengths });
        }
        let size = self.guess.all.1.len();
        let row = || vec![0.0; size];
        let (mut node, mut on, mut guess, mut model) = (row(), row(), row(), row());
        let (mut say, mut lean, mut then) = (row(), row(), row());
        let mut bits = Bits { bytes: text.len(), ..Bits::default() };
        let (mut token, mut began) = (0, 0);
        let Some(first) = lists.tokens.first() else { return Ok(bits) };
        let mut open = Open::new(&first.places);
        for (at, &byte) in text.iter().enumerate() {
            let came = usize::from(byte);
            rows(at, &mut node);
            node.iter_mut().for_each(|x| *x = if *x > LEAST { *x } else { LEAST });
            whole(&mut node);
            say.iter_mut().zip(&node).for_each(|(s, n)| *s = ln(*n));
            bits.node -= log2(node[came]);

            // The flag: did the token stop here? None is owed before the text's first byte.
            // `model_` and `node_`: each one's chance of what the flag said, for the sum.
            let mut stop = open.next(&node, &mut on);
            let (mut model_, mut node_) = (1.0, 1.0);
            if at > 0 && open.here().ends() >= self.unsure {
                // Unsure: the byte first, by both answers weighed together, then the flag.
                let here = &lists.tokens[token];
                let stopped = at - began == here.len();
                let next = match stopped {
                    true => &lists.tokens[token + 1].places[..],
                    false => {
                        let look = here.looks.get(&(at - began));
                        std::slice::from_ref(look.ok_or(Fault { token, why: Why::Unlooked })?)
                    }
                };
                let goes: f64 = on.iter().sum();
                let after = Open::new(next);
                after.next(&node, &mut then);
                let q = held(stop / (stop + goes));
                let both = |b: usize| (q * then[b], (1.0 - q) * on[b] / goes);
                (0..size).for_each(|b| guess[b] = both(b).0 + both(b).1);
                floored(&guess, guess.iter().sum(), &mut model);
                self.byte(&model, &node, &say, came, (1.0, 1.0), &mut lean, &mut bits);
                let (ended, ran) = both(came);
                let flag = held(ended / (ended + ran));
                let cost = -log2(if stopped { flag } else { 1.0 - flag });
                bits.model += cost;
                bits.summed += cost;
                bits.multiplied += cost;
                self.guess.learn(&text[began..at], &next[0]);
                if stopped {
                    (token, began) = (token + 1, at);
                    open = after;
                    std::mem::swap(&mut on, &mut then);
                }
                open.push(byte, &node, &on);
                continue;
            }
            if at > 0 {
                let goes: f64 = on.iter().sum();
                let stopped = at - began == lists.tokens[token].len();
                let told = |q: f64| if stopped { q } else { 1.0 - q };
                let q = held(stop / (stop + goes));
                model_ = told(q);
                bits.model -= log2(model_);
                self.guess.row(&text[began..at], &mut guess);
                // Given the byte, how the model would share it between the two answers.
                let (ends, runs) = (stop * guess[came], on[came]);
                node_ = told(ends / (ends + runs));
                // The product's: which answer fits the node's row.
                floored(&on, goes, &mut model);
                let after = self.fit(&guess, &say, &mut lean);
                let within = self.fit(&model, &say, &mut lean);
                let f = telling(q, after - within);
                let q = self.flagged(&f);
                bits.multiplied -= log2(told(q));
                let off = q - f64::from(u8::from(stopped));
                self.flag.iter_mut().zip(&f).for_each(|(w, f)| *w -= FLAG_RATE * off * f);
                if stopped {
                    let next = &lists.tokens[token + 1].places[..];
                    self.guess.learn(&text[began..at], &next[0]);
                    (token, began) = (token + 1, at);
                    open = Open::new(next);
                    stop = open.next(&node, &mut on);
                    debug_assert!(stop == 0.0);
                }
            }

            // The byte.
            let goes: f64 = on.iter().sum();
            floored(&on, goes, &mut model);
            self.byte(&model, &node, &say, came, (model_, node_), &mut lean, &mut bits);
            open.push(byte, &node, &on);
        }
        Ok(bits)
    }

    /// What the two would write next where a token's bytes so far are `read`: the chance that the
    /// token ends there (returned), and that of each byte if it does not (`out`, of one in all;
    /// nothing where no token goes on). `likely` is what the model gives the tokens it listed
    /// there and `node` the node's row for the next byte: the product they are read by, but only
    /// a token the model listed can come of it. It learns nothing: a pair that learned from what it
    /// expects would only expect it more.
    pub fn next(&self, likely: &[(&[u8], f64)], read: &[u8], node: &[f64], out: &mut [f64]) -> f64 {
        let size = out.len();
        let place = Place::of(likely.iter().copied(), read, 0.0);
        let mut on = vec![0.0; size];
        place.on.iter().for_each(|x| on[usize::from(x.0)] = chance(x.1));
        let (stop, goes) = (chance(place.stop), on.iter().sum::<f64>());
        let (mut model, mut room) = (vec![0.0; size], vec![0.0; size]);
        let mut node: Vec<f64> = node.iter().map(|x| if *x > LEAST { *x } else { LEAST }).collect();
        whole(&mut node);
        let say: Vec<f64> = node.iter().map(|n| ln(*n)).collect();
        out.fill(0.0);
        if goes <= 0.0 {
            return 1.0;
        }
        floored(&on, goes, &mut model);
        let within = self.fit(&model, &say, &mut room);
        for ((o, s), on) in out.iter_mut().zip(&room).zip(&on) {
            *o = if *on > 0.0 { exp(s - within) } else { 0.0 };
        }
        whole(out);
        if stop <= 0.0 {
            return 0.0;
        }
        let mut guess = vec![0.0; size];
        self.guess.row(read, &mut guess);
        let after = self.fit(&guess, &say, &mut room);
        let f = telling(held(stop / (stop + goes)), after - within);
        self.flagged(&f)
    }

    /// The model's list `likely` came for the place after the token `token`: what follows such a
    /// token, which the flags after it are moved by.
    pub fn followed(&mut self, token: &[u8], likely: &[(&[u8], f64)]) {
        self.guess.learn(token, &Place::of(likely.iter().copied(), b"", SAID));
    }

    /// The product's chance that a token stopped, by what [`telling`] says of it.
    fn flagged(&self, f: &[f64; 3]) -> f64 {
        let z: f64 = self.flag.iter().zip(f).map(|(w, f)| w * f).sum();
        held(1.0 / (1.0 + exp(-z)))
    }

    /// The byte that came, by the model's row for it and the node's (`say`, its logarithms):
    /// what it costs each way, and what the joins learn of it. `told`: each one's chance of the
    /// flag told just before, which the sum weighs with the byte.
    #[allow(clippy::too_many_arguments)]
    fn byte(
        &mut self,
        model: &[f64],
        node: &[f64],
        say: &[f64],
        came: usize,
        told: (f64, f64),
        room: &mut [f64],
        bits: &mut Bits,
    ) {
        bits.model -= log2(model[came]);
        let (m, n) = (told.0 * model[came], told.1 * node[came]);
        let both = self.sum * m + (1.0 - self.sum) * n;
        bits.summed -= log2(both);
        self.sum = (1.0 - SHARE) * self.sum * m / both + SHARE / 2.0;
        bits.multiplied -= log2(self.multiply(model, say, came, room));
    }

    /// The logarithm of what the product of `row` and the node's row (`say`, its logarithms)
    /// sums to: how well the two agree.
    fn fit(&self, row: &[f64], say: &[f64], room: &mut [f64]) -> f64 {
        let [a, c] = self.product;
        let scores = row.iter().zip(say).map(|(r, s)| a * ln(*r) + c * s);
        room.iter_mut().zip(scores).for_each(|(o, s)| *o = s);
        let top = room.iter().fold(f64::NEG_INFINITY, |t, s| t.max(*s));
        top + ln(room.iter().map(|s| exp(s - top)).sum())
    }

    /// The product's chance for the byte that came; then its weights go down the slope of the
    /// bits it cost.
    fn multiply(&mut self, row: &[f64], say: &[f64], came: usize, room: &mut [f64]) -> f64 {
        let fit = self.fit(row, say, room);
        let (mut p, mut mean) = (0.0, [0.0; 2]);
        for (b, s) in room.iter().enumerate() {
            let x = exp(s - fit);
            mean[0] += x * ln(row[b]);
            mean[1] += x * say[b];
            if b == came {
                p = x;
            }
        }
        for (w, (mean, own)) in
            self.product.iter_mut().zip([(mean[0], ln(row[came])), (mean[1], say[came])])
        {
            *w = (*w - RATE * (mean - own)).clamp(HELD.0, HELD.1);
        }
        p
    }
}

/// What a flag is told by: the model's own chance `q` that the token stopped, and by how much
/// better the node's row fits what follows a stop than what goes on.
fn telling(q: f64, fits: f64) -> [f64; 3] {
    [1.0, ln(q / (1.0 - q)), fits.clamp(-SAY, SAY)]
}

/// A flag's chance, kept from 0 and 1.
fn held(q: f64) -> f64 {
    q.clamp(SURE, 1.0 - SURE)
}

/// `row` made to sum to one.
fn whole(row: &mut [f64]) {
    let sum: f64 = row.iter().sum();
    row.iter_mut().for_each(|x| *x /= sum);
}

/// The chances `on` gives, of `sum` in all, with [`FLOOR`] of an even row.
fn floored(on: &[f64], sum: f64, out: &mut [f64]) {
    let even = FLOOR / on.len() as f64;
    out.iter_mut().zip(on).for_each(|(o, x)| *o = (1.0 - FLOOR) * x / sum + even);
}

#[cfg(test)]
mod tests;
