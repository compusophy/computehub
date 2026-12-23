//! Constrained decoding: a writer draws only tokens that keep its program possible. Three rules,
//! each measured ([`Rule`]):
//!
//! - free: any token (the first one healing the prompt, as always);
//! - lexer: the program stays lexically valid by applang's lexer, followed a byte at a time
//!   ([`Lex`], which `applang-syntax` holds now: the loom's window writes by it too; strings closed on their line with only
//!   `\"`, `\\` and `\n` escapes, no character the language lacks, no letter run into a number,
//!   `.`, `&` and `|` only doubled) and its brackets matched; it ends only where the lexer ends
//!   clean, every bracket closed;
//! - parser: the lexer's rule, and applang's own parser finds no error before the end of what
//!   is written so far (the last token, while it may still grow, judged by what it can become);
//!   it ends only where the program parses. A token the parser refuses is drawn again without
//!   it; after [`TRIES`] refusals every token is judged, and the draw is among those it allows.
//!
//! Neither rule looks at names or types (the checker's work) or runs anything. Where a rule
//! lets no token through, the writer stops: a dead end, counted (`measure::write`).

pub use applang_syntax::prefix::{Lex, WORDS, parses};
use tiny::{EOS, Tokenizer};

/// How a writer's tokens are constrained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Free,
    Lexer,
    Parser,
}

impl Rule {
    pub const ALL: [Rule; 3] = [Rule::Free, Rule::Lexer, Rule::Parser];

    /// What the results call it, after a writer's name.
    pub fn suffix(self) -> &'static str {
        match self {
            Rule::Free => "",
            Rule::Lexer => ", lexer-constrained",
            Rule::Parser => ", parser-constrained",
        }
    }
}

/// Tokens the parser rule refuses one at a time, as drawn, before it judges every token.
pub const TRIES: usize = 32;

/// A program being written under a [`Rule`]: its text and lexer, and the tokens' bytes.
#[derive(Debug, Clone)]
pub struct Guide<'t> {
    pub rule: Rule,
    tok: &'t Tokenizer,
    text: Vec<u8>,
    lex: Lex,
    /// Whether the lexer has failed: from then on (the free rule only) nothing is checked.
    broken: bool,
    scratch: Vec<u8>,
}

impl<'t> Guide<'t> {
    /// A program that begins with `text` (a prompt), written under `rule`.
    pub fn new(tok: &'t Tokenizer, rule: Rule, text: &str) -> Guide<'t> {
        let mut lex = Lex::default();
        let broken = !lex.feed(text.as_bytes());
        let text = text.as_bytes().to_vec();
        Guide { rule, tok, text, lex, broken, scratch: Vec::new() }
    }

    /// Which tokens the lexer's rule lets come next (all, under the free rule): a token whose
    /// bytes keep it valid, the end token where it may end.
    pub fn mask(&mut self) -> Vec<bool> {
        let n = self.tok.vocab() as u32;
        if self.rule == Rule::Free || self.broken {
            return vec![true; n as usize];
        }
        (0..n)
            .map(|t| match t {
                EOS => self.lex.can_end(),
                _ => self.lex.allows(self.tok.piece(t), &mut self.scratch),
            })
            .collect()
    }

    /// Whether the parser's rule lets `t` come next (any token, under the other rules); `t`
    /// is one [`Guide::mask`] lets through.
    pub fn parses(&self, t: u32) -> bool {
        if self.rule != Rule::Parser || self.broken {
            return true;
        }
        let mut lex = self.lex.clone();
        let piece = self.tok.piece(t);
        let mut bytes = self.text.clone();
        bytes.extend_from_slice(piece);
        let text = match String::from_utf8(bytes) {
            Ok(text) => text,
            // A character cut between tokens: only inside a string or comment (the lexer
            // allows no other), so nothing the parser reads changed; but no program ends so,
            // nor holds bytes that are no character.
            Err(e) => return t != EOS && e.utf8_error().error_len().is_none(),
        };
        lex.feed(piece);
        parses(&text, &lex, t == EOS)
    }

    /// Writes `t`.
    pub fn push(&mut self, t: u32) {
        let piece = self.tok.piece(t);
        self.text.extend_from_slice(piece);
        if !self.broken && !self.lex.feed(piece) {
            self.broken = true;
        }
    }
}
