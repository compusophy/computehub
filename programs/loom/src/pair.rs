//! The pair: a node and a strong model reading one text together, a byte at a time.
//!
//! A language model gives chances to tokens, a node to bytes. A device that runs a model reads
//! a chunk of text once, a pass a token, and sends for each token the list of what the model
//! thought likely there ([`Lists`]): made from the tokens before it alone. A device with only
//! a node joins those lists with its node's own row before every byte, so a phone's few
//! megabytes of counts can better a model it could never run.
//!
//! **How a list is read a byte at a time.** The text's cut into tokens is told as it goes: before
//! each byte but the first, whether the token stopped there or goes on (a flag), and then the
//! byte. The model's chance for a flag and its row for a byte are sums over its list. What no
//! list holds is an escape: its bytes are drawn from the node's row, and it stops after each
//! with chance 0.4. So every text and every cut keeps a chance, and nothing is looked at
//! before it is told: the chances of all texts under all cuts sum to one, which the tests add up
//! in a small world. What a reader spends is therefore honest: the bits a file would take.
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
/// The least chance left to what a list does not hold.
const REST: f64 = 1e-6;
/// How far over one a list's chances may sum: they come rounded to 16 bits.
const OVER: f64 = 0.002;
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
/// The most tokens a list names.
pub const LISTED: usize = 64;
/// A chance is sent as its natural logarithm, in this many parts of one.
const PARTS: f64 = 2048.0;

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
    /// More than [`LISTED`] tokens named.
    Many,
    /// A token of no bytes came.
    Empty,
    /// The tokens' lengths do not make the text's.
    Lengths,
    /// The chances named sum to over one.
    Over,
}

/// The model's say at one token: how long the token that came is, what it thought likely (each a
/// token's bytes and its chance), and the chance of every token it did not name.
#[derive(Clone, Debug)]
struct Token {
    len: usize,
    list: Vec<(Vec<u8>, f64)>,
    rest: f64,
}

/// A model's lists for one text, a token at a time.
#[derive(Clone, Debug)]
pub struct Lists {
    tokens: Vec<Token>,
    bytes: usize,
}

/// One token's record, as it crosses a link: the length of the token that came, how many are
/// named, then each one's length, its bytes and its chance (its natural logarithm in 2,048ths,
/// 16 bits, the low byte first). A token of no bytes named is a special one, which no text holds.
pub fn record(len: u8, named: &[(&[u8], f64)]) -> Vec<u8> {
    let mut out = vec![len, named.len().min(LISTED) as u8];
    for (bytes, p) in named.iter().take(LISTED) {
        let parts = (-ln(*p) * PARTS + 0.5).clamp(0.0, 65_535.0) as u16;
        out.push(bytes.len() as u8);
        out.extend_from_slice(&bytes[..usize::from(bytes.len() as u8)]);
        out.extend_from_slice(&parts.to_le_bytes());
    }
    out
}

impl Lists {
    /// The lists `records` hold for a text of `bytes` bytes, whole, or what is wrong with them.
    pub fn read(records: &[u8], bytes: usize) -> Result<Lists, Fault> {
        let (mut tokens, mut at, mut left) = (Vec::new(), records, bytes);
        while !at.is_empty() {
            let token = tokens.len();
            let fault = |why| Fault { token, why };
            let mut take = |n: usize| {
                let (head, tail) = at.split_at_checked(n).ok_or(fault(Why::Short))?;
                at = tail;
                Ok(head)
            };
            let head = take(2)?;
            let (len, named) = (usize::from(head[0]), usize::from(head[1]));
            if len == 0 {
                return Err(fault(Why::Empty));
            }
            if named > LISTED {
                return Err(fault(Why::Many));
            }
            left = left.checked_sub(len).ok_or(fault(Why::Lengths))?;
            let (mut list, mut sum, mut special) = (Vec::with_capacity(named), 0.0, 0.0);
            for _ in 0..named {
                let n = usize::from(take(1)?[0]);
                let word = take(n)?.to_vec();
                let parts = take(2)?;
                let p = exp(-f64::from(u16::from_le_bytes([parts[0], parts[1]])) / PARTS);
                if word.is_empty() {
                    special += p;
                } else {
                    sum += p;
                    list.push((word, p));
                }
            }
            if sum + special > 1.0 + OVER {
                return Err(fault(Why::Over));
            }
            // No special token is in the text: what is left is made whole without them.
            let mut scale = 1.0 / (1.0 - special).max(REST);
            if sum * scale > 1.0 - REST {
                scale = (1.0 - REST) / sum;
            }
            list.iter_mut().for_each(|x| x.1 *= scale);
            tokens.push(Token { len, list, rest: (1.0 - sum * scale).max(REST) });
        }
        if left > 0 {
            return Err(Fault { token: tokens.len(), why: Why::Lengths });
        }
        Ok(Lists { tokens, bytes })
    }

    /// How many tokens the text was cut into: the passes the model made.
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }
}

/// The bits a text cost each way it was read: by the node alone, by the model's lists (what no
/// list holds drawn from the node's row), and by the two joined either way.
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
/// stop, which is not known until the stop is told (a pass is made only where a token ended).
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

    fn learn(&mut self, token: &[u8], next: &Token) {
        let size = self.all.1.len();
        let own = self.by.entry(token.to_vec()).or_insert_with(|| (0.0, vec![0.0; size]));
        for (n, sum) in [own, &mut self.all].map(|x| (&mut x.0, &mut x.1)) {
            *n += 1.0;
            sum.iter_mut().for_each(|x| *x += next.rest / size as f64);
            next.list.iter().for_each(|(word, p)| sum[usize::from(word[0])] += p);
        }
    }
}

/// The token being read: what the list still allows (which of its tokens begin with the bytes so
/// far, and their chances), and the escape's, all as shares of what is left.
struct Open<'a> {
    list: &'a [(Vec<u8>, f64)],
    left: Vec<(usize, f64)>,
    escape: f64,
    /// Bytes of it read.
    read: usize,
}

impl<'a> Open<'a> {
    fn new(token: &'a Token) -> Open<'a> {
        let left = token.list.iter().enumerate().map(|(i, x)| (i, x.1)).collect();
        Open { list: &token.list, left, escape: token.rest, read: 0 }
    }

    /// Before the next byte: what gives the token ending here, and what gives each next byte
    /// (`on`), the escape's drawn from the node's row.
    fn next(&self, node: &[f64], on: &mut [f64]) -> f64 {
        // At a token's start it has no byte yet, so it cannot end.
        let (ends, goes) = if self.read == 0 { (0.0, 1.0) } else { (STOP, 1.0 - STOP) };
        let mut stop = ends * self.escape;
        on.iter_mut().zip(node).for_each(|(o, n)| *o = goes * self.escape * n);
        for (i, p) in &self.left {
            match self.list[*i].0.get(self.read) {
                Some(b) => on[usize::from(*b)] += p,
                None => stop += p,
            }
        }
        stop
    }

    /// The token goes on with `byte`; `on` is what gave each byte.
    fn push(&mut self, byte: u8, node: &[f64], on: &[f64]) {
        let (at, b) = (self.read, usize::from(byte));
        let goes = if at == 0 { 1.0 } else { 1.0 - STOP };
        self.left.retain(|(i, _)| self.list[*i].0.get(at) == Some(&byte));
        self.left.iter_mut().for_each(|x| x.1 /= on[b]);
        self.escape = (goes * self.escape * node[b] / on[b]).max(FAINT);
        self.read += 1;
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
        Pair { guess: Guess::new(size), sum: 0.5, product: START, flag: FLAG_START }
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
        let (mut say, mut lean) = (row(), row());
        let mut bits = Bits { bytes: text.len(), ..Bits::default() };
        let (mut token, mut began) = (0, 0);
        let Some(first) = lists.tokens.first() else { return Ok(bits) };
        let mut open = Open::new(first);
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
            if at > 0 {
                let goes: f64 = on.iter().sum();
                let stopped = at - began == lists.tokens[token].len;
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
                let f = [1.0, ln(q / (1.0 - q)), (after - within).clamp(-SAY, SAY)];
                let z: f64 = self.flag.iter().zip(&f).map(|(w, f)| w * f).sum();
                let q = held(1.0 / (1.0 + exp(-z)));
                bits.multiplied -= log2(told(q));
                let off = q - f64::from(u8::from(stopped));
                self.flag.iter_mut().zip(&f).for_each(|(w, f)| *w -= FLAG_RATE * off * f);
                if stopped {
                    let next = &lists.tokens[token + 1];
                    self.guess.learn(&text[began..at], next);
                    (token, began) = (token + 1, at);
                    open = Open::new(next);
                    stop = open.next(&node, &mut on);
                    debug_assert!(stop == 0.0);
                }
            }

            // The byte.
            let goes: f64 = on.iter().sum();
            floored(&on, goes, &mut model);
            bits.model -= log2(model[came]);
            let (m, n) = (model_ * model[came], node_ * node[came]);
            let both = self.sum * m + (1.0 - self.sum) * n;
            bits.summed -= log2(both);
            self.sum = (1.0 - SHARE) * self.sum * m / both + SHARE / 2.0;
            bits.multiplied -= log2(self.multiply(&model, &say, came, &mut lean));
            open.push(byte, &node, &on);
        }
        Ok(bits)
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
