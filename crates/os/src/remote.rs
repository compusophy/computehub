//! Remote: the window of a GUI program, a kernel process that describes it as a [`uiwire`] tree,
//! drawn here by [`uiview`] in the frame's theme; the window's input goes back as uiwire events.
//! The program starts at the first size ([`Event::Resize`]) with the roots `/`; until its first
//! frame the window shows a note, or why it failed (a first frame that does not decode: the program
//! is newer than the desktop), and holds what is typed in it (not the Terminal's: its program hears
//! it), [`HELD`] bytes at most and nothing after, to go as typed once that frame is in: into the
//! field it focuses (Enter an Input's Submit), else Enter, Escape and chords as keys, text nowhere.
//! Meanwhile the window of a program that opens on a field ([`TYPING`]) wants text input. A frame's
//! title is the window's and its requests are honored (Size in the first only; Focus when the frame
//! holds that Input, Code or Area; Feedback goes to the page; Watch, End, Pref (`theme` a theme),
//! Reset, Tty and Input from the OS's own windows alone, Activity's, Pool's and Settings' (its own
//! `bin/system.wasm`) and the Terminal's (its `bin/terminal.wasm`), never what a `/bin` file names,
//! which hear [`Event::Prefs`] and [`Event::Face`] after the first Resize, then once they change;
//! the Terminal's runs the shell on an [`apps::Console`] and hears its own keys, text and wheel as
//! events); a clean exit or a kill (137) closes the window, and closing it sends [`Event::Close`].
//! The window's focus goes to the program as [`Event::Focus`], and a prompt from the everything bar
//! as [`Event::Ask`], held until it starts. Edited text is owned as uiwire says ([`Texts`]), one
//! [`Event::Change`] out at a time: the next waits for a frame, or goes before any other event. The
//! wheel scrolls the Code under it, else the Scroll, else what does not fit ([`uiview::wheel`]); a
//! revealed mark asks for frames while it comes in. The overlay's acts, status and steps aside
//! ([`Request::overlay`]) go to the host ([`Cx::agent`]), which answers through [`AppEvent::Agent`]
//! (a tap the overlay makes goes to the program as it is); the window is busy while its program
//! starts, and from a click, submit, tap or plain key it was sent until it draws that: the program
//! answers each Tick and Change with a frame too, in the order it reads them, so the frames of
//! those out before it count first (a Tick sent after it is answered after it). A program that
//! asked for a timer ([`Request::Timer`]) gets an [`Event::Tick`] with the ms passed each time one
//! is due and the last was answered (or a second went by), and a frame then while the window
//! shows (by the page's timer, none between); one that asked for keys ([`Request::Keys`]) gets
//! plain keys while none of its text fields has the keyboard. A press on a Grid's square is an
//! [`Event::Tap`], and so is each square the mouse then drags across, once the last tap is drawn
//! ([`uiview::Play::tap`]), where it went meanwhile at the next frame (after its Tick), unless
//! anything else went first ([`uiview::Play::held`]); the press's Click is none. Text is selected
//! and copied out of the window here, and its edits undone, the chords for it ([`Edit`]) never
//! the program's (`remote/copy.rs`).

use std::mem;

use ui::icon::Glyph;
use ui::kernel::{Program, Spawn, wire};
use ui::{App, AppEvent, AppIcon, Cx, Key, Mods, Rgba, Ui, WidgetId};
use uiview::{Edit, Play, Texts, View};
use uiwire::{Event, Frame, Request};
use vfs::Vfs;

use crate::ai::Ai;

mod copy;
mod nest;

/// The Studio and Assistant programs.
pub const STUDIO: &str = "/bin/studio";
pub const ASSISTANT: &str = "/bin/assistant";
pub const TERMINAL: &str = "/bin/terminal";
pub const FRACTAL: &str = "/bin/fractal";
pub const CIRCLES: &str = "/bin/circles";
pub const LOOM: &str = "/bin/loom";
/// Studio's icon (braces on violet), and that of every `.app` it runs.
pub const STUDIO_ICON: AppIcon = AppIcon { glyph: Glyph::Studio, hue: Rgba::hex(0x8b7bff) };
pub const APP_ICON: AppIcon = AppIcon { glyph: Glyph::Window, hue: Rgba::hex(0xf59e0b) };
pub const ASSISTANT_ICON: AppIcon = AppIcon { glyph: Glyph::Assistant, hue: Rgba::hex(0xa78bfa) };
pub const TERMINAL_ICON: AppIcon = AppIcon { glyph: Glyph::Terminal, hue: Rgba::hex(0x2dd4bf) };
/// Fractal's: a triangle of triangles on cyan. (The mark is the OS's, and no app's.)
pub const FRACTAL_ICON: AppIcon = AppIcon { glyph: Glyph::Fractal, hue: Rgba::hex(0x22d3ee) };
/// Circles', the colony's: circles packed in a square, on indigo.
pub const CIRCLES_ICON: AppIcon = AppIcon { glyph: Glyph::Circles, hue: Rgba::hex(0x818cf8) };
/// The loom's, the colony's model: threads woven, on rose.
pub const LOOM_ICON: AppIcon = AppIcon { glyph: Glyph::Loom, hue: Rgba::hex(0xfb7185) };
/// The clocks (the fractal shown: a grandfather clock holds a face, the shop holds both), as
/// (name, title, size): one program, bin/clock.wasm, run as the name of its /bin marker, told the
/// local zone (`tz=<minutes east>`).
#[rustfmt::skip]
pub const CLOCKS: [(&str, &str, (f32, f32)); 3] = [
    ("clock", "Clock", (320.0, 360.0)),
    ("grandfather", "Grandfather clock", (300.0, 580.0)),
    ("shop", "Clock shop", (720.0, 780.0)),
];
pub const CLOCK_ICON: AppIcon = AppIcon { glyph: Glyph::Clock, hue: Rgba::hex(0xfacc15) };

thread_local! {
    /// The local zone in minutes east of UTC, as of the page's last minute ([`set_zone`]).
    static ZONE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

/// The local zone the clocks open in, in minutes east of UTC.
pub fn set_zone(minutes: i32) {
    ZONE.with(|z| z.set(minutes));
}

/// A system app as (name, title, icon, size, whether compact).
pub type SystemApp = (&'static str, &'static str, AppIcon, (f32, f32), bool);
/// About, Feedback, Files, Welcome, Editor, Activity, Pool and Settings: one program,
/// bin/system.wasm, run as the name of its /bin marker (Pool's is `links`: `/bin/pool` is the
/// mesh's program).
#[rustfmt::skip]
pub const SYSTEM: [SystemApp; 8] = [
    ("about", "About", icon(Glyph::About, 0xfbbf24), (560.0, 640.0), true),
    ("feedback", "Feedback", icon(Glyph::Bug, 0x34d399), (520.0, 420.0), true),
    ("files", "Files", icon(Glyph::Folder, 0x60a5fa), (640.0, 480.0), false),
    ("welcome", "Welcome", icon(Glyph::Mark, 0xf472b6), (520.0, 768.0), true),
    ("editor", "Editor", icon(Glyph::Editor, 0xfb923c), (640.0, 560.0), false),
    ("activity", "Activity", icon(Glyph::Pulse, 0x22d3ee), (760.0, 580.0), true),
    ("links", "Pool", icon(Glyph::Apps, 0x4ade80), (560.0, 640.0), true),
    ("settings", "Settings", icon(Glyph::Cog, 0x94a3b8), (720.0, 520.0), true),
];
/// The program the OS's own windows run, whatever /bin holds: Activity's, Pool's, Settings'.
const OWN: &str = "bin/system.wasm";
/// Studio's size: room for the app beside its prompt.
const STUDIO_SIZE: Option<(f32, f32)> = Some((880.0, 560.0));
/// Shown in place of a first frame that does not decode.
const NEWER: &str = "This program is newer than the desktop; reload the page";
/// The most bytes of typing held for a first frame: a key counts one, so a hand's typing (each
/// character a key and its text) holds about half as many characters, a paste all of them.
pub const HELD: usize = 4 << 10;
/// The windows whose programs open on a field, by name (before any `:`): Studio's (on a file
/// too; not a `.app` it runs, which may have none), the Assistant's (the overlay's as well),
/// Editor's and Feedback's. Until its first frame such a window wants text input, so the textarea
/// and a phone's keyboard take what is typed, held for that frame; any other wants none (the
/// Terminal's console takes its keys from the start). A program that opens on a field adds its
/// window's name here.
pub const TYPING: [&str; 4] = ["studio", "assistant", "editor", "feedback"];

const fn icon(glyph: Glyph, hue: u32) -> AppIcon {
    AppIcon { glyph, hue: Rgba::hex(hue) }
}

/// The app for a window name: About, Feedback, Files, Welcome, Editor, Activity or Pool
/// ([`SYSTEM`]; `"files:<dir>"` is Files at that folder, `"editor:<path>"` Editor on that file,
/// `"pool"` Pool, as `"links"` is), the Assistant for `"assistant"`, Studio with nothing open for
/// `"studio"` or on `<path>` for `"studio:<path>"`, or running a `.app` path (relative: in
/// `/apps`).
pub fn open(name: &str, ai: &Ai) -> Option<Box<dyn App>> {
    let (head, arg) = match name.split_once(':') {
        Some((head @ ("files" | "editor"), arg)) => (head, Some(arg)),
        // Pool's window by the name people know it by: its own is taken (`/bin/pool`).
        _ if name == "pool" => ("links", None),
        _ => (name, None),
    };
    if let Some(&(prog, title, size)) = CLOCKS.iter().find(|c| c.0 == name) {
        let tz = ["tz=", &ZONE.with(std::cell::Cell::get).to_string()].concat();
        let mut r = Remote::new(&["/bin/", prog].concat(), vec![prog.into(), tz], ai);
        (r.title, r.icon, r.size) = (title.into(), CLOCK_ICON, Some(size));
        return Some(Box::new(r));
    }
    if let Some(&(prog, title, icon, size, compact)) = SYSTEM.iter().find(|s| s.0 == head) {
        let argv = [prog].into_iter().chain(arg).map(String::from).collect();
        let mut r = Remote::new(&["/bin/", prog].concat(), argv, ai);
        (r.title, r.icon, r.size, r.compact) = (title.into(), icon, Some(size), compact);
        r.own = matches!(prog, "activity" | "links" | "settings").then_some(OWN);
        r.types = TYPING.contains(&head);
        return Some(Box::new(r));
    }
    let abs = |p: &str| Vfs::normalize("/apps", p).ok().filter(|_| !p.is_empty());
    let file = |p: &str| p.rsplit('/').next().unwrap_or_default().to_string();
    let (argv, title, icon, size) = match name.strip_prefix("studio:") {
        _ if name == "assistant" => {
            (vec![name.into()], "Assistant".into(), ASSISTANT_ICON, Some((560.0, 600.0)))
        }
        _ if name == "terminal" => {
            (vec![name.into()], "Terminal".into(), TERMINAL_ICON, Some((668.0, 436.0)))
        }
        _ if name == "fractal" => {
            (vec![name.into()], "Fractal".into(), FRACTAL_ICON, Some((440.0, 640.0)))
        }
        _ if name == "circles" => {
            (vec![name.into()], "Circles".into(), CIRCLES_ICON, Some((440.0, 720.0)))
        }
        _ if name == "loom" => (vec![name.into()], "Loom".into(), LOOM_ICON, Some((440.0, 640.0))),
        _ if name == "studio" => (vec![name.into()], "Studio".into(), STUDIO_ICON, STUDIO_SIZE),
        Some(p) => {
            let path = abs(p)?;
            let title = ["Studio \u{2014} ", &file(&path)].concat();
            (["studio", "edit", &path].map(String::from).into(), title, STUDIO_ICON, STUDIO_SIZE)
        }
        None if name.ends_with(".app") => {
            let path = abs(name)?;
            (["studio", "run", &path].map(String::from).into(), file(&path), APP_ICON, None)
        }
        None => return None,
    };
    let program = match name {
        "assistant" => ASSISTANT,
        "terminal" => TERMINAL,
        "fractal" => FRACTAL,
        "circles" => CIRCLES,
        "loom" => LOOM,
        _ => STUDIO,
    };
    let mut r = Remote::new(program, argv, ai);
    if name == "terminal" {
        (r.own, r.tty) = (Some("bin/terminal.wasm"), Some(apps::Console::default()));
    }
    if name == "circles" {
        (r.own, r.compact) = (Some("bin/circles.wasm"), true);
    }
    if name == "loom" {
        (r.own, r.compact) = (Some("bin/loom.wasm"), true);
    }
    (r.title, r.icon, r.size, r.view.follow) = (title, icon, size, name == "assistant");
    r.types = TYPING.contains(&name.split_once(':').map_or(name, |s| s.0));
    Some(Box::new(r))
}

/// A GUI program in a window: see the module docs.
#[derive(Default)]
pub struct Remote {
    /// The title until a frame names one, the icon, the preferred size, whether it is a small
    /// card ([`App::compact`]), and how it is scrolled.
    pub title: String,
    pub icon: AppIcon,
    pub size: Option<(f32, f32)>,
    pub compact: bool,
    pub view: View,
    program: String,
    argv: Vec<String>,
    pid: Option<u32>,
    ai: Ai,
    /// The program of the OS's own window (Activity's, Pool's and Settings' share one; the
    /// Terminal's; Circles'), what Settings shows as it was last told, and the Terminal's console.
    own: Option<&'static str>,
    prefs: Option<([bool; 3], u8)>,
    tty: Option<apps::Console>,
    /// Why nothing runs (empty while it does), and its last output.
    note: String,
    log: String,
    frame: Option<Frame>,
    texts: Texts,
    /// Edited ids whose Change waits, and whether one is out unanswered.
    dirty: Vec<u32>,
    waiting: bool,
    /// The size last told, whether Close was sent, the last key.
    told: Option<(u16, u16)>,
    closed: bool,
    last_key: Option<Key>,
    /// Prompts from the everything bar that wait for the program to start, what was typed
    /// before its first frame, with its bytes ([`HELD`]), and whether that frame opens on a
    /// field, so the window wants text input meanwhile.
    asks: Vec<String>,
    held: (Vec<AppEvent>, usize),
    types: bool,
    /// The content's corner as last drawn, and when (page ms); the timer, keys, taps and
    /// answers (busy).
    origin: (f32, f32),
    drawn: f64,
    play: Play,
    /// The programs its frame holds, and how it is held ([`nest`]).
    nest: nest::Nest,
    /// When a key, text or a press last came to the window (page ms): a report leaves only
    /// while that is fresh ([`FRESH_MS`]).
    touched: Option<f64>,
}

/// What of the files the window's program named `name` reaches (its roots): all of them only
/// where any file is its work (Files, the Editor); a person's own, the apps and /tmp for those
/// that read or make them (Studio, which runs apps too; the Assistant; the Loom, which reads a
/// person's texts); none for the rest, which show what the desktop tells them. They are all the
/// OS's own programs: one that goes wrong, or is talked into going wrong, then reaches no more
/// than its work needs.
/// The programs whose windows send a report off the device (Feedback; Studio's of an app; the
/// Assistant's, after the person's yes), and those that ask the free AI. Any other's report or
/// ask is dropped: it has no control for either, so one would be none of the person's doing.
const REPORTS: [&str; 3] = ["feedback", "studio", "assistant"];
const ASKS_AI: [&str; 2] = ["studio", "assistant"];
/// The program whose windows hear what linked devices share ([`Request::Near`]): Studio's, which
/// offers lines by it. Any other's ask is dropped, unanswered.
const ASKS_NEAR: &str = "studio";
/// How long after a key or a press in its window a program's report still goes (ms): the
/// press of its Send, or the yes typed to the Assistant, comes just before it.
const FRESH_MS: f64 = 30_000.0;
/// What a program not of [`ASKS_AI`] is answered.
pub(crate) const NO_AI: &str = "this program may not ask the AI";

pub(crate) fn reach(name: &str) -> Vec<String> {
    let dirs: &[&str] = match name {
        "files" | "editor" => &["/"],
        "studio" | "assistant" | "loom" => &["/apps", Vfs::HOME, "/tmp"],
        _ => &[],
    };
    dirs.iter().map(|dir| (*dir).into()).collect()
}

impl Remote {
    /// The window of `program` (a wasm file or marker in the VFS) run with `argv`, sharing `ai`.
    pub fn new(program: &str, argv: Vec<String>, ai: &Ai) -> Remote {
        Remote { program: program.to_string(), argv, ai: ai.clone(), ..Remote::default() }
    }

    /// The program's name: its first word.
    fn name(&self) -> &str {
        self.argv.first().map_or("", |name| name)
    }

    fn start(&mut self, cx: &mut Cx<'_>) {
        let roots = reach(self.name());
        let (argv, cwd, stdout) = (self.argv.clone(), "/".into(), wire::Stdout::Console);
        let program = match self.own {
            Some(url) => Ok(Program::Url(url.into())),
            None => ui::kernel::program(cx.vfs, &self.program),
        };
        let pid = program
            .map_err(|missing| if missing { "not found" } else { "cannot execute" })
            .and_then(|program| {
                cx.kernel.spawn(Spawn { argv, program, cwd, tty: None, stdout, roots })
            });
        match pid {
            Ok(pid) => self.pid = Some(pid),
            Err(e) => self.note = [&self.program, ": ", e].concat(),
        }
    }

    /// Whether the program has yet to draw, and has not failed: what is typed waits for it.
    fn starting(&self) -> bool {
        self.frame.is_none() && self.note.is_empty()
    }

    /// Holds a key or text typed while the program starts, for its first frame ([`HELD`] bytes
    /// at most: past them, it and all after are dropped). Nothing to redraw.
    fn hold(&mut self, ev: AppEvent) -> bool {
        let (held, bytes) = &mut self.held;
        *bytes = bytes.saturating_add(if let AppEvent::Text(s) = &ev { s.len() } else { 1 });
        if *bytes <= HELD {
            held.push(ev);
        }
        false
    }

    fn post(&mut self, mut ev: Event, cx: &mut Cx<'_>) {
        if matches!(ev, Event::Click { .. } | Event::Submit { .. } | Event::Tap { .. }) {
            self.play.sent(self.waiting);
        }
        // After anything but a Tick, where a drag went meanwhile is not tapped: out of order.
        if !matches!(ev, Event::Tick { .. }) {
            self.play.forget();
        }
        let Some(pid) = self.pid else { return };
        self.shift_out(&mut ev);
        cx.kernel.post_event(pid, &ev.encode());
        let now = ([!cx.ai.reports_off, cx.grain, !cx.ai.unkept], logon::profiles::face());
        if self.own.is_some() && self.prefs.replace(now) != Some(now) {
            let ([reports, grain, kept], face) = now;
            let told = [Event::Prefs { reports, grain, kept }, Event::Face { face }];
            told.iter().for_each(|ev| cx.kernel.post_event(pid, &ev.encode()));
        }
    }

    /// Sends the waiting Changes, then `ev`; false: nothing here to redraw.
    fn send(&mut self, ev: Event, cx: &mut Cx<'_>) -> bool {
        self.flush(cx);
        self.post(ev, cx);
        false
    }

    /// Text `id` was edited: its Change goes now, or after the next frame.
    fn changed(&mut self, id: u32, cx: &mut Cx<'_>) -> bool {
        if !self.dirty.contains(&id) {
            self.dirty.push(id);
        }
        if !self.waiting {
            self.flush(cx);
        }
        true
    }

    fn flush(&mut self, cx: &mut Cx<'_>) {
        for id in mem::take(&mut self.dirty) {
            let t = &self.texts;
            let code = t.codes.iter().find(|c| c.0 == id).map(|c| (c.1.version, c.1.ed.text()));
            let input = || t.inputs.iter().find(|i| i.0 == id).map(|i| (i.2, i.1.clone()));
            let area =
                || t.areas.iter().find(|a| a.0 == id).map(|a| (a.1.version, a.1.text.clone()));
            if let Some((version, text)) = code.or_else(input).or_else(area) {
                self.post(Event::Change { id, version, text }, cx);
                self.waiting = true;
            }
        }
    }

    /// A key: a chord that copies, cuts, selects or undoes ([`Edit`]), an edit in the focused
    /// Input, Code or Area (a move with Shift selects), else a Key event for Escape (which also
    /// leaves the editor), Enter and chords.
    fn key(&mut self, key: Key, mods: Mods, cx: &mut Cx<'_>) -> bool {
        let (chord, id) = (mods.ctrl || mods.alt || mods.meta, self.texts.focus);
        if let Some(redraw) = Edit::of(key, mods).and_then(|edit| self.edit(edit, cx)) {
            return redraw;
        }
        let input = self.texts.inputs.iter().any(|i| i.0 == id) && !chord;
        match self.texts.key(key, mods.shift, chord) {
            _ if input && key == Key::Enter => return self.send(Event::Submit { id }, cx),
            Some(edited) => return !edited || self.changed(id, cx),
            None => {}
        }
        // Enter and Escape; plain arrows, letters, digits, space and the rest too, for a
        // program that asked for keys: the play it answers with a frame.
        let Some((wire, ch)) = apps::wire_key(key) else { return false };
        let plain = self.play.keys && id == 0 && wire as u8 > 3 && !chord;
        if !(chord || wire as u8 <= 2 || plain) {
            return false;
        }
        self.send(Event::Key { id, key: wire, mods: apps::wire_mods(mods), ch }, cx);
        if plain {
            self.play.sent(self.waiting);
        }
        key == Key::Escape && mem::take(&mut self.texts.focus) != 0
    }

    /// The pointer pressed (`id` the hit under it), or dragged while pressed, at `(x, y)` in the
    /// window: the Grid's squares newly under it are tapped ([`Play::tap`]).
    fn tap(&mut self, id: Option<u32>, x: f32, y: f32, cx: &mut Cx<'_>) {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        let (id, cells) = self.play.tap(&self.view, id, x, y);
        for cell in cells {
            self.post(Event::Tap { id, cell }, cx);
        }
    }

    /// Typed or pasted text for the focused Input, Code or Area, unless it
    /// echoes the Enter or Tab just handled.
    fn type_text(&mut self, s: &str, last: Option<Key>, cx: &mut Cx<'_>) -> bool {
        let echo = matches!((last, s), (Some(Key::Enter), "\n" | "\r\n") | (Some(Key::Tab), "\t"));
        let id = self.texts.focus;
        self.texts.insert(s, echo) && self.changed(id, cx)
    }

    /// Output (the last kept for a failure) and the exit: clean or killed closes, failed says
    /// why.
    fn io(&mut self, cx: &mut Cx<'_>) -> bool {
        self.tty.iter_mut().for_each(|t| t.io(cx, self.pid));
        let Some(pid) = self.pid else { return false };
        let out = cx.kernel.take_output(pid);
        if !out.is_empty() {
            self.log = String::from_utf8_lossy(&out).into_owned();
        }
        let Some(status) = cx.kernel.reap(pid) else { return false };
        (self.pid, _) = (None, self.ai.ask(pid, Request::Close));
        let ended = status == 0 || status == wire::KILLED;
        if ended && !self.is_held() {
            cx.close_self();
            return false;
        }
        if ended {
            (self.note, self.frame) = ([&self.argv[0], " ended"].concat(), None);
            return true;
        }
        // Failed: whatever it was doing for the person is over (the overlay's status says so).
        if !self.is_held() {
            cx.agent(Request::Status { working: false });
        }
        self.note = [&self.argv[0], " stopped with status "].concat();
        ui::push_num(&mut self.note, status as u32 as usize);
        self.frame = None;
        true
    }

    /// Takes `frame` as the window's tree, keeping the text the user edits (and what they
    /// selected of a Screen, while the text under it stays).
    fn take(&mut self, mut frame: Frame, cx: &mut Cx<'_>) {
        let (held, picked) = (mem::take(&mut self.held).0, self.picked());
        self.shift_in(&mut frame);
        self.texts.adopt(&frame.nodes, &self.dirty);
        for r in mem::take(&mut frame.requests) {
            match r {
                // Only the top window's program shapes the window.
                Request::Close | Request::Size { .. } if self.is_held() => {}
                Request::Open { name } => cx.open(&name),
                Request::Close => cx.close_self(),
                Request::Size { w, h } if self.frame.is_none() => cx.set_size(w, h),
                Request::Size { .. } => {}
                // Focus 0 takes the keyboard from the text fields (to the program's keys).
                Request::Focus { id } if id == 0 || self.texts.has(id) => self.texts.focus = id,
                Request::Focus { .. } => {}
                // A report leaves the device: from a program made to send one, and only on
                // the heels of a key or a press in its window, never by itself.
                Request::Feedback { kind, text, context } => {
                    let fresh = self.touched.is_some_and(|at| cx.now_ms - at <= FRESH_MS);
                    if fresh && REPORTS.contains(&self.name()) {
                        cx.feedback(&kind, &text, context);
                    }
                }
                Request::Ai { id, .. } if !ASKS_AI.contains(&self.name()) => {
                    let end = Event::AiEnd { id, status: 0, error: NO_AI.into() };
                    if let Some(pid) = self.pid {
                        cx.kernel.post_event(pid, &end.encode());
                    }
                }
                Request::Near { .. } if self.name() != ASKS_NEAR => {}
                r if r.overlay() => cx.agent(r),
                // The OS's own windows' alone (Watch and End go to the hub); others', dropped.
                r if self.own.is_none() && r.own() => {}
                Request::Tty { cols, rows } => {
                    self.tty.iter_mut().for_each(|t| t.tty(cx, self.pid, cols, rows))
                }
                Request::Input { data } => self.tty.iter().for_each(|t| t.input(cx, &data)),
                Request::Reset => cx.reset(),
                Request::Pref { key, value } if key == "theme" => cx.set_theme(&value),
                Request::Pref { key, value } => cx.pref(&key, &value),
                r if self.play.ask(&r) => {}
                r => self.ai.ask(self.pid.unwrap_or_default(), r),
            }
        }
        self.hold_kids(&frame.nodes, cx);
        (self.frame, self.waiting) = (Some(frame), false);
        if self.picked() != picked {
            self.texts.picked = None;
        }
        self.play.answered();
        self.flush(cx);
        // What was typed while it started (held only then) goes as typed, as if to this frame.
        if !held.is_empty() {
            self.last_key = None;
            held.into_iter().for_each(|ev| _ = self.event(ev, cx));
        }
    }
}

impl App for Remote {
    fn title(&self) -> String {
        self.frame.iter().map(|f| &f.title).find(|t| !t.is_empty()).unwrap_or(&self.title).clone()
    }

    fn wants_text_input(&self) -> bool {
        let own = || self.texts.focus != 0 || self.tty.is_some() || (self.types && self.starting());
        self.kid_types().unwrap_or_else(own)
    }

    fn preferred_size(&self) -> Option<(f32, f32)> {
        self.size
    }

    fn icon(&self) -> AppIcon {
        self.icon
    }

    fn compact(&self) -> bool {
        self.compact
    }

    fn frame_in(&self, now_ms: f64) -> Option<u32> {
        // A drag's held point waits for the next frame's Tick to tap it.
        let now = self.view.animating(now_ms) || self.play.held();
        let own = if now { Some(0) } else { self.pid.and(self.play.due_in(now_ms)) };
        own.into_iter().chain(self.kids_frame_in(now_ms)).min()
    }

    fn squares(&self, id: u32) -> Option<u32> {
        let own = self.view.grids.iter().find(|b| b.id == id).map(|b| b.n);
        own.or_else(|| self.kid_squares(id))
    }

    fn busy(&self) -> bool {
        self.pid.is_some() && (self.frame.is_none() || self.play.busy())
    }

    fn ended(&self) -> bool {
        self.pid.is_none() && !self.note.is_empty()
    }

    fn event(&mut self, ev: AppEvent, cx: &mut Cx<'_>) -> bool {
        use AppEvent::{Click, Key, PointerDown, Text};
        if matches!(ev, Key { .. } | Text(_) | PointerDown { .. } | Click(_)) {
            self.touched = Some(cx.now_ms);
        }
        let key = if let AppEvent::Key { key, .. } = ev { Some(key) } else { None };
        let last = mem::replace(&mut self.last_key, key);
        // A held program's: the pointer in its rect, a key while it has the focus.
        if let Some(redraw) = self.route(&ev, cx) {
            return redraw;
        }
        let kids = matches!(ev, AppEvent::Tick { .. } | AppEvent::Io | AppEvent::Focus(_));
        let kids = kids && self.kids(&ev, cx);
        kids | match ev {
            AppEvent::Resized { w, h } => {
                if self.pid.is_none() && self.note.is_empty() && !self.closed {
                    self.start(cx);
                }
                // `as` saturates, and NaN is 0. The AI settings follow the first.
                let size = (w as u16, h as u16);
                let first = self.told.is_none();
                if self.told.replace(size) != Some(size) {
                    self.post(Event::Resize { w: size.0, h: size.1 }, cx);
                }
                if let Some(pid) = self.pid.filter(|_| first) {
                    self.post(self.ai.hello(pid), cx);
                    mem::take(&mut self.asks)
                        .into_iter()
                        .for_each(|text| self.post(Event::Ask { text }, cx));
                }
                true
            }
            // A prompt waits for the program's first size, which starts it.
            AppEvent::Ask(text) if self.told.is_none() => {
                self.asks.push(text);
                false
            }
            AppEvent::Ask(text) => self.send(Event::Ask { text }, cx),
            // A Grid's press was its tap, whatever now has its id.
            AppEvent::Click(WidgetId(id)) if id != 0 && !self.play.pressed() => {
                self.send(Event::Click { id }, cx)
            }
            AppEvent::PointerDown { x, y, id } => {
                self.tap(Some(id.map_or(0, |w| w.0)), x, y, cx);
                let picked = self.pick(true, x, y);
                let (x, y) = (x + self.origin.0, y + self.origin.1);
                let redraw = self.texts.press(id.map_or(0, |w| w.0), x, y) | picked;
                // A press on what a Code offered typed it: its Change goes as a key's would.
                match self.texts.took() {
                    Some(id) => self.changed(id, cx),
                    None => redraw,
                }
            }
            // A drag selects: in the Code or Area pressed, or a Screen's cells.
            AppEvent::Drag { x, y } => {
                self.tap(None, x, y, cx);
                let picked = self.pick(false, x, y);
                self.texts.drag(x + self.origin.0, y + self.origin.1) | picked
            }
            AppEvent::Tick { now_ms } => {
                if let Some(tick) = self.play.tick(now_ms, self.drawn) {
                    self.send(tick, cx);
                }
                // Where a drag went while the window was busy, now that it drew the answer, on
                // the board as drawn now: tapped after the Tick, so their frames count after its.
                let (id, cells) = self.play.replay(&self.view);
                cells.into_iter().for_each(|cell| self.post(Event::Tap { id, cell }, cx));
                false
            }
            // The Terminal's own keys, text and wheel are its program's, but a key that copies
            // what is selected of its screen; a key or text that goes on ends the selection.
            AppEvent::Key { .. } | AppEvent::Text(_) | AppEvent::Wheel { .. }
                if self.tty.is_some() =>
            {
                if let Some(redraw) = self.copy_screen(&ev, cx) {
                    return redraw;
                }
                let typed = !matches!(ev, AppEvent::Wheel { .. });
                let ev = apps::input(&ev);
                let ended = ev.is_some() && typed && self.unpick();
                ev.is_some_and(|ev| self.send(ev, cx)) | ended
            }
            // Typed while the program starts: for its first frame.
            ev @ (AppEvent::Key { .. } | AppEvent::Text(_)) if self.starting() => self.hold(ev),
            AppEvent::Key { key, mods } => self.key(key, mods, cx),
            AppEvent::Text(s) => self.type_text(&s, last, cx),
            AppEvent::Wheel { x, y, dy } => {
                let (x, y) = (x + self.origin.0, y + self.origin.1);
                uiview::wheel(&mut self.texts, &mut self.view, x, y, dy)
            }
            AppEvent::Io => self.io(cx),
            AppEvent::Focus(on) => {
                self.send(Event::Focus { on }, cx);
                true
            }
            AppEvent::Agent(ev) => self.send(ev, cx),
            _ => false,
        }
    }

    fn frame(&mut self, pid: u32, frame: &[u8], cx: &mut Cx<'_>) -> bool {
        if self.pid != Some(pid) {
            if self.kids_frame(pid, frame, cx) {
                return true;
            }
            // A program the Terminal's shell runs may ask the AI (`apps::asks`).
            let ask = &mut |r| self.ai.ask(pid, r);
            self.tty.iter().for_each(|_| apps::asks(cx, pid, frame, ask));
            return false;
        }
        match Frame::decode(frame) {
            Some(f) => self.take(f, cx),
            // A first frame this desktop cannot read: the program is newer (a stale tab).
            None if self.frame.is_none() => self.note = NEWER.into(),
            None => return false,
        }
        true
    }

    fn closing(&mut self, cx: &mut Cx<'_>) {
        self.kids_closing(cx);
        if !mem::replace(&mut self.closed, true) {
            // The last edits first: the program may keep them.
            self.send(Event::Close, cx);
            self.ai.ask(self.pid.unwrap_or_default(), Request::Close);
        }
    }

    fn draw(&mut self, ui: &mut Ui<'_>) {
        let r = ui.rect();
        (self.origin, self.drawn) = ((r.x, r.y), ui.state().now_ms);
        self.play.drew();
        let Some(frame) = &self.frame else {
            let t = ui.theme();
            if self.note.is_empty() {
                ui.small(&["Starting ", &self.title, "\u{2026}"].concat());
            } else {
                ui.subheading(&self.note);
                ui.wrapped(&self.log, t.mono().with_color(t.text_dim));
            }
            return;
        };
        uiview::draw(ui, &frame.nodes, &mut self.texts, &mut self.view);
        self.draw_kids(ui);
    }
}

#[cfg(test)]
mod tests;
