//! The `loom` program (see the library): with `work`, a node of the loom on its console (the
//! pool runs it so); else the loom's window, or run in a terminal, how to open one. Exit status:
//! 0 when its window closes or its input ends, 1 when its devices fail.

#![forbid(unsafe_code)]

use std::io::{self, IsTerminal};
use std::process::ExitCode;

fn main() -> ExitCode {
    let served = if std::env::args().nth(1).as_deref() == Some("work") {
        loom::member::work()
    } else if io::stdout().is_terminal() {
        println!("loom: an app with a window; open it with: open loom");
        return ExitCode::SUCCESS;
    } else {
        uiwire::client::open()
            .and_then(|mut ui| loom::view::serve(&mut ui, &mut loom::view::View::default()))
    };
    let Err(e) = served else { return ExitCode::SUCCESS };
    eprintln!("loom: {e}");
    ExitCode::FAILURE
}
