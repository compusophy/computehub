use super::*;
use crate::edit::{CODE, DRAFT, MAKE, NEW, PROMPT, SEND, STOP, TOGGLE, spans};
use crate::run::{EDIT, TOO_BIG};
use coder::ai::{CORPUS, DEFAULT_MODEL, HOME, MAX_BODY};
use coder::json::{Json, quote};
use coder::receipt::MAKES;
use std::collections::BTreeMap;
use uiwire::{Class, Key, Request, Variant, mods};

/// A disk in memory. Writes under `/ro/` fail, and so do reads under `/bad/`.
type Mem = BTreeMap<String, String>;

impl Disk for Mem {
    fn read(&mut self, path: &str) -> io::Result<String> {
        if path.starts_with("/bad/") {
            return Err(io::Error::other("device busy"));
        }
        self.get(path).cloned().ok_or_else(|| io::Error::new(ErrorKind::NotFound, "no such file"))
    }
    fn write(&mut self, path: &str, text: &str) -> io::Result<()> {
        if path.starts_with("/ro/") {
            return Err(io::Error::new(ErrorKind::PermissionDenied, "read-only"));
        }
        self.insert(path.into(), text.into());
        Ok(())
    }
    fn append(&mut self, path: &str, text: &str) -> io::Result<()> {
        self.entry(path.into()).or_default().push_str(text);
        Ok(())
    }
    fn exists(&mut self, path: &str) -> bool {
        self.contains_key(path)
    }
    fn list(&mut self, dir: &str) -> Vec<String> {
        let inside = |p: &&String| {
            p.strip_prefix(dir).and_then(|r| r.strip_prefix('/')).is_some_and(|r| !r.contains('/'))
        };
        self.keys().filter(inside).cloned().collect()
    }
}

const COUNTER: &str = include_str!("../samples/counter.app");
const GREETER: &str = "state name = \"\";\nstate waves = 0;\nlabel \"What is your name?\";\n\
    input name;\nif name != \"\" {\n  label \"Hello, \" + name + \"!\";\n  button \"Wave\" { waves = \
    waves + 1; }\n  label \"Waves: \" + waves;\n}\n";

fn with(files: &[(&str, &str)]) -> Mem {
    files.iter().map(|(p, s)| (p.to_string(), s.to_string())).collect()
}

/// The draw device: every write is one frame.
struct Sink<'a>(&'a mut Vec<Vec<u8>>);

impl Write for Sink<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The events device: one event per read, then the end.
fn feed(events: Vec<Vec<u8>>) -> impl Read {
    let none: Box<dyn Read> = Box::new(io::empty());
    events.into_iter().fold(none, |feed, ev| Box::new(feed.chain(io::Cursor::new(ev))))
}

/// A window: a view from program arguments, and its disk.
struct Win {
    view: Box<dyn View>,
    disk: Mem,
}

impl Win {
    fn new(args: &[&str], disk: Mem) -> Win {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        Win { view: view(&args).expect("a view"), disk }
    }
    /// Serves `events` over in-memory pipes, one per read; the frames sent.
    fn raw(&mut self, events: Vec<Vec<u8>>) -> Vec<Frame> {
        let mut sent = Vec::new();
        let mut ui = Client::new(feed(events), Sink(&mut sent));
        serve(&mut ui, self.view.as_mut(), &mut self.disk).unwrap();
        sent.iter().map(|f| Frame::decode(f).expect("a frame that decodes")).collect()
    }
    fn frames(&mut self, evs: &[Event]) -> Vec<Frame> {
        self.raw(evs.iter().map(Event::encode).collect())
    }
    /// The last frame `evs` brought, if any.
    fn send(&mut self, evs: &[Event]) -> Option<Frame> {
        self.frames(evs).pop()
    }
    fn last(&mut self, evs: &[Event]) -> Frame {
        self.send(evs).expect("a frame")
    }
    /// Types `prompt` into Studio's prompt (named in `f`) and makes it: the frame and request.
    fn make(&mut self, f: &Frame, prompt: &str) -> (Frame, u32, Json) {
        let id = input(f).0;
        let f = self
            .last(&[Event::Change { id, version: 1, text: prompt.into() }, Event::Submit { id }]);
        let (rid, body) = ai(&f);
        (f, rid, body)
    }
    /// Answers request `id` with `reply` in deltas of 5 bytes, then the end; the frames.
    fn answer(&mut self, id: u32, reply: &str) -> Vec<Frame> {
        let mut evs: Vec<_> = reply.as_bytes().chunks(5).map(|c| content(id, c)).collect();
        evs.push(Event::AiData { id, data: b"data: [DONE]\n\n".to_vec() });
        evs.push(Event::AiEnd { id, status: 200, error: String::new() });
        self.frames(&evs)
    }
}

const WIDE: Event = Event::Resize { w: 860, h: 520 };
const NARROW: Event = Event::Resize { w: 411, h: 794 };

fn click(id: u32) -> Event {
    Event::Click { id }
}
fn change(id: u32, version: u32, text: &str) -> Event {
    Event::Change { id, version, text: text.into() }
}
/// An SSE event with a content delta of `bytes` (whole chars here).
fn content(id: u32, bytes: &[u8]) -> Event {
    let text = quote(std::str::from_utf8(bytes).unwrap());
    let data = format!("data: {{\"choices\":[{{\"delta\":{{\"content\":{text}}}}}]}}\n\n");
    Event::AiData { id, data: data.into_bytes() }
}
fn think(id: u32, text: &str) -> Event {
    let data =
        format!("data: {{\"choices\":[{{\"delta\":{{\"reasoning\":{}}}}}]}}\n\n", quote(text));
    Event::AiData { id, data: data.into_bytes() }
}
fn app(src: &str) -> String {
    format!("Here it is.\n```app\n{src}```\n")
}

/// Every node, depth first.
fn all(nodes: &[Node]) -> Vec<&Node> {
    nodes.iter().flat_map(|n| std::iter::once(n).chain(all(n.children()))).collect()
}
/// Every Text's text and Button's label, depth first.
fn words(f: &Frame) -> Vec<&str> {
    fn word(n: &Node) -> Option<&str> {
        match n {
            Node::Text { text, .. } | Node::Button { label: text, .. } => Some(text),
            _ => None,
        }
    }
    all(&f.nodes).into_iter().filter_map(word).collect()
}
fn has(f: &Frame, s: &str) -> bool {
    words(f).iter().any(|w| w.contains(s))
}
/// Studio's prompt: its id, value and placeholder.
fn input(f: &Frame) -> (u32, &str, &str) {
    let found = all(&f.nodes).into_iter().find_map(|n| match n {
        Node::Input { id, value, placeholder } if (PROMPT..CODE).contains(id) => {
            Some((*id, value.as_str(), placeholder.as_str()))
        }
        _ => None,
    });
    found.expect("a prompt")
}
/// Studio's Code: id, version, text and spans.
fn code(f: &Frame) -> (u32, u32, &str, &[uiwire::Span]) {
    let found = all(&f.nodes).into_iter().find_map(|n| match n {
        Node::Code { id, version, text, spans, .. } => {
            Some((*id, *version, text.as_str(), &spans[..]))
        }
        _ => None,
    });
    found.expect("a code editor")
}
/// The Ai request a frame makes, which the free AI takes.
fn ai(f: &Frame) -> (u32, Json) {
    let ai = |r: &Request| match r {
        Request::Ai { id, body } if body.len() <= MAX_BODY => {
            Some((*id, Json::parse(body).expect("a JSON body")))
        }
        Request::Ai { body, .. } => panic!("a body of {} bytes", body.len()),
        _ => None,
    };
    f.requests.iter().find_map(ai).expect("an Ai request")
}
/// The user message of a request body.
fn user(body: &Json) -> &str {
    let m = body.get("messages").and_then(|m| m.at(1)).expect("a user message");
    m.get("content").and_then(Json::text).unwrap()
}
/// The status line: the first Text of the row over the prompt's or, on a phone, the Text over
/// the buttons' row.
fn status(f: &Frame) -> &str {
    let over = f.nodes[..f.nodes.len() - 1].iter().rev().take(2);
    let mut texts = over.map(|n| n.children().first().unwrap_or(n)).filter_map(|n| match n {
        Node::Text { text, .. } => Some(text.as_str()),
        _ => None,
    });
    texts.next().expect("a status")
}
/// The feedback a frame sends: its kind, text, and whether with the desktop's context.
fn told(f: &Frame) -> Vec<(&str, &str, bool)> {
    let sent = f.requests.iter().filter_map(|r| match r {
        Request::Feedback { kind, text, context } => Some((kind.as_str(), text.as_str(), *context)),
        _ => None,
    });
    sent.collect()
}
fn classes<'t>(text: &'t str, spans: &[uiwire::Span]) -> Vec<(&'t str, Class)> {
    let at = |s: &uiwire::Span| &text[s.start as usize..(s.start + s.len) as usize];
    spans.iter().map(|s| (at(s), s.class)).collect()
}

const BROKEN: &str = "state n = 0;\nlabel nope;\n";

/// What a frame's Code offers: where, and what.
fn offered(f: &Frame) -> (u32, &str) {
    let found = all(&f.nodes).into_iter().find_map(|n| match n {
        Node::Code { offer, .. } => Some((offer.at, offer.text.as_str())),
        _ => None,
    });
    found.expect("a code editor")
}

/// The caret is past what was typed, or where something was taken out; and where the text says
/// it two ways, at the line's end.
#[test]
fn the_caret_is_found_from_what_an_edit_changed() {
    use crate::offer::caret;
    let cases = [
        ("ab", "abx", 3),
        ("aa", "aaa", 3),
        ("ab\ncd", "abx\ncd", 3),
        ("ab\ncd", "ab\n\ncd", 3),
        ("abc", "ab", 2),
        ("abcd", "abd", 2),
        ("", "let", 3),
        ("same", "same", 4),
    ];
    for (old, new, at) in cases {
        assert_eq!(caret(old, new), at, "{old:?} to {new:?}");
    }
}

/// A device with no app of its own offers by the tape's first programs, which Studio is built
/// with: whole programs, tens of them.
#[test]
fn a_device_with_no_app_offers_by_the_tape() {
    use crate::offer::{Offers, TAPE};
    let programs: Vec<&str> = TAPE.split("\n\u{c}\n").filter(|p| !p.is_empty()).collect();
    assert!(programs.len() >= 20 && TAPE.len() <= 66_000, "{}", programs.len());
    assert!(programs.iter().all(|p| applang::compile(p).is_ok()));
    // A program it holds, written again as far as into one of its lines: the line's rest.
    let program = programs[3];
    let long = |l: &&str| l.len() >= 40 && l.is_ascii() && !l.trim_start().starts_with("//");
    let line = program.lines().skip(3).find(long).expect("a long line");
    let cut = program.find(line).expect("its place") + 30;
    let mut offers = Offers::new(&mut with(&[]), "", &[]);
    let offer = offers.at(&program[..cut], cut);
    let whole = [&line[..30], &offer.text].concat();
    assert!(!offer.text.is_empty() && line.starts_with(&whole), "{line:?} {offer:?}");
}

/// The code offers how a line goes on by the apps the device holds, at the caret and only at a
/// line's end; the person's own app teaches it, and the app being written is not read twice.
#[test]
fn the_code_offers_how_a_line_goes_on_by_what_the_device_holds() {
    let line = "button \"Count the sheep\" { sheep = sheep + 1; }\n";
    let held = ["state sheep = 0;\n", &line.repeat(30)].concat();
    let mine = [coder::ai::HOME, "/apps/sheep.app"].concat();
    let disk = with(&[(&mine, &held), ("/apps/new.app", COUNTER)]);
    let mut w = Win::new(&["edit", "new.app"], disk);
    let id = code(&w.last(&[click(TOGGLE)])).0;
    // Nothing is offered before an edit, nor inside a line.
    let begun = [COUNTER, "button \"Count the sh"].concat();
    let f = w.last(&[change(id, 1, &begun)]);
    assert_eq!(offered(&f), (begun.len() as u32, "eep\" { sheep = sheep + 1; }"));
    let inside = [COUNTER, "button \"Count the shX\nlabel 1;\n"].concat();
    let typed = inside.replace('X', "");
    assert_eq!(offered(&w.last(&[change(id, 2, &typed)])), (0, ""));
    // Typed on, to a line's end again: the offer is for the text as it is now.
    let on = [COUNTER, "button \"Count the she"].concat();
    let f = w.last(&[change(id, 3, &on)]);
    let (at, offer) = offered(&f);
    assert!(at == on.len() as u32 && offer.starts_with("ep\" {"), "{at} {offer:?}");
    // Another program in its place is not offered what the last one was.
    let mut s = Studio::new("/apps/new.app");
    s.offer = (1, uiwire::Offer { at: 3, text: "old".into() });
    s.replace("label 1;\n".into(), &mut with(&[]));
    assert_eq!((s.version, s.offer.1.text.as_str()), (1, ""));
}

/// The code asks what linked devices share at its first edit and again every so often, and
/// learns from the answer what compiles and nothing else: a device with no app of its own then
/// offers a line only another's program has.
#[test]
fn the_code_asks_linked_devices_and_offers_by_what_they_share() {
    use crate::offer::ASK_EVERY;
    let line = "button \"Count the sheep\" { sheep = sheep + 1; }\n";
    let theirs = ["state sheep = 0;\n", &line.repeat(30)].concat();
    let secret = "the password is hunter2\nthe password is hunter2\n".repeat(30);
    let mut w = Win::new(&["edit", "new.app"], with(&[("/apps/new.app", COUNTER)]));
    let id = code(&w.last(&[click(TOGGLE)])).0;
    let near = |f: &Frame| {
        f.requests.iter().find_map(|r| match r {
            Request::Near { text } => Some(text.clone()),
            _ => None,
        })
    };
    // The first edit asks, about the end of the code, in a frame of its own.
    let begun = [COUNTER, "button \"Count the sh"].concat();
    let frames = w.frames(&[change(id, 1, &begun)]);
    assert_eq!(frames.iter().filter_map(near).collect::<Vec<_>>(), std::slice::from_ref(&begun));
    assert!(frames.iter().all(|f| f.requests.len() <= 1), "{frames:?}");
    let offer = |frames: &[Frame]| {
        let (at, text) = offered(frames.last().expect("a frame"));
        (at, text.to_string())
    };
    // Nothing here has the line: nothing of it is offered.
    assert!(!offer(&frames).1.starts_with("eep\" {"));
    // The answer draws no frame; the next edit offers by it, and what is no program teaches
    // nothing.
    assert!(w.send(&[Event::Near { texts: vec![theirs, secret] }]).is_none());
    let on = [COUNTER, "button \"Count the she"].concat();
    let frames = w.frames(&[change(id, 2, &on)]);
    assert!(frames.iter().filter_map(near).next().is_none());
    let (at, text) = offer(&frames);
    assert!(at == on.len() as u32 && text.starts_with("ep\" {"), "{at} {text:?}");
    let leak = [COUNTER, "the password is hun"].concat();
    assert_eq!(offer(&w.frames(&[change(id, 3, &leak)])).1, "");
    // It asks again after so many edits.
    let mut asked = 0;
    for n in 4..=ASK_EVERY + 1 {
        let grown = [COUNTER, &" ".repeat(n as usize)].concat();
        asked += w.frames(&[change(id, n, &grown)]).iter().filter_map(near).count();
    }
    assert_eq!(asked, 1);
}

#[test]
fn opens_empty_with_only_the_prompt_centered() {
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    assert_eq!(f.title, "Studio");
    assert_eq!(f.requests, [Request::Size { w: 880, h: 560 }, Request::Focus { id: PROMPT }]);
    let [Node::Fill { .. }, Node::Row { children, .. }, Node::Fill { .. }, Node::Spacer { .. }] =
        &f.nodes[..]
    else {
        panic!("{:?}", f.nodes)
    };
    assert!(matches!(
        &children[..],
        [Node::Col { .. }, Node::Pane { w: 520, .. }, Node::Col { .. }]
    ));
    assert_eq!(input(&f), (PROMPT, "", "Describe an app"));
    assert_eq!(words(&f), ["Make"]);
    // A blank prompt makes nothing; `</>` without code, and New app without an app, do nothing.
    assert!(w.last(&[click(MAKE)]).requests.is_empty());
    assert!(w.send(&[click(TOGGLE), click(NEW)]).is_none());
}

#[test]
fn makes_through_the_coder_then_saves_runs_and_records() {
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    assert!(w.send(&[Event::Config { model: "m/x".into() }]).is_none());
    let (f, id, body) = w.make(&f, "  a counter ");
    let s = |k| body.get(k).and_then(Json::text);
    assert_eq!(
        [s("model"), s("max_tokens"), s("temperature")],
        [Some("m/x"), Some("6144"), Some("0.3")]
    );
    assert_eq!((body.get("reasoning"), user(&body)), (None, "Make: a counter"));
    let system = body.get("messages").and_then(|m| m.at(0)?.get("content")?.text()).unwrap();
    assert_eq!(system, coder::system());
    // While it makes: Stop, its status, the draft; never the model's name.
    assert_eq!(status(&f), "asking");
    assert!(has(&f, "Stop") && !has(&f, "Make") && !has(&f, "m/x") && code(&f).0 == DRAFT);
    // Thinking shows as such, at most a frame a second; the program streams into the draft.
    let frames = w.frames(&[think(id, "Hm\u{e9}. "), think(id, "Ok.")]);
    assert_eq!((frames.len(), status(&frames[0])), (1, "thinking \u{b7} 0 s"));
    let frames = w.answer(id, &app(COUNTER));
    assert!(frames.iter().any(|f| status(f) == "writing \u{b7} 5 lines" && code(f).2.starts_with("// A counter")));
    // Its block's end stops the request; testing shows, then the program runs clean.
    let n = frames.len();
    assert_eq!(
        (frames[n - 2].requests.as_slice(), status(&frames[n - 2])),
        (&[Request::AiCancel { id }][..], "testing")
    );
    let f = &frames[n - 1];
    let path = [HOME, "/apps/counter.app"].concat();
    assert_eq!(w.disk.get(&path).map(String::as_str), Some(COUNTER));
    assert!(status(f).starts_with("ready \u{b7} ") && f.title == "Studio \u{2014} counter.app");
    assert_eq!(f.nodes[0], text(Style::Small, "A counter: two buttons change one number."));
    // Full-bleed, no card: its label, its row of buttons; then the status with `</>`.
    assert_eq!(f.nodes[1], text(Style::Body, "Counter"));
    assert!(has(f, "</>") && !all(&f.nodes).iter().any(|n| matches!(n, Node::Card { .. })));
    assert_eq!((input(f).1, input(f).2), ("", "Change it"));
    assert!(f.requests.contains(&Request::Focus { id: input(f).0 }));
    let line = format!(
        "{{\"prompt\":\"a counter\",\"program\":{},\"attempts\":1,\"model\":\"m/x\"}}\n",
        quote(COUNTER)
    );
    assert_eq!(w.disk[CORPUS], line);
    let made = &w.disk[MAKES];
    let want = format!(
        "{{\"v\":1,\"path\":{},\"kind\":\"make\",\"outcome\":\"ready\",\"version\":1,\"lines\":13,",
        quote(&path)
    );
    let one = made.lines().count() == 1;
    assert!(one && made.starts_with(&want) && made.ends_with(",\"fault\":\"\"}\n"), "{made}");
    // Its buttons work in place: "+" is the app's second button.
    assert!(words(&w.last(&[click(APP + 1)])).contains(&"1"));
    // New app asks again, the prompt keeping what was typed; a counter made then is another app.
    let f = w.last(&[change(input(f).0, 1, "another counter"), click(NEW)]);
    assert!(f.title == "Studio" && words(&f) == ["Make"] && input(&f).2 == "Describe an app");
    assert_eq!(f.requests, [Request::Focus { id: input(&f).0 }]);
    let (id, body) = ai(&w.last(&[click(MAKE)]));
    assert_eq!(user(&body), "Make: another counter");
    w.answer(id, &app(COUNTER));
    assert!(w.disk.contains_key(&[HOME, "/apps/counter-2.app"].concat()));
}

#[test]
fn the_corpus_keeps_its_newest_half_once_it_is_long_as_the_makes_do() {
    // Past 256 KiB, the corpus of clean makes is cut back to its newest lines, whole, before
    // the make's own is added: it grew a program (and, for a change, the one before it) a make
    // for as long as the home was kept, which is one string in the browser's storage.
    let old: String = (0..4000).map(|i| format!("{{\"n\":{i:093}}}\n")).collect();
    let mut w = Win::new(&[], with(&[(CORPUS, &old)]));
    let f = w.last(&[WIDE]);
    let (_, id, _) = w.make(&f, "a counter");
    w.answer(id, &app(COUNTER));
    let (corpus, most) = (w.disk[CORPUS].clone(), coder::receipt::MAX_MAKES);
    assert!(old.len() == 400_000 && corpus.len() <= most, "{}", corpus.len());
    let (kept, made) = corpus.rsplit_once("\n{\"prompt\":\"a counter\",").expect("its line last");
    let by = format!(",\"attempts\":1,\"model\":{}}}\n", quote(DEFAULT_MODEL));
    assert!(made.ends_with(&by) && kept.len() > most / 3, "{} {made:.40}", kept.len());
    assert!(old.ends_with(&[kept, "\n"].concat()) && kept.starts_with("{\"n\":"), "{kept:.20}");
    // Short of that it only grows.
    let f = w.last(&[click(NEW)]);
    let id = w.make(&f, "another").1;
    w.answer(id, &app(COUNTER));
    assert!(w.disk[CORPUS].starts_with(corpus.as_str()) && w.disk[CORPUS].len() > corpus.len());
}

#[test]
fn problems_go_back_as_fixes_once_testing_shows() {
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    let (_, id, _) = w.make(&f, "count");
    let frames = w.answer(id, &app(BROKEN));
    let f = frames.last().unwrap();
    let (fix, body) = ai(f);
    let asked = "You were asked: count\n\nThe program, numbered:\n  1| state n = 0;";
    assert!(fix != id && user(&body).starts_with(asked));
    // The program being fixed shows whole, numbered, its problem marked.
    assert_eq!(status(f), "fixing line 2 \u{b7} 0 s");
    let (cid, version, src, spans) = code(f);
    assert!(cid == DRAFT && src == BROKEN && classes(src, spans).contains(&("nope", Class::Error)));
    // The desktop's Code, as the code view's, kept to its room; what is typed there goes.
    let f = w.last(&[change(DRAFT, version + 3, "typed")]);
    assert!(code(&f).1 > version + 3 && code(&f).2 == BROKEN);
    let edit = "<<<<<<< SEARCH\nlabel nope;\n=======\nlabel n;\n>>>>>>> REPLACE\n";
    let f = w.answer(fix, edit).pop().unwrap();
    // Two requests: its status says so.
    assert!(status(&f).starts_with("ready \u{b7} ") && status(&f).ends_with(" s \u{b7} 2 tries"));
    assert!(w.disk.contains_key(&[HOME, "/apps/app.app"].concat()));
    assert!(w.disk[CORPUS].contains("\"attempts\":2"));
}

#[test]
fn a_change_edits_the_open_app_and_never_makes_it_worse() {
    let disk = with(&[("/apps/counter.app", COUNTER)]);
    let mut w = Win::new(&["edit", "counter.app"], disk);
    let f = w.last(&[WIDE]);
    assert_eq!((f.title.as_str(), status(&f)), ("Studio \u{2014} counter.app", ""));
    let (_, id, body) = w.make(&f, "add a double button");
    let asked = user(&body);
    assert!(asked.starts_with("The program, numbered:\n  1| // A counter: two buttons change one number.\n  2| state count = 0;"));
    assert!(asked.ends_with("\nChange it: add a double button\nKeep its first comment true."));
    let add = "<<<<<<< SEARCH\nbutton \"Reset\" { count = 0; }\n=======\nbutton \"Reset\" { count = 0; }\nbutton \"x2\" { count = count * 2; }\n>>>>>>> REPLACE\n";
    let f = w.answer(id, add).pop().unwrap();
    let doubled = COUNTER.replace(
        "button \"Reset\" { count = 0; }\n",
        "button \"Reset\" { count = 0; }\nbutton \"x2\" { count = count * 2; }\n",
    );
    assert_eq!(w.disk["/apps/counter.app"], doubled);
    assert!(has(&f, "x2") && status(&f).starts_with("ready"));
    assert!(w.disk[CORPUS].ends_with(&format!(",\"base\":{}}}\n", quote(COUNTER))));
    assert!(w.disk[MAKES].contains("\"kind\":\"change\",\"outcome\":\"ready\""));
    // The AI failing, and Stop, leave the working program as it was.
    let id = ai(&w.last(&[change(input(&f).0, 1, "break it"), click(MAKE)])).0;
    let f = w.last(&[Event::AiEnd { id, status: 429, error: String::new() }]);
    // Busy before anything came back: nothing to tell compusophy.
    assert!(status(&f) == "AI busy \u{b7} try in a minute" && !has(&f, "Send to"));
    assert!(has(&f, "x2") && has(&f, "Make") && input(&f).1 == "break it");
    let id = ai(&w.last(&[click(MAKE)])).0;
    let f = w.last(&[content(id, b"```app\n"), click(STOP)]);
    assert_eq!((f.requests.as_slice(), status(&f)), (&[Request::AiCancel { id }][..], "stopped"));
    assert!(w.send(&[Event::AiEnd { id, status: 0, error: "cancelled".into() }]).is_none());
    // A change that never runs clean: the app runs on as it was, saying why.
    let id = ai(&w.last(&[click(MAKE)])).0;
    let worse = app(&doubled.replace("label count;", "label 1 / (count - count);"));
    let f = w.answer(id, &worse).pop().unwrap();
    let id = ai(&f).0;
    let f = w.answer(id, &worse).pop().unwrap();
    let id = ai(&f).0;
    let f = w.answer(id, &worse).pop().unwrap();
    assert_eq!(status(&f), "couldn't change it \u{b7} E0203 line 7 \u{b7} 3 tries");
    assert!(w.disk["/apps/counter.app"] == doubled && has(&f, "x2") && f.requests.is_empty());
    let made = |o| w.disk[MAKES].lines().position(|l| l.contains(&format!("\"outcome\":\"{o}\"")));
    assert_eq!(["ready", "failed", "stopped", "broken"].map(made), [0, 1, 2, 3].map(Some));
}

#[test]
fn a_new_app_that_never_compiles_leaves_its_draft_marked() {
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    let (_, mut id, _) = w.make(&f, "count");
    let broken = ["// Count up.\n", BROKEN].concat();
    for _ in 0..2 {
        id = ai(w.answer(id, &app(&broken)).last().unwrap()).0;
    }
    let f = w.answer(id, &app(&broken)).pop().unwrap();
    assert_eq!(status(&f), "couldn't \u{b7} E0302 line 3 \u{b7} 3 tries");
    assert!(has(&f, "Count up.") && f.title == "Studio", "the make's plan over it");
    assert!(!w.disk.keys().any(|p| p.ends_with(".app")));
    assert!(w.disk[MAKES].contains("\"outcome\":\"broken\""));
    // `</>` shows it, its problem marked; fixed there, `</>` saves and runs it under its name.
    let f = w.last(&[click(TOGGLE)]);
    let (cid, _, src, spans) = code(&f);
    assert!(src == broken && classes(src, spans).contains(&("nope", Class::Error)));
    // What its first comment says shows over it, the make's plan gone.
    let tally = "// Tally: one number.\nstate n = 0;\nlabel \"Tally\";\nlabel n;\n";
    let f = w.last(&[change(cid, 2, tally), click(TOGGLE)]);
    assert!(status(&f).starts_with("saved ~/apps/tally.app") && has(&f, "Tally: one number."));
    assert!(!has(&f, "Count up."));
}

#[test]
fn a_failed_make_offers_to_tell_compusophy_once() {
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    let (_, id, _) = w.make(&f, "tic tac toe");
    // A program past 8 KB that never compiles: the report carries its start.
    let long = [BROKEN, "// ", &"pad ".repeat(2500), "\n"].concat();
    let mut frames = w.answer(id, &app(&long));
    for _ in 0..2 {
        let id = ai(frames.last().unwrap()).0;
        frames.extend(w.answer(id, &app(&long)));
    }
    frames.extend(w.frames(&[click(TOGGLE), click(TOGGLE)]));
    let f = frames.last().unwrap();
    assert_eq!(status(f), "couldn't \u{b7} E0302 line 2 \u{b7} 3 tries");
    // Nothing goes without the tap.
    assert!(has(f, "Send to compusophy") && frames.iter().all(|f| told(f).is_empty()));
    let f = w.last(&[click(SEND)]);
    let [("bug", text, false)] = told(&f)[..] else { panic!("{:?}", f.requests) };
    let head = format!(
        "Studio make failed: tic tac toe\n\nAsked: tic tac toe\nA new app, by {DEFAULT_MODEL}\n\
         Ended: couldn't \u{b7} E0302 line 2\nProblem: E0302 2:7 "
    );
    assert!(text.starts_with(&head), "{text}");
    assert!(text.contains("\nStopped by: E0919\n\nRequests:\n1. write: "));
    assert!(text.contains(", left E0302\n2. fix: ") && text.contains("\n3. rewrite: "));
    let src = "\n\nThe program it ended with (3 lines):\n```app\nstate n = 0;\nlabel nope;\n// pad";
    assert!(text.contains(", estimated") && text.contains(src) && text.ends_with("\u{2026}\n```"));
    assert!(text.len() < 10 * 1024 && has(&f, "Sent") && !has(&f, "Send to compusophy"));
    // Never twice; a make that runs clean offers nothing.
    assert!(w.send(&[click(SEND)]).is_none());
    let f = w.last(&[click(MAKE)]);
    assert!(!has(&f, "Sent") && !has(&f, "Send to compusophy"));
    let f = w.answer(ai(&f).0, &app(COUNTER)).pop().unwrap();
    assert!(status(&f).starts_with("ready") && !has(&f, "Sent") && !has(&f, "Send to"));
    // When applang can make nothing close, it is an idea, with the model's why.
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    let (_, id, _) = w.make(&f, "a web browser");
    w.answer(id, "```app\n// applang has no network.\n```\n");
    let f = w.last(&[click(SEND)]);
    let [("idea", text, false)] = told(&f)[..] else { panic!("{:?}", f.requests) };
    assert!(text.contains("\nEnded: can't make that\nProblem: applang has no network.\n"));
    assert!(text.ends_with("\n\nNo program came back."), "{text}");
    // The AI failing once a program came back: what it left, and the program, go too.
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    let (_, id, _) = w.make(&f, "tic tac toe");
    let fix = ai(w.answer(id, &app(BROKEN)).last().unwrap()).0;
    let f = w.last(&[Event::AiEnd { id: fix, status: 429, error: String::new() }]);
    assert!(status(&f) == "AI busy \u{b7} try in a minute" && has(&f, "Send to compusophy"));
    let f = w.last(&[click(SEND)]);
    let [("bug", text, false)] = told(&f)[..] else { panic!("{:?}", f.requests) };
    assert!(text.contains("\nProblem: E0903 the free AI is busy") && text.contains("\n2. fix: "));
    assert!(
        text.contains(", left E0302\n") && text.ends_with("```app\nstate n = 0;\nlabel nope;\n```")
    );
}

#[test]
fn an_app_that_faults_in_studio_offers_its_fault_once() {
    let src = "state n = 0;\nlabel \"n = \" + n;\nbutton \"inc\" { n = n + 1; }\n\
               button \"spin\" { repeat 1000000 { n = n + 1; } }\nbutton \"zero\" { n = n / 0; }\n\
               every 100 { n = n + 0; }\n";
    let mut w = Win::new(&["edit", "/apps/spin.app"], with(&[("/apps/spin.app", src)]));
    assert!(!has(&w.last(&[WIDE]), "Send to compusophy"));
    let f = w.last(&[click(APP + 1)]);
    assert!(has(&f, "E0206 4:") && has(&f, "Send to compusophy") && told(&f).is_empty());
    // The next tick takes it from the app, not from Studio: it stays, once, until it goes.
    let f = w.last(&[Event::Tick { ms: 100 }]);
    let shown = words(&f).iter().filter(|w| w.starts_with("E0206 4:")).count();
    assert!(shown == 1 && has(&f, "Send to compusophy"));
    // Not with the code, where the app and its fault are not.
    assert!(!has(&w.last(&[click(TOGGLE)]), "Send to"));
    assert!(has(&w.last(&[click(TOGGLE)]), "Send to compusophy"));
    let f = w.last(&[click(SEND)]);
    let [("bug", text, false)] = told(&f)[..] else { panic!("{:?}", f.requests) };
    assert!(text.starts_with("Studio app faulted: spin.app\n\nFault: E0206 4:"), "{text}");
    assert!(text.ends_with(&format!("\n\nThe program (6 lines):\n```app\n{src}```")));
    assert!(has(&f, "Sent") && w.send(&[click(SEND)]).is_none());
    // Another fault is offered anew; one that went never goes again, whatever came between.
    let f = w.last(&[click(APP + 2)]);
    assert!(has(&f, "E0203 5:") && !has(&f, "E0206") && has(&f, "Send to compusophy"));
    assert!(has(&w.last(&[click(APP + 1)]), "Sent"));
    // A failed make's report comes first; once it went, the app's faults are offered again.
    let (_, mut id, _) = w.make(&f, "break it");
    for _ in 0..2 {
        id = ai(w.answer(id, &app(BROKEN)).last().unwrap()).0;
    }
    let f = w.answer(id, &app(BROKEN)).pop().unwrap();
    assert!(status(&f).starts_with("couldn't change it") && has(&f, "Send to compusophy"));
    let f = w.last(&[click(SEND)]);
    assert!(told(&f)[0].1.starts_with("Studio make failed: break it") && has(&f, "Sent"));
    assert!(has(&w.last(&[click(APP + 2)]), "Send to compusophy"));
    // A program of the person's own: its faults are its own, and its notes are not faults.
    let id = code(&w.last(&[click(TOGGLE)])).0;
    let f = w.last(&[change(id, 2, &src.replace("\"inc\"", "\"add\"")), click(TOGGLE)]);
    assert!(status(&f).starts_with("saved") && !has(&f, "Send to") && !has(&f, "Sent"));
    assert!(has(&w.last(&[click(APP + 1)]), "Send to compusophy"));
    let (path, state) = ("/apps/kept.app", [HOME, "/.appdata/kept.state"].concat());
    let disk = with(&[(path, "saved state n = 0;\nlabel n;\n"), (&state, "n = \"x\";\n")]);
    let f = Win::new(&["edit", path], disk).last(&[WIDE]);
    assert!(has(&f, "dropped the saved `n`") && !has(&f, "Send to"));
}

/// A program that compiles but faults as it first renders (E0203 at line 4).
const AVG: &str =
    "// Avg: what you add, averaged.\nstate t = 0;\nstate c = 0;\nlabel \"avg \" + t / c;\n";

#[test]
fn make_again_after_nothing_compiled_makes_a_new_app() {
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    let (_, mut id, _) = w.make(&f, "an average");
    for _ in 0..2 {
        id = ai(w.answer(id, &app(BROKEN)).last().unwrap()).0;
    }
    let f = w.answer(id, &app(BROKEN)).pop().unwrap();
    assert_eq!(status(&f), "couldn't \u{b7} E0302 line 2 \u{b7} 3 tries");
    // Make again with the words the prompt kept: a first write again, never a change of the draft
    // showing, so what compiles but faults is installed as a first make's is.
    let (mut id, body) = ai(&w.last(&[click(MAKE)]));
    assert_eq!(user(&body), "Make: an average");
    for _ in 0..2 {
        id = ai(w.answer(id, &app(AVG)).last().unwrap()).0;
    }
    let f = w.answer(id, &app(AVG)).pop().unwrap();
    assert_eq!(status(&f), "runs, but faults \u{b7} E0203 line 4 \u{b7} 3 tries");
    assert_eq!(w.disk.get(&[HOME, "/apps/avg.app"].concat()).map(String::as_str), Some(AVG));
    let last = w.disk[MAKES].lines().last().unwrap();
    assert!(last.contains("\"kind\":\"make\",\"outcome\":\"faulting\""));
}

#[test]
fn edits_fenced_one_by_one_all_apply_and_cant_saves_nothing() {
    // A change whose edits come each in its own app fence: all of them, not the first.
    let mut w = Win::new(&["edit", "/apps/c.app"], with(&[("/apps/c.app", COUNTER)]));
    let f = w.last(&[WIDE]);
    let (_, id, _) = w.make(&f, "add x2 and x10");
    let (reset, title) = ("button \"Reset\" { count = 0; }\n", "label \"Counter\";\n");
    let x2 = [reset, "button \"x2\" { count = count * 2; }\n"].concat();
    let x10 = [title, "button \"x10\" { count = count * 10; }\n"].concat();
    let edit = |s: &str, r: &str| format!("<<<<<<< SEARCH\n{s}=======\n{r}>>>>>>> REPLACE\n");
    let f = w.answer(id, &(app(&edit(reset, &x2)) + &app(&edit(title, &x10)))).pop().unwrap();
    assert!(status(&f).starts_with("ready") && has(&f, "x2") && has(&f, "x10"));
    assert_eq!(w.disk["/apps/c.app"], COUNTER.replace(reset, &x2).replace(title, &x10));
    // A new app whose write faults, then only a comment: can't make that, nothing saved.
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[WIDE]);
    let (_, id, _) = w.make(&f, "an average");
    let id = ai(w.answer(id, &app(AVG)).last().unwrap()).0;
    let f = w.answer(id, "```app\n// applang has no floats, so no average.\n```\n").pop().unwrap();
    assert_eq!(
        (status(&f), w.disk.keys().any(|p| p.ends_with(".app"))),
        ("can't make that \u{b7} 2 tries", false)
    );
    assert!(w.disk[MAKES].contains("\"outcome\":\"cant\",\"version\":0"));
}

#[test]
fn narrow_windows_show_the_make_with_the_keyboard_away() {
    let mut w = Win::new(&[], Mem::new());
    let f = w.last(&[NARROW]);
    let (f, id, _) = w.make(&f, "a long one");
    assert!(f.requests.contains(&Request::Focus { id: 0 }));
    // The draft shows its newest lines, as many as the window holds under a plan of 3 lines:
    // (794 - 170) / 18, the line being written one of them, its half a string not an error.
    let long: String = (0..80).map(|i| format!("label {i};\n")).collect();
    let draft = ["```app\n// ", &"plan ".repeat(30), "\n", &long, "label \"8"].concat();
    let f = w.last(&[content(id, draft.as_bytes())]);
    let (_, version, tail, spans) = code(&f);
    assert_eq!((tail.lines().count(), tail.lines().next()), (34, Some("label 47;")));
    assert!(classes(tail, spans).last() == Some(&(";", Class::Punct)) && tail.ends_with("\"8"));
    // A key there takes the keyboard away again; the draft stays the make's.
    let g = w.last(&[change(DRAFT, version, "x")]);
    assert!(g.requests == [Request::Focus { id: 0 }] && code(&g).2 == tail);
    // One column: the draft, the status, the prompt; no `</>` while it makes. Then the status
    // has its own line, over its buttons.
    let f = w.last(&[click(STOP)]);
    let quiet = |id, label: &str| Node::Button { id, variant: Variant::Quiet, label: label.into() };
    let flex = Node::Col { id: 0, gap: 0, children: Vec::new() };
    let buttons = vec![flex, quiet(NEW, "New app"), quiet(TOGGLE, "</>")];
    let line = Node::Row { id: 0, gap: 8, children: buttons };
    assert_eq!(f.nodes[f.nodes.len() - 3..][..2], [text(Style::Small, "stopped"), line]);
}

#[test]
fn code_edits_check_save_and_mark_problems() {
    let mut w = Win::new(&["edit", "/apps/x.app"], with(&[("/apps/x.app", COUNTER)]));
    // An opened file's leading comment is its caption; a file with none has none.
    let (first, style) = (|f: Frame| f.nodes.into_iter().next(), uiwire::Style::Small);
    let text = "A counter: two buttons change one number.".into();
    assert_eq!(first(w.last(&[WIDE])), Some(Node::Text { id: 0, style, text }));
    let mut g = Win::new(&["edit", "/apps/g.app"], with(&[("/apps/g.app", GREETER)]));
    assert!(!matches!(first(g.last(&[WIDE])), Some(Node::Text { style: s, .. }) if s == style));
    let f = w.last(&[click(TOGGLE)]);
    let (id, version, text, spans) = code(&f);
    assert_eq!((id, version, text), (CODE + 1, 1, COUNTER));
    let comment = ("// A counter: two buttons change one number.", Class::Comment);
    assert_eq!(classes(text, &spans[..2]), [comment, ("state", Class::Keyword)]);
    // Unedited, `</>` goes back; edited with a problem, it stays and marks it, the app as it was.
    let app = |n: &Node| matches!(n, Node::Fill { children, .. } if !children.is_empty());
    assert!(
        !has(&w.last(&[click(TOGGLE)]), "</> ") && w.last(&[click(TOGGLE)]).nodes.iter().any(app)
    );
    let bad = "state count = 0;\nlabel count;\nlabel nope;";
    assert_eq!(status(&w.last(&[change(id, 2, bad)])), "edited");
    // New app, as `</>`, keeps edits that cannot be saved.
    let f = w.last(&[click(NEW)]);
    assert!(status(&f).starts_with("E0302 3:7 ") && code(&f).2 == bad);
    let f = w.last(&[click(TOGGLE)]);
    assert!(status(&f).starts_with("E0302 3:7 ") && w.disk["/apps/x.app"] == COUNTER);
    let (_, version, src, spans) = code(&f);
    assert_eq!(version, 2);
    assert!(classes(src, spans).ends_with(&[("nope", Class::Error), (";", Class::Punct)]));
    // An edit takes the underline away; Ctrl+Enter checks, saves and runs it.
    let fixed = "state count = 0;\nlabel \"n = \" + count;";
    let f = w.last(&[change(id, 3, fixed)]);
    assert!(code(&f).3.iter().all(|s| s.class != Class::Error));
    let f = w.last(&[Event::Key { id, key: Key::Enter, mods: mods::CTRL, ch: '\0' }]);
    assert!(
        status(&f) == "saved /apps/x.app" && w.disk["/apps/x.app"] == fixed && has(&f, "n = 0")
    );
    // New app saves the code as edited first, saying so; emptied, it goes, the app as it was.
    let f = w.last(&[click(TOGGLE), change(id, 4, COUNTER), click(NEW)]);
    assert!(status(&f) == "saved /apps/x.app" && w.disk["/apps/x.app"] == COUNTER);
    assert!(f.title == "Studio" && input(&f).2 == "Describe an app" && !has(&f, "New app"));
    let mut w = Win::new(&["edit", "/apps/x.app"], w.disk.clone());
    let f = w.last(&[WIDE, click(TOGGLE), change(CODE + 1, 2, " \n"), click(NEW)]);
    assert!(words(&f) == ["Make"] && w.disk["/apps/x.app"] == COUNTER);
    // Ctrl+S checks too; a save that fails says why.
    let mut w = Win::new(&["edit", "/ro/x.app"], Mem::new());
    let f = w.last(&[WIDE]);
    assert_eq!(status(&f), "/ro/x.app \u{b7} new file");
    let f = w.last(&[change(input(&f).0, 1, "x")]);
    assert!(w.send(&[click(TOGGLE)]).is_none() && !has(&f, "</>"));
}

#[test]
fn stale_or_unreadable_text_is_never_sent_or_saved() {
    let mut w = Win::new(&["edit", "/apps/x.app"], with(&[("/apps/x.app", COUNTER)]));
    let f = w.last(&[WIDE, click(TOGGLE)]);
    let id = code(&f).0;
    // An event that does not decode: the text may be stale.
    let f = w.raw(vec![vec![2, 4, 0]]).pop().unwrap();
    assert_eq!(status(&f), "an event did not arrive whole");
    w.send(&[
        change(id, 2, "label 2;"),
        Event::Key { id, key: Key::Char, mods: mods::META, ch: 's' },
    ]);
    assert_eq!(w.disk["/apps/x.app"], "label 2;");
    // Saved, it shows the app; `</>` shows the code again.
    w.send(&[click(TOGGLE)]);
    let f = w.last(&[change(id, 6, &"x".repeat(MAX_TEXT + 1))]);
    assert!(status(&f).contains("over 256 KiB") && code(&f).2 == "label 2;");
    let f = w.last(&[change(input(&f).0, 1, "more"), click(MAKE)]);
    assert!(status(&f).starts_with("not made: an edit was lost") && f.requests.is_empty());
    let f = w.last(&[Event::Key { id, key: Key::Char, mods: mods::CTRL, ch: 's' }]);
    assert!(status(&f).starts_with("not checked: an edit was lost"));
    // A file too big to edit, or one that cannot be read, is never saved over.
    let big = "x".repeat(MAX_TEXT + 1);
    for (path, why) in [
        ("/apps/big.app", "the file is over 256 KiB"),
        ("/bad/x.app", "cannot read it: device busy"),
    ] {
        let mut w = Win::new(&["edit", path], with(&[("/apps/big.app", &big)]));
        let f = w.last(&[WIDE]);
        assert_eq!(status(&f), why);
        let f = w.last(&[change(input(&f).0, 1, "a tip calculator"), click(MAKE)]);
        assert!(status(&f).starts_with("not made: ") && f.requests.is_empty());
        let kept = (path == "/apps/big.app").then_some(big.len());
        assert_eq!(w.disk.get(path).map(String::len), kept);
    }
}

#[test]
fn studio_ids_stay_below_the_apps_and_the_overlay_finds_them() {
    let mut w = Win::new(&["edit", "/apps/greeter.app"], with(&[("/apps/greeter.app", GREETER)]));
    w.send(&[WIDE]);
    let f = w.last(&[change(INPUT, 2, "Ada"), click(APP)]);
    assert!(has(&f, "Hello, Ada!") && has(&f, "Waves: 1"));
    let ids: Vec<u32> = all(&f.nodes)
        .iter()
        .filter_map(|n| match n {
            Node::Button { id, .. } | Node::Input { id, .. } | Node::Code { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
    assert!([MAKE, STOP, TOGGLE, SEND, NEW, PROMPT, CODE, DRAFT].iter().all(|id| *id < APP));
    use coder::ids;
    assert_eq!((STOP, SEND, PROMPT, CODE), (ids::STOP, ids::SEND, ids::PROMPT, ids::PROMPT_END));
    const { assert!(PROMPT + 0xFF_FFFF < CODE && CODE + 0xFF_FFFF < DRAFT && APP < INPUT) };
    let f = w.last(&[click(TOGGLE)]);
    assert!((CODE..APP).contains(&code(&f).0));
}
#[test]
fn arguments_pick_the_view() {
    assert!(applang::compile(COUNTER).is_ok());
    #[rustfmt::skip]
    let titles: [(&[&str], &str); 4] = [(&[], "Studio"), (&["edit", "/apps/a.app"], "Studio \u{2014} a.app"),
        (&["run", "/apps/b.app"], "b.app"), (&["run", "x/c.app"], "c.app")];
    for (args, title) in titles {
        assert_eq!(Win::new(args, Mem::new()).last(&[WIDE]).title, title, "{args:?}");
    }
    let bad: [&[&str]; 5] =
        [&["edit"], &["run", ""], &["open", "a.app"], &["edit", "a", "b"], &[""]];
    assert!(
        bad.iter()
            .all(|args| view(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()).is_none())
    );
}

#[test]
fn host_clicks_and_inputs_reach_the_app_and_serve_frames_until_close() {
    let mut w = Win::new(&["run", "/apps/counter.app"], with(&[("/apps/counter.app", COUNTER)]));
    let f = w.last(&[WIDE]);
    assert_eq!((f.title.as_str(), f.requests.len()), ("counter.app", 0));
    let b = |id, label: &str| Node::Button { id, variant: Variant::Normal, label: label.into() };
    let row = Node::Row {
        id: 0,
        gap: 8,
        children: vec![b(APP, "-"), text(Style::Body, "0"), b(APP + 1, "+")],
    };
    assert_eq!(f.nodes, [text(Style::Body, "Counter"), row, b(APP + 2, "Reset")]);
    for (id, count) in [(APP + 1, "1"), (APP + 1, "2"), (APP, "1")] {
        assert_eq!(words(&w.last(&[click(id)]))[2], count);
    }
    assert!(w.send(&[click(0), click(EDIT), WIDE, Event::Submit { id: APP }]).is_none());
    // A click no button answers is the app's coded fault.
    let f = w.last(&[click(APP + 8)]);
    assert!(words(&f).last().unwrap().starts_with("E0213 "), "{:?}", f.nodes);
    // Inputs round-trip; a Change for no input is still answered.
    let mut w = Win::new(&["run", "/apps/g.app"], with(&[("/apps/g.app", GREETER)]));
    let field = Node::Input { id: INPUT, value: String::new(), placeholder: "name".into() };
    assert_eq!(w.last(&[WIDE]).nodes[1], field);
    let f = w.last(&[change(INPUT, 3, "Ada")]);
    assert!(
        has(&f, "Hello, Ada!")
            && matches!(&f.nodes[1], Node::Input { value, .. } if value == "Ada")
    );
    assert_eq!(w.send(&[change(INPUT + 9, 4, "x")]), Some(f));
    // Serve frames each change, numbered, until Close.
    let mut w = Win::new(&["run", "/apps/counter.app"], with(&[("/apps/counter.app", COUNTER)]));
    let frames = w.frames(&[WIDE, WIDE, click(APP + 1), Event::Close, click(APP + 1)]);
    assert_eq!(frames.iter().map(|f| f.seq).collect::<Vec<_>>(), [0, 1]);
    // A draw device that fails ends the program with its error.
    let mut ui = Client::new(feed(vec![click(APP + 1).encode()]), &mut [0u8; 0][..]);
    let err = serve(&mut ui, w.view.as_mut(), &mut w.disk).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::WriteZero);
}

#[test]
fn games_tick_take_keys_and_taps_and_keep_their_saved_state() {
    let src = "saved state best = 0; state x = 0; state cells = [0; 4];
        every 100 { x += 1; best = max(best, x); }
        on key \"left\" { x -= 10; } on key \"escape\" { x = 0; }
        label \"x \" + x;
        grid 2, cells { cells[cell] = 1; }";
    let (path, state) = ("/apps/game.app", [HOME, "/.appdata/game.state"].concat());
    let mut w = Win::new(&["run", path], with(&[(path, src), (&state, "best = 7;\n")]));
    // It asks for ticks and keys; its grid taps as the first handler shown.
    let f = w.last(&[WIDE]);
    assert_eq!(f.requests, [Request::Timer { ms: 100 }, Request::Keys { on: true }]);
    let grid = |f: &Frame| {
        let g = all(&f.nodes).into_iter().find(|n| matches!(n, Node::Grid { .. }));
        let Some(Node::Grid { id, cells, .. }) = g else { panic!("a grid") };
        (*id, cells.clone())
    };
    assert_eq!(grid(&f), (APP, vec![0; 4]));
    // Every tick answers; one that makes the every due runs it.
    assert!(has(&w.last(&[Event::Tick { ms: 100 }]), "x 1"));
    assert!(has(&w.last(&[Event::Tick { ms: 50 }]), "x 1"));
    // A plain key is the app's, a chord the window's; a tap is its grid's, and gives the app the
    // keyboard.
    let key = |id, key, mods| Event::Key { id, key, mods, ch: '\0' };
    assert!(has(&w.last(&[key(0, Key::Left, 0)]), "x -9"));
    assert!(w.send(&[key(0, Key::Left, mods::CTRL)]).is_none());
    let f = w.last(&[Event::Tap { id: APP, cell: 3 }]);
    assert!(grid(&f).1 == [0, 0, 0, 1] && f.requests == [Request::Focus { id: 0 }]);
    // The saved best came back (7), and is kept once it passes it.
    assert_eq!(w.disk[&state], "best = 7;\n");
    w.frames(&vec![Event::Tick { ms: 100 }; 20]);
    assert_eq!(w.disk[&state], "best = 11;\n");
    // In Studio the preview ticks; Escape leaving the prompt is not the app's; showing the code
    // stops its timer.
    let mut s = Win::new(&["edit", path], w.disk.clone());
    assert!(s.last(&[WIDE]).requests.contains(&Request::Timer { ms: 100 }));
    assert!(s.send(&[key(PROMPT, Key::Escape, 0)]).is_none());
    assert!(s.last(&[click(TOGGLE)]).requests.contains(&Request::Timer { ms: 0 }));
    // Back from the code, the timer runs again and the first press is the app's.
    assert!(s.last(&[click(TOGGLE)]).requests.contains(&Request::Timer { ms: 100 }));
    let f = s.last(&[Event::Tap { id: APP, cell: 0 }]);
    assert!(grid(&f).1 == [1, 0, 0, 0] && f.requests == [Request::Focus { id: 0 }]);
    // New app stops it, and gives back the keys.
    let (timer, keys) = (Request::Timer { ms: 0 }, Request::Keys { on: false });
    assert_eq!(s.last(&[click(NEW)]).requests, [Request::Focus { id: PROMPT }, timer, keys]);
}

#[test]
fn a_canvas_draws_in_its_window_and_a_tap_says_where() {
    let src = "state hits = 0; state at = \"\";
        fn scene() { rect(0, 0, 10, 10, 2); text(hits, 50, 5, 4, 9); sprite([\"1.1\"], 0, 18, 1); }
        canvas 100, 20, scene() { hits += 1; at = x + \",\" + y; }
        label at;";
    let path = "/apps/pad.app";
    let mut w = Win::new(&["run", path], with(&[(path, src)]));
    let canvas =
        |f: &Frame| match all(&f.nodes).into_iter().find(|n| matches!(n, Node::Canvas { .. })) {
            Some(Node::Canvas { id, w, h, draws }) => (*id, *w, *h, draws.clone()),
            _ => panic!("a canvas"),
        };
    let d = |shape, color, at, text: &str| uiwire::Draw { shape, color, at, text: text.into() };
    use uiwire::Shape::{Rect, Sprite, Text};
    let shapes = |hits: &str| {
        let text = d(Text, 9, [50, 5, 4, 0, 0], hits);
        vec![d(Rect, 2, [0, 0, 10, 10, 0], ""), text, d(Sprite, 0, [0, 18, 1, 0, 0], "1.1")]
    };
    assert_eq!(canvas(&w.last(&[WIDE])), (APP, 100, 20, shapes("0")));
    // A tap is the unit y * 100 + x: the app hears x and y, and draws anew.
    let f = w.last(&[Event::Tap { id: APP, cell: 7 * 100 + 42 }]);
    assert!(has(&f, "42,7") && canvas(&f).3 == shapes("1"), "{f:?}");
}

#[test]
fn every_shape_and_every_game_reaches_the_window() {
    let canvases = |f: &Frame| -> Vec<(u32, u16, u16, Vec<uiwire::Draw>)> {
        let canvas = |n: &Node| match n {
            Node::Canvas { id, w, h, draws } => Some((*id, *w, *h, draws.clone())),
            _ => None,
        };
        all(&f.nodes).into_iter().filter_map(canvas).collect()
    };
    // Each shape the language draws goes out as its own, pixels' cells a char each.
    let src = "fn scene() { rect(0, 0, 4, 4, 1); circle(8, 8, 2, 2); ring(8, 8, 3, 1, 3);
        line(0, 0, 9, 9, 1, 4); text(\"a\", 5, 5, 3, 9); sprite([\"1.1\"], 0, 10, 1);
        pixels([0, -1, 11, 2], 10, 10, 2, 1); } canvas 20, 20, scene();";
    let path = "/apps/shapes.app";
    let f = Win::new(&["run", path], with(&[(path, src)])).last(&[WIDE]);
    let shown = canvases(&f).remove(0).3;
    use uiwire::Shape::{Circle, Line, Pixels, Rect, Ring, Sprite, Text};
    let shapes: Vec<_> = shown.iter().map(|d| d.shape).collect();
    assert_eq!(shapes, [Rect, Circle, Ring, Line, Text, Sprite, Pixels]);
    assert_eq!((shown[6].at, shown[6].text.as_str()), ([10, 10, 2, 1, 0], "0.b2"));
    // The examples (snake's board is pixels) and applang's games start, take a tap and tick
    // with no fault, every frame decoding.
    let games = [
        include_str!("../../applang/tests/paint.app"),
        include_str!("../../applang/tests/blocks.app"),
        include_str!("../../applang/tests/tictactoe.app"),
        include_str!("../../applang/tests/breakout.app"),
    ];
    let mut seen = Vec::new();
    for (i, src) in applang::SHOTS.map(|s| s.1).into_iter().chain(games).enumerate() {
        let path = format!("/apps/game{i}.app");
        let mut w = Win::new(&["run", &path], with(&[(&path, src)]));
        let f = w.last(&[WIDE]);
        let mut evs: Vec<_> = all(&f.nodes)
            .into_iter()
            .filter_map(|n| if let Node::Button { id, .. } = n { Some(click(*id)) } else { None })
            .collect();
        for (id, w, h, _) in canvases(&f).into_iter().filter(|c| c.0 != 0) {
            evs.push(Event::Tap { id, cell: u32::from(h / 2) * u32::from(w) + u32::from(w / 3) });
        }
        evs.extend(vec![Event::Tick { ms: 200 }; 12]);
        for f in w.frames(&evs) {
            let fault = |n: &&Node| matches!(n, Node::Text { style: Style::Error, .. });
            assert!(!all(&f.nodes).iter().any(fault), "game {i}: {f:?}");
            seen.extend(canvases(&f).into_iter().flat_map(|c| c.3).map(|d| d.shape));
        }
    }
    // (Catch's stars, sprites, fall by its random; tic-tac-toe's rings wait for O.)
    for shape in [Rect, Circle, Line, Text, Pixels] {
        assert!(seen.contains(&shape), "{shape:?}");
    }
}

#[test]
fn runs_of_one_app_keep_each_others_saved_states() {
    // Its window and Studio's preview: what one wrote comes back before the other's next event
    // but a tick, whose write keeps what it did not change (and another version's states).
    let src = "saved state n = 0; saved state t = 0; every 100 { t += 1; }\n\
               button \"+\" { n += 1; } label \"n \" + n + \" t \" + t;";
    let (path, state) = ("/apps/two.app", [HOME, "/.appdata/two.state"].concat());
    let mut a = Win::new(&["run", path], with(&[(path, src), (&state, "old = [1];\n")]));
    let mut b = Win::new(&["edit", path], a.disk.clone());
    b.send(&[WIDE]);
    a.send(&[WIDE, click(APP), click(APP)]);
    b.disk.clone_from(&a.disk);
    assert!(has(&b.last(&[Event::Tick { ms: 100 }]), "n 2 t 1"));
    assert_eq!(b.disk[&state], "n = 2;\nt = 1;\nold = [1];\n");
    a.disk.clone_from(&b.disk);
    assert!(has(&a.last(&[click(APP)]), "n 3 t 1"));
    b.disk.clone_from(&a.disk);
    assert!(has(&b.last(&[click(APP)]), "n 4 t 1"));
    a.disk.clone_from(&b.disk);
    assert!(has(&a.last(&[Event::Focus { on: true }]), "n 4 t 1"));
}

#[test]
fn host_shows_faults_files_that_cannot_run_and_renders_too_big() {
    let src = "state n = 0;\nlabel \"n = \" + n;\nbutton \"inc\" { n = n + 1; }\n\
               button \"spin\" { repeat 1000000 { n = n + 1; } }";
    let mut w = Win::new(&["run", "/apps/spin.app"], with(&[("/apps/spin.app", src)]));
    let f = w.last(&[click(APP), click(APP + 1)]);
    let Some(Node::Text { style: Style::Error, text: fault, .. }) = f.nodes.last() else {
        panic!("{:?}", f.nodes)
    };
    assert!(fault.starts_with("E0206 4:") && words(&f)[0] == "n = 1", "{fault}");
    assert_eq!(words(&w.last(&[click(APP)]))[0], "n = 2");
    let mut w = Win::new(&["run", "/apps/missing.app"], Mem::new());
    let f = w.last(&[Event::Key { id: 0, key: Key::Escape, mods: 0, ch: '\0' }]);
    let edit = Node::Button { id: EDIT, variant: Variant::Primary, label: "Edit in Studio".into() };
    let error = text(Style::Error, "error cannot read /apps/missing.app: no such file");
    assert_eq!(f.nodes, [text(Style::Heading, "missing.app cannot run"), error, edit]);
    let typo = "state x = 1;\nlabel x + true;";
    let mut w = Win::new(&["run", "/apps/typo.app"], with(&[("/apps/typo.app", typo)]));
    let t: Vec<String> = words(&w.last(&[WIDE])).iter().map(|s| s.to_string()).collect();
    assert!(t[1].starts_with("E0303 2:") && t[2].ends_with('^'));
    assert!(t[2].starts_with("  label x + true;\n"));
    let open = Request::Open { name: "studio:/apps/typo.app".into() };
    assert_eq!(w.last(&[click(EDIT)]).requests, [open]);
    assert!(w.send(&[click(APP)]).is_none());
    // A message that quotes a huge name, and a huge line, are cut to fit.
    let long = ["label ", &"n".repeat(300_000), ";"].concat();
    let mut w = Win::new(&["run", "/apps/long.app"], with(&[("/apps/long.app", &long)]));
    let f = w.last(&[WIDE]);
    let t = words(&f);
    assert!(t[1].starts_with("E0302 1:7 ") && t[1].ends_with('\u{2026}') && t[1].len() <= 1040);
    assert!(t[2].ends_with('\u{2026}') && t[2].len() <= 4099);
    // A render too big for a frame is cut.
    fn depth(n: &Node) -> usize {
        1 + n.children().first().map_or(0, depth)
    }
    for (n, cut) in [(5000, true), (4000, false)] {
        let src = "label 1;".repeat(n);
        let mut w = Win::new(&["run", "/apps/many.app"], with(&[("/apps/many.app", &src)]));
        let f = w.last(&[WIDE]);
        assert_eq!(f.nodes.len(), 4000 + usize::from(cut));
        assert_eq!(f.nodes.last() == Some(&text(Style::Error, TOO_BIG)), cut);
    }
    let src = ["row {".repeat(40), "label 1;".into(), "}".repeat(40)].concat();
    let mut w = Win::new(&["run", "/apps/deep.app"], with(&[("/apps/deep.app", &src)]));
    let f = w.last(&[WIDE]);
    assert_eq!((f.nodes.len(), depth(&f.nodes[0])), (2, 31));
    assert_eq!(f.nodes[1], text(Style::Error, TOO_BIG));
    // In Studio the app sits deeper, so it is cut sooner, never past the frame's depth.
    let mut w = Win::new(&["edit", "/apps/deep.app"], with(&[("/apps/deep.app", &src)]));
    assert!(has(&w.last(&[WIDE]), TOO_BIG));
}

#[test]
fn spans_cut_tokens_around_the_mark_and_fs_reads_back() {
    use uiwire::Class::*;
    let s = |start, len, class| uiwire::Span { start, len, class };
    let mark = |a, b| Some(applang::Span::new(a, b));
    let src = "label nope;";
    assert_eq!(spans(src, mark(6, 10)), [s(0, 5, Keyword), s(6, 4, Error), s(10, 1, Punct)]);
    let want = [s(0, 2, Keyword), s(2, 6, Error), s(8, 2, Name), s(10, 1, Punct)];
    assert_eq!(spans(src, mark(2, 8)), want);
    let want = [s(0, 5, Keyword), s(6, 1, Number), s(7, 1, Punct), s(9, 1, Error)];
    assert_eq!(spans("label 1;  ", mark(9, 10)), want);
    // Empty marks, marks past the end and marks inside a char are left out.
    let src = "label \"é\";";
    for m in [mark(3, 3), mark(0, 99), mark(7, 8)] {
        assert_eq!(spans(src, m), spans(src, None));
    }
    assert_eq!(spans(&";".repeat(40_000), None).len(), 32 * 1024);
    // Fs makes directories, appends and reads back.
    let dir = std::env::temp_dir().join(format!("compusophy-studio-{}", std::process::id()));
    let file = dir.join("a").join("b.app");
    let path = file.to_str().unwrap();
    assert!(!Fs.exists(path) && Fs.write(path, "label 1;").is_ok());
    assert!(Fs.exists(path) && Fs.read(path).unwrap() == "label 1;");
    let log = dir.join("c").join("d.jsonl");
    let log = log.to_str().unwrap();
    assert!(Fs.append(log, "a\n").is_ok() && Fs.append(log, "b\n").is_ok());
    assert_eq!(Fs.read(log).unwrap(), "a\nb\n");
    std::fs::write(path, b"\xff1").unwrap();
    assert_eq!(Fs.read(path).unwrap(), "\u{fffd}1");
    let missing = dir.join("none");
    assert_eq!(Fs.read(missing.to_str().unwrap()).unwrap_err().kind(), ErrorKind::NotFound);
    std::fs::remove_dir_all(&dir).unwrap();
}
