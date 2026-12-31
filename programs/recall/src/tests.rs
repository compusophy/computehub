//! Recall's tests: the index counts what looking at every place counts, the table keeps what a
//! plain map keeps, and a reading is chances, the same every time, and remembers.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::index::{Here, Index, MOST, Shard, Src};
use crate::store::Store;
use crate::{Ask, Held, Recall, Told, tell};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn text(&mut self, len: usize, kinds: u64) -> Vec<u8> {
        (0..len).map(|_| 1 + (self.next() % kinds) as u8).collect()
    }
}

/// What followed the last `d` bytes of `now` in `texts`, and in `now` itself so far, by looking
/// at every place. A text's start is a sign too.
fn brute(texts: &[&[u8]], now: &[u8], d: usize, with_now: bool) -> Vec<(u8, u32)> {
    let run = |t: &[u8], at: usize| -> Option<Vec<u16>> {
        (d <= at + 1)
            .then(|| (1..=d).map(|j| if at >= j { u16::from(t[at - j]) } else { 256 }).collect())
    };
    let Some(want) = run(now, now.len()) else { return Vec::new() };
    let mut c = [0u32; 256];
    let mut count = |t: &[u8]| {
        for at in 0..t.len() {
            if run(t, at).as_ref() == Some(&want) {
                c[usize::from(t[at])] += 1;
            }
        }
    };
    texts.iter().for_each(|t| count(t));
    if with_now {
        count(now);
    }
    (0..256).filter(|b| c[*b] > 0).map(|b| (b as u8, c[b])).collect()
}

/// Every count the index gives, at every length, for texts never seen and for chunks held read
/// again, against looking everywhere; and the longest run. In one shard, and cut into several
/// (a chunk or two each, sorted on one thread or three): the counts are the same counts.
#[test]
fn counts_agree_with_looking_everywhere() {
    let mut rng = Rng(7);
    for (kinds, most, threads) in
        [(2u64, MOST, 1), (3, MOST, 1), (7, MOST, 1), (2, 210, 1), (3, 420, 3)]
    {
        // Long enough that some stretches are counted from the blocks (16 places in tests).
        let held: Vec<Vec<u8>> = (0..7).map(|i| rng.text(30 + 29 * i, kinds)).collect();
        let refs: Vec<&[u8]> = held.iter().map(|t| &t[..]).collect();
        let ix = Index::with(&refs, most, threads);
        assert_eq!((ix.chunks(), ix.shards() > 1), (7, most < MOST), "{most}");
        assert!((0..7).all(|i| ix.chunk(i) == &held[i][..]));
        let mut here = Here::default();
        for t in 0..4 {
            let text = if t == 3 { held[2].clone() } else { rng.text(30 + 40 * t, kinds) };
            here.begin(&ix);
            for i in 0..text.len() {
                here.locate(&ix);
                let mut deepest = 0;
                for d in 1..=i + 1 {
                    let want = brute(&refs, &text[..i], d, true);
                    let mut got = Vec::new();
                    let n = here.hist(&ix, d, Src::Tape, &mut got);
                    assert_eq!(got, want, "kinds {kinds}, text {t} at {i}, {d} back");
                    assert_eq!(n, want.iter().map(|p| p.1).sum::<u32>());
                    deepest = if n > 0 { d } else { deepest };
                    let mut got = Vec::new();
                    here.hist(&ix, d, Src::Here, &mut got);
                    assert_eq!(
                        got,
                        brute(&[], &text[..i], d, true),
                        "here, kinds {kinds}, {t} at {i}"
                    );
                }
                assert_eq!((here.deep(), here.longest(Src::Tape)), (deepest, deepest));
                here.push(&ix, text[i], true);
            }
        }
        for i in [0usize, 3, 6] {
            here.again(&ix, i);
            let others: Vec<&[u8]> = (0..7).filter(|j| *j != i).map(|j| &held[j][..]).collect();
            let text = &held[i];
            for at in 0..text.len() {
                here.locate(&ix);
                let mut deepest = 0;
                for d in 1..=at + 1 {
                    let want = brute(&others, &text[..at], d, true);
                    let mut got = Vec::new();
                    let n = here.hist(&ix, d, Src::Tape, &mut got);
                    assert_eq!(got, want, "again, kinds {kinds}, chunk {i} at {at}, {d} back");
                    deepest = if n > 0 { d } else { deepest };
                    let mut got = Vec::new();
                    here.hist(&ix, d, Src::Here, &mut got);
                    assert_eq!(
                        got,
                        brute(&[], &text[..at], d, true),
                        "again here, chunk {i} at {at}"
                    );
                }
                assert_eq!(here.deep(), deepest, "again, kinds {kinds}, chunk {i} at {at}");
                here.step(&ix);
            }
        }
    }
}

/// The table against a plain map, sight by sight, with bytes put in and taken out.
#[test]
fn the_table_keeps_what_a_map_keeps() {
    let mut rng = Rng(3);
    let (mut store, mut map) = (Store::new(16), BTreeMap::<u32, BTreeMap<u8, u32>>::new());
    let mut log: Vec<(u32, u8)> = Vec::new();
    for round in 0..40_000 {
        let r = rng.next();
        // Few sights with many kinds of byte, many sights with few.
        let key = if r % 4 == 0 { 1 + (r >> 8) as u32 % 40 } else { 1 + (r >> 8) as u32 % 4000 };
        let byte = if r % 4 == 0 { (r >> 40) as u8 } else { (r >> 40) as u8 % 3 };
        if round % 7 == 3 && !log.is_empty() {
            let (k, b) = log.swap_remove((r >> 20) as usize % log.len());
            store.remove(k, b);
            let m = map.entry(k).or_default();
            *m.entry(b).or_default() -= 1;
            m.retain(|_, n| *n > 0);
        } else {
            store.add(key, byte);
            *map.entry(key).or_default().entry(byte).or_default() += 1;
            log.push((key, byte));
        }
        if round % 997 == 0 {
            for key in 1..4001u32 {
                let mut got = Vec::new();
                let n = store.pairs(key, &mut got);
                let want: Vec<(u8, u32)> = map
                    .get(&key)
                    .map(|m| m.iter().map(|(b, n)| (*b, *n)).collect())
                    .unwrap_or_default();
                assert_eq!(got, want, "sight {key} in round {round}");
                assert_eq!(n, want.iter().map(|p| p.1).sum::<u32>());
            }
        }
    }
    store.clear();
    assert!(store.is_empty());
}

/// Lines of a made-up language, long enough to have runs worth remembering.
fn program(rng: &mut Rng, lines: usize) -> Vec<u8> {
    let words = ["let", "fn", "count", "total", "draw", "rect", "if", "else", "return", "x", "y"];
    let mut out = Vec::new();
    for _ in 0..lines {
        let w = |r: u64| words[r as usize % words.len()].as_bytes();
        out.extend_from_slice(w(rng.next()));
        out.push(b' ');
        out.extend_from_slice(w(rng.next()));
        out.extend_from_slice(b"(");
        out.extend_from_slice(w(rng.next()));
        out.extend_from_slice(b", 1);\n");
    }
    out
}

/// The bits a reading spends on `text`, and the chances it gave, each summing to one.
fn bits(recall: &mut Recall, text: &[u8]) -> f64 {
    let mut bits = 0.0;
    for &b in text {
        let p = recall.chances();
        let sum: f64 = p.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9 && p.iter().all(|x| *x > 0.0), "not chances: {sum}");
        bits -= weave::fx::log2(p[usize::from(b)]);
        recall.came(b);
    }
    recall.end();
    bits
}

/// A reading is chances; two of the same text held give the same bits to the last one; and a
/// passage held is read again in far fewer bits than one never seen.
#[test]
fn a_reading_is_the_same_every_time_and_remembers() {
    let mut rng = Rng(11);
    let chunks: Vec<Vec<u8>> = (0..24).map(|_| program(&mut rng, 40)).collect();
    let refs: Vec<&[u8]> = chunks.iter().map(|c| &c[..]).collect();
    let held = Rc::new(Held::new(&refs));
    assert_eq!(held.held(), chunks.iter().map(Vec::len).sum::<usize>());
    let fresh = program(&mut rng, 40);
    let (mut a, mut b) = (Recall::new(held.clone()), Recall::new(Rc::new(Held::new(&refs))));
    let (x, y) = (bits(&mut a, &fresh), bits(&mut b, &fresh));
    assert_eq!(x.to_bits(), y.to_bits());
    let mut c = Recall::new(held.clone());
    let again = bits(&mut c, &chunks[5]);
    assert!(again < x / 4.0, "a passage held cost {again:.0} bits, one never seen {x:.0}");
    // What a reading read is not held: the same text again costs about what it did.
    let mut d = Recall::new(held);
    let first = bits(&mut d, &fresh);
    assert!(first > x * 0.8, "{first} against {x}");
}

/// Text cut into shards reads as one index of it does, to the last bit: the weights learned by
/// reading some of it again, and every chance given after. On one thread or several.
#[test]
fn shards_read_as_one_index_does() {
    let mut rng = Rng(5);
    let chunks: Vec<Vec<u8>> = (0..24).map(|_| program(&mut rng, 40)).collect();
    let refs: Vec<&[u8]> = chunks.iter().map(|c| &c[..]).collect();
    let one = Rc::new(Held::new(&refs));
    let fresh = program(&mut rng, 60);
    let want = bits(&mut Recall::new(one.clone()), &fresh);
    for (most, threads) in [(2000, 1), (5000, 4), (900, 2)] {
        let cut = Rc::new(Held::with(&refs, most, threads));
        assert!(cut.shards() > 3 && cut.held() == one.held(), "{most}: {}", cut.shards());
        let mut recall = Recall::new(cut.clone());
        assert_eq!(bits(&mut recall, &fresh).to_bits(), want.to_bits(), "{most} on {threads}");
        // And a chunk held, read again as if never seen, where a shard holds it.
        let (mut a, mut b) = (Recall::new(one.clone()), Recall::new(cut));
        assert_eq!(bits(&mut a, &chunks[7]).to_bits(), bits(&mut b, &chunks[7]).to_bits());
    }
}

/// A byte drawn moves the text on and teaches nothing: the weights are as before.
#[test]
fn a_byte_drawn_teaches_nothing() {
    let mut rng = Rng(5);
    let chunks: Vec<Vec<u8>> = (0..6).map(|_| program(&mut rng, 20)).collect();
    let refs: Vec<&[u8]> = chunks.iter().map(|c| &c[..]).collect();
    let held = Rc::new(Held::new(&refs));
    let text = program(&mut rng, 3);
    let (mut a, mut b) = (Recall::new(held.clone()), Recall::new(held));
    for &x in &text {
        a.chances();
        a.wrote(x);
    }
    a.end();
    assert_eq!(bits(&mut a, &text).to_bits(), bits(&mut b, &text).to_bits());
}

/// Nothing held: a reading still gives chances.
/// A text it holds, read again, is known a byte longer at every place; a byte it never saw
/// ends the run.
#[test]
fn the_longest_run_known_grows_as_a_copy_is_read() {
    let held = Rc::new(Held::new(&[b"the quick brown fox jumps over the lazy dog"]));
    let mut r = Recall::new(held);
    let mut longest = Vec::new();
    for &b in b"quick brown fox" {
        longest.push(r.longest());
        r.came(b);
    }
    // Before the first byte the run is the text's start, which every text held has.
    assert_eq!(longest[0], 1);
    assert_eq!(longest[1..], (1..15).collect::<Vec<_>>());
    r.came(b'#');
    assert_eq!(r.longest(), 0);
}

/// What it has seen it offers to the line's end, the reading left where it stood; what it has
/// not, it offers nothing of.
#[test]
fn it_offers_what_it_is_sure_comes_next() {
    let line = b"let total = price * count;\n";
    let chunk = line.repeat(40);
    let held = Rc::new(Held::new(&[&chunk]));
    let mut r = Recall::new(held);
    b"let total = pr".iter().for_each(|b| r.came(*b));
    let before = *r.chances();
    let offer = r.offer(0.5, 64);
    let bytes: Vec<u8> = offer.iter().map(|o| o.0).collect();
    assert_eq!(bytes, b"ice * count;\n");
    assert!(offer.iter().all(|o| o.1 >= 0.5));
    assert_eq!(*r.chances(), before, "the reading stands where it stood");
    assert_eq!(r.text(), b"let total = pr");
    assert_eq!(r.offer(0.5, 3).len(), 3);
    assert!(r.offer(1.1, 64).is_empty() && r.offer(0.5, 0).is_empty());
}

#[test]
fn nothing_held_still_reads() {
    let held = Rc::new(Held::new(&[]));
    let mut r = Recall::new(held);
    let spent = bits(&mut r, b"abc abc abc");
    assert!(spent.is_finite() && spent > 0.0);
}

/// Texts with words, lines, brackets, strings and comments, so that every sight sees something.
fn wordy_text(rng: &mut Rng, words: usize) -> Vec<u8> {
    const WORDS: [&str; 14] = [
        "fn ", "let ", "x", "y1", " = ", "(", ")", ";\n", "    ", "foo", "bar(", ", ", "// a\n",
        "\"s\"",
    ];
    (0..words).flat_map(|_| WORDS[(rng.next() % 14) as usize].bytes()).collect()
}

/// A shard kept as bytes opens as it was, says the same of any text, and is not opened when a
/// byte of it changed or is missing.
#[test]
fn a_shard_kept_as_bytes_opens_the_same() {
    let mut rng = Rng(5);
    let chunks: Vec<Vec<u8>> = (0..5).map(|i| wordy_text(&mut rng, 30 + 9 * i)).collect();
    let refs: Vec<&[u8]> = chunks.iter().map(|c| &c[..]).collect();
    let new = wordy_text(&mut rng, 50);
    let shard = Shard::new(&refs);
    let bytes = shard.save();
    let again = Shard::open(&bytes).expect("a shard saved opens");
    assert_eq!(again.save(), bytes);
    let asks = [Ask { text: &new, own: None }, Ask { text: refs[1], own: Some(1) }];
    let (a, b) = (tell(&Index::of(vec![shard]), &asks), tell(&Index::of(vec![again]), &asks));
    assert!(a == b, "a shard opened says what the shard saved says");
    for at in [0, 9, 17, 30, bytes.len() / 2, bytes.len() - 1] {
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        assert!(Shard::open(&bad).is_none(), "byte {at} changed");
    }
    assert!(Shard::open(&bytes[..bytes.len() - 1]).is_none());
    assert!(Shard::open(&[]).is_none());
    assert!(Shard::open(&Shard::new(&[]).save()).is_some(), "a shard of nothing");
}

/// A library asked part by part, each shard by itself and never two in memory, reads a text to
/// the bit as the whole library held at once does: what the parts say adds, in any order, and
/// the weights are learned on the same chunks, each left out by the part that holds it.
#[test]
fn a_library_asked_part_by_part_reads_as_one_held() {
    let mut rng = Rng(11);
    let chunks: Vec<Vec<u8>> = (0..9).map(|i| wordy_text(&mut rng, 40 + 7 * i)).collect();
    let refs: Vec<&[u8]> = chunks.iter().map(|c| &c[..]).collect();
    let new: Vec<Vec<u8>> = (0..3).map(|_| wordy_text(&mut rng, 60)).collect();
    for most in [MOST, 700, 300] {
        let whole = Rc::new(Held::with(&refs, most, 1));
        let groups = Index::cut(&refs, most);
        let flat: Vec<&[u8]> = groups.iter().flatten().copied().collect();
        let all: usize = flat.iter().map(|c| c.len()).sum();
        let warm: Vec<usize> = Held::warms(flat.len(), all).collect();
        let warm_texts: Vec<&[u8]> = warm.iter().map(|i| flat[*i]).collect();
        let (mut parts, mut before) = (Vec::new(), 0);
        for group in &groups {
            // A warm chunk is this part's own if it is one of its chunks.
            let own = |i: usize| i.checked_sub(before).filter(|local| *local < group.len());
            let mut asks: Vec<Ask> =
                warm.iter().map(|&i| Ask { text: flat[i], own: own(i) }).collect();
            asks.extend(new.iter().map(|t| Ask { text: t, own: None }));
            // Each part from its bytes, as a shelf keeps it.
            let shard = Shard::open(&Shard::new(group).save()).expect("opens");
            parts.push(tell(&Index::of(vec![shard]), &asks));
            before += group.len();
        }
        assert!(most == MOST || parts.len() > 1, "cut into several shards");
        let (mut told, mut back) = (Told::default(), Told::default());
        parts.iter().for_each(|p| told.add(p));
        parts.iter().rev().for_each(|p| back.add(p));
        assert!(told == back, "what the parts say adds in any order");
        let beside = Rc::new(Held::beside(told, &warm_texts));
        let (mut a, mut b) = (Recall::new(whole), Recall::new(beside));
        for (j, text) in new.iter().enumerate() {
            b.of(warm.len() + j);
            for (at, &byte) in text.iter().enumerate() {
                let (x, y) = (*a.chances(), *b.chances());
                let same = x.iter().zip(&y).all(|(x, y)| x.to_bits() == y.to_bits());
                assert!(same, "shards of {most}: text {j}, place {at}");
                a.came(byte);
                b.came(byte);
            }
            a.end();
            b.end();
        }
    }
}
