//! The code editor widget: text its owner edits in an [`Editor`], drawn in Mono with a line-number
//! gutter, a caret, what is selected and highlight spans in the theme's colors.

use gfx::RectF;
use text::{Editor, History};

use crate::theme::mix;
use crate::{Key, RADIUS_SM, Sense, Ui, WidgetId};

/// The runs of edits that are one step to undo ([`History`]): typing, Backspace, Delete.
const TYPING: u8 = 1;
const BACK: u8 = 2;
const DELETE: u8 = 3;

/// The most bytes of text a [`Code`] takes: an edit that grows it past this
/// is refused, so the whole text fits in one 64 KiB message.
pub const CODE_MAX: usize = 65_000;
/// Space between the well and its text.
const INSET: f32 = 6.0;

/// A highlighted byte range of a [`Code`]'s text: start, length and class (0 plain, 1 keyword, 2
/// string, 3 number, 4 comment, 5 name, 6 punctuation, 7 error, underlined).
pub type Span = (u32, u32, u8);
/// A colored byte range of one line: start, end and class.
type Run = (usize, usize, u8);

/// Where the last frame put the text: the well, the first cell's corner, a
/// cell and a row, and how many whole rows fit (at least one).
#[derive(Clone, Copy, Debug)]
struct Geo {
    well: RectF,
    text: RectF,
    cell: f32,
    row: f32,
    rows: usize,
}

/// A multi-line code editor. Arrows, Home, End, Page Up and Down move the caret, and with Shift
/// select from where it was; Enter keeps the indent, Tab types two spaces; a press places the
/// caret, a drag selects from there, and the wheel scrolls whole rows, taking the caret along.
/// Its owner may offer how the text goes on ([`Code::set_offer`]): shown faint after the caret,
/// and Tab, or a press on it, types it. What is typed or pasted takes the place of what is selected. Each edit adds
/// one to `version`
/// and can be undone ([`Code::undo`]: an edit too), a run of typing or of erasing at once. Spans
/// color the text they were set for: after an edit, each line keeps its colors while its text is
/// unchanged.
#[derive(Clone, Debug, Default)]
pub struct Code {
    pub ed: Editor,
    /// Edits so far, or the version the text was last set at.
    pub version: u32,
    /// The first line and column in view.
    pub top: usize,
    left: usize,
    /// Wheel pixels not yet a whole row.
    wheel: f32,
    geo: Option<Geo>,
    /// Each line of the text the spans were set for, with its runs.
    marks: Vec<(String, Vec<Run>)>,
    /// The editor before each of its last edits, and after those undone.
    past: History<Editor>,
    /// What its owner would go on with, and the byte of the text it is for.
    offer: (usize, String),
}

impl Code {
    /// An editor holding `text` at `version`, the caret at its start.
    pub fn new(text: &str, version: u32) -> Code {
        Code { ed: Editor::new(text), version, ..Code::default() }
    }

    /// Replaces the text at `version`; the caret stays where it still fits. Another text has
    /// nothing to undo.
    pub fn set_text(&mut self, text: &str, version: u32) {
        let (line, col) = self.ed.caret();
        if self.ed.as_str() != text {
            self.past.clear();
        }
        (self.ed, self.version) = (Editor::new(text), version);
        self.ed.set_caret(line, col);
        self.offer.1.clear();
    }

    /// What the owner would go on with at byte `at` of the text as it stands (nothing: none).
    /// Any edit withdraws it.
    pub fn set_offer(&mut self, at: usize, text: &str) {
        self.offer.0 = at;
        self.offer.1.clear();
        self.offer.1.push_str(text);
    }

    /// The offer, while it shows: the caret is where it is for, at a line's end, and nothing is
    /// selected.
    pub fn offered(&self) -> Option<&str> {
        let (at, text) = (self.offer.0, &self.offer.1);
        let rest = self.ed.as_str().get(at..).filter(|_| self.ed.at() == at)?;
        let shows = !text.is_empty() && self.ed.selection().is_none();
        (shows && (rest.is_empty() || rest.starts_with('\n'))).then_some(text)
    }

    /// Colors the current text with `spans`, in order and apart.
    pub fn set_spans(&mut self, spans: &[Span]) {
        let (mut at, mut k) = (0, 0);
        self.marks.clear();
        for line in self.ed.lines() {
            let (end, mut runs) = (at + line.len(), Vec::new());
            while let Some(&(s, n, class)) = spans.get(k).filter(|s| s.0 as usize <= end) {
                let (s, e) = (s as usize, (s as usize).saturating_add(n as usize));
                if e.min(end) > s.max(at) {
                    runs.push((s.max(at) - at, e.min(end) - at, class));
                }
                // A span that goes on past the line's `\n` colors the next too.
                if e > end + 1 {
                    break;
                }
                k += 1;
            }
            self.marks.push((line.to_string(), runs));
            at = end + 1;
        }
    }

    /// Types `s` at the caret, in place of what is selected; whether the text changed. A char
    /// at a time is typing, one step to undo up to a space or a line break.
    pub fn insert(&mut self, s: &str) -> bool {
        let mut chars = s.chars();
        let typed = chars.next().filter(|_| chars.next().is_none());
        let edited = self.edit(if typed.is_some() { TYPING } else { 0 }, |ed| ed.insert(s));
        if matches!(typed, Some(' ' | '\n' | '\t')) {
            self.past.end_run();
        }
        edited
    }

    /// An editing or caret key: `Some(true)` if it changed the text, `Some(false)` if it only
    /// moved the caret (selecting from where it was, with `shift`), `None` if it is not one
    /// (and then nothing changes: a run of typing goes on through its keys).
    pub fn key(&mut self, key: Key, shift: bool) -> Option<bool> {
        let (line, page) = (self.ed.caret().0, self.geo.map_or(20, |g| g.rows));
        let last = self.ed.line_count() - 1;
        // Tab types what is offered, or two spaces.
        let tab = self.offered().map_or_else(|| String::from("  "), String::from);
        let run = match key {
            Key::Enter | Key::Tab => TYPING,
            Key::Backspace => BACK,
            Key::Delete => DELETE,
            Key::Left | Key::Right | Key::Up | Key::Down => 0,
            Key::Home | Key::End | Key::PageUp | Key::PageDown => 0,
            _ => return None,
        };
        let edited = self.edit(run, |ed| match key {
            Key::Enter => ed.newline(),
            Key::Tab => ed.insert(&tab),
            Key::Backspace | Key::Delete => ed.delete(key == Key::Backspace),
            Key::Left | Key::Right => ed.arrow(key == Key::Left, shift),
            _ => {
                ed.select(shift);
                match key {
                    Key::Up if line > 0 => ed.move_to_line(line - 1),
                    Key::Down if line < last => ed.move_to_line(line + 1),
                    // On the first line Up goes to its start, on the last Down to its end.
                    Key::Home | Key::Up => ed.set_caret(line, 0),
                    Key::End | Key::Down => ed.set_caret(line, usize::MAX),
                    Key::PageUp => ed.move_to_line(line.saturating_sub(page)),
                    _ => ed.move_to_line(line + page),
                }
            }
        });
        // A line break ends a run of typing, as a space does.
        if run == TYPING {
            self.past.end_run();
        }
        Some(edited)
    }

    /// Does `f` to the text, undone if it grew past [`CODE_MAX`]; whether the text changed
    /// (then `version` moves on, and it is a step to undo, or one more of its `run`). Anything
    /// else ends a run.
    fn edit(&mut self, run: u8, f: impl FnOnce(&mut Editor)) -> bool {
        let before = self.ed.clone();
        f(&mut self.ed);
        if self.ed.len() > CODE_MAX.max(before.len()) {
            self.ed = before;
            return false;
        }
        let edited = self.ed.as_str() != before.as_str();
        self.version = self.version.wrapping_add(u32::from(edited));
        match edited {
            true => {
                self.offer.1.clear();
                let bytes = before.len();
                self.past.edit(run, || (before, bytes));
            }
            false => self.past.end_run(),
        }
        edited
    }

    /// Selects the whole text.
    pub fn select_all(&mut self) {
        self.ed.select_all();
        self.past.end_run();
    }

    /// The text selected (none: empty).
    pub fn selected(&self) -> &str {
        self.ed.selected()
    }

    /// Removes what is selected; whether anything was.
    pub fn cut(&mut self) -> bool {
        self.edit(0, |ed| _ = ed.cut())
    }

    /// Undoes the last edit (a run of typing or of erasing at once), the caret and what was
    /// selected as they were before it; whether there was one. An edit as any other: `version`
    /// moves on.
    pub fn undo(&mut self) -> bool {
        let bytes = self.ed.len();
        let done = self.past.undo(&mut self.ed, bytes);
        self.version = self.version.wrapping_add(u32::from(done));
        self.offer.1.clear();
        done
    }

    /// Does the last edit undone again; whether there was one.
    pub fn redo(&mut self) -> bool {
        let bytes = self.ed.len();
        let done = self.past.redo(&mut self.ed, bytes);
        self.version = self.version.wrapping_add(u32::from(done));
        self.offer.1.clear();
        done
    }

    /// Whether the last frame drew the editor over `(x, y)`.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        self.geo.is_some_and(|g| g.well.contains(x, y))
    }

    /// A press at `(x, y)` (in the frame's coordinates) puts the caret at the
    /// nearest char boundary, clamped into the text; nothing is selected. A press on what is
    /// offered types it instead (a phone has no Tab): whether it did, an edit as any other.
    pub fn click(&mut self, x: f32, y: f32) -> bool {
        if self.on_offer(x, y) {
            let offer = self.offered().map(String::from).unwrap_or_default();
            return self.edit(0, |ed| ed.insert(&offer));
        }
        self.point(x, y, false);
        false
    }

    /// Whether `(x, y)` is on what is offered, where the last frame drew it.
    fn on_offer(&self, x: f32, y: f32) -> bool {
        let (Some(g), Some(offer)) = (self.geo, self.offered()) else { return false };
        let (line, col) = self.ed.caret();
        let (Some(row), Some(col)) = (line.checked_sub(self.top), col.checked_sub(self.left))
        else {
            return false;
        };
        let (x0, y0) = (g.text.x + col as f32 * g.cell, g.text.y + row as f32 * g.row);
        let wide = offer.chars().count() as f32 * g.cell;
        x >= x0 && x < x0 + wide && y >= y0 && y < y0 + g.row
    }

    /// The pointer, held since a press, is at `(x, y)`: the caret goes there, and what lies
    /// between it and the press is selected. Whether the caret moved.
    pub fn drag(&mut self, x: f32, y: f32) -> bool {
        let was = self.ed.caret();
        self.point(x, y, true);
        self.ed.caret() != was
    }

    /// The caret to the char boundary nearest `(x, y)`, selecting from where it was if `select`.
    fn point(&mut self, x: f32, y: f32, select: bool) {
        if let Some(g) = self.geo {
            // `as` saturates, and NaN (a NaN point) becomes 0.
            let col = ((x - g.text.x + self.left as f32 * g.cell) / g.cell).round().max(0.0);
            let line = ((y - g.text.y + self.top as f32 * g.row) / g.row).max(0.0);
            self.ed.select(select);
            self.ed.set_caret(line as usize, col as usize);
            self.past.end_run();
        }
    }

    /// The wheel: whole rows, the caret kept on a row in view; whether it moved.
    pub fn wheel(&mut self, dy: f32) -> bool {
        let Some(g) = self.geo.filter(|_| dy.is_finite()) else { return false };
        self.wheel += dy;
        let steps = (self.wheel / g.row).trunc();
        self.wheel -= steps * g.row;
        let max = self.ed.line_count().saturating_sub(g.rows) as f32;
        let top = (self.top as f32 + steps).max(0.0).min(max) as usize;
        if top == self.top {
            return false;
        }
        self.top = top;
        // A caret the view leaves behind comes along, and then nothing is selected.
        let line = self.ed.caret().0.max(top).min(top + g.rows - 1);
        if line != self.ed.caret().0 {
            self.ed.select(false);
        }
        self.ed.move_to_line(line);
        self.past.end_run();
        true
    }

    /// The runs of line `i` (`line`) of `count`: from the marks of the same
    /// line, or of the line as far from the end, while its text is the same.
    pub(crate) fn runs(&self, i: usize, count: usize, line: &str) -> &[Run] {
        let shift = self.marks.len() as isize - count as isize;
        let same = |j: Option<usize>| j.and_then(|j| self.marks.get(j)).filter(|m| m.0 == line);
        same(Some(i)).or_else(|| same(i.checked_add_signed(shift))).map_or(&[], |m| &m.1)
    }

    /// Draws the editor filling `rect`: a well, the gutter (with `numbers`), the colored text, and
    /// if `focus` what is selected (under the text, a cell more where it takes in a line's end)
    /// and the caret; a [`Sense::Text`] hit for `id`. Scrolls to keep the caret in view.
    pub fn draw(&mut self, ui: &mut Ui<'_>, id: WidgetId, rect: RectF, numbers: bool, focus: bool) {
        let (t, line_px, mono) = (ui.theme(), ui.px(1.0), ui.theme().mono());
        let ts = ui.text_system();
        let (row, asc, cell) = (ts.line_height(mono), ts.ascent(mono), ts.cell_width(mono.size));
        let count = self.ed.line_count();
        let gutter = if numbers { (count.max(10).ilog10() + 3) as f32 * cell } else { INSET };
        let (w, h) = (rect.w - gutter - INSET, rect.h - 2.0 * INSET);
        let text = RectF::new(rect.x + gutter, rect.y + INSET, w.max(cell), h.max(row));
        let (rows, cols) = (((text.h / row) as usize).max(1), ((text.w / cell) as usize).max(1));
        self.geo = Some(Geo { well: rect, text, cell, row, rows });
        let (cl, cc) = self.ed.caret();
        // max then min, as clamp (rows and cols are at least 1) without its panic's formatting.
        self.top = self.top.max((cl + 1).saturating_sub(rows)).min(cl);
        self.left = self.left.max((cc + 1).saturating_sub(cols)).min(cc);
        ui.fill(rect, RADIUS_SM, t.surface_lo);
        ui.push_clip(rect);
        if numbers {
            let sep = ui.text_system().snap(text.x - 0.625 * cell);
            ui.fill(RectF::new(sep, rect.y, line_px, rect.h), 0.0, t.border);
        }
        // Each class's ink. Plain code is a shade softer than body text, so
        // keywords stand out even where the accent is white.
        let plain = mix(t.text, t.text_dim, 0.2);
        let inks = [plain, t.accent, t.ansi[2], t.ansi[3], t.text_faint, t.text, t.text_dim];
        // What is selected, and the byte the next line drawn starts at.
        let (picked, left) = (self.ed.selection().filter(|_| focus), self.left);
        let mut from: usize = self.ed.lines().take(self.top).map(|l| l.len() + 1).sum();
        for (i, line) in self.ed.lines().enumerate().skip(self.top).take(rows + 1) {
            let (y, lit) = (text.y + (i - self.top) as f32 * row, i == cl && focus);
            let base = ui.text_system().snap(y + asc);
            if lit {
                let band = RectF::new(rect.x + line_px, y, rect.w - 2.0 * line_px, row);
                ui.fill(band, 0.0, t.surface_hi);
            }
            let (s, e) = (from, from + line.len());
            from = e + 1;
            if let Some((a, b)) = picked.filter(|&(a, b)| a <= e && b > s) {
                let col = |at: usize| line.get(..at - s).map_or(0, |l| l.chars().count());
                let (c0, c1) = (col(a.max(s)).max(left), col(b.min(e)) + usize::from(b > e));
                if c1 > c0 {
                    let x = text.x + (c0 - left) as f32 * cell;
                    let band = ui.snapped(RectF::new(x, y, (c1 - c0) as f32 * cell, row));
                    ui.fill(band, 0.0, t.selection);
                }
            }
            if numbers {
                let mut num = String::new();
                push_num(&mut num, i + 1);
                let nx = text.x - 1.25 * cell - ui.text_system().measure(&num, mono);
                let dim = mono.with_color(if lit { t.text_dim } else { t.text_faint });
                ui.text(nx, base, &num, dim);
            }
            let runs = self.runs(i, count, line);
            for (k, (at, c)) in line.char_indices().skip(self.left).take(cols + 1).enumerate() {
                let x = text.x + k as f32 * cell;
                let class = runs.iter().rfind(|r| (r.0..r.1).contains(&at)).map_or(0, |r| r.2);
                if class == 7 {
                    ui.fill(RectF::new(x, base + 2.0 * line_px, cell, line_px), 0.0, t.danger);
                }
                if c != ' ' {
                    let style = mono.with_color(*inks.get(usize::from(class)).unwrap_or(&plain));
                    ui.text(x, base, c.encode_utf8(&mut [0; 4]), style);
                }
            }
        }
        // What is offered, faint, from the caret to its line's end.
        if let Some(offer) = self.offered().filter(|_| focus) {
            let base = ui.text_system().snap(text.y + (cl - self.top) as f32 * row + asc);
            let room = (cols + 1).saturating_sub(cc - self.left);
            for (k, c) in offer.chars().take(room).enumerate().filter(|c| c.1 != ' ') {
                let x = text.x + (cc - self.left + k) as f32 * cell;
                ui.text(x, base, c.encode_utf8(&mut [0; 4]), mono.with_color(t.text_faint));
            }
        }
        // The clamps above keep the caret in view.
        if focus {
            let w = ui.px(2.0);
            let x = ui.text_system().snap(text.x + (cc - self.left) as f32 * cell - w / 2.0);
            let y = text.y + (cl - self.top) as f32 * row;
            let color = if ui.state().focused { t.accent } else { t.text_faint };
            ui.fill(RectF::new(x, y, w, row), 0.0, color);
        }
        ui.pop_clip();
        ui.border(rect, RADIUS_SM, line_px, t.border);
        ui.hit(id, rect, Sense::Text);
    }
}

/// Appends `n` in decimal (no `format!` in shipped code).
pub fn push_num(out: &mut String, n: usize) {
    if n >= 10 {
        push_num(out, n / 10);
    }
    out.push(char::from(b'0' + (n % 10) as u8));
}
