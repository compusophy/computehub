//! same: one commit, the same bytes on every machine.
//!
//! Built on this PC (Windows) and by Vercel (Linux), the same commit gave 2 of 19 web files
//! alike (2026-12-28). Two things differ, and neither is in the code:
//!
//! - **Cargo's metadata hash** (`-C metadata`), which names every symbol and so decides the order
//!   functions are laid out in, is mixed from `rustc -vV`, whose `host:` line is the machine's
//!   own. Two builds here that differed only in that hash differed in 12,423 bytes of 212,357.
//! - **Source paths** a binary names (where a panic happened) are written with `\` on Windows.
//!
//! So Cargo runs rustc through this (`RUSTC_WRAPPER`, set by `scripts/build-web.sh`): it puts in
//! place of the metadata a hash of what the crate is (its package, version, name, kinds, target,
//! features, edition and root file, with forward slashes) and of nothing the machine adds, and it
//! gives rustc a remapping of every source file under the crate's root from the path as the
//! machine writes it to the same path with forward slashes, and Cargo's home as `/cargo`
//! (`--remap-path-prefix`, in a file rustc reads, `@`, as a command line could not hold them
//! all). Anything else, and every call that compiles no crate (`rustc -vV`), passes as it is.
//! Where Cargo gives rustc its arguments in a file (`@file`: on Windows, when the command line
//! would be too long, as for web-sys and its hundreds of features), it reads them from there, and
//! gives them on to rustc in a file of its own.
//!
//! `same strip FILE...` takes out of each wasm module the sections no browser reads and the
//! machine writes (`name`, which names the output file and every function, `producers`,
//! `target_features`), byte for byte, the code untouched: for the programs no optimizer is run
//! over (the loom, Circles, the device's test), whose names were 66 KB of the loom's 868.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, exit};

/// FNV-1a over the parts, each ended by a zero.
fn hash(parts: &[String]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for b in part.bytes().chain([0]) {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
    h
}

/// The value given to `flag` (`--flag value` or `--flag=value`), every time.
fn values(args: &[String], flag: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if a == flag {
            out.extend(args.get(i + 1).cloned());
        } else if let Some(v) = a.strip_prefix(flag).and_then(|v| v.strip_prefix('=')) {
            out.push(v.to_string());
        }
    }
    out
}

/// The crate's root file: the one argument that is a `.rs` path and no flag's value.
fn root(args: &[String]) -> Option<&String> {
    let takes = [
        "--crate-name",
        "--crate-type",
        "--edition",
        "--target",
        "--cfg",
        "--check-cfg",
        "-C",
        "-L",
        "-l",
        "--extern",
        "--out-dir",
        "--emit",
        "--error-format",
        "--json",
        "-o",
        "--cap-lints",
        "-A",
        "-W",
        "-D",
        "-F",
        "--remap-path-prefix",
        "--print",
        "--explain",
    ];
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if takes.contains(&a.as_str()) {
            skip = true;
            continue;
        }
        if !a.starts_with('-') && a.ends_with(".rs") {
            return Some(a);
        }
    }
    None
}

/// Every `.rs` file under `dir`, in no particular order.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The paths a source file names with `include_bytes!` or `include_str!`, as written.
fn includes(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for mac in ["include_bytes!(\"", "include_str!(\""] {
        let mut rest = text;
        while let Some(at) = rest.find(mac) {
            rest = &rest[at + mac.len()..];
            if let Some(end) = rest.find('"') {
                out.push(&rest[..end]);
            }
        }
    }
    out
}

/// `p` with forward slashes, and Cargo's home (`home`, written so too) as `/cargo`.
fn plain(p: &str, home: &str) -> String {
    let p = p.replace('\\', "/");
    match (!home.is_empty()).then(|| p.strip_prefix(home)).flatten() {
        Some(rest) => format!("/cargo{rest}"),
        None => p,
    }
}

/// A LEB128 number at `at` of `b`, and where it ends.
fn leb(b: &[u8], mut at: usize) -> Option<(usize, usize)> {
    let (mut n, mut shift) = (0usize, 0);
    loop {
        let x = *b.get(at)?;
        at += 1;
        n |= usize::from(x & 0x7f).checked_shl(shift)?;
        shift += 7;
        if x < 0x80 {
            return Some((n, at));
        }
    }
}

/// The module `b` without its custom sections named in `drop`, or why it is no module.
fn strip(b: &[u8], drop: &[&[u8]]) -> Result<Vec<u8>, &'static str> {
    if b.get(..4) != Some(b"\0asm") || b.len() < 8 {
        return Err("not a wasm module");
    }
    let mut out = b[..8].to_vec();
    let mut at = 8;
    while at < b.len() {
        let (len, body) = leb(b, at + 1).ok_or("a section's length runs off the end")?;
        let end =
            body.checked_add(len).filter(|e| *e <= b.len()).ok_or("a section runs off the end")?;
        let named =
            |name: &[u8]| leb(b, body).is_some_and(|(n, s)| s + n <= end && &b[s..s + n] == name);
        if !(b[at] == 0 && drop.iter().any(|d| named(d))) {
            out.extend_from_slice(&b[at..end]);
        }
        at = end;
    }
    Ok(out)
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("same: run by Cargo as RUSTC_WRAPPER: same RUSTC ARGS... | same strip FILE...");
        exit(2);
    }
    if args[0] == "strip" {
        let drop: [&[u8]; 3] = [b"name", b"producers", b"target_features"];
        for f in &args[1..] {
            let done = std::fs::read(f)
                .map_err(|e| e.to_string())
                .and_then(|b| strip(&b, &drop).map_err(str::to_string))
                .and_then(|b| std::fs::write(f, b).map_err(|e| e.to_string()));
            if let Err(e) = done {
                eprintln!("same: {f}: {e}");
                exit(1);
            }
        }
        return;
    }
    let rustc = args.remove(0);
    // Arguments Cargo put in a file, one a line, read in their place.
    let mut filed = false;
    let mut read = Vec::with_capacity(args.len());
    for a in args {
        match a.strip_prefix('@').map(std::fs::read_to_string) {
            Some(Ok(text)) => {
                filed = true;
                read.extend(text.lines().map(str::to_string));
            }
            _ => read.push(a),
        }
    }
    let mut args = read;
    if let (Some(name), Some(file)) = (values(&args, "--crate-name").pop(), root(&args).cloned()) {
        let home = std::env::var("CARGO_HOME")
            .ok()
            .or_else(|| {
                std::env::var("USERPROFILE")
                    .or_else(|_| std::env::var("HOME"))
                    .ok()
                    .map(|h| format!("{h}/.cargo"))
            })
            .map(|h| h.replace('\\', "/"))
            .unwrap_or_default();
        let mut cfgs = values(&args, "--cfg");
        cfgs.sort();
        let mut parts = vec![
            std::env::var("CARGO_PKG_NAME").unwrap_or_default(),
            std::env::var("CARGO_PKG_VERSION").unwrap_or_default(),
            name.clone(),
            values(&args, "--crate-type").join(","),
            values(&args, "--target").pop().unwrap_or_else(|| "host".into()),
            values(&args, "--edition").join(","),
            plain(&file, &home),
            args.iter().any(|a| a == "--test").to_string(),
        ];
        parts.extend(cfgs);
        let metadata = format!("metadata={:016x}", hash(&parts));
        let mut i = 0;
        while i < args.len() {
            if args[i] == "-C" && args.get(i + 1).is_some_and(|a| a.starts_with("metadata=")) {
                args[i + 1] = metadata.clone();
                i += 1;
            } else if args[i].starts_with("-Cmetadata=") {
                args[i] = format!("-C{metadata}");
            }
            i += 1;
        }
        // Every source file under the crate's root, as the machine writes it and with forward
        // slashes; written beside what rustc makes, and read by it from there.
        let dir = Path::new(&file).parent().map(Path::to_path_buf).unwrap_or_default();
        let mut files = Vec::new();
        sources(&dir, &mut files);
        files.sort();
        let mut list = String::new();
        for f in &files {
            let written = f.to_string_lossy();
            let to = plain(&written, &home);
            if to != written {
                list.push_str(&format!("--remap-path-prefix={written}={to}\n"));
                // A file it includes, which rustc names by joining the path written to the
                // file's folder with this machine's separator (`src\../x`), named as another
                // machine names it: the prefix rustc strips is matched part by part, so either
                // separator is the same path to it, and what replaces it is written as given.
                let text = std::fs::read_to_string(f).unwrap_or_default();
                let folder = to.rsplit_once('/').map_or("", |(d, _)| d);
                for inc in includes(&text) {
                    let named = format!("{folder}/{inc}");
                    list.push_str(&format!("--remap-path-prefix={named}={named}\n"));
                }
            }
        }
        let out = values(&args, "--out-dir").pop().unwrap_or_else(|| ".".into());
        let named =
            |kind: &str| Path::new(&out).join(format!("same-{name}-{:016x}.{kind}", hash(&parts)));
        // What came in a file goes on in one, the remappings in it too (rustc reads no file named
        // in a file); else the remappings alone go in one, as there may be thousands.
        let remaps: Vec<String> = list.lines().map(str::to_string).collect();
        let (kind, put) = match filed {
            true => ("all", std::mem::take(&mut args).into_iter().chain(remaps).collect()),
            false => ("args", remaps),
        };
        if !put.is_empty() {
            let path = named(kind);
            let text: String = put.iter().map(|a| format!("{a}\n")).collect();
            match std::fs::write(&path, text) {
                Ok(()) => args.push(format!("@{}", path.display())),
                Err(e) => {
                    eprintln!("same: {}: {e}", path.display());
                    exit(1);
                }
            }
        }
    }
    match Command::new(&rustc).args(&args).status() {
        Ok(status) => exit(status.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("same: {rustc}: {e}");
            exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A module of a type section, a custom `name` section and a custom `keep` one.
    fn module() -> Vec<u8> {
        let mut m = b"\0asm\x01\0\0\0".to_vec();
        m.extend([1, 4, 1, 0x60, 0, 0]);
        m.extend([0, 7, 4]);
        m.extend(b"name\x01\x00");
        m.extend([0, 6, 4]);
        m.extend(b"keep\x07");
        m
    }

    #[test]
    fn strip_takes_out_only_the_sections_named() {
        let out = strip(&module(), &[b"name"]).unwrap();
        let mut want = b"\0asm\x01\0\0\0".to_vec();
        want.extend([1, 4, 1, 0x60, 0, 0, 0, 6, 4]);
        want.extend(b"keep\x07");
        assert_eq!(out, want);
        assert_eq!(strip(&out, &[b"name"]).unwrap(), out, "twice is once");
        assert!(strip(b"not wasm", &[b"name"]).is_err());
        let mut cut = module();
        cut.truncate(cut.len() - 2);
        assert!(strip(&cut, &[b"name"]).is_err(), "a section that runs off the end");
    }

    #[test]
    fn paths_are_written_one_way() {
        assert_eq!(plain(r"crates\os\src\lib.rs", ""), "crates/os/src/lib.rs");
        let home = "D:/tools/.cargo";
        let p = r"D:\tools\.cargo\registry\src\x\lib.rs";
        assert_eq!(plain(p, home), "/cargo/registry/src/x/lib.rs");
        assert_eq!(plain("/rust/registry/a.rs", "/rust"), "/cargo/registry/a.rs");
    }

    #[test]
    fn what_a_crate_is_is_read_from_its_arguments() {
        let args: Vec<String> = ["--crate-name", "os", "--edition=2024", "crates/os/src/lib.rs"]
            .into_iter()
            .chain(["--cfg", "feature=\"a\"", "-C", "metadata=1", "--target", "wasm32"])
            .map(str::to_string)
            .collect();
        assert_eq!(values(&args, "--crate-name"), ["os"]);
        assert_eq!(values(&args, "--edition"), ["2024"]);
        assert_eq!(root(&args).map(String::as_str), Some("crates/os/src/lib.rs"));
        let text = r#"const A: &[u8] = include_bytes!("../x.ttf"); include_str!("y.txt")"#;
        assert_eq!(includes(text), ["../x.ttf", "y.txt"]);
        assert_ne!(hash(&["a".into(), "bc".into()]), hash(&["ab".into(), "c".into()]));
    }
}
