//! Cuts what Studio learns applang from out of the public tape (`web/tape/seed.txt`, the text
//! people gave for every device to learn from): its first programs, whole, [`LEARNED`] bytes of
//! them at most, into `OUT_DIR/tape.txt` with the tape's own breaks between them. So Studio's
//! code can offer how a line goes on where a device holds no app yet
//! (`src/offer.rs`), and the page grows by a few of the tape's kilobytes, not all of them.

#![forbid(unsafe_code)]

use std::path::Path;

/// The most bytes of the tape Studio is built with.
const LEARNED: usize = 64 << 10;
/// What parts two texts of the tape.
const BREAK: &str = "\n\u{c}\n";

fn main() {
    let tape = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/tape/seed.txt");
    println!("cargo:rerun-if-changed={}", tape.display());
    println!("cargo:rerun-if-changed=build.rs");
    let text = std::fs::read_to_string(&tape).expect("the tape is beside the page");
    let text = text.replace("\r\n", "\n");
    let mut out = String::new();
    for program in text.split(BREAK).filter(|p| !p.trim().is_empty()) {
        if out.len() + program.len() > LEARNED {
            break;
        }
        out.push_str(program);
        out.push_str(BREAK);
    }
    let dir = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    std::fs::write(Path::new(&dir).join("tape.txt"), out).expect("OUT_DIR can be written");
}
