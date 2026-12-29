//! [`Area`]: a multi-line input. Its text wraps to the box, which grows with it; the caret goes
//! where a press lands (under the last row: to the end), and Left, Right, Home and End move it,
//! Up and Down by the rows drawn. With Shift they select from where the caret was, as a drag does
//! from its press; what is typed takes the place of what is selected, and each edit can be undone
//! (a run of typing or of erasing at once).

use gfx::RectF;
use ui::{CODE_MAX, History, Key, RADIUS_SM, Sense, TextStyle, TextSystem, Ui, WidgetId, sem};

/// The box's least height, and its inset.
pub(crate) const MIN_H: f32 = 144.0;
const INSET: f32 = 13.0;
/// How far what is selected shows past a row it goes on from, in logical px.
const TAIL: f32 = 4.0;
/// The runs of edits that are one step to undo ([`History`]): typing, Backspace, Delete.
const TYPING: u8 = 1;
const BACK: u8 = 2;
const DELETE: u8 = 3;

/// An Area's text, its caret and its layout (see the module docs).
#[derive(Debug, Default)]
pub struct Area {
    pub text: String,
    /// The caret's byte offset in `text`, and the edits so far: the version of its Changes.
    pub at: usize,
    pub version: u32,
    /// Where what is selected began: it runs from there to the caret, either way round (the
    /// caret itself, or `None`: nothing is selected).
    anchor: Option<usize>,
    /// The text and caret before each of its last edits, and after those undone.
    past: History<(String, usize)>,
    /// Whether the next draw scrolls the caret into view, and the box's top in the content as
    /// last laid out.
    pub(crate) follow: bool,
    top: f32,
    /// For the next layout, which can measure: a press to put the caret under (from the box's
    /// corner), where the pointer was then dragged to, and rows to move it by.
    press: Option<(f32, f32)>,
    drag: Option<(f32, f32)>,
    rows: i32,
    /// As last laid out: each row's byte range, the caret's row and x, a row's height; and the
    /// box as last drawn.
    spans: Vec<(usize, usize)>,
    row: usize,
    x: f32,
    lh: f32,
    well: RectF,
}

impl Area {
    /// An Area holding `text`, the caret at its end.
    pub fn new(text: &str) -> Area {
        Area { text: text.into(), at: text.len(), ..Area::default() }
    }

    /// Takes `text` from a frame (no one is editing it); a new text puts the caret at its end,
    /// with nothing selected and nothing to undo.
    pub fn set(&mut self, text: &str) {
        if self.text != text {
            (self.text, self.at, self.anchor) = (text.into(), text.len(), None);
            self.past.clear();
        }
    }

    /// The bytes selected, from the first to past the last, if any are.
    fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor.filter(|&a| a != self.at)?;
        Some((a.min(self.at), a.max(self.at)))
    }

    /// The text selected (none: empty).
    pub fn selected(&self) -> &str {
        self.selection().and_then(|(a, b)| self.text.get(a..b)).unwrap_or_default()
    }

    /// Selects the whole text, the caret at its end.
    pub fn select_all(&mut self) {
        (self.anchor, self.at) = (Some(0), self.text.len());
        self.edited(false);
    }

    /// The text is about to change by an edit of `run`: a step to undo.
    fn step(&mut self, run: u8) {
        self.past.edit(run, || ((self.text.clone(), self.at), self.text.len()));
    }

    /// Removes what is selected (a step to undo, or one more of `run`), the caret left there;
    /// whether anything was.
    fn remove(&mut self, run: u8) -> bool {
        let picked = self.selection();
        if let Some((a, b)) = picked {
            self.step(run);
            self.text.drain(a..b);
            self.at = a;
        }
        self.anchor = None;
        picked.is_some()
    }

    /// Removes what is selected (a cut); whether anything was.
    pub fn cut(&mut self) -> bool {
        let cut = self.remove(0);
        self.edited(cut)
    }

    /// Inserts `s` at the caret, in place of what is selected (new lines kept, other controls
    /// dropped), up to [`CODE_MAX`] bytes in all; whether the text changed. A char at a time is
    /// typing, one step to undo up to a space or a line break.
    pub fn insert(&mut self, s: &str) -> bool {
        let (mut clean, mut n) = (String::new(), 0);
        let kept = self.text.len() - self.selected().len();
        for c in s.chars().filter(|&c| c == '\n' || !c.is_control()) {
            if kept + clean.len() + c.len_utf8() > CODE_MAX {
                break;
            }
            clean.push(c);
            n += 1;
        }
        if clean.is_empty() {
            return self.edited(false);
        }
        let run = if n == 1 { TYPING } else { 0 };
        if !self.remove(run) {
            self.step(run);
        }
        self.text.insert_str(self.at, &clean);
        self.at += clean.len();
        self.edited(true);
        // A space or a line break ends a run of typing.
        if clean.ends_with([' ', '\n']) {
            self.past.end_run();
        }
        true
    }

    /// The caret moved, and the text changed if `changed` (one more version); returns that.
    /// A move ends a run of typing or erasing.
    fn edited(&mut self, changed: bool) -> bool {
        self.version = self.version.wrapping_add(u32::from(changed));
        self.follow = true;
        if !changed {
            self.past.end_run();
        }
        changed
    }

    /// The char boundary next to the caret, before it (`back`) or after it (or the caret, at an
    /// end).
    fn next(&self, back: bool) -> usize {
        let (t, mut i) = (&self.text, self.at);
        while (back && i > 0) || (!back && i < t.len()) {
            i = if back { i - 1 } else { i + 1 };
            if t.is_char_boundary(i) {
                break;
            }
        }
        i
    }

    /// A key: whether it changed the text, for one an Area takes (Enter is a new line); `None`
    /// for the others. A move with `shift` selects from where the caret was; without, nothing
    /// is selected (Left and Right then go to that end of what was, no further).
    pub fn key(&mut self, key: Key, shift: bool) -> Option<bool> {
        // The caret's line, by bytes: `\n` is never inside a char.
        let (t, at) = (self.text.as_bytes(), self.at);
        let start = t[..at].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        let end = t[at..].iter().position(|&b| b == b'\n').map_or(t.len(), |i| at + i);
        let ends = self.selection().filter(|_| !shift);
        match key {
            Key::Enter => return Some(self.insert("\n")),
            Key::Backspace | Key::Delete => {
                let (back, run) =
                    if key == Key::Backspace { (true, BACK) } else { (false, DELETE) };
                if self.remove(0) {
                    return Some(self.edited(true));
                }
                let from = self.next(back).min(at);
                let gone = from < self.text.len() && (!back || from < at);
                if gone {
                    self.step(run);
                    self.at = from;
                    self.text.drain(from..self.next(false));
                }
                return Some(self.edited(gone));
            }
            Key::Left | Key::Right => {
                let back = key == Key::Left;
                self.at = ends.map_or(self.next(back), |(a, b)| if back { a } else { b });
            }
            Key::Home => self.at = start,
            Key::End => self.at = end,
            Key::Up | Key::Down => self.rows += if key == Key::Up { -1 } else { 1 },
            _ => return None,
        }
        self.anchor = if shift { self.anchor.or(Some(at)) } else { None };
        Some(self.edited(false))
    }

    /// Undoes the last edit (a run of typing or of erasing at once), the caret as it was before
    /// it; whether there was one. An edit as any other: one more version.
    pub fn undo(&mut self) -> bool {
        self.back(false)
    }

    /// Does the last edit undone again; whether there was one.
    pub fn redo(&mut self) -> bool {
        self.back(true)
    }

    fn back(&mut self, redo: bool) -> bool {
        let bytes = self.text.len();
        let mut now = (std::mem::take(&mut self.text), self.at);
        let done = match redo {
            true => self.past.redo(&mut now, bytes),
            false => self.past.undo(&mut now, bytes),
        };
        (self.text, self.at) = now;
        self.anchor = None;
        self.edited(done)
    }

    /// A press at `(x, y)`, where the box was last drawn: the caret goes there at the next layout,
    /// and nothing is selected.
    pub fn click(&mut self, x: f32, y: f32) {
        (self.press, self.drag) = (Some((x - self.well.x, y - self.well.y)), None);
        self.anchor = None;
        self.past.end_run();
    }

    /// The pointer, held since a press, is at `(x, y)`: the caret goes there at the next layout,
    /// and what lies between it and the press is selected.
    pub fn drag(&mut self, x: f32, y: f32) {
        self.drag = Some((x - self.well.x, y - self.well.y));
        self.past.end_run();
    }

    /// Wraps the text in `style` to a box `w` wide at `top` in the content, placing the caret
    /// where a press, a drag or a move by rows asks; the box's height.
    pub(crate) fn layout(
        &mut self,
        ts: &mut TextSystem,
        style: TextStyle,
        w: f32,
        top: f32,
    ) -> f32 {
        let lh = ts.line_height(style);
        let text = self.text.as_str();
        // Each row's byte range: where its slice lies in the text.
        let mut spans = Vec::new();
        for r in ts.wrap(text, style, w - 2.0 * INSET) {
            let at = r.as_ptr() as usize - text.as_ptr() as usize;
            spans.push((at, at + r.len()));
        }
        let x_of = |ts: &mut TextSystem, row: usize, at: usize| {
            ts.measure(text.get(spans[row].0..at.max(spans[row].0)).unwrap_or_default(), style)
        };
        let row_of = |at: usize| spans.iter().rposition(|s| s.0 <= at).unwrap_or(0);
        // The char boundary nearest a point, `r` rows down and `x` across; under the last row,
        // the end.
        let near = |ts: &mut TextSystem, r: f32, x: f32| {
            let row = (r.max(0.0) as usize).min(spans.len() - 1);
            let ((s, e), below) = (spans[row], r >= spans.len() as f32);
            let mut best = (f32::MAX, if below { e } else { s });
            for i in (s..=e).filter(|&i| !below && text.is_char_boundary(i)) {
                let gap = (ts.measure(text.get(s..i).unwrap_or_default(), style) - x).abs();
                if gap < best.0 {
                    best = (gap, i);
                }
            }
            best.1
        };
        // A press, then where it was dragged to (selecting from the press); else a move by rows.
        let (press, drag, rows) =
            (self.press.take(), self.drag.take(), std::mem::take(&mut self.rows));
        let pressed = press.is_some() || drag.is_some();
        for ((px, py), select) in
            press.map(|p| (p, false)).into_iter().chain(drag.map(|p| (p, true)))
        {
            self.anchor = if select { self.anchor.or(Some(self.at)) } else { None };
            (self.at, self.follow) = (near(ts, (py - INSET) / lh, px - INSET), true);
        }
        if rows != 0 && !pressed {
            let row = row_of(self.at);
            let x = x_of(ts, row, self.at);
            (self.at, self.follow) = (near(ts, row as f32 + rows as f32 + 0.5, x), true);
        }
        let row = row_of(self.at);
        self.x = x_of(ts, row, self.at);
        (self.spans, self.row, self.lh, self.top) = (spans, row, lh, top);
        (self.spans.len() as f32 * lh + 2.0 * INSET).max(MIN_H).round()
    }

    /// The caret's row in the content, with the inset around it, as last laid out.
    pub(crate) fn caret_band(&self) -> (f32, f32) {
        let y = self.top + INSET + self.row as f32 * self.lh;
        (y - INSET, y + self.lh + INSET)
    }

    /// The box in `r` as last laid out: its rows (or `hint`), what is selected under them when
    /// it has the keyboard (`focus`), the focus ring and caret when the window has it too; a
    /// [`Sense::Text`] hit, marked a text field holding its text.
    pub(crate) fn draw(
        &mut self,
        ui: &mut Ui<'_>,
        id: WidgetId,
        r: RectF,
        focus: bool,
        hint: &str,
    ) {
        let (t, style) = (ui.theme(), ui.theme().body());
        self.well = r;
        ui.fill(r, RADIUS_SM, t.surface_lo);
        let picked = self.selection().filter(|_| focus);
        let focus = focus && ui.state().focused;
        if focus {
            let (halo, wide) = (t.accent.with_alpha(t.selection.3 / 2), ui.px(3.0));
            ui.border(r.inset(-wide), RADIUS_SM + wide, wide, halo);
            let ring = ui.px(1.5);
            ui.border(r, RADIUS_SM, ring, t.accent);
        } else {
            let line = ui.px(1.0);
            ui.border(r, RADIUS_SM, line, t.border);
        }
        let ts = ui.text_system();
        let (a, d) = (ts.ascent(style), ts.descent(style));
        let base = ts.snap((self.lh - a - d) / 2.0 + a);
        let (tx, ty) = (r.x + INSET, r.y + INSET);
        if self.text.is_empty() {
            ui.text(tx, ty + base, hint, style.with_color(t.text_dim));
        }
        for (i, &(s, e)) in self.spans.iter().enumerate() {
            let top = ty + i as f32 * self.lh;
            let y = ui.text_system().snap(top);
            // What of the row is selected, a little more where the selection goes on past it:
            // a band from the row's own top to the next one's, so the bands meet.
            if let Some((a, b)) = picked.filter(|&(a, b)| a <= e && b > s) {
                let x = |ui: &mut Ui<'_>, to: usize| {
                    let before = self.text.get(s..to.max(s).min(e)).unwrap_or_default();
                    ui.text_system().measure(before, style)
                };
                let (x0, x1) = (x(ui, a), x(ui, b) + if b > e { TAIL } else { 0.0 });
                let band = ui.snapped(RectF::new(tx + x0, top, x1 - x0, self.lh));
                ui.fill(band, 0.0, t.selection);
            }
            ui.text(tx, y + base, self.text.get(s..e).unwrap_or_default(), style);
        }
        if focus {
            let (y, w) = (ty + self.row as f32 * self.lh + base - a, ui.px(1.5));
            let caret = ui.snapped(RectF::new(tx + self.x, y, w, a + d));
            ui.fill(RectF { w, ..caret }, 0.0, t.accent);
        }
        ui.hit(id, r, Sense::Text);
        // Whole, as a one-line field's is: what the screen the AI reads keeps of it is the
        // host's to bound, which says so where it cut (a cut made here would show as none).
        let flags = if focus { sem::FOCUSED } else { 0 };
        ui.mark(id, sem::TEXTBOX, flags, &self.text);
    }
}
