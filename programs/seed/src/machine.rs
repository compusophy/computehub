//! The machine: a wasm module run as a WASI program, with fuel, natively.
//!
//! Enough of wasm's first version for what the seed writes and somewhat more: one memory, mutable
//! globals, blocks of no or one result, calls, the integer and float instructions, and bulk
//! memory's copy and fill. Of WASI it gives `fd_write` (standard output and error, kept),
//! `fd_read` (standard input, given) and `proc_exit`. Each instruction costs a unit of fuel; a
//! program that spends what it was given stops ([`Trap::Fuel`]), as does one that does what wasm
//! forbids, each with its own reason.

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

struct Body {
    ty: u32,
    locals: Vec<u8>,
    code: Vec<u8>,
    /// For each block, loop, if and else, where its `end` is; for each if, where its `else` is.
    ends: Vec<u32>,
    elses: Vec<u32>,
}

struct Module {
    types: Vec<(Vec<u8>, Vec<u8>)>,
    imports: Vec<(String, u32)>,
    bodies: Vec<Body>,
    pages: u32,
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

/// How many bytes of immediates follow opcode `op` at `at` of `code`, past the opcode.
fn skip(code: &[u8], at: usize) -> Result<usize, Trap> {
    let mut r = R { b: code, i: at + 1 };
    match code[at] {
        0x02..=0x04 => {
            r.u8()?;
        }
        0x0c | 0x0d | 0x10 | 0x20..=0x24 => {
            r.u32()?;
        }
        0x28..=0x3e => {
            r.u32()?;
            r.u32()?;
        }
        0x3f | 0x40 => {
            r.u8()?;
        }
        0x41 | 0x42 => {
            r.sleb()?;
        }
        0x44 => {
            r.take(8)?;
        }
        0xfc => match r.u32()? {
            10 => {
                r.u8()?;
                r.u8()?;
            }
            11 => {
                r.u8()?;
            }
            0..=7 => {}
            _ => return Err(bad("a 0xfc instruction this machine does not run")),
        },
        _ => {}
    }
    Ok(r.i - at - 1)
}

/// Where each block's `end` and each if's `else` is.
fn jumps(code: &[u8]) -> Result<(Vec<u32>, Vec<u32>), Trap> {
    let (mut ends, mut elses) = (vec![0u32; code.len()], vec![0u32; code.len()]);
    let mut open: Vec<usize> = Vec::new();
    let mut at = 0;
    while at < code.len() {
        match code[at] {
            0x02..=0x04 => open.push(at),
            0x05 => {
                let &i = open.last().ok_or_else(|| bad("an else outside an if"))?;
                elses[i] = at as u32;
                open.push(at);
            }
            0x0b => {
                if let Some(i) = open.pop() {
                    ends[i] = at as u32;
                    if code[i] == 0x05 {
                        let j = open.pop().ok_or_else(|| bad("an else outside an if"))?;
                        ends[j] = at as u32;
                    }
                }
            }
            _ => {}
        }
        at += 1 + skip(code, at)?;
    }
    if !open.is_empty() {
        return Err(bad("a block never ended"));
    }
    Ok((ends, elses))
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
        globals: Vec::new(),
        start: usize::MAX,
        data: Vec::new(),
    };
    let mut funcs = Vec::new();
    let mut r = R { b: wasm, i: 8 };
    while r.i < wasm.len() {
        let id = r.u8()?;
        let len = r.u32()? as usize;
        let body = r.take(len)?;
        let mut s = R { b: body, i: 0 };
        match id {
            0 => {}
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
                    let t = s.u32()?;
                    if module != "wasi_snapshot_preview1"
                        || !["fd_write", "fd_read", "proc_exit"].contains(&name.as_str())
                    {
                        return Err(Trap::Import(format!("{module}.{name}")));
                    }
                    m.imports.push((name, t));
                }
            }
            3 => {
                for _ in 0..s.u32()? {
                    funcs.push(s.u32()?);
                }
            }
            5 => {
                if s.u32()? != 1 {
                    return Err(bad("one memory, no more"));
                }
                let flag = s.u8()?;
                m.pages = s.u32()?;
                if flag == 1 {
                    s.u32()?;
                }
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
            10 => {
                let n = s.u32()? as usize;
                if n != funcs.len() {
                    return Err(bad("as many bodies as functions"));
                }
                for ty in funcs.iter().copied() {
                    let size = s.u32()? as usize;
                    let mut f = R { b: s.take(size)?, i: 0 };
                    let mut locals = Vec::new();
                    for _ in 0..f.u32()? {
                        let count = f.u32()?;
                        let t = f.u8()?;
                        if locals.len() + count as usize > 50_000 {
                            return Err(bad("too many locals"));
                        }
                        locals.extend(std::iter::repeat_n(t, count as usize));
                    }
                    let code = f.b[f.i..].to_vec();
                    let (ends, elses) = jumps(&code)?;
                    m.bodies.push(Body { ty, locals, code, ends, elses });
                }
            }
            11 => {
                for _ in 0..s.u32()? {
                    if s.u32()? != 0 {
                        return Err(bad("a data segment this machine does not read"));
                    }
                    let at = s.constant()? as u32;
                    let bytes = s.vec_bytes()?;
                    m.data.push((at, bytes));
                }
            }
            _ => {}
        }
    }
    if m.start == usize::MAX {
        return Err(bad("no `_start`"));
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

/// `wasm` run as a WASI program, `input` its standard input, with `fuel` instructions at most.
pub fn run(wasm: &[u8], input: &[u8], fuel: u64) -> Result<Run, Trap> {
    let m = parse(wasm)?;
    if m.pages > PAGES {
        return Err(Trap::Memory);
    }
    let mut mem = vec![0u8; m.pages as usize * 65536];
    for (at, bytes) in &m.data {
        let at = *at as usize;
        let dst = mem.get_mut(at..at + bytes.len()).ok_or(Trap::Memory)?;
        dst.copy_from_slice(bytes);
    }
    let mut vm = Vm {
        m: &m,
        mem,
        globals: m.globals.clone(),
        stack: Vec::new(),
        locals: Vec::new(),
        labels: Vec::new(),
        frames: Vec::new(),
        input,
        read: 0,
        out: Vec::new(),
        err: Vec::new(),
        fuel,
    };
    let code = match vm.call(m.start)? {
        Host::Go => vm.go()?,
        Host::Exit(code) => code,
    };
    Ok(Run { code, out: vm.out, err: vm.err, fuel: fuel - vm.fuel })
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
    fn pop(&mut self) -> u64 {
        self.stack.pop().unwrap_or(0)
    }

    fn push(&mut self, x: u64) {
        self.stack.push(x);
    }

    /// Function `i` called with its arguments on the stack.
    fn call(&mut self, i: usize) -> Result<Host, Trap> {
        let imports = self.m.imports.len();
        if i < imports {
            return self.host(i);
        }
        let body = &self.m.bodies.get(i - imports).ok_or_else(|| bad("a call to no function"))?;
        let (params, results) = &self.m.types[body.ty as usize];
        if self.frames.len() >= DEPTH {
            return Err(Trap::Stack);
        }
        let base = self.locals.len();
        let at = self
            .stack
            .len()
            .checked_sub(params.len())
            .ok_or_else(|| bad("a call short of arguments"))?;
        self.locals.extend(self.stack.drain(at..));
        self.locals.extend(std::iter::repeat_n(0, body.locals.len()));
        self.frames.push(Frame {
            body: i - imports,
            pc: 0,
            locals: base,
            labels: self.labels.len(),
            height: self.stack.len(),
            results: results.len(),
        });
        Ok(Host::Go)
    }

    fn host(&mut self, i: usize) -> Result<Host, Trap> {
        let name = self.m.imports[i].0.as_str();
        if name == "proc_exit" {
            let code = self.pop() as u32 as i32;
            return Ok(Host::Exit(code));
        }
        let done = self.pop() as u32 as usize;
        let n = self.pop() as u32 as usize;
        let iovs = self.pop() as u32 as usize;
        let fd = self.pop() as u32;
        let mut total = 0usize;
        let errno = match (name, fd) {
            ("fd_write", 1 | 2) => {
                for k in 0..n {
                    let ptr = self.load32(iovs + 8 * k)? as usize;
                    let len = self.load32(iovs + 8 * k + 4)? as usize;
                    let bytes = self.mem.get(ptr..ptr + len).ok_or(Trap::Memory)?.to_vec();
                    if fd == 1 {
                        self.out.extend(bytes)
                    } else {
                        self.err.extend(bytes)
                    }
                    total += len;
                }
                0
            }
            ("fd_read", 0) => {
                for k in 0..n {
                    let ptr = self.load32(iovs + 8 * k)? as usize;
                    let len = self.load32(iovs + 8 * k + 4)? as usize;
                    let take = len.min(self.input.len() - self.read);
                    let dst = self.mem.get_mut(ptr..ptr + take).ok_or(Trap::Memory)?;
                    dst.copy_from_slice(&self.input[self.read..self.read + take]);
                    self.read += take;
                    total += take;
                }
                0
            }
            _ => 8,
        };
        self.store32(done, total as u32)?;
        self.push(errno);
        Ok(Host::Go)
    }

    fn load32(&self, at: usize) -> Result<u32, Trap> {
        let s = self.mem.get(at..at + 4).ok_or(Trap::Memory)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn store32(&mut self, at: usize, x: u32) -> Result<(), Trap> {
        let s = self.mem.get_mut(at..at + 4).ok_or(Trap::Memory)?;
        s.copy_from_slice(&x.to_le_bytes());
        Ok(())
    }

    /// The address an access of `n` bytes at `base + offset` touches, if it is in memory.
    fn addr(&self, base: u64, offset: u32, n: usize) -> Result<usize, Trap> {
        let at = (base as u32 as u64) + u64::from(offset);
        let at = usize::try_from(at).map_err(|_| Trap::Memory)?;
        if at + n > self.mem.len() {
            return Err(Trap::Memory);
        }
        Ok(at)
    }

    /// A branch to label `depth` (0: the innermost).
    fn branch(&mut self, depth: usize) -> Result<usize, Trap> {
        let at =
            self.labels.len().checked_sub(depth + 1).ok_or_else(|| bad("a branch to no label"))?;
        let Label { to, height, carry, again } = self.labels[at];
        let keep = self.stack.split_off(self.stack.len() - carry.min(self.stack.len()));
        self.stack.truncate(height);
        self.stack.extend(keep);
        // A loop's label stays (the loop begins again); a block's is left with it.
        self.labels.truncate(if again { at + 1 } else { at });
        Ok(to)
    }

    /// Runs until the outermost call returns; the exit code (0 if `_start` just returns).
    fn go(&mut self) -> Result<i32, Trap> {
        while let Some(fr) = self.frames.last() {
            let (bi, pc, lbase) = (fr.body, fr.pc, fr.locals);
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
                    let cond = self.pop() as u32;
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
                    let frame_labels = self.frames.last().map_or(0, |f| f.labels);
                    if self.labels.len() > frame_labels {
                        self.labels.pop();
                    } else {
                        self.ret();
                        continue;
                    }
                }
                0x0c => {
                    let d = r.u32()? as usize;
                    r.i = self.branch(d)?;
                }
                0x0d => {
                    let d = r.u32()? as usize;
                    if self.pop() as u32 != 0 {
                        r.i = self.branch(d)?;
                    }
                }
                0x0f => {
                    self.ret();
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
                    self.pop();
                }
                0x1b => {
                    let c = self.pop() as u32;
                    let y = self.pop();
                    let x = self.pop();
                    self.push(if c != 0 { x } else { y });
                }
                0x20 => {
                    let i = r.u32()? as usize;
                    let v = *self.locals.get(lbase + i).ok_or_else(|| bad("no such local"))?;
                    self.push(v);
                }
                0x21 | 0x22 => {
                    let i = r.u32()? as usize;
                    let v = if op == 0x21 { self.pop() } else { *self.stack.last().unwrap_or(&0) };
                    *self.locals.get_mut(lbase + i).ok_or_else(|| bad("no such local"))? = v;
                }
                0x23 => {
                    let i = r.u32()? as usize;
                    let v = *self.globals.get(i).ok_or_else(|| bad("no such global"))?;
                    self.push(v);
                }
                0x24 => {
                    let i = r.u32()? as usize;
                    let v = self.pop();
                    *self.globals.get_mut(i).ok_or_else(|| bad("no such global"))? = v;
                }
                0x28..=0x35 => {
                    r.u32()?;
                    let offset = r.u32()?;
                    let base = self.pop();
                    let n = match op {
                        0x28 | 0x2a | 0x34 | 0x35 => 4,
                        0x29 | 0x2b => 8,
                        0x2c | 0x2d | 0x30 | 0x31 => 1,
                        _ => 2,
                    };
                    let at = self.addr(base, offset, n)?;
                    let mut raw = [0u8; 8];
                    raw[..n].copy_from_slice(&self.mem[at..at + n]);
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
                    let v = self.pop();
                    let base = self.pop();
                    let n = match op {
                        0x36 | 0x38 | 0x3e => 4,
                        0x37 | 0x39 => 8,
                        0x3a | 0x3c => 1,
                        _ => 2,
                    };
                    let at = self.addr(base, offset, n)?;
                    self.mem[at..at + n].copy_from_slice(&v.to_le_bytes()[..n]);
                }
                0x3f => {
                    r.u8()?;
                    self.push((self.mem.len() / 65536) as u64);
                }
                0x40 => {
                    r.u8()?;
                    let add = self.pop() as u32;
                    let had = (self.mem.len() / 65536) as u32;
                    match had.checked_add(add).filter(|p| *p <= PAGES) {
                        Some(p) => {
                            self.mem.resize(p as usize * 65536, 0);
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
                    let x = self.pop() as u32;
                    self.push(bool(x == 0));
                }
                0x46..=0x4f => {
                    let y = self.pop() as u32;
                    let x = self.pop() as u32;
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
                    let x = self.pop();
                    self.push(bool(x == 0));
                }
                0x51..=0x5a => {
                    let y = self.pop();
                    let x = self.pop();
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
                    let y = f(self.pop());
                    let x = f(self.pop());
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
                    let x = self.pop() as u32;
                    self.push(u64::from(match op {
                        0x67 => x.leading_zeros(),
                        0x68 => x.trailing_zeros(),
                        _ => x.count_ones(),
                    }));
                }
                0x6a..=0x78 => {
                    let y = self.pop() as u32;
                    let x = self.pop() as u32;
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
                    let x = self.pop();
                    self.push(u64::from(match op {
                        0x79 => x.leading_zeros(),
                        0x7a => x.trailing_zeros(),
                        _ => x.count_ones(),
                    }));
                }
                0x7c..=0x8a => {
                    let y = self.pop();
                    let x = self.pop();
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
                    let x = f(self.pop());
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
                    let y = f(self.pop());
                    let x = f(self.pop());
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
                    let x = self.pop() as u32;
                    self.push(u64::from(x));
                }
                0xac => {
                    let x = self.pop() as u32 as i32;
                    self.push(i64::from(x) as u64);
                }
                0xad => {
                    let x = self.pop() as u32;
                    self.push(u64::from(x));
                }
                0xb0 => {
                    let x = f(self.pop());
                    if x.is_nan() {
                        return Err(Trap::Conversion);
                    }
                    if !(-9_223_372_036_854_775_808.0..9_223_372_036_854_775_808.0).contains(&x) {
                        return Err(Trap::Conversion);
                    }
                    self.push(x as i64 as u64);
                }
                0xb7 => {
                    let x = self.pop() as u32 as i32;
                    self.push(b(f64::from(x)));
                }
                0xb8 => {
                    let x = self.pop() as u32;
                    self.push(b(f64::from(x)));
                }
                0xb9 => {
                    let x = self.pop() as i64;
                    self.push(b(x as f64));
                }
                0xba => {
                    let x = self.pop();
                    self.push(b(x as f64));
                }
                0xb6 => {
                    let x = f(self.pop()) as f32;
                    self.push(u64::from(x.to_bits()));
                }
                0xbb => {
                    let x = f32::from_bits(self.pop() as u32);
                    self.push(b(f64::from(x)));
                }
                0xbd | 0xbf => {}
                0xfc => {
                    let sub = r.u32()?;
                    match sub {
                        10 => {
                            r.u8()?;
                            r.u8()?;
                            let n = self.pop() as u32 as usize;
                            let src = self.pop();
                            let dst = self.pop();
                            let s = self.addr(src, 0, n)?;
                            let d = self.addr(dst, 0, n)?;
                            self.mem.copy_within(s..s + n, d);
                        }
                        11 => {
                            r.u8()?;
                            let n = self.pop() as u32 as usize;
                            let v = self.pop() as u8;
                            let dst = self.pop();
                            let d = self.addr(dst, 0, n)?;
                            self.mem[d..d + n].fill(v);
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

    /// The function in the innermost frame returns: its results go on its caller's stack.
    fn ret(&mut self) {
        let Some(fr) = self.frames.pop() else { return };
        let keep = self.stack.split_off(self.stack.len() - fr.results.min(self.stack.len()));
        self.stack.truncate(fr.height);
        self.stack.extend(keep);
        self.labels.truncate(fr.labels);
        self.locals.truncate(fr.locals);
    }
}
