//! Two writing, the model played by a list of the words it would write and what else it might.

use super::*;

const BEGIN: &str = "// Sheep\nstate sheep = 0;\n";

/// A model that would write `words` in turn, whatever it is told; each may have others after a
/// `|`, the likeliest first. An id is a word's place and its own among those there.
struct Model {
    words: Vec<Likely>,
}

impl Model {
    fn new(words: &[&str]) -> Model {
        let all = |(i, w): (usize, &&str)| {
            let one = |(k, w): (usize, &str)| Token {
                id: (i * 100 + k) as u32,
                bytes: if w == "END" { Vec::new() } else { w.as_bytes().to_vec() },
            };
            w.split('|').enumerate().map(one).collect()
        };
        Model { words: words.iter().enumerate().map(all).collect() }
    }

    /// Writes with `two` till it is done, `run` tokens at a time: where it was cut.
    fn with(&self, two: &mut Two, run: usize) -> Vec<(usize, u32)> {
        let (mut at, mut cuts) = (0, Vec::new());
        loop {
            let some = self.words[at.min(self.words.len())..].iter().take(run).cloned().collect();
            match two.along(some) {
                Next::On => at += run,
                Next::Cut { kept, id } => {
                    cuts.push((kept, id));
                    at = kept + 1;
                }
                Next::Done => return cuts,
            }
        }
    }
}

/// `line` so many times, no two alike: the word that adds one adds another number each time.
fn lines(line: &[&'static str], times: usize) -> Vec<&'static str> {
    let one = |n: usize| {
        let mut line = line.to_vec();
        let adds = line.iter().position(|w| w.contains("+= 1")).unwrap();
        line[adds] = String::leak(line[adds].replace('1', &n.to_string()));
        line
    };
    (0..times).flat_map(one).collect()
}

/// The text `words` come to, with the device's hold and check or without, and where it was cut.
fn wrote(words: &[&str], held: bool, checked: bool) -> (String, Vec<(usize, u32)>) {
    wrote_by(&[1, 3, RUN], words, held, checked)
}

/// As [`wrote`], in runs of each length of `runs`.
fn wrote_by(
    runs: &[usize],
    words: &[&str],
    held: bool,
    checked: bool,
) -> (String, Vec<(usize, u32)>) {
    let (model, mut out) = (Model::new(words), Vec::new());
    for run in runs.iter().copied() {
        let mut two = Two::new(BEGIN, held, checked);
        let cuts = model.with(&mut two, run);
        out.push((two.text().strip_prefix(BEGIN).expect("its beginning").to_string(), cuts));
    }
    assert!(out.iter().all(|o| *o == out[0]), "another run, another text: {out:?}");
    out.remove(0)
}

/// A program that is right as the model writes it is written as it is, in one run, and ends at
/// the fence; and what is no program ends only where the model ends it.
#[test]
fn a_right_program_is_left_alone() {
    let words = ["button", " \"One\"", " {", " sheep", " += 1;", " }", "\n", "```", "no"];
    for held in [false, true] {
        let (text, cuts) = wrote(&words, held, held);
        assert_eq!((text.as_str(), cuts), ("button \"One\" { sheep += 1; }\n", vec![]));
    }
    let mut two = Two::new("The sheep of the farm: ", true, true);
    assert!(Model::new(&["a ", "`dozen`", "\u{e9}", "END", "no"]).with(&mut two, 2).is_empty());
    assert_eq!(two.text(), "The sheep of the farm: a `dozen`\u{e9}");
}

/// A token the language has no place for is not written, but the likeliest that it has; the model
/// alone writes it.
#[test]
fn a_program_is_held_to_the_language() {
    let words =
        ["button", " \"One\"", " (| =>| {", " sheep", " += 1;", " }", "\n", "```| }|END", "x"];
    let (text, cuts) = wrote(&words, true, false);
    assert_eq!((text.as_str(), cuts), ("button \"One\" { sheep += 1; }\n", vec![(2, 202)]));
    let (text, cuts) = wrote(&words, false, false);
    assert_eq!((text.as_str(), cuts), ("button \"One\" ( sheep += 1; }\n", vec![]));
    // It may not end where it is not whole.
    let words = ["button", " \"One\"", " {", "```|END| }", "\n", "```"];
    assert_eq!(wrote(&words, true, false).0, "button \"One\" { }\n");
}

/// A letter of the world may stand in a program's text, as the language has it, and a program that
/// has one is gone on from and cut as any; a part of a letter is no choice.
#[test]
fn a_program_may_say_any_letter() {
    let goats = ["button", " \"", "\u{1f410}", "\"", " {", " sheep", " += 1;", " }", "\n"];
    let line = "button \"\u{1f410}\" { sheep += 1; }\n";
    let words = [&goats[..], &["```"]].concat();
    for held in [false, true] {
        assert_eq!(wrote(&words, held, held), (line.into(), vec![]));
    }
    // Outside its strings the language has none.
    let words = ["button", " \"One\"", " \u{1f410}| {", " }", "\n", "```"];
    assert_eq!(wrote(&words, true, true).0, "button \"One\" { }\n");
    // One without end is cut where it last was whole, past the letter.
    let words = lines(&goats, MOST / goats.len() + 2);
    let whole = words[..MOST / goats.len() * goats.len()].concat();
    for held in [false, true] {
        assert_eq!(wrote_by(&[RUN], &words, held, held).0, whole);
    }
    let mut model = Model::new(&["button", " \"", "`|no|yes", "\" { }", "\n", "```"]);
    model.words[2][1].bytes = vec![0xf0, 0x9f];
    let mut two = Two::new(BEGIN, true, true);
    assert_eq!(model.with(&mut two, RUN), [(2, 202)]);
    assert_eq!(two.text(), [BEGIN, "button \"yes\" { }\n"].concat());
}

/// How a text begins is cut to so many bytes, never inside a letter.
#[test]
fn a_beginning_is_cut_between_letters() {
    for (most, want) in
        [(0, ""), (1, "a"), (2, "a"), (3, "a\u{e9}"), (6, "a\u{e9}"), (7, "a\u{e9}\u{1f410}")]
    {
        assert_eq!(first("a\u{e9}\u{1f410}", most), want);
    }
    assert_eq!((first("goats", 9), first("", 9)), ("goats", ""));
}

/// A name that is nowhere is found once the program is whole, and what else the model might have
/// written there is; without the check it stays. A name declared further on is no fault.
#[test]
fn a_wrong_name_is_gone_back_to() {
    let words = ["button", " \"One\"", " {", " goats| cows| sheep", " += 1;", " }", "\n", "```"];
    let (text, cuts) = wrote(&words, true, true);
    assert_eq!(text, "button \"One\" { sheep += 1; }\n");
    assert_eq!(cuts, [(3, 301), (3, 302)]);
    assert_eq!(wrote(&words, true, false), ("button \"One\" { goats += 1; }\n".into(), vec![]));
    let words = [
        "button", " \"One\"", " {", " more", "();", " }", "\n", "fn", " more", "()", " {",
        " sheep", " +=", " 1;", " }", "\n", "```",
    ];
    let (text, cuts) = wrote(&words, true, true);
    assert_eq!((text.contains("fn more() {"), cuts.len()), (true, 0), "{text}");
}

/// Where nothing else there helps, the token before is written otherwise, and so on back; after
/// [`BACKS`] times the whole program with something wrong is what there is.
#[test]
fn what_cannot_be_put_right_is_said_as_it_is() {
    let words = ["button", " \"One\"", " {", " goats", " += 1;", " }", "\n", "```"];
    let (text, cuts) = wrote(&words, true, true);
    assert_eq!((text.as_str(), cuts), ("button \"One\" { goats += 1; }\n", vec![]));
    let all = ["g1", "g2", "g3", "g4", "g5", "g6", "g7", "g8", "g9", "sheep"].join("|");
    let words = ["button", " \"One\"", " { ", &all, " += 1;", " }", "\n", "```"];
    let (text, cuts) = wrote(&words, true, true);
    assert_eq!((text.as_str(), cuts.len()), ("button \"One\" { g1 += 1; }\n", BACKS as usize));
    // A fault in what was typed is not the model's to put right.
    let mut two = Two::new("state a = b;\n", true, true);
    let words = ["button", " \"One\"", " {", " a", " += 1;", " }", "\n", "```"];
    assert!(Model::new(&words).with(&mut two, 4).is_empty());
}

/// Where no token is allowed the one before is written otherwise, or the last one that can be; and
/// where none can, what was written stands.
#[test]
fn a_dead_end_is_backed_out_of() {
    let words = ["button", " \"One\"", " +=| {", " )| ]", " sheep += 1;", " }", "\n", "```"];
    let (text, cuts) = wrote(&words, true, true);
    assert_eq!((text.as_str(), cuts.len()), ("button \"One\" {", 1));
    let words = ["button", " \"One| \"Two\" {", " }", "\n", "```"];
    assert_eq!(wrote(&words, true, true).0, "button \"Two\" { }\n");
}

/// A text the model never ends is cut where it last was a whole program, and one that never was
/// is as it is.
#[test]
fn a_text_without_end_is_cut_where_it_was_whole() {
    let line = ["button", " \"One\"", " {", " sheep", " += 1;", " }", "\n"];
    let words = lines(&line, MOST / line.len() + 2);
    let (text, _) = wrote_by(&[8, RUN], &words, true, true);
    assert_eq!(text, words[..MOST / line.len() * line.len()].concat());
    let words = vec!["button \"One\" { "; MOST + 9];
    let (text, _) = wrote_by(&[8, RUN], &words, false, false);
    assert_eq!(text, words[..MOST].concat());
    // A model that says nothing leaves what was typed.
    assert_eq!(wrote(&[], true, true), (String::new(), vec![]));
}

/// A program's pages and its beginning stand in fences, the last one open; other text stands
/// bare.
#[test]
fn a_prompt_sets_pages_before_the_beginning() {
    let page = "state a = 0;\n\n";
    let said = prompt(&[page, "text a\n"], BEGIN);
    let fenced = "```\nstate a = 0;\n```\n\n```\ntext a\n```\n\n```\n";
    assert_eq!(said, [fenced, BEGIN].concat());
    assert_eq!(prompt(&[], BEGIN), ["```\n", BEGIN].concat());
    assert_eq!(prompt(&["One.\n"], "Two is "), "One.\n\nTwo is ");
}

/// A run crosses whole or not at all.
#[test]
fn a_run_crosses_whole() {
    let one = |id: u32, bytes: &[u8]| Token { id, bytes: bytes.to_vec() };
    let run = vec![vec![one(7, b" sheep"), one(1 << 30, b"")], vec![one(0, &[0xc3])]];
    let said = pack(&run);
    assert_eq!(unpack(&said), Some(run.clone()));
    assert_eq!(unpack(&pack(&[])), Some(Vec::new()));
    (0..said.len()).for_each(|n| assert_eq!(unpack(&said[..n]), None, "{n}"));
    assert_eq!(unpack(&[&said[..], &[0]].concat()), None);
    // No place may be empty, and no run longer than one.
    assert_eq!(unpack(&[1, 0]), None);
    let long = pack(&vec![vec![one(1, b"a"); 99]; 99]);
    assert_eq!(unpack(&long).map(|r| (r.len(), r[0].len())), Some((RUN, LISTED)));
    assert_eq!(unpack(&[&[RUN as u8 + 1][..], &[1, 0, 0, 0, 0, 0].repeat(RUN + 1)].concat()), None);
    // A token too long to say is no choice; where it is what was written, the run ends before.
    let wide = one(9, &[b' '; 300]);
    let said = pack(&[vec![one(1, b"a"), wide.clone()], vec![wide, one(2, b"b")]]);
    assert_eq!(unpack(&said), Some(vec![vec![one(1, b"a")]]));
}

/// Gone back past the end of a whole line, what was whole is what was whole then: the text is not
/// cut in the middle of a line and called done.
#[test]
fn a_text_gone_back_on_is_cut_where_it_was_whole_before() {
    // The second line's end is written otherwise, for nothing is allowed after it; and the model
    // then goes on without end.
    let mut words = vec!["button \"One\" {", " sheep", " += 1;", " }\n"];
    words.extend(["button \"Two\" {", " sheep", " += 2;", " }\n| sheep", " )"]);
    words.extend(vec![" += 3; sheep"; MOST]);
    let (text, cuts) = wrote_by(&[8, RUN], &words, true, true);
    assert_eq!((text.as_str(), cuts), ("button \"One\" { sheep += 1; }\n", vec![(7, 701)]));
}

/// A text cut at every token is done after so many runs, with what was whole; and what the model
/// wrote in all is counted, what did not stand too.
#[test]
fn a_text_cut_everywhere_comes_to_an_end() {
    let line = [")|button", ")| \"One\"", ")| {", ")| sheep", ")| += 1;", ")| }", ")|\n"];
    let words = lines(&line, MOST);
    let model = Model::new(&words);
    let mut two = Two::new(BEGIN, true, true);
    let cuts = model.with(&mut two, RUN);
    assert_eq!((cuts.len() + 1, two.cuts, two.wrote), (RUNS as usize, RUNS, RUNS as usize * RUN));
    let whole = words[..RUNS as usize / line.len() * line.len()].concat().replace(")|", "");
    assert_eq!(two.text(), [BEGIN, &whole].concat());
    // Nor does a model that says one token at a time go on for ever.
    let mut two = Two::new("Sheep: ", true, true);
    Model::new(&vec!["baa "; MOST]).with(&mut two, 1);
    assert_eq!(two.text(), ["Sheep: ", &"baa ".repeat(RUNS as usize)].concat());
}

/// A run that would be longer than a message is said as far as one holds.
#[test]
fn a_run_is_never_longer_than_a_message() {
    let token = |id| Token { id, bytes: vec![b' '; 255] };
    let run = vec![(0..LISTED as u32).map(token).collect::<Likely>(); RUN];
    let said = pack(&run);
    let some = unpack(&said).expect("whole");
    assert!(said.len() < SAID && some.len() > 8 && some[..] == run[..some.len()]);
}

/// The window: the two's text, what this device did for it and whether it is a program, then the
/// model's alone, then the node's; what is under way, what was shown and why it stopped are said;
/// and with no model near, only the node's text.
#[test]
fn the_window_shows_what_the_two_wrote_beside_the_model_alone() {
    use crate::view::{BEGIN, TOGETHER, View, WRITE};
    use uiwire::pool::{Loom, Snap, Two as Shown, Wrote};
    use uiwire::{Event, Node};
    fn texts(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Scroll { children, .. }
                | Node::Col { children, .. }
                | Node::Row { children, .. } => texts(children, out),
                Node::Text { text, .. } => out.push(text.clone()),
                Node::Button { id: WRITE, label, .. } => out.push(label.clone()),
                _ => {}
            }
        }
    }
    let mut v = View::default();
    let mut shown = |two: Shown, wrote: &str| {
        let loom = Loom { on: true, judged: 9, two, wrote: wrote.into(), ..Loom::default() };
        let snap = Snap { at: 7, loom: Some(loom), ..Snap::default() };
        assert!(v.event(&Event::Pool { data: snap.encode() }));
        if wrote.is_empty() {
            v.event(&Event::Click { id: WRITE });
        }
        let mut out = Vec::new();
        texts(&v.frame().nodes, &mut out);
        out.join("\n")
    };
    let both = |seen: &str| (seen.contains(", together"), seen.contains("That model alone"));
    let seen = shown(Shown::default(), "state n = 0;\n");
    assert_eq!((both(&seen), seen.contains("node alone")), ((false, false), false), "{seen}");
    // Under way: the button says so until all are written.
    let by = "a model on Desk".to_string();
    let two = Shown { by, busy: true, pages: vec!["Goats".into()], ..Shown::default() };
    let seen = shown(two.clone(), "");
    assert!(
        seen.contains(
            "This device and a model on Desk, together\nIt showed that model a page \
         it holds first: Goats.\nWriting\n"
        ),
        "{seen}"
    );
    let part = Wrote { text: "state n".into(), tokens: 1, ms: 250, ..Wrote::default() };
    let two = Shown { both: part, ..two };
    let seen = shown(two.clone(), "state m = 0;\n");
    assert!(seen.contains("state n\nStill writing. The model wrote 1 token in 0.2 s.\n"), "{seen}");
    assert!(seen.contains("\nWriting\n") && !both(&seen).1, "{seen}");
    // Whole and run, and not right yet; then what came of it.
    let ran = "It stops when it is run: division or remainder by zero.".to_string();
    let part = Wrote { mends: 1, ran: ran.clone(), ..two.both.clone() };
    let mut two_ = Shown { both: part, ..two.clone() };
    let said = " The model wrote 1 token in 0.2 s. Once it was run, 1 piece was written anew.\n";
    let seen = shown(two_.clone(), "state m = 0;\n");
    assert!(seen.contains(&["state n\nMending it. ", &ran, said].concat()), "{seen}");
    two_.both.done = true;
    for (mends, left, what) in [
        (2, 0, "2 pieces were written anew"),
        (0, 1, "1 left out"),
        (1, 3, "1 piece was written anew and 3 left out"),
    ] {
        (two_.both.mends, two_.both.left) = (mends, left);
        let seen = shown(two_.clone(), "state m = 0;\n");
        let said = said.replace("1 piece was written anew", what);
        assert!(seen.contains(&["state n\n", &ran, &said].concat()), "{seen}");
    }
    // Done: what this device did, and what the language says of each.
    let whole = Wrote {
        text: "state n = 0;\nbutton \"One\" { n += 1; }\n".into(),
        tokens: 1234,
        ms: 61_050,
        cuts: 2,
        backs: 1,
        mends: 0,
        left: 0,
        ran: String::new(),
        done: true,
    };
    let wrong = Wrote {
        text: "button \"One\" { n += 1; }\n".into(),
        tokens: 9,
        ms: 900,
        done: true,
        ..Wrote::default()
    };
    let pages = vec!["Goats".into(), "Sheep".into()];
    let two = Shown { busy: false, both: whole, alone: wrong, pages, ..two };
    let seen = shown(two.clone(), "state m = 0;\n");
    let all = "It parses, and its names and types check. The model wrote 1,234 tokens in 61.0 s. This device \
               refused 2 tokens. It went back 1 time.\nThat model alone\n";
    let all = all.replace("It parses", "A whole program: it parses");
    assert!(
        seen.contains(&all) && seen.contains("2 pages it holds first: Goats; Sheep."),
        "{seen}"
    );
    assert!(seen.contains("It parses as a whole program. It would not run: "), "{seen}");
    assert!(seen.contains("This device's node alone\nstate m = 0;\n"), "{seen}");
    assert!(seen.contains("\nWrite\n"), "{seen}");
    // With a model near the button is another, and the one that is there no more does nothing:
    // what presses for a person asks before what is typed goes to another device.
    for (near, there, gone) in [(true, TOGETHER, WRITE), (false, WRITE, TOGETHER)] {
        let mut v = View::default();
        let pair = uiwire::pool::Pair { near, ..Default::default() };
        let loom = Some(Loom { on: true, judged: 9, pair, ..Loom::default() });
        assert!(v.event(&Event::Pool { data: Snap { loom, ..Snap::default() }.encode() }));
        let seen = |v: &mut View| {
            let (mut out, frame) = (Vec::new(), v.frame());
            texts(&frame.nodes, &mut out);
            (out.join("\n"), frame.requests)
        };
        let begin = "\u{e9}".repeat(crate::member::BEGIN / 2);
        v.event(&Event::Change { id: BEGIN, text: begin.clone(), version: 1 });
        assert!(!seen(&mut v).0.contains("goes on from less"));
        assert!(!v.event(&Event::Click { id: gone }) && seen(&mut v).1.is_empty());
        assert!(v.event(&Event::Click { id: there }));
        let what = [if near { "loom together " } else { "loom write " }, &begin].concat();
        assert_eq!(seen(&mut v).1, [uiwire::Request::Colony { what }]);
        // More than a text goes on from is said to be.
        let text = [&begin, "THE END"].concat();
        v.event(&Event::Change { id: BEGIN, text, version: 1 });
        let less = "goes on from less: this device's node from the first 200 bytes.";
        assert!(seen(&mut v).0.contains(less));
        let text = begin.repeat(10);
        v.event(&Event::Change { id: BEGIN, text, version: 1 });
        let both = "goes on from less: the model from the first 1,800 bytes of that, and this";
        assert!(seen(&mut v).0.contains(if near { both } else { less }));
    }
    // Broken off, and why; and no page to show.
    let part = Wrote { text: "state".into(), ..Wrote::default() };
    let why = "That device is gone".to_string();
    let seen = shown(Shown { both: part, why, pages: Vec::new(), ..two }, "state m = 0;\n");
    assert!(seen.contains("It broke off.") && seen.contains("It stopped: That device is gone."));
    assert!(
        seen.contains("It has no page near this one that it may show") && !both(&seen).1,
        "{seen}"
    );
}

/// A program that says the same lines over and over is ended after the first of them, where it is
/// whole; what is not held is left as it is.
#[test]
fn a_program_that_goes_round_is_ended() {
    let one = ["label", " \"Sheep: \"", " + sheep;", "\n"];
    let two = [&one[..], &["button \"+\" {", "\n", " sheep += 1;", "\n", "}", "\n"]].concat();
    for (of, n) in [(&one[..], 1), (&two[..], 1), (&one[..], 0)] {
        let words = [&["label \"Herd\";", "\n"][..n * 2], &of.repeat(40)].concat();
        let is = words[..n * 2 + of.len()].concat();
        assert_eq!(wrote(&words, true, true), (is, vec![]));
        let alone = wrote_by(&[RUN], &words, false, false).0;
        assert!(alone.len() > 100 * of.len(), "alone it goes on");
    }
    // However many blank lines come between.
    let some = [&one[..], &["\n", "\n"], &one, &one, &["\n"], &one].concat();
    assert_eq!(wrote(&some, true, true), (one.concat(), vec![]));
    // Or spaces, in the middle of a line.
    let some = |n: usize| [&one[..3], &[" "][..n], &one[3..]].concat();
    let some = [some(1), some(0), some(1)].concat();
    assert_eq!(wrote(&some, true, true), ("label \"Sheep: \" + sheep; \n".into(), vec![]));
    // Three braces that close are the same line, and are no round.
    let deep = "if sheep > 0 {\nif sheep > 1 {\nif sheep > 2 {\nlabel \"Many\";\n}\n}\n}\n";
    let words: Vec<&str> = deep.split_inclusive('\n').chain(["```"]).collect();
    assert_eq!(wrote(&words, true, true), (deep.into(), vec![]));
    // Twice is no round, nor are blank lines, nor a list's rows.
    let blank = [&one[..], &["\n"; 3], &one, &["```"]].concat();
    assert_eq!(wrote(&blank, true, true).0, blank[..blank.len() - 1].concat());
    let twice = [&one.repeat(2)[..], &["```"]].concat();
    assert_eq!(wrote(&twice, true, true).0, one.concat().repeat(2));
    let list = "state l = [\n  0,\n  0,\n  0,\n  0,\n  1,\n];\n";
    let words: Vec<&str> = list.split_inclusive('\n').chain(["```"]).collect();
    assert_eq!(wrote(&words, true, true).0, list);
    // What it is ended at is compiled as any program is: a name that is wrong is written otherwise.
    let wrong = ["label", " \"\" +", " goats| sheep", ";", "\n"];
    let (text, cuts) = wrote(&wrong.repeat(5), true, true);
    assert_eq!((&*text, cuts.first()), ("label \"\" + sheep;\n", Some(&(2, 201))), "{cuts:?}");
}

/// Blank space is not gone on with for ever: what is whole ends there, and in the middle of a
/// block the likeliest that is not blank is written.
#[test]
fn blank_space_ends() {
    let one = ["label", " \"Sheep: \"", " + sheep;", "\n"];
    for (blank, stay) in [("\n", 3), (" ", 3), ("\n\n\n\n\n\n", 3), ("\r\n", 3)] {
        let words = [&one[..], &[blank; 300]].concat();
        let is = [&one.concat(), &*blank.repeat(stay)].concat();
        assert_eq!(wrote(&words, true, true), (is, vec![]), "{blank:?}");
        assert!(wrote_by(&[RUN], &words, false, false).0.len() > 300, "alone it goes on");
    }
    let open = ["button \"+\"", " {", " sheep += 1;"];
    for blank in ["\n", " "] {
        let other = String::leak([blank, "| }"].concat());
        let words = [&open[..], &[blank; 4], &[&*other], &["\n", "```"]].concat();
        let (text, cuts) = wrote(&words, true, true);
        assert_eq!(text, [&*open.concat(), &blank.repeat(4), " }\n"].concat());
        assert_eq!(cuts.len(), 1, "{cuts:?}");
    }
}
