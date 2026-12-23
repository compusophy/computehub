//! The dice: a look changed a little by chance into another look that still runs. A change
//! is small and of a kind that can mean something: a thing more or fewer to see, a thing seen
//! taken from another look with the registers it needs, a new register after one of a few
//! shapes (a number held since something happened, a count, a hash of what came since, the
//! last few of some kind of byte), a thing seen made coarser, a number or a kind of byte in a
//! rule made another.

use crate::{Class, Expr, Look, Op, SEEN, rename};

/// The ways of looking every device knows from the start: each sees one thing.
const KNOWN: [&str; 12] = [
    "word = wordy ? mix(word, b) : 0; see word @tape",
    "word = wordy ? mix(word, b) : 0; prev = !wordy && word ? word : prev; see prev @tape",
    "word = wordy ? mix(word, b) : 0; \
     first = nl ? 0 : !wordy && word && !first ? word : first; see first @tape",
    "col = nl ? 0 : col + 1; \
     line = nl ? 0 : line * 1099511628211 + b + 1 \
     - (col >= 24 ? (back(24) + 1) * 2785380968597940833 : 0); see line @tape",
    "col = nl ? 0 : col + 1; ind = nl ? 0 : ind == col && b == ' ' ? ind + 1 : ind; \
     see min(ind, 31) @tape",
    "col = nl ? 0 : col + 1; see min(col, 63) @tape",
    "depth = open ? min(depth + 1, 255) : close ? max(depth, 1) - 1 : depth; \
     see min(depth, 15) @tape",
    "quote = nl ? 0 : b == '\"' ? !quote : quote; see quote @tape",
    "mark = wordy || blank || nl ? mark : b; see mark @tape",
    "last = last << 8 | b; see last & 255 @tape",
    "last = last << 8 | b; see last & 65535 @tape",
    "last = last << 8 | b; far = far << 8 | last >> 56; see far & 255 @tape",
];

/// The bytes a new rule may wait for.
const MARKS: &[u8] = b"()[]{}\"',;:.=+-*/<>!&|#@ \n";

type Dice<'a> = &'a mut dyn FnMut(usize) -> usize;

fn bx(e: Expr) -> Box<Expr> {
    Box::new(e)
}

fn bin(op: Op, a: Expr, b: Expr) -> Expr {
    Expr::Bin(op, bx(a), bx(b))
}

fn choice(c: Expr, a: Expr, b: Expr) -> Expr {
    Expr::If(bx(c), bx(a), bx(b))
}

fn is(class: Class) -> Expr {
    Expr::Is(class, bx(Expr::Byte))
}

/// The registers `e` reads.
fn reads(e: &Expr) -> Vec<usize> {
    let mut out = Vec::new();
    e.each(&mut |n| {
        if let Expr::Reg(r) = n {
            out.push(*r);
        }
    });
    out
}

impl Look {
    /// The ways of looking every device knows from the start (see [`KNOWN`]).
    pub fn known() -> Vec<Look> {
        KNOWN.iter().filter_map(|t| Look::parse(t).ok()).collect()
    }

    /// A name no register here has: `base`, or `base` and a number.
    fn fresh(&self, base: &str) -> String {
        let taken = |n: &str| self.regs.iter().any(|r| r.0 == n);
        if !taken(base) {
            return base.into();
        }
        (2..).map(|i| format!("{base}{i}")).find(|n| !taken(n)).unwrap_or_default()
    }

    /// Brings `part`, a thing `from` sees, into this look, with the registers it reads: under
    /// their own names where this look has the same registers already, else as new ones. The
    /// thing as this look reads it.
    pub fn import(&mut self, from: &Look, part: &Expr) -> Expr {
        // The registers needed, each after those found before it.
        let mut need: Vec<usize> = Vec::new();
        let mut todo = reads(part);
        while let Some(r) = todo.pop() {
            if r < from.regs.len() && !need.contains(&r) {
                need.push(r);
                todo.extend(reads(&from.regs[r].1));
            }
        }
        need.sort_unstable();
        // One is here already if a register of its name has its rule, written the same, and
        // every register that rule reads is here already too.
        let here = |l: &Look, r: usize| {
            let (name, rule) = &from.regs[r];
            l.regs.iter().position(|mine| mine.0 == *name && l.rule(&mine.1) == from.rule(rule))
        };
        let mut same: Vec<bool> = need.iter().map(|r| here(self, *r).is_some()).collect();
        loop {
            let before = same.clone();
            for (i, r) in need.iter().enumerate() {
                let all = reads(&from.regs[*r].1)
                    .iter()
                    .all(|d| need.iter().position(|n| n == d).is_some_and(|at| before[at]));
                same[i] &= all;
            }
            if same == before {
                break;
            }
        }
        let mut place = vec![0; from.regs.len()];
        let mut new = Vec::new();
        for (i, r) in need.iter().enumerate() {
            match here(self, *r).filter(|_| same[i]) {
                Some(mine) => place[*r] = mine,
                None => {
                    place[*r] = self.regs.len();
                    self.regs.push((self.fresh(&from.regs[*r].0), Expr::Num(0)));
                    new.push(*r);
                }
            }
        }
        for r in new {
            let mut rule = from.regs[r].1.clone();
            rename(&mut rule, &place);
            self.regs[place[r]].1 = rule;
        }
        let mut part = part.clone();
        rename(&mut part, &place);
        part
    }

    /// The register that hashes the word being written, made if this look has none.
    fn word(&mut self) -> usize {
        let known = Look::parse(KNOWN[0]).ok();
        match known.and_then(|k| Some((self.import(&k, k.see.first()?), k))) {
            Some((Expr::Reg(r), _)) => r,
            _ => 0,
        }
    }

    /// Something to wait for, by chance.
    fn event(&mut self, dice: Dice) -> Expr {
        let not = |e: Expr| Expr::Not(bx(e));
        match dice(9) {
            0..=2 => is(Class::ALL[dice(Class::ALL.len())]),
            3 => not(is(Class::ALL[dice(Class::ALL.len())])),
            4..=6 => bin(Op::Eq, Expr::Byte, Expr::Num(MARKS[dice(MARKS.len())].into())),
            // A word ends; a word begins.
            7 => {
                let w = Expr::Reg(self.word());
                bin(Op::And, not(is(Class::Wordy)), w)
            }
            _ => {
                let w = Expr::Reg(self.word());
                bin(Op::And, is(Class::Wordy), not(w))
            }
        }
    }

    /// A number to keep, by chance: the byte, a register, a byte further back.
    fn value(&mut self, dice: Dice) -> Expr {
        match dice(6) {
            0..=2 => Expr::Byte,
            3 | 4 if !self.regs.is_empty() => Expr::Reg(dice(self.regs.len())),
            _ => Expr::Back(bx(Expr::Num(1 + dice(3) as u64))),
        }
    }

    /// A new register after one of the shapes (see the top), by chance: what to see of it.
    fn grow(&mut self, dice: Dice) -> Expr {
        let shape = dice(6);
        let event = self.event(dice);
        let value = self.value(dice);
        let reset = match dice(3) {
            0 => None,
            1 => Some(is(Class::Nl)),
            _ => Some(self.event(dice)),
        };
        let r = self.regs.len();
        let me = || Expr::Reg(r);
        let one = Expr::Num(1);
        let (rule, seen) = match shape {
            // Held since something happened.
            0 => (choice(event, value, me()), me()),
            // A count of it.
            1 => {
                let up = bin(Op::Min, bin(Op::Add, me(), one), Expr::Num(255));
                (choice(event, up, me()), bin(Op::Min, me(), Expr::Num(15)))
            }
            // A hash of what came with it.
            2 => (choice(event, bin(Op::Mix, me(), value), me()), me()),
            // The last few of it.
            3 => {
                let shifted = bin(Op::BitOr, bin(Op::Shl, me(), Expr::Num(8)), value);
                let most = [255, 65535, 16_777_215][dice(3)];
                (choice(event, shifted, me()), bin(Op::BitAnd, me(), Expr::Num(most)))
            }
            // Whether it has happened an odd number of times.
            4 => (choice(event, Expr::Not(bx(me())), me()), me()),
            // A hash of the run of it being read.
            _ => (choice(event, bin(Op::Mix, me(), Expr::Byte), Expr::Num(0)), me()),
        };
        let rule = match reset {
            Some(reset) if shape != 5 => choice(reset, Expr::Num(0), rule),
            _ => rule,
        };
        self.regs.push((self.fresh("r"), rule));
        seen
    }

    /// `e` among what is seen: one more, or in another's place.
    fn put(&mut self, e: Expr, dice: Dice) {
        if self.see.contains(&e) {
            return;
        }
        if self.see.len() < SEEN && dice(3) != 0 {
            self.see.push(e);
        } else {
            let at = dice(self.see.len());
            self.see[at] = e;
        }
    }

    /// The places of the nodes `want` holds of, counted through every rule and then what is
    /// seen.
    fn places(&self, want: impl Fn(&Expr) -> bool) -> Vec<usize> {
        let (mut at, mut out) = (0, Vec::new());
        let all = self.regs.iter().map(|r| &r.1).chain(&self.see);
        all.for_each(|e| {
            e.each(&mut |n| {
                if want(n) {
                    out.push(at);
                }
                at += 1;
            });
        });
        out
    }

    /// The node at a place [`Look::places`] gave.
    fn nth(&mut self, mut at: usize) -> Option<&mut Expr> {
        let all = self.regs.iter_mut().map(|r| &mut r.1).chain(self.see.iter_mut());
        for e in all {
            if let Some(n) = e.node(&mut at) {
                return Some(n);
            }
        }
        None
    }

    /// A thing every device knows how to see, by chance, brought into this look: the bytes just
    /// before (most often), bytes further back, or one of the others.
    fn part(&mut self, dice: Dice) -> Option<Expr> {
        let mask = |n: usize| (1u64 << (8 * n)) - 1;
        let text = match dice(12) {
            0..=2 => format!("last = last << 8 | b; see last & {} @tape", mask(1 + dice(5))),
            3 => {
                let (n, gap) = (1 + dice(2), 1 + dice(4));
                format!("last = last << 8 | b; see last >> {} & {} @tape", 8 * gap, mask(n))
            }
            // The word, the one before, the line's first, the line, the indent, the column,
            // the depth, and a quote or the last mark.
            at => KNOWN[(at - 4).min(7) + usize::from(at == 11 && dice(2) == 0)].into(),
        };
        let from = Look::parse(&text).ok()?;
        Some(self.import(&from, from.see.first()?))
    }

    /// One change, by chance (see the top); nothing, if the dice fell on what cannot be. Half
    /// the time it is a change a method could have had: a known thing more, fewer or another to
    /// see, or the other place to look.
    fn change(&mut self, dice: Dice, pool: &[Look]) {
        match dice(16) {
            0 | 1 if self.see.len() < SEEN => {
                if let Some(part) = self.part(dice).filter(|p| !self.see.contains(p)) {
                    self.see.push(part);
                }
            }
            2 | 3 if self.see.len() > 1 => _ = self.see.remove(dice(self.see.len())),
            0..=5 => {
                let at = dice(self.see.len());
                if let Some(part) = self.part(dice).filter(|p| !self.see.contains(p)) {
                    self.see[at] = part;
                }
            }
            6 | 7 => self.here = !self.here,
            // A thing another look kept sees.
            8 | 9 => {
                let Some(from) = pool.get(dice(pool.len().max(1))) else { return };
                let Some(part) = from.see.get(dice(from.see.len().max(1))) else { return };
                let part = self.import(from, part);
                self.put(part, dice);
            }
            10..=12 => {
                let seen = self.grow(dice);
                self.put(seen, dice);
            }
            // A thing seen made coarser, or what it was coarser of.
            13 => {
                let at = dice(self.see.len());
                let part = self.see[at].clone();
                let coarse = matches!(&part, Expr::Bin(Op::Min | Op::BitAnd | Op::Shr | Op::Ne, _, n)
                    if matches!(**n, Expr::Num(_)));
                self.see[at] = match (part, coarse && dice(2) == 0) {
                    (Expr::Bin(_, inner, _), true) => *inner,
                    (part, _) => match dice(4) {
                        0 => bin(Op::Min, part, Expr::Num([1, 3, 7, 15, 31][dice(5)])),
                        1 => {
                            bin(Op::BitAnd, part, Expr::Num([15, 255, 65535, 16_777_215][dice(4)]))
                        }
                        2 => bin(Op::Shr, part, Expr::Num([1, 2, 4, 8, 16, 32][dice(6)])),
                        _ => bin(Op::Ne, part, Expr::Num(0)),
                    },
                };
            }
            // A number made another.
            14 => {
                let at = self.places(|e| matches!(e, Expr::Num(_)));
                let Some(&at) = at.get(dice(at.len().max(1))) else { return };
                let roll = (dice(6), dice(MARKS.len()), dice(33) as u64);
                if let Some(Expr::Num(n)) = self.nth(at) {
                    *n = match roll.0 {
                        0 => n.wrapping_add(1),
                        1 => n.saturating_sub(1),
                        2 => n.wrapping_mul(2),
                        3 => *n / 2,
                        4 => MARKS[roll.1].into(),
                        _ => roll.2,
                    };
                }
            }
            // A kind of byte, a comparison or a joining made another.
            _ if dice(2) == 0 => {
                let swaps = |op: &Op| {
                    use Op::{And, Eq, Ge, Gt, Le, Lt, Ne, Or};
                    matches!(op, Or | And | Eq | Ne | Lt | Le | Gt | Ge)
                };
                let at = self.places(|e| {
                    matches!(e, Expr::Is(..)) || matches!(e, Expr::Bin(op, ..) if swaps(op))
                });
                let Some(&at) = at.get(dice(at.len().max(1))) else { return };
                let roll = (dice(Class::ALL.len()), dice(6));
                match self.nth(at) {
                    Some(Expr::Is(class, _)) => *class = Class::ALL[roll.0],
                    Some(Expr::Bin(op, ..)) => {
                        *op = match *op {
                            Op::Or => Op::And,
                            Op::And => Op::Or,
                            _ => [Op::Eq, Op::Ne, Op::Lt, Op::Le, Op::Gt, Op::Ge][roll.1],
                        }
                    }
                    _ => {}
                }
            }
            // A register read made another, or the byte read one further back.
            _ => {
                let at = self.places(|e| matches!(e, Expr::Reg(_) | Expr::Byte));
                let Some(&at) = at.get(dice(at.len().max(1))) else { return };
                let roll = (dice(self.regs.len().max(1)), 1 + dice(3) as u64);
                match self.nth(at) {
                    Some(Expr::Reg(r)) => *r = roll.0,
                    Some(e) => *e = Expr::Back(bx(Expr::Num(roll.1))),
                    None => {}
                }
            }
        }
    }

    /// This look changed a little, by chance: `dice(n)` is a draw below `n`, and `pool` other
    /// looks it may take a thing seen from. The look it gives fits, is tidy, and is another
    /// (failing that after many throws: this one looking in the other place).
    pub fn changed(&self, dice: Dice, pool: &[Look]) -> Look {
        for _ in 0..32 {
            let mut look = self.clone();
            look.change(dice, pool);
            let look = look.tidy();
            if look != *self && look.fits() {
                return look;
            }
        }
        Look { here: !self.here, ..self.clone() }
    }
}
