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

**A card a phone can make improves a real LLM.** Qwen3.5-9B on the laptop's CPU, each time
mixed with counts at the places where both end a token (weight handed round as above):

| held-out text | Qwen alone | counts alone | mixed | bits saved |
|---|---|---|---|---|
| 12 applang programs, 23,633 bytes; Qwen is shown two training programs | 0.369 | 0.875 | 0.316 | 14% |
| the first 2,000 bytes of 12 Rust files of this repo; Qwen sees only the file so far | 0.707 | 1.403 | 0.624 | 12% |

Nats a byte. The applang counts are of 6 tokens over the training programs; the Rust counts
are of 8 bytes over the repo's other 247 Rust files (3.5 MB), made in 58 seconds on one thread
of the laptop. In both the LLM is about twice as good as the counts alone, and the counts still
take an eighth off its bits, at every share tried (12% to 15% and 10% to 13%, for 0.01 to 0.2):
they know this text's own names and habits, which no general model was trained on. Adding tiny
to Qwen and the counts gives nothing more (0.320).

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

**Four nodes that each hold a different quarter of the text to learn from** (all judge and are
tested on the same held-out text). Node 0 with its quarter, alone, ends at 1.654 (its counts
alone: 1.980). In the swarm it ends at 1.610, 2.7% fewer bits, holding six cards by three
makers; a third of the bits its cards saved it were saved by cards the others made, and every
node's ledger credits the others (only node 0 was also run alone). A real gain and a small
one: the four quarters are the same kind of text. And they
talk too much: 169 MB of cards crossed in 100 ticks, each child told at once. A node should
tell what has lasted, not every step of a line.

**Four nodes on the same text** leave each about where it would be alone: node 0 ends at 1.432
against 1.435 alone, the others between 1.447 and 1.455 on other seeds. Cards cross and some
are kept (a sixth of node 0's saved bits are another's), but four learners of one text know
much the same. It is the pair's answer again, with strong nodes.

**The first node leaves halfway** (the one a maker would run). The other three go on as if
nothing had happened: 1.472, 1.486 and 1.466 at tick 70, and 1.440, 1.454 and 1.445 at tick
100, no worse than the same three in the run where nobody left (1.447, 1.455, 1.449), two of
them still holding a card the first one made.

## In the OS

The loom is the colony's second problem, beside Circles (`programs/pool/src/loom.rs`, the `loom`
program's `member` and `view`). A device runs one node, a worker on one core: the pool feeds it
text and the cards its links send, and reads back what it keeps. The pool judges nothing: it
offers each link the names of the cards its node keeps (at most every 30 seconds, so a card its
own child replaced meanwhile is never sent), a link that lacks one asks and gets it in parts,
checks the bytes against the name, and hands it to its own node to judge. The trail that starts
and stops it is the colony's, on a message of its own; while it lasts a device's workers are the
loom's node, else the colony's members. A profile keeps what it gives (a core or none, let loose
or not); cards are not kept across a reload: they come back from the links, or are trained
again.

Every node starts from the same 400 KB of verified applang programs (`web/tape/seed.txt`,
fetched when the loom is first wanted). The window also reads the text files of the home folder
when it opens and gives them to the node: what only this device knows.

Seen in a browser, two tabs of one machine linked by a code (2026-12-22): the first tab's node
read its judged text at 2.536 bits a byte by counting alone and at 2.32 fifty seconds later
with one card of its own (about 10 training steps a second on one core of a tab). The second
tab started its node by itself when the trail reached it, was sent the first tab's cards, judged
them by its own text and kept one: 2.145 bits a byte with a card it had not trained, credited to
its maker, while its own line was 400 steps old. Then the first tab was reloaded, which loses
its node and every card: thirty seconds later it read at 2.037, 19.7% under counting, holding
three cards the other tab had kept, one of them its own from before the reload. What a device
made comes back to it from its links.

Not built yet: cards four times smaller (8 bits a weight); cards of other kinds (a card as a
program any device runs and checks); the loom writing; a node's cards kept across a reload.
