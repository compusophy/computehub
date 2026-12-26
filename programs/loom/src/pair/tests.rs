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

/// The records a model sends for `text` cut into tokens of `lens`, naming `cap` a token. `leak`:
/// it looks ahead, and always names the token that comes (which no honest list may).
fn records(text: &[u8], lens: &[usize], cap: usize, leak: bool) -> Vec<u8> {
    let (mut out, mut at) = (Vec::new(), 0);
    for &len in lens {
        let last = if at == 0 { 3 } else { usize::from(text[at - 1]) };
        let mut list = model(last);
        list.truncate(cap);
        if leak && !list.iter().any(|x| x.0 == text[at..at + len]) {
            list.pop();
            list.push((text[at..at + len].to_vec(), 0.05));
        }
        let named: Vec<_> = list.iter().map(|x| (&x.0[..], x.1)).collect();
        out.extend(record(len as u8, &named));
        at += len;
    }
    out
}

fn lists(text: &[u8], lens: &[usize], cap: usize) -> Lists {
    Lists::read(&records(text, lens, cap, false), text.len()).expect("lists")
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
fn summed(pair: &Pair, n: usize, cap: usize, leak: bool) -> [f64; 3] {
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
/// And lists that look ahead are caught by the same sum.
#[test]
fn every_way_of_reading_is_a_code() {
    for (pair, n) in [(Pair::over(3), 5), (warm(), 5), (warm(), 6)] {
        for cap in [0, 1, 4, 12] {
            for (sum, by) in
                summed(&pair, n, cap, false).into_iter().zip(["lists", "sum", "product"])
            {
                assert!((sum - 1.0).abs() < 1e-9, "{by}, {cap} named, {n} symbols: {sum}");
            }
        }
    }
    let leaked = summed(&warm(), 5, 1, true);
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
    assert!((bits.model - want).abs() < 0.002 * lens.len() as f64, "{} against {want}", bits.model);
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
    let sent = [record(3, &[(&symbols(b"abc")[..], 0.05)]), record(1, &[])].concat();
    let lists_ = Lists::read(&sent, 4).unwrap();
    let bits = Pair::over(3).read(&symbols(b"abca"), &lists_, |_, row| row.fill(1.0)).unwrap();
    let want = -(0.05 + 0.95 / 27.0 * 0.6 * 0.6 * 0.4f64).log2() + 3f64.log2();
    assert!((bits.model - want).abs() < 0.001, "{} against {want}", bits.model);

    let word = [b'x'; 120];
    let text = [&word[..], &word[..], b"y"].concat();
    let sure = record(120, &[(&word[..], 0.999)]);
    let sent = [&sure[..], &sure, &record(1, &[(b"y", 0.5)])].concat();
    let lists_ = Lists::read(&sent, text.len()).unwrap();
    let blind = |_: usize, row: &mut [f64]| {
        row.fill(1.0);
        row[usize::from(b'x')] = 0.0;
    };
    let bits = Pair::default().read(&text, &lists_, blind).unwrap();
    assert!(bits.model < 2.0, "the lists are sure: {bits:?}");
    assert!(bits.summed.is_finite() && bits.multiplied.is_finite(), "{bits:?}");
    let none = [record(120, &[]), record(120, &[]), record(1, &[])].concat();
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

/// Lists are read whole, or refused with why and where; a chance comes back as it was sent, to
/// its rounding; a special token is dropped and the rest made whole.
#[test]
fn lists_are_read_whole_or_refused_with_why() {
    let good = [record(2, &[(b"ab", 0.25), (b"", 0.5)]), record(1, &[(b"c", 0.125)])].concat();
    let lists = Lists::read(&good, 3).unwrap();
    assert_eq!((lists.len(), lists.is_empty()), (2, false));
    let near = |a: f64, b: f64| (a / b - 1.0).abs() < 1.0 / PARTS;
    assert!(near(lists.tokens[0].list[0].1, 0.5) && lists.tokens[0].list.len() == 1);
    assert!(near(lists.tokens[0].rest, 0.5) && near(lists.tokens[1].list[0].1, 0.125));
    assert!(near(Lists::read(&record(1, &[]), 1).unwrap().tokens[0].rest, 1.0));

    let why = |sent: &[u8], bytes| Lists::read(sent, bytes).map(|_| ()).unwrap_err();
    let at = |token, why| Fault { token, why };
    for cut in 1..good.len() {
        let first = record(2, &[(b"ab", 0.25), (b"", 0.5)]).len();
        let want = if cut == first {
            at(1, Why::Lengths)
        } else {
            at(usize::from(cut > first), Why::Short)
        };
        assert_eq!(why(&good[..cut], 3), want, "cut at {cut}");
    }
    assert_eq!(why(&good, 2), at(1, Why::Lengths));
    assert_eq!(why(&good, 4), at(2, Why::Lengths));
    assert_eq!(why(&record(0, &[]), 1), at(0, Why::Empty));
    assert_eq!(why(&[1, 65], 1), at(0, Why::Many));
    assert_eq!(why(&record(1, &[(b"a", 0.6), (b"b", 0.41)]), 1), at(0, Why::Over));
    let short = Pair::default().read(b"abcd", &lists, |_, row| row.fill(1.0));
    assert_eq!(short, Err(at(2, Why::Lengths)), "lists of another text");
}
