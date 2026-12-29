//! [`History`]: what an editor can undo and do again. Pure data.

use std::mem;

/// The most steps a [`History`] keeps to undo, and the most bytes of them.
const STEPS: usize = 100;
const BYTES: usize = 1 << 20;

/// An editor's states before its last edits, oldest first, to undo them, and the states undone,
/// to do them again until the next edit. A step is an edit; edits of one run (typing, or
/// erasing: a number the editor gives each, 0 for an edit of its own) that follow one another
/// are one step, until the run ends ([`History::end_run`]: a space, a move of the caret).
/// Past 100 steps, or a MiB of them, the oldest are forgotten.
#[derive(Clone, Debug, Default)]
pub struct History<S> {
    /// Each state with its size in bytes, as the editor counts it.
    undo: Vec<(S, usize)>,
    redo: Vec<(S, usize)>,
    /// The run the last edit was of, still open (0: none).
    run: u8,
}

impl<S> History<S> {
    /// An edit of `run` changes the state `before` gives (with its bytes; asked only if the
    /// edit is a step of its own): what was undone is no longer there to do again.
    pub fn edit(&mut self, run: u8, before: impl FnOnce() -> (S, usize)) {
        self.redo.clear();
        if run == 0 || run != self.run {
            self.undo.push(before());
            let mut bytes: usize = self.undo.iter().map(|s| s.1).sum();
            let mut old = 0;
            while self.undo.len() - old > STEPS || bytes > BYTES {
                bytes -= self.undo[old].1;
                old += 1;
            }
            self.undo.drain(..old);
        }
        self.run = run;
    }

    /// The run of edits ends: the next edit is a step of its own.
    pub fn end_run(&mut self) {
        self.run = 0;
    }

    /// Undoes the last step: `state` (`bytes` of it) becomes what it was before it, and is
    /// kept to do again. Whether there was a step.
    pub fn undo(&mut self, state: &mut S, bytes: usize) -> bool {
        self.run = 0;
        swap(&mut self.undo, &mut self.redo, state, bytes)
    }

    /// Does the last step undone again; whether there was one.
    pub fn redo(&mut self, state: &mut S, bytes: usize) -> bool {
        self.run = 0;
        swap(&mut self.redo, &mut self.undo, state, bytes)
    }

    /// Forgets every step: the text is another.
    pub fn clear(&mut self) {
        (self.run, _, _) = (0, self.undo.clear(), self.redo.clear());
    }
}

/// `state` becomes the last of `from`, and goes to `to`; whether `from` had one.
fn swap<S>(from: &mut Vec<(S, usize)>, to: &mut Vec<(S, usize)>, state: &mut S, n: usize) -> bool {
    let Some((s, _)) = from.pop() else { return false };
    to.push((mem::replace(state, s), n));
    true
}
