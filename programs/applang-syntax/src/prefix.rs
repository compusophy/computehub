//! A program being written: whether what is written so far can still become one. [`Lex`]
//! follows applang's lexer a byte at a time (strings closed on their line with only `\"`,
//! `\\` and `\n` escapes, no character the language lacks, no letter run into a number, `.`,
//! `&` and `|` only doubled) and the brackets open; [`parses`] asks the parser whether it finds
//! an error before the end of what is whole, the last token, while it may still grow, judged by
//! what it can become. Neither looks at names or types (the checker's work) or runs anything.
//! A writer that draws only what both allow writes a text that parses as far as it goes: the
//! lab's measures use it, and the loom's window.

use crate::Span;

/// Where the lexer is within a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Between tokens, or just past one that cannot grow.
    Code,
    /// Past a `/`: an operator, or a comment's start.
    Slash,
    Line,
    /// In a block comment `depth` deep; `prev` is a `*` or `/` that may begin `*/` or `/*`.
    Block {
        depth: u32,
        prev: u8,
    },
    Str,
    /// Past a string's `\`.
    Esc,
    /// In a number: its value so far (applang's lexer takes up to 2^63).
    Num(u64),
    Ident,
    /// Past a `.`, `&` or `|`: only its double may follow.
    Half(u8),
    /// Past an operator that a second character may lengthen (`=`, `!`, `<`, `>`, `+`, `-`).
    Op(u8),
}

/// The lexer's state over a program written so far: its mode, the brackets open, and where the
/// last token began.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lex {
    mode: Mode,
    open: Vec<u8>,
    pos: usize,
    start: usize,
}

impl Default for Lex {
    fn default() -> Lex {
        Lex { mode: Mode::Code, open: Vec::new(), pos: 0, start: 0 }
    }
}

/// One byte `b` at `pos` read in `mode` with `open` brackets; false if it makes a lexer error
/// or closes a bracket not open.
fn step(mode: &mut Mode, open: &mut Vec<u8>, start: &mut usize, (b, pos): (u8, usize)) -> bool {
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    match *mode {
        Mode::Code => {}
        Mode::Slash => match b {
            b'/' => return set(mode, Mode::Line),
            b'*' => return set(mode, Mode::Block { depth: 1, prev: 0 }),
            _ => *mode = Mode::Code,
        },
        Mode::Line => return b != b'\n' || set(mode, Mode::Code),
        Mode::Block { depth, prev } => {
            *mode = match (prev, b) {
                (b'*', b'/') if depth == 1 => Mode::Code,
                (b'*', b'/') => Mode::Block { depth: depth - 1, prev: 0 },
                (b'/', b'*') => Mode::Block { depth: depth + 1, prev: 0 },
                (_, b'*' | b'/') => Mode::Block { depth, prev: b },
                _ => Mode::Block { depth, prev: 0 },
            };
            return true;
        }
        Mode::Str => {
            return match b {
                b'"' => set(mode, Mode::Code),
                b'\\' => set(mode, Mode::Esc),
                b'\n' => false,
                _ => true,
            };
        }
        Mode::Esc => return matches!(b, b'"' | b'\\' | b'n') && set(mode, Mode::Str),
        Mode::Num(v) => match b {
            b'0'..=b'9' => {
                let v = v.checked_mul(10).and_then(|v| v.checked_add(u64::from(b - b'0')));
                return v.is_some_and(|v| v <= 1 << 63) && set(mode, Mode::Num(v.unwrap_or(0)));
            }
            b'_' => return true,
            _ if ident(b) => return false,
            _ => *mode = Mode::Code,
        },
        Mode::Ident if ident(b) => return true,
        // `==`, `!=`, `<=`, `>=`, `+=`, `-=`, `->`: one token.
        Mode::Op(_) if b == b'=' => return set(mode, Mode::Code),
        Mode::Op(b'-') if b == b'>' => return set(mode, Mode::Code),
        Mode::Ident | Mode::Op(_) => *mode = Mode::Code,
        Mode::Half(h) => return b == h && set(mode, Mode::Code),
    }
    // A new token, or space.
    if !matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
        *start = pos;
    }
    *mode = match b {
        b' ' | b'\t' | b'\n' | b'\r' => Mode::Code,
        b'/' => Mode::Slash,
        b'"' => Mode::Str,
        b'0'..=b'9' => Mode::Num(u64::from(b - b'0')),
        b'a'..=b'z' | b'A'..=b'Z' | b'_' => Mode::Ident,
        b'.' | b'&' | b'|' => Mode::Half(b),
        b'=' | b'!' | b'<' | b'>' | b'+' | b'-' => Mode::Op(b),
        b'*' | b'%' | b';' | b',' | b':' | b'?' => Mode::Code,
        b'(' | b'[' | b'{' => {
            open.push(b);
            Mode::Code
        }
        b')' | b']' | b'}' => {
            let want = match b {
                b')' => b'(',
                b']' => b'[',
                _ => b'{',
            };
            if open.pop() != Some(want) {
                return false;
            }
            Mode::Code
        }
        _ => return false,
    };
    true
}

fn set(mode: &mut Mode, to: Mode) -> bool {
    *mode = to;
    true
}

impl Lex {
    /// Reads `bytes`; false if one makes a lexer error or closes a bracket not open (the state
    /// is then past use).
    pub fn feed(&mut self, bytes: &[u8]) -> bool {
        let (mode, open, start) = (&mut self.mode, &mut self.open, &mut self.start);
        bytes.iter().all(|&b| {
            self.pos += 1;
            step(mode, open, start, (b, self.pos - 1))
        })
    }

    /// Whether `bytes` may follow, the state unchanged (`scratch` is reused for the brackets).
    pub fn allows(&self, bytes: &[u8], scratch: &mut Vec<u8>) -> bool {
        let (mut mode, mut start) = (self.mode, self.start);
        scratch.clear();
        scratch.extend_from_slice(&self.open);
        let at = self.pos;
        bytes.iter().enumerate().all(|(i, &b)| step(&mut mode, scratch, &mut start, (b, at + i)))
    }

    /// Whether the program may end here: the lexer ends clean and every bracket is closed.
    pub fn can_end(&self) -> bool {
        self.open.is_empty()
            && matches!(
                self.mode,
                Mode::Code | Mode::Line | Mode::Num(_) | Mode::Ident | Mode::Op(_) | Mode::Slash
            )
    }
}

/// The words a name may still grow into that the parser reads apart from names.
pub const WORDS: [&str; 25] = [
    "state", "label", "button", "input", "row", "col", "let", "if", "else", "repeat", "true",
    "false", "fn", "for", "in", "return", "saved", "every", "on", "key", "grid", "canvas", "int",
    "bool", "string",
];

/// Whether `text`, lexed to `lex`, may still become a program by applang's parser: no lexer or
/// parser error before the end of what is whole. A last token that may grow is judged by what
/// it can become: a string as any string, a name as a name and as each of [`WORDS`] it begins,
/// a number as a number, an operator as each it can still be, a comment not yet. With `end`,
/// the text must parse whole.
pub fn parses(text: &str, lex: &Lex, end: bool) -> bool {
    let start = lex.start.min(text.len());
    let (before, last) = (text.get(..start).unwrap_or(text), text.get(start..).unwrap_or(""));
    let whole = |more: &str| ([text, more, " "].concat(), text.len() + more.len());
    let probes = match (end, lex.mode) {
        (true, _) | (_, Mode::Code | Mode::Line) => vec![(text.to_string(), text.len())],
        (_, Mode::Str | Mode::Esc) => vec![([before, "\"\""].concat(), start + 2)],
        (_, Mode::Ident) => {
            let words = WORDS.iter().filter(|w| w.starts_with(last));
            let word = |w: &&str| ([before, w, " "].concat(), start + w.len());
            words.map(word).chain([whole("")]).collect()
        }
        (_, Mode::Num(_)) => vec![whole("")],
        (_, Mode::Half(c)) => vec![whole(&char::from(c).to_string())],
        (_, Mode::Op(c)) => ["", "=", if c == b'-' { ">" } else { "=" }].map(whole).to_vec(),
        (_, Mode::Slash | Mode::Block { .. }) => vec![(before.to_string(), start)],
    };
    probes.iter().any(|(probe, cut)| viable(probe, *cut, end))
}

/// Whether applang's parser finds no error in `probe` before `cut` (with `end`, none at all).
fn viable(probe: &str, cut: usize, end: bool) -> bool {
    match crate::compile(probe) {
        Ok(_) => true,
        // The checker's errors (names, types) are not the parser's; nor is a fault at run.
        Err(d) if d.code.is_some_and(|c| c >= crate::codes::DUP_STATE) => true,
        // The one error the parser pins on a whole expression: a canvas's scene that is not a
        // call. A name with nothing after it may still be called.
        Err(d) => {
            let called = |s: Span| {
                let after = probe.get(s.end..).unwrap_or("");
                d.message.starts_with("expected a call") && after.trim().is_empty()
            };
            !end && d.span.is_some_and(|s| s.start >= cut || called(s))
        }
    }
}
