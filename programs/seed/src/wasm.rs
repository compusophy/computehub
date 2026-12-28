//! Writing wasm: numbers in LEB128, instructions, and a function's code.

/// `n` in unsigned LEB128 onto `out`.
pub fn uleb(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// `n` in signed LEB128 onto `out`.
pub fn sleb(out: &mut Vec<u8>, mut n: i64) {
    loop {
        let b = (n & 0x7f) as u8;
        n >>= 7;
        let done = (n == 0 && b & 0x40 == 0) || (n == -1 && b & 0x40 != 0);
        if done {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// A name or a byte string: its length, then its bytes.
pub fn bytes(out: &mut Vec<u8>, b: &[u8]) {
    uleb(out, b.len() as u64);
    out.extend_from_slice(b);
}

/// A section: its id, its length, its body.
pub fn section(out: &mut Vec<u8>, id: u8, body: &[u8]) {
    out.push(id);
    bytes(out, body);
}

pub const I32: u8 = 0x7f;
pub const I64: u8 = 0x7e;
pub const F64: u8 = 0x7c;
pub const EMPTY: u8 = 0x40;

/// A function's code as it is written.
#[derive(Clone, Debug, Default)]
pub struct Code {
    pub b: Vec<u8>,
}

impl Code {
    pub fn op(&mut self, op: u8) -> &mut Self {
        self.b.push(op);
        self
    }

    pub fn i32c(&mut self, n: i32) -> &mut Self {
        self.b.push(0x41);
        sleb(&mut self.b, i64::from(n));
        self
    }

    pub fn i64c(&mut self, n: i64) -> &mut Self {
        self.b.push(0x42);
        sleb(&mut self.b, n);
        self
    }

    pub fn f64c(&mut self, x: f64) -> &mut Self {
        self.b.push(0x44);
        self.b.extend_from_slice(&x.to_le_bytes());
        self
    }

    fn with(&mut self, op: u8, n: u32) -> &mut Self {
        self.b.push(op);
        uleb(&mut self.b, u64::from(n));
        self
    }

    pub fn get(&mut self, local: u32) -> &mut Self {
        self.with(0x20, local)
    }

    pub fn set(&mut self, local: u32) -> &mut Self {
        self.with(0x21, local)
    }

    pub fn tee(&mut self, local: u32) -> &mut Self {
        self.with(0x22, local)
    }

    pub fn gget(&mut self, g: u32) -> &mut Self {
        self.with(0x23, g)
    }

    pub fn gset(&mut self, g: u32) -> &mut Self {
        self.with(0x24, g)
    }

    pub fn call(&mut self, f: u32) -> &mut Self {
        self.with(0x10, f)
    }

    pub fn br(&mut self, depth: u32) -> &mut Self {
        self.with(0x0c, depth)
    }

    pub fn br_if(&mut self, depth: u32) -> &mut Self {
        self.with(0x0d, depth)
    }

    /// A block, loop or if with no result (`kind` 0x02, 0x03, 0x04) or with one (`ty`).
    pub fn open(&mut self, kind: u8, ty: u8) -> &mut Self {
        self.b.extend([kind, ty]);
        self
    }

    pub fn end(&mut self) -> &mut Self {
        self.op(0x0b)
    }

    /// A load or store: the instruction, the alignment (as a power of two) and the offset.
    pub fn mem(&mut self, op: u8, align: u32, offset: u32) -> &mut Self {
        self.b.push(op);
        uleb(&mut self.b, u64::from(align));
        uleb(&mut self.b, u64::from(offset));
        self
    }

    pub fn copy(&mut self) -> &mut Self {
        self.b.extend([0xfc, 0x0a, 0x00, 0x00]);
        self
    }
}
