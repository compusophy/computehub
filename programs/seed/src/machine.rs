//! The machine: a wasm module run as a WASI program, with fuel, natively.
//!
//! Enough of wasm's first version for what the seed writes and somewhat more: one memory, mutable
//! globals, blocks of no or one result, calls, the integer and float instructions, and bulk
//! memory's copy and fill. Of WASI it gives `fd_write` (standard output and error, kept),
//! `fd_read` (standard input, given) and `proc_exit`.
//!
//! Fuel measures the work of a run, the same on every device. Each instruction costs a unit, and
//! what moves or clears bytes costs a unit more for every 8 of them, begun: `memory.copy` and
//! `memory.fill` by their length; memory by its size as it is made, 8,192 units a page (the pages
//! a module begins with, and each it grows by); a call by the locals it clears, 8 bytes each;
//! `fd_write` and `fd_read` by the bytes written and read, and a unit for each vector they are
//! given. Eight bytes, because that is what one instruction moves for its unit (a store of 64
//! bits): an instruction that moves many costs what the plain ones doing its work would at their
//! cheapest, so no unit buys much more work than another, however a program is written. Work is
//! paid for before it is done: a program that cannot pay stops ([`Trap::Fuel`]) and nothing it
//! did is given back, as does one that does what wasm forbids, each with its own reason. What is
//! done before a run costs none: the module read, and its data laid in its memory.
//!
//! A module may be a stranger's, so it is made sure of as it is read: its sections in their
//! order, every type, function, local, global and label it names one it has, every instruction
//! one the machine runs, every block ended, and no branch out of its function. As it runs, a
//! function takes from the stack only what it put there itself. A module that breaks one of
//! these is refused ([`Trap::Module`]). Every address is worked out in 64 bits, so none wraps on
//! a device whose own are 32, and one past memory's end stops the run ([`Trap::Memory`]). Nothing
//! panics. What wasm's own validation would refuse besides is not looked for: a value of one
//! type read as another, a block that leaves the stack other than its type says. Every value is
//! kept in 64 bits and an instruction reads what it is given as its own type, so such a module
//! runs, the same on every device, and wrongs only itself.

#[cfg(test)]
mod tests;

/// Why a run stopped short of its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trap {
    /// The module is not one this machine reads, and why.
    Module(String),
    Unreachable,
    Fuel,
    /// Memory read or written past its end, or grown past what is allowed.
    Memory,
    /// Calls too deep.
    Stack,
    DivideByZero,
    Overflow,
    /// A float that is no integer in reach.
    Conversion,
    /// A function imported that the machine does not give.
    Import(String),
}

/// A run that ended: its exit code, what it wrote to standard output and error, the fuel spent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub code: i32,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    pub fuel: u64,
}

/// The most pages memory may grow to (64 KiB each: 256 MiB), and calls deep.
const PAGES: u32 = 4096;
const DEPTH: usize = 20_000;
/// The bytes of a page, and the fuel one costs as it is made: a unit for every 8 bytes.
const PAGE: usize = 65536;
const PAGE_FUEL: u64 = 8192;
/// The most locals a function may have, past its parameters.
const LOCALS: u64 = 50_000;

/// The fuel that moving or clearing `n` bytes costs: a unit for every 8 of them, begun.
fn bytes_fuel(n: u64) -> u64 {
    n.div_ceil(8)
}

/// Where `n` bytes at `at` lie in a memory of `len` bytes, if all of them do. Worked out in 64
/// bits, which an address and a length of 32 bits each cannot fill: nothing wraps, on any device.
fn span(len: usize, at: u64, n: u64) -> Result<std::ops::Range<usize>, Trap> {
    let end = at.checked_add(n).filter(|end| *end <= len as u64).ok_or(Trap::Memory)?;
    Ok(at as usize..end as usize)
}

struct Body {
    ty: u32,
    /// How many locals it has past its parameters, each cleared when it is called.
    locals: usize,
    code: Vec<u8>,
    /// For each block, loop, if and else, where its `end` is; for each if, where its `else` is.
    ends: Vec<u32>,
    elses: Vec<u32>,
}

struct Module {
    types: Vec<(Vec<u8>, Vec<u8>)>,
    imports: Vec<String>,
    bodies: Vec<Body>,
    /// The pages memory begins with, and the most it may grow to.
    pages: u32,
    most: u32,
    globals: Vec<u64>,
    start: usize,
    data: Vec<(u32, Vec<u8>)>,
}

struct R<'a> {
    b: &'a [u8],
    i: usize,
}

fn bad(what: &str) -> Trap {
    Trap::Module(what.into())
}

impl R<'_> {
    fn u8(&mut self) -> Result<u8, Trap> {
        let x = *self.b.get(self.i).ok_or_else(|| bad("it ends too soon"))?;
        self.i += 1;
        Ok(x)
    }

    fn uleb(&mut self) -> Result<u64, Trap> {
        let (mut n, mut shift) = (0u64, 0);
        loop {
            let b = self.u8()?;
            n |= u64::from(b & 0x7f).checked_shl(shift).ok_or_else(|| bad("a number too long"))?;
            shift += 7;
            if b < 0x80 {
                return Ok(n);
            }
            if shift > 63 {
                return Err(bad("a number too long"));
            }
        }
    }

    fn u32(&mut self) -> Result<u32, Trap> {
        u32::try_from(self.uleb()?).map_err(|_| bad("a number past 32 bits"))
    }

    fn sleb(&mut self) -> Result<i64, Trap> {
        let (mut n, mut shift) = (0i64, 0u32);
        loop {
            let b = self.u8()?;
            if shift < 64 {
                n |= i64::from(b & 0x7f) << shift;
            }
            shift += 7;
            if b < 0x80 {
                if shift < 64 && b & 0x40 != 0 {
                    n |= -1i64 << shift;
                }
                return Ok(n);
            }
            if shift > 70 {
                return Err(bad("a number too long"));
            }
        }
    }

    fn take(&mut self, n: usize) -> Result<&[u8], Trap> {
        let end = self
            .i
            .checked_add(n)
            .filter(|e| *e <= self.b.len())
            .ok_or_else(|| bad("it ends too soon"))?;
        let out = &self.b[self.i..end];
        self.i = end;
        Ok(out)
    }

    fn name(&mut self) -> Result<String, Trap> {
        let n = self.u32()? as usize;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }

    fn vec_bytes(&mut self) -> Result<Vec<u8>, Trap> {
        let n = self.u32()? as usize;
        Ok(self.take(n)?.to_vec())
    }

    /// A constant expression: one `i32.const`, `i64.const` or `f64.const` and `end`.
    fn constant(&mut self) -> Result<u64, Trap> {
        let v = match self.u8()? {
            0x41 => self.sleb()? as i32 as u32 as u64,
            0x42 => self.sleb()? as u64,
            0x44 => u64::from_le_bytes(self.take(8)?.try_into().map_err(|_| bad("short"))?),
            _ => return Err(bad("a constant this machine does not read")),
        };
        if self.u8()? != 0x0b {
            return Err(bad("a constant not ended"));
        }
        Ok(v)
    }
}

/// What a function's code may name: how many functions the module has, and how many locals (its
/// parameters among them) and globals are in its reach.
struct Reach {
    funcs: usize,
    locals: usize,
    globals: usize,
}

/// Index `i`, which must be one of `n`.
fn within(i: u32, n: usize, what: &str) -> Result<(), Trap> {
    if (i as usize) < n { Ok(()) } else { Err(bad(what)) }
}

/// The next `n` bytes, each of which names the one memory: 0.
fn memory(r: &mut R, n: usize) -> Result<(), Trap> {
    for _ in 0..n {
        if r.u8()? != 0 {
            return Err(bad("no such memory"));
        }
    }
    Ok(())
}

/// A function's code made sure of before any of it runs, and where each block's `end` and each
/// if's `else` is. Every instruction is one the machine runs, and what follows it is read whole
/// (so no number is taken for an instruction, in code that runs or in code that never would);
/// every function, local, global and label it names is there; every `else` is an if's, every
/// block is ended, and the code ends where its function does.
fn jumps(code: &[u8], reach: &Reach) -> Result<(Vec<u32>, Vec<u32>), Trap> {
    let (mut ends, mut elses) = (vec![0u32; code.len()], vec![0u32; code.len()]);
    let mut open: Vec<usize> = Vec::new();
    let mut ended = false;
    let mut at = 0;
    while at < code.len() {
        if ended {
            return Err(bad("code after its function's end"));
        }
        let mut r = R { b: code, i: at + 1 };
        match code[at] {
            0x02..=0x04 => {
                if ![0x40, 0x7f, 0x7e, 0x7d, 0x7c].contains(&r.u8()?) {
                    return Err(bad("a block of a type this machine does not run"));
                }
                open.push(at);
            }
            0x05 => {
                let i = open.last().copied().filter(|i| code[*i] == 0x04 && elses[*i] == 0);
                let i = i.ok_or_else(|| bad("an else outside an if"))?;
                elses[i] = at as u32;
            }
            0x0b => match open.pop() {
                Some(i) => {
                    ends[i] = at as u32;
                    if elses[i] != 0 {
                        ends[elses[i] as usize] = at as u32;
                    }
                }
                None => ended = true,
            },
            // (A branch as deep as its blocks are goes to its function's own label: it returns.)
            0x0c | 0x0d => {
                if r.u32()? as usize > open.len() {
                    return Err(bad("a branch to no label"));
                }
            }
            0x10 => within(r.u32()?, reach.funcs, "a call to no function")?,
            0x20..=0x22 => within(r.u32()?, reach.locals, "no such local")?,
            0x23 | 0x24 => within(r.u32()?, reach.globals, "no such global")?,
            0x28..=0x3e => {
                // (No access is aligned past 8 bytes; later wasm marks another memory's so.)
                if r.u32()? > 3 {
                    return Err(bad("an alignment this machine does not run"));
                }
                r.u32()?;
            }
            0x3f | 0x40 => memory(&mut r, 1)?,
            0x41 | 0x42 => {
                r.sleb()?;
            }
            0x44 => {
                r.take(8)?;
            }
            0xfc => match r.u32()? {
                10 => memory(&mut r, 2)?,
                11 => memory(&mut r, 1)?,
                _ => return Err(bad("a 0xfc instruction this machine does not run")),
            },
            0x00 | 0x01 | 0x0f | 0x1a | 0x1b => {}
            0x45..=0x5a | 0x61..=0x8a | 0x99..=0xa7 | 0xac | 0xad | 0xb0 => {}
            0xb6..=0xbb | 0xbd | 0xbf => {}
            op => {
                return Err(bad(&format!("an instruction this machine does not run: {op:#04x}")));
            }
        }
        at = r.i;
    }
    if !ended {
        return Err(bad("a block or a function never ended"));
    }
    Ok((ends, elses))
}

/// The parameters and the results WASI gives its function `name`, if the machine gives it.
fn wasi(name: &str) -> Option<(&'static [u8], &'static [u8])> {
    match name {
        "fd_write" | "fd_read" => Some((&[0x7f; 4], &[0x7f])),
        "proc_exit" => Some((&[0x7f], &[])),
        _ => None,
    }
}

fn parse(wasm: &[u8]) -> Result<Module, Trap> {
    if wasm.get(..8) != Some(b"\0asm\x01\0\0\0") {
        return Err(bad("no wasm module of the first version"));
    }
    let mut m = Module {
        types: Vec::new(),
        imports: Vec::new(),
        bodies: Vec::new(),
        pages: 0,
        most: 0,
        globals: Vec::new(),
        start: usize::MAX,
        data: Vec::new(),
    };
    let mut funcs = Vec::new();
    let mut r = R { b: wasm, i: 8 };
    // Where the last section stood in wasm's order.
    let mut last = 0;
    while r.i < wasm.len() {
        let id = r.u8()?;
        let len = r.u32()? as usize;
        let body = r.take(len)?;
        let mut s = R { b: body, i: 0 };
        // Sections stand in one order, each once, so what a section names was read before it (a
        // function's type before the function). A custom one (0) may stand anywhere, and the
        // count of data segments (12) stands before the code (10).
        let place = match id {
            0 => 0,
            1..=9 => id,
            12 => 10,
            10 => 11,
            11 => 12,
            _ => return Err(bad("a section this machine does not know")),
        };
        if place != 0 {
            if place <= last {
                return Err(bad("sections out of their order"));
            }
            last = place;
        }
        match id {
            1 => {
                for _ in 0..s.u32()? {
                    if s.u8()? != 0x60 {
                        return Err(bad("a type that is no function's"));
                    }
                    let p = s.vec_bytes()?;
                    let res = s.vec_bytes()?;
                    m.types.push((p, res));
                }
            }
            2 => {
                for _ in 0..s.u32()? {
                    let module = s.name()?;
                    let name = s.name()?;
                    if s.u8()? != 0x00 {
                        return Err(Trap::Import(format!("{module}.{name}: not a function")));
                    }
                    let t = s.u32()? as usize;
                    // WASI's three, each taking and giving what WASI says: the machine takes
                    // their arguments from the stack by that.
                    let Some(want) = wasi(&name).filter(|_| module == "wasi_snapshot_preview1")
                    else {
                        return Err(Trap::Import(format!("{module}.{name}")));
                    };
                    let ty = m.types.get(t).ok_or_else(|| bad("an import of no type"))?;
                    if (ty.0.as_slice(), ty.1.as_slice()) != want {
                        return Err(Trap::Import(format!("{module}.{name}: not as WASI has it")));
                    }
                    m.imports.push(name);
                }
            }
            3 => {
                for _ in 0..s.u32()? {
                    let t = s.u32()?;
                    if t as usize >= m.types.len() {
                        return Err(bad("a function of no type"));
                    }
                    funcs.push(t);
                }
            }
            5 => {
                if s.u32()? != 1 {
                    return Err(bad("one memory, no more"));
                }
                let flag = s.u8()?;
                m.pages = s.u32()?;
                // It may grow to the most the machine gives, or to the most the module says
                // it may, if that is less. (A module with no memory has none to grow.)
                m.most = match flag {
                    0 => PAGES,
                    1 => {
                        let most = s.u32()?;
                        if most < m.pages {
                            return Err(bad("a memory that begins past its most"));
                        }
                        most.min(PAGES)
                    }
                    _ => return Err(bad("a memory this machine does not give")),
                };
            }
            6 => {
                for _ in 0..s.u32()? {
                    s.u8()?;
                    s.u8()?;
                    m.globals.push(s.constant()?);
                }
            }
            7 => {
                for _ in 0..s.u32()? {
                    let name = s.name()?;
                    let kind = s.u8()?;
                    let i = s.u32()? as usize;
                    if name == "_start" && kind == 0 {
                        m.start = i;
                    }
                }
            }
            // (A function to run before `_start`: the machine would not, so it does not go on.)
            8 => return Err(bad("a start function, which this machine does not run")),
            10 => {
                let n = s.u32()? as usize;
                if n != funcs.len() {
                    return Err(bad("as many bodies as functions"));
                }
                let all = m.imports.len() + funcs.len();
                for ty in funcs.iter().copied() {
                    let size = s.u32()? as usize;
                    let mut f = R { b: s.take(size)?, i: 0 };
                    // Only how many locals there are is kept: the machine checks no types, and
                    // a module of a few bytes may say it has many.
                    let mut locals = 0u64;
                    for _ in 0..f.u32()? {
                        locals += u64::from(f.u32()?);
                        f.u8()?;
                        if locals > LOCALS {
                            return Err(bad("too many locals"));
                        }
                    }
                    let locals = locals as usize;
                    let code = f.b[f.i..].to_vec();
                    let params = m.types.get(ty as usize).map_or(0, |t| t.0.len());
                    let reach =
                        Reach { funcs: all, locals: params + locals, globals: m.globals.len() };
                    let (ends, elses) = jumps(&code, &reach)?;
                    m.bodies.push(Body { ty, locals, code, ends, elses });
                }
            }
            11 => {
                for _ in 0..s.u32()? {
                    if s.u32()? != 0 {
                        return Err(bad("a data segment this machine does not read"));
                    }
                    if s.b.get(s.i) != Some(&0x41) {
                        return Err(bad("a data segment placed by no `i32.const`"));
                    }
                    let at = s.constant()? as u32;
                    let bytes = s.vec_bytes()?;
                    m.data.push((at, bytes));
                }
            }
            _ => {}
        }
    }
    if m.bodies.len() != funcs.len() {
        return Err(bad("as many bodies as functions"));
    }
    // `_start` is a function of the module's own, which takes nothing and gives nothing.
    let own = m.start.checked_sub(m.imports.len()).and_then(|i| m.bodies.get(i));
    let start = own.ok_or_else(|| bad("no `_start` among the module's own functions"))?;
    match m.types.get(start.ty as usize) {
        Some((p, res)) if p.is_empty() && res.is_empty() => {}
        _ => return Err(bad("a `_start` that takes or gives a value")),
    }
    Ok(m)
}

/// A label: where a branch to it goes on, the stack's height where it began, the values a branch
/// to it carries, and whether it is a loop's (which a branch begins again).
#[derive(Clone, Copy)]
struct Label {
    to: usize,
    height: usize,
    carry: usize,
    again: bool,
}

/// A call under way: its function, where it is in it, where its locals and its labels begin
/// among all of them, the stack's height where it began, and how many values it gives back.
struct Frame {
    body: usize,
    pc: usize,
    locals: usize,
    labels: usize,
    height: usize,
    results: usize,
}

struct Vm<'a> {
    m: &'a Module,
    mem: Vec<u8>,
    globals: Vec<u64>,
    stack: Vec<u64>,
    /// The stack's height where the innermost call began: below it are its callers' values,
    /// which it may not take.
    floor: usize,
    locals: Vec<u64>,
    labels: Vec<Label>,
    frames: Vec<Frame>,
    input: &'a [u8],
    read: usize,
    out: Vec<u8>,
    err: Vec<u8>,
    fuel: u64,
}

/// What a WASI function asked for: go on, or the program ends with a code.
enum Host {
    Go,
    Exit(i32),
}

/// `wasm` run as a WASI program, `input` its standard input, with `fuel` units of fuel at most:
/// one for each instruction, and one for every 8 bytes it moves or clears (see the top).
pub fn run(wasm: &[u8], input: &[u8], fuel: u64) -> Result<Run, Trap> {
    let m = parse(wasm)?;
    if m.pages > PAGES {
        return Err(Trap::Memory);
    }
    // The memory it begins with is paid for as what it grows by is.
    let left = fuel.checked_sub(u64::from(m.pages) * PAGE_FUEL).ok_or(Trap::Fuel)?;
    let mut mem = vec![0u8; m.pages as usize * PAGE];
    for (at, bytes) in &m.data {
        let to = span(mem.len(), u64::from(*at), bytes.len() as u64)?;
        mem[to].copy_from_slice(bytes);
    }
    let mut vm = Vm {
        m: &m,
        mem,
        globals: m.globals.clone(),
        stack: Vec::new(),
        floor: 0,
        locals: Vec::new(),
        labels: Vec::new(),
        frames: Vec::new(),
        input,
        read: 0,
        out: Vec::new(),
        err: Vec::new(),
        fuel: left,
    };
    let code = match vm.call(m.start)? {
        Host::Go => vm.go()?,
        Host::Exit(code) => code,
    };
    Ok(Run { code, out: vm.out, err: vm.err, fuel: fuel - vm.fuel })
}

/// What a module is refused with when a function of it takes a value from the stack that it
/// never put there (its caller's, or none at all).
#[cold]
fn short() -> Trap {
    bad("a value taken from the stack that its function never put there")
}

fn f(x: u64) -> f64 {
    f64::from_bits(x)
}

fn b(x: f64) -> u64 {
    x.to_bits()
}

fn bool(x: bool) -> u64 {
    u64::from(x)
}

/// wasm's `f64.min` and `f64.max`: a NaN gives NaN, and -0 is less than +0.
fn fminmax(x: f64, y: f64, max: bool) -> f64 {
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    if x == y {
        // (Of 0 and -0: max takes the one with no sign, min the one with it.)
        return if max == x.is_sign_negative() { y } else { x };
    }
    if (x < y) == max { y } else { x }
}

impl Vm<'_> {
    /// The top of the stack taken, if the function running put it there.
    fn pop(&mut self) -> Result<u64, Trap> {
        match self.stack.pop() {
            Some(x) if self.stack.len() >= self.floor => Ok(x),
            _ => Err(short()),
        }
    }

    /// The top of the stack read and left, if the function running put it there.
    fn top(&self) -> Result<u64, Trap> {
        match self.stack.last() {
            Some(x) if self.stack.len() > self.floor => Ok(*x),
            _ => Err(short()),
        }
    }

    fn push(&mut self, x: u64) {
        self.stack.push(x);
    }

    /// `units` of fuel paid for work about to be done; a run that cannot pay stops, the work
    /// not done.
    fn spend(&mut self, units: u64) -> Result<(), Trap> {
        self.fuel = self.fuel.checked_sub(units).ok_or(Trap::Fuel)?;
        Ok(())
    }

    /// Function `i` called with its arguments on the stack: its caller's own, not those of a
    /// call further out. It costs a unit for each local it clears.
    fn call(&mut self, i: usize) -> Result<Host, Trap> {
        let imports = self.m.imports.len();
        if i < imports {
            return self.host(i);
        }
        let body = &self.m.bodies.get(i - imports).ok_or_else(|| bad("a call to no function"))?;
        let (params, results) =
            self.m.types.get(body.ty as usize).ok_or_else(|| bad("a function of no type"))?;
        if self.frames.len() >= DEPTH {
            return Err(Trap::Stack);
        }
        let at = self.stack.len().checked_sub(params.len()).filter(|at| *at >= self.floor);
        let at = at.ok_or_else(|| bad("a call short of arguments"))?;
        self.spend(body.locals as u64)?;
        let base = self.locals.len();
        self.locals.extend(self.stack.drain(at..));
        self.locals.resize(self.locals.len() + body.locals, 0);
        self.frames.push(Frame {
            body: i - imports,
            pc: 0,
            locals: base,
            labels: self.labels.len(),
            height: self.stack.len(),
            results: results.len(),
        });
        self.floor = self.stack.len();
        Ok(Host::Go)
    }

    /// One of WASI's functions. Reading and writing cost a unit for each vector they are given
    /// (so a thousand empty ones are not had for nothing) and a unit for every 8 bytes, begun,
    /// that a vector reads or writes; each is paid before its bytes move.
    fn host(&mut self, i: usize) -> Result<Host, Trap> {
        let name = self.m.imports[i].as_str();
        if name == "proc_exit" {
            let code = self.pop()? as u32 as i32;
            return Ok(Host::Exit(code));
        }
        let done = self.pop()? as u32;
        let n = self.pop()? as u32;
        let iovs = self.pop()? as u32;
        let fd = self.pop()? as u32;
        let write = name == "fd_write";
        // The bytes written or read, which WASI says back in 32 bits.
        let mut total = 0u64;
        let errno = if (write && (fd == 1 || fd == 2)) || (!write && fd == 0) {
            for k in 0..u64::from(n) {
                self.spend(1)?;
                let vector = u64::from(iovs) + 8 * k;
                let ptr = u64::from(self.load32(vector)?);
                let mut len = u64::from(self.load32(vector + 4)?);
                if !write {
                    len = len.min((self.input.len() - self.read) as u64);
                }
                let at = span(self.mem.len(), ptr, len)?;
                // (A count past 32 bits cannot be said back: it stops short, as WASI may.)
                if total + len > u64::from(u32::MAX) {
                    break;
                }
                self.spend(bytes_fuel(len))?;
                if !write {
                    let from = self.read..self.read + at.len();
                    self.mem[at].copy_from_slice(&self.input[from]);
                    self.read += len as usize;
                } else if fd == 1 {
                    self.out.extend_from_slice(&self.mem[at]);
                } else {
                    self.err.extend_from_slice(&self.mem[at]);
                }
                total += len;
            }
            0
        } else {
            8
        };
        self.store32(u64::from(done), total as u32)?;
        self.push(errno);
        Ok(Host::Go)
    }

    fn load32(&self, at: u64) -> Result<u32, Trap> {
        let s = &self.mem[span(self.mem.len(), at, 4)?];
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn store32(&mut self, at: u64, x: u32) -> Result<(), Trap> {
        let to = span(self.mem.len(), at, 4)?;
        self.mem[to].copy_from_slice(&x.to_le_bytes());
        Ok(())
    }

    /// The bytes an access of `n` at `base + offset` touches, if they are all in memory.
    fn addr(&self, base: u64, offset: u32, n: usize) -> Result<std::ops::Range<usize>, Trap> {
        span(self.mem.len(), u64::from(base as u32) + u64::from(offset), n as u64)
    }

    /// A branch to label `depth` (0: the innermost) of the function running: where it goes on,
    /// or nothing if the label is the function's own, which is to return. A label further out
    /// is some caller's, and no branch goes there.
    fn branch(&mut self, depth: usize) -> Result<Option<usize>, Trap> {
        let own = self.labels.len() - self.frames.last().map_or(0, |f| f.labels);
        if depth == own {
            self.ret()?;
            return Ok(None);
        }
        if depth > own {
            return Err(bad("a branch to no label"));
        }
        let at = self.labels.len() - 1 - depth;
        let Label { to, height, carry, again } = self.labels[at];
        // The values it carries move down to where the label began; they are the function's own.
        let from = self.stack.len().checked_sub(carry).filter(|from| *from >= height);
        self.stack.drain(height..from.ok_or_else(short)?);
        // A loop's label stays (the loop begins again); a block's is left with it.
        self.labels.truncate(if again { at + 1 } else { at });
        Ok(Some(to))
    }

    /// Runs until the outermost call returns; the exit code (0 if `_start` just returns).
    fn go(&mut self) -> Result<i32, Trap> {
        while let Some(fr) = self.frames.last() {
            let (bi, pc, lbase, own) = (fr.body, fr.pc, fr.locals, fr.labels);
            let body = &self.m.bodies[bi];
            let code = &body.code;
            if pc >= code.len() {
                return Err(bad("a function ran off its end"));
            }
            if self.fuel == 0 {
                return Err(Trap::Fuel);
            }
            self.fuel -= 1;
            let op = code[pc];
            let mut r = R { b: code, i: pc + 1 };
            let blocktype = |t: u8| usize::from(t != 0x40);
            match op {
                0x00 => return Err(Trap::Unreachable),
                0x01 => {}
                0x02 => {
                    let t = r.u8()?;
                    let to = body.ends[pc] as usize + 1;
                    self.labels.push(Label {
                        to,
                        height: self.stack.len(),
                        carry: blocktype(t),
                        again: false,
                    });
                }
                0x03 => {
                    r.u8()?;
                    self.labels.push(Label {
                        to: r.i,
                        height: self.stack.len(),
                        carry: 0,
                        again: true,
                    });
                }
                0x04 => {
                    let t = r.u8()?;
                    let cond = self.pop()? as u32;
                    let to = body.ends[pc] as usize + 1;
                    self.labels.push(Label {
                        to,
                        height: self.stack.len(),
                        carry: blocktype(t),
                        again: false,
                    });
                    if cond == 0 {
                        let e = body.elses[pc] as usize;
                        r.i = if e != 0 { e + 1 } else { body.ends[pc] as usize };
                    }
                }
                0x05 => r.i = body.ends[pc] as usize,
                0x0b => {
                    // The end of a block of the function's own, or of the function.
                    if self.labels.len() > own {
                        self.labels.pop();
                    } else {
                        self.ret()?;
                        continue;
                    }
                }
                0x0c | 0x0d => {
                    let d = r.u32()? as usize;
                    if op == 0x0c || self.pop()? as u32 != 0 {
                        match self.branch(d)? {
                            Some(to) => r.i = to,
                            None => continue,
                        }
                    }
                }
                0x0f => {
                    self.ret()?;
                    continue;
                }
                0x10 => {
                    let callee = r.u32()? as usize;
                    if let Some(f) = self.frames.last_mut() {
                        f.pc = r.i;
                    }
                    match self.call(callee)? {
                        Host::Go => continue,
                        Host::Exit(code) => return Ok(code),
                    }
                }
                0x1a => {
                    self.pop()?;
                }
                0x1b => {
                    let c = self.pop()? as u32;
                    let y = self.pop()?;
                    let x = self.pop()?;
                    self.push(if c != 0 { x } else { y });
                }
                0x20 => {
                    let i = r.u32()? as usize;
                    let v = *self.locals.get(lbase + i).ok_or_else(|| bad("no such local"))?;
                    self.push(v);
                }
                0x21 | 0x22 => {
                    let i = r.u32()? as usize;
                    let v = if op == 0x21 { self.pop()? } else { self.top()? };
                    *self.locals.get_mut(lbase + i).ok_or_else(|| bad("no such local"))? = v;
                }
                0x23 => {
                    let i = r.u32()? as usize;
                    let v = *self.globals.get(i).ok_or_else(|| bad("no such global"))?;
                    self.push(v);
                }
                0x24 => {
                    let i = r.u32()? as usize;
                    let v = self.pop()?;
                    *self.globals.get_mut(i).ok_or_else(|| bad("no such global"))? = v;
                }
                0x28..=0x35 => {
                    r.u32()?;
                    let offset = r.u32()?;
                    let base = self.pop()?;
                    let n = match op {
                        0x28 | 0x2a | 0x34 | 0x35 => 4,
                        0x29 | 0x2b => 8,
                        0x2c | 0x2d | 0x30 | 0x31 => 1,
                        _ => 2,
                    };
                    let at = self.addr(base, offset, n)?;
                    let mut raw = [0u8; 8];
                    raw[..n].copy_from_slice(&self.mem[at]);
                    let u = u64::from_le_bytes(raw);
                    let v = match op {
                        0x2c => u as u8 as i8 as i32 as u32 as u64,
                        0x2e => u as u16 as i16 as i32 as u32 as u64,
                        0x30 => u as u8 as i8 as i64 as u64,
                        0x32 => u as u16 as i16 as i64 as u64,
                        0x34 => u as u32 as i32 as i64 as u64,
                        _ => u,
                    };
                    self.push(v);
                }
                0x36..=0x3e => {
                    r.u32()?;
                    let offset = r.u32()?;
                    let v = self.pop()?;
                    let base = self.pop()?;
                    let n = match op {
                        0x36 | 0x38 | 0x3e => 4,
                        0x37 | 0x39 => 8,
                        0x3a | 0x3c => 1,
                        _ => 2,
                    };
                    let at = self.addr(base, offset, n)?;
                    self.mem[at].copy_from_slice(&v.to_le_bytes()[..n]);
                }
                0x3f => {
                    r.u8()?;
                    self.push((self.mem.len() / PAGE) as u64);
                }
                0x40 => {
                    r.u8()?;
                    let add = self.pop()? as u32;
                    let had = (self.mem.len() / PAGE) as u32;
                    match had.checked_add(add).filter(|p| *p <= self.m.most) {
                        // Memory that grows is paid for by the page, as it is cleared.
                        Some(p) => {
                            self.spend(u64::from(add) * PAGE_FUEL)?;
                            self.mem.resize(p as usize * PAGE, 0);
                            self.push(u64::from(had));
                        }
                        None => self.push(u64::from(u32::MAX)),
                    }
                }
                0x41 => {
                    let v = r.sleb()? as i32 as u32;
                    self.push(u64::from(v));
                }
                0x42 => {
                    let v = r.sleb()?;
                    self.push(v as u64);
                }
                0x44 => {
                    let raw = r.take(8)?;
                    let v = u64::from_le_bytes([
                        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
                    ]);
                    self.push(v);
                }
                0x45 => {
                    let x = self.pop()? as u32;
                    self.push(bool(x == 0));
                }
                0x46..=0x4f => {
                    let y = self.pop()? as u32;
                    let x = self.pop()? as u32;
                    let (xs, ys) = (x as i32, y as i32);
                    self.push(bool(match op {
                        0x46 => x == y,
                        0x47 => x != y,
                        0x48 => xs < ys,
                        0x49 => x < y,
                        0x4a => xs > ys,
                        0x4b => x > y,
                        0x4c => xs <= ys,
                        0x4d => x <= y,
                        0x4e => xs >= ys,
                        _ => x >= y,
                    }));
                }
                0x50 => {
                    let x = self.pop()?;
                    self.push(bool(x == 0));
                }
                0x51..=0x5a => {
                    let y = self.pop()?;
                    let x = self.pop()?;
                    let (xs, ys) = (x as i64, y as i64);
                    self.push(bool(match op {
                        0x51 => x == y,
                        0x52 => x != y,
                        0x53 => xs < ys,
                        0x54 => x < y,
                        0x55 => xs > ys,
                        0x56 => x > y,
                        0x57 => xs <= ys,
                        0x58 => x <= y,
                        0x59 => xs >= ys,
                        _ => x >= y,
                    }));
                }
                0x61..=0x66 => {
                    let y = f(self.pop()?);
                    let x = f(self.pop()?);
                    self.push(bool(match op {
                        0x61 => x == y,
                        0x62 => x != y,
                        0x63 => x < y,
                        0x64 => x > y,
                        0x65 => x <= y,
                        _ => x >= y,
                    }));
                }
                0x67..=0x69 => {
                    let x = self.pop()? as u32;
                    self.push(u64::from(match op {
                        0x67 => x.leading_zeros(),
                        0x68 => x.trailing_zeros(),
                        _ => x.count_ones(),
                    }));
                }
                0x6a..=0x78 => {
                    let y = self.pop()? as u32;
                    let x = self.pop()? as u32;
                    let (xs, ys) = (x as i32, y as i32);
                    let v: u32 = match op {
                        0x6a => x.wrapping_add(y),
                        0x6b => x.wrapping_sub(y),
                        0x6c => x.wrapping_mul(y),
                        0x6d | 0x6f if y == 0 => return Err(Trap::DivideByZero),
                        0x6d if xs == i32::MIN && ys == -1 => return Err(Trap::Overflow),
                        0x6d => (xs / ys) as u32,
                        0x6e | 0x70 if y == 0 => return Err(Trap::DivideByZero),
                        0x6e => x / y,
                        0x6f => xs.wrapping_rem(ys) as u32,
                        0x70 => x % y,
                        0x71 => x & y,
                        0x72 => x | y,
                        0x73 => x ^ y,
                        0x74 => x.wrapping_shl(y),
                        0x75 => xs.wrapping_shr(y) as u32,
                        0x76 => x.wrapping_shr(y),
                        0x77 => x.rotate_left(y % 32),
                        _ => x.rotate_right(y % 32),
                    };
                    self.push(u64::from(v));
                }
                0x79..=0x7b => {
                    let x = self.pop()?;
                    self.push(u64::from(match op {
                        0x79 => x.leading_zeros(),
                        0x7a => x.trailing_zeros(),
                        _ => x.count_ones(),
                    }));
                }
                0x7c..=0x8a => {
                    let y = self.pop()?;
                    let x = self.pop()?;
                    let (xs, ys) = (x as i64, y as i64);
                    let v: u64 = match op {
                        0x7c => x.wrapping_add(y),
                        0x7d => x.wrapping_sub(y),
                        0x7e => x.wrapping_mul(y),
                        0x7f | 0x81 if y == 0 => return Err(Trap::DivideByZero),
                        0x7f if xs == i64::MIN && ys == -1 => return Err(Trap::Overflow),
                        0x7f => (xs / ys) as u64,
                        0x80 | 0x82 if y == 0 => return Err(Trap::DivideByZero),
                        0x80 => x / y,
                        0x81 => xs.wrapping_rem(ys) as u64,
                        0x82 => x % y,
                        0x83 => x & y,
                        0x84 => x | y,
                        0x85 => x ^ y,
                        0x86 => x.wrapping_shl(y as u32),
                        0x87 => xs.wrapping_shr(y as u32) as u64,
                        0x88 => x.wrapping_shr(y as u32),
                        0x89 => x.rotate_left((y % 64) as u32),
                        _ => x.rotate_right((y % 64) as u32),
                    };
                    self.push(v);
                }
                0x99..=0x9f => {
                    let x = f(self.pop()?);
                    self.push(b(match op {
                        0x99 => x.abs(),
                        0x9a => -x,
                        0x9b => x.ceil(),
                        0x9c => x.floor(),
                        0x9d => x.trunc(),
                        0x9e => x.round_ties_even(),
                        _ => x.sqrt(),
                    }));
                }
                0xa0..=0xa6 => {
                    let y = f(self.pop()?);
                    let x = f(self.pop()?);
                    self.push(b(match op {
                        0xa0 => x + y,
                        0xa1 => x - y,
                        0xa2 => x * y,
                        0xa3 => x / y,
                        0xa4 => fminmax(x, y, false),
                        0xa5 => fminmax(x, y, true),
                        _ => x.copysign(y),
                    }));
                }
                0xa7 => {
                    let x = self.pop()? as u32;
                    self.push(u64::from(x));
                }
                0xac => {
                    let x = self.pop()? as u32 as i32;
                    self.push(i64::from(x) as u64);
                }
                0xad => {
                    let x = self.pop()? as u32;
                    self.push(u64::from(x));
                }
                0xb0 => {
                    let x = f(self.pop()?);
                    if x.is_nan() {
                        return Err(Trap::Conversion);
                    }
                    if !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&x) {
                        return Err(Trap::Conversion);
                    }
                    self.push(x as i64 as u64);
                }
                0xb7 => {
                    let x = self.pop()? as u32 as i32;
                    self.push(b(f64::from(x)));
                }
                0xb8 => {
                    let x = self.pop()? as u32;
                    self.push(b(f64::from(x)));
                }
                0xb9 => {
                    let x = self.pop()? as i64;
                    self.push(b(x as f64));
                }
                0xba => {
                    let x = self.pop()?;
                    self.push(b(x as f64));
                }
                0xb6 => {
                    let x = f(self.pop()?) as f32;
                    self.push(u64::from(x.to_bits()));
                }
                0xbb => {
                    let x = f32::from_bits(self.pop()? as u32);
                    self.push(b(f64::from(x)));
                }
                0xbd | 0xbf => {}
                0xfc => {
                    let sub = r.u32()?;
                    match sub {
                        // A copy and a fill are paid for by their length, before a byte moves.
                        10 => {
                            r.u8()?;
                            r.u8()?;
                            let n = self.pop()? as u32;
                            let src = self.pop()?;
                            let dst = self.pop()?;
                            let s = self.addr(src, 0, n as usize)?;
                            let d = self.addr(dst, 0, n as usize)?;
                            self.spend(bytes_fuel(u64::from(n)))?;
                            self.mem.copy_within(s, d.start);
                        }
                        11 => {
                            r.u8()?;
                            let n = self.pop()? as u32;
                            let v = self.pop()? as u8;
                            let dst = self.pop()?;
                            let d = self.addr(dst, 0, n as usize)?;
                            self.spend(bytes_fuel(u64::from(n)))?;
                            self.mem[d].fill(v);
                        }
                        _ => return Err(bad("a 0xfc instruction this machine does not run")),
                    }
                }
                _ => {
                    return Err(bad(&format!(
                        "an instruction this machine does not run: {op:#04x}"
                    )));
                }
            }
            if let Some(f) = self.frames.last_mut() {
                f.pc = r.i;
            }
        }
        Ok(0)
    }

    /// The function in the innermost frame returns: its results, which it put on the stack
    /// itself, go on its caller's stack, and what else it left there is dropped.
    fn ret(&mut self) -> Result<(), Trap> {
        let Some(fr) = self.frames.pop() else { return Ok(()) };
        let from = self.stack.len().checked_sub(fr.results).filter(|from| *from >= fr.height);
        self.stack.drain(fr.height..from.ok_or_else(short)?);
        self.labels.truncate(fr.labels);
        self.locals.truncate(fr.locals);
        self.floor = self.frames.last().map_or(0, |f| f.height);
        Ok(())
    }
}
