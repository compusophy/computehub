//! The bottom row (see `home::dock`): the dock's tiles (favorites, apps and folders, then the
//! other running apps) and the Assistant's in the corner, kept tiles carried along the dock, and
//! their tooltips (and the top bar's buttons'). A kept folder shows while its icon does (emptied,
//! it stays kept); no running dot (its running apps show past the hairline), the accent's while
//! its panel shows risen out of it, as the Assistant's while the overlay does.

use gfx::{DrawList, RectF};
use home::dock::{Look, Spot};
use host::paint::{cap_baseline, faded, px};
use host::{ASSISTANT, app_label};
use ui::icon::sin;
use ui::{AppIcon, FontId, TextStyle, Theme};
use wm::WinId;

use crate::Shell;
use crate::desktop::Target;

/// A tooltip's height, its gap above a tile and below the top bar.
const TIP_H: f32 = 24.0;
const TIP_GAP: f32 = 10.0;
const TIP_BELOW: f32 = 6.0;
/// What the desktop says under its bar while the person's files are not being kept.
const UNKEPT: &str = "Changes to your files are not being saved: Settings, Privacy says why";
/// How long a working Assistant's dot takes to beat once.
const BEAT_MS: f64 = 1200.0;

/// One app or folder on the dock: its registry name (a folder's icon's: `folder:<k>`), icon and
/// open windows (a folder's: none).
pub(crate) type Item = (String, AppIcon, Vec<WinId>);

/// What a dock tile named `name` is called: its folder's name, or its app's.
pub(crate) fn label(name: &str) -> String {
    match home::folders::index(name) {
        Some(k) => home::folders::NAMES[k].into(),
        None => app_label(name),
    }
}

impl Shell {
    /// The dock's tiles: the favorites that show (an app the registry knows, a folder that holds
    /// any: one its home screen icon shows), then the other running apps.
    pub(crate) fn dock_items(&mut self) -> Vec<Item> {
        let mut apps = self.host.dock_apps(&self.dock.favs).into_iter().peekable();
        let mut tiles = Vec::new();
        for fav in &self.dock.favs {
            match home::folders::index(fav) {
                Some(_) => {
                    let icon = self.grid.icons.iter().find(|e| e.name == *fav);
                    tiles.extend(icon.map(|e| (fav.clone(), e.icon, Vec::new())));
                }
                None => tiles.extend(apps.next_if(|a| a.0 == *fav)),
            }
        }
        tiles.extend(apps);
        tiles
    }

    /// The folder whose panel shows risen out of its dock tile, if one does.
    pub(crate) fn risen(&self) -> Option<usize> {
        self.grid.open.filter(|_| self.grid.rise.is_some())
    }

    /// Where a window with no tile of its own minimizes to: the Assistant's.
    pub(crate) fn dock_rect(&self) -> RectF {
        self.dock.strip.assistant
    }

    pub(crate) fn dock_tile(&self, i: usize) -> RectF {
        self.dock.strip.tile(i)
    }

    pub(crate) fn dock_hit(&self, x: f32, y: f32) -> Option<Target> {
        Some(match self.dock.strip.at(x, y)? {
            Spot::Assistant => Target::Assistant,
            Spot::Tile(i) => Target::Dock(i),
        })
    }

    /// Icons or a dock tile pressed, or carried (never both: one press at a time).
    pub(crate) fn carried(&self) -> Option<&home::grid::Carry> {
        self.grid.carry.as_ref().or(self.dock.carry.as_ref())
    }

    /// Whether icons or a dock tile show carried.
    pub(crate) fn carrying(&self) -> bool {
        self.carried().is_some_and(|c| c.lifted)
    }

    /// The dock's tile `i` as it shows now: a folder's dot the accent's while its panel shows
    /// risen out of it.
    pub(crate) fn look(&self, i: usize, (name, icon, wins): &Item) -> Look {
        let (focused, now) = (self.key_target(), self.host.now_ms);
        let r = self.dock_tile(i);
        let (lift, x) = self.motion.tile(name, now).unwrap_or((0.0, r.x));
        let r = RectF { x, ..r };
        let folder = home::folders::index(name);
        let open = folder.is_some() && self.risen() == folder;
        let (mark, dot) = (self.marks.get(i).copied().flatten(), !wins.is_empty() || open);
        let focused = open || focused.is_some_and(|f| wins.contains(&f));
        Look { icon: *icon, mark, folder, r, lift, dot: f32::from(u8::from(dot)), focused }
    }

    /// The row: the dock's tiles (lifted while hovered, sliding to their places, none where one
    /// carried lands) over a dot under each running app, the hairline between the groups; the
    /// Assistant's tile, over a dot while the overlay shows or an answer waits unread (the
    /// accent's then, and while it has the keys or works, beating then).
    pub(crate) fn draw_dock(&mut self, list: &mut DrawList, theme: &Theme) {
        let (now, carried) = (self.host.now_ms, self.dock.carried(self.pointer).map(|c| c.0));
        let mut looks = Vec::new();
        for (i, item) in self.tiles.iter().enumerate() {
            if Some(i) != carried {
                looks.push(self.look(i, item));
            }
        }
        let (o, working) = (self.overlay, self.host.agent.working);
        let beat = 0.65 + 0.35 * sin((now / BEAT_MS).fract() as f32 * std::f32::consts::TAU);
        let dot = if working { beat } else { f32::from(u8::from(o.open || o.unread)) };
        let (icon, r) = (self.host.icon(ASSISTANT).unwrap_or_default(), self.dock.strip.assistant);
        let (lift, focused) = (self.motion.ai.value(now), working || o.open && o.focus || o.unread);
        looks.push(Look { icon, mark: None, folder: None, r, lift, dot, focused });
        let inside = &self.grid.inside[..];
        self.dock.strip.draw(list, &mut self.host.text, theme, (&looks, inside));
    }

    /// The tile carried, over everything but menus.
    pub(crate) fn draw_carried_tile(&mut self, list: &mut DrawList, theme: &Theme) {
        let Some((i, r)) = self.dock.carried(self.pointer) else { return };
        let Some(item) = self.tiles.get(i) else { return };
        let look = Look { r, ..self.look(i, item) };
        look.draw_carried(list, &mut self.host.text, theme, &self.grid.inside);
    }

    /// While the person's files are not being kept (storage full or blocked, another tab has
    /// them, or what was kept did not read back): a line under the top bar that says so, for as
    /// long as it is so. Settings says which and what to do; until this, nothing on the desktop
    /// said it at all, and a reload then lost the changes with no word.
    pub(crate) fn draw_notice(&mut self, list: &mut DrawList, theme: &Theme) {
        if !self.host.ai.unkept {
            return;
        }
        let bar = home::bar::buttons(self.size.0).into_iter().next();
        let y = bar.map_or(0.0, |b| b.0.y + b.0.h) + TIP_BELOW + 6.0;
        let (text, sw) = (&mut self.host.text, self.size.0);
        let line = px(text, 1.0);
        let style = TextStyle::new(FontId::Sans, 12.0, theme.text);
        let tw = text.measure(UNKEPT, style);
        let w = (tw + 24.0).round().min(sw - 8.0);
        let pill = RectF::new(((sw - w) / 2.0).round().max(4.0), y.round(), w, TIP_H);
        list.shadow_offset(pill, 8.0, 12.0, 4.0, faded(theme.shadow, 0.5));
        list.fill(pill, 8.0, theme.surface);
        list.border(pill, 8.0, line, theme.accent);
        let base = cap_baseline(text, pill.y, TIP_H, style.size);
        text.draw_text(list, text.snap(pill.x + (w - tw) / 2.0), base, UNKEPT, style);
    }

    /// The hovered tile's name above it (the Assistant's while the overlay hides), or the top
    /// bar's button's below it (the mark's, what its press does next), fading in with the lift,
    /// kept on the screen; none once pressed, until the pointer leaves it and comes back.
    pub(crate) fn draw_tooltip(&mut self, list: &mut DrawList, theme: &Theme, now: f64) {
        if self.hush.is_some() && self.hush == self.hover {
            return;
        }
        let (t, a, label) = match self.hover {
            Some(Target::Dock(i)) if i < self.tiles.len() => {
                let name = &self.tiles[i].0;
                let lift = self.motion.tile(name, now).map_or(0.0, |t| t.0);
                (self.dock_tile(i), lift, label(name))
            }
            Some(Target::Assistant) if !self.overlay.open => {
                (self.dock.strip.assistant, self.motion.ai.value(now), app_label(ASSISTANT))
            }
            Some(Target::Bar(b)) => {
                let r = home::bar::buttons(self.size.0).into_iter().find(|r| r.1 == b);
                let label = b.label(self.brings_back()).into();
                (r.map_or(RectF::default(), |r| r.0), self.motion.bar.value(now), label)
            }
            _ => return,
        };
        let below = matches!(self.hover, Some(Target::Bar(_)));
        let y = if below { t.y + t.h + TIP_BELOW } else { t.y - TIP_GAP - TIP_H };
        let (text, sw) = (&mut self.host.text, self.size.0);
        let line = px(text, 1.0);
        let style = TextStyle::new(FontId::Sans, 12.0, faded(theme.text, a));
        let tw = text.measure(&label, style);
        let w = (tw + 20.0).round();
        let x = (t.x + (t.w - w) / 2.0).round().min(sw - w - 4.0).max(4.0);
        let pill = RectF::new(x, y, w, TIP_H);
        list.shadow_offset(pill, 8.0, 12.0, 4.0, faded(theme.shadow, a / 2.0));
        list.fill(pill, 8.0, faded(theme.surface, a));
        list.border(pill, 8.0, line, faded(theme.border, a));
        let base = cap_baseline(text, pill.y, TIP_H, style.size);
        text.draw_text(list, text.snap(pill.x + (w - tw) / 2.0), base, &label, style);
    }
}
