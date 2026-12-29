//! A node of the loom on its console: the pool runs it on a core, feeds it lines and reads its
//! answers.
//!
//! A line in is the steps to train, a seed, then words, what they bring in hex: `w` the
//! device's name (the first line's makes the node; a later one is its name from then on); `t`
//! text to learn from; `p` text every device has (the text all start from: learned from as
//! any, and what a given text is judged by); `c` a card heard on a link of this person's own
//! devices; `o` a card a stranger's tab sent; `s` how a text begins, for the node to write on
//! from; `g` a text given to the public tape ([`crate::gift`]); `x` the name of a gift to
//! forget; `m` a part of what a strong model of this person's thought likely in a text held
//! out here, for the node alone ([`Beside`]); `j` alone where this tab joins the public loom;
//! and `v` alone where the pool asks for the figures.
//!
//! The answer is the steps trained, then what the node's mix and its counts alone spend on
//! the text it judges by, in bits, that text's bytes, the bytes it learns from and the steps
//! of the card it is training; then a word for each card it keeps (`k`: name, parent, steps,
//! parameters, maker, and a method's or a look's text), each card of its own it has not yet
//! told (`c`, in hex), each maker its ledger credits (`l`: bits, maker); the node's figure
//! (`r`: the bits its weave spends reading the text it judges by, and that text's bytes); of
//! the open node ([`Member`]), what its mix spends on the text every device holds out, that
//! text's bytes, what its counts alone spend, and its figure: the bits its weave spends on
//! that text, the bytes read and the reading's digest (`b`), the name of each card it keeps
//! (`o`) and each card its dice made that it has not yet told (`d`, in hex); for each gift
//! given, whether it is kept (`g`: the name of the gift's bytes, then 1, 0, or 2: it would be
//! if the gifts kept told less of what is held out); and a text it was asked to write (`s`,
//! in hex: how it began and what the node wrote after, [`WRITE`] bytes at most, ended at a
//! line's end; held to applang's lexer and parser where it began as a program begins: see
//! [`written`]); and once a model's lists are here, what it and the node read those texts in,
//! apart and together (`v`: [`Beside::figure`]).
//!
//! A figure is a reading ([`Node::reading`]), made after all else in a line, and only in a
//! line that asks for one: the node's in every line with `v` or `s`, never skipped, so that
//! no card kept for this device's own text shows as a longer line after it; the open node's
//! in a line with `v` where what it holds changed ([`Node::key`]: all of it public). Any
//! other line says the figures last made (0 before any). The keeping and the six numbers
//! that lead the answer are the mix's, as they always were.
//!
//! A line that brings text, or a gift to keep or forget, is only learned from; any other
//! trains the node's line, tries a way of looking and, every [`OFFER`] steps, offers the line.

use std::fmt::Write;

use crate::node::{Reading, Taken};
use crate::{Beside, Card, Gift, Limits, Node};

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

/// What the open node can hold: as many cards, judged on as much, and no network (a network
/// is trained on a device's own text, and is no stranger's to have).
pub const OPEN: Limits = Limits { most: 0, keep: LIMITS.keep, judge: LIMITS.judge };
/// The open node's seed from the node's: another stream of dice altogether (a seed a step
/// on would be the same stream, a draw behind).
fn apart(seed: u64) -> u64 {
    (seed ^ 0x6f70_656e_206c_6f6f).rotate_left(29).wrapping_mul(0xbf58_476d_1ce4_e5b9)
}

/// The node, the steps trained since its line was offered, and how many of the cards it kept it
/// has told; and the open node, with how many of its cards were told; and the figures last
/// made: the node's reading's bits (rounded) and bytes, and the open node's with the reading's
/// digest and the key of what it held.
///
/// The open node is what this device shows strangers. It is given the text every device
/// has (`p`), the gifts of the public tape and the cards strangers sent (`o`), and never a
/// byte of this device's own text, nor a card that came by it: so which gifts it keeps and
/// which cards it keeps and makes, all a stranger's tab is ever told, say nothing of what
/// only this device holds. The node itself reads by everything, hears what the open node
/// hears and finds, and is told of by no one but this person's own devices.
pub struct Member {
    pub node: Node,
    pub open: Node,
    since: usize,
    told: usize,
    shown: usize,
    /// Cards the open node was given or made that the node is yet to hear: it hears them in
    /// a line that brings it no text of its own, so that it judges them by all it holds.
    later: Vec<Card>,
    read: (u64, usize),
    /// The cards the node kept when it last read, by name in order: the figure is of them.
    read_cards: Vec<u64>,
    open_read: (u64, usize, u64),
    /// What the open node last read the text it only tests on in ([`Node::tested`]): bits, bytes.
    open_test: (u64, usize),
    open_key: Option<u64>,
    /// The node beside a strong model of this person's: nothing of it reaches the open node.
    beside: Beside,
    /// The readings each node made, for tests.
    #[cfg(test)]
    pub(crate) passes: (u64, u64),
}

impl Member {
    /// A reading made: the open node's, or the node's.
    #[cfg(test)]
    fn passed(&mut self, open: bool) {
        if open { self.passes.1 += 1 } else { self.passes.0 += 1 }
    }

    #[cfg(not(test))]
    fn passed(&mut self, _: bool) {}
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
        let name = who.as_deref().unwrap_or("");
        let mut node = Node::new(name, LIMITS, seed, 1);
        let mut open = Node::new(name, OPEN, apart(seed), 1);
        // What they keep they change as programs: they reach what no method says (docs/loom.md).
        (node.looks, open.looks) = (true, true);
        #[rustfmt::skip]
        let member = Member { node, open, since: 0, told: 0, shown: 0, later: Vec::new(),
            read: (0, 0), read_cards: Vec::new(), open_read: (0, 0, 0), open_test: (0, 0), open_key: None,
            beside: Beside::default(),
            #[cfg(test)] passes: (0, 0) };
        member
    });
    if let Some(who) = who {
        m.node.who.clone_from(&who);
        m.open.who = who;
    }
    // `learned`: the line brought the node something to learn; `news`: it brought the open
    // node something (which this device's own text never is).
    let (mut learned, mut news) = (false, false);
    for text in said('p') {
        m.node.learn_public(&text);
        m.open.learn_public(&text);
        (learned, news) = (true, true);
    }
    let mut own = false;
    for text in said('t') {
        m.node.learn(&text);
        (learned, own) = (true, true);
    }
    // Counts lent are measured in the lab and not taken in a tab: what a card lends is what a
    // text said, and no link here is asked for that by a card.
    // (Only a card as it writes itself: the pool names a card by the bytes that came, and
    // one a node kept under another name the pool could neither offer nor keep.)
    let whole = |b: Vec<u8>, most: usize| Card::read(&b, most).filter(|c| c.bytes() == b);
    let cards = said('c').filter_map(|b| whole(b, LIMITS.most));
    for card in cards.filter(|c| c.lent().is_none()) {
        m.node.hear(card);
    }
    // A card a stranger's tab sent (or the open node kept before): a way of looking, never a
    // network. The open node judges it by what every device has, the node by all it holds.
    let ways = said('o').filter_map(|b| whole(b, OPEN.most));
    for card in ways.filter(|c| c.lent().is_none() && c.net().is_none()) {
        m.open.hear(card.clone());
        m.later.push(card);
    }
    // Gifts of the public tape to forget, then those given, each kept or refused by the
    // node's rule for one (in that order: a gift forgotten and given again in one line is
    // kept). Either reads all the held-out text again: no training in such a line.
    for name in said('x').filter_map(|n| Some(u64::from_be_bytes(n.try_into().ok()?))) {
        let was = m.open.forget(name);
        learned |= m.node.forget(name) | was;
        news |= was;
    }
    // (What is no gift costs nothing to refuse, and holds up no training.)
    let given: Vec<(u64, Option<Gift>)> =
        said('g').map(|b| (crate::gift::named(&b), Gift::read(&b))).collect();
    let read: Vec<Gift> = given.iter().filter_map(|g| g.1.clone()).collect();
    learned |= !read.is_empty();
    news |= !read.is_empty();
    // The open node's word is the device's: it holds nothing of this device's own to judge
    // by. What it keeps the node learns from too, with nothing asked.
    let taken = m.open.take_all(&read);
    for (gift, _) in read.iter().zip(&taken).filter(|t| *t.1 == Taken::Kept) {
        m.node.keep(gift);
    }
    let mut verdicts = taken.into_iter();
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
    // A text read beside a strong model's lists takes the place of the training alone.
    let read = !learned && m.beside.step(&mut m.node);
    if read || (!learned && m.node.train(steps)) {
        trained = if read { 0 } else { steps };
        m.since += trained;
        // A way of looking costs a count of the text to try, and has saved more than any network.
        m.node.propose();
        if m.since >= OFFER {
            m.node.offer();
            m.since = 0;
        }
    }
    // The open node tries a way of looking where this tab joins the public loom (`j`), in
    // every line that brought it nothing: by its own dice, on what every device has.
    if words.contains(&"j") && !news {
        m.open.propose();
    }
    // What the open node kept since it last said, the node hears: the looks dice found
    // before, and what its own dice made, which is told (`d`) for strangers' tabs to have.
    let found: Vec<Card> = m.open.news(m.shown).cloned().collect();
    m.shown = m.open.told.len();
    m.later.extend(found.iter().cloned());
    // The node hears what the open node heard and found, once its own text is all here: a
    // stranger's card comes when it comes, whatever this device is doing, and the node
    // judges a card once.
    if !own {
        for card in std::mem::take(&mut m.later) {
            m.node.hear(card);
        }
    }
    for word in words.iter().filter_map(|w| w.strip_prefix('m')) {
        m.beside.hear(word, &m.node);
    }
    // The figures, after all else, where the pool asks (`v`) or a text is to be written.
    let figures = words.contains(&"v");
    let begin = said('s').next();
    let reading = (figures || begin.is_some()).then(|| m.node.reading());
    let cards = |node: &Node| -> Vec<u64> {
        let mut names: Vec<u64> = node.kept.iter().map(|k| k.name).collect();
        names.sort_unstable();
        names
    };
    if let Some(r) = &reading {
        (m.read, m.read_cards) = ((r.bits.round() as u64, r.bytes), cards(&m.node));
        m.passed(false);
    }
    let key = figures.then(|| m.open.key()).filter(|k| m.open_key != Some(*k));
    if let Some(key) = key {
        let r = m.open.reading();
        (m.open_read, m.open_key) = ((r.bits.round() as u64, r.bytes, r.digest), Some(key));
        let (bits, bytes, _) = m.open.tested();
        m.open_test = (bits.round() as u64, bytes);
        m.passed(true);
    }
    if figures {
        m.beside.figure(&m.node);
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
    // A figure read before the node's cards last changed is of other cards (on a page loaded
    // anew, of none: the profile's come back a line later): none is said until it reads again,
    // and the window shows the plain mix's meanwhile.
    let read = if cards(&m.node) == m.read_cards { m.read } else { (0, 0) };
    let _ = write!(out, " r{},{}", read.0, read.1);
    let (bits, judged) = m.open.bits();
    let counts = m.open.counts_bits();
    let (read, bytes, digest) = m.open_read;
    let (bits, counts) = (bits.round() as u64, counts.round() as u64);
    let (test, tested) = m.open_test;
    let _ = write!(out, " b{bits},{judged},{counts},{read},{bytes},{digest},{test},{tested}");
    for k in &m.open.kept {
        let _ = write!(out, " o{:016x}", k.name);
    }
    for card in found.iter().filter(|c| c.maker == m.open.who) {
        let _ = write!(out, " d{}", hex(&card.bytes()));
    }
    out.push_str(&gifts);
    if !m.beside.said.is_empty() {
        let _ = write!(out, " v{}", m.beside.said);
    }
    if let (Some(begin), Some(reading)) = (begin, reading) {
        let _ = write!(out, " s{}", hex(&written(&mut m.node, &reading, &begin, seed)));
    }
    out
}

/// A text begun with `begin` (its first [`BEGIN`] bytes) and written on by `node`'s weave, the
/// dice set by `seed`: up to [`WRITE`] bytes more. The node reads its judged text first
/// ([`Node::reading`]), and writes on from where its weave ended ([`written`]).
pub fn wrote(node: &mut Node, begin: &[u8], seed: u64) -> Vec<u8> {
    let reading = node.reading();
    written(node, &reading, begin, seed)
}

/// [`wrote`], by a weave that begins where `reading` ended, if it was `node`'s reading of
/// what it holds now ([`Node::writer_from`]). The beginning teaches it, as any text given;
/// what it draws does not.
///
/// Where `begin` is how an applang program can begin (nothing is), the writing is held to
/// the language: only a byte that its lexer takes and after which its parser finds no error in
/// what is whole is written (`applang_syntax::prefix`; names and types are not looked at), and
/// the text ends at the last line's end where it parses as a whole program, at the first such
/// past [`WHOLE`] bytes written. Else, and where nothing parsed whole, it ends at the last
/// line's end.
pub fn written(node: &mut Node, reading: &Reading, begin: &[u8], seed: u64) -> Vec<u8> {
    use applang_syntax::prefix::{Lex, parses};
    let begin = &begin[..begin.len().min(BEGIN)];
    let (mut w, mut rng) = (node.writer_from(reading), tiny::Rng::new(seed));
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
