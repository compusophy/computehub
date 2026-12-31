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

use tiny::{By, Dev, Plain, Product};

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

/// A device whose GPU multiplies the larger of [`TIMED`] at least [`TWICE`] as fast as its
/// CPU (in hundredths) may hold a network this many times larger, the largest shape there
/// is: if its GPU then trains one faster than its CPU does, in [`STEP`] microseconds a step
/// at most (the node's own trial of each shape says: `Node::beyond`). Two seconds: on the
/// devices measured (docs: DESIGN.md, "A GPU on any device") the largest network by the GPU
/// moves about half again as many weights a second as the largest a tab's CPU trains, down
/// to a laptop of 2011 at 1.3 s a step; a device slower than that trains what a tab trains.
pub const LARGER: usize = 5;
pub const TWICE: u32 = 200;
pub const STEP: u64 = 2_000_000;
/// The products a multiplier is timed on, of the sizes a training step's are, for the
/// shapes a tab's node trains and for the largest: rows, columns, and the numbers of each that
/// are multiplied.
pub const TIMED: [(usize, usize, usize); 2] = [(512, 256, 64), (1024, 384, 96)];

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
    let most = m.node.limits.most;
    let cards = said('c').filter_map(|b| whole(b, most));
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

/// How many times faster than this crate `product` multiplies here, in hundredths: each makes
/// a product of `size` (rows, columns, the numbers of each multiplied) three times, after one
/// that is not timed (a GPU's first makes its program). 0 if it could not multiply.
pub fn faster(
    product: &mut dyn Product,
    (rows, cols, inner): (usize, usize, usize),
    mut now: impl FnMut() -> u64,
) -> u32 {
    let number = |i: usize| ((i * 2_654_435_761) % 1000) as f32 / 500.0 - 1.0;
    let (a, b): (Vec<f32>, Vec<f32>) =
        ((0..rows * inner).map(number).collect(), (0..cols * inner).map(number).collect());
    let mut out = vec![0f32; rows * cols];
    if !product.abt(&mut out, &a, &b, inner) {
        return 0;
    }
    let mut timed = |product: &mut dyn Product| {
        let began = now();
        let made = (0..3).all(|_| product.abt(&mut out, &a, &b, inner));
        made.then(|| now().saturating_sub(began).max(1))
    };
    let (Some(there), Some(here)) = (timed(product), timed(&mut Plain)) else { return 0 };
    (here.saturating_mul(100) / there).min(100_000) as u32
}

/// This device's GPU, as a program reaches it, if it answers and answers rightly; and how
/// many times faster than this crate it multiplies each of [`TIMED`], in hundredths.
fn gpu() -> Option<(Dev<std::fs::File>, [u32; 2])> {
    let file = std::fs::OpenOptions::new().read(true).write(true).open("/dev/gpu").ok()?;
    let mut dev = Dev::new(file);
    if !dev.works() {
        return None;
    }
    let began = std::time::Instant::now();
    let speeds = TIMED.map(|size| faster(&mut dev, size, || began.elapsed().as_micros() as u64));
    Some((dev, speeds))
}

/// The program's `bench`: what this device's GPU is worth to a node here, said in lines. First
/// how many times faster than this crate it multiplies each of [`TIMED`]; then, for each
/// shape a network may have, the time of a training step three ways: as a node without a GPU
/// trains (each sequence in turn, to the bit), a whole batch in one pass with this crate
/// multiplying, and that pass with the GPU multiplying; and the loss each ends at after the
/// same steps, which says the three learn alike.
pub fn bench() -> std::io::Result<()> {
    use crate::node::{BATCH, SHAPES, shape};
    use std::io::Write;
    use tiny::{Model, Rng, Trainer};
    let mut out = std::io::stdout().lock();
    let mut found = gpu();
    match &found {
        None => writeln!(out, "gpu: none that a program reaches here (/dev/gpu)")?,
        Some((_, [small, large])) => {
            let x = |s: &u32| format!("{}.{:02}", s / 100, s % 100);
            writeln!(
                out,
                "gpu: multiplies {}x as fast as the cpu (small), {}x (large)",
                x(small),
                x(large)
            )?;
        }
    }
    let mut by = found.take().map(|(dev, _)| By::new(dev));
    for s in SHAPES {
        let cfg = shape(s);
        let Ok(model) = Model::new(cfg, 7) else { continue };
        // Text of a kind: bytes that repeat with a little noise, the same for all three.
        let mut rng = Rng::new(11);
        let mut batch = || -> Vec<Vec<u32>> {
            let seq =
                |_| (0..=cfg.ctx).map(|i| ((i * 7 + rng.below(3)) % 97 + 32) as u32).collect();
            (0..BATCH).map(seq).collect()
        };
        let batches: Vec<_> = (0..4).map(|_| batch()).collect();
        // Each way: a step that is not timed, then three that are.
        let time = |mul: Option<&mut dyn tiny::Mul>| {
            let mut t = Trainer::new(model.clone(), 1);
            let (mut mul, mut loss, mut began) = (mul, 0.0, std::time::Instant::now());
            for (i, b) in batches.iter().enumerate() {
                if i == 1 {
                    began = std::time::Instant::now();
                }
                loss = match mul.as_deref_mut() {
                    Some(mul) => t.step_by(b, 2e-3, 1.0, mul).loss,
                    None => t.step(b, 2e-3, 1.0).loss,
                };
            }
            (began.elapsed().as_micros() as f64 / 3000.0, loss)
        };
        let (each, once) = (time(None), time(Some(&mut By::new(Plain))));
        write!(
            out,
            "{}x{}x{} ({} weights): a step {:.0} ms each sequence in turn, {:.0} ms a batch at once",
            s.0,
            s.1,
            s.2,
            cfg.params(),
            each.0,
            once.0
        )?;
        match by.as_mut() {
            Some(by) => {
                let (before, gpu) = (by.made, time(Some(by)));
                let made = (by.made - before) / 4;
                writeln!(
                    out,
                    ", {:.0} ms with the gpu ({made} products a step): {:.1}x; loss {:.3} {:.3} {:.3}",
                    gpu.0,
                    each.0 / gpu.0.max(0.001),
                    each.1,
                    once.1,
                    gpu.1
                )?;
            }
            None => writeln!(out, "; loss {:.3} {:.3}", each.1, once.1)?,
        }
        out.flush()?;
    }
    Ok(())
}

/// The program's `work`: echo off, `ready`, then each line answered, until the console ends.
///
/// A device gives its GPU as well as its CPU. Where the GPU multiplies the larger of
/// [`TIMED`] faster than this crate does here ([`faster`]), the node is given it and a clock:
/// each line it trains is then trained by whichever of the two is faster on that line, timed
/// on the line's own first steps (`node::TRIAL`), so the GPU makes the matrix products of the
/// networks it helps with and the CPU the rest, and all else of every step. A GPU at least
/// [`TWICE`] as fast lets the node try the networks larger than a tab's, the largest first:
/// it holds a shape of those only if the GPU trains it faster than the CPU and within
/// [`STEP`] a step, and then trains that, which a device without a GPU cannot. Each answer
/// then ends in a word of it, `u`: how many times faster the larger product, in hundredths,
/// the products the GPU has made, and its figure on the smaller. A GPU that is slower is
/// said and not used.
pub fn work() -> std::io::Result<()> {
    use std::io::{BufRead, BufReader, Write};
    let ctl = std::fs::OpenOptions::new().write(true).open("/dev/consctl");
    ctl.and_then(|mut c| c.write_all(b"echooff"))?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "ready")?;
    out.flush()?;
    let mut member = None;
    let (mut found, mut speeds) = (gpu(), [0, 0]);
    // A line may carry a card: read in the console's largest pieces.
    for line in BufReader::with_capacity(64 << 10, std::io::stdin().lock()).lines() {
        let mut said = answer(&line?, &mut member);
        if let (Some(m), Some((dev, [small, large]))) = (member.as_mut(), found.take()) {
            speeds = [small, large];
            if large > 100 {
                if large >= TWICE {
                    m.node.limits.most = LIMITS.most * LARGER;
                    (m.node.beyond, m.node.budget) = (LIMITS.most, STEP);
                }
                let began = std::time::Instant::now();
                m.node.mul = Some(Box::new(By::new(dev)));
                m.node.clock = Some(Box::new(move || began.elapsed().as_micros() as u64));
            }
        }
        // (And, last, its figure on the smaller product: what the choice above went by.)
        if let (Some(m), [small, 1..=u32::MAX]) = (member.as_ref(), speeds) {
            let made = m.node.mul.as_ref().map_or(0, |mul| mul.made());
            _ = write!(said, " u{},{made},{small}", speeds[1]);
        }
        writeln!(out, "{said}")?;
        out.flush()?;
    }
    Ok(())
}
