//! What the code offers: how the line being written goes on.
//!
//! This device answers, with no model: [`recall`] over the applang it holds (the language's
//! example programs, the first programs of the public tape, which Studio is built with, the
//! apps in `/apps` and the person's own, and what the devices linked to it share that is near
//! the code ([`asked`])) and over the program as written so far. Where it is sure of what comes
//! next it says so, to the line's end; the desktop shows that faint after the caret, and Tab
//! types it. A device that holds more is sure more often, and one that holds nothing still
//! learns the program in front of it.
//!
//! Measured on later programs of the tape, a person writing them a key a byte (`docs/loom.md`,
//! "The keys a memory spares"): built as it is, with nothing of the person's, it spares 22 keys
//! in a hundred and 94 offers in a hundred are right; with the examples alone, 16 and 89.

use std::rc::Rc;

use coder::ai::HOME;
use recall::{Held, Recall};
use uiwire::{MAX_ASKED, MAX_OFFER, Offer};

use crate::Disk;

/// How sure it is of each byte it offers.
const SURE: f64 = 0.95;
/// The fewest bytes of an offer: a shorter one spares nothing worth a look.
const FEWEST: usize = 3;
/// The most bytes of apps it learns from (reading them takes a second or two a megabyte), and
/// the bytes before the caret it reads anew when the caret is somewhere else.
const HELD: usize = 512 << 10;
const BACK: usize = 2048;
/// The edits between two askings of what linked devices share: at the first, and again as the
/// code grows.
pub(crate) const ASK_EVERY: u32 = 64;

/// The tape's first programs, as `build.rs` cut them, and what parts two of them.
pub(crate) const TAPE: &str = include_str!(concat!(env!("OUT_DIR"), "/tape.txt"));
const BREAK: &str = "\n\u{c}\n";

/// The reading that offers: of what the device holds, and of the program up to the caret.
#[derive(Debug)]
pub(crate) struct Offers {
    recall: Recall,
    /// The program as far as it has been read: up to the caret of the last edit.
    read: String,
}

impl Offers {
    /// Learns from the examples, the tape's first programs, every app on `disk` but the one at
    /// `path` (which is the one being written) and what linked devices share of programs
    /// (`near`: a text of theirs that does not compile is not learned from).
    pub(crate) fn new(disk: &mut dyn Disk, path: &str, near: &[String]) -> Offers {
        let mut texts: Vec<String> = applang::SHOTS.iter().map(|s| s.1.to_string()).collect();
        texts.extend(TAPE.split(BREAK).filter(|p| !p.is_empty()).map(String::from));
        let mut room = HELD.saturating_sub(texts.iter().map(String::len).sum());
        let dirs = [[HOME, "/apps"].concat(), "/apps".to_string()];
        let files: Vec<String> = dirs.iter().flat_map(|d| disk.list(d)).collect();
        for file in files {
            if file == path || !file.ends_with(".app") {
                continue;
            }
            let Some(text) = disk.read(&file).ok().filter(|t| t.len() <= room) else { continue };
            room -= text.len();
            texts.push(text);
        }
        for text in near {
            if text.len() > room || texts.contains(text) || applang::compile(text).is_err() {
                continue;
            }
            room -= text.len();
            texts.push(text.clone());
        }
        let chunks: Vec<&[u8]> = texts.iter().map(String::as_bytes).collect();
        Offers { recall: Recall::new(Rc::new(Held::new(&chunks))), read: String::new() }
    }

    /// What to offer at byte `at` of `text`, where the caret stands after an edit: nothing,
    /// unless that is a line's end and it is sure of [`FEWEST`] bytes or more.
    pub(crate) fn at(&mut self, text: &str, at: usize) -> Offer {
        let Some(before) = text.get(..at) else { return Offer::default() };
        // The person wrote on from where it had read: it reads what they wrote. Else it reads
        // again from a line's start a little way back.
        match before.strip_prefix(self.read.as_str()).filter(|more| more.len() <= BACK) {
            Some(more) => more.bytes().for_each(|b| self.recall.came(b)),
            None => {
                self.recall.end();
                let bytes = before.as_bytes();
                let far = bytes.len().saturating_sub(BACK);
                let line = bytes[far..].iter().position(|b| *b == b'\n').map_or(0, |i| i + 1);
                let from = if far == 0 { 0 } else { far + line };
                bytes[from..].iter().for_each(|b| self.recall.came(*b));
            }
        }
        self.read.clear();
        self.read.push_str(before);
        let rest = &text[at..];
        if !(rest.is_empty() || rest.starts_with('\n')) {
            return Offer::default();
        }
        let bytes: Vec<u8> = self.recall.offer(SURE, MAX_OFFER).iter().map(|o| o.0).collect();
        let line = bytes.split(|b| *b == b'\n').next().unwrap_or_default();
        let line = std::str::from_utf8(line).unwrap_or_default();
        let line = line.split(char::is_control).next().unwrap_or_default().trim_end();
        match line.len() >= FEWEST && u32::try_from(at).is_ok() {
            true => Offer { at: at as u32, text: line.into() },
            false => Offer::default(),
        }
    }
}

/// What linked devices are asked about: the end of the code, [`MAX_ASKED`] bytes at most.
pub(crate) fn asked(text: &str) -> &str {
    let mut from = text.len().saturating_sub(MAX_ASKED);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    text.get(from..).unwrap_or_default()
}

/// Where the caret stands after the edit that made `new` of `old`: past what was typed, or
/// where something was taken out. Where the text says it two ways (what was typed is like what
/// stands beside it), the one at a line's end is taken: only there is anything offered.
pub(crate) fn caret(old: &str, new: &str) -> usize {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let most = a.len().min(b.len());
    let front = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let back = a.iter().rev().zip(b.iter().rev()).take_while(|(x, y)| x == y).count().min(most);
    // By what they share before the edit, and by what they share after it.
    let by_front = front + b.len().saturating_sub(a.len());
    let by_back = b.len() - back;
    let ends = |at: usize| new.get(at..).is_some_and(|r| r.is_empty() || r.starts_with('\n'));
    if by_front != by_back && !ends(by_front) && ends(by_back) {
        by_back
    } else {
        by_front.min(b.len())
    }
}
