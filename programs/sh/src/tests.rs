use kernel::wire::{Job, Stdin, Stdout};
use vfs::VfsError;

use super::*;

/// The shell's world in a test: a VFS, and the kernel faked: each job is kept with what was
/// shown before it, and ends with `status` (a stage outside /bin is no program: ENOEXEC).
struct World {
    fs: Vfs,
    shown: String,
    jobs: Vec<Vec<u8>>,
    status: Result<i32, u16>,
}

fn why(e: VfsError) -> Why {
    match e {
        VfsError::NotFound => NOT_FOUND,
        VfsError::NotADir => NOT_A_DIR,
        VfsError::IsADir => IS_A_DIR,
        VfsError::Exists => "file exists",
        VfsError::NotEmpty => "directory not empty",
        VfsError::InvalidPath => "invalid path",
        VfsError::NoSpace => "no space left on device",
    }
}

impl Sys for World {
    fn list(&mut self, path: &str) -> Result<Vec<Entry>, Why> {
        self.fs.list(path).map_err(why)
    }
    fn read(&mut self, path: &str) -> Result<Vec<u8>, Why> {
        self.fs.read(path).map(<[u8]>::to_vec).map_err(why)
    }
    fn write(&mut self, path: &str, data: &[u8], append: bool) -> Result<(), Why> {
        if append { self.fs.append(path, data) } else { self.fs.write(path, data) }.map_err(why)
    }
    fn mkdir(&mut self, path: &str, parents: bool) -> Result<(), Why> {
        if parents { self.fs.mkdir_all(path) } else { self.fs.mkdir(path) }.map_err(why)
    }
    fn remove(&mut self, path: &str, all: bool) -> Result<(), Why> {
        self.fs.remove(path, all).map_err(why)
    }
    fn rename(&mut self, from: &str, to: &str) -> Result<(), Why> {
        self.fs.rename(from, to).map_err(why)
    }
    fn kind(&mut self, path: &str) -> Option<bool> {
        self.fs.exists(path).then(|| self.fs.is_dir(path))
    }
    fn run(&mut self, shown: &str, job: &[u8]) -> Result<i32, u16> {
        self.shown.push_str(shown);
        self.jobs.push(job.to_vec());
        let job = Job::decode(job).expect("a job the kernel reads");
        if job.stages.iter().any(|s| !s.0.starts_with("/bin/")) {
            return Err(45);
        }
        self.status
    }
}

/// Three files, an app in /apps and the program `/bin/hi`.
fn world() -> World {
    let mut fs = Vfs::new();
    let files = ["/apps/demo.app", "~/counter.app", "~/notes.txt"];
    files.into_iter().for_each(|p| fs.write(&p.replace('~', Vfs::HOME), b"").unwrap());
    fs.mkdir("/bin").and(fs.write("/bin/hi", b"#!wasm bin/toolbox.wasm")).unwrap();
    World { fs, shown: String::new(), jobs: Vec::new(), status: Ok(0) }
}

/// A job as text: `[job cwd stdin|stage...|stdout]`.
fn show(job: &[u8]) -> String {
    let j = Job::decode(job).unwrap();
    let stdin = match j.stdin {
        Stdin::Console => "console".into(),
        Stdin::File(p) => format!("file {p}"),
        Stdin::Pipe => format!("pipe {:?}", String::from_utf8_lossy(j.data)),
    };
    let stdout = match j.stdout {
        Stdout::Console => "console".into(),
        Stdout::File { path, append } => {
            format!("{} {path}", if append { "append" } else { "file" })
        }
        Stdout::Pipe | Stdout::Null => format!("{:?}", j.stdout),
    };
    let stages: Vec<String> =
        j.stages.iter().map(|(p, argv)| format!("{p} {}", argv.join(" "))).collect();
    format!("[job {} {stdin}|{}|{stdout}]", j.cwd, stages.join("|"))
}

/// `s` without CSI sequences, its asks of the Terminal as `[verb arg]` lines.
fn plain(s: &str) -> String {
    let (mut out, mut it) = (String::new(), s.chars());
    while let Some(c) = it.next() {
        match c {
            '\x1b' => match it.next() {
                Some('[') => _ = it.by_ref().find(|d| d.is_ascii_alphabetic()),
                Some(']') => {
                    let ask: String = it.by_ref().take_while(|&d| d != '\x07').collect();
                    let mut parts = ask.splitn(3, ';').skip(1);
                    out += &format!("[{} {}]\n", parts.next().unwrap(), parts.next().unwrap());
                }
                _ => {}
            },
            c => out.push(c),
        }
    }
    out
}

/// Runs each `$ ` line of `script` in a shell over [`world`]; the transcript (output without
/// escapes, asks and jobs in brackets, home as `~`) must be `script`.
fn transcript(script: &str) -> (Shell, World) {
    let (mut sh, mut w, mut got) = (Shell::default(), world(), String::new());
    for cmd in script.lines().filter_map(|l| l.strip_prefix("$ ")) {
        let jobs = w.jobs.len();
        sh.run(cmd, &mut w);
        got += &format!("$ {cmd}\n{}", plain(&(std::mem::take(&mut w.shown) + &sh.out)));
        sh.out.clear();
        w.jobs[jobs..].iter().for_each(|j| got += &(show(j) + "\n"));
    }
    assert_eq!(got.replace(Vfs::HOME, "~"), script);
    (sh, w)
}

#[test]
fn commands_jobs_redirects_and_errors() {
    let (sh, w) = transcript(
        r#"$ pwd
~
$ mkdir -p a/b c
$ echo hello   world > a/b/f.txt
$ echo more>>a/b/f.txt
$ cd a/b
$ touch .hidden g f.txt
$ ls -a
.hidden  f.txt  g
$ cat f.txt
hello world
more
$ mv g ~/c
$ ls ..
b
$ cd
$ ls
a  c  counter.app  notes.txt
$ rm a
rm: a: is a directory
$ rm -r a
$ rm nope c/g/x
rm: nope: no such file or directory
rm: c/g/x: not a directory
$ cd c/g
cd: c/g: not a directory
$ mv x
usage: mv <from>... <to>
$ rm -rz x
rm: unknown option -z
$ frobnicate --now
frobnicate: command not found
$ hi a b > x
[job ~ console|/bin/hi hi a b|file ~/x]
$ hi < notes.txt | hi -n >> x
[job ~ file ~/notes.txt|/bin/hi hi|/bin/hi hi -n|append ~/x]
$ echo abc | hi|hi
[job ~ pipe "abc\n"|/bin/hi hi|/bin/hi hi|console]
$ hi < c
sh: c: is a directory
$ hi < nope
sh: nope: no such file or directory
$ hi > /nope/x
sh: /nope/x: no such file or directory
$ ls | echo
sh: echo: a command reads no pipe
$ cat < notes.txt
sh: cat: a command reads no file
$ ./notes.txt
sh: ./notes.txt: cannot execute
[job ~ console|~/notes.txt ./notes.txt|console]
$ ls /apps > listing
$ cat listing
demo.app
$ echo "a  b" 'c "d"' e\ f "x > y" 'it''s' "q\"\\" '' '\n' "a|b"
a  b c "d" e f x > y its q"\  \n a|b
$ echo "open
sh: unterminated quote
$ echo a >
sh: expected a file name after >
$ echo a <
sh: expected a file name after <
$ a | | b
sh: a | needs a program on each side
$ a |
sh: a | needs a program on each side
$ echo a > x > y
sh: only one > per command
$ open terminal
[open terminal]
$ open pool
[open links]
$ open /apps/demo.app
[open /apps/demo.app]
$ open launcher
open: launcher: no such app (see 'apps')
$ run counter.app
[open ~/counter.app]
$ run notes.txt
run: notes.txt: not an .app file
$ edit notes.txt
[open editor:~/notes.txt]
$ edit counter.app
[open studio:~/counter.app]
$ apps
studio  assistant  terminal  files  editor  activity  pool  circles  loom  fractal  settings  feedback  about  welcome  monitor  computer  wyrm  wandfall  battlestation  clock  grandfather  shop
/apps/demo.app
~/counter.app
$ uname -a
compusophyOS compusophy 0.2 wasm32
$ theme
Dusk
Dawn
Mono Dark
Mono Light
$ theme MONO light
[theme Mono Light]
$ theme "mono dark"
[theme Mono Dark]
$ theme mono
theme: mono: no such theme (see 'theme')
$ theme a b c
usage: theme [name]
$ whoami
guest
$ exit
"#,
    );
    assert!(sh.quit);
    // A redirect's file is made before the program runs (`>>` keeps what it held), and a
    // shown file never asks the Terminal for anything; a file it writes keeps the escape.
    assert_eq!(w.fs.read(&[Vfs::HOME, "/x"].concat()), Ok(&b""[..]));
    let (mut sh, mut w) = (Shell::default(), world());
    w.fs.write("/tmp/ask", b"\x1b]1729;open;studio\x07").unwrap();
    sh.run("cat /tmp/ask", &mut w);
    sh.run("cat /tmp/ask > /tmp/copy", &mut w);
    assert_eq!(sh.out, "^[]1729;open;studio\x07");
    assert_eq!(w.fs.read("/tmp/copy"), Ok(&b"\x1b]1729;open;studio\x07"[..]));
}

#[test]
fn a_job_whose_input_is_not_there_leaves_its_output_file_as_it_was() {
    let (mut sh, mut w) = (Shell::default(), world());
    let out = [Vfs::HOME, "/out"].concat();
    w.fs.write(&out, b"keep").unwrap();
    // A name mistyped, or a directory, wherever on the line the `<` is.
    for line in ["hi < nope > out", "hi < /bin > out", "hi < nope >> out", "hi > out < nope"] {
        sh.run(line, &mut w);
        assert_eq!((w.fs.read(&out), sh.status), (Ok(&b"keep"[..]), 1), "{line}");
    }
    assert!(w.jobs.is_empty(), "nothing ran");
    // The input is the redirect said to fail, and a file that cannot be made is not tried.
    sh.out.clear();
    sh.run("hi < nope > /nope/x", &mut w);
    assert_eq!(sh.out, "sh: nope: no such file or directory\n");
    // With its input there the file is made, emptied, before the program runs.
    sh.run("hi < notes.txt > out", &mut w);
    assert_eq!((w.fs.read(&out), w.jobs.len()), (Ok(&b""[..]), 1));
}

#[test]
fn open_knows_the_apps_their_programs_say_to_open() {
    // Run in a terminal, `clock` (as `grandfather` and `shop`) and `fractal` say how to open
    // their window: `open clock (or grandfather, shop)`, `open fractal`; the desktop opens each
    // by that name, as it does the rest.
    for app in ["clock", "grandfather", "shop", "fractal", "circles", "loom", "terminal"] {
        let (mut sh, mut w) = (Shell::default(), world());
        sh.run(&["open ", app].concat(), &mut w);
        assert_eq!((&sh.out[..], sh.status), (&["\x1b]1729;open;", app, "\x07"].concat()[..], 0));
        sh.out.clear();
        sh.run("apps", &mut w);
        assert!(sh.out.split_whitespace().any(|a| a == app), "apps lists {app}");
    }
}

#[test]
fn commands_take_their_common_flags_and_every_operand() {
    transcript(
        r#"$ mkdir d
$ echo hello > d/a.txt
$ echo -n 12345678901 > big
$ touch d/.dot m1 m2
$ ls -l
-  11  big
-   0  counter.app
d   0  d
-   0  m1
-   0  m2
-   0  notes.txt
$ ls -lA d
-  0  .dot
-  6  a.txt
$ ls -l notes.txt d/a.txt
-  6  d/a.txt
-  0  notes.txt
$ ls d big nope
ls: nope: no such file or directory
big

d:
a.txt
$ ls -1 /apps ~
/apps:
demo.app

~:
big
counter.app
d
m1
m2
notes.txt
$ ls -a | hi
[job ~ pipe "big\ncounter.app\nd\nm1\nm2\nnotes.txt\n"|/bin/hi hi|console]
$ ls -lt
ls: unknown option -t
$ mv m1 m2 d
$ mv -f d/m1 m3
$ ls d m3
m3

d:
a.txt  m2
$ mv big m3 nope
mv: nope: not a directory
$ mv big
usage: mv <from>... <to>
$ uname
compusophyOS
$ uname -rm
0.2 wasm32
$ uname -n x
usage: uname [-asnrm]
$ touch -- -x
$ ls -- -x
-x
$ rm -- -x
$ cd -- /apps
$ pwd
/apps
$ cd
$ echo -- a
-- a
$ rm
usage: rm [-rf] <path>...
$ rm -f
$ ls --all
ls: unknown option --all
$ echo a # b
a
$ # nothing
$ echo a#b '#c' \#d
a#b #c #d
$ hi ~/x '~' ~y # z
[job ~ console|/bin/hi hi ~/x ~ ~y|console]
"#,
    );
    // `~` is the home before a program sees it (the transcript shows the home as `~`); quoted,
    // or before anything but `/`, it is a `~`.
    let (mut sh, mut w) = (Shell::default(), world());
    sh.run("echo ~ ~/x a~ '~' \"~/y\" ~guest \\~", &mut w);
    assert_eq!(sh.out, [Vfs::HOME, " ", Vfs::HOME, "/x a~ ~ ~/y ~guest ~\n"].concat());
    // cat -n numbers lines across files, a file ending mid-line going on with the next.
    w.fs.write("/tmp/a", b"one\ntwo").and(w.fs.write("/tmp/b", b"three\n\nfour\n")).unwrap();
    sh.out.clear();
    sh.run("cat -n /tmp/a /tmp/b", &mut w);
    let numbered = "     1\tone\n     2\ttwothree\n     3\t\n     4\tfour\n";
    assert_eq!(sh.out, numbered);
    // An error between the files changes no number, on screen or to a file.
    let error = "cat: nope: no such file or directory\n";
    sh.out.clear();
    sh.run("cat -n /tmp/a nope /tmp/b", &mut w);
    assert_eq!(
        sh.out,
        ["     1\tone\n     2\ttwo", error, "three\n     3\t\n     4\tfour\n"].concat()
    );
    sh.out.clear();
    sh.run("cat -n /tmp/a nope /tmp/b > /tmp/n", &mut w);
    assert_eq!((sh.out.as_str(), w.fs.read("/tmp/n")), (error, Ok(numbered.as_bytes())));
    // ls -lh: from 1024 bytes in K, M, G, T, P, E, rounded up, in the first unit that then
    // takes fewer than 1024, a tenth below 10.
    #[rustfmt::skip]
    let sizes = [0, 1023, 1024, 1025, 2336, 10_239, 10_240, 1_047_552, 1_048_575, 1 << 20,
        15 << 30, 1 << 50, u64::MAX];
    #[rustfmt::skip]
    let human = ["0", "1023", "1.0K", "1.1K", "2.3K", "10K", "10K", "1023K", "1.0M", "1.0M",
        "15G", "1.0P", "16E"];
    assert_eq!(sizes.map(|n| size(n, true)), human);
    assert_eq!(size(2336, false), "2336");
}

#[test]
fn a_line_ends_with_a_status_and_sh_runs_scripts() {
    let (mut sh, mut w) = (Shell::default(), world());
    #[rustfmt::skip]
    let lines = [
        ("ls nope", 1), ("ls", 0), ("rm -z x", 2), ("mv x", 2), ("echo a |", 2), ("ls | ls", 2),
        ("rm", 2), ("rm -f", 0), ("frob", 127), ("./notes.txt", 126), ("", 126),
        ("# a comment", 126), ("hi", 0), ("hi > /nope/x", 1), ("echo a > /nope/x", 1),
        ("exit x", 1),
    ];
    for (line, status) in lines {
        sh.run(line, &mut w);
        assert_eq!((line, sh.status, sh.quit), (line, status, false));
    }
    w.status = Ok(3);
    sh.run("echo a | hi", &mut w);
    assert_eq!(sh.status, 3);
    // A plain exit keeps the status, which the console does not end with; `exit n`'s it does.
    sh.run("exit", &mut w);
    assert_eq!((sh.status, sh.quit, sh.exited), (3, true, None));
    let mut sh = Shell::default();
    sh.run("exit 300", &mut w);
    sh.run("exit 4", &mut w);
    assert_eq!((sh.status, sh.quit, sh.exited), (4, true, Some(4)));
    // `sh -c line`, `sh file` (from the working directory), or nothing: the console, or the
    // script on its input; else what to say and the status to end with.
    let script = "#!/bin/sh\n# makes out, then ends\necho one > out\nexit 5\necho two > out\n";
    w.fs.write(&[Vfs::HOME, "/s.sh"].concat(), script.as_bytes()).unwrap();
    let mut sh = Shell::default();
    let args =
        |s: &str| s.split(' ').filter(|a| !a.is_empty()).map(String::from).collect::<Vec<_>>();
    let mut run = |a: &str| sh.script(&args(a), &mut w);
    assert_eq!(run(""), Ok(None));
    assert_eq!(run("-c ls"), Ok(Some("ls".into())));
    assert_eq!(run("s.sh a"), Ok(Some(script.into())));
    assert_eq!(run("-c"), Err(("sh: -c: a command line must follow\n".into(), 2)));
    assert_eq!(run("-x s.sh"), Err(("sh: unknown option -x\n".into(), 2)));
    assert_eq!(run("nope"), Err(("sh: nope: no such file or directory\n".into(), 127)));
    // As `main` runs one: a line at a time, to its end or an exit.
    for line in script.lines() {
        sh.run(line, &mut w);
        if sh.quit {
            break;
        }
    }
    assert_eq!((sh.status, sh.out.as_str()), (5, ""));
    assert_eq!(w.fs.read(&[Vfs::HOME, "/out"].concat()), Ok(&b"one\n"[..]));
}

#[test]
fn the_line_editor_takes_a_terminals_keys() {
    let (mut sh, mut w) = (Shell::default(), world());
    let typed = |sh: &mut Shell, w: &mut World, keys: &str| {
        sh.feed(keys.as_bytes(), false, w);
        plain(&std::mem::take(&mut sh.out))
    };
    // Arrows, Home, Delete and Backspace edit the line; Enter runs it, then a prompt.
    let out = typed(&mut sh, &mut w, "Xecho acd\x1b[D\x1b[Db\x01\x1b[3~\x05!\x7f\r");
    assert!(out.ends_with("$ echo abcd\r\nabcd\nguest@compusophy:~$ \r"), "{out:?}");
    // History: Up and Down (SS3 forms too); a paste of lines runs each.
    typed(&mut sh, &mut w, "pwd\recho 2\r");
    assert_eq!(
        (sh.history.len(), typed(&mut sh, &mut w, "\x1bOA\x1b[A").contains("pwd")),
        (3, true)
    );
    assert!(typed(&mut sh, &mut w, "\x1b[B\x1bOB").ends_with("$ \r") && sh.line.is_empty());
    // Ctrl+C drops the line, Ctrl+U what is before the caret, Ctrl+L clears the screen.
    assert!(typed(&mut sh, &mut w, "abc\x03").contains("abc\r^C\n") && sh.line.is_empty());
    assert_eq!(typed(&mut sh, &mut w, "abc\x15d\r").lines().nth(1), Some("d: command not found"));
    assert!(sh.out.is_empty() && typed(&mut sh, &mut w, "\x0c").starts_with("guest@"));
    // A job's status marks the prompt, which starts a row wherever the job left the cursor:
    // a row of spaces wraps past what it wrote, then goes.
    w.status = Ok(3);
    sh.feed(b"hi\r", false, &mut w);
    let after = [&" ".repeat(80), "\r\x1b[K\x1b[31m3 \x1b[1;32mguest"].concat();
    assert!(sh.out.starts_with(&after), "{:?}", sh.out);
    w.status = Err(6);
    assert!(typed(&mut sh, &mut w, "hi\r").contains("sh: hi: too many programs are running\n"));
    // An ask shows nothing: no line follows it.
    sh.feed(b"theme dawn\r", false, &mut w);
    assert!(std::mem::take(&mut sh.out).contains("Dawn\x07\x1b[31m"));
    // Ctrl+D on an empty line ends the shell; on a line, nothing.
    typed(&mut sh, &mut w, "a\x04\x7f");
    assert!(!sh.quit && sh.line.is_empty());
    typed(&mut sh, &mut w, "\x04");
    assert!(sh.quit);
}

/// Feeds the Terminal's screen `out` as `main` writes it on its raw console: a CR before each LF.
fn feed(t: &mut term::Term, out: &str) {
    t.feed(out.replace('\n', "\r\n").as_bytes());
}

/// The rows of `t` that hold text, as text.
fn rows(t: &term::Term) -> Vec<String> {
    let text = |r| t.row(r).iter().filter(|c| c.width > 0).map(|c| c.ch).collect::<String>();
    (0..t.rows()).map(text).map(|s| s.trim_end().to_string()).filter(|s| !s.is_empty()).collect()
}

/// What the Terminal is asked by `out`, shown on its screen.
fn asked(out: &str) -> Vec<(String, String)> {
    let mut t = term::Term::new(80, 24);
    feed(&mut t, out);
    t.take_asks()
}

#[test]
fn what_a_command_shows_asks_the_terminal_for_nothing_however_the_escape_is_spelled() {
    let (mut sh, mut w) = (Shell::default(), world());
    let mut shown = |w: &mut World, line: &str| {
        sh.out.clear();
        sh.run(line, w);
        sh.out.clone()
    };
    // An ask as the Terminal's parser reads one: as the shell writes it; with a control inside
    // its number, which the parser drops; with a DEL or a line break after its ESC, which the
    // parser passes over; after an ESC that starts nothing; ended by ST.
    let asks: [&[u8]; 6] = [
        b"\x1b]1729;open;studio\x07",
        b"\x1b]1\x01729;open;studio\x07",
        b"\x1b\x7f]1729;open;/apps/demo.app\x07",
        b"\x1b\n]1729;open;studio\x07",
        b"text\x1b]17\n29;theme;Dawn\x07more",
        b"\x1b\x1b]1729;open;studio\x1b\\",
    ];
    for ask in asks {
        assert_eq!(asked(&String::from_utf8_lossy(ask)).len(), 1, "an ask: {ask:?}");
        w.fs.write("/tmp/x", ask).unwrap();
        for line in ["cat /tmp/x", "cat -n /tmp/x", "cat /tmp/x /tmp/x"] {
            let out = shown(&mut w, line);
            assert_eq!(asked(&out), [], "{line} of {ask:?} showed {out:?}");
        }
        // To a file the bytes go as they are.
        shown(&mut w, "cat /tmp/x > /tmp/copy");
        assert_eq!(w.fs.read("/tmp/copy"), Ok(ask));
    }
    // An ask in two files, cut inside its number and after its ESC.
    for (a, b) in [("\x1b]17", "29;open;studio\x07"), ("\x1b", "]1729;open;studio\x07")] {
        w.fs.write("/tmp/a", a.as_bytes()).and(w.fs.write("/tmp/b", b.as_bytes())).unwrap();
        assert_eq!(asked(&[a, b].concat()).len(), 1);
        assert_eq!(asked(&shown(&mut w, "cat /tmp/a /tmp/b")), []);
    }
    // No other string starts either (a DCS, an APC), nor a reset; colors stay, as they are.
    let text = "\x1bP1$r\x1b\\ \x1b_x\x1b\\ \x1bc \x1b[1;31mred\x1b[m \x1b";
    w.fs.write("/tmp/x", text.as_bytes()).unwrap();
    let out = shown(&mut w, "cat /tmp/x");
    assert_eq!(out, "^[P1$r^[\\ ^[_x^[\\ ^[c \x1b[1;31mred\x1b[m ^[");
    // Nor does a name a command prints (a file's may hold any character but `/` and NUL).
    w.fs.mkdir("/tmp/d").and(w.fs.write("/tmp/d/\x1b]1729;open;studio\x07", b"")).unwrap();
    for line in ["echo /tmp/d/*", "ls /tmp/d", "ls -l /tmp/d", "ls /tmp/d/*"] {
        let out = shown(&mut w, line);
        assert!(out.contains("]1729;open;studio") && asked(&out).is_empty(), "{line}: {out:?}");
    }
    // What the shell itself asks still goes.
    assert_eq!(asked(&shown(&mut w, "open studio")), [("open".into(), "studio".into())]);
}

#[test]
fn a_names_controls_show_as_question_marks_in_listings_errors_and_the_prompt() {
    // A name may hold any character but `/` and NUL: here one that asks the Terminal, as a
    // file, a directory, an app and an option; and one that goes back over its own line.
    const ASK: &str = "\x1b]1729;open;studio\x07";
    const SHOWN: &str = "?]1729;open;studio?";
    let (mut sh, mut w) = (Shell::default(), world());
    for dir in ["/tmp/c", "/tmp/d", "/tmp/e", "/tmp/g", &["/tmp/e/", ASK].concat()] {
        w.fs.mkdir(dir).unwrap();
    }
    let app = [Vfs::HOME, "/", ASK, ".app"].concat();
    let files =
        ["/tmp/c/a\rb\x08\tc\x7f\u{9b}d", &["/tmp/d/", ASK].concat(), &["/tmp/g/--", ASK].concat()];
    for file in files.into_iter().chain([&app[..], &["/tmp/e/", ASK, "/f"].concat()]) {
        w.fs.write(file, b"").unwrap();
    }
    let lines = [
        ("ls /tmp/c", "a?b??c??d\n".to_string()),
        ("ls /tmp/d", [SHOWN, "\n"].concat()),
        ("ls -l /tmp/d", ["-  0  ", SHOWN, "\n"].concat()),
        ("ls /tmp/d/*", ["/tmp/d/", SHOWN, "\n"].concat()),
        ("ls /tmp/e", ["\x1b[1;34m", SHOWN, "\x1b[m\n"].concat()),
        ("ls /tmp/e/* /tmp/d", ["/tmp/d:\n", SHOWN, "\n\n/tmp/e/", SHOWN, ":\nf\n"].concat()),
        ("cat /tmp/e/*", ["cat: /tmp/e/", SHOWN, ": is a directory\n"].concat()),
        ("rm /tmp/e/*", ["rm: /tmp/e/", SHOWN, ": is a directory\n"].concat()),
        ("mv a b /tmp/d/*", ["mv: /tmp/d/", SHOWN, ": not a directory\n"].concat()),
        ("open /tmp/d/*", ["open: /tmp/d/", SHOWN, ": no such app (see 'apps')\n"].concat()),
        ("theme /tmp/d/*", ["theme: /tmp/d/", SHOWN, ": no such theme (see 'theme')\n"].concat()),
        ("exit /tmp/d/*", ["exit: /tmp/d/", SHOWN, ": not a status (0 to 255)\n"].concat()),
        ("/tmp/d/*", ["sh: /tmp/d/", SHOWN, ": cannot execute\n"].concat()),
        ("/tmp/e/*", ["/tmp/e/", SHOWN, ": command not found\n"].concat()),
        ("cd /tmp/g; ls *", ["ls: unknown option --", SHOWN, "\n"].concat()),
        ("cd /tmp/e/*; pwd", ["/tmp/e/", SHOWN, "\n"].concat()),
    ];
    for (line, want) in lines {
        sh.out.clear();
        sh.run(line, &mut w);
        assert_eq!((line, &sh.out[..], asked(&sh.out)), (line, &want[..], vec![]));
    }
    // The prompt, drawn at every key, says the directory the same way, and counts its columns
    // so: the caret after the 17 of `guest@compusophy:`, the directory's 26 and the 2 of `$ `.
    sh.out.clear();
    sh.feed(b"x\x7f", false, &mut w);
    assert!(sh.out.contains(&["\x1b[1;34m/tmp/e/", SHOWN, "\x1b[m$ "].concat()), "{:?}", sh.out);
    assert!(sh.out.ends_with("\r\x1b[45C") && asked(&sh.out).is_empty(), "{:?}", sh.out);
    // The apps' list, and a script that is none.
    sh.out.clear();
    sh.run("apps", &mut w);
    let listed = [Vfs::HOME, "/", SHOWN, ".app\n"].concat();
    assert!(sh.out.contains(&listed) && asked(&sh.out).is_empty(), "{:?}", sh.out);
    let said = sh.script(&[["/tmp/d/", ASK, "x"].concat()], &mut w);
    let want = ["sh: /tmp/d/", SHOWN, "x: no such file or directory\n"].concat();
    assert_eq!(said, Err((want, 127)));
    let said = sh.script(&[["-", ASK].concat()], &mut w);
    assert_eq!(said, Err((["sh: unknown option -", SHOWN, "\n"].concat(), 2)));
    // To a file or a pipe a name goes as it is: what reads it gets the file's name.
    sh.run("pwd > /tmp/p; ls /tmp/d > /tmp/l; ls /tmp/d | hi", &mut w);
    assert_eq!(w.fs.read("/tmp/p"), Ok(["/tmp/e/", ASK, "\n"].concat().as_bytes()));
    assert_eq!(w.fs.read("/tmp/l"), Ok([ASK, "\n"].concat().as_bytes()));
    let piped = Job::decode(w.jobs.last().unwrap()).map(|j| j.data.to_vec());
    assert_eq!(piped, Some([ASK, "\n"].concat().into_bytes()));
}

#[test]
fn the_line_editor_counts_columns_as_the_terminal_does() {
    const PROMPT: &str = "guest@compusophy:~$ ";
    let chars = ['\u{2705}', '\u{1f680}', '\u{1f3fd}', '\u{20e3}', 'a', '\u{4e16}'];
    assert_eq!(chars.map(char_width), [2, 2, 0, 0, 1, 2]);
    // The caret after a rocket: the prompt's 20 columns and its 2.
    let mut sh = Shell::default();
    (sh.line, sh.pos) = (vec!['\u{1f680}'], 1);
    sh.render();
    assert!(sh.out.ends_with("\r\x1b[22C"), "{:?}", sh.out);
    // On the Terminal's screen: typed, then Left three times, the cursor is where the screen
    // itself ends when it prints the prompt and the line up to the caret. Emoji that are wide
    // by default, a skin tone, a keycap, signs outside the emoji blocks, full-width forms.
    let lines = [
        "echo \u{2705} \u{274c} done",
        "echo \u{1f680}\u{1f697} \u{1fa77} go",
        "echo \u{1f44d}\u{1f3fd} ok",
        "echo 1\u{fe0f}\u{20e3} \u{231a} \u{26a1} \u{2b50}",
        "echo \u{4e16}\u{754c} \u{ff46}\u{ff55}\u{ff4c}\u{ff4c}",
    ];
    let printed = |text: &str| {
        let mut t = term::Term::new(80, 24);
        t.feed([PROMPT, text].concat().as_bytes());
        t
    };
    for line in lines {
        let (mut sh, mut w, mut t) = (Shell::default(), world(), term::Term::new(80, 24));
        sh.render();
        sh.feed([line, "\x1b[D\x1b[D\x1b[D"].concat().as_bytes(), false, &mut w);
        feed(&mut t, &sh.out);
        let upto: String = line.chars().take(line.chars().count() - 3).collect();
        assert_eq!(t.cursor(), printed(&upto).cursor(), "{line}");
        assert_eq!(rows(&t), rows(&printed(line)));
    }
    // 31 rockets: 30 fill the first row (20 + 60 columns) and one starts the next. Each key
    // after that draws both rows again, and leaves no copy of the first behind.
    let (mut sh, mut w, mut t) = (Shell::default(), world(), term::Term::new(80, 24));
    sh.render();
    for key in std::iter::repeat_n("\u{1f680}", 31).chain(["x", "\x1b[D", "y"]) {
        feed(&mut t, &std::mem::take(&mut sh.out));
        sh.feed(key.as_bytes(), false, &mut w);
    }
    feed(&mut t, &sh.out);
    assert_eq!(rows(&t), [[PROMPT, &"\u{1f680}".repeat(30)].concat(), "\u{1f680}yx".into()]);
    assert_eq!(t.cursor(), (1, 3));
    // A wide character that would cross the edge starts the next row, as on the screen.
    let (mut sh, mut w, mut t) = (Shell::default(), world(), term::Term::new(80, 24));
    sh.feed([&"a".repeat(59), "\u{1f680}b"].concat().as_bytes(), false, &mut w);
    feed(&mut t, &sh.out);
    assert_eq!(rows(&t), [[PROMPT, &"a".repeat(59)].concat(), "\u{1f680}b".into()]);
    assert_eq!(t.cursor(), (1, 3));
}

#[test]
fn a_key_the_end_of_a_read_cuts_waits_for_its_rest() {
    /// As `main` reads its console: 4096 bytes at a time, and more may wait behind a read that
    /// filled its buffer.
    fn read(sh: &mut Shell, w: &mut World, bytes: &[u8]) {
        bytes.chunks(4096).for_each(|part| sh.feed(part, part.len() == 4096, w));
    }
    let (mut sh, mut w) = (Shell::default(), world());
    let last = |sh: &Shell| sh.history.last().cloned().unwrap_or_default();
    // A paste longer than a read, with a character across the two.
    let paste = ["echo ", &"a".repeat(4090), "\u{e9}b\r"].concat();
    assert_eq!(&paste.as_bytes()[4095..4097], "\u{e9}".as_bytes(), "the read ends inside it");
    read(&mut sh, &mut w, paste.as_bytes());
    assert_eq!(last(&sh), paste.trim_end());
    // A character of two, three or four bytes, cut at each place, whatever the read's size.
    for c in ["\u{e9}", "\u{4e16}", "\u{1f680}"] {
        for at in 1..c.len() {
            let line = ["echo ", c, " ", &at.to_string()].concat();
            let (a, b) = line.as_bytes().split_at(5 + at);
            [a, b, b"\r"].into_iter().for_each(|part| sh.feed(part, false, &mut w));
            assert_eq!(last(&sh), line);
        }
    }
    // A key pressed while a long paste still waits: its escape sequence across two reads, after
    // the ESC or the `[`, is the arrow, and types no letter.
    for fill in [4089, 4088] {
        let keys = ["echo ", &"a".repeat(fill), "c\x1b[Db\r"].concat();
        read(&mut sh, &mut w, keys.as_bytes());
        assert_eq!(last(&sh), ["echo ", &"a".repeat(fill), "bc"].concat());
    }
    // The Escape key is an ESC alone, ending a read that left nothing behind: no key, and it
    // takes none of what is typed next.
    sh.feed(b"echo \x1b", false, &mut w);
    sh.feed(b"[D\r", false, &mut w);
    assert_eq!(last(&sh), "echo [D");
    // Nor does a first byte whose rest never comes, or a sequence too long to be a key's.
    sh.feed(b"\xe4", false, &mut w);
    sh.feed(b"echo x\r", false, &mut w);
    assert_eq!(last(&sh), "echo x");
    sh.feed(["\x1b[", &"1".repeat(KEY_MAX)].concat().as_bytes(), true, &mut w);
    assert!(sh.tail.is_empty());
    sh.feed(b"echo y\r", false, &mut w);
    assert_eq!(last(&sh), "echo y");
}

#[test]
fn keys_decode_from_the_bytes_a_terminal_sends() {
    #[rustfmt::skip]
    let cases: [(&[u8], (Key, usize)); 21] = [
        (b"\x1bOA", (Key::Up, 3)), (b"\x1b[1;5C", (Key::Right, 6)), (b"\x1b[7~", (Key::Home, 4)),
        (b"\x1b[4~x", (Key::End, 4)), (b"\x1b[3~", (Key::Delete, 4)), (b"\x1b[5~", (Key::None, 4)),
        ("é!".as_bytes(), (Key::Char('é'), 2)), ("🚀".as_bytes(), (Key::Char('🚀'), 4)),
        (b"\x1bx", (Key::None, 2)), (b"\r\n", (Key::Enter, 2)), (b"\t", (Key::None, 1)),
        // Cut short by the end of the bytes: all of them, to wait for the rest.
        (b"\x1b", (Key::Cut, 1)), (b"\x1b[", (Key::Cut, 2)), (b"\x1bO", (Key::Cut, 2)),
        (b"\x1b[1;", (Key::Cut, 4)), (b"\xc3", (Key::Cut, 1)), (b"\xf0\x9f\x9a", (Key::Cut, 3)),
        // No character: the byte alone, so the key after it is read.
        (b"\xc3A", (Key::None, 1)), (b"\xf0A", (Key::None, 1)), (b"\x80", (Key::None, 1)),
        (b"\xc0", (Key::None, 1)),
    ];
    for (bytes, want) in cases {
        assert_eq!(key(bytes), want, "{bytes:?}");
    }
}

#[test]
fn help_lists_one_command_a_line_at_any_width() {
    for cols in [100, 80, 40, 30] {
        let (mut sh, mut w) = (Shell { cols, ..Shell::default() }, world());
        sh.run("help", &mut w);
        let out = plain(&sh.out);
        out.lines().for_each(|l| assert!(width(l) <= cols.into(), "{cols} cols: {l:?}\n{out}"));
        // Each synopsis starts a line; its description follows, whole.
        for &(.., synopsis, what, _) in COMMANDS.iter().filter(|c| !c.5.is_empty()) {
            let at = out.find(&format!("\n  {synopsis}")).expect(synopsis);
            let flat: String = out[at..].split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(flat.starts_with(&format!("{synopsis} {what}")), "{cols}: {synopsis}");
        }
    }
    let mut out = String::new();
    wrap("one two three four five six seven eight\nnine ten", 24, &mut out);
    assert_eq!(out, "one two three four five\nsix seven eight\nnine ten");
    let mut sh = Shell { cols: 30, ..Shell::default() };
    sh.greet();
    assert!(plain(&sh.out).starts_with("compusophyOS terminal \u{2014} type\n'help'.\n"));
}

#[test]
fn commands_join_with_semicolons_and_patterns_match_names() {
    let (mut sh, mut w) = transcript(
        r#"$ echo hi > /tmp/a; cat /tmp/a;echo b
hi
b
$ cat nope && echo no; echo yes
cat: nope: no such file or directory
yes
$ cat nope || echo b && echo c || echo no
cat: nope: no such file or directory
b
c
$ echo a && hi x && echo c
a
c
[job ~ console|/bin/hi hi x|console]
$ echo "a;b" 'c && d' e\;f g\&\&h a & b; # c; echo d
a;b c && d e;f g&&h a & b
$ ; echo a
sh: each ; && or || needs a command before it
$ echo a ;; echo b
sh: each ; && or || needs a command before it
$ echo a ||
sh: each && or || needs a command after it
$ a | || b
sh: a | needs a program on each side
$ mkdir g; touch g/b.app g/a.app g/.c.app g/n.txt
$ ls g/*.app
g/a.app  g/b.app
$ echo g/* g/.* g/?.app *.txt '*.txt' \*.txt /apps/* nope/* */*.txt
g/a.app g/b.app g/n.txt g/.c.app g/a.app g/b.app notes.txt *.txt *.txt /apps/demo.app nope/* */*.txt
$ cd g; rm *.app; ls -A
.c.app  n.txt
$ hi ?.txt > *.out
[job ~/g console|/bin/hi hi n.txt|file ~/g/*.out]
"#,
    );
    // A failed command keeps its status past what `&&` skips; `exit` ends the line too.
    sh.run("cat nope && echo no && echo no", &mut w);
    assert_eq!(sh.status, 1);
    sh.out.clear();
    sh.run("exit 3; echo no", &mut w);
    assert!(sh.quit && sh.exited == Some(3) && sh.out.is_empty());
    let names = ["a.app", "ab.app", "b.txt", "a*b", "\u{e9}t\u{e9}"];
    let pats = ["*", "a*", "*.app", "a?.app", "a\\*b", "?t?", "*b*", "a*.*p", ""];
    let hits = pats.map(|p| names.iter().filter(|n| matches(p, n)).count());
    assert_eq!(hits, [5, 3, 2, 1, 1, 1, 3, 2, 0]);
    // The program opens a path from the directory it started in, up to `/` and down.
    let paths = [(2, "/notes"), (2, "/"), (0, "/tmp/x"), (0, "/")].map(|(d, p)| from_start(d, p));
    assert_eq!(paths, ["./../../notes", "./../..", "./tmp/x", "."]);
    // A line's commands as it runs them: \r"m" is rm.
    let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let got = commands(r#"ls -a; \r"m" -r ~ && a | b >> f"#).unwrap();
    let rm = (vec![words(&["rm", "-r", Vfs::HOME])], None);
    let piped = (vec![words(&["a"]), words(&["b"])], Some(("f".into(), true)));
    assert_eq!(got, [(vec![words(&["ls", "-a"])], None), rm, piped]);
    assert_eq!(commands("echo 'a"), None);
}

#[test]
fn programs_come_from_bin_then_local_bin() {
    let mut w = world();
    w.fs.mkdir_all(&[Vfs::HOME, "/.local/bin"].concat()).unwrap();
    let files = ["/bin/a", "~/.local/bin/a", "/bin/b.wasm", "~/.local/bin/c", "~/f", "/bin/d/x"];
    for path in files {
        w.fs.mkdir_all(path.rsplit_once('/').unwrap().0).ok();
        w.fs.write(&path.replace('~', Vfs::HOME), b"").unwrap();
    }
    let sh = Shell::default();
    let found = ["a", "b", "c", "./f", "d", "g"].map(|w2| sh.program(w2, &mut w));
    let at = |p: &str| Some(p.replace('~', Vfs::HOME));
    assert_eq!(
        found,
        [at("/bin/a"), at("/bin/b.wasm"), at("~/.local/bin/c"), at("~/f"), None, None]
    );
}

#[test]
fn jobs_encode_as_the_kernel_reads_them() {
    let stages = [("/bin/a".to_string(), vec!["a".to_string(), "é".into()])];
    let bytes = job("/tmp", (1, "/tmp/in"), (2, "/tmp/out"), &stages, b"").unwrap();
    let want = Job {
        cwd: "/tmp",
        stdin: Stdin::File("/tmp/in".into()),
        stdout: Stdout::File { path: "/tmp/out".into(), append: true },
        stages: vec![("/bin/a", vec!["a".into(), "é".into()])],
        data: b"",
    };
    assert_eq!((Job::decode(&bytes), &want.encode()), (Some(want.clone()), &bytes));
    let piped = job("/", (2, ""), (0, ""), &stages, b"data").unwrap();
    assert_eq!(Job::decode(&piped).map(|j| (j.stdin, j.data)), Some((Stdin::Pipe, &b"data"[..])));
    let long = [("/bin/a".to_string(), vec!["x".repeat(70_000)])];
    assert_eq!(job("/", (0, ""), (0, ""), &long, b""), None);
}

#[test]
fn variables_loops_and_tests() {
    let (sh, _) = transcript(
        r#"$ for i in 1 2 3; do echo $i; done
1
2
3
$ echo $HOME $PWD $USER $nope.
~ ~ guest .
$ x=hello; echo $x "$x there" '$x' \$x ${x}s "\$x" $
hello hello there $x $x hellos $x $
$ y="a  b"; for w in $y; do echo [$w]; done; for w in "$y" ""; do echo [$w]; done
[a]
[b]
[a b]
[]
$ touch one.txt two.txt; d=.
$ for f in $d/*.txt "$nope"*.app; do echo file $f; done
file ./notes.txt
file ./one.txt
file ./two.txt
file counter.app
$ if test -f one.txt; then echo yes; else echo no; fi
yes
$ if [ -d one.txt ]; then echo dir; elif [ -f nope ]; then echo nope; else echo neither; fi
neither
$ if false; then echo no; fi; echo $?
0
$ n=; while [ "$n" != 111 ]; do n=${n}1; echo $n; done
1
11
111
$ until [ -f made ]; do touch made; echo made it; done
made it
$ for i in 1 2 3 4; do if [ $i = 2 ]; then continue; fi; if [ $i = 4 ]; then break; fi; echo $i; done
1
3
$ false; echo $?; true; echo $?; nope; echo $?
1
0
nope: command not found
127
$ test 3 -lt 10 && echo less; [ 3 -gt 10 ] || echo not more; [ ! -e nope ] && echo none
less
not more
none
$ [ 3 -gt ten ]; echo $?; [ a = a; echo $?
usage: test <words>
2
usage: [ <words> ]
2
$ for f in a b; do hi $f > out; done
[job ~ console|/bin/hi hi a|file ~/out]
[job ~ console|/bin/hi hi b|file ~/out]
$ true && for i in a; do echo $i; done && echo after
a
after
$ for i in a; do echo $i
sh: a for, while or until needs its do and done, an if its then and fi
$ done
sh: a do, done, then, elif, else or fi with nothing before it to end
$ for i; do echo; done
sh: a for reads: for name in words; do commands; done
$ while; do echo; done
sh: a while, until, if or elif needs a command to test
$ for i in a; do echo; done > out
sh: a loop or an if takes no pipe and no redirect of its own
$ echo $(ls)
sh: $( ) is not read: a $ takes a variable's name
$ echo ${x
sh: ${ needs a name and a }
$ HOME=/tmp
sh: HOME: is the shell's own
$ 'x'=1
x=1: command not found
$ "for" i in a
for: command not found
$ $nope
$ $nope | hi
sh: a | needs a program on each side
$ while true; do true; done; echo never
sh: a loop was stopped: its line ran 100000 turns
"#,
    );
    assert_eq!(sh.status, 1);
}

#[test]
fn a_script_of_lines_a_loop_on_the_console_and_a_job_ctrl_c_ended() {
    // Lines break commands as `;` does, a comment ends with its line, `&&` waits for the next.
    let (mut sh, mut w) = (Shell::default(), world());
    sh.run("for i in a b # the two\ndo\n\n  echo $i &&\n  echo .\ndone\necho end", &mut w);
    assert_eq!(std::mem::take(&mut sh.out), "a\n.\nb\n.\nend\n");
    assert!(unfinished("for i in a; do") && unfinished("if true\nthen echo") && !unfinished("x"));
    assert!(!unfinished("done") && !unfinished("for i") && !unfinished("echo 'for"));
    // The console holds a loop's lines till it ends, at a prompt of its own; Ctrl+C drops them.
    sh.feed(b"for i in 1 2\r", false, &mut w);
    assert!(plain(&sh.out).ends_with("\n> \r"), "{:?}", plain(&sh.out));
    sh.feed(b"do echo $i\r\x03done\r", false, &mut w);
    assert!(plain(&sh.out).contains("with nothing before it to end"), "{:?}", plain(&sh.out));
    sh.out.clear();
    sh.feed(b"for i in 1 2\rdo echo $i; done\r", false, &mut w);
    assert!(plain(&sh.out).contains("\n1\n2\n") && sh.status == 0, "{:?}", plain(&sh.out));
    // A job Ctrl+C ended ends its loop: one job ran, of three.
    w.status = Ok(130);
    sh.run("for f in a b c; do hi $f; done; echo not reached", &mut w);
    assert_eq!((w.jobs.len(), sh.status), (1, 130));
    // What a caller judges a line by: a loop's words and its variables are no command's name.
    let first = |line: &str| -> Vec<String> {
        commands(line).unwrap().iter().map(|c| c.0.first().map_or("", |w| &w[0]).into()).collect()
    };
    assert_eq!(first("for f in *; do rm $f; done"), ["for", "do", "done"]);
    assert_eq!(first("ls\nrm -r x"), ["ls", "rm"]);
    assert_eq!(first("x=rm; $x -r y")[0], "x=rm");
    assert!(first("x=rm; $x -r y")[1].starts_with(VAR));
    // A marker typed is no variable: the characters are dropped as the line is read.
    sh.out.clear();
    w.status = Ok(0);
    sh.run("x=1; echo \u{e000}x\u{e002} \u{e001}x\u{e002}", &mut w);
    assert_eq!(sh.out, "x x\n");
}
