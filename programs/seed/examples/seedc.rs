//! seedc SOURCE... OUT: a program in the seed's language compiled to a wasm module (a dev tool).
//! Sources given in turn are one program, joined in their order (`node.seed recall.seed`).

#![forbid(unsafe_code)]

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let Some((out, srcs)) = a.split_last().filter(|(_, s)| !s.is_empty()) else {
        eprintln!("seedc SOURCE... OUT");
        std::process::exit(2);
    };
    let mut text = String::new();
    let mut starts = Vec::new();
    for src in srcs {
        starts.push((text.lines().count(), src));
        let part = std::fs::read_to_string(src).unwrap_or_else(|e| {
            eprintln!("seedc: {src}: {e}");
            std::process::exit(1)
        });
        text.push_str(&part);
        if !text.ends_with('\n') {
            text.push('\n');
        }
    }
    match seed::compile(&text) {
        Ok(wasm) => {
            if let Err(e) = std::fs::write(out, wasm) {
                eprintln!("seedc: {out}: {e}");
                std::process::exit(1);
            }
        }
        Err(e) => {
            let (line, col) = e.place(&text);
            let (first, src) = starts.iter().rev().find(|s| s.0 < line).unwrap_or(&starts[0]);
            eprintln!("{src}:{}:{col}: {e}", line - first);
            std::process::exit(1);
        }
    }
}
