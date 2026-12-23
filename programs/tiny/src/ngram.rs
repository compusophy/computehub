//! The baseline: an n-gram model over the same tokens the transformer reads. Its held-out loss
//! interpolates every order Witten-Bell's way, down to the uniform; it samples from the longest
//! context it has seen, backing off until it has seen one.

use std::collections::BTreeMap;

use crate::{EOS, Rng, fnv};

/// What followed one context: how often, and how often each token.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Next {
    total: u32,
    /// Each token that followed and its count, by token.
    by: Vec<(u32, u32)>,
}

/// Counts of what follows each context of up to `n - 1` tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ngram {
    pub n: usize,
    vocab: usize,
    /// Per context length k (0 to n - 1), by the FNV-1a hash of the context's tokens.
    counts: Vec<BTreeMap<u64, Next>>,
}

/// The key of a context.
fn key(ctx: &[u32]) -> u64 {
    let bytes: Vec<u8> = ctx.iter().flat_map(|t| t.to_le_bytes()).collect();
    fnv(&bytes)
}

impl Ngram {
    /// Counts `stream` (one sequence: its contexts run across the end tokens in it, as the
    /// transformer's windows do) for order `n` over `vocab` tokens.
    pub fn train(stream: &[u32], n: usize, vocab: usize) -> Ngram {
        let mut g = Ngram::new(n, vocab);
        g.count(stream);
        g
    }

    /// No counts yet, for order `n` over `vocab` tokens.
    pub fn new(n: usize, vocab: usize) -> Ngram {
        let n = n.max(1);
        Ngram { n, vocab, counts: vec![BTreeMap::new(); n] }
    }

    /// Counts `stream` too, a sequence of its own: no context runs into it from what was counted
    /// before. Counts add: streams counted in any order, on any devices, make the same counts.
    pub fn count(&mut self, stream: &[u32]) {
        for i in 0..stream.len() {
            for (k, map) in self.counts.iter_mut().enumerate().take(i + 1) {
                let next: &mut Next = map.entry(key(&stream[i - k..i])).or_default();
                next.total += 1;
                match next.by.binary_search_by_key(&stream[i], |b| b.0) {
                    Ok(at) => next.by[at].1 += 1,
                    Err(at) => next.by.insert(at, (stream[i], 1)),
                }
            }
        }
    }

    /// Takes `stream` out again: what [`Ngram::count`] of it added, exactly, so the counts
    /// are as they were before it. Only for a stream that was counted, and whole.
    pub fn uncount(&mut self, stream: &[u32]) {
        for i in 0..stream.len() {
            for (k, map) in self.counts.iter_mut().enumerate().take(i + 1) {
                let at = key(&stream[i - k..i]);
                let Some(next) = map.get_mut(&at) else { continue };
                next.total = next.total.saturating_sub(1);
                if let Ok(b) = next.by.binary_search_by_key(&stream[i], |b| b.0) {
                    next.by[b].1 = next.by[b].1.saturating_sub(1);
                    if next.by[b].1 == 0 {
                        next.by.remove(b);
                    }
                }
                if next.by.is_empty() {
                    map.remove(&at);
                }
            }
        }
    }

    /// The same counts read as order `n`, at most the order trained. A context's counts do not
    /// depend on the longest order counted, so one model of the longest order holds every
    /// lower order: counting each order apart takes their sum, past a small machine's memory.
    pub fn at_order(&mut self, n: usize) {
        self.n = n.clamp(1, self.counts.len());
    }

    /// The chance of `w` after `ctx` (its last n - 1 tokens): the uniform, then each longer
    /// context seen, Witten-Bell: (count of w + kinds seen x lower) / (count + kinds seen).
    pub fn prob(&self, ctx: &[u32], w: u32) -> f64 {
        let mut p = 1.0 / self.vocab as f64;
        for k in 0..self.n.min(ctx.len() + 1) {
            let Some(next) = self.counts[k].get(&key(&ctx[ctx.len() - k..])) else { break };
            let kinds = next.by.len() as f64;
            let cw = next.by.binary_search_by_key(&w, |b| b.0).map_or(0, |at| next.by[at].1);
            p = (f64::from(cw) + kinds * p) / (f64::from(next.total) + kinds);
        }
        p
    }

    /// The chance of every token after `ctx`, into `out` (as long as the vocab): what
    /// [`Ngram::prob`] says of each, all at once.
    pub fn spread(&self, ctx: &[u32], out: &mut [f32]) {
        out.fill(1.0 / self.vocab as f32);
        for k in 0..self.n.min(ctx.len() + 1) {
            let Some(next) = self.counts[k].get(&key(&ctx[ctx.len() - k..])) else { break };
            let (kinds, all) = (next.by.len() as f32, next.total as f32 + next.by.len() as f32);
            out.iter_mut().for_each(|p| *p *= kinds / all);
            for &(w, c) in &next.by {
                if let Some(p) = out.get_mut(w as usize) {
                    *p += c as f32 / all;
                }
            }
        }
    }

    /// The mean of `-ln p` over every token of each sequence but its first, in nats.
    pub fn loss(&self, seqs: &[Vec<u32>]) -> f64 {
        let (mut sum, mut count) = (0f64, 0usize);
        for s in seqs {
            for i in 1..s.len() {
                sum -= self.prob(&s[..i], s[i]).ln();
                count += 1;
            }
        }
        sum / count.max(1) as f64
    }

    /// A token to follow `ctx`: drawn from what followed its longest context seen, each count
    /// raised to 1 / `temp`.
    pub fn sample(&self, ctx: &[u32], temp: f64, rng: &mut Rng) -> u32 {
        self.sample_where(ctx, temp, rng, &|_| true).unwrap_or(EOS)
    }

    /// [`Ngram::sample`] among the tokens `allow` lets through: from the longest context seen
    /// that was followed by one of them; none if no context was.
    pub fn sample_where(
        &self,
        ctx: &[u32],
        temp: f64,
        rng: &mut Rng,
        allow: &dyn Fn(u32) -> bool,
    ) -> Option<u32> {
        for k in (0..self.n.min(ctx.len() + 1)).rev() {
            let Some(next) = self.counts[k].get(&key(&ctx[ctx.len() - k..])) else { continue };
            let by: Vec<&(u32, u32)> = next.by.iter().filter(|b| allow(b.0)).collect();
            if by.is_empty() {
                continue;
            }
            let weights: Vec<f64> = by.iter().map(|b| f64::from(b.1).powf(1.0 / temp)).collect();
            let mut u = rng.unit() * weights.iter().sum::<f64>();
            for (w, b) in weights.iter().zip(&by) {
                if u < *w {
                    return Some(b.0);
                }
                u -= w;
            }
            return by.last().map(|b| b.0);
        }
        None
    }

    /// Up to `max` tokens after `prompt`, stopping after [`EOS`] (kept).
    pub fn generate(&self, prompt: &[u32], max: usize, temp: f64, rng: &mut Rng) -> Vec<u32> {
        let mut seq = prompt.to_vec();
        let start = seq.len();
        while seq.len() - start < max {
            let from = seq.len().saturating_sub(self.n - 1);
            let next = self.sample(&seq[from..], temp, rng);
            seq.push(next);
            if next == EOS {
                break;
            }
        }
        seq.split_off(start)
    }
}
