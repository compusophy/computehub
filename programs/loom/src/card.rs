//! A card: a small network that gives each next byte a chance, who made it, how long it was
//! trained, and the card it grew from. Its name is the hash of its bytes, so the same card is
//! the same everywhere and a card cannot be passed off as another.

use tiny::{Acts, Model, Tokenizer};

use crate::VOCAB;

/// The most bytes of a maker's name.
pub const NAME: usize = 40;
const MAGIC: &[u8; 4] = b"LOM1";

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// The name of the card this one was trained from (0: from nothing).
    pub parent: u64,
    pub maker: String,
    /// Training steps since nothing, down the whole line.
    pub steps: u64,
    pub model: Model,
}

impl Card {
    /// The card as it travels: `LOM1`, its parent, its steps, its maker's name after its length,
    /// then the model as tiny's weights file, which ends in its own hash.
    pub fn bytes(&self) -> Vec<u8> {
        let maker: String = self.maker.chars().take(NAME).collect();
        let maker = &maker.as_bytes()[..maker.len().min(255)];
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&self.parent.to_le_bytes());
        out.extend_from_slice(&self.steps.to_le_bytes());
        out.push(maker.len() as u8);
        out.extend_from_slice(maker);
        out.extend(tiny::save(&self.model, &Tokenizer::bytes(), "").unwrap_or_default());
        out
    }

    /// The card `bytes` are, if they are one: whole, a model that reads bytes, of at most `most`
    /// parameters (read from its header, before anything of that size is made).
    pub fn read(bytes: &[u8], most: usize) -> Option<Card> {
        let rest = bytes.strip_prefix(MAGIC)?;
        let (parent, rest) = rest.split_first_chunk::<8>()?;
        let (steps, rest) = rest.split_first_chunk::<8>()?;
        let (&len, rest) = rest.split_first()?;
        let (maker, file) = rest.split_at_checked(usize::from(len))?;
        // A maker's name is shown and kept in lines: no control characters.
        let maker: String =
            std::str::from_utf8(maker).ok()?.chars().filter(|c| !c.is_control()).collect();
        // tiny's file: its magic and version, then vocab, ctx, dim, layers and heads.
        let n = |i: usize| {
            let b = file.get(8 + 4 * i..12 + 4 * i)?;
            Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
        };
        let cfg =
            tiny::Config { vocab: n(0)?, ctx: n(1)?, dim: n(2)?, layers: n(3)?, heads: n(4)? };
        if cfg.vocab != VOCAB || cfg.check().is_err() || cfg.params() > most {
            return None;
        }
        let (model, _, _) = tiny::load(file).ok()?;
        let (parent, steps) = (u64::from_le_bytes(*parent), u64::from_le_bytes(*steps));
        Some(Card { parent, maker, steps, model })
    }

    /// The card's name: the first 8 bytes of the SHA-256 of [`Card::bytes`], never 0.
    pub fn name(&self) -> u64 {
        let h = sha::sha256(&self.bytes());
        u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]).max(1)
    }

    /// The chance the card gives each token of each window after its first, in turn.
    pub fn chances(&self, windows: &[Vec<u32>]) -> Vec<f32> {
        chances(&self.model, windows)
    }
}

/// The chance `model` gives each token of each window after its first, in turn. A chance that is
/// no number, or none, counts as next to none: a broken card only loses by it.
pub fn chances(model: &Model, windows: &[Vec<u32>]) -> Vec<f32> {
    let (v, ctx) = (model.cfg.vocab, model.cfg.ctx);
    let mut acts = Acts::new(&model.cfg);
    let mut out = Vec::new();
    for w in windows {
        // A window longer than the card's context is read a context at a time.
        let mut at = 0;
        while at + 1 < w.len() {
            let end = (at + ctx).min(w.len() - 1);
            model.forward(&mut acts, &w[at..end], None);
            let probs = acts.probs();
            for (i, &next) in w[at + 1..=end].iter().enumerate() {
                let p = probs.get(i * v + next as usize).copied().unwrap_or(0.0);
                out.push(if p.is_finite() && p > 0.0 { p } else { LEAST });
            }
            at = end;
        }
    }
    out
}

/// The least chance a card is taken to give.
pub const LEAST: f32 = 1e-9;
