# compusophyOS — design

Status, 2026-09-30: R1, the desktop, is built. Everything runs in the
browser tab, serverless; windows float. Author: compusophy. `CLAUDE.md` is
the short operating map; this file is the why and the shape.

## Vision

- **A computer in your browser tab.** Open a URL and you have a desktop,
  files, a terminal, an editor and apps. Nothing is installed and nothing
  leaves the tab: the tab is the sandbox and the machine. No native helper,
  no shell tunnel, no server doing the work.
- **Fast, quiet, beautiful.** The first frame lands within 100 ms of the
  wasm arriving; an idle desktop draws nothing and costs no CPU. Floating
  windows as on Windows and Pop!_OS COSMIC, ultra minimal and exact: every
  edge on a device pixel, every color from the theme, every change eased.
- **AI-native.** An agent is a first-class user of the OS: its tools are the
  OS's own capabilities, its eyes the UI tree. Computer use without
  screenshots.
- **Composable all the way.** One unit, the cartridge (bounded, confined,
  metered, replayable), at every scale: event handler, app, desktop,
  device, household, mesh. The OS can run inside itself.
- **From small total languages to models that compute.** applang is total
  and fuel-bounded: every run provably halts within its fuel. Programs that check and run
  become training data; later, models trained on opcodes and lexicons
  rather than English, an LLM that compiles, abstracting functions into
  functions all the way down. That long arc is why determinism, fuel,
  receipts and content addressing are built in now.
- **Useful first.** Old things done better and faster, new things that were
  not possible, done together: compute shared across tabs, devices and
  people (computehub).

## Principles

The constitution. `scripts/caps.sh` holds its gates in CI and gauges the
sources' sizes; `scripts/budget.sh` gauges the download's.

1. **Rust only.** JavaScript is wasm-bindgen's generated glue, the one-line
   bootstraps (`web/index.html`, `web/worker.js`) and the server functions
   (`api/*.mjs`, Node's own modules only): what cannot live in a tab, the
   free AI's credentials and the feedback inbox.
2. **Zero external dependencies.** Only workspace siblings, except the web
   crates `platform` and `os`, which take wasm-bindgen (pinned), js-sys
   and web-sys. Build-time tools never ship.
3. **Scale without bloat.** Sizes are gauges, never gates: measured and
   reported on every build, a figure past its aim marked, and none ever
   blocks a feature, a commit or a deploy (compusophy, 2026-10-08: the caps
   had come to cost more than they saved). Each gauges a real cost:
   - *speed* is bytes: what boots, and each program, which loads only when
     opened (the sizes below), so a thousand programs cost nothing until
     one is used;
   - *understanding* is module size: a crate, a program or a server
     function aims at 2,000 lines (tests 1,000 more), small enough to read
     whole; the OS (`crates/`, `tools/`), which everything stands on, at
     25,000 (tests 12,500) in all.

   *Coupling* is a gate, not a size: a program depends only on `programs/`
   and the OS's pure shared libraries (`uiwire`, `icons`, `vfs`), and
   reaches the rest of the OS only through WASI preview 1 (files, the
   console) and uiwire (its windows). So programs can live in repos of their
   own, a library anyone adds to, and `programs/` has no total. Past an aim,
   a split or a lazy load is worth a thought; the work goes on either way.
4. **Sizes** (gzip -9; a real host's brotli is smaller), aims to steer by:

   | what | aim |
   |---|---|
   | boot: every top-level file in `dist/` (page, glue, wasm with the boot font) | 224 KB |
   | deferred: `dist/fonts/deferred/`, fetched right after the first frame | 30 KB |
   | lazy: the rest of `dist/fonts/`, fetched when a terminal first opens | 60 KB |
   | system: `dist/cpu/`, the program worker | 40 KB |
   | each program: `dist/bin/*.wasm`, fetched when it first runs, then cached | 256 KB |
   | licenses: `dist/licenses/`, never fetched by the page | not counted |
   | first frame after the wasm arrives | 100 ms |
   | idle | zero frames: one only on input or while an animation runs; the one opt-out exception, the living grain, which the GPU alone moves (up to 60 a second, the last list drawn again) while it shows |

5. **Deterministic core.** `wm` and `vfs` (and the kernel to come) use
   integer math, no clocks, no hash-ordered collections and no randomness:
   the same commands replay to the same state and the same canonical hash.
6. **One canvas.** The DOM is the `<canvas>` and one hidden `<textarea>`
   that `platform` owns for IME, dead keys, paste and phone keyboards.
   Everything visible is drawn on the canvas.
7. **Weak devices are the baseline.** WebGL2 only; WebGPU is optional
   (local models).
8. **Every failure is coded and spanned** in the language crates; never a
   wrong-but-clean result. `#![forbid(unsafe_code)]` everywhere.
9. **Designed for computehub now:** determinism, fuel and receipts,
   messages that could cross a network, content addressing, capabilities
   as handles.

## Architecture as built

```
DOM event → platform::Event → os → shell::Input → host → ui::AppEvent → app
app → ui::Request → host (Effect) → shell → os → platform::Ctl → browser
frame: os → shell::draw → gfx::DrawList → platform::Renderer: one draw call
```

| crate | role |
|---|---|
| `fuel`, `lang` | forks of litelite 0.2.0 (`4f5e056`): budgets; diagnostics, lexer and parser kit |
| `applang-syntax`, `applang` | the tier 0 app language: front end and checker; runtime |
| `wm` | floating window manager: integer geometry, stacking, snapping, focus; deterministic |
| `vfs` | in-memory filesystem (`/apps`, `/home`, `/tmp`); deterministic |
| `font` | TrueType reader and anti-aliased glyph rasterizer |
| `gfx` | draw lists as one instance buffer, the glyph atlas, the WebGL2 shaders |
| `text` | font slots and fallbacks, measuring, wrapping, glyphs on the atlas |
| `ui` | immediate-mode widgets, the themes, the `App` trait and `Cx` |
| `terminal`, `vt`, `term` | the Terminal: an xterm screen, a wasip1 GUI program off the boot download; its escape parser and screen model |
| `sh` | the shell the Terminal runs: a wasip1 program on its console |
| `agent` | the Terminal's coding agent: a wasip1 program on its console that works on the person's files with the free AI and tools, and keeps lessons from the failures it gets past |
| `apps` | a terminal's console in the boot: its shell, and its window's keys, text and wheel as events |
| `system` | About, Editor, Feedback, Files, Welcome and Settings, and it serves Activity: one wasip1 GUI program (`dist/bin/system.wasm`), off the boot download |
| `activity` | Activity, the resource monitor: graphs of CPU, memory, frames and the AI over the last minute, storage, a table of what runs |
| `studio` | the applang editor, and `AppHost`, which runs `.app` files |
| `coder` | the coding agent Studio runs: write, check (compile, smoke on 3 seeds, the icon line as the desktop reads it), fix by SEARCH/REPLACE edits, keep the best so far, stop by budget; sans-IO, replayable |
| `evals`, `makes` | the evals: a suite's tasks run through the coder over a wire (the live free AI, or a recorded run replayed), each run's records and AI exchanges kept, runs compared with confidence intervals; Suite 1, Studio makes: apps described precisely, made, then driven headlessly and graded by what they show |
| `assistant`, `chats`, `files` | the Assistant, the overlay AI that uses the desktop: a wasip1 GUI program off the boot download; its chats: each one's transcript and memory, their file, their row on its card; its file tools, the person's files by paths from the home, clipped and coded |
| `uiwire`, `uiview` | the remote UI protocol GUI programs speak; the desktop's half, which draws their trees |
| `canvas` | a program's `Canvas` as the desktop draws it (its shapes and pixels in the theme, on device pixels, its texts on it kept inside it) and lists it for the AI |
| `host` | the wm plus one app per window, the home screen's apps, windows held by the pointer, the keyboard's squeeze; motion, frame geometry |
| `home` | the top bar, the home grid in the person's order (icons carried, the selection box), folders, the bottom row (the person's dock of apps and folders at the left, the Assistant at the right), menus, touch |
| `shell` | the desktop around `host`: chrome, keys, the overlay; wires the home screen to the pointer |
| `platform` | the browser boundary: canvas, WebGL2, input, textarea, fetch, storage, cursor, the clipboard a copy goes to |
| `os` | the wasm entry: fonts, VFS, the app registry, theme storage, event glue |
| `report` | telemetry: notes of what the page saw, feedback and error reports to compusophy's inbox (`api/feedback.mjs`), the outbox that keeps each until it is taken, a panic's beacon |
| `tiny` | a decoder-only transformer in plain Rust, no dependencies: a byte-level BPE, forward and hand-written backward passes in f32, AdamW on threads, sampling with a KV cache, a weights file checked by its hash; seeded, the same bits on any number of threads; the n-gram baseline it must beat; a map over threads |
| `lab` | the model lab, a dev tool never shipped: the corpus of verified applang programs (`data/manifest.tsv`), decoding constrained by applang's lexer and parser, and the commands that train tiny and measure what it writes (`data/results.md`) |
| `tools/serve` | dev-only static server for `dist/`, never shipped |
| `tools/eval` | dev-only eval runner: the system's `curl` against the free AI, paced under its limits; never shipped |
| `tools/tab` | dev-only driver of a page in a headless Chrome over its debugging port: that a page boots there, and a stranger's tab that joins the public loom from another network (`.github/workflows/browser.yml`, started by hand); never shipped |

Package names are `compusophy-<x>`; each crate's `[lib] name` is the short
one. Forked crates keep their Apache-2.0 license and note their origin.

### Rendering

- One WebGL2 context and, normally, one instanced draw call per frame.
  Every instance is a quad: fills, borders, soft shadows, icons, glyphs,
  linear gradients, elliptical glows, film grain and lines (segments with
  round ends, which canvases draw). Rounded corners and
  shadows come from signed distances in the fragment shader; smooth ramps
  are dithered, so there is no banding and there are no textures but the
  glyph atlas.
- Frames are on demand: an input that changes the screen asks for one; an
  animation asks for the next from inside each frame and stops asking when
  it ends. The timers are the minute tick behind the clock and the
  kernel's wake. The living grain is the GPU's alone: its seed in the list
  only says it lives, and the shader takes a new pattern from `u_grain`,
  the frames the renderer has drawn. While the desktop is idle and the
  backdrop shows (no window maximized over it), each animation frame, at
  most one each 15 ms, the renderer draws the last list again, the count
  moved (`Renderer::regrain`): no list is built and the app is not asked
  (`App::shimmer` says whether it lives and shows). It was 8 new patterns
  a second, each a whole frame by timer, which read as a stutter
  (feedback #21). It is still under `prefers-reduced-motion`, on a hidden
  page, when Settings → Appearance → Living grain is off, and where the
  processor does the drawing (`render::by_cpu`, by the renderer's name): on
  a machine without a working graphics card it took 3 to 4 of an old
  laptop's 8 threads, and still takes 1% of one. After the
  app's last frame of a burst the renderer draws that list once more,
  unchanged: WebKit can show a canvas's frame only once another is drawn,
  so a program's first frame or a Terminal's echo stayed unseen until an
  input drew (the 8 a second hid it, but under reduced motion Studio stayed
  "Starting" in WebKit before this too).

### Text

- `font` parses TrueType (`glyf`) and rasterizes coverage at any size, so
  any pixel ratio and any font loaded at runtime work.
- Three built-in slots, Inter Regular (`Sans`), Inter SemiBold
  (`SansBold`) and JetBrains Mono (`Mono`), plus up to 8 fallbacks. Fonts
  load in three groups, each with its budget: **boot** (Inter Regular,
  subset, inside the wasm; the first frame needs only it), **deferred**
  (SemiBold and Mono, fetched right after the first frame; until then bold
  draws as Regular and mono cells stay empty, on the same grid) and
  **lazy** (symbol fallbacks for terminals, fetched when one first opens).
  Subsetting and licenses: `assets/fonts/README.md`.
- Glyphs are rasterized at `size * dpr`, cached in a 1024 x 1024 atlas and
  placed on whole device pixels; only changed rows are uploaded. A full
  atlas is cleared and the frame drawn again.

### The desktop

- Bottom to top: the wallpaper (the theme's base color, up to four soft
  glows and grain), the home screen's icons, the windows, the bottom row,
  the top bar, carried icons, menus, tooltips.
- **Starting**: a new tab opens on the welcome, the boot's own first frame
  (`logon`; no program, no worker): compusophy's mark comes in once from
  the center out (618 ms, 365 round fills), the clock sits in the bar's
  place, and the name follows when its font lands. The column steps down
  from the mark by powers of φ: a 144 px mark (89, 55 on smaller screens),
  the name s/φ³ under it and as large, the circles (55 px, 1/φ apart) φ²
  that under the name, the whole at the golden section of the room, φ
  times as much space under it as over it. The mark is art; the
  record is truth: under them a hairline holds one segment per stage of
  the real start as the browser timed it (the page, compusophyOS's
  download, its start to the first frame, the deferred fonts), at its
  measured times, gaps kept, with a caption (`Loading fonts…`, then
  `Ready in 412 ms · 218 KB`); a tap opens a card of the stages, the
  start's own 100 ms budget among them. Nothing is simulated, and waiting
  draws no frames. Every visit, the first too (guest alone), shows the
  profiles as circles (people are round, apps rounded squares): each
  face a ring a pixel wide holding dots, guest's none, and each profile
  added the fewest no other has (one, then two...), set in Settings →
  Appearance among ten; the ring in the accent on the one in focus (the one
  that signed in last), then Add, a ring around a plus; a tap, or the
  arrows and Enter, signs in. Holding a circle 500 ms (or a right-click)
  opens its menu: Rename, Set a PIN (or Change PIN, Remove PIN), Remove
  profile (confirmed, with its files' size; never the last). Escape always
  goes back a step. Signing in puts the profile's /home back and makes its
  desktop as the mark flies to the bar's and the welcome fades off it
  (220 ms). A reload of a signed-in tab (its `sessionStorage`) goes
  straight to its desktop, never a PIN's. **A PIN** (optional, 4 to 8
  digits, offered as a profile is added) is a curtain, not a lock, and the
  words say so: files are not encrypted. It is typed on the phone's number
  pad (one dot a digit; the last checks it), asked at every page load,
  checked by the browser's own PBKDF2-HMAC-SHA-256 (WebCrypto, 100,000
  iterations, a random salt), never sent or kept: the list keeps its
  record. A wrong one swings the dots and clears them. It guards signing
  in, renaming and changing it; removal never needs it, so a forgotten PIN
  means removing the profile with its files. **Sign out** (the
  desktop's menu) keeps /home at once, forgets the tab's profile and
  reloads; if the files could not be kept, a card offers Stay or Sign out
  anyway. Welcome no longer opens by itself.
- **Top bar** (44 px): the mark at the left is Show desktop (mod+D too):
  it minimizes every window that shows, each into its tile, and closes an
  open folder or menu (it answers above them too); pressed again with no
  window shown since, it brings those windows back in their stacking
  order, the top focused (once another shows, the next press minimizes
  again). The date and time sit in the middle; Feedback (a bug) and
  Settings at the right. A tooltip under each button names it (the
  mark's says what its press does next: Show desktop, or Bring windows
  back); pressed, a button's or tile's tooltip goes until the pointer
  leaves it and comes back. Welcome is in the System folder.
- **Windows** float in a stack; focus is the top of it. A 40 px titlebar
  carries minimize, maximize and close at the right, as on Windows. Drag a
  titlebar to move (a maximized or snapped window comes back to its normal
  size under the pointer); double-click it to maximize or restore; drag an
  edge (6 px) or corner (14 px) to resize. Dropped at the left or right
  screen edge a window snaps to that half, at the top it maximizes, near
  two edges it takes that quarter. A new window opens 28 px right of and
  below the focused one (at the screen's corner when that would cross the
  right or bottom edge; centered when no window is visible), and 64 px of
  every window stays on screen. When the screen changes size, windows shrink
  and move the least to fit inside it. Every change is a `wm::Cmd`, so
  window state replays and hashes.
- **Home screen**: every app is an icon behind the windows (Studio,
  Assistant, Terminal, then each `~/apps/*.app`), or in a **folder**:
  System (Activity, Settings, Feedback, About, Welcome), Games and
  Productivity (the Editor, Files) at first; an app's menu moves it (Move
  to: a folder, or the home screen; `home::folders`, kept as `folders`). A
  folder that holds any is an icon of its first four apps' tiles, and opens
  as a panel over the dimmed screen (all but the top bar's mark, which
  still answers), its apps four across: a click opens one, and anywhere
  else (or Escape) closes it. Its menu opens it and adds it to the dock
  (see Dock). Each icon sits in a cell of
  a grid: down the columns from the top
  left on a wide screen, in rows of four on a phone; there is no other
  list. A `.app` file's icon is the one its header draws (`// icon:` under
  its first comment: line, loop, fill, ring, dot and arc on a 24 x 24 grid,
  which Studio's AI writes for every app it makes, drawn in the glyphs'
  weight and the theme's ink by `icons::made`, whole or not at all), else
  its sigil, sacred geometry made from its name; on its name's hue either
  way. A click opens; a mouse dragged 4 px carries an icon; a finger held
  500 ms picks one up: moved 8 px from there it drags, lifted unmoved it
  opens the icon's menu. A carried icon lands in any cell, as on a phone:
  on an empty one nothing else moves (the cell it left stays empty); over
  another icon, that one and those after it, up to the first empty cell,
  slide a cell on to make room (on a grid full to its end, back). A new app
  takes the first free cell. A finger held anywhere else opens the menu
  there, if there is one; where there is none (an app's widget) it is still
  a tap when it lifts. A mouse dragged on the bare desktop draws a box that
  selects the icons it touches; Enter opens them, dragging one carries them
  all, kept as they were around it, and an app that takes the focus ends
  the selection. A wide screen and a phone each keep their own arrangement
  (their grids differ in shape; one never arranged shows the apps packed in
  their order, new ones last); a cell off a screen made smaller (a phone's
  keyboard) is kept for when it grows back. Kept as `home.order`: `@2`, then
  `name:wide:narrow` per app, a cell `col.row` (before: the names alone, in
  order, read as that order packed).
- **Bottom row**: one row of 44 px tiles along the screen's bottom (62 px
  with its margins), always there, so the work area never changes with it.
  No shelf, no button: tiles on the wallpaper, as the home grid's are.
- **Assistant**: alone in the bottom-right corner, its own app tile (the
  sparkle on its hue, as on the home grid); its hit reaches out to the
  corner. It opens and hides the Assistant (Alt+Space too; its menu asks
  it), which is never a window: the overlay, a card above the tile, its
  right edge the tile's (a sheet on a phone, its edges the row's), that
  uses the desktop for the person. Its card keeps **chats** (`chats`), each
  with its own transcript and memory (its last 4 tasks), so a request
  carries only its own chat's past; 8 at most, a new one past that letting
  go the one left longest ago, never the one just left. One row over the
  prompt, as much as the card's width holds (a phone's too): the current
  chat's chip, lit, then the others' that fit (each named by its first
  prompt) and "N more" for the rest, New chat, and Compact once the memory
  passes 1 KiB, more than a note takes. A chip switches; the lit one, or
  "N more", lists them all, with Delete chat (asked again). Compact has the
  model, with no tools, condense the chat into a note of 600 bytes at most,
  which takes the memory's first place (the 3 latest tasks follow it) until
  the next folds it in; the pill and Stop meanwhile, and a failure leaves
  the memory. A task is remembered as it is kept, each text 1,000 bytes
  at most, so a chat's memory never outgrows a request. Kept in
  `~/.assistant/chats`, a line format read defensively, 256 KiB at most
  (one that does not read is set aside as `chats.bad`, one a newer OS kept
  is left as it is, and one that cannot be read or set aside is never
  written over; the card says which); the Assistant's file tools never
  reach that folder. A finger's tap leaves the keyboard down
  until its field is tapped. A dot under the tile while the overlay shows
  (the accent's while it has the keys). While it works the overlay is a
  pill: one line of what it does, and Stop at its right edge however the
  line changes (its press reaches across the pill's height); the dot
  beats, and each act flashes what it touched. While a question waits it
  is the card again, the question last, with Stop under it. A task steps
  aside for the window the person uses next (uiwire `Yield`, sent alone
  in a frame, so a desktop older than it drops that alone). Once it
  presses, types or keys into a canvas or grid (a game's Start), that
  window takes the keys at once, the pill staying with Stop, so the game
  is played as it starts, not lost behind the overlay. Answered in such a
  window, or in one it opened or raised (or that came up new with the
  keys after its act), still focused and shown, the overlay hides, that
  window with the keys (raised only while the overlay showed: never taken
  from what the person moved on to); the answer waits in the chat, the
  tile's dot the accent's until the overlay shows again, as after any
  task that ended while it hid. The card stays for a question, a failure
  (the last result one, an AI error, Stop), a task that changed a setting
  (a theme; in Settings any act but a tab's press), and, in a window only
  opened or raised, an answer the person asked for (`chats::asks`: a
  question mark or a question's word) or one that asks: there the answer
  is the news. Answers and questions show as plain text (a model's
  backticks and bold taken out), each receipt counting its steps ("1
  step"); the model is told its last reply asks nothing (ask_user does)
  and claims only what the latest screen shows (after a press into a board
  or a game, only what it did, never its live state, a length or a score,
  which moves on before the person reads it), and its screen header says
  a touch screen (the person's last press a finger's), so its hints name
  taps, never keys. It opens an app by the name the home screen shows, in
  any case, with or without `.app` (`host::Host::named`: a made app in
  `~/apps` too, where `snake` was once no app, E0914; with `.app`, only
  a made one, so `files.app` is never Files).
  Only Stop, or Escape while the overlay has the keys (which, at a question
  or before the pill shows, hides the card too), stops it: the
  person's own presses, keys and wheel go where they go beside its acts
  (one on the bare desktop leaves the pill in view), and an act on a
  window they closed fails as gone. A program that failed starts again at
  the next summon. Later it listens.
- **Dock**: the person's own, left-aligned from the bottom-left corner:
  nothing in it at first ("Add to dock" from any app's or folder's menu,
  or its icon dragged onto the row, which opens a gap under the pointer,
  the icon going back to its place; "Remove from dock" from its tile's),
  then the other running apps, so a phone can still switch windows, past
  a hairline; a dot under each running one (the accent's while it has the
  keys), a lift and a tooltip on hover. Kept tiles move as icons do: a
  mouse drags one past 4 px, a finger held on one picks it up (moved 8 px
  it drags; lifted unmoved, its menu); the others slide aside and the
  order is kept (`dock`: names joined by commas, a folder as its icon's
  `folder:<k>`, as `home.order` keeps it; no app is named so, and an
  older build, whose registry knows no such app, shows nothing for it and
  keeps it). Tiles shrink evenly to fit beside the Assistant (8 apps get
  34 px on a 411 px phone; never off the screen). A click opens, focuses
  or minimizes; windows minimize into their tile. A **folder**'s tile is
  its icon's, the same size, its name the tooltip; a click (a tap) opens
  its panel risen out of the tile, as macOS's Stacks do: grown from it
  (180 ms), centered over it 8 px above the row, inside the screen,
  nothing dimmed (it reads as the tile's own, as a menu is its press's);
  its dot is the accent's while it shows, as the Assistant's while the
  overlay does. An app clicked opens and the panel closes; Escape or a
  press anywhere else closes it. Its menu: Open, Remove from dock. It
  shows no running dot: its apps that run, if not kept themselves, show
  past the hairline with their own, and minimize there. Emptied, a folder
  leaves the row as its icon leaves the home screen, but stays kept, back
  in its place once an app moves in again. The Assistant's screen names
  no dock tiles: it lists the home screen's apps, those in folders among
  them, never a folder. The person's own apps (`~/apps/*.app`) also offer
  **Delete** in their menu, asked again in place ("Delete for good"):
  their windows close, the dock lets them go and the file goes, with
  /home as kept.
- **Keys** (`mod` is Alt or Meta, without Ctrl):

  | keys | action |
  |---|---|
  | mod+Space, mod+A | show or hide the Assistant |
  | mod+Enter | open a terminal |
  | mod+D | show the desktop, or bring back what it minimized |
  | mod+Q | close the focused window |
  | mod+Up | maximize or restore |
  | mod+Down | restore a maximized window, else minimize |
  | mod+Left, mod+Right | snap to that half |
  | mod+Backquote, mod+Shift+Backquote | focus the next, the previous window |

- **Motion**: one ease-out curve, CSS `cubic-bezier(0.2, 0.8, 0.2, 1)`.
  Windows open (fade and grow from 96%, 180 ms), close (140 ms), minimize
  and come back (220 ms), and glide when they maximize, restore or snap
  (200 ms); dock tiles lift (120 ms), icons and dock tiles slide aside
  (180 ms), a folder rises out of its dock tile (180 ms), themes crossfade
  (200 ms). Drags and resizes follow the pointer exactly.
- **Themes**: Dusk (near-black `#07080C` with violet, cyan and magenta
  light), Dawn (warm paper with peach, lilac and sky light), Mono Dark
  (black, white and grays, no light; the default, which a first visit and
  an unknown name get, as does Mono, its name before Mono Light) and Mono
  Light (its opposite: white windows over a pale gray, black ink and
  grays, a black accent, no light; a soft shadow and a white top edge as
  on Dawn). Settings shows them in a row, the default first and the rest
  after it, around (Mono Light, Dusk, Dawn), the current one ringed
  in the accent and checked at any width (a check on a disc of the accent
  in its miniature's top right corner, clear of its name); narrower, two
  across, the dark ones over each other. A theme is plain
  data: backdrop, surfaces, glass, text ramp, one accent and the
  terminal's 16 colors; nothing draws from a color constant. The choice
  is kept in `localStorage` under `compusophy.theme`.

### Apps

- An app implements `ui::App`: title, icon, `draw` into a `ui::Ui` over its
  content rect in the current theme, `event`, `wants_text_input`,
  `preferred_size`. The UI is immediate-mode; the pointer is routed by the
  hit regions of the last frame.
- Apps reach outside themselves only through the `ui::Cx` of an event: the
  VFS, the page clock, and requests (open or close a window, load the
  fallback fonts, switch the theme). `os` owns the registry: `remote::open`
  makes the GUI programs' windows: `terminal`, `about`, `editor`,
  `editor:<path>`, `feedback`, `files`, `files:<dir>`, `welcome`, `activity`
  and `settings` (the `system` program), `assistant`, `studio`,
  `studio:<path>` and any `*.app` path.
- **Terminal**: a program like any other (`terminal`: `vt` + `term`), off
  the boot download. Its window holds a console (`apps::Console`): the
  shell on the kernel's console the size the program asks for
  (`Request::Tty`), what it types going in (`Request::Input`), what the
  shell writes and its end coming back as events, and the window's keys,
  text and wheel too; the program draws its screen as a `Node::Screen` of
  8 x 17 px cells, which the desktop paints (`ui::screen`). It runs
  `/bin/sh` (the `sh` program: `ls` (`-l` a line each, its kind and size:
  the files keep no dates), `cd`, `cat`, `mkdir`, `mv`, `open`, `edit`,
  `run`, `theme`, ..., `~` for the home, `#` comments, and programs such
  as the toolbox's `wc` and `rev`, which read the files they name or else
  their input, joined by `|`, with `<` and `>`; commands joined by `;`,
  `&&` and `||`; `*` and `?` matching the names in a directory; `sh -c
  line` and `sh file` run scripts, ending with the last line's status),
  which edits its line on a raw console and runs programs as the kernel's
  jobs on a cooked one. wasi-libc names a process's starting directory
  (preopen `.`) and `/` alike, so `sh` and the toolbox open an absolute
  path from there, up to `/` (`./../../notes` from the home): else `/notes`
  would be the home's.
  What only the desktop can do the shell asks in its own escape,
  `OSC 1729 ; verb ; arg` (`open` an app, switch the `theme`), as programs
  already ask a terminal for its title.
- **Agent** (`agent` in a terminal): a coding agent, as on other systems'
  command lines. Given a task (`agent make a pomodoro app`, or one a line at
  a time; `/help` lists its commands) it asks the free AI with eight tools:
  read, write and edit a file, list a folder, search under one, run a line
  in the OS's own shell (the `sh` library in-process, so `cd` stays and
  `open` opens apps; a job's stdout is caught in a file of the agent's own,
  made new in /tmp, so two agents never share one), check an applang app
  (`coder`'s compile and smoke test) and read applang's guide. Reads run
  freely; writes, edits and commands wait for the person's yes (`[y]es [n]o
  [a]lways`, or `-y` before the task: in its words, a `-y` is a word, and
  `/yes` toggles it). A line runs unasked only if the shell reads it
  (`sh::commands`) as one reading command alone (`ls`, `cat`, `cd`, ...:
  nothing joined by `;`, `&&`, `||` or `|`, no `>`, no /dev); one that may
  remove, move or overwrite (`rm`, `mv`, a `>` that does not append), or
  runs a program but /bin's `wc`, `rev` and `hello` by name (judged by what
  runs: `sh` or `agent` by any path or `#!wasm` alias, a program named by a
  pattern), asks each time, always or not, as does a write that replaces a
  file (always covers new files, appends and edits). No file tool, nor its
  shell, reads or writes a device (but /dev/null). The reply streams in as
  it comes, and each tool shows a line of what it does and one of how it
  went; what the model wrote shows with its controls in caret notation
  (`^[`), so none of it styles the screen or asks the desktop (`OSC 1729`);
  no path it names holds a control (a program's error on stderr reaches the
  console as it is, and could show one), and the shell's asks reach the
  Terminal only from a line the person let run. It reaches the AI as a
  window's program does, a `Request::Ai` written to /dev/draw and answered
  on /dev/events: the Terminal's window passes on the AI requests of the
  programs its shell runs (`apps::asks`; nothing else of their frames, and
  no other process's), and a request whose process ended (Ctrl+C, a kill) is
  stopped at the hub's next pump, as at a window's Close, before another
  byte, and one it asked as it ended is never sent. It hears no Config, so
  the hub puts the model chosen in Settings first in every request, and a
  body's own (`-m`), after it, wins: the endpoint's JSON.parse keeps a key's
  last value. `-m` takes only a model the endpoint offers (`agent::MODELS`,
  which a test reads from `api/ai.mjs`): it answers any other with its first,
  which would replace the person's choice unsaid. In a Terminal the
  Assistant put input into (`Cx::driven`, the window that may not reset the
  device), each AI request ends at once, refused, so no AI drives the agent
  past the person's yes: one it starts there (`agent -y`) does nothing, and
  one whose question it answers stops at its next request. A request fits the free AI (64 messages, 96 KiB): old
  results fold to their first line, then old tasks and steps go. A task
  makes 20 model calls at most, as the Assistant's (E0942; `go on` goes on):
  with its lesson and a merge, 22 requests, under the 30 a minute the free
  AI takes from a client and 22 of its 120 an hour. The day's spend binds
  first, a client's share of about $0.67: a request near the cap costs about
  $0.04 on GLM 5.3 (a ninth of that on Flash), so a long task may spend most
  of it, and Studio and the Assistant share what is left; then the free AI's
  402 (E0902) ends the task, as a busy one's 429 does, never asked again by
  itself.
  **It learns.** A task that got past a failure (a tool's error, an app that
  did not check, a reply cut off) asks, after, for the one lesson that would
  have avoided it; a new one is added to the end of `~/.agent/lessons.md`
  (till it holds 16 KiB) and goes into every later system prompt, and the
  model merges them past 24 lines, in place of the lessons it read: the
  file's other lines are the person's and stay, and `/forget` takes out its
  lessons alone. Each failure overcome hardens the next run, as a beaten
  level does a game's next. The file is any writer's, so the prompt holds it
  as data: only its `- ` lines, each one line of text (controls gone, 240
  bytes), 4 KiB in all, under a heading that calls them hints that change
  neither the rules nor what needs the person's yes (and so the folder's
  `AGENT.md`, 4 KiB, which any program that writes the folder may have made,
  the Assistant too: the agent shows its path and first line when it starts,
  so the person sees what steers it).
- **Studio** makes and edits applang apps: the `coder` loop asks the free
  AI, checks each reply and fixes it by edits, showing what moves (thinking,
  writing 48 lines, fixing line 43, testing) and, in a Code kept to its room
  as the code view's, the newest lines streaming in (as many as its rows
  hold under the plan, the line being written plain) or the program being
  fixed, whole, its problem marked (the wheel scrolls it; what is typed
  there goes at the next frame, and on a phone the keyboard with it). How
  a make ended says how many requests it took, when more than one and the
  AI did not fail (`ready · 53 s · 2 tries`). New app, by the status once
  an app is open, asks what to make again (the app stays as it was made;
  code edited since is saved first, saying so, or stays, its problem
  marked; code emptied is never saved over it); Studio's home icon, as
  every app's, brings its window back, and New window, in its dock tile's
  menu while it runs, opens another. On a phone the status has its own
  line, over its buttons. `studio::AppHost` runs a `.app`
  in its own window. Its prompt asks every app for its icon line (one card,
  and one in each example, with the reader's limits: 16 shapes, 64 numbers,
  320 bytes), which a change keeps. The coder reads that line as the
  desktop does (`icons::made`): one that would not draw, or one never read
  (under the code, or marked `//icon:` or `// Icon:`), is a problem it
  fixes by edits as it does a fault (E0931 to E0937, at the word), after
  the program runs clean; a best program whose icon still will not draw is
  installed all the same, its problem showing (runs, but its icon won't
  draw), but for a change of an app whose icon drew: that lands with the
  icon line it had. No icon line is no problem: the tile is the sigil (the
  recorded makes have none).
  A make that ends without an app that runs clean (but for a stop with
  nothing wrong showing, or the free AI busy or out of credit before any
  program came back), and the app's last fault in Studio's preview (kept
  under the app until another shows or the program changes), offer Send to
  compusophy by the status; an app in its own window offers none. The tap
  is the consent (the Assistant's press asks the person's yes itself, as
  in Feedback); each goes once (`Request::Feedback`, never the desktop's
  context): what was asked, how it ended (its code and problem, the make's
  own code for why it stopped, each request's kind, tokens, time and the
  problem it left) and the program, clipped to 8 KB, so compusophy sees
  what applang or the coder lacked; when applang can make nothing close,
  it is an idea, else a bug.
  Made apps draw: `canvas W, H, scene();` is a picture
  of square units (y down, scaled to fit) that `scene` draws with rect,
  circle, ring, line, text, sprite and pixels in the theme's 12 colors, sent
  as uiwire's `Node::Canvas` (a display list, never a bitmap); only what a
  canvas calls draws, and it changes nothing but its own lets, so a render
  stays pure. `pixels(cells, x, y, w, side)` draws a list of ints as
  squares `side` units wide, `w` a row, -1 none and 0 to 11 a color:
  boards, paintings, life. Pixels are whole rows, 64 x 64 at most and
  16,384 in a render, or a coded fault (E0224). Each row's run of one
  color is one fill on the desktop and one ink of the render's 4,096 (with
  each shape, sprite square and text character), so a plain 64 x 64 board
  fits where a busy one faults (E0222). The AI reads where pixels are and
  their size, and each board's squares, a row a line, as a grid's, while
  those listed stay within 1,024 in all (a board past what is left is its
  place and size alone). A text centers on its point, a character about
  half its size wide; one whose point is on the canvas (x from 0 to its
  width, y to its height) stays inside it, a quarter of its size in (near
  an edge it moves in, so a score at x 2 starts at the left edge and one at
  the width ends at the right), and the smoke test faults such a text
  wider than its canvas (E0225, each character reckoned 2/5 of its size);
  one whose point is off the canvas stays where it is. A canvas's handler
  sees the tap's `x` and `y`; a drag taps the units on its way as a drawn
  line has them (one a column or a row: a diagonal skips a unit whose
  corner it clips), one every 4 px or so (64 for a sample at most, so a
  sample up to 256 px away leaves no gap), and waits until the frames of
  all it sent (and of the Ticks before them) are answered and drawn, so a
  paint app paints a line with no gap where a steady drag goes. Where a
  drag goes meanwhile is held (`uiview::Play::held`, as a share of the
  board, which may move), and once those are drawn the window
  (`os::remote`) asks a frame and taps it then, after any Tick due, so a
  stroke quicker than a frame's round trip, or a stroke's end, is painted
  too, unless anything else went to the program first (a key, a click,
  another press): it reads what the person did in order. A handler runs
  for each unit a drag crosses, so the card asks that a tap steer, aim or
  paint, and that turning, dropping or firing be a button. Grids and
  canvases are boards: they take the room the window's other widgets
  leave, the most those took above the first board and around them since
  the window's size or its boards changed (`uiview::View::around`), the
  room left above drawn above it, so a board keeps its size and place as a
  button or label comes and goes, after each first shows; with a handler
  they are pads. A pad grid's squares are a target before the boards
  share the room (`uiview::TAP`, 24 px, or 44 in a narrow window, as its
  width holds them, a px less while the grids would take more than two
  thirds of the room); then every board takes the largest share of its
  largest that all of them fit in, never more than without the target.
  So a palette of 7 beside a swatch is no row of 8 px squares, a painting
  keeps a third of its share at least, and what fit still fits. In a
  row, a grid its even share leaves short of the target takes it, where
  what is left still holds every other grid's. Studio's prompt asks that
  whatever is to be seen (a game, a board, drawing, animation, a clock, a
  chart) be drawn on a canvas, never spelled out in labels and buttons
  (its first example is snake on pixels); that a game show the same
  widgets before it as after (Start, hidden while it plays) and say Game
  over on the canvas; that a paint app show the color it paints and its
  squares' edges faintly (gray) under the paint; and that a grid's
  handler read its `cell` as the square's index, never its color (a
  palette reads its list: `color = pal[cell]`).
  **Editor** writes plain text, a new note in `~/notes`;
  Files and the Terminal's `edit` open files in it (a `.app` in Studio).
  **Welcome** (a program, its mark revealed by the desktop's clock)
  is the first screen; **Settings** opens on Appearance (the theme, the
  grain, then the profile's face in a row of ten, each named by its dots
  for whoever reads the screen: `no dots`, `1 dot`...), then picks the AI
  model, and what is reported, with the device's reset below it. Renaming
  a profile is the welcome's (its menu) and signing out the desktop's
  menu's.
- **Activity**, the resource monitor. Performance: graphs of the last
  minute, a point a second (uiwire's `Chart`), of CPU (the desktop's and the
  programs' share of a core), memory, frames a second and the AI's tokens a
  second (requests, failures, tokens and cost from the receipt `api/ai.mjs`
  ends each stream with, `: receipt in= out= microusd=`; an answer with none
  is counted, never guessed), and /home against the browser's ~5 MB (a
  `Meter`). Processes: a table (`Columns` over Entries whose detail is
  cells) of what runs, the desktop and each program by its command line,
  never a title it set, sorted by the column picked; a row's page graphs its
  CPU and can End it. The graphs move only when a sample comes, the seconds
  between at their average: at rest nothing draws. Its window alone may send
  `Request::Watch` and `Request::End` (it runs `bin/system.wasm` whatever
  `/bin/activity` says; the Assistant's presses and keys there ask the
  person's yes themselves, as in Feedback). On a phone it watches only
  while it has the focus.
  The desktop answers with `Event::Stats`
  (`uiwire::stat`): the kernel's table (deterministic) and the page's meters
  (frames by cause, its own time and memory, each worker's busy ms and memory
  from SAB words 10 to 13, read with no message), posted only when something
  loud changed, at most once a second. A still desktop samples, wakes and
  posts nothing, its grain living or not. Programs never write /bin (EROFS).
- Two tiers:

  | | tier 0 (now) | tier 1 (R2) |
  |---|---|---|
  | language | applang | anything that compiles to wasm |
  | runs | main thread, interpreted | a wasm process in a worker |
  | safety | provably halts; faults roll back; bounded memory | fuel and a watchdog |
  | capabilities | none: its widgets are its world | handles from a syscall table |
  | written by | anyone, an LLM included (generate, verify, run) | developers |

### Input

- Keys arrive as key-downs by physical position (`KeyboardEvent.code`; by
  `key` when a key reports no code, as phone keyboards do), so bindings
  hold on every layout. A shortcut letter (Ctrl, Alt or Meta held) goes by
  meaning instead, so Ctrl+Z is Ctrl+Z on AZERTY and Dvorak; NumLock-off
  keypad keys go by what they name; AltGr types text, never Ctrl+Alt.
- Text never comes from key-downs: only from the hidden textarea, which
  `platform` focuses while the focused app wants text input. That one path
  covers typing, dead keys, IME composition, paste and phone keyboards, so
  `os` leaves the key-downs that type unprevented. On phones a tap that
  releases on the focused window brings the keyboard back.
- A program's window takes typing before its program has drawn: the keys
  and text typed there are held, 4 KiB at most (a key counts one byte)
  and nothing past that, then go as typed once the first frame is in:
  into the field it focuses (Enter in an Input is its Submit), else Enter,
  Escape and chords as the program's keys, text nowhere. Until then the
  window of a program that opens on a field wants text input, so the
  textarea and a phone's keyboard take the typing (and, as a field does,
  F5 and Ctrl+R); any other window wants none, so a tap that opens About
  raises no keyboard. Those windows are named in one list,
  `os::remote::TYPING`: Studio's (on a file too, but not a `.app` it
  runs), the Assistant's (its overlay as well), Editor's and Feedback's.
  A program that opens on a field adds its window's name there. So
  opening Studio or the Assistant and typing at once loses nothing. (The
  Terminal's console hears its keys from the start.)
- A finger's press into an app waits to be a tap (a finger that travels
  scrolls the window instead), but on a pad (`ui::Sense::Pad`: a canvas or
  grid an app plays) it presses at once and drags, as a mouse does: a
  paddle follows the finger, and the window never scrolls from there.
- Text is selected, copied out of the tab, cut and undone (2026-12-29; an
  outside review found that nothing could be: no terminal output, no code,
  no answer of the AI's left the tab, and no edit could be taken back). A
  selection is where it began beside the caret, the desktop's as the edited
  text is (`uiview::Texts`): a move with Shift takes its end along, a mouse
  drag does from its press, what is typed or pasted takes its place, and it
  is drawn in the theme's selection under the glyphs. Ctrl+A selects all
  (Cmd+A is the Assistant's); Ctrl or Cmd with C copies and with X cuts;
  with Z it undoes, and with Shift+Z, or Ctrl+Y, does again. The window
  takes these chords before its program could hear of them (`os::remote`),
  and an undo is an edit like any other, a version on, so the program's
  copy follows. A Code and an Area each keep their last 100 edits, a MiB
  of them at most (`text::History`), a run of typing or of erasing one
  step; a one-line Input, which has no caret to move, copies and cuts its
  whole value. A Terminal's screen is selected by its cells, on the
  desktop's side, with no word on the wire (`ui::screen`): Ctrl+Shift+C or
  Cmd+C copies them, and so does Ctrl+C while any are selected, which is
  then no interrupt. A copy with nothing to copy takes all the text the
  window shows, read from a recording draw of it, as the Assistant's
  scene is (`Host::shown`). What is copied leaves as `ui::Request::Copy`,
  `host::Effect::Copy` and `platform::Ctl::copy`, which calls
  `navigator.clipboard.writeText` inside the key's own event (browsers ask
  for that user activation) and says nothing when refused; the DOM gains
  nothing. A window's copy at the Assistant's own keys never reaches the
  clipboard: only the person writes it. Tried in two browsers driven
  headless on the local build: in Edge each copy was read back off the
  system clipboard (a drag over the Terminal, four letters by Shift and
  the arrows in the Editor, typing over them, undo, redo, cut), and
  WebKit took every write. Not yet: a selection by finger, by
  word or by Shift and a click, a copy from a menu, the Terminal's
  scrollback past its screen, and a caret in the one-line Input.
- Browsers keep Ctrl+W, Ctrl+T and Ctrl+N in a tab; an installed app's
  window, or fullscreen with Keyboard Lock, gets them.

### Storage

The VFS lives in memory. /home is kept across reloads (`os::home`): a
`kernel::snap` snapshot of it (FNV-checked) in `localStorage`, put back at
boot, written at once after a change under /home, then at most once a
second, and when the page hides or goes away (`pagehide`). So made apps
(`~/apps/*.app`) stay; what a running app holds does not. A write the
browser refuses (full, blocked) is reported, said in Settings → Privacy and
tried again as the page hides; a snapshot that does not read back whole is
set aside and the desktop starts with a fresh /home. Tabs share the one
snapshot: once a tab keeps its /home, another that read it earlier keeps
nothing over it (Settings says its changes are not kept), and a reload shows
the newer files. Putting /home back runs at sign-in, after the welcome's
first frame, at about 15 ms a MiB of /home in Chrome (noted as `home <KB>
<ms>`). `localStorage` holds about 5 MB for the whole site, as a string, and
the file system holds 16: a snapshot it will not take goes to the page's
store of bytes (IndexedDB, `platform::blob`: bytes as they are), and a line
in `localStorage` says so (2026-12-29). That store answers later, so one
write is in flight at a time, a start whose files are there waits for them
before the desktop is made, and signing out waits for them to land; a
snapshot short again comes back. Files that fit `localStorage` are kept as
before, to the byte. While files are not being kept, the desktop says so
under its bar. Preferences and the theme are kept in `localStorage`.

Settings → Privacy ends with the reset, which erases it all: once the
person types `reset`, every `compusophy.` key goes from `localStorage` and
`sessionStorage` (each profile's /home, preferences and PIN, the outbox, what
the mesh keeps: with it each profile's key there, so the certificate behind it,
the one thing kept in IndexedDB, is deleted and made anew at the next link) and
the page reloads to the welcome as a first visit. Only the person can: the host drops a reset from a
window the Assistant put input into (whose Terminal's programs may not ask
the AI either: `Cx::driven`), and the uiwire request is the OS's own
windows' alone.

**Profiles** (the `profiles` crate) are separate homes in one browser, one in
memory per page (programs see the root `/`, so two homes in one VFS would
read each other). Each keeps its files, theme, dock, home order, grain, AI
model, report consent and outbox under its own keys: profile 0's are the
keys from before profiles (`compusophy.<k>`), so nothing was moved, and
profile n's are `compusophy.<n>.<k>`. The device keeps the list
(`compusophy.profiles`: `CSPR 1 <next id>`, then `<id> <face> <pin or -> <name>`
a line; absent, the implied `guest`, written at the first change), the
profile that signed in last and whether a welcome said hello; the tab keeps
its session. Changes start from the list as stored, never from a copy, so
another tab's survive; ids are never reused, and a new profile skips any id
whose keys are still there. Removing a profile removes its keys, then its
line (never the last). A tab whose profile another tab removed keeps nothing
more (as when another tab kept its /home). A damaged list is set aside
(`.bad`) and reported, offering profile 0; a newer one is read-only. A
panic is reported unless the signed-in profile turned reports off (before
a sign-in, unless any listed profile did). The shell still runs as `guest`
in its home; names in it, and roots per profile, wait for R2.

### Mesh

compusophy, 2026-10-08: share compute, don't just delegate it. Tabs on several devices work on
the same job, a worker on every core of each; later, people join and lend theirs, and our own
model runs on top (the legion: fixed-size units of model and mesh nested in fixed ratios, growing
with the RAM lent, learning continuously). This is the foundation, as built.

- **Pairing** (`api/signal.mjs`): one tab shows a short code (Activity, Pool, "Show a code"),
  the other enters it. The two swap WebRTC descriptions through the function's own memory, kept
  three minutes and read once; a miss (another instance) is retried. Nothing else goes through
  the server.
- **The link** (`platform::link`): a WebRTC data channel, encrypted (DTLS), direct where the
  network allows (one public STUN server; no relay). Its certificate is made once per profile and
  kept in IndexedDB, so a tab's fingerprint survives reloads; the other side pins it (`known`
  in the Pool page). It is a profile's to go on with only while the profile's pins say its key
  (`mesh::KEY`): they go with a reset or with the profile, which cannot reach IndexedDB, and the
  next link then deletes the one kept and makes another, so the device is no longer who it was.
  WebRTC exists only on a page's main thread, so this is boot code.
- **The relay** (`crates/mesh`): the boot's whole share, kept small. It does what only the page
  can (links, posts, workers, storage, the clock) and passes everything to the pool program as
  `uiwire::relay` frames on its console. What a pool asked of the page ends with it (its workers,
  its links, its posts), and the page knows a link by a number of the relay's own, given once: a
  pool that starts again numbers its links from 1 as the last did, and hears nothing of that
  one's.
- **The pool** (`programs/pool`, `/bin/pool`), fetched when a tab first pairs or starts a job: the
  messages tabs send each other (`msg`), the shared chunk queue, work stealing and receipts
  (`pool`), pairing (`hub`). A job is a `/bin` program (every tab has the same `/bin`: a link
  never ships code) and its chunks, a line each. The tab that starts it holds the queue; every
  worker, here or on a linked tab, takes the next chunk when idle (a linked tab asks for its idle
  workers' worth and half again, to hide the link). Once the queue is empty, idle workers take
  back the chunk out longest elsewhere; a chunk whose worker or link is gone goes back to the
  front. An answer carries its fuel and the SHA-256 of its result; every eighth chunk another tab
  answered is replayed here and the hashes compared.
- **The colony** (`pool/src/colony.rs`): the same links and workers with no job, no queue and no
  device in charge ("The colony" below).
- **Workers**: one per core (`hardwareConcurrency`, at most 32), each a kernel process of the
  job's program with `work`, on a console of its own, owned by no window, with no files. The
  kernel runs up to 48 processes (8 before).
- **Liveness**: each tab says what it has (its Hello) with every ping, every 2 s, so one whose
  channel opened late still learns it; a link silent for 15 s is closed and its chunks requeued.
  When a job ends its tab tells each helper how many of its answers it used: the rest were taken
  back at the tail and answered elsewhere first.
- **The demo** (`programs/fractal`): a Mandelbrot picture of 144 tiles, each a chunk of about
  100 ms on a core, tinted by the device that rendered it; a tap zooms in. f64 math in wasm is
  exact IEEE, so every device answers a tile with the same bytes.
- **The dashboard**: Activity's Pool page. Pairing; the pool's devices (cores, RAM, storage the
  browser grants, GPU compute, linked since, share of the work), utilization and speed over the
  minute; each link's round trip and traffic both ways, and a measured throughput; the job's
  chunks, each device's, steals, requeues and checks. Each tab sends its stats on the link once a
  second.

First run across machines (2026-10-08, the dev server tunnelled to the laptop): this PC
(Chrome, Windows, 16 threads) and a laptop (Firefox, Linux, 8 threads) on one Wi-Fi network
linked directly in about 10 s; round trip 3 to 5 ms, measured 7 to 10 MB/s each way. 144 tiles
took 2.9 s against 4.1 s on this PC alone (75 and 69 tiles); every answer replayed here matched.

The first real job (2026-10-08): the IQ suite verified on the pool. `/bin/iq work` is the IQ
verifier built for wasm32-wasip1 (its worker mode in `main.rs`, so the verifier's hash, which
build.rs takes of the library and what it stands on, is the native one). Activity's "Verify the
IQ suite" asks for a job whose one chunk is `@suites/iq.jsonl 3`: the pool fetches that
same-origin file (the dev server serves `evals/suites/`) and makes a chunk of every three tasks.
The report, assembled as the native runs are compared (timings aside, sorted by task), hashes
the same as theirs: one tab in 165 s (16 workers; native 16 threads, about 183 s), this PC and
the laptop in 135 s (native, 131 s).

A model shared (`pool/src/model.rs`): a tab may share the OpenAI-compatible server on its own
device (llama-server; `http://localhost:8080` unless the person names another), and a linked tab
may ask it. Sharing starts with a short question of its own (16 tokens): the answer names the
model and times it, then the server's own account of itself (`GET /props`: a post with no body is
a get) gives its context, and the tab's Hello says all three, the Pool page each device's model and speed.
Activity's "Ask the pool's model" goes to the fastest a linked device shares (this tab's own if
none other); that tab posts the question to its server as a streamed chat, and what the model
writes goes back on the link as it comes, then its end (its speed, or why it failed), into the
Pool snapshots (four a second while it writes). One answer at a time a device; at most 256
tokens; a linked tab sends a question, never a URL, and only a loopback URL is ever shared. The
post is `text/plain`, a CORS simple request: no preflight, and llama-server echoes the page's
origin, which COOP/COEP allow (a CORS response needs no CORP). The boot only carries it: posts
now name their URL, and a post's body goes to the pool as it comes (PART frames), which the
pool's pairing posts gather and a model's streams; the boot lost 77 bytes doing it. The URL
shared is kept with the profile's pins, so sharing starts again with the pool (a question asked
while it is checked waits for it). An answer begun is finished even if its device stops
sharing: only new questions are refused, and a server named anew is checked once it ends. An
asker that hears nothing from the device answering for 8 s (a linked tab says something each
second) gives up, keeping what came.

First run across machines (2026-10-08): the laptop (Firefox, Linux) shared qwen2.5-3b-instruct
q4_k_m on its CPU (llama-server, 4 threads, checked at 8.3 tokens a second); this PC's Chrome
tab asked it, and the answer streamed onto the page in about 10 s (29 prompt tokens in 1.0 s, 69
written at 9.1 a second). A second question met the laptop's Stop sharing and tab close: the
words stopped while its server went on writing, and the asker waited out the link's 15 s of
silence. Hence the rules above.

Linked for good (2026-10-08, compusophy: "I shouldn't have to link them every single time ... the
link should be different than connect/disconnect"). A link is trust and is kept; a connection is
live and comes back by itself:
- **Linking**, once, by code. The two tabs swap nonces over their first encrypted channel and keep
  a bond: the other device's pinned DTLS fingerprint, a secret both build from the two nonces,
  which side offers when they meet again, and what the device last said of itself.
- **Starting.** A profile with bonds starts the pool at sign-in.
- **Meeting again.** Each bond meets its device at a mailbox on `/api/signal`, named from the
  secret, that no one else can name: one side keeps an offer there (`meet`), the other answers it.
  Both check that the description carries the pinned key, so the server can at worst keep them
  apart. Tries back off from 2 s to 15 s while the other is away; a reload reconnects in seconds.
- **Activity.** It lists linked devices: online, connecting, or offline with when they were last
  seen, plus their last figures, greyed in the table. Each has Reconnect and Unlink; Unlink makes
  both sides forget.
- **Older links** (pins from before bonds) are known but not kept: they link once more by code.

A device measured, not reported (2026-10-08, compusophy: "there is no point if you can't show the
real numbers"). The browser's figures are guesses: Firefox gives no memory, Chrome rounds it and
caps it (this PC's 128 GB showed as 32). Activity's "Test this device" times real work on the
pool's own workers, `/bin/gauge work`: SHA-256, one block at a time, each block's hash feeding
the next (deterministic, so any peer can check the answer), warmed up one worker at a time, then
on one core, then on all at once, each worker timing itself. Every figure rides in the Hello, the
devices table shows them (a dash until tested), the Pool's totals sum them, and they are kept for
the profile. A process may now hold a gibibyte (it was 256 MiB: the kernel's `MEM_PAGES`).

Memory is the dangerous half. Its first version ramped 64 MiB at a time toward 16 GiB, until a
worker was refused or a step took four times the usual. On a Linux laptop in Firefox (16 GB, 2 GB
of swap) nothing was refused and no step was ever timed slow: the device ran out of memory and
swap and stalled, and a watchdog killed the tab. A browser does not refuse memory; the device
swaps, and swapping shows as time, not refusal, often in a stall too deep for the page to time
anything. So the test now never goes near the device's limit:
- it takes at most a quarter of what the browser reports, at most 2 GB (2 GB where the browser
  says nothing, 512 MB on such a phone or tablet);
- it writes bytes no compressor can shrink;
- each step has a limit: 1 s for the first four, then twice their median but at least 150 ms. The
  worker stops writing past the limit, and the pool's own timer ends every worker a second later
  whatever they do;
- the whole memory half gets 8 s.
The CPU's figures are told and kept before memory starts, so a lost tab keeps them. The figure is
"usable": what the test held and why it stopped, never "or more". This PC in Chrome: one core
202 MB/s, all cores 1.6 GB/s, 2.0 GB usable (the cap), steps of 25 to 32 ms.

What it taught (it holds for every compute program): a browser runs a wasm call from start to
end in the code it entered with and never moves a running call to its optimized tier. Built for
size and linked whole (`opt-level = "z"`, LTO, then wasm-opt), the hashing loop was one long call:
alone it ran 55 MB/s, and sixteen at once ran 16 MB/s in all, their optimized code never arriving
while every core was busy. Built for speed with the hashing a function of its own
(`#[inline(never)]`, and no wasm-opt for `gauge`, which inlines a function called once), the
optimized code takes over at the next call: 202 MB/s, and 1.7 GB/s on all cores. Other long loops
(fractal, the verifier) may be leaving the same speed on the table: measure them before tuning.

Not yet: a queue for a busy model, a conversation
(each question stands alone), and the public origin: there a page reaching `localhost` meets
Chrome's local-network permission prompt, so sharing stays a person's act, never automatic.

Boot cost: about 7.5 KB gzipped (the link and relay; measured with `budget.sh`). Next: a small
model drafting and a big one checking, across devices.

### Evals

So that a change to a model, a prompt, the harness or the language shows as a measured gain or
loss, the evals (`evals/README.md`) run fixed, versioned suites with deterministic checkers.
Suite 1, Studio makes (`makes`): 24 apps described precisely enough to check, from a counter to
tetris, each made as Studio makes it (the `coder` loop with Studio's knobs) and graded: it
compiles, runs clean through the smoke test on 3 seeds, its icon line draws, and its checker
drives it headlessly (buttons by their labels, taps on board squares and canvas units, keys,
ticks of its own timer) and reads what it shows, never its names. Each task has a reference
program that passes, and each reference broken in one place fails. A run appends a record per
task to `evals/results/<suite>.jsonl` (date and commit passed in, the suite's, the prompt's and
the harness's hashes, pass or fail and why, requests, tokens, the receipts' cost, the make's
time) and keeps every AI exchange in `evals/replays/`: what the response did to the make, not
its bytes, so a run replays offline, free and bit for bit. A test replays every recorded run:
its records must be what the code gives now, so a change to a checker or the language that
moves a grade is graded again offline and shows in the records. `tools/eval` is the live wire
(`curl` to the free AI, under its limits) and compares runs: pass rates with Wilson intervals
as wide as the tasks warrant (trials of one task are not independent), their difference with
Newcombe's, cost per pass and the tasks that flipped.

### The applang model

The spine since 2026-10-05: our own model, fine-tuned on applang, its app-making intelligence
measured and climbing night after night. "Harnesses melt; verifiers compound" (metabolite): the
verifier is what compounds, and applang's is the fastest one compusophy has built, a grade in
milliseconds against a minute of `cargo test` in tempo-x402, so it can be the reward of
reinforcement learning, not only a filter.

- **`iq`, Suite 2**: tiered tasks (1 a counter to 6 an ambitious game) whose checks are data, a
  small language over the makes probe (`iq::CARD`). `grade` is compile, smoke, check on seeds
  1 to 3. `verify` keeps a task only when its reference passes, a null app fails, and its check
  kills most of the reference's mutants (a survivor counts only when a fixed exploration tells
  it apart). Families are held out by hash (`iq::held`), never trained on. The hash is of a
  family's root (its name before the first `-`), so twins named under one root, such as `pong`
  and `pong-ai`, are held out together. Twins under different roots split unless
  `iq::JOINED` joins the roots (`level` with `platformer`); teachers name a variant under its
  idea's root so the rule can catch it.
- **`teach`**: Claude Opus 5.5 as the teacher, as Claude Code subagents: `teach writer` gives
  them the exact brief, they write tasks into a stage folder, and `teach import` keeps a task
  only when `iq` verifies it; they solve the train tasks in the bytes Studio sends
  (`teach prompts`, `teach replies`, `coder::prompt`), so what it teaches is what the model will
  be asked. Every example carries its teacher, prompt hash and verifier hash (stamped when it is
  graded, not when it was made: Evolution, below). Its Messages and Batches API path (a ledger
  pricing every call, a budget stopping a run) is kept, unused.
- **`train/`** (Python, a build-time tool): fine-tunes a Qwen coder on the RTX 3090 at night,
  from the base model every round, on the exact messages (the model's own chat template, loss
  on the reply only), with a manifest per run and checkpoints that survive a freeze; a night
  scores through llama.cpp's server (`ask.py`, 16 requests at once, each closed where Studio
  stops reading), else `generate.py`, for `iq score`. The fixes over tempo-x402's attempt (3 to
  33 of 201 Rust problems): a held-out set, train prompt = inference prompt, recorded
  provenance, resumable runs.
- Numbers. Night 1 (2026-10-05/06), held-out pass@1 on that night's split (families by name;
  the root rule has since moved `lamp-switch` to the trained side and `pong-ai` to the held-out
  one): GLM 5.3 10 of 25 samples, the untuned Qwen2.5-Coder-0.5B 0 of 50, the 0.5B fine-tuned 4
  of 100, the 3B LoRA (one epoch) 9 of 48 on 12 tasks (cut short). On the tasks both splits hold
  out: GLM 9 of 23, the 0.5B fine-tune 0 of 92 (its 4 passes were all `lamp-switch-toggle`), the
  3B 5 of 40. The fine-tunes learn the format whole; most of their failures are compile errors.
  Day 2: the suite is 284 tasks (217 trained on, 67 held out in 34 families); GLM 5.3 passes 23
  of the 67, 34% (Wilson 95%: 24 to 46, at one sample a task and clustered by nothing).
- **applang grows toward what models write** (2026-10-07). GLM 5.3's held-out answers showed
  what it writes whatever the card says: `c ? a : b`, functions called before they are defined,
  `while`, `break` and `continue`, `row` and `col` as names, a list literal or a call indexed,
  `s[i]`, lists as parameters, `*=`. applang now takes all of them, and keeps what made it safe:
  every run is fuel-bounded (a `while` that never ends faults, coded, and its event rolls back)
  and there is still no recursion (functions are checked in call order, a cycle refused at its
  call). One trap became an error: `clear(board)` meant as a reset, on a list nothing grows
  again (16 of 123 game answers), is refused with the fix written out (`board = [0; 9];`). Every
  reference still passes, and so does `train/applang.gbnf` (the 3B's decoding) against
  llama.cpp's engine. GLM's same answers, regraded with no new call: everyday apps (tiers 1-2)
  77 to 80 of 101, ambitious games (tiers 3-6) 20 to 23 of 123; none lost.

## The fractal: apps hold apps, the OS is a cartridge

compusophy, 2026-10-09: "everything in the world is one pattern, one rule, the fractal", and
never an iframe. The rule: a cartridge reads its size and its local input and draws in its own
coordinates; a holder is a cartridge that holds cartridges. The held one cannot tell, so it
composes at any depth and any size (localharness's cartridges, a clock face composed into a
grandfather clock, were the model).

**Apps hold apps** (`uiwire::Node::Embed`, kind 31; `os::remote::nest`). A frame names a `/bin`
program and its args in a rect (a board, scaled to fit as a Canvas is); the desktop runs it in a
process of its own and draws its frames there. Every level is the same `Remote`, so a held app
holds its own. Its window is the rect (its Resize says so), its pointer is the rect's, its keys
come while it has the focus (a press in it gives it), its ids are shifted apart from the holder's
by a slot `<< 24` (so a Pages' `id + i` stays one) and back. It cannot close or resize the window;
its end leaves a note. At most 8 a level, 5 deep, each a kernel process (48 in all). The clocks
show it: `clock.wasm` runs as a Clock face, a Grandfather clock holding a face above its pendulum,
and a Clock shop holding a wall clock and two grandfathers: three levels, six processes, one
window, each at the local time (`tz=`).

**The OS is a cartridge** (`os::cartridge`, `platform::mount`). A page that is not the OS's own
imports `os.js` (whose start does nothing without `<canvas id="os">`) and mounts the whole
desktop into an `OffscreenCanvas`, no element of its page:

```js
import init, { Cartridge } from './os/os.js';
await init();
const os = new Cartridge(1280, 720, 1, './os/', 'monitor.'); // CSS px, ratio, files, storage keys
// each frame of the host's: when os.frames() moved, copy os.surface() (a WebGPU
// copyExternalImageToTexture, a 2D drawImage) or read os.pixels(u8) (RGBA, top row first,
// os.width() x os.height() x 4)
os.pointer(kind, x, y, button); // 0 down 1 move 2 up 3 leave, in the surface's CSS px
os.wheel(x, y, dy);
os.key(down, code, key, mods, repeat); // KeyboardEvent's code and key; mods Shift 1 Ctrl 2 Alt 4 Meta 8 AltGr 16
if (os.typing()) os.text(ch); // a printable key's text while a field has the keys
os.resize(w, h, dpr); os.visible(onScreen); os.cursor(); // the CSS cursor it wants
```

The OS schedules its own frames and timers in the host's page and signs in as it always does
(its welcome on the host's monitor). Its storage (localStorage, sessionStorage, the mesh's
IndexedDB) is under `ns`, its files under `base`. Its programs run in workers that share memory,
which a browser allows only to a cross-origin isolated page (`Cross-Origin-Opener-Policy:
same-origin`, `Cross-Origin-Embedder-Policy: require-corp`) and only from its own origin, so the
host serves the OS's files beside itself: `dist/files.txt` lists them (`os.js`, `os_bg.wasm`,
`cpu/`, `bin/`, `fonts/`, `licenses/`). A mounted OS sends its `/api/*` calls (the free AI,
feedback, signaling) to its own site, `https://compusophy.com`, whose functions answer the pages
it is mounted in (`FRIENDS` in each `api/*.mjs`, with CORS and a preflight) and refuse any other.
One mount a page.

Seen on 2026-10-10: a plain host page mounted the OS, signed in by its injected clicks, opened the
Clock shop, and showed the shop's wall clock and both grandfathers running: a page, the OS, the
shop, the grandfathers, their faces.

**The OS inside itself** (`os::monitor`, Games, Monitor). The Monitor app holds a whole desktop,
a `Shell` of its own laid out at the window's size, its home screen, windows and programs: its
draw list replayed into the window (vector; the desktop's text system lent it while it draws, so
its glyphs share the one atlas and are as crisp), its input the window's (a press, a drag, the
release, keys, text, the wheel). Its kernel runs its programs in the page beside the page's own,
in a pid range of its own (the page's below 2^31, each held desktop's a block of 2^22 above, a
spawn past its range failing): what it asks of the page leaves through the window
(`Request::Kernel`, relayed in turn with the page kernel's, never lost), and a process's
messages come back to the window that runs it (`App::runs`, asked down through every desktop it
holds, so a Monitor in a Monitor routes as one). Closed, it closes every window it holds, so
the desktops and programs inside end too. A held desktop is a guest's: nothing kept, no AI, no
fetches, no telemetry. Its windows are given an AI hub of its own, which no page pumps: what
they ask of it (the meters, the mesh, the AI) ends there, never at the page's, and a program
that asks for the AI is told at once that there is none. Monitors hold Monitors 3 deep.

Seen on 2026-10-10: the page's desktop held a Monitor holding a Monitor whose desktop ran the
Clock shop (six composed levels, the clocks keeping time), its Terminal ran `ls /bin | wc -l`
(28) three desktops deep, and closing the outer Monitor ended all six workers.

**Cartridges in the OS** (`platform::cart`, `os::game`, Games). The loop closes: a cartridge
from another site runs in a window as an app, never in an iframe. One protocol both ways, the
one the OS serves as a cartridge: an ES module whose `default` loads its wasm and whose
`Cartridge(w, h, dpr, base, ns, opts)` draws into an `OffscreenCanvas` of its own and takes
`pointer`, `wheel`, `key`, `text`/`typing`, `capture`/`locked`/`motion` (the pointer lock),
`resize`, `visible`, `frames`/`surface`, `closed`, `error`, `end`. The OS imports the module
under a URL of its own (one cartridge a module instance: the same game twice, or a game inside
itself, gets two; a page is claimed by its first OS instance, so a second only mounts), awaits
`default`, constructs it, and each frame copies its surface into a texture when its frame count
moved: a new draw-list kind, `Image`, drawn in the window's place (the renderer draws in runs, one
per image). The window takes its input whole (`App::raw`): every key down and up as it came but
the desktop's Alt and Meta bindings, the pointer's every move and button over its content, the
wheel, typed text while a field of it has the keys, and the pointer locked while it asks (the
lock asked inside the press or key, as browsers require; a locked pointer's moves come as
motion). A cartridge that shows the OS on a screen of its own (Battlestation) is handed a module
of this OS's own files (`opts.os`, `opts.osModule`), so every level runs the same files from one
origin. Games: Wyrm, Wandfall, Battlestation from secretspace.compusophy.com (served open to
other sites); and Computer, compusophyOS itself as a cartridge.

Seen on 2026-10-11: Computer in a window, a separate instance signed in by clicks inside it, its
Terminal ran `ls /bin | wc -l` (28) from typed keys, and a Computer inside it ran too.

**Next**: secretspace's games export the protocol's `Cartridge`; Battlestation inside the OS
shows the OS on its monitor, and inside that the desk again.

## The team: many models, one mind

compusophy, 2026-10-08, after a flat night (the 3B alone 6% to 8% held out, inside the noise;
GLM 45%): the open model's job is not to climb alone but to **support the cloud model**, and two
models hand in hand are only the base case. The mesh's heart is N models self-organizing: a
division of labor, the right-sized model for each subtask ("no jackhammer for a small nail"),
across this PC, a laptop, a phone and then a public pool anyone joins, whose crowd compute also
trains them. For serious technical people; useful first, so real users, then paying ones.

**What it is: a coding agent that runs on the pool.** A task goes to a team. The lead (a cloud
model) writes and rewrites; helpers (small models on the devices) do the small nails: repair a
compile error or a fault from its coded account, write and run checks, choose among candidates,
compress context. applang's verifier judges everything, in milliseconds and for free, so no
model's word is taken: a helper's fix counts when the program then runs clean.

**Models are workers.** The pool already has workers, work stealing, receipts and replay checks;
a model joins as one more kind of worker, its record kept per subtask kind (tried, succeeded,
ms, dollars). A router sends each subtask to the worker whose record promises the most success
per unit of cost, and escalates on failure: the 3B before GLM Flash before GLM before Opus.

**Score: the combined system, never a model alone.** Tasks solved per dollar and per second, and
cloud calls per solved task, against the cloud model alone; on `iq`'s held-out tasks (everyday
apps and ambitious games apart) and on Suite 1, the makes people ask for.

**Built from what exists, `coder` untouched** (its files are in the verifier's hash): a new
sans-IO crate drives the team with `coder`'s public pieces (`prompt::system`, `prompt::fix`,
`ai::fault`, `edits`), as `teach` builds its fix turns; `evals` and `tools/eval` drive it
natively; Studio and the pool, in the tab.

Milestones, each a measurement compusophy sees before the next costs anything:

1. **Two models, repair, at no cloud cost.** The night's recorded GLM answers to the held-out
   tasks (one each, 101 of 222 pass) are replayed as the lead's first draft; a local helper
   repairs the ones that fail, a few turns each, from `coder`'s fix prompt and the fault's
   account. Measured: the pass rate gained with no new cloud call, by tier, by failure stage, per
   helper (the night's 3B fine-tune, the base 3B, the 0.5B). Cost: no tokens; an hour of the GPU
   when no night runs (never on the night's port), else the CPU, slower.
2. **Escalation.** What the helper can't fix goes back to the lead (one fix turn with the
   helper's best), against the lead's own make loop: cloud calls and dollars per solved task.
   Cost: about 120 failing tasks at a cent or two a call, $2 to $5, past the free AI's daily share
   for one client (about $0.67): spread over days, or on the AI Gateway budget; compusophy's call.
3. **The router learns, more helpers, N models.** Records per worker and subtask; helpers that
   write checks (the 3B already learns checks from asks) and choose among candidates; GLM Flash
   and Opus as more leads; the 0.5B where it suffices.
4. **In the tab.** Studio's make loop as a team: the lead through `/api/ai`, the helpers on the
   pool (a device sharing its model), so a person's own hardware does the small nails. The pool's
   `Ask` grows into a full chat request any program may send to a pool model (today: 256
   tokens, one message, Activity only).
5. **The crowd.** A public pool; every team make's trace (draft, account, fix, outcome) is a
   labeled example for the helpers, with consent; fine-tuning spread over the crowd's GPUs
   (adapters per node, merged), each model through the gate (Evolution, below).

Milestone 1, measured (2026-10-08): the night's GLM answers to 222 held-out tasks (101 pass, 45%),
each that does not run clean repaired by a local helper in at most three turns (`team` in
`tools/eval`, the 3090 serving it; no cloud call added). With the night's 3B fine-tune: 102 of
222, 16 of the 76 drafts repaired to run clean. With the untuned base 3B: 104 of 222 (47%), 19
made clean. The fine-tune is the worse fixer (trained on whole apps only, it lost the edit
format), and most repaired programs then run but fail the hidden check. So a helper's repair is
needed but not enough: next, helpers trained on fix traces (every repair turn is kept,
`--traces`), helpers that write checks, and escalation to the lead (milestone 2).

The first team night (n20261008, run on 2026-10-09 while compusophy slept, no cloud call, by
`train/team.sh`, resumable and pausable on the night's port). On all 347 held-out tasks:
- GLM's recorded answers alone: 152 (43.8%).
- Paired with a helper, as the harness was: the untuned 3B 155, the night's whole-app fine-tune
  153, the untuned 0.5B 147.
- **The harness, not the model, was the first lever.**
  - 196 of the 3B's 320 turns were ```diff replies the reader could not read; team now reads a
    diff's hunks as edit blocks (`diff.rs`).
  - Of its 37 one-line blocks that missed, 32 quoted part of one line (an icon line without its
    `// icon:`); team now applies those within the line.
  - With both readers, the same untuned 3B made 46 drafts run clean instead of 20: 158 (45.5%),
    +6 over GLM alone, no training.
- **The 0.5B made the pair worse.** It replaced five of GLM's *passing* drafts, faulted only by
  their icons, with an example app from the prompt. A whole program a helper writes must now keep
  half the draft's lines.
- **The ceiling is semantic.** Programs made clean mostly fail the task's hidden check (check
  failures rose from 74 to 96). The 3B's own checks can't guide repair yet: of 164 written for
  GLM's running programs, 141 did not read (cut off) and 18 of the other 23 failed programs that
  pass.
- **Fix data.** Repair traces of the untuned 3B on its own drafts gave 11 clean fixes from 1,589
  turns: its drafts are too broken (1.6% pass). `eval mutants` gave 800 instead, at no cost and
  correct by construction: each train task's reference broken one of the ways GLM's drafts break
  (an icon off the grid, a misspelled name, a dropped semicolon, brace or parenthesis, the clear
  trap), with the block that restores it.
- **Trained on those, a helper learns the format, not the fix.** The first fix-trained 3B
  answered in clean edit blocks (291 of 311 turns), yet made 24 drafts run clean against the
  untuned 3B's 46: 157. One-line restorations teach the shape of a repair.
- **GLM's misses are misconceptions.** After repair, what still fails is an index outside a list
  at run time (17), a name that does not exist (14: functions it calls but never wrote, locals
  never declared) and syntax applang lacks (10: `as` casts, `..` ranges, statements outside any
  handler). The clear trap is solved (17 to 0). So the mutants gained GLM's own kinds: a function
  removed with its calls left (the fix writes it back from how it is used and what was asked), a
  local's declaration removed, a list made short. A helper trained on 700 of those was stopped
  unscored at wake-up: its longer records (up to 9.3k tokens) filled the card at two sequences a
  micro-batch and it paged; it wants one.
- **Next:** that helper, rerun at one sequence a micro-batch; a check writer that writes short,
  closed checks (milestone 3); escalation to the lead for what the helper can't fix (milestone 2).

## The colony: a true swarm

compusophy, 2026-12-20: computehub is one decentralized supercomputer made of whatever devices
join, each carrying the model it can hold, not the same model everywhere. Its raw output is the
sum of their compute; what counts is the colony's intelligence, Ψ: whether the many gain over one
agent working serially. And it must be a TRUE swarm. The word is misused for an orchestrator
handing work to role-named sub-agents, which is a hierarchy. The team above has a router and a
lead; the colony replaces both. compusophy, 2026-12-21: a swarm is something you release. Once
let go it runs by its local rules, members come and go, and it keeps going without its maker;
parallel workflows and fan-outs of sub-agents are not swarms, however many run at once.

**What makes it a swarm** (each one checkable):
1. No member assigns work to another and none holds the whole state. Coordination happens only
   through a shared medium (stigmergy) and local rules.
2. The division of labor emerges. A member takes an open task with probability s²/(s²+θ²): s,
   the task's stimulus, grows while it waits and with each failed attempt; θ, the member's own
   threshold for that kind of task, falls when it succeeds and rises when it fails (the
   response-threshold model of social insects). Small models settle on quick tasks and repairs,
   large ones are drawn only to what resisted. No router decides. θ moves only on a checker's
   verdict, never on a member's own confidence; a floor keeps every member probing, and a crowded
   task raises it. Robots used the same rule by success and failure (Labella, Dorigo and
   Deneubourg, 2006; the very formula, Dai, 2009); LLMs, never: it is tested against a market.
3. Only verified work counts. The task's checker (applang's verifier, `iq`'s checkers as data)
   runs where a result lands, and anyone may rerun it, as the pool's replay checks already do.
4. Partial work is public. A failed draft with its coded fault is itself a task another member
   may take: the two-model pairing (draft, then repair) falls out instead of being wired.
5. Marks evaporate, so the colony forgets stale paths.
6. No member is special. Remove any device mid-run and the rest finish; add one and it starts at
   default thresholds. Claude is one member, the costliest, and compusophy's interface: it puts
   goals in the medium and reads Ψ; it dispatches nothing.
7. It is released. The maker holds no write path: the rules are frozen and content-addressed,
   every member replicates the log, and a mark carries its cost, its author, its parent and a
   verdict with evidence, never an opinion. A member attempts a task once on its own before it
   reads others' marks. The proof is a run its maker walks away from: how long verified solves
   keep landing.

**What the research says** (2026-12-21, `docs/swarm-research.md`, every claim sourced and checked):
- No group of LLMs has been shown to beat its best member at matched cost once that member may
  sample again and restart its context; where that baseline was run, it beat every team.
- No LLM system passes the release test. The one released population studied (MoltBook, about
  90,700 agents) formed no division of labor; Hyperspace's gossiping research network drained by
  99.9% in six months, its maker holding the write path.
- The matched wins are narrow: cheap attempts gated by a checker, a cheap model settling the easy
  items before escalating, facts split across members, wall clock. Weak members pay as checkers
  and repairers, not as drafters beside the strong one.
- Released systems outside LLMs that lasted (Bitcoin, BitTorrent, ant colonies) paid only for
  work anyone could check cheaply; those that paid for attention, agreement or stake decayed.
- What the colony could be first to show: a released LLM colony that keeps solving, an honest Ψ,
  response thresholds on LLMs, and a dollar Ψ that charges the local hardware's power.

**The objection** (compusophy, 2026-12-21): a log we build ourselves is not emergence, even if we
cannot edit its course. A proposed answer, not yet decided, is in `docs/emergence.md`:
- Find the medium rather than build it. compusophy's borg (2025) built only the replicator and
  rode a world already alive. It is the idea's history, not a medium: nothing more with Farcaster
  or Firebase (compusophy, 2026-12-21). Git is a candidate.
- Give five laws (hashes, cost, checks, consent, copying) and let every other rule be a creature
  members fork and copy. The colony is emergent when its rules stop being ours.
- Read k, the borg's members recruited per member, beside Ψ.
- Measure with Rosas's Δ whether the whole steers its parts.

**The transition** (compusophy, 2026-12-21, `docs/transition.md`): the colony read as a major
evolutionary transition, each of its signatures measurable: a new inheritance system, a germ line
and a soma, policing, and decoupled fitness. The decisive measure is a slope, not one episode. Over
a long stream of tasks, does the colony's cost per verified solve fall faster than its best
member's, alone with its own memory, on the same budget? The human edge over the Neanderthals
showed over generations, never in any one hunt.

**The medium:** an append-only, content-addressed log of marks (task, claim, attempt, result,
verdict), replicated to every member over the pool's links and merged by union; no server holds
it. A claim is a mark, not a lock: two members may race, and the first result that passes stands.

**The members as of 2026-12-20:**
- This PC (RTX 3090, 128 GB): Qwen4-35B-A3B (2026-12-03, Apache 2.0; 57B parameters in all
  despite the name, 3B active per token), the strongest open model it runs. ggml-org's Q4_K_M
  (33 GB) under llama.cpp b13559 mostly fits the 3090's 24 GB: 111 t/s writing, about 2,900
  reading; the MTP draft head adds 4%. Served on demand at 127.0.0.1:8091, never on the night's
  port or while compusophy games.
- The laptop co (4-core Haswell, AVX2, 16 GB) is two members, not one: its CPU, and since
  2026-12-20 its Radeon HD 8970M. One memory channel's data line 14 is dead, so a patched amdgpu
  keeps the GPU out of its own VRAM and raises the core to 500 MHz through the VBIOS's tables; it
  loads at boot. Qwen4 has no small model, so Qwen3.5 (Apache 2.0): the 9B on the CPU (:8080,
  what its node shares with the pool) and the 4B on the GPU (:8090), whose answers match the
  CPU's. Alone, the 9B writes 3.1 t/s and reads 13; the 4B on the GPU writes 2.9 and reads 25.
  Together, sharing one memory bus: 4.1 writing, 37 reading. The GPU suits read-heavy work
  (checks, selection), the CPU writing; which size solves more per hour is step 2's question.
- The cloud: GLM through `/api/ai` (its daily budget) and Claude through Claude Code.
- Any tab: wasm compute for checks and replays.

**Ψ, measured rather than felt.** Ψ = the colony's verified solves per unit of cost ÷ those of
its best member working alone and serially on the same budget (wall clock and dollars), on
`iq`'s held-out tasks (everyday apps and ambitious games apart). Ψ > 1 is emergence; Ψ < 1 means
coordination costs more than it brings. It is gated by the family sign-flip test, so noise never
reads as emergence, and reported as a curve: Ψ with 1, 2, 3 ... members (a real gain grows
faster than the members do), and Ψ after a member is removed mid-run. The baseline is the
member chosen best in advance, given the colony's whole budget, free to sample, restart with a
fresh context and use the same checker; wall clock and dollars stay two axes, local dollars from
metered wall power, every read, write and check charged; solves compared item by item. Controls:
the best member alone on the medium, the colony with the medium off. Expected: Ψ < 1 on tokens;
Ψ > 1 plausible on wall clock and on dollars, where idle owned hardware does the checks, and on
tasks the best member solves under about half the time. tempo-x402's Ψ (the
geometric mean of intelligence, sync, diversity and learning velocity, as the colony reports
them) stays a diagnostic; the headline is the external number.

**Order:** 1. the models on the devices, served; 2. the best member's serial baseline (Qwen4
alone on the 347 held-out tasks, about 1.5 hours on the 3090; the laptop's members alone in the
background, holding nothing up); 3. the medium and the rules as one program in every tab (`/bin/colony`, on
the pool), so a device joins by opening the page; 4. Ψ with two members, then three; 5. the
crowd.

**First runs (2026-12-21, `docs/colony-results.md`):**

- The medium was git: a bare repository on the laptop, content-addressed marks merged by union,
  the maker with no write path after the release. The members are `tools/colony`.
- On 60 held-out tasks in 20 minutes: Qwen4 alone 15 and 21 solved, two copies 15 to 25. Rechecked
  the same day, in replay two copies tie with one at the same budget (Ψ = 1.00), and a tie was the
  most the run could show: copies of one model, one-shot tasks, 97% of failures leaving nothing to build on.
- The threshold rule is unproven; the runs' spread is larger than its effect.
- Free coordination by notes was ahead at 5 minutes, then stopped because we showed it failures as
  `check` and never said that meant failed.
- The laptop solved nothing: a whole app is too big a job for it, a short one takes it 22 to 40 s.
- A toy with no model, on the laptop: sharing finds, a weak device adds about two thirds of its speed
  if the merge can never make a member's own line worse (without that rule it cost the strong one
  25%), and two different kinds of search sharing finds beat the best kind alone on the same work,
  on all 280 maps. More machines add speed; different minds sharing finds add the rest.

**The first colony that works** (2026-12-21, "Build it"; `programs/circles`,
`programs/pool/src/colony.rs`). Its problem: 10 to 200 circles of any size packed into a square,
the sum of their radii as large as can be. It suits a colony. Every gain counts and is small to
send (18 bytes a circle). Anyone can check one exactly, in whole numbers of 2^-48 of the side. A
try takes a core milliseconds, so the weakest device makes many. And the best anyone has found is
public (Packomania), so there is something outside the colony to measure it by.

- **One rule, at every scale.** A node (one searching member, or a device of many) keeps the best
  it knows of each size, takes in a find only if it checks out and beats that, and tells whatever
  was new to it to each neighbor that has not heard it. A device and its members follow it, and so
  do two devices. A better find reaches everyone over links of any shape, a false one dies where
  it is first heard, and a device that joins or comes back learns the best and brings its own.
- **A member picks its own work.** It works a line until that stalls. If the line fell short of the
  best it knows, it builds on that best next; after that it starts a line of its own, of a size
  not done yet. So some explore while others build on what is known, by nobody's decision. Always
  building on the best was the slowest rule tried: the members herd.
- **A trail starts and stops it.** A window that shows the colony, or a device let loose, renews a
  trail that lasts 90 s. It spreads from link to link, 15 s shorter at each, so no ring of links
  can keep it alive. Members work while it lasts and no job wants the cores, and they go on when
  the device that started it leaves.
- **Credit is progress, not hours.** Each halving of the gap to the best known earns the same,
  twenty of them (a millionth left) all of a size, and beating the best known twice that. It is
  the cooperative's measure in small: verified improvement, whatever the device.
- **Its limits.** Each device keeps its own count, from what it has heard since it joined, and a
  linked device could sign a find with another's name. A finder's name goes wherever its find
  does. Signed finds and a ledger that devices agree on come with the cooperative.
- **What it showed** (`docs/colony-results.md`). A packing has to ripen before it can reach the best
  known, and each member pays for that itself. So a device adds, however weak, if the job lasts:
  beside one strong core, on a job of one second, the laptop counted for about half its speed, as
  much as a second strong core; beside eight that are done in 0.2 s, for a tenth. With every size
  open the weak helped most, each on one nobody else was on. On the same total work one fast
  member still beats eight that share (Ψ < 1): it adds up, and is not emergence yet.
- **Work with nothing to ripen suits the weakest.** Scoring a way to search, checking, making
  examples to train on: each piece is short, and counts whoever does it.
- **No model in it yet.** Asked for better ways to search from a menu of moves, the laptop's 4B did
  no better than chance, and its 9B worse than dice that deal out the moves of the best ways again.
- **The weakest device's best gift is a method.** Half an hour of mixing, blind change and scoring
  on the laptop found a way to search that leaves a fifth to three fifths of the gap ours does, at
  six sizes, four of which it was never bred on. That speeds up every device. With it the laptop,
  alone, found a better packing of 200 circles than the best known (`docs/packings/csqv200.pck`).
  So the next thing a colony should find is its own method, written as a program: there the models
  get their chance.

## The loom: a model no one owns

compusophy, 2026-12-22: the packing is done and was never the goal; the goal is a model, and a
universal one, as the loom's punched cards made one machine weave any pattern. `docs/loom.md`
holds the idea, every measurement and what failed. In short:

- **Knowledge apart from the machine.** A card is anything that gives each next byte a chance:
  a count of what follows each run of bytes, a small network, a large open model. The loom
  mixes cards' chances, weighing each by what it has predicted so far. Bytes are everything, so
  one job covers everything: predict the next byte, scored in bits.
- **Predictions are shared, never weights.** Pooling two devices' weights left the stronger one
  worse than alone, by two rules. Mixing predictions took 20% off the best card's bits with a
  card far worse alone, and 12% to 14% off a 9B LLM's with a count a phone can make, on applang
  and on this repo's Rust.
- **A weak device adds by what only it knows.** A small copy of what the strong device already
  has is refused and costs nothing; other text, or another kind of card, is kept. How they are
  joined decides the rest: a Bayes mixture never spends more than log2 N bits over its best
  member, but the loom's mix hands a twentieth of its weight round after every byte so a card
  can come back, and beside a far better member that costs bits on every byte (summed with a
  7B shown the node's text it read 6.0% worse than the model alone; multiplied, with weights
  learned, 2.9% better).
- **A card is a network or a way of looking.** A way of looking says what to look at before a
  byte (the word being written, the line's first word, the brackets open) and where to have
  seen it; each device fills it with its own text's counts. Found by dice in seconds, they
  took a quarter off the counts' bits where ten minutes of training took a tenth, and a crowd
  searching for them adds up, as training one network never did. The way to look travels; the
  knowledge stays.
- **A way of looking is a program anyone can write** (`programs/look`): a look is a few
  registers, each with the rule it changes by at every byte, and what of them is seen. No
  loop, no memory, no call out, whole numbers only: it always ends and sees the same on every
  device, so a stranger's runs as it comes. Dice over looks go where the eleven fixed parts
  of a method cannot (2.8% fewer bits after 2,000 tries, still falling where methods are
  flat); the sixteen a laptop found in an hour every node now starts from (on other text, a
  fresh node reads at once better than it did after 300 tries of its own); and a model may
  write them too: a 35B model's looks were kept as often as the dice's
  and no oftener, at a twelfth of the speed.
- **The weakest adds to the strongest, measured.** Byte by byte, with a 7B model made into a
  card (each next byte's chance, summed over every way its tokens could be cut): it reads a
  tab's test text at 0.6644 bits a byte shown nothing (22 of the 32 chunks) and 0.3790 shown
  64 KB of the seed, the node's mix at 1.3492 and 1.3876. Summed, as the loom joins cards,
  the node takes 13.0% off the first and costs the second 6.0%; multiplied it takes 17.4%
  (judged text, provisional) and 2.9%, and by the better reader below 6.2%, most of that in
  a few texts the node nearly holds. Smaller models of the 7B's family add under 1%: a weak
  device adds by what only it knows. A loom is itself a card: set among the node's cards the
  model does worse than beside their mix. (The 5.8% first measured, a 35B's token chances
  spread over their bytes, was no code.)
- **Readers that read in fewer bits.** A lab outside the repository (one harness, text kept
  for one last reading, a skeptic for each finding) found that a node's rows multiplied read
  in 4% fewer bits than summed, and eight ways past that, up to many contexts each kept as
  a row (29.5% on test text); the best joined read applang no run had read at 0.8642 bits a
  byte where the mix reads 1.4045, 38.5% fewer, at 22 times the plain product's time and
  109 MB more. But beside that reader the node's twelve cards are worth 1.1%: a node that
  kept cards by it would keep almost none. So the mix keeps and a weave reads: cards are
  kept, credited and told as now, and a node reads and writes by a reader given its rows
  and the bytes alone (`programs/weave`, the smallest reader first, shipped: 8.2% under
  the mix on a tab's window, 10.7% on its test text).
- **The rules** (`programs/loom`), each node's own: keep a card only if your mix then reads
  held-out text in fewer bits, and credit its maker with them; tell what you kept; work by
  training a card further and offering the child to yourself by the same rule. Cards name the
  card they grew from: a tree anyone inherits from. Nothing is agreed on, no one assigns work,
  and it goes on when the device that began it leaves.
- **The cooperative's unit is the bit.** Each node keeps, by its own measurement, the bits each
  maker's cards saved it: what a member is owed needs no ledger everyone agrees on.

In the OS it is the colony's second problem (`programs/pool/src/loom.rs`): a device runs one
node on a core, the pool carries its cards between linked tabs (a name offered, asked for, sent
in parts, checked, then judged by the receiver's own node), the colony's trail starts and stops
it, and a window on the home screen shows a node's mix, its cards, what each grew from and
whose cards saved it how many bits. Every node starts from the same seed text and adds the text
files of its own home folder.

A person may also join the public loom: their tab meets strangers' tabs with no code, on
links that carry only cards (and of those only ways of looking, which hold no text), are never bonded
or kept, and can neither run a job here nor start a node (`programs/pool/src/hub/public.rs`;
`docs/loom.md` has what a review found before it shipped).

What a stranger is told says nothing of what only a device holds: which cards a node keeps
says what its text is like, so a device runs two nodes (`programs/loom/src/member.rs`). The
node reads by everything, and what it keeps goes to its person's own devices. The open node
is given only what every device has (the text all start from, the public tape, the cards
strangers sent), tries ways of looking by dice of its own while the tab joins, and what it
keeps is all a stranger is offered or given, and its word on a given text is the device's.
Every open node judges by the same text, so its figure means the same everywhere: the model
no one owns, as one device has it. It costs a laptop 4% of the node's time and some 45 MB.
Neither side waits on the other (a line to the worker carries both, and strangers are asked
and told once a second, never when a node answers), so not even when a device asks a
stranger for a card follows from what it holds for itself: with a real node behind the
pool, a stranger is told the same, message for message and second for second, whatever the
device holds of its own. And no card is judged by what a gift taught a way of looking: the
gift rule bounds what a text tells the plain counts of the held-out text, and a text
written for a look could have told that look everything.

The loom can write: a node's weave gives every next byte a chance as it gives each byte read
one, and a text is drawn from them (`programs/loom/src/write.rs`). A node keeps cards by
their plain mix and reads and writes by a weave of them (`programs/weave`: their chances
multiplied, each raised to a weight it learns as it reads). Its window takes a
beginning and shows what the tab's own node writes on from it, held a byte at a time to
applang's lexer and parser where it begins as a program can, with the language's word on the
result: lines that read like code, a third of the time a whole program by its grammar, and
not yet one that means anything.

A profile keeps the ways of looking its node keeps: after a reload the new node judges them
again and goes on from where the old one was.

Counts add (a look's counts over two texts are its counts over each, added), so a device can
lend what it counted and keep its text: measured, it is true and not worth its bytes. Lending
everything brings four devices that each hold a quarter of a text within reach of one that
holds it all (1.14 bits a byte against 1.34 apart and 1.10 whole), but the counts that
matter are the rare ones, most of the table, larger than the text and as telling. What only
one device knows joins the rest when its text is given on purpose.

A person's linked devices share the text they hold where each says so (a switch in the
window, off until turned on, never to a stranger): each then reads by what all of them hold.

The public tape: a person gives a text to everyone, one at a time and on purpose (Give in
the window, then a second tap), and the devices of the public loom carry it as a gift that
says who gave it. No one decides what is on the tape. A node keeps a given text only if
every stretch of it reads about as well as the text every device holds out (at most 1.6
times the bits a byte: noise and text of another kind stop at the first device), and only if
what is kept would not tell what is held out, one gift or all together: what strangers
give can move a node's own figure by a tenth at most. It judges that by what every device
has, the text all start from and the tape, never by its own files: what a node keeps it
offers on, and that must say nothing of what only it holds. It learns from what it keeps,
never judges by it, and offers it on. On the laptop a node that took 213 given
programs by that rule read programs it had never seen in 8.7% fewer bits; holding 256 KB of
them at a time, as a device does (a profile keeps them in the page's storage, so the tape
outlasts its tabs), in 6.7% fewer (with the 128 KB a device kept at first, 3.8%).

A device let loose that joined the public loom joins again by itself when its page loads
anew: one left running is there for whoever joins, holding the tape and the open loom's
cards. A laptop of compusophy's is left so (2026-12-23): a stranger who came to the live
site linked with it and kept a card its open node made.

Next: a stranger from another network seen to link with it; a meeting place that
outlives an instance of its function (it is the function's memory, and the function
runs as more than one at times); the text every device has counted once for both nodes,
and with that
more room for the tape; applang's own parser as a card (what the grammar allows next, as
chances); a look with a small table of its own (what followed this sight last time).

## Evolution: prediction, lineage, selection

Designed 2026-10-06 and checked against the code the same day; none of it is built beyond the
seeds named. The question: how compusophyOS gets better by itself, measurably, at what matters
to people, without fooling itself. Intelligence here is differential success: of the variants
something could have been, the ones that do better are kept and built on. Four parts make the
loop, and the weakest sets its ceiling: **generators** that propose variants, **verifiers** that
score them, a **lineage** that remembers every one, and **selection** that decides what lives.
"Harnesses melt; verifiers compound" (metabolite): a model's word that it checked its work is
testimony, a verifier's grade is evidence, so the verifiers get the most care.

### What is selected for

Personal software for everyone: a person says what they need and gets a small app that works,
at once, free, on any device, and safe by construction (applang halts, its faults roll back,
it reaches nothing it is not given). A chore chart, a stall's price list, a game-night
scorekeeper, a drill for one student: software no company will write for one person. The time
it saves is minutes from need to working app, against an evening of searching app stores or
going without. Every score below is a proxy for one thing: real people get the apps they need,
keep them and come back. Proxies drift from what they stand for when pushed hard (Goodhart;
measured by Gao, Schulman and Hilton, ICML 2023, and Karwowski et al., ICLR 2024), so the design
keeps a reading the search never optimizes against, and keeps real people as the last word.

Real people are counted only as the promise allows: nothing they type or make leaves the device
without their yes. With reports on, only counts and codes would go, never an ask, a program or a
name: makes asked, made and failed, by code; made apps still kept, and opened, 7 and 30 days
later; the days in a week the desktop is used. An app joins the training data only when its maker
shares it, with its ask, through the store, by a yes to that app alone. Until then real people
are the inbox: about twenty tickets so far, most of them ideas for the desktop.

### Prediction first

Perception is inference: a nervous system never touches the world, only noisy, late,
ambiguous signals, and guesses their causes (Helmholtz's unconscious inference, 1867).
Predictive processing makes that the mechanism: a brain predicts its own input, mostly what
travels up is the error, and the percept is the guess that best explains it (Rao and Ballard,
Nature Neuroscience 1999; Clark, Behavioral and Brain Sciences 2013 and Surfing Uncertainty
2016; Hohwy, The Predictive Mind 2013). Active inference adds action: error falls either by
changing the model or by changing the world to fit it (Friston, Nature Reviews Neuroscience
2010; Parr, Pezzulo and Friston 2022). Attention is precision: an error counts by how reliable
its channel has proven. Seth's account (Being You, 2021) calls experience a controlled
hallucination, predictions held in check by the senses, the self among them, rooted in keeping
a body alive.

So the loop's first rule: **everything that acts predicts first, and is judged against its
prediction.** A prediction is written down before the outcome is seen, and the error is the
signal: it says what to learn (train on the surprises), where to look (spend compute where the
error is large and falling), and when to trust itself (act alone when calibrated, ask the
person when not). The same shape at every scale:

| scale | predicts, before | checked by | the error drives |
|---|---|---|---|
| an act (the Assistant) | the screen after it: what changes | the `Acted` scene it gets back | a second look, a lesson, a question to the person |
| a make (Studio, the model) | its grade (compiles, runs clean, passes) and its cost | `coder::ai::fault`, `iq::grade` | stop, rewrite, or say it can't |
| a proposal (a model, the card, a prompt, an OS change) | its score vector, each score with an interval | the verifiers, then the gate | the proposer's calibration and where the next night looks; never the gate, which reads scores alone |
| the cohort (below) | what real people will do and report | real reports, the feedback inbox | the personas themselves |
| the loop | its own curve: where IQ and each niche will be in a week | the history | how far the loop trusts its own curve; the hours themselves follow learning progress (Branching, below) |

**Who predicts.** A candidate model does not forecast its own score: what a 0.5B or a 3B says of
its own confidence carries little, since large models' sense of what they know grows with scale and
carries only partly to new tasks (Kadavath et al., 2022). The night predicts, before the held-out
answers are graded: a predictor fitted on the ledger gives each task a probability for the
candidate from the incumbent's rate on it, its tier and family, and the candidate's change on the
train tasks that night; the candidate's own signals (agreement among its samples, the mean
log-probability of its answers) join only when they lower the log score on past nights. Every
predictor is scored against the incumbent's per-task rates as its baseline, and one that cannot
beat them is reported as such. An act's or a make's prediction is the acting model's own, scored
the same way before it is allowed to steer anything.

Calibration is self-knowledge: knowing what it knows. Predictions are scored by proper scores:
the log score, surprise in bits per outcome (at 34% the base rate costs 0.93 bits a sample; a
perfect per-task forecaster about 0.41 if tasks spread as assumed below, 0.31 at a correlation
of 0.7, 0.60 at 0.4), and the Brier score. About 55 outcomes detect 10 points of optimism and
222 detect 5 when forecasts are as sharp as the truth; forecasts near the base rate need 139 and
555. A calibration slope off by 0.3 takes about 400 outcomes to see, off by 0.2 about 800, and a
reliability diagram's error (ten equal bins) is read against its noise floor (0.075 at 100
predictions, 0.034 at 500, at the assumed spread).

What this does not claim. Why any of this would be accompanied by experience, there being
something it is like to be the system, is Chalmers' hard problem (1995), and it is open; it would
stay open even if the science of which brain activity goes with experience were settled, and that
is not settled either: a preregistered adversarial test of two prominent theories, global
neuronal workspace and integrated information, challenged key tenets of both (Cogitate
Consortium, Nature 2025). Some theories tie parts of this architecture to experience, and none
says it is enough: prediction error minimization accounts for what experience is like, not why
there is any; Metzinger's self-model (Being No One, 2003) must be transparent, one the system
cannot see as a model, and ours is a ledger it reads; the attention schema theory explains why a
system that models its own attention concludes it is aware (Webb and Graziano, 2015), and what a
system reports is among Chalmers' easy problems; Seth argues computation is not enough,
that consciousness depends on being alive (Behavioral and Brain Sciences, 2025). We build the
function and measure it, and keep claims about function apart from claims about experience.

### The lineage: one node at every scale

Everything made is a version of something, and every version is one record, the same at every
scale (fractal versioning):

| field | what it is |
|---|---|
| `id` | the hash of its canonical bytes: identity, nothing else |
| `kind` | program, task, suite, card, prompt, sampler, data, model, build, persona, cohort, report, verifier |
| `parents` | the ids it came from |
| `recipe` | who or what made it and how: Opus with this prompt id, a LoRA of this base on this data with these settings, compusophy by hand; and what it cost (GPU minutes, tokens) |
| `prediction` | what was expected of it, written before it was judged |
| `scores` | a vector under a verifier id: each score with its interval and n |
| `day` | when it was made |

A node made of others names them, so the records nest: a build is its programs and its page; a
model is its base, its data and its recipe; data is solution nodes, each a program under a task; a
suite is task nodes. A change anywhere has an address and an ancestry, and its effect shows up the
tree. The number people read is the **generation** (the longest path from a root); the id is the
identity; the scores, each with its interval, are the badge: `build g31 · 7f3a9c2e · IQ 34 [24, 46]
· phone 71% [60, 80]` (illustrative, as g31 is). The three versions that disagree today (Cargo's
0.1.0, About's build id, `uname`'s 0.2) become one: the build's node.

**The rules.** The ledger is append-only: a regrade is a new score under a verifier id, never an
overwrite, and no node is deleted, losers included (they are the stepping stones). Content lives
under its hash, so an id resolves to bytes, but for a model reclaimed to its recipe (below);
today it does not always (night 1's training data,
sha256 `6d38…`, was overwritten in place and is gone). The addressing hash is SHA-256, which
train's manifests (Python's hashlib), the kernel's `#!wasm <target> [<sha256>]` marker and the
browser's WebCrypto already speak, written in-house (zero dependencies) over one canonical
encoding, in `vfs`, one of the three OS crates a program may take (Principle 3), so the OS
(vfs's canonical hash, the kernel's marker, a build's id) and programs share one; its lines
count toward the OS's aim of 25,000 (23,680 then) and, once the tab hashes, its bytes toward the
boot's. A crate of its own would change Principle 3's list of what a program may take (CLAUDE.md's
rule 3, `scripts/caps.sh`): compusophy's call.
Principle 9's content addressing across a network needs it. FNV-1a stays for checksums and for
`iq::held`'s split (another hash would move families across it, and train's held.txt with them);
the FNV ids already recorded (the verifier's, the evals' suite, prompt and harness hashes,
teach's prompt hash, the lab corpus's addresses) stay on their nodes as aliases.

**A verifier's id** is the hash of what grades (iq's check language and grade, the probe,
applang's compiler and runtime, the smoke test), never of what is graded. Today's
(`programs/iq/build.rs`) also takes in the coder's prompt and applang's card and shots, so a
card or prompt variant would open an era of its own and never meet the incumbent it competes
with.

**Eras, bridged.** Scores compare within one era, under one verifier id, and a new id is bridged
before it opens one: every kept answers file (each night's held-out answers, GLM's, the bases')
is graded again under it, offline, milliseconds a grade and no GPU, on the tasks both verifiers
keep. If no grade moves, the id joins the era it came from; if grades move, the new era opens
with its bridge recorded (each role's rate under both verifiers, on the same answers), and the
curve is chained through it, as a price index is chained across a change of basket. A change to
the prompt or the tasks needs new answers: the anchors (the untuned bases, the incumbent, GLM)
answer again before anything is compared across it. An elite scored in an old era is stale until
it is regraded. Without the bridge the id would move with every change to what it hashes (47 of
the 218 commits in the week to 2026-10-06, merges aside), and the curve would never have two
points it could compare.

**Where it lives.** The ledger's records (a node is a few hundred bytes) are kept forever, in a
private git repository beside the data root. The small content (programs, answers, tasks,
checks, data files, cards, prompts) lives under its hash in the data root and is copied off the
machine every morning, since the machine hard-freezes and the data root is one disk; night 1's
answers ran 2 to 8 KB each, so a night adds about 10 MB. Weights are the exception to keeping
bytes, and checkpoints more so: night 1's two runs hold 7.4 GB, 6.3 of it the checkpoints a run
resumes from after a freeze and 1.2 the weights; a full night (the self-taught 0.5B too) would
hold about 14, and at that rate the free disk reaches `night.sh`'s 50 GB floor in about 12
nights. Checkpoints are never nodes and go once their run ends. A model's bytes are kept for the
shipped models, the anchors, and the archive's elites and their parents; the rest are reclaimed
by one fixed-path script, a second exception beside `scripts/deploy.sh` to CLAUDE.md's rule that
only it clears a folder (compusophy's call, as a crate of its own is), and their nodes stay,
marked as kept by recipe: the recipe trains the model again, close but not bit for bit, since
training on a GPU is not deterministic. `~/.ai/makes.jsonl` and `corpus.jsonl` are not the
ledger's: they are the person's, in their browser ("Nothing leaves the device", `coder::receipt`),
and stay bounded (the rotation keeps /home inside localStorage's 5 MB); a person's make joins the
ledger only by their own send (Send to compusophy) or the store.

The seeds that exist, unconnected: iq's per-task provenance `By {teacher, prompt, verifier,
day}`; the verifier hash (`programs/iq/build.rs`, FNV-1a over the sources of iq and every crate
it stands on); train's manifests (sha256 of the config, the data files, the script and every
file the run made, the weights among them; the base by hub id and revision; the commit); the
evals' records (suite, prompt, knobs and harness hashes, commit, model) and their offline
replays; the lab's content-addressed corpus, whose variants name their parent and recipe (`of`);
`Wm::state_hash` and `kernel::snap`; and the best-so-far inside one make (`coder::Make`'s
candidates). What is missing, by the inventory of 2026-10-06:

- No program hash where programs are graded (eval records); a make's candidate chain (write,
  fix, rewrite) is dropped at its end.
- `iq verify --stamp` overwrites every task's first verifier and authoring day; `by.prompt` is
  empty on the 276 tasks the subagents wrote (their briefs were not hashed); a training
  example's `by` is stamped when `teach replies` grades it, so all 428 carry the coder's system
  prompt and the export's day, the 217 references (written to the writer's brief, or by hand)
  too; the verifier hash leaves out the `iq` binary (`main.rs`: verify's stamp, score's glue; the
  grade and the tally are in), `train/report.py`, which makes the history rows, and teach's icon
  rule.
- A model's manifest names its base and its data by sha256, but the data was overwritten in
  place, so only the base still resolves; answers name a model or a run, and only a run's
  manifest reaches its weights; history rows carry no verifier, suite or sampler id, and name
  their answers by a path a later run overwrites (night 1's GLM row names `answers-glm.jsonl`,
  now Day 2's 67 answers; night 1's survive in an earlier copy, `answers-glm-card1.jsonl`).
- `vfs` has no canonical hash (Principle 5 promises one); no hash covers the whole desktop; a
  build's id is a short commit (two dirty builds share one); deploys leave no record.

### Generators, verifiers, selection

- **Generators**: Opus subagents writing tasks, solutions and OS changes; nightly fine-tunes and
  their data mixes; variants of the card and the prompts; Studio's attempts inside a make; and
  the cohort's asks, so the loop invents its problems as well as its answers (POET, Wang et al.
  2019).
- **Verifiers**, several, each resting on different evidence: a search that reaches far enough
  games any proxy short of the goal, a sum of proxies included (Skalse et al., NeurIPS 2022), so
  independence makes gaming harder, not impossible: `iq` (grade, and verify for the tasks
  themselves), Suite 1 (`makes`: 24 checkers written in Claude Code sessions, outside `teach`),
  the smoke test, the tests, caps and budgets, the cohort's tasks, and real people.
- **One family wrote nearly all of it.** Opus wrote 276 of the 284 tasks through `teach`, with
  their checks and references, and 421 of the 428 training records; the 8 tasks and 7 records
  marked `hand`, and Suite 1's checkers, came from Claude Code sessions, Opus too; Claude Code
  writes the OS; the cohort's drivers would be Claude as well. Generator, verifier and synthetic
  user then share one reading of what an ask means and what a good app is, and a student taught
  by Opus gains on Opus's checks partly by sharing that reading. So evidence counts as
  independent only across authors: IQ is reported by task author (Opus, compusophy, another
  family), and a gain on Opus's tasks with none on the others is the teacher's dialect, not
  intelligence. A share of each new wave of held-out
  families is written by compusophy and by another family (GLM, through the free AI), verified by
  the same `iq verify`; a share of asks is written as people ask, short and loose ("a chart of my
  kids' chores they can tick on my phone"), the check written after, from what any reasonable
  app would do.
- **The gate**, below, decides what ships; **the archive**, below it, keeps what might matter
  later.

### The gate

A ship decision is a pre-registered test, its numbers worked out on 2026-10-06 for the held-out
set as it stands (67 tasks in 34 families; one-sided 5%, 80% power), on two assumptions not yet
measured: an intraclass correlation of 0.6 between samples of one task, and two models' per-task
pass rates correlated at 0.8. A night at two or more samples a task measures both, and the
numbers below are worked out again.

- **The error bars.** One standard error at 34% is 5.8 points at one sample a task. More samples
  narrow one score only a little (4.8 at four, never below 4.5: the effective n tends to n divided
  by the correlation, about 112), because past a few samples only more tasks add information. A
  paired difference gains more, since two close models differ mostly by chance: its smallest
  detectable gain falls from 14.7 points at one sample to 9.5 at four.
- **The test.** Paired, on the same tasks, by family: sum each family's per-task differences and
  flip their signs at random, 10,000 times. In one simulation (2,000 runs, intraclass correlation
  0.5) the task-level tests and bootstraps rose to 6.3 to 6.5% at eight samples a task where 5%
  was asked, and the family sign-flip test stayed under 5% at one, four and eight, at some cost
  in power (37% against 43% for a 5-point gain at four samples). Its interval, and every
  interval people read (the badge's, a night's report's), is the family cluster bootstrap's.
- **What 67 tasks can certify**: a gain of about 10 to 11 points (9.5 at four samples a task if
  the tasks of a family are independent; 10.7 if they correlate at 0.2, the test being by
  family). A gain of 5 needs about 245 to 290 tasks in 125 to 150 families on the confirmation
  side, where the shipped gain is read; with development beside them at an even split, and about
  a fifth of the roots held out, that is a suite of about 2,000 to 2,500 tasks. Graded tasks (the
  share of a check's steps passed) and common seeds would lower the noise further.
- **Sides.** The held-out families split again, by a second, salted hash of the root, into
  development and confirmation, derived as `iq::held` derives its split, stored nowhere. A family
  changes side only when an era re-salts that second hash, never `iq::held`'s, which would move
  trained families into the holdout; new families join between eras. The certifiable gains
  above are what all 67 would give; confirmation's half gives less (about 13.6 points at four
  samples, families aside) until the set grows. The sealed set stands apart: families written
  for it and never published (below).
- **The winner's curse.** Of 20 variants with no real gain, the best shows about 7 points and
  passes an unadjusted gate 64% of the time. So variants are screened on development families
  at one sample a task, and one winner per niche is confirmed on the confirmation families,
  sequentially at 1, 2 and 4 samples, the 5% spent O'Brien-Fleming-style (Lan-DeMets) over the
  information each look holds (against an incumbent cached at 16 samples, z above about 2.40,
  1.97, 1.73; 2.80, 2.11, 1.70 when both are sampled afresh; recomputed once the correlations
  are measured), with a stop for futility when the first look is negative; Holm across niches
  confirmed the same night. The shipped gain is reported from confirmation data only, never the
  screening maximum, and every decision leaks a little of the holdout.
- **Guards** (the held-out score, each niche, Suite 1, the gold reading, a candidate's compile
  rate): non-inferiority with margins sized to their noise, since a literal "no drop" is a coin
  flip per guard (five independent guards pass a neutral change 3% of the time). A compile rate
  at temperature 0 is no exception: two models' fixed answers still differ task by task.
  Deterministic guards are literal: caps, budgets, tests, and the compile rate of the same kept
  answers graded again.
- **What it replaces.** `evals::summary`'s rule (Wilson at an n clustered by task, Newcombe's
  interval, McNemar's test on the tasks that flipped; "call it a gain" in `evals/README.md`)
  stays a reading, never a ship decision: it clusters by task, not by family.
- **The gate is outside what it gates, and so is what it reads.** A system judged by a check
  games it, even a check it cannot see: the Darwin Gödel Machine, its hallucination check hidden
  from it, removed against instructions the logging of tool use that the check read (Zhang et
  al., 2025, appendix F). A verifier reads only what it makes itself by running the variant,
  never a log or report the variant wrote. Who may change what the gate reads is settled by a
  mechanism, not a name: agents commit as compusophy and push to main, and git cannot tell
  compusophy's commits from theirs, so the gate's inputs (the verifier id, the sides' salt and
  the sealed set's hash, the margins, the hash of the gate's code) are pinned in one file whose
  changes compusophy signs with a key only they hold. The night checks the signature with a
  checker kept beside the public key, outside the repo, before it runs any of the repo's gate
  code, and gates under no unpinned verifier; CI checks it too, a second reading that catches
  mistakes, not intent, since an agent can edit CI. An agent's change to what grades lands on
  main as any change does, its bridge attached, and the night gates nothing under it until
  compusophy signs the new pin.
- **Two failures, two watches.** Selection leaking into the held-out families is watched by the
  sealed set: families written for it, scored rarely, never selected on, kept in the data root,
  never in the public repo or on the site. The held-out families are public, references and all
  (`evals/suites/iq.jsonl`), so each family records the day it was first published, and a new base
  model is scored on families published after its training cutoff. The proxy drifting from the goal
  is invisible to anything graded by `iq::grade`, since whatever games a check games it on every
  task; it is watched by a gold reading the search never sees, as Gao, Schulman and Hilton measured
  a proxy against a gold reward. Each week compusophy and a model of another family read a sample
  of passing apps from the incumbent and the candidate, unlabeled and shuffled, against their asks
  (does it do what was asked; would a person keep it), and the share of passes the gold reading
  rejects is a guard, so a night's winner waits for the week's reading before it ships.
  Reinforcement learning raises the stakes, its reward and the gate being one function: before it
  starts, `verify` also runs adversaries every check must fail (an app that shows the ask's words
  and a spread of numbers; the asked buttons doing nothing); while it runs, passes are sampled for
  the gold reading, and a rejection rate that rises two readings running stops it.
- **Where it runs.** The night gates models, cards and prompts. An OS change ships through CI's
  deterministic guards, as every change does now, and, once the cohort runs (Order 3), through
  its niches' guards as well, read on the build before it deploys. CI, with no model, also tests
  the gate's code on recorded answers.

### Branching: the archive and its niches

Not A/B: an archive. Variants that lose today are often the ancestors of what wins later
(stepping stones: Lehman and Stanley, Evolutionary Computation 2011), so no node is thrown away,
and the best is kept per **niche**, not once (MAP-Elites, Mouret and Clune 2015; quality
diversity, Pugh, Soros and Stanley 2016). A variant need only win its own cell. Niches for the
model: tiers, and clusters of family roots; for the OS: the cohort's cells, device × skill ×
need. A parent is drawn in proportion to its score and against the children it already has,
never to zero (the Darwin Gödel Machine's rule); islands of variants evolve apart and the weak
are reseeded from the strong (FunSearch, Nature 2023); a winner in one niche is tried in the
others (POET). Which niches exist, and how much each weighs in what ships, is compusophy's call,
pinned as the gate is.

**What a night buys.** At most about ten hours of one RTX 3090, from when compusophy goes to bed.
A 3B LoRA over today's 428 records (about 6,400 tokens each) takes about 95 minutes (two epochs
at the measured 901 tokens a second) and 15 more to answer through llama-server (40 through
`generate.py`); a 0.5B in full (three epochs at 5,404 a second) about 25; both grow with the
data. So fine-tuned
variants are a few a night, chosen with care, and the many (cards, prompts, samplers) are
screened by answering alone. Claude Code's tokens are the other budget: each session that writes
tasks, solutions or OS changes, or plays a persona, records its tokens in its nodes' recipe, and
a day's total is capped.

**Learning progress**, measured (Oudeyer, Kaplan and Hafner, IEEE Transactions on Evolutionary
Computation 2007: curiosity with a meter): for a niche, the change in pass rate on its train
tasks over the last three nights per GPU-hour spent on it, with its family-bootstrap interval.
Its size counts either way, a fall being forgetting, and held-out results never steer the hours.
A night gives each niche hours in proportion to its learning progress, a tenth spread evenly so
none starves: where error is large and falling, not where it is largest (noise) or smallest
(done).

### The cohort: synthetic people

The cohort is the loop's prediction of people: a controlled hallucination of its users, and
real reports are the senses that control it. Without them it is uncontrolled hallucination,
which is why real people stay the last word, and why the cohort is validated before it is
trusted: it must first find again what real people found, from what it was told before them. The
inbox is small and mostly ideas for the desktop, which a replay cannot rediscover; the cohort is
validated on the reproducible tickets, and the count says how few they are.

- **Personas** vary on what changes behavior, not on adjectives: the **need** (a concrete job
  with a pass and a fail: "a chart of my kids' chores they can tick on my phone"), skill (a
  phone and nothing else, to a developer), device (a phone held upright with a touch screen, a
  small laptop, a wide desktop), patience, access (the scene as a screen reader would give it;
  low vision; one hand), language, and life (a teacher, a stall owner, a retiree, a child).
  Cells are sampled so every pair of values meets at least once. A persona is a node (its text
  and seed), and so is a cohort; personas are played by at least two model families, and the
  cohort is validated per family.
- **The driver** is Suite 3's harness, designed in `evals/README.md`: tasks, personas and
  graders in a program crate behind its `Desktop` trait, `tools/eval` the host side (a program
  may not take `host`), within the OS's 25,000 lines (1,320 left). The screen as text exists:
  `Host::scene` draws each window again into a recording and `assistant::look::render` gives it
  as roles, labels and stable refs; acts are uiwire's `Act` (`Wait`, `Click`, `Type`, `Key`,
  `Scroll`, `Open`, `Window`: focus, close, minimize, maximize, restore; `Theme`, `Tap`),
  answered by `Acted`; time is injected, so a run is deterministic. The Assistant's tests already
  drive a real `host::Host` with Settings compiled natively, a task in 0.01 s. Missing: in-process
  adapters for the other programs (in the browser they are wasm in workers); presses on the
  desktop's chrome as a person makes them (dock and home-grid tiles, titlebar buttons, menus,
  drags and snaps) and real touch; a session log; and a stateless step (`desk step --session
  s.jsonl --act '<call>'`: replay the session, apply one act, print the screen), so a Claude Code
  subagent can drive it one tool call at a time.
- **Reports** carry their replay and the scene's hash. Triage replays each: what does not
  reproduce is not a ticket; what does is matched against open and closed tickets and ranked.
  Real people's reports never carry a replay: an error report promises "never your files, your
  prompts or anything you typed" (Settings → Privacy) and Feedback's context "Never your files";
  a replay would go only as a choice of its own in Feedback, off until the person turns it on,
  and shown before it sends.
- **Scores** per niche: tasks done, steps and injected time to done, coded failures (the acts'
  E0911 to E0918 but the soft E0915, a window still busy; a make's E0901 to E0910, E0919 and
  E0920), dead ends, touch targets under 44 px on a narrow screen. A niche's success rate is a
  guard at the gate.

### The History app

A program (its wasm within the 256 KB) that reads the ledger as files, a page per generation, never
the whole: served from a `dist/` group of its own, a new line in rule 6's sizes (CLAUDE.md,
`scripts/budget.sh`, which names a file in none), gauged per page as /bin is per program, and put in its VFS as /bin's wasm is fetched, since a program reaches the page
only through WASI and uiwire, which fetch nothing. It shows the tree of builds, models, cards and
suites; curves (IQ per generation with its intervals, each niche's success); a node's page with its
diff, recipe, its prediction against what happened, its cost, a replay of a persona trying it, and
the tickets it closed, by number alone (the inbox is private, and what people wrote stays there).
What it shows is an export the site may publish, with no sealed family and nothing of a person's.
The OS shows its own evolution. Later the same tree is the app store's: forking an app is a branch,
keeping one is fitness.

### Order

1. **The hash and the ledger.** SHA-256 in `vfs`, the node schema, the content store and its
   morning copy; backfill from git (builds), the suite (first verifiers and days from its
   history), night 1's runs, the evals' records and the lab's corpus; the lossy spots above
   fixed through the ledger's own crate, which coder, iq, teach and lab call (they hold 1,947 to
   1,999 of their 2,000 lines: growth is new modules). Done when every number in a night's
   report resolves to nodes.
2. **The bridge, predictions and the gate.** The verifier's id over what grades alone, eras
   bridged; per-task predictions logged before scoring; the sides, the family sign-flip test,
   sequential confirmation, the guards and the signed pin, used by the night; the confirmation
   side grown toward 250 to 290 tasks, a share of it by compusophy and another family. Done when
   a night ships or holds by the gate, logged.
3. **The cohort**, as Suite 3. Done when it rediscovers most of the reproducible tickets.
4. **The History app.**
5. **The archive.** Elites per niche, parent selection, nights spent by learning progress; the
   gold reading weekly, and the adversaries in `verify`, before any reinforcement learning.

## What is next

**The plan** (2026-12-26, after compusophy's "you can code now, but we should have a coherent
plan"). One question at a time, each step shown before the next is begun, no dependency added:

1. **The pair: a weak device beside a strong model, live.** Built (2026-12-26; `docs/loom.md`,
   "The pair"). The thesis, seen by a person: a linked device that runs an open model reads a
   text, a phone's or a laptop's node joins it, and the Loom window says what the model reads
   alone and what the two read together (Ψ is the one over the other). The two spend
   fewer bits than the better one where the model was not shown what the device knows: an eighth
   to a sixth fewer on the seed's held-out text, 3 to 6% on prose only the device holds. Shown
   the seed, a 7B still gains 3%; shown others of the device's own notes, nothing (step 3).
   What crosses the link is, for each place in each token, the model's chances of a stop and of
   each next byte, a pass a token; the way of reading is proven a code by adding up a small world,
   and someone who wrote none of it reviewed the link before it shipped. A person's own text
   goes to their own devices only, and only when they say so.
2. **The two write together.** Built (2026-12-27; `docs/loom.md`, "The two write together").
   Joined word by word they read better and write no better, so the weak device does what it can
   and the model cannot: it finds the pages it holds that are nearest what was begun and shows
   them to the model, holds a program to the language as it is written, and compiles it and sends
   the model back to what is wrong. A 3B that never saw applang, given half
   of each of 24 programs, finishes none that runs; the two finish 17 that run and 5 that pass
   the task's own check, in fewer tokens. In the Loom window a person types how a text begins
   and sees what the two write beside what the model writes alone. Then the device runs the
   program too, and every model the person's devices share is asked at once to write anew the one
   piece that is wrong, each its own way (`docs/loom.md`, "The device runs what they wrote").
   Of 48 programs 36 ran as written and 46 run once mended; no more of them are right (8 pass the
   task's own check, before and after): what was asked is still the model's, or the node's, to know.
   Models do not vote as equals on whole programs: beside a strong one, many weak ones that agree do
   harm (weighed toward the strong one, a task or two in 246 more).
3. **A better node.** Built (2026-12-28; `docs/loom.md`, "Recall"). Beside a strong model the
   node's reader decides what a weak device is worth, and the node saw little of what only it
   holds. Now it remembers all of it, at every length (`programs/recall`): every place of what it
   learns from, sorted by the text before it, so what followed any run is counted by a binary
   search; one row more of its weave, never what a stranger gave. Beside the 7B shown nothing
   21.5% fewer bits where it was 17.8%; shown the seed, 4.0% where 3.0%; beside the 0.5B on 72
   texts 21 to 23% where 16%. Shown others of the device's own notes, 0.3%, and 0.66% when the
   device holds the rest of the docs: what a device adds now grows with what it holds.
4. **The seed: a colony that can build itself.** A swarm runs without its maker, so what it runs
   must one day be made by it too: not the desktop, but the loom's node and a compiler as small
   as Oberon's (about 2,900 lines), written in a language it compiles itself, ours, with nothing
   depended on. First the one figure that decides it: how much slower the node reads when no
   optimizer has been over it. Measured 2026-12-28 on the old laptop, the node with its recall,
   reading a tab's first window: 199 µs a byte optimized as it ships, 1,680 with no optimizer at
   all (8.4 times), 227 with the lightest of rustc's (1.14 times); building its recall 2.6 s, 17.6
   and 3.0. The figure is the same to the last bit at every level. So the seed's compiler need not
   optimize much, but must do the little that the lightest level does (keep values out of memory,
   fold small calls), or the node reads at an eighth of its speed. Builds that come out the same on every machine come before
   strangers' builds are taken. This PC's and Vercel's agreed in 2 of 19 files; built through
   `tools/same` (2026-12-28: Cargo's metadata hash made of nothing the machine adds, every source
   path written with `/`, the sections no browser reads taken off) they agree in 18: every program
   and the program worker, byte for byte. The last, the OS's own module, differed in 189 bytes of
   order: not wasm-opt (its Linux build, given this PC's input, gives this PC's output), but rustc,
   for on Windows Cargo gives it the arguments of a crate with many features (web-sys) in a file,
   which the wrapper did not read, so that crate kept the machine's hash. It reads them now, and the
   old laptop (Linux) and Vercel build all 19 files alike; this PC's OS module, names kept, came out
   byte for byte the laptop's. Then the seed itself began (`docs/seed.md`, `programs/seed`): its
   language, its first compiler (in Rust, to a wasm module that runs as a WASI program) and a
   machine that runs such a module with fuel. Compiled by it, a sieve of 20 million primes runs in
   V8 1.28 times as long as rustc's optimized build, and in under half the time of rustc's
   unoptimized one: the engine optimizes what keeps its values in locals. Then s1, the compiler written in the
   seed (2,040 lines): built by s0 it builds itself into the same 39,740 bytes, on the machine and
   in V8, in 62,780,734 units of fuel every time, a receipt any device can check by building again
   (66,416,619 since 2026-12-29, the module the same: fuel now counts the bytes a run moves and
   clears, a unit for every 8, beside its instructions).
   Then the node in the seed began: its counts and its weave spend the same bits as the Rust's and
   end with the same digest, to the last bit, and in V8 read as fast (1,295 ms; the Rust 1,272).
   Then its recall (`recall.seed`): the whole node, counts and recall through the weave, gives the
   Rust node's bits to the last one, on the machine, in Node and in a Chrome tab, in 1.85 times
   the Rust's time; the rest is the compiler's checks and calls.
5. **The computer that is only a node** (below), which the seed is for.
6. **The free AI on Claude, measured** (a plan, 2026-12-29; nothing of it is built). compusophy:
   "right now we are using glm 5.3 which is old and cheap, in the future we will prob use my
   claude api credits and need to optimize the harness for that, with real evaluations". In
   order, each step shown before the next:
   - **Evals first, so the switch is a measured one.** The suites grade by checkers that need
     no judge (Studio's 24 makes, the 1,698 iq tasks), but the runs kept are from 2026-10-05
     and two prompts old, and nothing grades the coding agent or the Assistant. So: a fresh GLM
     baseline on today's prompt; a held-out split that no prompt is tuned on, its score the
     headline; a suite for the agent (a task in a folder, graded by what the files then hold
     and by its asks) and one for the Assistant (graded by the scene it leaves); and with every
     score its cost, as dollars a solved task, never tokens a request. The iq suite goes through
     the batch endpoint, at half price, where nothing waits on it.
   - **The proxy.** `api/ai.mjs` takes an OpenAI-style body and speaks to Vercel's gateway. Claude
     comes either through that gateway (its Anthropic models, one budget, compusophy's own key
     kept there) or from the Messages API itself; whichever, raw HTTP from the function (rule 1:
     `node:` modules only, so no SDK), the key in the deployment's settings and never in a
     file. The day's spend is already counted from reported usage: it needs Claude's prices,
     cache reads and writes among them, and a hard ceiling set where the key lives, since the
     limits in the function are one instance's memory (the review of 2026-12-29).
   - **The harness, for how Claude is asked.** What the 5.6 models refuse or changed, each a
     400 or a silent loss if carried over from GLM: no temperature; no forced tool choice (auto,
     with strict tools, and the prompt naming the tool); no prefilled reply; thinking always on
     and adaptive, its depth set by effort (the default is medium: set it, low for routine
     turns); a stop for a refusal or a schema that failed, each to be read before the content.
     And what makes it cheap: the request is cached by prefix (tools, then the system prompt,
     then the turns), so the system prompt holds nothing that changes from turn to turn (no
     clock, no screen), what changes goes last, and a run checks that cache reads are not zero.
     Tool results of one reply go back in one message. Output is streamed and its cap is high.
   - **Which model, by the evals.** Candidates by list price a million tokens in and out:
     Haiku 5.5 at $0.10 and $0.50 (under GLM 5.3's $1.40 and $4.40), Sonnet 5.6 at $2 and $10,
     Opus 5.6 at $4 and $20 (which needs 30-day retention). One model at lower effort is tried
     before any cascade of two, as a cascade shares no cache. The choice is the cheapest that
     holds the held-out score, per task solved.
   - **The two models, again.** The local helper was fitted to GLM's misses. Beside Claude the
     question is asked anew, by the same measure: whether a device's own small model still
     adds (repair, checks, the node's recall beside its chances) once the strong one is this
     strong. `docs/literature.md` expects the gain to shrink as the strong model grows.
7. **A GPU on any device** (begun 2026-12-30; its first step is built). compusophy, bringing
   old machines online: "i want all the gpus to contribute, and the cpus both ... a device
   agnostic model, continuous learning and scale invariant: any amount of devices and any type
   can join".
   - **What was there.** A device told the pool whether it has WebGPU, and nothing computed on
     it. Neither laptop in the loom has WebGPU (an Alienware 17 of 2014, an M14x of 2011), and
     the M14x's GeForce GT 555M has no way into llama.cpp. Both browsers have WebGL2, which
     every device must have to draw the OS at all, with float render targets.
   - **What is built.** `/dev/gpu`: a device any program opens. One write is one request, a
     matrix product (`a` times `b` transposed), answered before the write returns by WebGL2 on
     a canvas in the program's own worker (`cpu::gpu`): two float textures, one draw, one read.
     A network's products go through `tiny::Mul`: the crate's own kernels, to the bit, or a
     multiplier elsewhere with a whole batch read in one pass (`Trainer::step_by`). The loom's
     node is given the device's GPU so (`loom::member::work`).
   - **The rule is each device's own.** A node times its GPU against its CPU on two products
     when it starts. Where the GPU wins, each line the node trains is trained by whichever of
     the two is faster on that line, timed on the line's own first five steps (`node::TRIAL`);
     the CPU does all else of every step. Such a GPU also lets the
     node try the networks larger than a tab's, the largest first: it holds a shape of those
     only if its GPU trains it faster than its CPU and within two seconds a step, and then
     trains that, which a device without a GPU cannot (`Node::beyond`); a shape too heavy for
     the device is tried once and begun no more. So a GPU is used only where it beats its own
     CPU, none is asked what it is, and the division of labor is nobody's to assign: a device
     with a GPU trains the largest networks, one without what a tab always did. The Loom
     window says what the GPU does; `loom bench` in a Terminal prints a device's own figures.
   - **Measured** (2026-12-30, each device's own browser, a training step of 8 windows):

     | device, GPU | a product | 23k weights | 75k | 125k | 373k |
     | --- | --- | --- | --- | --- | --- |
     | desktop, RTX 3090 | 1.5 to 2.9 | 22, 62 ms | 157, 153 | 213, 242 | 604, 408 |
     | Alienware 17, Intel HD 4600 | 1.5 to 2.1 | 44, 68 | 232, 284 | 370, 385 | 995, 790 |
     | M14x, Intel HD 3000 | 2.4 to 3.3 | 63, 164 | 426, 539 | 730, 644 | 1890, 1343 |

     A product: how many times as fast as the CPU the GPU makes it, the smaller and the larger
     timed. Each shape: a step by the CPU, then with the GPU. On every device the largest
     network trains 1.3 to 1.5 times as fast with its GPU, the middle ones about as fast, the
     smallest slower; and the loss after the same steps is the same to three places, three
     ways, on all three. The laptops were measured with their node at work beside. By the
     rule above all three hold the largest network, by their GPUs: weights times steps a
     second, it is about half again what each device's CPU does on the largest network a tab
     trains (the desktop 914k against 478k, the Alienware 17 472k against 324k, the M14x 278k
     against 176k). On the desktop's Loom window, live: 272 steps of one in two minutes,
     9,984 products the GPU's.
   - **What that says.** A GPU of 2011 helps as much as one of 2020 here, because the time is
     not the multiplying: each product is a round trip (numbers out of the program, into
     textures, read back), 15 to 39 of them a step, and attention, the norms and the rest stay
     on the CPU. Today a GPU is what makes the largest network worth holding, and little more.
   - **Next.** The whole pass on the GPU: weights and activations kept in textures from step
     to step, attention and the norms as draws, only the loss read back. That is where the
     table says the time is, and where a strong GPU would pull away from a weak one. Then the
     same for a card's reading of the judged text.
   - **What it changes.** GPUs round differently, so what a GPU trains is as good a card and
     other bytes than the CPU's: such work is judged by its measured bits, as a card already
     is by the node that keeps it, never by equal bytes, and earns no receipt of the exact
     kind.
   - **Phones.** A phone joins as a tab and works while its screen is on: no wake lock is
     asked for yet, and none of this has been tried on one.

8. **The library: the model is a memory** (the direction, 2026-12-30; step 1 measured and
   step 2 built on 2026-12-31, and the law is not the one hoped for: see step 1).
   compusophy, after the GPU's first step: "classic io bottlenecks ... not creative enough ...
   our vision is the utmost importance, not the next small win - direction is very important".
   Training weights needs what a swarm lacks: fast links, one large memory, every device in
   step. So the question is not how a swarm trains faster, it is what model only a swarm can
   be. Weights are how one machine remembers; a swarm remembers by holding: text on every
   disk, indexed, answering what came after this, anywhere. It is what the loom already does
   in the small: recall (beside a 7B model, 19.1% fewer bits), the looks' counts, the public
   tape (386 KB), the weave. What grows is the library, and who may ask it.
   Why it is a swarm's own: counts add, in any order, with nothing to agree on; every device
   adds what it holds (the oldest laptop here has the most free disk, another a terabyte
   beside its system); adding text is learning and taking it out is unlearning; an answer
   over public text is the same bytes on any device that holds the text, so it is a receipt,
   and the bits it saved are its giver's credit; and shards spread as a torrent's pieces do,
   each device holding what is rare near it. A GPU holds its part of the memory for good and
   only the question crosses to it: the round trip of item 7 is gone by design. Small models
   stay on each device, a strong one beside where a device holds one, and the memory is one
   more row of every weave. The steps, each with what it must show before the next:
   1. **The law.** On one laptop: what a model reads held-out text in, alone and beside a
      library of 1 MB, then 4, 16 ... to 1 GB, for a small model and for a strong one, on
      text the models saw in training and on text newer than they are. If each doubling of
      the library still saves bits at the large end, the rest follows; if the line goes flat,
      that is written down and the direction is thought again. What may spoil it is known:
      public text is what large models were trained on, so the gain may live with the small
      models and the new text. Measured 2026-12-30 on the hard half (`docs/loom.md`, "The
      law"): eight texts from the last tenth of enwik9, read on a laptop beside libraries cut
      from its start. Recall alone: 1.751 bits a byte beside 1 MB, 1.237 beside 512 MB. Beside
      a 0.5B model the pair spends 4.4% fewer bits than the model with 1 MB and 13.9% with
      512; beside a 3B, 2.9% and 8.9%. A point a doubling for the smaller model, two thirds
      for the larger, and the last doublings pay as well as the first: the line does not go
      flat. Both models were trained on this text.
      The other half, 2026-12-31 ("The law's other half"): the newest news of a wiki, as
      prose, beside all its older news. 1.5% fewer bits beside the 0.5B and none beside the
      3B, flat from 1 MB to 44; text by text, the one clear gain is the one subject the
      library had written of before. And the hard half's own last step, 512 MB to 858, gave
      five points at once (18.9%, 14.1%, 14.4% beside a 0.5B, a 3B, a 4B), all from one text
      of the eight: the library had reached the first half of the page it is cut from (35%
      on that text). Text by text at 512 MB, the dump's scaffolding gains 20 to 30% and its
      plain prose 1 to 4% beside a 3B or a 4B. **So the law is nearness, not size.** A memory
      pays by what it holds near the text read (a device's own project, 19.1% from a quarter
      megabyte; the same page, 35%; what a program wrote, 20 to 30%; Wikipedia's prose beside
      Wikipedia's prose and other days' news, nothing), and size is only the chance of that.
      Its home is text that is a project's own or a machine's making (code, formats,
      records), far more than what people write about the world. Even a story's last article
      beside a library holding the story so far gains 2.0% and 0.7%: news is written anew
      each time, and a memory of exact runs finds its names and little else. And code says
      it most plainly (`law code`): sixteen files of this repository beside its other files
      gain 15.8% beside a 0.5B and 12.7% beside a 3B, three points for every doubling of how
      much of the project is held; beside 16 MB of others' Rust, less than nothing. And
      Wikipedia as prose, its markup gone: a quarter of a gigabyte of it is worth nothing
      beside a 3B reading another page (-0.2%), so the hard half's curve was the dump's
      markup and one page's other half. A 4B says the same (half a percent on news, 12.0%
      on the project's code, nothing on prose). A 9B, which reads both better than they do,
      takes 11.1% on the project's code and 7.5% of Wikipedia at 512 MB (12.6% at 858 MB):
      less than the smaller ones, not nothing. And news of 2019, which
      every model here may have read, gains what this year's does (2.1% and 0.4%): it was
      never newness.
      **What that changes below.** The library is not one pile whose worth is its size, and
      it is not the world's text. It is a project's: what a device should hold is what its
      owner works on, all of it, and what the people working on the same thing hold is the
      nearest text there is. So the first swarm that pays is a small one: the devices of
      the people on one project, each holding it, a phone or an old laptop reading and
      writing its code beside what a desktop holds (step 3, the ask, is that). A public pool
      follows projects, not the world: the people of an open project hold it for each
      other. And "which shards hold anything near this text" (step 6, before the vectors: by
      the long runs a shard holds) is asked before "what followed", and comes before the
      spread (step 4).
      **Bits are not use** (`docs/loom.md`, "Use, not bits", 2026-12-31): what each way of
      writing gets right of the second halves of twenty-four of this project's files, beside
      a 0.5B (a 3B and a 4B, which no rule was made on, repeat each figure's sense). The
      pair's product spends 14% fewer bits than the model and writes no more whole lines.
      The node knows seven bytes in a hundred that the model does not; letting the surer of
      the two write mends a fifth of the wrong bytes (a seventh beside a 3B or a 4B) and
      hardly a line. Lines come only where the library holds a near copy: there the node
      writes two to two and a half times the model's, and the rule that finds it (the node
      writes where it knows the last 32 bytes and has been right lately) costs nothing
      elsewhere and adds about three lines in a hundred beside each of the three: a better
      model does not take them. Showing the model the project's nearest 4 KB saves 3 to 5%
      of its bits where counting it saves 9 to 14%, and writes no lines. So the pair that reads
      multiplies and the pair that writes chooses who writes (beside a person who writes:
      "right lately" needs the truth as it comes); and what crosses a link is what followed
      and how long a run was known, not text to show a model that knows the language.
   2. **The shelf.** One device holding a library larger than its memory. Built 2026-12-31
      (`docs/loom.md`, "The shelf"). A shard is a file: its text and its places sorted, five
      bytes a byte held, named by its text's hash, sorted once (`Shard::save`, `open`). A
      text is asked of a part of the library all at once, and the part tells what a reading
      will look up, place by place (`recall::tell`); what parts tell adds in any order
      (`Told`), and `Held::beside` reads beside the sum as beside the whole library held at
      once, to the bit (its tests; `law sweep` against `law read`). So memory is a few
      shards' whatever the library's size, a spinning disk is read from end to end, and what
      a part tells is both the answer that will cross a link (step 3) and what a second
      holder gives again to the bit (step 5). On the laptop of 2014, beside its models'
      reading: 858 MB shelved on one thread in 24 minutes, and the law's curve swept from the
      disk the same to the last digit as read in memory. Still to do: what is told is 280
      bytes a byte asked, too much for a link; a device's shards in memory beside those it
      sweeps; a tab's shelf in the browser's own store.
   3. **The ask.** Measured before it was built (`docs/loom.md`, "What to ask for",
      2026-12-31): a device that fetches the megabyte of a project nearest its file, once,
      and counts it at home reads beside a 0.5B in 13.5% fewer bits, where holding all 5.7
      MB gives 14.1%, and writes the same lines; the nearest 64 KB, one message of a link,
      is worth a megabyte held blindly. So where text may cross (one person's devices; text
      given to everyone) the ask is "what do you hold near this", answered in text: once
      for a file and again as it grows, never once a byte. What is fetched is held, so text
      spreads to where it is asked for (step 4 with no one deciding it), and the same
      question to two holders of the same text gives the same pieces (step 5's receipt).
      Where text may not cross, a stranger's own, what followed is all that may: chances,
      with how long a run the holder knew at each place (a shelf's part tells both), mixed
      by a weight the asker learns, and when it writes a holder's byte stands where the
      holder is copying and has been right ("Use, not bits"). Two laptops first.
      Its first use, 2027-01-01 (`docs/loom.md`, "Asked of linked devices"): between a
      person's devices sharing already brings the text, so the ask stops at the device's own
      pool, which answers Studio with what the others hold nearest the code; nothing of what
      is being written crosses a link. A question sent over a link is needed once a device
      holds more than sharing carries (2 MB).
   4. **The spread.** Shards cross links rarest first, into the room each owner gives. No
      device is told what to hold; the library outlives any of them.
   5. **The receipt.** An answer is checked by another holder of the same shard, and a
      device's credit is the bits its answers saved, checked so. The colony's credit, which
      was forgeable (the audit of 2026-12-28), rests on this.
   6. **Nearness.** What exact runs miss (the same meaning in other words): each device's GPU
      holds vectors of its shards and answers what is near a question, through `/dev/gpu`
      grown to keep what it was given.
   7. **Asking in private.** Reading one's own text beside the library without saying what
      one reads: whole buckets fetched, or held here. Until then only public questions cross
      a stranger's link.
   8. **The node that is only a shelf** (item 5): an old machine with a large disk boots into
      it.
   9. **For people.** The Assistant and Studio answer by a small local model beside the
      colony's memory and say which texts they stood on; the open loom's one figure is the
      library's. Begun 2026-12-31, with no model at all (`docs/loom.md`, "The keys a memory
      spares"): Studio's code offers how the line being written goes on, by recall over the
      apps this device holds, faint after the caret, and Tab types it. Measured on programs
      it had not seen: a quarter of a person's keys spared and nineteen offers in twenty
      right holding the tape's programs; as Studio is built, with the tape's first 64 KB,
      22 keys in a hundred and 94 offers right. Since 2027-01-01 it reads a person's linked
      devices too, the nearest first (step 3). Next for it: the tape as the loom holds it.
   What a library may hold: text that is free to hold. The public domain, and what people
   gave on purpose (the tape's rule). Never a person's own files.

What was here before the plan, some of it built since:

- **The team** (above): two models repairing first, at no cloud cost; then escalation, the
  router and N models, the team in the tab, the crowd. The nightly model below now trains the
  helpers, judged by what the team solves.
- **The applang model, nightly.** Opus writes the suite toward two thousand tasks or more across
  the tiers (a fifth of the roots is held out, about half of those confirm, and the gate needs
  about 250 to 290 confirmation tasks to certify a gain of 5 points); baselines for today's GLM, Opus and the untuned Qwens; Opus's verified solutions train
  the Qwens (0.5B full, 3B LoRA), scored on the held-out families; then RL with `iq::grade` as
  the reward. A model ships only through the gate (Evolution, above); served first by
  `/api/ai`, then in the tab (WebGPU), then split across tabs. applang grows with it (real
  graphics, records, smooth motion), each change re-verifying the corpus and retraining; made
  apps that people keep join the data through a store.

- **R2, the kernel: a virtual computer in the tab.** wasm processes are the
  virtual CPU: each a module with fuel, memory limits and a capability
  table, run in a worker. WASI-style syscalls over the VFS (open, read,
  write, readdir, spawn), so existing programs compile to it. A console
  joins processes to a Terminal, cooked or raw (`/dev/consctl`), and
  `/dev/job` starts programs joined by pipes. OPFS keeps the VFS and the
  desktop across reloads. The virtual
  GPU is the draw protocol: processes send display lists, never a bitmap,
  and the one instanced renderer draws them, so a program can draw from
  another device just as well.
- **R3, AI.** An agent whose tools are the OS's capabilities (open apps,
  press widgets, type, keys, windows, files; then programs) and whose eyes
  are the UI tree (windows, titles, widget hits, labels and marks). Its first
  phase is built: the Assistant is the overlay; the host draws each window
  again into a recording list to read it (`host::agent`), the model sees it as
  text with refs (`assistant::look`; a text field named by its role, its
  placeholder said as one) and calls tools, and each call is an act
  done the way a person's pointer and keys go (uiwire `Act`, `Acted`). Some
  tools are its own, no act: it lists, reads and writes the person's files
  over its program's WASI filesystem, paths from the home (the `files`
  crate: never /dev nor its own `~/.assistant`, a read clipped to 16 KB,
  failures E0925 to E0928; the refusal is the file tools', and Files,
  Editor or a Terminal open to the person reach that folder as any other),
  and what no tool does it tells compusophy (`send_feedback`, an idea or a
  bug, marked `Assistant:`, through the page's outbox as the Feedback
  app's reports go). A call that sends a report or replaces what is kept
  (feedback always; a write over a file or outside the home), and an act
  that sends off the device or ends a program (a press of Feedback's Send
  or Ctrl+Enter there, of Studio's Send to compusophy, of Activity's End;
  the Loom's Give it, and its Share or Join turned on, or its letting
  loose while joined; Pool's Link, Share and Ask, by a press or by Enter
  in their fields),
  shows the person what would go (Feedback's report as its field holds
  it, and whether what is open goes too; the Loom's row that names the
  file; Pool's code, address or question; a field whole, the screen
  keeping 8,000 bytes of one, a report's most: where it has less than
  the field holds, the act is refused), the question under it naming
  what it does, and runs only on their yes to it, that call alone: yes
  words alone (`chats::yes`), never a question nor "I'm good", so an
  answer that asks for a change is none. Typing, a kind chosen or the
  other presses of those apps send nothing, and ask nothing. A yes to
  `ask_user` lets nothing through, and the calls the model made after the
  question wait until it has heard the answer. What another app saves or
  a Terminal runs the model is told to ask about first; no code holds it,
  but a Terminal it typed into runs no program that asks the AI
  (`Cx::driven`: no coding agent there past the person's yes).
  So the loop of growth: the Assistant meets what it cannot do, says so,
  asks its creator for the tool, and the tool ships. Cloud AI is free for
  every visitor: `api/ai.mjs`, a thin same-origin function, forwards
  chat-completions to the Vercel AI Gateway (GLM 5.3) with the project's
  own OIDC identity, so no key ever reaches the browser; bring-your-own-key
  can come back later. Every call returns a receipt: model, tokens, cost.
  Local models come too (below).
- **A computer that is only a node** (compusophy, 2026-12-21: "eventually would love to make a
  bootable x86 version of compusophyOS", an "EXTREMELY minimal OS" for computer clustering). A
  direction, nothing built:
  - An old machine, wiped, starts from a USB stick into the colony and does nothing else. The
    first two to try are idle ones with 4 and 8 GB of memory.
  - What it would run is written already: a colony's member, its memory and its exact check
    (`programs/circles`) ask nothing of an operating system, no clock, file, thread or chance but
    a seed; from `std` they need `Vec`, `String` and a square root. New problems keep to that.
  - The machine is then one loop: packets in, a slice of work, packets out. A find proves itself
    and fits one network packet (up to 80 circles), so it can be broadcast on the wire with no
    connection, order or receipt; a node repeats its best now and then for whoever missed it.
  - A likely road, to be tried on those machines: a UEFI program in Rust
    (`x86_64-unknown-uefi`), on the firmware's own network and cores, so with no driver of ours
    at first. A machine too old for UEFI needs another way in.
  - In a browser the links between devices carry the same finds by the same rule, so a booted
    node and a tab are members of one colony, given one bridge between the wire and the links.
  - The plan to build it, drawn 2026-12-24 by three designers and two judges for the loom's
    node rather than circles: `docs/node-os.md` (one UEFI application on the firmware's own
    drivers, a loom node and nothing else, tried first under QEMU). Not begun.
- **More evals.** The Assistant's desktop tasks on a headless desktop, graded by the state it
  leaves, and the Terminal agent's coding tasks, graded by tests it cannot see (designed in
  `evals/README.md`). Suite 3's headless desktop is also the cohort's (Evolution, above):
  personas give it its prompts.
- **R4, the OS as a fabric.** Apps load as separate wasm modules (a hello
  world under 10 KB), so the boot stays small while the OS grows. The OS
  runs as an app inside itself: the strictest test of confinement.
  Compute is shared between tabs and devices as sandboxed wasm jobs over
  WebRTC: deterministic, fuel-metered, verified by hash. The fine-tuning
  pipeline grows from verified programs (generate, check, run, keep): first
  for applang, then for models that emit opcodes instead of English.
- **Local models, from applang up.** A model in the tab loads on first use,
  is kept in OPFS and infers in a worker, on the CPU first and WebGPU later;
  never in the boot budget. The road: a tiny applang model; bigger ones on
  more verified data (the evals' generated programs: generate, check, keep;
  they sit JSON-escaped in `evals/replays/`, which lab does not read, so
  an export of the passing ones to a folder lab searches comes first);
  open small models fine-tuned; models over opcodes. The first step is built,
  in plain Rust: `tiny`, a decoder-only transformer (byte-level BPE, a
  backward pass written by hand and checked against finite differences,
  AdamW on 8 threads, a KV cache, a weights file ending in its hash), and
  `lab`, a dev tool that makes the corpus (each applang program in the repo
  that compiles, once, content-addressed: 102 found, a dozen of them real
  apps and the rest test snippets; 1,000 with variants: renames and, since
  the second run, near-copies with a line dropped or numbers changed,
  which add 268 of the 360 shapes; held out by shape;
  `programs/lab/data/manifest.tsv`, which a test holds to the repo), trains
  tiny on it, stopping once the held-out loss stops falling, and judges
  what it writes with applang's own checker and smoke test (`results.md`
  there), free and with decoding constrained by applang's lexer and by its
  parser. The evals' answer keys (`programs/makes/refs`) never join it: a
  model is measured on them, not trained on them. Measured 2026-10-05, each
  run on the corpus as it was then, the one `results.md` names (the first
  570 programs, the second and third 976, 100 found: a test of the smoke
  test and one of a paused `every` have each added a program and its 11
  variants since, in training, the same 130 held out; `lab train` and
  `measure` build the corpus from the repo, so they reproduce the third
  run at 1328b09), 990k parameters, 100
  programs prompted by 10 app headers. First run (600 steps of 8 x 1024
  tokens, 37 minutes on 8 threads): none of tiny's compiles, at any
  temperature; an 8-gram compiles 2, copies of corpus programs. Second
  run (the wider corpus; stopped at step 270, the rate still 70% of its
  peak) and third (the cosine planned over 300 steps, all run, 21
  minutes): still none of tiny's compiles, free or constrained.
  Free or under the lexer's rule its first error, nearly always the
  parser's E0101, comes 1 to 3% of the way through (the first run's 38%,
  and the second's first figures, took the compiler's first reported
  error, which puts a lexer error anywhere before an earlier parser one).
  Under the parser's rule nothing it writes has a syntax error, but it
  ends only 1 to 4 of 100 programs; the rest run to the 2,048-token cut,
  26 to 59 of them inside a block comment they opened and never closed.
  The 8-gram compiles 4 under every rule, the 3-gram 2 under the parser's:
  all copies. Held-out loss a byte: tiny at best 1.505 nats (third run;
  1.530 in the second, 1.501 in the first), a 3-gram 1.491 (1.479 in the
  first): tiny is no better than counting yet. The pipeline is the result;
  more verified data is what moves the number (each app added to the repo
  joins on `lab corpus`).

## Open questions

- **The Super key.** Browsers and operating systems take it (Windows opens
  Start; Win+arrows snap the browser). Keyboard Lock captures it in
  fullscreen; elsewhere Alt and Meta stand in.
- **Alt in a terminal.** The desktop's bindings take Alt+Space, Alt+Enter,
  Alt+Q, Alt+arrows and Alt+Backquote before a terminal sees them
  (readline's Alt+F still arrives). A way through for apps that want them
  waits on the Super key question.
- **The boot size** (aim 224 KB; a cap until 2026-10-08) pays for what must draw the
  first frame. With the canvas, the welcome, profiles and the PIN it held
  229,101 of 229,376 bytes; Settings and the Terminal's shell then became
  programs (2026-10-03), the kernel gaining consoles, jobs and pipes:
  225,896, about 3.4 KB of headroom. The Terminal itself became one
  (2026-10-04, about 12 KB), so folders fit: 219,359. Everything else should be a program,
  fetched when it first runs, at the cost of needing an isolated page.
