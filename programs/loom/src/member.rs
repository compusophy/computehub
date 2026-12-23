//! A node of the loom on its console: the pool runs it on a core, feeds it lines and reads its
//! answers. A line in is the steps to train, a seed, then words: `w` and the device's name (the
//! first line's makes the node; a later one is its name from then on), `t` and text to learn from, `p` and text every device
//! has (the text all start from: learned from as any, and what a given text is judged by), `c` and a card heard on a link,
//! `s` and how a text begins, for the node to write on from, `g` and a text given to the public
//! tape ([`crate::gift`]), each in hex, and `x` and the name of a gift to forget. The answer is the steps trained, then what the node's mix and its counts alone
//! spend on the text it judges by, in bits, that text's bytes, the bytes it learns from and the
//! steps of the card it is training; then a word for each card it keeps (`k`: name, parent,
//! steps, parameters, maker, and a method's or a look's text), each card of its own it has not yet told (`c`, in hex), and each
//! maker its ledger credits (`l`: bits, maker), and a text it was asked to write (`s`, in hex: how
//! it began and what the node wrote after, [`WRITE`] bytes at most, ended at a line's end; held to
//! applang's lexer and parser where it began as a program begins: see [`wrote`]), and for each
//! gift it was given, whether it keeps it (`g`: the name of the gift's bytes, then 1, 0, or 2: it would if the gifts it keeps told it less of what it holds out). A line that brings text, or a gift to keep or forget, is only learned from;
//! any other trains the node's line, tries a method and, every [`OFFER`] steps, offers the line.

use std::fmt::Write;

use crate::node::Taken;
use crate::{Card, Gift, Limits, Node};

/// What a node in a tab can hold: a network of the two smaller shapes, twelve cards, judged on a
/// third of the text a lab node judges on (a tab has one core and no vector unit to spare).
pub const LIMITS: Limits = Limits { most: 80_000, keep: 12, judge: 5000 };
/// The steps a line trains between two offers: an offer reads all the judged text.
pub const OFFER: usize = 100;
/// The most steps of one line in, whatever it asks.
pub const MOST: usize = 500;
/// The most bytes of a text's beginning that are taken, the most the node writes after it, and
/// how it draws: by chance, a little surer than the chances say.
pub const BEGIN: usize = 200;
pub const WRITE: usize = 480;
pub const HEAT: f32 = 0.75;
/// The bytes written past which a text held to the language ends where it first parses whole.
pub const WHOLE: usize = 200;

/// The node, the steps trained since its line was offered, and how many of the cards it kept it
/// has told.
pub struct Member {
    pub node: Node,
    since: usize,
    told: usize,
}

pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 15)]));
    }
    s
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let digit = |c: u8| char::from(c).to_digit(16).map(|d| d as u8);
    let pair = |p: &[u8]| Some(digit(p[0])? << 4 | digit(*p.get(1)?)?);
    s.as_bytes().chunks(2).map(pair).collect()
}

/// A member's answer to `line` (see the top). The same lines get the same answers on every
/// device of one kind; devices whose floats round apart may keep different cards, and nothing
/// needs them to agree.
pub fn answer(line: &str, member: &mut Option<Member>) -> String {
    let mut words = line.split(' ');
    let mut number = || words.next().and_then(|w| w.parse::<u64>().ok()).unwrap_or(0);
    let (steps, seed) = ((number() as usize).min(MOST), number());
    let words: Vec<&str> = words.collect();
    let said =
        |kind: char| words.iter().filter_map(move |w| w.strip_prefix(kind)).filter_map(unhex);
    let who = said('w').next().map(|w| String::from_utf8_lossy(&w).into_owned());
    let m = member.get_or_insert_with(|| {
        let mut node = Node::new(who.as_deref().unwrap_or(""), LIMITS, seed, 1);
        // What it keeps it changes as programs: they reach what no method says (docs/loom.md).
        node.looks = true;
        Member { node, since: 0, told: 0 }
    });
    if let Some(who) = who {
        m.node.who = who;
    }
    let mut learned = false;
    for text in said('p') {
        m.node.learn_public(&text);
        learned = true;
    }
    for text in said('t') {
        m.node.learn(&text);
        learned = true;
    }
    // Counts lent are measured in the lab and not taken in a tab: what a card lends is what a
    // text said, and no link here is asked for that by a card.
    let cards = said('c').filter_map(|b| Card::read(&b, LIMITS.most));
    for card in cards.filter(|c| c.lent().is_none()) {
        m.node.hear(card);
    }
    // Gifts of the public tape to forget, then those given, each kept or refused by the
    // node's rule for one (in that order: a gift forgotten and given again in one line is
    // kept). Either reads all the held-out text again: no training in such a line.
    for name in said('x').filter_map(|n| Some(u64::from_be_bytes(n.try_into().ok()?))) {
        learned |= m.node.forget(name);
    }
    // (What is no gift costs nothing to refuse, and holds up no training.)
    let given: Vec<(u64, Option<Gift>)> =
        said('g').map(|b| (crate::gift::named(&b), Gift::read(&b))).collect();
    let read: Vec<Gift> = given.iter().filter_map(|g| g.1.clone()).collect();
    learned |= !read.is_empty();
    let mut verdicts = m.node.take_all(&read).into_iter();
    let mut gifts = String::new();
    for (name, gift) in &given {
        let word = match gift.as_ref().and_then(|_| verdicts.next()) {
            Some(Taken::Kept) => 1,
            Some(Taken::Full) => 2,
            Some(Taken::Refused) | None => 0,
        };
        let _ = write!(gifts, " g{name:016x},{word}");
    }
    let mut trained = 0;
    if !learned && m.node.train(steps) {
        (trained, m.since) = (steps, m.since + steps);
        // A way of looking costs a count of the text to try, and has saved more than any network.
        m.node.propose();
        if m.since >= OFFER {
            m.node.offer();
            m.since = 0;
        }
    }
    let (bits, judged) = m.node.bits();
    let counts = m.node.counts_bits();
    let mut out = format!(
        "{trained} {} {judged} {} {} {}",
        bits.round() as u64,
        counts.round() as u64,
        m.node.learned(),
        m.node.steps()
    );
    for k in &m.node.kept {
        let c = &k.card;
        let _ = write!(
            out,
            " k{:016x},{:016x},{},{},{},{}",
            k.name,
            c.parent,
            c.steps,
            c.params(),
            hex(c.maker.as_bytes()),
            hex(c.text().unwrap_or_default().as_bytes())
        );
    }
    for card in m.node.news(m.told).filter(|c| c.maker == m.node.who) {
        let _ = write!(out, " c{}", hex(&card.bytes()));
    }
    m.told = m.node.told.len();
    for (maker, bits) in &m.node.ledger {
        let _ = write!(out, " l{},{}", bits.round() as u64, hex(maker.as_bytes()));
    }
    out.push_str(&gifts);
    if let Some(begin) = said('s').next() {
        let _ = write!(out, " s{}", hex(&wrote(&mut m.node, &begin, seed)));
    }
    out
}

/// A text begun with `begin` (its first [`BEGIN`] bytes) and written on by `node`'s mix, the
/// dice set by `seed`: up to [`WRITE`] bytes more.
///
/// Where `begin` is how an applang program can begin (nothing is), the writing is held to
/// the language: only a byte that its lexer takes and after which its parser finds no error in
/// what is whole is written (`applang_syntax::prefix`; names and types are not looked at), and
/// the text ends at the last line's end where it parses as a whole program, at the first such
/// past [`WHOLE`] bytes written. Else, and where nothing parsed whole, it ends at the last
/// line's end.
pub fn wrote(node: &mut Node, begin: &[u8], seed: u64) -> Vec<u8> {
    use applang_syntax::prefix::{Lex, parses};
    let begin = &begin[..begin.len().min(BEGIN)];
    let (mut w, mut rng) = (node.writer(), tiny::Rng::new(seed));
    begin.iter().for_each(|b| _ = w.push(*b));
    let mut lex = Lex::default();
    let program = |text: &[u8], lex: &Lex, end: bool| {
        std::str::from_utf8(text).is_ok_and(|t| parses(t, lex, end))
    };
    let held = lex.feed(begin) && program(begin, &lex, false);
    let mut whole = None;
    for _ in 0..WRITE {
        // A byte the language allows after the text so far: plain characters only.
        let mut allowed = |text: &[u8], b: u8| {
            let (mut after, mut next) = (lex.clone(), text.to_vec());
            next.push(b);
            !held || (b.is_ascii() && after.feed(&[b]) && program(&next, &after, false))
        };
        let Some(b) = w.draw_where(HEAT, &mut rng, &mut allowed) else { break };
        if held {
            lex.feed(&[b]);
            if b == b'\n' && program(w.text(), &lex, true) {
                whole = Some(w.text().len());
                if w.text().len() >= begin.len() + WHOLE {
                    break;
                }
            }
        }
    }
    let text = w.text();
    let line = text.iter().rposition(|b| *b == b'\n').filter(|at| *at >= begin.len());
    text[..whole.unwrap_or(line.map_or(text.len(), |at| at + 1))].to_vec()
}

/// The program's `work`: echo off, `ready`, then each line answered, until the console ends.
pub fn work() -> std::io::Result<()> {
    use std::io::{BufRead, BufReader, Write};
    let ctl = std::fs::OpenOptions::new().write(true).open("/dev/consctl");
    ctl.and_then(|mut c| c.write_all(b"echooff"))?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "ready")?;
    out.flush()?;
    let mut member = None;
    // A line may carry a card: read in the console's largest pieces.
    for line in BufReader::with_capacity(64 << 10, std::io::stdin().lock()).lines() {
        writeln!(out, "{}", answer(&line?, &mut member))?;
        out.flush()?;
    }
    Ok(())
}
