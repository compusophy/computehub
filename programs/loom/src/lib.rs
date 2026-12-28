//! The loom: a model no one owns, made by whatever devices join.
//!
//! Knowledge is kept apart from any one machine. A [`card::Card`] gives each next byte a chance:
//! a small network, or a way of looking at a text, which each device fills with what its own
//! text knows: a [`method`], a few words for one, or a look ([`look`]), a small program that
//! anyone can write and any device can run as it comes. A card names the card it grew from, so cards
//! form a tree anyone can inherit from. A device also counts the text it holds ([`node::Node`]'s own counts), which
//! costs it almost nothing. A node's [`mix`] weighs every card it holds by what that card has
//! predicted so far: cards of any size, shape and maker mix, because only their chances meet,
//! never their weights (pooling weights made the stronger device worse, twice: see
//! `docs/loom.md`). A node keeps cards by that plain mix, and reads and writes by a weave of
//! them and of its recall ([`weave`], [`recall`]): their chances multiplied, each raised to a
//! weight it learns as it reads, its figure the bits that weave spends on the text it judges by
//! ([`Node::reading`]). Its recall is all the text it learns from (never what a stranger gave),
//! indexed so that what followed any run of bytes, of any length, is counted: what only this
//! device holds, which no model was trained on, is what a weak device adds beside a strong one.
//!
//! Nobody is in charge and nothing is agreed on. Each node judges for itself, on text no honest
//! card was trained on ([`tape`]): it keeps a card only if its own mix then reads that text in
//! fewer bits, credits the card's maker with the bits saved, and tells its neighbors what it
//! kept. A node works by training a card further and offering the child to itself by that same
//! rule. So a card that knows what the others do not is kept and spreads, one that repeats them
//! is not, and what each node holds only gets better: the one rule, between a node and its own
//! work as between nodes. It goes on when the device that began it leaves.
//!
//! What a text says only travels with the text, so there is a public tape: texts people gave
//! to everyone on purpose ([`gift`]). A node keeps one only if it can read it about as well
//! as its own text, learns from it, and never judges by it.
//!
//! All of that is plain Rust that asks nothing of an operating system: no clock, no file, no
//! chance but a seed (and where a table of counts places a sight, drawn so that no look can
//! choose it, which changes nothing a node says). In the browser the pool program runs a node on a core ([`member`]) and
//! carries its cards between tabs, and [`view`] is its window.

#![forbid(unsafe_code)]

pub mod beside;
pub mod card;
pub mod counts;
pub mod gift;
pub mod member;
pub mod mend;
pub mod method;
pub mod mix;
pub mod node;
pub mod pages;
pub mod pair;
pub mod tape;
#[cfg(test)]
mod tests;
pub mod two;
pub mod view;
pub mod way;
pub mod write;

pub use beside::Beside;
pub use card::Card;
pub use gift::Gift;
pub use node::{Limits, Node, Reading};
pub use tape::Tape;
pub use write::Writer;

/// The tokens a card reads: the 256 bytes and the end of a text.
pub const VOCAB: usize = 257;
