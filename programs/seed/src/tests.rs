//! The seed's tests: programs compiled and run on the machine, their output and exit codes.

use crate::machine::{Run, Trap, run};
use crate::{codes, compile};

const FUEL: u64 = 50_000_000;

/// `src` compiled and run with `input`. With `SEED_DUMP` set to a folder, each module is written
/// there too, with its input, for another engine to run.
fn go(src: &str, input: &[u8]) -> Run {
    let wasm = compile(src).unwrap_or_else(|e| panic!("{e} at {:?}", e.place(src)));
    if let Ok(dir) = std::env::var("SEED_DUMP") {
        let name = format!(
            "{:016x}",
            src.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b))
                .wrapping_mul(0x100_0000_01b3))
        );
        let _ = std::fs::write(format!("{dir}/{name}.wasm"), &wasm);
        let _ = std::fs::write(format!("{dir}/{name}.in"), input);
    }
    run(&wasm, input, FUEL).unwrap_or_else(|t| panic!("{t:?}"))
}

fn out(src: &str) -> String {
    let r = go(src, b"");
    assert_eq!(r.code, 0, "{}", String::from_utf8_lossy(&r.err));
    String::from_utf8(r.out).unwrap()
}

/// A number as text, written in the seed itself.
const SHOW: &str = "
fn show(n: int) -> [byte] {
    if n == 0 { return \"0\"; }
    let neg = n < 0;
    let digits = new [byte](0);
    while n != 0 {
        let d = n % 10;
        if d < 0 { d = 0 - d; }
        push(digits, byte(d + 48));
        n = n / 10;
    }
    let out = new [byte](0);
    if neg { push(out, '-'); }
    let i = digits.len - 1;
    while i >= 0 {
        push(out, digits[i]);
        i = i - 1;
    }
    return out;
}
";

#[test]
fn hello() {
    assert_eq!(out("fn main() { write(\"hello, seed\\n\"); }"), "hello, seed\n");
}

#[test]
fn numbers_loops_and_calls() {
    let src = [
        SHOW,
        "
fn fib(n: int) -> int {
    if n < 2 { return n; }
    return fib(n - 1) + fib(n - 2);
}
fn main() {
    let i = 0;
    while i < 10 {
        write(show(fib(i)));
        write(\" \");
        i = i + 1;
    }
    write(show(0 - 9223372036854775807 - 1));
    write(show(-7 / 2));
    write(show(-7 % 2));
}
",
    ]
    .concat();
    assert_eq!(out(&src), "0 1 1 2 3 5 8 13 21 34 -9223372036854775808-3-1");
}

#[test]
fn arrays_structs_and_text_in() {
    let src = [
        SHOW,
        "
struct Count { byte: byte, n: int }
fn main() {
    let text = read();
    let counts = new [Count](0);
    let i = 0;
    while i < text.len {
        let c = text[i];
        let j = 0;
        let found = false;
        while j < counts.len {
            if counts[j].byte == c {
                counts[j].n = counts[j].n + 1;
                found = true;
                break;
            }
            j = j + 1;
        }
        if !found { push(counts, Count { byte: c, n: 1 }); }
        i = i + 1;
    }
    let k = 0;
    while k < counts.len {
        let one = new [byte](0);
        push(one, counts[k].byte);
        write(one);
        write(show(counts[k].n));
        k = k + 1;
    }
}
",
    ]
    .concat();
    let r = go(&src, b"abracadabra");
    assert_eq!((r.code, String::from_utf8(r.out).unwrap()), (0, "a5b2r2c1d1".to_string()));
    // Much input: it grows as it is read.
    let big = vec![b'x'; 100_000];
    assert_eq!(String::from_utf8(go(&src, &big).out).unwrap(), "x100000");
}

#[test]
fn floats() {
    let src = [
        SHOW,
        "
fn main() {
    let x = 2.0;
    let r = sqrt(x);
    write(show(int(r * 1000000.0)));
    write(\" \");
    let s = 0.0;
    let i = 1;
    while i <= 100 {
        s = s + 1.0 / float(i * i);
        i = i + 1;
    }
    write(show(int(s * 1000000.0)));
    write(\" \");
    write(show(int(-2.5)));
}
",
    ]
    .concat();
    assert_eq!(out(&src), "1414213 1634983 -2");
}

#[test]
fn hex_bits_and_floats_read_exactly() {
    let src = [
        SHOW,
        "
fn main() {
    write(show(0xff));
    write(\" \");
    write(show(0x7fff_ffff_ffff_ffff));
    write(\" \");
    write(show(0xffff_ffff_ffff_ffff));
    write(\" \");
    write(show(bits(1.5)));
    write(\" \");
    write(show(bits(0.1) - 0x3fb999999999999a));
    write(\" \");
    write(show(bits(unbits(0x3ff8_0000_0000_0000) * 2.0)));
    write(\" \");
    write(show(bits(single(0.1))));
}
",
    ]
    .concat();
    assert_eq!(
        out(&src),
        "255 9223372036854775807 -1 4609434218613702656 0 4613937818241073152 4591870180174331904"
    );
    // Read as one exact operation: as Rust reads them, to the last bit.
    for text in [
        "0.1",
        "1.5",
        "3.14159",
        "2.5e-3",
        "123456789.125",
        "900719925474099.2",
        "1.0e22",
        "7.0e-21",
    ] {
        let words = crate::lex::words(text).expect(text);
        let crate::lex::Kind::Float(x) = words[0].kind else { panic!("{text}") };
        assert_eq!(x.to_bits(), text.parse::<f64>().unwrap().to_bits(), "{text}");
    }
    for text in ["9007199254740993.0", "1.0e24", "0.1e-22", "12345678901234567890.0"] {
        assert_eq!(crate::lex::words(text).unwrap_err().code, 207, "{text}");
    }
    assert_eq!(crate::lex::words("0x").unwrap_err().code, 202);
    assert_eq!(crate::lex::words("0x1_0000_0000_0000_0000").unwrap_err().code, 202);
}

#[test]
fn every_failure_is_coded() {
    let fails = [
        ("fn main() { let a = new [int](3); let x = a[3]; }", codes::INDEX),
        ("fn main() { let a = new [int](3); let x = a[0 - 1]; }", codes::INDEX),
        ("fn z() -> int { return 0; } fn main() { let x = 1 / z(); }", codes::DIVIDE),
        ("fn main() { let x = int(1.0 / 0.0); }", codes::FLOAT),
        ("fn main() { let x = byte(256); }", codes::BYTE),
        ("struct P { a: int } fn main() { let ps = new [P](1); let x = ps[0].a; }", codes::NULL),
        (
            "fn f(x: int) -> int { if x > 0 { return 1; } } fn main() { let y = f(0); }",
            codes::NO_RETURN,
        ),
        ("fn main() { let a = new [int](0 - 1); }", codes::LENGTH),
        ("fn main() { exit(7); write(\"never\"); }", 7),
    ];
    for (src, code) in fails {
        let r = go(src, b"");
        assert_eq!(r.code, code, "{src}: {}", String::from_utf8_lossy(&r.err));
        assert!(r.out.is_empty(), "{src}");
    }
    // Memory is not without end, and neither is fuel.
    let hungry = "fn main() { while true { let a = new [int](10000000); } }";
    let r = go(hungry, b"");
    assert_eq!(r.code, codes::MEMORY, "{}", String::from_utf8_lossy(&r.err));
    let forever = compile("fn main() { while true { } }").unwrap();
    assert_eq!(run(&forever, b"", 10_000), Err(Trap::Fuel));
}

#[test]
fn faults_are_said_where_they_are() {
    let bad = [
        ("fn main() { let x = y; }", 409),
        ("fn main() { let x: int = 1.5; }", 406),
        ("fn main() { write(5); }", 406),
        ("fn main() { break; }", 408),
        ("fn f() {} fn f() {}", 403),
        ("fn g() {}", 404),
        ("fn main() { let x = 1 +; }", 301),
        ("fn main() { let s = \"open; }", 203),
        ("struct A { x: int } fn main() { let a = A { y: 1 }; }", 412),
        ("fn main() { let x = 1 + 2.0; }", 406),
    ];
    for (src, code) in bad {
        let e = compile(src).expect_err(src);
        assert_eq!(e.code, code, "{src}: {e}");
    }
    let e = compile("fn main() {\n  let x = nope;\n}").unwrap_err();
    assert_eq!(e.place("fn main() {\n  let x = nope;\n}"), (2, 11));
}

#[test]
fn the_same_source_gives_the_same_module() {
    let src = [SHOW, "fn main() { write(show(42)); }"].concat();
    assert_eq!(compile(&src), compile(&src));
    let wasm = compile(&src).unwrap();
    assert_eq!(&wasm[..8], b"\0asm\x01\0\0\0");
}

/// The seed's compiler in the seed itself (s1).
const S1: &str = include_str!("../seed.seed");

/// What s1, built as `s1`, makes of `src`: its module, or its first fault's code and place.
fn by_s1(s1: &[u8], src: &str) -> Result<Vec<u8>, (u32, u32)> {
    let r = run(s1, src.as_bytes(), 20_000_000_000).unwrap_or_else(|t| panic!("s1 stopped: {t:?}"));
    if r.code == 0 {
        return Ok(r.out);
    }
    let said = String::from_utf8_lossy(&r.out).into_owned();
    let fault = said.strip_prefix('E').and_then(|s| {
        let (code, rest) = s.split_once(" @")?;
        let (at, _) = rest.split_once(':')?;
        Some((code.parse().ok()?, at.parse().ok()?))
    });
    Err(fault.unwrap_or_else(|| panic!("s1 ended with {}: {said}", r.code)))
}

/// Programs that compile, of every kind the tests above try.
fn programs() -> Vec<String> {
    let mut out: Vec<String> = [
        "fn main() { write(\"hello, seed\\n\"); }",
        "fn main() { while true { let a = new [int](10000000); } }",
        "fn main() { exit(7); write(\"never\"); }",
        "struct P { a: int } fn main() { let ps = new [P](1); let x = ps[0].a; }",
        "fn f(x: int) -> int { if x > 0 { return 1; } } fn main() { let y = f(0); }",
        "fn main() { let x = int(1.0 / 0.0); let y = byte(255); let z = float('a'); }",
        "fn main() { let f = 0.5; let g = -f; let b = !true || 1.5 >= f && 'a' < 'b'; let s = sqrt(2.0); let n = bits(s) >> 3 ^ 5 & 0xff | 1 << 2; let u = single(unbits(n)); }",
        "struct A { x: int, b: [byte], c: A } fn main() { let a = A { x: 1, b: \"q\" }; a.c = a; a.c.c.x = 2; push(a.b, 'r'); let k = a.b.len % 3; }",
    ]
    .map(str::to_string)
    .to_vec();
    for body in [
        "fn fib(n: int) -> int { if n < 2 { return n; } return fib(n - 1) + fib(n - 2); } fn main() { let i = 0; while i < 10 { write(show(fib(i))); i = i + 1; if i == 7 { continue; } if i > 8 { break; } } }",
        "struct Count { byte: byte, n: int } fn main() { let text = read(); let counts = new [Count](0); push(counts, Count { byte: text[0], n: 1 }); write(show(counts[0].n)); }",
        "fn main() { let s = 0.0; let i = 1; while i <= 100 { s = s + 1.0 / float(i * i); i = i + 1; } write(show(int(s * 1000000.0))); write(show(-7 / 2)); write(show(-7 % 2)); }",
    ] {
        out.push([SHOW, body].concat());
    }
    out.push(S1.to_string());
    out
}

#[test]
fn s1_writes_what_s0_writes() {
    let s1 = compile(S1).expect("s0 compiles s1");
    for src in programs().iter().take(11) {
        let want = compile(src).expect("s0 compiles it");
        let got = by_s1(&s1, src).unwrap_or_else(|e| panic!("s1 refused {src}: {e:?}"));
        assert!(
            got == want,
            "s1 wrote {} bytes where s0 wrote {}, first apart at {:?}: {src}",
            got.len(),
            want.len(),
            got.iter().zip(&want).position(|(a, b)| a != b)
        );
    }
}

#[test]
fn s1_finds_the_faults_s0_finds() {
    let s1 = compile(S1).expect("s0 compiles s1");
    let bad = [
        "fn main() { let x = y; }",
        "fn main() { let x: int = 1.5; }",
        "fn main() { write(5); }",
        "fn main() { break; }",
        "fn f() {} fn f() {}",
        "fn g() {}",
        "fn main() { let x = 1 +; }",
        "fn main() { let s = \"open; }",
        "struct A { x: int } fn main() { let a = A { y: 1 }; }",
        "fn main() { let x = 1 + 2.0; }",
        "fn main() { let x = 1.0e24; }",
        "fn main() { let x = 0x; }",
        "fn main() { let x = 99999999999999999999; }",
        "fn main() { let c = 'ab'; }",
        "fn main() { let c = '\\q'; }",
        "fn main() { let c = #; }",
        "struct A { x: int } struct A { y: int }",
        "struct A { x: int, x: int } fn main() {}",
        "fn main() { let a: Nope = 1; }",
        "fn main() { let x = main(); }",
        "fn main() { 1 = 2; }",
        "fn main() { let x = 5; let y = x[0]; }",
        "fn main() { let x = 5; let y = x.q; }",
        "struct A { x: int } fn main() { let a = A { x: 1, x: 2 }; }",
        "fn main() { let x = true + false; }",
        "fn main() { let x = read(1); }",
        "fn main() { let x = sqrt(1); }",
        "fn main() { let x = nope(1); }",
        "fn main(x: int) {}",
        "fn push() {} fn main() {}",
    ];
    for src in bad {
        let e = compile(src).expect_err(src);
        assert_eq!(by_s1(&s1, src), Err((e.code, e.at)), "{src}: s0 says {e}");
    }
}

#[test]
fn s1_builds_itself() {
    // s0 builds s1; s1 builds itself; the same bytes.
    let s1 = compile(S1).expect("s0 compiles s1");
    let s2 = by_s1(&s1, S1).expect("s1 compiles itself");
    assert!(
        s2 == s1,
        "s1 built itself into {} bytes, s0 built it into {}, first apart at {:?}",
        s2.len(),
        s1.len(),
        s2.iter().zip(&s1).position(|(a, b)| a != b)
    );
    // And what it built builds it again, the same.
    assert!(by_s1(&s2, S1).expect("s2 compiles s1") == s2);
}

/// A build is a receipt anyone can check: the same source gives the same module and costs the same
/// fuel, on any device, however fast; so work a device did for others is counted in fuel, and a
/// stranger's claim of it is checked by doing it again.
#[test]
fn a_build_costs_the_same_fuel_everywhere() {
    let s1 = compile(S1).expect("s0 compiles s1");
    let a = run(&s1, S1.as_bytes(), 20_000_000_000).expect("s1 runs");
    let b = run(&s1, S1.as_bytes(), 20_000_000_000).expect("s1 runs");
    assert_eq!((a.code, a.fuel), (b.code, b.fuel));
    assert!(a.out == s1 && a.fuel > 1_000_000, "{} fuel", a.fuel);
    println!("s1 builds itself in {} fuel", a.fuel);
    // Given less than it takes, it stops, and says so: no build is half made.
    assert_eq!(run(&s1, S1.as_bytes(), a.fuel - 1), Err(Trap::Fuel));
    assert_eq!(run(&s1, S1.as_bytes(), a.fuel).map(|r| r.fuel), Ok(a.fuel));
}

/// The node in the seed: `node.seed` (its counts, its weave, its main) and `recall.seed` after
/// it, one program.
const NODE: &str = concat!(include_str!("../node.seed"), include_str!("../recall.seed"));

/// The texts as `node.seed` reads them: a count, then each one's length and bytes.
fn texts(all: &[&[u8]], out: &mut Vec<u8>) {
    out.extend((all.len() as u32).to_le_bytes());
    for t in all {
        out.extend((t.len() as u32).to_le_bytes());
        out.extend_from_slice(t);
    }
}

/// What the loom's node in Rust makes of the same texts, reading by `rows` rows (1: its counts';
/// 2: its counts' and its recall's, as `loom::Node` keeping no card reads its windows): the bits
/// its weave spends on the judged ones, and its digest.
fn by_rust(rows: usize, learn: &[&[u8]], judge: &[&[u8]]) -> (u64, u64) {
    let tokens = |t: &[u8]| -> Vec<u32> {
        std::iter::once(256).chain(t.iter().map(|&b| u32::from(b))).collect()
    };
    let least = 1e-9f32;
    let mut counts = tiny::Ngram::new(7, 257);
    learn.iter().for_each(|t| counts.count(&tokens(t)));
    let held = std::rc::Rc::new(recall::Held::new(learn));
    let mut recall = (rows == 2).then(|| recall::Recall::new(held));
    let (mut wv, mut bits, mut row) = (weave::Weave::new(rows), 0.0, vec![0f32; rows * 257]);
    for t in judge {
        let w = tokens(t);
        for j in 1..w.len() {
            counts.spread(&w[..j], &mut row[..257]);
            row[..257].iter_mut().for_each(|p| *p = p.max(least));
            if let Some(r) = recall.as_mut() {
                let p = r.chances();
                row[257..513].iter_mut().zip(p).for_each(|(o, p)| *o = (*p as f32).max(least));
                row[513] = least;
            }
            wv.chances(weave::Rows::dense(&row));
            bits += wv.came(w[j] as u8);
            if let Some(r) = recall.as_mut() {
                r.came(w[j] as u8);
            }
        }
        wv.end();
        if let Some(r) = recall.as_mut() {
            r.end();
        }
    }
    (bits.to_bits(), wv.digest())
}

/// The node in the seed, run on the machine, against the node in Rust: the same bits and digest.
fn node_reads_as_rust(rows: usize, learn: &[&[u8]], judge: &[&[u8]]) {
    let mut input = (rows as u32).to_le_bytes().to_vec();
    texts(learn, &mut input);
    texts(judge, &mut input);
    let node = compile(NODE).unwrap_or_else(|e| panic!("{e} at {:?}", e.place(NODE)));
    let got = run(&node, &input, 40_000_000_000).expect("the node runs");
    let (bits, digest) = by_rust(rows, learn, judge);
    let want = format!("bits {} digest {}\n", bits as i64, digest as i64);
    assert_eq!(String::from_utf8_lossy(&got.out), want);
    assert_eq!(got.code, 0);
    let bytes: usize = judge.iter().map(|t| t.len()).sum();
    println!(
        "{} rows: {} fuel; {:.2} bits a byte",
        rows,
        got.fuel,
        f64::from_bits(bits) / bytes as f64
    );
}

#[test]
fn the_node_in_the_seed_reads_as_the_node_in_rust() {
    let tape = include_bytes!("../../../web/tape/seed.txt");
    let chunks: Vec<&[u8]> = tape.chunks(700).collect();
    // Past 2,000 bytes judged, so the weights' going home is held to Rust's too.
    node_reads_as_rust(1, &chunks[..40], &chunks[40..43]);
}

#[test]
fn the_node_with_its_recall_reads_as_the_node_in_rust() {
    let tape = include_bytes!("../../../web/tape/seed.txt");
    let chunks: Vec<&[u8]> = tape.chunks(700).collect();
    // Held small, for the machine: the recall reads all it holds again before it reads.
    node_reads_as_rust(2, &chunks[..3], &chunks[3..4]);
}
