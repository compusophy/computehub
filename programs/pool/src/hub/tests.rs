//! Two hubs linked for good: paired once, then, rebuilt from what each kept (a reload), meeting
//! again with no code, through a signal server and links simulated here.

use uiwire::relay::{Frame, to_desk as d, to_pool as p};

use super::bond::{self, Step};
use super::{Hub, fingerprint};
use crate::loom;
use crate::msg::Msg;

const AGENTS: [&str; 4] = [
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/141.0",
    "Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Firefox/146.0",
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Version/18.0 Safari/605.1.15",
    "Mozilla/5.0 (Linux; Android 15) Chrome/141.0 Mobile",
];
/// Each hub's key (the first four are named in the tests; a fifth hub and on only need one).
const KEYS: [&str; 8] = [
    "sha-256 AA:AA",
    "sha-256 BB:BB",
    "sha-256 CC:CC",
    "sha-256 DD:DD",
    "sha-256 EE:EE",
    "sha-256 FF:FF",
    "sha-256 A1:A1",
    "sha-256 B2:B2",
];

/// Hubs (two, or more where a test says so) and what lies between them: the server's codes
/// and mailboxes as api/signal keeps
/// them and the codes that wait in its public place, the links open (each end's hub and link),
/// every message sent on one, what each kept, every body posted, the clock; for each hub
/// whether a link it offers never opens (as between some browsers on one network); how many
/// codes were given; how many answers the function will still refuse (as another
/// instance of it does, that knows no such code); and when each code of the public place
/// was given, which the function forgets three minutes on; the codes whose answers were
/// read; how many asks of an answered code will be told it knows none (another instance);
/// and how many ms the function's word on an offer's answer (`poll`) takes to come back,
/// where its other words come at once (a page's posts are not answered in the order made),
/// with those on their way: when each is due, whose it is, its post, status and body; how
/// many offers the function will still refuse as enough from one address; and each time a
/// hub asked to be woken, when and how many ms on.
struct Net {
    hubs: Vec<Hub>,
    codes: Vec<(String, String, Option<String>)>,
    waiting: Vec<String>,
    sent: Vec<Msg>,
    open: Vec<[(usize, u32); 2]>,
    kept: Vec<String>,
    taped: Vec<String>,
    posted: Vec<String>,
    now: u32,
    deaf: Vec<bool>,
    made: usize,
    refuse: u32,
    waited: Vec<(String, u32)>,
    read: Vec<String>,
    blind: u32,
    slow: u32,
    late: Vec<(u32, usize, u32, u32, String)>,
    enough: u32,
    wakes: Vec<(usize, u32, u32)>,
}

/// Hub `h`'s description for its link `l`: its key, and where it came from.
fn sdp(h: usize, l: u32) -> String {
    ["v=0\r\na=fingerprint:", KEYS[h], "\r\na=mid:", &h.to_string(), ".", &l.to_string(), "\r\n"]
        .concat()
}

/// Where a description came from: its hub and link.
fn from(sdp: &str) -> Option<(usize, u32)> {
    let mid = sdp.lines().find_map(|l| l.strip_prefix("a=mid:"))?;
    let (h, l) = mid.split_once('.')?;
    Some((h.parse().ok()?, l.parse().ok()?))
}

impl Net {
    /// Two tabs started with what they kept.
    fn new(kept: [&str; 2]) -> Net {
        Net::of(&kept)
    }

    /// Tabs started with what they kept, one for each.
    fn of(kept: &[&str]) -> Net {
        let start = |(h, kept): (usize, &&str)| {
            let mut hub = Hub::default();
            let info = ["8 0 0 0\n", AGENTS[h % AGENTS.len()], "\n", kept].concat();
            hub.frame(Frame { op: p::INFO, data: info.into_bytes(), ..Frame::default() });
            hub
        };
        let hubs: Vec<Hub> = kept.iter().enumerate().map(start).collect();
        let (taped, deaf) = (vec![String::new(); hubs.len()], vec![false; hubs.len()]);
        let kept = kept.iter().map(|k| String::from(*k)).collect();
        let (codes, waiting, sent, open) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (posted, waited, read) = (Vec::new(), Vec::new(), Vec::new());
        let (now, made, refuse, blind, slow, late) = (0, 0, 0, 0, 0, Vec::new());
        Net {
            hubs,
            codes,
            waiting,
            sent,
            open,
            kept,
            taped,
            posted,
            now,
            deaf,
            made,
            refuse,
            waited,
            read,
            blind,
            slow,
            late,
            enough: 0,
            wakes: Vec::new(),
        }
    }

    fn tell(&mut self, h: usize, op: u8, a: u32, b: u32, data: Vec<u8>) {
        self.hubs[h].frame(Frame { op, a, b, now: self.now, data });
    }

    /// The other end of hub `h`'s link `l`.
    fn other(&self, h: usize, l: u32) -> Option<(usize, u32)> {
        let ends = self.open.iter().find(|e| e.contains(&(h, l)))?;
        Some(if ends[0] == (h, l) { ends[1] } else { ends[0] })
    }

    /// api/signal's answer to `body`.
    fn signal(&mut self, body: &str) -> (u32, String) {
        self.posted.push(body.into());
        let now = self.now;
        let old: Vec<String> =
            self.waited.iter().filter(|w| now > w.1 + 180_000).map(|w| w.0.clone()).collect();
        self.waited.retain(|w| !old.contains(&w.0));
        self.codes.retain(|c| !old.contains(&c.0));
        let (op, rest) = body.split_once('\n').unwrap_or((body, ""));
        let (code, sdp) = rest.split_once('\n').unwrap_or((rest, ""));
        let i = self.codes.iter().position(|c| c.0 == code);
        match (op, i) {
            ("wait", _) if self.enough > 0 => {
                self.enough -= 1;
                (429, "enough waiting".into())
            }
            ("host" | "wait", _) => {
                let code = ["K", &self.made.to_string()].concat();
                self.made += 1;
                self.codes.push((code.clone(), rest.into(), None));
                if op == "wait" {
                    self.waiting.push(code.clone());
                    self.waited.push((code.clone(), now));
                }
                (200, code)
            }
            ("seek", _) => {
                let codes = &self.codes;
                self.waiting.retain(|w| codes.iter().any(|c| c.0 == *w && c.2.is_none()));
                let skip: Vec<&str> = rest.lines().collect();
                match self.waiting.iter().position(|w| !skip.contains(&w.as_str())) {
                    Some(i) => {
                        let found = self.waiting.remove(i);
                        self.waiting.push(found.clone());
                        (200, found)
                    }
                    None => (204, String::new()),
                }
            }
            // (A mailbox's new offer takes the place of all that was kept under it, the word
            // that its last answer was read too.)
            ("meet", _) if code.len() == 24 => {
                self.codes.retain(|c| c.0 != code);
                self.read.retain(|r| r != code);
                self.codes.push((code.into(), sdp.into(), None));
                (200, String::new())
            }
            ("join", Some(i)) if self.codes[i].2.is_none() => (200, self.codes[i].1.clone()),
            ("join", Some(_)) if self.blind > 0 => {
                self.blind -= 1;
                (404, "no such code".into())
            }
            ("join", Some(_)) if self.read.iter().any(|r| r == code) => (409, "read".into()),
            ("join", Some(_)) => (410, "answered".into()),
            ("answer", Some(_)) if self.refuse > 0 => {
                self.refuse -= 1;
                (404, "no such code".into())
            }
            ("answer", Some(i)) if self.codes[i].2.is_none() => {
                self.codes[i].2 = Some(sdp.into());
                self.waited.iter_mut().filter(|w| w.0 == code).for_each(|w| w.1 = now);
                (200, String::new())
            }
            ("poll", Some(_)) if self.read.iter().any(|r| r == code) => {
                (404, "no such code".into())
            }
            ("poll", Some(i)) => match self.codes[i].2.clone() {
                Some(answer) => {
                    self.read.push(code.into());
                    (200, answer)
                }
                None => (204, String::new()),
            },
            _ => (404, "no such code".into()),
        }
    }

    /// Carries out what hub `h` asked of its page.
    fn serve(&mut self, h: usize) {
        let bytes = std::mem::take(&mut self.hubs[h].out);
        let mut b = &bytes[..];
        while let Some((f, n)) = Frame::take(b) {
            b = &b[n..];
            let text = String::from_utf8_lossy(&f.data).into_owned();
            match f.op {
                // An offer made, or an answer to the offer given.
                // (No browser takes a description that says `a=bad`: the link fails at once.)
                d::LINK if text.contains("a=bad") => self.tell(h, p::UNLINKED, f.a, 0, Vec::new()),
                d::LINK => self.tell(h, p::SIGNAL, f.a, 0, sdp(h, f.a).into_bytes()),
                d::ACCEPT => {
                    let Some(there) = from(&text).filter(|_| !self.deaf[h]) else { continue };
                    self.open.push([(h, f.a), there]);
                    self.tell(h, p::LINKED, f.a, 0, Vec::new());
                    self.tell(there.0, p::LINKED, there.1, 0, Vec::new());
                }
                d::SEND => {
                    self.sent.extend(Msg::decode(&f.data));
                    if let Some((h2, l2)) = self.other(h, f.a) {
                        self.tell(h2, p::DATA, l2, 0, f.data);
                    }
                }
                d::UNLINK => {
                    if let Some((h2, l2)) = self.other(h, f.a) {
                        self.open.retain(|e| !e.contains(&(h, f.a)));
                        self.tell(h2, p::UNLINKED, l2, 0, Vec::new());
                    }
                }
                d::POST => {
                    let body = text.split_once('\n').map_or("", |b| b.1).to_string();
                    let (status, answer) = self.signal(&body);
                    match self.slow > 0 && body.starts_with("poll\n") {
                        true => self.late.push((self.now + self.slow, h, f.a, status, answer)),
                        false => self.tell(h, p::HTTP, f.a, status, answer.into_bytes()),
                    }
                }
                d::WAKE => self.wakes.push((h, self.now, f.a)),
                d::PINS => self.kept[h] = text,
                d::TAPE => self.taped[h] = text,
                _ => {}
            }
        }
    }

    /// `ms` of every tab running, a tick every 50.
    fn run(&mut self, ms: u32) {
        for _ in 0..ms / 50 {
            self.now += 50;
            let now = self.now;
            let (due, late) = std::mem::take(&mut self.late).into_iter().partition(|l| l.0 <= now);
            self.late = late;
            for (_, h, post, status, body) in due {
                self.tell(h, p::HTTP, post, status, body.into_bytes());
            }
            for h in 0..self.hubs.len() {
                self.tell(h, p::TICK, 0, 0, Vec::new());
                self.hubs[h].pump();
                self.serve(h);
            }
        }
    }

    /// Whether the two are linked, each the other's one peer.
    fn linked(&self) -> bool {
        self.open.len() == 1 && self.hubs.iter().all(|h| h.pool.peers.len() == 1)
    }
}

/// Two tabs paired by a code, then left to make their bond.
fn paired() -> Net {
    let mut net = Net::new(["", ""]);
    net.tell(0, p::ASK, 9, 1, Vec::new());
    net.run(200);
    let code = net.hubs[0].pairing.as_ref().map(|p| p.code.clone()).unwrap();
    net.tell(1, p::ASK, 9, 1, code.into_bytes());
    net.run(3000);
    net
}

#[test]
fn paired_once_two_tabs_keep_a_bond_and_meet_again_after_a_reload_with_no_code() {
    let net = paired();
    assert!(net.linked());
    // Each kept the other's key and the same secret; the one that showed the code offers.
    let lines: Vec<&str> =
        net.kept.iter().map(|k| k.lines().find(|l| l.starts_with(bond::BOND)).unwrap()).collect();
    let (a, b) = (bond::Bond::parse(lines[0]).unwrap(), bond::Bond::parse(lines[1]).unwrap());
    assert_eq!((a.host, a.fp.as_str(), b.host, b.fp.as_str()), (true, KEYS[1], false, KEYS[0]));
    assert_eq!((a.secret.len(), a.secret == b.secret), (64, true));
    assert_eq!(
        (a.name.as_str(), b.name.as_str()),
        ("Linux \u{b7} Firefox", "Windows \u{b7} Chrome")
    );
    let snap = net.hubs[0].pool.snap(0, "", "");
    assert!(snap.bonds.is_empty(), "the hub adds them");
    // Both reload: each starts from what it kept, and nothing is asked of either.
    let kept = net.kept.clone();
    let mut net = Net::new([&kept[0], &kept[1]]);
    assert_eq!(net.hubs[0].bonds.len(), 1);
    net.run(6000);
    assert!(net.linked(), "{:?}", net.posted);
    assert!(net.hubs.iter().all(|h| h.bonds[0].step == Step::Open && h.pool.peers[0].known));
    // They met at their mailbox, never by a code.
    let mb = bond::mailbox(&a.secret);
    assert_eq!(mb.len(), 24);
    assert!(net.posted.iter().all(|p| p.contains(&mb)), "{:?}", net.posted);
    assert!(net.posted.iter().any(|p| p.starts_with("meet\n")));
}

#[test]
fn a_bonded_device_away_is_tried_less_often_shown_offline_and_met_when_it_returns() {
    let net = paired();
    let kept = net.kept.clone();
    // Only the first tab comes back: it offers, then polls, less often the longer it waits.
    let mut net = Net::new([&kept[0], ""]);
    net.run(60_000);
    let polls = net.posted.iter().filter(|p| p.starts_with("poll\n")).count();
    assert!((4..=12).contains(&polls), "{polls}: backing off to one in {} ms", bond::MOST);
    let b = &net.hubs[0].bonds[0];
    assert!(matches!(b.step, Step::Polling | Step::Offered) && b.wait == bond::MOST);
    assert_eq!(b.shown().state, uiwire::pool::OFFLINE);
    // The other comes back: they meet within a poll.
    net.hubs[1] = Net::new(["", &kept[1]]).hubs.into_iter().nth(1).unwrap();
    net.run(bond::MOST as u32 + 2000);
    assert!(net.linked(), "{:?}", net.posted.iter().rev().take(6).collect::<Vec<_>>());
    assert_eq!(net.hubs[0].bonds[0].shown().state, uiwire::pool::ONLINE);
}

#[test]
fn a_description_without_the_pinned_key_is_never_answered() {
    let net = paired();
    let kept = net.kept.clone();
    let mut net = Net::new(["", &kept[1]]);
    // Someone else's offer at the mailbox: the second tab asks for it and goes no further.
    let mb = bond::mailbox(&net.hubs[1].bonds[0].secret);
    let evil = "v=0\r\na=fingerprint:sha-256 EV:IL\r\na=mid:0.1\r\n";
    net.codes.push((mb.clone(), evil.into(), None));
    net.run(3000);
    assert!(net.posted.iter().any(|p| *p == ["join\n", &mb].concat()));
    assert!(net.posted.iter().all(|p| !p.starts_with("answer\n")), "{:?}", net.posted);
    assert!(net.open.is_empty() && fingerprint(evil) != KEYS[0]);
}

#[test]
fn unlinking_forgets_the_device_on_both_sides_and_a_link_gone_is_tried_again() {
    let mut net = paired();
    // The link drops: the bond is apart, last seen now, and tried again.
    let ends = net.open[0];
    net.serve(0);
    net.hubs[0].frame(Frame { op: p::UNLINKED, a: ends[0].1, now: net.now, ..Frame::default() });
    net.hubs[1].frame(Frame { op: p::UNLINKED, a: ends[1].1, now: net.now, ..Frame::default() });
    net.open.clear();
    assert!(net.hubs.iter().all(|h| h.bonds[0].step == Step::Idle && h.bonds[0].seen > 0));
    net.run(8000);
    assert!(net.linked());
    // Unlink from the first: both forget, the link closes, and neither tries again.
    let key = net.hubs[0].bonds[0].fp.clone();
    net.tell(0, p::ASK, 9, 7, ["unlink ", &key].concat().into_bytes());
    net.run(3000);
    assert!(net.hubs.iter().all(|h| h.bonds.is_empty() && h.pool.peers.is_empty()));
    // Neither the bond nor the pin is kept; each still keeps its own key.
    for (h, kept) in net.kept.iter().enumerate() {
        let lines: Vec<&str> = kept.lines().collect();
        assert_eq!(lines, [["key ", KEYS[h]].concat()], "{kept:?}");
        assert_eq!(net.hubs[h].own_fp, KEYS[h]);
    }
    let posts = net.posted.len();
    net.run(30_000);
    assert_eq!(net.posted.len(), posts);
}

#[test]
fn disconnect_ends_the_connection_and_keeps_the_link_and_connect_brings_it_back() {
    let mut net = paired();
    let key = net.hubs[0].bonds[0].fp.clone();
    // Disconnect on the first: the connection ends, the link stays (kept as such), none is tried.
    net.tell(0, p::ASK, 9, 7, ["disconnect ", &key].concat().into_bytes());
    net.run(3000);
    assert!(net.open.is_empty() && net.hubs[0].pool.peers.is_empty());
    let b = &net.hubs[0].bonds[0];
    assert!(b.off && b.shown().state == uiwire::pool::OFF && b.secret.len() == 64);
    let kept = net.kept[0].lines().find(|l| l.starts_with(bond::BOND)).unwrap().to_string();
    assert!(bond::Bond::parse(&kept).is_some_and(|b| b.off), "{kept}");
    // A reload keeps it disconnected: nothing it posts in a while, nor any link made.
    let mut net = Net::new([&net.kept[0], &net.kept[1]]);
    net.run(20_000);
    assert!(net.open.is_empty());
    assert!(net.hubs[0].bonds[0].off);
    // Connect: they meet again with no code.
    net.tell(0, p::ASK, 9, 7, ["connect ", &key].concat().into_bytes());
    net.run(20_000);
    assert!(net.linked(), "{:?}", net.posted.iter().rev().take(4).collect::<Vec<_>>());
    assert!(!net.hubs[0].bonds[0].off);
}

#[test]
fn two_tabs_that_join_the_public_loom_meet_with_no_code_and_only_cards_cross() {
    let mut net = Net::new(["", ""]);
    let ask = |net: &mut Net, h: usize, what: &str| net.tell(h, p::ASK, 7, 9, what.into());
    // One tab's person joins: it waits alone, linked to no one. The other's joins: they meet.
    ask(&mut net, 0, "loom watch");
    ask(&mut net, 0, "loom public on");
    net.run(6000);
    assert!(net.open.is_empty() && net.posted.iter().any(|b| b.starts_with("wait\nv=0")));
    ask(&mut net, 1, "loom watch");
    ask(&mut net, 1, "loom public on");
    net.run(20_000);
    assert!(net.linked(), "{:?}", net.posted);
    // Strangers: named by this tab, not pinned, not bonded, nothing kept of them.
    for h in 0..2 {
        let (hub, peer) = (&net.hubs[h], &net.hubs[h].pool.peers[0]);
        assert!(peer.public && !peer.known && hub.bonds.is_empty());
        assert_eq!(
            (peer.info.name.as_str(), peer.info.kind.as_str()),
            ("Public device 1", "public")
        );
        assert!(!net.kept[h].contains(KEYS[1 - h]) && !net.kept[h].contains("bond "));
        assert_eq!(hub.pool.loom_shown(hub.now).map(|l| (l.public, l.strangers)), Some((true, 1)));
    }
    // The node of one keeps a way of looking and a network for itself, and its open node a
    // way of looking: the stranger is offered, and gets, the open node's alone.
    let method = b"LOM1 a method, as far as the pool can tell".to_vec();
    let own = b"LOM1 a way of looking the node keeps for itself".to_vec();
    let network = vec![7u8; 300];
    let card = |name, method: &str| uiwire::pool::Card {
        name,
        method: method.into(),
        ..uiwire::pool::Card::default()
    };
    let l = &mut net.hubs[0].pool.loom;
    l.cards = vec![(loom::name(&own), own.clone()), (loom::name(&network), network.clone())];
    l.said.cards = vec![card(loom::name(&own), "word@here"), card(loom::name(&network), "")];
    l.open = vec![(loom::name(&method), method.clone())];
    net.run(35_000);
    ask(&mut net, 0, "loom watch");
    ask(&mut net, 1, "loom watch");
    assert_eq!(net.hubs[1].pool.loom.said.got, method.len() as u64);
    assert_eq!(net.hubs[0].pool.loom.said.sent, method.len() as u64);
    // The stranger asks for the network by name all the same, and for the way of looking
    // the node keeps for itself, and asks to run a job: nothing.
    let stranger = net.hubs[0].pool.peers[0].link;
    for held in [&network, &own] {
        let get = Msg::Get { name: loom::name(held) }.encode();
        net.tell(0, p::DATA, stranger, 0, get);
    }
    let job = Msg::Job { job: 1, name: "fractal".into() }.encode();
    net.tell(0, p::DATA, stranger, 0, job);
    net.tell(0, p::DATA, stranger, 0, Msg::Trail { left: 60_000 }.encode());
    net.tell(0, p::DATA, stranger, 0, Msg::Loom { left: 60_000 }.encode());
    net.run(3000);
    assert_eq!(net.hubs[0].pool.loom.said.sent, method.len() as u64);
    assert!(!net.hubs[0].pool.busy() && !net.hubs[0].pool.wanted(net.hubs[0].now));
    // All that ever crossed: what keeps a link alive, and what a card needs.
    assert!(net.sent.iter().all(Msg::public), "{:?}", net.sent.iter().find(|m| !m.public()));
    for kind in ["Ping", "Have", "Get", "Part"] {
        assert!(net.sent.iter().any(|m| format!("{m:?}").starts_with(kind)), "{kind}");
    }
    // Its person turns the public place off: the link closes, on both sides.
    ask(&mut net, 0, "loom public off");
    net.run(2000);
    assert!(net.open.is_empty() && net.hubs.iter().all(|h| h.pool.peers.is_empty()));
    // The stranger's page says the closed link opened again and sends a job on it, a trail, a
    // card's offer: the link is no device, and nothing that came on it was read. A link that
    // was ever a stranger's is never taken for a paired one.
    let before = net.sent.len();
    net.tell(0, p::LINKED, stranger, 0, Vec::new());
    for m in [
        Msg::Job { job: 2, name: "fractal".into() },
        Msg::Trail { left: 60_000 },
        Msg::Have { name: 5, len: 100 },
        Msg::Ping { t: 1 },
    ] {
        net.tell(0, p::DATA, stranger, 0, m.encode());
    }
    net.run(2000);
    let hub = &net.hubs[0];
    assert!(hub.pool.peers.is_empty() && !hub.pool.busy() && !hub.pool.wanted(hub.now));
    assert_eq!(net.sent.len(), before, "nothing answered on it either");
    // A link no one is making does not open at all, whatever the page says.
    net.tell(1, p::LINKED, 9999, 0, Vec::new());
    assert!(net.hubs[1].pool.peers.is_empty());
}

#[test]
fn two_tabs_linked_in_the_public_loom_make_no_second_link_to_each_other() {
    // Each has room for more strangers, so each still offers and still asks who waits: the
    // other's offer is all it finds, and it answers none of a device it is linked to.
    let count = |net: &Net, op: &str| net.posted.iter().filter(|b| b.starts_with(op)).count();
    // One waits there, the other comes; and both come at the same moment, where each
    // answers the other's offer once and one of the two links goes.
    let kept = [(["loom 1 on public\n", "loom 1 on\n"], 1), (["loom 1 on public\n"; 2], 2)];
    for (kept, first) in kept {
        let mut net = Net::new(kept);
        net.run(6000);
        net.tell(1, p::ASK, 7, 9, "loom public on".into());
        net.run(40_000);
        assert!(net.linked(), "{:?}", net.posted);
        let (seeks, joins) = (count(&net, "seek\n"), count(&net, "join\n"));
        assert_eq!(count(&net, "answer\n"), first, "{:?}", net.posted);
        net.run(400_000);
        assert!(net.linked());
        assert_eq!(count(&net, "answer\n"), first, "an offer of a device linked was answered");
        for hub in &net.hubs {
            assert_eq!(hub.pool.peers[0].info.name, "Public device 1");
        }
        // Both went on asking, and each looked at what the other left there.
        assert!(count(&net, "seek\n") > seeks + 20 && count(&net, "join\n") > joins);
    }
}

#[test]
fn an_offer_answered_in_vain_is_not_answered_again_and_the_other_answers_instead() {
    // What one of two devices offers never opens (Firefox's offer to a browser behind a
    // firewall on its own network): the other answers it once, then leaves that device's
    // offers and offers itself, and the link comes of the first one's answer.
    let by = |net: &Net, h: usize| {
        let its = |b: &&String| b.starts_with("answer\n") && b.contains(KEYS[h]);
        net.posted.iter().filter(its).count()
    };
    let mut net = Net::new(["loom 1 on public\n", "loom 1 on\n"]);
    net.deaf = vec![true, false];
    net.run(6000);
    net.tell(1, p::ASK, 7, 9, "loom public on".into());
    net.run(90_000);
    assert!(net.linked(), "{:?}", net.posted);
    assert_eq!((by(&net, 1), by(&net, 0)), (1, 1), "{:?}", net.posted);
    // Two that reach each other neither way: each answers the other once, then again only
    // when an offer of its own has stood its whole time unanswered, not at every asking.
    let mut net = Net::new(["loom 1 on public\n"; 2]);
    net.deaf = vec![true, true];
    net.run(500_000);
    assert!(net.open.is_empty() && net.hubs.iter().all(|h| h.pool.peers.is_empty()));
    let tries = [by(&net, 0), by(&net, 1)];
    assert!(tries.iter().all(|n| (2..=4).contains(n)), "{tries:?}");
    // An answer the function did not take was no try: the same offer is answered again.
    let mut net = Net::new(["loom 1 on public\n", "loom 1 on\n"]);
    net.refuse = 1;
    net.run(6000);
    net.tell(1, p::ASK, 7, 9, "loom public on".into());
    net.run(60_000);
    assert!(net.linked(), "{:?}", net.posted);
    assert_eq!((by(&net, 1), by(&net, 0)), (2, 0), "{:?}", net.posted);
}

#[test]
fn an_offer_under_anothers_key_keeps_two_devices_apart_no_longer_than_an_offer_stands() {
    // A key is what an offer says. Offers that say each device's key wait there, and whoever
    // left them reads the answers and does nothing with them: each device answered the one
    // under the other's key in vain, and so leaves the other's true offers. Until an offer of
    // its own has stood its whole time unanswered: then it answers again, and they link.
    let forged = |h: usize| ["v=0\r\na=fingerprint:", KEYS[h], "\r\na=mid:9.9\r\n"].concat();
    let said = |net: &Net, code: &str, h: usize| {
        let to = ["answer\n", code, "\n"].concat();
        net.posted.iter().any(|b| b.starts_with(&to) && b.contains(KEYS[h]))
    };
    let lie = |net: &mut Net, hs: &[usize]| {
        for h in hs {
            let code = ["F", &h.to_string()].concat();
            net.codes.push((code.clone(), forged(*h), None));
            net.waiting.push(code);
        }
    };
    let mut net = Net::new(["loom 1 on public\n"; 2]);
    lie(&mut net, &[1, 0]);
    net.run(20_000);
    assert!(said(&net, "F1", 0) && said(&net, "F0", 1), "{:?}", net.posted);
    assert_eq!((net.signal("poll\nF0").0, net.signal("poll\nF1").0), (200, 200));
    net.run(140_000);
    assert!(net.open.is_empty(), "they left each other's true offers");
    net.run(300_000);
    assert!(net.linked(), "{:?}", net.posted);
    // With no one to read the answers, as when an offer's tab has gone or has no more
    // room, no one tried: they answer each other's true offers as soon as they read them.
    let mut net = Net::new(["loom 1 on public\n"; 2]);
    lie(&mut net, &[1, 0]);
    net.run(80_000);
    assert!(said(&net, "F1", 0) && said(&net, "F0", 1) && net.linked(), "{:?}", net.posted);
    // One device's key alone said so, the answer read: the other leaves its offers and
    // offers instead, and the true one, which was told nothing, answers that.
    let mut net = Net::new(["loom 1 on\n", "loom 1 on public\n"]);
    lie(&mut net, &[0]);
    net.run(20_000);
    assert!(said(&net, "F0", 1) && net.signal("poll\nF0").0 == 200);
    net.run(25_000);
    assert!(net.open.is_empty());
    net.tell(0, p::ASK, 7, 9, "loom public on".into());
    net.run(60_000);
    assert!(net.linked(), "{:?}", net.posted);
    let by = |h: usize| {
        let its = |b: &&String| b.starts_with("answer\n") && b.contains(KEYS[h]);
        net.posted.iter().filter(its).count()
    };
    assert_eq!((by(1), by(0)), (1, 1), "{:?}", net.posted);
}

#[test]
fn three_devices_in_the_public_loom_all_link_and_none_keeps_two_others_apart() {
    let all = [[0, 1], [0, 2], [1, 2]];
    let pairs = |net: &Net| {
        let mut pairs: Vec<[usize; 2]> = net.open.iter().map(|e| [e[0].0, e[1].0]).collect();
        pairs.iter_mut().for_each(|p| p.sort_unstable());
        pairs.sort_unstable();
        pairs
    };
    let answers = |net: &Net| net.posted.iter().filter(|b| b.starts_with("answer\n")).count();
    let mut net = Net::of(&["loom 1 on public\n"; 3]);
    net.run(120_000);
    assert_eq!(pairs(&net), all, "{:?}", net.posted);
    // Each has room for one more and goes on asking: no link is made twice.
    let before = answers(&net);
    net.run(400_000);
    assert_eq!((pairs(&net), answers(&net)), (all.to_vec(), before));
    // Two of them lose their link. The third, linked to both, reads every offer either
    // leaves there and answers none: reading takes an offer from no one, and the two find
    // each other again.
    let lost = net.open.iter().position(|e| e[0].0 != 0 && e[1].0 != 0).unwrap();
    for (h, link) in net.open.remove(lost) {
        net.tell(h, p::UNLINKED, link, 0, Vec::new());
    }
    assert_eq!(pairs(&net), [[0, 1], [0, 2]]);
    net.run(60_000);
    assert_eq!(pairs(&net), all, "{:?}", net.posted);
}

#[test]
fn four_devices_fill_each_other_and_a_one_way_pair_links_beside_a_third() {
    let pairs = |net: &Net| {
        let mut pairs: Vec<[usize; 2]> = net.open.iter().map(|e| [e[0].0, e[1].0]).collect();
        pairs.iter_mut().for_each(|p| p.sort_unstable());
        pairs.sort_unstable();
        pairs
    };
    // Four that ask at the same moments, each handed one offer a time: none is handed the
    // same one over and over (it names those it left), and each links to the three others.
    let mut net = Net::of(&["loom 1 on public\n"; 4]);
    net.run(240_000);
    assert_eq!(pairs(&net), [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]], "{:?}", net.posted);
    // Three, where what one of them offers never opens: all three pairs link all the same.
    let mut net = Net::of(&["loom 1 on public\n"; 3]);
    net.deaf = vec![true, false, false];
    net.run(240_000);
    assert_eq!(pairs(&net), [[0, 1], [0, 2], [1, 2]], "{:?}", net.posted);
}

#[test]
fn an_offer_that_says_two_keys_is_read_once_and_never_answered() {
    let mut net = Net::new(["loom 1 on\n", "loom 1 on public\n"]);
    let two = ["v=0\r\na=fingerprint:", KEYS[0], "\r\nm=x\r\na=fingerprint:sha-256 EE:EE\r\n"];
    net.codes.push(("F0".into(), two.concat(), None));
    net.waiting.push("F0".into());
    net.run(120_000);
    let count = |op: &str| net.posted.iter().filter(|b| b.starts_with(op)).count();
    assert_eq!((count("join\nF0"), count("answer\n")), (1, 0), "{:?}", net.posted);
    // It names the code to the function from then on, and waits with an offer of its own.
    assert!(net.posted.iter().any(|b| b.starts_with("seek\n") && b.ends_with("\nF0")));
    assert!(count("wait\n") >= 1 && net.open.is_empty());
}

#[test]
fn an_offer_no_browser_takes_is_tried_once_and_one_the_function_forgot_is_made_anew() {
    let count = |net: &Net, op: &str| net.posted.iter().filter(|b| b.starts_with(op)).count();
    // An offer that says a key and is no description a browser takes: the page makes no
    // answer to it. Tried once, then named to the function as left, and never read again.
    let mut net = Net::new(["loom 1 on\n", "loom 1 on public\n"]);
    let bad = ["v=0\r\na=fingerprint:", KEYS[0], "\r\na=bad\r\n"].concat();
    net.codes.push(("F9".into(), bad, None));
    net.waiting.push("F9".into());
    net.run(120_000);
    assert_eq!((count(&net, "join\nF9"), count(&net, "answer\n")), (1, 0), "{:?}", net.posted);
    assert!(net.posted.iter().any(|b| b.starts_with("seek\n") && b.ends_with("\nF9")));
    // The function forgets every offer (the instance that held them is gone): a device
    // told twice that it knows no such code offers anew, well before its offer's time is up.
    let mut net = Net::new(["loom 1 on public\n", "loom 1 on\n"]);
    net.run(20_000);
    let before = count(&net, "wait\n");
    assert_eq!(before, 1);
    (net.codes, net.waiting) = (Vec::new(), Vec::new());
    net.run(45_000);
    assert_eq!(count(&net, "wait\n"), 2, "{:?}", net.posted);
    // And an instance that knows nothing of an answer says nothing of whether it was read:
    // the device answers that key's next offer too, and marks it only once told so. (Three
    // offers under the other device's key, one a minute, each answer read by whoever left
    // them and nothing made of it: the first two are answered, the third is left.)
    let mut net = Net::new(["loom 1 on\n", "loom 1 on public\n"]);
    net.blind = 1;
    let mut read = Vec::new();
    for n in 0..3 {
        let code = ["F", &n.to_string()].concat();
        let offer = ["v=0\r\na=fingerprint:", KEYS[0], "\r\na=mid:9.", &n.to_string(), "\r\n"];
        net.codes.push((code.clone(), offer.concat(), None));
        net.waiting.push(code.clone());
        net.run(20_000);
        read.push(net.signal(&["poll\n", &code].concat()).0);
        net.run(40_000);
    }
    assert_eq!((read, count(&net, "answer\nF")), (vec![200, 200, 204], 2), "{:?}", net.posted);
}

#[test]
fn a_stranger_can_use_up_only_a_strangers_share() {
    let mut net = Net::new(["", ""]);
    let ask = |net: &mut Net, h: usize, what: &str| net.tell(h, p::ASK, 7, 9, what.into());
    for h in 0..2 {
        ask(&mut net, h, "loom watch");
        ask(&mut net, h, "loom public on");
    }
    net.run(20_000);
    assert!(net.linked());
    let stranger = net.hubs[0].pool.peers[0].link;
    // It offers a name and sends bytes that are not that card: the name is not spoilt, and is
    // asked for again when offered again (by anyone).
    let card = vec![5u8; 80];
    let name = loom::name(&card);
    let have = |net: &mut Net| {
        net.tell(0, p::DATA, stranger, 0, Msg::Have { name, len: 80 }.encode());
    };
    let gets = |net: &Net| net.sent.iter().filter(|m| **m == Msg::Get { name }).count();
    have(&mut net);
    net.tell(0, p::DATA, stranger, 0, Msg::Part { name, at: 0, part: vec![6u8; 80] }.encode());
    net.run(100);
    have(&mut net);
    net.run(100);
    assert_eq!(gets(&net), 2);
    // Too many messages in a second, and it is dropped.
    for t in 0..200 {
        net.tell(0, p::DATA, stranger, 0, Msg::Ping { t }.encode());
    }
    net.run(100);
    assert!(net.hubs[0].pool.peers.is_empty(), "a flood closes the link");
}

#[test]
fn a_card_a_profile_kept_is_the_looms_and_no_pinned_key() {
    let gift = ["tape 4746543101", &"61".repeat(1 + loom::tape::LEAST)].concat();
    let kept = ["card 4c4f4d31\nopen 4c4f4d3132\nloom 1 on\ngave 00000000000000ab\n", &gift, "\n"];
    let kept = kept.concat();
    let net = Net::new([&[&kept, "sha-256 CC:CC"].concat(), ""]);
    assert_eq!(net.hubs[0].pins, ["sha-256 CC:CC"]);
    assert_eq!((net.hubs[0].pool.loom.cores, net.hubs[0].pool.loom.free), (Some(1), true));
    // And what it kept of the public tape: the name of a text given, a gift to judge anew.
    let lines = net.hubs[0].pool.loom_lines();
    assert!(lines.contains(&"gave 00000000000000ab".to_string()), "{lines:?}");
    assert_eq!(net.hubs[0].pool.loom.tape.lines(), [gift]);
}

#[test]
fn the_gifts_a_node_keeps_are_kept_apart_from_a_profiles_other_lines() {
    let mut net = Net::new(["", ""]);
    let ask = |net: &mut Net, h: usize, what: &str| net.tell(h, p::ASK, 7, 9, what.into());
    for h in 0..2 {
        ask(&mut net, h, "loom watch");
        ask(&mut net, h, "loom public on");
    }
    ask(
        &mut net,
        0,
        "loom give state n: int = 0 // and so on, for as long as a text must be to be given: two hundred bytes at the least, which this one is by saying so at some length, and then at a little more length, to be sure of it",
    );
    net.run(40_000);
    // The giver's profile keeps the name of what it gave, with its pins; no gift.
    assert!(net.kept[0].lines().any(|l| l.starts_with("gave ")), "{}", net.kept[0]);
    assert!(net.taped.iter().all(String::is_empty));
    // The stranger's node is given the gift and keeps it: its profile keeps the gift, under
    // the tape's own key and nowhere among its pins.
    // (The page started the node the pool asked for, and the seed text came.)
    net.hubs[1].pool.loom.seeded(Some("the seed every device has"));
    let pid = 5;
    net.tell(1, p::SPAWNED, pid, 0, Vec::new());
    assert_eq!(net.hubs[1].pool.workers.first().map(|w| w.pid), Some(pid));
    let fed = |net: &mut Net, line: &str| {
        net.tell(1, p::OUT, pid, 0, [line, "\r\n"].concat().into_bytes());
        net.run(6000);
    };
    fed(&mut net, "ready");
    fed(&mut net, "0 0 4000 0 0 0 b0,4000,0");
    fed(&mut net, "0 0 4000 0 0 0 b0,4000,0");
    assert!(net.hubs[1].pool.loom.tape.lines().is_empty(), "not kept until the node says so");
    let named = net.sent.iter().find_map(|m| match m {
        Msg::Gave { name, .. } => Some(*name),
        _ => None,
    });
    fed(
        &mut net,
        &format!("0 0 4000 0 0 0 b0,4000,0 g{:016x},1", named.expect("a gift was offered")),
    );
    assert!(net.taped[1].starts_with("tape 47465431") && !net.taped[1].contains('\n'));
    assert!(net.kept[1].lines().all(|l| !l.starts_with("tape ")));
    // A pool that starts with what was kept has its node judge that gift anew.
    let kept = [net.kept[1].as_str(), "\n", net.taped[1].as_str()].concat();
    let again = Net::new([&kept, ""]);
    assert_eq!(again.hubs[0].pool.loom.tape.lines(), [net.taped[1].clone()]);
}

#[test]
fn a_text_given_crosses_the_public_loom_as_a_gift_and_nothing_else_of_a_device_does() {
    let mut net = Net::new(["", ""]);
    let ask = |net: &mut Net, h: usize, what: &str| net.tell(h, p::ASK, 7, 9, what.into());
    for h in 0..2 {
        ask(&mut net, h, "loom watch");
        ask(&mut net, h, "loom public on");
    }
    // One tab holds a note, shares its text with its own devices, and gives one text.
    ask(&mut net, 0, "loom text a note that was never given");
    ask(&mut net, 0, "loom share on");
    ask(
        &mut net,
        0,
        "loom give state n: int = 0 // and so on, for as long as a text must be to be given: two hundred bytes at the least, which this one is by saying so at some length, and then at a little more length, to be sure of it",
    );
    net.run(40_000);
    assert!(net.linked(), "{:?}", net.posted);
    // The gift reached the stranger's tab, whole: a mark, who gave it, the text.
    let got = net.hubs[1].pool.loom.said.got;
    assert_eq!(got, net.hubs[0].pool.loom.said.sent);
    assert!(got > 200 && got < 300, "{got}");
    // All that ever crossed: what keeps a link alive, a card's messages, a gift's. Never a
    // text's ([`Msg::Holds`]), whatever the device shares with its own.
    assert!(net.sent.iter().all(Msg::public), "{:?}", net.sent.iter().find(|m| !m.public()));
    for kind in ["Gave", "Take", "Gift"] {
        assert_eq!(net.sent.iter().filter(|m| format!("{m:?}").starts_with(kind)).count(), 1);
    }
    let texts = ["Holds", "Lacks", "Piece"];
    assert!(net.sent.iter().all(|m| texts.iter().all(|t| !format!("{m:?}").starts_with(t))));
    // The stranger asks for the note as a text and as a gift, by its name: nothing.
    let stranger = net.hubs[0].pool.peers[0].link;
    let note = loom::name(b"a note that was never given");
    let sent = net.hubs[0].pool.loom.said.sent;
    net.tell(0, p::DATA, stranger, 0, Msg::Lacks { name: note }.encode());
    net.tell(0, p::DATA, stranger, 0, Msg::Take { name: note }.encode());
    net.tell(0, p::DATA, stranger, 0, Msg::Lacks { name: 0 }.encode());
    net.run(40_000);
    assert_eq!(net.hubs[0].pool.loom.said.sent, sent);
    assert!(net.sent.iter().all(|m| texts.iter().all(|t| !format!("{m:?}").starts_with(t))));
}

#[test]
fn devices_let_loose_that_joined_the_public_loom_meet_again_with_no_one_asking() {
    // Two profiles, each of a device let loose that had joined the public loom: their pages
    // load, no window opens, no one asks anything, and they meet as strangers.
    let mut net = Net::new(["loom 1 on public\n", "loom 1 on public\n"]);
    net.run(40_000);
    assert!(net.linked(), "{:?}", net.posted);
    for hub in &net.hubs {
        assert!(hub.pool.peers[0].public && hub.bonds.is_empty());
        assert_eq!(hub.pool.loom_shown(hub.now).map(|l| (l.public, l.free)), Some((true, true)));
    }
    // One whose profile kept no such word waits to be asked: it meets no one. Nor does one
    // that gives the loom no core: it runs no node, and has no cause to show its address.
    for kept in ["loom 1 on\n", "loom 0 on public\n"] {
        let mut net = Net::new([kept, "loom 1 on public\n"]);
        net.run(40_000);
        assert!(!net.linked() && net.hubs.iter().all(|h| h.pool.peers.is_empty()), "{kept}");
        assert!(!net.posted.iter().any(|b| b.contains(KEYS[0])), "{kept}: it showed no one");
    }
}

#[test]
fn what_a_person_chooses_of_the_loom_is_kept_at_once_and_off_stays_off() {
    let mut net = Net::new(["", ""]);
    // (A twentieth of a second for what the hub says to be carried: it keeps a profile's
    // lines again only five seconds after it last did, but for what its person chose.)
    let ask = |net: &mut Net, h: usize, what: &str| {
        net.tell(h, p::ASK, 7, 9, what.into());
        net.run(50);
    };
    let line = |net: &Net| net.kept[0].lines().find(|l| l.starts_with("loom ")).map(String::from);
    // Let loose and joined: the profile keeps it the moment it is chosen, not seconds on.
    ask(&mut net, 0, "loom watch");
    ask(&mut net, 0, "loom free on");
    assert_eq!(line(&net).as_deref(), Some("loom - on"));
    ask(&mut net, 0, "loom public on");
    assert_eq!(line(&net).as_deref(), Some("loom - on public"));
    // Turned off, it is off in what the profile keeps at once: a page that goes away the
    // next moment does not join again when it loads.
    ask(&mut net, 0, "loom public off");
    assert_eq!(line(&net).as_deref(), Some("loom - on"));
    let kept = net.kept[0].clone();
    let mut again = Net::new([kept.as_str(), "loom 1 on public\n"]);
    again.run(40_000);
    assert!(!again.linked() && again.hubs[0].pool.loom.free && !again.hubs[0].pool.loom.public);
    // And a device let loose no longer keeps neither word.
    ask(&mut net, 0, "loom public on");
    ask(&mut net, 0, "loom free off");
    assert_eq!(line(&net), None, "{}", net.kept[0]);
}

#[test]
fn offers_no_one_reads_the_answers_to_keep_no_two_devices_apart() {
    // A stranger leaves offers in the public place and never asks for their answers, two new
    // ones every ten seconds, each under a key no device has: whoever asks is handed one. A
    // device that finds one answers it and waits half a minute for a link that never comes;
    // then it finds the next. It left an offer of its own only when it found none to answer,
    // so here none ever did, and no two devices met for as long as the stranger went on. It
    // now leaves its own as it answers one: whoever looks can find it.
    let mut net = Net::new(["loom 1 on public\n"; 2]);
    for n in 0..60 {
        let key = ["v=0\r\na=fingerprint:sha-256 F0:", &n.to_string(), "\r\na=mid:9.9\r\n"];
        let code = ["P", &n.to_string()].concat();
        net.codes.push((code.clone(), key.concat(), None));
        net.waiting.push(code.clone());
        net.waited.push((code, net.now));
        if n % 2 == 1 {
            net.run(10_000);
        }
    }
    let count = |op: &str| net.posted.iter().filter(|b| b.starts_with(op)).count();
    assert!(count("answer\nP") >= 2, "each found an offer of the stranger's: {:?}", net.posted);
    assert!(count("wait\n") >= 2, "neither left an offer of its own: {:?}", net.posted);
    assert!(net.linked(), "{:?}", net.posted);
}

#[test]
fn a_device_never_holds_more_than_three_strangers_and_the_place_still_fills() {
    // Six devices, and seven, that join at the same moment. A device with two strangers, its
    // own offer waiting and another's being answered took the answer to the one as the link of
    // the other opened: four strangers, where its share for strangers is split three ways and
    // three is what it says it keeps. Links opening count as links now: an answer is not taken,
    // nor an offer answered, that would make a fourth; whichever word of the function's comes
    // back first (its word on an offer's answer at once, a little late, later still).
    use super::public::MOST;
    for (n, slow) in [(6, 0), (7, 0), (6, 50), (7, 50), (6, 100), (7, 100)] {
        let mut net = Net::of(&vec!["loom 1 on public\n"; n]);
        net.slow = slow;
        for _ in 0..120_000 / 50 {
            net.run(50);
            let held = |hub: &Hub| hub.pool.peers.iter().filter(|p| p.public).count();
            let most = net.hubs.iter().map(held).max();
            assert!(most <= Some(MOST), "of {n} ({slow}), one has {most:?} at {}", net.now);
        }
        // And as many links as the devices can hold between them, three each.
        assert_eq!(net.open.len(), n * MOST / 2, "{n} ({slow}): {:?}", net.open);
    }
}

#[test]
fn a_fourth_link_is_begun_by_no_word_of_the_functions_in_whatever_order_they_come() {
    use super::public::MOST;
    // One device, the strangers played by hand: what it accepts or answers opens when told,
    // and each stranger linked says something every second (a silent link is dropped).
    let offer = |key: &str| ["v=0\r\na=fingerprint:sha-256 ", key, "\r\na=mid:9.9\r\n"].concat();
    let strangers = |net: &Net| net.hubs[0].pool.peers.iter().filter(|p| p.public).count();
    let posted = |net: &Net, what: &str| net.posted.iter().any(|b| b.starts_with(what));
    let go = |net: &mut Net, s: u32| {
        for t in 0..s {
            let links: Vec<u32> = net.hubs[0].pool.peers.iter().map(|p| p.link).collect();
            for link in links {
                net.tell(0, p::DATA, link, 0, Msg::Ping { t }.encode());
            }
            net.run(1000);
        }
    };
    for slow in [0, 50, 100] {
        let mut net = Net::of(&["loom 1 on public\n"]);
        net.deaf = vec![true];
        // Two strangers' offers, each answered, and its link opened: two strangers, and the
        // device's own offer still waiting.
        for (code, key) in [("S1", "01"), ("S2", "02")] {
            net.codes.push((code.into(), offer(key), None));
            net.waiting.push(code.into());
            go(&mut net, 20);
            assert!(posted(&net, &["answer\n", code].concat()), "{:?}", net.posted);
            let link = net.hubs[0].public.links.iter().max().copied().unwrap();
            net.tell(0, p::LINKED, link, 0, Vec::new());
        }
        let own = net.waiting.iter().find(|w| w.starts_with('K')).cloned().expect("its offer");
        assert_eq!(strangers(&net), 2);
        // A third stranger answers its offer as a fourth leaves one. The device asks for the
        // answer and asks who waits at once, and the two words come back in this order, or
        // the other way round, or with the fourth's offer between them: taking the answer
        // and answering the offer would each begin a third link, and both a fourth.
        assert_eq!(net.signal(&["answer\n", &own, "\n", &offer("03")].concat()).0, 200);
        net.codes.push(("S4".into(), offer("04"), None));
        net.waiting.push("S4".into());
        net.slow = slow;
        go(&mut net, 20);
        // Whatever it began opens: three strangers, and no fourth.
        for link in net.hubs[0].public.links.clone() {
            net.tell(0, p::LINKED, link, 0, Vec::new());
        }
        assert_eq!(strangers(&net), MOST, "the answer's word {slow} ms late: {:?}", net.posted);
        // The answer taken first, the fourth's offer is not so much as asked for.
        assert!(slow > 0 || !posted(&net, "join\nS4"), "{:?}", net.posted);
    }
}

#[test]
fn a_device_keeps_the_key_heard_on_a_link_only_while_the_link_lasts() {
    // Paired, then apart and met again five times over (a device that sleeps and wakes): each
    // meeting's link hears the other's key, and each link gone took its key with it. Kept, a
    // device let loose for days grew a key a meeting, each read over at every message heard.
    let mut net = paired();
    let keys = |net: &Net| net.hubs.iter().map(|h| h.heard_fp.len()).collect::<Vec<_>>();
    assert_eq!(keys(&net), [1, 1]);
    for _ in 0..5 {
        let ends = net.open.remove(0);
        for (h, link) in ends {
            net.tell(h, p::UNLINKED, link, 0, Vec::new());
        }
        net.run(30_000);
        assert!(net.linked(), "{:?}", net.posted.iter().rev().take(4).collect::<Vec<_>>());
        assert_eq!(keys(&net), [1, 1]);
    }
    // And the one it holds is the open link's: the device is still known by it.
    let link = net.hubs[0].pool.peers[0].link;
    assert_eq!(net.hubs[0].heard_fp, [(link, KEYS[1].to_string())]);
    // A code shown, answered, and the link never opening: pairing gives up, and that key goes.
    net.deaf = vec![true, true];
    net.tell(0, p::ASK, 9, 1, Vec::new());
    net.run(200);
    let code = net.hubs[0].pairing.as_ref().map(|p| p.code.clone()).unwrap();
    net.tell(1, p::ASK, 9, 1, code.into_bytes());
    net.run(5000);
    assert!(keys(&net).iter().all(|n| *n == 2), "one more each, while it tries: {:?}", keys(&net));
    net.run(super::OPEN as u32);
    assert_eq!((keys(&net), net.hubs[0].pairing.is_none()), (vec![1, 1], true));
}

#[test]
fn a_device_whose_places_are_all_taken_looks_again_a_gap_on_and_not_at_once() {
    use super::public::{FIRST, MOST};
    // Two strangers linked, and a third's answer to the device's offer taken, its link still
    // opening (the other end slow, or a pair that links one way only): every place taken, so
    // nothing is asked of the function. It asked to be woken the next millisecond, at every
    // millisecond, until the link opened or its 30 s ran out.
    let offer = |key: &str| ["v=0\r\na=fingerprint:sha-256 ", key, "\r\na=mid:9.9\r\n"].concat();
    let strangers = |net: &Net| net.hubs[0].pool.peers.iter().filter(|p| p.public).count();
    let go = |net: &mut Net, s: u32| {
        for t in 0..s {
            let links: Vec<u32> = net.hubs[0].pool.peers.iter().map(|p| p.link).collect();
            for link in links {
                net.tell(0, p::DATA, link, 0, Msg::Ping { t }.encode());
            }
            net.run(1000);
        }
    };
    let mut net = Net::of(&["loom 1 on public\n"]);
    net.deaf = vec![true];
    for (code, key) in [("S1", "01"), ("S2", "02")] {
        net.codes.push((code.into(), offer(key), None));
        net.waiting.push(code.into());
        go(&mut net, 20);
        let link = net.hubs[0].public.links.iter().max().copied().unwrap();
        net.tell(0, p::LINKED, link, 0, Vec::new());
    }
    let own = net.waiting.iter().find(|w| w.starts_with('K')).cloned().expect("its offer");
    assert_eq!(net.signal(&["answer\n", &own, "\n", &offer("03")].concat()).0, 200);
    go(&mut net, 4);
    let opening = net.hubs[0].public.links.len();
    assert_eq!((strangers(&net), opening), (MOST - 1, MOST), "{:?}", net.posted);
    // For the 20 s that follow, with the third link still opening, it asks to be woken no
    // sooner than its other clocks do (a second, or a quarter while it answers a job), never
    // at every tick of the page.
    net.wakes.clear();
    go(&mut net, 20);
    assert_eq!(strangers(&net), MOST - 1);
    let soonest = net.wakes.iter().map(|w| w.2).min();
    assert!(soonest >= Some(250), "woken {soonest:?} ms on, {} times", net.wakes.len());
    assert!(net.wakes.len() <= 80, "{} wakes in 20 s", net.wakes.len());
    assert!(net.hubs[0].public_due() >= Some(net.hubs[0].now + FIRST));
}

#[test]
fn an_offer_refused_as_enough_from_one_address_is_made_again_a_minute_on() {
    use super::public::ENOUGH;
    // Nine tabs behind one router, or pages loaded nine times in three minutes: the function
    // holds eight offers from one address. A tab refused made a new offer, and was refused,
    // at every look (every 2 to 15 s).
    let waits = |net: &Net| net.posted.iter().filter(|b| b.starts_with("wait\n")).count();
    let mut net = Net::of(&["loom 1 on public\n"]);
    net.enough = 100;
    net.run(10_000);
    assert_eq!(waits(&net), 1, "{:?}", net.posted);
    net.run(ENOUGH as u32 - 15_000);
    assert_eq!(waits(&net), 1, "offered again within the minute: {:?}", net.posted);
    // The function has room again: a minute on, it offers, and waits.
    net.enough = 0;
    net.run(40_000);
    assert!(waits(&net) >= 2 && !net.waiting.is_empty(), "{:?}", net.posted);
}
