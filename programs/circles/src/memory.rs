//! What a node of the colony remembers: the best packing it knows of each size, who found it, and
//! whose each of its circles is.
//!
//! A node is one searching member, a device of many, or one day a machine that boots into nothing
//! else: each keeps the same memory by the same rule, and a packing is all that passes between
//! them. A find heard is checked, exactly, before anything believes it; it is kept only if it
//! beats what is known; and only what was kept is told on ([`Memory::news`]). So a better find
//! reaches every node through links of any shape, a false one dies where it is first heard, and
//! no node is asked, waited for or needed.

use crate::pack::{Circle, Pack, SIDE, of_hex, to_hex};

/// A rung of the ladder: a size, and the best sum of radii known for it in 10^-12 of the side.
pub type Step = (usize, u64);

/// The sizes the colony climbs, easiest first, with the best known for each: Packomania's table
/// of circles of any size in a square (www.packomania.com/csqv, November 2026).
pub const LADDER: [Step; 12] = [
    (10, 1_591_012_852_634),
    (20, 2_301_122_834_497),
    (26, 2_635_983_084_919),
    (32, 2_939_572_771_205),
    (40, 3_292_391_572_608),
    (50, 3_691_712_400_814),
    (60, 4_057_789_066_904),
    (75, 4_550_081_805_198),
    (100, 5_264_237_427_963),
    (120, 5_777_802_611_496),
    (150, 6_478_189_273_049),
    (200, 7_494_814_206_340),
];

/// A find beats the last by at least this many units: a gain past the digits a float settles.
pub const GAIN: i64 = 1 << 14;
/// A score this near the best known (in 10^-12) is the best known.
pub const NEAR: u64 = 1000;
/// A circle this near where one was, and as large, is that circle still.
const STILL: u64 = SIDE as u64 / 256;
/// The most finders a rung tells apart: those after count as the last.
const FINDERS: usize = 250;

/// A score in 10^-12 of the side.
pub fn trillionths(score: i64) -> u64 {
    ((u128::from(score.unsigned_abs()) * 1_000_000_000_000) >> 48) as u64
}

/// Who found what of a rung: how often they bettered it, and how far up it that took it in all
/// ([`climbed`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Finder {
    pub who: String,
    pub finds: u32,
    pub gain: u64,
}

/// All of a rung, from nothing to the best known, in millionths of a halving of what is left:
/// twenty halvings leave a millionth.
pub const CLIMB: u64 = 20_000_000;

/// How far up a rung whose best known is `known` a packing of `score` is (both in 10^-12), so
/// that each halving of what is left counts the same: the first steps are long and easy, the last
/// ones short and hard. One better than any known has climbed it twice.
pub fn climbed(score: u64, known: u64) -> u64 {
    match known.saturating_sub(score) {
        _ if score > known + NEAR => 2 * CLIMB,
        left if left <= NEAR => CLIMB,
        left => (((log2(known) - log2(left)) * 1_000_000) >> 32).min(CLIMB),
    }
}

/// log2 of `x` (not 0) in 2^-32: whole numbers alone, so every device gets the same.
fn log2(x: u64) -> u64 {
    let whole = 63 - u64::from(x.leading_zeros());
    let (mut y, mut part) = (u128::from(x) << (63 - whole), 0);
    for _ in 0..32 {
        y = (y * y) >> 63;
        part = part << 1 | (y >> 64) as u64;
        y >>= (y >> 64) as u32;
    }
    whole << 32 | part
}

/// A rung as a node knows it: its best packing (no circles: none yet), the count of the node's
/// finds when it came, whose it is and whose each circle is (places in `finders`), and its
/// finders.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rung {
    pub best: Pack,
    pub at: u64,
    pub by: u8,
    pub owners: Vec<u8>,
    pub finders: Vec<Finder>,
}

/// A node's memory of a ladder, and how many finds it has kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub ladder: &'static [Step],
    pub rungs: Vec<Rung>,
    pub finds: u64,
}

impl Default for Memory {
    fn default() -> Memory {
        Memory::new(&LADDER)
    }
}

impl Rung {
    /// Who found its best.
    pub fn who(&self) -> &str {
        self.finders.get(usize::from(self.by)).map_or("", |f| &f.who)
    }

    /// The rung on one line, for a node to remember when it next starts: its best and whose each
    /// circle is, in hex, and who found it; then, each after a tab, a finder's finds, gain and
    /// name.
    pub fn line(&self) -> String {
        let mut s =
            [&self.best.hex(), " ", &to_hex(&self.owners), " ", &self.by.to_string()].concat();
        for f in &self.finders {
            s.extend(["\t", &f.finds.to_string(), " ", &f.gain.to_string(), " ", &f.who]);
        }
        s
    }

    /// The rung a line says, if all it names is there; [`Memory::restore`] checks its packing.
    pub fn parse(line: &str) -> Option<Rung> {
        let mut parts = line.split('\t');
        let mut head = parts.next()?.split(' ');
        let (best, owners) = (Pack::from_hex(head.next()?)?, of_hex(head.next()?)?);
        let by: u8 = head.next()?.parse().ok()?;
        let finder = |p: &str| {
            let mut p = p.splitn(3, ' ');
            let (finds, gain) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
            Some(Finder { who: p.next()?.into(), finds, gain })
        };
        let finders = parts.map(finder).collect::<Option<Vec<Finder>>>()?;
        let named = |i: &u8| usize::from(*i) < finders.len();
        let whole = owners.len() == best.circles.len() && finders.len() <= FINDERS;
        let whole = whole && owners.iter().chain([&by]).all(named);
        whole.then_some(Rung { best, at: 0, by, owners, finders })
    }
}

impl Memory {
    pub fn new(ladder: &'static [Step]) -> Memory {
        Memory { ladder, rungs: vec![Rung::default(); ladder.len()], finds: 0 }
    }

    /// The rung packing `p` betters: it is one, checked exactly, of a size of the ladder, and
    /// beats what is known.
    fn betters(&self, p: &Pack) -> Option<usize> {
        let rung = self.ladder.iter().position(|s| s.0 == p.circles.len())?;
        let gain = p.score() - self.rungs[rung].best.score();
        (gain >= GAIN && p.check().is_ok()).then_some(rung)
    }

    /// A rung this node kept before it last stopped, with all it knew of who found what: taken
    /// up if its packing betters what is known.
    pub fn restore(&mut self, rung: Rung) -> bool {
        let Some(i) = self.betters(&rung.best) else { return false };
        self.finds += 1;
        self.rungs[i] = Rung { at: self.finds, ..rung };
        true
    }

    /// A packing `who` found: kept, and to be told on (true), if it betters what is known.
    pub fn hear(&mut self, who: &str, p: &Pack) -> bool {
        let Some(i) = self.betters(p) else { return false };
        let at = |p: &Pack| climbed(trillionths(p.score()), self.ladder[i].1);
        let gain = at(p) - at(&self.rungs[i].best);
        let rung = &mut self.rungs[i];
        let me = match rung.finders.iter().position(|f| f.who == who) {
            Some(i) => i,
            None if rung.finders.len() < FINDERS => {
                rung.finders.push(Finder { who: who.into(), ..Finder::default() });
                rung.finders.len() - 1
            }
            None => FINDERS - 1,
        };
        let f = &mut rung.finders[me];
        (f.finds, f.gain) = (f.finds + 1, f.gain + gain);
        let still = |a: &Circle, b: &Circle| (0..3).all(|k| a[k].abs_diff(b[k]) < STILL);
        let owner = |c: &Circle| {
            let was = rung.best.circles.iter().position(|b| still(b, c));
            was.map_or(me as u8, |i| rung.owners[i])
        };
        rung.owners = p.circles.iter().map(owner).collect();
        self.finds += 1;
        (rung.best, rung.at, rung.by) = (p.clone(), self.finds, me as u8);
        true
    }

    /// The finder `was` is `who` from now on: a device that just learned its own name.
    pub fn rename(&mut self, was: &str, who: &str) {
        for f in self.rungs.iter_mut().flat_map(|r| &mut r.finders).filter(|f| f.who == was) {
            f.who = who.into();
        }
    }

    /// The rungs bettered since this node had kept `since` finds: what to tell one who has heard
    /// everything up to then.
    pub fn news(&self, since: u64) -> impl Iterator<Item = &Rung> {
        self.rungs.iter().filter(move |r| r.at > since)
    }

    /// Whether rung `i` is as good as the best known.
    pub fn done(&self, i: usize) -> bool {
        trillionths(self.rungs[i].best.score()) + NEAR >= self.ladder[i].1
    }
}
