//! The seed's words: what a source text is cut into.

use crate::Error;

/// A word of the source and where it begins.
#[derive(Clone, Debug, PartialEq)]
pub struct Tok {
    pub kind: Kind,
    pub at: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Name(String),
    Int(i64),
    Float(f64),
    Char(u8),
    Str(Vec<u8>),
    /// A mark of one or two bytes (`+`, `==`, `->`, `{`).
    Mark(&'static str),
    End,
}

/// The marks, longest first so that `==` is not read as `=` `=`.
const MARKS: [&str; 31] = [
    "->", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+", "-", "*", "/", "%", "<", ">", "=",
    "!", "&", "|", "^", "(", ")", "{", "}", "[", "]", ",", ":", ";", ".",
];

/// What a float written past what is read exactly is told.
const EXACT: &str = "a float is read exactly: its digits as one whole number up to 2^53, times or over ten to at most 22";

/// The number at `i` of `b`: its digits as one whole number (none past 64 bits), how many of them
/// follow the point, the exponent written (none if past reach), whether it is a float, and where
/// it ends. Underscores between digits are passed over.
fn number(b: &[u8], mut i: usize) -> (Option<u64>, i64, Option<i64>, bool, usize) {
    let mut n = Some(0u64);
    let digit = |n: &mut Option<u64>, d: u8| {
        *n = n.and_then(|n| n.checked_mul(10)).and_then(|n| n.checked_add(u64::from(d - b'0')));
    };
    while let Some(&d) = b.get(i).filter(|d| d.is_ascii_digit() || **d == b'_') {
        if d != b'_' {
            digit(&mut n, d);
        }
        i += 1;
    }
    let float = b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit);
    let (mut frac, mut exp) = (0i64, Some(0i64));
    if float {
        i += 1;
        while let Some(&d) = b.get(i).filter(|d| d.is_ascii_digit()) {
            digit(&mut n, d);
            frac += 1;
            i += 1;
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            i += 1;
            let neg = b.get(i) == Some(&b'-');
            if matches!(b.get(i), Some(b'+' | b'-')) {
                i += 1;
            }
            let mut e = 0i64;
            while let Some(&d) = b.get(i).filter(|d| d.is_ascii_digit()) {
                e = (e * 10 + i64::from(d - b'0')).min(10_000);
                i += 1;
            }
            exp = Some(if neg { -e } else { e });
        }
    }
    (n, frac, exp, float, i)
}

/// The float `n` times ten to `exp - frac`, if one IEEE operation gives it exactly rounded: `n`
/// at most 2^53 and the power at most 22 (ten to 22 is a double exactly). Every compiler of the
/// seed reads a float so, and so to the same bits.
pub fn exact(n: Option<u64>, frac: i64, exp: Option<i64>) -> Option<f64> {
    let (n, e) = (n?, exp? - frac);
    if n > 1 << 53 || !(-22..=22).contains(&e) {
        return None;
    }
    let mut ten = 1.0f64;
    (0..e.abs()).for_each(|_| ten *= 10.0);
    let x = n as f64;
    Some(if e >= 0 { x * ten } else { x / ten })
}

/// `src` cut into words, the last [`Kind::End`].
pub fn words(src: &str) -> Result<Vec<Tok>, Error> {
    let b = src.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let c = b[i];
        let at = i as u32;
        if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
            i += 1;
        } else if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let from = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok { kind: Kind::Name(src[from..i].to_string()), at });
        } else if c == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X')) {
            // A whole number in hex: any 64 bits, as written (0xffff_ffff_ffff_ffff is -1).
            i += 2;
            let (mut n, mut digits) = (0u64, 0);
            while let Some(&h) = b.get(i).filter(|h| h.is_ascii_hexdigit() || **h == b'_') {
                i += 1;
                if h != b'_' {
                    digits += 1;
                    n = n << 4 | u64::from((h as char).to_digit(16).unwrap_or(0));
                }
            }
            if digits == 0 || digits > 16 {
                return Err(Error::at(202, at, "a whole number in hex of 1 to 16 digits"));
            }
            out.push(Tok { kind: Kind::Int(n as i64), at });
        } else if c.is_ascii_digit() {
            let (n, frac, exp, float, end) = number(b, i);
            i = end;
            if float {
                out.push(Tok {
                    kind: Kind::Float(exact(n, frac, exp).ok_or(Error::at(207, at, EXACT))?),
                    at,
                });
            } else {
                // (As written, past 64 bits: no whole number.)
                let n = n.filter(|n| *n <= i64::MAX as u64);
                let n = n.ok_or(Error::at(202, at, "a whole number past 64 bits"))?;
                out.push(Tok { kind: Kind::Int(n as i64), at });
            }
        } else if c == b'"' || c == b'\'' {
            i += 1;
            let mut bytes = Vec::new();
            loop {
                let Some(&x) = b.get(i) else {
                    return Err(Error::at(203, at, "a quote never closed"));
                };
                i += 1;
                if x == c {
                    break;
                }
                bytes.push(match x {
                    b'\\' => {
                        let e = *b.get(i).ok_or(Error::at(203, at, "a quote never closed"))?;
                        i += 1;
                        match e {
                            b'n' => b'\n',
                            b't' => b'\t',
                            b'r' => b'\r',
                            b'0' => 0,
                            b'\\' | b'"' | b'\'' => e,
                            _ => {
                                return Err(Error::at(204, i as u32 - 2, "an escape that is none"));
                            }
                        }
                    }
                    b'\n' if c == b'\'' => return Err(Error::at(203, at, "a quote never closed")),
                    x => x,
                });
            }
            out.push(Tok {
                kind: match c {
                    b'"' => Kind::Str(bytes),
                    _ if bytes.len() == 1 => Kind::Char(bytes[0]),
                    _ => return Err(Error::at(205, at, "a byte in quotes is one byte")),
                },
                at,
            });
        } else {
            let mark = MARKS.iter().find(|m| b[i..].starts_with(m.as_bytes()));
            let Some(mark) = mark else {
                return Err(Error::at(206, at, "a byte no word begins with"));
            };
            i += mark.len();
            out.push(Tok { kind: Kind::Mark(mark), at });
        }
    }
    out.push(Tok { kind: Kind::End, at: b.len() as u32 });
    Ok(out)
}
