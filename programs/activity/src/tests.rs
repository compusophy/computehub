use uiwire::stat::{LOUD, Proc, Stats};

use super::*;

/// A process as a sample lists it: pid, window, state, argv, DRAWs; then its meters (ms busy,
/// KB), if it has them.
type P = (u32, u32, u8, &'static str, u32, Option<(u32, u32)>);

/// The desktop's sample at `at` ms: `loud` counts by index (the rest 0), the processes, the
/// desktop's µs and frames by the watcher, a timer and other; Activity's own meters (`own` ms,
/// 9,000 KB).
fn sample(at: u32, loud: &[(usize, u32)], procs: &[P], us: u32, own: u32) -> Event {
    let mut counts = vec![0; LOUD];
    loud.iter().for_each(|&(i, n)| counts[i] = n);
    let argv = |s: &str| s.split(' ').map(String::from).collect();
    let proc =
        |r: &P| Proc { pid: r.0, window: r.1, state: r.2, argv: argv(r.3), counts: vec![r.4] };
    let meters = procs.iter().filter_map(|r| r.5.map(|(b, kb)| (r.0, vec![b, kb]))).collect();
    let quiet = vec![1, 2, 3, us, 18_000];
    let s = Stats {
        at,
        loud: counts,
        procs: procs.iter().map(proc).collect(),
        meters,
        quiet,
        own: vec![own, 9_000],
    };
    Event::Stats { data: s.encode() }
}

/// Every node of `nodes` and their children, in pre-order.
fn all(nodes: &[Node]) -> Vec<&Node> {
    nodes.iter().flat_map(|n| [vec![n], all(n.children())].concat()).collect()
}

/// The texts of `nodes`, in order: Texts, Buttons' labels, Entries' names and cells.
fn texts(nodes: &[Node]) -> Vec<String> {
    let text = |n: &&Node| match n {
        Node::Text { text, .. } | Node::Button { label: text, .. } => Some(text.clone()),
        Node::Entry { text, detail, .. } => Some([text, "|", detail].concat()),
        _ => None,
    };
    all(nodes).iter().filter_map(text).collect()
}

/// The values of the Charts of `nodes`, in order.
fn charts(nodes: &[Node]) -> Vec<Vec<u16>> {
    let chart = |n: &&Node| match n {
        Node::Chart { values, .. } => Some(values.clone()),
        _ => None,
    };
    all(nodes).iter().filter_map(chart).collect()
}

/// Activity `w` wide after `events`, and its last frame's nodes.
fn shown(w: u16, events: &[Event]) -> (Activity, Vec<Node>) {
    let mut a = Activity::default();
    a.event(&Event::Resize { w, h: 560 });
    events.iter().for_each(|e| _ = a.event(e));
    let nodes = a.frame().nodes;
    (a, nodes)
}

#[test]
fn it_watches_from_its_first_size_and_frames_only_what_changes() {
    let mut a = Activity::default();
    assert!(a.event(&Event::Resize { w: 720, h: 560 }));
    let f = a.frame();
    assert_eq!(
        (f.title.as_str(), &f.requests[..]),
        ("Activity", &[Request::Watch { on: true }][..])
    );
    // Two pages: the pool has a window of its own.
    let pages = Node::Pages { id: NAV, on: 0, labels: "Performance\nProcesses".into() };
    assert!(f.nodes[0] == pages && !a.event(&Event::Click { id: NAV + 2 }));
    assert!(texts(&f.nodes).contains(&"Asking the desktop\u{2026}".to_string()));
    // The same again changes nothing; a sample does.
    assert!(!a.event(&Event::Resize { w: 720, h: 560 }) && !a.event(&Event::Focus { on: false }));
    assert!(a.event(&sample(1000, &[], &[], 0, 0)));
    // A phone's window watches while it has the focus, and measures anew after a pause.
    let mut a = Activity::default();
    a.event(&Event::Resize { w: 400, h: 800 });
    a.event(&sample(1000, &[], &[], 0, 0));
    a.event(&Event::Focus { on: false });
    a.event(&sample(2000, &[], &[], 0, 0));
    let watched: Vec<_> = a.frame().requests;
    assert_eq!(watched, [Request::Watch { on: true }, Request::Watch { on: false }]);
    a.event(&Event::Focus { on: true });
    a.event(&sample(9000, &[], &[], 0, 0));
    assert!(a.prev.is_none() && a.now.is_none(), "no rate spans the pause");
}

#[test]
fn the_graphs_take_a_point_a_second_the_seconds_between_samples_at_their_average() {
    let spin: P = (2, 5, stat::RUNS, "spin", 0, Some((0, 2_000)));
    let spun = |busy| (2, 5, stat::RUNS, "spin", 0, Some((busy, 2_000)));
    let (a, _) = shown(
        720,
        &[
            sample(1_000, &[], &[spin], 0, 0),
            // A second: the program a whole core, the desktop a tenth, 30 frames for the person.
            sample(2_000, &[(stat::INPUT, 30)], &[spun(1_000)], 100_000, 0),
            // Then three seconds at once: the program half of them, 30 frames more.
            sample(5_000, &[(stat::INPUT, 60)], &[spun(2_500)], 100_000, 0),
        ],
    );
    assert_eq!(a.graphs[0].0, [1_100, 500, 500, 500]);
    assert_eq!(a.graphs[2].0, [30, 10, 10, 10]);
    // Memory is a level: the desktop's, the program's and Activity's own; the seconds before a
    // change as they were.
    assert_eq!(a.graphs[1].0, [29_000; 5]);
    let rows = &a.rows.iter().find(|r| r.0 == 2).unwrap().1;
    assert_eq!(rows.0, [1_000, 500, 500, 500]);
    // A minute is kept; as a chart, the seconds not yet seen unknown, the rest per mille of the top.
    let mut h = History::default();
    h.add(100, 7);
    assert_eq!(h.0.len(), SECONDS);
    let Node::Chart { values, .. } = History(vec![500, 1_000, 2_000]).chart(11, 64, 1_000) else {
        panic!()
    };
    assert_eq!((values.len(), &values[57..]), (SECONDS, &[500, 1_000, 1_000][..]));
    assert!(values[..57].iter().all(|&v| v == uiwire::UNKNOWN), "not yet seen");
    assert_eq!([nice(0), nice(11), nice(36_250), nice(u32::MAX)], [10, 20, 50_000, u32::MAX]);
}

#[test]
fn performance_shows_four_graphs_and_storage_side_by_side_when_wide() {
    let ai = [
        (stat::ASKED, 3),
        (stat::TOKENS_IN, 11_000),
        (stat::TOKENS_OUT, 1_400),
        (stat::MICROUSD, 19_400),
        (stat::FAILED, 1),
    ];
    let home = [(stat::HOME, 4_200_000)];
    let events = [
        sample(1_000, &home, &[], 0, 0),
        sample(2_000, &[&home[..], &ai].concat(), &[], 50_000, 30),
    ];
    let (_, nodes) = shown(720, &events);
    let said = texts(&nodes);
    for line in [
        "CPU",
        "8%",
        "Desktop 5%\u{b7}programs 3%",
        "Memory",
        "28 MB",
        "Frames",
        "0 fps",
        "Nothing is drawing.",
        "12.4k tokens",
        "3 requests\u{b7}about $0.02\u{b7}1 failed",
        "4.2 MB of about 5 MB",
        "Show your files",
    ] {
        assert!(said.iter().any(|s| s.replace(DOT, "\u{b7}").contains(line)), "{line}: {said:?}");
    }
    assert_eq!(charts(&nodes).len(), 4);
    let pairs = nodes
        .iter()
        .filter(|n| matches!(n, Node::Row { children, .. } if children.len() == 2))
        .count();
    assert_eq!(pairs, 2, "two cards a row");
    // Nearly full is yellow; unkept red, saying why. Narrow, the cards stack.
    let meter = |nodes: &[Node]| {
        all(nodes).iter().find_map(|n| match n {
            Node::Meter { hue, value, .. } => Some((*hue, *value)),
            _ => None,
        })
    };
    assert_eq!(meter(&nodes), Some((3, 840)));
    let (_, nodes) = shown(400, &[sample(1_000, &[(stat::UNKEPT, 1)], &[], 0, 0)]);
    assert_eq!(meter(&nodes), Some((1, 0)));
    assert!(texts(&nodes).iter().any(|s| s.starts_with("This browser refused")));
    assert!(!nodes.iter().any(|n| matches!(n, Node::Row { .. })));
}

#[test]
fn processes_is_a_table_sorted_by_the_column_picked_and_a_row_opens_its_page() {
    #[rustfmt::skip]
    let procs: [P; 3] = [
        (2, 5, stat::RUNS, "spin", 0, Some((0, 3_000))), (3, 6, stat::IDLE, "files", 0, Some((0, 8_000))),
        (4, 7, stat::RUNS, "studio run /apps/Snake.app", 0, Some((0, 1_000))),
    ];
    let later = [
        (2, 5, stat::RUNS, "spin", 0, Some((900, 3_000))),
        procs[1],
        (4, 7, stat::RUNS, "studio run /apps/Snake.app", 30, Some((100, 1_000))),
    ];
    let events = [
        sample(1_000, &[], &procs, 0, 0),
        sample(2_000, &[], &later, 20_000, 10),
        Event::Click { id: NAV + 1 },
    ];
    let (mut a, nodes) = shown(720, &events);
    assert!(matches!(nodes[0], Node::Pages { on: 1, .. }));
    assert!(nodes.contains(&Node::Columns {
        id: SORT,
        on: 2,
        labels: "Name\tCPU\tMemory\tFrames".into()
    }));
    let rows: Vec<String> = texts(&nodes).into_iter().filter(|s| s.contains('|')).collect();
    #[rustfmt::skip]
    assert_eq!(rows, [
        "spin\nin Terminal \u{b7} working|90%\t3.1 MB\t0", "Snake.app\ndrawing|10%\t1.0 MB\t30",
        "The desktop\nhome screen and windows|2%\t18 MB\t\u{2014}", "Activity\nthis window|1%\t9.2 MB\t\u{2014}",
        "Files\nwaiting for you|0%\t8.2 MB\t0",
    ]);
    // By name, then by memory.
    a.event(&Event::Click { id: SORT });
    let first =
        |a: &mut Activity| texts(&a.frame().nodes).into_iter().find(|s| s.contains('|')).unwrap();
    assert!(first(&mut a).starts_with("Activity"));
    a.event(&Event::Click { id: SORT + 2 });
    assert!(first(&mut a).starts_with("The desktop"));
    // A program's page: its CPU over the minute and End, which asks the desktop and goes back.
    a.event(&Event::Click { id: ROW + 2 });
    let page = texts(&a.frame().nodes);
    assert!(
        page.contains(&"spin".to_string()) && page.contains(&"End spin".to_string()),
        "{page:?}"
    );
    assert!(page.iter().any(|s| s.contains("It stops at once, as Ctrl+C would.")));
    a.event(&Event::Click { id: END });
    let f = a.frame();
    assert_eq!((a.page, &f.requests[..]), (Page::Processes, &[Request::End { pid: 2 }][..]));
    assert!(!texts(&f.nodes).iter().any(|s| s.starts_with("spin")), "ended, left out");
    // The desktop's page and Activity's have no End; Escape goes back; a page gone, the table.
    for id in [DESKTOP, OWN] {
        a.event(&Event::Click { id });
        assert!(!texts(&a.frame().nodes).iter().any(|s| s.starts_with("End")));
        a.event(&Event::Key { id: 0, key: Key::Escape, mods: 0, ch: '\0' });
        assert_eq!(a.page, Page::Processes);
    }
    a.event(&Event::Click { id: ROW + 4 });
    a.event(&sample(3_000, &[], &procs[..2], 0, 0));
    assert_eq!(a.page, Page::Processes);
    // Narrow, the table drops its frames column.
    let (_, nodes) = shown(400, &events);
    assert!(nodes.contains(&Node::Columns { id: SORT, on: 2, labels: "Name\tCPU\tMemory".into() }));
}

#[test]
fn numbers_read_as_people_say_them() {
    assert_eq!(
        [740, 212_000, 999_999, 1_300_000, 18_400_000].map(bytes),
        ["740 B", "212 KB", "1.0 MB", "1.3 MB", "18 MB"]
    );
    assert_eq!(
        [None, Some(0), Some(5), Some(120), Some(1800)].map(percent),
        ["\u{2014}", "0%", "<1%", "12%", "180%"]
    );
    assert_eq!([940, 12_400, 1_234_567].map(tokens), ["940", "12.4k", "1.2M"]);
    assert_eq!(
        [1, 4_999, 5_000, 19_400, 1_254_999].map(dollars),
        ["under $0.01", "under $0.01", "about $0.01", "about $0.02", "about $1.25"]
    );
    assert_eq!([growth(5, 9), growth(9, 5), growth(u32::MAX, 1)], [4, 0, 2]);
}

#[test]
fn a_pool_snapshot_close_on_the_last_still_brings_each_devices_model_and_speed() {
    use uiwire::pool::{Device, Snap};
    let (mut page, mut asked) = (PoolPage::default(), Vec::new());
    let snap = |at, tok, units| {
        let d = Device { name: "A".into(), model: "m".into(), tok, units, ..Device::default() };
        Event::Pool { data: Snap { at, devices: vec![d], ..Snap::default() }.encode() }
    };
    for (at, tok, units) in [(1000, 455, 0), (2000, 455, 1000), (2250, 439, 5000)] {
        page.event(&snap(at, tok, units), &mut asked);
    }
    let d = &page.cur.as_ref().unwrap().devices[0];
    assert_eq!((d.tok, d.units), (439, 1000), "its speed as it is now, its counter for the rates");
}

#[test]
fn two_linked_devices_of_one_name_each_have_their_own_traffic() {
    use uiwire::pool::{Device, Snap};
    // Three PCs with the same browser are each "Windows · Chrome", this one too: they differ
    // by their keys.
    let (mut page, mut asked) = (PoolPage::default(), Vec::new());
    let named = |id: &str, rx| {
        let (name, id) = ("Windows \u{b7} Chrome".into(), id.into());
        Device { name, id, rx, ..Device::default() }
    };
    let snap = |at, heard: &[(&str, u64)]| {
        let me = std::iter::once(named("cccccccc", 0));
        let devices = me.chain(heard.iter().map(|d| named(d.0, d.1))).collect();
        Event::Pool { data: Snap { at, devices, ..Snap::default() }.encode() }
    };
    page.event(&snap(1000, &[("aaaaaaaa", 4000), ("bbbbbbbb", 10_000)]), &mut asked);
    page.event(&snap(2000, &[("aaaaaaaa", 5000), ("bbbbbbbb", 15_000)]), &mut asked);
    // A minute each: 1 KB a second heard from the one, 5 KB from the other. Kept by name
    // they were one, and their bytes taken against the first device of that name, this one,
    // which counts none: both rates in one graph, 5 KB and 15 KB a second, and each card
    // saying "Heard 15 KB/s".
    let heard = |page: &PoolPage| page.links.iter().map(|l| l.1.0.clone()).collect::<Vec<_>>();
    assert_eq!(heard(&page), [vec![1000], vec![5000]]);
    let shown = format!("{:?}", page.nodes(true));
    assert!(shown.contains("Heard 1 KB/s") && shown.contains("Heard 5 KB/s"), "{shown}");
    // The first goes: its minute with it, the other's stays its own and goes on.
    page.event(&snap(3000, &[("bbbbbbbb", 17_000)]), &mut asked);
    assert_eq!(heard(&page), [vec![5000, 2000]]);
    // A stranger has no key to tell it by: its name, which the pool gives it, is its own.
    let (mut page, mut asked) = (PoolPage::default(), Vec::new());
    let strangers = |at, rx: [u64; 2]| {
        let device = |n: &str, rx| Device { name: n.into(), rx, ..Device::default() };
        let devices = vec![device("me", 0), device("Public device 1", rx[0])];
        let devices = [devices, vec![device("Public device 2", rx[1])]].concat();
        Event::Pool { data: Snap { at, devices, ..Snap::default() }.encode() }
    };
    page.event(&strangers(1000, [0, 0]), &mut asked);
    page.event(&strangers(2000, [300, 400]), &mut asked);
    assert_eq!(heard(&page), [vec![300], vec![400]]);
}

#[test]
fn a_linked_devices_buttons_ask_the_pool_by_its_key() {
    use uiwire::pool::{Bond, OFF, OFFLINE, ONLINE, Snap};
    let mut l = Links::default();
    let bond =
        |key: &str, state| Bond { name: "Linux".into(), key: key.into(), state, ..Bond::default() };
    let bonds = vec![
        bond("sha-256 AA:BB:CC:DD", ONLINE),
        bond("sha-256 EE:FF", OFFLINE),
        bond("sha-256 GG:HH", OFF),
    ];
    l.event(&Event::Pool { data: Snap { at: 1, bonds, ..Snap::default() }.encode() });
    // Connected: Disconnect. Away: Try now, Disconnect. Disconnected (kept): Connect. Each:
    // Unlink. The key said short.
    let shown = format!("{:?}", l.frame().nodes);
    assert!(shown.contains("Linked devices") && shown.contains("key AA:BB:CC"), "{shown}");
    assert!(shown.contains("connected") && shown.contains("disconnected \u{b7} link kept"));
    let count = |label: &str| shown.matches(&format!("label: \"{label}\"")).count();
    let counts = [count("Disconnect"), count("Try now"), count("Connect"), count("Unlink")];
    assert_eq!(counts, [2, 1, 1, 3], "{shown}");
    for id in [1, 2, 3, 6] {
        l.event(&Event::Click { id: pool::BOND + id });
    }
    let asked = l.frame().requests;
    assert_eq!(
        asked,
        [
            Request::Link { what: "unlink sha-256 AA:BB:CC:DD".into() },
            Request::Link { what: "disconnect sha-256 AA:BB:CC:DD".into() },
            Request::Link { what: "connect sha-256 EE:FF".into() },
            Request::Link { what: "connect sha-256 GG:HH".into() },
        ]
    );
}

#[test]
fn a_memory_floor_is_said_in_words_the_desktops_fonts_have() {
    use uiwire::pool::{Device, Snap};
    let mut l = Links::default();
    let d = |name: &str, floor| Device {
        name: name.into(),
        tested: 1,
        cpun: 100,
        mem: 2048,
        floor,
        ..Device::default()
    };
    let snap = Snap { at: 1, devices: vec![d("A", true), d("B", false)], ..Snap::default() };
    l.event(&Event::Pool { data: snap.encode() });
    let shown = format!("{:?}", l.frame().nodes);
    assert!(!shown.contains('\u{2265}'), "no sign the fonts lack");
    assert!(shown.contains("2.0+ GB") && shown.contains("at least 2.0 GB usable"), "{shown}");
    assert!(shown.contains("4.0+ GB usable RAM"), "a total with a floor in it is one too");
}

#[test]
fn pools_window_is_the_pool_alone_and_says_it_shows_at_its_first_size_and_each_tick() {
    let mut l = Links::default();
    let shows = Request::Link { what: "open".into() };
    // Its first size: a timer, and the word that starts the pool, so what it keeps shows, and
    // has it send its snapshots here.
    assert!(l.event(&Event::Resize { w: 560, h: 640 }));
    let f = l.frame();
    assert_eq!(f.title, "Pool");
    assert_eq!(f.requests, [Request::Timer { ms: links::RENEW }, shows.clone()]);
    // The page alone, scrolled; narrow, its table has fewer columns.
    let [Node::Scroll { children, .. }] = &f.nodes[..] else { panic!("{:?}", f.nodes) };
    assert!(matches!(&children[..], [Node::Col { gap: 10, .. }]));
    assert_eq!(texts(&f.nodes)[0], "Pool");
    let head = |f: &Frame| {
        all(&f.nodes).iter().find_map(|n| match n {
            Node::Columns { labels, .. } => Some(labels.clone()),
            _ => None,
        })
    };
    assert_eq!(head(&f).as_deref(), Some("Device\tCPU\tShare"));
    // The same size again changes nothing; wide, every column, and it starts once.
    assert!(!l.event(&Event::Resize { w: 560, h: 640 }));
    assert!(l.event(&Event::Resize { w: NARROW, h: 640 }));
    let f = l.frame();
    assert!(f.requests.is_empty(), "{:?}", f.requests);
    assert_eq!(head(&f).as_deref(), Some("Device\tCPU\tRAM\tStorage\tShare"));
    // Each tick says it shows still: the pool sends its snapshots a while after the last word.
    // Taking the focus says it too (no tick came while it was hidden); losing it says nothing.
    assert!(l.event(&Event::Tick { ms: links::RENEW }));
    assert!(l.event(&Event::Focus { on: true }));
    assert_eq!(l.frame().requests, [shows.clone(), shows]);
    assert!(!l.event(&Event::Focus { on: false }));
    // The page's buttons open the colony's apps from here, as they did from Activity.
    for id in [pool::CIRCLES, pool::FRACTAL] {
        assert!(l.event(&Event::Click { id }));
    }
    let open = |name: &str| Request::Open { name: name.into() };
    assert_eq!(l.frame().requests, [open("circles"), open("fractal")]);
    // Every edit gets a frame, one that changes nothing too: the desktop waits for it.
    assert!(l.event(&Event::Change { id: pool::CODE, version: 1, text: String::new() }));
}

#[test]
fn pools_window_is_named_in_the_table_as_the_other_system_apps_are() {
    // Its program runs as `links`: Pool in the table, in a window of its own, no Terminal's.
    let procs: [P; 1] = [(2, 5, stat::RUNS, "links", 0, Some((0, 3_000)))];
    let (a, _) = shown(720, &[sample(1_000, &[], &procs, 0, 0)]);
    let row = a.table().into_iter().find(|r| r.key == 2).unwrap();
    assert_eq!((row.name.as_str(), row.terminal, row.window), ("Pool", false, 5));
}
