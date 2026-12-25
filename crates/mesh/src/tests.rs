use kernel::wire::{self, Msg};
use kernel::{Effect as K, Kernel};
use platform::{Ctl, Effect, Event};
use uiwire::Request;
use uiwire::relay::{Frame, to_desk as d, to_pool as p};
use vfs::Vfs;

use crate::{FIRST, OWNER, Relay};

/// The frames in `b`.
fn frames(mut b: &[u8]) -> Vec<Frame> {
    let mut out = Vec::new();
    while let Some((f, n)) = Frame::take(b) {
        out.push(f);
        b = &b[n..];
    }
    out
}

/// The frames the pool reads now from its console (its read's reply, the last to it).
fn read(k: &mut Kernel, fs: &mut Vfs, pool: u32) -> Vec<Frame> {
    k.message(fs, pool, &Msg::ConsRead { max: 1 << 16 }.encode());
    let reply = k.take_effects().into_iter().rev().find_map(|e| match e {
        K::Reply { pid, data, .. } if pid == pool => Some(data),
        _ => None,
    });
    frames(&reply.unwrap_or_default())
}

fn say(out: &mut Vec<u8>, op: u8, a: u32, data: &[u8]) {
    Frame { op, a, data: data.into(), ..Frame::default() }.put(out);
}

/// A relay for profile `me` whose pool runs and reads frames (it was asked to test the device),
/// the kernel and files it runs in, and the pool's pid.
fn running() -> (Relay, Kernel, Vfs, u32) {
    let (mut k, mut fs, mut r) = (Kernel::new(), Vfs::new(), Relay::default());
    k.set_isolated(true);
    fs.mkdir_all("/bin").unwrap();
    kernel::install(&mut fs, "pool", "pool").unwrap();
    r.load("me");
    r.ask(9, &Request::Test, 0.0);
    r.pump(&mut Ctl::default(), &mut k, &fs, None);
    let pool = k.procs()[0].0;
    ready(&mut k, &mut fs, pool);
    (r, k, fs, pool)
}

/// The pool `pool` is up: its worker loaded, its console raw, its first frame said.
fn ready(k: &mut Kernel, fs: &mut Vfs, pool: u32) {
    k.message(fs, pool, &[wire::READY, wire::VERSION]);
    k.message(fs, pool, &Msg::ConsMode { bits: wire::MODE_RAW }.encode());
    writes(k, fs, pool, &[(d::READY, 0, b"")]);
}

/// The pool writes `frames` (each its op, `a` and bytes) to its console.
fn writes(k: &mut Kernel, fs: &mut Vfs, pool: u32, frames: &[(u8, u32, &[u8])]) {
    let mut out = Vec::new();
    frames.iter().for_each(|(op, a, data)| say(&mut out, *op, *a, data));
    k.message(fs, pool, &Msg::ConsWrite { data: &out }.encode());
}

#[test]
fn the_pool_starts_when_needed_hears_frames_once_ready_and_its_asks_are_done() {
    let (mut k, mut fs, mut ctl, mut r) =
        (Kernel::new(), Vfs::new(), Ctl::default(), Relay::default());
    k.set_isolated(true);
    fs.mkdir_all("/bin").unwrap();
    ["pool", "fractal"].iter().for_each(|n| kernel::install(&mut fs, n, n).unwrap());
    r.load("me");
    assert_eq!(r.pump(&mut ctl, &mut k, &fs, Some(4)), None);
    assert!(k.procs().is_empty(), "nothing asked, nothing runs");
    // Asked: the pool starts, owned by no window, with nothing for it until it is ready.
    r.ask(9, &Request::Pair { code: String::new() }, 0.0);
    r.pump(&mut ctl, &mut k, &fs, Some(4));
    let (pool, ..) = k.procs()[0].clone();
    assert!(k.take_effects().iter().any(|e| matches!(e, K::Spawn { pid, .. } if *pid == pool)));
    assert!(ctl.effects().contains(&Effect::Estimate));
    k.message(&mut fs, pool, &[wire::READY, wire::VERSION]);
    k.message(&mut fs, pool, &Msg::ConsMode { bits: wire::MODE_RAW }.encode());
    // Ready, it asks for a link, a post, two workers and a wake.
    let mut out = Vec::new();
    say(&mut out, d::READY, 0, &[]);
    say(&mut out, d::LINK, 1, &[]);
    say(&mut out, d::POST, 1, b"/api/signal\nhost\nv=0");
    say(&mut out, d::POST, 2, b"no URL line");
    say(&mut out, d::SPAWN, 2, b"fractal");
    say(&mut out, d::SPAWN, 1, b"../x");
    say(&mut out, d::WAKE, 1500, &[]);
    k.message(&mut fs, pool, &Msg::ConsWrite { data: &out }.encode());
    let mut ctl = Ctl::default();
    assert_eq!(r.pump(&mut ctl, &mut k, &fs, Some(4)), Some(1500));
    let fx = ctl.effects();
    let cert = "me.cert".into();
    assert!(fx.contains(&Effect::Link { id: 1, cert, kept: false, offer: None }));
    let posted = |e: &Effect| match e {
        Effect::Stream { id, url, body, .. } => Some((*id, url.clone(), body.clone())),
        _ => None,
    };
    let posts: Vec<_> = fx.iter().filter_map(posted).collect();
    assert_eq!(posts, [(FIRST + 1, "/api/signal".into(), b"host\nv=0".to_vec())]);
    assert!(!r.streams(FIRST + 2), "a post names its URL, or it is not made");
    let workers: Vec<u32> = k.procs().iter().map(|p| p.0).filter(|&w| w != pool).collect();
    assert_eq!(workers.len(), 2, "a name that is no word starts nothing");
    // What it was told: the device first, then the ask, the watcher, the workers.
    let told = read(&mut k, &mut fs, pool);
    let ops: Vec<u8> = told.iter().map(|f| f.op).collect();
    assert_eq!(&ops[..2], [p::INFO, p::ASK]);
    assert!(ops.contains(&p::WATCH) && told.iter().filter(|f| f.op == p::SPAWNED).count() == 3);
    assert!(told.iter().any(|f| f.op == p::SPAWNED && f.a == 0));
    // A post's answer as it comes, its end, a link's news, a worker's output: each goes on as
    // a frame.
    r.heard(Event::Chunk { id: FIRST + 1, data: b"K7".to_vec() }, 2.0);
    r.heard(Event::StreamEnd { id: FIRST + 1, status: 200, error: String::new() }, 2.0);
    r.heard(Event::LinkData { id: 1, data: vec![7] }, 2.0);
    assert!(!r.streams(FIRST + 1));
    let (w, mut out) = (workers[0], Vec::new());
    k.message(&mut fs, w, &[wire::READY, wire::VERSION]);
    k.message(&mut fs, w, &Msg::ConsWrite { data: b"ready\n" }.encode());
    say(&mut out, d::FEED, w, b"0 tile\n");
    say(&mut out, d::KILL, pool, &[]);
    k.message(&mut fs, pool, &Msg::ConsWrite { data: &out }.encode());
    r.pump(&mut ctl, &mut k, &fs, Some(4));
    let told = read(&mut k, &mut fs, pool);
    let at = |op| told.iter().position(|f| f.op == op);
    assert!(at(p::PART) < at(p::HTTP), "the body, then its end");
    let part = told.iter().find(|f| f.op == p::PART).map(|f| (f.a, f.data.clone()));
    let http = told.iter().find(|f| f.op == p::HTTP).map(|f| (f.a, f.b, f.data.clone()));
    assert_eq!((part, http), (Some((1, b"K7".to_vec())), Some((1, 200, vec![]))));
    assert!(told.iter().any(|f| f.op == p::DATA && f.data == [7]));
    assert!(told.iter().any(|f| f.op == p::OUT && f.a == w && f.data == b"ready\r\n"));
    // Only its own workers may be fed or ended: the pool still runs.
    assert!(k.runs(pool) && k.procs().iter().all(|p| p.0 == pool || workers.contains(&p.0)));
    let _ = OWNER;
}

#[test]
fn a_profile_with_devices_linked_for_good_starts_the_pool_at_once() {
    // (And one whose loom is let loose: it goes on with no window open.)
    for (kept, starts) in [
        ("sha-256 AB", false),
        ("sha-256 AB\nbond h 00 0\tA\tc\tsha-256 AB", true),
        ("sha-256 AB\nloom 1 off", false),
        ("loom 1 on public public", false),
        ("sha-256 AB\nloom 1 on\ncard 00", true),
        ("loom - on public", true),
    ] {
        let (mut k, mut fs, mut ctl, mut r) =
            (Kernel::new(), Vfs::new(), Ctl::default(), Relay::default());
        k.set_isolated(true);
        fs.mkdir_all("/bin").unwrap();
        kernel::install(&mut fs, "pool", "pool").unwrap();
        ctl.storage_set("me.pins", kept);
        r.load("me");
        r.pump(&mut ctl, &mut k, &fs, None);
        assert_eq!(!k.procs().is_empty(), starts, "{kept}");
        // Once: it is not looked for again until the next sign-in.
        r.pump(&mut ctl, &mut k, &fs, None);
        assert_eq!(k.procs().len(), usize::from(starts));
    }
}

#[test]
fn a_profile_goes_on_with_the_certificate_kept_only_if_its_pins_say_its_key() {
    // A reset erases what the device keeps in storage, each profile's pins with it, and cannot
    // reach where the links' certificate is kept: a profile whose pins say no key of its own
    // (a first visit, the first link after a reset, a profile come by an erased one's number)
    // has a new one made in its place, and so is no longer the device it was. One that knows
    // its key goes on with the one kept, so the devices linked to it for good still know it.
    for (pins, kept) in [
        ("", false),
        ("sha-256 CD\ntested 1 2 3 4 0\nloom 1 on", false),
        ("bond h 00 0\tA\tmonkey sha-256 AB\tsha-256 CD", false),
        ("key sha-256 AB", true),
        ("sha-256 CD\nkey sha-256 AB\nbond h 00 0\tA\tc\tsha-256 CD", true),
    ] {
        let (mut r, mut k, mut fs, pool) = running();
        writes(&mut k, &mut fs, pool, &[(d::LINK, 1, b"")]);
        let mut ctl = Ctl::default();
        ctl.storage_set("me.pins", pins);
        r.pump(&mut ctl, &mut k, &fs, None);
        let link = Effect::Link { id: 1, cert: "me.cert".into(), kept, offer: None };
        assert!(ctl.effects().contains(&link), "{pins:?}: {:?}", ctl.effects());
    }
    // The pool keeps its key as soon as a description says it: the links made after go on with it.
    let (mut r, mut k, mut fs, pool) = running();
    let (pins, mut ctl) = (b"key sha-256 AB".as_slice(), Ctl::default());
    writes(&mut k, &mut fs, pool, &[(d::LINK, 1, b""), (d::PINS, 0, pins), (d::LINK, 2, b"")]);
    r.pump(&mut ctl, &mut k, &fs, None);
    let kept = |e: &Effect| match e {
        Effect::Link { id, kept, .. } => Some((*id, *kept)),
        _ => None,
    };
    assert_eq!(ctl.effects().iter().filter_map(kept).collect::<Vec<_>>(), [(1, false), (2, true)]);
    // The lines are the pool's to keep, in its own words: the relay only reads how they start.
    let hub = include_str!("../../../programs/pool/src/hub.rs");
    let bond = include_str!("../../../programs/pool/src/hub/bond.rs");
    assert!(hub.contains(&format!("const KEY: &str = {:?};", crate::KEY)));
    assert!(bond.contains(&format!("pub const BOND: &str = {:?};", crate::BOND)));
}

#[test]
fn what_the_pool_asked_of_the_page_ends_with_it_and_the_next_pool_starts_clean() {
    // A pool with a link and a post under way ends (End in Activity, a trap): the link is
    // closed and the post stopped, as its workers are ended.
    let (mut r, mut k, mut fs, pool) = running();
    let post = b"/api/signal\nseek".as_slice();
    writes(&mut k, &mut fs, pool, &[(d::LINK, 1, b""), (d::POST, 1, post)]);
    let mut ctl = Ctl::default();
    r.pump(&mut ctl, &mut k, &fs, None);
    assert!(ctl.effects().iter().any(|e| matches!(e, Effect::Link { id: 1, .. })));
    assert!(r.streams(FIRST + 1));
    k.kill(pool, wire::KILLED);
    let mut ctl = Ctl::default();
    r.pump(&mut ctl, &mut k, &fs, None);
    assert_eq!(ctl.effects(), [Effect::Unlink(1), Effect::Abort(FIRST + 1)]);
    assert!(!r.streams(FIRST + 1) && k.procs().is_empty());
    // What the page may still say of that link is told to no one, and starts no pool.
    let sdp = String::from("v=0 late");
    for ev in [
        Event::LinkData { id: 1, data: vec![7] },
        Event::Linked { id: 1 },
        Event::Signal { id: 1, sdp },
        Event::Unlinked { id: 1 },
    ] {
        r.heard(ev, 3.0);
    }
    r.pump(&mut ctl, &mut k, &fs, None);
    assert!(k.procs().is_empty(), "a link's last words start no pool");
    // The next pool numbers its links from 1 again. The page knows its first by a number no
    // link had before, so nothing the old one's callbacks still do can touch it; the pool
    // hears of it, and asks for it, by its own number.
    r.ask(9, &Request::Test, 4.0);
    r.pump(&mut ctl, &mut k, &fs, None);
    let pool = k.procs()[0].0;
    ready(&mut k, &mut fs, pool);
    writes(&mut k, &mut fs, pool, &[(d::LINK, 1, b"v=0 offer")]);
    let mut ctl = Ctl::default();
    r.pump(&mut ctl, &mut k, &fs, None);
    let (cert, offer) = ("me.cert".into(), Some("v=0 offer".into()));
    assert_eq!(ctl.effects().last(), Some(&Effect::Link { id: 2, cert, kept: false, offer }));
    r.heard(Event::LinkData { id: 1, data: b"the old link's".to_vec() }, 5.0);
    r.heard(Event::Signal { id: 2, sdp: "v=0 answer".into() }, 5.0);
    r.heard(Event::LinkData { id: 2, data: vec![9] }, 5.0);
    let send = [(d::SEND, 1, b"hi".as_slice()), (d::ACCEPT, 1, b"v=0 x"), (d::UNLINK, 1, b"")];
    writes(&mut k, &mut fs, pool, &send);
    writes(&mut k, &mut fs, pool, &[(d::SEND, 1, b"after it closed"), (d::ACCEPT, 7, b"no link")]);
    let mut ctl = Ctl::default();
    r.pump(&mut ctl, &mut k, &fs, None);
    let asked = [
        Effect::LinkSend { id: 2, data: b"hi".to_vec() },
        Effect::Accept { id: 2, answer: "v=0 x".into() },
        Effect::Unlink(2),
    ];
    assert_eq!(ctl.effects(), asked);
    let told = read(&mut k, &mut fs, pool);
    let links: Vec<_> = told.iter().filter(|f| [p::SIGNAL, p::DATA].contains(&f.op)).collect();
    let heard: Vec<_> = links.iter().map(|f| (f.op, f.a, f.data.as_slice())).collect();
    assert_eq!(heard, [(p::SIGNAL, 1, b"v=0 answer".as_slice()), (p::DATA, 1, &[9])]);
    // A link the page lost is told once, and is then no one's.
    let (mut r, mut k, mut fs, pool) = running();
    writes(&mut k, &mut fs, pool, &[(d::LINK, 4, b"")]);
    r.pump(&mut Ctl::default(), &mut k, &fs, None);
    r.heard(Event::Unlinked { id: 1 }, 6.0);
    r.heard(Event::Unlinked { id: 1 }, 6.0);
    r.heard(Event::LinkData { id: 1, data: vec![1] }, 6.0);
    writes(&mut k, &mut fs, pool, &[(d::SEND, 4, b"gone")]);
    let mut ctl = Ctl::default();
    r.pump(&mut ctl, &mut k, &fs, None);
    let told = read(&mut k, &mut fs, pool);
    let lost = told.iter().filter(|f| [p::UNLINKED, p::DATA].contains(&f.op));
    assert_eq!(lost.map(|f| (f.op, f.a)).collect::<Vec<_>>(), [(p::UNLINKED, 4)]);
    assert!(ctl.effects().is_empty(), "{:?}", ctl.effects());
}

#[test]
fn a_pool_that_cannot_start_asks_nothing_of_the_page() {
    // On a page that is not isolated (the dev server's `--plain`, on an origin whose profile
    // let its loom loose before) no program starts. The storage estimate asked anyway came
    // back as news for the pool, which tried to start it again, which asked again: a loop
    // that read the pins and the tape from storage each round, for as long as the tab stayed.
    let (mut k, mut fs, mut ctl, mut r) =
        (Kernel::new(), Vfs::new(), Ctl::default(), Relay::default());
    fs.mkdir_all("/bin").unwrap();
    kernel::install(&mut fs, "pool", "pool").unwrap();
    ctl.storage_set("me.pins", "loom 1 on");
    r.load("me");
    assert_eq!(r.pump(&mut ctl, &mut k, &fs, None), None);
    assert!(k.procs().is_empty() && !ctl.effects().contains(&Effect::Estimate));
    // An estimate's answer is news for the pool that asked: with none running (it ended since)
    // it starts no other.
    let (mut r, mut k, fs, pool) = running();
    r.pump(&mut Ctl::default(), &mut k, &fs, None);
    k.kill(pool, wire::KILLED);
    r.pump(&mut Ctl::default(), &mut k, &fs, None);
    r.heard(Event::Estimated { quota_mb: 1 }, 0.0);
    let mut ctl = Ctl::default();
    assert_eq!(r.pump(&mut ctl, &mut k, &fs, None), None);
    assert!(k.procs().is_empty() && ctl.effects().is_empty(), "{:?}", ctl.effects());
}
