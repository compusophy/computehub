//! A text given to the public tape: someone chose to give it, for every device to learn from.
//! It says who gave it, and its name is the hash of its bytes, so the same gift is the same
//! everywhere and a text cannot be passed off as another's.
//!
//! A gift says who gave it, and no one can check that: it is a name, not a proof.
//!
//! Nobody takes a gift on trust ([`crate::Node::take`]): a node keeps one only if every
//! stretch of it reads about as its own text does, and only if the gifts it keeps would not
//! then tell it what it holds out. So text unlike a device's own, and noise, is refused there
//! and goes no further through it.

use crate::card::NAME;

/// The most bytes of a text given, and the fewest: a few words say too little to be read
/// for what they are, and a tape of snippets would be a tape of many names and little text.
pub const GIFT: usize = 8 << 10;
pub const LEAST: usize = 200;
const MAGIC: &[u8; 4] = b"GFT1";

/// A text and who gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gift {
    pub maker: String,
    pub text: Vec<u8>,
}

/// Whether `text` may be given: text and nothing else (no byte that is no character's, no
/// control character but a line's end and a tab), [`LEAST`] to [`GIFT`] bytes of it.
pub fn fits(text: &[u8]) -> bool {
    let plain = |c: char| !c.is_control() || c == '\n' || c == '\t';
    let text = std::str::from_utf8(text).ok().filter(|t| t.chars().all(plain));
    text.is_some_and(|t| !t.trim().is_empty() && (LEAST..=GIFT).contains(&t.len()))
}

impl Gift {
    /// `text` given by `maker` (its name cut to what a card's may be), if it may be given.
    pub fn new(maker: &str, text: &[u8]) -> Option<Gift> {
        let mut cut = maker.len().min(NAME);
        while !maker.is_char_boundary(cut) {
            cut -= 1;
        }
        fits(text).then(|| Gift { maker: maker[..cut].into(), text: text.to_vec() })
    }

    /// The gift as bytes: a mark, how long the giver's name is, the name, the text.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.push(self.maker.len() as u8);
        out.extend_from_slice(self.maker.as_bytes());
        out.extend_from_slice(&self.text);
        out
    }

    /// The gift `bytes` are, if they are one as [`Gift::bytes`] writes it and its text may be
    /// given.
    pub fn read(bytes: &[u8]) -> Option<Gift> {
        let rest = bytes.strip_prefix(MAGIC)?;
        let (&len, rest) = rest.split_first()?;
        let (maker, text) = rest.split_at_checked(usize::from(len).min(NAME + 1))?;
        let maker = std::str::from_utf8(maker).ok().filter(|m| m.len() <= NAME)?;
        let named = !maker.chars().any(char::is_control);
        (named && fits(text)).then(|| Gift { maker: maker.into(), text: text.to_vec() })
    }

    /// Its name: [`named`] of its bytes.
    pub fn name(&self) -> u64 {
        named(&self.bytes())
    }

    /// Whether any device could learn from it: whether a chunk of its text is one no device
    /// holds out ([`crate::tape::role`]). One in four chunks is held out by every device, to
    /// judge and to test by, and a text of one such chunk can be given to no one.
    pub fn teaches(text: &[u8]) -> bool {
        use crate::tape::{CHUNK, Use, name, role};
        text.chunks(CHUNK).any(|c| role(name(c)) == Use::Learn)
    }
}

/// The name of a gift's bytes, or of a text's, as the pool names what it carries: the first 8
/// bytes of their SHA-256, never 0.
pub fn named(bytes: &[u8]) -> u64 {
    let h = sha::sha256(bytes);
    u64::from_le_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]).max(1)
}
