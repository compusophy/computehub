//! A card: something that gives each next byte a chance, who made it, and the card it grew
//! from. It is a small network ([`Body::Net`], trained, heavy to send, the same on every
//! device) or a way of looking, which each device fills with what its own text knows: a method
//! ([`Body::Method`], a few words) or a look ([`Body::Look`], a small program). A look may
//! come with what its maker's text said after its sights ([`Body::Lent`]): counts add, so the
//! device that takes it knows, for that look, what both texts know, and neither text moved. Its name is the hash of its bytes, so the same card is
//! the same everywhere and a card cannot be passed off as another.

use look::Look;
use tiny::{Acts, Model, Tokenizer};

use crate::VOCAB;
use crate::counts::Counts;
use crate::method::Method;

/// The most bytes of a maker's name.
pub const NAME: usize = 40;
const MAGIC: &[u8; 4] = b"LOM1";
const METHOD: &[u8; 4] = b"MTH1";
const LOOK: &[u8; 4] = b"LOK1";
const LENT: &[u8; 4] = b"LNT1";
/// The most bytes of counts a card may lend.
pub const LEND: usize = 256 << 10;

/// What a card is.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Net(Model),
    Method(Method),
    Look(Look),
    /// A look, and its maker's counts of its own text after that look's sights.
    Lent(Look, Table),
}

/// Counts as a card carries them: their bytes, and the counts those are.
#[derive(Clone, Debug)]
pub struct Table {
    bytes: Vec<u8>,
    pub counts: Counts,
}

impl PartialEq for Table {
    fn eq(&self, other: &Table) -> bool {
        self.bytes == other.bytes
    }
}

impl Table {
    /// `counts` as a card lends them: the sights seen most often, in `most` bytes at most.
    pub fn of(counts: &Counts, most: usize) -> Option<Table> {
        Table::read(&counts.bytes(most.min(LEND)))
    }

    fn read(bytes: &[u8]) -> Option<Table> {
        let counts = Counts::read(bytes).filter(|_| bytes.len() <= LEND)?;
        Some(Table { bytes: bytes.to_vec(), counts })
    }

    /// The bytes of the counts lent.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// The name of the card this one grew from (0: from nothing).
    pub parent: u64,
    pub maker: String,
    /// A network's training steps since nothing, down the whole line; a method has none.
    pub steps: u64,
    pub body: Body,
}

impl Card {
    /// The card as it travels: `LOM1`, its parent, its steps, its maker's name after its length,
    /// then a network as tiny's weights file, which ends in its own hash, or `MTH1` and a
    /// method's text, or `LOK1` and a look's.
    pub fn bytes(&self) -> Vec<u8> {
        let maker: String = self.maker.chars().take(NAME).collect();
        let maker = &maker.as_bytes()[..maker.len().min(255)];
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&self.parent.to_le_bytes());
        out.extend_from_slice(&self.steps.to_le_bytes());
        out.push(maker.len() as u8);
        out.extend_from_slice(maker);
        match &self.body {
            Body::Net(model) => {
                out.extend(tiny::save(model, &Tokenizer::bytes(), "").unwrap_or_default());
            }
            Body::Method(m) => {
                out.extend_from_slice(METHOD);
                out.extend_from_slice(m.text().as_bytes());
            }
            Body::Look(l) => {
                out.extend_from_slice(LOOK);
                out.extend_from_slice(l.text().as_bytes());
            }
            // The look's text after its length, then the counts.
            Body::Lent(l, table) => {
                let text = l.text();
                out.extend_from_slice(LENT);
                out.extend_from_slice(&(text.len() as u16).to_le_bytes());
                out.extend_from_slice(text.as_bytes());
                out.extend_from_slice(&table.bytes);
            }
        }
        out
    }

    /// The card `bytes` are, if they are one: whole; a network that reads bytes, of at most
    /// `most` parameters (read from its header, before anything of that size is made), or a
    /// method or a look as it writes itself (a look with nothing in it that nothing sees).
    pub fn read(bytes: &[u8], most: usize) -> Option<Card> {
        let rest = bytes.strip_prefix(MAGIC)?;
        let (parent, rest) = rest.split_first_chunk::<8>()?;
        let (steps, rest) = rest.split_first_chunk::<8>()?;
        let (&len, rest) = rest.split_first()?;
        let (maker, file) = rest.split_at_checked(usize::from(len))?;
        // A maker's name is shown and kept in lines: no control characters.
        let maker: String =
            std::str::from_utf8(maker).ok()?.chars().filter(|c| !c.is_control()).collect();
        let (parent, steps) = (u64::from_le_bytes(*parent), u64::from_le_bytes(*steps));
        if let Some(text) = file.strip_prefix(METHOD) {
            let m = Method::parse(std::str::from_utf8(text).ok()?)?;
            // Only as it writes itself: one method, one name.
            let whole = m.text().as_bytes() == text;
            return whole.then_some(Card { parent, maker, steps, body: Body::Method(m) });
        }
        let look = |text: &[u8]| {
            let l = Look::parse(std::str::from_utf8(text).ok()?).ok()?;
            (l.text().as_bytes() == text && l.tidy() == l).then_some(l)
        };
        if let Some(text) = file.strip_prefix(LOOK) {
            return Some(Card { parent, maker, steps, body: Body::Look(look(text)?) });
        }
        // Counts are lent for a look that reads all the text learned from, never `here`.
        if let Some(rest) = file.strip_prefix(LENT) {
            let (len, rest) = rest.split_first_chunk::<2>()?;
            let (text, table) = rest.split_at_checked(usize::from(u16::from_le_bytes(*len)))?;
            let (l, table) = (look(text).filter(|l| !l.here)?, Table::read(table)?);
            return Some(Card { parent, maker, steps, body: Body::Lent(l, table) });
        }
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
        Some(Card { parent, maker, steps, body: Body::Net(model) })
    }

    /// The card's name: the first 8 bytes of the SHA-256 of [`Card::bytes`], never 0.
    pub fn name(&self) -> u64 {
        let h = sha::sha256(&self.bytes());
        u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]).max(1)
    }

    /// A network's parameters; a method has none.
    pub fn params(&self) -> usize {
        match &self.body {
            Body::Net(model) => model.cfg.params(),
            Body::Method(_) | Body::Look(_) | Body::Lent(..) => 0,
        }
    }

    /// The card's method, if it is one.
    pub fn method(&self) -> Option<&Method> {
        match &self.body {
            Body::Method(m) => Some(m),
            Body::Net(_) | Body::Look(_) | Body::Lent(..) => None,
        }
    }

    /// The card's look, if it is one, with counts lent or without.
    pub fn look(&self) -> Option<&Look> {
        match &self.body {
            Body::Look(l) | Body::Lent(l, _) => Some(l),
            Body::Net(_) | Body::Method(_) => None,
        }
    }

    /// The counts the card lends, if it lends any.
    pub fn lent(&self) -> Option<&Table> {
        match &self.body {
            Body::Lent(_, table) => Some(table),
            _ => None,
        }
    }

    /// The way the card looks as a look, whichever way it is written: sights are a look's
    /// alone, so counts lent for a look fit every card that looks its way.
    pub fn way(&self) -> Option<Look> {
        match &self.body {
            Body::Net(_) => None,
            Body::Method(m) => m.look(),
            Body::Look(l) | Body::Lent(l, _) => Some(l.clone()),
        }
    }

    /// A method's or a look's text, after `lent ` if the card lends counts; a network has none.
    pub fn text(&self) -> Option<String> {
        match &self.body {
            Body::Net(_) => None,
            Body::Method(m) => Some(m.text()),
            Body::Look(l) => Some(l.text()),
            Body::Lent(l, _) => Some(["lent ", &l.text()].concat()),
        }
    }

    /// The card's network, if it is one.
    pub fn net(&self) -> Option<&Model> {
        match &self.body {
            Body::Net(model) => Some(model),
            Body::Method(_) | Body::Look(_) | Body::Lent(..) => None,
        }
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
