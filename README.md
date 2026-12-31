# compusophy

[![ci](https://github.com/compusophy/computehub/actions/workflows/ci.yml/badge.svg)](https://github.com/compusophy/computehub/actions/workflows/ci.yml)

A computer in one browser tab, and a colony of them.

compusophy is a desktop operating system that runs entirely in a web page: Rust compiled to
WebAssembly, drawing everything on one canvas, with no dependencies beyond its own workspace.
Floating windows, a home screen with folders, a terminal with a small shell of its own, files
kept in your browser, and AI built in, free. Nothing to install, and no server runs your apps: the tab is the
machine.

Its heart is the colony: one computer made of whatever devices join, a desktop, an old laptop,
a phone, a stranger's tab, each with the model it can hold. They pool what they know into one
model no one owns, the loom, by mixing each other's predictions, never by pooling weights, and
no one assigns the work: each node keeps what makes its own reading better, by rules every node
runs alike. It is early: measured so far between one person's devices, and with one stranger
at a time.

**Try it:** <https://compusophy.com>

## The colony

- **The loom** (`programs/loom`, [`docs/loom.md`](docs/loom.md)). A card is anything that gives
  the next byte a chance: counts of what followed, a small network, an open model, a few bytes
  that say how to look. A node's cards are woven, each to a weight it learns as it reads
  (`programs/weave`), and a node keeps a card only if its weave then reads text it held out in
  fewer bits. Between one person's own devices a card may be a small network; from a stranger
  only ways of looking and given text are taken. None of the parts is new (see "In standard
  terms" below): what is tried here is running them across devices with no one in charge.
- **Recall** (`programs/recall`). A device remembers all it holds, at every length: every place
  of its text sorted by what came before it, so what followed any run of bytes, short or long,
  is one search away.
- **The weak adds to the strong, where it knows what the strong has not seen.** Beside an open
  7B model's chances, a node with its recall read five held-out programs, in a language the
  model was never trained on, in 19.1% fewer bits than the model alone. That is the best case
  and a small one (6.5 KB, read once). Shown 64 KB of that language first, the model leaves the
  node 2.5% to add; on this project's notes, the model shown others of them, 0.3%. And it is one
  node beside one model: other devices' cards add nothing to that figure yet. (It read 21.5%
  until an outside review found that one of the five programs had a near-copy in what the node
  learned; the copies are out of the tape now, and a test keeps them out.) The model's recorded
  chances are in [`evals/pair/`](evals/pair/), with the command that reads them; every row is
  in `docs/loom.md`.
- **The public loom and the tape.** Switch on "Join the public loom" in the Loom window and your
  tab meets other people's over WebRTC; only cards cross. Tabs find each other through one small
  function (`api/signal.mjs`) and a public STUN server, with no relay, so some networks cannot
  link. Seen so far: one laptop left running at home, and a stranger's tab on another network
  (a GitHub runner's headless Chrome, `.github/workflows/browser.yml`), linked in seconds; not
  yet over days, nor from a phone's carrier network, where a relay is likeliest to be missed.
  The tape (`web/tape/`) is text given on purpose, which every node starts from, so
  what a node keeps can be checked by anyone.
- **A device gives its GPU as well as its CPU, whatever it is.** A program opens `/dev/gpu` and
  asks it for a matrix product; the worker answers by WebGL2, which every device that draws
  the OS has, so no device is left out for want of WebGPU. A node times its GPU against its
  CPU on its own work and uses it where it wins. Measured 2026-12-30 on a desktop of 2020 and
  laptops of 2014 and 2011: the largest network a node trains goes 1.3 to 1.5 times as fast
  with the GPU, so a device with one trains that; the small ones go no faster, since each
  product is still a round trip. Type
  `loom bench` in the Terminal for your own device's figures.
- **The seed** (`programs/seed`, [`docs/seed.md`](docs/seed.md)). A language of compusophy's
  own, small enough to read whole. Its compiler is written in itself and builds itself to the
  same bytes on every device, and its machine counts every instruction and the bytes it moves,
  refusing a module that is not well made, so a build or a run is
  a receipt any device can check by doing it again: the measure a cooperative of devices can
  credit compute by. The node is being written in it.

Next: the node in the seed, then a minimal OS that boots old x86 machines straight into the
colony ([`DESIGN.md`](DESIGN.md), "What is next"). What has been measured, what others did
first and what must not be claimed yet: [`docs/literature.md`](docs/literature.md).

### In standard terms

The code and notes use their own words. What each is, in the field's:

| Here | Elsewhere |
|---|---|
| the loom | an ensemble of next-byte predictors mixed online, as the context-mixing compressors do (PAQ, cmix), spread over devices |
| a card | one predictor (an expert, a model): n-gram counts, a small network, an LLM's byte chances |
| a look | a context function: which earlier bytes a table of counts is keyed by |
| the mix | a weighted sum of the predictors' chances, the weights set by how each has predicted |
| the weave | a weighted product of their chances with weights learned online (logistic mixing, a gated linear network's neuron) |
| recall | a match model of unbounded length over a suffix array of the device's text (as infini-gram, kNN-LM's kind) |
| the pair | a small model multiplied with an LLM's chances at inference (a product of experts) |
| keep | accept a predictor only if loss on held-out text falls |
| tell | gossip: offer a kept predictor to linked devices, each of which judges it for itself |
| the tape | the shared public text, and its fixed split into learned, judged and tested chunks |
| fuel, a receipt | deterministic metering (instructions, and bytes moved), so a claim of work is checked by doing it again |

## What's in it

- **The desktop.** Floating windows that snap, a home screen of every app, a dock of apps and
  folders you arrange, four themes (Mono Dark, Mono Light, Dusk, Dawn), and touch on phones.
  Profiles keep separate homes in one browser, each with an optional PIN.
- **Programs.** Apps are WebAssembly programs (WASI preview 1), each in its own Web Worker,
  under a small kernel in the page: processes, a file system, consoles, jobs and pipes. A program
  with a window describes it as a widget tree; the desktop draws it.
- **Text.** Select it with Shift and the arrows or a mouse drag (in the Terminal, the cells of
  its screen), copy it out of the tab with Ctrl/Cmd+C and cut it with Ctrl/Cmd+X; with nothing
  selected, a copy takes all the text the window shows. Ctrl/Cmd+Z undoes an edit and Shift+Z
  (or Ctrl+Y) does it again. Not yet: a selection by finger or by word, and a caret in the
  one-line fields.
- **Terminal.** A program drawing an xterm screen of `/bin/sh`, a small shell: two dozen
  commands of its own (`ls -l`, `cat -n`, `mv`, `rm -r`, `test`, ...) and the programs in `/bin`
  (`wc`, `rev`), pipes (`a | b`), redirects (`<`, `>`, `>>`), variables (`x=1`, `$x`, `$?`),
  `for`, `while` and `if`, scripts (`sh -c`, `sh file`), history. Not yet: `$( )`, functions,
  `cp`, `grep`.
- **Agent.** Type `agent` in the Terminal: a coding agent on the free AI that reads, writes and
  edits your files, runs the shell and checks apps, asking before it writes or runs. It learns a
  lesson from each failure it gets past, and keeps it for next time.
- **Studio.** Make an app by describing it. A coding agent writes it in applang, a small
  language made for this, then tests and fixes it. Games, boards, drawings, clocks and charts
  draw on a canvas: shapes, and pixels for boards of squares. In its code, the device offers
  how the line you are writing goes on, from the apps it holds: no model; Tab or a tap takes it.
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
  randomness, so the same commands give the same state and the same hash. The tests replay
  them to check it; nothing in the running OS replays yet.
- **Small by aim.** The boot download aims at 224 KB gzipped and is past it today, at
  269 KB; everything else is a program fetched when it first runs. A module aims at 2,000 lines. `scripts/caps.sh` and
  `scripts/budget.sh` measure both on every build, as gauges: a size never blocks work.
- **Server code only where a tab cannot go.** `api/` holds three functions: the proxy that
  makes the AI free (no key in the browser), the feedback inbox, and the meeting place where
  two tabs swap WebRTC descriptions once.

| Path | What it holds |
|---|---|
| `crates/` | The OS: the desktop, window manager, widgets, text, kernel, program worker |
| `programs/` | What runs in it: Studio, the Assistant, the system apps, Activity, `sh`, `agent`, applang; the colony's `pool`, `loom`, `weave` and `recall`; the `seed`. Dev only, never shipped: the evals' suite and harness, and the labs |
| `docs/` | Notes: the loom and what was measured, the seed, the colony's results, the research on swarms |
| `evals/` | The evals' records and replays, and how to run them and read a gain |
| `tools/` | Dev only: the static server for `dist/`, the eval runner, and a driver of a headless browser |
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
