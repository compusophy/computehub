//! A look: a card of the loom that is a program. It says how to look at a text before each of
//! its bytes; a device counts what followed each thing it saw, in its own text.
//!
//! A look is a few registers, whole numbers that all start at 0. Each has a rule, and at every
//! byte read all of them change at once, each by its rule, which may read the byte (`b`), what
//! kind of byte it is (`wordy`, `nl`, `open` ...), bytes read earlier (`back(3)`) and every
//! register as it was before this byte. Then a line says what is seen before the next byte,
//! and where that is to have been seen: in all the text a device learns from (`@tape`) or only
//! earlier in the text being read (`@here`).
//!
//! ```text
//! word = wordy ? mix(word, b) : 0; prev = !wordy && word ? word : prev; see prev, word @here
//! ```
//!
//! (the word being written and the one before it: what followed these two, earlier in this
//! text). Those two registers every device knows ([`KNOWN`]), so `see prev, word @here` is
//! the same look: a known register read and given no rule has its known one. There is no loop, no memory but the registers, no call out and no number that is not
//! whole, so a look always ends, costs at most [`NODES`] steps a byte, and gives the same sights
//! on every device: a stranger's look can be run as it comes. What it sees before a byte never
//! depends on that byte or any after it.
//!
//! [`Look::parse`] reads one (every failure coded and spanned: [`codes`]), [`Look::text`]
//! writes it the one way it is written, [`Code`] and [`Machine`] run it, and [`Look::changed`]
//! is the dice: the same look a little different, still one that runs.

#![forbid(unsafe_code)]

mod code;
mod dice;
mod parse;
mod print;
#[cfg(test)]
mod tests;

pub use code::{Code, Machine, State};
pub use lang::{Diag, Span};
pub use parse::KNOWN;

/// The most registers of a look, the most things it sees, the most nodes in all its rules, the
/// most bytes of its text, and how far back `back` reaches.
pub const REGS: usize = 12;
pub const SEEN: usize = 4;
pub const NODES: usize = 160;
pub const TEXT: usize = 400;
pub const BACK: u64 = 255;

/// The stable codes of a look's failures.
pub mod codes {
    /// A character no look has.
    pub const UNEXPECTED_CHAR: u16 = 1;
    /// A number past 64 bits.
    pub const BAD_NUMBER: u16 = 2;
    /// A character in quotes that is not one byte, or never closed.
    pub const BAD_CHAR: u16 = 3;
    /// A token where another was due.
    pub const UNEXPECTED_TOKEN: u16 = 101;
    /// Brackets nested too deep.
    pub const TOO_DEEP: u16 = 102;
    /// A name that is no register, kind of byte or function.
    pub const UNKNOWN_NAME: u16 = 201;
    /// A register given a rule twice, or named as something the language has.
    pub const BAD_REGISTER: u16 = 202;
    /// A function given the wrong number of things.
    pub const BAD_CALL: u16 = 203;
    /// What is seen reads the byte that is not read yet.
    pub const SEES_AHEAD: u16 = 204;
    /// No `see` line, or more than one, or one that sees nothing.
    pub const BAD_SEE: u16 = 205;
    /// Past a limit: registers, things seen, nodes or bytes.
    pub const TOO_BIG: u16 = 206;
}

/// A kind of byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// A letter, a digit or `_`.
    Wordy,
    Letter,
    Digit,
    Upper,
    Lower,
    /// A space or a tab.
    Blank,
    /// The end of a line.
    Nl,
    /// `(`, `[` or `{`.
    Open,
    /// `)`, `]` or `}`.
    Close,
}

impl Class {
    pub const ALL: [Class; 9] = [
        Class::Wordy,
        Class::Letter,
        Class::Digit,
        Class::Upper,
        Class::Lower,
        Class::Blank,
        Class::Nl,
        Class::Open,
        Class::Close,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Class::Wordy => "wordy",
            Class::Letter => "letter",
            Class::Digit => "digit",
            Class::Upper => "upper",
            Class::Lower => "lower",
            Class::Blank => "blank",
            Class::Nl => "nl",
            Class::Open => "open",
            Class::Close => "close",
        }
    }

    /// Whether `v` is a byte of this kind (a number past 255 is of none).
    pub fn holds(self, v: u64) -> bool {
        let Ok(b) = u8::try_from(v) else { return false };
        match self {
            Class::Wordy => b.is_ascii_alphanumeric() || b == b'_',
            Class::Letter => b.is_ascii_alphabetic(),
            Class::Digit => b.is_ascii_digit(),
            Class::Upper => b.is_ascii_uppercase(),
            Class::Lower => b.is_ascii_lowercase(),
            Class::Blank => b == b' ' || b == b'\t',
            Class::Nl => b == b'\n',
            Class::Open => matches!(b, b'(' | b'[' | b'{'),
            Class::Close => matches!(b, b')' | b']' | b'}'),
        }
    }
}

/// What two numbers make. All of it wraps at 64 bits; a comparison, `&&` and `||` make 0 or 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitOr,
    Xor,
    BitAnd,
    Shl,
    Shr,
    Add,
    Sub,
    Mul,
    Min,
    Max,
    /// Two numbers hashed into one: for a run of bytes, `mix(mix(0, a), b)`.
    Mix,
}

impl Op {
    pub fn apply(self, a: u64, b: u64) -> u64 {
        match self {
            Op::Or => u64::from(a != 0 || b != 0),
            Op::And => u64::from(a != 0 && b != 0),
            Op::Eq => u64::from(a == b),
            Op::Ne => u64::from(a != b),
            Op::Lt => u64::from(a < b),
            Op::Le => u64::from(a <= b),
            Op::Gt => u64::from(a > b),
            Op::Ge => u64::from(a >= b),
            Op::BitOr => a | b,
            Op::Xor => a ^ b,
            Op::BitAnd => a & b,
            // A shift by 64 or more is by its last 6 bits, as a processor does it.
            Op::Shl => a.wrapping_shl(b as u32),
            Op::Shr => a.wrapping_shr(b as u32),
            Op::Add => a.wrapping_add(b),
            Op::Sub => a.wrapping_sub(b),
            Op::Mul => a.wrapping_mul(b),
            Op::Min => a.min(b),
            Op::Max => a.max(b),
            Op::Mix => {
                let x = (a ^ b).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                x ^ (x >> 32)
            }
        }
    }
}

/// A rule, or a thing seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    Num(u64),
    /// A register, by its place in [`Look::regs`]: its number before this byte.
    Reg(usize),
    /// The byte being read.
    Byte,
    /// Whether a number is a byte of a kind.
    Is(Class, Box<Expr>),
    /// The byte read so many bytes before this one (0: this one; past the text's start or
    /// [`BACK`]: 0).
    Back(Box<Expr>),
    /// 1 for 0, 0 for anything else.
    Not(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    /// The second if the first is not 0, else the third.
    If(Box<Expr>, Box<Expr>, Box<Expr>),
}

/// A look: its registers (each a name and its rule), what it sees, and whether that is to
/// have been seen only earlier in the text being read (`here`) or in all the text learned from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub regs: Vec<(String, Expr)>,
    pub see: Vec<Expr>,
    pub here: bool,
}

impl Expr {
    /// The nodes of this rule.
    pub fn nodes(&self) -> usize {
        1 + match self {
            Expr::Num(_) | Expr::Reg(_) | Expr::Byte => 0,
            Expr::Is(_, a) | Expr::Back(a) | Expr::Not(a) => a.nodes(),
            Expr::Bin(_, a, b) => a.nodes() + b.nodes(),
            Expr::If(c, a, b) => c.nodes() + a.nodes() + b.nodes(),
        }
    }

    /// `f` of this node and every node under it.
    pub fn each(&self, f: &mut impl FnMut(&Expr)) {
        f(self);
        match self {
            Expr::Num(_) | Expr::Reg(_) | Expr::Byte => {}
            Expr::Is(_, a) | Expr::Back(a) | Expr::Not(a) => a.each(f),
            Expr::Bin(_, a, b) => (a.each(f), b.each(f)).1,
            Expr::If(c, a, b) => (c.each(f), a.each(f), b.each(f)).2,
        }
    }

    /// The node `at` (this one is 0, then those under it in the order [`Expr::each`] meets
    /// them), to change.
    pub fn node(&mut self, at: &mut usize) -> Option<&mut Expr> {
        if *at == 0 {
            return Some(self);
        }
        *at -= 1;
        match self {
            Expr::Num(_) | Expr::Reg(_) | Expr::Byte => None,
            Expr::Is(_, a) | Expr::Back(a) | Expr::Not(a) => a.node(at),
            Expr::Bin(_, a, b) => match a.node(at) {
                Some(n) => Some(n),
                None => b.node(at),
            },
            Expr::If(c, a, b) => {
                if let Some(n) = c.node(at) {
                    return Some(n);
                }
                match a.node(at) {
                    Some(n) => Some(n),
                    None => b.node(at),
                }
            }
        }
    }

    /// Whether this reads the byte being read (which what is seen may not).
    pub fn reads_byte(&self) -> bool {
        let mut reads = false;
        self.each(&mut |e| reads |= matches!(e, Expr::Byte));
        reads
    }
}

impl Look {
    /// The nodes of all this look's rules and of what it sees.
    pub fn nodes(&self) -> usize {
        self.regs.iter().map(|r| r.1.nodes()).chain(self.see.iter().map(Expr::nodes)).sum()
    }

    /// Whether this look is within every limit and reads no byte before it is read: what
    /// [`Look::parse`] holds a text to.
    pub fn fits(&self) -> bool {
        let ahead = self.see.iter().any(Expr::reads_byte);
        let regs = self.regs.len();
        let mut known = true;
        let mut check = |e: &Expr| known &= !matches!(e, Expr::Reg(r) if *r >= regs);
        self.regs.iter().for_each(|r| r.1.each(&mut check));
        self.see.iter().for_each(|e| e.each(&mut check));
        known
            && !ahead
            && regs <= REGS
            && (1..=SEEN).contains(&self.see.len())
            && self.nodes() <= NODES
            && self.text().len() <= TEXT
    }

    /// This look with every register nothing seen depends on gone, the rest in their order.
    pub fn tidy(&self) -> Look {
        let mut live = vec![false; self.regs.len()];
        let mut todo: Vec<usize> = Vec::new();
        let mark = |e: &Expr, todo: &mut Vec<usize>| {
            e.each(&mut |n| {
                if let Expr::Reg(r) = n {
                    todo.push(*r);
                }
            });
        };
        self.see.iter().for_each(|e| mark(e, &mut todo));
        while let Some(r) = todo.pop() {
            if r < live.len() && !live[r] {
                live[r] = true;
                mark(&self.regs[r].1, &mut todo);
            }
        }
        // Each register's new place.
        let mut place = vec![0; live.len()];
        let mut kept = 0;
        for (r, alive) in live.iter().enumerate() {
            place[r] = kept;
            kept += usize::from(*alive);
        }
        let moved = |e: &Expr| {
            let mut e = e.clone();
            rename(&mut e, &place);
            e
        };
        let regs = self.regs.iter().zip(&live).filter(|r| *r.1);
        Look {
            regs: regs.map(|((name, rule), _)| (name.clone(), moved(rule))).collect(),
            see: self.see.iter().map(moved).collect(),
            here: self.here,
        }
    }
}

/// Every register `r` in `e` becomes `place[r]`.
pub(crate) fn rename(e: &mut Expr, place: &[usize]) {
    match e {
        Expr::Reg(r) => *r = place.get(*r).copied().unwrap_or(*r),
        Expr::Num(_) | Expr::Byte => {}
        Expr::Is(_, a) | Expr::Back(a) | Expr::Not(a) => rename(a, place),
        Expr::Bin(_, a, b) => (rename(a, place), rename(b, place)).1,
        Expr::If(c, a, b) => (rename(c, place), rename(a, place), rename(b, place)).2,
    }
}
