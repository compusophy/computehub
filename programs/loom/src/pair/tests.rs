//! The pair in a world small enough to add up: three symbols, a dozen tokens that begin one
//! another, a model whose say follows the last symbol, and a node that counts what it has read.

use super::*;

const TOKENS: [&[u8]; 12] =
    [b"a", b"b", b"c", b"cc", b"aa", b"bb", b"bcc", b"bbaa", b"ca", b"baa", b"caa", b"bba"];

/// `text` in symbols, 0 to 2.
fn symbols(text: &[u8]) -> Vec<u8> {
    text.iter().map(|b| b - b'a').collect()
}

/// The model's chances for the next token after `last` (3: nothing yet), the likeliest first.
fn model(last: usize) -> Vec<(Vec<u8>, f64)> {
    let mut dice = 7 + last as u64 * 1_000_003;
    let mut raw: Vec<(Vec<u8>, f64)> = TOKENS
        .iter()
        .map(|t| {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963);
            (symbols(t), ((dice >> 40) as f64 / (1u64 << 24) as f64).powi(3) + 0.01)
        })
        .collect();
    let all: f64 = raw.iter().map(|x| x.1).sum();
    raw.iter_mut().for_each(|x| x.1 /= all);
    raw.sort_by(|a, b| b.1.total_cmp(&a.1));
    raw
}

/// The records a model sends for `text` cut into tokens of `lens`, of the `cap` it thinks likeliest
/// each time, chances under `said` left out. `leak`: it looks ahead, and always counts the token
/// that comes (which no honest one may). It looks at every place in a token where one it counts
/// ends.
fn records(text: &[u8], lens: &[usize], (cap, said): (usize, f64), leak: bool) -> Vec<u8> {
    let (mut out, mut at) = (Vec::new(), 0);
    let likely =
        |last: usize| -> Vec<(Vec<u8>, f64)> { model(last).into_iter().take(cap).collect() };
    for &len in lens {
        let last = if at == 0 { 3 } else { usize::from(text[at - 1]) };
        let (mut list, token) = (likely(last), &text[at..at + len]);
        if leak && !list.iter().any(|x| x.0 == token) {
            list.pop();
            list.push((token.to_vec(), 0.05));
        }
        let looks: Vec<(u8, Place)> = (1..len)
            .filter(|s| list.iter().any(|x| x.0 == token[..*s]))
            .map(|s| (s as u8, places(&likely(usize::from(token[s - 1])), b"", said).remove(0)))
            .collect();
        out.extend(record(&places(&list, token, said), &looks));
        at += len;
    }
    out
}

fn places(likely: &[(Vec<u8>, f64)], token: &[u8], said: f64) -> Vec<Place> {
    let likely: Vec<_> = likely.iter().map(|x| (&x.0[..], x.1)).collect();
    Place::along(&likely, token, said)
}

/// The record of `token` by these tokens and their chances, no look made.
fn one(token: &[u8], likely: &[(&[u8], f64)]) -> Vec<u8> {
    record(&Place::along(likely, token, SAID), &[])
}

fn lists(text: &[u8], lens: &[usize], cap: usize) -> Lists {
    Lists::read(&records(text, lens, (cap, SAID), false), text.len()).expect("lists")
}

/// A node's row before byte `at`: what came after the symbol before it, so far in `text`, over a
/// lean of its own.
fn counted(text: &[u8], at: usize, row: &mut [f64]) {
    row.copy_from_slice(&[0.5, 0.2, 0.3]);
    for i in 1..at {
        if text[i - 1] == text[at - 1] {
            row[usize::from(text[i])] += 1.0;
        }
    }
}

/// Every text of `n` symbols under every cut into tokens, read by `pair` as it stands: the
/// chances it gave them, summed, by the lists alone, summed and multiplied with the node.
fn summed(pair: &Pair, n: usize, cap: (usize, f64), leak: bool) -> [f64; 3] {
    let mut out = [0.0; 3];
    for code in 0..3usize.pow(n as u32) {
        let text: Vec<u8> = (0..n).map(|i| (code / 3usize.pow(i as u32) % 3) as u8).collect();
        for cut in 0..1usize << (n - 1) {
            let (mut lens, mut len) = (Vec::new(), 1);
            for i in 0..n - 1 {
                if cut >> i & 1 == 1 {
                    lens.push(std::mem::replace(&mut len, 0));
                }
                len += 1;
            }
            lens.push(len);
            let lists = Lists::read(&records(&text, &lens, cap, leak), n).expect("lists");
            let bits = pair.clone().read(&text, &lists, |at, row| counted(&text, at, row));
            let bits = bits.expect("bits");
            for (o, b) in out.iter_mut().zip([bits.model, bits.summed, bits.multiplied]) {
                *o += (-b).exp2();
            }
        }
    }
    out
}

/// A pair that has read something, so its weights and what follows each token have moved.
fn warm() -> Pair {
    let (text, mut pair) = (symbols(b"bcaaccbbaacabbabccaa"), Pair::over(3));
    let lists = lists(&text, &[1, 3, 2, 4, 2, 3, 1, 2, 2], 3);
    pair.read(&text, &lists, |at, row| counted(&text, at, row)).expect("bits");
    assert_ne!(pair.product, START);
    assert_ne!(pair.flag, FLAG_START);
    pair
}

/// Neither join sees anything before it is told: over every text and every cut into tokens, the
/// chances given sum to one, from a fresh start and a moved one, whatever the lists leave out.
/// So it is whether the byte comes before the flag nowhere, where the model is unsure of a stop,
/// or everywhere it may stop; and whether what is unlikely at a place is said or not. And a model
/// that looks ahead is caught by the same sum.
#[test]
fn every_way_of_reading_is_a_code() {
    let by = |pair: Pair, unsure| Pair { unsure, ..pair };
    let ways = [(by(warm(), 1e-9), 5), (by(warm(), 0.5), 5), (by(warm(), 2.0), 5), (warm(), 6)];
    for (pair, n) in [(Pair::over(3), 5)].into_iter().chain(ways) {
        for cap in [(0, SAID), (1, SAID), (4, SAID), (12, SAID), (4, 0.2), (12, 0.2)] {
            for (sum, by) in
                summed(&pair, n, cap, false).into_iter().zip(["lists", "sum", "product"])
            {
                assert!((sum - 1.0).abs() < 1e-9, "{by}, {cap:?} said, {n} symbols: {sum}");
            }
        }
    }
    let leaked = summed(&warm(), 5, (1, SAID), true);
    assert!(leaked.iter().all(|s| (s - 1.0).abs() > 0.01), "a leak goes unseen: {leaked:?}");
}

/// Lists that hold every token cost what the tokens cost, the last one left open.
#[test]
fn whole_lists_cost_what_whole_tokens_cost() {
    let text = symbols(b"bbaaccabcccaabbab");
    let lens = [4, 2, 1, 3, 1, 1, 1, 3, 1];
    let (mut want, mut at) = (0.0, 0);
    for (i, &len) in lens.iter().enumerate() {
        let last = if at == 0 { 3 } else { usize::from(text[at - 1]) };
        let (token, open) = (&text[at..at + len], i + 1 == lens.len());
        let is = |t: &[u8]| if open { t.starts_with(token) } else { t == token };
        let p: f64 = model(last).iter().filter(|x| is(&x.0)).map(|x| x.1).sum();
        assert!(p > 0.0, "token {i} is one the model knows");
        want -= p.log2();
        at += len;
    }
    let lists = lists(&text, &lens, 12);
    let bits = Pair::over(3).read(&text, &lists, |at, row| counted(&text, at, row)).unwrap();
    // (A chance is sent to the nearest 24th of a nat.)
    assert!((bits.model - want).abs() < 0.02 * lens.len() as f64, "{} against {want}", bits.model);
}

/// Reading the byte before the flag costs the lists alone what the flag before the byte does; and
/// a look the pair needs and was not sent is a fault, not a guess.
#[test]
fn a_look_costs_the_lists_nothing_and_none_is_guessed() {
    let text = symbols(b"bbaaccabcccaabbabbbaaccabcccaabbabbbaaccabcccaabbab");
    let lens = [[4, 2, 1, 3, 1, 1, 1, 3, 1]; 3].concat();
    let lists = lists(&text, &lens, 12);
    let node = |at: usize, row: &mut [f64]| {
        row.fill(0.2);
        row[usize::from(text[at])] = 1.0;
    };
    let read = |unsure| Pair { unsure, ..Pair::over(3) }.read(&text, &lists, node).unwrap();
    let (looked, flagged) = (read(UNSURE), read(2.0));
    assert!((looked.model - flagged.model).abs() < 0.02, "{looked:?} against {flagged:?}");

    let sent = [one(b"ab", &[(b"a", 0.5), (b"ab", 0.4)]), one(b"c", &[])].concat();
    let even = |_: usize, row: &mut [f64]| row.fill(1.0);
    let read = Pair::default().read(b"abc", &Lists::read(&sent, 3).unwrap(), even);
    assert_eq!(read, Err(Fault { token: 0, why: Why::Unlooked }));
    let named: [(&[u8], f64); 3] = [(b"a", 0.03), (b"ab", 0.4), (b"b", 0.5)];
    let ends = Place::of(named.into_iter(), b"a", SAID).ends();
    assert!((ends / (0.03 / 0.43) - 1.0).abs() < 0.05, "{ends}");
    let sent = [one(b"ab", &named), one(b"c", &[])].concat();
    let read = Pair::default().read(b"abc", &Lists::read(&sent, 3).unwrap(), even);
    assert!(read.is_ok(), "a stop all but ruled out needs no look: {read:?}");
}

/// A token no list holds costs the node's bits and the escape's stops; a long one a node thinks
/// all but impossible, beside a list that is all but sure of it, still has a chance.
#[test]
fn a_token_no_list_holds_costs_its_escape() {
    let text = symbols(b"abcabcabc");
    let lists_ = lists(&text, &[3, 2, 4], 0);
    let bits = Pair::over(3).read(&text, &lists_, |at, row| counted(&text, at, row)).unwrap();
    let want = bits.node - 6.0 * 0.6f64.log2() - 2.0 * 0.4f64.log2();
    assert!((bits.model - want).abs() < 0.01, "{} against {want}", bits.model);

    // Beside a list that holds it, a token's chance is the list's and the escape's together: the
    // node's bytes (a third each here), two goings-on and a stop.
    let sent = [one(&symbols(b"abc"), &[(&symbols(b"abc"), 0.05)]), one(&[0], &[])].concat();
    let lists_ = Lists::read(&sent, 4).unwrap();
    let bits = Pair::over(3).read(&symbols(b"abca"), &lists_, |_, row| row.fill(1.0)).unwrap();
    let want = -(0.05 + 0.95 / 27.0 * 0.6 * 0.6 * 0.4f64).log2() + 3f64.log2();
    assert!((bits.model - want).abs() < 0.03, "{} against {want}", bits.model);

    let word = [b'x'; 120];
    let text = [&word[..], &word[..], b"y"].concat();
    let sure = one(&word, &[(&word, 0.999)]);
    let sent = [&sure[..], &sure, &one(b"y", &[(b"y", 0.5)])].concat();
    let lists_ = Lists::read(&sent, text.len()).unwrap();
    let blind = |_: usize, row: &mut [f64]| {
        row.fill(1.0);
        row[usize::from(b'x')] = 0.0;
    };
    let bits = Pair::default().read(&text, &lists_, blind).unwrap();
    assert!(bits.model < 2.0, "the model is sure: {bits:?}");
    assert!(bits.summed.is_finite() && bits.multiplied.is_finite(), "{bits:?}");
    let none = [one(&word, &[]), one(&word, &[]), one(b"y", &[])].concat();
    let bits = Pair::default().read(&text, &Lists::read(&none, text.len()).unwrap(), blind);
    let bits = bits.unwrap();
    assert!([bits.model, bits.summed, bits.multiplied].iter().all(|b| b.is_finite()), "{bits:?}");
}

/// A node that knows nothing costs the pair next to nothing; one that knows each byte takes off
/// what the bytes cost, and leaves what telling the cut costs (dear here, where the cut is by
/// chance; cheap where a tokenizer makes it); and a device reads by the pair only where it pays.
#[test]
fn the_pair_hears_the_node_where_it_knows() {
    let (mut text, mut lens) = (Vec::new(), Vec::new());
    for i in 0..400usize {
        let token = symbols(TOKENS[i * i % 11 % TOKENS.len()]);
        lens.push(token.len());
        text.extend(token);
    }
    let lists = lists(&text, &lens, 4);
    let even = Pair::over(3).read(&text, &lists, |_, row| row.fill(1.0)).unwrap();
    assert!(even.multiplied < 1.02 * even.model, "a node that knows nothing: {even:?}");
    let knows = |at: usize, row: &mut [f64]| {
        row.fill(0.01);
        row[usize::from(text[at])] = 1.0;
    };
    let told = Pair::over(3).read(&text, &lists, knows).unwrap();
    assert!(told.multiplied < 0.65 * told.model, "a node that knows: {told:?}");
    assert!(told.summed < told.model, "a node that knows: {told:?}");

    assert!(used(1.4, 0.6, 0.55) && used(0.6, 1.4, 0.55), "it beats the better of the two");
    assert!(!used(1.4, 0.6, 0.5995), "by more than a node asks of a card");
    assert!(!used(0.5, 0.6, 0.55), "not the worse alone");
}

/// Lists are read whole, or refused with why and where; what a place says comes back as it was
/// sent; a special token is left out and the rest made whole; what is too unlikely is lost.
#[test]
fn lists_are_read_whole_or_refused_with_why() {
    let special: [(&[u8], f64); 4] = [(b"ab", 0.25), (b"", 0.5), (b"c", 0.125), (b"ad", 1e-6)];
    let first = Place::along(&special, b"ab", SAID);
    let good = [record(&first, &[]), one(b"c", &[(b"c", 0.125)])].concat();
    let lists = Lists::read(&good, 3).unwrap();
    assert_eq!((lists.len(), lists.is_empty()), (2, false));
    assert_eq!(lists.tokens[0].places, first);
    let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 0.6 / PARTS, "{a} against {b}");
    let said = |p: &Place, b: u8| p.on.iter().find(|x| x.0 == b).map(|x| chance(x.1));
    // Its start: "ab" is half of what is no special token, "c" a quarter, a quarter unsaid.
    near(said(&first[0], b'a').unwrap(), 0.5);
    near(said(&first[0], b'c').unwrap(), 0.25);
    near(first[0].lost(), 0.25);
    // After "a" it goes on with "b", and "d" is too unlikely to say; after "ab" it ends.
    near(said(&first[1], b'b').unwrap(), 1.0);
    assert_eq!((said(&first[1], b'd'), first[1].ends()), (None, 0.0));
    assert!(first[2].on.is_empty() && first[2].ends() == 1.0);
    // Nothing said is all unsaid.
    let none = Place::of([].into_iter(), b"", SAID);
    assert!(none.lost() == 1.0 && none.ends() == 0.0);
    // Every byte there is may follow, and a record still counts them.
    let all: Vec<[u8; 1]> = (0..=255).map(|b| [b]).collect();
    let all = Place::of(all.iter().map(|b| (&b[..], 1.0 / 256.0)), b"", SAID);
    assert_eq!(all.on.len(), 255);
    near(all.lost(), 1.0 / 256.0);

    let why = |sent: &[u8], bytes| Lists::read(sent, bytes).map(|_| ()).unwrap_err();
    let at = |token, why| Fault { token, why };
    let first = record(&first, &[]).len();
    for cut in 1..good.len() {
        let want = if cut == first {
            at(1, Why::Lengths)
        } else {
            at(usize::from(cut > first), Why::Short)
        };
        assert_eq!(why(&good[..cut], 3), want, "cut at {cut}");
    }
    assert_eq!(why(&good, 2), at(1, Why::Lengths));
    assert_eq!(why(&good, 4), at(2, Why::Lengths));
    assert_eq!(why(&[0, 255, 255, 0, 0], 1), at(0, Why::Empty));
    // A token that ends before it begins, and bytes twice or out of order.
    let end = [255, 0, 0];
    assert_eq!(why(&[&[1, 255, 9, 0][..], &end, &[0]].concat(), 1), at(0, Why::Order));
    for bytes in [[7, 1, 7, 1], [8, 1, 7, 1]] {
        let sent = [&[1, 255, 255, 2][..], &bytes, &end, &[0]].concat();
        assert_eq!(why(&sent, 1), at(0, Why::Order));
    }
    let short = Pair::default().read(b"abcd", &lists, |_, row| row.fill(1.0));
    assert_eq!(short, Err(at(2, Why::Lengths)), "lists of another text");
}

/// Whatever bytes come as records, reading by them never panics and costs finite bits.
#[test]
fn no_records_break_the_reader() {
    let mut dice = 9u64;
    let mut roll = |n: u64| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963);
        (dice >> 33) % n
    };
    let mut read = 0;
    for _ in 0..4000 {
        let (mut sent, mut text) = (Vec::new(), Vec::new());
        for _ in 0..1 + roll(4) {
            let len = 1 + roll(4) as usize;
            sent.push(len as u8);
            let mut place = |start: bool, sent: &mut Vec<u8>| {
                let odd = |r: u64| [0, 1, 30, 254, 255][r as usize];
                let on = roll(4) as u8;
                sent.extend([odd(roll(5)), if start { 255 } else { odd(roll(5)) }, on]);
                (0..on).for_each(|b| sent.extend([b, odd(roll(5))]));
            };
            (0..=len).for_each(|i| place(i == 0, &mut sent));
            sent.push(len as u8 - 1);
            for at in 1..len {
                sent.push(at as u8);
                place(true, &mut sent);
            }
            text.extend((0..len).map(|_| roll(3) as u8));
        }
        let lists = Lists::read(&sent, text.len()).expect("lists");
        // (What has come of them says whole tokens alone.)
        assert_eq!(said(&sent), text.len());
        assert!(said(&sent[..sent.len() - 1]) < text.len());
        // Read as they come, a byte at a time, from where the whole tokens ended: the same.
        let (mut read_so_far, mut whole) = (0, 0);
        for end in 1..=sent.len() {
            let (more, at) = said_from(&sent[..end], whole);
            (read_so_far, whole) = (read_so_far + more, at);
            assert_eq!(read_so_far, said(&sent[..end]), "{end} of {sent:?}");
        }
        let bits = Pair::over(4).read(&text, &lists, |at, row| {
            row.fill(1.0);
            row[at % 4] = 0.0;
        });
        let bits = bits.expect("bits");
        assert!(
            [bits.model, bits.summed, bits.multiplied].iter().all(|b| b.is_finite()),
            "{sent:?}"
        );
        read += 1;
    }
    assert_eq!(read, 4000);
}

/// The chances of every token that can come of what the pair would write next, `read` its bytes so
/// far: each byte by the chance it is given, till a token ends.
fn written(
    pair: &Pair,
    likely: &[(&[u8], f64)],
    read: &[u8],
    left: f64,
    out: &mut Vec<(Vec<u8>, f64)>,
) {
    let (mut node, mut row) = ([0.0; 3], [0.0; 3]);
    counted(read, read.len(), &mut node);
    let stop = pair.next(likely, read, &node, &mut row);
    if stop > 0.0 {
        out.push((read.to_vec(), left * stop));
    }
    for (b, p) in row.iter().enumerate().filter(|x| *x.1 > 0.0) {
        written(pair, likely, &[read, &[b as u8]].concat(), left * (1.0 - stop) * p, out);
    }
}

/// What the two would write is one of the tokens the model listed, each by a chance, one in all;
/// and it is what they read by: where every token is listed, each byte of one, and that it goes on,
/// costs in reading what its chance in writing says.
#[test]
fn what_is_written_is_a_listed_token_by_the_chance_it_is_read_by() {
    for (pair, last, cap) in [(Pair::over(3), 3, 12), (warm(), 0, 12), (warm(), 1, 4)] {
        let pair = Pair { unsure: 2.0, ..pair };
        let list: Vec<(Vec<u8>, f64)> = model(last).into_iter().take(cap).collect();
        let likely: Vec<(&[u8], f64)> = list.iter().map(|x| (&x.0[..], x.1)).collect();
        let mut out = Vec::new();
        written(&pair, &likely, b"", 1.0, &mut out);
        assert_eq!(out.len(), cap);
        assert!(out.iter().all(|w| list.iter().any(|l| l.0 == w.0)));
        let sum: f64 = out.iter().map(|w| w.1).sum();
        assert!((sum - 1.0).abs() < 1e-9, "{sum}");
        // (Of a list that leaves tokens out, reading gives them their share, and writing cannot.)
        for (token, _) in list.iter().filter(|_| cap == TOKENS.len()) {
            let cost = |to: usize| {
                let mut pair = pair.clone();
                if to == 0 {
                    return (0.0, pair);
                }
                let records = record(&Place::along(&likely, &token[..to], SAID), &[]);
                let lists = Lists::read(&records, to).expect("lists");
                let rows = |at: usize, row: &mut [f64]| counted(token, at, row);
                let bits = pair.read(&token[..to], &lists, rows).expect("bits");
                (bits.multiplied, pair)
            };
            for at in 0..token.len() {
                let ((before, moved), (after, _)) = (cost(at), cost(at + 1));
                let (mut node, mut row) = ([0.0; 3], [0.0; 3]);
                counted(token, at, &mut node);
                let stop = moved.next(&likely, &token[..at], &node, &mut row);
                let bits = -log2((1.0 - stop) * row[usize::from(token[at])]);
                assert!(
                    (after - before - bits).abs() < 0.02,
                    "{token:?} {at}: {} {bits}",
                    after - before
                );
            }
        }
    }
}

/// Nothing is written of no list, and a token of the model's whose bytes the node has never
/// thought of can still be.
#[test]
fn a_node_that_is_sure_of_nothing_listed_stops_no_token() {
    let (pair, mut row) = (Pair::over(3), [0.5; 3]);
    assert_eq!(pair.next(&[], b"", &[1.0, 0.0, 0.0], &mut row), 1.0);
    assert_eq!(row, [0.0; 3]);
    let stop = pair.next(&[(&[2], 0.9), (&[1], 0.1)], b"", &[1.0, 0.0, 0.0], &mut row);
    assert_eq!((stop, row[0]), (0.0, 0.0));
    assert!((row.iter().sum::<f64>() - 1.0).abs() < 1e-9 && row[2] > row[1] && row[1] > 0.0);
}

/// What follows a token is learned from the lists that came after it, as in reading: a node whose
/// row says so is then likelier to have the token stop there.
#[test]
fn what_followed_a_token_tells_where_it_stops() {
    let (mut pair, mut row) = (Pair::over(3), [0.0; 3]);
    let likely: [(&[u8], f64); 2] = [(&[0], 0.5), (&[0, 0], 0.5)];
    let node = [0.02, 0.02, 0.96];
    let before = pair.next(&likely, &[0], &node, &mut row);
    (0..5).for_each(|_| pair.followed(&[0], &[(&[2], 1.0)]));
    let after = pair.next(&likely, &[0], &node, &mut row);
    assert!(after > before, "{before} {after}");
}
