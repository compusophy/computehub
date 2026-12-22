# The loom: a model no one owns (2026-12-22)

compusophy, 2026-12-22: circle packing is over ("we're not trying to solve geometry problems,
we're trying to make a model"); then: can the model be universal instead of trained for one
task, as the loom's punched cards made one machine weave any pattern? This is the answer
proposed that day, what was measured for and against it on the old laptop, and what was built.
Nothing here ran on compusophy's PC.

## The idea

A model today is welded into one owner's weights: nothing can be added to it without training
the whole again, and two devices' weights cannot be pooled without damage (measured below).
Jacquard's loom kept the pattern apart from the machine. The same cut here:

- A **card** is anything that gives each next byte a chance: a count of what follows each run
  of bytes (a phone makes one in seconds), a small network a laptop trained, a large open model
  on a graphics card. Text, code and images are all bytes, so one job covers everything:
  predict the next byte, scored in bits.
- The **loom** mixes the cards' chances, weighing each card by what it has predicted so far.
  Only chances meet, never weights, so cards of any kind, size and maker mix.
- A card stays where it saves bits. A node keeps one only if its own mix then reads text it
  holds out in fewer bits, and credits the card's maker with the bits saved: the share of a
  cooperative, measured by each member for itself, with nothing to agree on.
- A loom is itself a card: my devices' mix is one voice in a larger mix. The fractal rule.

The mathematics is old and proven: a mix that weighs N predictors by their past chances never
spends more than log2 N bits over its best member, over a whole text (Solomonoff; prediction
with expert advice), and where the members know different things it beats every one of them.
So "any device, however weak, added to the strongest, beats the strongest alone" is a theorem
up to those few bits, on one condition the measurements below make plain: the weak device must
know something the strong one does not. The compressors that held the Hutter Prize for years
are such mixes of many small models. What has not been built, as far as a search that day
found, is the mix as a released swarm with bits as its currency.

## What was measured

All on the laptop (8 threads, 16 GB). Text: the 2,953 verified applang programs of the October
nights with the repo's own, programs of held-out task families left out.

**Our model against counting.** `tiny` (1 M parameters, 130 minutes, a sixth of the text read
once) loses to counts of the same tokens, and nothing either writes compiles (0 of 100 each):

| predictor | held-out nats a token | a byte |
|---|---|---|
| tiny | 2.836 | 1.287 |
| counts, 3 tokens | 2.645 | 1.200 |
| counts, 6 tokens | 2.164 | 0.982 |

**Mixing predictions works.** Over all 207,028 held-out tokens, each card's weight coming only
from the tokens before (a twentieth of the weight handed round after each, so a card that fell
behind can come back):

| | nats a token |
|---|---|
| counts (6 tokens), the best card alone | 2.164 |
| trusting each card by all it has seen (Bayes) | 2.164 |
| tiny + counts, weight handed round | 1.736 |
| every card (tiny and counts of 2 to 6 tokens) | 1.723 |
| fixed weights fitted on the first half, scored on the second (counts alone there: 2.152) | 1.701 |

A card far worse alone (2.836) takes 20% off the best one's bits, because they are wrong in
different places. Plain Bayes only finds the best card; the gain needs weight that moves.

**A card a phone can make improves a real LLM.** Qwen3.5-9B on the laptop's CPU, shown two
training programs, reads the first 8 held-out programs (12,513 bytes) at 0.372 nats a byte:
2.3 times better than the counts (0.860 there). Mixed with them, at the places where both
tokenizers end a token: 0.315, 15% under the strongest alone (13% to 16% at every share tried,
0.01 to 0.2). Adding tiny as a third card gives nothing more (0.319). A small sample; the
direction is not in doubt.

**Pooling weights fails.** One model on two devices, the weak a quarter of the strong's speed:

| how they pool | strong alone | pooled |
|---|---|---|
| the mean of their weights (two processes, 25 minutes) | 3.76 | 3.92 |
| each adds the other's weight changes (simulated, no shared cores) | 3.89 | 4.02 |

Both rules leave the strong device worse than alone (the second in a clean test: alone for
the same total work reaches 3.77). Devices share what they predict, never their weights.

## What was built

`programs/loom`, plain Rust that asks nothing of an operating system. A node holds text
(`tape`: chunks named by their hash; a chunk's name alone says whether it is learned from,
judged on, or only tested on), its own counts of that text, and the cards it keeps. A card
(`card`) is a small network over bytes that names the card it grew from, so cards form a tree
anyone inherits from; its name is the hash of its bytes. Three rules, the same between a node
and its own work as between nodes (`node`):

- **Keep:** a card, its own or one heard, only if the node's mix then reads the judged text in
  fewer bits (by 0.2% or more); in its parent's place if that reads as well. Its maker is
  credited with the bits saved. Past what the node can hold, the card it would miss least goes.
- **Tell:** what it kept, to each neighbor that has not heard.
- **Work:** train a card further (half the time the best known, half the time a new one) and
  offer the child to itself by the first rule. A card has to ripen: a line is dropped only
  after 600 steps with nothing kept (dropping after four refusals wasted four fifths of the
  work, the first thing the simulation showed).

Nothing is agreed on and no one is asked: each node judges by its own measurement, a node that
knows nothing inherits from one that does, and what a node holds only gets better.

`lab`'s `loomsim` runs many such nodes in ticks, every step on all threads so nodes never fight
over cores. First arms (1.5 MB of the programs, 100 ticks of 25 steps, bits a byte on 31,597
bytes never used to choose anything; counts alone: 1.592):

| arm | the strong node |
|---|---|
| alone | 1.435 |
| with a weak node (a quarter of its speed, cards a third the size) | 1.435 |
| alone, the pair's total work | 1.426 |

The weak node's card, trained on the same text, knew nothing the strong one's did not, and the
strong node's rule refused it: no gain, and no harm. It agrees with the Qwen result from the
other side: a weak device adds by what only it knows (other text, another kind of card), not
by being the strong one in small. Tried and taken out: training a card hardest on the bytes
the node's counts get wrong (1.455 against 1.435).
