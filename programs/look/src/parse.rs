//! A look read from its text: tokens, then rules by recursive descent. Statements are parted
//! by `;` or the end of a line; `#` begins a comment. A register may be read before the line
//! that gives its rule. Every failure is a [`Diag`] with its code and its place.

use lang::lex::Cursor;
use lang::parse::{Tok as Spanned, TokCursor};
use lang::{Diag, Span};

use crate::{Class, Expr, Look, NODES, Op, REGS, SEEN, TEXT, codes};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Num(u64),
    Name,
    /// `;` or the end of a line.
    Sep,
    Mark(&'static str),
    End,
}

#[derive(Clone, Copy, Debug)]
struct Tok {
    kind: Kind,
    span: Span,
}

impl Spanned for Tok {
    fn span(&self) -> Span {
        self.span
    }
}

/// A failure on its way out: a diagnostic, or the depth guard's span.
struct Fail(Diag);

impl From<Span> for Fail {
    fn from(span: Span) -> Fail {
        Fail(Diag::at_code(codes::TOO_DEEP, "nested too deep", span))
    }
}

type Parsed<T> = Result<T, Fail>;

fn fail<T>(code: u16, message: impl Into<String>, span: Span) -> Parsed<T> {
    Err(Fail(Diag::at_code(code, message, span)))
}

/// The marks, the longer before the shorter they begin with.
const MARKS: [&str; 22] = [
    "==", "!=", "<=", ">=", "<<", ">>", "&&", "||", "=", "<", ">", "!", "&", "|", "^", "+", "-",
    "*", "?", ":", "(", ")",
];
const MORE: [&str; 2] = [",", "@"];

/// The names the language has: no register may take one.
const TAKEN: [&str; 8] = ["b", "see", "tape", "here", "min", "max", "mix", "back"];

fn class(name: &str) -> Option<Class> {
    Class::ALL.into_iter().find(|c| c.name() == name)
}

fn lex(src: &str) -> Result<Vec<Tok>, Diag> {
    let mut c = Cursor::new(src);
    let mut toks = Vec::new();
    loop {
        c.eat_while(|b| matches!(b, b' ' | b'\t' | b'\r'));
        if c.skip_line_comment("#") {
            continue;
        }
        let start = c.pos();
        let Some(b) = c.peek() else { break };
        let kind = if b == b'\n' || b == b';' {
            c.bump();
            Kind::Sep
        } else if let Some(span) = c.eat_decimal() {
            let digits: String = c.text(span).chars().filter(|d| *d != '_').collect();
            match digits.parse::<u64>() {
                Ok(n) => Kind::Num(n),
                Err(_) => return Err(Diag::at_code(codes::BAD_NUMBER, "a number too large", span)),
            }
        } else if b == b'\'' {
            c.bump();
            let bad = |c: &Cursor| {
                Diag::at_code(codes::BAD_CHAR, "one byte in quotes, like 'a'", c.span_from(start))
            };
            let byte = match c.next_char() {
                Some('\\') => match c.next_char() {
                    Some('n') => b'\n',
                    Some('t') => b'\t',
                    Some('\\') => b'\\',
                    Some('\'') => b'\'',
                    _ => return Err(bad(&c)),
                },
                Some(ch) if ch.is_ascii() && ch != '\'' && !ch.is_ascii_control() => ch as u8,
                _ => return Err(bad(&c)),
            };
            if !c.eat_str("'") {
                return Err(bad(&c));
            }
            Kind::Num(u64::from(byte))
        } else if c.eat_ident().is_some() {
            Kind::Name
        } else if let Some(m) = MARKS.iter().chain(&MORE).find(|m| c.eat_str(m)) {
            Kind::Mark(m)
        } else {
            c.next_char();
            let span = c.span_from(start);
            return Err(Diag::at_code(codes::UNEXPECTED_CHAR, "no look has this character", span));
        };
        toks.push(Tok { kind, span: c.span_from(start) });
    }
    toks.push(Tok { kind: Kind::End, span: Span::new(src.len(), src.len()) });
    Ok(toks)
}

struct Parser<'a> {
    src: &'a str,
    c: TokCursor<'a, Tok>,
    names: Vec<&'a str>,
    /// Whether what is being read is a thing seen: the byte is not read yet.
    seeing: bool,
}

/// The infix marks by how tightly they bind, loosest first.
const LEVELS: [&[(&str, Op)]; 9] = [
    &[("||", Op::Or)],
    &[("&&", Op::And)],
    &[("==", Op::Eq), ("!=", Op::Ne), ("<=", Op::Le), (">=", Op::Ge), ("<", Op::Lt), (">", Op::Gt)],
    &[("|", Op::BitOr)],
    &[("^", Op::Xor)],
    &[("&", Op::BitAnd)],
    &[("<<", Op::Shl), (">>", Op::Shr)],
    &[("+", Op::Add), ("-", Op::Sub)],
    &[("*", Op::Mul)],
];
/// The level of the comparisons, which do not chain.
pub(crate) const COMPARE: usize = 2;

/// How tightly `op` binds as [`LEVELS`] has it (a function: tightest).
pub(crate) fn level(op: Op) -> usize {
    LEVELS.iter().position(|l| l.iter().any(|m| m.1 == op)).unwrap_or(LEVELS.len() + 1)
}

/// The mark `op` is written with, if it is written between its two numbers.
pub(crate) fn mark(op: Op) -> Option<&'static str> {
    LEVELS.iter().flat_map(|l| l.iter()).find(|m| m.1 == op).map(|m| m.0)
}

impl<'a> Parser<'a> {
    fn text(&self, span: Span) -> &'a str {
        self.src.get(span.start..span.end).unwrap_or("")
    }

    fn mark(&mut self, m: &str) -> bool {
        self.c.eat(|t| matches!(t.kind, Kind::Mark(k) if k == m)).is_some()
    }

    fn expect(&mut self, m: &str) -> Parsed<()> {
        if self.mark(m) {
            return Ok(());
        }
        fail(codes::UNEXPECTED_TOKEN, format!("`{m}` was due here"), self.c.peek().span)
    }

    /// One level deeper: past the cap, the failure (every entry is left again).
    fn enter(&mut self) -> Parsed<()> {
        self.c.enter().map_err(|span| {
            self.c.leave();
            Fail::from(span)
        })
    }

    fn expr(&mut self) -> Parsed<Expr> {
        self.enter()?;
        let made = self.ternary();
        self.c.leave();
        made
    }

    fn ternary(&mut self) -> Parsed<Expr> {
        let cond = self.binary(0)?;
        if !self.mark("?") {
            return Ok(cond);
        }
        let then = self.expr()?;
        self.expect(":")?;
        let other = self.expr()?;
        Ok(Expr::If(Box::new(cond), Box::new(then), Box::new(other)))
    }

    fn binary(&mut self, at: usize) -> Parsed<Expr> {
        let Some(marks) = LEVELS.get(at) else { return self.unary() };
        let mut left = self.binary(at + 1)?;
        loop {
            let next = self.c.peek().kind;
            let found = marks.iter().find(|m| matches!(next, Kind::Mark(k) if k == m.0));
            let Some((_, op)) = found else { return Ok(left) };
            self.c.advance();
            let right = self.binary(at + 1)?;
            left = Expr::Bin(*op, Box::new(left), Box::new(right));
            if at == COMPARE {
                return Ok(left);
            }
        }
    }

    fn unary(&mut self) -> Parsed<Expr> {
        if self.mark("!") {
            self.enter()?;
            let made = self.unary();
            self.c.leave();
            return Ok(Expr::Not(Box::new(made?)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Parsed<Expr> {
        let tok = *self.c.peek();
        match tok.kind {
            Kind::Num(n) => {
                self.c.advance();
                Ok(Expr::Num(n))
            }
            Kind::Mark("(") => {
                self.c.advance();
                let inner = self.expr()?;
                self.expect(")")?;
                Ok(inner)
            }
            Kind::Name => {
                self.c.advance();
                let name = self.text(tok.span);
                if self.mark("(") {
                    return self.call(name, tok.span);
                }
                let made = match (name, class(name), self.names.iter().position(|n| *n == name)) {
                    ("b", ..) => Expr::Byte,
                    (_, Some(class), _) => Expr::Is(class, Box::new(Expr::Byte)),
                    (.., Some(r)) => return Ok(Expr::Reg(r)),
                    _ => {
                        let message = format!("`{name}` is no register and no kind of byte");
                        return fail(codes::UNKNOWN_NAME, message, tok.span);
                    }
                };
                if self.seeing {
                    let message = "what is seen cannot read the byte: it is not read yet";
                    return fail(codes::SEES_AHEAD, message, tok.span);
                }
                Ok(made)
            }
            _ => fail(codes::UNEXPECTED_TOKEN, "a number, a name or `(` was due here", tok.span),
        }
    }

    /// A function's numbers, after its `(`.
    fn call(&mut self, name: &str, span: Span) -> Parsed<Expr> {
        let mut args = Vec::new();
        if !self.mark(")") {
            loop {
                args.push(self.expr()?);
                if self.mark(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let op = match name {
            "min" => Some(Op::Min),
            "max" => Some(Op::Max),
            "mix" => Some(Op::Mix),
            _ => None,
        };
        let takes = if op.is_some() { 2 } else { 1 };
        if op.is_none() && name != "back" && class(name).is_none() {
            return fail(codes::UNKNOWN_NAME, format!("`{name}` is no function"), span);
        }
        if args.len() != takes {
            return fail(codes::BAD_CALL, format!("`{name}` takes {takes}"), span);
        }
        let last = Box::new(args.pop().unwrap_or(Expr::Num(0)));
        Ok(match (op, class(name)) {
            (Some(op), _) => Expr::Bin(op, Box::new(args.pop().unwrap_or(Expr::Num(0))), last),
            (_, Some(class)) => Expr::Is(class, last),
            _ => Expr::Back(last),
        })
    }

    /// `see a, b @tape`, after its `see`.
    fn see(&mut self) -> Parsed<(Vec<Expr>, bool)> {
        self.seeing = true;
        let mut seen = vec![self.expr()?];
        while self.mark(",") {
            seen.push(self.expr()?);
        }
        self.seeing = false;
        self.expect("@")?;
        let place = *self.c.peek();
        let here = match (place.kind, self.text(place.span)) {
            (Kind::Name, "here") => true,
            (Kind::Name, "tape") => false,
            _ => return fail(codes::UNEXPECTED_TOKEN, "`tape` or `here` was due", place.span),
        };
        self.c.advance();
        Ok((seen, here))
    }
}

/// The registers every device knows, each with its rule: a look that reads one and gives it
/// no rule has this one (and so the look written holds it). The word being written, the word
/// before, the line's first word, how far into the line, how many spaces it begins with, its
/// last 24 bytes, how many brackets are open, whether a `"` is, the last byte that is no space
/// and no part of a word, the last 8 bytes, and the 8 before those.
pub const KNOWN: [(&str, &str); 11] = [
    ("word", "wordy ? mix(word, b) : 0"),
    ("prev", "!wordy && word ? word : prev"),
    ("first", "nl ? 0 : !wordy && word && !first ? word : first"),
    ("col", "nl ? 0 : col + 1"),
    ("ind", "nl ? 0 : ind == col && b == ' ' ? ind + 1 : ind"),
    (
        "line",
        "nl ? 0 : line * 1099511628211 + b + 1 \
         - (col >= 24 ? (back(24) + 1) * 2785380968597940833 : 0)",
    ),
    ("depth", "open ? min(depth + 1, 255) : close ? max(depth, 1) - 1 : depth"),
    ("quote", "nl ? 0 : b == '\"' ? !quote : quote"),
    ("mark", "wordy || blank || nl ? mark : b"),
    ("last", "last << 8 | b"),
    ("far", "far << 8 | last >> 56"),
];

/// The registers `toks` give a rule: a name at a statement's start with `=` after it.
fn given<'a>(src: &'a str, toks: &[Tok]) -> Result<Vec<&'a str>, Diag> {
    let mut names: Vec<&str> = Vec::new();
    let starts = |i: usize| i == 0 || toks[i - 1].kind == Kind::Sep;
    for (i, t) in toks.iter().enumerate() {
        let rule = toks.get(i + 1).is_some_and(|n| n.kind == Kind::Mark("="));
        if t.kind != Kind::Name || !rule || !starts(i) {
            continue;
        }
        let name = src.get(t.span.start..t.span.end).unwrap_or("");
        if TAKEN.contains(&name) || class(name).is_some() || names.contains(&name) {
            let message = format!("`{name}` is taken: a register needs a name of its own");
            return Err(Diag::at_code(codes::BAD_REGISTER, message, t.span));
        }
        names.push(name);
    }
    Ok(names)
}

impl Look {
    /// The look `src` writes: the known registers it reads and gives no rule ([`KNOWN`]), then
    /// its own in the order their rules come.
    pub fn parse(src: &str) -> Result<Look, Diag> {
        let toks = lex(src)?;
        let own = given(src, &toks)?;
        // The known registers it reads, and those their rules read.
        let names = toks.iter().filter(|t| t.kind == Kind::Name);
        let mut todo: Vec<&str> =
            names.map(|t| src.get(t.span.start..t.span.end).unwrap_or("")).collect();
        let mut need: Vec<usize> = Vec::new();
        while let Some(name) = todo.pop() {
            let Some(at) = KNOWN.iter().position(|k| k.0 == name) else { continue };
            if !own.contains(&name) && !need.contains(&at) {
                need.push(at);
                todo.extend(KNOWN[at].1.split(|c: char| !c.is_ascii_alphanumeric()));
            }
        }
        if need.is_empty() {
            return Look::read(src, &toks, own);
        }
        need.sort_unstable();
        let rules: String =
            need.iter().map(|&at| format!("{} = {}; ", KNOWN[at].0, KNOWN[at].1)).collect();
        let whole = [rules.as_str(), src].concat();
        let toks = lex(&whole)?;
        let own = given(&whole, &toks)?;
        // A failure's place is in the text as it was given.
        Look::read(&whole, &toks, own).map_err(|mut diag| {
            let back = |at: usize| at.saturating_sub(rules.len());
            diag.span = diag.span.map(|s| Span::new(back(s.start), back(s.end)));
            diag
        })
    }

    /// The look `toks` write, with `names` the registers they give a rule.
    fn read<'a>(src: &'a str, toks: &'a [Tok], names: Vec<&'a str>) -> Result<Look, Diag> {
        let mut p = Parser { src, c: TokCursor::new(toks), names, seeing: false };
        let mut rules: Vec<Option<Expr>> = vec![None; p.names.len()];
        let mut see = None;
        let parsed = (|| -> Parsed<()> {
            loop {
                while p.c.eat(|t| t.kind == Kind::Sep).is_some() {}
                let tok = *p.c.peek();
                let name = p.text(tok.span);
                match tok.kind {
                    Kind::End => return Ok(()),
                    Kind::Name if name == "see" => {
                        p.c.advance();
                        if see.is_some() {
                            return fail(codes::BAD_SEE, "a look sees once", tok.span);
                        }
                        see = Some(p.see()?);
                    }
                    Kind::Name => {
                        p.c.advance();
                        p.expect("=")?;
                        let at = p.names.iter().position(|n| *n == name);
                        let rule = p.expr()?;
                        if let Some(slot) = at.and_then(|at| rules.get_mut(at)) {
                            *slot = Some(rule);
                        }
                    }
                    _ => {
                        let message = "a register's rule or `see` was due here";
                        return fail(codes::UNEXPECTED_TOKEN, message, tok.span);
                    }
                }
                let after = *p.c.peek();
                if !matches!(after.kind, Kind::Sep | Kind::End) {
                    let message = "`;` or a new line was due here";
                    return fail(codes::UNEXPECTED_TOKEN, message, after.span);
                }
            }
        })();
        if let Err(Fail(diag)) = parsed {
            return Err(diag);
        }
        let end = Span::new(src.len(), src.len());
        let Some((see, here)) = see else {
            return Err(Diag::at_code(codes::BAD_SEE, "a look needs a `see` line", end));
        };
        let regs = p.names.iter().zip(rules);
        let regs: Vec<(String, Expr)> =
            regs.map(|(n, r)| ((*n).to_string(), r.unwrap_or(Expr::Num(0)))).collect();
        let look = Look { regs, see, here };
        let over = |what: &str, most: usize| {
            Err(Diag::at_code(codes::TOO_BIG, format!("more than {most} {what}"), end))
        };
        if look.regs.len() > REGS {
            return over("registers", REGS);
        }
        if look.see.len() > SEEN {
            return over("things seen", SEEN);
        }
        if look.nodes() > NODES {
            return over("nodes", NODES);
        }
        if look.text().len() > TEXT {
            return over("bytes", TEXT);
        }
        Ok(look)
    }
}
