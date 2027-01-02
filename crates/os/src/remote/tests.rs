use super::*;
use crate::ai::{self, Ai, CHUNK};
use gfx::{DrawList, RectF};
use platform::{Ctl, Effect as Fx};
use ui::AppEvent::Resized;
use ui::kernel::{Effect as K, Kernel, wire};
use ui::{FontId, Hit, Request as R, THEMES, TextSystem, UiState};
use uiwire::{Class, Node, Span, Variant, mods};

const MONO: &[u8] = include_bytes!("../../../../assets/fonts/deferred/JetBrainsMono-Regular.ttf");

/// Studio editing a file, its kernel (isolated) and files.
struct Sys {
    r: Remote,
    k: Kernel,
    fs: Vfs,
    asked: Vec<R>,
}

impl Sys {
    /// With `start`, running: its first size (600 x 400) given, its Resize read.
    fn new(start: bool) -> Sys {
        let mut fs = Vfs::new();
        fs.mkdir("/bin").and(fs.write(STUDIO, b"#!wasm bin/studio.wasm\n")).unwrap();
        let mut k = Kernel::new();
        k.set_isolated(true);
        let argv = ["studio", "edit", "/apps/counter.app"].map(String::from).into();
        let r = Remote { types: true, ..Remote::new(STUDIO, argv, &Ai::default()) };
        let mut s = Sys { r, k, fs, asked: Vec::new() };
        if start {
            s.ev(AppEvent::Resized { w: 600.0, h: 400.0 });
            s.events();
        }
        s
    }

    /// Runs `f` with a [`Cx`], keeping what it asked for.
    fn cx<T>(&mut self, f: impl FnOnce(&mut Remote, &mut Cx<'_>) -> T) -> T {
        let mut cx = Cx::new(&mut self.fs, &mut self.k, 0.0);
        let out = f(&mut self.r, &mut cx);
        self.asked.extend(cx.take_requests());
        out
    }

    fn ev(&mut self, ev: AppEvent) -> bool {
        self.cx(|r, cx| r.event(ev, cx))
    }

    fn show(&mut self, nodes: Vec<Node>, requests: Vec<Request>) -> bool {
        let f = Frame { seq: 0, title: "T".into(), requests, nodes };
        self.cx(|r, cx| r.frame(2, &f.encode(), cx))
    }

    /// What the program reads now, an event a read.
    fn events(&mut self) -> Vec<Event> {
        let (mut out, mut n) = (Vec::new(), usize::MAX);
        while out.len() != n {
            n = out.len();
            self.k.message(&mut self.fs, 2, &[wire::EVENTS, 0, 0, 1, 0]);
            out.extend(self.k.take_effects().into_iter().filter_map(|e| match e {
                K::Reply { pid: 2, errno: 0, data } => Some(Event::decode(&data).expect("event")),
                _ => None,
            }));
        }
        out
    }

    /// One focused frame at 600 x 400 (content at the origin): the list and hits.
    fn draw(&mut self) -> (DrawList, Vec<Hit>) {
        let mut ts = TextSystem::new(crate::SANS.to_vec()).unwrap();
        ts.set_font(FontId::Mono, MONO.to_vec()).unwrap();
        let (mut list, mut hits) = (DrawList::new(), Vec::new());
        let state = UiState { focused: true, ..UiState::default() };
        let rect = RectF::new(0.0, 0.0, 600.0, 400.0);
        self.r.draw(&mut Ui::new(&mut list, &mut ts, rect, &mut hits, state, &THEMES[0]));
        (list, hits)
    }
}

fn text(t: &str) -> AppEvent {
    AppEvent::Text(t.into())
}

/// A key with the modifiers in `mods`: Ctrl, Meta and Shift as `c m s`.
fn key(key: Key, mods: &str) -> AppEvent {
    let [ctrl, meta, shift] = ['c', 'm', 's'].map(|m| mods.contains(m));
    AppEvent::Key { key, mods: Mods { ctrl, meta, shift, alt: false } }
}

fn press(id: u32) -> AppEvent {
    AppEvent::PointerDown { x: 0.0, y: 0.0, id: Some(WidgetId(id)) }
}

fn input(id: u32, value: &str) -> Node {
    Node::Input { id, value: value.into(), placeholder: "name".into() }
}

fn code(version: u32, text: &str, spans: Vec<Span>) -> Node {
    let offer = uiwire::Offer::default();
    Node::Code { id: 4, version, line_numbers: true, text: text.into(), spans, offer }
}

fn change(id: u32, version: u32, text: &str) -> Event {
    Event::Change { id, version, text: text.into() }
}

#[test]
fn names_open_studio_and_the_first_size_starts_it() {
    let open = |name: &str| open(name, &Ai::default());
    let argv = |name: &str| open(name).map(|a| (a.title(), a.icon(), a.preferred_size()));
    let studio = |title: &str| Some((title.into(), STUDIO_ICON, Some((880.0, 560.0))));
    assert_eq!(argv("studio"), studio("Studio"));
    assert_eq!(argv("studio:counter.app"), studio("Studio \u{2014} counter.app"));
    assert_eq!(argv("/tmp/x.app"), Some(("x.app".into(), APP_ICON, None)));
    assert!(["studio:", ".apps", ""].iter().all(|n| open(n).is_none()));
    assert_eq!(argv("assistant"), Some(("Assistant".into(), ASSISTANT_ICON, Some((560.0, 600.0)))));
    // About, Feedback and Files: bin/system.wasm, as their markers name it.
    let sys = |n: &str| open(n).map(|a| (a.title(), a.icon(), a.preferred_size(), a.compact()));
    let want = |i: usize, c| Some((SYSTEM[i].1.into(), SYSTEM[i].2, Some(SYSTEM[i].3), c));
    let got = [sys("about"), sys("feedback"), sys("files:~/a"), sys("editor:~/b.txt")];
    assert_eq!(got, [want(0, true), want(1, true), want(2, false), want(4, false)]);
    assert_eq!(sys("activity"), want(5, true));
    // Pool's window is `links` (`/bin/pool` is the mesh's program); `pool` opens it too.
    assert_eq!([sys("links"), sys("pool")], [want(6, true), want(6, true)]);
    assert_eq!((SYSTEM[6].1, sys("pool:x")), ("Pool", None));
    assert!(SYSTEM[2].2.glyph == Glyph::Folder && open("system").is_none());
    // Until their first frames, the windows of programs that open on a field take typing.
    let typing = |n: &str| open(n).is_some_and(|a| a.wants_text_input());
    let fields = ["studio", "studio:a.app", "assistant", "editor:~/b", "feedback", "terminal"];
    let none = ["about", "files:~/a", "welcome", "activity", "links", "settings", "/tmp/x.app"];
    assert!(fields.iter().all(|n| typing(n)) && none.iter().all(|n| !typing(n)));
    // Before a frame: a still note, the title its own; no process yet; it takes typing.
    let mut s = Sys::new(false);
    assert!(s.r.wants_text_input() && s.k.procs().is_empty());
    let (list, hits) = s.draw();
    assert!(hits.is_empty() && !list.is_empty() && s.r.title().is_empty());
    // The first size starts it; once the worker is ready, Start carries the marker's URL.
    assert!(s.ev(AppEvent::Resized { w: 640.4, h: 1e9 }));
    assert_eq!(s.k.procs(), [(2, "studio".into(), true)]);
    assert_eq!(s.k.take_effects(), [K::Spawn { pid: 2, sab: true }]);
    s.k.message(&mut s.fs, 2, &wire::Msg::Ready { version: wire::VERSION }.encode());
    let (start, url) = (s.k.take_effects().pop(), ui::kernel::Load::Url("bin/studio.wasm".into()));
    assert!(matches!(start, Some(K::Start { pid: 2, program, .. }) if program == url));
    // The size is its first event, then the AI settings; the same size is no news, a new one is.
    [(640.0, 1e9), (500.0, 400.0)].into_iter().for_each(|(w, h)| _ = s.ev(Resized { w, h }));
    let config = Event::Config { model: ai::DEFAULT_MODEL.into() };
    let sized = [Event::Resize { w: 640, h: 65_535 }, config, Event::Resize { w: 500, h: 400 }];
    assert_eq!(s.events(), sized);
    // Frames of other pids are dropped. A first frame that does not decode is from a program
    // newer than the desktop, which says so; one after a frame is dropped.
    let f = Frame { title: "Mine".into(), ..Frame::default() }.encode();
    assert!(!s.cx(|r, cx| r.frame(3, &f, cx)) && s.r.note.is_empty());
    assert!(s.cx(|r, cx| r.frame(2, &f[1..], cx)) && s.r.note == NEWER && s.r.frame.is_none());
    assert!(s.cx(|r, cx| r.frame(2, &f, cx)) && s.r.title() == "Mine");
    assert!(!s.cx(|r, cx| r.frame(2, &f[1..], cx)) && s.r.title() == "Mine");
    // Activity runs the OS's own program, whatever its marker says. Its window may watch, end a
    // process (Studio's here, whose window a kill, 137, closes; Activity's runs on) and reset.
    let mut s = Sys::new(false);
    s.r = Remote { own: Some(OWN), ..Remote::new(STUDIO, vec!["activity".into()], &Ai::default()) };
    s.ev(AppEvent::Resized { w: 1.0, h: 1.0 });
    s.k.message(&mut s.fs, 2, &wire::Msg::Ready { version: wire::VERSION }.encode());
    let url = ui::kernel::Load::Url("bin/system.wasm".into());
    assert!(matches!(s.k.take_effects().pop(), Some(K::Start { program, .. }) if program == url));
    let mut studio = Remote::new(STUDIO, vec!["studio".into()], &Ai::default());
    studio.event(AppEvent::Resized { w: 1.0, h: 1.0 }, &mut Cx::new(&mut s.fs, &mut s.k, 0.0));
    s.show(vec![], vec![Request::Watch { on: true }, Request::End { pid: 3 }, Request::Reset]);
    s.r.ai.pump(&mut Ctl::default(), &mut s.k);
    let mut cx = Cx::new(&mut s.fs, &mut s.k, 0.0);
    assert!(!studio.event(AppEvent::Io, &mut cx) && cx.take_requests() == [R::CloseSelf]);
    assert!(s.r.ai.0.borrow().watch == Some(2) && s.k.procs() == [(2, "activity".into(), true)]);
    assert_eq!(s.asked, [R::Reset]);
    // A missing program says so and none starts; a failed one says why.
    let mut s = Sys::new(false);
    assert!(s.fs.remove(STUDIO, false).is_ok() && s.ev(AppEvent::Resized { w: 1.0, h: 1.0 }));
    assert_eq!((s.r.note.as_str(), s.k.procs().len()), ("/bin/studio: not found", 0));
    assert!(!s.r.wants_text_input());
    let mut s = Sys::new(true);
    s.k.message(&mut s.fs, 2, &wire::Msg::ConsWrite { data: b"panicked\n" }.encode());
    s.k.message(&mut s.fs, 2, &wire::Msg::Exit { status: 101 }.encode());
    assert!(s.ev(AppEvent::Io));
    let why = ("studio stopped with status 101", "panicked\n");
    assert_eq!((s.r.note.as_str(), s.r.log.as_str()), why);
    assert!(s.asked == [R::Agent(Request::Status { working: false })] && s.r.frame.is_none());
}

/// What linked devices share is asked for Studio's windows and for no other's.
#[test]
fn only_studio_hears_what_linked_devices_share() {
    let mut s = Sys::new(true);
    let ask = Request::Near { text: "app".into() };
    let pump = |s: &mut Sys| {
        s.r.ai.pump(&mut Ctl::default(), &mut s.k);
        std::mem::take(&mut s.r.ai.0.borrow_mut().mesh)
    };
    for other in ["clock", "loom", "assistant", "files"] {
        s.r.argv[0] = other.into();
        s.show(vec![], vec![ask.clone()]);
        assert!(pump(&mut s).is_empty(), "{other}");
    }
    s.r.argv[0] = "studio".into();
    s.show(vec![], vec![ask.clone()]);
    assert_eq!(pump(&mut s), [(2, ask)]);
}

#[test]
fn clicks_keys_and_requests_go_through() {
    let mut s = Sys::new(true);
    let button = Node::Button { id: 1, variant: Variant::Primary, label: "Run".into() };
    let size = Request::Size { w: 300, h: 200 };
    let open = Request::Open { name: "studio:/apps/x.app".into() };
    assert!(s.show(vec![button.clone()], vec![size.clone(), open]));
    // Size only in the first frame.
    let (kind, text, context) = (String::from("idea"), String::from("more"), true);
    let report = Request::Feedback { kind, text, context };
    // A report with no key or press in the window before it is no person's: it goes nowhere.
    s.show(vec![button.clone()], vec![size, Request::Close, report.clone()]);
    let open = R::Open { name: "studio:/apps/x.app".into(), floating: false };
    assert_eq!(s.asked, [R::Size(300, 200), open, R::CloseSelf]);
    // On the heels of a press it goes, from a program made to send one; half a minute on,
    // or from any other program, it does not.
    let feedback = R::Feedback { kind: "idea".into(), text: "more".into(), context };
    s.ev(AppEvent::PointerDown { x: 5.0, y: 5.0, id: None });
    s.show(vec![button.clone()], vec![report.clone()]);
    assert_eq!(s.asked[3..], [feedback]);
    let late = Frame { seq: 0, title: "T".into(), requests: vec![report.clone()], nodes: vec![] };
    let mut cx = Cx::new(&mut s.fs, &mut s.k, 30_001.0);
    assert!(s.r.frame(2, &late.encode(), &mut cx) && cx.take_requests().is_empty());
    s.r.argv[0] = "clock".into();
    s.ev(AppEvent::PointerDown { x: 5.0, y: 5.0, id: None });
    s.show(vec![button.clone()], vec![report, Request::Ai { id: 9, body: "{}".into() }]);
    assert_eq!(s.asked.len(), 4, "{:?}", s.asked);
    let refused = Event::AiEnd { id: 9, status: 0, error: super::NO_AI.into() };
    assert!(s.events().contains(&refused), "its ask of the AI is answered, and refused");
    s.r.argv[0] = "studio".into();
    assert!(!s.ev(AppEvent::Click(WidgetId(1))) && !s.ev(AppEvent::Click(WidgetId(0))));
    assert!(s.ev(AppEvent::Focus(false)), "the window's focus, told");
    // Chords and Escape and Enter are keys; plain keys are not.
    assert!(!s.ev(key(Key::Char('s'), "c")));
    let plain = [key(Key::Char('s'), ""), key(Key::Enter, ""), key(Key::Space, "ms")];
    plain.into_iter().chain([key(Key::F(5), "")]).for_each(|ev| _ = s.ev(ev));
    let k = |key, mods, ch| Event::Key { id: 0, key, mods, ch };
    let (char, ms) = (uiwire::Key::Char, mods::META | mods::SHIFT);
    let keys = [k(char, mods::CTRL, 's'), k(uiwire::Key::Enter, 0, '\0'), k(char, ms, ' ')];
    let want = [&[Event::Click { id: 1 }, Event::Focus { on: false }][..], &keys].concat();
    assert_eq!(s.events(), want);
    // Acts go to the host, answers to the program; busy while starting or until a click is drawn.
    assert!(Sys::new(true).r.busy() && !Sys::new(false).r.busy() && s.r.busy());
    let act = Request::Act { id: 4, act: uiwire::Act::Wait { ms: 0 }.encode() };
    s.show(vec![], vec![act.clone(), Request::Status { working: true }]);
    assert_eq!(s.asked[4..], [R::Agent(act), R::Agent(Request::Status { working: true })]);
    let ev = [AppEvent::Click(WidgetId(1)), AppEvent::Agent(Event::Halt)].map(|e| s.ev(e));
    assert!(ev == [false; 2] && s.r.busy() && s.events() == [Event::Click { id: 1 }, Event::Halt]);
    assert!(s.show(vec![], vec![]) && !s.r.busy());
    // A program that asks for keys gets plain ones too, while no field has the keyboard; a
    // grid's press taps its square (a Tick out, after that one's frame); each busy till its
    // answer. The tap's Click, on what has the grid's id by then, is none.
    let grid = || vec![Node::Grid { id: 7, cols: 2, cells: vec![0; 4], texts: Vec::new() }];
    s.show(grid(), vec![Request::Keys { on: true }, Request::Timer { ms: 100 }]);
    assert!(!s.ev(key(Key::Left, "")) && s.events() == [k(uiwire::Key::Left, 0, '\0')]);
    assert!(s.r.busy() && s.show(grid(), vec![]) && !s.r.busy() && s.draw().1.len() == 1);
    [0.0, 100.0].into_iter().for_each(|now_ms| _ = s.ev(AppEvent::Tick { now_ms }));
    s.ev(AppEvent::PointerDown { x: 270.0, y: 25.0, id: Some(WidgetId(7)) });
    let again = vec![Node::Button { id: 7, variant: Variant::Normal, label: "Again".into() }];
    assert!(s.show(grid(), vec![]) && s.r.busy() && s.show(again, vec![]) && !s.r.busy());
    assert!(s.draw().1.len() == 1 && !s.ev(AppEvent::Click(WidgetId(7))));
    assert_eq!(s.events(), [Event::Tick { ms: 100 }, Event::Tap { id: 7, cell: 0 }]);
    assert_eq!((s.r.frame_in(150.0), s.r.frame_in(250.0)), (Some(50), Some(0))); // next Tick's
    // Closing says Close once; the program's exit then ends the window.
    (0..2).for_each(|_| s.cx(|r, cx| r.closing(cx)));
    assert_eq!(s.events(), [Event::Close]);
    s.k.message(&mut s.fs, 2, &wire::Msg::Exit { status: 0 }.encode());
    s.asked.clear();
    assert!([s.ev(AppEvent::Io), s.ev(AppEvent::Io)] == [false; 2] && s.asked == [R::CloseSelf]);
}

#[test]
fn a_quick_drag_across_a_busy_board_paints_every_unit_it_crossed() {
    // A canvas pad on a timer, ten units across: a press taps its unit, and the stroke goes on
    // while that tap is out, quicker than a frame's round trip; no later sample comes.
    let mut s = Sys::new(true);
    let canvas = |above: &str| {
        let label = Node::Text { id: 0, style: uiwire::Style::Title, text: above.into() };
        let pad = Node::Canvas { id: 9, w: 10, h: 10, draws: Vec::new() };
        if above.is_empty() { vec![pad] } else { vec![label, pad] }
    };
    s.show(canvas(""), vec![Request::Timer { ms: 100 }]);
    s.draw();
    s.ev(AppEvent::Tick { now_ms: 0.0 });
    let x = |s: &Sys, unit: f32| {
        let b = s.r.view.grids[0].rect;
        (b.x + b.w / 10.0 * (unit + 0.5), b.y + 1.0)
    };
    let stroke = |s: &mut Sys, units: &[f32]| {
        let (x0, y) = x(s, 0.0);
        s.ev(AppEvent::PointerDown { x: x0, y, id: Some(WidgetId(9)) });
        units.iter().for_each(|&u| assert!(!s.ev(AppEvent::Drag { x: x(s, u).0, y })));
    };
    stroke(&mut s, &[3.0, 6.0, 9.0]);
    assert_eq!(s.events(), [Event::Tap { id: 9, cell: 0 }]);
    // Answered with a label that moves the board down, the held end waits for that answer to
    // draw, then asks a frame and is tapped by it, where it was on the board, after the Tick
    // then due: each unit on the way, once, busy till all ten frames are in.
    assert!(s.show(canvas("Painted"), vec![]) && !s.r.play.held());
    s.draw();
    assert!(s.r.play.held() && s.r.frame_in(0.0) == Some(0));
    s.ev(AppEvent::Tick { now_ms: 100.0 });
    let taps = |cells: std::ops::Range<u32>| cells.map(|cell| Event::Tap { id: 9, cell });
    let ticked = [Event::Tick { ms: 100 }].into_iter().chain(taps(1..10)).collect::<Vec<_>>();
    assert!(s.events() == ticked && !s.r.play.held());
    let answer = |s: &mut Sys, n: usize| (0..n).all(|_| s.r.busy() && s.show(canvas("P"), vec![]));
    assert!(answer(&mut s, 10) && !s.r.busy());
    // A Tick that goes while a tap is out is answered after it: a drag then waits for both.
    stroke(&mut s, &[]);
    s.ev(AppEvent::Tick { now_ms: 200.0 });
    assert!(s.events() == [Event::Tap { id: 9, cell: 0 }, Event::Tick { ms: 100 }]);
    assert!(answer(&mut s, 1) && !s.r.busy());
    s.draw();
    s.ev(AppEvent::Drag { x: x(&s, 3.0).0, y: x(&s, 3.0).1 });
    assert!(s.events() == taps(1..4).collect::<Vec<_>>() && answer(&mut s, 4) && !s.r.busy());
    // Anything else sent after a stroke (Escape here) drops its held end: out of order.
    s.draw();
    stroke(&mut s, &[9.0]);
    s.ev(key(Key::Escape, ""));
    assert!(answer(&mut s, 1) && !s.r.busy());
    s.draw();
    assert!(!s.r.play.held() && s.r.frame_in(250.0) == Some(50));
    s.ev(AppEvent::Tick { now_ms: 250.0 });
    let esc = Event::Key { id: 0, key: uiwire::Key::Escape, mods: 0, ch: '\0' };
    assert_eq!(s.events(), [Event::Tap { id: 9, cell: 0 }, esc]);
}

/// What a program offers in a Code shows faint after the caret, and a press on it types it: the
/// program hears the Change, as it does a key's (a phone has no Tab).
#[test]
fn a_press_on_what_a_code_offers_types_it() {
    let mut s = Sys::new(true);
    let offered = |version: u32, text: &str, offer: &str| {
        let offer = uiwire::Offer { at: text.len() as u32, text: offer.into() };
        let (text, spans) = (text.to_string(), vec![]);
        Node::Code { id: 4, version, line_numbers: false, text, spans, offer }
    };
    s.show(vec![offered(1, "state sheep", " = 0;")], vec![]);
    assert!(s.ev(press(4)) && s.ev(key(Key::End, "")));
    // The offer's glyphs, in the faint ink; no line numbers are drawn here.
    let faint = THEMES[0].text_faint;
    let glyphs: Vec<[f32; 4]> = (s.draw().0.instances().iter())
        .filter(|i| i.kind == 4.0 && i.color == faint)
        .map(|i| i.rect)
        .collect();
    assert_eq!(glyphs.len(), 3, "`=`, `0` and `;`");
    let (x, y) = (glyphs[0][0] + 1.0, glyphs[0][1] + 1.0);
    assert!(s.ev(AppEvent::PointerDown { x, y, id: Some(WidgetId(4)) }));
    assert_eq!(s.events(), [change(4, 2, "state sheep = 0;")]);
    assert_eq!(s.r.texts.codes[0].1.ed.text(), "state sheep = 0;");
    // A press elsewhere in the Code only places the caret: nothing for the program.
    s.show(vec![offered(2, "state sheep = 0;", "")], vec![]);
    assert!(s.ev(AppEvent::PointerDown { x: x - 24.0, y, id: Some(WidgetId(4)) }));
    assert_eq!(s.events(), []);
}

#[test]
fn inputs_and_codes_keep_the_text_the_user_edits() {
    let mut s = Sys::new(true);
    s.show(vec![input(5, "a"), input(6, "z")], vec![]);
    assert!(s.ev(press(5)) && s.r.wants_text_input());
    assert!(s.ev(text("b\u{7}")) && !s.ev(text("\u{7}")));
    // One Change waits for a frame; the newest goes with it.
    s.ev(text("c"));
    assert_eq!(s.events(), [change(5, 1, "ab")]);
    s.show(vec![input(5, "a"), input(6, "z")], vec![]);
    assert_eq!(s.events(), [change(5, 2, "abc")]);
    // Enter submits after the waiting Change; Backspace edits.
    assert!(s.ev(key(Key::Backspace, "")) && !s.ev(key(Key::Enter, "")));
    assert_eq!(s.events(), [change(5, 3, "ab"), Event::Submit { id: 5 }]);
    // The focused input keeps its text; the others take the frame's.
    s.show(vec![input(5, "old"), input(6, "new")], vec![]);
    let texts = |s: &Sys| s.r.texts.inputs.iter().map(|i| i.1.clone()).collect::<Vec<_>>();
    assert_eq!(texts(&s), ["ab", "new"]);
    // Escape is a key and leaves the input, which then follows the frames.
    assert!(s.ev(key(Key::Escape, "")) && !s.r.wants_text_input());
    assert_eq!(s.events(), [Event::Key { id: 5, key: uiwire::Key::Escape, mods: 0, ch: '\0' }]);
    s.show(vec![input(5, "x")], vec![]);
    assert_eq!(texts(&s), ["x"]);
    // An input that leaves the frame takes the focus with it.
    assert!(s.ev(press(5)) && s.show(vec![], vec![]));
    assert!(!s.r.wants_text_input() && !s.ev(text("q")));
    // A Code: Enter echoed as text and Tab as text are one edit each.
    let kw = Span { start: 0, len: 5, class: Class::Keyword };
    s.show(vec![code(1, "state x", vec![kw])], vec![]);
    let got = |s: &Sys| (s.r.texts.codes[0].1.ed.text(), s.r.texts.codes[0].1.version);
    let gold = THEMES[0].ansi[3];
    let nums =
        |s: &mut Sys| s.draw().0.instances().iter().any(|i| i.kind == 4.0 && i.color == gold);
    let typed = [press(4), key(Key::End, ""), key(Key::Enter, ""), text("\n"), key(Key::Tab, "")];
    typed.into_iter().chain([text("\t"), text("y")]).for_each(|ev| _ = s.ev(ev));
    assert_eq!(got(&s).0, "state x\n  y");
    assert_eq!(s.events(), [change(4, 2, "state x\n")]);
    // A stale frame keeps the host's text and its spans go unused; the same version takes spans
    // (the `y`, byte 10, as a number); a newer one replaces the text.
    let num = |start| Span { start, len: 1, class: Class::Number };
    s.show(vec![code(2, "state x\n", vec![num(6)])], vec![]);
    assert_eq!(s.events(), [change(4, 4, "state x\n  y")]);
    assert_eq!(got(&s), ("state x\n  y".into(), 4));
    assert!(!nums(&mut s));
    s.show(vec![code(4, "state x\n  y", vec![kw, num(10)])], vec![]);
    assert!(nums(&mut s));
    s.show(vec![code(9, "new", vec![])], vec![]);
    assert_eq!(got(&s), ("new".into(), 9));
    // Ctrl+Enter is a key for the program, not a newline.
    s.ev(key(Key::Enter, "c"));
    let run = Event::Key { id: 4, key: uiwire::Key::Enter, mods: mods::CTRL, ch: '\0' };
    assert_eq!((s.events(), got(&s).0), (vec![run], "new".into()));
    // An Area: Enter is a new line (no echo), Ctrl+Enter a key; Close goes after the last edit.
    let area = |v: &str| Node::Area { id: 8, value: v.into(), placeholder: "".into() };
    s.show(vec![area("hi")], vec![]);
    assert!(s.ev(press(8)) && s.ev(key(Key::Enter, "")) && !s.ev(text("\n")) && s.ev(text("x")));
    assert_eq!(s.events(), [change(8, 1, "hi\n")]);
    s.ev(key(Key::Enter, "c"));
    let send = Event::Key { id: 8, key: uiwire::Key::Enter, mods: mods::CTRL, ch: '\0' };
    assert!(s.ev(text("y")) && s.cx(|r, cx| (r.closing(cx), true).1));
    assert_eq!(s.events(), [change(8, 2, "hi\nx"), send, change(8, 3, "hi\nxy"), Event::Close]);
}

#[test]
fn asks_wait_for_the_start_and_frames_move_the_keyboard() {
    // A prompt asked before the first size goes after it and the AI settings.
    let mut s = Sys::new(false);
    let ask = |t: &str| Event::Ask { text: t.into() };
    assert!(!s.ev(AppEvent::Ask("a timer".into())));
    s.ev(AppEvent::Resized { w: 600.0, h: 400.0 });
    let config = Event::Config { model: ai::DEFAULT_MODEL.into() };
    assert_eq!(s.events(), [Event::Resize { w: 600, h: 400 }, config, ask("a timer")]);
    // A frame puts the keyboard in its Input or Code; an id it lacks moves nothing.
    s.show(vec![input(5, ""), code(1, "a", vec![])], vec![Request::Focus { id: 4 }]);
    assert_eq!(s.r.texts.focus, 4);
    s.show(vec![input(5, "")], vec![Request::Focus { id: 5 }, Request::Focus { id: 9 }]);
    assert!(s.r.wants_text_input() && s.r.texts.focus == 5);
    // Once it runs, a prompt goes at once, after the Change that waits.
    ["x", "y"].into_iter().for_each(|t| _ = s.ev(text(t)));
    assert!(!s.ev(AppEvent::Ask("more".into())));
    assert_eq!(s.events(), [change(5, 1, "x"), change(5, 2, "xy"), ask("more")]);
}

#[test]
fn typing_before_the_first_frame_goes_into_the_field_it_focuses() {
    // As the page sends it: each character a key, then its text (an Enter's too, an echo).
    let typed = |s: &str| {
        let keys = s.chars().map(|c| [key(Key::Char(c), ""), text(&c.to_string())]);
        keys.collect::<Vec<_>>().concat()
    };
    let enter = [key(Key::Enter, ""), text("\n")];
    // Held while the program starts, chords too; its first frame's Input takes them as typed,
    // Enter its Submit; the next frame, nothing.
    let mut s = Sys::new(true);
    let ctrl_enter = key(Key::Enter, "c");
    let held = [typed("sn"), vec![key(Key::Backspace, "")], typed("nake"), vec![ctrl_enter]];
    let mut held = [&held.concat()[..], &enter].concat().into_iter();
    assert!(held.all(|ev| !s.ev(ev)) && s.r.wants_text_input() && s.events().is_empty());
    assert!(s.show(vec![input(5, "")], vec![Request::Focus { id: 5 }]));
    let run = Event::Key { id: 5, key: uiwire::Key::Enter, mods: mods::CTRL, ch: '\0' };
    let submit = Event::Submit { id: 5 };
    assert_eq!(s.events(), [change(5, 1, "s"), change(5, 7, "snake"), run, submit]);
    s.show(vec![input(5, "")], vec![Request::Focus { id: 5 }]);
    assert!(s.events().is_empty() && s.r.texts.inputs[0].1 == "snake");
    // Into an Area, Enter is a new line.
    let mut s = Sys::new(true);
    let area = || vec![Node::Area { id: 8, value: "".into(), placeholder: "".into() }];
    [typed("hi"), enter.to_vec(), typed("x")].concat().into_iter().for_each(|ev| _ = s.ev(ev));
    s.show(area(), vec![Request::Focus { id: 8 }]);
    s.show(area(), vec![]);
    assert_eq!(s.events(), [change(8, 1, "h"), change(8, 4, "hi\nx")]);
    // Later frames give nothing again: one between an Enter and its echo leaves one new line.
    let [down, echo] = enter.clone();
    assert!(s.ev(down) && s.show(area(), vec![]) && !s.ev(echo));
    assert_eq!(s.r.texts.areas[0].1.text, "hi\nx\n");
    // A first frame that focuses no field: Enter and the keys it asked for go as keys, text
    // nowhere, and the window takes typing no more.
    let mut s = Sys::new(true);
    [text("lost"), key(Key::Left, ""), key(Key::Enter, "")].into_iter().for_each(|ev| _ = s.ev(ev));
    let keys = vec![Request::Keys { on: true }];
    assert!(s.show(vec![input(5, "")], keys) && !s.r.wants_text_input());
    let k = |key| Event::Key { id: 0, key, mods: 0, ch: '\0' };
    assert_eq!(s.events(), [k(uiwire::Key::Left), k(uiwire::Key::Enter)]);
    s.show(vec![input(5, "")], vec![Request::Focus { id: 5 }]);
    assert!(s.events().is_empty() && s.r.texts.inputs[0].1.is_empty());
    // At most HELD bytes, and nothing after them: no Enter sends half a paste.
    let mut s = Sys::new(true);
    let full = "a".repeat(HELD);
    [text(&full), text("b"), key(Key::Enter, "")].into_iter().for_each(|ev| _ = s.ev(ev));
    s.show(vec![input(5, "")], vec![Request::Focus { id: 5 }]);
    assert_eq!(s.events(), [change(5, 1, &full)]);
    // The Terminal's console hears its keys from the start: none are held.
    let mut s = Sys::new(false);
    let term = Remote::new(TERMINAL, vec!["terminal".into()], &Ai::default());
    s.r = Remote { own: Some("bin/terminal.wasm"), tty: Some(Default::default()), ..term };
    s.ev(AppEvent::Resized { w: 1.0, h: 1.0 });
    let enter = Event::Key { id: 0, key: uiwire::Key::Enter, mods: 0, ch: '\0' };
    assert!(!s.ev(key(Key::Enter, "")) && s.events().ends_with(&[enter]));
}

#[test]
fn ai_requests_stream_back_to_the_program_that_asked() {
    let mut s = Sys::new(true);
    let end = |id, status, error: &str| Event::AiEnd { id, status, error: error.into() };
    // A frame's requests, then a pump: what the page is asked, what the program reads.
    let ask = |s: &mut Sys, requests: Vec<Request>| {
        s.show(vec![], requests);
        let mut ctl = Ctl::default();
        s.r.ai.pump(&mut ctl, &mut s.k);
        (ctl.effects().to_vec(), s.events())
    };
    let ai = |id| Request::Ai { id, body: "{}".into() };
    let config = |m: &str| Event::Config { model: m.into() };
    // A model saved goes to storage and to the program; one not on offer is the default.
    let mut ctl = Ctl::default();
    s.r.ai.set_model(&mut ctl, "zai/glm-5.3-flash");
    let stored = Fx::Store { key: ai::MODEL.into(), value: "zai/glm-5.3-flash".into() };
    assert_eq!(ctl.effects(), [stored]);
    let told = (vec![], vec![config("zai/glm-5.3-flash")]);
    assert_eq!((ask(&mut s, vec![]), s.r.ai.status().model), (told, ai::MODELS[1].into()));
    s.r.ai.set_model(&mut Ctl::default(), "openai/gpt-x");
    assert_eq!(ask(&mut s, vec![]).1, [config(ai::DEFAULT_MODEL)]);
    // Two at a time, to the one endpoint with no key, the chosen model first (a body's own, after
    // it, wins); the body back in pieces, then the end.
    let headers = vec![("Content-Type", "application/json".to_string())];
    let sent = |id, body: &str| Fx::Stream {
        id,
        url: ai::URL.into(),
        headers: headers.clone(),
        body: body.into(),
    };
    let stream = |id| sent(id, &[r#"{"model":""#, ai::DEFAULT_MODEL, r#""}"#].concat());
    let busy = (vec![stream(1), stream(2)], vec![end(3, 0, "busy")]);
    assert_eq!(ask(&mut s, vec![ai(1), ai(2), ai(3)]), busy);
    let mut own = Sys::new(true);
    let body = r#"{"model":"m","messages":[]}"#;
    let chosen = [r#"{"model":""#, ai::DEFAULT_MODEL, r#"","model":"m","messages":[]}"#].concat();
    assert_eq!(ask(&mut own, vec![Request::Ai { id: 1, body: body.into() }]).0, [sent(1, &chosen)]);
    let big = [vec![b'x'; CHUNK - 1], "\u{e9}".into()].concat();
    let ended = platform::Event::StreamEnd { id: 1, status: 429, error: "".into() };
    let chunk = platform::Event::Chunk { id: 1, data: big.clone() };
    [chunk, ended.clone(), ended].into_iter().for_each(|ev| s.r.ai.heard(&mut s.k, ev));
    let data = |data: &[u8]| Event::AiData { id: 1, data: data.to_vec() };
    assert_eq!(ask(&mut s, vec![]).1, [data(&big[..CHUNK]), data(&big[CHUNK..]), end(1, 429, "")]);
    // Watch, End and Reset from any window but the OS's own are dropped: never a Close to the hub.
    let no = vec![Request::Watch { on: true }, Request::End { pid: 2 }, Request::Reset];
    assert!(ask(&mut s, no).0.is_empty() && s.r.ai.0.borrow().watch.is_none());
    assert!(s.asked.is_empty());
    // A cancel aborts the stream and ends the request at once.
    let cancel = vec![Request::AiCancel { id: 4 }, Request::AiCancel { id: 2 }];
    assert_eq!(ask(&mut s, cancel), (vec![Fx::Abort(2)], vec![end(2, 0, "cancelled")]));
    // Closing aborts the rest, unanswered.
    assert_eq!(ask(&mut s, vec![ai(5)]), (vec![stream(3)], vec![]));
    s.cx(|r, cx| r.closing(cx));
    assert_eq!(ask(&mut s, vec![]), (vec![Fx::Abort(3)], vec![Event::Close]));
    // Counted: 3 asked (not the busy one), 1 failed, 2 with no receipt (cancelled, closed); then
    // a receipt a chunk boundary split, after more than the tail keeps.
    assert_eq!(s.r.ai.0.borrow().counts, [3, 1, 2, 0, 0, 0]);
    let b = [vec![b'x'; 99], b"\n: receipt in=1200 out=30 microusd=1812\n\n".to_vec()].concat();
    let mut s = Sys::new(true);
    ask(&mut s, vec![ai(1)]);
    let chunk = |d: &[u8]| platform::Event::Chunk { id: 1, data: d.to_vec() };
    let done = platform::Event::StreamEnd { id: 1, status: 200, error: "".into() };
    [chunk(&b[..120]), chunk(&b[120..]), done].into_iter().for_each(|e| s.r.ai.heard(&mut s.k, e));
    assert_eq!(s.r.ai.0.borrow().counts, [1, 0, 0, 1200, 30, 1812]);
    // A process that ended (Ctrl+C) stops its request at the next pump, before a byte came.
    assert_eq!(ask(&mut s, vec![ai(2)]).0, [stream(2)]);
    s.k.kill(2, wire::INTERRUPTED);
    assert_eq!(ask(&mut s, vec![]), (vec![Fx::Abort(2)], vec![]));
    // One it asked in the flush it ended in is never sent.
    let mut ctl = Ctl::default();
    s.r.ai.ask(2, ai(3));
    s.r.ai.pump(&mut ctl, &mut s.k);
    assert!(ctl.effects().is_empty() && s.r.ai.0.borrow().counts[0] == 2);
}

/// What `pid` reads now, an event a read.
fn events_of(s: &mut Sys, pid: u32) -> Vec<Event> {
    let (mut out, mut n) = (Vec::new(), usize::MAX);
    while out.len() != n {
        n = out.len();
        s.k.message(&mut s.fs, pid, &[wire::EVENTS, 0, 0, 1, 0]);
        out.extend(s.k.take_effects().into_iter().filter_map(|e| match e {
            K::Reply { pid: p, errno: 0, data } if p == pid => {
                Some(Event::decode(&data).expect("event"))
            }
            _ => None,
        }));
    }
    out
}

#[test]
fn a_frame_holds_a_program_drawn_in_its_rect_that_hears_its_own_ids() {
    let mut s = Sys::new(true);
    s.fs.write("/bin/clock", b"#!wasm bin/clock.wasm\n").unwrap();
    let (program, args) = ("clock".to_string(), "tz=60".to_string());
    let embed = Node::Embed { id: 7, w: 200, h: 200, program, args };
    assert!(s.show(vec![embed.clone()], Vec::new()));
    assert!(!s.k.runs(3), "it starts at its first size");
    // Drawn: its rect is noted, and its size is due at once; the tick tells it, which starts it.
    s.draw();
    assert_eq!(s.r.frame_in(0.0), Some(0));
    s.ev(AppEvent::Tick { now_ms: 1.0 });
    let procs = s.k.procs();
    assert!(procs.iter().any(|p| p.0 == 3 && p.1 == "clock" && p.2), "{procs:?}");
    let told = events_of(&mut s, 3);
    let Some(Event::Resize { w, h }) = told.first() else { panic!("{told:?}") };
    assert!(*w == *h && *w > 100, "a square, the height it was given: {w} x {h}");
    // Its frame: drawn in its rect, its ids shifted apart from the holder's; its Close and Size
    // are not the window's.
    let button = Node::Button { id: 5, variant: Variant::Primary, label: "Tick".into() };
    let kid = Frame {
        seq: 0,
        title: "c".into(),
        requests: vec![Request::Close, Request::Size { w: 9, h: 9 }],
        nodes: vec![button],
    };
    assert!(s.cx(|r, cx| r.frame(3, &kid.encode(), cx)));
    assert!(!s.asked.iter().any(|r| matches!(r, R::CloseSelf | R::Size(..))), "{:?}", s.asked);
    let (_, hits) = s.draw();
    let hit =
        hits.iter().find(|h| h.id.0 & 0xff_ffff == 5 && h.id.0 >> 24 != 0).expect("its button");
    let (id, r) = (hit.id, hit.rect);
    // A press and a click on it reach it as its own id 5; the holder's program hears neither.
    s.ev(AppEvent::PointerDown { x: r.x + 2.0, y: r.y + 2.0, id: Some(id) });
    s.ev(AppEvent::Click(id));
    assert!(events_of(&mut s, 3).contains(&Event::Click { id: 5 }));
    assert!(!s.events().iter().any(|e| matches!(e, Event::Click { .. })));
    // The same frame again keeps it; a frame without it ends it.
    assert!(s.show(vec![embed], Vec::new()) && s.k.runs(3));
    s.show(Vec::new(), Vec::new());
    assert!(!s.k.runs(3) && !s.k.procs().iter().any(|p| p.0 == 3));
}

#[test]
fn a_held_programs_end_leaves_a_note_and_the_window() {
    let mut s = Sys::new(true);
    s.fs.write("/bin/clock", b"#!wasm bin/clock.wasm\n").unwrap();
    let embed = Node::Embed { id: 7, w: 200, h: 200, program: "clock".into(), args: String::new() };
    s.show(vec![embed], Vec::new());
    s.draw();
    s.ev(AppEvent::Tick { now_ms: 1.0 });
    assert!(s.k.runs(3));
    s.k.kill(3, 0);
    s.ev(AppEvent::Io);
    assert!(!s.asked.iter().any(|r| matches!(r, R::CloseSelf)), "{:?}", s.asked);
    assert!(s.k.runs(2), "the holder's program runs on");
}

/// A window's program reaches no more of the files than its work needs: all of them only for
/// Files and the Editor, a person's own and the apps for those that make or read them, none
/// for the rest (the Terminal's shell is started with its own, by its console).
#[test]
fn a_windows_program_reaches_no_more_files_than_its_work_needs() {
    use super::reach;
    assert_eq!((reach("files"), reach("editor")), (vec!["/".to_string()], vec!["/".to_string()]));
    for name in ["studio", "assistant", "loom"] {
        assert_eq!(reach(name), ["/apps", Vfs::HOME, "/tmp"], "{name}");
    }
    let none = ["about", "feedback", "welcome", "activity", "links", "settings", "terminal"];
    for name in none.into_iter().chain(["fractal", "circles", "clock", "monitor", ""]) {
        assert!(reach(name).is_empty(), "{name}");
    }
}

#[test]
fn text_is_selected_copied_cut_and_undone_by_chords_the_program_never_hears() {
    let mut s = Sys::new(true);
    let area = || Node::Area { id: 8, value: "one two".into(), placeholder: "".into() };
    let nodes = || vec![input(5, "name"), area(), code(1, "let a;\nb", vec![])];
    s.show(nodes(), vec![]);
    let chord = |s: &mut Sys, ch: char, mods: &str| s.ev(key(Key::Char(ch), mods));
    let asked = |s: &mut Sys| mem::take(&mut s.asked);
    let copy = |text: &str| vec![R::Copy(text.into())];
    // No field has the keyboard: a copy copies what the window shows; the other chords are the
    // program's, as any chord is.
    assert!(!chord(&mut s, 'c', "c") && asked(&mut s) == [R::CopyShown] && s.events().is_empty());
    assert!(!chord(&mut s, 'z', "c") && asked(&mut s).is_empty());
    let ctrl_z = Event::Key { id: 0, key: uiwire::Key::Char, mods: mods::CTRL, ch: 'z' };
    assert_eq!(s.events(), [ctrl_z]);
    // A one-line Input copies its whole value, and a cut takes it (an edit: its Change); with
    // none left, a copy copies what the window shows.
    s.ev(press(5));
    assert!(chord(&mut s, 'c', "m") && asked(&mut s) == copy("name") && s.events().is_empty());
    assert!(chord(&mut s, 'x', "c") && asked(&mut s) == copy("name"));
    assert_eq!(s.events(), [change(5, 1, "")]);
    assert!(chord(&mut s, 'c', "c") && asked(&mut s) == [R::CopyShown]);
    assert!(chord(&mut s, 'z', "c") && s.r.texts.inputs[0].1.is_empty(), "an Input has no undo");
    // An Area: Shift with a move selects, Ctrl+C copies that and Ctrl+X cuts it.
    s.show(nodes(), vec![]);
    s.ev(press(8));
    s.draw();
    let keys = [key(Key::End, ""), key(Key::Left, "s"), key(Key::Left, "s"), key(Key::Left, "s")];
    keys.into_iter().for_each(|k| _ = s.ev(k));
    assert!(chord(&mut s, 'c', "c") && asked(&mut s) == copy("two") && s.events().is_empty());
    assert!(chord(&mut s, 'x', "m") && asked(&mut s) == copy("two"));
    assert_eq!(s.events(), [change(8, 1, "one ")]);
    // Undo and redo are edits as any other: each a version on, so the program's copy follows.
    let mut heard = Vec::new();
    for (ch, mods) in [('z', "c"), ('y', "c"), ('z', "m"), ('z', "ms"), ('z', "c"), ('z', "cs")] {
        s.show(nodes(), vec![]);
        assert!(chord(&mut s, ch, mods), "{ch} {mods}");
        heard.extend(s.events());
    }
    let texts = ["one two", "one ", "one two", "one ", "one two", "one "];
    let want: Vec<_> = (2..).zip(texts).map(|(v, t)| change(8, v, t)).collect();
    assert_eq!(heard, want);
    // Nothing left to do again: no edit, no Change. Ctrl+A selects all of it, and what is
    // typed then takes its place.
    s.show(nodes(), vec![]);
    assert!(chord(&mut s, 'y', "c") && chord(&mut s, 'a', "c") && s.events().is_empty());
    assert!(s.ev(text("X")) && s.events() == [change(8, 8, "X")] && asked(&mut s).is_empty());
    // A Code: a drag selects from the press, to the char under it; Ctrl+Shift+C copies too.
    s.show(nodes(), vec![]);
    let well = s.draw().1.iter().find(|h| h.id == WidgetId(4)).expect("the Code").rect;
    let (x, y) = (well.x + 4.0 * 8.0, well.y + 6.0 + 8.0);
    s.ev(AppEvent::PointerDown { x, y, id: Some(WidgetId(4)) });
    assert!(s.ev(AppEvent::Drag { x: x + 24.0, y }) && !s.ev(AppEvent::Drag { x: x + 25.0, y }));
    assert!(chord(&mut s, 'c', "cs") && asked(&mut s) == copy("let"));
    // All of it, as it is (its line break too); cut, and the cut undone.
    assert!(
        chord(&mut s, 'a', "c") && chord(&mut s, 'c', "c") && asked(&mut s) == copy("let a;\nb")
    );
    assert!(chord(&mut s, 'x', "c") && asked(&mut s) == copy("let a;\nb"));
    assert_eq!(s.events(), [change(4, 2, "")]);
    s.show(vec![input(5, ""), area(), code(2, "", vec![])], vec![]);
    assert!(chord(&mut s, 'z', "c") && s.events() == [change(4, 3, "let a;\nb")]);
    // Typed as the page sends it (each character a key, then its text), a word is one step.
    s.show(vec![input(5, ""), area(), code(3, "let a;\nb", vec![])], vec![]);
    s.ev(key(Key::End, ""));
    for c in ['x', 'y', 'z'] {
        assert!(!s.ev(key(Key::Char(c), "")) && s.ev(text(&c.to_string())));
        s.show(vec![input(5, ""), area(), code(3, "let a;\nb", vec![])], vec![]);
    }
    assert_eq!(s.events().last(), Some(&change(4, 6, "let a;\nbxyz")));
    assert!(chord(&mut s, 'z', "c") && s.events() == [change(4, 7, "let a;\nb")]);
    // With nothing selected there a copy copies what the window shows; Ctrl+S and the other
    // chords are still the program's.
    s.ev(key(Key::Left, ""));
    assert!(chord(&mut s, 'c', "c") && asked(&mut s) == [R::CopyShown]);
    chord(&mut s, 's', "c");
    let ctrl_s = Event::Key { id: 4, key: uiwire::Key::Char, mods: mods::CTRL, ch: 's' };
    assert!(s.events() == [ctrl_s] && asked(&mut s).is_empty());
    // A window that failed says why, and that is copied too.
    let mut s = Sys::new(true);
    s.k.message(&mut s.fs, 2, &wire::Msg::Exit { status: 101 }.encode());
    s.ev(AppEvent::Io);
    s.asked.clear();
    assert!(!s.ev(key(Key::Char('c'), "c")) && s.asked == [R::CopyShown]);
}

#[test]
fn a_terminals_cells_are_selected_by_a_drag_and_ctrl_c_interrupts_only_with_none() {
    let mut s = Sys::new(false);
    let term = Remote::new(TERMINAL, vec!["terminal".into()], &Ai::default());
    s.r = Remote { own: Some("bin/terminal.wasm"), tty: Some(Default::default()), ..term };
    s.ev(AppEvent::Resized { w: 600.0, h: 400.0 });
    s.events();
    // A screen of two rows of six cells.
    let screen = |rows: [&str; 2]| {
        let cell = |c: char| [&(c as u32 | 1 << 24).to_le_bytes()[..], &[0; 9]].concat();
        let cells = rows.concat().chars().flat_map(cell).collect();
        vec![Node::Screen { id: 1, cols: 6, rows: 2, cursor: None, cells }]
    };
    s.show(screen(["ls -la", "ok    "]), vec![]);
    let chord = |s: &mut Sys, mods: &str| s.ev(key(Key::Char('c'), mods));
    let asked = |s: &mut Sys| mem::take(&mut s.asked);
    let copy = |text: &str| vec![R::Copy(text.into())];
    let ctrl_c = Event::Key { id: 0, key: uiwire::Key::Char, mods: mods::CTRL, ch: 'c' };
    // With nothing selected Ctrl+C is the shell's: its interrupt.
    assert!(!chord(&mut s, "c") && s.events() == [ctrl_c.clone()] && asked(&mut s).is_empty());
    // A press and a drag select the cells between them, in reading order: the program hears
    // none of it, and they are drawn selected.
    let drag = |s: &mut Sys, from: (f32, f32), to: (f32, f32)| {
        let at = |(col, row): (f32, f32)| (14.0 + 8.0 * col, 14.0 + 17.0 * row + 8.0);
        let ((x, y), id) = (at(from), Some(WidgetId(1)));
        s.ev(AppEvent::PointerDown { x, y, id });
        let (x, y) = at(to);
        [s.ev(AppEvent::Drag { x, y }), s.ev(AppEvent::Drag { x, y })]
    };
    assert_eq!(drag(&mut s, (3.1, 0.0), (1.9, 1.0)), [true, false]);
    assert!(s.r.texts.picked == Some([(0, 3), (1, 2)]) && s.events().is_empty());
    let picked = |s: &mut Sys| {
        s.draw().0.instances().iter().filter(|i| i.color == THEMES[0].selection).count()
    };
    assert_eq!(picked(&mut s), 2, "a band a row");
    // Ctrl+C then copies them, ends the selection and is no interrupt; the next one is.
    assert!(chord(&mut s, "c") && asked(&mut s) == copy("-la\nok") && s.events().is_empty());
    assert!(s.r.texts.picked.is_none() && picked(&mut s) == 0);
    assert!(!chord(&mut s, "c") && s.events() == [ctrl_c] && asked(&mut s).is_empty());
    // Ctrl+Shift+C and Cmd+C copy what is selected and leave it so; neither is the shell's.
    drag(&mut s, (1.9, 1.0), (3.1, 0.0));
    for mods in ["cs", "m"] {
        assert!(!chord(&mut s, mods) && asked(&mut s) == copy("-la\nok"), "{mods}");
    }
    assert!(s.r.texts.picked.is_some() && s.events().is_empty());
    // A frame that leaves the text under it keeps the selection; one that changes it ends it.
    s.show(screen(["ls -la", "ok  $ "]), vec![]);
    assert!(s.r.texts.picked.is_some());
    s.show(screen(["ls -la", "no    "]), vec![]);
    assert!(s.r.texts.picked.is_none());
    // So does a key that goes to the shell, or text; the wheel, the Terminal's own, does not.
    let enter = Event::Key { id: 0, key: uiwire::Key::Enter, mods: 0, ch: '\0' };
    drag(&mut s, (0.0, 0.0), (2.0, 0.0));
    s.ev(AppEvent::Wheel { x: 0.0, y: 0.0, dy: 34.0 });
    assert!(s.r.texts.picked.is_some() && s.events() == [Event::Wheel { dy: 34 }]);
    assert!(s.ev(key(Key::Enter, "")) && s.r.texts.picked.is_none() && s.events() == [enter]);
    drag(&mut s, (0.0, 0.0), (2.0, 0.0));
    assert!(s.ev(text("x")) && s.r.texts.picked.is_none());
    assert_eq!(s.events(), [Event::Text { text: "x".into() }]);
    // A press alone selects nothing, and ends what was selected.
    drag(&mut s, (0.0, 0.0), (2.0, 0.0));
    assert!(s.ev(press(1)) && picked(&mut s) == 0);
    // With nothing selected, Ctrl+Shift+C and Cmd+C copy all the screen shows, less the blank
    // rows under it.
    s.show(screen(["ls -la", "      "]), vec![]);
    for mods in ["cs", "m"] {
        assert!(!chord(&mut s, mods) && asked(&mut s) == copy("ls -la") && s.events().is_empty());
    }
}
