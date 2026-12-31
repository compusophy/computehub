//! Pages: which of the texts a device holds would help another go on with a text.
//!
//! A strong model writes a text it has seen the like of far better than one it has not, and what
//! a weak device holds and the model has never seen is the most it can bring
//! (`docs/loom.md`, "The two write"). It cannot run the model, but it can find the pages: those
//! that share with the text so far what few of its other pages have. Every device can say so of
//! its own pages, by itself, and the best of any number of devices' are the best of all.
//!
//! And it is what one device asks another for ([`near`]): not what followed each place of a text,
//! but the text it holds nearest it, to be counted at home. The megabyte of a project nearest a
//! file is worth the whole project beside a model, and one message of it worth a megabyte held
//! blindly (`docs/loom.md`, "What to ask for").

/// The bytes of a run two texts may share.
pub const RUN: usize = 6;
/// The most bytes at the end of the text so far that are looked at.
pub const LOOKED: usize = 2048;
/// The most bytes of a page: a longer text is held as several.
pub const PAGE: usize = 4096;
/// The most pages shown at a time: each takes a fence, and the farther ones say little.
pub const SHOWN: usize = 8;
/// A page's length counts against it as though it were this many bytes longer.
const LONG: f64 = 400.0;
/// The bytes of a piece of a text that a device is asked for, and the most bytes fetched for
/// one text.
pub const PIECE: usize = 1024;
pub const FETCHED: usize = 1 << 20;

type Run = [u8; RUN];

/// The runs of [`RUN`] bytes in `text`, in turn, blanks run together: how a line is laid out says
/// little of what it is about.
fn runs(text: &[u8]) -> impl Iterator<Item = Run> + '_ {
    let mut last = [0u8; RUN];
    let mut seen = 0;
    text.iter().filter_map(move |b| {
        let b = if b.is_ascii_whitespace() { b' ' } else { *b };
        if b == b' ' && last[RUN - 1] == b' ' && seen > 0 {
            return None;
        }
        last.rotate_left(1);
        last[RUN - 1] = b;
        seen += 1;
        (seen >= RUN).then_some(last)
    })
}

/// The runs of `text`, each once, in their own order.
fn each(text: &[u8]) -> Vec<Run> {
    let mut all: Vec<Run> = runs(text).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The share of `text`'s runs that `other` has too: near one, they are nearly the same text.
pub fn shared(text: &[u8], other: &[u8]) -> f64 {
    let (own, other) = (each(text), each(other));
    let has = own.iter().filter(|r| other.binary_search(r).is_ok()).count();
    has as f64 / own.len().max(1) as f64
}

/// `text` as pages of at most [`PAGE`] bytes: whole if it is no longer, else cut at the last blank
/// line in the page's second half, or the last line's end there, or where it must be.
pub fn cut(text: &str) -> Vec<&str> {
    let (mut out, mut rest) = (Vec::new(), text);
    while rest.len() > PAGE {
        let mut most = PAGE;
        while !rest.is_char_boundary(most) {
            most -= 1;
        }
        let page = &rest[..most];
        let after =
            |mark: &str| page.rfind(mark).map(|at| at + mark.len()).filter(|at| *at > PAGE / 2);
        let (page, left) = rest.split_at(after("\n\n").or(after("\n")).unwrap_or(most));
        out.push(page);
        rest = left;
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

/// The pages nearest the text so far, `begin`, the nearest first: each one's place among `pages`
/// and how near it is, which is the bits that naming the runs it shares with it would take (a run
/// few pages have takes many), for its length. None that shares nothing. The pages are
/// gone through once and nothing of them is kept.
pub fn nearest<'a>(begin: &[u8], pages: impl Iterator<Item = &'a [u8]>) -> Vec<(usize, f64)> {
    let asked = each(&begin[begin.len().saturating_sub(LOOKED)..]);
    let mut with = vec![0u32; asked.len()];
    let mut near: Vec<(usize, usize, Vec<u32>)> = Vec::new();
    let mut all = 0;
    for (at, page) in pages.enumerate() {
        let mut has: Vec<u32> =
            runs(page).filter_map(|r| asked.binary_search(&r).ok().map(|k| k as u32)).collect();
        has.sort_unstable();
        has.dedup();
        has.iter().for_each(|k| with[*k as usize] += 1);
        all += 1;
        if !has.is_empty() {
            near.push((at, page.len(), has));
        }
    }
    let bits = |k: &u32| (f64::from(all + 1) / f64::from(with[*k as usize])).log2();
    let score = |(at, len, has): (usize, usize, Vec<u32>)| {
        (at, has.iter().map(bits).sum::<f64>() / (len as f64 + LONG).sqrt())
    };
    let mut out: Vec<(usize, f64)> = near.into_iter().map(score).collect();
    out.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

/// `text` in pieces of whole lines, each of `most` bytes at most unless one line is longer: all
/// of it, in order.
pub fn pieces(text: &str, most: usize) -> Vec<&str> {
    let (mut out, mut from, mut at) = (Vec::new(), 0, 0);
    for line in text.split_inclusive('\n') {
        if at > from && at + line.len() - from > most {
            out.push(&text[from..at]);
            from = at;
        }
        at += line.len();
    }
    if at > from {
        out.push(&text[from..at]);
    }
    out
}

/// What a device answers "what do you hold near this" with: the places among `pieces` of those
/// nearest `begin`, the nearest first, as far as they fit in `most` bytes together. The same
/// pieces and the same question give the same answer on every device.
pub fn near(begin: &[u8], pieces: &[&[u8]], most: usize) -> Vec<usize> {
    let mut room = most;
    let fits = |at: &usize| {
        let fits = pieces[*at].len() <= room;
        room -= pieces[*at].len().min(room);
        fits
    };
    nearest(begin, pieces.iter().copied()).into_iter().map(|x| x.0).take_while(fits).collect()
}

/// The first of `pages` (the nearest first) that fit in `most` bytes together, [`SHOWN`] at most,
/// the nearest last: what is set before a model.
pub fn fit<'a>(pages: impl Iterator<Item = &'a str>, most: usize) -> Vec<&'a str> {
    let mut size = 0;
    let fits = |p: &&str| {
        let room = size + p.len() <= most;
        size += if room { p.len() } else { 0 };
        room
    };
    let mut some: Vec<&str> = pages.filter(fits).take(SHOWN).collect();
    some.reverse();
    some
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: [&[u8]; 4] = [
        b"state sheep = 0;\nbutton \"One more sheep\" { sheep += 1; }\n",
        b"state fuel = 0;\nbutton \"Fill the tank\" { fuel += 10; }\n",
        b"the grandfather clock in the hall strikes at noon",
        b"abc",
    ];

    fn order(begin: &[u8]) -> Vec<usize> {
        nearest(begin, HELD.into_iter()).iter().map(|x| x.0).collect()
    }

    /// The page that shares what few others have comes first, what every page has says little,
    /// and a page that shares nothing is not named.
    #[test]
    fn the_nearest_page_shares_what_is_rare() {
        assert_eq!(order(b"// How many sheep\nstate sheep = "), [0, 1]);
        assert_eq!(order(b"// The fuel log\nstate fuel = "), [1, 0]);
        assert_eq!(order(b"what clock does the grandfather keep"), [2]);
        assert_eq!(order(b"zzzzzzzzzz"), [0usize; 0]);
        assert_eq!(order(b""), [0usize; 0]);
        assert!(nearest(b"state sheep", std::iter::empty()).is_empty());
    }

    /// How a text is laid out is no part of what it shares, and only its end is asked by.
    #[test]
    fn blanks_run_together_and_the_end_is_what_is_asked() {
        let by = |begin: &[u8]| nearest(begin, HELD.into_iter());
        assert_eq!(by(b"state  \n\n  sheep =\t0;"), by(b"state sheep = 0;"));
        let mut long = b"the grandfather clock ".to_vec();
        long.extend([b'z'; LOOKED]);
        assert!(by(&long).is_empty());
    }

    #[test]
    fn what_two_texts_share_is_a_share_of_the_first() {
        assert_eq!(shared(HELD[0], HELD[0]), 1.0);
        assert_eq!(shared(HELD[0], HELD[2]), 0.0);
        assert_eq!(shared(b"", HELD[0]), 0.0);
        let part = shared(HELD[0], HELD[1]);
        assert!(part > 0.1 && part < 0.6, "{part}");
        assert_eq!(shared(b"state sheep", HELD[0]), 1.0);
    }

    /// A text is its lines, each whole, in pieces no longer than asked unless one line is.
    #[test]
    fn a_text_is_cut_into_pieces_of_whole_lines() {
        let text = "one\ntwo\n\nthree and four\nfive";
        assert_eq!(pieces(text, 8), ["one\ntwo\n", "\n", "three and four\n", "five"]);
        assert_eq!(pieces(text, 1000), [text]);
        assert_eq!(pieces("", 8), [""; 0]);
        assert!([1, 5, 9, 40].iter().all(|most| pieces(text, *most).concat() == text));
    }

    /// What is asked for comes the nearest first, as much as fits and no piece that shares
    /// nothing; and what does not fit ends it.
    #[test]
    fn the_nearest_pieces_are_fetched_as_far_as_they_fit() {
        let begin = b"// How many sheep\nstate sheep = ";
        assert_eq!(near(begin, &HELD, 1 << 20), [0, 1]);
        assert_eq!(near(begin, &HELD, HELD[0].len()), [0]);
        assert_eq!(near(begin, &HELD, HELD[0].len() - 1), [0usize; 0]);
        assert_eq!(near(b"zzzzzzzzzz", &HELD, 1 << 20), [0usize; 0]);
        assert_eq!(near(begin, &[], 1 << 20), [0usize; 0]);
    }

    /// What does not fit is passed over, and the nearest comes last.
    #[test]
    fn the_nearest_that_fit_are_shown() {
        let some = |most| fit(["four", "a longer one", "six...", "ab"].into_iter(), most);
        assert_eq!(some(12), ["ab", "six...", "four"]);
        assert_eq!(some(11), ["six...", "four"]);
        assert_eq!(some(3), ["ab"]);
        assert_eq!(some(0), [""; 0]);
        assert_eq!(fit(std::iter::repeat_n("a", 99), 99).len(), SHOWN);
    }

    /// A long text is cut into pages that hold all of it, at a blank line where there is one, and
    /// never inside a character.
    #[test]
    fn a_long_text_is_cut_into_pages() {
        assert_eq!(cut(""), [""; 0]);
        assert_eq!(cut("abc\n"), ["abc\n"]);
        let line = "a line of a long text\n".repeat(150);
        let pages = [&line, "\n", &line, "\n", &line].concat();
        let pages = cut(&pages);
        assert_eq!(pages.len(), 3);
        assert!(pages[0].ends_with("\n\n") && pages[2] == line);
        let long = "\u{e9}".repeat(PAGE);
        let pages = cut(&long);
        assert!(pages.iter().all(|p| p.len() <= PAGE) && pages.concat() == long);
    }
}
