//! A node of the loom on its console: the pool runs it on a core, feeds it lines and reads its
//! answers. A line in is the steps to train, a seed, then words: `w` and the device's name (the
//! first line's makes the node; a later one is its name from then on), `t` and text to learn from, `c` and a card heard on a link,
//! each in hex. The answer is the steps trained, then what the node's mix and its counts alone
//! spend on the text it judges by, in bits, that text's bytes, the bytes it learns from and the
//! steps of the card it is training; then a word for each card it keeps (`k`: name, parent,
//! steps, parameters, maker, and a method's or a look's text), each card of its own it has not yet told (`c`, in hex), and each
//! maker its ledger credits (`l`: bits, maker). A line that brings text is only learned from;
//! any other trains the node's line, tries a method and, every [`OFFER`] steps, offers the line.

use std::fmt::Write;

use crate::{Card, Limits, Node};

/// What a node in a tab can hold: a network of the two smaller shapes, twelve cards, judged on a
/// third of the text a lab node judges on (a tab has one core and no vector unit to spare).
pub const LIMITS: Limits = Limits { most: 80_000, keep: 12, judge: 5000 };
/// The steps a line trains between two offers: an offer reads all the judged text.
pub const OFFER: usize = 100;
/// The most steps of one line in, whatever it asks.
pub const MOST: usize = 500;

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
    for text in said('t') {
        m.node.learn(&text);
        learned = true;
    }
    for card in said('c').filter_map(|b| Card::read(&b, LIMITS.most)) {
        m.node.hear(card);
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
    for k in m.node.news(m.told).filter(|k| k.card.maker == m.node.who) {
        let _ = write!(out, " c{}", hex(&k.card.bytes()));
    }
    m.told = m.node.told.len();
    for (maker, bits) in &m.node.ledger {
        let _ = write!(out, " l{},{}", bits.round() as u64, hex(maker.as_bytes()));
    }
    out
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
