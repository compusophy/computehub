//! The text buffer behind `ui`'s code editor: the text, one caret and what is selected. Pure
//! data.

/// A text with one caret. Columns count chars, so they match a monospace
/// grid. Inserted text keeps `\n`, turns a tab into two spaces and drops
/// other control chars (`\r` too). What is selected runs from where the selection began to the
/// caret, either way round: a move takes its end along ([`Editor::select`], before one, says
/// whether a selection is kept or begun), and an edit takes its place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Editor {
    text: String,
    /// The caret's byte offset.
    at: usize,
    /// The column up and down aim for, kept across short lines.
    goal: usize,
    /// Where the selection began (the caret itself, or `None`: nothing is selected).
    anchor: Option<usize>,
}

impl Editor {
    /// A buffer holding `text`, the caret at its start.
    pub fn new(text: &str) -> Editor {
        let mut e = Editor::default();
        e.insert(text);
        e.set_caret(0, 0);
        e
    }

    pub fn text(&self) -> String {
        self.text.clone()
    }

    /// The text, lent.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The length of the text in bytes.
    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// The lines, without their `\n`: always at least one.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.split('\n')
    }

    pub fn line_count(&self) -> usize {
        self.lines().count()
    }

    /// The caret's place in the text, in bytes.
    pub fn at(&self) -> usize {
        self.at
    }

    /// The caret as (line, column), both from 0.
    pub fn caret(&self) -> (usize, usize) {
        let mut before = self.halves().0.split('\n');
        let col = before.next_back().map_or(0, |l| l.chars().count());
        (before.count(), col)
    }

    /// Puts the caret at (line, column), clamped into the text.
    pub fn set_caret(&mut self, line: usize, col: usize) {
        self.goal = col;
        self.move_to_line(line);
        self.goal = self.caret().1;
    }

    /// Moves to `line` (clamped), at the goal column or the line's end.
    pub fn move_to_line(&mut self, line: usize) {
        let line = line.min(self.line_count() - 1);
        let start: usize = self.lines().take(line).map(|l| l.len() + 1).sum();
        let l = self.text.get(start..).unwrap_or_default().split('\n').next().unwrap_or_default();
        self.at = start + l.char_indices().nth(self.goal).map_or(l.len(), |(i, _)| i);
    }

    /// Before a move of the caret: with `on` (Shift, or a drag) what is selected grows or
    /// shrinks with the move, from where it began (at the caret, if nothing was selected);
    /// without, nothing is selected.
    pub fn select(&mut self, on: bool) {
        self.anchor = if on { self.anchor.or(Some(self.at)) } else { None };
    }

    /// Selects the whole text, the caret at its end.
    pub fn select_all(&mut self) {
        (self.anchor, self.at) = (Some(0), self.text.len());
        self.goal = self.caret().1;
    }

    /// The bytes selected, from the first to past the last, if any are.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor.filter(|&a| a != self.at)?;
        Some((a.min(self.at), a.max(self.at)))
    }

    /// The text selected (none: empty).
    pub fn selected(&self) -> &str {
        self.selection().and_then(|(a, b)| self.text.get(a..b)).unwrap_or_default()
    }

    /// Removes what is selected, leaving the caret there; whether anything was.
    pub fn cut(&mut self) -> bool {
        let Some((a, b)) = self.selection() else {
            self.anchor = None;
            return false;
        };
        self.text.drain(a..b);
        (self.at, self.anchor) = (a, None);
        self.goal = self.caret().1;
        true
    }

    /// Inserts `text` at the caret, in place of what is selected, and puts the caret after it.
    pub fn insert(&mut self, text: &str) {
        let (mut clean, mut buf) = (String::with_capacity(text.len()), [0; 4]);
        for c in text.chars().filter(|&c| c == '\n' || c == '\t' || !c.is_control()) {
            clean.push_str(if c == '\t' { "  " } else { c.encode_utf8(&mut buf) });
        }
        self.cut();
        self.text.insert_str(self.at, &clean);
        self.at += clean.len();
        self.goal = self.caret().1;
    }

    /// Enter: breaks the line (in place of what is selected), the new one indented like the
    /// current line (its leading spaces up to the caret).
    pub fn newline(&mut self) {
        self.cut();
        let line = self.halves().0.split('\n').next_back().unwrap_or_default();
        let indent = line.bytes().take_while(|&b| b == b' ').count();
        self.insert(&(String::from("\n") + &" ".repeat(indent)));
    }

    /// The text before the caret and after it.
    fn halves(&self) -> (&str, &str) {
        self.text.split_at_checked(self.at).unwrap_or_default()
    }

    /// The char before the caret (`back`) or after it.
    fn next(&self, back: bool) -> Option<char> {
        match back {
            true => self.halves().0.chars().next_back(),
            false => self.halves().1.chars().next(),
        }
    }

    /// Moves the caret one char back (Left) or forward (Right), across lines.
    pub fn step(&mut self, back: bool) {
        let n = self.next(back).map_or(0, char::len_utf8);
        self.at = if back { self.at - n } else { self.at + n };
        self.goal = self.caret().1;
    }

    /// Left (`back`) or Right: a step, what is selected following it if `keep` (Shift); without,
    /// a selection ends and the caret goes to its start (Left) or its end, no further.
    pub fn arrow(&mut self, back: bool, keep: bool) {
        match self.selection().filter(|_| !keep) {
            Some((a, b)) => {
                (self.at, self.anchor) = (if back { a } else { b }, None);
                self.goal = self.caret().1;
            }
            None => {
                self.select(keep);
                self.step(back);
            }
        }
    }

    /// Deletes what is selected, else the char before the caret (`back`, Backspace) or after
    /// it (Delete); deleting a `\n` joins two lines.
    pub fn delete(&mut self, back: bool) {
        if self.cut() {
            return;
        }
        if let Some(c) = self.next(back) {
            self.at -= if back { c.len_utf8() } else { 0 };
            self.text.drain(self.at..self.at + c.len_utf8());
        }
        self.goal = self.caret().1;
    }
}
