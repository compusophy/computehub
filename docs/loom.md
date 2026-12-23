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

## Cards that are programs: methods

compusophy, 2026-12-22: "Start on cards." Every gain above came from a card of another kind,
so a card need not be a network. A **method** (`programs/loom/src/method.rs`) is a few bytes
that say what to look at before a byte and where to have seen it: `word@here` (what followed
this much of a word earlier in this text: the names already written), `first+last2@tape` (the
line's first word and the two bytes before, anywhere in the text learned from). Its parts: the
last 1 to 8 bytes, bytes further back, the word being written, the word before, the line's
first word, the line so far, its indent, the column, how many brackets are open, whether a
quote is, the last mark. Each device counts what followed that sight in its own text, so the
way to look travels in about 30 bytes and the knowledge stays where it is. A method only
sharpens what the device's plain counts say (where it has seen nothing it says what they say),
and is kept by the rule every card is kept by. A node tries ten methods known to help
somewhere, then ones it keeps changed a little by chance: dice.

On the laptop, one thread, the same 1.5 MB of programs (bits a byte on 32 KB of whole held-out
programs; a network line trains 25 steps a tick on 8 threads, a method costs one count of the
text to try):

| what a node has | bits a byte | took |
|---|---|---|
| its counts alone | 1.543 | |
| methods only, 8 kept, 60 tries | 1.160 | 14 s |
| methods only, 16 kept, 300 tries | 1.145 | 36 s |
| methods only, up to 32 kept, 600 tries | 1.124 | 61 s |
| networks and methods, 8 kept, 100 ticks (2 networks, 6 methods) | 1.151 | 4 min 44 s |
| four nodes, methods only, 16 kept each, 300 tries each | 1.110 to 1.117 | 3 min 11 s, all four |

Methods take a quarter off the counts' bits in seconds, where ten minutes of network training
took a tenth; the networks then add about half a percent on top. Dice found ways nobody wrote
(`last3+line+depth+mark@tape`, `last2+prev+first+line@tape`). And here a crowd on the same
text does add: four nodes that tell each other what they keep are at 1.150 after 60 tries each,
where one alone is at 1.189 after 60 and needs about 240 to get there. A search by dice is
shared by as many as join: it adds up (the same total tries reach the same place), which the
training of one network on one text never did. With different text on each node the methods
cross too: after 100 tries seven of the eight methods node 0 keeps were made by the others,
filled with its own text, and a quarter of its saved bits are theirs (1.394 against 1.402
alone).

So the weakest device's best gift is a method: seconds to find, bytes to send, checked by
every device that hears it on its own text. Next: a richer language of sights, a model that
writes methods (held to dice that deal out the same parts again), applang's own lexer and
parser as a card (it needs the plain counts' whole spread of chances, and the lexer out of the
lab).

**A better mix is a small lever** (`lab`'s `mixlab`, the 16 methods of the 36-second run held
still, 33,794 test bytes). The mix as it is adds the cards' chances, so it is never surer than
its surest card: 1.143. One that multiplies them (each card's chance raised to a weight learned
as the text is read) reads 1.124 cold and 1.107 once its weights have settled on the judged
text, 1.102 with weights picked by the kind of the last byte: 3% better, for every card's
chance of every byte at every place (257 numbers where the mix as it is needs one). Deciding a
byte a bit at a time, as the compressors that mix many models do: 1.120. Two ideas made it
worse: stacking the methods so each sharpens what the others made (1.48 at best: a common
sight overrules a rarer, better one), and making a method defer more to the plain counts (1.154
to 1.196 to 1.373 as it defers 3 and 100 times more). So a method should say what it sees
outright and the mix should choose between them, as now; the mix stays.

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

A node in a tab tries a method with every slice of training, keeps up to twelve cards, and its
window shows each method as its own text and what it was changed from. In a browser, thirty
seconds after the window opened: 1.669 bits a byte against 2.502 for counting alone, a third
of the bits saved, by eleven methods and one network (networks alone had saved 8% in fifty
seconds).

Not built yet: cards four times smaller (8 bits a weight); the loom writing; a node's cards
kept across a reload.

## The public loom: joining with no code

A person may switch on "Join the public loom" in the window. Their tab then meets the tabs of
other people who chose the same, through the signalling function: it asks whether a tab waits
(`seek`); if one does it answers that tab's offer as a paired tab would, else it leaves its own
(`wait`) and asks for the answer, seeking again each time so two that arrive together still
meet (and if each answered the other, both drop the same one of the two links). Three such
links at most; it is off again when the page reloads.

A public link is to a stranger and is nothing like a paired one (`programs/pool/src/hub/
public.rs`):

- Only what a card needs crosses it, either way: a card's offer, the asking, its parts, and the
  ping that keeps a link alive. A job, a question to the model a tab shares, what a device is,
  a bond, the colony's finds and both trails are dropped at the hub, at the one place where
  messages leave and the one where they come in. No trail crosses, so a stranger neither starts
  nor keeps going a node here.
- It is never pinned, bonded or kept.
- Only methods are offered to it or given: they hold no text. Never a network, which is trained
  on the device's own text and may remember it. A card of more than 512 bytes is not taken from
  one.
- What a stranger sends can use up only a stranger's share: 256 offers a link, 16 cards waiting
  to be judged (after the person's own devices' cards), 60 messages a second, past which the
  link is closed. A name is held to be seen only once its card came whole, so offering it and
  sending rubbish spoils nothing.
- A link's number is never used again, and one that was ever public stays so to the hub: closed
  here, nothing crosses it and the page saying it opened again opens nothing.

That last rule came from a review done before it shipped. As first written, a public link the
hub had dropped (the stranger went quiet for 15 seconds) was forgotten, and a stranger who then
opened a fresh channel on the same connection was taken for a paired device: it could have
started workers, asked the shared model and raised the trails. The same review found a name
could be spoilt by offering it, that a stranger could fill the queue this person's own devices
use, that a tab could be handed its own offer, and that the hub's count of its posts ran past
the 16 bits the page answers with (after 65,535 posts it would have gone deaf: about six days
of the public place). All fixed, each with a test.

Known and left: a card's maker is what the card says (a stranger can sign a method as anyone);
whoever asks the function can read a waiting offer, which holds the tab's addresses and key;
one tab that keeps seeking can take every waiting offer and answer none.
