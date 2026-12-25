# NODE-OS: a computer that is only a node (plan, 2026-12-24)

The plan to build. It takes the plan the judges chose (`uefi`: one UEFI application that runs on
the firmware's own drivers), grafts in what both judges named from `kernel`, from `bridge` and
from themselves, fixes every error they found, and decides each point where they differ. Each
error was checked again: against the code at 61b90b8 (with this worktree's uncommitted
`Writer::each` and lab bins), against the built `dist/bin/loom.wasm`, and against the sources
listed in section 13. An engineer who reads only this file should be able to build v0 and v1 and
their tests, and know what comes after.

Nothing here has been built or run, and nothing was downloaded.

---

## 0. In short

- **The road.** `node.efi` is a Rust UEFI application: target `x86_64-unknown-uefi`, stable Rust,
  tier 2, `no_std` + `alloc`. It lives at `\EFI\BOOT\BOOTX64.EFI` on a FAT32 stick. It never calls
  `ExitBootServices`, so the firmware is its driver set: the console, the Simple Network Protocol
  (SNP), MP Services, the stick's files and the clock. Nothing goes on the stick that is not
  ours: no third-party loader, driver or environment. No driver or kernel of ours gets written
  until a measurement on a machine in hand forces one.
- **What runs.** The loom's open node, exactly as a tab runs it (`member::OPEN`, looks on, the
  page's seed learned in the pool's order), one per logical processor. A wiped machine holds no
  text of its own, so it runs no private node. Everything it keeps is public, and its figure is
  the open loom's figure.
- **One figure, checked.** The figure's only transcendental function is `log2`. A new crate,
  `programs/num`, ports exactly the log2 the tab's wasm links today: musl's Arm 2018 code on its
  non-FMA path. Its tables are inside `dist/bin/loom.wasm` (checked here, section 2). The loom
  calls `num::log2` in every build. Tabs' figures do not move, and native and bare figures then
  equal a tab's to the last bit.
  - Each core checks itself at boot against constants its build pins. Its first 26 tries throw
    no dice, so the check holds on every boot.
  - A core that disagrees refuses to join. That means a fault (rule 7), not a rounding
    difference: nothing requires devices to agree (`member.rs:93-95`).
- **How it joins.** Over UDP/IPv4 on the LAN:
  - members find each other by broadcast beacons;
  - a three-message hello opens a link;
  - each link is reliable and in order, and carries the pool's own public messages under the
    pool's own stranger rules;
  - each core-member has its own links.

  A bare node's link is therefore exactly what a tab's pool expects. The bridge to tabs is a
  person's tab plus a helper on that tab's own machine at a loopback address, and it translates
  and judges nothing. The tab's open node is the member that stands between the two colonies.
- **Order of work:**

  | step | what it delivers |
  |---|---|
  | v0 | the loom made ready, shipped to every tab first: the spend cache, `num::log2`, `no_std` |
  | v1 | the open node running bare: one core, no network, a census of the machine, the checks |
  | v2 | the wire: two machines, one colony |
  | v3 | every core |
  | v4 | the bridge to tabs |
  | v5 | running unattended |
  | v6 | the public tape on the wire |
  | v7 | only what a measurement forces |
  | v8 | the node as a direct WebRTC member |
- **What compusophy gives** (section 12):
  - two downloads: the UEFI Rust target and QEMU;
  - one stick;
  - the two machines' models, and one setup visit to each;
  - three decisions: a native bridge program that people run (new for the constitution), co as
    the bridge host, and the one fenced `unsafe` crate.

---

## 1. Where the plans and judges differed, decided

| question | decided | why (one line) |
|---|---|---|
| boot road | UEFI application on the firmware's drivers (`uefi`), not a kernel of ours (`kernel`) | DESIGN.md names this road, and nothing measured asks for our own paging, AP startup and NIC drivers before a node can run |
| the wire between bare nodes | reliable links under the pool's rules everywhere, with broadcast only for beacons (judge 1), not soft-state broadcast among bare nodes (judge 2's allowance) | one carrier: a bare node's link is then the very link a tab's pool expects, nothing translates, and one set of tests covers it |
| one sender per machine or per core | one per core-member (judge 2) | each link then carries at most a tab's 12 cards, stays under FLOOD (60 a second), and its 256 offers last as long as a tab's do |
| the firmware watchdog | re-armed on every pass to 120 s (configurable). Judge 1 said 60 s, judge 2 ten minutes | about twenty times the slowest single step expected (one try, or one seed text under emulation), and a hung machine is back within two minutes |
| third-party firmware helpers (OpenDuet, iPXE, vendor UNDI files) | none on the stick (judge 2, `kernel`) | rule 2, zero external dependencies; build-time tools never ship |
| hardware floats | only if v1's measurement demands them, and only by the stable windows-msvc route, never nightly (both judges) | the MSRV, 1.85, is a stable toolchain |
| bridge transport | a loopback helper (`uefi`, `bridge`, both judges), not HTTP served by the node on the LAN (`kernel`) | it works in Firefox (co's tab), needs no TCP or HTTP in the node, and the page posts only to loopback (DESIGN.md:788) |
| where the bridge helper lives | not `tools/` (judge 2: tools never ship). Proposed: `crates/bridge`, compusophy's call. Meanwhile the dev proof runs through a `tools/serve` route, `/api/wire` | a native program that people run is new to the constitution |
| messages | moved into a `no_std` crate, `programs/wire`, that the pool re-exports (judge 2, from `kernel`), not a copy held equal by a test | one encoding |
| wire first or cores first | the wire (v2), then every core (v3) (`uefi`) | membership is the point; extra cores multiply a member that already belongs |
| allocator | our own size-class allocator over one `AllocatePages` arena from v1 (both judges), not `AllocatePool` | there are millions of small allocations (tiny's `Ngram`); `AllocatePool` adds headers and raises TPL, and APs may not call it |
| private node | none: the bare node drives the open node directly (`uefi`, both judges), not through `member::answer` (`bridge`) | a private node would hold the same public text, costing half the tries and twice the memory for nothing |
| applang-syntax | stays `std`; writing (`member::wrote`, `write.rs`) becomes `std`-only (`uefi`'s option) | the bare node does not write, and applang-lex/-syntax are shared by the language runtime and Studio |
| tiny's float functions | std's on std builds, num's only without std; `log2` comes from num in every build (both judges) | tabs keep wasm's own sqrt in training, and the figure needs one log2 |
| config file in v1 | yes, read-only (judge 2, from `bridge`); a result file is written only on real machines | tests can drive a run and power off; QEMU's `vvfat` writes are unreliable, so QEMU tests read the serial log |
| out-of-memory test | a config flag, `heap 32` (a 32 MB arena), not QEMU's `-m 1G` (`bridge`) | a node peaks near 80 MB, so a 1 GB guest never runs out |
| watchdog proof in QEMU | a 20 s watchdog: dead at about 30 s when re-arming stops, alive at 60 s when it continues, both on the PC in under a minute. Judge 1 wanted 10 minutes of QEMU on the laptop | it shows the same mechanism, the PC stays brief, co stays free, and the hour on real hardware covers the rest |
| dice and wire ids | per-boot entropy (TSC, plus RDRAND where present), never a MAC (judge 2, from `kernel`). A test config can fix them. From v5, a random id is kept on the stick | the `uefi` plan's boot counter did not exist until v5, and a MAC is a lifelong tracking id |
| Framework MP protocol (pre-PI firmware) | supported only if a machine's census shows it | no code before a machine needs it |
| our own AP startup | only on the kernel road, after `ExitBootServices` (judge 1's warning on `bridge`) | taking cores from the firmware's MP driver while boot services are live races it |
| long runs | on the two old machines. QEMU on the PC runs 2 minutes at most, and co hosts the bridge only (both judges, standing rules) | the PC only verifies; co is let loose in the public loom with a core busy |

---

## 2. Errors in the plans, checked and fixed

**All three plans**

- **Bit-identity was treated as a requirement.**
  - Checked: `member.rs:93-95` says devices whose floats round apart "may keep different cards,
    and nothing needs them to agree".
  - Fixed: equality is a check, of the port and of the machine. The boot check refuses only when
    a machine disagrees with its own build.
- **"Maker name up to 40 bytes" is wrong.**
  - Checked: `card.rs:84` keeps 40 characters, up to 160 bytes of UTF-8 (cut at 255). A look
    card can therefore reach 585 bytes, and strangers refuse anything over `PUBLIC` = 512 bytes
    (`pool/src/loom.rs:70`).
  - Fixed: a bare node's maker name is short ASCII (20 characters), so its look cards stay at or
    under 445 bytes.
- **Missing:** a thermal guard, and the watchdog as a hang detector.
  - Fixed: the watchdog is re-armed from v1; temperatures are read from v3 and acted on from v5.
- **Loom work is in flight.**
  - Checked: this worktree holds the uncommitted `Writer::each` and `lab` bins
    (`strong.rs`, `held.rs`). Separately, the weave plan (`target/tmp/labx/SHIP.md`) brings its own
    `ln`, `exp` and `log2` and leaves the keep rule on std `log2`.
  - Fixed: v0 lands after those. Every float function on the figure's path goes through
    `programs/num`. The weave's keep rule then uses `num::log2`, which ends SHIP.md's "native and
    wasm may part at an exact tie".

**`uefi`, the winner**

1. **Its wire rules contradict themselves**: an offer every 30 s, yet "each card sent once per
   link".
   - Checked in `pool/src/loom.rs`:
     - every `Have` from a public link counts against `OFFERS` = 256 for the link's whole life
       (`:531-537`), reset only at unlink (`:707`);
     - each name is offered once per link (`told`, `:749`);
     - each card is handed once (`handed`, `:576-579`);
     - a stalled fetch is dropped after `STALL` = 20 s (`:78`).
   - Fixed: nothing is re-offered, links are reliable, and the pool's rules apply on every link.
2. **One sender id per machine** sends 12 cards times N cores on one link, which bursts past
   `FLOOD` = 60 (`hub/public.rs:50`).
   - Fixed: one endpoint per core-member.
3. **Where LAN links sit among the tab's three stranger slots** (`MOST`, `hub/public.rs:43`) was
   never said.
   - Fixed: they are counted apart (`Peer::wire`) and have their own maximum.
4. **"45 MB a node" leaves out the candidate look's counts during a try.**
   - The counts table holds up to 400,000 sights: 2^20 places × 24 bytes = 25 MB, and about
     38 MB during its last doubling.
   - Fixed: budget about 80 MB peak per node.
5. **WebRTC in "tens of thousands of lines"** is likely high; the other plans estimate 8-15k.
   - Fixed in v8.
6. **It lists a nightly build-std route**, and its msvc route omits a likely
   `__CxxFrameHandler3` stub.
   - Fixed: stable msvc only, with the stub on the symbol list.
7. **It plans hours of QEMU, and soaks of 24-72 h, on co.**
   - Fixed: soaks run on the old machines, and the power-cut test is a native crash-injection
     test.
8. **"`lan` joins DETERMINISTIC_CRATES" does nothing.**
   - Checked: `caps.sh` gate 4 runs `[ -d "crates/$c" ] || continue`, so a crate under
     `programs/` is silently skipped.
   - Fixed: the packet code goes in `crates/net` and is added to the gate.
9. **`tools/wire` would ship to people**, but CLAUDE.md says tools never ship and the only server
   code is `api/`.
   - Fixed: this is compusophy's call (section 12). The proposed home is `crates/bridge`, and
     development meanwhile goes through `tools/serve`.
10. **OpenDuetPkg and iPXE on the stick** break rule 2.
    - Fixed: dropped.
11. **"A gift is one Part"** is wrong.
    - Checked: gifts travel as `Gave`/`Take`/`Gift`, kinds 26-28 (`msg.rs:239-241`).
    - Fixed.
12. **An allocator over `AllocatePool`** means millions of firmware calls, each raising TPL and
    adding a pool header.
    - Fixed: our own allocator.
13. **Dice seeded from a boot counter** that only exists from v5.
    - Fixed: seeded from per-boot entropy.
14. **Everything is broadcast**, from 0.0.0.0, and a gift goes as six IPv4 fragments.
    - Fixed: links are unicast; there are no IP fragments (the link layer segments messages); the
      node takes a DHCP or link-local address and answers ARP.

**`kernel`**, only where its parts are grafted

1. **It runs its two VMs on a QEMU multicast netdev**, which fails to bind on Windows hosts.
   - Fixed: a point-to-point `-netdev socket,udp=...,localaddr=...` tunnel.
2. **It sends gifts as parts of 1,200 bytes.**
   - Checked: the pool takes a part only if it is `PART` (48 KB) or the rest (`Fetch::part`).
   - Fixed: a `Gift` is one message, and the link layer cuts it into segments.
3. **30 s `Have` beacons on a tab's link** use up `OFFERS` in about ten minutes.
   - Fixed as in `uefi` error 1.
4. **It has no path remapping or home-path scan** for the image.
   - Fixed in `build-metal.sh`.
5. **"SMIs from USB legacy emulation cannot be stopped"** is wrong: the EHCI/xHCI BIOS-to-OS
   handoff stops them. Not needed on this road, which keeps boot services.
6. **Its v1 exits boot services**, so no packet can move until it has drivers of its own.
   - Fixed: the firmware's SNP is kept.

**`bridge`**

1. **"The tab's log2 depends on link order"** is wrong.
   - Checked here by a byte search of `dist/bin/loom.wasm`, which holds musl's Arm tables:
     - `tab[0].invc` 0x1.724286bb1acf8p+0 (bytes `F8 AC B1 6B 28 24 F7 3F`);
     - `poly1[0]` -0x1.71547652b82fep-1;
     - the non-FMA `tab2[0].chi` 0x1.6200012b90a8ep-1.
   - It does not hold FreeBSD's `Lg1` 0x3FE5555555555593.
   - Fixed: an exact port, tested for bit equality rather than "within 1 ulp".
2. **"An https page may not fetch a LAN address"** is out of date.
   - Chrome 142's Local Network Access treats private IP literals as exempt from mixed-content
     checks, after the person's permission.
   - Loopback counts as a trustworthy origin, so it is not mixed content either; DESIGN.md
     already relies on this for model sharing.
3. **"`pool::Pool` unchanged on the bare machine"** does not hold.
   - The pool pulls in `coder` (`model.rs` uses `coder::json`), `circles` and `uiwire`.
   - Fixed: only the messages, the limits and `Fetch` move to `programs/wire`. The bare carrier
     implements the strangers' side with them and is tested against the real pool.
4. **`member::answer` runs a private node as well.**
   - Fixed: the bare node drives the open node directly.
5. **"The TSC runs at a constant rate from Nehalem"** is wrong: it has been constant since
   Core/Core 2, and Nehalem made it invariant.
   - Fixed.
6. **"A method card is under 100 bytes"**: it can reach about 129 bytes with a 40-character ASCII
   maker name.
   - Fixed.
7. **Hardware floats only via nightly.**
   - Fixed: the stable msvc route.
8. **fmath on every build** would change tabs' training numerics.
   - Fixed: std's functions stay on std builds.
9. **Starting APs by INIT-SIPI while boot services are live.**
   - Fixed: only on the kernel road.
10. **K = 8 links per member** must not count the in-memory links to sibling cores.
    - Fixed.
11. **No Origin or Host check** on its loopback bridge.
    - Fixed (section 5.4).
12. **No boot self-check**, so a machine could produce a wrong-but-clean figure.
    - Fixed.
13. **10 minutes of QEMU on the PC.**
    - Fixed: the 20 s watchdog test instead.
14. **A new top-level `boot/` directory.**
    - Not used: the code goes in `crates/` and `programs/`.

---

## 3. The boot road

### 3.1 What it is

**The image.** `crates/efi` is a binary-only crate. Its bin, `node`, builds `node.efi` for
`x86_64-unknown-uefi`:
- rustup has shipped prebuilt `core` and `alloc` for this target since 1.67;
- `std` on this target is incomplete, so the crate is `#![no_std]` + `alloc`;
- the file is copied to `\EFI\BOOT\BOOTX64.EFI` on a FAT32 stick, the removable-media path every
  UEFI firmware tries.

**The target's floats.**
- The target is soft-float on purpose: features `-mmx,-sse,+soft-float`, with
  `RustcAbi::Softfloat`. Its spec's comment says firmware often leaves SSE uninitialized.
- So every f32/f64 operation is a call into compiler-builtins. Those calls are IEEE-exact, only
  slower.
- No FPU state is needed on any core.

**Boot services are kept.** `ExitBootServices` would take SNP, MP Services, the console and the
files with it.

### 3.2 What it keeps of the firmware

- **Entry.**
  - `efi_main` in `crates/efi`, the only `#[unsafe(no_mangle)]` in the repository.
  - It first calls `SetWatchdogTimer(120, 0x10000, 0, null)`. The code is above the firmware's
    reserved 0x0000-0xFFFF.
  - The boot manager arms a 5-minute watchdog before any boot option. Expiry resets the machine,
    and an image may reset or disable the timer (UEFI 2.10, 7.5.1).
  - The loop re-arms it between any two pieces of work: each seed text, each try, each
    once-a-second redraw. It is never set to 0, so a hung node resets itself. Accuracy is ±1 s.
- **Stack.**
  - The firmware guarantees 128 KiB.
  - `efi` switches to a 1 MiB stack of our own, taken from the arena, with a canary word at its
    bottom that the loop checks on each pass. A spoiled canary is error E1005.
- **Console.**
  - Simple Text Output. `QueryMode` gives columns and rows.
  - Fixed rows are redrawn at most once a second with `SetCursorPosition`; nothing scrolls, since
    console output on real firmware can be slow.
  - Machine-readable lines (`NODE ...`, section 6.2) are printed whole on one log row.
  - OVMF mirrors ConOut to the serial port, and the QEMU check reads it after stripping ANSI
    escapes.
- **Memory.**
  - `GetMemoryMap`, then one `AllocatePages` arena (`EfiLoaderData`): in v1, half the largest
    free run, at most 1 GiB and at least 256 MiB, or `heap <MB>` from the config.
  - The allocator's metadata lives in pages apart from the arena.
  - Network buffers (v2) come from pages below 4 GiB, for 32-bit DMA engines behind some UNDI
    drivers.
  - After start, nothing is taken from `AllocatePool` except the firmware's own buffers (the
    memory map, handle lists).
- **Files.** Through LoadedImage → DeviceHandle → SimpleFileSystem:
  - `\compusophy\node.cfg`, read, at most 4 KB;
  - `\compusophy\result.txt`, written on stop when the config says `result 1`;
  - the keep files from v5.
- **Clock.**
  - `rdtsc`, calibrated against `Stall(100 000)`. `Stall` spins at least that many microseconds,
    without yielding the processor.
  - `GetTime` once a minute as a cross-check. No timer events of ours.
  - The TSC is constant since Core 2 and invariant since Nehalem. The node never idles into deep
    C-states, so even a Core 2's TSC is good enough for ~0.1% timing.
- **Network** (a read-only census in v1; used from v2).
  - First `ConnectController(handle, null, null, recursive)` on every handle: fast-boot firmware
    connects only the boot device. Config `connect 0` skips this.
  - Then `LocateHandleBuffer(SNP)`.
  - v2 opens the NIC's SNP with `EFI_OPEN_PROTOCOL_EXCLUSIVE`. That disconnects the firmware's
    network stack (MNP and above), which otherwise polls SNP in the background and races us for
    frames; GRUB's efinet does the same.
  - If the exclusive open is refused, or the config says `snp shared` (some proprietary firmware
    is reported to hang on it), the node uses a non-exclusive open and accepts MNP's polling.
  - Then: Start/Initialize; receive filters for unicast and broadcast only; Transmit from a ring
    of buffers below 4 GiB, reclaimed with `GetStatus`; Receive polled on each pass.
- **Cores** (a read-only census in v1; used from v3).
  - `LocateProtocol` for PI MP Services, GUID 3fdda605-a76e-4f46-ad29-12f4531b3d08, then
    `GetNumberOfProcessors`.
  - v1 makes one non-blocking `StartupThisAP` of a no-op, with a 1 s timeout, to learn whether
    non-blocking mode is refused. The PI spec says a non-blocking request after ReadyToBoot
    returns `EFI_UNSUPPORTED`; EDK2's DXE MpLib does not enforce that.
  - APs may not call EFI services.
  - On a timeout, the spec says the procedure "on the failed APs is terminated" and those APs are
    free again. v3 relies on that for hung cores.
- **CPU facts.** CPUID gives:
  - the vendor and brand string;
  - SSE2, SSE4.2, AVX, AVX2;
  - RDRAND (leaf 1, ECX bit 30);
  - invariant TSC (leaf 0x80000007, EDX bit 8);
  - the digital thermal sensor (leaf 6, EAX bit 0), read from v3.

  All of these go through `efi`'s fenced wrappers.
- **Panic.** On the BSP:
  - the message is formatted into a static 512-byte buffer, never the heap, so an out-of-memory
    panic still prints;
  - it is shown, then `Stall` for 10 s, then `ResetSystem(EfiResetCold)`.

  For APs, see v3. Out of memory is E1004.
- **Stop.** `ResetSystem(EfiResetShutdown)` when the config says `stop <tries>`. QEMU then exits.

### 3.3 What a 2009-2015 office PC offers

| years | CPU | firmware | onboard NIC | notes |
|---|---|---|---|---|
| 2008-2010 | Core 2, 2-4 cores; constant TSC that is not invariant; no RDRAND; xAPIC | mostly legacy BIOS (Dell OptiPlex 760 is BIOS-only, and the 780 is by most accounts) | Intel 82567LM / 82578DM; Realtek RTL8111 | may be too old for UEFI (3.6) |
| 2011-2012 | Sandy/Ivy Bridge, 2-4 cores, 4-8 threads; invariant TSC; RDRAND from Ivy Bridge | UEFI 2.3.x with a legacy mode (CSM): choose UEFI boot (the OptiPlex 790 has UEFI without Secure Boot) | Intel 82579LM (OptiPlex 790, 7010) | the UEFI network stack is often a setup switch, off by default |
| late 2012-2015 | Ivy Bridge, Haswell, Skylake | UEFI 2.3.1+, Secure Boot on by default (Windows 8 era); x86 Windows 8 logo PCs must let the person turn it off | Intel I217-LM / I218-LM (OptiPlex 9020, HP 800 G1), I219-LM | |

**Common to all of them:**
- 4-8 GB of DDR2/DDR3, and boot from USB 2.0/3.0 off FAT32;
- every one has SSE2, but this road does not use it until v7;
- Intel e1000e-family NICs usually carry a UEFI UNDI driver in firmware once UEFI exists, often
  loaded only when the network-stack (or PXE) option is on;
- a few boards carry Broadcom NICs. A used Intel PCIe card whose option ROM has a UEFI driver
  fixes that in hardware.

The v1 census says what each machine actually has, before any code is written for it.

### 3.4 Setup, once per machine (compusophy's hands)

Setup menus differ by vendor. I will look up the exact steps for each model rather than guess.

- **UEFI boot:** the legacy mode (CSM) off, or the stick's "UEFI:" entry chosen.
- **Secure Boot off:** the image is unsigned.
- **The UEFI network stack on**, from v2, where the setup has such a switch.
- **The stick first** in the boot order, or chosen from the one-time boot menu.
- **Power on after AC loss**, from v5.

### 3.5 When a driver is forced

Each case starts from a census line on a machine in hand. The fixes stay inside the UEFI app,
except the kernel road.

- **A NIC with no SNP,** even with the network stack on and after `ConnectController`:
  - first the cheapest fix, an Intel PCIe NIC whose option ROM has a UEFI driver;
  - then our first driver for that one chip (e1000e or r8169): polled, and reached through
    `EFI_PCI_IO_PROTOCOL` (BARs, DMA through `AllocateBuffer`/`Map`) behind the same "frames in,
    frames out" device boundary.
- **Soft floats still a large share of a try after the spend cache:** hardware floats by the
  stable msvc route (v7).
- **MP Services missing, Framework-only, or wasting a large share of cores in blocking slices:**
  - Framework-only gets the Framework protocol;
  - otherwise that machine waits for the kernel road.
- **Measured firmware interference:** timer or SMM jitter, memory held, an MNP that cannot be
  stopped. This leads to the kernel road.

**The kernel road** (v7, only if forced): `ExitBootServices`, keeping the memory map and the
firmware's identity map. It adds:
- our own polled drivers behind the same boundary (virtio-net for QEMU, e1000/e1000e, r8169);
- our own AP startup (INIT-SIPI-SIPI);
- the chipset's TCO watchdog.

`crates/metal` is target-independent and runs on it unchanged.

### 3.6 Machines too old for UEFI

- **How they show up:** the stick will not boot in UEFI mode, or the setup offers no UEFI. No
  census is possible, so compusophy says the model and I look it up.
- **Not done:** no third-party UEFI environment (OpenDuet) on the stick.
- **Later, on the kernel road:**
  - a BIOS stage of our own: MBR, then 16/32-bit code into long mode with E820, entering the
    same kernel;
  - or PXE recruiting: a booted node answers proxyDHCP + TFTP for the BIOS PXE ROMs on its LAN.
- **If either idle machine is BIOS-only,** the kernel road moves ahead of v3 for it.

---

## 4. What runs

### 4.1 The open node, one per logical processor

- **Construction.** `loom::member::open(seed, who)` returns
  `Node::new(who, OPEN, apart(seed), 1)` with looks on. It is the same constructor
  `member::answer` uses for a tab's open node: 12 cards, 5,000 judged bytes, no networks.
- **The seed.** The node is fed `loom::tape::seed_texts(SEED)`:
  - split at `"\n\f\n"`;
  - empty texts dropped;
  - a text whose SHA-256 was seen before dropped;
  - file order kept.

  That is what the pool's `Loom::seeded`, `hold` and `feed` give a tab's open node.
  `learn_public` is called on each text.
- **Tries.** It tries forever, the way a joined tab's open node does: the 10 known methods, then
  the 16 FOUND looks (none of the 26 throws dice), then its own dice.
- **What it hears.** It hears strangers' cards (`hear`) and gifts (`take_all`), as a tab's open
  node does from `o` and `g` words. It hears at most one stranger's card per try of its own, so
  strangers take at most half its tries, as in a tab (one `o` a line).
- **Its maker name** is `"{id:08x} booted node"`: 20 ASCII characters, from the member's id.
- **Siblings.** There is one node per logical processor from v3. Siblings share through
  in-memory links by the same carrier (5.2).

### 4.2 What it needs of std, and how it gets it

- **From `alloc`:** `Vec`, `String`, `format!`, `BTreeMap`/`BTreeSet`/`VecDeque`.
- **From `core`:** `fmt`, `str`, `iter`, `mem`, `slice`, `char`, and the f64 methods
  `max`/`min`/`abs`/`total_cmp`. All four are in core at 1.85 (checked in the 1.85.0 core docs;
  `sqrt`, `log2`, `powf` and `round` are not).
- **Not used:** no clock, file, thread, randomness (the node takes a seed) or hashed collection
  anywhere in the open node's graph. tiny's threads exist only in training, behind `std`; one
  thread gives the same bits by tiny's own rule.
- **Float functions:**
  - the figure: `log2` alone, from num in every build;
  - writing (`powf`): std-only;
  - tiny's networks (sqrt, exp, ln, tanh, cos, powf, powi): std's on std builds, num's without.
    The open node has no networks (`OPEN.most` = 0), so these only have to compile and be
    correct.
- **A `#[global_allocator]`.** Its bookkeeping is safe and lives in `metal::heap`; a thin
  `GlobalAlloc` shim lives in `efi::heap`.
  - Size classes from 16 B to 32 KiB sit in 64 KiB spans, one bitmap per span.
  - Runs of spans from a buddy allocator serve anything larger: the counts tables, `Vec`
    doubling.
  - All bookkeeping is indices in a metadata region apart from the arena. It never holds a
    `&mut` to memory it has handed out.
  - On running out it returns null. Stable `no_std` then panics, which shows E1004.

### 4.3 The figure, to the last bit

**The figure's path:**
- f32 work (`Counts::chance`, plain counts read as f32);
- f64 work (`Ngram::prob`, the mix);
- int/float conversions and comparisons;
- `log2`, at three places: `mix.rs:49`; `node.rs:188` (the stretches, which decide gifts); and
  `write.rs:161` (writing).

**Basic operations are identical everywhere.** IEEE round-to-nearest-even holds in wasm, in SSE2
and in compiler-builtins' soft-float routines. Rust never fuses `a*b+c` or reorders a sum.

**log2 is not identical today:**
- the tab links wasi-libc's musl log2 (Arm 2018, non-FMA path, under 0.55 ULP), verified in the
  built wasm (section 2);
- the UEFI target would get compiler-builtins' FreeBSD `e_log2`;
- Windows natives get the UCRT's;
- glibc may pick an FMA variant.

**The port.** `programs/num` ports the Arm code exactly:
- the 64-entry `tab` and `tab2`, `poly` (6 coefficients) and `poly1` (10), and `invln2hi`/`lo`;
- the near-1 path for `x` in (1 − 0x1.5b51p-5, 1 + 0x1.6ab2p-5);
- the non-FMA hi/lo split (`rhi` is `r` with its low 32 bits cleared);
- C's evaluation order, written with explicit parentheses;
- the special cases: 0 gives −inf, negatives and NaN give NaN, +inf gives +inf, and subnormals
  are scaled by 2^52.

**The switch.** Every build calls `num::log2`. The switch is gated on `loom check` in a browser
tab reporting 0 differences (section 10). Tabs' figures do not move; native lab figures move in
their last bits and then equal the tab's.

**Order matters.**
- The mix adds cards in the order they were kept. Equal to the last bit means the same seed text
  in the same order and the same tries.
- A figure that depends only on the set of cards is the weave's (SHIP.md orders cards by name),
  or a later loom change.

**The boot check, on every core at its node's start:**

| check | pinned constant | failure code |
|---|---|---|
| `loom::bench::check()`, a hash over fixed inputs: `num::log2` of 4,096 inputs across every exponent and near 1; `mix::bits` over three fixed sets of chances; f32/f64/int conversions; the f32 division `Counts::chance` makes | `loom::bench::CHECK` | E1001 |
| the counts-alone bits after the seed | `COUNTS` | E1002 |
| the figure after the 26 dice-free tries | `AT26` | E1003 |

All three constants are pinned by the native test. A core that fails says so on screen and joins
nothing. The codes are a fresh range; E1xxx is unused in the repository, checked.

### 4.4 Memory

| what | size |
|---|---|
| the open node with the seed counted | ~20 MB |
| twelve looks' counts | ~25 MB |
| a candidate look's counts during a try | up to 25 MB (400,000 sights: 2^20 places × 24 bytes), ~38 MB during its last doubling |
| **peak per node** | **~80 MB** |
| a full tape (v6) | counts grow by up to about two thirds |

- **Per core:** a 128 MB arena (v3: min(free ÷ (cores + 1), 512 MB)). The BSP's arena holds the
  NIC rings, carriers and tape.
- **Eight logical CPUs:** about 1 GB, which fits in 4 GB with room. Activity's lesson: stay far
  from the limit.

### 4.5 Text

- **The seed** is built in: `include_bytes!` of `web/tape/seed.txt` (399,503 bytes, 219 texts) at
  the commit the site serves. Its SHA-256 shows on screen and in the build log.
- **The tape** (v6) is 256 KB and at most 192 gifts, in RAM; on the stick from v5.

### 4.6 Speed

**What a try costs.** A try is:
- counting a look over the learned text (integer work);
- the look interpreter (integer work);
- chances over the judged text (f32);
- the mix (f64 plus log2).

Today a rejected try computes the mix 2 + K (+1) times (`node.rs:460-470`): before, K "weighed
twice", added, swapped. At K = 12 that is about 15 mixes, each over 13-14 cards × 5,000 bytes.
About 99% of tries are rejected (75 kept of 7,032: docs/loom.md).

**The spend cache (v0).**
- `before` and `twice` depend only on the kept set and the judged text, so they are cached.
- A rejected try then computes 1 mix, or 2 if its parent is kept (dice children usually do have
  a kept parent).
- The over-limit loop computes each card's absence once, instead of twice at every comparison.
- The float work drops about sevenfold on every device, and soft floats become a small share.

**v1 measures** tries a second, bare against native on a comparable CPU, with and without the
cache.

**Optional, pure, measured:** tiny's `Ngram::key` allocates a `Vec` for each context at each byte.
Hashing in place gives the same key without allocating; it speeds every tab's counting and spares
the allocator.

---

## 5. How it joins the colony

### 5.1 The LAN

**Transport.** UDP/IPv4 on one port, 47800 (configurable, never 8080/8081/8090/8091). Any OS
speaks it without privileges, so the bridge helper stays plain `std::net`.

**Address.**
- DHCP (discover, offer, request, ack; renewal at T1) when a server answers within 10 s.
- Otherwise IPv4 link-local, 169.254.1.0-169.254.254.255 (RFC 3927: probe, announce, defend), so
  a bare switch of booted machines works.
- All the members of one machine share its address.

**ARP.**
- The node answers requests for its address.
- It keeps a cache of 64 aged entries, learned from ARP and from frames heard.
- It sends a request only when a peer's MAC is unknown.

**No IP fragments, ever.** A UDP payload is at most 1,472 bytes on a 1,500-byte MTU.

**Beacon.**
- One per machine, broadcast every 5 s ± 1 s (dice).
- It carries the machine's id (per boot) and, for each member, its id and room (how many more
  wire links it takes).

**Hello,** between two members:
1. `hi` carries nonce a.
2. `back` carries nonce b and echoes a.
3. `ok` echoes b.
- A forged source address never makes a link.
- Nothing larger than its request is sent before `ok`, so the node amplifies nothing.
- At most 16 hellos are half-open (the oldest is dropped), and at most 4 hellos a second come
  from one address.

**Links.**
- Data travels in segments: a sequence number, a cumulative ack, a last-of-message flag, and a
  payload of at most 1,400 bytes.
- The window is 16 segments. The retransmit timeout starts at 250 ms and doubles up to 4 s.
- One message of at most 9 KB is reassembled per link at a time. The largest public message is
  8,254 bytes, a `Gift` carrying an 8,237-byte gift; anything larger closes the link.
- A link silent for 15 s closes, matching the pool's own rule.
- Twin links (both sides said `hi`): the one the larger id began stays, as `public.rs` drops
  twins.

**Who links to whom.**
- A member with room says `hi` to a member whose beacon shows room. It picks by its own dice among
  members it is not linked to and that are not on its own machine. No one assigns anything.
- `K` = 8 wire links per member. In-memory links to siblings are not counted.

**Recycling.** A member closes a link after offering 250 names on it, because the pool ignores
offers past 256 for a link's whole life. The link then forms again, and each side re-offers its
current cards once (names already met are not fetched again).

**The datagram:**

| field | bytes | content |
|---|---|---|
| magic | 4 | `CHW1` |
| kind | 1 | 1 beacon, 2 hi, 3 back, 4 ok, 5 data, 6 bye |
| from | 8 | member id (machine id in a beacon) |
| to | 8 | member id (0 in a beacon) |
| beacon | 1 + 9n | n, then each member's id and room |
| hi / back / ok | 8 / 16 / 8 | nonces |
| data | 4 + 4 + 1 + 1 + ≤ 1,400 | seq, ack, flags (bit 0 = last of a message), window, payload |

### 5.2 The carrier: the pool's rules, the strangers' side

The pool's constants and `Fetch` move to `programs/wire` unchanged (the pool re-exports them).
The bare carrier uses them:

- **Liveness.** A `Ping` every 2 s on each link, and a `Pong` to each `Ping`. The pool unlinks a
  peer after 15 s of silence.
- **Offers.**
  - It sends a `Have` for each card the member's open node keeps (at most 512 bytes), each name
    once per link (`told`).
  - New names go out at most every `TELL` = 30 s. Nothing is offered twice.
- **A `Have` from a link:**
  - it counts against `OFFERS` = 256 for the link's life;
  - it is queued if the name is not yet met and the card is at most `PUBLIC` = 512 bytes;
  - it is asked for (`Get`) once the link is sending nothing else and there is room. Room is
    `STRANGERS` = 16 waiting cards, shared by the links, and `Fetch` handles the queueing.
- **A `Get`:** answered with one `Part`, and only for a card that was told to that link and not
  yet handed to it.
- **A `Part`:** goes through `Fetch::part`, where a part is `PART` (48 KB) or the rest. Whole, and
  hashing to its name, the card is marked met and the open node hears it.
- **Flood.** More than 60 messages in a second on one link closes it (`FLOOD`).
- **Gifts (v6).** `Gave`/`Take`/`Gift` under the tape's limits:
  - at most `TAPE` = 256 KB and `KEPT` = 192 gifts kept, each for at least `STAY` = 10 min;
  - at most `TASTING` = 4 waiting or on their way;
  - at most `GIVES` = 48 asked of one link and `ASKED` = 96 of all links in 10 minutes;
  - at most `SENT` = 1 MB sent in 10 minutes;
  - `TOLD` = 2 gifts told per `TELL`.
- **What crosses.** Only `Msg::public()` kinds. Anything else from a link is dropped and counted,
  as the hub drops it.
- **Conformance.** A host test connects metal's carrier to a real `pool::Pool` (a
  dev-dependency) through an in-memory wire. It then runs the pool's own stranger scenarios
  across it.

### 5.3 What a stranger on the LAN can send, and why it is safe

- **Frames.**
  - Every field is parsed in bounded safe Rust with coded failures (`crates/net`), and fuzzed.
  - Unknown or malformed input is dropped.
  - ARP and hello state are bounded.
- **Messages.**
  - Only public kinds pass.
  - The per-link and global limits above apply: 60 a second, 256 offers, 16 waiting cards,
    512-byte cards, and the tape's shares.
  - Addresses can be spoofed on a LAN, so the caps are also global: at most 64 peers tracked,
    and a bounded number of frames read per pass.
- **Cards.**
  - A card must hash to its name.
  - It must read as a method or a look: `Card::read` with `most` = 0, so never a network, and
    never lent counts.
  - A look always ends: no loop, no memory but twelve registers, at most 160 small steps a byte.
  - The node keeps a card only if its mix then reads the judged text in at least 0.2% fewer
    bits, and in fewer than any kept card weighed twice would.
  - The worst a stranger can do is burn its share of tries and get a card refused.
- **Gifts** must pass the gift rule: every stretch at most 1.6× the held-out text's bits per
  byte; one gift may move it by at most 0.3 bits per byte; all gifts together by at most a tenth.
  The tape turns over no faster than 256 KB in ten minutes.
- **Nothing to steal.** The machine holds only public text and public cards, and no credentials.
- **What is left** is what is left for any LAN host: a flood, or ARP/DHCP forgery, can deny
  service. Memory and time stay bounded, and each member's dice go on.

### 5.4 The bridge to tabs (v4)

**Why a bridge.** A page cannot take packets:
- Chrome's Direct Sockets are for Isolated Web Apps only;
- WebTransport needs an HTTP/3 server with a certificate;
- WebRTC on the node is v8.

**The helper.** A small `std` program on a machine that has both the LAN and the person's
browser: co, or the PC for development. It is one endpoint on the wire (beacons, hellos, links,
the same `crates/net`). Toward its own tab it answers HTTP on 127.0.0.1:47801:
- `POST /wire/listen` streams event lines and stays open up to 25 s, then the tab posts again:
  - `L <link>`: a link opened;
  - `D <link> <hex msg>`: a message came;
  - `U <link>`: a link closed.
- `POST /wire/send` carries the tab's batches: `S <link> <hex msg>` to send, `C <link>` to close.

**Its guards:**
- It answers only a request whose `Origin` is on its list (`https://compusophy.com`,
  `http://localhost:8080`) and whose `Host` is its own loopback address, which also guards
  against DNS rebinding.
- Replies carry `Access-Control-Allow-Origin` for that origin. The posts are `text/plain`, a CORS
  simple request, which COEP allows as it allows the llama-server posts.
- It forwards only `Msg::public()` kinds, both ways.
- Its queues are bounded (256 messages a link, 4 MB in all). It serves one tab at a time: the
  newest listen wins. It holds no colony state.

**The tab:**
- **Posting.**
  - A new pool `Act::Wire` posts to the bridge URL. The boot already streams a post's body to
    the pool as PART frames (`hub.rs`, `to_pool::PART`), so the page needs no change, only the
    lazily fetched pool.
  - The URL is loopback only (127.0.0.1, [::1], localhost; anything else refused). It defaults to
    `http://127.0.0.1:47801` and is kept in the profile like the shared model's URL.
- **Links.**
  - Each helper link becomes a fresh hub link number, never reused, in `public.ever` and
    `public.links`. So `crosses()` lets through only public kinds, and `FLOOD` applies.
  - The peer is marked `public` and `wire`. `strangers()` counts `public && !wire`, so the three
    internet strangers keep their slots; wire links have their own maximum, `WIRE` = 8.
  - `STRANGERS` (16 waiting cards) stays shared by every public link.
- **The switch.**
  - In the Loom window: "Carry cards to this network's booted machines".
  - Off until turned on, and off again at reload unless the device is let loose (`loom 1 on public
    wire`).
  - Chrome's Local Network Access prompt (Chrome 142+) makes it a person's act.
  - The window counts the booted members linked, and says so when the helper cannot be reached.
- **Closing.** Wire links close when the loom is no longer wanted, as public links do.

**Why it is a member and not a coordinator.**
- The tab's open node judges every card from either side and offers each side only what it keeps.
  A booted machine's look therefore reaches the internet only by being kept, hop by hop, credited
  in bits in each ledger.
- The helper moves bytes and nothing else.
- The LAN colony and the internet colony each go on without the bridge.
- Any number of bridges may run; a name is one name however often it crosses.

**For development.** `tools/serve` mounts the same helper code at `/api/wire`, same-origin and
without a prompt.

### 5.5 Released

- **Frozen.** The image is fixed and content-addressed by its build, and its rules are frozen.
- **Nothing to command.** No message commands a node; a look is data for the bounded interpreter.
- **No remote control.** An update is a new stick, so the maker holds no write path. This goes
  into DESIGN.md as a rule.
- **No coordinator.** No one assigns work, and members link by their own dice. The colony goes on
  when any machine, any bridge, or any tab leaves.

---

## 6. The first version

### 6.1 v0: the loom ready to boot (in the main workspace; ships to every tab)

It lands after the in-flight loom work: `Writer::each` and the lab bins. If the weave (SHIP.md)
lands first, v0 rebases on it.

1. **The spend cache.**
   - In `node.rs`:
     - a generation counter, bumped wherever `own` or `kept` (or a kept card's `judged`) changes:
       `settle`, `relearn`, `hear` (push or remove), `fold`, the over-limit removal;
     - `before` and `twice` cached against that counter;
     - the over-limit loop computes `cost(k)` once per card and takes the first minimum, exactly
       as `min_by` does.
   - A `cache` switch exists for the replay test only.
   - Its own commit, shipped alone first: it speeds every tab now.
2. **`programs/num`**, `no_std`, `forbid(unsafe)`:
   - `log2` (the exact Arm port, 4.3) and `sqrt` (correctly rounded): both bit-exact;
   - `exp`, `ln`, `powf`, `tanh`, `cos`, `powi`, ported from musl (MIT, with attribution and no
     email address in the header, for caps.sh's privacy gate), within 1 ulp. They are used only
     by tiny without std.
3. **`num::log2` in every build** at `mix.rs:49`, `node.rs:188` and `write.rs:161`, gated on
   `loom check` (item 7) reporting 0 differences in a browser tab.
4. **`no_std`.**
   - `sha`, `lang`, `look` and `num` become `#![no_std]` + `alloc` unconditionally. Their APIs
     are unchanged, so their users need nothing (`lang`: `core::error::Error`, stable since
     1.81).
   - `tiny` and `loom` get a default `std` feature (section 9). Without `std`, the bare node gets
     the open node's whole path.
5. **New, small, pure API in the loom:**
   - `member::open(seed, who)`;
   - `Node::tries` (counted in `propose` whenever a card is offered to `hear`);
   - `tape::BREAK` and `tape::seed_texts(bytes)`;
   - `bench::check()` and the pinned `bench::{CHECK, COUNTS, AT26}`.
6. **The `e` word in `member::answer`:**
   `e<exact open bits hex>,<counts bits hex>,<open tries>,<bits at try 26 hex, 0 before>`.
   - The pool parses it into three new fields of `uiwire::pool::Loom` (`open_exact`,
     `open_at26`, `open_tries`).
   - The Loom window shows one muted line under the open loom's figure: `exact 0x… · at 26 tries
     0x…`, with "as built" when it equals `AT26`.
   - The OS relays the snapshot as bytes; check that `crates/os` does not decode `pool::Loom`,
     and that `budget.sh` shows no change to the boot.
7. **Two std modes of the loom program** (`main.rs`):
   - `loom bench <seed file> <dice seed> <tries>` prints the `NODE check/counts/at ...` lines of
     6.2;
   - `loom check [n]` compares `num::log2` with this build's `f64::log2` over 10^8 inputs (every
     exponent, dense near 1, subnormals, 0, inf, NaN, negatives, then SplitMix64 doubles). It
     prints how many differ (NaNs compared as a class), the first that differs, and the FNV-1a
     hash of the results, which must equal num's pinned hash.

     Run in the OS Terminal in a browser, this tests the very `loom.wasm` that ships, with no
     JavaScript.
8. **Tests:** see section 10 (v0 rows).

**Cost.** About 1,500 lines new or changed, tests included; 4-6 focused days.

### 6.2 v1: the open node, bare

One core, no network, nothing joined. It runs briefly in QEMU on the PC, then on the 4 GB
machine and the 8 GB machine.

**At boot, in order:**
1. `SetWatchdogTimer(120 or the config's value)`.
2. Switch to our own stack.
3. Read the config.
4. Make the arena; the allocator comes up.
5. **The census:** firmware vendor and revision, and UEFI revision; memory free and the largest
   run; CPU brand and features; logical processors from MP Services, and the CPU count from the
   ACPI MADT (APIC entries enabled), so missing cores show; whether non-blocking MP is refused;
   every PCI function (vendor:device, class), read through `EFI_PCI_IO_PROTOCOL`; SNP handles
   and whether media is present, after `ConnectController`; the TSC rate.
   - It goes on screen in summary.
   - It goes in full to the log row (serial) and to `result.txt`, without MACs.
6. **The arithmetic check:** `loom::bench::check()` against `CHECK`.
7. **The seed:** the built-in seed is learned text by text, re-arming between texts. Then
   counts-alone against `COUNTS`.
8. **The loop:** one try (`propose`), redraw and re-arm once a second, record checkpoints. At try
   26, compare with `AT26`. At `stop N`, write `result.txt` if configured, print `NODE stop`, and
   shut down.

**The screen:**
```
compusophyOS node  <build>  seed <sha-256, 16 hex>
firmware  <vendor> <rev> · UEFI <m.n> · <free> MB free (largest <MB>)
cpu       <brand> · <n> logical · MP <pi|framework|none> <non-blocking|blocking> · TSC <MHz> <invariant|constant>
network   <n> SNP · media <yes|no> · <PCI network functions>
check     arithmetic ok · counts ok · at 26 tries ok          (or the E-code, highlighted with SetAttribute)
open loom 1.515 bits a byte (counting alone 2.502) · 12 cards · 1,204 tries · 6.1 a second
exact     <hex now> · at 26: <hex>
kept      <look text, cut to the row> · <maker>               (twelve rows)
up 0:14:22 · heap 96 MB · watchdog 120 s
```
Bits a byte are formatted from integers (millionths): no float formatting.

**The config**, `\compusophy\node.cfg`: lines of `key value`. Unknown keys are ignored, and every
value is bounded.

| key | effect |
|---|---|
| `seed <u64>` | the dice (default: per-boot entropy) |
| `stop <tries>` | power off after that many tries |
| `result 1` | write `result.txt` on stop |
| `watchdog <s>` | 10-600, default 120 |
| `hang <s>` | test only: stop re-arming after that long |
| `heap <MB>` | test only: the arena's size |
| `connect 0` | skip `ConnectController` |

From v2: `id <u64>`, `snp shared`. From v3: `cores <n>`, `mp blocking`.

**The log lines.** Each is one line; the native `loom bench` prints the same `check`, `counts` and
`at` lines.
```
NODE build <commit> seed <sha16>
NODE fw <vendor> <rev> uefi <m.n> / NODE mem <free MB> <largest MB> / NODE cpu ... / NODE pci ... / NODE snp ...
NODE check <hex> ok|E1001
NODE counts <hex> <millionths a byte> ok|E1002
NODE at <tries> kept <k> bits <hex> ok|E1003|-       (at 10, 26, 100, then every 1,000)
NODE rate <tries a second ×100>
NODE stop
```

**Acceptance:**
1. `cargo test --workspace --no-fail-fast` is green, and so is `cargo +1.85 test --workspace`.
   This includes the pinned bench: `CHECK`, `COUNTS`, at 10, `AT26`, and at 100 with seed 1.
2. `bash scripts/build-metal.sh` builds `node.efi` on stable and on 1.85, with no external crate.
   Its home-path scan comes back clean, and `caps.sh` is green with the `efi` fence.
3. **QEMU** on the PC: TCG, `-cpu Penryn`, 2 minutes at most, config `seed 1` + `stop 26`. The
   serial lines `check`, `counts`, `at 10` and `at 26` must equal `loom bench web/tape/seed.txt 1
   26`, then `NODE stop`, then QEMU exits. Under emulation a try can take a large part of a second,
   so the dice-free checkpoint keeps the run brief. `at 100` with seed 1 is compared on a machine
   (item 7).
4. **QEMU watchdog.**
   - With `watchdog 20` + `hang 10`, QEMU (with `-no-reboot`) exits between 25 and 40 s.
   - With `watchdog 20` alone, it is still running at 60 s.
5. **QEMU out of memory.** With `heap 32`: E1004 on screen and in the log, then the reset, not a
   hang.
6. **A dev tab** on a fresh profile, Join on, alone:
   - its window's exact line shows the counts bits equal to `COUNTS`, and the bits at 26 equal to
     `AT26`;
   - `loom check` in its Terminal reports 0 differences and the pinned hash.
7. **Each machine,** booted from the stick:
   - `check`, `counts` and `at 26` all show ok;
   - one run with config `seed 1` + `stop 100` + `result 1`, whose `at 100` in `result.txt` equals
     the native bench's;
   - the census is recorded;
   - it is still running after an hour;
   - tries a second (against the same CPU class running natively), memory per node, and boot time
     to the first figure are written into DESIGN.md's "A computer that is only a node".

**What v1 builds** (estimates):

| piece | work | lines |
|---|---|---|
| `crates/efi` | UEFI tables and GUIDs; entry; watchdog; ConOut; memory map and arena; files; the census (CPUID, PCI I/O, MADT copy, MP and SNP probes, TSC); stack switch; panic; reset; the `GlobalAlloc` shim | ~1,000 |
| `crates/metal` | the `Device` trait, the loop, config, checks, screen text, `heap` bookkeeping; host tests with a fake device | ~700 + 400 tests |
| scripts | `build-metal.sh`, `qemu-metal.sh`; the `caps.sh` fence; CLAUDE.md lines | ~250 |

About 2,300 lines in all: 1-1.5 weeks, plus an hour on each machine.

---

## 7. The next steps

### v2: the wire, two machines and one colony

- **Builds:**
  - `crates/net`: Ethernet, ARP, IPv4, UDP, DHCP with a link-local fallback, the beacon, the
    hello and reliable links. All of it is sans-IO, deterministic (time is passed in), and
    `forbid(unsafe)`.
  - `programs/wire`: `msg.rs` moved verbatim, with its own little-endian writer and reader in
    place of uiwire's; the stranger limits and `Fetch` moved out of `pool/src/loom.rs` and
    `loom/tape.rs`. The pool re-exports all of it, so its code and its 3,600 lines of tests stay
    as they are.
  - In metal: the carrier (5.2), one member on the BSP, and the pass order: drain RX, link timers,
    carrier, one node step (one stranger's card or one try), redraw and re-arm.
  - In efi: the SNP open, exclusive with the fallback; buffers below 4 GiB; Transmit/GetStatus;
    Receive.
- **Proves:** a released colony of bare machines.
  - Each keeps cards the other's dice made, and its ledger credits them.
  - Each goes on when the other is unplugged.
  - A rebooted machine is offered back what it lacks.
- **Tests:** net's fuzzing and simulated LAN; conformance with the real pool; a QEMU pair over a
  UDP tunnel; a QEMU VM on QEMU's user network (whose DHCP server tests our client); then the two
  machines on one switch, with DHCP and without.
- **Before it is let loose:** a review by a reader with no part in the writing.
- **Cost:** ~3,600 lines (net 1,200 + 700 tests; wire 450; carrier 600 + 500 tests; SNP 300).
  2-3 weeks.

### v3: every core

- **Builds.**
  - In efi, slices over PI MP Services, one member per AP: non-blocking `StartupThisAP` with an
    event and a 30 s timeout when allowed, so the BSP runs its own member and the network
    meanwhile; otherwise blocking ~1 s slices with the network between them.
  - Each AP's procedure switches to its own 256 KiB stack of ours (a fenced trampoline) and runs
    its node for one slice. Messages cross cores as bytes only, at slice ends.
  - Per-core arenas. An allocation goes to the arena of the core whose stack it runs on (the
    stack pointer's range); a free goes to the arena owning the address.
  - A panicked or hung AP: its message is parked in a static slot, the slice times out, and the
    spec's termination frees the AP. That core is retired until v5's rebirth. If more than half
    the cores are retired, the machine resets.
  - Siblings are linked in memory by the same carrier, and those links are not counted in `K`.
  - The Framework MP protocol only if a census shows it.
  - The temperature readout: `IA32_THERM_STATUS`, MSR 0x19C, only where CPUID leaf 6 EAX bit 0
    says the sensor exists; TjMax from MSR 0x1A2 only on CPU models known to have it, else
    assumed 100 °C. Reading an MSR a CPU lacks faults, so each read is guarded first. AMD reads
    are left for later.
- **Proves:** the whole machine's compute joins, and tries a second scale with cores.
- **Tests:** a native try on a thread with a 64 KiB stack (our AP stacks are four times that);
  QEMU `-smp 4`, non-blocking and forced blocking (briefly, on the PC); per-core golden checks;
  scaling at 1, 2, 4 and 8 cores on the machines.
- **Cost:** ~900 lines. About 1 week.

### v4: the bridge

- **Builds:** the helper (5.4), its home decided by compusophy, `crates/bridge` proposed;
  `programs/pool/src/hub/wire.rs`; `Act::Wire`; `Peer::wire`; the window switch; the
  `tools/serve` route `/api/wire`.
- **Proves** DESIGN.md's line, "a booted node and a tab are members of one colony, given one
  bridge":
  - a look made by a bare machine's dice is kept by a tab that is linked only to the bridging tab
    (dev);
  - then, with compusophy's word, by a stranger on the internet, through co;
  - and the reverse.
- **Tests:** pool tests with a fake helper stream; helper tests; the dev end-to-end run; then co.
- **Before it ships:** two reviews, as every public-loom change had.
- **Cost:** ~1,400 lines. 1-1.5 weeks.

### v5: unattended

- **Builds:**
  - **The keep file.** `\compusophy\keep-a.txt` and `\compusophy\keep-b.txt`, written alternately,
    each ending in its own hash. They hold the stick's random id (made at first boot, never a MAC,
    so a machine's cards keep one maker across reboots) and the open nodes' cards as `open <hex>`
    lines, as a profile keeps them. From v6 they also hold gifts as `tape <hex>`. Written at most
    every 5 minutes, and only when something changed; read at boot, and every card judged anew.
  - **Rebirth.** A retired core's node is rebuilt from the seed, plus the cards the BSP holds for
    it, judged anew.
  - **A daily warm reset** of the whole machine, which bounds leaks and fragmentation.
  - **Thermal shedding:** a core rests while its sensor reads within 10 °C of TjMax for a minute,
    and comes back below 20 °C.
  - **Counters on screen:** uptime, rebirths, panics per core, frames dropped, the heap's
    high-water mark.
- **Proves:** it runs released for days.
- **Tests:**
  - native crash injection: the keep-file writer is cut at every byte boundary of every write
    against a fake file system, and the newest whole file is always read back;
  - one QEMU write/read check;
  - one real power cut on a machine (compusophy, optional);
  - then a 7-day run on the two machines, never on the PC or co.
- **Cost:** ~800 lines, about 1 week, then the soak.

### v6: the public tape on the wire

- **Builds:** the tape's carrier, `Gave`/`Take`/`Gift` under the pool's tape limits; gifts judged
  by the open node and kept on the stick; an optional `\compusophy\give\` folder for texts its
  owner gives on purpose.
- **Proves:** text given on purpose reaches bare machines and comes back out to tabs.
- **Tests:** reassembly property tests (out of order, duplicated, cut, overlong); a tab gives an
  app, a bare node keeps it, and keeps it again after a reboot.
- **Cost:** ~750 lines. About 1 week.

### v7: only what a measurement forces

- **Hardware floats.** Build the same crates for `x86_64-pc-windows-msvc`, `no_std`, linked by
  `rust-lld` with `/SUBSYSTEM:EFI_APPLICATION /ENTRY:efi_main`:
  - a `global_asm!` entry enables SSE before any Rust runs (CR0.EM=0, CR0.MP=1, CR4.OSFXSR,
    CR4.OSXMMEXCPT, MXCSR = 0x1F80) on every core;
  - the fence provides `_fltused`, `__chkstk`, `memcpy`/`memmove`/`memset`/`memcmp`, and probably
    a `__CxxFrameHandler3` stub, since the prebuilt msvc `core` is built with unwinding.

  This is stable Rust, never nightly. It is untried; v1's measurement decides whether to try it.
- **A NIC without SNP:** see 3.5.
- **The kernel road:** see 3.5, and 3.6 for machines too old for UEFI.

### v8: the node as a direct WebRTC member

- **What it needs:** an HTTPS client for `/api/signal` (TLS 1.3: X25519, ChaCha20-Poly1305, HKDF
  on `sha`), then ICE, DTLS 1.2 (ECDSA P-256), SCTP and DCEP.
- **What it gives:** tabs anywhere link the node directly, Firefox included, and no bridge is
  needed.
- **Cost:** 8-15k lines including crypto, and a security review. Only if bridges become the
  bottleneck.

### Later: compusophyOS on the metal

- A wasm engine with `crates/kernel` and `crates/wasi` as its system calls, to run `/bin` programs
  unmodified.
- The framebuffer, with the mark, because that machine is the OS.
- tiny's networks on a person's own booted nodes.

**Every step reports** tries a second and, where a meter is at hand, wall watts. The dollar Ψ
must charge an old desktop's 40-90 W.

---

## 8. Layout in the repository

```
crates/efi/          compusophy-efi, bin `node` → node.efi. The firmware boundary, as `platform`
                     is the browser's: the one crate with unsafe code.
  src/main.rs        #![cfg_attr(target_os = "uefi", no_std, no_main)]; on other targets
                     `fn main() {}`, so host and wasm32 builds see a stub. efi_main,
                     #[panic_handler], #[global_allocator] registration.
  src/ffi.rs         UEFI tables, GUIDs, protocol calls (ConOut, memory, files, SNP, MP,
                     PCI I/O, runtime GetTime/ResetSystem).
  src/heap.rs        the GlobalAlloc shim over metal::heap.
  src/cpu.rs         cpuid, rdtsc, rdrand, rdmsr, the stack switch.
  src/mp.rs          (v3) AP procedures and the slice trampoline.
  src/machine.rs     `Machine`, which implements metal::Device (safe code, calling ffi).
crates/metal/        compusophy-metal: the bootable node, target-independent; no_std + alloc,
                     forbid(unsafe). The Device trait (clock, screen rows, log lines, frames in
                     and out, files, entropy, cores, reset), the loop, members (open node +
                     carrier), the checks, the config, the census text, the keep file, heap
                     bookkeeping. Host tests with a fake device and a fake LAN.
crates/net/          compusophy-net (v2): Ethernet to links, sans-IO, deterministic, no_std +
                     alloc, forbid(unsafe). Added to caps.sh's DETERMINISTIC_CRATES.
programs/num/        compusophy-num: float functions every build shares; no_std,
                     forbid(unsafe). A program crate, so loom and tiny may depend on it.
programs/wire/       compusophy-wire (v2): what crosses a link: the pool's messages, the
                     strangers' limits, Fetch. no_std + alloc; the pool re-exports it.
programs/pool/src/hub/wire.rs   (v4) wire links as public links.
crates/bridge/       (v4, if compusophy agrees) the loopback helper; std; never in dist/.
scripts/build-metal.sh
scripts/qemu-metal.sh
```

**`scripts/build-metal.sh`:**
- It checks that the target is installed. If not, it prints `rustup target add
  x86_64-unknown-uefi` and stops; it never installs anything.
- It builds `cargo build -p compusophy-efi --bin node --release --target x86_64-unknown-uefi`
  with `CARGO_ENCODED_RUSTFLAGS` carrying `--remap-path-prefix` for the cargo home and the
  repository root, as `build-web.sh` does.
- It also builds `cargo build -p compusophy-loom --no-default-features --lib --target
  x86_64-unknown-uefi`, so std never creeps back in.
- It runs clippy with `-D warnings` for the same target.
- It writes `target/stick/EFI/BOOT/BOOTX64.EFI`, copied over in place and never deleted, and
  creates `target/stick/compusophy/` if missing.
- It scans the image for home paths and email addresses with `build-web.sh`'s pattern, and fails
  on a hit.
- It prints the image's size (a gauge), its SHA-256 and the seed's.

**`scripts/qemu-metal.sh`** runs on the PC, 2 minutes at most:
```sh
QEMU_SHARE="${QEMU_SHARE:-/c/Program Files/qemu/share}"
cp "$QEMU_SHARE/edk2-i386-vars.fd" target/tmp/ovmf-vars.fd        # overwritten in place
printf 'seed 1\nstop 26\n' > target/stick/compusophy/node.cfg      # or the test's own lines
timeout 120 qemu-system-x86_64 -machine q35 -cpu Penryn -m 2G -smp 1 \
  -drive if=pflash,format=raw,readonly=on,file="$QEMU_SHARE/edk2-x86_64-code.fd" \
  -drive if=pflash,format=raw,file=target/tmp/ovmf-vars.fd \
  -drive format=raw,file=fat:target/stick \
  -net none -display none -serial file:target/tmp/node-serial.log -no-reboot
```
- It then strips ANSI escapes and compares the log's `NODE` lines with `loom bench`.
- It uses TCG, because WHPX has had OVMF failures on Windows hosts.
- If the installed build lacks the vars template (one 2026 release candidate dropped it), it falls
  back to `-bios` with the code file, and OVMF keeps its variables in RAM.
- v2's pair adds `-netdev socket,id=n,udp=127.0.0.1:<B>,localaddr=127.0.0.1:<A> -device
  e1000,netdev=n` (and the mirror image for the other VM), a point-to-point tunnel that works where
  QEMU's multicast netdev does not.
- The user network (`-netdev user`) tests DHCP.

**Changed files:**
- **Root `Cargo.toml`.**
  - New members and `[workspace.dependencies]` entries.
  - `[profile.release.package.*] opt-level = 3` for num, metal, net, efi and wire.
  - The entries for `compusophy-tiny` and `compusophy-loom` gain `default-features = false`, and
    the members that want std ask for it (section 9: Cargo ignores a member's
    `default-features = false` when the workspace entry enables defaults).
  - Check the result with `cargo tree -e features -p compusophy-efi --target x86_64-unknown-uefi`:
    std must be off.
- **`scripts/caps.sh`.**
  - `UNSAFE_CRATES="efi"`. That crate's root carries `#![deny(unsafe_op_in_unsafe_fn)]` and
    `#![deny(clippy::undocumented_unsafe_blocks)]` in place of `forbid`.
  - The word `unsafe` may appear only in `main.rs`, `ffi.rs`, `heap.rs`, `cpu.rs` and `mp.rs`.
  - Every `unsafe` block, fn or impl must follow a `// SAFETY:` line.
  - The count of unsafe blocks is printed (a gauge).
  - `net` joins `DETERMINISTIC_CRATES`.
  - Every other crate root still forbids unsafe code.
- **CLAUDE.md.**
  - Map lines for `efi`, `metal`, `net`, `num` and `wire` (and `bridge`, if agreed).
  - Rule 7 reads "in every crate but `efi`, the firmware boundary, fenced by caps.sh".
  - Commands: `bash scripts/build-metal.sh`, `bash scripts/qemu-metal.sh`, `cargo clippy -p
    compusophy-efi --target x86_64-unknown-uefi -- -D warnings`.
  - One line: "crates/metal links the loom's library directly; a booted node runs no WASI
    program".
- **DESIGN.md.** "A computer that is only a node" is rewritten as each step is built, and the
  release rule (5.5) is added.

**Why none of it reaches the browser build or breaks the wasm32 check:**
- `build-web.sh` builds named packages only.
- The efi bin is a stub off UEFI.
- `cargo check --workspace --target wasm32-unknown-unknown` compiles metal, net, num and wire as
  plain `no_std` libraries.
- `cargo test` and `cargo +1.85 test` run their host tests.

**MSRV fit:**

| feature | stable since |
|---|---|
| `extern "efiapi"` | 1.68 |
| `core::arch::asm!` | 1.59 |
| `core::error::Error` | 1.81 |
| `PanicInfo::message` | 1.81 |
| `#[unsafe(no_mangle)]` | 1.82 |
| f64 `abs` in core | 1.85 |
| `x86_64-unknown-uefi` prebuilt core/alloc | 1.67 |

The 1.85 toolchain needs the target added as well.

---

## 9. What programs/loom (and its dependencies) must change

None of the node's rules, constants or messages change. Only how it is built, three float calls,
and a little new pure API.

1. **`Cargo.toml`.**
   - `[features] default = ["std"]`, with
     `std = ["dep:compusophy-uiwire", "dep:compusophy-applang-syntax", "compusophy-tiny/std"]`.
   - uiwire and applang-syntax become optional.
   - Add `compusophy-num`.
   - `[[bin]] loom` gets `required-features = ["std"]`.
   - tiny is used with `default-features = false`.
   - The members that use tiny or loom ask for `features = ["std"]`: `lab` (both) and `pool`'s
     dev-dependency on loom. Loom's own `std` feature turns on `tiny/std`. Checked: no other
     manifest names tiny or loom.
2. **`lib.rs`.**
   - `#![cfg_attr(not(feature = "std"), no_std)]` and `extern crate alloc;`.
   - `view` and `write` go behind `std`.
   - New: `pub mod bench`.
3. **Imports.**
   - `std::collections` becomes `alloc::collections` (`node.rs`, `tape.rs`).
   - `std::{mem, iter, str, slice}` become `core::…`.
   - `std::fmt::Write` becomes `core::fmt::Write`.
   - Each module adds `use alloc::{vec::Vec, string::String, vec, format, borrow::ToOwned,
     string::ToString}` as needed.
4. **Floats.**
   - `mix.rs:49`: `-num::log2(mix)`.
   - `node.rs:188`: `-num::log2(f64::from(*p).max(1e-300))`.
   - `write.rs:161`: `-num::log2(all)`.
   - `write.rs:183` keeps std's `powf`; write is std-only.
5. **`member.rs`.**
   - `Member`, `answer`, `wrote` and `work` go behind `std`.
   - `hex`/`unhex`, `LIMITS`, `OPEN` and a new `open(seed, who)` stay available. `answer` makes
     its open node with `open`.
6. **`node.rs`.** `pub tries: u64`, and the spend cache (6.1 item 1).
7. **`tape.rs`.** `BREAK` and `seed_texts`.
8. **`bench.rs`** (new, `no_std`): `check()` and the pinned `CHECK`, `COUNTS`, `AT26`.
9. **`main.rs`:** the `bench` and `check` modes.
10. **The `e` word** (6.1 item 6); plus the matching pool parse, uiwire fields and view line.
11. **Later, measured:** nothing. The weave (SHIP.md), if it lands, must build `no_std`. Its `fx`
    functions are pure IEEE and may move into num. Its figure is read on the bare node's own slow
    clock, because the weave is costly under soft floats, and keeping is untouched.

**tiny.**
- `[features] default = ["std"]`, `std = []`, plus `compusophy-num`.
- `#![cfg_attr(not(feature = "std"), no_std)]`.
- `par_map` and `Trainer`'s `thread::scope` paths go behind `std`; without std, `threads` is
  forced to 1.
- `resume_unwind` goes behind `std`.
- A `math.rs` shim: `sqrt`, `exp`, `ln`, `tanh`, `cos`, `powf`, `powi` are std's methods with
  std, and num's without.
- `core::ops::Range`, and `Display` through `core::fmt`.

**look, lang, sha.**
- `#![no_std]` + `extern crate alloc`, with alloc imports.
- `lang`: `impl core::error::Error for Diag`.
- Tests that print take `extern crate std` under `cfg(test)`.

**applang-lex/-syntax, uiwire, circles, coder:** untouched.

---

## 10. Tests (QEMU with OVMF first)

| test | where | when | proves |
|---|---|---|---|
| bench pinned: `CHECK`, `COUNTS`, at 10, `AT26` (both seed-independent), at 100 with seed 1, as f64 hex | `cargo test` (loom), native | v0 | the open node's whole output is a function of the seed; fails on any arithmetic or order change |
| spend-cache replay: 2,000 tries with the cache on and off keep and refuse the same cards, with the same figure bits at every try | `cargo test` | v0 | the cache is pure |
| `seed_texts` equals what the pool's `Loom::seeded` holds and feeds, text for text | pool test (pool dev-depends on loom) | v0 | the bare node learns exactly what a tab's open node learns |
| num golden: `log2` over fixed inputs hashed and pinned; `sqrt` bit-equal to std; exp, ln, powf, tanh, cos within 1 ulp of std | `cargo test` (num) | v0 | the functions are pure and correct |
| `loom check`: 10^8 inputs, 0 differences against wasm's `f64::log2`, hash equal to num's pin | OS Terminal in a dev tab (by hand, or a headless browser) | v0, and on every Rust toolchain bump (prod builds with 1.96 and its bundled wasi-libc) | the port copies exactly the log2 the shipped wasm links |
| optional: `num::log2` against `x86_64-unknown-linux-musl`'s `f64::log2` | needs a target download | v0 | a second, independent check of the port |
| `no_std` builds: `-p compusophy-loom --no-default-features --lib`, on the host and for `x86_64-unknown-uefi` | `build-metal.sh` and the CI line | v0-v1 | std's OS parts never creep back in |
| the exact line in a dev tab (fresh profile, Join on, alone): counts == `COUNTS`, at 26 == `AT26` | dev server + browser | v0 | tabs compute the bare node's figure |
| the boot run (`seed 1`, `stop 26`): serial `NODE check/counts/at 10/at 26` lines equal the native bench's | QEMU + OVMF, TCG, `-cpu Penryn`, PC, at most 2 min | v1 | the node runs bare on firmware alone, needs nothing newer than a Core 2, and soft floats give the same bits |
| watchdog: `watchdog 20` + `hang 10` exits at 25-40 s; `watchdog 20` alone is alive at 60 s | QEMU, PC | v1 | the deadman works, and our re-arm replaced the boot manager's timer |
| `heap 32`: E1004, then the reset | QEMU, PC | v1 | out of memory is coded, never a hang |
| allocator: size classes, spans, the buddy allocator; a million random allocate/free steps in the Ngram's pattern, checked against a model | `cargo test` (metal) | v1 | the bookkeeping is right before any unsafe code touches it |
| stack: learning + 26 + 100 tries on a thread with a 64 KiB stack | `cargo test` | v1, v3 | our 256 KiB AP stacks and 1 MiB BSP stack have a fourfold margin |
| caps fixture: an unsafe block without `// SAFETY:`, or `unsafe` outside the listed files, fails | `caps.sh` self-test | v1 | the fence holds |
| each real machine: checks ok, `at 100` with seed 1 equal to the native bench (in `result.txt`), census, an hour up, tries a second, memory, time to the first figure | the 4 GB and 8 GB machines | v1 | the same, on the hardware that matters |
| net: round trips of every header; checksum vectors (RFC 1071); a recorded DHCP exchange replayed; ARP aging; a million mutated frames through every parser, with no panic, bounded memory, and nothing wrongly accepted | `cargo test` (net) | v2 | the wire is parsed safely |
| links on a simulated LAN: 5 members, 10% loss, duplicates, reordering, delay. Links form from beacons, at most `K`; twins resolve to one; messages arrive whole and in order; silence closes a link at 15 s; a forged hello never links; half-open state stays ≤ 16; nothing is sent before `ok` that is larger than its request; recycling at 250 offers | `cargo test` (net + metal), deterministic clock | v2 | the link layer, with no coordinator |
| conformance: metal's carrier against a real `pool::Pool` over an in-memory wire. Cards cross both ways; a 513-byte card, a network card, lent counts, a `Job`/`Hello`/`Holds`/`Trail`, 61 messages in a second, 257 offers, and more than a link's share of waiting cards are each refused, or the link closed, exactly as the pool's stranger tests expect | `cargo test` (metal, dev-dependency on pool) | v2 | a bare node is a stranger by the pool's own rules |
| a fake LAN of 5 machines over 30 simulated minutes: cards made by one are kept by others with maker credit; one removed midway, the rest go on; a stranger flooding at ten times its share moves only counters | `cargo test` (metal) | v2 | a released colony in miniature |
| a QEMU pair over a UDP tunnel (e1000, and virtio-net): cards cross both ways; one VM killed, the other goes on | PC, at most 2 min | v2 | SNP and the stack on firmware |
| QEMU on the user network: a DHCP lease from QEMU's server | PC, brief | v2 | the DHCP client |
| the two machines on one switch, with DHCP and on a bare switch (link-local): each keeps a look the other made; a cable pulled; a reboot | the machines | v2 | the colony on real hardware |
| `-smp 4`: non-blocking and forced-blocking slices; a golden check per core; a panic on one core retires it while the others run on | QEMU, PC, brief | v3 | every core joins, and a failure stays local |
| scaling at 1, 2, 4 and 8 cores | the machines | v3 | cores add up |
| bridge, pool: a wire link is public both ways (only `Msg::public` kinds); stranger limits hold; link numbers are never reused; wire links do not take the three internet stranger slots; the switch off closes every wire link; a non-loopback URL is refused | `cargo test` (pool, a fake helper stream) | v4 | the tab keeps its rules |
| bridge, helper: wrong `Origin` or `Host` refused; non-public or oversized messages dropped both ways; queues bounded | `cargo test` (bridge) | v4 | the helper only moves public bytes |
| end to end: a QEMU VM (user network, UDP forwarded), the dev server's `/api/wire`, the bridging tab and a second tab linked to it over WebRTC. A card made by the bare node's dice is kept by the second tab, credited to the bare node, and the reverse | PC, brief | v4 | one colony across the wire and the browser |
| co: the helper beside its Firefox tab, with compusophy's word, and the two machines on its LAN | co + machines | v4 | the same, live |
| keep file: cut at every byte of every write against a fake file system; the newest whole file is always read back, and its cards judged anew | `cargo test` (metal) | v5 | power loss loses at most the last write |
| a 7-day soak, counters read daily (text only) | the machines | v5 | released for days |
| reassembly properties; a tab gives an app, the bare node keeps it, and again after a reboot | `cargo test`; dev + machines | v6 | the tape crosses |

---

## 11. Risks

| risk | what it would do | answer |
|---|---|---|
| firmware variance | no SNP unless the network stack is on; a hang on the exclusive SNP open; MP missing, Framework-only, or refusing non-blocking; small AP stacks (32 KiB in EDK2); slow console; a buggy watchdog; 32-bit EFI on odd machines | the v1 census measures before any code is written for it; the fallbacks in 3.2; our own stacks; `i686-unknown-uefi` exists; the kernel road if forced |
| machines too old for UEFI | they cannot boot node.efi at all | the kernel road and our own BIOS stage, later; no third-party environment |
| soft-float cost | tries several times slower | the spend cache (v0); measured in v1; the stable msvc route (v7) |
| the log2 port copies the wrong function, or wasi-libc changes | tabs and bare nodes part in the last bits | `loom check` gates the switch and reruns on every toolchain bump; if wasi-libc moves, port the new one: tabs move once, all together |
| determinism drift | a float function left outside num on the figure's path; a later loom change | the pinned bench fails at once; every loom change must keep `--no-default-features` building (CI line) |
| the unsafe fence | a bug in efi corrupts memory silently; there is no memory protection under boot services | one crate, a few files, deny lints, a `SAFETY` line per block, the caps gate and gauge, safe host-tested bookkeeping, canaries, the golden check at every core's start, two reviews |
| allocator fragmentation over months | slow death | size classes plus buddy runs; daily warm reset (v5) |
| wire security | no authentication; spoofed ids; ARP/DHCP forgery | public-only by construction, bounded everywhere, fuzzed, reviewed; the worst case is denial of service |
| LAN realities | Wi-Fi client isolation or office broadcast filtering splits a colony; no DHCP, and a host with no route to 169.254/16; Windows asks about its firewall when the helper starts | wired Ethernet to one switch; DHCP when present; a bridge peer can be named by address |
| the bridge | a native program a person must run (constitutional); Chrome's prompt per origin; Firefox's local-network handling may change; a third-party report says Chrome 146 extends Local Network Access to WebRTC, which would also touch the public loom's same-network links today | compusophy's word (12); dev proof meanwhile; watch Chrome's releases; v8 removes the bridge |
| the 256-offer link life | long-lived links stop carrying new names | recycling at 250 (5.1) |
| maker names | a long multibyte maker pushes a look past 512 bytes | a bare node's maker is 20 ASCII characters |
| long uptime | SMIs steal time (unavoidable here); thermals; DHCP renewals | thermal readout and shedding; renewals in net; counters |
| power | 40-90 W per old desktop, around the clock | the dollar Ψ charges it; report watts where measured |
| stick wear and power loss | a corrupt keep file | A/B files, rare writes, a hash per file |
| physical access | Secure Boot is off, so whoever holds the stick holds the machine | it holds only public data; the stick is the root of trust; documented |
| work in flight on the same files | conflicts with the weave and the lab bins | v0 lands after them; num is the one home for float functions on the figure's path |
| Cargo features | `default-features = false` silently ignored; std unified into the UEFI build | the workspace entries carry it; `cargo tree -e features` check in `build-metal.sh` |
| machine rules | the PC is not the lab; co is let loose; QEMU multicast fails on Windows; WHPX with OVMF has failed | QEMU at most 2 minutes on the PC, TCG; soaks on the old machines; co hosts the bridge only, with compusophy's word; UDP tunnels |
| old images | machines on an old stick keep an old loom | nothing breaks: each judges for itself; its own pins match its own build |

---

## 12. What needs compusophy

1. **Downloads** (I make none myself):
   - `rustup target add x86_64-unknown-uefi`, and the same with `--toolchain 1.85`. This is the
     official prebuilt `core`/`alloc` for the target.
   - QEMU for Windows. The installer distributed from qemu.weilnetz.de usually includes OVMF as
     `share\edk2-x86_64-code.fd` and `share\edk2-i386-vars.fd`. The PATH here already names
     `C:\Program Files\qemu`, but nothing is installed there. Check that both files exist after
     installing.
   - Later and optional: `x86_64-unknown-linux-musl`, to cross-build the helper for co and for
     the second log2 check.
2. **A USB stick** of 32 GB or less, formatted FAT32; its contents will be replaced. One is
   enough for v1, moved between machines; v2 wants two.
3. **The two idle machines** (4 GB and 8 GB):
   - **Make and model of each,** so I can look up whether it has UEFI and where its settings are,
     instead of guessing menu steps.
   - **Once per machine:** UEFI boot, Secure Boot off, the UEFI network stack on (from v2), USB
     first or the one-time boot menu, power on after AC loss (from v5), and an Ethernet cable to
     the switch or router co is on.
   - **The internal disks:** wiping them is your choice. The node never reads or writes them.
4. **Decisions:**
   - **(a) The bridge.** A native loopback helper that people run is new for the constitution
     (CLAUDE.md: the only server code is `api/`; tools never ship). Proposed: `crates/bridge`,
     `std`, loopback only, never in `dist/`. Until you decide, v4 stops at the dev proof, and
     v1-v3 need no bridge.
   - **(b) co.** For v4: running the helper on co and turning the bridge switch on in its
     let-loose Firefox tab.
   - **(c) The fenced `unsafe` crate,** for the record. Rule 7 becomes "every crate but `efi`".
     Decided and fenced as in section 8, since the brief asked where a booted OS cannot keep
     rule 7 and how to fence it. It is reported, not waiting on you.
5. **Optional:** a wall-power meter on one machine, for the dollar Ψ.

Nothing here uses the GPU. The PC builds node.efi and runs QEMU checks of 2 minutes at most, and
never runs a soak.

---

## 13. Sources

**Repository:**
- CLAUDE.md
- DESIGN.md: Mesh (720-862); The colony (1128-1294); The loom (1296-1413); "A computer that is
  only a node" (1884-1899)
- docs/loom.md: What was built; looks; In the OS; The public loom; The public tape; The open loom
- `programs/loom/src/`: member.rs, node.rs, mix.rs, counts.rs, card.rs, tape.rs, gift.rs, way.rs,
  write.rs, main.rs, lib.rs
- `programs/tiny/src/`: lib.rs, ngram.rs, train.rs, ops.rs
- programs/look/src/lib.rs
- `programs/pool/src/`: msg.rs, loom.rs, loom/tape.rs, hub.rs, hub/public.rs, pool.rs
- `crates/uiwire/src/`: lib.rs (`Out`, `Reader`), pool.rs (`Loom`)
- crates/kernel, crates/wasi, programs/circles
- scripts/caps.sh, scripts/build-web.sh, scripts/vercel-build.sh, Cargo.toml
- web/tape/seed.txt: 399,503 bytes, 219 texts
- dist/bin/loom.wasm: a byte search for the log2 tables
- target/tmp/labx/SHIP.md: the weave plan, since shipped (`programs/weave`, docs/loom.md "Reading by a weave")

**Web:**
- rustc's x86_64-unknown-uefi target spec (features, soft-float ABI, why):
  https://raw.githubusercontent.com/rust-lang/rust/master/compiler/rustc_target/src/spec/targets/x86_64_unknown_uefi.rs
- The UEFI target's platform-support page (tier 2, prebuilt since 1.67, std incomplete):
  https://doc.rust-lang.org/rustc/platform-support/unknown-uefi.html
- core's f64 at 1.85.0 (`abs`, `max`, `min`, `total_cmp` in core; `sqrt`, `log2`, `powf`, `round`
  not): https://doc.rust-lang.org/1.85.0/core/primitive.f64.html
- UEFI 2.10, Boot Services: SetWatchdogTimer (armed for 5 minutes before a boot option, expiry
  resets, 0 disables, codes 0-0xFFFF reserved, ±1 s) and Stall:
  https://uefi.org/specs/UEFI/2.10/07_Services_Boot_Services.html
- UEFI 2.10, Overview (x64 boot-services environment, 128 KiB stack, MXCSR):
  https://uefi.org/specs/UEFI/2.10/02_Overview.html
- PI 1.8, MP Services (APs may not call EFI services; non-blocking refused after ReadyToBoot; a
  timeout terminates the procedure):
  https://uefi.org/specs/PI/1.8/V2_DXE_Boot_Services_Protocols.html
- EDK2 DxeMpLib (non-blocking not enforced):
  https://raw.githubusercontent.com/tianocore/edk2/master/UefiCpuPkg/Library/MpInitLib/DxeMpLib.c
- EDK2 UefiCpuPkg.dec (`PcdCpuApStackSize` 0x8000):
  https://raw.githubusercontent.com/tianocore/edk2/master/UefiCpuPkg/UefiCpuPkg.dec
- musl log2: https://git.musl-libc.org/cgit/musl/plain/src/math/log2.c ,
  https://git.musl-libc.org/cgit/musl/plain/src/math/log2_data.h ,
  https://git.musl-libc.org/cgit/musl/plain/src/math/log2_data.c
- compiler-builtins' libm log2 (FreeBSD `e_log2`):
  https://raw.githubusercontent.com/rust-lang/compiler-builtins/master/libm/src/math/log2.rs
- GRUB efinet's exclusive SNP open, and MNP racing SNP users:
  https://git.centos.org/rpms/grub2/blob/c7/f/SOURCES/0163-efinet-open-Simple-Network-Protocol-exclusively.patch ,
  and its discussion on the grub-devel list (October 2015, "efinet: open Simple Network Protocol
  exclusively")
- Chrome Local Network Access (prompt from 142; private literals exempt from mixed content; WebRTC
  gating planned): https://developer.chrome.com/blog/local-network-access
- A report that Chrome 146 extends it to WebRTC:
  https://support.jamf.com/en/articles/12894739-chrome-local-network-access-prompts-with-jamf-trust-ztna
- MemTest86's configuration (parallel on all cores by default; DISABLEMP for "certain UEFI
  firmwares"): https://www.memtest86.com/tech_configuring-memtest.html
- QEMU's `net/socket.c` ("localaddr= is mandatory with udp="): https://fossies.org/linux/qemu/net/socket.c
- QEMU multicast failing to bind on Windows: https://github.com/tikoci/quickchr/releases/tag/v0.9.0 ,
  https://bugs.launchpad.net/qemu/+bug/1862979
- QEMU's Windows builds and their edk2 files: https://github.com/TunaCici/QEMU_Starter/blob/main/README_AIO.md ,
  https://github.com/nanvix/hv/pull/138
- WHPX with OVMF: https://gitlab.com/qemu-project/qemu/-/issues/934 ,
  https://gitlab.com/qemu-project/qemu/-/issues/513
- IPv4 link-local addresses: https://www.rfc-editor.org/rfc/rfc3927
- The firmware network-stack switch: https://pubs.lenovo.com/uefi_edge_v2/network_stack_settings
- Which Dells have UEFI: https://www.dell.com/community/Desktops-General-Read-Only/Which-Dells-have-UEFI/td-p/5173859
- OptiPlex 7010 NIC (82579LM):
  https://dell.com/community/en/conversations/optiplex-desktops/intel-82579lm-gigabit-adapter-in-optiplex-7010-eol-doesnt-go-past-100-mbps/6697dcae39d9045218323299
- OptiPlex 9020 and HP 800 G1 NICs (I217-LM/I218-LM):
  https://community.intel.com/t5/Ethernet-Products/I217-LM-huge-packetloss-with-WaitAutoNegComplete-On-and/m-p/544949
- `__CxxFrameHandler3` with panic=abort on msvc: https://github.com/rust-lang/rust/pull/83607
