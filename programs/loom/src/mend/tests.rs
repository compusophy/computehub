use super::*;

const COUNTER: &str = "// A counter.\nstate n = 0;\n";

#[test]
fn a_right_program_is_left_as_it_is() {
    let text = [COUNTER, "label \"\" + n;\nbutton \"+\" { n += 1; }\n"].concat();
    let mut mend = Mend::new(&text, COUNTER.len());
    assert_eq!((mend.next(), mend.wrong(), mend.text()), (None, None, &*text));
}

#[test]
fn what_nothing_reads_is_said() {
    let text = "state a = 0; state b = [0; 3]; state c = 0; fn f() -> int { return c; }\n\
                every 100 { a += 1; b[0] = a; b = [0; 3]; } label \"x\";";
    assert_eq!(unread(text), ["c", "f"]);
    let text = "state a = 0; fn f() -> int { return a; } fn g() -> int { return f(); } label \"\";";
    assert_eq!(unread(text), ["a", "f", "g"]);
    assert_eq!(unread("state a = 0; button \"a\" { a = 1; } // a\n label \"a\";"), ["a"]);
}

#[test]
fn a_statement_is_found_whole() {
    let text = "state l = [0; 3];\nfn f(i: int) -> int {\n  if i > 2 { return 0; } else if i == 1 \
                { l[i] = 2; } else { l[0] = 1; }\n  return l[i];\n}\nlabel \"\" + f(1);\n";
    let is = |of: &str| {
        let p = within(text, text.find(of).unwrap()).unwrap();
        (&text[p.from..p.to], p.deep)
    };
    assert_eq!(is("[0; 3]"), ("state l = [0; 3];", 0));
    // (One that does not begin its line is written anew with what it is in.)
    assert_eq!(is("i] = 2").1, 1);
    assert_eq!(is("l[i];"), ("return l[i];", 1));
    assert!(is("i == 1").0.starts_with("if i > 2") && is("i == 1").0.ends_with("l[0] = 1; }"));
    assert!(is("f(i: int").0.starts_with("fn f") && is("f(i: int").0.ends_with("l[i];\n}"));
    for (piece, end) in [
        ("push(l, i);", Some(11)),
        ("push(l, [1; 2][0]", None),
        ("if a { b(); }", None),
        ("if a { b(); }\nels", None),
        ("if a { b(); } else", None),
        ("if a { b(); } else { c(); }\n l", Some(27)),
        ("}\n", Some(0)),
        ("// Only then.\n  a = 1;", Some(22)),
    ] {
        assert_eq!(whole(piece), end, "{piece}");
    }
}

/// What a model would write next, said to a program being mended until it asks no more: each is
/// what `answers` has for the end of what it is asked to go on from.
fn mend(text: &str, begun: usize, answers: &[(&str, usize, &str)]) -> Mend {
    let (mut mend, mut left) = (Mend::new(text, begun), answers.iter());
    while let Some(ask) = mend.next() {
        let Some((end, way, piece)) = left.next() else {
            panic!("asked for more: way {} of\n{}", ask.way, ask.begin)
        };
        assert!(ask.begin.ends_with(end), "{end:?} is not how this ends:\n{}", ask.begin);
        assert_eq!(ask.way, *way, "{end:?}");
        mend.wrote(&ask, piece);
    }
    assert_eq!(left.next(), None, "asked for less");
    mend
}

#[test]
fn a_statement_that_stops_is_written_anew() {
    let begin = "state l = [0; 0];\nfn add(i: int) {\n";
    let text = [begin, "  l[len(l)] = i;\n}\nlabel \"\" + len(l);\nbutton \"+\" { add(1); }\n"];
    let text = text.concat();
    let note = "{\n  // Only if there is one (index 0 is outside l, which has 0 items):\n  ";
    // The likeliest is as it was; without the comment it is not.
    let mended = mend(
        &text,
        begin.len(),
        &[(note, 0, "l[len(l)] = i;"), ("fn add(i: int) {\n  ", 1, "push(l, i);")],
    );
    assert_eq!(mended.text(), text.replace("l[len(l)] = i;", "push(l, i);"));
    assert_eq!((mended.wrong(), mended.tries, mended.helped), (None, 2, 1));
    // What makes sure of it may go before what stood there, and that is kept.
    let text = "state l = [0; 0];\nbutton \"a\" {\n  l[0] = 1;\n}\nlabel \"\" + len(l);\n";
    let mended = mend(text, 18, &[("items):\n  ", 0, "if len(l) == 0 { return; }")]);
    assert_eq!(
        mended.text(),
        text.replace("  l[0] = 1;", "  if len(l) == 0 { return; }\n  l[0] = 1;")
    );
    // What no way helps is left out.
    let at = "\"a\" {\n  ";
    let none = [("items):\n  ", 0, ""), (at, 1, ""), ("items):\n  ", 1, ""), (at, 2, "")];
    let mended = mend(text, 18, &none);
    assert_eq!(mended.text(), text.replace("l[0] = 1;", ""));
    assert_eq!((mended.tries, mended.helped, mended.left), (4, 0, 1));
}

#[test]
fn what_is_divided_by_is_named() {
    let of = |line: &str| {
        let text = ["state n = 0;\nfn f(k: int) -> int { return n * k; }\n", line, "\n"].concat();
        let Some(Wrong::At { ran: true, why, .. }) = wrong(&text) else { panic!("{text}") };
        let ask = Mend::new(&text, 0).next().unwrap().begin;
        let is = why.strip_suffix(" zero").unwrap();
        assert!(ask.ends_with(&["// Only if ", is, " not zero:\n"].concat()), "{ask}");
        is.to_string()
    };
    assert_eq!(of("label \"\" + 9 / n;"), "n is");
    assert_eq!(of("label \"\" + (1 + 2) / (f(3) * 12);"), "f(3) * 12 is");
    assert_eq!(of("label \"\" + (8 / (1 + 1)) % f(n + 2) + 1;"), "f(n + 2) is");
    assert_eq!(of("label \"\" + 7 / 1 / n * 3;"), "n is");
    assert_eq!(of("label \"\" + 7 / ((n + 1) * (n + 0));"), "(n + 1) * (n + 0) is");
}

#[test]
fn what_was_begun_is_mended_where_it_is_called() {
    let begin = "state l = [0; 0];\nfn at(i: int) -> int { return l[i]; }\n\
                 fn next(i: int) -> int { return at(i + 1); }\n";
    let text = [begin, "label \"L\";\nlabel \"\" + next(0);\n"].concat();
    let end = "label \"L\";\n// Only if there is one (index 1 is outside l, which has 0 items):\n";
    let mended = mend(&text, begin.len(), &[(end, 0, "if len(l) > 1 { label \"\" + next(0); }")]);
    let was = "label \"\" + next(0);";
    assert_eq!(mended.text(), text.replace(was, &["if len(l) > 1 { ", was, " }"].concat()));
    // Nothing that was written calls it: there is nothing to ask for.
    let begin = "state l = [0; 0];\nlabel \"\" + l[0];\n";
    let mended = mend(&[begin, "label \"L\";\n"].concat(), begin.len(), &[]);
    assert!(matches!(mended.wrong(), Some(Wrong::At { ran: true, .. })) && mended.tries == 0);
}

#[test]
fn a_name_that_is_missing_is_declared() {
    let begin = "// Goats.\nstate a = 1; // One.\n\nlabel \"\" + a;\n";
    let text =
        [begin, "canvas 20, 20, scene();\nbutton \"+\" { b = twice(a); }\nlabel \"\" + b;\n"];
    let text = text.concat();
    let mended = mend(
        &text,
        begin.len(),
        &[
            ("// Used below: canvas 20, 20, scene();\nfn scene() ", 0, "{ rect(0, 0, a, 9, 1); }"),
            (
                "state a = 1; // One.\n// Used below: button \"+\" { b = twice(a); }\nstate b =",
                0,
                " \"\";",
            ),
            ("{ b = twice(a); }\nfn twice(", 0, "n: int) -> int { return m; "),
            ("{ b = twice(a); }\nfn twice(", 1, "n: int) -> string { return \"\" + n; }"),
        ],
    );
    let is = "// Goats.\nstate a = 1; // One.\nstate b = \"\";\n\nlabel \"\" + a;\n\
              fn scene() { rect(0, 0, a, 9, 1); }\ncanvas 20, 20, scene();\n\
              fn twice(n: int) -> string { return \"\" + n; }\nbutton \"+\" { b = twice(a); }\n\
              label \"\" + b;\n";
    assert_eq!((mended.text(), mended.wrong()), (is, None));
}

#[test]
fn what_shows_nothing_or_is_not_used_goes_on() {
    let begin = "state n = 0;\nfn half() -> int { return n / 2; }\n";
    let mended = mend(
        begin,
        begin.len(),
        &[
            ("}\n\n// What it shows:\nlabel", 0, " \"\" + n;\n"),
            ("n;\n\n// Not used yet: half.\n", 0, "label \"\" + half();\n"),
        ],
    );
    assert_eq!(
        (mended.text(), mended.wrong()),
        (&*[begin, "\nlabel \"\" + n;\n\nlabel \"\" + half();\n"].concat(), None)
    );
    // Asked once for that and no more, and nothing is taken that does not help.
    let text = [begin, "label \"\" + n;\n"].concat();
    let none = [("half.\n", 0, "label \"half\";\n")];
    assert_eq!(mend(&text, begin.len(), &none).text(), text);
}

#[test]
fn what_is_declared_twice_goes() {
    let text = "state n = 0;\nfn f() { n += 1; }\nfn f() { n += 2; }\nlabel \"\" + n;\n\
                button \"+\" { f(); }\n";
    let mended = mend(text, 13, &[]);
    assert_eq!((mended.text(), mended.wrong()), (&*text.replace("fn f() { n += 2; }", ""), None));
    assert_eq!((mended.tries, mended.helped, mended.left), (0, 0, 1), "nothing was written anew");
    // However often it was said; and no more than so many times.
    let of =
        |n: usize| ["state n = 0;\n", &"state n = 1;\n".repeat(n), "label \"\" + n;\n"].concat();
    let mended = mend(&of(3), 13, &[]);
    assert_eq!((mended.text(), mended.left), ("state n = 0;\n\n\n\nlabel \"\" + n;\n", 3));
    let mut many = Mend::new(&of(99), 13);
    assert!(many.next().is_some() && many.left == TRIES);
}

/// A state named x, where a canvas is tapped, is no name declared twice: the canvas stays, and the
/// model is asked.
#[test]
fn a_name_that_is_taken_costs_no_canvas() {
    let begin = "// Move the dot.\nstate x = 5;\nlabel \"Tap to move\";\n";
    let text =
        [begin, "canvas 40, 40, draw() { x = 3; }\nfn draw() { circle(x, 9, 3, 2); }\n"].concat();
    let mut mend = Mend::new(&text, begin.len());
    let ask = mend.next().unwrap();
    assert!(ask.begin.contains("// Not canvas 40, 40, draw() { x = 3; } (x is taken here"));
    assert_eq!((mend.text(), mend.left), (&*text, 0));
}

/// A program that takes long to run is run a few times and no more.
#[test]
fn a_slow_program_is_not_mended_for_ever() {
    let text = "state n = 0;\nfn f() -> int { return n; }\nevery 10 { repeat 90000 { n += 1; } }\n\
                label \"\" + n;\n";
    let mut mend = Mend::new(text, 0);
    assert_eq!(mend.wrong(), Some(&lacks(&["f"], &[])));
    let mut asked = 0;
    while let Some(ask) = mend.next() {
        mend.wrote(&ask, "label \"\" + n;\n");
        asked += 1;
    }
    assert!(asked < 3 && mend.spent < SPENT + 2 * 3 * 21_000_000, "{asked} {}", mend.spent);
}

/// Blanks at the end of what a person typed are theirs: what is written comes after them.
#[test]
fn blanks_that_were_typed_stay() {
    let begin = "state n = 0;\nfn half() -> int { return n / 2; }\n";
    for (blanks, gap) in
        [("", "\n"), ("\n", ""), ("\n\n\n", ""), ("\n   \n    ", "\n\n"), ("  ", "\n\n")]
    {
        let begin = [begin, blanks].concat();
        let shows = "\u{1f410}\u{1f410}\u{1f410}\u{1f410}";
        let mended = mend(
            &begin,
            begin.len(),
            &[
                (
                    &[&*begin, gap, "// What it shows:\nlabel"].concat(),
                    0,
                    &[" \"", shows, "\" + n;"].concat(),
                ),
                ("n;\n\n// Not used yet: half.\n", 0, ""),
            ],
        );
        assert_eq!(mended.text(), [&*begin, gap, "label \"", shows, "\" + n;\n"].concat());
    }
}

/// A program that parses is never given up for one that does not, whatever that would show.
#[test]
fn a_blank_program_does_not_become_a_broken_one() {
    let text = "state n = 0;\nfn half() -> int { return n / 2; }\n";
    let broken = ("label", 0, " \"a\";\nlabel (");
    let mended =
        mend(text, text.len(), &[broken, ("label", 1, ""), ("label", 2, "("), ("label", 3, "")]);
    assert_eq!((mended.text(), mended.wrong()), (text, Some(&Wrong::Blank)));
}

/// A state goes where the language has one: after the last, a saved one too, on its line or not;
/// or before all else.
#[test]
fn a_missing_state_goes_where_states_are() {
    let used = "\nlabel \"\" + k;\n";
    for (before, after) in [
        ("// Best.\nsaved state best = 0;\n", "label \"\" + best;"),
        ("state n = 0;", " label \"\" + n;"),
        ("state n = 0; // One.\n", "label \"\" + n;"),
        ("// None.\n", "label \"a\";"),
        ("", "label \"a\";"),
    ] {
        let begin = [before, after].concat();
        let mended = mend(&[&begin, used].concat(), begin.len(), &[("\nstate k =", 0, " 0;")]);
        let gap = if before.is_empty() || before.ends_with('\n') { "" } else { "\n" };
        assert_eq!(mended.text(), [before, gap, "state k = 0;\n", after, used].concat());
        assert_eq!(mended.wrong(), None);
    }
}

/// What is wrong in what was begun is mended where it is called, not where a function that calls
/// it is declared.
#[test]
fn a_call_is_no_declaration() {
    let begin = "state l = [0; 0];\nfn at(i: int) -> int { return l[i]; }\n";
    let next =
        "fn next(i: int) -> int {\n  let j = i + 1;\n  return at(j);\n}\nlabel \"\" + next(0);\n";
    let text = [begin, next].concat();
    assert_eq!(called(&text, "at", begin.len()), text.find("at(j)"));
    assert_eq!(called(&text, "at", text.find("label").unwrap()), text.find("next(0)"));
    assert_eq!(called(&text, "l", 0), None);
}

/// What another device may send, however long, holds this one up for no more than a moment.
#[test]
fn a_long_program_is_looked_through_at_once_or_not_at_all() {
    let line =
        |i: usize| ["fn f", &i.to_string(), "() { f", &(i + 1).to_string(), "(); }\n"].concat();
    let long = |n: usize| {
        (0..n).map(line).chain(["label \"a\";\nfn f".into(), n.to_string(), "() {}\n".into()])
    };
    let (some, more): (String, String) = (long(200).collect(), long(4000).collect());
    let began = std::time::Instant::now();
    assert!(some.len() < LONG && unread(&some).len() == 201);
    let mut mend = Mend::new(&more, 0);
    assert!(more.len() > 10 * LONG && mend.next().is_none() && mend.wrong().is_none());
    let twice = |n: usize| Mend::new(&"state a=0;".repeat(n), 0);
    let (mut mend, mut longer) = (twice(LONG / 10), twice(LONG / 10 + 1));
    mend.next();
    assert_eq!((longer.next(), longer.left), (None, 0), "nor is anything of it left out");
    assert!(mend.left <= TRIES && began.elapsed().as_secs() < 10, "{:?}", began.elapsed());
}

/// Whatever a model writes, a program is asked for a bounded number of times, comes no less far,
/// and keeps what was begun.
#[test]
fn it_ends_and_never_does_worse() {
    let begin = "state l = [0; 2];\nfn f(i: int) -> int { return l[i]; }\n";
    let ends = [
        "label \"\" + f(5);\n",
        "label g(2);\nlabel h;\n",
        "",
        "fn f() {}\nfn f() {}\n",
        "every 100 { l[f(0)] += 1; }\nlabel \"\" + l[0] + k;\n",
        "label \"\" + f(0) + 1 / l[0];\nbutton \"b\" { let q = 1; let q = 2; }\n",
        "label \"",
        "canvas 9, 9, s(1);\n",
    ];
    let pieces = [
        "",
        "}",
        ";",
        " = 0;",
        ") -> int { return 1; }",
        "label \"\" + f(1);",
        "l[9] = 1;",
        "// \u{1f410}",
        "let q = f(1);",
        "fn g(n: int) -> int { return n; }",
        "\u{e9}",
        "() {",
    ];
    for end in ends {
        for turn in 0..pieces.len() {
            let text = [begin, end].concat();
            let mut mend = Mend::new(&text, begin.len());
            let mut far = came(&text, &wrong(&text));
            while let Some(ask) = mend.next() {
                let was = mend.text().to_string();
                assert!(ask.begin.len() <= was.len() + 2 * LINE + WHY + 64, "{}", ask.begin);
                mend.wrote(&ask, pieces[(turn + mend.tries as usize * 5) % pieces.len()]);
                let now = came(mend.text(), &wrong(mend.text()));
                assert!(now >= far, "{was}\nbecame\n{}", mend.text());
                assert_eq!(mend.wrong(), wrong(mend.text()).as_ref());
                far = now;
            }
            assert!(mend.tries <= TRIES && mend.next().is_none());
            assert!(mend.text().contains("fn f(i: int) -> int { return l[i]; }"));
        }
    }
}

fn lacks(unread: &[&str], unsaid: &[&str]) -> Wrong {
    let all = |names: &[&str]| names.iter().map(|s| s.to_string()).collect();
    Wrong::Lacks { unread: all(unread), unsaid: all(unsaid) }
}

#[test]
fn what_was_asked_to_show_and_is_not_said_is_known() {
    let ask = "// A timer: it says Ready until it starts; a button labelled Start begins it,\n\
               // and Stop ends it. Then a label shows Length: N s (like Goat), or for example\n\
               // Nine. Ada likes it; Ben too, who says NAME and Now.\n";
    let of = |rest: &str| unsaid(&[ask, rest].concat()).join(" ");
    assert_eq!(of(""), "Ready Start Stop Length Now");
    assert_eq!(of("// Ready\nlabel \"READY to Start\"; label \"length: \" + 1;\n"), "Stop Now");
    // (Nothing is asked where the program begins, nor after it has.)
    assert!(unsaid("state a = 1; // It says Goat.\nlabel \"\" + a;\n").is_empty());
    assert!(unsaid("").is_empty() && unsaid("// It says \u{c9}t\u{e9} \u{1f410}Goat").len() < 2);
    let text = "// It says Ready and Apart: N.\nstate n = 0;\nstate b = 0;\nlabel \"\" + n;\n";
    let wrong = wrong(text).unwrap();
    assert_eq!(wrong, lacks(&["b"], &["Ready", "Apart"]));
    assert_eq!(says(Some(&wrong)), "It runs. Nothing in it uses b. It never says Ready, Apart.");
    let ask = Mend::new(text, 40).next().unwrap().begin;
    assert!(ask.ends_with("\n\n// Not used yet: b. Not shown yet: Ready, Apart.\n"), "{ask}");
}

/// A model that knows no other way writes nothing, or a comment: that takes nothing out.
#[test]
fn nothing_written_takes_nothing_out() {
    let begin = "state n = 0;\nlabel \"\" + n;\n";
    for wrong in ["label \"\" + 1 / n;\n", "state m = 0;\nlabel \"More\";\n"] {
        for piece in ["", " \n", "// No.\n"] {
            let mut mend = Mend::new(&[begin, wrong].concat(), begin.len());
            let ask = mend.next().unwrap();
            mend.wrote(&ask, piece);
            while let Some(ask) = Some(mend.next()).flatten().filter(|_| mend.left == 0) {
                assert_eq!((mend.text(), mend.helped), (&*[begin, wrong].concat(), 0), "{piece:?}");
                mend.wrote(&ask, piece);
            }
            assert_eq!(mend.helped, 0);
        }
    }
}

/// Two models at one program: each goes through its own ways, what is written for a program that has
/// changed since is let go, and nothing is left out while one is at it.
#[test]
fn many_mend_one_program() {
    let begin = "state n = 0;\n";
    let text = [begin, "label \"\" + (n + k);\nlabel \"\" + z;\n"].concat();
    let mut mend = Mend::with(2, &text, begin.len());
    let (a, b) = (mend.next_for(0).unwrap(), mend.next_for(1).unwrap());
    assert_eq!((a.way, b.way, &a.begin, mend.out()), (0, 0, &b.begin, 2), "each its likeliest");
    let c = mend.next_for(0).unwrap();
    assert_eq!((c.way, mend.next_for(2)), (1, None), "another device with the first's model");
    // One of no use, one that will not come (another device may write that way), and one that helps.
    mend.wrote(&b, " (;");
    mend.lost(&a);
    let again = mend.next_for(0).unwrap();
    assert_eq!((&again, mend.out(), mend.tries), (&a, 2, 3));
    mend.wrote(&again, "");
    mend.wrote(&c, " 1;");
    let farther = [begin, "state k = 1;\nlabel \"\" + (n + k);\nlabel \"\" + z;\n"].concat();
    assert_eq!((mend.text(), mend.out(), mend.helped), (&*farther, 0, 1));
    // The next wrong: what was asked for before is of no more use.
    let (d, e) = (mend.next_for(0).unwrap(), mend.next_for(1).unwrap());
    assert!(!mend.is_for(&a) && mend.is_for(&d) && d.way == 0 && e.way == 0);
    mend.wrote(&a, " 1;");
    mend.lost(&b);
    assert_eq!((mend.text(), mend.out()), (&*farther, 2));
    // The first's ways are all tried; the second is at one yet, and has more.
    mend.wrote(&d, "");
    (0..3).for_each(|_| {
        let ask = mend.next_for(0).unwrap();
        mend.wrote(&ask, "");
    });
    assert_eq!((mend.next_for(0), mend.out(), mend.left), (None, 1, 0));
    let mut other = mend.clone();
    other.gone(1);
    other.lost(&e);
    assert_eq!((other.next_for(0), other.left), (None, 1), "it has more, and is not here");
    mend.wrote(&e, "");
    assert_eq!((mend.next_for(0), mend.left), (None, 0), "the second has three yet");
    let last: Vec<Ask> = (0..3).map(|_| mend.next_for(1).unwrap()).collect();
    last[..2].iter().for_each(|ask| mend.wrote(ask, ""));
    assert_eq!(
        (mend.next_for(0), mend.next_for(1), mend.left),
        (None, None, 0),
        "its last may help"
    );
    mend.wrote(&last[2], "");
    let ask = mend.next_for(0);
    assert_eq!((ask, mend.left, mend.wrong()), (None, 1, None), "left out, once none is at it");
    assert_eq!(mend.text(), [begin, "state k = 1;\nlabel \"\" + (n + k);\n\n"].concat());
}

/// What others wrote waits for the likeliest way of the model that wrote the program, and is taken
/// if that is of no use, or not to come.
#[test]
fn the_firsts_likeliest_way_is_waited_for() {
    let begin = "// A counter.\nstate n = 0;\nbutton \"+\" { n += 1; }\n";
    let of = |line: &str| [begin, "\n", line, "\n"].concat();
    let (right, poor) = ("label \"\" + n;", "label \"\" + n * 0;");
    for (first, is) in
        [(Some(right), right), (Some("label (;"), poor), (Some(""), poor), (None, poor)]
    {
        let mut mend = Mend::with(3, begin, begin.len());
        let asks: Vec<Ask> = (0..3).map(|kind| mend.next_for(kind).unwrap()).collect();
        mend.wrote(&asks[1], poor);
        mend.wrote(&asks[2], "label \"\" + (n - n);");
        assert_eq!((mend.text(), mend.helped, mend.out()), (begin, 0, 1), "it waits");
        assert_eq!((mend.next_for(1), mend.next_for(2)), (None, None), "and none tries more");
        match first {
            Some(piece) => mend.wrote(&asks[0], piece),
            None => mend.lost(&asks[0]),
        }
        assert_eq!((mend.text(), mend.helped, mend.out()), (&*of(is), 1, 0), "{first:?}");
        // Whose piece it is: the first's, or the one held back for it, which came before.
        let by = if is == right { 0 } else { 1 };
        assert_eq!(mend.by, Some(by), "{first:?}");
    }
    // Where the first is gone, the next is the one that wrote it.
    let mut mend = Mend::with(3, begin, begin.len());
    mend.gone(0);
    let (a, b) = (mend.next_for(1).unwrap(), mend.next_for(2).unwrap());
    mend.wrote(&b, poor);
    assert_eq!(mend.text(), begin);
    mend.wrote(&a, right);
    assert_eq!(mend.text(), of(right));
    // Meanwhile no other way is asked for, though each has more.
    let text = "state n = 0;\nlabel \"\" + (n + k);\n";
    let mut mend = Mend::with(2, text, 13);
    let (a, b) = (mend.next_for(0).unwrap(), mend.next_for(1).unwrap());
    mend.wrote(&b, " 0;");
    assert_eq!((mend.next_for(0), mend.next_for(1), mend.text()), (None, None, text));
    mend.wrote(&a, " 1;");
    assert_eq!(mend.text(), "state n = 0;\nstate k = 1;\nlabel \"\" + (n + k);\n");
    // Where what another wrote comes farther than the first's, that is taken.
    let text = "state a = 0;\nstate b = 0;\nlabel \"x\";\n";
    let mut mend = Mend::with(2, text, text.len());
    let (a, b) = (mend.next_for(0).unwrap(), mend.next_for(1).unwrap());
    mend.wrote(&b, "label \"\" + (a + b);");
    mend.wrote(&a, "label \"\" + a;");
    assert_eq!((mend.text(), mend.wrong()), (&*[text, "\nlabel \"\" + (a + b);\n"].concat(), None));
}

/// However many models are of no use, the first is asked as often as alone.
#[test]
fn many_take_no_try_from_the_first() {
    let begin = "state n = 0;\nstate l = [0; 0];\nstate t = 0;\n";
    let slow =
        "every 10 {\n  t += 1;\n  repeat 8000 { n += 1; }\n  if t > 290 {\n    l[0] = 1;\n  }\n}\n";
    let text = [begin, slow, "label \"\" + n;\n"].concat();
    let asked = |kinds: usize| {
        let (mut mend, mut n) = (Mend::with(kinds, &text, begin.len()), 0);
        loop {
            let asks: Vec<Ask> = (0..kinds).filter_map(|k| mend.next_for(k)).collect();
            if asks.is_empty() {
                return n;
            }
            n += asks.iter().filter(|a| a.kind == 0).count();
            asks.iter().rev().for_each(|a| mend.wrote(a, "l[0] = 2;"));
        }
    };
    let alone = asked(1);
    assert!(alone > 1 && asked(3) >= alone, "{alone} alone, {} beside two", asked(3));
}

/// A right program that the ask's words are not all in is not given up for a line that has them.
#[test]
fn what_works_is_not_written_anew() {
    let begin = "// A timer: a label says Ready until it starts.\n";
    let text = "state n = 10;\nbutton \"Start\" { n -= 1; }\nlabel \"\" + n;\n";
    let text = [begin, text].concat();
    let mut mend = Mend::new(&text, begin.len());
    let ask = mend.next().unwrap();
    assert!(ask.begin.starts_with(&text) && ask.begin.ends_with("// Not shown yet: Ready.\n"));
    mend.wrote(&ask, "");
    assert_eq!((mend.next(), mend.text(), mend.left), (None, &*text, 0));
    // Nor is one that compiles for one that does not, though that has something to show.
    let mut mend = Mend::new("state n = 0;\n", 13);
    let ask = mend.next().unwrap();
    mend.wrote(&ask, " \"\" + k;");
    assert_eq!((mend.text(), mend.helped), ("state n = 0;\n", 0));
}

/// What makes a program too long to be looked through is not known to help.
#[test]
fn too_long_is_not_right() {
    let begin = "state n = 0;\nfn f() -> int { return n; }\n";
    let text = [begin, &"label \"goats and goats and goats\";\n".repeat(150)].concat();
    let mut mend = Mend::new(&text, begin.len());
    let ask = mend.next().unwrap();
    mend.wrote(&ask, &"label \"no use at all, no use at all\";\n".repeat(30));
    assert_eq!((mend.text(), mend.helped), (&*text, 0));
}

#[test]
fn one_name_for_two_is_read_if_either_is() {
    let text = "state n = 0;\nfn n() -> int { return 1; }\nlabel \"\" + (n + n());\n";
    assert!(applang::compile(text).is_err() || unread(text).is_empty(), "{:?}", unread(text));
}

/// The last way of all, given back by a device that left, is tried before anything is left out.
#[test]
fn a_way_given_back_comes_before_leaving_out() {
    let text = "state n = 0;\nlabel \"\" + n;\nlabel \"\" + (n + k);\n";
    let mut mend = Mend::new(text, 13);
    let asks: Vec<Ask> = (0..EACH).map(|_| mend.next().unwrap()).collect();
    asks[1..].iter().for_each(|ask| mend.wrote(ask, ""));
    mend.lost(&asks[0]);
    assert_eq!((mend.next().as_ref(), mend.left), (Some(&asks[0]), 0));
    mend.wrote(&asks[0], "");
    assert_eq!((mend.next(), mend.left), (None, 1));
}
