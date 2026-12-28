//! A member's node beside a strong model ([`crate::pair`]): the lists the model gave for texts
//! this node holds out, as the pool brings them, and what the two then read those texts in.
//!
//! The node is asked for its rows and nothing else: it keeps no card for the model's sake,
//! credits it nothing and tells no one of it, and the open node ([`crate::member`]) is not here
//! at all. A text the node does not hold, or lists that do not fit it, are left out.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::rc::Rc;

use recall::Recall;
use weave::{Rows, Weave};

use crate::Node;
use crate::member::unhex;
use crate::pair::{Bits, Lists, Pair};
use crate::tape::{Use, role, tokens};

/// The most bytes of one text's lists.
const LISTS: usize = 4 << 20;
/// The lines that ask for figures between two readings of lists that did not change: the node's
/// cards change meanwhile.
const AGAIN: u32 = 10;
/// The parts of a nat what a model spent comes in.
const PARTS: f64 = 2048.0;

/// What a model said of the texts held out here: whose lists they are (a number the pool gives
/// each reader); the lists coming, their text's name first; those here, each with what the
/// model alone spent on the text; whether some came since a reading last began, and the
/// lines that asked for figures since; the reading under way; and the figures of the last one,
/// as the member says them.
#[derive(Default)]
pub struct Beside {
    number: u32,
    coming: (u64, Vec<u8>),
    lists: BTreeMap<u64, (u64, Lists)>,
    fresh: bool,
    waited: u32,
    under: Option<Under>,
    pub said: String,
}

/// A reading under way: the texts still to be read, the next one last, how far the joins have
/// learned, and for each kind of text its bytes, what the node and the two spent on them, and
/// what the model alone did.
#[derive(Default)]
struct Under {
    left: Vec<u64>,
    reader: Reader,
    sums: [(usize, Bits, u64); 3],
}

impl Beside {
    /// Takes in a word of the pool's: whose lists, the text's name, what the model spent on it,
    /// how many bytes its records are, where this part of them begins, and the part in hex.
    pub fn hear(&mut self, word: &str, node: &Node) {
        let mut parts = word.split(',');
        let mut number = || parts.next().and_then(|n| n.parse::<u64>().ok());
        let numbers = (number(), number(), number(), number(), number());
        let (Some(by), Some(name), Some(nats), Some(whole), Some(at)) = numbers else { return };
        let (Some(part), Ok(by)) = (parts.next().and_then(unhex), u32::try_from(by)) else {
            return;
        };
        if by != self.number {
            // Another model's: never read together with the last one's.
            *self = Beside { number: by, ..Beside::default() };
        }
        if at == 0 {
            self.coming = (name, Vec::new());
        }
        let (coming, records) = &mut self.coming;
        let end = records.len() + part.len();
        if *coming != name || at != records.len() as u64 || end > LISTS.min(whole as usize) {
            return;
        }
        records.extend(part);
        if records.len() as u64 == whole {
            let len = node.tape.chunks.get(&name).map_or(0, Vec::len);
            if let Ok(lists) = Lists::read(&std::mem::take(records), len) {
                self.lists.insert(name, (nats, lists));
                self.fresh = true;
            }
        }
    }

    /// Figures are asked for: a reading of the texts there are lists for begins, if it is time.
    /// Those cards are judged by that every device has come first, then those only tested on,
    /// then this device's own.
    pub fn figure(&mut self, node: &Node) {
        self.waited += 1;
        let due = self.fresh || self.waited >= AGAIN;
        if self.under.is_some() || self.lists.is_empty() || !due {
            return;
        }
        (self.fresh, self.waited) = (false, 0);
        let mut left: Vec<u64> = self.lists.keys().copied().collect();
        left.sort_by_key(|name| (kind(node, *name), *name));
        left.reverse();
        self.under = Some(Under { left, ..Under::default() });
    }

    /// Reads the next text of the reading under way, if there is one; whether there was. A line
    /// that reads one trains nothing: a text takes about what a slice of training does, so no
    /// line is longer for a model's sake. (A stranger is asked for a card when a line ends: a
    /// longer one now and then would tell it that a model is near.) After the last, the figures
    /// of each kind: its bytes, and the bits spent on them by the node alone, by the model alone
    /// (its own chance of each token that came) and by the two multiplied.
    pub fn step(&mut self, node: &mut Node) -> bool {
        let Some(under) = &mut self.under else { return false };
        let name = under.left.pop();
        let of = name.and_then(|n| Some((self.lists.get(&n)?, node.tape.chunks.get(&n)?.clone())));
        if let (Some(name), Some(((nats, lists), chunk))) = (name, of) {
            if let Some(bits) = under.reader.read(node, &chunk, lists) {
                let sum = &mut under.sums[kind(node, name)];
                (sum.0, sum.2) = (sum.0 + chunk.len(), sum.2.saturating_add(*nats));
                sum.1 += bits;
            }
        }
        if under.left.is_empty() {
            self.said = self.number.to_string();
            for (bytes, bits, nats) in under.sums {
                let model = nats as f64 / PARTS / std::f64::consts::LN_2;
                let each = [bits.node, model, bits.multiplied].map(|b| b.round() as u64);
                let _ = write!(self.said, ",{bytes},{},{},{}", each[0], each[1], each[2]);
            }
            self.under = None;
        }
        name.is_some()
    }
}

/// The kind of the text `name`: one cards are judged by that every device has, one they are only
/// tested on, or this device's own.
fn kind(node: &Node, name: u64) -> usize {
    match (node.common(name), role(name)) {
        (true, Use::Judge) => 0,
        (true, _) => 1,
        (false, _) => 2,
    }
}

/// A node reading texts beside a model's lists, one after another, by the rows its weave gives
/// ([`Node::reading`]'s): the weave, for the cards it joins, and the pair, each as the last text
/// left it.
#[derive(Default)]
pub struct Reader {
    weave: Option<(Vec<u64>, Weave)>,
    recall: Option<Recall>,
    pair: Pair,
}

impl Reader {
    /// What `text` cost, read beside `lists` (none: they do not fit it).
    pub fn read(&mut self, node: &mut Node, text: &[u8], lists: &Lists) -> Option<Bits> {
        node.settle();
        let held = node.held();
        let node = &*node;
        // (Of other cards than before, the weave begins anew; of other text held, the recall.)
        let cards: Vec<u64> = node.kept.iter().map(|k| k.name).collect();
        let same = self.weave.take().filter(|w| w.0 == cards);
        let new = || (cards, Weave::new(node.rows()));
        let (_, weave) = self.weave.insert(same.unwrap_or_else(new));
        let recall = self.recall.take().filter(|r| Rc::ptr_eq(r.held(), &held));
        let window = tokens(text);
        let mut judging = node.judging(&window, recall.unwrap_or_else(|| Recall::new(held)));
        let bits = self.pair.read(text, lists, |at, row| {
            if let Some(&before) = at.checked_sub(1).and_then(|at| text.get(at)) {
                weave.came(before);
                judging.step(before);
            }
            row.copy_from_slice(weave.chances(Rows::dense(judging.each())));
        });
        if let Some(&last) = text.last().filter(|_| bits.is_ok()) {
            weave.came(last);
            judging.step(last);
        }
        weave.end();
        self.recall = Some(judging.into_parts().1);
        bits.ok()
    }
}
