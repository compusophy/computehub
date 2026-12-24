//! Apps that take their input whole ([`ui::App::raw`]: a game in a window). While one has the
//! keys, the keys come to it as they came ([`Input::Raw`], made by the page's side, which leaves
//! the desktop its Alt and Meta bindings); while the pointer is over its content, or a press
//! began there, every move, button and wheel turn comes to it in its content's pixels, and a
//! press there gives it the keys. The pointer's lock is the app's that asked for it, and with it
//! a locked pointer's motion and the word that it was let go, whatever has the keys by then.
//! Menus, an open folder and the overlay come first; when the keys leave it, the keys it held
//! down go up for it.

use host::{Cursor, Effect, Input, OVERLAY, Response, content_rect};
use ui::{AppEvent, Pointer, Raw};
use wm::{Cmd, WinId};

use crate::{Shell, coord, desktop::Target, rectf};

/// The browser's own keys, left to it even in a game: reload and the developer tools.
fn browser_key(code: &str, mods: u8) -> bool {
    let ctrl = mods & Raw::CTRL != 0;
    matches!(code, "F5" | "F12") || ctrl && code == "KeyR" || ctrl && code == "KeyI"
}

impl Shell {
    /// Whether keys go whole to what has them now: an app that takes its input whole, with no
    /// menu or folder open (the page's side asks before it makes a key).
    pub fn takes_raw(&self) -> bool {
        self.menu.is_none() && self.grid.open.is_none() && self.raw_app(self.key_target())
    }

    fn raw_app(&self, win: Option<WinId>) -> bool {
        let win = win.filter(|&w| w != OVERLAY);
        win.and_then(|w| self.host.win(w)).is_some_and(|w| w.app.raw())
    }

    /// The window whose content is at `(x, y)`, if its app takes its input whole.
    fn raw_at(&self, x: f32, y: f32) -> Option<WinId> {
        match self.hit(x, y) {
            Some(Target::Body(win)) if self.raw_app(Some(win)) => Some(win),
            _ => None,
        }
    }

    /// `input`, if it is for an app that takes its input whole: delivered, and true; false
    /// leaves it to the desktop.
    pub(crate) fn raw_input(&mut self, input: &Input, out: &mut Response) -> bool {
        match *input {
            Input::Raw(ref raw) => {
                let keys = self.key_target().filter(|&w| self.raw_app(Some(w)));
                let win = match *raw {
                    Raw::Locked(true) => self.raw_locked(keys, out),
                    Raw::Locked(false) => self.raw_lock.take().or(keys),
                    Raw::Motion { .. } => self.raw_lock.or(keys),
                    _ => keys,
                };
                if let Some(win) = win {
                    if let Raw::Key { ref code, ref key, down, mods, .. } = *raw {
                        out.consumed = !browser_key(code, mods);
                        // What it holds down, let go for it if the keys leave it meanwhile.
                        self.raw_keys.retain(|k| k.1 != *code);
                        if down {
                            self.raw_keys.push((win, code.clone(), key.clone()));
                        }
                    }
                    self.host.deliver(win, AppEvent::Raw(raw.clone()), out);
                }
                true
            }
            Input::PointerDown { x, y, button, .. } => {
                let (x, y) = (coord(x), coord(y));
                let held = self.raw_press.filter(|p| self.host.win(p.0).is_some());
                let Some(win) = held.map(|p| p.0).or_else(|| self.raw_at(x, y)) else {
                    return false;
                };
                if held.is_none() && self.host.wm().focused() != Some(win) {
                    self.host.apply(Cmd::Focus(win));
                    out.redraw = true;
                }
                // As a press on any window does (`Shell::press`, which this one never
                // reaches), it takes the keys back from the overlay, which stays.
                self.overlay.focus = false;
                let mask = held.map_or(0, |p| p.1) | 1 << button.min(7);
                self.raw_press = Some((win, mask));
                self.raw_pointer(win, (0, x, y, button), out);
                true
            }
            Input::PointerMove { x, y } => {
                let (x, y) = (coord(x), coord(y));
                if let Some((win, _)) = self.raw_press {
                    self.raw_pointer(win, (1, x, y, 0), out);
                    return true;
                }
                let at = self.raw_at(x, y);
                if let Some(left) = self.raw_hover.filter(|&w| Some(w) != at) {
                    self.raw_pointer(left, (3, x, y, 0), out);
                }
                self.raw_hover = at;
                at.inspect(|&win| self.raw_pointer(win, (1, x, y, 0), out)).is_some()
            }
            Input::PointerUp { x, y, button } => {
                let Some((win, mask)) = self.raw_press else { return false };
                let mask = mask & !(1 << button.min(7));
                self.raw_press = (mask != 0).then_some((win, mask));
                self.raw_pointer(win, (2, coord(x), coord(y), button), out);
                true
            }
            Input::Wheel { x, y, dy } => {
                let (x, y) = (coord(x), coord(y));
                let Some(win) = self.raw_at(x, y) else { return false };
                let (lx, ly) = self.local(win, x, y);
                self.host.deliver(win, AppEvent::Raw(Raw::Wheel { x: lx, y: ly, dy }), out);
                out.consumed = true;
                true
            }
            Input::PointerLeave => {
                let gone = self.raw_hover.take().or(self.raw_press.take().map(|p| p.0));
                if let Some(win) = gone {
                    self.raw_pointer(win, (3, 0.0, 0.0, 0), out);
                }
                false
            }
            _ => false,
        }
    }

    /// The page locked the pointer: for the app that asked for the lock, else for the one that
    /// has the `keys`. It holds the lock from now (one that held it until now hears it go);
    /// locked for no app (the one that asked has closed), the pointer is let go again, since no
    /// one would know it is locked.
    fn raw_locked(&mut self, keys: Option<WinId>, out: &mut Response) -> Option<WinId> {
        let asked = self.host.lock.filter(|&w| self.host.live(w) && self.raw_app(Some(w)));
        let to = asked.or(keys);
        let from = to.and_then(|w| self.raw_lock.replace(w)).filter(|&w| Some(w) != to);
        if let Some(from) = from {
            self.host.deliver(from, AppEvent::Raw(Raw::Locked(false)), out);
        }
        if to.is_none() {
            out.effects.push(Effect::Lock(false));
        }
        to
    }

    /// The keys left an app that takes its input whole (for another window, the overlay, a menu
    /// or an open folder): each key it held down goes up for it, since the key's own going up
    /// will not come to it (the page's side makes key-ups only for what takes its keys whole),
    /// and a game would hold it for good.
    pub(crate) fn raw_release(&mut self, out: &mut Response) {
        let has = self.key_target().filter(|_| self.takes_raw());
        while let Some(i) = self.raw_keys.iter().position(|k| Some(k.0) != has) {
            let (win, code, key) = self.raw_keys.remove(i);
            let up = Raw::Key { code, key, down: false, repeat: false, mods: 0 };
            self.host.deliver(win, AppEvent::Raw(up), out);
        }
    }

    /// The pointer's look while over (or pressing in) the content of an app that takes its input
    /// whole: the app's own.
    pub(crate) fn raw_cursor(&self) -> Option<Cursor> {
        let win = match (self.raw_press, self.hover) {
            (Some((win, _)), _) | (None, Some(Target::Body(win))) => win,
            _ => return None,
        };
        let app = self.host.win(win).filter(|w| w.app.raw())?;
        Some(match app.app.pointer() {
            Pointer::Default => Cursor::Default,
            Pointer::None => Cursor::None,
            Pointer::Crosshair => Cursor::Crosshair,
            Pointer::Hand => Cursor::Pointer,
        })
    }

    /// `(x, y)` on the screen as in window `win`'s content.
    fn local(&self, win: WinId, x: f32, y: f32) -> (f32, f32) {
        let place = self.host.wm().layout().into_iter().find(|p| p.win == win);
        let c = place.map(|p| content_rect(rectf(p.rect))).unwrap_or_default();
        (x - c.x, y - c.y)
    }

    /// The pointer to window `win` as `(kind, x, y, button)` on the screen.
    fn raw_pointer(
        &mut self,
        win: WinId,
        (kind, x, y, button): (u8, f32, f32, u8),
        out: &mut Response,
    ) {
        let (x, y) = self.local(win, x, y);
        self.host.deliver(win, AppEvent::Raw(Raw::Pointer { kind, x, y, button }), out);
        out.consumed = true;
    }
}
