use crate::wire::{self, Job, Msg, Start, Stdin, Stdout};
use crate::{Effect, Kernel, Load, Program, Spawn, program};
use vfs::Vfs;

/// A kernel for window 5 running `sh` on a 100 x 30 console under `/`, past its READY, with the
/// programs `/bin/a` and `/bin/b`, the wasm `/tmp/w.wasm` and the file `/tmp/f`.
struct Sh {
    k: Kernel,
    fs: Vfs,
    sh: u32,
}

impl Sh {
    fn new() -> Sh {
        let (mut k, mut fs) =
            (Kernel { isolated: true, owner: 5, ..Kernel::default() }, Vfs::new());
        fs.mkdir("/bin").and(crate::install(&mut fs, "a", "toolbox")).unwrap();
        fs.write("/bin/b", b"#!wasm /tmp/w.wasm").and(fs.write("/tmp/w.wasm", b"\0asm")).unwrap();
        fs.write("/tmp/f", b"text").unwrap();
        let (argv, program) = (vec!["sh".into()], Program::Url("bin/toolbox.wasm".into()));
        let (cwd, stdout, roots) = ("/".into(), Stdout::Console, vec!["/".into()]);
        let sh = k.spawn(Spawn { argv, program, cwd, tty: Some((80, 24)), stdout, roots }).unwrap();
        k.message(&mut fs, sh, &[wire::READY, wire::VERSION]);
        k.resize(sh, 100, 30);
        let _ = (k.take_effects(), k.take_woken());
        Sh { k, fs, sh }
    }
    /// `m` from `pid`: the effects.
    fn send(&mut self, pid: u32, m: Msg<'_>) -> Vec<Effect> {
        self.k.message(&mut self.fs, pid, &m.encode());
        self.k.take_effects()
    }
    /// The shell starts `job`: the reply's errno and data.
    fn spawn(&mut self, job: &Job<'_>) -> (u16, Vec<u8>) {
        match &self.send(self.sh, Msg::Spawn { job: &job.encode() })[..] {
            [.., Effect::Reply { errno, data, .. }] => (*errno, data.clone()),
            fx => panic!("{fx:?}"),
        }
    }
    /// Each of `pids` READY: their Starts and programs.
    fn ready(&mut self, pids: &[u32]) -> Vec<(Start, Load)> {
        let ready = [wire::READY, wire::VERSION];
        pids.iter().for_each(|&pid| self.k.message(&mut self.fs, pid, &ready));
        let starts = self.k.take_effects().into_iter().map(|e| match e {
            Effect::Start { msg, program, .. } => (Start::decode(&msg).unwrap(), program),
            e => panic!("{e:?}"),
        });
        starts.collect()
    }
}
fn job<'a>(stages: &[(&'a str, &str)], stdin: Stdin, stdout: Stdout, data: &'a [u8]) -> Job<'a> {
    let argv = |s: &str| s.split(' ').map(String::from).collect();
    let stages = stages.iter().map(|&(path, words)| (path, argv(words))).collect();
    Job { cwd: "/tmp", stdin, stdout, stages, data }
}
fn reply(pid: u32, data: &[u8]) -> Effect {
    Effect::Reply { pid, errno: 0, data: data.to_vec() }
}
fn err(pid: u32, errno: u16) -> Effect {
    Effect::Reply { pid, errno, data: vec![] }
}

#[test]
fn a_job_starts_its_stages_piped_on_the_console_and_its_wait_gets_the_last_status() {
    let mut s = Sh::new();
    let ab = job(&[("/bin/a", "a 1"), ("/bin/b", "b")], Stdin::Pipe, Stdout::Console, b"in");
    let (sh, j) = (s.sh, s.spawn(&ab));
    assert_eq!(j, (0, 3u32.to_le_bytes().to_vec()), "the job is its first pid");
    assert!(s.k.owns(sh) && s.k.owns(4), "the shell's window owns its job");
    s.k.set_owner(6);
    assert!(!s.k.owns(4) && !s.k.owns(9), "another window owns none of it");
    s.k.set_owner(5);
    let starts = s.ready(&[3, 4]);
    #[rustfmt::skip]
    let want = |pid, argv: &str, stdin, stdout| Start { role: wire::Role::Process, pid,
        tty: Some((100, 30)), stdin, stdout, cwd: "/tmp".into(), roots: vec!["/".into()],
        argv: argv.split(' ').map(String::from).collect(), env: vec![] };
    let (url, wasm) = (Load::Url("bin/toolbox.wasm".into()), Load::Bytes(b"\0asm".into()));
    assert_eq!(starts[0], (want(3, "a 1", Stdin::Pipe, Stdout::Pipe), url));
    assert_eq!(starts[1], (want(4, "b", Stdin::Pipe, Stdout::Console), wasm));
    // The first reads the job's bytes, then an end of file; the second waits for the first's.
    let reads = [3, 3, 4].map(|pid| s.send(pid, Msg::PipeRead { max: 64 }));
    assert_eq!(reads, [vec![reply(3, b"in")], vec![reply(3, b"")], vec![]]);
    assert_eq!(s.send(3, Msg::PipeWrite { data: b"out" }), [reply(4, b"out"), reply(3, b"")]);
    // Both write to the console; the shell's WAIT waits for both.
    s.send(3, Msg::ConsWrite { data: b"a:" });
    s.send(4, Msg::ConsWrite { data: b"b!" });
    assert_eq!((s.k.take_output(sh), s.k.take_woken()), (b"a:b!".to_vec(), vec![5]));
    assert!(s.send(sh, Msg::Wait { job: 3 }).is_empty());
    assert!(s.send(4, Msg::PipeRead { max: 9 }).is_empty());
    // The writer's end is its reader's end of file; the last's status is the job's, and both go.
    assert_eq!(s.send(3, Msg::Exit { status: 9 }), [Effect::Kill { pid: 3 }, reply(4, b"")]);
    let end = [Effect::Kill { pid: 4 }, reply(sh, &2i32.to_le_bytes())];
    assert_eq!(s.send(4, Msg::Exit { status: 2 }), end);
    assert_eq!(s.k.procs(), [(sh, "sh".into(), true)]);
    assert_eq!(s.send(sh, Msg::Wait { job: 3 }), [err(sh, wire::ECHILD)]);
}

#[test]
fn pipes_hold_back_a_writer_ahead_of_its_reader_and_end_with_either() {
    let mut s = Sh::new();
    let ab = job(&[("/bin/a", "a"), ("/bin/b", "b")], Stdin::Console, Stdout::Null, b"");
    s.spawn(&ab);
    let starts = s.ready(&[3, 4]);
    assert_eq!((&starts[0].0.stdin, &starts[1].0.stdout), (&Stdin::Console, &Stdout::Null));
    // Past MAX_PIPE bytes unread a write waits, until a read leaves no more than that.
    let big = vec![7; wire::MAX_PIPE];
    assert_eq!(s.send(3, Msg::PipeWrite { data: &big }), [reply(3, b"")]);
    assert!(s.send(3, Msg::PipeWrite { data: b"xy" }).is_empty());
    assert_eq!(s.send(4, Msg::PipeRead { max: 1 }), [reply(4, &[7])], "still past");
    assert_eq!(s.send(4, Msg::PipeRead { max: 1 }), [reply(3, b""), reply(4, &[7])]);
    // A reader that ends leaves its writer no one: EPIPE, waiting and then.
    assert!(s.send(3, Msg::PipeWrite { data: &big }).is_empty());
    assert_eq!(s.send(4, Msg::Exit { status: 0 }), [Effect::Kill { pid: 4 }, err(3, wire::EPIPE)]);
    assert_eq!(s.send(3, Msg::PipeWrite { data: b"z" }), [err(3, wire::EPIPE)]);
    // A process with no pipe reads an end of file.
    assert_eq!(s.send(s.sh, Msg::PipeRead { max: 9 }), [reply(s.sh, b"")]);
}

#[test]
fn ctrl_c_ends_the_job_on_the_console_and_a_mode_it_set() {
    let mut s = Sh::new();
    let sh = s.sh;
    s.spawn(&job(&[("/bin/a", "a"), ("/bin/a", "a")], Stdin::Console, Stdout::Console, b""));
    s.ready(&[3, 4]);
    // A stage reads the console in the mode it set, which goes with it.
    s.send(3, Msg::ConsMode { bits: wire::MODE_RAW });
    s.send(sh, Msg::Wait { job: 3 });
    assert!(s.send(4, Msg::ConsRead { max: 9 }).is_empty() && s.k.idle(sh));
    s.k.input(sh, b"k");
    assert_eq!(s.k.take_effects(), [reply(4, b"k")]);
    s.send(3, Msg::Exit { status: 0 });
    assert_eq!((s.k.mode(sh).raw, s.k.mode(sh).echo), (false, true));
    // Ctrl+C ends what runs on the console, not the shell holding it.
    s.k.input(sh, b"x\x03");
    let i = 130i32.to_le_bytes();
    assert_eq!(s.k.take_effects(), [Effect::Kill { pid: 4 }, reply(sh, &i)]);
    assert_eq!(s.k.take_output(sh), b"x^C");
    assert_eq!(s.k.procs(), [(sh, "sh".into(), true)]);
}

#[test]
fn a_console_holds_its_writers_past_what_may_wait_untaken_and_a_read_wakes_who_takes_it() {
    let mut s = Sh::new();
    let sh = s.sh;
    s.spawn(&job(&[("/bin/a", "a"), ("/bin/a", "a")], Stdin::Console, Stdout::Console, b""));
    s.ready(&[3, 4]);
    s.send(sh, Msg::ConsMode { bits: wire::MODE_RAW });
    let hold = |pid, value| Effect::Word { pid, index: wire::HOLD, value };
    let ring = vec![b'x'; wire::MAX_PAYLOAD];
    let wrote = |s: &mut Sh, pid, data: &[u8]| s.send(pid, Msg::ConsWrite { data });
    // Two rings' worth may wait untaken; the writer that passes it waits, told once, and so
    // does each that writes after it, the shell holding the console too.
    assert_eq!([wrote(&mut s, 3, &ring), wrote(&mut s, 3, &ring)], [vec![], vec![]]);
    assert_eq!(wrote(&mut s, 3, b"y"), [hold(3, 1)]);
    assert_eq!((wrote(&mut s, 3, b"z"), wrote(&mut s, sh, b"!")), (vec![], vec![hold(sh, 1)]));
    // Taken oldest first, the rest left; while more than may wait is left, they wait on.
    assert_eq!((s.k.take_output_max(sh, 2), s.k.take_effects()), (b"xx".to_vec(), vec![]));
    // Down to what may wait, every writer still running writes on; nothing is lost.
    wrote(&mut s, 4, b"?");
    assert_eq!(s.send(4, Msg::Exit { status: 0 }), [Effect::Kill { pid: 4 }]);
    assert_eq!(s.k.take_output_max(sh, 2).len(), 2);
    assert_eq!(s.k.take_effects(), [hold(sh, 0), hold(3, 0)]);
    let rest = s.k.take_output(sh);
    assert_eq!((rest.len(), &rest[rest.len() - 5..]), (crate::MAX_OUTPUT, &b"xyz!?"[..]));
    assert!(s.k.take_effects().is_empty() && s.k.take_output_max(sh, 9).is_empty());
    // A writer held when its console goes with what it held writes on, to no console.
    let held = [&ring[..], &ring[..], &b"y"[..]].map(|data| wrote(&mut s, 3, data));
    assert_eq!(held, [vec![], vec![], vec![hold(3, 1)]]);
    assert_eq!(s.send(sh, Msg::Exit { status: 0 }), [Effect::Kill { pid: sh }]);
    assert_eq!((s.k.reap(sh), s.k.take_effects()), (Some(0), vec![hold(3, 0)]));
    // On no console no one may be taking what a process writes: it never waits, and what is
    // kept of it untaken is the last of it, no more than a console may hold.
    assert!((0..3).all(|_| wrote(&mut s, 3, &ring).is_empty()));
    assert!(wrote(&mut s, 3, b"last").is_empty());
    let kept = s.k.take_output(3);
    assert_eq!((kept.len(), &kept[kept.len() - 4..]), (crate::MAX_OUTPUT, &b"last"[..]));
    // An event read makes room: the window is woken if a process of its has output untaken or
    // an end not yet reaped, which may have waited for that room.
    let mut s = Sh::new();
    s.spawn(&job(&[("/bin/a", "a"), ("/bin/a", "a")], Stdin::Console, Stdout::Console, b""));
    s.ready(&[3, 4]);
    let read = |s: &mut Sh| {
        s.k.message(&mut s.fs, 3, &[wire::EVENTS, 1, 0, 0, 0]);
        (s.k.take_effects(), s.k.take_woken())
    };
    (1..=5).for_each(|n| s.k.post_event(3, &[n, n]));
    // What a read gets, a byte of event `n`, and whom it wakes.
    let got = |n: u8, woken: &[u32]| (vec![reply(3, &[n])], woken.to_vec());
    assert_eq!((wrote(&mut s, sh, b"out"), s.k.take_woken()), (vec![], vec![5]));
    assert_eq!(read(&mut s), got(1, &[5]), "a part read makes room too");
    assert_eq!((s.k.take_output(sh), read(&mut s)), (b"out".to_vec(), got(1, &[])));
    s.send(4, Msg::Exit { status: 0 });
    assert_eq!((s.k.take_woken(), read(&mut s)), (vec![5], got(2, &[5])));
    assert_eq!((s.k.reap(4), read(&mut s)), (Some(0), got(2, &[])));
}

#[test]
fn a_job_starts_whole_or_not_at_all() {
    let mut s = Sh::new();
    s.fs.write("/tmp/text", b"#!/bin/sh").unwrap();
    let one = |path| job(&[("/bin/a", "a"), (path, "x")], Stdin::Console, Stdout::Console, b"");
    let mut fails: Vec<_> = ["/bin/nope", "/tmp/text", "/tmp", "bin/a", "/bin/../bin/a"]
        .map(|p| s.spawn(&one(p)).0)
        .into();
    fails.push(s.spawn(&job(&[], Stdin::Console, Stdout::Console, b"")).0);
    fails.push(s.spawn(&Job { cwd: "tmp", ..one("/bin/a") }).0);
    // A job that fits in a SPAWN, but not its Start.
    let long = ["x"; 1].map(|x| x.repeat(65_510));
    fails.push(s.spawn(&Job { stages: vec![("/bin/a", long.to_vec())], ..one("/bin/a") }).0);
    assert!(s.send(s.sh, Msg::Spawn { job: b"\0" }).iter().any(|e| *e == err(s.sh, wire::EINVAL)));
    use wire::{E2BIG, EINVAL, ENOENT, ENOEXEC};
    assert_eq!(fails, [ENOENT, ENOEXEC, ENOENT, EINVAL, EINVAL, EINVAL, EINVAL, E2BIG]);
    assert_eq!((s.k.procs().len(), s.k.take_effects()), (1, vec![]));
    // MAX_PROCS run at most: the shell and all but one more, then two more are one too many.
    let all: Vec<_> = vec![("/bin/a", "a"); wire::MAX_PROCS - 2];
    assert_eq!(s.spawn(&job(&all, Stdin::Console, Stdout::Console, b"")).0, 0);
    assert_eq!(s.spawn(&job(&all[..2], Stdin::Console, Stdout::Console, b"")).0, wire::EAGAIN);
    // Under narrower roots, only what is under them.
    let mut s = Sh::new();
    let (argv, program) = (vec!["sh".into()], Program::Url("bin/toolbox.wasm".into()));
    let (cwd, stdout, roots) = ("/tmp".into(), Stdout::Console, vec!["/tmp".into()]);
    let sh = s.k.spawn(Spawn { argv, program, cwd, tty: None, stdout, roots }).unwrap();
    s.k.message(&mut s.fs, sh, &[wire::READY, wire::VERSION]);
    s.k.take_effects();
    let ask = |s: &mut Sh, path| {
        let one = job(&[(path, "w")], Stdin::Console, Stdout::Console, b"").encode();
        s.send(sh, Msg::Spawn { job: &one })
    };
    assert_eq!(ask(&mut s, "/bin/a"), [err(sh, wire::ENOTCAPABLE)]);
    let started = ask(&mut s, "/tmp/w.wasm");
    assert_eq!(started.last(), Some(&reply(sh, &(sh + 1).to_le_bytes())));
    assert_eq!(s.ready(&[sh + 1])[0].0.tty, None, "no console to give");
    // Nor what a marker under them names outside them, there or not: a file it wrote itself
    // would else run any program in the tree, and say by its status which paths exist.
    #[rustfmt::skip]
    let markers = [("/tmp/out", "/apps/p.wasm"), ("/tmp/none", "/apps/none"),
        ("/tmp/up", "/tmp/../apps/p.wasm"), ("/tmp/in", "/tmp/w.wasm")];
    s.fs.write("/apps/p.wasm", b"\0asm").unwrap();
    for (path, target) in markers {
        s.fs.write(path, ["#!wasm ", target, "\n"].concat().as_bytes()).unwrap();
    }
    let refused = ["/tmp/out", "/tmp/none", "/tmp/up"].map(|path| ask(&mut s, path));
    let errnos = [wire::ENOTCAPABLE, wire::ENOTCAPABLE, wire::EINVAL].map(|e| vec![err(sh, e)]);
    assert_eq!((refused, s.k.procs().len()), (errnos, 3), "none started");
    assert_eq!(ask(&mut s, "/tmp/in").last(), Some(&reply(sh, &(sh + 2).to_le_bytes())));
    assert_eq!(s.ready(&[sh + 2])[0].1, Load::Bytes(b"\0asm".into()));
}

#[test]
fn programs_are_wasm_or_markers_naming_wasm() {
    let mut fs = Vfs::new();
    #[rustfmt::skip]
    let files = [("/a", "#!wasm bin/toolbox.wasm\n"), ("/b.wasm", "\0asm"), ("/c", "#!wasm  /tmp/c 12ab\n"),
        ("/d", "#!wasm x/../y"), ("/e", "#!wasm https://x"), ("/f", "#!wasm\tf"), ("/g", "#!wasm \u{e9}")];
    for (path, data) in files {
        fs.write(path, data.as_bytes()).unwrap();
    }
    let vfs = |p: &str| Ok(Program::Vfs(p.into()));
    #[rustfmt::skip]
    let want = [Ok(Program::Url("bin/toolbox.wasm".into())), vfs("/b.wasm"), vfs("/tmp/c"),
        Err(false), Err(false), Err(false), Err(false), Err(true), Err(true)];
    for (p, want) in
        ["/a", "/b.wasm", "/c", "/d", "/e", "/f", "/g", "/h", "/"].into_iter().zip(want)
    {
        assert_eq!(program(&fs, p), want, "{p}");
    }
}

#[test]
fn a_kernel_in_a_range_spawns_only_in_it() {
    // A kernel of a desktop in a window: its pids past 100 and before 103, its asks relayed.
    let mut s = Sh::new();
    let k = &mut s.k;
    k.set_pids(100, 103);
    let spawn = |k: &mut Kernel| {
        let (argv, program) = (vec!["a".into()], Program::Url("bin/toolbox.wasm".into()));
        let (cwd, stdout, roots) = ("/".into(), Stdout::Console, vec!["/".into()]);
        k.spawn(Spawn { argv, program, cwd, tty: None, stdout, roots })
    };
    assert_eq!(spawn(k), Ok(101));
    k.relay(Effect::Kill { pid: 7 });
    let spawned = Effect::Spawn { pid: 101, sab: true };
    assert_eq!(k.take_effects(), [spawned, Effect::Kill { pid: 7 }], "in turn");
    // A job of two would pass the range; of one, it fits; then nothing does.
    let two = [("/bin/a", "a"), ("/bin/a", "a")];
    assert_eq!(s.spawn(&job(&two, Stdin::Console, Stdout::Console, b"")).0, wire::EAGAIN);
    assert_eq!(s.spawn(&job(&two[..1], Stdin::Console, Stdout::Console, b"")).0, 0);
    assert_eq!(spawn(&mut s.k), Err("no pids are left"));
    assert_eq!(s.k.procs().iter().map(|p| p.0).max(), Some(102));
}

/// A file run as a program that is not one of /bin's reaches what its line handed it and no
/// more: where it starts, /tmp, the file its job reads from and the one it writes to. One of
/// /bin's in the same job goes on under the shell's roots.
#[test]
fn a_program_that_is_not_the_oss_own_reaches_only_what_its_line_handed_it() {
    let mut s = Sh::new();
    let home = [Vfs::HOME, "/p"].concat();
    let (tool, read) = ([&home, "/tool.wasm"].concat(), [Vfs::HOME, "/in"].concat());
    s.fs.mkdir_all(&home).and(s.fs.write(&tool, b"\0asm")).and(s.fs.write(&read, b"x")).unwrap();
    let word = |w: &str| vec![w.to_string()];
    let stages = vec![(&tool[..], word("tool")), ("/bin/a", word("a")), ("/tmp/w.wasm", word("w"))];
    let (stdin, stdout) =
        (Stdin::File(read.clone()), Stdout::File { path: "/apps/out".into(), append: false });
    let (errno, first) = s.spawn(&Job { cwd: &home, stdin, stdout, stages, data: b"" });
    let first = u32::from_le_bytes(first.try_into().expect("the job's first pid"));
    let starts = s.ready(&[first, first + 1, first + 2]);
    let roots: Vec<&[String]> = starts.iter().map(|start| &start.0.roots[..]).collect();
    assert_eq!((errno, roots[0]), (0, &[home.clone(), "/tmp".into(), read][..]));
    assert_eq!(roots[1], ["/"], "one of /bin's: the roots of the shell that ran it");
    assert_eq!(roots[2], [&home[..], "/tmp", "/apps/out"], "the last: the file it writes");
    // Of roots narrower than those, only what is under them: a shell under /tmp hands on /tmp.
    let (argv, program) = (vec!["sh".into()], Program::Url("bin/toolbox.wasm".into()));
    let (cwd, stdout, roots) = ("/tmp".into(), Stdout::Console, vec!["/tmp".into()]);
    let sh = s.k.spawn(Spawn { argv, program, cwd, tty: None, stdout, roots }).unwrap();
    s.k.message(&mut s.fs, sh, &[wire::READY, wire::VERSION]);
    s.k.take_effects();
    s.fs.mkdir("/tmp/d").unwrap();
    let stdout = Stdout::File { path: "/apps/out".into(), append: true };
    let one = Job {
        cwd: "/tmp/d",
        stdin: Stdin::Console,
        stdout,
        stages: vec![("/tmp/w.wasm", word("w"))],
        data: b"",
    };
    let fx = s.send(sh, Msg::Spawn { job: &one.encode() });
    let Some(Effect::Reply { errno: 0, data, .. }) = fx.last() else { panic!("{fx:?}") };
    let pid = u32::from_le_bytes(data[..].try_into().expect("a pid"));
    assert_eq!(s.ready(&[pid])[0].0.roots, ["/tmp/d", "/tmp"], "never the file outside them");
}

/// A process that starts jobs and never waits for them runs out of room for more: what ended
/// of its own jobs counts until it is waited for, so the table has an end. When the process
/// itself is reaped, what ended of its jobs goes with it.
#[test]
fn jobs_never_waited_for_fill_no_table() {
    let mut s = Sh::new();
    let one = || job(&[("/bin/a", "a")], Stdin::Console, Stdout::Console, b"");
    let mut ended = 0;
    let full = loop {
        let (errno, pid) = s.spawn(&one());
        if errno != 0 {
            break errno;
        }
        let pid = u32::from_le_bytes(pid.try_into().expect("a pid"));
        s.ready(&[pid]);
        s.send(pid, Msg::Exit { status: 0 });
        ended += 1;
        assert!(ended <= wire::MAX_PROCS, "the table grows without end");
    };
    assert_eq!(
        (full, ended, s.k.procs().len()),
        (wire::EAGAIN, wire::MAX_PROCS - 1, wire::MAX_PROCS)
    );
    s.send(s.sh, Msg::Exit { status: 0 });
    assert_eq!((s.k.reap(s.sh), s.k.procs().len()), (Some(0), 0));
}
