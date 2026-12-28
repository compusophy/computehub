//! Two devices write a text: a strong model, and a weak one that could never run it.
//!
//! The model writes, a run of tokens at a time, and says of each what else it might have written.
//! The weak device does what takes no strength and the model cannot:
//!
//! - it finds, among the texts it holds, the pages nearest what is begun ([`crate::pages`]), and
//!   they are set before the model ([`prompt`]): what the model has never seen;
//! - it goes along each run ([`Two::along`]) and holds a program to the language: a token after
//!   which the parser finds an error is not written, but the likeliest one it allows;
//! - where a program goes round, the same lines three times running, it ends it after the first:
//!   a small model may never stop by itself, and none of the 1,698 right programs this project
//!   holds does that; nor is blank space gone on with for ever (`BLANK`);
//! - once the program is whole it compiles it, and where a name or a type is wrong it goes back to
//!   that token and takes what else the model might have written there, [`BACKS`] times at most.
//!
//! So little crosses: a prompt, the runs, and where one is cut ([`Next::Cut`]). What it came to
//! is in `docs/loom.md`.

use applang_syntax::prefix::{Lex, parses};

use crate::mend::{Ask, whole as whole_piece};

/// The number of this way of saying a run of tokens: another one's are not to be read.
pub const FORM: u8 = 1;
/// The same, in shorter runs: what is to be written is short.
pub const SHORT: u8 = 2;
/// The tokens of a run, of a short one, those a model lists at each of them, and the most of a
/// text.
pub const RUN: usize = 48;
pub const FEW: usize = 16;
pub const LISTED: usize = 24;
pub const MOST: usize = 480;
/// The times a text is gone back on.
pub const BACKS: u32 = 8;
/// The runs a text is written in at most: a run cut for the language costs one, however little
/// of it stands.
pub const RUNS: u32 = 64;
/// The most lines that said over and over are a program that goes round.
const ROUND: usize = 12;
/// The most tokens in a row that are only blank space, in a program: of the right ones this
/// project holds one has 3 and none has more. More is a model that has no more to say, or wants to
/// say what the language does not allow.
const BLANK: usize = 4;
/// The most tokens of a statement written by itself.
pub const PIECE: usize = 192;
/// The most bytes of pages set before a model, and of what a text begins with.
pub const PAGES: usize = 4096;
pub const BEGUN: usize = 1800;
/// The most bytes of a program, as it was begun and as far as it is written, that a model goes on
/// from to mend it.
pub const LONG: usize = BEGUN + 4096;
/// The most bytes a run is said in: it crosses in one message, which holds 64 KB.
const SAID: usize = 60_000;
/// The fence a program is set in: a model of any make knows it, and no program holds its mark.
const FENCE: &str = "```";

/// A token a model might write: its id there, and its bytes (none: one that ends a text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub id: u32,
    pub bytes: Vec<u8>,
}

/// What a model might write at one place, the likeliest first.
pub type Likely = Vec<Token>;

/// What the model is to do next: go on; keep the first `kept` tokens of what it wrote, write
/// `id`, and go on; or no more: the text is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    On,
    Cut { kept: usize, id: u32 },
    Done,
}

/// A run of tokens as it crosses from the device that runs the model: their number, and for each
/// how many might have been written there and those (an id, a length and its bytes each), what
/// was written first. One too long to be said is left out; if that is what was written, the run
/// ends before it, and where it would be longer than a message.
pub fn pack(run: &[Likely]) -> Vec<u8> {
    let short = |t: &&Token| t.bytes.len() <= usize::from(u8::MAX);
    let said = run.iter().take(RUN).take_while(|l| l.first().is_some_and(|t| short(&t)));
    let (mut out, mut n) = (vec![0], 0);
    for likely in said {
        let some: Vec<&Token> = likely.iter().filter(short).take(LISTED).collect();
        if out.len() + some.iter().map(|t| 5 + t.bytes.len()).sum::<usize>() >= SAID {
            break;
        }
        out.push(some.len() as u8);
        for t in some {
            out.extend(t.id.to_le_bytes());
            out.push(t.bytes.len() as u8);
            out.extend(&t.bytes);
        }
        n += 1;
    }
    out[0] = n;
    out
}

/// The run `said` holds: whole, or none.
pub fn unpack(said: &[u8]) -> Option<Vec<Likely>> {
    let mut rest = said;
    let mut take = |n: usize| {
        let (some, left) = rest.split_at_checked(n)?;
        rest = left;
        Some(some)
    };
    let n = usize::from(take(1)?[0]);
    let mut run = Vec::with_capacity(n.min(RUN));
    for _ in 0..n {
        let k = take(1)?[0];
        let mut one = |_| {
            let id = u32::from_le_bytes(take(4)?.try_into().ok()?);
            let len = usize::from(take(1)?[0]);
            Some(Token { id, bytes: take(len)?.to_vec() })
        };
        run.push((0..k).map(&mut one).collect::<Option<Likely>>().filter(|l| !l.is_empty())?);
    }
    (n <= RUN && rest.is_empty()).then_some(run)
}

/// Whether `begin` is how a program of applang's can begin.
pub fn program(begin: &[u8]) -> bool {
    let mut lex = Lex::default();
    lex.feed(begin) && whole(begin, &lex, false)
}

/// The first `most` bytes of how a text begins, or a little less: never a part of a letter.
pub fn first(begin: &str, most: usize) -> &str {
    let fits = |at: &usize| *at <= most && begin.is_char_boundary(*at);
    begin.get(..(0..=begin.len()).rev().find(fits).unwrap_or(0)).unwrap_or("")
}

fn whole(text: &[u8], lex: &Lex, end: bool) -> bool {
    std::str::from_utf8(text).is_ok_and(|t| parses(t, lex, end))
}

/// What is set before a model for it to go on from `begin`: the `pages`, the nearest last, and the
/// beginning, each in a fence of its own where it is a program.
pub fn prompt(pages: &[&str], begin: &str) -> String {
    let fenced = program(begin.as_bytes());
    let mut out = String::new();
    for page in pages {
        let page = page.trim_end();
        match fenced {
            true => out.extend([FENCE, "\n", page, "\n", FENCE, "\n\n"]),
            false => out.extend([page, "\n\n"]),
        }
    }
    if fenced {
        out.extend([FENCE, "\n"]);
    }
    out.push_str(begin);
    out
}

/// A token of the text: where it begins, what else might have been written there, and how much
/// of the text before it last parsed whole at a line's end.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Place {
    at: usize,
    left: Likely,
    whole: usize,
}

/// What came of writing at a place: a token, the text's end, or that no token left is allowed.
enum Took {
    Token(u32),
    End,
    Nothing,
}

/// A text being written by two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Two {
    text: Vec<u8>,
    begun: usize,
    /// Whether it began as a program can, and so is one, in a fence; whether it is held to the
    /// language as it is written; and whether it is compiled once whole, and gone back on.
    program: bool,
    held: bool,
    checked: bool,
    /// The most tokens it may have.
    most: usize,
    /// Where the one statement to be written begins, if only that is; and which of the ways to
    /// begin is to be taken, 0 the likeliest.
    piece: Option<usize>,
    way: usize,
    mends: bool,
    /// The language's reading of it: none once it is past that.
    lex: Option<Lex>,
    /// The tokens written.
    tokens: Vec<Place>,
    /// How much of it last parsed whole at a line's end.
    whole: usize,
    /// The first whole program it came to, which did not compile: better than a part of one.
    spare: Option<Vec<u8>>,
    /// The runs the model wrote and their tokens, those not kept too (a letter of several is
    /// counted once: its server says it so); the times a run was cut
    /// for the language, and the times the text was gone back on.
    runs: u32,
    pub wrote: usize,
    pub cuts: u32,
    pub backs: u32,
}

impl Two {
    /// A text that begins with `begin`: where that is a program's beginning, `held` to the
    /// language or not, and `checked` once whole or not.
    pub fn new(begin: &str, held: bool, checked: bool) -> Two {
        let mut lex = Lex::default();
        lex.feed(begin.as_bytes());
        let program = program(begin.as_bytes());
        Two {
            text: begin.as_bytes().to_vec(),
            begun: begin.len(),
            program,
            held: held && program,
            checked: checked && program,
            most: MOST,
            piece: None,
            way: 0,
            mends: false,
            lex: program.then_some(lex),
            tokens: Vec::new(),
            whole: 0,
            spare: None,
            runs: 0,
            wrote: 0,
            cuts: 0,
            backs: 0,
        }
    }

    /// What is asked for to mend a program ([`crate::mend`]).
    pub fn mending(ask: &Ask) -> Two {
        let most = if ask.from.is_some() { PIECE } else { MOST };
        let (piece, way) = (ask.from, ask.way);
        Two { most, piece, way, mends: true, ..Two::new(&ask.begin, true, false) }
    }

    /// What was written after how it began.
    pub fn written(&self) -> &str {
        self.text.get(self.begun..).and_then(|t| std::str::from_utf8(t).ok()).unwrap_or("")
    }

    /// The text so far, its beginning first: once done, what was written.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.text).into_owned()
    }

    /// The tokens the text has so far.
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// Whether a token ends the text: one that ends any text, or the fence's mark, or one more of
    /// too much blank space.
    fn ends(&self, bytes: &[u8]) -> bool {
        let mark = bytes.is_empty() || self.program && bytes.contains(&b'`');
        let blank = |b: &[u8]| b.trim_ascii().is_empty();
        // (The last place is the one this token would be written at.)
        let since = self.tokens.iter().rev().nth(BLANK).map(|t| &self.text[t.at..]);
        mark || self.held && blank(bytes) && since.is_some_and(blank)
    }

    /// Whether the text parses as a whole program as it stands.
    fn parsed(&self) -> bool {
        self.lex.as_ref().is_some_and(|l| l.can_end() && whole(&self.text, l, true))
    }

    fn allows(&self, bytes: &[u8]) -> bool {
        if !self.held {
            return true;
        }
        if self.ends(bytes) {
            return self.parsed();
        }
        let Some(mut lex) = self.lex.clone() else { return false };
        let after = [&self.text[..], bytes].concat();
        // (A token inside a letter leaves no text to parse, and is not taken.)
        lex.feed(bytes) && whole(&after, &lex, false)
    }

    /// Goes along what the model wrote after the last word it was given ([`Next`]): at each token
    /// what it might have written, what it did write first.
    pub fn along(&mut self, run: Vec<Likely>) -> Next {
        if run.is_empty() {
            return self.end(false);
        }
        (self.runs, self.wrote) = (self.runs + 1, self.wrote + run.len());
        for likely in run {
            let wrote = likely.first().map(|t| t.id);
            let (at, left, whole) = (self.text.len(), likely, self.whole);
            self.tokens.push(Place { at, left, whole });
            match self.take() {
                Took::Token(id) if Some(id) == wrote => {}
                Took::Token(id) => {
                    self.cuts += 1;
                    if self.said() {
                        return Next::Done;
                    }
                    if self.round() {
                        return self.end(true);
                    }
                    if self.runs >= RUNS || self.tokens.len() >= self.most {
                        return self.end(false);
                    }
                    return Next::Cut { kept: self.tokens.len() - 1, id };
                }
                Took::End => return self.end(true),
                Took::Nothing => return self.stuck(),
            }
            if self.said() {
                return Next::Done;
            }
            if self.round() {
                return self.end(true);
            }
            if self.tokens.len() >= self.most {
                return self.end(false);
            }
        }
        if self.runs >= RUNS {
            return self.end(false);
        }
        Next::On
    }

    /// Whether only a statement is to be written and it is whole: what is past it is let go.
    fn said(&mut self) -> bool {
        let text = |from: usize| std::str::from_utf8(self.text.get(from..)?).ok();
        let whole = self.piece.and_then(|from| Some(from + whole_piece(text(from)?)?));
        if let Some(end) = whole {
            self.text.truncate(end.max(self.begun));
        }
        whole.is_some()
    }

    /// Whether a program that is whole here has just said the same lines for the third time
    /// running, but for their blank space: it ends after the first of them.
    fn round(&mut self) -> bool {
        if !self.held || self.whole <= self.begun || self.whole != self.text.len() {
            return false;
        }
        let (mut lines, mut ends, mut at) = (Vec::new(), Vec::new(), self.begun);
        for line in self.written().split_inclusive('\n') {
            at += line.len();
            let words: String = line.split_ascii_whitespace().collect();
            if !words.is_empty() {
                lines.push(words);
                ends.push(at);
            }
        }
        let over = (1..=ROUND.min(lines.len() / 3)).find(|n| {
            let (first, last) = lines[lines.len() - 3 * n..].split_at(2 * n);
            first[..*n] == *last && first[*n..] == *last
        });
        let Some(n) = over else { return false };
        // (Three braces that close are the same lines too, and what ends at the first is not whole.)
        let text = &self.text[..ends[lines.len() - 2 * n - 1]];
        let mut lex = Lex::default();
        if !(lex.feed(text) && lex.can_end() && whole(text, &lex, true)) {
            return false;
        }
        self.whole = text.len();
        self.text.truncate(self.whole);
        self.tokens.retain(|t| t.at < self.text.len());
        self.lex = Some(lex);
        true
    }

    /// Which of what might be written at the last place is: the likeliest that is allowed; or at
    /// the first, where another way to begin is asked for, that one, blanks and the beginnings
    /// of the same word not counted. What mends a program begins with no end and no comment.
    fn likeliest(&self, left: &Likely) -> Option<usize> {
        let first = self.mends && self.tokens.len() == 1;
        let way = if first { self.way } else { 0 };
        let mut had: Vec<&[u8]> = Vec::new();
        for (at, t) in left.iter().enumerate().filter(|(_, t)| self.allows(&t.bytes)) {
            let word = t.bytes.trim_ascii();
            if first && (self.ends(&t.bytes) || word.starts_with(b"/")) {
                continue;
            }
            let same = |h: &&[u8]| h.starts_with(word) || word.starts_with(h);
            if way > 0 && (word.is_empty() || had.iter().any(same)) {
                continue;
            }
            if had.len() == way {
                return Some(at);
            }
            had.push(word);
        }
        None
    }

    /// Writes the likeliest token that is allowed at the last place, of what is left there.
    fn take(&mut self) -> Took {
        let Some(place) = self.tokens.last() else { return Took::Nothing };
        let Some(at) = self.likeliest(&place.left) else { return Took::Nothing };
        let last = self.tokens.len() - 1;
        let token = self.tokens[last].left.drain(..=at).next_back();
        let Some(Token { id, bytes }) = token else { return Took::Nothing };
        if self.ends(&bytes) {
            self.tokens.pop();
            return Took::End;
        }
        self.text.extend(&bytes);
        let read = self.lex.as_mut().is_some_and(|l| l.feed(&bytes));
        if !read {
            self.lex = None;
        } else if bytes.contains(&b'\n') && self.parsed() {
            self.whole = self.text.len();
        }
        Took::Token(id)
    }

    /// The text ended (`by` a token that says so, or it is as long as it may be): done, unless it
    /// is a program that is to compile and does not.
    fn end(&mut self, by: bool) -> Next {
        if !self.program {
            return Next::Done;
        }
        if !self.parsed() {
            // (One the model alone ended is as it was ended.)
            return if by { Next::Done } else { self.settle() };
        }
        let compiled = applang_syntax::compile(&self.text());
        let Err(wrong) = compiled else { return Next::Done };
        if self.spare.is_none() {
            self.spare = Some(self.text.clone());
        }
        // The token to write otherwise is the one that is wrong.
        let wrong = wrong.span.filter(|_| self.checked).map(|s| s.start);
        let place = wrong.and_then(|at| self.tokens.iter().rposition(|t| t.at <= at));
        self.again(place)
    }

    /// No token the model listed is allowed at the last place: the one before is written
    /// otherwise.
    fn stuck(&mut self) -> Next {
        self.again(self.tokens.len().checked_sub(2))
    }

    /// Goes back to token `place`, or to the last before it where something else might have been
    /// written, and writes that; or settles for what there is.
    fn again(&mut self, mut place: Option<usize>) -> Next {
        let (text, whole) = (self.text.clone(), self.whole);
        while let Some(at) = place.filter(|_| self.backs < BACKS && self.runs < RUNS) {
            self.text.truncate(self.tokens[at].at);
            self.whole = self.tokens[at].whole;
            self.tokens.truncate(at + 1);
            let mut lex = Lex::default();
            self.lex = lex.feed(&self.text).then_some(lex);
            match self.take() {
                Took::Token(id) => {
                    self.backs += 1;
                    return Next::Cut { kept: at, id };
                }
                Took::End => {
                    self.backs += 1;
                    return self.end(true);
                }
                Took::Nothing => place = at.checked_sub(1),
            }
        }
        (self.text, self.whole) = (text, whole);
        self.settle()
    }

    /// Nothing more is to be tried: a whole program that does not compile is better than a part
    /// of one that parses, and that than one that breaks off.
    fn settle(&mut self) -> Next {
        if let Some(spare) = self.spare.take() {
            self.text = spare;
        } else if self.whole > self.begun {
            self.text.truncate(self.whole);
        }
        Next::Done
    }
}

#[cfg(test)]
mod tests;
