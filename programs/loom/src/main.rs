//! The `loom` program (see the library): with `work`, a node of the loom on its console (the
//! pool runs it so); with `bench`, what this device's GPU is worth to a node here, in lines;
//! else the loom's window, or run in a terminal, how to open one. Exit status: 0 when its
//! window closes or its input ends, 1 when its devices fail.

#![forbid(unsafe_code)]

use std::io::{self, IsTerminal};
use std::process::ExitCode;

fn main() -> ExitCode {
    let word = std::env::args().nth(1);
    let served = if word.as_deref() == Some("work") {
        loom::member::work()
    } else if word.as_deref() == Some("bench") {
        loom::member::bench()
    } else if io::stdout().is_terminal() {
        println!("loom: an app with a window; open it with: open loom");
        println!("loom bench: what this device's GPU is worth to its node, beside its CPU");
        return ExitCode::SUCCESS;
    } else {
        uiwire::client::open()
            .and_then(|mut ui| loom::view::serve(&mut ui, &mut loom::view::View::default()))
    };
    let Err(e) = served else { return ExitCode::SUCCESS };
    eprintln!("loom: {e}");
    ExitCode::FAILURE
}
