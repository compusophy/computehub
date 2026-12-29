//! Copying out of a window, and the chords that edit its text ([`Edit`]). The focused Input, Code
//! or Area takes such a chord: what it copied or cut goes to the clipboard ([`Cx::copy`]), and
//! an edit (a cut, an undo) to the program as any other. A copy with nothing there to copy (no
//! field has the keyboard, or nothing is selected in it) copies all the text the window shows
//! ([`Cx::copy_shown`]). A Terminal's screen is selected here, by a press and a drag over its
//! cells, its program none the wiser ([`ui::screen::Picked`]): Ctrl+Shift+C or Cmd+C copies the
//! cells selected (with none, the whole screen), and so does Ctrl+C while any are, which is then
//! no interrupt and ends the selection; a key or text that goes to the shell, a new press, or a
//! frame with other text under it ends it too.

use ui::screen::{self, Picked};
use ui::{AppEvent, Cx};
use uiview::Edit;
use uiwire::Node;

use super::Remote;

/// Whether `picked` holds a cell.
fn holds(picked: Option<Picked>) -> bool {
    picked.is_some_and(|[a, b]| a != b)
}

impl Remote {
    /// An editing chord: whether to redraw, or `None` if it is not the window's (no field has
    /// the keyboard, and it is no copy), so the program's as any chord.
    pub(super) fn edit(&mut self, edit: Edit, cx: &mut Cx<'_>) -> Option<bool> {
        let id = self.texts.focus;
        let did = self.texts.edit(edit);
        match did.as_ref().and_then(|d| d.1.as_deref()) {
            Some(text) => cx.copy(text),
            None if edit == Edit::Copy => cx.copy_shown(),
            None => {}
        }
        match did {
            Some((true, _)) => Some(self.changed(id, cx)),
            Some(_) => Some(true),
            None => (edit == Edit::Copy).then_some(false),
        }
    }

    /// The frame's Screen, if it is one's (a terminal's): its columns, rows and cells.
    fn screen(&self) -> Option<(u16, u16, &[u8])> {
        match self.frame.as_ref()?.nodes.as_slice() {
            [Node::Screen { cols, rows, cells, .. }] => Some((*cols, *rows, cells)),
            _ => None,
        }
    }

    /// The text of the Screen's cells `picked` (none, or no Screen: empty).
    fn cells(&self, picked: Option<Picked>) -> String {
        match (self.screen(), picked) {
            (Some((cols, _, cells)), Some(p)) => screen::text(cols, cells, p),
            _ => String::new(),
        }
    }

    /// The text selected of the Screen (none: empty).
    pub(super) fn picked(&self) -> String {
        self.cells(self.texts.picked)
    }

    /// Ends the Screen's selection; whether any cell was selected (to redraw).
    pub(super) fn unpick(&mut self) -> bool {
        holds(self.texts.picked.take())
    }

    /// The pointer pressed (`down`) or dragged at `(x, y)` in the window, over a Screen: a
    /// press ends the selection and may begin one there, a drag takes it to there. Whether to
    /// redraw.
    pub(super) fn pick(&mut self, down: bool, x: f32, y: f32) -> bool {
        let Some((cols, rows, _)) = self.screen() else { return false };
        let (at, was) = (screen::cell_at((cols, rows), x, y), self.texts.picked);
        self.texts.picked = match (down, was) {
            (true, _) => Some([at, at]),
            (false, Some([from, _])) => Some([from, at]),
            (false, None) => None,
        };
        self.texts.picked != was && (holds(was) || holds(self.texts.picked))
    }

    /// A key of the Terminal's that copies: whether to redraw, or `None` if `ev` is the
    /// shell's (any other key; Ctrl+C with nothing selected, its interrupt).
    pub(super) fn copy_screen(&mut self, ev: &AppEvent, cx: &mut Cx<'_>) -> Option<bool> {
        let AppEvent::Key { key, mods } = *ev else { return None };
        if Edit::of(key, mods) != Some(Edit::Copy) {
            return None;
        }
        let (picked, plain) = (self.picked(), mods.ctrl && !mods.shift);
        if holds(self.texts.picked) {
            if !picked.is_empty() {
                cx.copy(&picked);
            }
            // The next Ctrl+C is the interrupt again.
            return Some(plain && self.unpick());
        }
        if plain {
            return None;
        }
        // Nothing selected: all the screen shows, less the blank rows under it.
        let all = self.screen().map(|(cols, rows, _)| [(0, 0), (rows.saturating_sub(1), cols)]);
        let text = self.cells(all);
        let text = text.trim_end_matches('\n');
        if !text.is_empty() {
            cx.copy(text);
        }
        Some(false)
    }
}
