//! The machine's own tests: modules written by hand, byte for byte, such as no compiler of the
//! seed writes. A module that is not well made is refused with a reason, never run wrong and
//! never a panic; and fuel counts the bytes a run moves and clears, not only its instructions.

use super::*;
use crate::wasm::{bytes, section, sleb, uleb};

const I32: u8 = 0x7f;
const I64: u8 = 0x7e;

/// A module written by hand: what each of its sections says.
#[derive(Clone)]
struct Asm {
    /// Each type's parameters and results.
    types: Vec<(Vec<u8>, Vec<u8>)>,
    /// Each import's name, of WASI's, and its type.
    imports: Vec<(&'static str, u32)>,
    /// Each function's type, how many locals it has (each an i64) and its code, to which its
    /// last `end` is added.
    funcs: Vec<(u32, u32, Vec<u8>)>,
    /// The pages memory begins with, and the most it says it may grow to.
    pages: u32,
    most: Option<u32>,
    /// Which function `_start` is.
    start: u32,
}

/// The types every such module has: WASI's two, then none to none, none to an i64, an i64 to
/// none.
const RW: u32 = 0;
const EXIT: u32 = 1;
const NONE: u32 = 2;
const GIVES: u32 = 3;
const TAKES: u32 = 4;
/// Its functions: WASI's three, then its own, of which the first is `_start`.
const FD_WRITE: u8 = 0;
const FD_READ: u8 = 1;
const PROC_EXIT: u8 = 2;
const FIRST: u8 = 3;
const SECOND: u8 = 4;

impl Asm {
    /// A module of these functions with one page of memory.
    fn of(funcs: Vec<(u32, u32, Vec<u8>)>) -> Asm {
        Asm {
            types: vec![
                (vec![I32; 4], vec![I32]),
                (vec![I32], vec![]),
                (vec![], vec![]),
                (vec![], vec![I64]),
                (vec![I64], vec![]),
            ],
            imports: vec![("fd_write", RW), ("fd_read", RW), ("proc_exit", EXIT)],
            funcs,
            pages: 1,
            most: None,
            start: u32::from(FIRST),
        }
    }

    /// A module whose `_start` is `code`.
    fn start(code: Vec<u8>) -> Asm {
        Asm::of(vec![(NONE, 0, code)])
    }

    /// Its sections, each with its number, in wasm's order.
    fn sections(&self) -> Vec<(u8, Vec<u8>)> {
        let mut out = Vec::new();
        let mut b = Vec::new();
        uleb(&mut b, self.types.len() as u64);
        for (p, r) in &self.types {
            b.push(0x60);
            bytes(&mut b, p);
            bytes(&mut b, r);
        }
        out.push((1, b));
        let mut b = Vec::new();
        uleb(&mut b, self.imports.len() as u64);
        for (name, t) in &self.imports {
            bytes(&mut b, b"wasi_snapshot_preview1");
            bytes(&mut b, name.as_bytes());
            b.push(0x00);
            uleb(&mut b, u64::from(*t));
        }
        out.push((2, b));
        let mut b = Vec::new();
        uleb(&mut b, self.funcs.len() as u64);
        self.funcs.iter().for_each(|f| uleb(&mut b, u64::from(f.0)));
        out.push((3, b));
        let mut b = vec![1, u8::from(self.most.is_some())];
        uleb(&mut b, u64::from(self.pages));
        if let Some(most) = self.most {
            uleb(&mut b, u64::from(most));
        }
        out.push((5, b));
        let mut b = vec![1];
        bytes(&mut b, b"_start");
        b.push(0x00);
        uleb(&mut b, u64::from(self.start));
        out.push((7, b));
        let mut b = Vec::new();
        uleb(&mut b, self.funcs.len() as u64);
        for (_, locals, code) in &self.funcs {
            let mut body = vec![1];
            uleb(&mut body, u64::from(*locals));
            body.push(I64);
            body.extend_from_slice(code);
            body.push(0x0b);
            bytes(&mut b, &body);
        }
        out.push((10, b));
        out
    }

    fn wasm(&self) -> Vec<u8> {
        join(&self.sections())
    }
}

/// Sections as a module.
fn join(sections: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"\0asm\x01\0\0\0".to_vec();
    sections.iter().for_each(|(id, body)| section(&mut out, *id, body));
    out
}

/// `i32.const n`.
fn c32(n: i32) -> Vec<u8> {
    let mut out = vec![0x41];
    sleb(&mut out, i64::from(n));
    out
}

/// `i32.store` of `value` at `at`.
fn store(at: i32, value: i32) -> Vec<u8> {
    [c32(at), c32(value), vec![0x36, 0x02, 0x00]].concat()
}

/// A call of `fd_write` or `fd_read` (`which`) on `fd` with `n` vectors at 16, the count said
/// back at 8 and the answer dropped.
fn io(which: u8, fd: i32, n: i32) -> Vec<u8> {
    [c32(fd), c32(16), c32(n), c32(8), vec![0x10, which, 0x1a]].concat()
}

const MUCH: u64 = 1_000_000_000;

fn ran(wasm: &[u8], input: &[u8]) -> Run {
    run(wasm, input, MUCH).unwrap_or_else(|t| panic!("{t:?}"))
}

/// Why the machine refuses `wasm` as a module, which it must.
fn refused(wasm: &[u8]) -> String {
    match run(wasm, b"", MUCH) {
        Err(Trap::Module(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_function_names_a_type_the_module_has() {
    // A function of type 9, where there are five: once a panic, when it was called.
    let why = refused(&Asm::of(vec![(9, 0, vec![])]).wasm());
    assert_eq!(why, "a function of no type");
    // And an import's type likewise; one of another signature than WASI's is no import of its.
    let mut m = Asm::start(vec![]);
    m.imports[0].1 = 9;
    assert_eq!(refused(&m.wasm()), "an import of no type");
    m.imports[0].1 = EXIT;
    assert!(matches!(run(&m.wasm(), b"", MUCH), Err(Trap::Import(_))));
    // `_start` is a function of the module's own, and takes nothing.
    let mut m = Asm::start(vec![]);
    m.start = u32::from(FD_WRITE);
    assert_eq!(refused(&m.wasm()), "no `_start` among the module's own functions");
    m.start = 99;
    assert_eq!(refused(&m.wasm()), "no `_start` among the module's own functions");
    assert_eq!(
        refused(&Asm::of(vec![(TAKES, 0, vec![])]).wasm()),
        "a `_start` that takes or gives a value"
    );
}

#[test]
fn a_function_takes_only_what_it_put_on_the_stack() {
    let short = "a value taken from the stack that its function never put there";
    // `drop`, `i32.eqz` and `local.tee` with nothing there: each once took a 0 and went on.
    for code in [vec![0x1a], vec![0x45, 0x1a], vec![0x22, 0x00]] {
        assert_eq!(refused(&Asm::of(vec![(NONE, 1, code)]).wasm()), short);
    }
    // An `i64.add` with one value of its two.
    assert_eq!(refused(&Asm::start(vec![0x42, 0x01, 0x7c, 0x1a]).wasm()), short);
    // A function called with a value on its caller's stack drops it: once it took its
    // caller's, and the caller went on short of one.
    let caller = vec![0x42, 0x05, 0x10, SECOND, 0x1a];
    let m = Asm::of(vec![(NONE, 0, caller.clone()), (NONE, 0, vec![0x1a])]);
    assert_eq!(refused(&m.wasm()), short);
    // A function that gives an i64 and ends having made none: once its caller's was given.
    let m = Asm::of(vec![(NONE, 0, caller.clone()), (GIVES, 0, vec![])]);
    assert_eq!(refused(&m.wasm()), short);
    let m = Asm::of(vec![(NONE, 0, caller), (GIVES, 0, vec![0x0f])]);
    assert_eq!(refused(&m.wasm()), short);
    // A call whose argument is its caller's caller's: the first function calls the second
    // with an i64 on the stack, and the second calls the third, which takes one, with none.
    let m = Asm::of(vec![
        (NONE, 0, vec![0x42, 0x05, 0x10, SECOND, 0x1a]),
        (NONE, 0, vec![0x10, SECOND + 1]),
        (TAKES, 0, vec![]),
    ]);
    assert_eq!(refused(&m.wasm()), "a call short of arguments");
    // A branch that carries a value out of a block which made none, and WASI's own
    // functions called with too few.
    let m = Asm::start(vec![0x42, 0x05, 0x02, I64, 0x0c, 0x00, 0x0b, 0x1a, 0x1a]);
    assert_eq!(refused(&m.wasm()), short);
    assert_eq!(refused(&Asm::start(vec![0x10, PROC_EXIT]).wasm()), short);
    let two_of_four = [c32(1), c32(16), vec![0x10, FD_WRITE]].concat();
    assert_eq!(refused(&Asm::start(two_of_four).wasm()), short);
    // What is well made still runs: a function's own values, its result, a block's.
    let m = Asm::of(vec![
        (NONE, 0, vec![0x02, I64, 0x10, SECOND, 0x0c, 0x00, 0x0b, 0xa7, 0x10, PROC_EXIT]),
        (GIVES, 0, vec![0x42, 0x03, 0x42, 0x04, 0x7c]),
    ]);
    assert_eq!(ran(&m.wasm(), b"").code, 7);
}

#[test]
fn a_branch_stays_in_its_function() {
    // The first function calls the second inside two blocks, and the second branches one
    // label out, having none of its own. Once that label was its caller's outer block: the
    // second went on in its own code at a place of its caller's (here among its `nop`s) and
    // ended the program with a 9, clean.
    let caller =
        vec![0x02, 0x40, 0x02, 0x40, 0x10, SECOND, 0x0b, 0x0b, 0x41, 0x03, 0x10, PROC_EXIT];
    let rest = [vec![0x01; 8], vec![0x41, 0x09, 0x10, PROC_EXIT]].concat();
    let two = |second: Vec<u8>| Asm::of(vec![(NONE, 0, caller.clone()), (NONE, 0, second)]).wasm();
    assert_eq!(refused(&two([vec![0x0c, 0x01], rest.clone()].concat())), "a branch to no label");
    let if_so = [vec![0x41, 0x01, 0x0d, 0x01], rest].concat();
    assert_eq!(refused(&two(if_so)), "a branch to no label");
    // Refused wherever it stands, also where no run would reach it.
    assert_eq!(refused(&two(vec![0x0f, 0x0c, 0x05])), "a branch to no label");
    // A branch to its function's own label is wasm's way to return, where once it took its
    // caller's inner block: the caller goes on after its call and ends with its own 3.
    assert_eq!(ran(&two(vec![0x0c, 0x00, 0x00]), b"").code, 3);
    assert_eq!(ran(&two(vec![0x02, 0x40, 0x0c, 0x01, 0x0b, 0x00]), b"").code, 3);
    assert_eq!(ran(&two(vec![0x41, 0x01, 0x0d, 0x00, 0x00]), b"").code, 3);
    // And it carries the function's result, leaving what else the function made.
    let m = Asm::of(vec![
        (NONE, 0, vec![0x10, SECOND, 0xa7, 0x10, PROC_EXIT]),
        (GIVES, 0, vec![0x42, 0x09, 0x42, 0x07, 0x0c, 0x00, 0x00]),
    ]);
    assert_eq!(ran(&m.wasm(), b"").code, 7);
}

#[test]
fn code_is_made_sure_of_before_it_runs() {
    let cases: [(&[u8], &str); 14] = [
        // `f32.const`, which the machine does not run: its four bytes were once read as
        // instructions, here as two blocks never ended. It stands after a `return`.
        (&[0x0f, 0x43, 0x02, 0x40, 0x02, 0x40], "an instruction this machine does not run: 0x43"),
        (&[0x0f, 0x11, 0x00, 0x00], "an instruction this machine does not run: 0x11"),
        (&[0x0f, 0xfc, 0x00], "a 0xfc instruction this machine does not run"),
        // A block whose type is the module's type 3, where a value's type or none is known.
        (&[0x02, 0x03, 0x0b], "a block of a type this machine does not run"),
        (&[0x02, 0x40, 0x05, 0x0b], "an else outside an if"),
        (&[0x41, 0x01, 0x04, 0x40, 0x05, 0x05, 0x0b], "an else outside an if"),
        (&[0x02, 0x40], "a block or a function never ended"),
        (&[0x0b, 0x01], "code after its function's end"),
        (&[0x10, 0x63], "a call to no function"),
        (&[0x20, 0x02, 0x1a], "no such local"),
        (&[0x23, 0x00, 0x1a], "no such global"),
        (&[0x3f, 0x01, 0x1a], "no such memory"),
        (&[0x41, 0x00, 0xfc, 0x0a, 0x00, 0x01], "no such memory"),
        (&[0x41, 0x00, 0x28, 0x42, 0x00, 0x1a], "an alignment this machine does not run"),
    ];
    for (code, why) in cases {
        assert_eq!(refused(&Asm::of(vec![(NONE, 2, code.to_vec())]).wasm()), why, "{code:x?}");
    }
    // An `f64.const` of three bytes, where its code ends.
    assert_eq!(refused(&Asm::start(vec![0x44, 1, 2]).wasm()), "it ends too soon");
}

#[test]
fn sections_stand_in_their_order() {
    let m = Asm::start(vec![]);
    assert_eq!(ran(&m.wasm(), b"").code, 0);
    // The functions before their types; the code twice; a section no wasm has.
    let mut s = m.sections();
    s.swap(0, 2);
    assert_eq!(refused(&join(&s)), "a function of no type");
    let mut s = m.sections();
    s.swap(0, 1);
    assert_eq!(refused(&join(&s)), "an import of no type");
    let mut s = m.sections();
    s.push(s[5].clone());
    assert_eq!(refused(&join(&s)), "sections out of their order");
    let mut s = m.sections();
    s.push((13, vec![]));
    assert_eq!(refused(&join(&s)), "a section this machine does not know");
    // Functions with no code; a function to run first, which the machine would not run.
    let mut s = m.sections();
    s.pop();
    assert_eq!(refused(&join(&s)), "as many bodies as functions");
    let mut s = m.sections();
    s.insert(5, (8, vec![FIRST]));
    assert_eq!(refused(&join(&s)), "a start function, which this machine does not run");
    // A custom section may stand anywhere.
    let mut s = m.sections();
    s.insert(0, (0, vec![1, b'a', 7]));
    s.insert(4, (0, vec![1, b'b']));
    s.push((0, vec![1, b'c']));
    assert_eq!(ran(&join(&s), b"").code, 0);
    // A memory that begins past the most it says, or of a kind wasm's first version has not.
    let mut m = Asm::start(vec![]);
    (m.pages, m.most) = (3, Some(2));
    assert_eq!(refused(&m.wasm()), "a memory that begins past its most");
    let mut s = Asm::start(vec![]).sections();
    s[3].1 = vec![1, 0x03, 1, 1];
    assert_eq!(refused(&join(&s)), "a memory this machine does not give");
    // Locals past all count in a dozen bytes, 50,000 and then 2^32 less one (a sum that wraps
    // to 49,999 where it is kept in 32 bits): refused, and none of them made.
    let mut s = Asm::start(vec![]).sections();
    s[5].1 = vec![1, 12, 2, 0xd0, 0x86, 0x03, I64, 0xff, 0xff, 0xff, 0xff, 0x0f, I64, 0x0b];
    assert_eq!(refused(&join(&s)), "too many locals");
}

#[test]
fn no_address_wraps() {
    // Worked out in 64 bits, whatever the device's own are.
    assert_eq!(span(65536, 65532, 4), Ok(65532..65536));
    assert_eq!(span(65536, 65536, 0), Ok(65536..65536));
    assert_eq!(span(65536, 65533, 4), Err(Trap::Memory));
    assert_eq!(span(65536, 0xffff_ffff, 0xffff_ffff), Err(Trap::Memory));
    assert_eq!(span(65536, 0x1_ffff_fffe, 8), Err(Trap::Memory));
    assert_eq!(span(65536, u64::MAX, 2), Err(Trap::Memory));
    assert_eq!(span(usize::MAX, u64::MAX, 1), Err(Trap::Memory));
    let trap = |code: Vec<u8>| run(&Asm::start(code).wasm(), b"", MUCH).map(|r| r.code);
    // A load and a store at the last address and the greatest offset: 2^33 less 2.
    let far = [0x28, 0x02, 0xff, 0xff, 0xff, 0xff, 0x0f];
    assert_eq!(trap([c32(-1), far.to_vec(), vec![0x1a]].concat()), Err(Trap::Memory));
    let far = [0x37, 0x03, 0xff, 0xff, 0xff, 0xff, 0x0f];
    assert_eq!(trap([c32(-1), vec![0x42, 0x00], far.to_vec()].concat()), Err(Trap::Memory));
    // The last four bytes of memory are read; the four a byte on are not.
    assert_eq!(trap([c32(65532), vec![0x28, 0x02, 0x00, 0x1a]].concat()), Ok(0));
    assert_eq!(trap([c32(65533), vec![0x28, 0x02, 0x00, 0x1a]].concat()), Err(Trap::Memory));
    // A copy and a fill of 4 GiB less a byte, and ones that begin at the last address.
    let (copy, fill) = (vec![0xfc, 0x0a, 0x00, 0x00], vec![0xfc, 0x0b, 0x00]);
    for (to, from, n) in [(0, 0, -1), (-1, 0, 2), (0, -1, 2), (-1, -1, -1), (65535, 0, 2)] {
        assert_eq!(trap([c32(to), c32(from), c32(n), copy.clone()].concat()), Err(Trap::Memory));
    }
    for (to, n) in [(0, -1), (-1, 2), (-1, -1), (65535, 2)] {
        assert_eq!(trap([c32(to), c32(0), c32(n), fill.clone()].concat()), Err(Trap::Memory));
    }
    // To the last byte, both run.
    assert_eq!(trap([c32(65535), c32(0), c32(1), copy].concat()), Ok(0));
    assert_eq!(trap([c32(0), c32(7), c32(65536), fill].concat()), Ok(0));
    // WASI's vectors: at the last address; of bytes at the last address, 4 GiB of them; the
    // count said back at the last address; and more vectors than memory holds.
    for which in [FD_WRITE, FD_READ] {
        let fd = i32::from(which == FD_WRITE);
        let call = |vectors: i32, n: i32, done: i32| {
            [c32(fd), c32(vectors), c32(n), c32(done), vec![0x10, which, 0x1a]].concat()
        };
        assert_eq!(trap(call(-1, 1, 8)), Err(Trap::Memory));
        assert_eq!(trap(call(-4, 1, 8)), Err(Trap::Memory));
        assert_eq!(trap(call(16, 1, -1)), Err(Trap::Memory));
        assert_eq!(trap(call(16, -1, 8)), Err(Trap::Memory));
        let at_the_end = [store(16, -16), store(20, -1), call(16, 1, 8)].concat();
        let got = run(&Asm::start(at_the_end).wasm(), &[7; 64], MUCH).map(|r| r.code);
        assert_eq!(got, Err(Trap::Memory));
    }
}

/// The fuel a run of `_start` as `code` costs, in one page of memory.
fn fuel(code: Vec<u8>) -> u64 {
    ran(&Asm::start(code).wasm(), b"").fuel
}

#[test]
fn a_copy_and_a_fill_cost_their_length() {
    let copy = |n: i32| fuel([c32(32768), c32(0), c32(n), vec![0xfc, 0x0a, 0x00, 0x00]].concat());
    let fill = |n: i32| fuel([c32(0), c32(7), c32(n), vec![0xfc, 0x0b, 0x00]].concat());
    // Its page, five instructions (the function's end is one), and a unit for every 8 bytes
    // begun.
    assert_eq!(copy(0), PAGE_FUEL + 5);
    let both: [&dyn Fn(i32) -> u64; 2] = [&copy, &fill];
    for cost in both {
        assert_eq!(cost(1), cost(0) + 1);
        assert_eq!(cost(8), cost(0) + 1);
        assert_eq!(cost(9), cost(0) + 2);
        assert_eq!(cost(32768), cost(0) + 4096);
        // A thousand times the bytes cost a thousand times as much, where once they cost the
        // same.
        assert!(cost(32000) - cost(0) >= 1000 * (cost(32) - cost(0)));
    }
    // The bytes are paid for or they do not move: with a unit too few the run stops.
    let m = Asm::start([c32(32768), c32(0), c32(32768), vec![0xfc, 0x0a, 0x00, 0x00]].concat());
    let all = copy(32768);
    assert_eq!(run(&m.wasm(), b"", all).map(|r| r.fuel), Ok(all));
    assert_eq!(run(&m.wasm(), b"", all - 1), Err(Trap::Fuel));
    assert_eq!(run(&m.wasm(), b"", all - 4096), Err(Trap::Fuel));
}

#[test]
fn little_fuel_moves_few_bytes() {
    // 64 MiB of memory, and half of it copied onto the other half, or all of it filled.
    let half = 32 << 20;
    let copy = [c32(half), c32(0), c32(half), vec![0xfc, 0x0a, 0x00, 0x00]].concat();
    let fill = [c32(0), c32(7), c32(2 * half), vec![0xfc, 0x0b, 0x00]].concat();
    let memory = 1024 * PAGE_FUEL;
    for (code, moved) in [(copy, half as u64 / 8), (fill, half as u64 / 4)] {
        let mut once = Asm::start(code.clone());
        once.pages = 1024;
        let once = once.wasm();
        // The memory itself is not had for little: 8 bytes a unit, as it is cleared.
        assert_eq!(run(&once, b"", 1000), Err(Trap::Fuel));
        assert_eq!(run(&once, b"", memory - 1), Err(Trap::Fuel));
        // Nor are its bytes moved for little: the memory paid for and a thousand units more
        // were once enough, the five instructions costing five.
        assert_eq!(run(&once, b"", memory + 1000), Err(Trap::Fuel));
        assert_eq!(run(&once, b"", memory + 5 + moved - 1), Err(Trap::Fuel));
        assert_eq!(run(&once, b"", memory + 5 + moved).map(|r| r.fuel), Ok(memory + 5 + moved));
        // And for ever, in a loop: a million units were once 200,000 turns of it and 6 TiB
        // moved. Now they are not one turn.
        let mut ever = Asm::start([vec![0x03, 0x40], code, vec![0x0c, 0x00, 0x0b]].concat());
        ever.pages = 1024;
        assert_eq!(run(&ever.wasm(), b"", memory + 1_000_000), Err(Trap::Fuel));
    }
}

#[test]
fn memory_costs_its_pages() {
    // `memory.grow` by `n` pages, its answer the exit code.
    let grow = |n: i32, most: Option<u32>| {
        let mut m = Asm::start([c32(n), vec![0x40, 0x00, 0x10, PROC_EXIT]].concat());
        m.most = most;
        ran(&m.wasm(), b"")
    };
    // The page it begins with, three instructions, and 8,192 units for each page it grows by.
    let none = grow(0, None);
    assert_eq!((none.code, none.fuel), (1, PAGE_FUEL + 3));
    for n in [1, 2, 100] {
        let r = grow(n, None);
        assert_eq!((r.code, r.fuel), (1, none.fuel + n as u64 * PAGE_FUEL));
    }
    // Past the most the machine gives, or the most the module says, it does not grow, and
    // what did not grow costs nothing.
    for (n, most) in [(4096, None), (-1, None), (2, Some(2)), (5000, Some(u32::MAX))] {
        let r = grow(n, most);
        assert_eq!((r.code, r.fuel), (-1, none.fuel), "{n} {most:?}");
    }
    assert_eq!(grow(1, Some(2)).code, 1);
    // Not paid for, it is not made.
    let m = Asm::start([c32(100), vec![0x40, 0x00, 0x10, PROC_EXIT]].concat()).wasm();
    assert_eq!(run(&m, b"", none.fuel + 100 * PAGE_FUEL - 1), Err(Trap::Fuel));
    // The pages a module begins with cost what pages grown do.
    let mut m = Asm::start(vec![]);
    m.pages = 300;
    assert_eq!(ran(&m.wasm(), b"").fuel, 300 * PAGE_FUEL + 1);
    assert_eq!(run(&m.wasm(), b"", 300 * PAGE_FUEL), Err(Trap::Fuel));
    m.pages = PAGES + 1;
    assert_eq!(run(&m.wasm(), b"", MUCH), Err(Trap::Memory));
    // A module with no memory has none to grow, and none to read.
    let none = |code: Vec<u8>| {
        let mut s = Asm::start(code).sections();
        s.remove(3);
        run(&join(&s), b"", MUCH).map(|r| (r.code, r.fuel))
    };
    assert_eq!(none([c32(1), vec![0x40, 0x00, 0x10, PROC_EXIT]].concat()), Ok((-1, 3)));
    assert_eq!(none([c32(0), vec![0x2d, 0x00, 0x00, 0x1a]].concat()), Err(Trap::Memory));
}

#[test]
fn a_call_costs_the_locals_it_clears() {
    // `_start` calls a function of `n` locals a hundred times.
    let calls = |n: u32| {
        // loop; call; i64.const 1; local.get 0; i64.add; local.tee 0; i64.const 100;
        // i64.lt_s; br_if 0; end.
        let turn = [0x10, SECOND, 0x42, 0x01, 0x20, 0x00, 0x7c, 0x22, 0x00, 0x42, 0xe4, 0x00];
        let code = [vec![0x03, 0x40], turn.to_vec(), vec![0x53, 0x0d, 0x00, 0x0b]].concat();
        Asm::of(vec![(NONE, 1, code), (NONE, n, vec![])])
    };
    let cost = |n: u32| ran(&calls(n).wasm(), b"").fuel;
    assert_eq!(cost(1), cost(0) + 100);
    assert_eq!(cost(50_000), cost(0) + 5_000_000);
    assert_eq!(run(&calls(50_000).wasm(), b"", cost(0) + 4_999_999), Err(Trap::Fuel));
    // `_start`'s own are paid for as any call's: a page, its local, its end.
    assert_eq!(ran(&Asm::of(vec![(NONE, 1, vec![])]).wasm(), b"").fuel, PAGE_FUEL + 2);
    assert_eq!(ran(&Asm::of(vec![(NONE, 1000, vec![])]).wasm(), b"").fuel, PAGE_FUEL + 1001);
    assert_eq!(refused(&calls(50_001).wasm()), "too many locals");
}

#[test]
fn writing_and_reading_cost_their_bytes() {
    // One vector of `n` bytes at 1024, written to standard output.
    let write = |n: i32| Asm::start([store(16, 1024), store(20, n), io(FD_WRITE, 1, 1)].concat());
    // The page, 13 instructions, a unit for the vector, and a unit for every 8 bytes begun.
    let none = ran(&write(0).wasm(), b"");
    assert_eq!((none.out.len(), none.fuel), (0, PAGE_FUEL + 13 + 1));
    for (n, units) in [(1, 1), (8, 1), (9, 2), (60_000, 7500)] {
        let r = ran(&write(n).wasm(), b"");
        assert_eq!((r.out.len(), r.fuel), (n as usize, none.fuel + units), "{n} bytes");
    }
    // With a unit too few the run stops, and nothing of it is given back.
    let m = write(60_000).wasm();
    assert_eq!(run(&m, b"", none.fuel + 7499), Err(Trap::Fuel));
    assert_eq!(run(&m, b"", none.fuel + 7500).map(|r| r.out.len()), Ok(60_000));
    // Standard error costs the same, and a descriptor the machine has not costs no bytes.
    let to = |fd: i32| {
        let m = Asm::start([store(16, 1024), store(20, 800), io(FD_WRITE, fd, 1)].concat());
        ran(&m.wasm(), b"")
    };
    assert_eq!((to(2).err.len(), to(2).fuel), (800, none.fuel + 100));
    assert_eq!((to(5).out.len(), to(5).err.len(), to(5).fuel), (0, 0, none.fuel - 1));

    // Reading costs what is read, not what was asked for: 60,000 asked, 5,000 there.
    let read = Asm::start([store(16, 1024), store(20, 60_000), io(FD_READ, 0, 1)].concat());
    let r = ran(&read.wasm(), &[9; 5000]);
    assert_eq!(r.fuel, none.fuel + 625);
    assert_eq!(ran(&read.wasm(), b"").fuel, none.fuel);
    assert_eq!(run(&read.wasm(), &[9; 5000], none.fuel + 624), Err(Trap::Fuel));

    // Every vector costs a unit, an empty one too: 4,000 of them (memory is zeros) are not
    // had for the one unit of their call.
    let many = Asm::start(io(FD_WRITE, 1, 4000));
    let r = ran(&many.wasm(), b"");
    assert_eq!((r.out.len(), r.fuel), (0, PAGE_FUEL + 7 + 4000));
    assert_eq!(run(&many.wasm(), b"", r.fuel - 1), Err(Trap::Fuel));
    // Two vectors, the second not paid for: the run stops, the first not given back.
    let two = [store(16, 1024), store(20, 80), store(24, 2048), store(28, 80)].concat();
    let two = Asm::start([two, io(FD_WRITE, 1, 2)].concat());
    let r = ran(&two.wasm(), b"");
    assert_eq!((r.out.len(), r.fuel), (160, PAGE_FUEL + 19 + 2 + 20));
    assert_eq!(run(&two.wasm(), b"", r.fuel - 1), Err(Trap::Fuel));
}

#[test]
fn the_same_run_costs_the_same() {
    // A run is a receipt: the same module and input, the same fuel, and with a unit less it
    // stops. Here by hand what the seed's own tests hold of the seed's compiler.
    let m = [store(16, 1024), store(20, 3000), io(FD_READ, 0, 1), io(FD_WRITE, 1, 1)].concat();
    let m = Asm::start(m).wasm();
    let (a, b) = (ran(&m, &[b'x'; 3000]), ran(&m, &[b'x'; 3000]));
    assert_eq!(a, b);
    assert_eq!(a.out, vec![b'x'; 3000]);
    assert_eq!(run(&m, &[b'x'; 3000], a.fuel - 1), Err(Trap::Fuel));
    // Less input is less work.
    assert_eq!(ran(&m, &[b'x'; 1000]).fuel, a.fuel - 250);
}

/// The next of a row of numbers that look drawn and are the same on every run (xorshift).
fn next(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x
}

#[test]
fn no_module_makes_the_machine_panic() {
    // Three modules: the seed's compiler as the seed compiles it, a program of the seed's that
    // reads, grows an array and writes, and one written by hand that copies, fills, grows and
    // writes. Each is tried thousands of times with one to three of its bytes changed, put in
    // or taken out (the same changes on every run; `SEED_TURNS` asks for more of them), on
    // little fuel. Whatever comes of a module is an end or a reason; a panic fails the test.
    let reads = "fn main() { let t = read(); let a = new [int](0); let i = 0;
        while i < t.len { push(a, int(t[i])); i = i + 1; } write(t); }";
    let by_hand = [
        vec![0x02, 0x40, 0x03, 0x40],
        [c32(4096), c32(0), c32(2048), vec![0xfc, 0x0a, 0x00, 0x00]].concat(),
        [c32(0), c32(7), c32(4096), vec![0xfc, 0x0b, 0x00]].concat(),
        [c32(1), vec![0x40, 0x00, 0x1a]].concat(),
        [store(16, 1024), store(20, 64), io(FD_WRITE, 1, 1)].concat(),
        vec![0x10, SECOND, 0x50, 0x0d, 0x00, 0x0b, 0x0b],
    ];
    let by_hand = Asm::of(vec![
        (NONE, 3, by_hand.concat()),
        (GIVES, 2, vec![0x20, 0x00, 0x42, 0x01, 0x7c, 0x22, 0x01]),
    ]);
    let whole = [
        crate::compile(include_str!("../../seed.seed")).expect("the seed's compiler"),
        crate::compile(reads).expect("a program"),
        by_hand.wasm(),
    ];
    whole.iter().for_each(|m| assert!(run(m, b"fn main() {}", 2_000_000).is_ok()));
    // Bytes that mean much to a module: ends, branches, calls, the numbers at the edges.
    let telling =
        [0x00, 0x01, 0x05, 0x0b, 0x0c, 0x0d, 0x0f, 0x10, 0x20, 0x40, 0x7f, 0x80, 0xfc, 0xff];
    let turns = std::env::var("SEED_TURNS").ok().and_then(|t| t.parse().ok()).unwrap_or(6000);
    let mut x = 0x9e37_79b9_7f4a_7c15;
    let (mut ended, mut refused, mut stopped) = (0, 0, 0);
    for turn in 0..turns {
        let mut m = whole[turn % whole.len()].clone();
        for _ in 0..1 + next(&mut x) % 3 {
            let at = (next(&mut x) % m.len() as u64) as usize;
            match next(&mut x) % 8 {
                0..=2 => m[at] = next(&mut x) as u8,
                3..=5 => m[at] = telling[(next(&mut x) % telling.len() as u64) as usize],
                6 => m.insert(at, next(&mut x) as u8),
                _ => _ = m.remove(at),
            }
        }
        match run(&m, b"fn main() {}", 200_000) {
            Ok(_) => ended += 1,
            Err(Trap::Module(_) | Trap::Import(_)) => refused += 1,
            Err(_) => stopped += 1,
        }
    }
    println!("of {turns} changed modules {ended} ended, {refused} were refused, {stopped} stopped");
    // (All three come of it, or the changes are no trial of the machine.)
    assert!(ended > 0 && refused > 0 && stopped > 0, "{ended} ended, {refused}, {stopped}");
}
