//! The seed: a small language of compusophyOS's own, its first compiler, and a machine.
//!
//! A swarm runs without its maker, so what it runs must one day be made by it too. The seed is
//! the beginning of that (`docs/seed.md`): a language small enough that its compiler can be read
//! whole, which compiles to a wasm module that runs as a WASI program in any tab of the OS or
//! anywhere else; this crate's compiler is the first one, in Rust, written as the compiler in the
//! seed's own language will be; and the machine runs such a module natively, with fuel, so that
//! what the compiler writes is tried here, and one day a stranger's build is checked.
//!
//! - [`compile`]: seed source to a wasm module, or the first fault with where it is.
//! - [`machine::run`]: a module run with its standard input, to its exit code and what it wrote.
//!
//! Nothing is depended on; what it writes is a function of the source alone (no clock, no hash
//! order, no path): the same source gives the same module on every device.

#![forbid(unsafe_code)]

mod emit;
pub mod lex;
pub mod machine;
pub mod parse;
#[cfg(test)]
mod tests;
mod wasm;

pub use emit::codes;

/// What is wrong with a program: a code of its own, the byte it is at, and what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: u32,
    pub at: u32,
    pub what: String,
}

impl Error {
    fn at(code: u32, at: u32, what: &str) -> Error {
        Error { code, at, what: what.into() }
    }

    /// The line and column (from 1) of the fault in `src`.
    pub fn place(&self, src: &str) -> (usize, usize) {
        let before = src.get(..self.at as usize).unwrap_or(src);
        let line = before.matches('\n').count() + 1;
        let col = before.len() - before.rfind('\n').map_or(0, |i| i + 1) + 1;
        (line, col)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "E{}: {}", self.code, self.what)
    }
}

/// `src`, a program in the seed's language, as a wasm module.
pub fn compile(src: &str) -> Result<Vec<u8>, Error> {
    let words = lex::words(src)?;
    let ast = parse::program(&words)?;
    emit::module(&ast)
}
