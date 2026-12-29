use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gfx::{Kind, Rgba};
use kernel::wire::{Msg, Stdout, VERSION};
use ui::uiwire::{Act, Event, Request as Ask, WinOp, acted, scene::Scene};
use ui::{App, AppEvent as E, THEMES, Ui, WidgetId as W, sem};

use super::motion::{Lerp, Themes, Tween, Vis, blend, ease, replay};
use super::*;

const SANS: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");
const SYM_A: &[u8] = include_bytes!("../../../assets/fonts/lazy/symbols-a.ttf");
const SYM_B: &[u8] = include_bytes!("../../../assets/fonts/lazy/symbols-b.ttf");
/// The names the registry knows (`welcome` and `sized` are compact; `page` draws a page, `long`
/// a page of too much, `board` a grid of 9 squares, `pair` two texts on a line and one under
/// them; `desk` is a desktop in a window, its kernel's pids 1000 to 1999).
const KNOWN: &str = "welcome terminal /apps/counter.app sized huge nan assistant files about page \
    long board desk pair";

thread_local! {
    /// What a Probe told `agent` asks of the desktop, the Probe that is busy, the one that ended.
    static ASKS: RefCell<Vec<Ask>> = RefCell::default();
    static BUSY: Cell<u32> = const { Cell::new(0) };
    static ENDED: Cell<u32> = const { Cell::new(0) };
}

type Log = Rc<RefCell<Vec<(u32, E)>>>;

/// A scripted app: its window number (while every open succeeds), name and
/// log. It logs every event and runs the `;`-separated commands of its text.
struct Probe(u32, &'static str, Log);

impl App for Probe {
    fn title(&self) -> String {
        self.1.to_uppercase()
    }
    fn draw(&mut self, ui: &mut Ui<'_>) {
        if self.1 == "long" {
            // Two text fields, one a byte past what a scene keeps of one; then more than fits.
            ui.mark(W(400), sem::TEXTBOX, 0, &"y".repeat(8000));
            ui.mark(W(401), sem::TEXTBOX, 0, &"z".repeat(8001));
            return (0..300).for_each(|i| ui.mark(W(i), sem::OPTION, 0, &"x".repeat(2000)));
        }
        if self.1 == "board" {
            ui.mark(W(1), sem::GRID, 0, &"0".repeat(4100));
            ui.mark(W(2), sem::GRID, 0, &"1".repeat(20_000));
            ui.mark(W(3), sem::CANVAS, 0, &"line 1 2 3 4 5 6\n".repeat(100));
        }
        if self.1 == "pair" {
            // A row's name and, drawn before it, the detail at its right; a line under them.
            let (r, t) = (ui.rect(), ui.theme());
            ui.text(r.x + 200.0, r.y + 40.0, "1.5 KB", t.small());
            ui.text(r.x + 20.0, r.y + 40.0, "notes.txt", t.body());
            ui.text(r.x + 20.0, r.y + 70.0, "under", t.body());
            return;
        }
        if self.1 != "page" {
            let sense = if self.1 == "board" { ui::Sense::Pad } else { ui::Sense::Click };
            return ui.hit(ui::WidgetId(1), ui.rect(), sense);
        }
        // A heading, a switch that is on, a field, and more text than the window shows.
        ui.heading("Privacy");
        ui.button(W(30), "Reports");
        ui.mark(W(30), sem::SWITCH, sem::CHECKED, "");
        ui.text_field(W(5), "Ada", true, "Name");
        ui.label(&"word ".repeat(2000));
    }
    fn busy(&self) -> bool {
        BUSY.with(|b| b.get() == self.0)
    }
    fn squares(&self, id: u32) -> Option<u32> {
        (self.1 == "board" && id == 1).then_some(9)
    }
    fn ended(&self) -> bool {
        ENDED.with(|b| b.get() == self.0)
    }
    fn has_kernel(&self) -> bool {
        self.1 == "desk"
    }
    fn runs(&self, pid: u32) -> bool {
        self.1 == "desk" && (1000..2000).contains(&pid)
    }
    fn event(&mut self, ev: E, cx: &mut Cx<'_>) -> bool {
        self.2.borrow_mut().push((self.0, ev.clone()));
        let E::Text(cmds) = ev else { return false };
        for cmd in cmds.split(';') {
            match cmd.split_once(' ').unwrap_or((cmd, "")) {
                ("open", arg) => cx.open(arg),
                ("close", _) => cx.close_self(),
                ("fonts", _) => cx.load_fallback_fonts(),
                ("theme", arg) => cx.set_theme(arg),
                ("spawn", _) => _ = cx.kernel.spawn(spin()),
                ("relay", _) => cx.kernel_out(kernel::Effect::Kill { pid: 1001 }),
                ("size", _) => cx.set_size(500, 300),
                ("seen", _) => cx.pref("seen", &cx.ai.model.clone()),
                ("reset", _) => cx.reset(),
                ("copy", arg) => cx.copy(arg),
                ("shown", _) => cx.copy_shown(),
                ("driven", _) => cx.pref("driven", if cx.driven { "yes" } else { "no" }),
                ("agent", _) => ASKS.with(|a| a.take().into_iter().for_each(|r| cx.agent(r))),
                ("pref", kv) => {
                    let (key, value) = kv.split_once('=').unwrap_or((kv, ""));
                    cx.pref(key, value);
                }
                _ => {}
            }
        }
        true
    }
    fn preferred_size(&self) -> Option<(f32, f32)> {
        let i = ["sized", "huge", "nan"].iter().position(|n| *n == self.1)?;
        Some([(400.0, 300.0), (5e3, 5e3), (f32::NAN, 100.0)][i])
    }
    fn icon(&self) -> AppIcon {
        AppIcon { glyph: ui::icon::Glyph::Window, hue: Rgba(self.1.len() as u8, 1, 2, 255) }
    }
    fn compact(&self) -> bool {
        ["welcome", "sized"].contains(&self.1)
    }
    fn frame(&mut self, pid: u32, frame: &[u8], _: &mut Cx<'_>) -> bool {
        let said = [&pid.to_string(), " ", &String::from_utf8_lossy(frame)].concat();
        self.2.borrow_mut().push((self.0, E::Text(said)));
        pid == self.0
    }
    fn closing(&mut self, cx: &mut Cx<'_>) {
        self.2.borrow_mut().push((self.0, E::Text("closing".into())));
        if self.1 == "desk" {
            cx.kernel_out(kernel::Effect::Kill { pid: 1001 });
        }
    }
}

/// A host on a 1280 x 800 screen with welcome and terminal open, window 2
/// focused, settled, its log cleared; `made` counts the apps made.
fn host() -> (Host, Log, Rc<RefCell<u32>>) {
    let (log, n) = (Log::default(), Rc::new(RefCell::new(0)));
    let (l, made) = (log.clone(), n.clone());
    let registry: Registry = Box::new(move |name| {
        let k = KNOWN.split(' ').find(|k| *k == name)?;
        *n.borrow_mut() += 1;
        Some(Box::new(Probe(*n.borrow(), k, l.clone())) as Box<dyn App>)
    });
    let (wm, text) = (Wm::new(Rect::new(0, 32, 1280, 684)), TextSystem::new(SANS.to_vec()));
    let mut h = Host::new(wm, text.unwrap(), Vfs::new(), registry, "Dusk");
    let mut out = Response::default();
    h.open("welcome", Some((680, 480)), &mut out);
    h.open("terminal", None, &mut out);
    h.settle(&mut out);
    log.take();
    (h, log, made)
}

/// What a Probe's `spawn` starts: `spin`, on no console.
fn spin() -> kernel::Spawn {
    let (argv, cwd, roots) = (vec!["spin".into()], "/".into(), vec!["/".into()]);
    let program = kernel::Program::Url("bin/toolbox.wasm".into());
    kernel::Spawn { argv, program, cwd, tty: None, stdout: Stdout::Console, roots }
}

impl Host {
    fn say(&mut self, n: u32, t: &str) -> Response {
        let mut out = Response::default();
        self.deliver(WinId(n), E::Text(t.to_string()), &mut out);
        out
    }
    fn fetch(&mut self, id: u32, got: Result<Vec<u8>, String>) -> Response {
        let mut out = Response::default();
        self.fetched(id, got, &mut out);
        out
    }
    fn rect_of(&self, n: u32) -> Option<Rect> {
        self.wm().layout().iter().find(|p| p.win == WinId(n)).map(|p| p.rect)
    }
    fn names(&self) -> Vec<(u32, &str, bool)> {
        self.wins.iter().map(|w| (w.id.0, &*w.name, !self.live(w.id))).collect()
    }
    /// Window `from` asks `asks` of the desktop.
    fn ask(&mut self, from: u32, asks: Vec<Ask>) -> Response {
        ASKS.with(|a| *a.borrow_mut() = asks);
        self.say(from, "agent")
    }
    /// The overlay acts: `act` as act `id`.
    fn acts(&mut self, id: u32, act: Act) -> Response {
        self.ask(0, vec![Ask::Act { id, act: act.encode() }])
    }
}

/// Each Acted heard by Probe `n`: its id, code and scene.
fn heard(log: &Log, n: u32) -> Vec<(u32, u16, Scene)> {
    let acted = |(p, e): &(u32, E)| match e {
        E::Agent(Event::Acted { id, code, scene, .. }) if *p == n => {
            Some((*id, *code, Scene::decode(scene).unwrap_or_default()))
        }
        _ => None,
    };
    log.borrow().iter().filter_map(acted).collect()
}

#[test]
fn apps_open_placed_for_the_screen() {
    let (mut h, log, _) = host();
    // A compact app (welcome) centered at its size; the next app large, cascaded.
    let large = |x, y| Some(Rect::new(x, y, 1088, 581));
    assert_eq!([h.rect_of(1), h.rect_of(2)], [Some(Rect::new(300, 134, 680, 480)), large(28, 60)]);
    h.say(2, "open sized;open nope;open huge;open nan");
    assert_eq!(h.names()[2..], [(3, "sized", false), (4, "huge", false), (5, "nan", false)]);
    // A compact app at its preferred content size, centered, among other windows; the others
    // large (whatever size they prefer), cascaded from the top window or the area's corner.
    assert_eq!(h.rect_of(3), Some(Rect::new(439, 203, 402, 341)));
    assert_eq!([h.rect_of(4), h.rect_of(5)], [large(28, 60), large(56, 88)]);
    assert_eq!(h.focused_app(), Some(WinId(5)));
    h.settle(&mut Response::default());
    let r = rectf(h.rect_of(3).unwrap());
    assert_eq!(content_rect(r), RectF::new(r.x + 1.0, r.y + 40.0, 400.0, 300.0));
    let evs = log.take();
    assert!(evs.contains(&(3, E::Resized { w: 400.0, h: 300.0 })));
    assert!(evs.contains(&(2, E::Focus(false))) && evs.contains(&(5, E::Focus(true))));
    // Content is laid out, then clipped.
    let (mut list, layout) = (DrawList::new(), RectF::new(10.0, 50.0, 400.0, 300.0));
    let (clip, st) = (RectF::new(0.0, 0.0, 200.0, 100.0), UiState::default());
    h.draw_content(&mut list, WinId(1), [layout, clip], &THEMES[1], st);
    assert_eq!(h.win(WinId(1)).unwrap().hits[0].rect, RectF::new(10.0, 50.0, 190.0, 50.0));
    h.draw_content(&mut list, WinId(1), [RectF::default(), clip], &THEMES[1], st);
    assert!(h.win(WinId(1)).unwrap().hits.is_empty());
    assert_eq!(list.clip(), RectF::new(-1e9, -1e9, 2e9, 2e9));
    // Alone, a main app opens maximized and restores to its large size; a compact one does not.
    let mut out = Response::default();
    for (name, max) in [("terminal", true), ("welcome", false)] {
        let (mut h, _, _) = host();
        h.apply(Cmd::Close(WinId(1)));
        h.apply(Cmd::Close(WinId(2)));
        h.open(name, None, &mut out);
        let p = h.wm().layout()[0];
        assert_eq!(p.state == wm::State::Maximized, max, "{name}");
        h.apply(Cmd::Restore(p.win));
        assert_eq!(h.rect_of(p.win.0), large(96, 83), "{name}");
    }
    // On a narrow work area every window opens maximized and stays so.
    let (mut h, _, _) = host();
    h.apply(Cmd::SetArea(Rect::new(0, 44, 600, 500)));
    assert!(h.narrow());
    h.open("sized", None, &mut out);
    h.apply(Cmd::Restore(WinId(1)));
    h.apply(Cmd::SnapTo { win: WinId(2), snap: wm::Snap::Left });
    h.settle(&mut out);
    let states: Vec<_> = h.wm().layout().iter().map(|p| (p.state, p.rect)).collect();
    assert_eq!(states, [(wm::State::Maximized, h.wm().area()); 3]);
}

#[test]
fn windows_a_narrow_area_maximized_come_back_as_they_were_when_it_widens() {
    // Welcome free, the terminal snapped, a third maximized by the person.
    let (mut h, _, _) = host();
    let (mut out, wide) = (Response::default(), h.wm().area());
    h.apply(Cmd::SnapTo { win: WinId(2), snap: wm::Snap::Left });
    h.say(2, "open sized");
    h.apply(Cmd::Maximize(WinId(3)));
    let before = h.wm().layout();
    for area in [Rect::new(0, 44, 600, 500), Rect::new(0, 44, 390, 600)] {
        h.apply(Cmd::SetArea(area));
        h.apply(Cmd::Restore(WinId(1)));
        h.settle(&mut out);
        assert!(h.wm().layout().iter().all(|p| p.state == wm::State::Maximized));
    }
    h.apply(Cmd::SetArea(wide));
    h.settle(&mut out);
    assert_eq!(h.wm().layout(), before);
    // Put back once: maximized again on a wide area, it stays so.
    h.apply(Cmd::Maximize(WinId(1)));
    h.settle(&mut out);
    assert_eq!(h.wm().layout()[0].state, wm::State::Maximized);
}

#[test]
fn the_home_screen_lists_every_app_and_the_persons_own_with_their_sigils() {
    let (mut h, _, _) = host();
    let mine = [Vfs::HOME, "/apps"].concat();
    h.vfs.mkdir_all(&mine).unwrap();
    for f in [&*[&mine, "/notes.app"].concat(), &[Vfs::HOME, "/x.app"].concat(), "/apps/demo.app"] {
        h.vfs.write(f, b"x").unwrap();
    }
    // The apps the registry knows, in the order asked, then ~/apps's (never ~'s or /apps's).
    let apps = h.home(&["files", "nope", "welcome", "about"]);
    let got: Vec<_> = apps.iter().map(|e| (&*e.name, &*e.label, e.mark.is_some())).collect();
    let notes = [&mine, "/notes.app"].concat();
    let want =
        [("files", "Files", false), ("welcome", "Welcome", false), ("about", "About", false)];
    assert_eq!(got, [&want[..], &[(&notes, "Notes", true)]].concat());
    // A `.app` file's sigil and hue come from its file name, wherever it is and whoever draws it.
    let seed = sigil("notes.app");
    assert!(seed.is_some() && seed == sigil(&notes) && seed != sigil("/apps/x.app"));
    assert_eq!(
        (sigil("studio:/apps/notes.app"), sigil("files"), sigil("/apps/notes.ap")),
        (None, None, None)
    );
    let hue = ui::theme::app_tint(seed.unwrap());
    assert_eq!(
        (apps[3].icon.hue, h.icon("/apps/counter.app").map(|i| i.hue)),
        (hue, Some(ui::theme::app_tint(sigil("counter.app").unwrap())))
    );
    // Its mark: the icon its header draws, else (none, or one that does not read whole) its
    // sigil; its hue the name's either way. Another app has none.
    let x = ui::icon::Made::parse(b"line 5 5 19 19 line 5 19 19 5").ok().map(Mark::Made);
    assert_eq!(apps[3].mark, seed.map(Mark::Sigil));
    for (icon, want) in [("// icon: line 5 5 19 19 line 5 19 19 5", x), ("// icon: X", None)] {
        h.vfs
            .write(
                &notes,
                [
                    "// Notes.
",
                    icon,
                    "
label 1;
",
                ]
                .concat()
                .as_bytes(),
            )
            .unwrap();
        let mark = want.or(seed.map(Mark::Sigil));
        assert_eq!(
            (h.mark(&notes), h.home(&[])[0].mark, h.home(&[])[0].icon.hue),
            (mark, mark, hue)
        );
    }
    assert_eq!(
        (h.mark("files"), h.mark(&[&mine, "/gone.app"].concat())),
        (None, sigil("gone.app").map(Mark::Sigil))
    );
}

#[test]
fn closed_apps_wait_to_be_reaped_and_their_processes_die_with_them() {
    let (mut h, log, _) = host();
    // A closed app asks for nothing more and hears nothing more.
    assert!(h.say(2, "close;fonts;open terminal").effects.is_empty());
    assert_eq!(h.names(), [(1, "welcome", false), (2, "terminal", true)]);
    log.take();
    assert_eq!((h.focused_app(), h.wm().focused()), (Some(WinId(1)), Some(WinId(1))));
    h.say(2, "open welcome");
    h.tick(false, &mut Response::default());
    assert!(log.take().is_empty(), "a frame's tick is only for apps that animate");
    h.tick(true, &mut Response::default());
    h.settle(&mut Response::default());
    assert!(log.take().iter().all(|e| e.0 == 1));
    // A window closed in the wm directly is marked when the host settles.
    h.apply(Cmd::Close(WinId(1)));
    h.settle(&mut Response::default());
    assert!(h.names().iter().all(|w| w.2));
    h.reap(WinId(2));
    h.reap(WinId(9));
    assert_eq!(h.names(), [(1, "welcome", true)]);
    // Processes wake their window and die with it.
    let (mut h, log, _) = host();
    h.kernel.set_isolated(true);
    let spawned = |pid| Effect::Kernel(kernel::Effect::Spawn { pid, sab: true });
    assert_eq!(h.say(2, "spawn;spawn").effects, [spawned(2), spawned(3)]);
    // What pid 2 sends wakes window 2 alone.
    let mut out = Response::default();
    for msg in [Msg::Ready { version: VERSION }, Msg::Exit { status: 3 }] {
        h.kernel_in(KernelIn::Msg { pid: 2, msg: msg.encode() }, &mut out);
    }
    assert_eq!((&log.take()[1..], h.kernel.reap(2)), (&[(2, E::Io)][..], Some(3)));
    // Reaping a live window does nothing; reaped once closed, it kills pid 3.
    h.reap(WinId(2));
    assert!(h.say(2, "close").effects.is_empty() && h.wins.len() == 2);
    h.reap(WinId(2));
    h.pump(&mut out);
    assert!(out.effects.contains(&Effect::Kernel(kernel::Effect::Kill { pid: 3 })));
}

#[test]
fn frames_reach_every_app_and_closing_windows_hear_it_first() {
    let (mut h, log, _) = host();
    h.kernel.set_isolated(true);
    h.say(2, "spawn");
    // A frame goes to the apps, never to the platform; its reply does.
    let mut out = Response::default();
    h.kernel_in(KernelIn::Msg { pid: 2, msg: [&[0x20][..], b"hi"].concat() }, &mut out);
    let reply = kernel::Effect::Reply { pid: 2, errno: 0, data: vec![] };
    assert_eq!((out.effects, out.redraw), (vec![Effect::Kernel(reply)], true));
    let said = |n: u32, t: &str| (n, E::Text(t.into()));
    assert_eq!(log.take()[1..], [said(1, "2 hi"), said(2, "2 hi")]);
    // Size resizes the window's content, keeping its corner.
    let r = h.rect_of(2).unwrap();
    h.say(2, "size");
    assert_eq!(h.rect_of(2), Some(Rect::new(r.x, r.y, 502, 300 + TITLEBAR_H as i32 + 1)));
    // Closing, by the wm or by the app itself, tells the app first, once.
    log.take();
    h.apply(Cmd::Close(WinId(2)));
    h.say(1, "close");
    h.apply(Cmd::Close(WinId(2)));
    assert_eq!(log.take(), [said(2, "closing"), (1, E::Text("close".into())), said(1, "closing")]);
}

#[test]
fn apps_get_icons_labels_themes_and_fonts_fetched_once_in_order() {
    let (mut h, _, made) = host();
    assert!(!h.theme.is_running(0.0));
    h.say(1, "theme Dawn;open launcher;theme nope");
    h.settle(&mut Response::default());
    assert_eq!((h.theme.current().name, h.wins.len()), ("Dawn", 2));
    assert!(h.theme.is_running(0.0));
    // Icons come from running apps, else from the registry, once.
    let icon = |name: &str| {
        Some(AppIcon { glyph: ui::icon::Glyph::Window, hue: Rgba(name.len() as u8, 1, 2, 255) })
    };
    assert_eq!((h.icon("terminal"), *made.borrow()), (icon("terminal"), 2));
    assert_eq!((h.icon("sized"), h.icon("sized")), (icon("sized"), icon("sized")));
    assert_eq!((h.icon("nope"), h.icon("nope"), *made.borrow()), (None, None, 3));
    let labels = ["terminal", "/apps/counter.app", "/tmp/éclair.app", ""].map(app_label);
    assert_eq!(labels, ["Terminal", "Counter", "Éclair", ""]);
    // Pool's window is `links` to the registry (`pool` is the mesh's program); a file is itself.
    assert_eq!(["links", "pool", "/apps/links.app"].map(app_label), ["Pool", "Pool", "Links"]);
    // Fonts are fetched once and added in order.
    let fetch = |id, f| Effect::Fetch { id, url: format!("fonts/symbols-{f}.ttf") };
    assert_eq!(h.say(1, "fonts;fonts").effects, [fetch(1, "a"), fetch(2, "b")]);
    assert!(h.say(1, "fonts").effects.is_empty());
    // b waits for a; repeats and unknown ids do nothing.
    assert!(!h.fetch(2, Ok(SYM_B.to_vec())).redraw);
    assert!(h.fetch(1, Ok(SYM_A.to_vec())).redraw && h.text.fallback_count() == 2);
    for id in [0, 1, 2, 3] {
        assert_eq!(h.fetch(id, Ok(SYM_A.to_vec())), Response::default());
    }
    for first in [Err("404".to_string()), Ok(vec![1, 2, 3])] {
        let (mut h, _, _) = host();
        h.say(1, "fonts");
        assert!(!h.fetch(1, first).redraw && h.fetch(2, Ok(SYM_B.to_vec())).redraw);
        assert_eq!(h.text.fallback_count(), 1);
    }
    let (mut h, _, _) = host();
    h.text.add_fallback(SYM_A.to_vec()).unwrap();
    assert!(h.say(1, "fonts").effects.is_empty());
    // Apps see the AI settings; preferences leave as effects, the AI model's and the grain's
    // updating what apps see.
    h.ai.model = "m".into();
    let pref = |k: &str, v: &str| Effect::Pref { key: k.into(), value: v.into() };
    let prefs =
        [pref("seen", "m"), pref("ai.model", "l"), pref("dock", "left"), pref("grain", "off")];
    assert_eq!(h.say(1, "seen;pref ai.model=l;pref dock=left;pref grain=off").effects, prefs);
    assert_eq!((h.ai.model.as_str(), h.grain), ("l", false));
}

#[test]
fn tweens_ease_out_from_their_first_frame_replays_scale_and_themes_crossfade() {
    assert_eq!([-1.0, f32::NAN, 0.0, 1.0, 9.0].map(ease), [0.0, 0.0, 0.0, 1.0, 1.0]);
    let samples: Vec<f32> = (1..10).map(|i| ease(i as f32 / 10.0)).collect();
    assert!(samples.windows(2).all(|w| w[0] < w[1]));
    assert!(samples[1] > 0.5 && samples[4] > 0.85 && samples[8] < 1.0);
    let mut t = Tween::new(0.0);
    assert!(!t.is_running(0.0) && t.value(5.0) == 0.0);
    // Pending until armed, however long after; arming again changes nothing.
    t.to(10.0, 1000.0, 100.0);
    assert!(t.is_running(5000.0) && t.value(5000.0) == 0.0);
    t.arm(2000.0);
    t.arm(2050.0);
    assert_eq!((t.value(2000.0), t.value(2100.0), t.target()), (0.0, 10.0, 10.0));
    let mid = t.value(2050.0);
    assert!(mid > 5.0 && mid < 10.0 && !t.is_running(2100.0));
    // Retargeting starts from where it is; the same target changes nothing.
    t.to(20.0, 2050.0, 100.0);
    assert_eq!(t.value(2050.0), mid);
    t.to(20.0, 2060.0, 100.0);
    assert_eq!(t.value(2070.0), mid);
    // Chasing keeps a running course; at rest it jumps.
    t.arm(2050.0);
    t.chase(30.0, 2075.0);
    assert!(t.value(2075.0) < 30.0 && t.value(2150.0) == 30.0);
    t.chase(40.0, 2150.0);
    assert_eq!(t.value(2150.0), 40.0);
    // A rect moves linearly; fading out lags (t squared), fading in does not.
    let (a, b) = (Vis::at(RectF::new(0.0, 0.0, 10.0, 20.0)), RectF::new(10.0, 10.0, 30.0, 40.0));
    let out = a.lerp(Vis { a: 0.0, s: 0.5, ..Vis::at(b) }, 0.5);
    assert_eq!((out.rect, out.s, out.a), (RectF::new(5.0, 5.0, 20.0, 30.0), 0.75, 0.75));
    assert_eq!(Vis { a: 0.0, ..a }.lerp(a, 0.5).a, 0.5);
    // Replays scale, move and fade every kind.
    let mut src = DrawList::new();
    let r = RectF::new(100.0, 100.0, 40.0, 20.0);
    src.push_clip(RectF::new(90.0, 90.0, 100.0, 100.0));
    src.fill(r, 4.0, Rgba(1, 2, 3, 200));
    src.border(r, 4.0, 2.0, Rgba(1, 2, 3, 100));
    src.shadow(r, 4.0, 10.0, Rgba(0, 0, 0, 255));
    src.icon(r, gfx::Icon::Square, 2.0, Rgba(9, 9, 9, 255));
    src.glyph(r, RectF::new(1.0, 2.0, 3.0, 4.0), Rgba(5, 5, 5, 255));
    src.gradient(r, 4.0, Rgba(1, 1, 1, 255), Rgba(2, 2, 2, 51), -1.5);
    src.glow(r, Rgba(7, 7, 7, 100));
    src.grain(r, 20, -3.0);
    src.segment(r, 6.0, true, Rgba(4, 4, 4, 255));
    let vis = Vis { rect: RectF::new(0.0, 0.0, 200.0, 200.0), s: 0.5, dx: 10.0, dy: -10.0, a: 0.5 };
    let mut dst = DrawList::new();
    replay(&mut dst, &src, vis);
    let out = dst.instances();
    assert_eq!(out.len(), 9);
    for (o, i) in out.iter().zip(src.instances()) {
        assert_eq!((o.kind, o.uv, o.rect), (i.kind, i.uv, [110.0, 90.0, 20.0, 10.0]));
        assert_eq!(o.clip, [105.0, 85.0, 50.0, 50.0]);
        assert_eq!((o.color.3, o.color2.3), (i.color.3.div_ceil(2), i.color2.3.div_ceil(2)));
    }
    let params: Vec<_> = out.iter().map(|o| (o.radius, o.p0, o.p1)).collect();
    let icon = gfx::Icon::Square as u8 as f32;
    let want = [(2.0, 0.0, 0.0), (2.0, 1.0, 0.0), (2.0, 5.0, 0.0), (0.0, icon, 1.0)];
    assert_eq!(params[..4], want);
    assert_eq!((params[5].1, params[7].1), (-1.5, -3.0));
    assert_eq!(out[7].kind, Kind::Grain as u8 as f32);
    assert_eq!((out[8].kind, params[8]), (Kind::Line as u8 as f32, (0.0, 3.0, 1.0)));
    assert!(Vis::at(r).is_plain() && !vis.is_plain());
    // Faded to nothing, nothing is drawn.
    replay(&mut dst, &src, Vis { a: 0.0, ..vis });
    assert_eq!(dst.len(), 9);
    // Themes crossfade and switch by name.
    let [mid, dawn, mono, _] = &THEMES;
    assert_eq!(blend(mid, dawn, 0.0).base, mid.base);
    assert_eq!((blend(mid, dawn, 1.0), blend(dawn, mid, 1.0)), (*dawn, *mid));
    let half = blend(mid, mono, 0.5);
    assert_eq!((half.name, half.grain), ("Mono Dark", 7));
    // Mono Dark has no lights: Dusk's stay in place and fade out.
    let (g, h) = (mid.glows[0], half.glows[0]);
    assert_eq!((h.cx, h.rx, h.color), (g.cx, g.rx, g.color.with_alpha(45)));
    assert_eq!(blend(mono, mid, 0.5).glows[1].cy, mid.glows[1].cy);
    assert_eq!(blend(mono, mono, 0.3), *mono);
    let mut t = Themes::new("DAWN");
    assert_eq!(t.current().name, "Dawn");
    assert!(!t.set("nope", 0.0, 200.0) && !t.set("dawn", 0.0, 200.0) && !t.is_running(0.0));
    assert!(!t.set("mono", 100.0, 200.0) && t.set("mono dark", 100.0, 200.0));
    assert_eq!((t.current().name, t.at(100.0).base), ("Mono Dark", dawn.base));
    assert!(t.is_running(5000.0));
    t.arm(1000.0);
    assert_eq!((t.at(1000.0).grain, t.at(1100.0).grain), (6, 5));
    assert_eq!((t.at(1200.0), t.is_running(1200.0)), (*mono, false));
    assert_eq!(Themes::new("Mono").current().name, "Mono Dark");
}

#[test]
fn frames_have_controls_edges_and_snap_zones() {
    use frame::*;
    let r = RectF::new(100.0, 50.0, 400.0, 300.0);
    let [min, max, close] = controls(r, CTL_STEP).unwrap();
    assert_eq!((min.x, max.x, close.x, close.y), (436.0, 456.0, 476.0, 64.0));
    assert_eq!(hit_box(close, CTL_STEP), RectF::new(472.0, 60.0, 20.0, 20.0));
    let none =
        (controls(RectF { w: 91.0, ..r }, CTL_STEP), controls(RectF { h: 39.0, ..r }, CTL_STEP));
    assert_eq!(none, (None, None));
    // For a finger: hit boxes a fingertip wide, kept inside the window.
    let [min, _, close] = controls(r, TOUCH_STEP).unwrap();
    let touch = RectF::new(456.0, 48.0, 44.0, 44.0);
    assert_eq!((min.x, close.x, hit_box(close, TOUCH_STEP)), (384.0, 472.0, touch));
    assert_eq!(controls(RectF { w: 187.0, ..r }, TOUCH_STEP), None);
    let at = |x, y| edge(r, x, y);
    let sides = [at(98.0, 200.0), at(502.0, 200.0), at(300.0, 52.0), at(300.0, 349.0)];
    assert_eq!(sides, [Some((-1, 0)), Some((1, 0)), Some((0, -1)), Some((0, 1))]);
    let corners = [at(101.0, 60.0), at(110.0, 51.0), at(499.0, 340.0), at(102.0, 349.0)];
    assert_eq!(corners, [Some((-1, -1)), Some((-1, -1)), Some((1, 1)), Some((-1, 1))]);
    assert_eq!([at(300.0, 200.0), at(96.0, 200.0), at(f32::NAN, 0.0)], [None; 3]);
    let cursors = [(-1, 0), (0, 1), (1, 1), (1, -1)].map(edge_cursor);
    let want = [Cursor::EwResize, Cursor::NsResize, Cursor::NwseResize, Cursor::NeswResize];
    assert_eq!(cursors, want);
    let w = Rect::new(100, 100, 400, 300);
    assert_eq!(resized(w, (-1, 0), (-50.0, 9.0), 32), Rect::new(50, 100, 450, 300));
    assert_eq!(resized(w, (-1, -1), (300.0, -300.0), 32), Rect::new(180, 32, 320, 368));
    assert_eq!(resized(w, (1, 1), (-500.0, f32::NAN), 32), Rect::new(100, 100, 320, 300));
    let z = |x, y| zone((1280.0, 800.0), x, y);
    let snap = |s| Some(Zone::Snap(s));
    let edges = [z(3.0, 400.0), z(1276.0, 400.0), z(640.0, 6.0), z(640.0, 7.0)];
    assert_eq!(edges, [snap(wm::Snap::Left), snap(wm::Snap::Right), Some(Zone::Max), None]);
    let corners = [z(20.0, 20.0), z(1260.0, 790.0)];
    assert_eq!(corners, [snap(wm::Snap::TopLeft), snap(wm::Snap::BottomRight)]);
    assert_eq!(Zone::Max.rect(Rect::new(0, 32, 1280, 684)), Rect::new(0, 32, 1280, 684));
}

#[test]
fn glyphs_draw_on_whole_pixels_and_time_reads_as_the_bar_shows_it() {
    use paint::*;
    let (text, mut list) = (TextSystem::new(SANS.to_vec()).unwrap(), DrawList::new());
    let c = RectF::new(100.0, 14.0, 12.0, 12.0);
    let [fill, ink] = [Rgba(1, 1, 1, 255), Rgba(2, 2, 2, 255)];
    let glyphs = [(0, false), (1, false), (1, true), (2, false)];
    glyphs.into_iter().for_each(|(i, max)| control_glyph(&mut list, &text, c, i, max, [fill, ink]));
    let rects: Vec<[f32; 4]> = list.instances().iter().map(|i| i.rect).collect();
    let want = [103., 20., 6., 1., 103., 17., 6., 6., 105., 16., 5., 5., 102., 19., 5., 5.];
    assert_eq!(rects[..4].concat(), want);
    assert_eq!((list.len(), list.instances()[3].color, list.instances()[5].kind), (6, fill, 3.0));
    let fades = (faded(ink, 0.5), faded(ink, 9.0), faded(ink, f32::NAN));
    assert_eq!(fades, (Rgba(2, 2, 2, 128), ink, Rgba(2, 2, 2, 0)));
    assert_eq!((px(&text, 1.0), px(&text, 0.2)), (1.0, 1.0));
    // Local time reads as the bar shows it.
    let t = LocalTime { year: 2026, month: 10, day: 1, weekday: 3, hour: 9, minute: 5 };
    assert_eq!((t.date(), t.clock()), ("Wed 1 Oct".to_string(), "09:05".to_string()));
    let odd = LocalTime { day: 31, month: 0, weekday: 9, hour: 23, minute: 59, ..t };
    assert_eq!((odd.date(), odd.clock()), ("Tue 31 Jan".to_string(), "23:59".to_string()));
    assert_eq!(LocalTime::default().date(), "Sun 0 Jan");
}

#[test]
fn a_window_on_a_file_counts_as_its_app() {
    let names = ["studio:/apps/x.app", "files:/tmp", "studio", "/apps/a:b.app"];
    assert_eq!(names.map(app_of), ["studio", "files", "studio", "/apps/a:b.app"]);
}

#[test]
fn the_scene_holds_each_window_its_hits_its_marks_and_the_text_that_shows() {
    let (mut h, _, _) = host();
    h.open("page", None, &mut Response::default());
    h.apply(Cmd::Minimize(WinId(1)));
    (h.agent.screen, h.agent.apps, h.agent.touch) = ((1280.0, 800.0), vec!["page".into()], true);
    assert!(h.open_overlay() && h.win(OVERLAY).is_some() && !h.live(OVERLAY));
    h.text.atlas_mut().take_dirty();
    let s = h.scene();
    let head = (s.w, s.h, s.touch, &*s.theme, s.focus, &*s.apps);
    assert_eq!(head, (1280, 800, true, "Dusk", 3, &["page".to_string()][..]));
    // Shown windows top first, then the minimized; never the overlay.
    let wins: Vec<_> = s.wins.iter().map(|w| (w.id, &*w.app, &*w.title, w.state)).collect();
    let want =
        [(3, "page", "PAGE", 0), (2, "terminal", "TERMINAL", 0), (1, "welcome", "WELCOME", 2)];
    assert_eq!(wins, want);
    let (page, c) = (&s.wins[0], content_rect(rectf(h.rect_of(3).unwrap())));
    let r = h.rect_of(3).unwrap();
    assert_eq!(page.rect.map(i32::from), [r.x, r.y, r.w, r.h]);
    let marks: Vec<_> = page.marks.iter().map(|m| (m.id, m.role, m.flags, &*m.value)).collect();
    assert_eq!(
        marks,
        [(30, sem::SWITCH, sem::CHECKED, ""), (5, sem::TEXTBOX, sem::FOCUSED, "Ada")]
    );
    let hits: Vec<_> = page.hits.iter().map(|h| (h.id, h.sense)).collect();
    assert_eq!(hits, [(30, 0), (5, 1)]);
    // The text drawn, as lines; only what shows in the window.
    let runs: Vec<&str> = page.runs.iter().map(|r| &*r.text).collect();
    assert_eq!(runs[..3], ["Privacy", "Reports", "Ada"]);
    assert!(runs[3].starts_with("word word") && runs.len() < 60, "{}", runs.len());
    assert!(page.runs.iter().all(|r| f32::from(r.rect[1]) < c.y + c.h));
    assert!(s.wins[2].hits.is_empty() && s.wins[2].runs.is_empty());
    // Reading the screen drew nothing on the atlas.
    assert!(h.text.atlas_mut().take_dirty().is_none());
    // A grid's mark keeps every square of a big board, a canvas's mark its shapes; past 12 KiB
    // it is cut, and says so.
    h.open("board", None, &mut Response::default());
    let s = h.scene();
    let lens: Vec<_> =
        s.wins[0].marks.iter().map(|m| (m.value.len(), m.value.ends_with('…'))).collect();
    assert_eq!(lens, [(4100, false), (12 << 10, true), (1700, false)]);
    assert_eq!(s.wins[0].hits[0].sense, 0, "a pad reads as a click");
    // However much the windows say, the scene stays within 64 KiB as sent (the top windows
    // first), a mark's value within 512 bytes, cut ones saying so. A text field's is kept up to
    // 8,000 bytes, a report's most, so the person asked can be shown all a field would send;
    // past that it is cut, and says so.
    h.open("long", None, &mut Response::default());
    let (s, room) = (h.scene(), agent::SCENE);
    let marks = &s.wins[0].marks;
    assert!((room - 600..=room).contains(&s.encode().len()) && marks.len() > 80);
    let fields: Vec<_> = marks[..2].iter().map(|m| (m.value.len(), &m.value[7996..])).collect();
    assert_eq!(fields, [(8000, "yyyy"), (8000, "z…")]);
    assert!(marks[2..].iter().all(|m| m.value.len() == 512 && m.value.ends_with('…')));
}

#[test]
fn windows_held_move_snap_maximize_on_a_double_click_and_resize() {
    // Welcome, its titlebar held: under 4 px of travel nothing moves; then it follows exactly.
    let (mut h, _, _) = host();
    let (screen, mut last, rect) = ((1280.0, 800.0), None, |x, y| Rect::new(x, y, 680, 480));
    let mut g = h.grab(WinId(1), (400.0, 150.0), None, (0.0, &mut last)).unwrap();
    assert!(!h.drag(&mut g, (402.0, 151.0), screen) && h.rect_of(1) == Some(rect(300, 134)));
    assert!(h.drag(&mut g, (500.0, 250.0), screen) && h.rect_of(1) == Some(rect(400, 234)));
    h.drop_grab(g);
    // Two presses within 350 ms maximize (the second holds nothing), two more restore; further
    // apart they are two holds.
    let (max, up) = (wm::State::Maximized, wm::State::Normal);
    for (t, gap, state) in [(2000.0, 300.0, max), (3000.0, 300.0, up), (4000.0, 400.0, up)] {
        let r = h.rect_of(1).unwrap();
        let at = (r.x as f32 + 100.0, r.y as f32 + 10.0);
        h.grab(WinId(1), at, None, (t, &mut last));
        let held = h.grab(WinId(1), at, None, (t + gap, &mut last)).is_some();
        let p = h.wm().layout().into_iter().find(|p| p.win == WinId(1)).unwrap();
        assert_eq!((held, p.state), (gap > 350.0, state));
    }
    assert_eq!(h.rect_of(1), Some(rect(400, 234)));
    // Dropped near the screen's edges it snaps there, at its top it maximizes; held again, a
    // snapped or maximized window comes back to its normal size under the pointer, as far
    // across, animated.
    let tos = [(3.0, 400.0), (1278.0, 400.0), (10.0, 10.0), (1270.0, 790.0), (640.0, 4.0)];
    let snaps = [Some(Snap::Left), Some(Snap::Right), Some(Snap::TopLeft), Some(Snap::BottomRight)];
    for (to, snap) in tos.into_iter().zip(snaps.into_iter().chain([None])) {
        let r = rectf(h.rect_of(1).unwrap());
        let at = (r.x + r.w / 2.0, r.y + 10.0);
        let mut g = h.grab(WinId(1), at, None, (9000.0, &mut None)).unwrap();
        h.drag(&mut g, (at.0 + 20.0, at.1 + 20.0), screen);
        h.drag(&mut g, to, screen);
        let zone = g.zone().unwrap().rect(h.wm().area());
        h.drop_grab(g);
        let p = h.wm().layout().into_iter().find(|p| p.win == WinId(1)).unwrap();
        assert_eq!((p.snap, p.state == max, p.rect), (snap, snap.is_none(), zone));
    }
    let mut g = h.grab(WinId(1), (320.0, 42.0), None, (9000.0, &mut None)).unwrap();
    assert!(!h.drag(&mut g, (600.0, 300.0), screen) && h.rect_of(1) == Some(rect(430, 290)));
    // An edge or corner resizes: the left edge moves, the right one stays, the size stays legal,
    // and the top stops at the work area's.
    let (mut h, _, _) = host();
    let drags = [
        ((-1, 0), (300.0, 300.0), (250.0, 300.0), Rect::new(250, 134, 730, 480)),
        ((-1, 0), (250.0, 300.0), (900.0, 300.0), Rect::new(660, 134, 320, 480)),
        ((0, -1), (800.0, 134.0), (800.0, 0.0), Rect::new(660, 32, 320, 582)),
        ((1, 1), (980.0, 614.0), (1100.0, 700.0), Rect::new(660, 32, 440, 668)),
    ];
    for (edge, from, to, want) in drags {
        let mut g = h.grab(WinId(1), from, Some(edge), (0.0, &mut None)).unwrap();
        assert!(h.drag(&mut g, to, screen) && h.rect_of(1) == Some(want), "{want:?}");
    }
}

#[test]
fn a_keyboard_that_shortens_the_page_squeezes_free_windows_until_it_goes() {
    // Welcome and the terminal free, the person typing: the keyboard takes half the page, then
    // grows a bar, then goes. The work area of a page `h` tall leaves 116 px.
    let (mut h, _, _) = host();
    let (area, page) = (|t: f32| Rect::new(0, 32, 1280, t as i32 - 116), |t| (1280.0, t));
    let before = h.wm().layout();
    for (from, to) in [(800.0, 450.0), (450.0, 420.0)] {
        h.resize((page(from), page(to)), area(to), true);
        assert_ne!(h.wm().layout(), before);
    }
    h.resize((page(420.0), page(800.0)), area(800.0), true);
    assert_eq!(h.wm().layout(), before);
    // A window moved while the keyboard is up stays where it was put; the others come back.
    h.resize((page(800.0), page(450.0)), area(450.0), true);
    h.apply(Cmd::Move { win: WinId(2), x: 40, y: 60 });
    let moved = h.rect_of(2);
    h.resize((page(450.0), page(800.0)), area(800.0), true);
    assert_eq!((h.rect_of(2), h.rect_of(1)), (moved, Some(before[0].rect)));
    // Not typing, a shorter page is just a smaller screen: nothing comes back.
    h.resize((page(800.0), page(450.0)), area(450.0), false);
    let short = h.wm().layout();
    h.resize((page(450.0), page(800.0)), area(800.0), false);
    assert_eq!(h.wm().layout(), short);
}

#[test]
fn a_keyboard_gone_every_window_returns_to_the_size_it_had_whatever_it_was() {
    // Welcome maximized, the terminal snapped right, a third window minimized, a fourth
    // minimized while maximized, and the person typing in a fifth, free: every one of them has
    // a size to return to, and the keyboard shortens them all.
    let (mut h, _, _) = host();
    for name in ["files", "about", "page"] {
        h.open(name, Some((700, 500)), &mut Response::default());
    }
    let (maximize, minimize) = (|n| Cmd::Maximize(WinId(n)), |n| Cmd::Minimize(WinId(n)));
    let snap = Cmd::SnapTo { win: WinId(2), snap: Snap::Right };
    for cmd in [maximize(1), snap, minimize(3), maximize(4), minimize(4), Cmd::Focus(WinId(5))] {
        h.apply(cmd);
    }
    let sizes =
        |h: &Host| (1..=5).map(|n| h.wm().normal_rect(WinId(n)).unwrap()).collect::<Vec<_>>();
    let (before, hash) = (sizes(&h), h.wm().state_hash());
    let (area, page) = (|t: f32| Rect::new(0, 32, 1280, t as i32 - 116), |t| (1280.0, t));
    // The keyboard comes, grows a bar, and goes: each is as it was (only the free one that
    // showed was), and nothing else of any window has changed.
    h.resize((page(800.0), page(450.0)), area(450.0), true);
    assert!(sizes(&h).iter().zip(&before).all(|(now, was)| now.h < was.h), "{:?}", sizes(&h));
    h.resize((page(450.0), page(420.0)), area(420.0), true);
    h.resize((page(420.0), page(800.0)), area(800.0), true);
    assert_eq!((sizes(&h), h.wm().state_hash()), (before.clone(), hash));
    // One the person restored while the keyboard was up comes back too; one resized then
    // stays as it was put.
    h.resize((page(800.0), page(450.0)), area(450.0), true);
    let put = Rect::new(40, 60, 500, 300);
    let _ = (h.apply(Cmd::Restore(WinId(1))), h.apply(Cmd::Resize { win: WinId(5), rect: put }));
    h.resize((page(450.0), page(800.0)), area(800.0), true);
    assert_eq!(sizes(&h), [before[0], before[1], before[2], before[3], put]);
    assert_eq!(h.rect_of(1), Some(before[0]), "restored, at its own size");
}

#[test]
fn the_overlay_acts_as_a_person_and_hears_once_the_screen_settles() {
    let (mut h, log, made) = host();
    h.open_overlay();
    let me = *made.borrow();
    h.now_ms = 1000.0;
    // A click raises the window, tells it its focus, then presses its widget's middle: the
    // events a person's press and release make. The overlay hears the screen after.
    h.acts(1, Act::Click { win: 1, id: 1 });
    let c = content_rect(rectf(h.rect_of(1).unwrap()));
    let down = E::PointerDown { x: c.w / 2.0, y: c.h / 2.0, id: Some(W(1)) };
    let to_1: Vec<E> = log.borrow().iter().filter(|e| e.0 == 1).map(|e| e.1.clone()).collect();
    assert_eq!(to_1, [E::Focus(true), down, E::Click(W(1))]);
    let got = heard(&log, me);
    assert_eq!((got.len(), got[0].0, got[0].1, got[0].2.focus), (1, 1, acted::OK, 1));
    assert_eq!(h.agent.flash, Some((c, 1000.0)));
    // A window the overlay put input into can no longer reset the device; the others can.
    assert!(h.say(1, "reset").effects.is_empty());
    assert_eq!(h.say(2, "reset").effects, [Effect::Reset]);
    // Nor may what runs in it ask the AI (`apps::asks`): its app hears it is driven.
    let pref = |v: &str| vec![Effect::Pref { key: "driven".into(), value: v.into() }];
    assert_eq!([1, 2].map(|n| h.say(n, "driven").effects), [pref("yes"), pref("no")]);
    // A window verb is its title bar control's; opening is the home screen's tile, by the name
    // it shows in any case.
    h.acts(2, Act::Window { win: 2, op: WinOp::Close });
    h.agent.apps = vec!["sized".into()];
    h.acts(3, Act::Open { name: "Sized".into() });
    assert_eq!(
        h.names()[1..],
        [(2, "terminal", true), (0, "assistant", true), (3, "sized", false)]
    );
    // Coded failures: a window gone, an unknown app or key, the overlay itself, a scroll out of
    // range, typing into a button, an id not on screen, an unknown theme.
    let fails = [
        (Act::Click { win: 2, id: 1 }, acted::GONE),
        (Act::Open { name: "nope".into() }, acted::UNKNOWN_APP),
        (Act::Open { name: "assistant".into() }, acted::REFUSED),
        (Act::Key { win: 0, code: "Nope".into(), mods: 0 }, acted::MALFORMED),
        (Act::Scroll { win: 1, id: 0, dy: 3001 }, acted::MALFORMED),
        (Act::Type { win: 1, id: 1, text: "x".into(), submit: false }, acted::NOT_TEXT),
        (Act::Click { win: 1, id: 9 }, acted::OFF_SCREEN),
        (Act::Tap { win: 1, id: 9, cell: 0 }, acted::OFF_SCREEN),
        (Act::Theme { name: "nope".into() }, acted::MALFORMED),
    ];
    for (i, (act, code)) in (10..).zip(fails) {
        h.acts(i, act.clone());
        assert_eq!(heard(&log, me).last().map(|a| (a.0, a.1)), Some((i, code)), "{act:?}");
    }
    // A key and a theme reach their ends; another app may not act.
    h.acts(20, Act::Key { win: 0, code: "KeyS".into(), mods: 2 });
    let ctrl_s = E::Key { key: Key::Char('s'), mods: Mods { ctrl: true, ..Mods::default() } };
    assert!(log.borrow().contains(&(1, ctrl_s)));
    h.acts(21, Act::Theme { name: "dawn".into() });
    assert_eq!(h.theme.current().name, "Dawn");
    // A tap names a grid's square: the window's program hears it as a pointer's tap. Only a
    // square the grid has, of a grid; and a grid takes no click.
    h.open("board", None, &mut Response::default());
    let (b, board) = (*made.borrow(), h.names().iter().find(|n| n.1 == "board").unwrap().0);
    h.acts(22, Act::Tap { win: board, id: 1, cell: 8 });
    assert!(log.borrow().contains(&(b, E::Agent(Event::Tap { id: 1, cell: 8 }))));
    let tap = |win, cell| Act::Tap { win, id: 1, cell };
    for (i, act) in (23..).zip([tap(board, 9), tap(1, 0), Act::Click { win: board, id: 1 }]) {
        h.acts(i, act);
        assert_eq!(heard(&log, me).last().map(|a| (a.0, a.1)), Some((i, acted::MALFORMED)));
    }
    assert!(!log.borrow().iter().any(|e| matches!(e.1, E::Click(_) if e.0 == b)));
    let n = log.borrow().len();
    h.ask(1, vec![Ask::Act { id: 5, act: Act::Window { win: 1, op: WinOp::Close }.encode() }]);
    let no = Event::Acted { id: 5, code: acted::REFUSED, note: "".into(), scene: vec![] };
    assert!(log.borrow()[n..].contains(&(1, E::Agent(no))) && h.live(WinId(1)));
}

#[test]
fn the_ai_opens_an_app_by_the_name_the_home_screen_shows() {
    // The home screen's apps: the person's made app by its label, in any case, with or without
    // .app ("snake" was no app: E0914), and another in another case; a path, or a name the
    // registry knows, as it is; else the name as given, for the registry to know or not. Named
    // with .app, only a made app: their own files.app, not Files, though its label is too.
    let (mut h, _, _) = host();
    let [snake, files] = ["snake", "files"].map(|n| [Vfs::HOME, "/apps/", n, ".app"].concat());
    h.agent.apps = vec!["files".into(), snake.clone(), files.clone()];
    for name in ["snake", "Snake", "SNAKE.APP", "snake.app", &snake] {
        assert_eq!(h.named(name), snake, "{name}");
    }
    assert_eq!(["files.app", "Files.App"].map(|n| h.named(n)), [files.clone(), files]);
    let same = ["files", "/apps/counter.app", "nope", "clock.app", "snake.ap"];
    assert_eq!(
        (same.map(|n| h.named(n)), h.named("Files")),
        (same.map(String::from), "files".into())
    );
}

#[test]
fn the_overlay_steps_aside_for_a_window_still_open() {
    // Shown, it raises welcome (minimized meanwhile), the shell told whether it hides. Another
    // window may not ask it, nor may it for a window gone. Hidden, it raises none (the person
    // moved on); a task that ends then is the shell's to mark unread.
    let (mut h, _, _) = host();
    let _ = (h.open_overlay(), h.apply(Cmd::Minimize(WinId(1))));
    let yields = |win, hide| vec![Ask::Yield { win, hide }];
    h.agent.shown = Some(RectF::default());
    let _ = (h.ask(2, yields(1, true)), h.ask(0, yields(9, true)));
    assert!(h.agent.aside.is_none() && h.focused_app() == Some(WinId(2)));
    h.ask(0, yields(1, false));
    assert!(h.agent.aside == Some(false) && h.focused_app() == Some(WinId(1)));
    (h.agent.shown, h.agent.aside) = (None, None);
    let _ = (h.apply(Cmd::Focus(WinId(2))), h.ask(0, yields(1, true)));
    assert!(h.agent.aside == Some(true) && h.focused_app() == Some(WinId(2)));
    let working = |on| Ask::Status { working: on };
    h.ask(0, vec![working(false)]);
    assert!(!h.agent.ended && (h.ask(0, vec![working(true), working(false)]), h.agent.ended).1);
}

#[test]
fn acts_wait_for_busy_windows_and_their_time() {
    let (mut h, log, made) = host();
    h.open_overlay();
    let me = *made.borrow();
    h.ask(0, vec![Ask::Status { working: true }]);
    assert!(h.agent.working);
    // A busy window holds the answer (and arms the timer) until it is done...
    h.now_ms = 100.0;
    BUSY.with(|b| b.set(2));
    let r = h.acts(1, Act::Click { win: 2, id: 1 });
    assert!(heard(&log, me).is_empty());
    assert!(r.effects.contains(&Effect::Kernel(kernel::Effect::Wake { ms: 1501 })));
    // ...and a second act meanwhile is refused as in flight.
    h.acts(2, Act::Wait { ms: 0 });
    let codes = |log: &Log| heard(log, me).iter().map(|a| (a.0, a.1)).collect::<Vec<_>>();
    assert_eq!(codes(&log), [(2, acted::IN_FLIGHT)]);
    BUSY.with(|b| b.set(0));
    h.kernel_in(KernelIn::Wake, &mut Response::default());
    assert_eq!(codes(&log)[1..], [(1, acted::OK)]);
    // ...or until the deadline, which says it is still busy (the scene comes all the same).
    BUSY.with(|b| b.set(2));
    h.acts(3, Act::Click { win: 2, id: 1 });
    h.now_ms = 1599.0;
    h.kernel_in(KernelIn::Wake, &mut Response::default());
    assert_eq!(codes(&log).len(), 2);
    h.now_ms = 1700.0;
    h.kernel_in(KernelIn::Wake, &mut Response::default());
    let last = heard(&log, me).pop().unwrap();
    assert_eq!((last.0, last.1, last.2.wins.len()), (3, acted::BUSY, 2));
    // A wait lets its time pass, busy or not.
    BUSY.with(|b| b.set(0));
    h.acts(4, Act::Wait { ms: 300 });
    h.kernel_in(KernelIn::Wake, &mut Response::default());
    assert_eq!(codes(&log).len(), 3);
    h.now_ms = 2000.0;
    h.kernel_in(KernelIn::Wake, &mut Response::default());
    assert_eq!(codes(&log)[3..], [(4, acted::OK)]);
    // A sooner timer firing first (the page keeps the sooner of two) has the act's deadline
    // asked for again.
    h.acts(5, Act::Wait { ms: 2000 });
    let mut out = Response::default();
    h.now_ms = 2500.0;
    h.kernel_in(KernelIn::Wake, &mut out);
    assert!(out.effects.contains(&Effect::Kernel(kernel::Effect::Wake { ms: 1501 })));
    // The task stopped while its act settles: the act is dropped, and the next task's first
    // look sees the screen at once.
    let look = Ask::Act { id: 6, act: Act::Wait { ms: 0 }.encode() };
    h.ask(0, vec![Ask::Status { working: false }, Ask::Status { working: true }, look]);
    let last = heard(&log, me).pop().unwrap();
    assert_eq!((last.0, last.1, last.2.wins.len()), (6, acted::OK, 2));
    h.acts(7, Act::Wait { ms: 3000 });
    // The person stops it: the overlay hears it each time, working or not (a task waiting on
    // the person, or not yet said to work, stops too); its program's end ends it all.
    h.halt(&mut Response::default());
    h.halt(&mut Response::default());
    let halts = log.borrow().iter().filter(|e| e.1 == E::Agent(Event::Halt)).count();
    assert_eq!((halts, h.agent.working), (2, false));
    h.acts(8, Act::Wait { ms: 0 });
    assert_eq!(codes(&log).last(), Some(&(8, acted::OK)));
    // The person closing the busy window an act waits on wedges nothing: the act settles once
    // heard, and the next one on that window fails as gone.
    BUSY.with(|b| b.set(2));
    let _ = (h.acts(9, Act::Click { win: 2, id: 1 }), h.apply(Cmd::Close(WinId(2))));
    h.kernel_in(KernelIn::Wake, &mut Response::default());
    h.acts(10, Act::Click { win: 2, id: 1 });
    assert_eq!(codes(&log)[6..], [(9, acted::OK), (10, acted::GONE)]);
    h.say(0, "close");
    assert!(h.win(OVERLAY).is_none() && h.open_overlay() && *made.borrow() == me + 1);
    // Running, it stays; once what it ran failed, the next summon starts it again.
    assert!(h.open_overlay() && *made.borrow() == me + 1);
    ENDED.with(|e| e.set(me + 1));
    assert!(h.open_overlay() && *made.borrow() == me + 2);
}

#[test]
fn a_desktop_in_a_window_hears_its_processes_and_asks_through_the_page() {
    let (mut h, log, _) = host();
    h.open("desk", None, &mut Response::default());
    log.take();
    let mut out = Response::default();
    h.kernel_in(KernelIn::Msg { pid: 1500, msg: vec![1, 2] }, &mut out);
    h.kernel_in(KernelIn::Error { pid: 1999 }, &mut out);
    h.kernel_in(KernelIn::Msg { pid: 2000, msg: vec![3] }, &mut out); // The page's own.
    h.kernel_in(KernelIn::Wake, &mut out);
    let proc = |e: &(u32, E)| matches!(e.1, E::Proc { .. } | E::ProcError { .. } | E::ProcWake);
    let heard: Vec<(u32, E)> = log.take().into_iter().filter(proc).collect();
    let msg = E::Proc { pid: 1500, msg: vec![1, 2] };
    assert_eq!(heard, [(3, msg), (3, E::ProcError { pid: 1999 }), (3, E::ProcWake)]);
    assert!(h.runs(1000) && !h.runs(999) && !h.runs(2000));
    // What its kernel asks leaves in turn with the page kernel's, even when the Response of
    // the call that asked is thrown away (closing it, it ends its processes).
    let kill = || Effect::Kernel(kernel::Effect::Kill { pid: 1001 });
    assert_eq!(h.say(3, "relay").effects, [kill()]);
    h.apply(Cmd::Close(WinId(3)));
    let mut out = Response::default();
    h.pump(&mut out);
    assert_eq!(out.effects, [kill()]);
    // Closing every window tells each first.
    h.close_all();
    let closing = |e: &(u32, E)| e.1 == E::Text("closing".into());
    let told: Vec<u32> = log.take().iter().filter(|e| closing(e)).map(|e| e.0).collect();
    assert_eq!((told, h.wm().layout().len()), (vec![3, 1, 2], 0));
}

#[test]
fn a_copy_goes_to_the_page_and_a_window_copies_the_text_it_shows() {
    let (mut h, log, _) = host();
    // What an app copied is the page's to put on the clipboard, as it is.
    assert_eq!(h.say(2, "copy two\nlines ").effects, [Effect::Copy("two\nlines ".into())]);
    // A window's copy of what it shows: its text as drawn, a line a line, top to bottom, and
    // only what is in view (a page of 2,000 words shows some dozens of lines).
    h.say(2, "open page");
    let out = h.say(3, "shown");
    let [Effect::Copy(text)] = &out.effects[..] else { panic!("{:?}", out.effects) };
    let lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(lines[..3], ["Privacy", "Reports", "Ada"]);
    assert!((5..60).contains(&lines.len()), "{}", lines.len());
    assert!(lines[3..].iter().all(|l| l.starts_with("word word") && l.ends_with("word")));
    // What was drawn on one line reads left to right, whatever was drawn first.
    h.say(2, "open pair");
    assert_eq!(h.say(4, "shown").effects, [Effect::Copy("notes.txt 1.5 KB\nunder".into())]);
    // A window that shows no text copies nothing, nor does one that does not show.
    assert!(h.say(2, "shown").effects.is_empty());
    h.apply(Cmd::Minimize(WinId(4)));
    assert!(h.say(4, "shown").effects.is_empty() && h.shown(OVERLAY).is_empty());
    // What a window copies at the Assistant's own typing is not put on the clipboard: only
    // the person writes it, as they still do there.
    h.open_overlay();
    log.take();
    let typed = Act::Type { win: 3, id: 5, text: "copy theirs".into(), submit: false };
    let out = h.acts(1, typed);
    assert!(log.borrow().contains(&(3, E::Text("copy theirs".into()))), "it was typed");
    assert!(!out.effects.iter().any(|e| matches!(e, Effect::Copy(_))), "{:?}", out.effects);
    assert_eq!(h.say(3, "copy mine").effects, [Effect::Copy("mine".into())]);
}
