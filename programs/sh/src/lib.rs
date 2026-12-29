//! `sh`, the shell the Terminal runs: a line editor and Unix-like commands over the files,
//! answering in ANSI text (lines end in `\n`; the program puts a CR before each LF on its raw
//! console). [`Shell::feed`] takes the console's bytes as a terminal sends them. Commands are rows
//! of a table; what they do to paths is an `Op`. Any other word runs a program as one of the
//! kernel's jobs ([`job`]): programs joined by `|`, the first of which may be a command (its
//! output the job's input), reading a file with `<`, writing one with `>` (`>>` appends). A line's
//! commands run in turn (`;`, `&&`, `||`), and a word with a bare `*` or `?` is the names it
//! matches. A line (or a script's lines) may hold variables (`x=1`, `$x`, `"$x"`, `$?`), filled
//! in as each command runs, and loops and tests around its commands (`for`, `while`, `until`,
//! `if`, with `test`), which always end: the loops of one line take 100,000 turns at most. Not
//! read: `$( )`, functions, a script's arguments. What only the desktop does (open an app, switch the theme) the shell asks of its
//! Terminal in an escape, `OSC 1729 ; verb ; arg BEL`; what a command shows holds no escape but
//! a CSI, and a file's name shows with a `?` for each control, so neither a file's text nor its
//! name asks. Files and jobs are reached through a [`Sys`]: the program's WASI calls, or a VFS
//! in tests.

#![forbid(unsafe_code)]

use std::iter::Peekable;
use std::mem;

pub use vfs::Entry;
use vfs::Vfs;

/// The apps `open` knows by name (`pool`: Pool's window, never the mesh's program `/bin/pool`):
/// every name the desktop opens a window by, those a program run in a terminal says to open
/// (`fractal`, `clock`) among them.
#[rustfmt::skip]
pub const APPS: [&str; 22] = ["studio", "assistant", "terminal", "files", "editor",
    "activity", "pool", "circles", "loom", "fractal", "settings", "feedback", "about", "welcome",
    "monitor", "computer", "wyrm", "wandfall", "battlestation", "clock", "grandfather", "shop"];
/// The desktop's themes, in its order.
const THEMES: [&str; 4] = ["Dusk", "Dawn", "Mono Dark", "Mono Light"];
const GREETING: &str = "\x1b[1mcompusophyOS terminal\x1b[m \u{2014} type 'help'.\n";
/// What `uname` prints: the system's name (`-s`, alone the default), its node's (`-n`), its
/// release (`-r`) and its machine (`-m`); `-a` all.
const UNAME: [&str; 4] = ["compusophyOS", "compusophy", "0.2", "wasm32"];
/// The escape that asks the Terminal for something. Only [`Io::ask`] writes one: what a command
/// shows has no escape in it but a CSI ([`defuse`]).
const ASK: &str = "\x1b]1729;";

/// Why a file operation failed, as the VFS words it.
pub type Why = &'static str;
pub const NOT_FOUND: Why = "no such file or directory";
pub const NOT_A_DIR: Why = "not a directory";
pub const IS_A_DIR: Why = "is a directory";

/// What the shell reaches: the files by absolute path, and the kernel, which runs jobs.
pub trait Sys {
    /// The entries of the directory at `path`, in its order.
    fn list(&mut self, path: &str) -> Result<Vec<Entry>, Why>;
    fn read(&mut self, path: &str) -> Result<Vec<u8>, Why>;
    /// Writes `data` to the file at `path`, made if missing: at its end if `append`, else in
    /// place of what it held.
    fn write(&mut self, path: &str, data: &[u8], append: bool) -> Result<(), Why>;
    /// Makes the directory at `path`, and its parents if `parents`.
    fn mkdir(&mut self, path: &str, parents: bool) -> Result<(), Why>;
    /// Removes the file at `path`, or the directory with all it holds (`all`; else an empty one).
    fn remove(&mut self, path: &str, all: bool) -> Result<(), Why>;
    fn rename(&mut self, from: &str, to: &str) -> Result<(), Why>;
    /// Whether `path` is a directory (`Some(true)`), a file (`Some(false)`) or nothing.
    fn kind(&mut self, path: &str) -> Option<bool>;
    /// Shows `shown`, then runs `job` (its bytes, [`job`]) to its end: its status, or the errno
    /// it could not start with.
    fn run(&mut self, shown: &str, job: &[u8]) -> Result<i32, u16>;
}

/// A command: gets the shell, its operands (flags taken off), its flags (bit `i` for the `i`th
/// letter its row allows), its output and the world.
type Cmd = fn(&mut Shell, &[&str], u32, &mut Io<'_>, &mut dyn Sys);
/// Any number of operands.
const ANY: usize = usize::MAX;
/// `rm`'s synopsis: it checks its operands itself.
const RM: &str = "rm [-rf] <path>...";

/// Every command: name, flag letters, fewest and most operands (flags not counted), synopsis
/// (for `help` and usage errors), what it does (for `help`; empty is left out), what it runs.
#[rustfmt::skip]
const COMMANDS: [(&str, &str, usize, usize, &str, &str, Cmd); 24] = [
    ("ls", "aAlh1", 0, ANY, "ls [-alh1] [path]...",
        "list directories; -a shows dot files, -l kinds (d a directory) and sizes (-h as \
        1.5K), -1 a name a line", ls),
    ("cd", "", 0, 1, "cd [dir]", "change directory; ~ is home", |s, a, _, io, sys| {
        s.each(if a.is_empty() { &["~"][..] } else { a }, io, sys, Op::Cd);
    }),
    ("pwd", "", 0, ANY, "pwd", "print the working directory",
        |s, _, _, io, _| io.line(&[&io.name(&s.cwd)], "")),
    ("cat", "n", 1, ANY, "cat [-n] <file>...", "print files; -n numbers the lines",
        |s, a, f, io, sys| s.each(a, io, sys, Op::Cat(f != 0))),
    ("echo", "", 0, ANY, "echo [-n] <text>",
        "print text (-n with no line break); > file writes it, >> file appends",
        |_, a, _, io, _| match a {
            ["-n", rest @ ..] => io.out(&rest.join(" ")),
            _ => io.line(a, " "),
        }),
    ("mkdir", "p", 1, ANY, "mkdir [-p] <dir>...", "make directories; -p makes parents too",
        |s, a, f, io, sys| s.each(a, io, sys, Op::Mkdir(f))),
    ("touch", "", 1, ANY, "touch <file>...", "make empty files",
        |s, a, _, io, sys| s.each(a, io, sys, Op::Touch)),
    ("rm", "rRf", 0, ANY, RM,
        "remove files; -r removes directories, -f is quiet about missing ones",
        |s, a, f, io, sys| match a {
            // -f with nothing to remove is no misuse (POSIX).
            [] if f & 4 == 0 => io.usage(RM),
            _ => s.each(a, io, sys, Op::Rm(f)),
        }),
    // mv never asks, so -f (do not ask) is taken and changes nothing.
    ("mv", "f", 2, ANY, "mv <from>... <to>",
        "move or rename; several move into the directory <to>", |s, a, _, io, sys| {
            let [from @ .., to] = a else { return };
            if from.len() > 1 && s.abs(to).map(|t| sys.kind(&t)) != Ok(Some(true)) {
                return io.err(&["mv: ", to, ": ", NOT_A_DIR]);
            }
            s.each(from, io, sys, Op::Mv(to));
        }),
    ("apps", "", 0, ANY, "apps", "list the apps you can open", |_, _, _, io, sys| {
        io.line(&APPS, "  ");
        for dir in ["/apps", Vfs::HOME] {
            for e in sys.list(dir).unwrap_or_default() {
                if !e.is_dir && e.name.ends_with(".app") {
                    io.line(&[dir, "/", &io.name(&e.name)], "");
                }
            }
        }
    }),
    ("open", "", 1, 1, "open <app|file.app>", "open one in a new window", open),
    ("run", "", 1, 1, "run <file.app>", "run an applang app",
        |s, a, _, io, sys| s.each(a, io, sys, Op::Run(a[0]))),
    ("edit", "", 1, 1, "edit <file>", "edit a file (an app in Studio)",
        |s, a, _, io, sys| s.each(a, io, sys, Op::Edit)),
    ("history", "", 0, ANY, "history", "list past commands", |s, _, _, io, _| {
        for (i, h) in s.history.iter().enumerate() {
            let mut n = String::new();
            push_int(&mut n, i as u64 + 1, 4);
            io.line(&[&n, h], "  ");
        }
    }),
    ("theme", "", 0, 2, "theme [name]", "list the themes, or switch to one", theme),
    ("clear", "", 0, ANY, "clear", "clear the screen",
        |_, _, _, io, _| io.out("\x1b[3J\x1b[H\x1b[2J")),
    ("whoami", "", 0, ANY, "whoami", "print your user name", |_, _, _, io, _| io.out("guest\n")),
    ("uname", "asnrm", 0, 0, "uname [-asnrm]", "print the system's name; -a all about it",
        |_, _, f, io, _| {
            // Bit 0 is -a, bits 1 to 4 the fields; none is -s.
            let f = if f & 1 != 0 { 30 } else { f.max(2) };
            let parts: Vec<&str> = (0..4).filter(|i| f & (2 << i) != 0).map(|i| UNAME[i]).collect();
            io.line(&parts, " ");
        }),
    ("test", "", 0, ANY, TEST,
        "whether its words hold, for if, while and until: a = b, a != b, -n a (not empty), -z a, \
        a -eq b (-ne -lt -le -gt -ge: numbers), -e path, -f file, -d dir, ! before any; \
        [ words ] is the same", test),
    ("[", "", 0, ANY, "[ <words> ]", "", test),
    ("true", "", 0, ANY, "true", "succeed (false: fail)", |_, _, _, _, _| {}),
    ("false", "", 0, ANY, "false", "", |_, _, _, io, _| io.failed = 1),
    ("exit", "", 0, 1, "exit [status]",
        "end the shell; its terminal closes, or shows a status other than 0", |s, a, _, io, _| {
        match a.first().map(|n| (n, n.parse::<u8>())) {
            Some((n, Err(_))) => io.err(&["exit: ", n, ": not a status (0 to 255)"]),
            Some((_, Ok(n))) => (s.status, s.exited, s.quit) = (i32::from(n), Some(n), true),
            None => s.quit = true,
        }
    }),
    ("help", "", 0, ANY, "", "", |s, _, _, io, _| help(io, s.cols.into())),
];
/// `help`'s sections: a title and the row of [`COMMANDS`] it starts at.
const SECTIONS: [(&str, usize); 3] = [("Files", 0), ("Apps", 9), ("Shell", 13)];

/// Writes the command list for a terminal `cols` wide: synopses in a column with descriptions
/// beside them, or below them, indented, when narrow.
fn help(io: &mut Io<'_>, cols: usize) {
    let color = io.file.is_none();
    let [bold, cyan, end] = if color { ["\x1b[1m", "\x1b[36m", "\x1b[m"] } else { [""; 3] };
    let syn = COMMANDS.iter().map(|r| r.4.len()).max().unwrap_or(0);
    // Two columns need room for a description of a few words.
    let lead = if cols >= syn + 4 + 24 { syn + 4 } else { 6 };
    let mut s = String::new();
    for (i, &(.., synopsis, what, _)) in COMMANDS.iter().enumerate() {
        if let Some(&(title, _)) = SECTIONS.iter().find(|t| t.1 == i) {
            push_all(&mut s, &[bold, title, end, "\n"]);
        }
        if what.is_empty() {
            continue;
        }
        let mut line = ["  ", cyan, synopsis, end].concat();
        if lead > 6 {
            line.extend(std::iter::repeat_n(' ', lead - 2 - synopsis.len()));
        } else {
            push_all(&mut s, &[&line, "\n"]);
            line = " ".repeat(lead);
        }
        line.push_str(what);
        wrap_line(&line, cols, lead, &mut s);
        s.push('\n');
    }
    push_all(&mut s, &[bold, "Scripts", end, "\n"]);
    for line in SCRIPTS {
        wrap_line(&["  ", line].concat(), cols, 6, &mut s);
        s.push('\n');
    }
    io.out(&s);
}

/// `help`'s last section: what a line may hold beside commands.
const SCRIPTS: [&str; 4] = [
    "x=1 sets a variable; $x, ${x} and \"$x\" are its value ($x cut at its blanks), $? the last \
     status, $HOME, $PWD",
    "for x in a b; do ...; done",
    "while ...; do ...; done (until: while it fails); break, continue",
    "if ...; then ...; elif ...; then ...; else ...; fi",
];

/// `test`'s synopsis.
const TEST: &str = "test <words>";

/// `test` and `[`: whether its words hold (status 0), or not (1); 2 for words it does not read.
fn test(s: &mut Shell, words: &[&str], _: u32, io: &mut Io<'_>, sys: &mut dyn Sys) {
    let words = match (io.cmd, words) {
        ("[", [inner @ .., "]"]) => inner,
        ("[", _) => return io.usage("[ <words> ]"),
        _ => words,
    };
    let (not, words) = match words {
        ["!", rest @ ..] => (true, rest),
        _ => (false, words),
    };
    let mut kind = |path: &str| s.abs(path).ok().and_then(|p| sys.kind(&p));
    let number = |a: &str| a.parse::<i64>().ok();
    let holds = match *words {
        [] => Some(false),
        [a] | ["-n", a] => Some(!a.is_empty()),
        ["-z", a] => Some(a.is_empty()),
        ["-e", path] => Some(kind(path).is_some()),
        ["-f", path] => Some(kind(path) == Some(false)),
        ["-d", path] => Some(kind(path) == Some(true)),
        [a, "=", b] => Some(a == b),
        [a, "!=", b] => Some(a != b),
        [a, op @ ("-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge"), b] => {
            number(a).zip(number(b)).map(|(a, b)| match op {
                "-eq" => a == b,
                "-ne" => a != b,
                "-lt" => a < b,
                "-le" => a <= b,
                "-gt" => a > b,
                _ => a >= b,
            })
        }
        _ => None,
    };
    match holds {
        Some(holds) => io.failed = u8::from(holds == not),
        None => io.usage(TEST),
    }
}

/// The most turns the loops of one line take, the longest value a variable holds and the most
/// variables: a line always ends, and a shell holds no more than a job may.
const TURNS: u32 = 100_000;
const VALUE: usize = 64 << 10;
const VARS: usize = 256;

/// In a parsed word, a variable to fill in when its command runs: its name between [`VAR`] (its
/// value is cut into words at its blanks: typed bare) or [`QVAR`] (taken whole: typed in
/// `"…"`) and [`VEND`]. Private-use characters, which a line is cleared of as it is read.
const VAR: char = '\u{e000}';
const QVAR: char = '\u{e001}';
const VEND: char = '\u{e002}';

/// The parts of a parsed word: text as it is (`None`), and each variable's name with whether
/// its value is cut at blanks.
fn parts(mut text: &str) -> Vec<(Option<bool>, &str)> {
    let mut out = Vec::new();
    while let Some((before, var)) = text.split_once([VAR, QVAR]) {
        // (The marker itself, which the split took: the character before `var`.)
        let cut = text.get(before.len()..).is_some_and(|m| m.starts_with(VAR));
        let (name, after) = var.split_once(VEND).unwrap_or((var, ""));
        out.extend([(None, before), (Some(cut), name)]);
        text = after;
    }
    out.push((None, text));
    out
}

/// Whether `name` may name a variable: letters, digits and `_`, no digit first.
fn named(name: &str) -> bool {
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '_';
    name.chars().all(ok) && name.starts_with(|c: char| ok(c) && !c.is_ascii_digit())
}

/// The variable a `$` just read names, taken off `chars`: `?`, `{name}` or a name; none for a
/// `$` that names nothing, which is then a `$`.
fn variable(
    chars: &mut Peekable<impl Iterator<Item = char>>,
) -> Result<Option<String>, &'static str> {
    let part = |c: &char| c.is_ascii_alphanumeric() || *c == '_';
    let mut name = String::new();
    match chars.peek() {
        Some('(') => return Err("$( ) is not read: a $ takes a variable's name"),
        Some('?') => name.extend(chars.next()),
        Some('{') => {
            chars.next();
            while let Some(c) = chars.next_if(part) {
                name.push(c);
            }
            if !named(&name) || chars.next() != Some('}') {
                return Err("${ needs a name and a }");
            }
        }
        Some(c) if part(c) && !c.is_ascii_digit() => {
            while let Some(c) = chars.next_if(part) {
                name.push(c);
            }
        }
        _ => {}
    }
    Ok((!name.is_empty()).then_some(name))
}

/// Word-wraps `text` to `cols` columns into `out`, line by line.
pub fn wrap(text: &str, cols: usize, out: &mut String) {
    for (i, line) in text.split('\n').enumerate() {
        out.push_str(if i > 0 { "\n" } else { "" });
        wrap_line(line, cols, 0, out);
    }
}

/// Word-wraps one line, continuing at column `hang`; long words stay whole.
fn wrap_line(line: &str, cols: usize, hang: usize, out: &mut String) {
    if cols < hang + 12 {
        return out.push_str(line);
    }
    let mut col = 0;
    for (i, word) in line.split(' ').enumerate() {
        let w = width(word);
        if i > 0 && col + 1 + w > cols && col > hang {
            out.push('\n');
            out.extend(std::iter::repeat_n(' ', hang));
            col = hang;
        } else if i > 0 {
            out.push(' ');
            col += 1;
        }
        out.push_str(word);
        col += w;
    }
}

/// The columns `s` takes on screen, skipping CSI escape sequences.
fn width(s: &str) -> usize {
    let (mut w, mut it) = (0, s.chars());
    while let Some(c) = it.next() {
        if c == '\x1b' {
            if it.next() == Some('[') {
                it.by_ref().find(|d| ('\x40'..='\x7e').contains(d));
            }
        } else {
            w += char_width(c);
        }
    }
    w
}

/// The columns `c` takes on the Terminal's screen, by the screen's own table: none for controls
/// and marks, two for East Asian wide characters and the emoji wide by default, else one. A
/// table of the shell's own differed, and where it did the caret and the wrap went astray.
fn char_width(c: char) -> usize {
    term::char_width(c).into()
}

/// What a command does to each (absolute) path it names.
#[derive(Clone, Copy)]
enum Op<'a> {
    Cd,
    /// `cat`, numbering the lines (`-n`).
    Cat(bool),
    Touch,
    Write(&'a [u8], bool),
    Mkdir(u32),
    Rm(u32),
    Mv(&'a str),
    Open,
    Edit,
    Run(&'a str),
}

/// A key as the line editor reads it from a terminal's bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Char(char),
    Enter,
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    /// Ctrl+C, Ctrl+D, Ctrl+L, Ctrl+U.
    Intr,
    Eof,
    Clear,
    Kill,
    /// A key's start: the bytes end before its rest.
    Cut,
    None,
}

/// The most bytes of a key cut short that wait for its rest: no key a terminal sends is longer.
const KEY_MAX: usize = 16;

/// The key at the start of `b` (not empty), as a terminal sends it, and its length: arrows,
/// Home, End and Delete in their CSI and SS3 forms, Emacs's control keys, UTF-8. One that `b`
/// ends inside (an ESC with no more, or with no final byte yet; a character short of its bytes)
/// is `Key::Cut`, all of `b`. Anything else is `Key::None`: a byte that starts no character goes
/// alone.
fn key(b: &[u8]) -> (Key, usize) {
    let one = |k| (k, 1);
    match *b {
        [b'\r', b'\n', ..] => (Key::Enter, 2),
        [b'\r' | b'\n', ..] => one(Key::Enter),
        [0x7F | 0x08, ..] => one(Key::Backspace),
        [3, ..] => one(Key::Intr),
        [4, ..] => one(Key::Eof),
        [0x0C, ..] => one(Key::Clear),
        [0x15, ..] => one(Key::Kill),
        [1, ..] => one(Key::Home),
        [5, ..] => one(Key::End),
        [2, ..] => one(Key::Left),
        [6, ..] => one(Key::Right),
        [0x10, ..] => one(Key::Up),
        [0x0E, ..] => one(Key::Down),
        [0x1B, b'[' | b'O', ref rest @ ..] => {
            let Some(n) = rest.iter().position(|c| (0x40..=0x7E).contains(c)) else {
                return (Key::Cut, b.len());
            };
            let k = match (&rest[..n], rest[n]) {
                (_, b'A') => Key::Up,
                (_, b'B') => Key::Down,
                (_, b'C') => Key::Right,
                (_, b'D') => Key::Left,
                (_, b'H') | (b"1" | b"7", b'~') => Key::Home,
                (_, b'F') | (b"4" | b"8", b'~') => Key::End,
                (b"3", b'~') => Key::Delete,
                _ => Key::None,
            };
            (k, 3 + n)
        }
        [0x1B] => one(Key::Cut),
        [0x1B, _, ..] => (Key::None, 2),
        [c, ..] if c < 0x20 => one(Key::None),
        [c, ..] => {
            let n = match c {
                0xC0..=0xDF => 2,
                0xE0..=0xEF => 3,
                0xF0..=0xF7 => 4,
                _ => 1,
            };
            match b.get(..n).map(std::str::from_utf8) {
                Some(Ok(s)) => (s.chars().next().map_or(Key::None, Key::Char), n),
                // Short of its bytes, and those there are a character's so far.
                None if std::str::from_utf8(b).is_err_and(|e| e.error_len().is_none()) => {
                    (Key::Cut, b.len())
                }
                _ => one(Key::None),
            }
        }
        [] => (Key::None, 0),
    }
}

/// A shell: the working directory, the line being edited, the history.
#[derive(Debug)]
pub struct Shell {
    /// What to show next; the program takes it after each call.
    pub out: String,
    /// The terminal's width and height.
    pub cols: u16,
    pub rows: u16,
    /// `exit`, or Ctrl+D on an empty line: the shell is done.
    pub quit: bool,
    /// The last command line's status: its job's, a command's (1 when it reported an error, 2
    /// for a misuse), 127 for a program not found, 126 for a file that is none; `exit n`'s.
    pub status: i32,
    /// The status `exit n` gave, which the program ends with on its console too (else 0 there,
    /// as at Ctrl+D, so its Terminal closes).
    pub exited: Option<u8>,
    /// The working directory, absolute.
    pub cwd: String,
    line: Vec<char>,
    /// The caret, as an index into `line`.
    pos: usize,
    history: Vec<String>,
    /// The history entry shown while browsing, and the line typed before.
    browse: Option<usize>,
    draft: Vec<char>,
    /// The caret's row (below the prompt's first) and column, as last drawn.
    caret: (usize, usize),
    /// A job's nonzero status, which marks the prompt; whether a job ran since the last prompt
    /// (its output may have left the cursor anywhere on a row).
    mark: String,
    ran: bool,
    /// The start of a key the last bytes ended inside, which goes before the next.
    tail: Vec<u8>,
    /// The variables set (`name=value`), in the order they first were.
    vars: Vec<(String, String)>,
    /// The lines entered of a loop or an `if` not yet ended, which the next goes after.
    pending: String,
    /// The turns the loops of the line being run have taken, and whether a job of it was ended
    /// by Ctrl+C: either ends the line.
    turns: u32,
    cut: bool,
}

impl Default for Shell {
    /// A shell in the guest's home, 80 columns by 24 rows.
    #[rustfmt::skip]
    fn default() -> Shell {
        let (out, line, history, draft, mark, tail) = Default::default();
        let (cols, rows, cwd) = (80, 24, Vfs::HOME.into());
        let (quit, status, pos, browse, caret, ran) = (false, 0, 0, None, (0, 0), false);
        let (vars, pending, turns, cut) = (Vec::new(), String::new(), 0, false);
        Shell { out, cols, rows, quit, status, exited: None, cwd, line, pos, history, browse,
            draft, caret, mark, ran, tail, vars, pending, turns, cut }
    }
}

/// A command's output: to the screen, or its stdout to a redirect's file (or a pipe).
struct Io<'a> {
    /// The command's name, which its errors start with.
    cmd: &'a str,
    screen: String,
    file: Option<String>,
    /// The command's status: 0, or 1 once it reported an error (2 for a misuse).
    failed: u8,
    /// The lines `cat -n` numbered so far, and whether the files' text it printed ends
    /// mid-line (errors between them, on the screen, change neither).
    lines: u64,
    mid: bool,
}

impl<'a> Io<'a> {
    /// The output of `cmd`: to the screen, or (`to_file`) gathered for a file or a pipe.
    fn new(cmd: &'a str, to_file: bool) -> Io<'a> {
        let (screen, file) = (String::new(), to_file.then(String::new));
        Io { cmd, screen, file, failed: 0, lines: 0, mid: false }
    }

    /// Writes to stdout: to a file or a pipe as it is, to the screen with no escape but a CSI
    /// ([`defuse`]), so nothing shown (a file's text, a name) asks the Terminal for anything.
    fn out(&mut self, s: &str) {
        match &mut self.file {
            Some(file) => file.push_str(s),
            None => defuse(s, &mut self.screen),
        }
    }

    /// Writes `parts` separated by `sep`, then a line break, to stdout.
    fn line(&mut self, parts: &[&str], sep: &str) {
        for (i, part) in parts.iter().enumerate() {
            self.out(if i > 0 { sep } else { "" });
            self.out(part);
        }
        self.out("\n");
    }

    /// A file's `name` (or its path) as stdout takes it: as it is to a file or a pipe, whose
    /// reader needs the name itself, and [`visible`] on the screen.
    fn name(&self, name: &str) -> String {
        if self.file.is_some() { name.into() } else { visible(name) }
    }

    /// Writes `parts` ([`visible`]: one may be a name) and a line break to the screen: an error,
    /// which fails the command.
    fn err(&mut self, parts: &[&str]) {
        parts.iter().for_each(|p| self.screen.push_str(&visible(p)));
        self.screen.push('\n');
        self.failed = self.failed.max(1);
    }

    /// Says how to use the command (`synopsis`): a misuse, status 2.
    fn usage(&mut self, synopsis: &str) {
        self.err(&["usage: ", synopsis]);
        self.failed = 2;
    }

    /// Asks the Terminal to `verb` `arg` (never with a control in `arg`, which would end the
    /// escape early).
    fn ask(&mut self, verb: &str, arg: &str) {
        if !arg.chars().any(char::is_control) {
            push_all(&mut self.screen, &[ASK, verb, ";", arg, "\x07"]);
        }
    }
}

/// `name` as the screen shows it: a `?` for each control character. A file's name may hold any
/// character but `/` and NUL, and the Terminal would take a name's escape for the shell's own: an
/// ask, a cleared screen, hidden text, a line gone back over.
fn visible(name: &str) -> String {
    name.chars().map(|c| if c.is_control() { '?' } else { c }).collect()
}

/// Pushes `s` with `^[` for each ESC that no `[` follows at once: a CSI (a color, as the shell's
/// own are) stays, and nothing else an ESC starts does, least of all an OSC, which is how the
/// Terminal is asked. By the ESC, not by the ask's bytes: the Terminal's parser drops controls
/// inside an OSC and passes over those between an ESC and its next byte, so an ask has spellings
/// without end, and may come in parts.
fn defuse(s: &str, out: &mut String) {
    let mut rest = s;
    while let Some((before, after)) = rest.split_once('\x1b') {
        out.push_str(before);
        out.push_str(if after.starts_with('[') { "\x1b" } else { "^[" });
        rest = after;
    }
    out.push_str(rest);
}

/// Pushes `ESC [ n c`; nothing for 0, which would mean 1.
fn csi(out: &mut String, n: usize, c: char) {
    if n > 0 {
        out.push_str("\x1b[");
        push_int(out, n as u64, 0);
        out.push(c);
    }
}

impl Shell {
    /// What `sh`'s arguments (its name left out) give it to run: none for no arguments (the
    /// console, or without one the script on its input), the line after `-c`, or the script in
    /// the file named. Else what to say, and the status to end with: 2 for a misuse, 127 for a
    /// script that cannot be read.
    pub fn script(
        &self,
        args: &[String],
        sys: &mut dyn Sys,
    ) -> Result<Option<String>, (String, u8)> {
        // An option or a path may be a file's name, as a pattern gave it: its controls as `?`.
        let say = |parts: &[&str], status| Err((visible(&parts.concat()) + "\n", status));
        match args {
            [] => Ok(None),
            [c, line, ..] if c == "-c" => Ok(Some(line.clone())),
            [c] if c == "-c" => say(&["sh: -c: a command line must follow"], 2),
            [o, ..] if o.len() > 1 && o.starts_with('-') => say(&["sh: unknown option ", o], 2),
            [path, ..] => match self.abs(path).and_then(|a| sys.read(&a)) {
                Ok(text) => Ok(Some(String::from_utf8_lossy(&text).into_owned())),
                Err(e) => say(&["sh: ", path, ": ", e], 127),
            },
        }
    }

    /// The greeting, wrapped to the terminal, and the first prompt.
    pub fn greet(&mut self) {
        let mut text = String::new();
        wrap(GREETING, self.cols.into(), &mut text);
        self.out.push_str(&text);
        self.render();
    }

    /// Takes `bytes` from the console as a terminal sends them: printable text is typed at the
    /// caret, Enter runs the line, and the editing keys edit it (as `help` lists them). The line
    /// is drawn again once, after them all. A read gives what the console holds, as much as its
    /// buffer takes, so it may end inside a key: a character short of its bytes waits for the
    /// next bytes, and so does an escape sequence if `more` waited behind these (the read filled
    /// its buffer); an ESC that ends any other read is the Escape key, and nothing.
    pub fn feed(&mut self, bytes: &[u8], more: bool, sys: &mut dyn Sys) {
        let held = [&mem::take(&mut self.tail)[..], bytes].concat();
        let (mut bytes, mut edited) = (&held[..], false);
        while !bytes.is_empty() && !self.quit {
            let (k, n) = key(bytes);
            if k == Key::Cut && bytes.len() <= KEY_MAX && (more || !bytes.starts_with(b"\x1b")) {
                self.tail = bytes.to_vec();
                break;
            }
            bytes = bytes.get(n.max(1)..).unwrap_or_default();
            let len = self.line.len();
            match k {
                Key::Char(c) => {
                    self.line.insert(self.pos, c);
                    self.pos += 1;
                }
                Key::Enter => {
                    self.enter(sys);
                    edited = false;
                    continue;
                }
                Key::Intr => {
                    self.pos = len;
                    self.redraw();
                    self.out.push_str("^C\n");
                    (self.line, self.pos, self.browse) = (Vec::new(), 0, None);
                    self.pending.clear();
                    self.render();
                    edited = false;
                    continue;
                }
                Key::Clear => {
                    self.out.push_str("\x1b[H\x1b[2J");
                    self.render();
                    edited = false;
                    continue;
                }
                Key::Eof if len == 0 => self.quit = true,
                Key::Home => self.pos = 0,
                Key::End => self.pos = len,
                Key::Left => self.pos = self.pos.saturating_sub(1),
                Key::Right => self.pos = (self.pos + 1).min(len),
                Key::Backspace if self.pos > 0 => {
                    self.pos -= 1;
                    self.line.remove(self.pos);
                }
                Key::Delete if self.pos < len => _ = self.line.remove(self.pos),
                Key::Kill => {
                    self.line.drain(..self.pos);
                    self.pos = 0;
                }
                Key::Up | Key::Down => self.recall(k == Key::Up),
                _ => continue,
            }
            edited = true;
        }
        if edited && !self.quit {
            self.redraw();
        }
    }

    /// Runs the line, then a prompt.
    fn enter(&mut self, sys: &mut dyn Sys) {
        self.pos = self.line.len();
        self.redraw();
        // Down a row, unless a full last row left the caret at the next.
        if self.caret.1 > 0 || self.caret.0 == 0 {
            self.out.push('\n');
        }
        let line: String = self.line.drain(..).collect();
        (self.pos, self.browse) = (0, None);
        if !line.trim().is_empty() && self.history.last() != Some(&line) {
            self.history.push(line.clone());
        }
        // A loop or an `if` not ended yet waits for its other lines, at a prompt of its own.
        let line = mem::take(&mut self.pending) + &line;
        if unfinished(&line) {
            self.pending = line + "\n";
            return self.render();
        }
        self.mark.clear();
        let start = self.out.len();
        self.run(&line, sys);
        if self.quit {
            return;
        }
        let mut printed = self.out.get(start..).unwrap_or_default();
        // An ask of the Terminal shows nothing.
        while let Some(i) = printed.strip_suffix('\x07').and_then(|p| p.rfind(ASK)) {
            printed = &printed[..i];
        }
        if std::mem::take(&mut self.ran) {
            // A job's output may end anywhere on a row: a row of spaces wraps past it unless
            // the cursor was at its start, then the line goes, and the prompt starts a row.
            self.out.extend(std::iter::repeat_n(' ', self.cols.max(1).into()));
            self.out.push_str("\r\x1b[K");
        } else if !printed.is_empty() && !printed.ends_with('\n') && !printed.ends_with("\x1b[2J") {
            self.out.push('\n');
        }
        self.render();
    }

    /// Up (`back`) or Down the history; past the newest is the typed line.
    fn recall(&mut self, back: bool) {
        let n = self.history.len();
        let next = match (self.browse, back) {
            (None, true) if n > 0 => Some(n - 1),
            (Some(i), true) => Some(i.saturating_sub(1)),
            (Some(i), false) if i + 1 < n => Some(i + 1),
            (Some(_), false) => None,
            _ => return,
        };
        if self.browse.is_none() {
            self.draft = std::mem::take(&mut self.line);
        }
        self.line = match next {
            Some(i) => self.history[i].chars().collect(),
            None => std::mem::take(&mut self.draft),
        };
        (self.browse, self.pos) = (next, self.line.len());
    }

    /// Moves back to where the prompt starts and erases down.
    fn erase(&mut self) {
        self.out.push('\r');
        csi(&mut self.out, self.caret.0, 'A');
        self.out.push_str("\x1b[J");
    }

    fn redraw(&mut self) {
        self.erase();
        self.render();
    }

    /// Draws the prompt and line from column 0, then moves to the caret, wrapping as the
    /// terminal does (a char that does not fit starts a row).
    pub fn render(&mut self) {
        const USER: &str = "guest@compusophy:";
        const GREEN: &str = "\x1b[1;32mguest@compusophy\x1b[m:\x1b[1;34m";
        let cols = usize::from(self.cols.max(1));
        // The directory, the home as `~`, a name's controls as `?`: it is drawn at every key.
        let cwd = visible(&self.cwd);
        let (tilde, dir) = match cwd.strip_prefix(Vfs::HOME) {
            Some(rest) if rest.is_empty() || rest.starts_with('/') => ("~", rest),
            _ => ("", &cwd[..]),
        };
        let more = !self.pending.is_empty();
        let prompt =
            if more { ["", "", "", "", "> "] } else { [&self.mark[..], USER, tilde, dir, "$ "] };
        let out = &mut self.out;
        match more {
            true => out.push_str("> "),
            false => push_all(out, &["\x1b[31m", &self.mark, GREEN, tilde, dir, "\x1b[m$ "]),
        }
        out.extend(self.line.iter());
        let caret = prompt.iter().map(|s| s.chars().count()).sum::<usize>() + self.pos;
        let (mut i, mut end, mut at) = (0, (0, 0), None);
        let mut step = |c: char| {
            if i == caret {
                at = Some(end);
            }
            let w = char_width(c);
            if w > 0 && end.1 + w > cols {
                end = (end.0 + 1, 0);
            }
            end.1 += w;
            i += 1;
        };
        for s in &prompt {
            s.chars().for_each(&mut step);
        }
        self.line.iter().for_each(|&c| step(c));
        // The right edge is the next row's start (the terminal waits to wrap).
        let norm = |(r, c): (usize, usize)| if c >= cols { (r + 1, 0) } else { (r, c) };
        if end.1 >= cols {
            out.push_str("\r\n");
        }
        let (end, at) = (norm(end), norm(at.unwrap_or(end)));
        csi(out, end.0.saturating_sub(at.0), 'A');
        out.push('\r');
        csi(out, at.1, 'C');
        self.caret = at;
    }

    /// Runs one command line (or several, a line break as a `;`): its commands in turn (one
    /// after `&&` only if the one before succeeded, after `||` only if it failed, else it keeps
    /// that status), its loops and tests around theirs, till one ends the shell; nothing for a
    /// line that does not parse. As each command runs, its variables are their values and each
    /// word that is a pattern is the paths it matches.
    pub fn run(&mut self, line: &str, sys: &mut dyn Sys) {
        let steps = match parse(line).and_then(nest) {
            Ok(steps) => steps,
            Err(e) => return self.fail(2, &["sh: ", e]),
        };
        (self.turns, self.cut) = (0, false);
        self.walk(&steps, sys);
    }

    /// Runs `steps` in turn: how they ended.
    fn walk(&mut self, steps: &[Step], sys: &mut dyn Sys) -> Flow {
        for step in steps {
            if self.quit || self.cut {
                return Flow::Stop;
            }
            if step.when.is_some_and(|ok| ok != (self.status == 0)) {
                continue;
            }
            let flow = match &step.what {
                What::Run(line) => self.one(line, sys),
                What::For(name, words, body) => {
                    let mut words = self.fill(words);
                    self.glob(&mut words, sys);
                    let (mut flow, mut last) = (Flow::On, 0);
                    for word in words.stages.pop().unwrap_or_default() {
                        if !self.turn() || !self.set(name, word) {
                            flow = Flow::Stop;
                            break;
                        }
                        self.status = 0;
                        let turn = self.walk(body, sys);
                        last = self.status;
                        match turn {
                            Flow::Break => break,
                            Flow::Stop => {
                                flow = Flow::Stop;
                                break;
                            }
                            Flow::On | Flow::Continue => {}
                        }
                    }
                    if flow == Flow::On {
                        self.status = last;
                    }
                    flow
                }
                What::While(until, tests, body) => {
                    let (mut flow, mut last) = (Flow::On, 0);
                    loop {
                        if !self.turn() || self.walk(tests, sys) == Flow::Stop {
                            flow = Flow::Stop;
                            break;
                        }
                        if (self.status == 0) == *until {
                            break;
                        }
                        self.status = 0;
                        let turn = self.walk(body, sys);
                        last = self.status;
                        match turn {
                            Flow::Break => break,
                            Flow::Stop => {
                                flow = Flow::Stop;
                                break;
                            }
                            Flow::On | Flow::Continue => {}
                        }
                    }
                    if flow == Flow::On {
                        self.status = last;
                    }
                    flow
                }
                What::If(arms, other) => {
                    let (mut flow, mut body) = (Flow::On, other);
                    for (tests, then) in arms {
                        flow = self.walk(tests, sys);
                        if flow != Flow::On || self.status == 0 {
                            body = then;
                            break;
                        }
                    }
                    if flow == Flow::On {
                        // (An `if` that runs nothing succeeds.)
                        self.status = 0;
                        flow = self.walk(body, sys);
                    }
                    flow
                }
            };
            if flow != Flow::On {
                return flow;
            }
        }
        Flow::On
    }

    /// One more turn of a loop of the line being run: none past [`TURNS`], which says so and
    /// ends the line. A loop of the shell's own commands is run by no job that Ctrl+C could
    /// end, and a tab has one shell.
    fn turn(&mut self) -> bool {
        self.turns += 1;
        if self.turns > TURNS {
            self.fail(1, &["sh: a loop was stopped: its line ran 100000 turns"]);
            self.cut = true;
        }
        !self.cut
    }

    /// Runs one command of a line. `break` and `continue` alone end a loop's turn; words of
    /// `name=value` alone set variables, each value with its own variables filled in and cut
    /// nowhere; anything else is a command, its variables filled in and its patterns matched.
    fn one(&mut self, line: &Line, sys: &mut dyn Sys) -> Flow {
        self.mark.clear();
        let alone = line.stages.len() == 1 && line.input.is_none() && line.output.is_none();
        let words = line.stages.first().map_or(&[][..], |w| &w[..]);
        match words {
            [w] if alone && line.bare & 1 == 1 && w == "break" => return Flow::Break,
            [w] if alone && line.bare & 1 == 1 && w == "continue" => return Flow::Continue,
            _ => {}
        }
        if alone && !words.is_empty() && line.sets.trailing_ones() as usize >= words.len() {
            for word in words {
                let (name, value) = word.split_once('=').unwrap_or((word, ""));
                let value = self.filled(value, false);
                if !self.set(name, value) {
                    return Flow::On;
                }
            }
            self.status = 0;
            return Flow::On;
        }
        let mut line = self.fill(line);
        if line.stages.len() > 1 && line.stages.iter().any(Vec::is_empty) {
            self.fail(2, &["sh: a | needs a program on each side"]);
            return Flow::On;
        }
        line.stages.retain(|s| !s.is_empty());
        self.glob(&mut line, sys);
        self.command(line, sys);
        Flow::On
    }

    /// What the variable `name` holds: the last status for `?`, the shell's own (`HOME`, `PWD`,
    /// `USER`), what was set; nothing for one never set.
    fn value(&self, name: &str) -> String {
        match name {
            "?" => {
                let mut status = String::new();
                push_int(&mut status, u64::from(self.status as u8), 0);
                status
            }
            "HOME" => Vfs::HOME.into(),
            "PWD" => self.cwd.clone(),
            "USER" => "guest".into(),
            _ => self.vars.iter().find(|v| v.0 == name).map(|v| v.1.clone()).unwrap_or_default(),
        }
    }

    /// Sets the variable `name` (said and refused: one of the shell's own, a value or a count
    /// past what a shell may hold).
    fn set(&mut self, name: &str, value: String) -> bool {
        let at = self.vars.iter().position(|v| v.0 == name);
        let why = match name {
            "HOME" | "PWD" | "USER" => "is the shell's own",
            _ if value.len() > VALUE => "too long a value (64 KB at most)",
            _ if at.is_none() && self.vars.len() >= VARS => "too many variables (256 at most)",
            _ => {
                match at {
                    Some(i) => self.vars[i].1 = value,
                    None => self.vars.push((name.into(), value)),
                }
                return true;
            }
        };
        self.fail(1, &["sh: ", name, ": ", why]);
        false
    }

    /// `text` (a parsed word) with each variable's value in its place, cut nowhere; in a
    /// `pattern`, a value's `*`, `?` and `\` as themselves.
    fn filled(&self, text: &str, pattern: bool) -> String {
        let mut out = String::new();
        for (var, part) in parts(text) {
            if var.is_none() {
                out.push_str(part);
                continue;
            }
            for c in self.value(part).chars() {
                if pattern && matches!(c, '*' | '?' | '\\') {
                    out.push('\\');
                }
                out.push(c);
            }
        }
        out
    }

    /// The words `word` (a parsed word) is once its variables are filled in: a bare one's
    /// value is cut at its blanks, so a word may become several, or none where all it held
    /// was a bare variable that is empty; a quoted one's is taken whole.
    fn fields(&self, word: &str) -> Vec<String> {
        let (mut out, mut cur) = (Vec::new(), String::new());
        // Whether `cur` is a word yet (an empty one is, once anything but a bare variable made
        // it), and whether the word held a bare variable at all.
        let (mut some, mut cuts) = (false, false);
        for (var, part) in parts(word) {
            match var {
                None => {
                    some |= !part.is_empty();
                    cur.push_str(part);
                }
                Some(false) => {
                    some = true;
                    cur.push_str(&self.value(part));
                }
                Some(true) => {
                    cuts = true;
                    for (i, piece) in self.value(part).split([' ', '\t', '\n']).enumerate() {
                        if i > 0 && mem::take(&mut some) {
                            out.push(mem::take(&mut cur));
                        }
                        some |= !piece.is_empty();
                        cur.push_str(piece);
                    }
                }
            }
        }
        if some || !cuts {
            out.push(cur);
        }
        out
    }

    /// `line` with its variables filled in ([`Shell::fields`]; a redirect's path whole). A word
    /// that became several, or none, is no pattern.
    fn fill(&self, line: &Line) -> Line {
        let whole = |path: &String| self.filled(path, false);
        let mut out = Line {
            input: line.input.as_ref().map(whole),
            output: line.output.as_ref().map(|(path, append)| (whole(path), *append)),
            when: line.when,
            ..Line::default()
        };
        for (s, words) in line.stages.iter().enumerate() {
            let mut stage = Vec::new();
            for (i, word) in words.iter().enumerate() {
                let fields = self.fields(word);
                let pattern = line.globs.iter().find(|g| (g.0, g.1) == (s, i));
                if let (Some(g), 1) = (pattern, fields.len()) {
                    out.globs.push((s, stage.len(), self.filled(&g.2, true)));
                }
                stage.extend(fields);
            }
            out.stages.push(stage);
        }
        out
    }

    /// Replaces each pattern of `line` with the paths it matches, sorted (dot files only for a
    /// name starting with `.`); one that matches none is kept as it is, as is one with a pattern
    /// before its last `/` (only a path's last name may be one).
    fn glob(&self, line: &mut Line, sys: &mut dyn Sys) {
        for (stage, i, pat) in mem::take(&mut line.globs).into_iter().rev() {
            let (dir, name) = pat.rsplit_once('/').map_or((None, &pat[..]), |(d, n)| (Some(d), n));
            let Some(lit) = literal(dir.unwrap_or_default()) else { continue };
            let at = match dir {
                Some("") => "/",
                Some(_) => &lit,
                None => ".",
            };
            let Ok(abs) = self.abs(at) else { continue };
            let entries = sys.list(&abs).unwrap_or_default().into_iter();
            let shown = |e: &Entry| name.starts_with('.') || !e.name.starts_with('.');
            let mut found: Vec<String> = entries
                .filter(|e| shown(e) && matches(name, &e.name))
                .map(|e| if dir.is_some() { [&lit, "/", &e.name].concat() } else { e.name })
                .collect();
            found.sort();
            match line.stages.get_mut(stage).filter(|w| i < w.len()) {
                Some(words) if !found.is_empty() => _ = words.splice(i..=i, found),
                _ => {}
            }
        }
    }

    /// Runs one command. A command alone runs here, its stdout to the screen or a redirect's
    /// file; programs run as a job, the first of them may be a command (its output the job's
    /// input). As in POSIX, a redirect's file is made before anything runs: a path that cannot
    /// be written runs nothing.
    fn command(&mut self, line: Line, sys: &mut dyn Sys) {
        let Line { stages, input, output, .. } = line;
        let is = |w: &Vec<String>| COMMANDS.iter().position(|c| c.0 == w[0]);
        let first = stages.first().and_then(is);
        if let Some(name) = stages.iter().skip(1).find(|w| is(w).is_some()) {
            return self.fail(2, &["sh: ", &name[0], ": a command reads no pipe"]);
        }
        if let (Some(i), Some(_)) = (first, &input) {
            return self.fail(2, &["sh: ", COMMANDS[i].0, ": a command reads no file"]);
        }
        let alone = stages.len() == 1 && first.is_some();
        let mut io = Io::new("sh", output.is_some() || !alone);
        if let Some(i) = first {
            let (name, ok, min, max, synopsis, _, run) = COMMANDS[i];
            let args: Vec<&str> = stages[0].iter().skip(1).map(String::as_str).collect();
            io.cmd = name;
            // echo takes its words as they come, `--` too (POSIX), and so does a test, whose
            // words start with `-`; the rest, flags first.
            let parsed = match name {
                "echo" | "test" | "[" => Some((0, &args[..])),
                _ => flags(&args, ok, &mut io),
            };
            if let Some((f, operands)) = parsed {
                if (min..=max).contains(&operands.len()) {
                    run(self, operands, f, &mut io, sys);
                } else {
                    io.usage(synopsis);
                }
            }
            io.cmd = "sh";
        }
        if alone || stages.is_empty() {
            if let (Some((path, append)), Some(data)) = (&output, io.file.take()) {
                self.each(&[path], &mut io, sys, Op::Write(data.as_bytes(), *append));
            }
            // A blank line keeps the status; `exit` keeps the one it ends with.
            if !self.quit && (first.is_some() || output.is_some()) {
                self.status = i32::from(io.failed);
            }
            return self.out.push_str(&io.screen);
        }
        let data = io.file.take().unwrap_or_default();
        self.out.push_str(&io.screen);
        let programs = &stages[usize::from(first.is_some())..];
        self.exec(programs, (input, output), data.as_bytes(), first.is_some(), sys);
    }

    /// Runs `stages`, each a program's argv, as one job: its input `data` (when `piped`) or the
    /// redirect's file, its output to the other's; the status marks the prompt. An input that is
    /// no file runs nothing, and leaves the output's file as it was.
    fn exec(
        &mut self,
        stages: &[Vec<String>],
        (input, output): (In, Out),
        data: &[u8],
        piped: bool,
        sys: &mut dyn Sys,
    ) {
        let mut found = Vec::new();
        for argv in stages {
            match self.program(&argv[0], sys) {
                Some(path) => found.push((path, argv.clone())),
                None => return self.fail(127, &[&argv[0], ": command not found"]),
            }
        }
        let cwd = self.cwd.clone();
        let abs = |p: &str| Vfs::normalize(&cwd, p).unwrap_or_else(|_| p.into());
        // The input first: one that is not there must not cost the output file what it held.
        let stdin = match &input {
            _ if piped => (2, String::new()),
            Some(path) => match sys.kind(&abs(path)) {
                Some(false) => (1, abs(path)),
                Some(true) => return self.fail(1, &["sh: ", path, ": ", IS_A_DIR]),
                None => return self.fail(1, &["sh: ", path, ": ", NOT_FOUND]),
            },
            None => (0, String::new()),
        };
        let stdout = match &output {
            Some((p, append)) => {
                let path = abs(p);
                if let Err(e) = sys.write(&path, b"", *append) {
                    return self.fail(1, &["sh: ", p, ": ", e]);
                }
                (1 + u8::from(*append), path)
            }
            None => (0, String::new()),
        };
        let name = &stages[0][0];
        let Some(bytes) = job(&self.cwd, (stdin.0, &stdin.1), (stdout.0, &stdout.1), &found, data)
        else {
            return self.fail(1, &["sh: ", name, ": ", TOO_LONG]);
        };
        match sys.run(&std::mem::take(&mut self.out), &bytes) {
            Ok(status) => {
                // (A job Ctrl+C ended ends the loops it ran in too.)
                (self.ran, self.status, self.cut) = (true, status, status == 130);
                if status != 0 {
                    push_int(&mut self.mark, u64::from(status as u32), 0);
                    self.mark.push(' ');
                }
            }
            Err(errno) => {
                let (why, status) = refused(errno);
                self.fail(status, &["sh: ", name, ": ", why]);
            }
        }
    }

    /// Says the error `parts` ([`visible`]: one may be a name) on a line of its own; the command
    /// line's status is `status`.
    fn fail(&mut self, status: i32, parts: &[&str]) {
        parts.iter().for_each(|p| self.out.push_str(&visible(p)));
        self.out.push('\n');
        self.status = status;
    }

    /// The program the word `w` names: the file `w` if it has a `/`, else the first file of
    /// `/bin/w`, `/bin/w.wasm`, `~/.local/bin/w`, `~/.local/bin/w.wasm`. The kernel checks that
    /// it is one (wasm, or a `#!wasm` marker).
    fn program(&self, w: &str, sys: &mut dyn Sys) -> Option<String> {
        const BIN: [(&str, &str); 4] =
            [("/bin/", ""), ("/bin/", ".wasm"), ("~/.local/bin/", ""), ("~/.local/bin/", ".wasm")];
        let tries = if w.contains('/') { &[("", "")][..] } else { &BIN };
        let mut paths = tries.iter().filter_map(|(d, x)| self.abs(&[d, w, x].concat()).ok());
        paths.find(|p| sys.kind(p) == Some(false))
    }

    fn abs(&self, path: &str) -> Result<String, Why> {
        Vfs::normalize(&self.cwd, path).map_err(|_| "invalid path")
    }

    /// Does `op` to each path, reporting failures as `cmd: path: error`.
    fn each(&mut self, paths: &[&str], io: &mut Io<'_>, sys: &mut dyn Sys, op: Op<'_>) {
        for p in paths {
            if let Err(e) = self.abs(p).and_then(|a| self.apply(op, &a, io, sys)) {
                let cmd = io.cmd;
                io.err(&[cmd, ": ", p, ": ", e]);
            }
        }
    }

    /// Does `op` to the absolute path `a`.
    fn apply(
        &mut self,
        op: Op<'_>,
        a: &str,
        io: &mut Io<'_>,
        sys: &mut dyn Sys,
    ) -> Result<(), Why> {
        let kind = sys.kind(a);
        match op {
            Op::Cd if kind == Some(true) => self.cwd = a.to_string(),
            Op::Cd if kind.is_some() => return Err(NOT_A_DIR),
            Op::Cat(number) => {
                let mut text = String::from_utf8_lossy(&sys.read(a)?).into_owned();
                if number {
                    // `%6d\t` before each line, counting on from the files before; a file that
                    // ends mid-line goes on with the next one's first.
                    let mut lines = String::new();
                    for line in text.split_inclusive('\n') {
                        if !io.mid {
                            io.lines += 1;
                            push_int(&mut lines, io.lines, 6);
                            lines.push('\t');
                        }
                        io.mid = !line.ends_with('\n');
                        lines.push_str(line);
                    }
                    text = lines;
                }
                io.out(&text);
            }
            Op::Touch => sys.write(a, b"", true)?,
            Op::Write(data, append) => sys.write(a, data, append)?,
            Op::Mkdir(f) => sys.mkdir(a, f != 0)?,
            Op::Rm(f) if f & 3 == 0 && kind == Some(true) => return Err(IS_A_DIR),
            Op::Rm(f) => match sys.remove(a, f & 3 != 0) {
                Err(NOT_FOUND) if f & 4 != 0 => {}
                r => r?,
            },
            Op::Mv(to) => {
                let mut dst = self.abs(to)?;
                if sys.kind(&dst) == Some(true) && a != dst {
                    dst.push_str(if dst.ends_with('/') { "" } else { "/" });
                    dst.push_str(a.get(a.rfind('/').map_or(0, |i| i + 1)..).unwrap_or_default());
                }
                sys.rename(a, &dst)?;
            }
            Op::Open | Op::Run(_) if kind == Some(false) && a.ends_with(".app") => {
                io.ask("open", a)
            }
            Op::Run(p) if kind == Some(false) => io.err(&["run: ", p, ": not an .app file"]),
            Op::Run(_) | Op::Edit if kind == Some(true) => return Err(IS_A_DIR),
            Op::Edit
                if sys.kind(a.get(..a.rfind('/').unwrap_or(0).max(1)).unwrap_or_default())
                    == Some(true) =>
            {
                let with = if a.ends_with(".app") { "studio:" } else { "editor:" };
                io.ask("open", &[with, a].concat());
            }
            Op::Cd | Op::Open | Op::Run(_) | Op::Edit => return Err(NOT_FOUND),
        }
        Ok(())
    }
}

/// `ls`'s flags, as bits of its row's letters `aAlh1`.
const DOTS: u32 = 3;
const LONG: u32 = 4;
const HUMAN: u32 = 8;
const ONE: u32 = 16;

/// `ls`: the files named, then each directory's entries (dot files only with -a or -A), under
/// its name when several are named, each sorted by name.
fn ls(s: &mut Shell, paths: &[&str], f: u32, io: &mut Io<'_>, sys: &mut dyn Sys) {
    let named = if paths.is_empty() { &["."][..] } else { paths };
    let (mut files, mut dirs) = (Vec::new(), Vec::new());
    for &p in named {
        match s.abs(p).map(|a| (sys.list(&a), a)) {
            Ok((Ok(list), _)) => dirs.push((p, list)),
            Ok((Err(e), a)) => match stat(sys, &a) {
                Some(file) if !file.is_dir => files.push(Entry { name: p.into(), ..file }),
                _ => io.err(&["ls: ", p, ": ", e]),
            },
            Err(e) => io.err(&["ls: ", p, ": ", e]),
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    dirs.sort_by(|a, b| a.0.cmp(b.0));
    let mut gap = !files.is_empty();
    entries(&files, f, io);
    for (p, mut list) in dirs {
        if named.len() > 1 {
            io.out(if gap { "\n" } else { "" });
            io.line(&[&io.name(p), ":"], "");
            gap = true;
        }
        list.retain(|e| f & DOTS != 0 || !e.name.starts_with('.'));
        entries(&list, f, io);
    }
}

/// The entry of the absolute path `a`, from its directory's list.
fn stat(sys: &mut dyn Sys, a: &str) -> Option<Entry> {
    let (dir, name) = a.rsplit_once('/')?;
    let list = sys.list(if dir.is_empty() { "/" } else { dir }).ok()?;
    list.into_iter().find(|e| e.name == name)
}

/// Writes `list` as `ls` does with flags `f`: on screen the names share a line (with -1 each has
/// its own), directories in blue, a name's controls as `?`; to a file or a pipe each has a line,
/// as it is. With -l each has a line: its kind (`d` a directory, `-` a file), its size in bytes
/// (with -h as 1.5K, 12M), its name. The files keep no dates, owners or modes, so neither does
/// the line.
fn entries(list: &[Entry], f: u32, io: &mut Io<'_>) {
    const BLUE: [&str; 2] = ["\x1b[1;34m", "\x1b[m"];
    let color = io.file.is_none();
    let name = |e: &Entry| {
        let [open, close] = if e.is_dir && color { BLUE } else { ["", ""] };
        let name = if color { visible(&e.name) } else { e.name.clone() };
        [open, &name, close].concat()
    };
    if f & LONG != 0 {
        let sizes: Vec<String> = list.iter().map(|e| size(e.size, f & HUMAN != 0)).collect();
        let width = sizes.iter().map(String::len).max().unwrap_or(0);
        for (e, n) in list.iter().zip(&sizes) {
            let pad = " ".repeat(width - n.len());
            io.line(&[if e.is_dir { "d" } else { "-" }, "  ", &pad, n, "  ", &name(e)], "");
        }
    } else if !list.is_empty() {
        let names: Vec<String> = list.iter().map(name).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        io.line(&names, if color && f & ONE == 0 { "  " } else { "\n" });
    }
}

/// `n` bytes as `ls -l` shows them: in full, or (`human`) from 1024 in K, M, G, T, P or E,
/// rounded up, in the first unit it then takes fewer than 1024 of (1048575 is 1.0M), with a
/// tenth below 10 (1.5K, 12M).
fn size(n: u64, human: bool) -> String {
    let mut s = String::new();
    if !human || n < 1024 {
        push_int(&mut s, n, 0);
        return s;
    }
    let (n, scale) = (u128::from(n), |u: u32| 1u128 << (10 * u));
    // Below 1024 P, or else in E (16E at most).
    let unit = (1..6).find(|&u| n.div_ceil(scale(u)) < 1024).unwrap_or(6);
    let tenths = (n * 10).div_ceil(scale(unit));
    if tenths < 100 {
        push_int(&mut s, tenths as u64 / 10, 0);
        s.push('.');
        push_int(&mut s, tenths as u64 % 10, 0);
    } else {
        push_int(&mut s, n.div_ceil(scale(unit)) as u64, 0);
    }
    s.push(char::from(b"KMGTPE"[unit as usize - 1]));
    s
}

fn open(s: &mut Shell, args: &[&str], _: u32, io: &mut Io<'_>, sys: &mut dyn Sys) {
    match args[0] {
        // Pool's window runs as `links` (`/bin/pool` is the mesh's program): asked for by that
        // name, so the desktop brings up the one it has.
        "pool" => io.ask("open", "links"),
        app if APPS.contains(&app) => io.ask("open", app),
        app if app.ends_with(".app") => s.each(args, io, sys, Op::Open),
        app => io.err(&["open: ", app, ": no such app (see 'apps')"]),
    }
}

/// `theme`: lists the themes; `theme <name>` switches to one (any case, its words quoted or
/// not: `theme mono light`).
fn theme(_: &mut Shell, args: &[&str], _: u32, io: &mut Io<'_>, _: &mut dyn Sys) {
    if args.is_empty() {
        return THEMES.iter().for_each(|t| io.line(&[t], ""));
    }
    let want = args.join(" ");
    match THEMES.iter().find(|t| t.eq_ignore_ascii_case(&want)) {
        Some(t) => io.ask("theme", t),
        None => io.err(&["theme: ", &want, ": no such theme (see 'theme')"]),
    }
}

/// What a job too long for the kernel is told.
const TOO_LONG: &str = "too long to run (64 KB at most, piped input too)";

/// Why the kernel did not start a job, by its errno, and the command line's status.
fn refused(errno: u16) -> (&'static str, i32) {
    match errno {
        44 => ("command not found", 127),
        45 => ("cannot execute", 126),
        6 => ("too many programs are running", 1),
        1 => (TOO_LONG, 1),
        _ => ("cannot run", 1),
    }
}

/// Splits leading `-xyz` flags (chars of `ok`, as bits) from the operands, which `--` may
/// start (taken off even where no flag is, as POSIX has it); `None`, after reporting it (a
/// misuse), for an unknown flag.
fn flags<'a, 'b>(args: &'a [&'b str], ok: &str, io: &mut Io<'_>) -> Option<(u32, &'a [&'b str])> {
    let mut set = 0;
    for (n, arg) in args.iter().enumerate() {
        if *arg == "--" {
            return Some((set, &args[n + 1..]));
        }
        if ok.is_empty() || arg.len() < 2 || !arg.starts_with('-') {
            return Some((set, &args[n..]));
        }
        for c in arg.chars().skip(1) {
            let Some(i) = ok.bytes().position(|o| char::from(o) == c) else {
                // A long option (`--all`) is said whole.
                let short: String = ['-', c].into_iter().collect();
                let bad = if arg.starts_with("--") { *arg } else { short.as_str() };
                let cmd = io.cmd;
                io.err(&[cmd, ": unknown option ", bad]);
                io.failed = 2;
                return None;
            };
            set |= 1 << i;
        }
    }
    Some((set, &[]))
}

/// A `<` redirect's path; a `>` or `>>` redirect's path, and whether it appends.
type In = Option<String>;
type Out = Option<(String, bool)>;

/// A parsed command: the argv of each stage of its pipe (none for a blank one), its redirects,
/// whether it runs only if the one before succeeded (`Some(true)`, after `&&`) or failed (after
/// `||`), and each word with an unquoted `*` or `?`: its stage, its place there, and the word as
/// a pattern (a `\` before each quoted `*`, `?` or `\`).
#[derive(Debug, Default, PartialEq, Eq)]
struct Line {
    stages: Vec<Vec<String>>,
    input: In,
    output: Out,
    when: Option<bool>,
    globs: Vec<(usize, usize, String)>,
    /// Bit `i`: word `i` of the first stage was typed bare (no quote, escape or variable in
    /// it), so it may be a word of the shell's own (`for`, `do`, `break`...).
    bare: u64,
    /// Bit `i`: word `i` of the first stage is `name=value`, the name and the `=` typed bare.
    sets: u64,
}

impl Line {
    fn blank(&self) -> bool {
        self.stages.is_empty() && self.input.is_none() && self.output.is_none()
    }
}

/// Splits a command line into commands, at `;`, a line break, `&&` and `||` (the next only if
/// this one succeeds, fails), each into stages of words, at `|`, and its redirects: `< path`,
/// `> path` and `>> path`, one of each. `'…'` is literal, `"…"` takes `\"`, `\\` and `\$`, a
/// bare `\` escapes. A bare `~` alone or before a `/` starting a word is the home (for programs
/// as for commands); a bare `#` starting a word starts a comment, to the end of its line; a
/// bare `*` or `?` makes the word a pattern; a `$` and a name, bare or in `"…"`, is a variable,
/// kept in the word as a marker ([`VAR`]) till the command runs.
fn parse(line: &str) -> Result<Vec<Line>, &'static str> {
    let (mut lines, mut parsed) = (Vec::new(), Line::default());
    let (mut words, mut word, mut to): (Vec<String>, Option<String>, Option<u8>) =
        (Vec::new(), None, None);
    let (mut pat, mut wild) = (String::new(), false);
    // Whether the word so far is as typed bare, and whether it began `name=`.
    let (mut bare, mut sets) = (true, false);
    // Trailing spaces end the last word (two, so a final `\` escapes one).
    let typed = line.chars().filter(|c| !(VAR..=VEND).contains(c));
    let mut chars = typed.chain([' ', ' ']).peekable();
    while let Some(c) = chars.next() {
        let when = match c {
            '&' => chars.next_if_eq(&'&').map(|_| true),
            '|' => chars.next_if_eq(&'|').map(|_| false),
            _ => None,
        };
        if when.is_some() || matches!(c, ' ' | '\t' | '\n' | '>' | '<' | '|' | ';') {
            let glob = mem::take(&mut wild).then(|| pat.clone());
            pat.clear();
            let (bare, sets) = (mem::replace(&mut bare, true), mem::take(&mut sets));
            match (word.take(), to.take()) {
                (Some(w), Some(b'<')) => parsed.input = Some(w),
                (Some(w), Some(r)) => parsed.output = Some((w, r == b'+')),
                (Some(w), None) => {
                    let at = (parsed.stages.len(), words.len());
                    parsed.globs.extend(glob.map(|p| (at.0, at.1, p)));
                    if at.0 == 0 && at.1 < 64 {
                        parsed.bare |= u64::from(bare) << at.1;
                        parsed.sets |= u64::from(sets) << at.1;
                    }
                    words.push(w);
                }
                (None, pending) => to = pending,
            }
            match c {
                _ if to.is_some() && c != ' ' && c != '\t' => {
                    return Err(if to == Some(b'<') {
                        "expected a file name after <"
                    } else {
                        "expected a file name after >"
                    });
                }
                '>' if parsed.output.is_some() => return Err("only one > per command"),
                '<' if parsed.input.is_some() => return Err("only one < per command"),
                '>' => to = Some(if chars.next_if_eq(&'>').is_some() { b'+' } else { b'>' }),
                '<' => to = Some(b'<'),
                // (A line with nothing on it yet, or only what `&&` waits for.)
                '\n' if words.is_empty() && parsed.blank() => {}
                _ if (c == ';' || when.is_some()) && words.is_empty() && parsed.blank() => {
                    return Err("each ; && or || needs a command before it");
                }
                _ if c == ';' || c == '\n' || when.is_some() => {
                    finish(&mut lines, mem::take(&mut parsed), mem::take(&mut words))?;
                    parsed.when = when;
                }
                '|' if words.is_empty() => return Err("a | needs a program on each side"),
                '|' => parsed.stages.push(mem::take(&mut words)),
                _ => {}
            }
            continue;
        }
        if word.is_none() && c == '#' {
            while chars.next_if(|x| *x != '\n').is_some() {}
            continue;
        }
        let ends =
            |c: Option<&char>| matches!(c, Some(' ' | '\t' | '\n' | '/' | '|' | '<' | '>' | ';'));
        if word.is_none() && c == '~' && ends(chars.peek()) {
            (word, pat, bare) = (Some(Vfs::HOME.into()), Vfs::HOME.into(), false);
            continue;
        }
        let w = word.get_or_insert_with(String::new);
        // Each character as it is (`literal`: quoted or escaped, or a variable's marker) or as
        // typed, to the word and its pattern.
        let mut put = |x: char, literal: bool| {
            sets |= bare && !literal && x == '=' && named(w);
            bare &= !literal;
            w.push(x);
            wild |= !literal && matches!(x, '*' | '?');
            if literal && matches!(x, '*' | '?' | '\\') {
                pat.push('\\');
            }
            pat.push(x);
        };
        match c {
            '\\' => chars.next().into_iter().for_each(|x| put(x, true)),
            '\'' | '"' => loop {
                match chars.next() {
                    None => return Err("unterminated quote"),
                    Some(q) if q == c => break,
                    Some('\\') if c == '"' && matches!(chars.peek(), Some('"' | '\\' | '$')) => {
                        chars.next().into_iter().for_each(|x| put(x, true));
                    }
                    Some('$') if c == '"' => match variable(&mut chars)? {
                        Some(name) => {
                            [QVAR]
                                .into_iter()
                                .chain(name.chars())
                                .chain([VEND])
                                .for_each(|x| put(x, true));
                        }
                        None => put('$', true),
                    },
                    Some(x) => put(x, true),
                }
            },
            '$' => match variable(&mut chars)? {
                Some(name) => {
                    [VAR].into_iter().chain(name.chars()).chain([VEND]).for_each(|x| put(x, true));
                }
                None => put('$', false),
            },
            _ => put(c, false),
        }
    }
    match to {
        Some(b'<') => Err("expected a file name after <"),
        Some(_) => Err("expected a file name after >"),
        None if parsed.when.is_some() && words.is_empty() && parsed.blank() => {
            Err("each && or || needs a command after it")
        }
        None => {
            finish(&mut lines, parsed, words)?;
            Ok(lines)
        }
    }
}

/// Ends the command `parsed` with its last stage, `words`, onto `lines`.
fn finish(lines: &mut Vec<Line>, mut parsed: Line, words: Vec<String>) -> Result<(), &'static str> {
    if words.is_empty() && !parsed.stages.is_empty() {
        return Err("a | needs a program on each side");
    }
    if !words.is_empty() {
        parsed.stages.push(words);
    }
    lines.push(parsed);
    Ok(())
}

/// A step of a command line: a command, or a loop or a test and the steps it holds; run only
/// if the step before succeeded (`Some(true)`, after `&&`) or failed.
#[derive(Debug, PartialEq, Eq)]
struct Step {
    when: Option<bool>,
    what: What,
}

#[derive(Debug, PartialEq, Eq)]
enum What {
    Run(Line),
    /// `for name in words; do steps; done`: the words as a line's one stage.
    For(String, Line, Vec<Step>),
    /// `while steps; do steps; done`, and `until` (`true`), which goes on while they fail.
    While(bool, Vec<Step>, Vec<Step>),
    /// `if steps; then steps; elif steps; then steps; else steps; fi`: each test with what it
    /// runs, and what runs when none holds.
    If(Vec<(Vec<Step>, Vec<Step>)>, Vec<Step>),
}

/// How steps ended: at their end, at a `break` or a `continue` (which the loop around them
/// takes), or for good (the shell's end, a loop stopped, Ctrl+C).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    On,
    Break,
    Continue,
    Stop,
}

/// What a line that needs more lines says: a script, and the console, then read on.
const UNFINISHED: &str = "a for, while or until needs its do and done, an if its then and fi";
const STRAY: &str = "a do, done, then, elif, else or fi with nothing before it to end";
const FOR: &str = "a for reads: for name in words; do commands; done";
const NO_TEST: &str = "a while, until, if or elif needs a command to test";
const NO_PIPE: &str = "a loop or an if takes no pipe and no redirect of its own";

/// The word of the shell's own that `line` starts with, typed bare.
fn keyword(line: &Line) -> Option<&'static str> {
    const WORDS: [&str; 10] =
        ["for", "while", "until", "if", "do", "done", "then", "elif", "else", "fi"];
    let first = line.stages.first()?.first()?;
    WORDS.into_iter().find(|w| line.bare & 1 == 1 && *w == first.as_str())
}

/// `line` with the first `n` words of its first stage taken off (words of the shell's own):
/// what is left is a command, or nothing; never a pipe's later stages or a redirect alone.
fn behead(mut line: Line, n: usize) -> Result<Option<Line>, &'static str> {
    let Some(first) = line.stages.first_mut().filter(|w| w.len() >= n) else { return Ok(None) };
    first.drain(..n);
    (line.bare, line.sets, line.when) = (line.bare >> n, line.sets >> n, None);
    line.globs.iter_mut().filter(|g| g.0 == 0).for_each(|g| g.1 = g.1.saturating_sub(n));
    if !line.stages[0].is_empty() {
        return Ok(Some(line));
    }
    line.stages.remove(0);
    if line.blank() { Ok(None) } else { Err(NO_PIPE) }
}

/// The steps `lines` are, in their order.
fn nest(mut lines: Vec<Line>) -> Result<Vec<Step>, &'static str> {
    lines.reverse();
    Ok(steps(&mut lines, &[])?.0)
}

/// Groups `lines` (the next one last) into steps, up to a line that starts with one of `ends`,
/// which is taken off it and the rest of that line put back: the steps, and which end it was.
/// With no `ends`, to the last line.
fn steps(
    lines: &mut Vec<Line>,
    ends: &[&'static str],
) -> Result<(Vec<Step>, &'static str), &'static str> {
    // The steps up to `end`, which test something: one at least.
    fn tests(lines: &mut Vec<Line>, end: &'static str) -> Result<Vec<Step>, &'static str> {
        let (tests, _) = steps(lines, &[end])?;
        if tests.is_empty() { Err(NO_TEST) } else { Ok(tests) }
    }
    let mut out = Vec::new();
    loop {
        let Some(line) = lines.pop() else {
            return if ends.is_empty() { Ok((out, "")) } else { Err(UNFINISHED) };
        };
        let (when, word) = (line.when, keyword(&line));
        if let Some(end) = word.filter(|w| ends.contains(w)) {
            if when.is_some() {
                return Err(STRAY);
            }
            lines.extend(behead(line, 1)?);
            return Ok((out, end));
        }
        let what = match word {
            None => What::Run(line),
            Some("for") => {
                let name = match &line.stages[0][..] {
                    [_, name, word, ..] if word == "in" && named(name) => name.clone(),
                    _ => return Err(FOR),
                };
                if line.stages.len() > 1 || line.bare & 6 != 6 || line.input.is_some() {
                    return Err(FOR);
                }
                if line.output.is_some() {
                    return Err(NO_PIPE);
                }
                let words = behead(line, 3)?.unwrap_or_default();
                match lines.pop() {
                    None => return Err(UNFINISHED),
                    Some(next) if keyword(&next) == Some("do") && next.when.is_none() => {
                        lines.extend(behead(next, 1)?);
                    }
                    Some(_) => return Err(FOR),
                }
                What::For(name, words, steps(lines, &["done"])?.0)
            }
            Some(word @ ("while" | "until")) => {
                lines.extend(behead(line, 1)?);
                let tests = tests(lines, "do")?;
                What::While(word == "until", tests, steps(lines, &["done"])?.0)
            }
            Some("if") => {
                lines.extend(behead(line, 1)?);
                let (mut arms, mut other) = (Vec::new(), Vec::new());
                loop {
                    let tests = tests(lines, "then")?;
                    let (then, end) = steps(lines, &["elif", "else", "fi"])?;
                    arms.push((tests, then));
                    match end {
                        "elif" => {}
                        "else" => {
                            other = steps(lines, &["fi"])?.0;
                            break;
                        }
                        _ => break,
                    }
                }
                What::If(arms, other)
            }
            Some(_) => return Err(STRAY),
        };
        out.push(Step { when, what });
    }
}

/// Whether `text` is a loop or an `if` that has not ended: more lines are to come before it
/// runs (a script's next line, the console's next entry).
pub fn unfinished(text: &str) -> bool {
    parse(text).and_then(nest) == Err(UNFINISHED)
}

/// A command of a line: its stages, a stage its words, and its `>` file and whether that appends.
pub type Command = (Vec<Vec<String>>, Option<(String, bool)>);

/// Whether `word` (of [`commands`]) is all there as typed: no variable is in it, whose value
/// is known only as its command runs.
pub fn fixed(word: &str) -> bool {
    !word.contains([VAR, QVAR])
}

/// The commands that only read: one of them alone is a line that only reads ([`reads`]).
pub const READS: [&str; 10] =
    ["ls", "cat", "pwd", "cd", "echo", "apps", "history", "whoami", "uname", "help"];

/// Whether `line` only reads: one of [`READS`] alone, as the shell reads the line (joined to no
/// other by `;`, a line break, `&&`, `||` or `|`, writing no file), naming no device. What may
/// run with no one's yes: the coding agent's own lines, and what the Assistant enters in a
/// Terminal.
pub fn reads(line: &str) -> bool {
    let alone = |c: &Command| match (&c.0[..], &c.1) {
        ([words], None) => words.first().is_some_and(|w| READS.contains(&w.as_str())),
        _ => false,
    };
    matches!(commands(line).as_deref(), Some([c]) if alone(c)) && !line.contains("/dev")
}

/// The commands of `line`, as [`Shell::run`] reads them before it runs any (quotes and escapes
/// taken off; patterns not matched yet, variables not filled in, and the words of a loop or an
/// `if` still the first of their commands, so a command that is more than it shows is under no
/// command's name); `None` if it does not parse (then nothing runs). What a caller may judge a
/// line by, as the coding agent does before it runs one unasked.
pub fn commands(line: &str) -> Option<Vec<Command>> {
    Some(parse(line).ok()?.into_iter().map(|l| (l.stages, l.output)).collect())
}

/// Whether `name` matches the pattern `pat`: `*` any run of characters, `?` any one, `\` the
/// next as it is.
fn matches(pat: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pat.chars().collect(), name.chars().collect());
    // Where the last `*` was, and the name's character it took up to, to take one more there.
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < n.len() {
        match p.get(i) {
            Some('*') => (star, i) = (Some((i, j)), i + 1),
            Some('?') => (i, j) = (i + 1, j + 1),
            Some('\\') if p.get(i + 1) == Some(&n[j]) => (i, j) = (i + 2, j + 1),
            Some(&c) if c != '\\' && c == n[j] => (i, j) = (i + 1, j + 1),
            _ => match star {
                Some((at, took)) => (star, i, j) = (Some((at, took + 1)), at + 1, took + 1),
                None => return false,
            },
        }
    }
    p.get(i..).unwrap_or_default().iter().all(|&c| c == '*')
}

/// The path a pattern's directory names, its escapes taken off; none if it is a pattern too.
fn literal(pat: &str) -> Option<String> {
    let (mut lit, mut chars) = (String::new(), pat.chars());
    while let Some(c) = chars.next() {
        match c {
            '\\' => lit.extend(chars.next()),
            '*' | '?' => return None,
            c => lit.push(c),
        }
    }
    Some(lit)
}

/// A job as the kernel reads it (its `wire::Job`): `str cwd | u8 stdin, str path | u8 stdout,
/// str path | u16 n | n stages (str path, u16 argc, str*) | the bytes of a piped stdin`, each
/// str a u16 length and UTF-8. Stdin is 0 the console, 1 a file, 2 a pipe; stdout 0 the console,
/// 1 a file, 2 a file's end, 3 a pipe, 4 nothing. `None` for a string or list too long.
pub fn job(
    cwd: &str,
    stdin: (u8, &str),
    stdout: (u8, &str),
    stages: &[(String, Vec<String>)],
    data: &[u8],
) -> Option<Vec<u8>> {
    fn n(b: &mut Vec<u8>, n: usize) -> Option<()> {
        b.extend(u16::try_from(n).ok()?.to_le_bytes());
        Some(())
    }
    fn s(b: &mut Vec<u8>, t: &str) -> Option<()> {
        n(b, t.len())?;
        b.extend(t.as_bytes());
        Some(())
    }
    let mut b = Vec::new();
    s(&mut b, cwd)?;
    for (kind, path) in [stdin, stdout] {
        b.push(kind);
        s(&mut b, path)?;
    }
    n(&mut b, stages.len())?;
    for (path, argv) in stages {
        s(&mut b, path)?;
        n(&mut b, argv.len())?;
        argv.iter().try_for_each(|a| s(&mut b, a))?;
    }
    b.extend_from_slice(data);
    Some(b)
}

/// The path `std::fs` opens for the absolute `path` in a process that started `depth` names
/// down (as its `PWD` then said): from there, up to `/` and down. wasi-libc opens a path from the
/// preopen whose name is its longest prefix, and names the start directory (`.`) and `/` alike,
/// the empty name, beside each top-level directory there was at the start; so `/notes`, `/`, or
/// a top-level directory made since, would be the start directory's. Only `.` matches `./..`,
/// and `..` past `/` stays there, so more than `depth` does no harm.
pub fn from_start(depth: usize, path: &str) -> String {
    let mut out = String::from(".");
    (0..depth).for_each(|_| out.push_str("/.."));
    let rest = path.trim_start_matches('/');
    if !rest.is_empty() {
        out.push('/');
        out.push_str(rest);
    }
    out
}

/// Pushes each of `parts` (one loop for every caller).
fn push_all(out: &mut String, parts: &[&str]) {
    parts.iter().for_each(|p| out.push_str(p));
}

/// Pushes `n` in decimal, right-aligned in `width` chars, without `core::fmt`.
fn push_int(out: &mut String, n: u64, width: usize) {
    let len = n.checked_ilog10().unwrap_or(0) as usize + 1;
    (len..width).for_each(|_| out.push(' '));
    if n >= 10 {
        push_int(out, n / 10, 0);
    }
    out.push(char::from(b'0' + (n % 10) as u8));
}

#[cfg(test)]
mod tests;
