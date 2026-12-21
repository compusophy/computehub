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

## What it says (corrected the same day)

The first reading of these runs was wrong in four places. Rechecked from the raw marks, with the
rules replayed 1,500 to 2,000 times at each task's measured odds:

- **The colony did not lose; it tied.** Ψ = 0.85 compared 111 attempts with 78 on a list whose easy
  tasks run out. Given the colony's whole budget, the lone member expects 23.1 solves and the two
  copies 23.0: Ψ = 1.00.
- **A tie was the most it could show.** The members were copies of one model, the tasks one-shot and
  independent, and 97% of failures (389 of 401) left nothing another member could build on.
- **The threshold rule is unproven.** Replayed, it adds nothing to a lone member and about 2 solves
  to a pair; a run's own spread is about 3. Paired by task, no comparison here passes p < 0.05. It
  did not leave the hard tiers alone either: they took 31-37% of attempts under every rule.
- **Free coordination was ahead until our own wording stopped it.** It had 14 solves at 5 minutes,
  when the others had 3 to 10. A failed attempt was shown to the members as the bare word `check`,
  and nothing said it meant failed: 22 of their 29 notes call failures pending or in check. They tried nearly
  every task once, then waited for a checker that had already answered.

What stands:

- **The laptop solved nothing.** At its measured speeds a whole app would take its 9B 14 to 20
  minutes. A short job (200 tokens in, 40 to 60 out) took the 4B 22 s and the 9B 40 s, both at once.
- **Checking is not work worth handing over.** From claim to verdict, the push and the check
  together take 0.6 s.
- **Half the tasks measure nothing.** 29 of the 60 were never solved in 509 makes, all of tier 4
  among them.

## A toy with no model in it

A delivery route through 1,000 random stops, shortened by members that share only a log of
improvements, each one checkable and replayable by anyone. Run on the laptop in virtual time, on two
batches of maps (160, then 120) not used to tune it.

| same clock, against the strong device alone | extra speed | gain, 160 maps | gain, 120 maps |
|---|---|---|---|
| all four devices, not sharing | +25% | 0% | 0% |
| + laptop, first merge rule | +13% | -25% | -24% |
| + laptop, first rule, sharing 4x as often | +13% | not run | -1% (-4 to +3) |
| + laptop, never-worse rule, 4x as often | +13% | +9.5% (6.5 to 12.6) | +8.7% (5.4 to 12.0) |
| all four, first rule, 4x as often | +25% | not run | +2% (-1 to +5) |
| all four, never-worse rule, 4x as often | +25% | +18.1% (15.1 to 21.3) | +14.9% (11.9 to 18.0) |

| same total work, 160 maps | over the best route |
|---|---|
| two copies of one kind, sharing | 11.6% |
| the best kind alone, free to start over | 10.5% |
| two different kinds, not sharing | 12.0% |
| two different kinds, sharing | **5.6%** |
| one machine that can do both kinds | 5.5% |

- **Weak devices add about two thirds of their speed, but only if the merge protects the strong
  one.** Under the first rule 59-66% of the marks collided and the strong device's own work was lost;
  sharing more often only cancelled the damage. The never-worse rule: replay mine onto theirs and
  theirs onto mine, keep the better.
- **Different kinds sharing finds beat the best kind alone on the same work,** on all 280 maps. Copies
  did not, and neither did different kinds that kept their finds to themselves.
- **A route is one loop, so its parts collide.** Work whose parts touch only their neighbors should
  merge better.
- **One machine that can hold every kind ties with the colony.** More machines add speed; different
  minds add the rest.
- The laptop's 13 is its share of the pool's fractal; the two old machines' 8 and 4 are guesses.

Fuzzing found the same with real programs (EnFuzz, USENIX Security 2019): on equal cores and hours,
different fuzzers sharing finds beat every single one, and without sharing they found 32% as many
bugs.

## Next (proposed, not decided)

1. Work with parts and a score, where a small improvement counts and others can build on it, and
   small enough that the weakest device finishes many tries an hour.
2. Members that differ: plain search on every device, and small models that suggest new ways to
   search.
3. Two numbers, kept apart: how much each device adds on the same clock, and Ψ on the same work.
4. A caution on 2: matched by tokens, model-driven evolution beat plain sampling by 5% or less on 12
   of 15 pairs, and by 23-28% on the other three, all one geometry problem (arXiv 2610.23977). The
   problem decides.
