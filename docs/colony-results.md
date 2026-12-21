# The colony's first runs (2026-12-21)

The first time members shared a found medium and no coordinator. The medium is a bare git
repository on the laptop. Every mark (a task, a claim, an attempt, a note, a goodbye) is a file
named by its content's hash. Members only add files, and git merges them by union. The maker
releases the tasks and then has no write path. `tools/colony` holds the member, `tools/colony/run.sh`
the runner. Every run used the same 60 held-out `iq` tasks (seed 7, ten per tier 1-6) and lasted
20 minutes. A task counts as solved when `iq::grade` passes it.

| run | members | rule | solved | tokens in + out | solves per 1M tokens |
|---|---|---|---|---|---|
| e1-solo | Qwen4 | greedy | 15 | 831k | 18.0 |
| e3-solo-threshold | Qwen4 | threshold | 21 | 920k | **22.8** |
| e2-greedy | 2 Qwen4 alters (+ laptop) | greedy | 19 | 1,361k | 14.0 |
| e2-threshold | 2 Qwen4 alters (+ laptop) | threshold | **25** | 1,286k | 19.4 |
| e2-free | 2 Qwen4 alters (+ laptop) | free (each decides from the marks, may leave notes) | 15 | 1,246k | 12.0 |

The rules:

- **Greedy:** take a fresh task, else the oldest repair, else the task with the fewest attempts.
- **Threshold:** the response-threshold rule P = s²/(s²+θ²). There is one θ per kind of work (make or repair, by tier band). Only a checker's verdict moves θ.
- **Free:** the model reads the situation and picks its act.

Qwen4 is Qwen4-35B-A3B on the 3090 at :8091, two slots. The laptop's members are Qwen3.5-9B
on its CPU and 4B on its GPU.

## What it says

- **Ψ < 1 at matched cost:** the best colony (two alters, threshold) solved 19.4 per million
  tokens. The best member alone with the same rule solved 22.8. Ψ on tokens is 0.85: no emergence.
- **Ψ_time = 25/21 = 1.19 on wall clock, which is not emergence either:** the single stream used
  one of the server's two slots, so the colony had idle GPU capacity to use. The control still
  owed is two alters with the medium off, each on its own task list.
- **The rule helps, alone or together:** threshold beat greedy by 6 solves in both settings
  (21 vs 15 alone, 25 vs 19 in the colony). θ learned the same thing every time: keep the easy
  tiers (make1 θ 0.5-1.3), shy from tiers 3-6 (θ 2.5-4.2). That is a scheduler that a lone member
  gets as fully as a colony does.
- **Free coordination is the worst:**
  - The two alters solved 14 in the first 4.3 minutes, then 1 in the next 15.7.
  - They spent 3.5 minutes and 450k tokens deciding.
  - Their 29 notes are division of labour as talk ("I take tier 1-2, others take tier 3+"), never
    as behaviour. They also believed attempts were "pending check" that had already failed.
  - This is what the research predicted: talk about coordination is not coordination.
- **The laptop added nothing:** at 3-4 t/s, each laptop member spent its whole 20 minutes on one
  make and was cut at the deadline (logged as E0905, the cut). The 4B once overflowed its 8,192
  context (E0904). Members that slow need hours, or work that reads rather than writes (checks,
  selection).
- **Noise:** each cell is one run. The threshold colony ran twice (23 with the laptop absent, 25
  with it present but idle). A gap of 4-6 solves out of 60 is within reach of chance until the
  cells are repeated.

## Next

1. The medium-off control: two alters, threshold, no shared marks.
2. Each cell three times, solves compared item by item (the sign-flip test).
3. Give the laptop read-heavy work and a run long enough to finish a make. That is where a
   different mind could pay its way: Ψ > 1 is plausible on dollars, never on tokens.
4. The ratchet test (docs/transition.md): the slope over a long stream of tasks, with the marks
   carried forward, against the best member with its own notebook. One episode, as here, cannot
   show it.
