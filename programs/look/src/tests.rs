use crate::{Code, Expr, Look, Machine, codes};

/// A small, seeded source of draws below a number.
fn dice(seed: u64) -> impl FnMut(usize) -> usize {
    let mut s = seed;
    move |n| {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((s >> 33) as usize) % n.max(1)
    }
}

const TEXT: &[u8] = b"fn shove(c: int) {\n  let n = 1;\n  while n < 4 && shelf[n * 5 + c] != 0 { n += 1; }\n  \
if n == 4 { hand += shelf[15 + c] == 5 ? 5 : 1; }\n}\n\nlabel \"Penny Falls\";\nlabel \"Coins: \" + hand;\n";

/// Every sight of `look` along `text`, and its registers after the last byte.
fn sights(look: &Look, text: &[u8]) -> (Vec<u64>, Vec<u64>) {
    let code = Code::new(look);
    let mut m = Machine::new(&code);
    let mut out = Vec::new();
    for at in 0..text.len() {
        out.push(m.sight(text, at));
        m.step(text, at);
    }
    (out, (0..look.regs.len()).map(|r| m.reg(r)).collect())
}

#[test]
fn a_look_reads_back_as_it_is_written() {
    let mut texts: Vec<String> = Look::known().iter().map(Look::text).collect();
    assert_eq!(texts.len(), 12, "every known look parses");
    texts.extend(
        [
            "a = a - (b - 1) - 2; see a * (a + 1), !(a == 3), !a == 3 @here",
            "q = (nl ? 1 : 2) ? (q ? 1 : 2) : q ? 3 : 4; see q & 255 | q >> 8 ^ 3, (q | 1) & 2 @tape",
            "k = b == '\\'' || back(1) != '\\\\' || b == 200 || b == '\\n' && k == 39; see k @tape",
            "w = upper(back(2)) ? min(w, 9) : max(mix(w, b), digit); see back(w), wordy(back(1)) @tape",
            "see back(1) @tape",
        ]
        .map(String::from),
    );
    for text in &texts {
        let look = Look::parse(text).unwrap_or_else(|e| panic!("{}", e.render(text)));
        assert_eq!(&look.text(), text, "one look, one text");
        assert!(look.fits());
    }
    // A register every device knows needs no rule: the look written holds it, and those its
    // rule reads; one given a rule here is this look's own.
    let known = Look::parse("see prev, min(ind, 31) @here").unwrap();
    assert_eq!(
        known.text(),
        "word = wordy ? mix(word, b) : 0; prev = !wordy && word ? word : prev; \
         col = nl ? 0 : col + 1; ind = nl ? 0 : ind == col && b == ' ' ? ind + 1 : ind; \
         see prev, min(ind, 31) @here"
    );
    assert_eq!(Look::parse(&known.text()).unwrap(), known);
    let own = Look::parse("word = b; see prev @tape").unwrap();
    assert_eq!(own.text(), "prev = !wordy && word ? word : prev; word = b; see prev @tape");
    assert!(crate::KNOWN.iter().all(|k| Look::parse(&format!("see {} @tape", k.0)).is_ok()));
    // Written loosely, it is the same look: new lines, comments, brackets that say nothing.
    let loose = "# the word\nword = (wordy) ? mix(word, (b)) : 0\n\nsee word@tape;";
    let look = Look::parse(loose).unwrap();
    assert_eq!(look.text(), "word = wordy ? mix(word, b) : 0; see word @tape");
    // A rule may read a register whose own rule comes later.
    let look = Look::parse("a = z + 1; z = a; see z @tape").unwrap();
    assert_eq!(
        look.regs[0].1,
        Expr::Bin(crate::Op::Add, Box::new(Expr::Reg(1)), Box::new(Expr::Num(1)))
    );
}

#[test]
fn every_failure_has_its_code_and_its_place() {
    let cases: [(&str, u16, usize); 20] = [
        ("a = 1 $ 2; see a @tape", codes::UNEXPECTED_CHAR, 6),
        ("a = 99999999999999999999; see a @tape", codes::BAD_NUMBER, 4),
        ("a = b == 'ab'; see a @tape", codes::BAD_CHAR, 9),
        ("a = b == '; see a @tape", codes::BAD_CHAR, 9),
        ("a = ; see a @tape", codes::UNEXPECTED_TOKEN, 4),
        ("a = 1 2; see a @tape", codes::UNEXPECTED_TOKEN, 6),
        ("a = (1; see a @tape", codes::UNEXPECTED_TOKEN, 6),
        ("a = 1 == 2 == 3; see a @tape", codes::UNEXPECTED_TOKEN, 11),
        ("a = 1; see a @there", codes::UNEXPECTED_TOKEN, 14),
        ("a = 1; see a", codes::UNEXPECTED_TOKEN, 12),
        ("a = zed; see a @tape", codes::UNKNOWN_NAME, 4),
        ("a = sin(1); see a @tape", codes::UNKNOWN_NAME, 4),
        ("a = 1; a = 2; see a @tape", codes::BAD_REGISTER, 7),
        ("nl = 1; see nl @tape", codes::BAD_REGISTER, 0),
        ("a = min(1); see a @tape", codes::BAD_CALL, 4),
        ("a = 1; see a + b @tape", codes::SEES_AHEAD, 15),
        ("see word + b @tape", codes::SEES_AHEAD, 11),
        ("see prev, depht @tape", codes::UNKNOWN_NAME, 10),
        ("a = 1; see wordy @tape", codes::SEES_AHEAD, 11),
        ("a = 1", codes::BAD_SEE, 5),
    ];
    for (src, code, at) in cases {
        let diag = Look::parse(src).expect_err(src);
        assert_eq!(
            (diag.code, diag.span.map(|s| s.start)),
            (Some(code), Some(at)),
            "{src}: {diag}"
        );
    }
    let twice = Look::parse("a = 1; see a @tape; see a @here").unwrap_err();
    assert_eq!(twice.code, Some(codes::BAD_SEE));
    let deep = format!("a = {}1{}; see a @tape", "(".repeat(200), ")".repeat(200));
    assert_eq!(Look::parse(&deep).unwrap_err().code, Some(codes::TOO_DEEP));
    // Past a limit: registers, things seen, nodes, bytes.
    let regs: String = (0..13).map(|i| format!("r{i} = 1; ")).collect();
    let nodes = format!("a = {}1; see a @tape", "1 + ".repeat(90));
    let long = format!("a = {}; see a @tape", ["18446744073709551615"; 30].join(" + "));
    for src in [format!("{regs}see r0 @tape"), "a = 1; see a, 1, 2, 3, 4 @tape".into(), nodes, long]
    {
        assert_eq!(Look::parse(&src).unwrap_err().code, Some(codes::TOO_BIG), "{src}");
    }
}

#[test]
fn every_register_changes_at_once_and_starts_at_nothing() {
    // `was` takes what `n` held before this byte, not after.
    let look = Look::parse("n = n + 1; was = n; x = b; see n, was @tape").unwrap();
    assert_eq!(sights(&look, b"abc").1, [3, 2, u64::from(b'c')]);
    // The word being written and the one before it, as hashes: equal words, equal numbers.
    let look = Look::parse(
        "word = wordy ? mix(word, b) : 0; prev = !wordy && word ? word : prev; see prev, word @tape",
    )
    .unwrap();
    let (of_a, regs_a) = sights(&look, b"let n = 1; let n");
    let (_, regs_b) = sights(&look, b"x(let, n");
    assert_eq!(regs_a, regs_b, "the same two words, whatever lay between");
    assert_eq!(of_a[4], of_a[15], "after `let ` both times");
    assert_ne!(of_a[4], of_a[5], "a byte more of the word is another sight");
    // back: the byte so many back, 0 before the text and past 255; in a rule back(0) is the byte.
    let look =
        Look::parse("x = back(0) * 65536 + back(1) * 256 + back(2); see back(1), back(300) @tape")
            .unwrap();
    assert_eq!(sights(&look, b"ab").1, [u64::from(b'b') * 65536 + u64::from(b'a') * 256]);
    // Shifts go by their last 6 bits and nothing overflows.
    let look = Look::parse("x = (1 << 65) + (0 - 1) * 2; see x @tape").unwrap();
    assert_eq!(sights(&look, b"a").1, [2u64.wrapping_add(u64::MAX.wrapping_mul(2))]);
    // A look past a limit runs as one that sees nothing, and never panics.
    let mut big = Look::parse("a = 1; see a @tape").unwrap();
    big.see = vec![Expr::Reg(7); 9];
    assert!(!big.fits());
    let (s, _) = sights(&big, b"abc");
    assert!(s.windows(2).all(|w| w[0] == w[1]));
}

#[test]
fn the_line_is_its_last_24_bytes() {
    assert_eq!(1099511628211u64.wrapping_pow(24), 2785380968597940833);
    let look = &Look::known()[3];
    assert!(look.text().contains("back(24)"));
    let text: Vec<u8> = TEXT.iter().chain(TEXT).copied().collect();
    let code = Code::new(look);
    let mut m = Machine::new(&code);
    let line = look.regs.iter().position(|r| r.0 == "line").unwrap();
    let mut start = 0;
    for at in 0..text.len() {
        let window = &text[start.max(at.saturating_sub(24))..at];
        let want = window
            .iter()
            .fold(0u64, |h, b| h.wrapping_mul(1099511628211).wrapping_add(u64::from(*b) + 1));
        assert_eq!(m.reg(line), want, "before byte {at}");
        m.step(&text, at);
        if text[at] == b'\n' {
            start = at + 1;
        }
    }
}

#[test]
fn the_dice_give_looks_that_fit_and_never_see_ahead() {
    let mut d = dice(7);
    let known = Look::known();
    let mut pool: Vec<Look> = Vec::new();
    let mut look = known[0].clone();
    let (mut grown, mut longest) = (0, 0);
    for i in 0..3000 {
        let next = look.changed(&mut d, &pool);
        assert_ne!(next, look, "a change is a change");
        assert!(next.fits(), "{}", next.text());
        assert_eq!(next.tidy(), next, "nothing left that nothing sees: {}", next.text());
        let text = next.text();
        let back = Look::parse(&text).unwrap_or_else(|e| panic!("{}", e.render(&text)));
        assert_eq!(back, next, "{text}");
        // What it sees before a byte is the same whatever that byte and those after it are.
        if i % 50 == 0 {
            let cut = 40 + i % 60;
            let mut other = TEXT.to_vec();
            other[cut..].iter_mut().for_each(|b| *b = b.wrapping_mul(7).wrapping_add(13));
            let (a, b) = (sights(&next, TEXT).0, sights(&next, &other).0);
            assert_eq!(a[..=cut], b[..=cut], "{text}");
        }
        grown += usize::from(next.regs.len() > look.regs.len());
        longest = longest.max(text.len());
        if i % 7 == 0 {
            pool.push(next.clone());
            pool.truncate(8);
        }
        // Mostly on from the new one; now and then from a known one again.
        look = if i % 40 == 39 { known[i % known.len()].clone() } else { next };
    }
    assert!(grown > 200 && longest > 150, "the dice reach past the known looks: {grown} {longest}");
}

/// `cargo test -p compusophy-look -- --ignored --nocapture`: what the dice write.
#[test]
#[ignore]
fn show_what_the_dice_write() {
    let mut d = dice(3);
    let known = Look::known();
    for i in 0..40 {
        let mut look = known[i % known.len()].clone();
        for _ in 0..1 + i % 4 {
            look = look.changed(&mut d, &known);
        }
        println!("{}", look.text());
    }
}

#[test]
fn a_thing_seen_comes_with_its_registers_once() {
    let known = Look::known();
    let mut look = known[0].clone();
    let prev = look.import(&known[1], &known[1].see[0]);
    look.see.push(prev);
    assert_eq!(
        look.text(),
        "word = wordy ? mix(word, b) : 0; prev = !wordy && word ? word : prev; see word, prev @tape"
    );
    // A register of the same name with another rule is left alone: the newcomer is renamed.
    let mut other = Look::parse("word = b; see word @tape").unwrap();
    let part = other.import(&known[1], &known[1].see[0]);
    other.see.push(part);
    assert_eq!(
        other.text(),
        "word = b; word2 = wordy ? mix(word2, b) : 0; prev = !wordy && word2 ? word2 : prev; \
         see word, prev @tape"
    );
    // Tidying drops what nothing sees, and keeps what a seen register reads.
    other.see.remove(0);
    assert_eq!(
        other.tidy().text(),
        "word2 = wordy ? mix(word2, b) : 0; prev = !wordy && word2 ? word2 : prev; see prev @tape"
    );
}
