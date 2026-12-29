use super::*;
pub(crate) use kernel::wire::{Msg, O_CREAT};
use platform::Effect as Fx;

const SEMI: &[u8] = include_bytes!("../../../assets/fonts/deferred/Inter-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../../../assets/fonts/deferred/JetBrainsMono-Regular.ttf");

/// A key event from `code/key/mods` (key `Unidentified` and no mods if left
/// out), the mods as `s c a m g`: Shift Ctrl Alt Meta AltGraph.
fn key(e: &str, down: bool) -> Event {
    let mut f = e.split('/');
    let (code, key) = (f.next().unwrap_or("").into(), f.next().unwrap_or("Unidentified").into());
    let mods = f.next().unwrap_or("");
    let [shift, ctrl, alt, meta, altgr] = ['s', 'c', 'a', 'm', 'g'].map(|m| mods.contains(m));
    Event::Key { code, key, down, repeat: false, shift, ctrl, alt, meta, altgr }
}

fn resize(w: f32, h: f32) -> Event {
    Event::Resize { w, h, dpr: 2.0 }
}

fn fetched(id: u32, result: Result<Vec<u8>, String>) -> Event {
    Event::Fetched { id, result }
}

/// What `desk` answers to `ev`, as (redraw, prevent_default), and asks of the page.
fn send(desk: &mut Desktop, ev: Event) -> ((bool, bool), Vec<Fx>) {
    let mut ctl = Ctl::default();
    let h = desk.event(ev, &mut ctl);
    ((h.redraw, h.prevent_default), ctl.effects().to_vec())
}

fn prevented(desk: &mut Desktop, e: &str) -> bool {
    send(desk, key(e, true)).0.1
}

fn fresh() -> Desktop {
    Desktop::new().expect("the boot font loads")
}

/// An isolated 1280 x 800 desktop (a reload), and a terminal if asked: program 2, its shell 3.
pub(crate) fn desktop(terminal: bool) -> Desktop {
    let (mut desk, mut ctl) = (fresh(), Ctl::default());
    ctl.session_set(logon::SESSION, Some("0"));
    desk.event(resize(1280.0, 800.0), &mut ctl);
    desk.shell.as_mut().expect("made").kernel_mut().set_isolated(true);
    if terminal {
        send(&mut desk, key("Enter/Enter/a", true));
        screen(&mut desk, vec![uiwire::Request::Tty { cols: 80, rows: 24 }]);
    }
    desk
}

/// What the Terminal's program (pid 2) asks of the page with a frame of its screen.
pub(crate) fn screen(desk: &mut Desktop, requests: Vec<uiwire::Request>) -> Vec<Fx> {
    let screen = uiwire::Node::Screen { id: 1, cols: 1, rows: 1, cursor: None, cells: vec![0; 13] };
    let f = uiwire::Frame { requests, nodes: vec![screen], ..Default::default() }.encode();
    send(desk, Event::Proc { pid: 2, msg: [&[kernel::wire::DRAW][..], &f].concat() }).1
}

/// What `desk` asks of the page, but replies, as the terminal's shell sends `msg`.
pub(crate) fn sh(desk: &mut Desktop, msg: Msg<'_>) -> Vec<Fx> {
    let fx = send(desk, Event::Proc { pid: 3, msg: msg.encode() }).1;
    fx.into_iter().filter(|f| !matches!(f, Fx::Reply { .. })).collect()
}

/// A frame as [`App::frame`] draws it, without a renderer, and what it asked.
fn frame(desk: &mut Desktop) -> Vec<Fx> {
    let mut ctl = Ctl::default();
    desk.paint(1.0, &ctl);
    desk.drawn(&mut ctl);
    ctl.effects().to_vec()
}

fn shell(desk: &Desktop) -> &Shell {
    desk.shell.as_ref().expect("created")
}

/// A bare spot in the focused window's content, just under its titlebar.
fn focused_middle(desk: &Desktop) -> (f32, f32) {
    let layout = shell(desk).wm().layout();
    let r = layout.iter().find(|p| p.focused).expect("focused").rect;
    ((r.x + r.w / 2) as f32, (r.y + wm::TITLE_H + 6) as f32)
}

#[test]
fn events_map_to_inputs_and_keys_by_code_or_by_meaning() {
    // By code, or with no code (phone keyboards, remote desktops) by key; NumLock-off keypad keys
    // by the key they name; with Ctrl, Alt or Meta an ASCII letter by meaning (AZERTY's Z at KeyW,
    // Dvorak's C at KeyI), anything else (Cyrillic, Option symbols, digits, AltGr text) by place.
    let table = "KeyA=Char('a') KeyZ=Char('z') Digit0=Char('0') Digit9=Char('9') Numpad7=Char('7') \
        Enter=Enter NumpadEnter=Enter Escape=Escape Backspace=Backspace Delete=Delete Tab=Tab \
        Space=Space ArrowLeft=Left ArrowRight=Right ArrowUp=Up ArrowDown=Down Home=Home End=End \
        PageUp=PageUp PageDown=PageDown Insert=Insert F1=F(1) F12=F(12) Backquote=Char('`') \
        AltLeft=Other ShiftLeft=Other Minus=Other keya=Other Key=Other =Other /Enter=Enter \
        /Backspace=Backspace Unidentified/ArrowLeft=Left /F5=F(5) /c=Char('c') /C=Char('c') \
        /7=Char('7') /é=Other /!=Other /Unidentified=Other /Process=Other /=Other KeyQ/a=Char('q') \
        IntlBackslash/<=Other Numpad7/7=Char('7') Numpad8/ArrowUp=Up Numpad7/Home=Home \
        Numpad0/Insert=Insert NumpadDecimal/Delete=Delete Numpad5/Clear=Char('5') \
        NumpadDecimal/.=Other NumpadEnter/Enter=Enter Backquote/²=Char('`') \
        Backquote/Dead=Char('`') /`=Char('`') /~=Other KeyW/z/c=Char('z') KeyQ/a/c=Char('a') \
        KeyA/q/a=Char('q') KeyI/c/c=Char('c') KeyV/K/cs=Char('k') Period/v/m=Char('v') \
        KeyC/\u{441}/c=Char('c') KeyQ/\u{153}/a=Char('q') Digit1/&/a=Char('1') KeyW/z/=Char('w') \
        KeyW/z/s=Char('w') KeyQ/@/cag=Char('q') Backquote/\u{b2}/a=Char('`')";
    for entry in table.split(' ') {
        let (ev, want) = entry.split_once('=').expect("ev=want");
        let Some(Input::Key { key: k, .. }) = input_of(key(ev, true), false) else {
            panic!("{entry}")
        };
        assert_eq!(format!("{k:?}"), want, "{entry}");
    }
    assert_eq!(key_of("", " ", false), Key::Space);
    // Modifiers as held=seen: Chrome and Edge on Windows send AltGr as "cag",
    // which is no Ctrl+Alt; left Ctrl+Alt and AltGraph without both stay.
    for entry in "sm=sm cag= scamg=sm ca=ca sca=sca ag=a cg=c g= =".split(' ') {
        let (held, seen) = entry.split_once('=').expect("held=seen");
        let [shift, ctrl, alt, meta] = ['s', 'c', 'a', 'm'].map(|c| seen.contains(c));
        let want = Input::Key { key: Key::Char('q'), mods: Mods { shift, ctrl, alt, meta } };
        assert_eq!(input_of(key(&["KeyQ/q/", held].concat(), true), false), Some(want), "{held}");
    }
    assert_eq!(input_of(key("KeyQ/q/a", false), false), None);
    assert_eq!(input_of(fetched(1, Ok(vec![1])), false), None);
    let (x, y, button, dy, touch) = (3.0, 4.0, 2, -48.0, true);
    let t = platform::LocalTime { year: 2026, month: 9, day: 30, weekday: 3, hour: 14, minute: 7 };
    let shell_time = LocalTime { year: 2026, month: 9, day: 30, weekday: 3, hour: 14, minute: 7 };
    #[rustfmt::skip]
    let pairs = [(Event::Text("é".into()), Input::Text("é".into())),
        (Event::PointerMove { x, y }, Input::PointerMove { x, y }), (Event::PointerLeave, Input::PointerLeave),
        (Event::PointerDown { x, y, button, touch }, Input::PointerDown { x, y, button, touch }),
        (Event::PointerUp { x, y, button }, Input::PointerUp { x, y, button }),
        (Event::Wheel { x, y, dy }, Input::Wheel { x, y, dy }), (resize(8.0, 6.0), Input::Resize { w: 8.0, h: 6.0 }),
        (Event::Tick { time: t }, Input::Tick { time: shell_time })];
    pairs
        .into_iter()
        .for_each(|(ev, want)| assert_eq!(input_of(ev.clone(), false), Some(want), "{ev:?}"));
}

#[test]
fn typed_keys_are_left_to_the_textarea_and_key_ups_prevent_only_modifiers() {
    // Text, dead keys, IME and phone keys type; AltGr is text.
    let typing = "KeyA/a/ KeyA/A/s Digit1/!/s KeyE/é/ KeyK/क्ष/ KeyQ/@/cag Quote/Dead/ \
        KeyN/Process/ /Unidentified/";
    for down in [true, false] {
        for e in typing.split(' ') {
            assert_eq!(types_text(&key(e, down)), down, "{e} {down}");
        }
        assert_eq!(types_text(&key("Space/ ", down)), down);
    }
    // Named keys, shortcuts, and keys that report nothing.
    let not = "Enter/Enter/ Tab/Tab/ Backspace/Backspace/ ArrowLeft/ArrowLeft/ F5/F5/ \
        ShiftLeft/Shift/s KeyC/c/c KeyB/b/a KeyV/v/m KeyQ/q/ca KeyA// Enter/\r/";
    not.split(' ').for_each(|e| assert!(!types_text(&key(e, true)), "{e:?}"));
    assert!(!types_text(&Event::Text("a".into())));
    // Key-ups draw nothing; only releasing Alt or Meta is prevented.
    let mut desk = desktop(false);
    let table = "AltLeft=1 AltRight=1 MetaLeft=1 MetaRight=1 KeyQ=0 Enter=0 ControlLeft=0 \
        ShiftLeft=0 OSLeft=0 Digit1=0";
    for (code, prevent) in table.split(' ').filter_map(|e| e.split_once('=')) {
        let (prevent, up) = (prevent == "1", key(&[code, "/q/a"].concat(), false));
        assert_eq!(key_up(code), Handled { redraw: false, prevent_default: prevent }, "{code}");
        assert_eq!(send(&mut desk, up), ((false, prevent), vec![]));
    }
    // Without text input the shell's answer stands; with it (in a terminal),
    // typed keys go unprevented, the rest still prevented: Ctrl+C with no code
    // reaches the terminal; Dvorak's Ctrl+K (at KeyV) is no paste, Ctrl+V is.
    assert!(prevented(&mut desk, "KeyA/a"));
    let (_, fx) = send(&mut desk, key("Enter/Enter/a", true));
    assert!(fx.contains(&Fx::TextInput(true)), "{fx:?}");
    assert!(["KeyA/a", "KeyQ/@/cag", "KeyV/v/c"].iter().all(|e| !prevented(&mut desk, e)));
    let shortcuts = ["Tab/Tab", "Enter/Enter", "KeyC/c/c", "/c/c", "KeyV/k/c"];
    shortcuts.iter().for_each(|e| assert!(prevented(&mut desk, e), "{e}"));
    // A window opened then wants text input before its first frame only if its program opens
    // on a field: About's keeps a phone's keyboard down and F5 for the page; Studio's raises it.
    let open =
        |d: &mut Desktop, name: &str| screen(d, vec![uiwire::Request::Open { name: name.into() }]);
    assert!(open(&mut desk, "about").contains(&Fx::TextInput(false)));
    assert!(!prevented(&mut desk, "F5/F5"));
    assert!(open(&mut desk, "studio").contains(&Fx::TextInput(true)));
    // So do Studio's on a file and the Assistant's overlay (mod+Space, over About's).
    assert!(open(&mut desk, "about").contains(&Fx::TextInput(false)));
    assert!(send(&mut desk, key("Space/ /a", true)).1.contains(&Fx::TextInput(true)));
    assert!(send(&mut desk, key("Escape/Escape", true)).1.contains(&Fx::TextInput(false)));
    assert!(open(&mut desk, "studio:x.app").contains(&Fx::TextInput(true)));
}

#[test]
fn the_welcome_then_the_desktop_start_at_the_first_usable_sizes() {
    let mut desk = fresh();
    let (time, short) = (platform::LocalTime::EPOCH, shell::BAR_H + shell::DOCK_CLEAR + 0.5);
    let early = [key("Enter/Enter/a", true), Event::PointerLeave, Event::Tick { time }];
    let small = [(0.0, 0.0), (0.5, 600.0), (f32::NAN, 600.0)];
    for ev in early.into_iter().chain(small.map(|(w, h)| resize(w, h))) {
        assert_eq!(send(&mut desk, ev.clone()), ((false, false), vec![]), "{ev:?}");
        assert!(desk.shell.is_none() && desk.logon.is_none(), "{ev:?}");
    }
    assert!(desk.missed_tick);
    assert_eq!(desk.paint(1.0, &Ctl::default()), ui::theme("").base);
    // A new tab's welcome shows at any size; Enter signs in to guest: no Welcome window opens.
    assert_eq!(send(&mut desk, resize(800.0, short)), ((true, false), vec![]));
    send(&mut desk, resize(1280.0, 800.0));
    let store = |k: &str, v: &str| Fx::Store { key: k.into(), value: v.into() };
    let s = Fx::Session { key: logon::SESSION.into(), value: Some("0".into()) };
    let fx = [store(logon::SEEN, "1"), store("compusophy.last", "0"), s, Fx::TextInput(false)];
    assert_eq!(send(&mut desk, key("Enter/Enter", true)), ((true, true), fx.to_vec()));
    assert!(desk.logon.as_ref().is_some_and(Logon::leaving));
    assert!(shell(&desk).wm().layout().is_empty() && desk.parts.is_none());
    assert_eq!(desk.saved, "Mono Dark");
    assert_eq!(shell(&desk).vfs().read(remote::STUDIO), Ok(&b"#!wasm bin/studio.wasm\n"[..]));
}

#[test]
fn the_theme_comes_from_storage_and_goes_back_when_it_changes() {
    let stored = |name: &str| {
        let (mut ctl, mut desk) = (Ctl::default(), fresh());
        ctl.storage_set(THEME_KEY, name);
        ctl.session_set(logon::SESSION, Some("0"));
        desk.event(resize(1280.0, 800.0), &mut ctl);
        (desk, ctl.effects().iter().filter(|f| matches!(f, Fx::Store { .. })).count())
    };
    // Names match in any case, an unknown one is the default; none is written back (the
    // other write is the first visit's mark).
    let (mut desk, writes) = stored("dawn");
    assert_eq!((shell(&desk).theme_name(), writes), ("Dawn", 2));
    let old = ["Solarized", "Mono"].map(|n| shell(&stored(n).0).theme_name());
    assert_eq!(old, ["Mono Dark"; 2], "Mono: Mono Dark before Mono Light");
    // A new theme (Settings sets it) is stored once, after the event that set it.
    let store = Fx::Store { key: THEME_KEY.into(), value: "Mono Light".into() };
    assert!(desk.shell.as_mut().expect("created").set_theme("mono light"));
    let fx = send(&mut desk, Event::PointerMove { x: 9.0, y: 300.0 }).1;
    let stores = fx.iter().filter(|f| **f == store).count();
    assert_eq!((shell(&desk).theme_name(), stores), ("Mono Light", 1));
    for fx in [frame(&mut desk), send(&mut desk, Event::PointerMove { x: 9.0, y: 200.0 }).1] {
        assert!(fx.iter().all(|f| !matches!(f, Fx::Store { .. })), "{fx:?}");
    }
}

#[test]
fn fonts_load_in_groups_and_frames_come_only_while_something_moves() {
    let (bold, mono) = (u32::MAX - 1, u32::MAX);
    let has =
        |d: &mut Desktop, id| text_of(&mut d.shell, &mut d.parts).is_some_and(|t| t.has_font(id));
    let mut desk = fresh();
    assert!(!has(&mut desk, FontId::SansBold) && !has(&mut desk, FontId::Mono));
    // Before the deferred fonts are asked for, their ids are nobody's.
    assert_eq!(send(&mut desk, fetched(mono, Ok(MONO.to_vec()))), ((false, false), vec![]));
    assert!(!has(&mut desk, FontId::Mono));
    // The first frame asks for both, even before the shell exists (asking
    // for no next frame: nothing moves yet); later frames ask for nothing.
    let fetch = |id, f: &str| Fx::Fetch { id, url: ["fonts/deferred/", f].concat() };
    let fetches = [fetch(bold, "Inter-SemiBold.ttf"), fetch(mono, "JetBrainsMono-Regular.ttf")];
    assert_eq!(frame(&mut desk), fetches);
    assert_eq!(frame(&mut desk), []);
    // A font that arrives before the shell exists is the shell's later.
    assert_eq!(send(&mut desk, fetched(mono, Ok(MONO.to_vec()))), ((true, false), vec![]));
    send(&mut desk, resize(1280.0, 800.0));
    assert!(has(&mut desk, FontId::Mono) && !has(&mut desk, FontId::SansBold));
    // A failed fetch leaves the slot empty, quietly; then its id is the shell's, which knows none.
    let quiet = [Err("HTTP 404".into()), Ok(SEMI.to_vec())];
    quiet.into_iter().for_each(|got| assert_eq!(send(&mut desk, fetched(bold, got)).1, vec![]));
    assert!(!has(&mut desk, FontId::SansBold));
    // With the shell up: a bad font is skipped, a good one fills the slot. The
    // welcome window fades in and the page clock reads 0 here, so the fade
    // never ends: every frame asks for the next, and any event redraws.
    for (got, want) in [(vec![1, 2, 3], false), (SEMI.to_vec(), true)] {
        let mut desk = desktop(false);
        assert_eq!(frame(&mut desk), [&[Fx::RequestFrame][..], &fetches].concat());
        assert_eq!(frame(&mut desk), [Fx::RequestFrame]);
        assert!(send(&mut desk, Event::PointerMove { x: 9.0, y: 300.0 }).0.0);
        let mut ctl = Ctl::default();
        desk.shell.as_mut().expect("made").set_now(1000.0);
        desk.drawn(&mut ctl);
        // Faded in: no frame asked; the page moves the living grain, the desktop not asked.
        assert!(ctl.effects().is_empty() && desk.shimmer());
        let (h, fx) = send(&mut desk, fetched(bold, Ok(got)));
        assert_eq!((h.1, fx, has(&mut desk, FontId::SansBold)), (false, vec![], want));
    }
    // The lazy fonts: the first terminal's console asks for them, under other ids.
    assert_eq!(send(&mut fresh(), fetched(1, Ok(vec![]))), ((false, false), vec![]));
    let mut desk = desktop(false);
    send(&mut desk, key("Enter/Enter/a", true));
    let fx = screen(&mut desk, vec![uiwire::Request::Tty { cols: 80, rows: 24 }]);
    let [Fx::Fetch { id: a, url: ref ua }, Fx::Fetch { id: b, url: ref ub }, ..] = fx[..] else {
        panic!("{fx:?}");
    };
    assert_eq!([ua, ub], ["fonts/symbols-a.ttf", "fonts/symbols-b.ttf"]);
    let deferred = frame(&mut desk).into_iter().filter(|f| matches!(f, Fx::Fetch { .. }));
    assert!(deferred.map(|f| f != fx[0] && f != fx[1]).eq([true, true]));
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/lazy/");
    let font = std::fs::read(format!("{dir}symbols-a.ttf")).expect("lazy font");
    // The second failed first: nothing is added until the first arrives.
    let fallbacks = |d: &mut Desktop| d.shell.as_mut().expect("made").text_mut().fallback_count();
    assert_eq!(send(&mut desk, fetched(b, Err("HTTP 404".into()))).1, vec![]);
    assert_eq!(fallbacks(&mut desk), 0);
    assert_eq!(send(&mut desk, fetched(a, Ok(font))), ((true, false), vec![]));
    assert_eq!(fallbacks(&mut desk), 1);
}

#[test]
fn desktop_routes_events_through_the_shell() {
    use shell::Cursor::*;
    let all = [Default, Text, Grab, Grabbing, EwResize, NsResize, NwseResize, NeswResize];
    let css = "default text grab grabbing ew-resize ns-resize nwse-resize nesw-resize";
    assert_eq!(all.map(|c| CURSORS[c as usize]).join(" "), css);
    // Over a titlebar the hand opens, once; over the bare desktop the arrow.
    let mut desk = desktop(false);
    let r = shell(&desk).wm().layout()[0].rect;
    let title = ((r.x + r.w / 2) as f32, (r.y + 12) as f32);
    let over = |d: &mut Desktop, (x, y)| send(d, Event::PointerMove { x, y }).1;
    assert_eq!(over(&mut desk, title), [Fx::Cursor("grab")]);
    assert_eq!(over(&mut desk, title), []);
    assert_eq!(over(&mut desk, (8.0, 300.0)), [Fx::Cursor("default")]);
    // A release on the focused window asks for the keyboard again, only
    // without text input (the welcome window wants none).
    let down =
        |d: &mut Desktop, (x, y)| send(d, Event::PointerDown { x, y, button: 0, touch: false });
    let up = |d: &mut Desktop, (x, y), button| send(d, Event::PointerUp { x, y, button }).1;
    let at = focused_middle(&desk);
    down(&mut desk, at);
    assert_eq!(up(&mut desk, at, 0), []);
    let state = |d: &Desktop| shell(d).wm().state_hash();
    let count = |d: &Desktop| shell(d).wm().layout().len();
    assert_eq!(send(&mut desk, key("Enter/Enter/a", true)).0, (true, true));
    let opened = state(&desk);
    assert_eq!(count(&desk), 2);
    // Key-ups never reach the shell: releasing Alt+Q closes nothing. AltGr+Up
    // and AltGr+Backquote are no bindings: AltGr is not Alt.
    assert_eq!(send(&mut desk, key("KeyQ/q/a", false)).0, (false, false));
    assert_eq!(state(&desk), opened);
    for ev in ["ArrowUp/ArrowUp/cag", "Backquote/`/cag"] {
        send(&mut desk, key(ev, true));
        assert_eq!(state(&desk), opened, "{ev}");
    }
    // A terminal typing (no screen yet): on the focused window, button 0 only; not off it.
    let at = focused_middle(&desk);
    assert_eq!(down(&mut desk, at), ((true, true), vec![Fx::Cursor("default")]));
    assert_eq!(up(&mut desk, at, 0), [Fx::TextInput(true)]);
    assert_eq!(up(&mut desk, at, 2), []);
    // A finger's scroll there is no tap: its lift asks for nothing.
    send(&mut desk, Event::PointerDown { x: at.0, y: at.1, button: 0, touch: true });
    send(&mut desk, Event::PointerMove { x: at.0, y: at.1 + 40.0 });
    assert_eq!(up(&mut desk, (at.0, at.1 + 40.0), 0), []);
    let bare = (4.0, 796.0);
    let r = |p: &wm::Placement| gfx::RectF::from_i32(p.rect.x, p.rect.y, p.rect.w, p.rect.h);
    assert!(shell(&desk).wm().layout().iter().all(|p| !r(p).contains(bare.0, bare.1)));
    down(&mut desk, bare);
    assert_eq!(up(&mut desk, bare, 0), []);
    // Alt+Backquote moves focus to the other window, Alt+Shift+Backquote back; Alt+Up maximizes.
    let focus = |d: &Desktop| shell(d).wm().focused();
    let terminal = focus(&desk);
    assert!(prevented(&mut desk, "Backquote/`/a"));
    assert_ne!(focus(&desk), terminal);
    send(&mut desk, key("Backquote/~/as", true));
    assert_eq!(focus(&desk), terminal);
    assert_eq!(send(&mut desk, key("ArrowUp/ArrowUp/a", true)).0, (true, true));
    let top = shell(&desk).wm().layout().pop().expect("a window");
    assert_eq!((top.state, top.rect), (wm::State::Maximized, shell(&desk).wm().area()));
    // Alt+Q closes the focused window.
    assert!(prevented(&mut desk, "KeyQ/q/a"));
    assert_eq!(count(&desk), 1);
    // Pointer events are consumed; resizes redraw but are not.
    assert!(send(&mut desk, Event::PointerMove { x: 640.0, y: 400.0 }).0.1);
    assert_eq!(send(&mut desk, resize(1024.0, 768.0)).0, (true, false));
    assert!(!send(&mut desk, Event::PointerLeave).0.1);
}

#[test]
fn programs_reach_the_kernel_and_its_effects_the_page() {
    // /bin holds each applet's marker; kernel events before the shell are dropped.
    let mut desk = fresh();
    let vfs = &desk.parts.as_ref().expect("unused").1;
    assert_eq!(vfs.list("/bin").map(|l| l.len()), Ok(31));
    assert_eq!(vfs.read("/bin/sh").unwrap(), b"#!wasm bin/sh.wasm\n");
    assert_eq!(vfs.read("/bin/selftest").unwrap(), b"#!wasm bin/toolbox.wasm\n");
    assert_eq!(vfs.read("/bin/agent").unwrap(), b"#!wasm bin/agent.wasm\n");
    assert_eq!(vfs.read("/bin/settings").unwrap(), b"#!wasm bin/system.wasm\n");
    assert_eq!(vfs.read("/bin/circles").unwrap(), b"#!wasm bin/circles.wasm\n");
    assert_eq!(vfs.read("/bin/loom").unwrap(), b"#!wasm bin/loom.wasm\n");
    // Pool's window is the system's, as `links`: `pool` is the mesh's program.
    assert_eq!(vfs.read("/bin/links").unwrap(), b"#!wasm bin/system.wasm\n");
    assert_eq!(vfs.read("/bin/pool").unwrap(), b"#!wasm bin/pool.wasm\n");
    assert_eq!(send(&mut desk, Event::Hidden), ((false, false), vec![]));
    // Each kernel effect is its platform call.
    let mut ctl = Ctl::default();
    #[rustfmt::skip]
    let fx = [K::Spawn { pid: 2, sab: true }, K::Send { pid: 1, msg: vec![0x81] },
        K::Start { pid: 2, msg: vec![1], program: kernel::Load::Bytes(vec![0]) },
        K::Reply { pid: 2, errno: 44, data: vec![7] }, K::Word { pid: 2, index: 5, value: 1 },
        K::Kill { pid: 2 }, K::Wake { ms: 1000 }];
    fx.into_iter().for_each(|k| effect(Effect::Kernel(k), &mut ctl, &desk.ai));
    #[rustfmt::skip]
    let want = [Fx::Spawn { pid: 2, sab: true }, Fx::Send { pid: 1, msg: vec![0x81] },
        Fx::Start { pid: 2, msg: vec![1], program: platform::Load::Bytes(vec![0]) },
        Fx::Reply { pid: 2, errno: 44, data: vec![7] }, Fx::Word { pid: 2, index: 5, value: 1 },
        Fx::Kill(2), Fx::Wake(1000)];
    assert_eq!(ctl.effects(), want);
    // The AI model loads with the shell (one not on offer is the default), as do the theme,
    // the dock's favorites and the first visit's mark (after which no Welcome opens).
    ctl.storage_set(ai::MODEL, "openai/gpt-x");
    ctl.storage_set("compusophy.dock", "terminal");
    ctl.storage_set("compusophy.seen", "1");
    let want = shell::Prefs { dock: Some("terminal".into()), seen: true, ..Default::default() };
    assert_eq!(prefs(&ctl), want);
    ctl.session_set(logon::SESSION, Some("0"));
    desk.event(resize(1280.0, 800.0), &mut ctl);
    assert_eq!(desk.ai.status().model, ai::DEFAULT_MODEL);
    assert!(shell(&desk).wm().layout().is_empty());
    // Preferences are kept as compusophy.<key> (the AI model through the AI hub, the face in the
    // list); other keys are dropped, as are streams nobody asked for.
    let pref = |key: &str, value: &str| Effect::Pref { key: key.into(), value: value.into() };
    let mut ctl = Ctl::default();
    #[rustfmt::skip]
    let asked = [("ai.model", "zai/glm-5.3-flash"), ("ai.nope", "x"), ("dock", "studio,files"),
        ("seen", "1"), ("reports", "off"), ("theme", "x"), ("face", "3"), ("face", "10")];
    asked.into_iter().for_each(|(k, v)| effect(pref(k, v), &mut ctl, &desk.ai));
    let store = |k: &str, v: &str| Fx::Store { key: k.into(), value: v.into() };
    #[rustfmt::skip]
    let stored = [store(ai::MODEL, "zai/glm-5.3-flash"), store("compusophy.dock", "studio,files"),
        store("compusophy.seen", "1"), store("compusophy.reports", "off"),
        store(LIST, "CSPR 1 1\n0 00000003 - guest")];
    assert_eq!((ctl.effects(), desk.ai.status().model.as_str()), (&stored[..], ai::MODELS[1]));
    let end = Event::StreamEnd { id: 1, status: 0, error: "".into() };
    for ev in [Event::Chunk { id: 1, data: vec![1] }, end] {
        assert_eq!(
            (send(&mut desk, ev.clone()), input_of(ev, false)),
            (((false, false), vec![]), None)
        );
    }
}

#[test]
fn the_desktop_sends_feedback_and_reports_failures_and_tells_apps() {
    use report::{URL, notes};
    let streamed = |ctl: &Ctl| -> Vec<(u32, String)> {
        let text = |body: &[u8]| String::from_utf8_lossy(body).into_owned();
        let posts = ctl.effects().iter().filter_map(|e| match e {
            Fx::Stream { id, url, body, .. } if url == URL => Some((*id, text(body))),
            _ => None,
        });
        posts.collect()
    };
    // A terminal opens a file in Editor (as its shell asked it to).
    let mut desk = desktop(true);
    screen(&mut desk, vec![uiwire::Request::Open { name: "editor:~/diary-2026.txt".into() }]);
    // Feedback an app asked for leaves at the flush after it, with what is open: apps, no files.
    let mut ctl = Ctl::default();
    let fx = Effect::Feedback { kind: "bug".into(), text: "Dock flickers".into(), context: true };
    apply(vec![fx], &mut ctl, (&desk.ai.clone(), &mut 0.0), &mut desk.report);
    // Of two timers asked for, the sooner stands (the page clock reads 0 here).
    let (mut timer, ai) = (Ctl::default(), desk.ai.clone());
    let wake = |ms| Effect::Kernel(ui::kernel::Effect::Wake { ms });
    apply([1500, 2000, 100].map(wake).into(), &mut timer, (&ai, &mut 0.0), &mut desk.report);
    assert_eq!(timer.effects(), [Fx::Wake(1500), Fx::Wake(100)]);
    desk.flush(&mut ctl, false);
    let sent = streamed(&ctl);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].1.contains(r"windows  welcome, terminal, editor\n"), "{sent:?}");
    assert!(sent[0].1.contains("Bug: Dock flickers") && !sent[0].1.contains("diary"));
    // Its answer is the report's, not the AI's; a 503 holds it, and apps hear so.
    let end = |id, status| Event::StreamEnd { id, status, error: String::new() };
    desk.event(end(sent[0].0, 503), &mut Ctl::default());
    assert!(desk.report.outbox().len() == 1 && desk.report.status(Default::default()).held);
    // A worker that fails is noted with its program and reported.
    let mut ctl = Ctl::default();
    desk.event(Event::ProcError { pid: 5 }, &mut ctl);
    let sent = streamed(&ctl);
    assert!(sent.iter().any(|s| s.1.contains(r#""kind":"error""#)), "{sent:?}");
    assert!(notes(1).starts_with("proc 5"));
    // An AI request's failure is noted (its stream is not a report's); others' ends are not.
    // The Terminal's program asks: a process that runs (one that ended would stop it).
    desk.ai.ask(2, uiwire::Request::Ai { id: 1, body: "{}".into() });
    let mut ctl = Ctl::default();
    desk.flush(&mut ctl, false);
    let asked = |e: &Fx| matches!(e, Fx::Stream { id: 1, url, .. } if url == ai::URL);
    assert!(ctl.effects().iter().any(asked), "the AI's first stream");
    desk.event(end(1, 429), &mut Ctl::default());
    desk.event(end(77, 500), &mut Ctl::default());
    assert_eq!(notes(1), "ai 429\n");
}

#[test]
fn home_and_the_meters_keep_to_the_one_shot_timer() {
    // At once, then by the one-shot timer, armed again if it fires early (here every wake does:
    // the page clock reads 0); hiding keeps it at once. Once another tab kept its own: never.
    let mut desk = desktop(true);
    let touch =
        |d: &mut Desktop, f| sh(d, Msg::Open { oflags: O_CREAT, path: &[Vfs::HOME, f].concat() });
    assert_eq!([touch(&mut desk, "/a"), touch(&mut desk, "/b")], [vec![], vec![Fx::Wake(1001)]]);
    assert_eq!(send(&mut desk, Event::Wake).1, [Fx::Wake(1001)]);
    assert_eq!([send(&mut desk, Event::Hidden).1, send(&mut desk, Event::Wake).1], [[], []]);
    let mut ctl = Ctl::default();
    ctl.storage_set(home::MARK, "another tab's");
    touch(&mut desk, "/c");
    desk.event(Event::Hidden, &mut ctl);
    assert!(desk.home.unkept && touch(&mut desk, "/d").is_empty());
    // A watcher (Activity's process; the shell's here) hears the meters at once, in its read of
    // its events, and the timer is (already) armed for a look a second on; nothing more is due.
    (desk.ai.0.borrow_mut().watch, desk.ai.0.borrow_mut().fresh) = (Some(3), true);
    let read = |d: &mut Desktop| send(d, Event::Proc { pid: 3, msg: vec![0x21, 0, 0, 1, 0] }).1;
    let (fx, stats) = (read(&mut desk), |d: &Vec<u8>| d.get(5..).and_then(stat::Stats::decode));
    let s = fx.iter().find_map(|f| if let Fx::Reply { data, .. } = f { stats(data) } else { None });
    assert!(s.is_some_and(|s| s.loud.len() == stat::LOUD && s.quiet.len() == stat::QUIET));
    assert_eq!((desk.pace.wait(0), desk.wake), (Some(1000), 1001.0));
    assert!(read(&mut desk).iter().all(|f| !matches!(f, Fx::Reply { .. } | Fx::Wake(_))));
}

#[test]
fn a_terminal_behind_its_shell_hears_every_byte_it_wrote() {
    // The Terminal (2) reads its events so far, then waits; its shell (3) writes 2 MiB, a ring
    // at a time, where a megabyte of events is all the Terminal may have waiting.
    let (mut desk, mut part, mut events, mut held) = (desktop(true), vec![], vec![], vec![]);
    let mut step = |pid: u32, msg: Vec<u8>| {
        let (mut read, fx) = (false, send(&mut desk, Event::Proc { pid, msg }).1);
        for f in fx {
            match f {
                Fx::Reply { pid: 2, data, .. } => {
                    part.extend_from_slice(&data);
                    let event = uiwire::Event::decode(&part);
                    (read, _) = (true, event.is_some().then(|| part.clear()));
                    events.extend(event);
                }
                Fx::Word { pid: 3, index: kernel::wire::HOLD, value } => held.push(value),
                _ => {}
            }
        }
        read
    };
    let events_read = || vec![kernel::wire::EVENTS, 0xff, 0xff, 0xff, 0xff];
    while step(2, events_read()) {}
    let rings = 64..96u8;
    rings.clone().for_each(|n| _ = step(3, Msg::ConsWrite { data: &[n; 65_536] }.encode()));
    while step(2, events_read()) {}
    let output = |e: &uiwire::Event| match e {
        uiwire::Event::Output { data } => data.clone(),
        _ => Vec::new(),
    };
    let heard: Vec<u8> = events.iter().flat_map(output).collect();
    let wrote: Vec<u8> = rings.flat_map(|n| [n; 65_536]).collect();
    assert_eq!((heard.len(), heard == wrote), (wrote.len(), true), "all of it, in order");
    // The shell was told to wait while its console held too much, and to write on after.
    assert_eq!(held, [1, 0]);
}

/// The glyphs in `list`, and how often the atlas of `desk` was cleared so far.
fn glyphs(desk: &mut Desktop, list: &DrawList) -> (Vec<gfx::Instance>, u64) {
    let glyphs = list.instances().iter().filter(|i| i.kind == 4.0).copied().collect();
    let text = text_of(&mut desk.shell, &mut desk.parts).expect("a text system");
    (glyphs, text.atlas_mut().generation())
}

/// Leaves the atlas of `desk` no room: the next glyph that is not on it clears it.
fn fill(desk: &mut Desktop) {
    let atlas = text_of(&mut desk.shell, &mut desk.parts).expect("a text system").atlas_mut();
    for side in [256, 64, 16, 4, 1] {
        while atlas.alloc(side, side).is_some() {}
    }
}

#[test]
fn a_frame_in_which_the_atlas_was_cleared_is_drawn_again_whole() {
    // A Monitor over a Terminal, their windows open (the clock past their rise): the desktop
    // the Monitor holds draws with the desktop's own text system, in a loop of its own.
    let mut desk = desktop(true);
    screen(&mut desk, vec![uiwire::Request::Open { name: "monitor".into() }]);
    assert!(shell(&desk).open_apps().contains(&"monitor"));
    let drawn = |desk: &mut Desktop, now: f64| {
        let (shell, mut list) = (desk.shell.as_mut().expect("made"), DrawList::new());
        shell.set_now(now);
        shell.draw(&mut list);
        glyphs(desk, &list)
    };
    let (rising, (shown, cleared)) = (drawn(&mut desk, 0.0), drawn(&mut desk, 60_000.0));
    // The atlas full, the bold face comes: the first title in it, the Terminal's under the
    // Monitor, clears the atlas, after the home screen's glyphs were drawn from it.
    fill(&mut desk);
    let text = text_of(&mut desk.shell, &mut desk.parts).expect("a text system");
    text.set_font(FontId::SansBold, SEMI.to_vec()).unwrap();
    let (frame, again) = (drawn(&mut desk, 60_000.0), drawn(&mut desk, 60_000.0));
    assert_eq!((frame.1, again.1), (cleared + 1, cleared + 1), "cleared once, in the first");
    // Every glyph of the frame it was cleared in sits where the next frame, which makes none,
    // finds it: none points at what was cleared.
    assert!(shown.len() > rising.0.len() + 100 && frame.0.len() == shown.len());
    assert!(frame.0 == again.0, "a glyph of the frame points at what was cleared");
    // The same when what clears it is drawn after the desktop: the card that files went
    // unkept, over it.
    let mut desk = desktop(false);
    let painted = |desk: &mut Desktop| {
        desk.paint(1.0, &Ctl::default());
        let list = std::mem::take(&mut desk.list);
        glyphs(desk, &list)
    };
    let (shown, cleared) = painted(&mut desk);
    fill(&mut desk);
    desk.logon = Some(Logon::unkept((1280.0, 800.0), ""));
    let (frame, again) = (painted(&mut desk), painted(&mut desk));
    assert_eq!((frame.1, again.1), (cleared + 1, cleared + 1), "cleared once, by the card");
    assert!(shown.len() > 20 && frame.0.len() > shown.len() && frame.0 == again.0);
}

#[test]
fn a_reset_erases_every_key_the_device_keeps_the_mesh_pins_among_them() {
    // The reset (asked here by the Terminal's window, one of the OS's own): every key goes, then
    // the page reloads to the welcome; the desktop is gone at once, so nothing is kept after it.
    let mut desk = desktop(true);
    let fx = screen(&mut desk, vec![uiwire::Request::Reset]);
    let at = |want: &Fx| fx.iter().position(|f| f == want);
    let (erase, reload) = (at(&Fx::Erase(ALL.into())), at(&Fx::Reload));
    assert!(erase.is_some() && erase < reload && desk.shell.is_none(), "{fx:?}");
    // Each profile's mesh pins (as the relay names them: under the profile's own keys) are
    // among them. A profile whose pins are gone no longer knows its key, so its links'
    // certificate, kept where no erase reaches, is made anew: the device is not who it was.
    let pins = [&logon::own("compusophy.mesh"), ".pins"].concat();
    let other = logon::profiles::key(3, "mesh.pins");
    let mut ctl = Ctl::default();
    [&pins, &other].into_iter().for_each(|k| ctl.storage_set(k, "key sha-256 AB"));
    ctl.storage_erase(ALL);
    assert_eq!((ctl.storage_get(&pins), ctl.storage_get(&other)), (None, None));
    assert!(logon::profiles::PER_PROFILE.contains(&"mesh.pins"), "and with a profile erased");
}

#[test]
fn a_game_that_stopped_asks_for_no_more_frames() {
    use platform::cart::State::{Failed, Loading, Ready};
    // Loading or running, a game draws on its own clock: its window shows each new frame.
    assert_eq!([Loading, Ready].map(|live| game::next_frame(Some(live), false)), [Some(0); 2]);
    // One that stopped with an error still runs, as far as the page knows (only its `error()`
    // says otherwise), and its window shows why, a note that does not change: asking for a
    // frame at every frame kept the whole desktop drawing at the display's rate for as long as
    // the window stayed open. An idle desktop draws no frame.
    assert_eq!(game::next_frame(Some(Ready), true), None);
    let gone = [Some(Failed("no such module".into())), None];
    assert_eq!(gone.map(|live| game::next_frame(live, true)), [None; 2]);
    assert_eq!(game::next_frame(None, false), None);
    // Natively no cartridge runs: a game's window, drawn or not, asks for none.
    assert_eq!(ui::App::frame_in(&game::Game::new(&game::GAMES[0]), 0.0), None);
}

#[test]
fn a_monitor_holds_a_desktop_whose_programs_run_in_a_pid_range_of_its_own() {
    use ui::{App as _, AppEvent as E, Request as R};
    let ai = ai::Ai::default();
    assert!(registry(ai.clone(), monitor::MAX_DEPTH)("monitor").is_none(), "no deeper");
    assert!(registry(ai.clone(), monitor::MAX_DEPTH - 1)("monitor").is_some());
    let (mut vfs, mut kernel) = (Vfs::new(), kernel::Kernel::new());
    let mut asks = |m: &mut monitor::Monitor, ev: Option<E>| {
        let mut cx = ui::Cx::new(&mut vfs, &mut kernel, 0.0);
        match ev {
            Some(ev) => _ = m.event(ev, &mut cx),
            None => m.closing(&mut cx),
        }
        cx.take_requests()
    };
    monitor::note(true, None);
    let (mut a, mut b) = (monitor::Monitor::new(1), monitor::Monitor::new(1));
    assert!(!a.has_kernel() && !a.runs(monitor::FIRST + 1));
    asks(&mut a, Some(E::Resized { w: 900.0, h: 600.0 }));
    asks(&mut b, Some(E::Resized { w: 900.0, h: 600.0 }));
    // Each its own range past the page's.
    let (one, two) = (monitor::FIRST, monitor::FIRST + monitor::SPAN);
    assert!(a.has_kernel() && a.runs(one + 1) && !a.runs(two + 1) && !a.runs(5));
    assert!(b.runs(two + 1) && !b.runs(one + 1));
    // Its desktop opens a Terminal (Alt+Enter): the program's worker is asked of the page
    // through the window, in its range; its READY comes back to it, and its Start goes out.
    let alt = Mods { alt: true, ..Mods::default() };
    let spawned = asks(&mut a, Some(E::Key { key: Key::Enter, mods: alt }));
    let pid = one + 1;
    assert!(spawned.contains(&R::Kernel(K::Spawn { pid, sab: true })), "{spawned:?}");
    let ready = vec![kernel::wire::READY, kernel::wire::VERSION];
    let started = asks(&mut a, Some(E::Proc { pid, msg: ready }));
    assert!(started.iter().any(|r| matches!(r, R::Kernel(K::Start { pid: p, .. }) if *p == pid)));
    // Closed, it ends what runs in it.
    let ended = asks(&mut a, None);
    assert!(ended.contains(&R::Kernel(K::Kill { pid })), "{ended:?}");
}

#[test]
fn a_monitors_desktop_asks_nothing_of_the_pages_ai_hub() {
    use ui::{AppEvent as E, Request as R};
    use uiwire::Request as Ask;
    // The page's hub, its Activity (process 7) watching the meters.
    let ai = ai::Ai::default();
    ai.0.borrow_mut().watch = Some(7);
    let (mut vfs, mut page) = (Vfs::new(), kernel::Kernel::new());
    monitor::note(true, None);
    let mut held = registry(ai.clone(), 0)("monitor").expect("a Monitor");
    let mut asks = |m: &mut Box<dyn ui::App>, k: &mut kernel::Kernel, ev: E| {
        let mut cx = ui::Cx::new(&mut vfs, k, 0.0);
        m.event(ev, &mut cx);
        cx.take_requests()
    };
    asks(&mut held, &mut page, E::Resized { w: 900.0, h: 600.0 });
    // Its desktop opens a Terminal, one of the OS's own windows (they may ask what Activity's
    // and Pool's do), whose program asks to watch the meters, of the mesh, and of the AI.
    let alt = Mods { alt: true, ..Mods::default() };
    let spawned = asks(&mut held, &mut page, E::Key { key: Key::Enter, mods: alt });
    let pid = spawned.iter().find_map(|r| match r {
        R::Kernel(K::Spawn { pid, .. }) => Some(*pid),
        _ => None,
    });
    let pid = pid.expect("its Terminal's program");
    assert!(pid > monitor::FIRST, "in its own kernel's range");
    let colony = Ask::Colony { what: "loom public on".into() };
    let job = Ask::Job { name: "fractal".into(), chunks: vec!["0 tile".into()] };
    let ask = Ask::Ai { id: 1, body: "{}".into() };
    let requests = vec![Ask::Watch { on: true }, colony, job, ask];
    let frame = uiwire::Frame { requests, ..Default::default() }.encode();
    let draw = E::Proc { pid, msg: [&[kernel::wire::DRAW][..], &frame].concat() };
    asks(&mut held, &mut page, draw);
    // A guest's: none of it reaches the page's hub. Activity still has the meters (the held
    // window took them, and they went to a process the page does not run), and the pool of
    // the profile signed in is asked nothing (it was let loose, and given a job, from inside).
    ai.pump(&mut Ctl::default(), &mut page);
    assert_eq!(ai.0.borrow().watch, Some(7));
    assert!(ai.0.borrow().mesh.is_empty(), "{:?}", ai.0.borrow().mesh);
    // And the program that asked for the AI hears at once that it gets none (it waited for an
    // answer that never came): a Terminal's own program is none that may ask, here as on the
    // page; one that may (Studio's) would hear from this desktop's hub that it has no AI.
    let mut heard = Vec::new();
    for _ in 0..16 {
        let read = E::Proc { pid, msg: vec![kernel::wire::EVENTS, 0, 0, 1, 0] };
        heard.extend(asks(&mut held, &mut page, read).into_iter().filter_map(|r| match r {
            R::Kernel(K::Reply { pid: p, errno: 0, data }) if p == pid => {
                uiwire::Event::decode(&data)
            }
            _ => None,
        }));
    }
    let end = uiwire::Event::AiEnd { id: 1, status: 0, error: crate::remote::NO_AI.into() };
    assert!(heard.contains(&end), "{heard:?}");
}

/// Files past what `localStorage` takes go to the page's store of bytes, and come back from it:
/// the write answers later, one at a time; a line in `localStorage` says where they are; a
/// snapshot short again returns; a start waits for the bytes before it makes the desktop; and
/// signing out waits for them to land.
#[test]
fn files_past_what_local_storage_takes_go_to_the_store_of_bytes() {
    let touch =
        |d: &mut Desktop, f| sh(d, Msg::Open { oflags: O_CREAT, path: &[Vfs::HOME, f].concat() });
    let full = || {
        // (Room for the short lines only: the mark, the line that says where the files are.)
        let mut ctl = Ctl::default();
        ctl.storage_room(8);
        ctl
    };
    let put = |ctl: &Ctl| {
        ctl.effects().iter().find_map(|f| match f {
            Fx::BlobPut { key, data } if key == home::KEY => Some(data.clone()),
            _ => None,
        })
    };
    // Storage full as the page hides: the snapshot goes to the store, and nothing is unkept yet.
    let mut desk = desktop(true);
    let _ = (touch(&mut desk, "/a"), touch(&mut desk, "/b"));
    let mut ctl = full();
    desk.event(Event::Hidden, &mut ctl);
    let sent = put(&ctl).expect("a put into the store of bytes");
    assert!(desk.home.putting() && !desk.home.unkept && sent.starts_with(b"CSHM"));
    // A change made meanwhile waits its turn: one write at a time.
    touch(&mut desk, "/c");
    let mut ctl = full();
    desk.event(Event::Hidden, &mut ctl);
    assert!(put(&ctl).is_none(), "{:?}", ctl.effects());
    // It took: `localStorage` gives its own copy's room back and says where the files are.
    let mut ctl = full();
    desk.event(Event::Stored { ok: true }, &mut ctl);
    assert!(!desk.home.putting() && !desk.home.unkept);
    assert!(ctl.effects().contains(&Fx::Remove(home::KEY.into())), "{:?}", ctl.effects());
    // The change that waited goes to the store too, and with room again a short snapshot
    // comes back to `localStorage`: the line and the bytes go.
    let mut ctl = full();
    desk.event(Event::Hidden, &mut ctl);
    assert!(put(&ctl).is_some_and(|data| data.len() > sent.len()));
    desk.event(Event::Stored { ok: true }, &mut full());
    touch(&mut desk, "/d");
    let mut ctl = Ctl::default();
    desk.event(Event::Hidden, &mut ctl);
    let back = [Fx::Remove(home::BIG.into()), Fx::BlobRemove(home::KEY.into())];
    assert!(put(&ctl).is_none() && back.iter().all(|f| ctl.effects().contains(f)));
    // A put that did not take: the files are unkept, and the desktop is told.
    let mut desk = desktop(true);
    let _ = (touch(&mut desk, "/a"), touch(&mut desk, "/b"));
    desk.event(Event::Hidden, &mut full());
    assert!(desk.home.putting());
    desk.event(Event::Stored { ok: false }, &mut full());
    assert!(desk.home.unkept && !desk.home.putting());
    // Signing out waits for the write to land, then goes (to the welcome, by a reload).
    let mut desk = desktop(true);
    let _ = (touch(&mut desk, "/a"), touch(&mut desk, "/b"));
    let mut ctl = full();
    desk.sign_out(&mut ctl, false);
    assert!(put(&ctl).is_some() && !ctl.effects().contains(&Fx::Reload));
    let mut ctl = full();
    desk.event(Event::Stored { ok: true }, &mut ctl);
    assert!(ctl.effects().contains(&Fx::Reload), "{:?}", ctl.effects());
    // A start whose files are in the store asks for them, and makes the desktop when they come.
    let (mut desk, mut ctl) = (fresh(), Ctl::default());
    ctl.session_set(logon::SESSION, Some("0"));
    ctl.storage_set(home::BIG, "64");
    desk.event(resize(1280.0, 800.0), &mut ctl);
    assert!(ctl.effects().contains(&Fx::BlobGet(home::KEY.into())) && desk.shell.is_none());
    desk.event(resize(1280.0, 800.0), &mut Ctl::default());
    assert!(desk.shell.is_none(), "asked once, and waited for");
    let mut ctl = Ctl::default();
    desk.event(Event::Loaded { data: Some(sent) }, &mut ctl);
    let shell = desk.shell.as_ref().expect("the desktop, its files back");
    let home = |f: &str| [Vfs::HOME, f].concat();
    assert!(shell.vfs().is_file(&home("/a")) && shell.vfs().is_file(&home("/b")));
    // Nothing there after all: the desktop starts with a fresh /home, the line goes, and it is
    // reported; bytes that do not read back stay, and nothing is kept over them.
    let start = |data: Option<Vec<u8>>| {
        let (mut desk, mut ctl) = (fresh(), Ctl::default());
        ctl.session_set(logon::SESSION, Some("0"));
        ctl.storage_set(home::BIG, "64");
        desk.event(resize(1280.0, 800.0), &mut ctl);
        let mut ctl = Ctl::default();
        desk.event(Event::Loaded { data }, &mut ctl);
        (desk, ctl)
    };
    let (desk, ctl) = start(None);
    assert!(desk.shell.is_some() && !desk.home.unkept);
    assert!(ctl.effects().contains(&Fx::Remove(home::BIG.into())));
    let (desk, _) = start(Some(b"not a snapshot".to_vec()));
    assert!(desk.shell.is_some() && desk.home.unkept);
}

/// A frame of a Terminal's screen, six cells a row, showing `rows`, as its program draws it.
fn shows(rows: &[&str]) -> Vec<u8> {
    let cell = |c: char| [&(c as u32 | 1 << 24).to_le_bytes()[..], &[0; 9]].concat();
    let cells = rows.concat().chars().flat_map(cell).collect();
    let screen =
        uiwire::Node::Screen { id: 1, cols: 6, rows: rows.len() as u16, cursor: None, cells };
    let f = uiwire::Frame { nodes: vec![screen], ..Default::default() }.encode();
    [&[kernel::wire::DRAW][..], &f].concat()
}

#[test]
fn what_is_selected_in_a_window_is_copied_to_the_clipboard_inside_its_key() {
    let mut desk = desktop(true);
    send(&mut desk, Event::Proc { pid: 2, msg: shows(&["ls -la", "ok    "]) });
    frame(&mut desk);
    let copied = |fx: Vec<Fx>| {
        let text = |f: Fx| if let Fx::Copy(text) = f { Some(text) } else { None };
        fx.into_iter().filter_map(text).collect::<Vec<_>>()
    };
    // Ctrl+C with nothing selected is the shell's interrupt: nothing is copied.
    let (handled, fx) = send(&mut desk, key("KeyC/c/c", true));
    assert!(handled.1 && copied(fx).is_empty());
    // A mouse pressed on the Terminal's screen and dragged selects its cells: a frame shows
    // them; then Ctrl+C copies them, the write asked of the page inside that key's event, the
    // browser's own copy prevented.
    let p = shell(&desk).wm().layout().into_iter().find(|p| p.focused).expect("the Terminal");
    let c = host::content_rect(gfx::RectF::from_i32(p.rect.x, p.rect.y, p.rect.w, p.rect.h));
    let at = |col: f32, row: f32| (c.x + 14.0 + 8.0 * col, c.y + 14.0 + 17.0 * row + 8.0);
    let ((x, y), (x1, y1)) = (at(3.0, 0.0), at(2.0, 1.0));
    send(&mut desk, Event::PointerDown { x, y, button: 0, touch: false });
    assert!(send(&mut desk, Event::PointerMove { x: x1, y: y1 }).0.0, "selected: a frame");
    send(&mut desk, Event::PointerUp { x: x1, y: y1, button: 0 });
    let (handled, fx) = send(&mut desk, key("KeyC/c/c", true));
    assert_eq!((handled, copied(fx)), ((true, true), vec!["-la\nok".to_string()]));
    assert!(copied(send(&mut desk, key("KeyC/c/c", true)).1).is_empty(), "the interrupt again");
    // Ctrl+Shift+C and Cmd+C, with nothing selected, copy all the screen shows.
    for chord in ["KeyC/C/cs", "KeyC/c/m"] {
        let (handled, fx) = send(&mut desk, key(chord, true));
        assert_eq!((handled.1, copied(fx)), (true, vec!["ls -la\nok".to_string()]), "{chord}");
    }
    // A finger's drag scrolls, and selects nothing.
    send(&mut desk, Event::PointerDown { x, y, button: 0, touch: true });
    send(&mut desk, Event::PointerMove { x: x1, y: y1 });
    send(&mut desk, Event::PointerUp { x: x1, y: y1, button: 0 });
    assert!(copied(send(&mut desk, key("KeyC/c/c", true)).1).is_empty());
}

#[test]
fn what_is_copied_in_a_monitors_desktop_goes_out_through_its_window() {
    use ui::{AppEvent as E, Request as R};
    let (mut vfs, mut page) = (Vfs::new(), kernel::Kernel::new());
    monitor::note(true, None);
    let mut held = registry(ai::Ai::default(), 0)("monitor").expect("a Monitor");
    let mut asks = |ev: E| {
        let mut cx = ui::Cx::new(&mut vfs, &mut page, 0.0);
        held.event(ev, &mut cx);
        cx.take_requests()
    };
    asks(E::Resized { w: 900.0, h: 600.0 });
    // Its desktop opens a Terminal, whose screen shows a word; Ctrl+Shift+C there copies it,
    // and the copy is asked of the page that holds the Monitor.
    let alt = Mods { alt: true, ..Mods::default() };
    let spawned = asks(E::Key { key: Key::Enter, mods: alt });
    let pid = spawned.iter().find_map(|r| match r {
        R::Kernel(K::Spawn { pid, .. }) => Some(*pid),
        _ => None,
    });
    asks(E::Proc { pid: pid.expect("its Terminal's program"), msg: shows(&["hello "]) });
    let chord = Mods { ctrl: true, shift: true, ..Mods::default() };
    let copied = asks(E::Key { key: Key::Char('c'), mods: chord });
    assert!(copied.contains(&R::Copy("hello".into())), "{copied:?}");
}
