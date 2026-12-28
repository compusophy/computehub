//! seedc SOURCE OUT: a program in the seed's language compiled to a wasm module (a dev tool).

#![forbid(unsafe_code)]

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (Some(src), Some(out)) = (a.get(1), a.get(2)) else {
        eprintln!("seedc SOURCE OUT");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(src).unwrap_or_else(|e| {
        eprintln!("seedc: {src}: {e}");
        std::process::exit(1)
    });
    match seed::compile(&text) {
        Ok(wasm) => {
            if let Err(e) = std::fs::write(out, wasm) {
                eprintln!("seedc: {out}: {e}");
                std::process::exit(1);
            }
        }
        Err(e) => {
            let (line, col) = e.place(&text);
            eprintln!("{src}:{line}:{col}: {e}");
            std::process::exit(1);
        }
    }
}
