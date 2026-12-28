//! The seed's grammar: words into functions, structs, statements and expressions. Expressions
//! live in one array and name each other by place, so nothing is a tree of boxes but a type.

use crate::Error;
use crate::lex::{Kind, Tok};

/// A place in [`Ast::exprs`].
pub type Id = u32;

/// A type as written.
#[derive(Clone, Debug, PartialEq)]
pub enum TypeExpr {
    Named(String, u32),
    Array(Box<TypeExpr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Bool(bool),
    Char(u8),
    Str(Vec<u8>),
    Var(String),
    Unary(&'static str, Id),
    Binary(&'static str, Id, Id),
    Call(String, Vec<Id>),
    Index(Id, Id),
    Field(Id, String),
    /// `new [T](n)`: the element type and the length.
    New(TypeExpr, Id),
    /// `Name { field: value, ... }`.
    Lit(String, Vec<(String, Id)>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct E {
    pub kind: Expr,
    pub at: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Let(String, Option<TypeExpr>, Id),
    Assign(Id, Id),
    If(Id, Vec<S>, Vec<S>),
    While(Id, Vec<S>),
    Return(Option<Id>),
    Break,
    Continue,
    Expr(Id),
}

#[derive(Clone, Debug, PartialEq)]
pub struct S {
    pub kind: Stmt,
    pub at: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Func {
    pub name: String,
    pub params: Vec<(String, TypeExpr)>,
    pub ret: Option<TypeExpr>,
    pub body: Vec<S>,
    pub at: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Struct {
    pub name: String,
    pub fields: Vec<(String, TypeExpr)>,
    pub at: u32,
}

/// A source text read whole.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ast {
    pub exprs: Vec<E>,
    pub fns: Vec<Func>,
    pub structs: Vec<Struct>,
}

struct P<'a> {
    t: &'a [Tok],
    i: usize,
    ast: Ast,
}

/// The binary marks by how tightly they bind, loosest first.
const LEVELS: [&[&str]; 9] = [
    &["||"],
    &["&&"],
    &["==", "!=", "<", "<=", ">", ">="],
    &["|"],
    &["^"],
    &["&"],
    &["<<", ">>"],
    &["+", "-"],
    &["*", "/", "%"],
];

/// `toks` (from [`crate::lex::words`]) read as a program.
pub fn program(toks: &[Tok]) -> Result<Ast, Error> {
    let mut p = P { t: toks, i: 0, ast: Ast::default() };
    while p.peek() != &Kind::End {
        match p.name_here() {
            Some("fn") => {
                let f = p.func()?;
                p.ast.fns.push(f);
            }
            Some("struct") => {
                let s = p.strukt()?;
                p.ast.structs.push(s);
            }
            _ => return Err(p.wrong("a `fn` or a `struct`")),
        }
    }
    Ok(p.ast)
}

impl P<'_> {
    fn peek(&self) -> &Kind {
        &self.t[self.i].kind
    }

    fn at(&self) -> u32 {
        self.t[self.i].at
    }

    fn name_here(&self) -> Option<&str> {
        match self.peek() {
            Kind::Name(n) => Some(n),
            _ => None,
        }
    }

    fn is(&self, mark: &str) -> bool {
        matches!(self.peek(), Kind::Mark(m) if *m == mark)
    }

    fn eat(&mut self, mark: &str) -> bool {
        let is = self.is(mark);
        self.i += usize::from(is);
        is
    }

    fn wrong(&self, wanted: &str) -> Error {
        let found = match self.peek() {
            Kind::Name(n) => format!("`{n}`"),
            Kind::Mark(m) => format!("`{m}`"),
            Kind::End => "the end".into(),
            _ => "a value".into(),
        };
        Error::at(301, self.at(), &format!("{wanted} was wanted here, not {found}"))
    }

    fn expect(&mut self, mark: &str) -> Result<(), Error> {
        if self.eat(mark) { Ok(()) } else { Err(self.wrong(&format!("`{mark}`"))) }
    }

    fn name(&mut self) -> Result<String, Error> {
        match self.peek().clone() {
            Kind::Name(n) if !KEYWORDS.contains(&n.as_str()) => {
                self.i += 1;
                Ok(n)
            }
            _ => Err(self.wrong("a name")),
        }
    }

    fn keyword(&mut self, word: &str) -> bool {
        let is = self.name_here() == Some(word);
        self.i += usize::from(is);
        is
    }

    fn ty(&mut self) -> Result<TypeExpr, Error> {
        if self.eat("[") {
            let inner = self.ty()?;
            self.expect("]")?;
            return Ok(TypeExpr::Array(Box::new(inner)));
        }
        let at = self.at();
        Ok(TypeExpr::Named(self.name()?, at))
    }

    fn func(&mut self) -> Result<Func, Error> {
        let at = self.at();
        self.i += 1;
        let name = self.name()?;
        self.expect("(")?;
        let mut params = Vec::new();
        while !self.eat(")") {
            let p = self.name()?;
            self.expect(":")?;
            params.push((p, self.ty()?));
            if !self.is(")") {
                self.expect(",")?;
            }
        }
        let ret = if self.eat("->") { Some(self.ty()?) } else { None };
        let body = self.block()?;
        Ok(Func { name, params, ret, body, at })
    }

    fn strukt(&mut self) -> Result<Struct, Error> {
        let at = self.at();
        self.i += 1;
        let name = self.name()?;
        self.expect("{")?;
        let mut fields = Vec::new();
        while !self.eat("}") {
            let f = self.name()?;
            self.expect(":")?;
            fields.push((f, self.ty()?));
            if !self.is("}") {
                self.expect(",")?;
            }
        }
        Ok(Struct { name, fields, at })
    }

    fn block(&mut self) -> Result<Vec<S>, Error> {
        self.expect("{")?;
        let mut out = Vec::new();
        while !self.eat("}") {
            out.push(self.stmt()?);
        }
        Ok(out)
    }

    fn stmt(&mut self) -> Result<S, Error> {
        let at = self.at();
        let kind = if self.keyword("let") {
            let name = self.name()?;
            let ty = if self.eat(":") { Some(self.ty()?) } else { None };
            self.expect("=")?;
            let e = self.expr(false)?;
            self.expect(";")?;
            Stmt::Let(name, ty, e)
        } else if self.name_here() == Some("if") {
            return self.iff();
        } else if self.keyword("while") {
            let cond = self.expr(true)?;
            Stmt::While(cond, self.block()?)
        } else if self.keyword("return") {
            let e = if self.is(";") { None } else { Some(self.expr(false)?) };
            self.expect(";")?;
            Stmt::Return(e)
        } else if self.keyword("break") {
            self.expect(";")?;
            Stmt::Break
        } else if self.keyword("continue") {
            self.expect(";")?;
            Stmt::Continue
        } else {
            let e = self.expr(false)?;
            if self.eat("=") {
                let v = self.expr(false)?;
                self.expect(";")?;
                Stmt::Assign(e, v)
            } else {
                self.expect(";")?;
                Stmt::Expr(e)
            }
        };
        Ok(S { kind, at })
    }

    fn iff(&mut self) -> Result<S, Error> {
        let at = self.at();
        self.i += 1;
        let cond = self.expr(true)?;
        let then = self.block()?;
        let otherwise = match self.keyword("else") {
            true if self.name_here() == Some("if") => vec![self.iff()?],
            true => self.block()?,
            false => Vec::new(),
        };
        Ok(S { kind: Stmt::If(cond, then, otherwise), at })
    }

    fn push(&mut self, kind: Expr, at: u32) -> Id {
        self.ast.exprs.push(E { kind, at });
        (self.ast.exprs.len() - 1) as Id
    }

    /// An expression; `bare`: in a condition, where `Name {` begins the block, not a struct.
    fn expr(&mut self, bare: bool) -> Result<Id, Error> {
        self.level(0, bare)
    }

    fn level(&mut self, n: usize, bare: bool) -> Result<Id, Error> {
        if n == LEVELS.len() {
            return self.unary(bare);
        }
        let mut left = self.level(n + 1, bare)?;
        loop {
            let at = self.at();
            let op = match self.peek() {
                Kind::Mark(m) if LEVELS[n].contains(m) => *m,
                _ => return Ok(left),
            };
            self.i += 1;
            let right = self.level(n + 1, bare)?;
            left = self.push(Expr::Binary(op, left, right), at);
        }
    }

    fn unary(&mut self, bare: bool) -> Result<Id, Error> {
        let at = self.at();
        for op in ["-", "!"] {
            if self.eat(op) {
                let e = self.unary(bare)?;
                return Ok(self.push(Expr::Unary(op, e), at));
            }
        }
        self.postfix(bare)
    }

    fn postfix(&mut self, bare: bool) -> Result<Id, Error> {
        let mut e = self.primary(bare)?;
        loop {
            let at = self.at();
            if self.eat("[") {
                let i = self.expr(false)?;
                self.expect("]")?;
                e = self.push(Expr::Index(e, i), at);
            } else if self.eat(".") {
                let f = self.name()?;
                e = self.push(Expr::Field(e, f), at);
            } else {
                return Ok(e);
            }
        }
    }

    fn primary(&mut self, bare: bool) -> Result<Id, Error> {
        let at = self.at();
        let kind = match self.peek().clone() {
            Kind::Int(n) => Expr::Int(n),
            Kind::Float(x) => Expr::Float(x),
            Kind::Char(c) => Expr::Char(c),
            Kind::Str(s) => Expr::Str(s),
            Kind::Mark("(") => {
                self.i += 1;
                let e = self.expr(false)?;
                self.expect(")")?;
                return Ok(e);
            }
            Kind::Name(n) if n == "true" || n == "false" => Expr::Bool(n == "true"),
            Kind::Name(n) if n == "new" => {
                self.i += 1;
                self.expect("[")?;
                let t = self.ty()?;
                self.expect("]")?;
                self.expect("(")?;
                let len = self.expr(false)?;
                self.expect(")")?;
                return Ok(self.push(Expr::New(t, len), at));
            }
            Kind::Name(n) if !KEYWORDS.contains(&n.as_str()) => {
                self.i += 1;
                if self.eat("(") {
                    let mut args = Vec::new();
                    while !self.eat(")") {
                        args.push(self.expr(false)?);
                        if !self.is(")") {
                            self.expect(",")?;
                        }
                    }
                    return Ok(self.push(Expr::Call(n, args), at));
                }
                if !bare && self.is("{") {
                    self.i += 1;
                    let mut fields = Vec::new();
                    while !self.eat("}") {
                        let f = self.name()?;
                        self.expect(":")?;
                        fields.push((f, self.expr(false)?));
                        if !self.is("}") {
                            self.expect(",")?;
                        }
                    }
                    return Ok(self.push(Expr::Lit(n, fields), at));
                }
                return Ok(self.push(Expr::Var(n), at));
            }
            _ => return Err(self.wrong("a value")),
        };
        self.i += 1;
        Ok(self.push(kind, at))
    }
}

/// The words no name may be.
pub const KEYWORDS: [&str; 12] = [
    "fn", "struct", "let", "if", "else", "while", "return", "break", "continue", "true", "false",
    "new",
];
