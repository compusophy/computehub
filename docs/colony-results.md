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

## Packing circles: a weak device counts when the job is long (2026-12-21)

The first problem of the shape asked for below: circles of any size packed into a square, the sum
of their radii as large as can be. `programs/circles` searches and checks, the pool carries finds
between devices, and DESIGN.md ("The first colony that works") says how. The best known scores are
Packomania's.

How it was measured: on the laptop, with the member that ships, in simulated time. A member has a
speed, its clock is its work over that speed, and it hears only what was told before its own
clock. Speed 1 is one core of compusophy's PC; the laptop gives four members of speed 0.27 (its
share of the fractal), and the old machines' three are guesses. Arms share their seeds, and each
95% interval resamples them.

**On a short job weak devices add little.** 32 circles, time to reach the best known, 400 runs an arm:

| devices | speed added | time to the best known | faster (95%) |
|---|---|---|---|
| the strong one alone, eight cores | | 26.0 M steps each, 0.2 s | |
| + the laptop | +13.5% | 24.8 M | 4.4% (-0.2 to 9.4) |
| + the laptop and three old cores | +25% | 24.1 M | **7.5% (2.3 to 13.1)** |
| the same devices, telling each other nothing | +25% | 25.0 M | 3.9% (-4.0 to 12.1) |

At 75 circles nobody reaches the best known in the time given (100 M steps a strong core, under a
second), so what counts is how close the colony is by then; 64 runs an arm:

| devices | under the best known | gap smaller than the strong one's (95%) |
|---|---|---|
| the strong one alone, eight cores | 0.241% | |
| + the laptop | 0.243% | -1% (-4 to 1) |
| + the laptop and three old cores | 0.240% | 1% (-3 to 4) |
| the same, and who falls far behind helps the best | 0.231% | 4% (1 to 8) |
| the same devices, telling each other nothing | 0.310% | **-28% (-41 to -18)** |
| two more strong cores instead, also 25% more speed | 0.236% | 2% (-4 to 8) |
| the same eight cores, each 25% faster | 0.203% | **16% (8 to 23)** |

So it is not that the weak are weak: two more strong cores add no more than they do. On a job this
short what counts is how fast each member is, not how many there are.

**Why: a line has to ripen.** From one member's own times at 32 circles (300 runs), a line needs about
10 M steps before it can reach the best known at all, and another 122 M on average. Every member
pays the first part itself, however many there are. Eight strong cores are done after 25 M steps each,
when a laptop core has made 7 M. The longer the job, the less that first part weighs:

| strong cores | the job takes them, each | the laptop makes it faster by | so of its speed counts |
|---|---|---|---|
| 1 | 132 M steps | 64% | 59% (46 to 74) |
| 2 | 70 M | 24% | 44% (32 to 58) |
| 4 | 40 M | 7% | 26% (16 to 37) |
| 8 | 25 M | 1.4% | 11% (5 to 19) |
| 16 | 18 M | 0.2% | 2% (1 to 6) |

That is worked out, for members that tell each other nothing. Measured, 200 runs an arm:

| devices | speed added | time to the best known | faster (95%) |
|---|---|---|---|
| one strong core | | 139 M steps, 1 s | |
| + the laptop, sharing | +108% | 96 M | **45% (22 to 71)** |
| + the laptop, telling each other nothing | +108% | 86 M | **62% (45 to 81)** |
| + a second strong core, sharing | +100% | 91 M | 53% (31 to 79) |

So on a job of one second the laptop is worth a second strong core, and 57% of its speed counts where
the table said 59%.

One line of arithmetic holds all of it. If a line takes w steps to ripen and T in all, on average,
then k members that tell each other nothing do T / (T + (k - 1) w) of what one of their joint speed
would. With w = 10 M and T = 132 M that is within two points of what the 300 runs say for every k from
2 to 64: 93% for two, 65% for eight, 17% for 64. A colony pays while the job is long beside k w.

**One shared packing is no way round it.** If all work on the best packing at once, is a slow device's
try worth as much as a fast one's? 75 circles, the same total work in the same time, 64 runs an arm:

| members | all on the best packing | each on its own |
|---|---|---|
| one, four times as fast | 0.245% | |
| four | 0.286% | 0.349% |
| sixteen, a quarter as fast | **0.529%** | 0.714% |

No. A gain takes a walk of many steps, each from where the last one led, and sixteen slow walks are
not one fast one.

**All twelve sizes at once,** as the colony really works: 500 M steps a strong core (4 s), 12 runs an arm,
the average over the sizes, where one nobody has begun counts as 100% under:

| devices | under the best known | smaller (95%) |
|---|---|---|
| the strong one alone, eight cores | 28.6% | |
| + two more strong cores (+25%) | 26.5% | 7% (-2 to 17) |
| + the laptop (+13.5%) | 24.5% | 14% (5 to 26) |
| + the laptop and three old cores (+25%) | **22.4%** | **22% (7 to 37)** |

Here many hands count for more than fast ones: each picks its own size, so seven slow members open up
sizes that nobody else is on.

**The same total work,** one member doing it all against eight that share it:

| members | 32 circles: work to the best known | 75 circles: under the best known after 800 M steps |
|---|---|---|
| one, eight times as fast | **132 M steps** | **0.17%** |
| eight that share | 204 M | 0.26% |
| eight that tell each other nothing | 207 M | 0.32% |

300 runs an arm at 32 circles, where the eight took 1.55 times the work (95%: 1.34 to 1.79); 40 runs
an arm at 75.

What it says:

- **Any device adds, however weak, if the job lasts** or it has a size to itself. The short jobs above
  last under a second on the PC; the colony's own, 50 to 200 circles, go on for hours or days. That
  they count in full there is what the arithmetic says, not yet a measurement.
- **Sharing pays on the hard sizes.** At 75 circles the same devices end with a gap 23% smaller (16 to
  29) when they tell each other what they find. At 32 it makes no difference that shows.
- **It is not emergence.** On the same total work, one fast member beat eight that share. Ψ is below
  1 here: the colony is worth having because the devices are there, not because they are many.
- **40 circles are 29 times the work of 32** (3,798 M steps a record; 64 runs of up to 3,000 M), but
  ripen later too (the soonest took 175 M). There the laptop and the old cores, telling nothing,
  should add a quarter of their speed to eight strong ones, against a tenth at 32.
- **Work where every piece counts has nothing to ripen:** the pool's fractal, where the laptop added its
  whole share; scoring ways to search, checking, making examples to train on. A weak device is
  worth all its speed there from the first second.

**The records.** The laptop reached the best known for 26 circles (2.635983084918) and for 32
(2.939572771206), the two cases Google's AlphaEvolve worked on: matched to 12 digits, not beaten.
With a better way to search it later matched five more and passed one (below).
In the browser, four of the PC's cores reach the best known for 10, 20, 26, 32 and 40 circles within
20 seconds of the window opening.

**Two real devices,** on the live site. The window was opened on the PC only. The linked laptop joined
within five seconds and gave two cores (its browser went from 14% of one core to 212%), 60 million
steps a second beside 528 from four of the PC's. Half a minute in, the best packing of 50 circles,
0.03% under the best known, held 18 circles from the laptop and 32 from the PC. The window closed; the
laptop worked on for about a minute, then stopped by itself.

**What did not work,** measured before the fault below was fixed and not again since:

- Each device bettering its own patch of one packing: none of 48 merges at 100 circles worked, and
  at 200 it did worse than no sharing at all.
- Members made different on purpose, by temperament or by the one kind of change they make: both did
  worse than all alike.
- Always building on the best: the slowest rule at 26 and at 32 circles. The members herd.

**A fault the first numbers held.** A circle flung far by a deep overlap could land on one the
optimizer was not watching, so the search believed a score its circles did not have and chased it:
21% of the time at 60 circles, 14% at 32. No false find was ever told, since each is checked
exactly; it cost work. Fixed, 32 circles take 137 million steps a record instead of 199, and 60
circles end 0.27% under the best known instead of 0.43% on the same work.

**A machine without a graphics card** spent 3 to 4 of the laptop's 8 threads moving the desktop's
grain. It now holds still where the processor draws, and the idle desktop takes 1% of one.

## Do small models suggest better ways to search? (2026-12-21)

A way to search is one to four moves from a menu: which circle, what happens there, how far around
it, how much. The laptop's own models were shown the menu and our own way (0.55% under the best
known), and asked for a better one. Every way was scored alike: 60 circles, 50 M steps, the same 8
starts.

| where the ways come from | ways | mean, under the best known | the best of them | better than ours |
|---|---|---|---|---|
| small blind changes to ours (a word in four drawn anew) | 40 | 0.63% | 0.36% | 50% |
| the 9B | 30 | 0.69% | 0.31% | 30% |
| the 9B's own words, dealt out again at random | 30 | 0.71% | 0.34% | 27% |
| larger blind changes to ours (a word in two) | 40 | 0.72% | 0.28% | 32% |
| the 4B | 29 | 1.01% | 0.39% | 3% |
| drawn at random from the menu | 60 | 1.12% | 0.42% | 5% |

- **The 4B is no better than chance** (0.11 ahead; 95%: -0.07 to 0.28).
- **The 9B beats chance and ties with blind changes.** Against ways drawn at random it looks
  clever (0.42 ahead; 0.28 to 0.57). But it had seen our way, and staying near a good example is
  enough for that: blind changes to ours do as well, and so do its own words shuffled. The control
  is what tells the two apart.
- **Shown everyone's scores, the 9B still loses to dice.** Its second thirty saw the six best ways so
  far, the three worst and ours, each with its score. All three rows below had the same to go on:

  | second round | ways | mean, under the best known | the best of them | better than ours |
  |---|---|---|---|---|
  | the six best and ours, their moves dealt out again at random | 60 | **0.46%** | 0.29% | 78% |
  | the 9B | 30 | 0.54% | 0.31% | 63% |
  | the six best with a word in four drawn anew | 40 | 0.64% | 0.31% | 48% |

  It beats blind changes by 0.10 (95%: 0.00 to 0.20) and loses to the deal by 0.07 (0.01 to 0.14). The
  deal was added after the first two were in.
- **Mixing what already works beats changing it.** The dice that deal whole moves know nothing but
  which ways scored well, and four in five of their ways beat ours. That needs many tried ways to
  draw on, which is what a colony has (and one machine that remembers them could have).
- **Blind change and scoring do work.** The best way of each kind was scored again on starts it had not
  seen, 32 at 60 circles and 16 at 100:

  | the best of | 60 circles (ours 0.62%) | 100 circles (ours 0.53%) |
  |---|---|---|
  | larger blind changes | **0.29%** | **0.29%** |
  | the 4B | 0.43% | 0.43%* |
  | small blind changes | 0.46% | 0.42% |
  | the 9B's words shuffled | 0.48% | 0.45%* |
  | the 9B | 0.48% | 0.53%* |

  (* not beyond chance.) So 40 blind tries, a minute of the laptop, halved the gap that our own way
  leaves, at both sizes.
- **More rounds of it add little.** Twelve rounds of mixing and changing on the laptop, 14 minutes and
  300 ways, brought the best from 0.56 to 0.50 of our gap at 60 and 100 circles together. This menu has
  about that much to give. What the best agree on: shake a small patch around a large circle; put a
  small circle into the roomiest free spot; mirror a patch. Turning two that touch around each other
  (a quarter of our own tries) is gone.
- **What it found holds where it was never bred.** Five of the best were tried on starts none had seen,
  at six sizes, up to ten times longer. All five beat ours at 32, 40, 60 and 100 circles. The best of
  them is three moves: shake a small patch around a large circle, shake one around a small circle,
  put a small circle into the roomiest of 40 places.

  | circles, steps a start | starts | ours | the found way | its gap, of ours (95%) | at the best known: ours, found |
  |---|---|---|---|---|---|
  | 32, 40 M | 160 | 0.296% | 0.080% | **0.27** (0.21 to 0.34) | 20, **92** |
  | 40, 400 M | 64 | 0.135% | 0.031% | **0.23** (0.17 to 0.30) | 2, **23** |
  | 60, 500 M | 32 | 0.244% | 0.045% | **0.18** (0.11 to 0.27) | 0, **5** |
  | 100, 1,000 M | 16 | 0.261% | 0.112% | **0.43** (0.35 to 0.52) | 0, 0 |
  | 150, 1,000 M | 16 | 0.367% | 0.190% | **0.52** (0.40 to 0.65) | 0, 0 |
  | 200, 1,000 M | 8 | 0.496% | 0.305% | **0.61** (0.45 to 0.83) | 0, 0 |

  (At the best known: within 0.001% of it. As the best of five it is flattered a little.)
- **Bred longer, it got simpler.** Twelve more rounds, each way scored on longer runs (150 M steps at 60
  circles, 300 M at 100; 307 ways, 43 minutes), ended on two moves: shake a small patch around a large
  circle, and half as often put a small circle into the roomiest of 40 places. On the same fresh starts
  as above it ties with the three moves (0.35 of our gap over the six sizes, against 0.34). So the menu
  has nothing more to give, and the simpler one is the one for the program.
- **So the old laptop's best gift was a method, not its speed.** The member that ships gets to the best
  known at 32 circles within 40 M steps 21% of the time, the found way 57%: by the arithmetic above
  about three times as fast, and about five times at 40 circles. (Read again on 2026-12-28: the 21%
  is what the ripening rule above gives, 1 - e^(-30/122), not a count; the bench row counted 20 of
  160 starts, 12.5%, which would make the found way about six times as fast. The five times at 40
  circles comes out anywhere from 4 to 14 by the assumption made.) Half an hour of dice there is
  worth more to the PC than every other device in the house, which together add 25%. This is the
  test bench; the real member comes next.
- **No model is wired in.** A suggestion takes the laptop's 9B 29 s of its whole processor and a
  blind change nothing, while scoring either takes 3 s.

## A better packing of 200 circles than the best known (2026-12-21)

The laptop, alone, with the way its own dice found: sixteen starts a size, 10,000 M steps each, under
four minutes a start on one of its eight threads.

| circles | starts at the best known | the nearest | the middle start | the mean |
|---|---|---|---|---|
| 50 | 15 of 16 | the same packing | 0.000% under | 0.002% |
| 60 | 13 | the same packing | 0.000% | 0.008% |
| 75 | 4 | the same packing | 0.041% | 0.041% |
| 100 | 0 | 0.002% under | 0.014% | 0.033% |
| 120 | 1 | the same packing | 0.028% | 0.033% |
| 150 | 1 | the same packing | 0.030% | 0.049% |
| 200 | **2 past it** | **0.008% over** | 0.059% | 0.073% |

(The same packing: the sums agree to about 3 in the twelfth decimal, the last one printed.)

**200 circles: the radii add up to 7.495444208212,** where the best known, Packomania's (page of
17 November 2026), is 7.494814206340. `docs/packings/csqv200.pck` holds it to 36 digits, in Packomania's
own form: the largest radius, the author, then x, y and radius a line, the square centered on 0.

- **Checked three ways.** In whole numbers of 2^-48 of the side, nothing rounded, by two programs that
  share no code: every circle in the square, no two overlapping. Then solved to 45 digits from its
  contacts, and checked again from the written file. Read exactly at the 36 digits it is written in,
  250 of its 19,900 pairs overlap by rounding, the deepest by 1.8e-36 of the side: the circles
  touch, and the last digit rounds. With every radius 1e-36 smaller none overlaps and none leaves
  the square, and the sum still passes the best known by 6.30e-4 (found by a reader who wrote none
  of it, 2026-12-28, who also found the file is the one sent, and Packomania's list of what waits
  shows it came: "22-Dec-2026 07:44 | compusophy | csqv | 1 new candidate for 200").
- **It is a true local best.** 600 contacts, three a circle, so they fix every number; each contact's
  force pushes. No small move makes it better.
- **It may be the best there is.** The eight nearest starts went on ten times longer, half an hour
  each. Five of them ended on this same packing (turned or mirrored; every circle within 10^-12) and
  none on a better one.
- **What it is not.** Proven: we know of no proof for any size this large. The score to beat is what
  one public table lists; a better one may lie unpublished. Packomania's own queue holds a batch from
  1 December, 5,029 candidates between 111 and 10,002 circles, that may well include 200. And it is
  one laptop with a good method, not a colony: eight threads that told each other nothing.

## Next (proposed, not decided)

1. **Make the method itself something the colony finds.** A way to search, written as a small applang
   program, is scored the same to the last bit on every device, so anyone can check a claim by
   running one start of it again. Each score is a job of seconds with nothing to ripen, so the weakest
   device counts in full, and a better way makes every strong one faster: dice and a menu alone gave
   three to five times. Dice, a person and a model all join alike: they put a program in, and the
   scores decide. A menu gave the models nothing to say that dice did not; a program might, and
   applang is what our own model writes. Always beside blind mixing and change, as many of each.
2. **Open the ladder to every size, not twelve.** With many sizes at once the weak counted most, each
   on one nobody else was on; every size has a public score to pass, and a record is a record
   whoever's device finds it. Some have been soft: a plain solver on a home PC beat ten at 101 to 114
   circles by 2.4 to 5.4% this year (arXiv 2609.05093).
3. **Have each device take work that lasts long enough for its speed.** It can tell by itself: if its
   lines never get as far as what it hears, the job is too short for it.

A caution on 1, from the two papers nearest to it. Matched by tokens, model-driven evolution beat plain
sampling by 5% or less on 12 of 15 pairs, and by 23-28% on the other three, all one task (arXiv
2610.23977). And the paper on those ten records credits a language model in its title, but its own
table marks all ten as beaten by the program it started from, before the model changed anything; its
14 rounds then added 1% to the total. The problem decides, and so does the control.
