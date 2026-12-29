//! What the Loom's window and Pool's send off the device waits for a yes, as Feedback's Send
//! does: a text given to everyone, the home's text shared, a tab joined to strangers', a device
//! linked for good, a model shared, a question asked. And what a field would send shows whole
//! over its question, a report above all, or its send is refused.

use activity::pool;
use loom::view;
use uiwire::pool::{Loom, Snap};

use super::*;

/// A widget of a made window: a button and its label, a switch and whether it is on, or a text
/// field, what it holds and whether it has the keys.
#[derive(Clone, Copy)]
enum Widget<'a> {
    Button(u32, &'a str),
    Switch(u32, bool),
    Field(u32, &'a str, bool),
}
use Widget::{Button, Field, Switch};

/// A task on a screen of one window, w1, of `app`, focused: `widgets` a row each.
fn made(app: &str, widgets: &[Widget<'_>]) -> Task {
    let mut w = Win { id: 1, app: app.into(), title: "Its window".into(), ..Win::default() };
    for (i, widget) in widgets.iter().enumerate() {
        let y = 40 * i as i16;
        let (id, sense, mark) = match *widget {
            Button(id, label) => {
                w.runs.push(Run { rect: [20, y + 8, 100, 15], text: label.into() });
                (id, 0, None)
            }
            Switch(id, on) => (id, 0, Some((SWITCH.0, if on { SWITCH.1 } else { 0 }, ""))),
            Field(id, value, keys) => (id, 1, Some((TEXTBOX, if keys { 4 } else { 0 }, value))),
        };
        w.hits.push(Hit { id, sense, rect: [10, y, 300, 30] });
        w.marks.extend(mark.map(|(role, flags, v)| Mark { id, role, flags, value: v.into() }));
    }
    on(&mut Agent::default(), Scene { focus: 1, wins: vec![w], ..Scene::default() })
}

fn click(id: u32) -> Act {
    Act::Click { win: 1, id }
}

fn enter(mods: u8) -> Act {
    Act::Key { win: 1, code: "Enter".into(), mods }
}

fn typed(id: u32, text: &str, submit: bool) -> Act {
    Act::Type { win: 1, id, text: text.into(), submit }
}

#[test]
fn what_the_loom_gives_shares_or_joins_waits_for_a_yes() {
    let loom = |free, share, public: Option<bool>| {
        let mut widgets = vec![
            Button(view::GIVE, "Give"),
            Button(view::SURE + 1, "Give it"),
            Button(view::NO, "No"),
            Button(view::HOLD + 2, "Given"),
            Button(view::STOP, "Stop"),
            Field(view::BEGIN, "state n", true),
            Button(view::WRITE, "Write"),
            Button(view::CORES + 1, "1"),
            Switch(view::FREE, free),
            Switch(view::SHARE, share),
            Switch(view::READ, share),
        ];
        widgets.extend(public.map(|on| Switch(view::PUBLIC, on)));
        made("loom", &widgets)
    };
    let asks = |t: &Task, act: &Act| held(t, act, "Clicking").map(|q| q.0);
    // Give it gives a text file to everyone, for good; Share and Join, turned on, send too.
    let t = loom(false, false, Some(false));
    let gives = "Clicking in \u{201c}Its window\u{201d}: it gives the text file that row asks \
                 about to everyone on the public tape, with this device's name and id, and it \
                 cannot be taken back. Go ahead?";
    assert_eq!(asks(&t, &click(view::SURE + 1)).as_deref(), Some(gives));
    let last = view::SURE + view::LISTED as u32 - 1;
    assert!(asks(&t, &click(last)).is_some() && asks(&t, &click(last + 1)).is_none());
    let shares = "it shares the text this device learns from, the text files of your home \
                  folder, with the devices linked to it, off the device. Go ahead?";
    assert!(asks(&t, &click(view::SHARE)).unwrap().ends_with(shares));
    let reads = "it has a language model read a few pages of this device's own text files: they \
                 go to the one linked device that writes with it first, off the device. Go ahead?";
    assert!(asks(&t, &click(view::READ)).unwrap().ends_with(reads));
    // (Scrolled half out of view, how it stands unseen, it asks all the same.)
    let half = made("loom", &[Button(view::READ, "")]);
    assert!(asks(&half, &click(view::READ)).is_some());
    let joins = "it joins the public loom: this tab links to other people's devices, which see \
                 this device's network address, and ways of looking and the texts people gave \
                 to everyone cross between them, never a file you did not give. Go ahead?";
    assert!(asks(&t, &click(view::PUBLIC)).unwrap().ends_with(joins));
    // The rest of the window gives nothing, and asks nothing: asking whether to give, No, no
    // longer offering, a text written here (by its button), the cores, and letting the loom
    // loose while this tab has not joined.
    let quiet = [view::GIVE, view::NO, view::HOLD + 2, view::STOP, view::WRITE, view::CORES + 1];
    for act in quiet.map(click).into_iter().chain([click(view::FREE)]) {
        assert_eq!(asks(&t, &act), None, "{act:?}");
    }
    // Enter does what the button there does by then: a model may have come near since the
    // screen was looked at, so it asks whichever shows.
    for act in [enter(0), typed(view::BEGIN, "x", true)] {
        let by_then = "this one or ones linked to it, if one does by then, which write on from \
                       them. Go ahead?";
        assert!(asks(&t, &act).unwrap().ends_with(by_then), "{act:?}");
    }
    // With a model near, a text begun goes to the device that shares it, by the button or by
    // Enter: that asks, what would go shown whole, and more than the screen shows is refused.
    let near = |begin: &str, keys| {
        let field = Field(view::BEGIN, begin, keys);
        made("loom", &[Switch(view::READ, false), field, Button(view::TOGETHER, "Write")])
    };
    let begins = "it sends the beginning above and the pages here nearest it (none of this \
                  device's own files) to the devices of yours that share a language model, this \
                  one or ones linked to it, which write on from them. Go ahead?";
    let asked = |t: &Task, act: &Act| held(t, act, "Clicking").unwrap();
    let t = near("my goats", true);
    for act in [click(view::TOGETHER), enter(0)] {
        let (why, shown) = asked(&t, &act);
        assert!(why.ends_with(begins) && shown == "my goats", "{why} {shown}");
    }
    assert_eq!(asked(&t, &typed(view::BEGIN, "\n eat", true)).1, "my goats eat");
    assert_eq!(asks(&t, &typed(view::BEGIN, "x", false)), None);
    assert_eq!(asks(&t, &enter(mods::CTRL)), None);
    // Nothing typed: pages go all the same. Neither button in view: it asks.
    let (why, shown) = asked(&near("", false), &click(view::TOGETHER));
    assert!(why.contains("it sends how it begins and the pages") && shown.is_empty(), "{why}");
    let unseen = asked(&made("loom", &[Field(view::BEGIN, "my goats", true)]), &enter(0));
    assert!(
        unseen.1 == "my goats"
            && unseen.0.contains("to the first alone, if its switch there is on")
    );
    let own = made("loom", &[Switch(view::READ, true), Button(view::TOGETHER, "Write")]);
    assert!(
        asked(&own, &click(view::TOGETHER))
            .0
            .contains("own text files among them, to the first alone)")
    );
    let long = ["g".repeat(510), "\u{2026}".into()].concat();
    let refused = guard(&near(&long, true), &click(view::TOGETHER), "Clicking");
    assert!(matches!(&refused, Some(Held::No(why)) if why.starts_with("E0916")), "{refused:?}");
    // Turned off they send nothing more. Let loose while joined, the device joins again at
    // every load: that asks, and so does joining while let loose, saying so.
    let t = loom(false, true, Some(true));
    let off = [view::SHARE, view::READ, view::PUBLIC];
    assert_eq!(off.map(|id| asks(&t, &click(id))), [None, None, None]);
    let again = "it keeps the loom going with every window closed, so this device joins the \
                 public loom again by itself each time the page loads. Go ahead?";
    assert!(asks(&t, &click(view::FREE)).unwrap().ends_with(again));
    let t = loom(true, false, Some(false));
    let loose = "never a file you did not give; and as the loom keeps going with every window \
                 closed, this device joins again by itself each time the page loads. Go ahead?";
    assert!(asks(&t, &click(view::PUBLIC)).unwrap().ends_with(loose));
    assert_eq!(asks(&loom(true, true, Some(true)), &click(view::FREE)), None);
    // Whether this tab has joined scrolled out of view: letting it loose asks, saying if.
    let unseen = "and if this tab has joined the public loom, this device joins it again by \
                  itself each time the page loads. Go ahead?";
    assert!(asks(&loom(false, false, None), &click(view::FREE)).unwrap().ends_with(unseen));
    // The model is told these ask by themselves.
    let asks = "the Loom's Give it, Share, Join, Let my devices' models read and, beside a \
                model, Write, Pool's Link, Share and Ask, and a Terminal's line that does more \
                than read) ask the user themselves";
    assert!(SYSTEM.contains(asks));
}

#[test]
fn a_link_a_shared_model_and_a_question_wait_for_a_yes_by_press_or_by_enter() {
    let q = pool::QUESTION + 3;
    let page = |app: &str, keys: u32, share: &'static str| {
        made(
            app,
            &[
                Button(pool::SHOW, "Show a code"),
                Field(pool::CODE, "48", keys == pool::CODE),
                Button(pool::JOIN, "Link"),
                Button(pool::TEST, "Test"),
                Field(q, "why is the sky blue", keys == q),
                Button(pool::ASK, "Ask"),
                Field(pool::SERVER, "", keys == pool::SERVER),
                Button(pool::SHARE, share),
            ],
        )
    };
    let asks = |t: &Task, act: &Act| held(t, act, "Doing");
    let why = |t: &Task, act: &Act| asks(t, act).map(|q| q.0).unwrap_or_default();
    // Pool's window by either name: Link links for good to whoever shows the code, shown as
    // its field holds it; so does the code typed and entered, and Enter while it has the keys.
    for app in ["links", "pool"] {
        let t = page(app, pool::CODE, "Share");
        let links = "Doing in \u{201c}Its window\u{201d}: it links this device for good to the \
                     one that shows the code above, which may then run its jobs here and take \
                     what this device shares. Go ahead?";
        assert_eq!(asks(&t, &click(pool::JOIN)), Some((links.into(), "48".into())));
        assert_eq!(asks(&t, &typed(pool::CODE, "21", true)), Some((links.into(), "4821".into())));
        assert_eq!(asks(&t, &enter(0)), Some((links.into(), "48".into())));
        assert_eq!(asks(&t, &enter(mods::SHIFT)), Some((links.into(), "48".into())));
        // Typing alone sends nothing, nor does Enter with Ctrl (no field's Enter), another key,
        // or the page's other presses.
        let quiet = [typed(pool::CODE, "21", false), enter(mods::CTRL), click(pool::SHOW)];
        let key = Act::Key { win: 1, code: "KeyA".into(), mods: 0 };
        for act in quiet.into_iter().chain([key, click(pool::TEST), click(pool::SORT)]) {
            assert_eq!(asks(&t, &act), None, "{app} {act:?}");
        }
    }
    // Share shares a model server with the linked devices, the one typed or this device's own;
    // while it shares, the press stops it and asks nothing.
    let t = page("links", pool::SERVER, "Share");
    let shares = "it shares the model server at the address above with the devices linked to \
                  this one, whose questions then go to it. Go ahead?";
    for act in [click(pool::SHARE), enter(0)] {
        let asked = asks(&t, &act).unwrap();
        assert!(asked.0.ends_with(shares) && asked.1 == pool::LOCAL, "{asked:?}");
    }
    let asked = asks(&t, &typed(pool::SERVER, "http://far.example:9", true)).unwrap();
    assert_eq!(asked.1, "http://far.example:9");
    let t = page("links", pool::SERVER, pool::UNSHARE);
    assert_eq!([click(pool::SHARE), enter(0)].map(|act| asks(&t, &act)), [None, None]);
    // Ask sends the question to the device that shares a model.
    let t = page("links", q, "Share");
    let sends = "it sends the question above to the pool's model, on the device that shares \
                 one. Go ahead?";
    for act in [click(pool::ASK), enter(0)] {
        let asked = asks(&t, &act).unwrap();
        assert!(asked.0.ends_with(sends) && asked.1 == "why is the sky blue", "{asked:?}");
    }
    assert_eq!(asks(&t, &typed(q, ", and when", true)).unwrap().1, "why is the sky blue, and when");
    // Enter where the screen does not say which field has the keys (none marked so: scrolled
    // out of view, or its window not the focused one) asks, saying what it may do.
    let unseen = "the screen does not say which field has the keys there: it may link this \
                  device to another, share its model, or ask the pool's model. Go ahead?";
    assert!(why(&page("pool", 0, "Share"), &enter(0)).ends_with(unseen));
    // An empty code links nothing and an empty question asks nothing: no question.
    let mut t = page("links", pool::CODE, "Share");
    t.scene.wins[0].marks.iter_mut().for_each(|m| m.value.clear());
    assert_eq!(
        [click(pool::JOIN), click(pool::ASK), enter(0)].map(|a| asks(&t, &a)),
        [None, None, None]
    );
}

/// A text of about 300 bytes a device may give that teaches (no device holds all of it out).
fn gift() -> String {
    let text =
        |k: u32| format!("day {k}: the snow came early, and the wood ran short.\n").repeat(6);
    (0..).map(text).find(|t| loom::Gift::teaches(t.as_bytes())).expect("one teaches")
}

/// A desk whose Loom lists `file`, holding `text`, to give, and whose Pool is the page as it
/// opens; what each asked of the desktop.
fn colony(file: &'static str, text: &str) -> (Desk, Shared<Vec<Request>>) {
    let (asked, text) = (Shared::default(), text.to_string());
    let kept = asked.clone();
    let desk = desk_of(2400, move |name| match name {
        "loom" => {
            let mut v = view::View::default();
            v.files = vec![view::Listed::new(file, "", &text)];
            let snap =
                Snap { at: 7, loom: Some(Loom { on: true, ..Loom::default() }), ..Snap::default() };
            v.event(&Event::Pool { data: snap.encode() });
            // Its first size is not told: it would read this machine's home folder.
            Some(Prog::open("Loom", (440.0, 2200.0), &kept, move |ev| {
                if !matches!(ev, Event::Resize { .. }) {
                    v.event(ev);
                }
                v.frame()
            }))
        }
        "links" => {
            let mut l = activity::Links::default();
            Some(Prog::open("Pool", (560.0, 2200.0), &kept, move |ev| {
                l.event(ev);
                l.frame()
            }))
        }
        _ => None,
    });
    (desk, asked)
}

/// What the card's question shows over it: its last faint text.
fn over(a: &mut Agent) -> String {
    let faint = |n: Node| match n {
        Node::Text { style: Style::Dim, text, .. } => Some(text),
        _ => None,
    };
    a.frame().nodes.into_iter().filter_map(faint).next_back().unwrap_or_default()
}

/// The ref of the element whose line on the latest screen of `body` holds `want`.
fn element(body: &Json, want: &str) -> Option<String> {
    let all = messages(body);
    let screen = all.iter().rev().find(|m| m.1.contains("Screen "))?;
    let line = screen.1.lines().find(|l| l.contains(want))?;
    line.trim().split(' ').next().map(String::from)
}

#[test]
fn the_looms_give_it_asks_on_a_real_desktop_naming_the_file_as_its_row_does() {
    let file = "notes/the winter in the cabin, a diary of the days.txt";
    let (text, mut a) = (gift(), Agent::default());
    let (mut d, asked) = colony(file, &text);
    a.event(&Event::Resize { w: 560, h: 480 });
    // The model opens the Loom, presses Give beside the file, then Give it.
    let model = |b: &Json| {
        let press = |r: String| reply("", Some(("click", &format!("{{\"ref\":\"{r}\"}}"))));
        match (element(b, "button \"Give it\""), element(b, "button \"Give\"")) {
            _ if !messages(b).iter().any(|m| m.0 == "tool") => {
                reply("", Some(("open_app", r#"{"name":"loom"}"#)))
            }
            _ if last(b).starts_with("ok: clicked \u{201c}Give it") => reply("Given.", None),
            (Some(sure), _) => press(sure),
            (None, Some(give)) => press(give),
            _ => reply("There is nothing to give.", None),
        }
    };
    ask(&mut a, "give my diary to everyone");
    d.run(&mut a, &model);
    // Give asked nothing (the Loom asks whether itself); Give it waits, the row's own words
    // over the question, line for line, and nothing is given.
    let (said, over) = (shown(&mut a), over(&mut a));
    let n = text.len();
    let row = format!("{file} \u{b7} {n} bytes: give it to everyone? It cannot be taken back.");
    let asks = "\nClicking \u{201c}Give it\u{201d} in \u{201c}Loom\u{201d}: it gives the text \
                file named above to everyone on the public tape, with this device's name and id, \
                and it cannot be taken back. Go ahead?";
    assert!(said.ends_with(&[&over, asks].concat()), "{said}");
    assert!(over.lines().count() > 1 && over.replace('\n', " ") == row, "{over}");
    assert!(said.contains("Clicking \u{201c}Give\u{201d}\n") && asked.borrow().is_empty());
    // A no: nothing given. Asked again and told yes: that text goes, whole.
    ask(&mut a, "no, not that one");
    d.run(&mut a, &|_| reply("Left as it is.", None));
    assert!(asked.borrow().is_empty());
    ask(&mut a, "give my diary to everyone after all");
    d.run(&mut a, &model);
    ask(&mut a, "yes");
    d.run(&mut a, &model);
    let gave = Request::Colony { what: ["loom give ", &text].concat() };
    assert!(asked.borrow().contains(&gave) && shown(&mut a).contains("Given."));
}

#[test]
fn a_code_typed_into_pool_then_entered_asks_on_a_real_desktop() {
    let (mut d, asked) = colony("a.txt", &gift());
    let mut a = Agent::default();
    a.event(&Event::Resize { w: 560, h: 480 });
    // The model opens Pool, types a code into its field, then presses Enter: no press of Link.
    let model = |b: &Json| {
        let code = element(b, "textbox placeholder \"Code\"");
        match (code, element(b, "textbox value \"4821\"")) {
            _ if last(b).starts_with("ok: pressed enter") => reply("Linked.", None),
            (_, Some(_)) => reply("", Some(("press_key", r#"{"key":"enter"}"#))),
            (Some(r), _) => {
                let args = format!("{{\"ref\":\"{r}\",\"text\":\"4821\"}}");
                reply("", Some(("type_text", &args)))
            }
            _ => reply("", Some(("open_app", r#"{"name":"links"}"#))),
        }
    };
    ask(&mut a, "link the device showing 4821");
    d.run(&mut a, &model);
    let pairs = |asked: &Shared<Vec<Request>>| {
        asked.borrow().iter().filter(|r| matches!(r, Request::Pair { .. })).count()
    };
    let asks = "4821\nPressing enter in \u{201c}Pool\u{201d}: it links this device for good to the \
                one that shows the code above, which may then run its jobs here and take what \
                this device shares. Go ahead?";
    let said = shown(&mut a);
    assert!(said.ends_with(asks) && pairs(&asked) == 0, "{said}");
    // On the yes to it, the code goes.
    ask(&mut a, "yes, link it");
    d.run(&mut a, &model);
    assert!(asked.borrow().contains(&Request::Pair { code: "4821".into() }));
    assert!(pairs(&asked) == 1 && shown(&mut a).contains("Linked."));
}

#[test]
fn the_text_beside_a_widget_is_its_rows_lines_or_none_when_part_is_out_of_view() {
    // Three lines one under another, 18 px apart, then a button centered on them; over them,
    // the row above: its text and its own button.
    let run = |x, y, text: &str| Run { rect: [x, y, 40, 16], text: text.into() };
    let mut w = Win { id: 1, ..Win::default() };
    w.hits = vec![
        Hit { id: 9, sense: 2, rect: [0, 0, 400, 400] },
        Hit { id: 7, sense: 0, rect: [300, 96, 80, 32] },
        Hit { id: 8, sense: 0, rect: [300, 150, 80, 32] },
    ];
    w.runs = vec![
        run(20, 104, "a.txt"),
        run(320, 104, "Give"),
        run(20, 140, "notes/"),
        run(20, 158, "b.txt \u{b7} 300 bytes: give it"),
        run(20, 176, "to everyone?"),
        run(320, 158, "Give it"),
    ];
    assert_eq!(beside(&w, 8), "notes/\nb.txt \u{b7} 300 bytes: give it\nto everyone?");
    assert_eq!(beside(&w, 7), "a.txt");
    // Its first line scrolled out of view: what is left is not the row's text.
    w.runs.remove(2);
    assert_eq!((beside(&w, 8).as_str(), beside(&w, 5).as_str()), ("", ""));
}

/// A desk whose Feedback is the app as the desktop draws it, in a window tall enough to show
/// Send under a long report; what it asked of the desktop.
fn reporting() -> (Desk, Shared<Vec<Request>>) {
    let asked = Shared::default();
    let kept = asked.clone();
    let desk = desk_of(2400, move |name| {
        let mut f = system::Feedback::default();
        (name == "feedback").then(|| {
            Prog::open("Feedback", (520.0, 2200.0), &kept, move |ev| {
                system::View::event(&mut f, ev, &mut NoDisk);
                system::View::frame(&mut f)
            })
        })
    });
    (desk, asked)
}

/// A model that opens Feedback, types `parts` into its field, one a call, then presses Send
/// (`keys`: Ctrl+Enter, which needs no Send in view); told what came of that, it says so.
fn reports(parts: Vec<String>, keys: bool) -> impl Fn(&Json) -> String {
    move |b: &Json| {
        let typed = messages(b).iter().filter(|m| m.1.starts_with("ok: typed")).count();
        match (element(b, " textbox "), parts.get(typed)) {
            _ if last(b).starts_with("ok: clicked") => reply("Sent.", None),
            _ if last(b).starts_with("E0916") => reply("That is yours to send.", None),
            (Some(r), Some(part)) => {
                let args = format!("{{\"ref\":\"{r}\",\"text\":{}}}", quote(part));
                reply("", Some(("type_text", &args)))
            }
            (Some(_), None) if keys => reply("", Some(("press_key", r#"{"key":"ctrl+enter"}"#))),
            (Some(_), None) => {
                let send = element(b, "button \"Send\"").expect("Send in view");
                reply("", Some(("click", &format!("{{\"ref\":\"{send}\"}}"))))
            }
            _ => reply("", Some(("open_app", r#"{"name":"feedback"}"#))),
        }
    }
}

#[test]
fn a_report_is_shown_whole_before_its_send_or_the_send_is_refused() {
    // 2,040 bytes typed into Feedback, then Send: all of it shows over the question (the screen
    // kept a field's first 509 bytes, and the question called them the report), and on the yes
    // that report goes.
    let long = "The dock hides my windows when I drag one near it, and I lose them. ".repeat(30);
    let sends = |r: &Request| matches!(r, Request::Feedback { .. });
    let ((mut d, asked), mut a) = (reporting(), Agent::default());
    a.event(&Event::Resize { w: 560, h: 480 });
    ask(&mut a, "send my report");
    d.run(&mut a, &reports(vec![long.clone()], false));
    let asks = "\nClicking \u{201c}Send\u{201d} in \u{201c}Feedback\u{201d}: it sends the report \
                above to compusophy, off the device, with what is open and recent events. Go ahead?";
    let said = shown(&mut a);
    assert!(long.len() == 2040 && said.ends_with(&[&long, asks].concat()), "{said}");
    assert!(!asked.borrow().iter().any(sends));
    ask(&mut a, "yes");
    d.run(&mut a, &reports(vec![long.clone()], false));
    let sent = Request::Feedback { kind: "idea".into(), text: long.trim().into(), context: true };
    assert!(asked.borrow().contains(&sent) && shown(&mut a).contains("Sent."));
    // A field that holds more than the screen keeps of one (8,000 bytes): the person cannot be
    // shown all of it, so its send (here by Ctrl+Enter) is refused, coded, and nothing is asked
    // or sent.
    let ((mut d, asked), mut a) = (reporting(), Agent::default());
    ask(&mut a, "send it all");
    d.run(&mut a, &reports(vec!["x".repeat(3000); 3], true));
    let said = shown(&mut a);
    let refused = "Couldn't: E0916: refused: Feedback's field holds more than the screen shows, \
                   so the user cannot be shown all that would go: leave it to them, or send a \
                   report of your own with send_feedback, which shows it whole";
    assert!(said.contains(refused) && said.contains("That is yours to send."), "{said}");
    assert!(!said.contains("Go ahead?") && !asked.borrow().iter().any(sends), "{said}");
    // So is one an older desktop cut at 512 bytes, by a press or by Ctrl+Enter; and a question
    // for the pool's model cut so, however it is sent. A short text that ends in an ellipsis is
    // whole.
    let cut = ["y".repeat(509), "\u{2026}".into()].concat();
    let t = made("feedback", &[Field(100, &cut, true), Button(system::FEEDBACK_SEND, "Send")]);
    for act in [click(system::FEEDBACK_SEND), enter(mods::CTRL)] {
        let no = guard(&t, &act, "Doing");
        assert!(matches!(&no, Some(Held::No(why)) if why.starts_with("E0916")), "{no:?}");
    }
    let t = made("links", &[Field(pool::QUESTION, &cut, true), Button(pool::ASK, "Ask")]);
    let less = "E0916: refused: that field holds more than the screen shows, so the user cannot \
                be shown all that would go: leave it to them, or put less in it";
    for act in [click(pool::ASK), enter(0), typed(pool::QUESTION, "?", true)] {
        assert_eq!(guard(&t, &act, "Doing"), Some(Held::No(less.into())));
    }
    let t = made("feedback", &[Field(100, "more soon\u{2026}", true)]);
    assert_eq!(held(&t, &enter(mods::META), "Doing").unwrap().1, "more soon\u{2026}");
}
