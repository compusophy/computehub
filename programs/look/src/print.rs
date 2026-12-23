//! A look written: the one text of it. Reading that text gives the same look back, so a look
//! has one name wherever it goes.

use crate::parse::{COMPARE, level, mark};
use crate::{Expr, Look, Op};

/// How tightly each thing binds: a choice loosest, then the infix marks from 1, `!`, and what
/// needs no brackets.
const CHOICE: usize = 0;
const NOT: usize = 20;
const WHOLE: usize = 21;

/// A number as a byte in quotes, where it is compared with a byte and reads well so.
fn quoted(n: u64) -> Option<String> {
    Some(match u8::try_from(n).ok()? {
        b'\n' => "'\\n'".into(),
        b'\t' => "'\\t'".into(),
        b'\\' => "'\\\\'".into(),
        b'\'' => "'\\''".into(),
        b @ b' '..=b'~' => format!("'{}'", char::from(b)),
        _ => return None,
    })
}

impl Look {
    fn write(&self, e: &Expr, need: usize, out: &mut String) {
        let binds = match e {
            Expr::If(..) => CHOICE,
            Expr::Bin(op, ..) if mark(*op).is_some() => 1 + level(*op),
            Expr::Not(_) => NOT,
            _ => WHOLE,
        };
        if binds < need {
            out.push('(');
        }
        match e {
            Expr::Num(n) => *out += &n.to_string(),
            Expr::Reg(r) => match self.regs.get(*r) {
                Some((name, _)) => *out += name,
                None => *out += "0",
            },
            Expr::Byte => out.push('b'),
            Expr::Is(class, of) => {
                *out += class.name();
                if **of != Expr::Byte {
                    out.push('(');
                    self.write(of, CHOICE, out);
                    out.push(')');
                }
            }
            Expr::Back(k) => {
                *out += "back(";
                self.write(k, CHOICE, out);
                out.push(')');
            }
            Expr::Not(a) => {
                out.push('!');
                self.write(a, NOT, out);
            }
            Expr::Bin(op, a, b) => match mark(*op) {
                Some(m) => {
                    let at = 1 + level(*op);
                    // A byte compared with a number: the number as the byte it is.
                    let byte = |e: &Expr| matches!(e, Expr::Byte | Expr::Back(_));
                    let plain = !matches!(op, Op::Eq | Op::Ne);
                    let side = |me: &Expr, other: &Expr, need: usize, out: &mut String| match (
                        me,
                        byte(other) && !plain,
                    ) {
                        (Expr::Num(n), true) if quoted(*n).is_some() => {
                            *out += &quoted(*n).unwrap_or_default();
                        }
                        _ => self.write(me, need, out),
                    };
                    // Comparisons do not chain; the rest gather to the left.
                    let left = if level(*op) == COMPARE { at + 1 } else { at };
                    side(a, b, left, out);
                    out.push(' ');
                    *out += m;
                    out.push(' ');
                    side(b, a, at + 1, out);
                }
                None => {
                    *out += match op {
                        Op::Min => "min(",
                        Op::Max => "max(",
                        _ => "mix(",
                    };
                    self.write(a, CHOICE, out);
                    *out += ", ";
                    self.write(b, CHOICE, out);
                    out.push(')');
                }
            },
            Expr::If(c, a, b) => {
                self.write(c, CHOICE + 1, out);
                *out += " ? ";
                self.write(a, CHOICE + 1, out);
                *out += " : ";
                self.write(b, CHOICE, out);
            }
        }
        if binds < need {
            out.push(')');
        }
    }

    /// One rule, or one thing seen, as this look writes it.
    pub fn rule(&self, e: &Expr) -> String {
        let mut out = String::new();
        self.write(e, CHOICE, &mut out);
        out
    }

    /// The look written: each register's rule, then what is seen and where.
    pub fn text(&self) -> String {
        let mut out = String::new();
        for (name, rule) in &self.regs {
            out += name;
            out += " = ";
            self.write(rule, CHOICE, &mut out);
            out += "; ";
        }
        out += "see ";
        for (i, e) in self.see.iter().enumerate() {
            if i > 0 {
                out += ", ";
            }
            self.write(e, CHOICE, &mut out);
        }
        out += if self.here { " @here" } else { " @tape" };
        out
    }
}
