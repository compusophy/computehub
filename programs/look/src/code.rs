//! A look made ready to run, and the machine that runs it: every rule flattened into one list
//! of small steps, each reading only steps before it, a thing worked out once however often
//! the rules ask for it. Reading a byte runs the list once.

use crate::{BACK, Class, Expr, Look, Op, REGS};

/// One step: where its numbers come from is the place of an earlier step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ins {
    Num(u64),
    Reg(u8),
    Byte,
    Is(Class, u16),
    Back(u16),
    Not(u16),
    Bin(Op, u16, u16),
    If(u16, u16, u16),
}

/// A look ready to run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    /// What reading a byte works out, and for each register the step it becomes.
    step: Vec<Ins>,
    next: Vec<u16>,
    /// What seeing works out, and the steps seen.
    look: Vec<Ins>,
    seen: Vec<u16>,
    /// Whether the look is to have seen things only earlier in the text being read.
    pub here: bool,
}

/// `e` as steps at the end of `into`, none made twice: the place of its number.
fn flat(e: &Expr, into: &mut Vec<Ins>) -> u16 {
    let ins = match e {
        Expr::Num(n) => Ins::Num(*n),
        Expr::Reg(r) => Ins::Reg(*r as u8),
        Expr::Byte => Ins::Byte,
        Expr::Is(class, a) => Ins::Is(*class, flat(a, into)),
        Expr::Back(a) => Ins::Back(flat(a, into)),
        Expr::Not(a) => Ins::Not(flat(a, into)),
        Expr::Bin(op, a, b) => {
            let a = flat(a, into);
            Ins::Bin(*op, a, flat(b, into))
        }
        Expr::If(c, a, b) => {
            let (c, a) = (flat(c, into), flat(a, into));
            Ins::If(c, a, flat(b, into))
        }
    };
    let at = into.iter().position(|i| *i == ins).unwrap_or_else(|| {
        into.push(ins);
        into.len() - 1
    });
    at as u16
}

impl Code {
    /// `look` ready to run. One that does not [`Look::fits`] runs as one that sees nothing.
    pub fn new(look: &Look) -> Code {
        let mut code = Code {
            step: Vec::new(),
            next: Vec::new(),
            look: Vec::new(),
            seen: Vec::new(),
            here: look.here,
        };
        if !look.fits() {
            return code;
        }
        code.next = look.regs.iter().map(|r| flat(&r.1, &mut code.step)).collect();
        code.seen = look.see.iter().map(|e| flat(e, &mut code.look)).collect();
        code
    }

    /// The steps a byte costs: those of reading it and those of seeing before it.
    pub fn cost(&self) -> usize {
        self.step.len() + self.look.len()
    }
}

/// A look's registers along a text, as they stand. It holds nothing of the look: [`Code::sight`]
/// and [`Code::step`] take it, so it can be kept beside a text that grows.
#[derive(Clone, Debug)]
pub struct State {
    regs: [u64; REGS],
    vals: Vec<u64>,
}

impl Default for State {
    /// The start of a text: every register 0.
    fn default() -> State {
        State { regs: [0; REGS], vals: Vec::new() }
    }
}

/// A look running along a text: its code and its registers as they stand.
#[derive(Clone, Debug)]
pub struct Machine<'a> {
    code: &'a Code,
    state: State,
}

/// Runs `code` into `vals`: `before` is the text read so far, `byte` the one being read (none:
/// only seeing, and no step may ask for it).
fn run(code: &[Ins], regs: &[u64; REGS], before: &[u8], byte: Option<u8>, vals: &mut Vec<u64>) {
    vals.clear();
    for ins in code {
        let at = |i: u16| vals.get(usize::from(i)).copied().unwrap_or(0);
        let v = match *ins {
            Ins::Num(n) => n,
            Ins::Reg(r) => regs.get(usize::from(r)).copied().unwrap_or(0),
            Ins::Byte => byte.map_or(0, u64::from),
            Ins::Is(class, a) => u64::from(class.holds(at(a))),
            Ins::Back(a) => match at(a) {
                0 => byte.map_or(0, u64::from),
                k if k <= BACK => {
                    let from = before.len().checked_sub(k as usize);
                    from.and_then(|i| before.get(i)).map_or(0, |b| u64::from(*b))
                }
                _ => 0,
            },
            Ins::Not(a) => u64::from(at(a) == 0),
            Ins::Bin(op, a, b) => op.apply(at(a), at(b)),
            Ins::If(c, a, b) => {
                if at(c) != 0 {
                    at(a)
                } else {
                    at(b)
                }
            }
        };
        vals.push(v);
    }
}

impl Code {
    /// What the look sees before byte `at` of `text`, its registers as `state` has them: all it
    /// sees, hashed into one number. It reads nothing of `text` from `at` on.
    pub fn sight(&self, state: &mut State, text: &[u8], at: usize) -> u64 {
        let before = text.get(..at).unwrap_or(text);
        run(&self.look, &state.regs, before, None, &mut state.vals);
        self.seen.iter().fold(0x9e37_79b9, |h, s| {
            Op::Mix.apply(h, state.vals.get(usize::from(*s)).copied().unwrap_or(0)).wrapping_add(1)
        })
    }

    /// Byte `at` of `text` is read: every register of `state` changes by its rule, all at once.
    pub fn step(&self, state: &mut State, text: &[u8], at: usize) {
        let (Some(&byte), Some(before)) = (text.get(at), text.get(..at)) else { return };
        run(&self.step, &state.regs, before, Some(byte), &mut state.vals);
        for (reg, next) in state.regs.iter_mut().zip(&self.next) {
            *reg = state.vals.get(usize::from(*next)).copied().unwrap_or(0);
        }
    }
}

impl<'a> Machine<'a> {
    /// `code` at the start of a text: every register 0.
    pub fn new(code: &'a Code) -> Machine<'a> {
        Machine { code, state: State::default() }
    }

    /// What the look sees before byte `at` of `text` ([`Code::sight`]).
    pub fn sight(&mut self, text: &[u8], at: usize) -> u64 {
        self.code.sight(&mut self.state, text, at)
    }

    /// Byte `at` of `text` is read ([`Code::step`]).
    pub fn step(&mut self, text: &[u8], at: usize) {
        self.code.step(&mut self.state, text, at);
    }

    /// A register as it stands.
    pub fn reg(&self, r: usize) -> u64 {
        self.state.regs.get(r).copied().unwrap_or(0)
    }
}
