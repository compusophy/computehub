//! The mix: every card's chance for the next byte, weighed by what each has predicted so far.
//!
//! The cards start equal. After each byte a card's weight is multiplied by the chance it gave
//! that byte, and a [`SHARE`] of all the weight is then handed round equally, so a card that
//! fell behind can come back: the mix follows whichever card is best just now, and reads a text
//! in fewer bits than its best card wherever the cards know different things. It never looks
//! ahead, and needs nothing of a card but the chance it gave each byte that came.
//!
//! It is what a node keeps cards by, credits their makers by and tells what it kept by
//! ([`crate::node`]). What it reads and writes by is a weave of the same cards ([`weave`]),
//! which reads the text it judges by in fewer bits (`docs/loom.md`).

/// The part of the weight handed round after each byte.
pub const SHARE: f64 = 0.05;

/// The bits the mix of `cards` spends on a text: each card's chances for the text's bytes, in
/// turn. No cards: none.
pub fn bits(cards: &[&[f32]]) -> f64 {
    shared(cards, SHARE)
}

/// [`bits`], with `share` of the weight handed round after each byte: for measuring what
/// another share would read.
pub fn shared(cards: &[&[f32]], share: f64) -> f64 {
    let mut bits = 0.0;
    read(cards, share, |b| bits += b);
    bits
}

/// The bits the mix of `cards` spends on each byte of a text, in turn.
pub fn each(cards: &[&[f32]]) -> Vec<f32> {
    let mut out = Vec::new();
    read(cards, SHARE, |b| out.push(b as f32));
    out
}

/// Reads a text with the mix of `cards`: `spent` of the bits each byte cost, in turn.
fn read(cards: &[&[f32]], share: f64, mut spent: impl FnMut(f64)) {
    let n = cards.len();
    if n == 0 {
        return;
    }
    let mut each: Vec<_> = cards.iter().map(|c| c.iter()).collect();
    let mut w = vec![1.0 / n as f64; n];
    let mut p = vec![0.0; n];
    loop {
        // Each card's chance for the next byte: the text ends where the shortest card's do.
        for (p, c) in p.iter_mut().zip(&mut each) {
            let Some(&c) = c.next() else { return };
            *p = f64::from(c);
        }
        let mix: f64 = w.iter().zip(&p).map(|(w, p)| w * p).sum::<f64>().max(1e-300);
        spent(-weave::fx::log2(mix));
        for (w, p) in w.iter_mut().zip(&p) {
            *w = (1.0 - share) * *w * p / mix + share / n as f64;
        }
    }
}
