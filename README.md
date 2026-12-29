# compusophy

[![ci](https://github.com/compusophy/computehub/actions/workflows/ci.yml/badge.svg)](https://github.com/compusophy/computehub/actions/workflows/ci.yml)

A computer in one browser tab, and a colony of them.

compusophy is a desktop operating system that runs entirely in a web page: Rust compiled to
WebAssembly, drawing everything on one canvas, with no dependencies beyond its own workspace.
Floating windows, a home screen with folders, a terminal with a real shell, files kept in your
browser, and AI built in, free. Nothing to install, and no server runs your apps: the tab is the
machine.

Its heart is the colony: one computer made of whatever devices join, a desktop, an old laptop,
a phone, a stranger's tab, each with the model it can hold. They pool what they know into one
model no one owns, the loom, by sharing predictions, never weights, and nothing coordinates
them: each node keeps what makes its own reading better, by rules every node runs alike.

**Try it:** <https://compusophy.com>

## The colony

- **The loom** (`programs/loom`, [`docs/loom.md`](docs/loom.md)). A card is anything that gives
  the next byte a chance: counts of what followed, a small network, an open model, a few bytes
  that say how to look. A node's cards are woven, each to a weight it learns as it reads
  (`programs/weave`), and a node keeps a card only if its weave then reads text it held out in
  fewer bits.
- **Recall** (`programs/recall`). A device remembers all it holds, at every length: every place
  of its text sorted by what came before it, so what followed any run of bytes, short or long,
  is one search away.
- **The weak adds to the strong.** Beside a 7B model's chances, a node with its recall read
  five held-out programs in 21.5% fewer bits than the model alone: a small device adds what only
  it knows.
- **The public loom and the tape.** Switch on "Join the public loom" in the Loom window and your
  tab meets other people's over WebRTC; only cards cross. The tape (`web/tape/`) is text given
  on purpose, which every node starts from, so what a node keeps can be checked by anyone.
- **The seed** (`programs/seed`, [`docs/seed.md`](docs/seed.md)). A language of compusophy's
  own, small enough to read whole. Its compiler is written in itself and builds itself to the
  same bytes on every device, and its machine counts every instruction, so a build or a run is
  a receipt any device can check by doing it again: the measure a cooperative of devices can
  credit compute by. The node is being written in it.

Next: the node in the seed, then a minimal OS that boots old x86 machines straight into the
colony ([`DESIGN.md`](DESIGN.md), "What is next").

## What's in it

- **The desktop.** Floating windows that snap, a home screen of every app, a dock of apps and
  folders you arrange, four themes (Mono Dark, Mono Light, Dusk, Dawn), and touch on phones.
  Profiles keep separate homes in one browser, each with an optional PIN.
- **Programs.** Apps are WebAssembly programs (WASI preview 1), each in its own Web Worker,
  under a small kernel in the page: processes, a file system, consoles, jobs and pipes. A program
  with a window describes it as a widget tree; the desktop draws it.
- **Terminal.** A program drawing an xterm screen of `/bin/sh`: Unix-like commands (`ls -l`,
  `cat -n`, `mv`, `wc`, `rev`, ...), pipes (`a | b`), redirects (`<`, `>`, `>>`), scripts
  (`sh -c`, `sh file`), history.
- **Agent.** Type `agent` in the Terminal: a coding agent on the free AI that reads, writes and
  edits your files, runs the shell and checks apps, asking before it writes or runs. It learns a
  lesson from each failure it gets past, and keeps it for next time.
- **Studio.** Make an app by describing it. A coding agent writes it in applang, a small
  language made for this, then tests and fixes it. Games, boards, drawings, clocks and charts
  draw on a canvas: shapes, and pixels for boards of squares.
- **Assistant.** An AI that uses the desktop as you do: it reads the screen, then clicks, types
  and opens apps, stepping aside for the one you use next (a game it started). It reads and
  writes your files, and with your yes tells compusophy which tool it lacked.
- **Activity.** The resource monitor: CPU, memory, frames and AI use over the last minute, and
  a table of what runs.
- **Pool and Loom.** The colony's windows: link your own devices, and watch your node read,
  keep cards, join the public loom and write.
- **Files, Editor, Settings, Feedback and About.**

## How it is built

- **Rust only.** No dependencies beyond the workspace, except `wasm-bindgen`, `js-sys` and
  `web-sys` at the browser boundary. Its own TrueType rasterizer, text layout, window manager,
  widgets, terminal emulator and shell.
- **One canvas.** Each frame is one instanced WebGL2 draw call. An idle desktop builds nothing;
  its living grain the GPU alone moves, the last frame drawn again, which Settings can still.
- **Deterministic core.** The window manager, file system and kernel use no floats, clocks or
  randomness, so their state replays bit for bit.
- **Small by aim.** The boot download aims at 224 KB gzipped; everything else is a program
  fetched when it first runs. A module aims at 2,000 lines. `scripts/caps.sh` and
  `scripts/budget.sh` measure both on every build, as gauges: a size never blocks work.
- **Server code only where a tab cannot go.** `api/` holds two functions: the proxy that makes
  the AI free (no key in the browser) and the feedback inbox.

| Path | What it holds |
|---|---|
| `crates/` | The OS: the desktop, window manager, widgets, text, kernel, program worker |
| `programs/` | What runs in it: Studio, the Assistant, the system apps, Activity, `sh`, `agent`, applang; the colony's `pool`, `loom`, `weave` and `recall`; the `seed`. Dev only, never shipped: the evals' suite and harness, and the labs |
| `docs/` | Notes: the loom and what was measured, the seed, the colony's results, the research on swarms |
| `evals/` | The evals' records and replays, and how to run them and read a gain |
| `tools/` | Dev only: the static server for `dist/`, and the eval runner |
| `api/` | The server functions (Vercel, Node) |
| `web/` | The page: a canvas and a one-line bootstrap; the tape |
| `train/` | Dev only: fine-tuning on a local GPU (Python) |
| `scripts/` | Build, budget, caps and deploy |

`DESIGN.md` describes the architecture and what comes next.

## Build and run

You need Rust 1.85 or newer, the `wasm32-unknown-unknown` and `wasm32-wasip1` targets, and the
`wasm-bindgen` CLI at the version `Cargo.lock` pins.

```sh
rustup target add wasm32-unknown-unknown wasm32-wasip1
cargo install wasm-bindgen-cli --version 0.2.121 --locked
bash scripts/build-web.sh
cargo run -p serve --release -- dist 8080
```

Then open <http://localhost:8080>. Programs need a cross-origin isolated page, so the dev server
sends the COOP and COEP headers.

Checks:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
bash scripts/caps.sh
bash scripts/budget.sh
```

## License

Apache-2.0. The fonts (Inter, JetBrains Mono, Noto Sans Symbols) are under the SIL Open Font
License; see `assets/fonts/`. Made by compusophy.
