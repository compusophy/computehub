//! Where a text is being read: what is remembered of its words, lines and brackets, and where
//! each began, so that a run of bytes can be taken back to a word's or a line's beginning.

/// One more thing seen, into a hash.
#[inline]
pub fn mix(h: u64, v: u64) -> u64 {
    let x = (h ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^ (x >> 29)
}

/// Whether `b` is a byte of a word.
pub fn wordy(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// No such place.
pub const NONE: usize = usize::MAX;

/// The innermost brackets remembered.
const DEEP: usize = 8;

#[derive(Clone, Debug)]
pub struct Scan {
    /// The place of the next byte.
    pub at: usize,
    pub in_word: bool,
    /// The word being written (a hash), and its length; the word before; what stood between.
    pub word: u64,
    pub word_len: u32,
    pub prev: u64,
    pub gap: u64,
    /// The line's first word, where the line began, the line above and its length.
    pub first: u64,
    pub line: usize,
    pub above: usize,
    pub above_len: usize,
    /// How far the line and the line above are indented; whether the line is blank so far.
    pub indent: u32,
    pub indent_above: u32,
    pub blank: bool,
    /// Brackets open; within a string; within a comment.
    pub depth: u32,
    pub quote: bool,
    pub comment: bool,
    /// The line's last byte that is not blank, and the line above's.
    pub tail: u8,
    pub tail_above: u8,
    /// The marks of the line so far, and its shape (its marks and its words' kinds).
    pub marks: u64,
    pub shape: u64,
    digits: bool,
    /// The word before each bracket open (the innermost [`DEEP`]), and the commas since.
    pub callee: [u64; DEEP],
    pub commas: [u8; DEEP],
    last_word: u64,
    /// Where the word being written began, the word before it, the one before that; where the
    /// run of other bytes being written began; where each bracket open stands.
    pub word_start: usize,
    pub prev_start: usize,
    pub prev2_start: usize,
    pub gap_start: usize,
    pub open_at: [usize; DEEP],
}

impl Scan {
    /// At a text's beginning.
    pub fn start() -> Scan {
        Scan {
            at: 0,
            in_word: false,
            word: 0,
            word_len: 0,
            prev: 0,
            gap: 0,
            first: 0,
            line: 0,
            above: 0,
            above_len: 0,
            indent: 0,
            indent_above: 0,
            blank: true,
            depth: 0,
            quote: false,
            comment: false,
            tail: 0,
            tail_above: 0,
            marks: 0,
            shape: 0,
            digits: false,
            callee: [0; DEEP],
            commas: [0; DEEP],
            last_word: 0,
            word_start: NONE,
            prev_start: NONE,
            prev2_start: NONE,
            gap_start: 0,
            open_at: [NONE; DEEP],
        }
    }

    /// The byte at `self.at` of `t` is read.
    pub fn step(&mut self, t: &[u8]) {
        let b = t[self.at];
        if wordy(b) {
            if !self.in_word {
                self.in_word = true;
                self.word = 0x77;
                self.word_len = 0;
                self.digits = true;
                self.word_start = self.at;
            }
            self.digits &= b.is_ascii_digit();
            self.word_len += 1;
            self.word = mix(self.word, u64::from(b));
            self.blank = false;
            self.tail = b;
        } else {
            if self.in_word {
                self.in_word = false;
                self.prev = self.word;
                self.last_word = self.word;
                if self.first == 0 {
                    self.first = self.word;
                }
                self.word = 0;
                self.word_len = 0;
                self.gap = 0x99;
                self.shape = mix(self.shape, if self.digits { 1 } else { 2 });
                self.prev2_start = self.prev_start;
                self.prev_start = self.word_start;
                self.word_start = NONE;
                self.gap_start = self.at;
            }
            self.gap = mix(self.gap, u64::from(b));
            match b {
                b'\n' => {
                    self.above = self.line;
                    self.above_len = self.at - self.line;
                    self.line = self.at + 1;
                    self.first = 0;
                    self.quote = false;
                    self.comment = false;
                    self.indent_above = self.indent;
                    self.indent = 0;
                    self.blank = true;
                    self.tail_above = self.tail;
                    self.tail = 0;
                    self.marks = 0;
                    self.shape = 0;
                }
                b' ' | b'\t' => {
                    if self.blank {
                        self.indent += 1;
                    }
                }
                _ => {
                    self.blank = false;
                    self.tail = b;
                    if !self.comment {
                        self.bracket(t, b);
                    }
                    self.marks = mix(self.marks, u64::from(b));
                    self.shape = mix(self.shape, u64::from(b));
                }
            }
        }
        self.at += 1;
    }

    /// A mark outside a comment: strings, comments, brackets and commas.
    fn bracket(&mut self, t: &[u8], b: u8) {
        match b {
            b'"' => self.quote = !self.quote,
            b'/' if !self.quote && self.at > 0 && t[self.at - 1] == b'/' => self.comment = true,
            b'(' | b'[' | b'{' if !self.quote => {
                self.depth += 1;
                let at = (self.depth as usize).min(DEEP - 1);
                // The word right before it, if one stood there.
                let before = self.at > 0 && wordy(t[self.at - 1]);
                self.callee[at] = if before { self.last_word } else { u64::from(b) };
                self.commas[at] = 0;
                self.open_at[at] = self.at;
            }
            b')' | b']' | b'}' if !self.quote => self.depth = self.depth.saturating_sub(1),
            b',' if !self.quote => {
                let at = (self.depth as usize).min(DEEP - 1);
                self.commas[at] = self.commas[at].saturating_add(1);
            }
            _ => {}
        }
    }

    /// The word being written, or the run of marks and blanks being written.
    pub fn tok(&self) -> u64 {
        if self.in_word { mix(1, self.word) } else { mix(2, self.gap) }
    }

    /// Whether in a comment, a string or neither, and whether in a word: 6 states.
    pub fn state(&self) -> usize {
        (if self.comment { 2 } else { usize::from(self.quote) }) * 2 + usize::from(self.in_word)
    }
}
