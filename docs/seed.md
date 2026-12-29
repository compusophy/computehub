# The seed: a colony that can build itself (2026-12-28)

Step 4 of the plan (DESIGN.md, "What is next"). A swarm runs without its maker, so what it runs must
one day be made by it too. Not the desktop: the loom's node, and a compiler small enough for one
reader to hold whole (Wirth's Oberon compiler is 2,873 lines and builds itself in seconds), written
in a language that compiler compiles, with nothing depended on.

## What decided it

- **No optimizer costs 8.4 times; the lightest costs 1.14.** The node with its recall, natively on
  the old laptop: 199 µs a byte as it ships, 1,680 built by rustc with no optimizer, 227 with its
  lightest level. Most of the 8.4 is rustc keeping every value in memory when it does not optimize.
- **So the seed compiles to wasm first.** A wasm function's locals are values the engine keeps in
  registers: every browser compiles wasm again, and allocates registers, folds and inlines as it
  does. A compiler that keeps each variable in a local, and nothing in memory that need not be,
  gets most of what an optimizer gives from the engine that runs it. A second backend, x86-64, comes
  for the computer that is only a node (docs/node-os.md), after the first is proved.
- **The same bytes everywhere is already true of the OS** (tools/same): this PC's build and
  Vercel's agree in all 31 files. The seed keeps that from the first line: no clock, no hash order,
  no machine's path in what it writes; the same source gives the same module on every device.

## The language, v0

Small, so that the compiler is small; plain to anyone who reads Rust or C; and enough for the two
programs it must hold: its own compiler, and the node.

```text
struct Tok { kind: int, at: int, len: int }

fn digits(n: int) -> int {
    let d = 1;
    while n >= 10 {
        n = n / 10;
        d = d + 1;
    }
    return d;
}

fn main() {
    let text = read();
    let toks = new [Tok](0);
    push(toks, Tok { kind: 1, at: 0, len: text.len });
    if digits(toks[0].len) > 3 {
        write("a long text\n");
    }
}
```

- **Types:** `int` (64 bits, wrapping), `float` (64-bit IEEE), `byte`, `bool`, arrays `[T]` that
  grow (`push`), and structs, which are always reached by reference. No generics, traits, closures
  or modules in v0.
- **Statements:** `let`, assignment (to a local, an element, a field), `if`/`else`, `while`,
  `break`, `continue`, `return`.
- **Built in:** `read()` (all of standard input as `[byte]`), `write(bytes)`, `exit(code)`,
  `push(array, value)` (the value made first, then its place), `a.len`, `new [T](n)` (n zeros),
  the conversions `int(x)`, `float(x)`, `byte(x)`, `bits(x)` (a float's 64 bits), `unbits(n)` (the
  float of 64 bits), `single(x)` (rounded to a 32-bit float and back) and `sqrt(x)`. A
  string literal is a `[byte]`; a whole number may be written in hex (`0x7f`, any 64 bits).
- **A float literal is read exactly**: its digits as one whole number up to 2^53, times or over ten
  to at most 22, which one IEEE operation rounds once. Every compiler of the seed reads it by that
  arithmetic and nothing else, so to the same bits; one written past that is refused.
- **Every failure is coded** (the constitution's rule 7): an index out of bounds, a division by
  zero, a float that does not fit an int, memory exhausted and fuel spent each stop the program
  with its own code; nothing goes on wrong but clean.

The memory is one heap that only grows: the compiler is a run that ends. The node runs for days,
so arenas it can reset come with it, not before. Until then a program makes its working room once
and uses it again: the node in the seed, making three arrays for each byte it read, took 5.4
seconds where making them once takes 1.2, for V8 grew its memory thousands of times.

## What it is for

The colony is meant to be a cooperative: devices give compute, and earn the use of its models by
what they gave. That needs two things no market supplies by itself. Work must have a measure that
does not depend on the hardware that did it, and a device's claim to have done it must be cheap for
any other to check. The seed gives both. Its builds are the same bytes on every device, and the
machine counts every instruction a program runs and the bytes it moves, the same count everywhere. The models it is for are
the loom's: any device at any size adds what only it knows, and they share predictions, never
weights.

## The road

1. **s0, the bootstrap compiler, in Rust** (`programs/seed`): seed source to a wasm module that
   imports WASI's `fd_read`, `fd_write` and `proc_exit` and exports `_start`, so it runs as a
   program in compusophyOS and under any WASI runtime. Written as the seed compiler will be (flat
   arrays and indices, no trees of boxes), so that s1 is a translation, not a redesign.
2. **The machine** (`seed::machine`): a small wasm interpreter, enough for what s0 writes, with fuel.
   It runs the tests natively, checks a stranger's build later, and is the first piece of the wasm
   engine the bare node needs to run `/bin` programs (docs/node-os.md, "compusophyOS on the metal").
3. **s1, the compiler in seed**, compiled by s0. The proof: s1 compiled by s0 compiles its own source
   into s2, s2 compiles it into s3, and s2 and s3 are the same bytes; and s0 and s1 write the same
   module for every test program.
4. **The node in seed**, beginning with what its figure is made of (counts, the weave's
   arithmetic, `fx`), held to the Rust node's figure to the last bit.
5. **Speed, measured where it runs**: the node from seed against the node from rustc, in a tab
   (begun: 1.85 times, below).
6. **A build a stranger can check**: the seed's own build of the node, run on two devices, the same
   bytes; then the colony may take builds from devices it does not know.

## Where it stands

- **2026-12-28: s0 and the machine.** `seed::compile` reads the language above whole and writes a
  module of a few kilobytes (the runtime is 10 small functions: the heap, arrays, bounds, reading,
  writing, the coded failures). `seed::machine::run` runs it with fuel. The tests compile and run
  programs that print, loop, call themselves, count the bytes of their input in arrays of structs,
  grow an array to 100,000 bytes as they read, work in floats, and end with each of the ten
  failure codes; every module they write runs the same under V8 (Node's WASI), output and exit
  code byte for byte.
- **The first speed figure**, a sieve of the primes to 20 million and a sum of 20 million floats,
  in V8 on compusophy's PC, the best of seven runs each, taken in turn: rustc optimized 274 ms;
  **the seed, which optimizes nothing, 350 ms (1.28 times)**; rustc not optimizing 754 ms (2.75
  times). The engine does what an optimizer would, where every value is a local. With the bounds
  check called as a function for every element, the seed took 375 ms; it is written in place now.
- **2026-12-28: s1, the compiler in the seed itself** (`programs/seed/seed.seed`, 2,040 lines).
  s0 builds it into a module of 39,740 bytes; that module, given its own source, writes the same
  39,740 bytes, and what it writes does so again: the seed compiles itself. It does so in the
  machine and in V8 alike (in V8, 15 to 20 ms for its 55 KB of source). It writes what s0 writes for
  every test program, byte for byte, and finds the same fault at the same byte in each of 30
  faulty ones. Three things came into the language for it: whole numbers in hex, `bits`, and float
  literals read exactly; and `push` now makes the value before its place.
- **A build is a receipt.** s1 builds itself in 62,780,734 units of fuel, the same on every run
  and every device; given one less it stops, and nothing is half built. So work a device does for
  the colony (a build, a run) has a measure no machine's speed changes, and a stranger's claim to
  have done it is checked by doing it again and getting the same bytes for the same fuel: what a
  cooperative where devices earn by the compute they give would count, and how it would trust it.
  On 2026-12-29 the figure became 66,416,619, the module as it was: fuel now counts the bytes a
  run moves and clears beside its instructions, a unit for every 8 (a copy, a fill, memory as it
  is made, the locals a call clears, what is read and written), for a unit once moved a copy of
  any length as readily as it added two numbers.
- **2026-12-28: the node in the seed begins** (`programs/seed/node.seed`, 787 lines): its counts
  (what followed each context of up to six tokens, Witten-Bell down the orders, in 32-bit floats
  as the Rust's are) and its weave (each row's logarithm over its floor, woven by weights learned
  as it reads: the floors, the constants, the curvature, the second-order step, the sum row's
  weights, the digest), with the weave's own `ln` and `exp`. Given the same texts it spends the
  same bits as the Rust (tiny's counts, the weave crate) and ends with the same digest, to the last
  bit: in the machine (the test: 2,100 bytes judged, past the 2,000 after which the weights go
  home) and in V8 (14,000 bytes judged after 280 KB learned). In V8, the best of seven: the Rust,
  optimized, 1,272 ms; **the seed 1,295 ms**. Its counts are a hash table where Rust's are a B-tree;
  the weave's arithmetic is the same, operation for operation. For it a struct's field is made
  sure of in place, as an element was, not by a call: the runtime lost the function for it, s0 and
  s1 alike, and `unbits` (the float of 64 bits) and `single` (rounded to 32 bits and back, what
  arithmetic in 32-bit floats keeps) came into the language.
- **2026-12-28: the whole node in the seed.** `programs/seed/recall.seed` (2,167 lines), joined
  after `node.seed` (833 lines), one program and a module of 72 KB. The recall came over whole:
  the index of all held text, each place sorted by what stands before it; the stretch after every
  run found by binary search; the tables of what a run cannot see; the 34 sights; the reading of
  what is held again before it reads; and the product of rows whose weights are learned by
  AdaGrad and kept in 32-bit floats. The node reads by its counts' row and its recall's through
  its weave, as the loom's node keeping no card reads its windows, and spends the same bits and
  ends with the same digest as the node in Rust, to the last bit: on the machine (the test: 2,100
  bytes held, 700 judged) and in V8 (140 KB held, 8,400 bytes judged), in Node and in a Chrome
  tab. In the tab: the Rust, optimized, 2,334 ms; **the seed 4,327 ms (1.85 times)**; counts and
  weave alone 786 ms against 529. The rest of the gap is the compiler: every element and field
  is checked where it is read, and nothing is inlined, so each `ln` and `exp` (a thousand of each
  a byte in the weave alone) is a call; the program was already rid of what it could lose (calls
  in its inner loops, conversions whose check is a call, arrays made for each byte). Where the
  Rust keeps something in another shape (places packed in three bytes, a cache of long
  stretches, a table's arena), the seed keeps what those shapes answer, and its blocks of counts
  are every 256 places, not 2,048, since every place it reads costs it more.
- Node 20's V8 on Windows sometimes corrupts its own heap after the long run: its timers break,
  or it aborts, after the module has written the right answer and ended. Every call the module
  made to its host was logged and lay in bounds, a wasm module cannot reach its engine's heap,
  and Chrome's V8 ran it clean: the fault is Node's.
- Next: the node's own rules in the seed (its tape, its chunks' names and roles, the cards it
  keeps), and the compiler's checks and calls, for speed; then step 6, a build a stranger can
  check.
