//! From a program read whole to a wasm module: types checked as the code is written.
//!
//! The module imports WASI's `fd_write`, `fd_read` and `proc_exit` and exports `memory` and
//! `_start` (the program's `main`). Every variable is a wasm local, so the engine that runs the
//! module keeps it in a register. Arrays and structs live in one heap that only grows: an array is
//! a header of 12 bytes (its length, its room, where its elements are), a struct a slot of 8 bytes
//! a field. The first kilobyte is the runtime's own (the vector WASI writes through); the program's
//! strings follow, each laid out as an array, then the heap.
//!
//! What can go wrong as it runs stops it with a code of its own (`fail`): it never goes on wrong.

use crate::Error;
use crate::parse::{Ast, E, Expr, Id, S, Stmt, TypeExpr};
use crate::wasm::{Code, EMPTY, F64, I32, I64, bytes, section, sleb, uleb};

/// A value's type. An array names its element type in [`Types::arrays`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Void,
    Int,
    Float,
    Byte,
    Bool,
    Array(u32),
    Struct(u32),
}

/// The codes a program stops with when something goes wrong as it runs.
pub mod codes {
    pub const INDEX: i32 = 101;
    pub const DIVIDE: i32 = 102;
    pub const MEMORY: i32 = 103;
    pub const FLOAT: i32 = 104;
    pub const BYTE: i32 = 105;
    pub const NULL: i32 = 106;
    pub const NO_RETURN: i32 = 107;
    pub const LENGTH: i32 = 108;
    pub const WRITE: i32 = 109;
    pub const READ: i32 = 110;
}

/// The message each code is said with, in its order.
const MESSAGES: [(i32, &str); 10] = [
    (codes::INDEX, "seed: an index past the end\n"),
    (codes::DIVIDE, "seed: a division by zero\n"),
    (codes::MEMORY, "seed: out of memory\n"),
    (codes::FLOAT, "seed: a float that is no whole number in reach\n"),
    (codes::BYTE, "seed: a byte out of 0 to 255\n"),
    (codes::NULL, "seed: a struct or array never made\n"),
    (codes::NO_RETURN, "seed: a function that ended without its value\n"),
    (codes::LENGTH, "seed: an array of a length below zero\n"),
    (codes::WRITE, "seed: could not write\n"),
    (codes::READ, "seed: could not read\n"),
];

// The functions: WASI's three, then the runtime's, then the program's in their order.
const FD_WRITE: u32 = 0;
const FD_READ: u32 = 1;
const PROC_EXIT: u32 = 2;
const ALLOC: u32 = 3;
const ARR_NEW: u32 = 4;
const PUSH_SLOT: u32 = 5;
const FAIL: u32 = 6;
const WRITE: u32 = 7;
const READ: u32 = 8;
const IDIV: u32 = 9;
const IREM: u32 = 10;
const FTOI: u32 = 11;
const ITOB: u32 = 12;
const RUNTIME: u32 = 13;

/// Where the vector WASI reads and writes through is, and the count it says back.
const IOV: i32 = 16;
const DONE: i32 = 24;
/// Where the program's strings begin.
const DATA: u32 = 1024;

/// The array types used, by their element type.
#[derive(Default)]
struct Types {
    arrays: Vec<Ty>,
}

impl Types {
    fn array(&mut self, elem: Ty) -> Ty {
        let at = self.arrays.iter().position(|t| *t == elem).unwrap_or_else(|| {
            self.arrays.push(elem);
            self.arrays.len() - 1
        });
        Ty::Array(at as u32)
    }

    fn elem(&self, t: Ty) -> Option<Ty> {
        match t {
            Ty::Array(i) => Some(self.arrays[i as usize]),
            _ => None,
        }
    }
}

/// The wasm type a value of `t` is kept as (none for nothing).
fn val(t: Ty) -> Option<u8> {
    match t {
        Ty::Void => None,
        Ty::Int => Some(I64),
        Ty::Float => Some(F64),
        _ => Some(I32),
    }
}

/// The bytes an element of `t` takes in an array.
fn size(t: Ty) -> u32 {
    match t {
        Ty::Int | Ty::Float => 8,
        Ty::Byte | Ty::Bool => 1,
        _ => 4,
    }
}

/// The load and the store of a value of `t`, and their alignment.
fn access(t: Ty) -> (u8, u8, u32) {
    match t {
        Ty::Int => (0x29, 0x37, 3),
        Ty::Float => (0x2b, 0x39, 3),
        Ty::Byte | Ty::Bool => (0x2d, 0x3a, 0),
        _ => (0x28, 0x36, 2),
    }
}

/// A function's signature: its parameters' types and its result's.
#[derive(Clone, Debug, PartialEq)]
struct Sig {
    params: Vec<Ty>,
    ret: Ty,
}

/// A function of the runtime: its parameters', results' and locals' types, and its code.
type Helper = (Vec<u8>, Vec<u8>, Vec<u8>, Code);

/// What a label in the code being written is, for `break` and `continue`.
#[derive(Clone, Copy, PartialEq)]
enum Label {
    Other,
    Exit,
    Top,
}

/// The module being written: the program, its types, its strings, its functions' signatures.
struct M<'a> {
    ast: &'a Ast,
    types: Types,
    structs: Vec<Vec<(String, Ty)>>,
    sigs: Vec<Sig>,
    strings: Vec<Vec<u8>>,
}

/// One function being written: its locals' types (its parameters first), the names in reach,
/// the labels it is inside, its code, and its result's type.
struct F {
    locals: Vec<u8>,
    names: Vec<(String, u32, Ty)>,
    labels: Vec<Label>,
    code: Code,
    ret: Ty,
    /// The two locals an element's address is worked out in (an array, an index), once needed.
    scratch: Option<(u32, u32)>,
    /// The local a value being pushed waits in while its place is made, one for each wasm type
    /// (i32, i64, f64), once needed.
    held: [Option<u32>; 3],
}

impl F {
    fn local(&mut self, t: Ty) -> u32 {
        self.locals.push(val(t).unwrap_or(I32));
        (self.locals.len() - 1) as u32
    }

    /// The two locals an access works in (an i32 for where, an i64 for which element), made
    /// at the first access.
    fn scratch(&mut self) -> (u32, u32) {
        if let Some(s) = self.scratch {
            return s;
        }
        self.locals.extend([I32, I64]);
        let n = self.locals.len() as u32;
        self.scratch = Some((n - 2, n - 1));
        (n - 2, n - 1)
    }

    /// The local a pushed value of type `t` waits in.
    fn held(&mut self, t: Ty) -> u32 {
        let k = match val(t) {
            Some(I64) => 1,
            Some(F64) => 2,
            _ => 0,
        };
        match self.held[k] {
            Some(l) => l,
            None => {
                let l = self.local(t);
                self.held[k] = Some(l);
                l
            }
        }
    }

    fn lookup(&self, name: &str) -> Option<(u32, Ty)> {
        self.names.iter().rev().find(|n| n.0 == name).map(|n| (n.1, n.2))
    }
}

/// `ast` as a wasm module.
pub fn module(ast: &Ast) -> Result<Vec<u8>, Error> {
    let mut m = M {
        ast,
        types: Types::default(),
        structs: Vec::new(),
        sigs: Vec::new(),
        strings: Vec::new(),
    };
    m.strings.extend(MESSAGES.iter().map(|(_, s)| s.as_bytes().to_vec()));
    // Structs first (their fields may name each other), then every signature.
    for (i, s) in ast.structs.iter().enumerate() {
        if ast.structs[..i].iter().any(|o| o.name == s.name) {
            return Err(Error::at(401, s.at, &format!("`{}` is made twice", s.name)));
        }
    }
    for s in &ast.structs {
        let mut fields = Vec::new();
        for (name, t) in &s.fields {
            if fields.iter().any(|(n, _): &(String, Ty)| n == name) {
                return Err(Error::at(402, s.at, &format!("`{}` has two fields `{name}`", s.name)));
            }
            let t = m.ty(t)?;
            fields.push((name.clone(), t));
        }
        m.structs.push(fields);
    }
    for (i, f) in ast.fns.iter().enumerate() {
        if ast.fns[..i].iter().any(|o| o.name == f.name) || BUILTINS.contains(&f.name.as_str()) {
            return Err(Error::at(403, f.at, &format!("`{}` is made twice", f.name)));
        }
        let params = f.params.iter().map(|p| m.ty(&p.1)).collect::<Result<Vec<_>, _>>()?;
        let ret = match &f.ret {
            Some(t) => m.ty(t)?,
            None => Ty::Void,
        };
        m.sigs.push(Sig { params, ret });
    }
    let main = ast.fns.iter().position(|f| f.name == "main");
    let Some(main) = main.filter(|i| m.sigs[*i] == Sig { params: Vec::new(), ret: Ty::Void })
    else {
        return Err(Error::at(
            404,
            0,
            "a program has `fn main()`, which takes nothing and gives nothing",
        ));
    };
    let mut bodies = Vec::new();
    for (i, f) in ast.fns.iter().enumerate() {
        bodies.push(m.function(i, &f.params, &f.body)?);
    }
    Ok(m.finish(main as u32 + RUNTIME, bodies))
}

/// The functions every program has.
const BUILTINS: [&str; 11] =
    ["read", "write", "exit", "push", "int", "float", "byte", "sqrt", "bits", "unbits", "single"];

impl M<'_> {
    fn ty(&mut self, t: &TypeExpr) -> Result<Ty, Error> {
        Ok(match t {
            TypeExpr::Array(inner) => {
                let e = self.ty(inner)?;
                self.types.array(e)
            }
            TypeExpr::Named(n, at) => match n.as_str() {
                "int" => Ty::Int,
                "float" => Ty::Float,
                "byte" => Ty::Byte,
                "bool" => Ty::Bool,
                _ => match self.ast.structs.iter().position(|s| s.name == *n) {
                    Some(i) => Ty::Struct(i as u32),
                    None => return Err(Error::at(405, *at, &format!("no type `{n}`"))),
                },
            },
        })
    }

    fn show(&self, t: Ty) -> String {
        match t {
            Ty::Void => "nothing".into(),
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Byte => "byte".into(),
            Ty::Bool => "bool".into(),
            Ty::Array(i) => format!("[{}]", self.show(self.types.arrays[i as usize])),
            Ty::Struct(i) => self.ast.structs[i as usize].name.clone(),
        }
    }

    fn string(&mut self, s: &[u8]) -> u32 {
        let at = self.strings.iter().position(|x| x == s).unwrap_or_else(|| {
            self.strings.push(s.to_vec());
            self.strings.len() - 1
        });
        self.string_at(at)
    }

    /// Where string `i` is laid out: each a header of 12 bytes and its bytes, on 8 bytes.
    fn string_at(&self, i: usize) -> u32 {
        let mut at = DATA;
        for s in &self.strings[..i] {
            at += (12 + s.len() as u32).div_ceil(8) * 8;
        }
        at
    }

    fn function(
        &mut self,
        i: usize,
        params: &[(String, TypeExpr)],
        body: &[S],
    ) -> Result<(Vec<u8>, Code), Error> {
        let sig = self.sigs[i].clone();
        let mut f = F {
            locals: Vec::new(),
            names: Vec::new(),
            labels: Vec::new(),
            code: Code::default(),
            ret: sig.ret,
            scratch: None,
            held: [None; 3],
        };
        for ((name, _), t) in params.iter().zip(&sig.params) {
            let l = f.local(*t);
            f.names.push((name.clone(), l, *t));
        }
        self.block(&mut f, body)?;
        if sig.ret != Ty::Void {
            self.fail(&mut f.code, codes::NO_RETURN);
            f.code.op(0x00);
        }
        let n = params.len();
        Ok((f.locals[n..].to_vec(), f.code))
    }

    fn fail(&mut self, c: &mut Code, code: i32) {
        let msg = MESSAGES.iter().position(|m| m.0 == code).expect("a code with a message");
        let at = self.string_at(msg);
        c.i32c(code).i32c(at as i32).call(FAIL);
    }

    fn block(&mut self, f: &mut F, body: &[S]) -> Result<(), Error> {
        let mark = f.names.len();
        for s in body {
            self.stmt(f, s)?;
        }
        f.names.truncate(mark);
        Ok(())
    }

    fn wrong(&self, at: u32, want: Ty, got: Ty, what: &str) -> Error {
        Error::at(
            406,
            at,
            &format!("{what} is {}, where {} was wanted", self.show(got), self.show(want)),
        )
    }

    fn stmt(&mut self, f: &mut F, s: &S) -> Result<(), Error> {
        match &s.kind {
            Stmt::Let(name, t, e) => {
                let got = self.expr(f, *e)?;
                if let Some(t) = t {
                    let want = self.ty(t)?;
                    if want != got {
                        return Err(self.wrong(s.at, want, got, &format!("`{name}`")));
                    }
                }
                if got == Ty::Void {
                    return Err(Error::at(407, s.at, &format!("`{name}` would hold nothing")));
                }
                let l = f.local(got);
                f.code.set(l);
                f.names.push((name.clone(), l, got));
            }
            Stmt::Assign(target, v) => self.assign(f, *target, *v)?,
            Stmt::If(cond, then, otherwise) => {
                self.cond(f, *cond)?;
                f.code.open(0x04, EMPTY);
                f.labels.push(Label::Other);
                self.block(f, then)?;
                if !otherwise.is_empty() {
                    f.code.op(0x05);
                    self.block(f, otherwise)?;
                }
                f.labels.pop();
                f.code.end();
            }
            Stmt::While(cond, body) => {
                f.code.open(0x02, EMPTY).open(0x03, EMPTY);
                f.labels.extend([Label::Exit, Label::Top]);
                self.cond(f, *cond)?;
                f.code.op(0x45).br_if(1);
                self.block(f, body)?;
                f.code.br(0).end().end();
                f.labels.truncate(f.labels.len() - 2);
            }
            Stmt::Return(e) => {
                let got = match e {
                    Some(e) => self.expr(f, *e)?,
                    None => Ty::Void,
                };
                if got != f.ret {
                    return Err(self.wrong(s.at, f.ret, got, "what is given back"));
                }
                f.code.op(0x0f);
            }
            Stmt::Break | Stmt::Continue => {
                let want = if s.kind == Stmt::Break { Label::Exit } else { Label::Top };
                let Some(at) = f.labels.iter().rposition(|l| *l == want) else {
                    return Err(Error::at(
                        408,
                        s.at,
                        "`break` and `continue` are for inside a `while`",
                    ));
                };
                let depth = (f.labels.len() - 1 - at) as u32;
                f.code.br(depth);
            }
            Stmt::Expr(e) => {
                if self.expr(f, *e)? != Ty::Void {
                    f.code.op(0x1a);
                }
            }
        }
        Ok(())
    }

    fn cond(&mut self, f: &mut F, e: Id) -> Result<(), Error> {
        let t = self.expr(f, e)?;
        if t != Ty::Bool {
            return Err(self.wrong(self.at(e), Ty::Bool, t, "a condition"));
        }
        Ok(())
    }

    fn at(&self, e: Id) -> u32 {
        self.ast.exprs[e as usize].at
    }

    fn assign(&mut self, f: &mut F, target: Id, v: Id) -> Result<(), Error> {
        let E { kind, at } = &self.ast.exprs[target as usize];
        match kind {
            Expr::Var(name) => {
                let Some((l, t)) = f.lookup(name) else {
                    return Err(Error::at(409, *at, &format!("no `{name}` here")));
                };
                let got = self.expr(f, v)?;
                if got != t {
                    return Err(self.wrong(*at, t, got, "the value"));
                }
                f.code.set(l);
            }
            Expr::Index(a, i) => {
                let t = self.element(f, *a, *i)?;
                let got = self.expr(f, v)?;
                if got != t {
                    return Err(self.wrong(*at, t, got, "the value"));
                }
                let (_, store, align) = access(t);
                f.code.mem(store, align, 0);
            }
            Expr::Field(e, name) => {
                let (t, offset) = self.field(f, *e, name, *at)?;
                let got = self.expr(f, v)?;
                if got != t {
                    return Err(self.wrong(*at, t, got, "the value"));
                }
                let (_, store, align) = access(t);
                f.code.mem(store, align, offset);
            }
            _ => {
                return Err(Error::at(
                    410,
                    *at,
                    "only a name, an element or a field is given a value",
                ));
            }
        }
        Ok(())
    }

    /// The address of element `i` of array `a` onto the stack; its type.
    fn element(&mut self, f: &mut F, a: Id, i: Id) -> Result<Ty, Error> {
        let t = self.expr(f, a)?;
        let Some(elem) = self.types.elem(t) else {
            return Err(Error::at(411, self.at(a), &format!("{} is no array", self.show(t))));
        };
        let it = self.expr(f, i)?;
        if it != Ty::Int {
            return Err(self.wrong(self.at(i), Ty::Int, it, "an index"));
        }
        // The address in place, not by a call: the array made sure of, the index inside it.
        let (ta, ti) = f.scratch();
        let (null, index) = (self.message(codes::NULL), self.message(codes::INDEX));
        let c = &mut f.code;
        c.set(ti).tee(ta).op(0x45).open(0x04, EMPTY).i32c(codes::NULL).i32c(null).call(FAIL).end();
        c.get(ti).get(ta).mem(0x28, 2, 0).op(0xad).op(0x5a);
        c.open(0x04, EMPTY).i32c(codes::INDEX).i32c(index).call(FAIL).end();
        c.get(ta).mem(0x28, 2, 8).get(ti).op(0xa7);
        match size(elem) {
            1 => {}
            4 => _ = c.i32c(2).op(0x74),
            _ => _ = c.i32c(3).op(0x74),
        }
        c.op(0x6a);
        Ok(elem)
    }

    /// The struct or array on the stack made sure of in place, not by a call (which no engine
    /// need inline): one never made stops the program.
    fn sure(&mut self, f: &mut F) {
        let (ta, _) = f.scratch();
        let null = self.message(codes::NULL);
        let c = &mut f.code;
        c.tee(ta).op(0x45).open(0x04, EMPTY).i32c(codes::NULL).i32c(null).call(FAIL).end().get(ta);
    }

    /// Where the message of `code` is.
    fn message(&self, code: i32) -> i32 {
        self.string_at(MESSAGES.iter().position(|m| m.0 == code).expect("a code with a message"))
            as i32
    }

    /// The struct `e` onto the stack, made sure of; the type and offset of its field `name`.
    fn field(&mut self, f: &mut F, e: Id, name: &str, at: u32) -> Result<(Ty, u32), Error> {
        let t = self.expr(f, e)?;
        self.field_of(f, t, name, at)
    }

    /// A struct of type `t` on the stack, made sure of; the type and offset of its field `name`.
    fn field_of(&mut self, f: &mut F, t: Ty, name: &str, at: u32) -> Result<(Ty, u32), Error> {
        let Ty::Struct(s) = t else {
            return Err(Error::at(412, at, &format!("{} has no field `{name}`", self.show(t))));
        };
        let fields = &self.structs[s as usize];
        let Some(i) = fields.iter().position(|x| x.0 == name) else {
            return Err(Error::at(412, at, &format!("{} has no field `{name}`", self.show(t))));
        };
        let ft = fields[i].1;
        self.sure(f);
        Ok((ft, 8 * i as u32))
    }

    fn expr(&mut self, f: &mut F, e: Id) -> Result<Ty, Error> {
        let E { kind, at } = &self.ast.exprs[e as usize];
        let at = *at;
        Ok(match kind {
            Expr::Int(n) => {
                f.code.i64c(*n);
                Ty::Int
            }
            Expr::Float(x) => {
                f.code.f64c(*x);
                Ty::Float
            }
            Expr::Bool(b) => {
                f.code.i32c(i32::from(*b));
                Ty::Bool
            }
            Expr::Char(c) => {
                f.code.i32c(i32::from(*c));
                Ty::Byte
            }
            Expr::Str(s) => {
                let addr = self.string(s);
                f.code.i32c(addr as i32);
                self.types.array(Ty::Byte)
            }
            Expr::Var(name) => {
                let Some((l, t)) = f.lookup(name) else {
                    return Err(Error::at(409, at, &format!("no `{name}` here")));
                };
                f.code.get(l);
                t
            }
            Expr::Unary(op, x) => match *op {
                "-" => {
                    let got = self.expr(f, *x)?;
                    match got {
                        // (Times -1: as int wraps, the least int is its own negative.)
                        Ty::Int => f.code.i64c(-1).op(0x7e),
                        Ty::Float => f.code.op(0x9a),
                        _ => return Err(self.wrong(at, Ty::Int, got, "what `-` is before")),
                    };
                    got
                }
                _ => {
                    let got = self.expr(f, *x)?;
                    if got != Ty::Bool {
                        return Err(self.wrong(at, Ty::Bool, got, "what `!` is before"));
                    }
                    f.code.op(0x45);
                    Ty::Bool
                }
            },
            Expr::Binary(op, l, r) => self.binary(f, op, *l, *r, at)?,
            Expr::Call(name, args) => self.call(f, name, args, at)?,
            Expr::Index(a, i) => {
                let t = self.element(f, *a, *i)?;
                let (load, _, align) = access(t);
                f.code.mem(load, align, 0);
                t
            }
            Expr::Field(x, name) => {
                let t = self.expr(f, *x)?;
                // An array's length is its field `len`.
                if self.types.elem(t).is_some() && name == "len" {
                    self.sure(f);
                    f.code.mem(0x28, 2, 0).op(0xad);
                    Ty::Int
                } else {
                    let (ft, offset) = self.field_of(f, t, name, at)?;
                    let (load, _, align) = access(ft);
                    f.code.mem(load, align, offset);
                    ft
                }
            }
            Expr::New(t, n) => {
                let elem = self.ty(t)?;
                let nt = self.expr(f, *n)?;
                if nt != Ty::Int {
                    return Err(self.wrong(self.at(*n), Ty::Int, nt, "a length"));
                }
                f.code.i32c(size(elem) as i32).call(ARR_NEW);
                self.types.array(elem)
            }
            Expr::Lit(name, fields) => {
                let Some(s) = self.ast.structs.iter().position(|x| x.name == *name) else {
                    return Err(Error::at(405, at, &format!("no struct `{name}`")));
                };
                let decl = self.structs[s].clone();
                let tmp = f.local(Ty::Struct(s as u32));
                f.code.i32c(8 * decl.len().max(1) as i32).call(ALLOC).set(tmp);
                for (i, (fname, v)) in fields.iter().enumerate() {
                    if fields[..i].iter().any(|x| x.0 == *fname) {
                        return Err(Error::at(414, at, &format!("`{fname}` is given twice")));
                    }
                    let Some(k) = decl.iter().position(|d| d.0 == *fname) else {
                        return Err(Error::at(412, at, &format!("{name} has no field `{fname}`")));
                    };
                    f.code.get(tmp);
                    let got = self.expr(f, *v)?;
                    if got != decl[k].1 {
                        return Err(self.wrong(self.at(*v), decl[k].1, got, &format!("`{fname}`")));
                    }
                    let (_, store, align) = access(got);
                    f.code.mem(store, align, 8 * k as u32);
                }
                f.code.get(tmp);
                Ty::Struct(s as u32)
            }
        })
    }

    fn binary(&mut self, f: &mut F, op: &str, l: Id, r: Id, at: u32) -> Result<Ty, Error> {
        if op == "&&" || op == "||" {
            self.cond(f, l)?;
            f.code.open(0x04, I32);
            if op == "&&" {
                self.cond(f, r)?;
                f.code.op(0x05).i32c(0);
            } else {
                f.code.i32c(1).op(0x05);
                self.cond(f, r)?;
            }
            f.code.end();
            return Ok(Ty::Bool);
        }
        let lt = self.expr(f, l)?;
        let rt = self.expr(f, r)?;
        if lt != rt {
            return Err(self.wrong(at, lt, rt, &format!("the right of `{op}`")));
        }
        let cmp = matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=");
        let code: Option<u8> = match (lt, op) {
            (Ty::Int, "+") => Some(0x7c),
            (Ty::Int, "-") => Some(0x7d),
            (Ty::Int, "*") => Some(0x7e),
            (Ty::Int, "&") => Some(0x83),
            (Ty::Int, "|") => Some(0x84),
            (Ty::Int, "^") => Some(0x85),
            (Ty::Int, "<<") => Some(0x86),
            (Ty::Int, ">>") => Some(0x87),
            (Ty::Int, "/") => {
                f.code.call(IDIV);
                return Ok(Ty::Int);
            }
            (Ty::Int, "%") => {
                f.code.call(IREM);
                return Ok(Ty::Int);
            }
            (Ty::Int, "==") => Some(0x51),
            (Ty::Int, "!=") => Some(0x52),
            (Ty::Int, "<") => Some(0x53),
            (Ty::Int, ">") => Some(0x55),
            (Ty::Int, "<=") => Some(0x57),
            (Ty::Int, ">=") => Some(0x59),
            (Ty::Float, "+") => Some(0xa0),
            (Ty::Float, "-") => Some(0xa1),
            (Ty::Float, "*") => Some(0xa2),
            (Ty::Float, "/") => Some(0xa3),
            (Ty::Float, "==") => Some(0x61),
            (Ty::Float, "!=") => Some(0x62),
            (Ty::Float, "<") => Some(0x63),
            (Ty::Float, ">") => Some(0x64),
            (Ty::Float, "<=") => Some(0x65),
            (Ty::Float, ">=") => Some(0x66),
            (Ty::Byte, "==") | (Ty::Bool, "==") => Some(0x46),
            (Ty::Byte, "!=") | (Ty::Bool, "!=") => Some(0x47),
            (Ty::Byte, "<") => Some(0x49),
            (Ty::Byte, ">") => Some(0x4b),
            (Ty::Byte, "<=") => Some(0x4d),
            (Ty::Byte, ">=") => Some(0x4f),
            (Ty::Bool, "&") => Some(0x71),
            (Ty::Bool, "|") => Some(0x72),
            (Ty::Bool, "^") => Some(0x73),
            _ => None,
        };
        let Some(code) = code else {
            return Err(Error::at(415, at, &format!("`{op}` is not for {}", self.show(lt))));
        };
        f.code.op(code);
        Ok(if cmp { Ty::Bool } else { lt })
    }

    fn call(&mut self, f: &mut F, name: &str, args: &[Id], at: u32) -> Result<Ty, Error> {
        let count = |n: usize| match args.len() == n {
            true => Ok(()),
            false => Err(Error::at(416, at, &format!("`{name}` takes {n}, not {}", args.len()))),
        };
        Ok(match name {
            "read" => {
                count(0)?;
                f.code.call(READ);
                self.types.array(Ty::Byte)
            }
            "write" => {
                count(1)?;
                let t = self.expr(f, args[0])?;
                let want = self.types.array(Ty::Byte);
                if t != want {
                    return Err(self.wrong(at, want, t, "what is written"));
                }
                f.code.call(WRITE);
                Ty::Void
            }
            "exit" => {
                count(1)?;
                let t = self.expr(f, args[0])?;
                if t != Ty::Int {
                    return Err(self.wrong(at, Ty::Int, t, "an exit code"));
                }
                f.code.op(0xa7).call(PROC_EXIT);
                Ty::Void
            }
            "push" => {
                count(2)?;
                let t = self.expr(f, args[0])?;
                let Some(elem) = self.types.elem(t) else {
                    return Err(Error::at(411, at, &format!("{} is no array", self.show(t))));
                };
                // The value first, then its place: a value whose making grows the array would
                // else be written where the array was.
                let v = self.expr(f, args[1])?;
                if v != elem {
                    return Err(self.wrong(at, elem, v, "what is pushed"));
                }
                let tv = f.held(elem);
                let (_, store, align) = access(elem);
                f.code.set(tv).i32c(size(elem) as i32).call(PUSH_SLOT).get(tv).mem(store, align, 0);
                Ty::Void
            }
            "int" | "float" | "byte" | "sqrt" | "bits" | "unbits" | "single" => {
                count(1)?;
                let t = self.expr(f, args[0])?;
                match (name, t) {
                    ("int", Ty::Int) | ("float", Ty::Float) | ("byte", Ty::Byte) => {}
                    ("int", Ty::Float) => _ = f.code.call(FTOI),
                    ("int", Ty::Byte | Ty::Bool) => _ = f.code.op(0xad),
                    ("float", Ty::Int) => _ = f.code.op(0xb9),
                    ("float", Ty::Byte) => _ = f.code.op(0xb8),
                    ("byte", Ty::Int) => _ = f.code.call(ITOB),
                    ("sqrt", Ty::Float) => _ = f.code.op(0x9f),
                    ("bits", Ty::Float) => _ = f.code.op(0xbd),
                    ("unbits", Ty::Int) => _ = f.code.op(0xbf),
                    // (Rounded to 32 bits and back: what arithmetic in 32-bit floats keeps.)
                    ("single", Ty::Float) => _ = f.code.op(0xb6).op(0xbb),
                    _ => {
                        return Err(Error::at(
                            417,
                            at,
                            &format!("`{name}` is not for {}", self.show(t)),
                        ));
                    }
                }
                match name {
                    "int" | "bits" => Ty::Int,
                    "byte" => Ty::Byte,
                    _ => Ty::Float,
                }
            }
            _ => {
                let Some(i) = self.ast.fns.iter().position(|x| x.name == name) else {
                    return Err(Error::at(418, at, &format!("no function `{name}`")));
                };
                let sig = self.sigs[i].clone();
                count(sig.params.len())?;
                for (a, want) in args.iter().zip(&sig.params) {
                    let got = self.expr(f, *a)?;
                    if got != *want {
                        return Err(self.wrong(self.at(*a), *want, got, "an argument"));
                    }
                }
                f.code.call(RUNTIME + i as u32);
                sig.ret
            }
        })
    }

    /// The runtime's functions: their parameters', results' and locals' types, and their code.
    fn runtime(&mut self) -> Vec<Helper> {
        let msg = |m: &M, code: i32| {
            m.string_at(MESSAGES.iter().position(|x| x.0 == code).expect("code")) as i32
        };
        let oom = msg(self, codes::MEMORY);
        let mut out = Vec::new();
        // alloc(size) -> address: the heap's top moves on, on 8 bytes, and memory grows to it.
        let mut c = Code::default();
        c.gget(0).set(1);
        c.get(1).get(0).op(0x6a).i32c(7).op(0x6a).i32c(-8).op(0x71).set(2);
        c.get(2).get(1).op(0x49).open(0x04, EMPTY).i32c(codes::MEMORY).i32c(oom).call(FAIL).end();
        c.open(0x02, EMPTY).open(0x03, EMPTY);
        c.get(2).op(0x3f).op(0x00).i32c(16).op(0x74).op(0x4d).br_if(1);
        c.get(2)
            .op(0x3f)
            .op(0x00)
            .i32c(16)
            .op(0x74)
            .op(0x6b)
            .i32c(65535)
            .op(0x6a)
            .i32c(16)
            .op(0x76);
        c.op(0x40)
            .op(0x00)
            .i32c(-1)
            .op(0x46)
            .open(0x04, EMPTY)
            .i32c(codes::MEMORY)
            .i32c(oom)
            .call(FAIL)
            .end();
        c.br(0).end().end();
        c.get(2).gset(0).get(1);
        out.push((vec![I32], vec![I32], vec![I32, I32], c));
        // arr_new(n, esize) -> array of n zeros.
        let neg = msg(self, codes::LENGTH);
        let mut c = Code::default();
        c.get(0).i64c(0).op(0x53).open(0x04, EMPTY).i32c(codes::LENGTH).i32c(neg).call(FAIL).end();
        c.get(0).get(1).op(0xad).op(0x7e).i64c(0x7fff_ffff).op(0x56);
        c.open(0x04, EMPTY).i32c(codes::MEMORY).i32c(oom).call(FAIL).end();
        c.i32c(12).call(ALLOC).set(2);
        c.get(2).get(0).op(0xa7).mem(0x36, 2, 0);
        c.get(2).get(0).op(0xa7).mem(0x36, 2, 4);
        c.get(2).get(0).op(0xa7).get(1).op(0x6c).call(ALLOC).mem(0x36, 2, 8);
        c.get(2);
        out.push((vec![I64, I32], vec![I32], vec![I32], c));
        let null = msg(self, codes::NULL);
        // push_slot(array, esize) -> address of a new last element, the room doubled when full.
        let mut c = Code::default();
        c.get(0).op(0x45).open(0x04, EMPTY).i32c(codes::NULL).i32c(null).call(FAIL).end();
        c.get(0).mem(0x28, 2, 0).set(2).get(0).mem(0x28, 2, 4).set(3);
        c.get(2).get(3).op(0x46).open(0x04, EMPTY);
        c.get(3).i32c(1).op(0x74).tee(4).i32c(4).op(0x49).open(0x04, EMPTY).i32c(4).set(4).end();
        c.get(4).get(1).op(0x6c).call(ALLOC).set(5);
        c.get(5).get(0).mem(0x28, 2, 8).get(2).get(1).op(0x6c).copy();
        c.get(0).get(4).mem(0x36, 2, 4).get(0).get(5).mem(0x36, 2, 8);
        c.end();
        c.get(0).get(2).i32c(1).op(0x6a).mem(0x36, 2, 0);
        c.get(0).mem(0x28, 2, 8).get(2).get(1).op(0x6c).op(0x6a);
        out.push((vec![I32, I32], vec![I32], vec![I32; 4], c));
        // fail(code, message): the message to standard error, and the program ends with the code.
        let mut c = Code::default();
        c.i32c(IOV).get(1).mem(0x28, 2, 8).mem(0x36, 2, 0);
        c.i32c(IOV + 4).get(1).mem(0x28, 2, 0).mem(0x36, 2, 0);
        c.i32c(2).i32c(IOV).i32c(1).i32c(DONE).call(FD_WRITE).op(0x1a);
        c.get(0).call(PROC_EXIT).op(0x00);
        out.push((vec![I32, I32], vec![], vec![], c));
        // write(bytes): all of them to standard output.
        let wrote = msg(self, codes::WRITE);
        let mut c = Code::default();
        c.get(0).op(0x45).open(0x04, EMPTY).i32c(codes::NULL).i32c(null).call(FAIL).end();
        c.get(0).mem(0x28, 2, 8).set(1).get(0).mem(0x28, 2, 0).set(2);
        c.open(0x02, EMPTY).open(0x03, EMPTY);
        c.get(2).op(0x45).br_if(1);
        c.i32c(IOV).get(1).mem(0x36, 2, 0).i32c(IOV + 4).get(2).mem(0x36, 2, 0);
        c.i32c(1).i32c(IOV).i32c(1).i32c(DONE).call(FD_WRITE);
        c.i32c(DONE).mem(0x28, 2, 0).op(0x45).op(0x72);
        c.open(0x04, EMPTY).i32c(codes::WRITE).i32c(wrote).call(FAIL).end();
        c.get(1).i32c(DONE).mem(0x28, 2, 0).op(0x6a).set(1);
        c.get(2).i32c(DONE).mem(0x28, 2, 0).op(0x6b).set(2);
        c.br(0).end().end();
        out.push((vec![I32], vec![], vec![I32, I32], c));
        // read() -> all of standard input.
        let read = msg(self, codes::READ);
        let mut c = Code::default();
        c.i64c(0).i32c(1).call(ARR_NEW).set(0);
        c.open(0x02, EMPTY).open(0x03, EMPTY);
        c.get(0).mem(0x28, 2, 4).get(0).mem(0x28, 2, 0).op(0x6b).i32c(4096).op(0x49);
        c.open(0x04, EMPTY);
        c.get(0).mem(0x28, 2, 4).i32c(1).op(0x74).i32c(4096).op(0x6a).tee(2).call(ALLOC).set(3);
        c.get(3).get(0).mem(0x28, 2, 8).get(0).mem(0x28, 2, 0).copy();
        c.get(0).get(2).mem(0x36, 2, 4).get(0).get(3).mem(0x36, 2, 8);
        c.end();
        c.i32c(IOV).get(0).mem(0x28, 2, 8).get(0).mem(0x28, 2, 0).op(0x6a).mem(0x36, 2, 0);
        c.i32c(IOV + 4).get(0).mem(0x28, 2, 4).get(0).mem(0x28, 2, 0).op(0x6b).mem(0x36, 2, 0);
        c.i32c(0).i32c(IOV).i32c(1).i32c(DONE).call(FD_READ);
        c.open(0x04, EMPTY).i32c(codes::READ).i32c(read).call(FAIL).end();
        c.i32c(DONE).mem(0x28, 2, 0).tee(1).op(0x45).br_if(1);
        c.get(0).get(0).mem(0x28, 2, 0).get(1).op(0x6a).mem(0x36, 2, 0);
        c.br(0).end().end();
        c.get(0);
        out.push((vec![], vec![I32], vec![I32, I32, I32, I32], c));
        // idiv(a, b), irem(a, b): by zero ends the program; by -1 wraps as the rest of int does.
        let div = msg(self, codes::DIVIDE);
        for rem in [false, true] {
            let mut c = Code::default();
            c.get(1).op(0x50).open(0x04, EMPTY).i32c(codes::DIVIDE).i32c(div).call(FAIL).end();
            c.get(1).i64c(-1).op(0x51).open(0x04, I64);
            if rem {
                c.i64c(0);
            } else {
                c.i64c(0).get(0).op(0x7d);
            }
            c.op(0x05).get(0).get(1).op(if rem { 0x81 } else { 0x7f }).end();
            out.push((vec![I64, I64], vec![I64], vec![], c));
        }
        // ftoi(x): a float that is a whole number in reach of an int, or the program ends.
        let float = msg(self, codes::FLOAT);
        let mut c = Code::default();
        c.get(0).get(0).op(0x62);
        c.get(0).f64c(-9_223_372_036_854_775_808.0).op(0x63).op(0x72);
        c.get(0).f64c(9_223_372_036_854_775_808.0).op(0x66).op(0x72);
        c.open(0x04, EMPTY).i32c(codes::FLOAT).i32c(float).call(FAIL).end();
        c.get(0).op(0xb0);
        out.push((vec![F64], vec![I64], vec![], c));
        // itob(n): a whole number from 0 to 255, or the program ends.
        let byte = msg(self, codes::BYTE);
        let mut c = Code::default();
        c.get(0).i64c(255).op(0x56).open(0x04, EMPTY).i32c(codes::BYTE).i32c(byte).call(FAIL).end();
        c.get(0).op(0xa7);
        out.push((vec![I64], vec![I32], vec![], c));
        out
    }

    fn finish(&mut self, start: u32, bodies: Vec<(Vec<u8>, Code)>) -> Vec<u8> {
        let runtime = self.runtime();
        // Every signature, in the order first used.
        let mut types: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut ty = |p: Vec<u8>, r: Vec<u8>| -> u32 {
            let at = types.iter().position(|t| t.0 == p && t.1 == r).unwrap_or_else(|| {
                types.push((p, r));
                types.len() - 1
            });
            at as u32
        };
        let wasi_rw = ty(vec![I32; 4], vec![I32]);
        let wasi_exit = ty(vec![I32], vec![]);
        let mut funcs = Vec::new();
        for (p, r, _, _) in &runtime {
            funcs.push(ty(p.clone(), r.clone()));
        }
        for s in &self.sigs {
            let p = s.params.iter().filter_map(|t| val(*t)).collect();
            let r = val(s.ret).into_iter().collect();
            funcs.push(ty(p, r));
        }
        let mut out = b"\0asm\x01\0\0\0".to_vec();
        let mut b = Vec::new();
        uleb(&mut b, types.len() as u64);
        for (p, r) in &types {
            b.push(0x60);
            bytes(&mut b, p);
            bytes(&mut b, r);
        }
        section(&mut out, 1, &b);
        let mut b = Vec::new();
        uleb(&mut b, 3);
        for (name, t) in [("fd_write", wasi_rw), ("fd_read", wasi_rw), ("proc_exit", wasi_exit)] {
            bytes(&mut b, b"wasi_snapshot_preview1");
            bytes(&mut b, name.as_bytes());
            b.push(0x00);
            uleb(&mut b, u64::from(t));
        }
        section(&mut out, 2, &b);
        let mut b = Vec::new();
        uleb(&mut b, funcs.len() as u64);
        funcs.iter().for_each(|t| uleb(&mut b, u64::from(*t)));
        section(&mut out, 3, &b);
        // The data: every string as an array, then the heap.
        let mut data = Vec::new();
        for s in &self.strings {
            let at = DATA + data.len() as u32;
            for x in [s.len() as u32, s.len() as u32, at + 12] {
                data.extend(x.to_le_bytes());
            }
            data.extend_from_slice(s);
            data.resize(data.len().div_ceil(8) * 8, 0);
        }
        let heap = DATA + data.len() as u32;
        let mut b = Vec::new();
        b.extend([1, 0x00]);
        uleb(&mut b, u64::from(heap.div_ceil(65536)));
        section(&mut out, 5, &b);
        let mut b = vec![1, I32, 0x01, 0x41];
        sleb(&mut b, i64::from(heap));
        b.push(0x0b);
        section(&mut out, 6, &b);
        let mut b = Vec::new();
        uleb(&mut b, 2);
        bytes(&mut b, b"memory");
        b.extend([0x02, 0x00]);
        bytes(&mut b, b"_start");
        b.push(0x00);
        uleb(&mut b, u64::from(start));
        section(&mut out, 7, &b);
        let mut b = Vec::new();
        let all: Vec<(Vec<u8>, Code)> =
            runtime.into_iter().map(|(_, _, l, c)| (l, c)).chain(bodies).collect();
        uleb(&mut b, all.len() as u64);
        for (locals, code) in all {
            let mut body = Vec::new();
            let mut runs: Vec<(u32, u8)> = Vec::new();
            for t in locals {
                match runs.last_mut() {
                    Some(r) if r.1 == t => r.0 += 1,
                    _ => runs.push((1, t)),
                }
            }
            uleb(&mut body, runs.len() as u64);
            for (n, t) in runs {
                uleb(&mut body, u64::from(n));
                body.push(t);
            }
            body.extend_from_slice(&code.b);
            body.push(0x0b);
            bytes(&mut b, &body);
        }
        section(&mut out, 10, &b);
        let mut b = vec![1, 0x00, 0x41];
        sleb(&mut b, i64::from(DATA));
        b.push(0x0b);
        bytes(&mut b, &data);
        section(&mut out, 11, &b);
        out
    }
}
