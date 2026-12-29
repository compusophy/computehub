# The pair's readings, kept

What a strong model said of text a node holds out, kept small enough to live here, so that the
figure the README leads with can be made again by anyone in a few seconds, with no model and no
GPU.

| folder | what the model was shown first | texts |
|---|---|---|
| `7b-cold/` | nothing | the node's first five judged chunks of `web/tape/seed.txt`, 6,485 bytes |
| `7b-shown/` | 64 KB of the text the node learns from | the same five |

For each text, two files, as `served records` writes them (`programs/lab/src/bin/served.rs`):

- `<text>.rec`: the records of `loom::pair`, byte for byte what a tab is sent over a link: at
  each place of each token, the model's chance of each next byte and of a stop.
- `<text>.came`: each token that came: its length (a byte) and the natural logarithm of the
  chance the model gave it (8 bytes, little-endian). Their sum is the model alone.

The texts themselves are not here: they are chunks of the tape, which the node names and holds
out by its own rule.

## Reading them

```sh
cargo run --release -p compusophy-lab --bin served -- beside web/tape/seed.txt 240 evals/pair/7b-cold
cargo run --release -p compusophy-lab --bin served -- beside web/tape/seed.txt 240 evals/pair/7b-shown
```

A node as a tab has it (the tape, 240 tries of its dice, the twelve cards it then keeps) reads
each text beside the records by the reader a tab runs (`loom::beside::Reader`: its weave with
its recall's row). The last line of each, on 2026-12-29 (on Windows; the program they were
first measured with, on Linux, gave the same to the last digit shown):

```
all | 6485 | 1.1761 0.6764 0.5310 | 21.51% fewer, 5 of 5 texts better
all | 6485 | 1.1761 0.3488 0.3350 | 3.97% fewer, 4 of 5 texts better
```

Bits a byte: the node alone, the model's whole tokens, the two multiplied.

## What they are, and are not

- **The model**: Qwen2.5-Coder-7B-Instruct, `q8_0` GGUF (SHA-256
  `b36a4e1c3ddf2ba6fd5501b926128e5fc6430881caaff07e9629bd18f06f685f`), under llama.cpp's server
  (build b13559, `-c 32768`), on 2026-12-26: `served lists` then `served looks`, a pass a token. Those lists are 162 MB and are not kept; anyone with the open
  model can make them again, then `served records SEED LISTS OUT`.
- **Small.** Five texts, 6.5 KB, read once: no spread is known. By text the gain runs from 14%
  to 33% shown nothing, and from -0.4% to 11% shown the tape.
- **Judged text.** These five are among the texts the node chooses its cards by. The cards are
  worth little here (the recall alone reads them 22.1% fewer), but it is not text no choice has
  seen.
- **One of the five has a near-copy in what the node learned.** The tape holds two programs
  titled "Fast clock": one is the fifth text here (`judge-3ca3d0fa2d5db800`), the other is
  learned, and 30% of the judged one's bytes are whole lines of the learned one (a run of 226
  bytes; the other four share 2% to 9%, the ordinary lines of the language). An outside review
  found it on 2026-12-29. That text gains the most (33%). Read without it, the other four give
  **18.41%** fewer shown nothing and **1.97%** shown the tape:

  ```
  all | 5470 | 1.1957 0.6322 0.5158 | 18.41% fewer, 4 of 4 texts better
  all | 5470 | 1.1957 0.3206 0.3142 | 1.97% fewer, 3 of 4 texts better
  ```

  (Move the fifth text's two files aside and run the same commands.) A recall is meant to
  find such a copy, and a device's own text is full of them; but a figure for text the node
  has not seen should not rest on one, so both are given wherever the first is.
- **The best case.** The tape is in a language the model was never trained on. Rows on this
  project's own notes (3.7% shown nothing; 0.3% once the model is shown others of them) are in
  `docs/loom.md`; their records are not kept here, as the node for them learns from 520 KB of
  text that is not the tape.
- **One node beside one model.** Nothing here crossed between devices.
