//! The `circles` program (see the library): with `work`, a member of the colony on its console
//! (the pool runs it so); else Circles' window, or run in a terminal, how to open one. Exit
//! status: 0 when its window closes or its input ends, 1 when its devices fail.

#![forbid(unsafe_code)]

use std::io::{self, IsTerminal};
use std::process::ExitCode;

fn main() -> ExitCode {
    let served = if std::env::args().nth(1).as_deref() == Some("work") {
        circles::work()
    } else if io::stdout().is_terminal() {
        println!("circles: an app with a window; open it with: open circles");
        return ExitCode::SUCCESS;
    } else {
        uiwire::client::open()
            .and_then(|mut ui| circles::view::serve(&mut ui, &mut circles::view::View::default()))
    };
    let Err(e) = served else { return ExitCode::SUCCESS };
    eprintln!("circles: {e}");
    ExitCode::FAILURE
}
