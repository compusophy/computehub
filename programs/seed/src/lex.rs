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
        } else if c.is_ascii_digit() {
            let from = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'_') {
                i += 1;
            }
            let float = b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit);
            if float {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if matches!(b.get(i), Some(b'e' | b'E')) {
                    i += 1;
                    if matches!(b.get(i), Some(b'+' | b'-')) {
                        i += 1;
                    }
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let text: String = src[from..i].chars().filter(|c| *c != '_').collect();
                let x = text
                    .parse::<f64>()
                    .map_err(|_| Error::at(201, at, "a number that is no number"))?;
                out.push(Tok { kind: Kind::Float(x), at });
            } else {
                let text: String = src[from..i].chars().filter(|c| *c != '_').collect();
                let n = text
                    .parse::<i64>()
                    .map_err(|_| Error::at(202, at, "a whole number past 64 bits"))?;
                out.push(Tok { kind: Kind::Int(n), at });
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
