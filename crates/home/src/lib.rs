//! The compusophyOS home screen, no browser: the parts of the desktop around and behind the
//! windows, which the shell wires to its input and draws in the frame's [`ui::Theme`].
//!
//! - [`bar`]: the top bar, its buttons and clock;
//! - [`icons`]: every app as an icon in a grid behind the windows;
//! - [`place`]: where each icon sits, in the cell the person put it in, empty cells staying
//!   empty; a phone's grid and a wide screen's each arranged on its own;
//! - [`grid`]: the grid as it behaves: listed, carried to a cell, selected by a box;
//! - [`dock`]: the bottom row, one tile high: the dock at its left (the person's favorites, apps
//!   and folders, kept as the `dock` preference and moved as icons are, then the others
//!   running) and the Assistant alone at the bottom-right corner;
//! - [`folders`]: folders of apps, as icons and in the dock, opening as panels;
//! - [`menu`]: context menus, for right clicks and long presses;
//! - [`touch`]: a finger scrolling what it holds, flinging it on, or long-pressing.
//!
//! Logical pixels, origin top-left; screens are `(w, h)`. A narrow screen (under
//! [`host::NARROW`] px) gets touch-sized targets.

#![forbid(unsafe_code)]

pub mod bar;
pub mod dock;
pub mod folders;
pub mod grid;
pub mod icons;
pub mod menu;
pub mod place;
pub mod touch;

use gfx::{DrawList, RectF};
use ui::icon::Mark;
use ui::{AppIcon, TextSystem, Theme};

/// What the work area leaves free at the bottom: the bottom row ([`dock::ROW`]).
pub const CLEAR: f32 = dock::ROW;

/// Whether a screen `w` wide is a phone's.
pub fn narrow(w: f32) -> bool {
    w < host::NARROW as f32
}

/// The names of a stored list (joined by commas), each once.
pub fn names(stored: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in stored.split(',') {
        if !name.is_empty() && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

/// `names` as a stored list: joined by commas, each once.
pub fn joined(names: &[String]) -> String {
    let mut out = String::new();
    for n in names.iter().filter(|n| !n.contains(',')) {
        if !out.is_empty() {
            out.push(',');
        }
        out.push_str(n);
    }
    out
}

/// An app's tile in the square `r`: its glyph's ([`ui::icon::tile`]), or its mark's if a `.app`
/// file's (its own icon, or its sigil: [`ui::icon::mark_tile`]).
pub fn tile(
    list: &mut DrawList,
    text: &mut TextSystem,
    r: RectF,
    (icon, mark): (AppIcon, Option<&Mark>),
    theme: &Theme,
) {
    match mark {
        Some(m) => ui::icon::mark_tile(list, text, r, m, icon.hue, theme),
        None => ui::icon::tile(list, text, r, icon.glyph, icon.hue, theme),
    }
}

#[cfg(test)]
mod tests;
