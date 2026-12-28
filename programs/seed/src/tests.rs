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
