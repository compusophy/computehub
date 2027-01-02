# The loom: a model no one owns (2026-12-22)

compusophy, 2026-12-22: circle packing is over ("we're not trying to solve geometry problems,
we're trying to make a model"); then: can the model be universal instead of trained for one
task, as the loom's punched cards made one machine weave any pattern? This is the answer
proposed that day, what was measured for and against it on the old laptop, and what was built.
Until 2026-12-23 nothing here ran on compusophy's PC; what ran there since says so. Where the
loom stands among what is known (75 references, each source opened by a skeptic):
`docs/literature.md`.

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
  credited with the bits saved. Past what the node can hold, the card it would miss least goes
  (the card just come, if that is the one: it was then not kept, and no one is credited).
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

## Cards that are free programs: looks

compusophy, 2026-12-23, of litelite's `modlite` and localharness's `rustlite`: "tell me what a
card language takes", then "keep going". A method can say only what its eleven parts say. A
**look** (`programs/look`) is a card that is a program, so anyone and anything can write a way
of looking nobody thought of: the dice, a person, a model.

```text
word = wordy ? mix(word, b) : 0; prev = !wordy && word ? word : prev; see prev, word @here
```

A look is a few registers, whole numbers that start at 0. Each has a rule, and at every byte
read all of them change at once, each by its rule, which may read the byte (`b`), what kind of
byte it is (`wordy`, `letter`, `digit`, `upper`, `lower`, `blank`, `nl`, `open`, `close`),
bytes read earlier (`back(3)`) and every register as it was before this byte. Then one line
says what is seen before the next byte (up to four things) and where it is to have been seen:
`@tape`, all the text a device learns from, or `@here`, only earlier in the text being read.
The device counts what followed each sight in its own text, as for a method. Eleven registers
every device knows (`word`, `prev`, `first`, `col`, `ind`, `line`, `depth`, `quote`, `mark`,
`last`, `far`) need no rule: `see prev, word @here` is the look above, and the look written
holds their rules, so a card says all it is.

What it cannot do is the point. No loop, no memory but twelve registers, no call out, no number
that is not whole: a look always ends, costs at most 160 small steps a byte, and sees the same
on every device, so a stranger's look can be run as it comes. What it sees before a byte never
depends on that byte or any after it: the line that sees may not read `b`. Its text parses with
coded, spanned failures and writes itself one way (a card is its text, so one look has one
name); it runs on a small interpreter, which the bootable node will need anyway. Compiling a
look to wasm for the tab was the plan and is not needed: the interpreter is a third of a try's
cost, the counting two thirds.

**Check 1: every method is a look.** `Method::look` writes a method as the look it is. 198
methods (each part alone in both places, the ten seeds, 150 changed by chance) give every byte
of a text exactly the same chance as their looks, and on the laptop the eight methods a node
kept after 960 tries read the test text in the same bits as looks, byte for byte (1.142642 and
1.142642), at 1.3 to 1.5 times the cost.

**Check 2: dice over programs beat dice over parts.** The dice change a look a little: half
the time as a method changes (a known thing more, fewer or another to see, the other place),
else a thing another kept look sees, a new register after one of six shapes (a number held
since something happened, a count of it, a hash of what came with it, the last few of it,
whether it happened an odd number of times, a hash of a run), a thing seen made coarser, a
number, a kind of byte or a register in a rule made another. On the laptop, one thread, the
same 1.5 MB of programs, three seeds, 8 cards kept, bits a byte on the 32 KB held out for
testing:

| tries | a node that changes methods | one that changes looks |
|---|---|---|
| 200 | 1.165, 1.144, 1.146 | 1.128, 1.160, 1.138 |
| 1,000 | 1.144, 1.126, 1.129 | 1.116, 1.128, 1.115 |
| 2,000 | 1.146, 1.124, 1.129 | 1.104, 1.109, 1.092 |

The methods are flat by 1,000 tries: there are only so many, and a node has soon tried every
one near what it keeps (its last 1,000 tries take seconds, nearly all of them seen before).
The looks are still falling at 2,000, 2.8% under, and at 4,000 (an earlier run) at 1.118,
1.097 and 1.098. What the dice wrote that no method says: `r = !wordy ? mix(r, b) : 0` (the
run of marks and spaces being read), `r = wordy && !word ? r << 8 | mark : r` (the marks that
stood before each of the last words), `r = letter ? 0 : !wordy && word ? word : r` (the word
just ended, held while the marks after it are read), a count of the blanks in the line.

**For scale.** Ordinary compressors on the same 1.5 MB (the last 198 KB as the test, primed
with the rest, each free to go on learning from the test text as it reads, which the loom's
4 KB chunks are not): `zstd -19` 1.56 bits a byte, `xz -9e` 1.51, PPMd at order 10 1.26. The
node's counts alone read at 1.54, with eight looks 1.10. Left alone longer (one seed, 40,000
tries, about an hour): 1.086 with 8 cards kept, 1.061 with 16, and 1.081 with 8 and the text
it judges by four times as long (64 KB): the dice go on finding, more cards hold more, and a
longer judged text costs a way of looking almost nothing and chooses better. Four nodes on
the same text that tell each other what they keep are all at 1.087 after 3,000 tries each,
where one alone is at 1.098 after 12,000 and 1.092 after 20,000: a search by dice over
programs is shared by as many as join, as it was over methods. With 16 cards and the 64 KB
judged text, four nodes are at 1.061 to 1.066 after 1,500 tries each, 28 minutes, where one
node with 16 cards took 40,000 tries and an hour to get there. And text is worth more than
tries: one node with those settings on 4 MB of the laptop's programs reads at 1.022 after
6,000 tries, on all 5.3 MB at 1.025 after 4,000 (other test text each time, the same kind).

The share of weight the mix hands round after each byte (a twentieth) is near its best: on
this text and these cards 0.02 reads 1.121, 0.05 1.110, 0.07 1.111, 0.1 1.116; on the tab's
400 KB a tenth to a seventh would read 1% better (`mix::shared`, printed at the end of a
simulator run). Mixing a node's own cards in two levels (those that read all the text with
the counts as one voice, those that read only the text at hand as another) reads no better
than all of them side by side (1.114 against 1.110, 1.107 against 1.100): cards of one
strength mix flat; it is a voice far stronger than the rest that wants the rest joined
first (below).

**What one device found, every device starts from.** The sixteen looks the laptop's node
kept after 40,000 tries are now tried by every node that changes looks, after the ten known
methods and before its own dice (`loom::node::FOUND`, their maker written "a laptop's dice",
each kept or refused by the rule every card is kept by). They were found on the laptop's
1.5 MB; on other text, the 400 KB every tab starts from, a node as a tab has it (12 cards,
5 KB judged, three seeds): after 30 tries 1.463, 1.461 and 1.467 bits a byte where it was at
1.582, 1.618 and 1.565, and it had reached only 1.525, 1.511 and 1.520 by 300 tries of its
own. A way of looking found on one text is worth having on another, at once: what the dice
of one device find is every device's from then on. (`BARE=1` in the simulator gives a node
its own dice alone, as every run above was made.)

**The rule to keep a card got stricter**, from what the browser showed: a look and the method
it is like were both kept. The mix starts every card at the same weight, so the same card
twice is that card weighed twice, which saves a few bits and says nothing new; a method could
not be offered twice, a look can be written many ways. Now a card that reads the judged text
exactly as a kept one does is refused outright, and a card more must save more than weighing
any kept card twice would. Measured, it moves neither arm (the numbers above are under it);
what a node keeps is eight different ideas, not four and their near copies.

**Counting got faster.** A way of looking's counts were an ordered map; they are an open
table of their own now (`programs/loom/src/counts.rs`), the same counts in about half the
time: a node on the laptop makes seven tries a second where it made four.

**Does a model write better looks than dice?** No, at twelve times the cost (`lab`'s
`writers`). A look is text, so a model can be asked for one: Qwen4-35B on the PC's 3090 (the
node on the laptop, as two devices would be) was shown what a look is, 1,500 bytes of the text,
the ways kept, and the sixteen places where the node's mix still guesses worst, and asked for
eight new looks at a time; the node's own dice went on while it thought. Whoever wrote a look,
the node kept it by the one rule and its ledger credited the maker. Ten minutes, the same
seed: the dice alone ended at 1.101 bits a byte (75 kept of 7,032 tries); the dice with the
model at 1.102 (dice 48 kept of 5,645, the model 4 of 485: the same one in a hundred and
twenty, from under one look a second where the dice make ten), the model credited with 435 of
the 6,100 bits the search saved. Nine in ten of the lines it wrote were looks. Allowed to
think first (1,500 tokens of it, fifteen minutes), it wrote 85 looks and none was kept, where
the dice beside it kept 83 of 9,554. What it thought of, the dice do not: whether the text is
inside a comment, inside a string, the byte that ended the last word. So the door is open to
any device with a model, the rule protects the node from whatever comes through it, and for
now a model's guess is worth one throw of the dice. One model, one way of asking, one seed:
a measure, not a verdict.

**The loom writes** (`programs/loom/src/write.rs`, `lab`'s `says`). Reading gives each byte
that came a chance; writing gives every byte that could come next one, by the same counts,
cards and mix, and draws. The bits a writer spends on a text it is given are the bits the
node's mix spends reading it (a test holds them to a thousandth). Since 2026-12-24 a node
reads and writes by its weave (below): the bits a writer spends on a text it is given are
the bits the node's weave spends reading it, to the last bit, and what it draws teaches the
weave nothing. After 1,500 tries on the
laptop (1.110 bits a byte), begun with a comment and `state `, it writes:

```text
state level = 0;
state turn = 1;                                 // the last.
fn scene() {
  let l = la[0];
  ...
  label "Result: " + room to 5 using {
    if own[i] == w { return false; }
    let c = (i % 3) * 40;
  }
  if speed == 0 { return "K"; }
  let cells = [-1; 36];
```

Lines of the language, each likely after the last, and no program: it knows what code looks
like a line at a time and nothing of what a program is for. At a low heat it falls into
saying one line again and again.

In the Loom window a beginning can be typed (or none) and the tab's own node writes on from
it: 360 bytes, drawn a little surer than the chances say, ended at a line's end, shown as it
was written. The window asks the pool (`loom write`), the pool gives the node the beginning
with its next slice (`s` and the text, as it gives it text and cards), and the node's answer
carries the text back. Seen in a browser: a tab a minute old, begun with `state `, wrote
`state turns = [1, 1, 2, 3, 4, 5, 5, ...];` and six lines of `for`, `if` and `return` that
no parser would take. What a visitor sees is what the model is: it gets better as the cards
do.

**Held to the language's grammar.** Where a text begins as an applang program can begin
(nothing is), the node now writes only a byte that applang's lexer takes and after which its
parser finds no error in what is whole (`applang_syntax::prefix`, which the lab's measures of
`tiny` used and the language's own crate holds now); a byte refused is drawn again without
it, and after 24 refusals the likeliest byte the language allows is written. It writes up to
480 bytes and ends at the last line's end where the text parses as a whole program, at the
first such past 200 bytes. Names and types are not looked at, and the window says what the
language says of the result: a whole program that also checks, one that parses and would not
run, or not a whole program. On the tab's text and limits, of twenty texts from nothing:
seven parse whole (the rest run out of room inside an open block, or in the comments the
seed's programs are full of), and one also passes the check, by being only a comment. Seen
in a browser: `state me = false;` and `state car = 0;` between two comments, and the window's
word on it: "A whole program: it parses, and its names and types check." Grammar can be
held; meaning has to be learned.

## The weakest adds to the strongest

The claim, measured with the strongest thing at hand (`lab`'s `adds`): Qwen4-35B on the PC's
3090 reads 11,378 bytes of the laptop's held-out text, shown two texts the node learned from
first, a token at a time; its chance for a token is spread evenly over the token's bytes. The
weak device is a node as above: 1.5 MB of text, its counts, and the eight ways of looking its
dice kept after 2,000 tries on one thread.

| who reads | bits a byte |
|---|---|
| the node's counts alone | 1.560 |
| the node: counts and its eight cards | 1.097 |
| the model alone | 0.406 |
| the model and the node's counts | 0.400 |
| the model and each of the node's cards beside it | 0.416 |
| the model and the node's whole mix as one card | 0.382 |

A node that reads 2.7 times worse than the model takes 5.8% off the model's bits. Its counts
alone take 1.3%: what the dice found is most of what the weak device has to give, here as
everywhere above. And how they are joined decides it: with every card of the node's set
beside the model, the mix reads worse than the model alone, because a mix that hands a
twentieth of its weight round ten cards after every byte takes it from the one that is far
the best. A loom is itself a card: the node's mix first, as one voice, then that beside the
model. (53 of the model's tokens, about one in sixty-five, fell outside the 64 chances it
names at a place and were given half the least of those, which flatters the model a little.)

## The weakest adds to the strongest, byte by byte (2026-12-24)

The table above gave a model's chance for a token to the token's bytes in even shares. That is
not a chance given before a byte comes (it knows where the token will end), and mixed with a
node's a byte at a time it is no code: summed over every text of a length in a small made-up
world, such chances came to 1.023 (`tokenmix`, at the end of the next section), where a code's
come to one at most. The model alone was read soundly there; what the two read together, the
5.8% with it, is not a figure to rest on. So the claim was measured again, with a model made
into a card as a count is one.

**A model as a card.** A model gives chances to tokens, and a text cut after any byte is not
cut where its tokens end, nor always as the model would cut it. So the bytes so far are cut
into tokens as they stand (no later byte is looked at), the last three tokens are taken back,
and the chance of each next byte is summed over every way the bytes taken back can be cut into
tokens after the ones before: a token may end inside them, at their end, or run on into the
next byte, with the whole vocabulary summed. What comes out is a row of 256 chances before
every byte, made from the bytes before alone: a card, and a code. It is exact but for three
things: the three tokens taken back, a way of cutting dropped when it is a thousand times less
likely than the cut the bytes came with, and a hundred-thousandth of every row spread evenly
(in the toy of the next section a card made so reads in 0.3% more bits than the sum over every
cutting).

It is dear, and it is not Rust. It takes 2.1 passes of the model for every byte of text when
the model is shown nothing and 1.9 when it is shown text first (first counted as 1.3 to 1.6:
the maker skips chunks already made and counts its passes anew each run, so a run taken up
again was divided by bytes it had not read), where the model reading by its own tokens makes
one pass a token, 0.40 a byte. And the maker is a scratch program in C++ against llama.cpp's
library, kept outside the repository, which is Rust only. It writes a file of the chance it
gave each byte that came and a file of its whole rows; `lab`'s `strong` reads those and joins
them with a node's cards, and `Writer::each` gives each of a node's readers' whole row before
every byte, for joining by another rule than the mix's.

**The text** is what a tab's node judges by and what it is only tested on, written out a chunk
a file by `lab`'s `held`: of the page's seed, the 40 chunks it judges by (68,068 bytes) and the
32 it is tested on (54,295), and with them the first 64 KB it learns from (66,539 bytes), for
a reader that is shown text first. The node is a tab's: the seed learned, 240 ways of looking
tried, twelve cards kept.

**The model** is Qwen2.5-Coder 7B on the PC's 3090 (one process, resting after every pass).
Cold, it is shown nothing before a chunk. Shown, it reads those 66,539 bytes (26,832 of its
tokens) before every chunk: text every device has, so the model shown it is the strongest
member at its best, and the one to beat. By its own tokens it reads all 72 chunks at 0.6742
bits a byte shown nothing, 0.5393 shown the first 2,000 tokens, 0.4511 shown 8,000, 0.4426
shown 16,000 and 0.3884 shown all of them. Its card reads a little under its tokens: cold,
0.6667 against 0.6703 on the 44 chunks first made; shown, 0.3860 against 0.3889 on 68.

**Alone and beside the node** (the lab's runs, which have the card's whole rows). Summed is the
loom's own rule, the weights equal again at each chunk. Multiplied is each one's chances
raised to a weight of its own, the two weights learned as the text is read, and the product
made to sum to one. The best reader is the one of the next section (which reads this test text
at 0.8771 there, after all 40 judged chunks and not the 36 that have a shown card).

| who reads | 7B cold, judged text (21 chunks, 33,709 bytes) | 7B shown, test text (32 chunks, 54,295 bytes) |
|---|---|---|
| the node's mix alone | 1.4666 | 1.3876 |
| the best reader alone | 0.9361 | 0.8782 |
| the model alone | 0.6623 | 0.3790 |
| the model as one more card among the node's, summed | 0.6209 (6.2% fewer) | 0.4396 (16.0% more) |
| the model and the node's whole mix, two cards summed | 0.5832 (11.9% fewer) | 0.4017 (6.0% more) |
| the model and the node's mix, multiplied | 0.5471 (17.4% fewer) | 0.3681 (2.9% fewer) |
| the model and the best reader, multiplied | 0.4747 (28.3% fewer) | 0.3557 (6.2% fewer) |

Summed, the node helps the model shown nothing and costs the model shown the seed. The sum
hands a twentieth of the weight round after every byte, so the node always keeps a share, and
beside the shown model that share costs more where the model is nearly sure than the node
gives back anywhere (the next table). Multiplied, it helps both. Beside the shown model the
node's mix takes 2.9% off in 27 of the 32 test texts (1.7% to 4.5% over the texts drawn again;
on the judged text 2.8%, in 34 of the 36 chunks that have a shown card), and the best reader
6.2% in 28 of 32 (2.4% to 11.4%; judged 6.9%, in 33 of 36). A loom is itself a card, as
before: the model set among the node's cards as an equal does worse than beside their mix,
cold and shown.

`strong`, the repository's own tool, had the cold card without its whole rows, and so only
sums, for 22 judged and 22 test chunks (35,340 and 39,751 bytes). There the node's mix reads
at 1.4477 and 1.3492 and the 7B at 0.6693 and 0.6644; the 7B with the node's plain counts at
0.5876 and 0.5765, with every card of the node's beside it as an equal 0.6231 and 0.6156,
with the node's whole mix as one card 0.5854 and 0.5779: 12.5% and 13.0% fewer bits than the
model alone, at the loom's own share. Handing round a fiftieth of the weight instead of a
twentieth, the share that read the judged text best, 0.5828 and 0.5769: 12.9% and 13.2% fewer,
in every chunk of both (the test text: 11.1% to 15.7% over the chunks drawn again). Beside a
model shown nothing the node's plain counts do as much as its whole mix.

**By how sure the model was** before the byte came (the most it gave any byte): the shown model
on the test text, each join as fewer bits than the model alone in that place.

| the most the model gave any byte | under 0.5 | 0.5 to 0.9 | 0.9 to 0.99 | 0.99 to 0.999 | 0.999 and up |
|---|---|---|---|---|---|
| share of the bytes | 4.8% | 12.5% | 11.6% | 14.7% | 56.4% |
| share of the model's bits | 36.0% | 46.4% | 14.1% | 3.0% | 0.5% |
| with the node's mix, summed | 0.4% | -1.2% | -4.6% | -48.7% | -699.0% |
| with the node's mix, multiplied | 2.0% | 2.9% | 4.9% | 5.0% | -1.1% |
| with the best reader, multiplied | 5.2% | 6.3% | 8.3% | 7.1% | 0.0% |

The model spends over four fifths of its bits on the sixth of the bytes where it gives no byte
nine chances in ten, and there a node can add. The sum gains a little where the model is least
sure and loses everywhere else. In the surest place, over half the bytes and a two-hundredth
of the bits, the products at best break even on the test text, and on the judged text they
lose there (15.1% with the best reader, 10.3% with the node's mix). Beside the cold model
(judged text) the best reader saves in every place, from 29.4% where the model is least sure to
4.0% where it is surest, and the sum goes from 19.0% fewer bits to 667.5% more.

**Three models and a node.** For 13 judged and 13 test chunks (18,856 and 23,033 bytes) there
are cold cards of three models of one family, Qwen2.5: the Coder 7B, the 3B (made on the
laptop's processor) and the Coder 0.5B. Alone they read at 0.6646, 0.7429 and 0.8825 (judged)
and 0.6778, 0.7539 and 0.8851 (test), and the node's mix at 1.4525 and 1.3753. The three
summed as the loom sums cards read at 0.6678 and 0.6777, no better than the 7B alone; at the
share that suits each text best (a five-hundredth of the weight handed round on the judged
text, a two-hundredth on the test text) 0.6633 and 0.6733, under 1% better. The 7B with the
node's mix, a fiftieth handed round as above, reads at 0.5721 and 0.5913 (13.9% and 12.8% fewer
bits than the 7B alone, in every chunk), and all three with the node's mix at 0.5744 and
0.5923. Two readers far better than the node (the 0.5B reads the test text in under two thirds
of the node's bits) add next to nothing to the 7B, being the 7B in small; the node, which
reads worst of the four, takes an eighth off it. A weak device adds by what only it knows: the
answer of the first pair of nodes again, with real models.

**What to hold against these figures.**

- The cold column is provisional. It is 21 of the 40 judged chunks (the cold card with its
  whole rows was still being made when this was written), the steps of its products were
  chosen on twenty of those very chunks, and the test text is kept for one reading once every
  chunk has its card. Of the cold figures only `strong`'s sums are of test text.
- What the best reader adds to the shown model is in a few texts. Two of the 36 judged chunks
  give 49% of the bits saved there, and two of the 32 test texts 59%; without those two the
  test text saves 2.8%. The middle text saves 1.8% (judged) and 2.3% (test).
- Those texts are the near-copies of the next section. One of the judged ones is mostly a
  chunk the node learned from, and the model was shown 66 KB of the node's 274 KB; the other
  is a copy of a judged chunk read earlier in the run, which the best reader recalls and the
  model was never shown (81% saved with that recall, 1.8% without); the two test texts are
  mostly copies of learned chunks. With no recall of texts read earlier, the best reader takes
  4.5% off the shown model on the judged text and 24.2% off the cold one.
- The card maker has no home. It is C++, so it cannot live in the repository; the version
  that made these cards was kept in a session's scratch folder, away from the cards, and
  three of the lab's reports did not find it and reasoned from the version before it (the
  same summing, without the file of whole rows); a fourth found it. That it looks at no later
  byte rests on reading it, on its rows agreeing to the bit with the chances it wrote for the
  bytes that came (68 of 68 texts), and on its reading text in about the bits the model's own
  tokens take (above; the maker's own check, on the 0.5B and the test text: 0.8851 against
  0.8867). No sign of a leak, and no proof of none.
- One of each: one node, one family of models, applang only. Four of the 40 judged chunks have
  no shown card.

So the claim stands at the grain of bytes, and smaller than it looked. Beside a model shown
what every device holds, a tab's node adds 2.9% as it reads today and 6.2% by a better reader,
most of that where the node holds or has just read nearly the same text. Beside a model shown
nothing it adds an eighth summed and more multiplied. And the loom's way of joining does not
suit a card far stronger than the rest: beside it the sum gains less than a product does, or
loses where a product gains, and a product wants every card's whole row.

## Readers that read in fewer bits (2026-12-24)

The mix adds its cards' chances, so it is never surer than its surest card. A mix that
multiplies them was measured two days before, found 3% better, and set aside for wanting every
card's chance of every byte at every place (above, "A better mix is a small lever").
`Writer::each` gives those rows now, and the question was asked whole: by any rule a tab could
run, how well can a node read?

**The lab** is scratch, kept outside the repository: one harness, and a crate of its own for
each way under trial.

- The node is a tab's, the same on every run: the page's seed learned (154 chunks, 274,232
  bytes), 240 ways of looking tried, twelve cards kept.
- Before each byte a way is told each of the node's rows (its counts, then each card), the
  node's own mix and the text so far, and must say 256 chances that sum to one; then it is
  told the byte. The harness holds the text: no way sees a byte before it has given its
  chances.
- The judged text (40 chunks, 68,068 bytes) may be read as often as wanted, and every choice is
  made on it. The test text (32 chunks, 54,295 bytes) and fresh text (40 whole applang programs
  of the October nights, none of them the seed's, 63,125 bytes) are for one last reading by
  the finished way, as it stands after the judged text and still learning. Each such reading
  is written down, and a second counts against the finding.
- Each finding then went to a skeptic with no part in it, who ran it again (twice: the same
  figures to the last digit), read every line for a leak (a file opened, a byte learned from
  before its chances were given, chances that do not sum to one), read the judged text with
  other nodes (other dice, more tries and fewer), and took the new part out, or put something
  trivial in its place, to see whose the gain was.

Eight findings, and all eight stood; what the skeptics cut down is said below. All of it ran
on the PC's processor, which other runs shared: the bits repeat to the digit, the times are
good to about a third.

**The reference** is the plainest product: the node's rows, each raised to a weight of its own
and multiplied, the weights equal at the start and moved down the slope of the bits spent
after each byte. It reads the judged, test and fresh text at 1.3636, 1.3382 and 1.3537 where
the mix reads them at 1.4203, 1.3876 and 1.4102: 4.0%, 3.6% and 4.0% fewer bits, for nothing
but the rows. (`strong` reads the judged text the same: 1.3636, fewer bits in 37 of its 40
chunks.)

| reader | what it is, in a line | test | fresh | fewer bits than the mix (test, fresh) |
|---|---|---|---|---|
| the node's counts alone | | 2.0005 | 2.0728 | |
| the loom's mix, as it ships | the node's rows weighed and summed | 1.3876 | 1.4102 | |
| the reference | the same rows multiplied, each raised to a learned weight | 1.3382 | 1.3537 | 3.6%, 4.0% |
| `learn` | a floor under each row, a constant for each byte, two rows made of the node's own | 1.2396 | 1.2427 | 10.7%, 11.9% |
| `sse` | the mix as one more row, then tables of how often a byte said this likely came | 1.2267 | 1.2263 | 11.6%, 13.0% |
| `neural` | a recurrent network of 128 cells trained on the learned text, as one more row | 1.2234 | 1.2246 | 11.8%, 13.2% |
| `gate` | a row's weight chosen by what is known before the byte, from 14 small tables | 1.1957 | 1.2036 | 13.8%, 14.7% |
| `cache` | what this text has said: its own tables, its earlier lines, its words | 1.1622 | 1.1761 | 16.2%, 16.6% |
| `match` | recall: the longest earlier place the bytes just read stood, and what followed | 1.1031 | 1.0516 | 20.5%, 25.4% |
| `words` | a scanner of applang: 29 rows of counts by where the text stands in it | 1.0173 | 1.0217 | 26.7%, 27.6% |
| `orders` | many contexts, a row each: the last 1 to 48 bytes, sights of words and lines | 0.9785 | 0.9399 | 29.5%, 33.4% |
| all that stood, joined | below | 0.8771 | 0.8374 | 36.8%, 40.6% |

A little more of each, with what it costs: the harness's microseconds a byte (the reference's
in the same run after it, which was 6.6 to 10.9) and what it holds.

- `learn`: beside the floors, the constants and the two rows (the node's rows summed by recent
  success, and the most any of them gives), the weights move by a second-order step and are
  drawn home to their long-run average. 65.5 (10.9); 526 numbers, and nothing that grows. The
  harness makes the rows' logarithms before its clock starts and `learn` takes its own: like
  for like it costs about one and a half times the reference, not six.
- `sse`: three tables, of any byte, of a byte by the kinds of the bytes before and how long
  ago it last came, and of a byte by the byte before. 24.1 (6.6); 1.6 MB.
- `neural`: only its last layer learns while it reads. 58.0 (8.7); 0.92 MB of weights, and
  nine to sixteen minutes of one thread to train them.
- `gate`: the tables are entered by such things as code, comment or string, the kinds of the
  last three bytes, how often a card's sight was seen, the last mark, the word before. 12.8
  (7.4); 1.3 MB.
- `cache`: tables emptied at each text's start (what followed the last byte, the last three,
  the word so far, the line so far, the byte above), pointers that walk an earlier line beside
  the one being written, and the text's own words as candidates where a word may begin. 19.7
  (8.2); about 4 MB in use.
- `match`: the match is sought in the learned text, in the texts read before and earlier in
  this one, the byte that followed it raised by an amount learned as the text is read; a
  match that fails is followed on, for a text that differs by a byte, and the same is done on
  the text's shape, every word one sign. 16.4 (7.3); about 16 MB.
- `words`: the scanner knows code from comment from string, words and tokens, which bracket is
  open and whose, and the names the text has declared, and as what. 28.3 (9.6); 23 MB of
  tables as counted, 127 MB as built.
- `orders`: a table each for the last 1, 2, 4, 6, 12, 24 and 48 bytes and for twelve sights of
  words and lines, over the learned text, and ten more over the text being read; every byte
  read is counted in at once. 34.4 (6.7); 38 MB at the start and about 4.5 sights more for
  every byte read, and ten to twenty seconds of learning its weights before the first byte.

**What the skeptics cut down.** No finding fell; most came out smaller or plainer than they
went in.

- `learn` is named for how the weights are learned, and that rule is 1.2 to 1.4 points of it:
  four fifths of its gain is the floors, the constants and the two rows. A product lets any
  one row forbid a byte (the reference spends 9.75% of its bits on bytes it gave under a
  chance in a thousand), and a floor under each row answers that. And it leans on the cards:
  with a node that keeps three it saves under 3% of the reference's bits (judged), where ten
  and twelve cards give 6.5% to 7.1%.
- `orders` gains little by keeping orders apart (1.6% to 2.4%). Its gain is in how many kinds
  of context it has (the word and line tables 9.3%, the tables of this text 4.4%, the long
  orders 3.2%) and in counting what it reads (5.1%).
- Half of `words` asks nothing of applang: fed only the last bytes, the same code keeps 10.4 of
  its 21.8 points (judged text, under the reference).
- `gate`, started from nothing on the test and fresh text, saves 8.1% and 8.4% under the
  reference, not 10.7% and 11.1%: the rest is tables carried over from the judged text. With
  a node that keeps no card it saves 1.6%.
- `neural` frozen keeps 6.5 of its 8.9 points (judged, under the reference), and with its
  memory of the text cut, none. With the whole net learning it reads better still (9.2%), at
  2.7 times the time.
- `sse`'s tables cost 1.6% where there is nothing to learn, and emptied at each text's end
  the whole keeps 4.5% of its 7.3% (judged, under the reference). Of `cache`'s 11.6 points,
  10.2 are this text's memory (the rest is in how it joins), and held to the line being
  written that memory is worth 1.3. `match` with its recall out is the reference to the
  digit, and its saving is the lumpiest: one judged text, nearly a copy of one read before
  it, is read in 91% fewer bits.

Tried on the way and left: weights that settle where the plain step follows (steps over the
root of the slopes' squares summed read worse than the reference on all three texts, and the
best fixed weights in hindsight 1.3% worse than the plain step); tables that know nothing
(3.2% to 3.9% more bits than the reference: a table has to earn its place); and new rows made
as a look's row is, over the node's plain counts. The 29 rows of `words` made so save 19.9%
and 20.2% under the reference on the test and fresh text; made over equal chances, saying
nothing where their sight is new, 24.0% and 24.5%. Such a row can only meet the others in a
product.

**All that stood, joined** (the best reader of the section above). Six readers multiplied with
learned weights (`orders`, `words`, `match`, the net's row alone, the reference and `cache`),
the weights chosen by where the text stands (code, comment or string; in a word or not), then
two of `sse`'s three tables. The reference's weight goes below zero as it reads (-0.628 after
the judged text): every other reader already holds the node's rows in a product of its own, and
the reference takes the copies out. It reads the three texts at 0.9137, 0.8771 and 0.8374:
35.7%, 36.8% and 40.6% fewer bits than the mix and 33.0%, 34.5% and 38.1% fewer than the
reference, in every text (40 of 40, 32 of 32, 40 of 40). What a part is worth is what the
reader costs without it, in the one last reading:

| taken out | test | fresh |
|---|---|---|
| nothing | 0.8771 | 0.8374 |
| `orders` | 0.9068 (3.4% more) | 0.8675 (3.6% more) |
| `words` | 0.9065 (3.4%) | 0.8647 (3.3%) |
| the reference | 0.9060 (3.3%) | 0.8642 (3.2%) |
| `match` | 0.8921 (1.7%) | 0.8561 (2.2%) |
| `sse`'s two tables | 0.8882 (1.3%) | 0.8499 (1.5%) |
| `cache` | 0.8864 (1.1%) | 0.8435 (0.7%) |
| the net | 0.8848 (0.9%) | 0.8459 (1.0%) |
| weights by where the text stands | 0.8804 (0.4%) | 0.8407 (0.4%) |
| the net and `cache` both | 0.8952 (2.1%) | 0.8530 (1.9%) |

Gains do not add: alone the readers save 10.7% to 29.5% of the mix's bits on the test text, and
joined none is worth more than 3.6%. `gate` and `learn`, each a finding that stood, add nothing
as a seventh row (judged text: 0.9219 against 0.9211, and 0.9316 against 0.9308): what they
learn, the others' own joins already hold. `sse`'s third table costs bits here (0.9168 against
0.9137).

**Its cost.** 202 microseconds a byte where the reference takes 9.0, 22 times, on one thread
of the PC; neither counts the node's own rows and their logarithms, 59 more. A peak of 171.1 MB
against 61.8 MB for the same harness with the reference alone, 109 MB more: `orders` 38 MB of
tables at the start and 69 MB after the three texts, `words` 36 MB (rebuilt compactly, with the
same answers), `match` 16 MB, `cache` 10 MB as coded, the net 0.9 MB of weights. Before the
first byte `orders` learns its weights over the learned text, each chunk left out in turn, and
the net wants its training once. Built as wasm it gave the same figures to four decimals at
about twice the native time. Without the net and `cache` it is lighter by 73 microseconds a
byte and 13 MB. And the net is 230,656 numbers, past the 80,000 a tab takes in a network card,
and the open node takes no network: as the loom stands a phone would have to train it itself
or read without it (0.9254 on the judged text).

**Text no run had read.** By its end the lab had made 18 last readings of the same test and
fresh text and seen about 180 ways' figures on them. The joined reader's own were read once,
and it was chosen on the judged text; still, a review read forty fresh programs no run had
read (76,432 bytes), once. The mix reads them at 1.4045, the reference at 1.3573, the joined
reader at 0.8642: 38.5% fewer bits than the mix (36.0% to 41.5% over the texts drawn again)
and 36.3% fewer than the reference, in 40 of 40 texts, and every part still adds there, from
0.4% (the weights by where the text stands) to 3.8% (`orders`). That is the figure to keep. It
is two points under the 40.6% above, whose forty texts hold more near-copies.

**Near-copies.** The nights' programs repeat each other. Call a text mostly met before where
one earlier text (a chunk learned from, or a text read before it in the run) covers half of it
or more in runs of 32 bytes: 2 of the 40 judged texts are, 2 of the 32 test texts, 5 of the 40
fresh texts no run had read, and 6 of the 40 first reported, one of those a test chunk with
one byte more, read earlier in the same run (the harness left out only whole copies of seed
texts). The joined reader spends 0.066 bits a byte on the two judged ones. Such texts hold
14.4%, 8.3% and 16.2% of the bits it saves against the reference (judged, test, unread fresh).
Without them it saves 32.5%, 35.5% and 36.2% against the mix, and on the two thirds of the
texts that take under a tenth from any one text, 31.1%, 34.4% and 35.9%. With no recall of
texts read earlier at all (`orders` counting nothing it reads, `match` forgetting each text),
the judged text reads at 0.9575, 32.6% under the mix. And the test and fresh text are read
with everything learned on the judged text carried along, as the protocol has it, so part of
their larger saving is a head start: the careful figure is the judged one, from a cold start,
35.7%, or 32.5% without its two copies.

**Other text.** All of that is applang. Six of the readers (`learn`, `sse`, `gate`, `cache`,
`match`, and `words` cut to the six of its rows that ask nothing of the language) were then
run with no constant changed, and multiplied together (on the English with the reference as
a seventh), on two other texts, each with a node made the same way: the Rust of this
repository's `crates/` (1,342,139 bytes learned from), with forty whole files of `programs/`
as fresh text, and its documents in English (252,265 bytes learned from), two of them held
back whole as fresh text. `orders`, the net and the joined reader were not carried over.

| text | the mix | the reference | the six joined | fewer bits than the mix |
|---|---|---|---|---|
| Rust, test (59 chunks, 202,045 bytes) | 1.4860 | 1.4141 | 1.2099 | 18.6% |
| Rust, fresh (40 files, 282,363 bytes) | 1.8236 | 1.7061 | 1.3873 | 23.9% |
| English, test (6 chunks, 23,516 bytes) | 2.2030 | 2.1340 | 1.9777 | 10.2% |
| English, fresh (8 pieces, 55,940 bytes) | 2.2220 | 2.1626 | 1.8809 | 15.4% |

Every reader read every part of both in fewer bits than the mix; what shrank is the size. On
applang's judged text the same joins read 24.6% and 27.3% under the mix. Against the reference
each reader keeps 53% to 69% of its applang saving on Rust (judged and test text) and a fifth
to a half of it on English (judged). Of the six, `match` is the best single reader on Rust as
on applang (16.1% under the mix on Rust's test text, 20.5% on applang's); on the English it is
best on the judged and the fresh text and saves 6.6% on the test text, where `sse` is best
(6.8%).

English repeats itself far less, byte for byte: taken with the 16 bytes before it, 6.3% of its
bytes stood so earlier, in the learned text or in their own, where 25.7% of applang's did; and
its bits are in its words (36.5% of the mix's on a word's first letter, 40.6% on the rest of
it), where these readers save 1% to 6%. For Rust the report's own reason, that the judged chunks
are pieces of files whose other pieces were learned, did not survive its check: chunks of
files never learned save no more than the rest. What was measured there is that recall of
texts read before is worth 0.7 points where it was worth 4.0 on applang (no near-copies), and
that `match`'s tables, sized for 274 KB, overflow on 1.34 MB. A scanner made for applang
carried to Rust better than rows that know no language: `words` whole reads Rust's judged text
at 1.2194, under the six joined (1.2548). The fresh figures of both flatter: Rust's fresh
files are read in the order of their paths, several files of one program running, and the
English is two documents read piece after piece, a quarter of it rows of tables. And the
English is small, and one writer's.

**What it would do to the loom.** A third review asked what the joined reader would mean
inside `programs/loom`. It judged that as built it cannot become the loom's mix, and it found
what its builders had not said: a node that kept cards by it would keep almost none. Read by
it, text after text, the node's twelve cards are worth 1.1% together (0.9239 with no card,
0.9242 with one, 0.9243 with two, 0.9229 with four, 0.9231 with seven, 0.9137 with twelve),
where today they take the counts' 2.1344 to the mix's 1.4203. The first cards the mix keeps
cost it bits, and the keep rule asks 0.2% of each. So keeping would stop, and with it telling,
crediting a maker, and the exchange between strangers: the readers already know nearly all a
way of looking knows. It found more:

- A node reads its judged text from the same start at every pass, so nothing carried from text
  to text counts. Read so (everything built anew from the learned text every 5,000 bytes), the
  joined reader gives 1.0072 against the mix's 1.4203, 29.1% fewer bits and not 35.7%; on a
  tab's own judged text (4 chunks, 5,470 bytes) 1.0756 against 1.4990, 28.2%. And read so the
  twelve cards are worth 0.5% (1.0119 with none).
- A card tried would cost 14 or 15 such passes where it is refused and 38 or 39 where it is
  kept, at 1.43 s a pass natively: 20 to 55 s a try, and minutes on a phone, where a look
  tried costs about 0.09 s today.
- A device runs two nodes: 112 MB more for each as wasm, and 72.6 s to build the readers (25.9
  s natively), again whenever the tape changes.
- Nothing in the readers holds what the open loom rests on: gifts kept out of what a card is
  judged by, and one figure whatever order text and cards came in. Not tested.
- And a sum fails beside a strong reader as it did beside a strong model: `orders` made fit to
  ship (no node rows, nothing it reads counted) reads such a pass at 1.0789 alone, at 1.1040
  summed with the node's counts by the loom's rule, and at 1.1349 with the twelve cards added.

**So the mix keeps, and a weave reads.** The plan drawn the same day: cards go on being kept,
credited and told by the summed mix, unchanged. It is the setting every figure above was
measured in (each product read cards the sum had kept), it costs no tries, and it leaves alone
what two reviews of the open loom passed. What a node reads and writes by becomes a reader of
its own, the weave, given the node's rows and the bytes and nothing else. Its first phase
shipped the same day ("Reading by a weave", below): a crate, `programs/weave`, that holds
`learn` as the lab measured it, 526 numbers, nothing stored and nothing that grows, each
figure one reading of the judged window from a fixed start, so that a figure stays a
function of what a node holds. Expected about 8% under the mix on a tab's window (`learn`
from a fresh start on the window's first three chunks: 1.3695 against 1.4922); measured in
the loom's own shape, 8.19% (1.3762 against 1.4989). The review's own smallest step
was another, `orders` alone made fit to ship: 24.0% under the mix on such a pass and 23.0% on a
tab's judged text (1.1540 against 1.4990), at 38 to 52 MB a node, and a figure the cards no
longer move (0.24% with them). After the first phase, each by its measured gain over what it
costs a phone: a start learned on public text, this text's and the tape's long contexts as
rows, `sse`'s tables, recall, applang's shape as a part a node keeps only where it pays, and
last, measured first and reviewed for the open loom, keeping by the weave. The joined reader is
where that leads, not what a tab holds today.

**A model at a pass a token (a toy).** The exact card of the section above costs two passes of
the model a byte, five times what the model spends reading by its tokens, because a text cut
after any byte is not cut where tokens end. `tokenmix` asked how much of the joining survives
at about one pass a token, in a toy with the real thing's structure: a vocabulary of byte
pairs merged within words (2.41 bytes a token), counts over tokens with a context of seven
standing for the strong model, and as the node counts of six bytes, or a real node of the loom
with its twelve cards; 74 applang programs held apart (126,638 bytes).

| how the model is read, and multiplied with the counts node | bits a byte | passes a token |
|---|---|---|
| by its tokens, alone, no node | 0.9238 | 1 |
| its exact card (every way of cutting) | 0.8623 | |
| the card maker as it stands, three tokens taken back | 0.8632 | 5.97 |
| a beam over the ways of cutting, every place read once | 0.8624 | 2.41 |
| a flag before every byte where a token could stop or go on | 0.8762 | 1.00 |
| the same, the flag's chance moved by what the node expects | 0.8692 | 1.00 |
| a flag only where the model holds a stop unlikely (under a fifth) | 0.8648 | 1.083 |
| the model's tokens and the node's bytes multiplied token by token | 0.8749 | 1 |

A flag is the cut told on the side: before a byte where the token so far could stop or go on, a
flag says which, paid for at the model's chance of it, and the byte is then read from the
model's row given the flag. Flagging only where a stop is unlikely, and reading the place both
ways otherwise, keeps 95.9% of what the exact joining gains over the model alone at 1.083
passes a token (95.8% with the loom's node; 96.1% on the 60 programs that are not near-copies
of what the toy's model was trained on). A true card, with no flags, can be had at 1.29 passes
a token by not reading a way of cutting until its share has grown: 0.8252 with the loom's node,
where the exact card gives 0.8225 and the flags 0.8268.

Every scheme was summed over every text of a length in small made-up worlds. The cards come to
exactly one. The flagged schemes, summed over every text and every answer each flag could give
(the skeptic's check; the report's own was too weak to tell), come to 1.000000000 in all 252
cases, and a leak planted on purpose to 1.02 to 1.05 or under one. Three schemes are false:
the rows read without paying for the flags (up to 314), a node's chance of a token taken as the
product of its bytes' chances (1.009), and a token's chance spread evenly over its bytes
(1.023), which is how the table of "The weakest adds to the strongest" was made.

Not confirmed with a real model. The toy's model is counts, whose chances hang on seven tokens
where a transformer's hang on all of them. Qwen2.5's own tokenizer has a fifth more places a
byte where a token could stop or go on (0.865 against 0.710). And a flagged card is no card:
it gives a byte a chance only to one who also pays for its flags, so the loom's mix, and a loom
taken as a card, cannot hold it as it is. One measurement with the model itself settles the
first two. The plan this serves is written and not built: a person's strong device reads, at a
pass a token, the chunks their other devices judge by and are tested on, and those devices
join what it says with their node's mix, beside the node and outside its keep rule.

## What a device knows: counts add, and what that is worth

The crowd above shares ways of looking, and each device fills them with its own text. So four
nodes that each hold a different quarter of the text read no better together than apart
(1.339, 1.270, 1.442 and 1.373 bits a byte after 3,000 tries each; the first alone 1.339): a
way of looking travels, what the text says does not. But counts add: what followed each sight
of a look in two texts is what followed it in each, added, exactly (a test holds a look's
counts lent and folded to the chances of counting both texts, bit for bit). So a device could
lend what it counted and keep its text.

**The most lending can give** (`loomsim`'s `lend`: every node's ways of looking count the
others' text too, its plain counts stay its own): 1.143, 1.135, 1.171 and 1.149 after 2,700
tries, a seventh under, and near a node that holds all four quarters (1.10). The best of the
four gains from the three that read worse: what they have seen it has not.

**What it costs** (built: `Body::Lent`, a look with its maker's counts of its own text;
`Node::lend` makes one for each way a node keeps, the sights seen most often first; a node
that takes one folds it into its own counts for that look, by the rule every card is kept by,
and credits the lender). With a table of at most 16 KB a look: nothing (1.330, 1.261, 1.430,
1.372, and 5 MB sent among the four). 64 KB: 2% (16 MB sent). 256 KB: 7% (1.254, 1.211,
1.302, 1.265; 61 MB sent). The sights seen often are the ones every device has seen for
itself; what a device alone knows is in the sights it saw once or twice, and those are most
of the table. A look's whole counts are larger than the text they count, eight looks' eight
times over, and say nearly all of it: the text itself is the smallest thing that carries
what it says (280 KB a quarter here, a fifth of that compressed).

So lending counts is true and not worth its bytes, and it keeps nothing private that sending
the text would not: what only one device knows is exactly what is its own. Knowledge joins
when text is given, on purpose: between a person's own devices, or to a tape that is public
because its text was meant to be. The lending stays in the node and the simulator, measured
and unused by the tab (a tab's node takes no card that lends counts).

**Sharing text between linked devices** is therefore a switch in the Loom window, off until
a person turns it on and off again when the page loads: "Share text with linked devices". A
device that shares tells each device linked to it (never a stranger's: the hub drops these
messages on a public link, and the pool checks again) the names of the texts it holds that
are not the seed's, thirty-two at a time; one that shares too and lacks a text asks for it,
checks the bytes against the name and gives it to its node to learn from. A device that does
not share is told nothing it remembers and is sent nothing; one that begins to share says
so, and its links tell it anew. Seen in a browser: two linked tabs, the first with a note of
148 bytes in its home folder; it switched sharing on, then the second did, and the second's
node went from learning from 274,232 bytes to 274,380.

**Every card offered is fetched.** Reading the transport for this showed that a device which
offered several cards at once had only the first taken: the rest were never asked for and
never offered again, and a card asked for that never came held its link for good. With
methods and looks a node keeps several new cards a minute, so most never crossed. Now a link
has one card coming and up to 64 waiting their turn, a part that comes has the link waited on
anew, and after 20 seconds of nothing the next is asked for. In the same two tabs: the
second, a minute after its window opened, read at 1.539 bits a byte with the first's cards,
38.5% under counting, where it had stood at 29.6%.

A review of all this before it shipped found no way for a stranger to get, give or learn of
text, nor for a device that does not share to hold or send any, and six faults that were
then fixed, each with a test: sharing went one way when the two switched on in the wrong
order; more than 65 texts told at once lost the rest; on a slow link a late part of one card
spoiled the next; a device that stopped sharing went on asking; a stranger's waiting cards
could pass the sixteen meant to wait; and a stranger could send a card that lends counts.

## In the OS

The loom is the colony's second problem, beside Circles (`programs/pool/src/loom.rs`, the `loom`
program's `member` and `view`). A device runs one node, a worker on one core: the pool feeds it
text and the cards its links send, and reads back what it keeps. The pool judges nothing: it
offers each link the names of the cards its node keeps (at most every 30 seconds, so a card its
own child replaced meanwhile is never sent), a link that lacks one asks and gets it in parts,
checks the bytes against the name, and hands it to its own node to judge. The trail that starts
and stops it is the colony's, on a message of its own; while it lasts a device's workers are the
loom's node, else the colony's members. A profile keeps what it gives (a core or none, let loose
or not) and the ways of looking its node keeps, each as its card (a line of at most a
kilobyte, beside the profile's linked devices): when the page loads again the node is given
them to judge anew, by the rule every card is kept by. A network is too large to keep so: it
comes back from the links, or is trained again.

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

A node in a tab tries a way of looking with every slice of training (the known methods, the
looks dice found before, then looks by its own dice), keeps up to twelve cards, and its
window shows each method as its own text and what it was changed from, each look as its
program. In a browser, thirty
seconds after the window opened: 1.669 bits a byte against 2.502 for counting alone, a third
of the bits saved, by eleven methods and one network (networks alone had saved 8% in fifty
seconds).

What a tab found outlasts the tab (2026-12-23). Seen in a browser: a tab's node, a minute
old, read at 1.668 bits a byte with twelve ways of looking, which the profile kept; the page
was loaded again, and eighteen seconds after its window opened the new node read at 1.624,
35.1% under counting, holding the programs the old one had found, and went on from there. A
released loom gets better by the day, not by the session.

Not built yet: cards four times smaller (8 bits a weight); what it writes held to a parser.

## The public loom: joining with no code

A person may switch on "Join the public loom" in the window. Their tab then meets the tabs of
other people who chose the same, through the signalling function: it asks whether a tab waits
(`seek`); if one does it answers that tab's offer as a paired tab would; and, one waiting or
none, it leaves its own (`wait`) and asks for the answer, seeking again each time so two that
arrive together still meet (and if each answered the other, both drop the same one of the two
links). Three such links at most, open or opening; it is off again when the page reloads,
unless the device is let loose (it keeps going with every window closed): that one joins again
by itself.

A public link is to a stranger and is nothing like a paired one (`programs/pool/src/hub/
public.rs`):

- Only what a card needs crosses it, either way: a card's offer, the asking, its parts, and the
  ping that keeps a link alive. A job, a question to the model a tab shares, what a device is,
  a bond, the colony's finds and both trails are dropped at the hub, at the one place where
  messages leave and the one where they come in. No trail crosses, so a stranger neither starts
  nor keeps going a node here.
- It is never pinned, bonded or kept.
- Only ways of looking are offered to it or given, methods and looks: they hold no text.
  And of those only the ones the device's open node keeps, which is given nothing of the
  device's own (below, "The open loom").
  Never a network, which is trained on the device's own text and may remember it. A card of
  more than 512 bytes is not taken from one (a look is at most 400 bytes of text: what a
  stranger's look can carry in its numbers is its writer's to give, and it is run with no
  loop, no memory and no way out).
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
whoever asks the function can read a waiting offer, any number of times, which holds the
tab's addresses and key; one tab can answer every waiting offer with nothing behind it, or
read the answer to one before its tab does.

**A device let loose joins again by itself** (2026-12-23). Joining is asked for anew each
time a page loads, but for a device whose loom is let loose ("Keep going with every window
closed"): its profile keeps the word (`loom 1 on public`), the pool starts when the page
loads, with no window open, and the device joins again. One left running is then there
for whoever joins, with the tape and the open loom's cards. Its person is told what that
shows: each time the page loads, the device's address goes to the meeting place, to the
server that tells a device its own address, and to whoever joins, until either switch is
turned off. A review before it shipped, by a reader with no part in the writing, found no
way for a stranger, a linked device, a program or pasted text to make a device join; and
found that a switch turned off was kept only seconds later, so a page closed at once
joined again when next loaded (what a person chooses of the loom is now kept at once);
that the pool started at load only for a profile with a device linked for good, so most
would not have joined again at all; that a device giving the loom no core joined all the
same, with no node to judge or offer anything (it no longer joins); that a pinned key was
any line a linked device's description said, where a profile's lines are read by how they
begin (only a key is pinned now); and that removing a profile left what the pool kept of
it, which a new profile that came by its number would have been linked and let loose by
(it goes with the profile). Known and left: two tabs of one profile each keep the
profile's lines whole, so a switch turned off in one is written back by the other; it has
to be turned off in every tab that is open, and the window says so.

Seen in a browser (two profiles in two tabs): one, with no device linked, was let loose
and joined, and its profile held `loom - on public` within the second; its page was loaded
anew and no window opened; the other joined and within a minute said "Linked to 1 other
device". Join turned off in the first, its profile held `loom - on` within the second, and
after its page loaded anew the other went back to looking for other people's devices.

**One is left so** (2026-12-23). A laptop of compusophy's, at their word: Firefox on Linux
with a profile of its own, the page open, both switches on. Its page was loaded anew with
no window opened and it took up the public loom again by itself. A stranger then came to
the live site from another device of the same network (a browser with an empty profile,
a guest who opened the Loom window and turned Join on): the two linked directly (3 ms
there and back), and the stranger's node kept a way of looking the laptop's open node had
made (its window names the maker, a Firefox on Linux, among those whose cards saved it
bits). Two things were found on the way:

- Two devices linked in the public place went on answering each other's offers: each has
  room for three strangers, so each still offers, and the other's offer is what its asking
  finds. Where a second link opened one of the two was dropped, and it began again: a new
  connection, and a new ask of the server that tells a device its address, every half
  minute for as long as both stayed (the test of it saw six answers in forty seconds).
  A device now answers no offer of one it is linked to or is linking to: it reads the
  offer, sees whose key it has, and leaves it; it remembers the offer by its code and
  waits with an offer of its own, as when no one waits.
- Reading an offer takes it from no one. The meeting place gave each waiting offer out
  once, so a device that read one and left it had used it up: with three devices, one
  linked to both others and reading every offer either left would have kept those two
  apart for as long as it asked first. It now gives out the offer given out least
  lately and keeps it waiting until it is answered, and a device names the offers it
  read and left, to be handed another (`api/signal.mjs`, `seek`): four devices asking at
  the same moments were else each handed the same offer over and over.
- On one network a link forms in one direction only where the offer is Firefox's and the
  other browser's firewall lets in nothing but replies. Firefox says its local name to
  the network only once it has an answer; the browser that answers asks for that name
  when it reads the offer, is told nothing, and is left with the public address, which a
  home router seldom turns back inside; and what Firefox then sends it is not let in.
  Seen outside the app, with nothing but the two browsers: Firefox offering, no link
  (22 checks sent, none answered); the other offering, linked 0.13 s after the answer.
  Here the stranger's five answers to the laptop's offers each failed after 15 s, and
  the link came when the laptop answered the stranger's, 3 min after joining, by the
  chance of no offer waiting when the stranger asked. The browsers are as they are, so
  the rule is the pool's: an offer answered, the answer read, with no link come of it
  is not answered again, whoever's it is by its key; the device offers instead, and the
  other answers. An answer no one read was no try (the offer's tab had gone, or had no
  more room): the meeting place says of an offer whether its answer still waits unread.
  A key is what an offer says, and anyone who read a waiting offer can say that key over
  a false one: so a device forgets whom it stopped answering as soon as an offer of its
  own has stood its whole time unanswered, and after ten minutes at most (`VAIN`).
  Whoever keeps false offers there and reads their answers keeps two devices apart
  while he keeps at it, as whoever answers every true offer with nothing behind it
  already could; he gains no more by the rule. A description that says two keys that
  differ is read as saying none, and the meeting place takes no such offer into its
  public place (a browser holds the far end to the key said with the stream, which may
  come after another).
- An offer stands until the meeting place has forgotten it: 200 s, where the place
  keeps one 180 s. A device made a fresh offer after 150 s, and for 30 s more the old
  code was given out with no one behind it.
- The meeting place is the function's own memory, and the function runs as more than
  one instance at times, each knowing only what was left with it. Seen on the live
  site with the rules above shipped: for minutes the laptop and the stranger each asked
  an instance that held only its own offer (twelve asks through one address found an
  offer waiting, twelve through the other none; a minute later both found the same
  one), and an instance went and took the laptop's offer with it, which then stood
  where no one could find it. So a device told twice running that the function knows no
  such code offers anew; and whether an answer was read is said only by the instance
  that gave it out (`join`, 409: it keeps that much of a code once its answer is
  read), so one that knows nothing of a code marks no one. Once both offers were with
  one instance the two linked, by the laptop answering the stranger's, the stranger
  having answered the laptop's once in vain. Left: two devices whose asks reach
  different instances do not meet until they reach the same one. A place that outlives
  an instance needs a store outside the function.
- An offer that says one key and is no description a browser takes was tried at every
  asking for as long as it waited, by every device (test offers left by hand did it:
  a connection made and closed every 15 s). The page makes no answer to such: it is
  tried once, and left.
- A device left an offer of its own only when it found none to answer (2026-12-24, a hunt
  for bugs; not seen on the live site). Whoever kept the place in offers and never read
  the answers had every device answer one, wait half a minute for a link that never
  came, and find the next: none ever offered, so no two met for as long as he kept at
  it, at one offer a device each half minute. A device now leaves its own offer as it
  answers one, so whoever looks can find it; and the meeting place gives each address its
  turn (`seek`: of the address whose offers were given out least lately, the one given
  out least lately), where it gave each offer its turn, and keeps eight offers waiting
  for one address, no more (an IPv6 address is its first 64 bits). One who leaves many
  offers then has one turn in a round, as one who leaves one. Left: one with many
  addresses has many turns. And an offer of a device to which a link is still opening
  is passed over and read again, where it was left for as long as it waited: with every
  device offering, that would have kept a pair that links one way only apart for three
  minutes (the test of such a pair said so).
- Three links at most, and four were seen in tests: of seven devices that joined at
  once one held four after 64 s, as the rules were; with every device offering, one of
  six did after 50 s. A device with two strangers, its own offer waiting and another's
  being answered took the answer to the one as the link of the other opened. Links
  opening count now: it takes no answer, and answers no offer, that would begin a
  fourth, in whichever order the function's words come back; and with three open or
  opening it asks nothing, so an answer it could not take stays unread (no try, to
  whoever gave it).
- A review of those fixes (2026-12-24, by a reader with no part in them) found that a
  device with three places taken, one link still opening, asked to be woken the next
  millisecond at every millisecond until the link opened or its 30 s ran out: it asked
  the function nothing, as meant, but never moved its next look on (363 wakes in 20 s in
  the test that now holds it to its other clocks). And a device refused by the function
  for holding enough offers from its address (eight: tabs behind one router, or pages
  loaded again within three minutes) made a new offer at every look, each refused; it
  now waits a minute. Left, each small: an answer this device's poll had already read
  is closed if a place filled meanwhile, and its answerer then marks this device in
  vain for ten minutes; a device that fills its three places leaves its last offer at
  the function until it is forgotten (180 s), and those who answer it wait 30 s in vain;
  and a pool ended and begun again could take a fetch's late answer for one of its own,
  its posts' numbers begun again.

Two reviews before the rules shipped, by a reader with no part in the writing. Neither
found a way to make a device offer or answer with its switch off, to pass anything but
cards, or to be taken for a paired device. The first found that reading used an offer
up (three devices, above); that the first writing of the second rule would have kept
two devices apart ten minutes for two posts under each other's keys; that an answer the
function refused counted as a try; and that a key was read from the first line that
said one, where a browser goes by another. The second found the four devices handed
the same offer, that an answer no one read counted against a device that had only
reloaded or filled up, and that the dev server's stand-in for the place forgot nothing.
All fixed.

Tests, the meeting place among them as the function keeps it (an offer answered once,
forgotten after three minutes, the one given out least lately given next, those named
passed over): two devices linked, one there first and both at once, make no second link
in 400 s and go on asking; three link each to each, stay so, and two of them that lose
their link find each other again though the third reads every offer first (with offers
used up by reading they never do); four that ask at the same moments link each to
each (they do not where none names what it left); three where what one offers never
opens link each to each; what one of two offers never opens, and they link by the
other direction after one answer in vain (with the rule off the same device answers
again every 45 s and they never link); two that can link neither way try twice each in
500 s; an answer not taken is tried again; with a false offer under each one's key
waiting and its answers read, each answered the false one, they leave each other's true
offers, and link once an offer of their own has stood unanswered (with the forgetting
off they stay apart); with the answers unread they link at once; an offer that says two
keys is read once and never answered, and so is one no browser takes; an offer the
function forgot is made anew within 45 s; told by an instance that knows nothing, a
device marks no one, answers once more, and marks when told the answer was read. The
function itself, run by hand: three offers handed out in turn, those named passed over,
a second answer refused, an answer said to be unread and then read, an offer of two
keys, of none, or of a key not in plain letters refused.

Not yet seen: a stranger from another network, where devices reach each other by their
public addresses and no local name is asked for. Left as it is: a device paired by a
code offers or answers by which one showed the code, so two such devices on one
network pair only with the code shown on the one that is not Firefox.

## The public tape: text given on purpose (2026-12-23)

Cards travel; what a text says only travels with the text (above). So the public loom has a
tape: texts people gave to everyone, one at a time, for every node to learn from. Nothing is
on it that no one gave, and no one decides what is on it.

**Giving.** The Loom window lists the text files of the home folder of up to 8 KB (an app
made in Studio is one) and at least 200 bytes, each with Give. A tap asks "give it to everyone? It cannot be taken
back"; a second gives it. From then on the device offers the text, as a gift that carries
its name (`loom::gift`: a mark, who gave it, the text; named by the hash of its bytes), to
the strangers' tabs it is linked to while it joins the public loom. The file is read anew
at each of the two taps, and if it changed between them the person is asked again: what is
given is what they were shown. A profile keeps the names of the texts it gave, so they are
offered again whenever it is back; Given, tapped, stops the offering (who took the text
keeps it), and a text given before whose file has changed or gone is said so in the window,
with a Stop of its own. The window reads these files first, and whole, of the 512 KB of the
home folder the node is given: cut to the room other files left, one would be another text
than its file's, and the text given would be said to have changed or gone. It lists every
one given, and of the others the first 24.

**Taking: the rule.** A node keeps a card only if its mix then reads its held-out text in
fewer bits. For one text that measure says nothing: on the laptop, with a node as a tab has
it (the page's 400 KB seed, twelve cards, 1.515 bits a byte) and 231 programs it had never
seen, half of them saved its mix under one bit of 8,300 on the judged text, a tenth cost
it three or more, and a page of a software licence "saved" more than the median program:
counts that are sure of themselves gain a little from any text. What does tell a text from
noise is whether the node can read it. Its counts spent on the 231 programs 0.36 to 1.79
times the bits a byte they spend on its own held-out text; on English 2.4 to 2.5 times, on
Rust and JavaScript 2.3 to 2.9, on a lock file, a word list and a table of ports 3.9 to
4.7, on a program written back to front 4.0 to 4.5, on letters by chance 6.6. But what
holds for a text as a whole can be made to hold by padding it, and what holds for one gift
can be got round with many. So a text, and the held-out text it is judged by, are each read
in stretches of 512 bytes (`Node::take`; `node::LIKE`, `TELLS` and `ALL`).

And a gift is **judged by what every device has, never by a device's own text**: the text
all start from, the gifts kept, and what every device holds out of that text. What a node
keeps it offers on, so a rule that asked the node's own files would answer a stranger's
question about them: give a line, see whether it comes back out, and know whether the
person's files hold it. A node that judges a gift itself takes its own text out of its
counts for the judging and puts it back (counts add, so they subtract, exactly); a test
holds two nodes, one with a secret among its own text, to the same answer on every gift, to
the last bit weighed. In a tab the word on a gift is the open node's, which was never given
the device's own text at all (below, "The open loom"), and the node learns from what that
keeps, with nothing asked.
Every device that holds the same gifts therefore keeps or refuses the next one alike:
the tape is one thing, not one per device.

- A node keeps a given text only if those counts spend on **every stretch of it at most
  1.6 times** the bits a byte they spend on the held-out text: all of it is text of the
  kind every device reads, whatever each chunk of it would be for. The worst stretch of the
  231 programs read at 0.38 to 2.00 times (half under 1.17, nineteen in twenty under 1.53:
  one program in twenty-five is refused by this); the worst stretch of every long text of
  another kind at 2.47 and up; a few plain sentences in English at 1.7 to 1.9, which is why
  the bar is not at 2.
- And only if learning it would move what they spend on **any stretch of the held-out text
  by at most 0.3 bits a byte**, either way. A text that saves more tells what is held out,
  by copying it or by being its twin, and a node that learned it could no longer judge by
  that text; one that costs as much is there to spoil the reading. The judged text with one
  byte in thirty-one changed reads like the node's own (1.5 to 2.0 times at worst) and
  would save 1.3 to 2.9; nineteen in twenty of the programs save under 0.28.
- And only if **all the gifts kept would then together move at most a tenth** of the bits
  spent on the text a node judges cards by, and on all that is held out, against what the
  text all start from says alone, saving and costing counted apart. A slice of the
  held-out text in each of many gifts tells it as surely as one copy. So what strangers
  give can move a node's own figure by a tenth and no more, however much of it there is
  and whoever sends it; a tape full of programs given in good faith saved 5.9% at most. A
  gift this alone keeps out waits: the oldest gift that has stayed ten minutes is set
  aside while the node tries again, twice at most, and comes back if the gift is not kept
  after all, so only a gift that is kept makes anything make way.
- Kept, it is learned from as the node's own text is (its plain counts, every way of
  looking's counts, the windows a network trains on), **never judged by**, and no card is
  judged by what it taught a way of looking (below, "The open loom"): no one can
  choose what a node judges by, by giving it text. Of a given text, as of any, the chunks
  every device holds out are held out (one in four, by a chunk's name: `tape::role`), so
  no card anywhere was trained on what another device judges by. A program is mostly one
  chunk, so about one gift in four teaches no one; the window says so of such a file and
  does not offer to give it.

**What it is worth** (`lab`'s `gives`, on the laptop). Nodes made the same way were given
300 programs in turn, 231 of them with something to learn from, and among them 48 texts of
other kinds (the above, and the judged text copied and nearly copied). Each then read 522 KB
of programs no node was given, and the seed's test text:

| takes | keeps | judged | test | never seen |
| --- | --- | --- | --- | --- |
| nothing | | 1.515 | 1.330 | 1.459 |
| everything | 231 programs, 30 others | 1.058 | 1.247 | 1.323 |
| what it can read | 220 programs, 3 others | 1.400 | 1.245 | 1.330 |
| by the rule | 213 programs (391 KB), 3 others | 1.480 | 1.248 | 1.332 |
| by the rule, 128 KB at a time | 122 KB at the end | 1.492 | 1.292 | 1.404 |
| by the rule, 256 KB at a time | 249 KB at the end | 1.467 | 1.268 | 1.361 |

By the rule a node reads programs it never saw in 8.7% fewer bits, and its test text in
6.2% fewer, for text other people gave: all that taking everything gives, to half a
percent. And its own figure stays true: the node that took everything reads its judged
text at 1.058 because it was handed it, and one that only asks whether it can read a text
at 1.400, since a near copy of what it holds out reads well. (Measured again once no card
was judged by what a gift taught, below: before that the judged column read 0.824, 1.293,
1.419 and 1.487, and the other two the same to a thousandth. What a gift is worth on text
never seen is as it was; what it can do to a node's own figure is less.) The three others the rule
kept are of the kind all read (programs with their lines in another order); every text of
another kind was refused, a line of a program said over and over, and all three near
copies of the judged text. A device kept 128 KB of others' gifts at first, the oldest
making way (below): so held, the same gifts gave 3.8% on programs never seen and 2.9% on
the test text, the room and not the rule being what limited it. With 256 KB kept they
gave 6.7% and 4.7%, and that is what a device keeps now (192 gifts at most); with room for
all 391 KB, the 8.7% and 6.2% above. All of them together then save a node 8.9% on what it
judges by, close to the tenth the rule allows: past that it is the rule that says how
much a tape may be worth to a node's own figure.

**Carrying** (`programs/pool/src/loom/tape.rs`). A gift crosses public links only, by
three messages of its own (`Gave`, `Take`, `Gift`): the text a device shares with its
person's own devices travels by other messages, which the hub drops on a public link, so no
mistake in one path can hand a stranger text no one gave. A gift that comes is checked
against its name and handed to the node, and what the node keeps the device offers on in
turn: a text many nodes can read spreads, one none can stops where it was first refused.
A profile keeps the gifts its node keeps (a line each, in hex, under a storage key of
their own, so storage with no room for them still keeps the linked devices); a new node
judges them anew when the page loads again, so the tape outlasts its tabs. A node with
nothing to judge by (its seed has not come) is given no gift, and none is lost for it.

What strangers can use up is a stranger's share, whoever they are and however often they
come back. A device keeps 256 KB of others' gifts, 192 gifts at most, the oldest
making way for a new one once it has stayed ten minutes, so the tape turns over no faster
than that whatever is sent.
Four gifts are on their way or wait for the node at most. Forty-eight gifts are asked of
one link in ten minutes and ninety-six of all links together, which no coming and going
renews. A link is told of two gifts every thirty seconds, is sent only what this device
told it of, each once, and all links together are sent a megabyte in ten minutes. What is
over waits its turn: an offer is not lost for coming at a bad moment. A part of a gift (as
of a card) is 48 KB or the rest of it, so a link cannot hold a name by sending a byte at a
time.

Seen in a browser (two profiles in two tabs, each joined to the public loom): the first
gave an app of 433 bytes from its home folder, a tea timer; within half a minute the
second said "This device keeps 1 text others gave, 1 KB, from 1 giver" and its node
learned from 274,665 bytes where it had learned from 274,232. The first then gave a note
in English of 148 bytes: the second did not keep it (a text that short can no longer be
given at all). The second page was loaded again, with the public loom off: its new node
judged the app anew and kept it. With the rule as it is now, a second app of 217 bytes went
the same way: given, kept by the other tab within a minute, and kept again after that
page was loaded anew.

Known and left:

- The tape lives in the tabs that are open and the profiles that come back. With no device
  there, nothing is offered. A device let loose ("Keep going with every window closed")
  that joined the public loom now joins again by itself when its page loads anew (its
  profile keeps the word: `loom 1 on public`), so one left running is there for whoever
  joins, with the tape and the open loom's cards; a laptop of compusophy's is left so
  (2026-12-23), and while it runs the tape and the open loom's cards are there.
- Who gave a text is what the gift says, as a card's maker is.
- Text of the kind all read that says nothing passes the rule: a program's lines in
  another order, what a loom itself writes. It costs a device no
  reading (measured above) but takes room on its tape; the turnover bounds it (256 KB in
  ten minutes at most, however many strangers send) and ends it when the sender leaves.
- Text of another kind passes if it is cut fine and mixed with text of the kind all read,
  about a third of every stretch: the rule reads stretches, not sentences. And what the
  tape holds makes text like it a little easier to keep.
- Only text like what every device starts from is kept, since a gift is judged by nothing
  else: a device whose own files are prose keeps no more prose than any other. A tape for
  another kind of text needs a seed of that kind.
- The room is 256 KB a device: a profile keeps it in the page's storage (half a million
  characters of it, a tenth of what a page may keep), and both of a device's nodes count
  it. Held whole, the same gifts were worth a third more (above).
- Any program of the OS can ask the pool to give a text, as it can ask it to join the
  public loom; only the Loom window does. A program from elsewhere cannot ask.
- The cards of the public loom were older than this and were still judged by a device's
  own text, and what a device kept it offered on: closed the same day, without ending the
  relay (below, "The open loom").

Two reviews before it shipped, each by a reader with no part in the writing. Neither found
a way for a byte of text no one gave to reach a stranger. The first found that a gift
saying a chunk twice left counts behind when forgotten; that the two measures of a gift
were means, so the held-out text could be told a slice in a gift, and text of another kind
carried in by padding (hence the stretches, and all gifts together); that a stranger who
came back as a new link got a new share (hence the shares of all links); that Give gave
the file as it was when the window opened, not as it is; and that offers which came at a
bad moment were lost. The second found the fault in the rule itself, above: judged by a
device's own text, what it kept could be read from outside as a yes or no about that text.
It also found that a gift never kept could make kept ones make way; that a chunk every
device holds out rode along unread; and that a failed fetch of the seed would have had a
node refuse, and a profile lose, every gift kept before. All fixed, each with a test.

- A text may be given by many; each device keeps the first copy it meets.
- A quarter of all given text is held out by every device and teaches no one. That is the
  price of a figure that means the same on every device.

## The open loom: what a stranger is told (2026-12-23)

Which cards a node keeps says what its text is like. A card is judged by the text a device
holds, its own files among it, and what the node kept the device offered on. So a way of
looking written to gain only where a certain phrase comes often would be kept where it
does, and come back out: no text crossed, but a yes or a no about someone's files did, to
whoever wrote the card. The tape's first rule had the same fault and was changed before it
shipped (above); the cards, older, had it still.

To offer strangers only what a device's own dice made would have ended what makes this a
swarm, a card going from stranger to stranger and kept where it helps, and would not have
closed it. A node changes the looks it keeps by chance, so a stranger's look kept for a
device's own text would come back out as its child, signed by the device. And a name seen
once is not asked for again, so the asking alone would have told. What a device shows
strangers has to be made of nothing its own text touched.

**Two nodes** (`programs/loom/src/member.rs`). So a device runs two.

- *The node* reads by everything it holds: the text all start from, the tape, its own
  files, what its person's other devices share. It hears every card and trains networks.
  What it keeps goes to its person's own devices and no further.
- *The open node* is given only what every device has: the text all start from, the gifts
  of the tape, and the cards strangers sent. Never a byte of the device's own text, nor a
  card that came by it (one the node made, one a device of its person's sent). It keeps a
  card by the rule every card is kept by. While the tab joins the public loom it tries
  ways of looking by dice of its own, the known methods and the looks dice found before
  first. And its word on a gift is the device's: the node learns from what it keeps, with
  nothing asked (`Node::keep`).

What the open node keeps is all a stranger's tab is offered or given. What it finds the
node tries too, never the other way.

The pool keeps the two sides apart as well (`programs/pool/src/loom.rs`). The names seen
and the cards on their way are kept separately for strangers' links: a stranger who offers
a card is asked for it, or not, by what strangers sent before, whether or not the device
holds a card of that name for itself. A profile keeps the open node's cards on lines of
their own (`open `), and a new pool gives them to both nodes to judge anew.

And neither side waits on the other. A line to the worker has two sides: the device's own
(its text, a card one of its person's devices sent) and the strangers' (the text every
device has, a stranger's card, gifts), each given as it comes, the text every device has
held in room of its own. So how many of a stranger's cards a device takes in, and which
the open node has judged when its dice fall, follow from nothing the device holds for
itself. The node hears a stranger's card once its own text is all in, in whatever line
that is. And strangers' links are asked and told once a second, never at the moment a
node answers: when a line ends follows from all a device holds, and is not to be read
from when a stranger is asked for its next card.

So this no longer rests on a rule being careful: the open node cannot say what it was
never given. Three tests hold it. In the `loom` program, two devices, one with a phrase
said over and over among 200 texts of its own, are sent the same cards and given the same
texts by strangers, and both join: in every answer the open node of each says the same,
word for word, and each the same on every gift, while the two nodes themselves keep
different cards. In the pool, a card a node keeps for itself goes to its person's device
and never to a stranger, who gets nothing for asking for it by name, and who is asked for a
card of that name all the same when offering one. And with a real node behind the pool, a
stranger's tab is run against a device for two minutes, twice: once the device holds
nothing of its own, once it holds text of its own from before the seed came (a file that
is one of the seed's among it), is given 600 KB more half a minute in, and has a device of
its person's sending it cards. Message for message and second for second, the stranger is
told the same (139 messages: cards asked for and offered on, a gift taken).

**No card is judged by what a gift taught.** The gift rule bounds what a gift tells the
plain counts of the held-out text. A way of looking reads otherwise, and every way of
looking a node keeps counted its gifts too: so a text written for a look could tell that
look everything. The held-out text with a space after every byte moves the plain counts
hardly at all (no run of seven bytes matches), and a look that passes over spaces then
reads the held-out text in under seven tenths of the bits: a node given both kept the
look, where a node given the look alone refused it. One such look in every open node, and every figure would
have been false and no honest card worth keeping beside it. So a card is judged, and a
node's figure made, by counts no gift is in (`Node::weigh_card`): what a gift taught a way
of looking serves what the node reads and writes besides, never what it keeps or what it
says of itself. What strangers give can now move a node's figure by the tenth the gift
rule allows the plain counts, and by nothing else.

**One loom everywhere.** Every open node judges by the same text (what every device holds
out of the text all start from), so its figure means the same on every device and can be
set beside any other's; devices differ by the tape they hold and the cards that have
reached them. That is the model no one owns, as one device has it. The node beside it is
the same model with what only that device knows. The window shows both.

**What it costs** (the laptop, the page's seed; `how_long_the_open_node_takes`). A line of
twenty training steps took 2.24 s with the open node idle and 2.33 s with it trying a way
of looking each line: 4% of the node's time. By counts alone the open node reads the
held-out text at 2.502 bits a byte; after 40 such lines at 1.516 with twelve cards, after
240 at 1.499. (The node beside it, which heard all of that and tried as much again by its
own dice, read the same text at 1.453.) Memory is the real cost: a node with the seed
counted is 20 MB, twelve ways of looking with their counts about 25 MB more, so the open
node adds some 45 MB to a tab's worker.

Seen in a browser (two profiles in two tabs, the new build): before joining, the open loom
of one read at 2.502 bits a byte with no way of looking, as on the laptop to the last
digit; the other, which keeps a text someone gave, at 2.494. The first joined, and within
seconds kept three ways of looking (2.312). The second joined, the two linked, and within a
minute its open loom kept twelve and read at 1.515 (the first: 1.518), with the gift it
kept before still kept, now on the open node's word. With the build as it shipped, both
pages loaded anew: each open node judged anew the cards its profile kept (five of them
half a minute in, not joined: 1.680), and joined and linked again they read at 1.490 and
1.495 with twelve each.

Two reviews before it shipped, each by a reader with no part in the writing. Neither
found a way for a device's own text, or a card that came by it, to reach the open node or
a stranger. The first found that the two sides still met in the worker's line: a card of a
person's own device was given first and a stranger's waited, so when a device next asked
a stranger for a card said how full its own queue was, and with two of a person's devices
on the public loom the old yes or no could be read in that, a card kept on one showing as
a pause on the other (hence the two sides of a line, and the second). And that the open
node's dice were the node's own, one draw behind. The second found the look written for a
gift, above; that a profile saved before a new node had judged its cards lost them, and
that cards given a node with no text yet were lost (the node's own cards too, since
before); that a stranger who sent much held up every other, whose offers were dropped;
that a card with a mark in its maker's name was kept under a name the pool had no bytes
for; and that the tests would have passed with several of these wrong. All fixed, each
with a test, among them the two-minute one above, which fails again as soon as the
strangers' side is made to wait on the device's own.

A stranger's tab is given a card it was told of, once. Each stranger's link has its share
of the cards that wait to be judged (sixteen, shared between the links), and an offer made
when there is no room waits its turn.

Known and left:

- What a device's dice find on its own text now stays with it and its person's devices.
  A stranger gets what its open node's dice found on the text every device has. What only
  one device knows reaches the others when its text is given on purpose, to the tape.
- The two nodes each count the text every device has, and each fills its own counts for
  ways of looking both keep. Held once, the open node would cost little memory.
- The text the open node judges by is the page's, known to everyone, so a way of looking
  can be fitted to those 5,000 bytes by search, a stranger's dice as well as a device's
  own. A look is at most 400 bytes and holds no text, so it cannot say them; what it
  earns there the test text would show, which nothing here reads yet.
- One worker runs both nodes, so how long a line takes follows from all a device holds:
  how busy a device is shows in how many cards it takes in a minute, to the second. What
  it is busy with does not. A worker of its own for the open node would end that, at the
  cost of a core.
- A card's readings of the judged text are made when it is heard and when the node's own
  text changes; a gift kept since has moved the plain counts under them a little (the
  tenth the rule allows) until then.
- A card's maker is still what the card says.
- The figures (below) are read on the window's clock, the device's own at every asking and
  never skipped, so a card kept for its own text shows as no pause after it. A figure whose
  ways of looking read no gift still moves with the counts' row, which knows the gifts kept:
  fifteen honest gifts moved a test node's weave 1.54 times as much as its counts alone
  (3.71% against 2.41%, `a_gift_moves_the_weave_little_more_than_the_counts`), inside the
  tenth the gift rule allows the counts, and less than they moved a writer's weave over the
  same text, whose ways of looking read the gifts too (4.52%).

## Reading by a weave (2026-12-24)

A node's mix sums its cards' chances, each weighed by what it gave lately. Summed, a card
can only add where it is right; it cannot say "not that" where the others guess. labx (a
scratch lab, one harness, a crate a way under trial) tried ways of joining a node's own
rows, each read from a fresh start and judged on the text a tab's node judges by (40 chunks,
68,068 bytes), then once on its test text (32 chunks, 54,295 bytes) and on 40 programs of
another collection (63,125 bytes), carried from text to text. Bits a byte:

| reader | judged | test | fresh |
|---|---|---|---|
| counts alone | 2.1344 | 2.0005 | 2.0728 |
| the loom's mix | 1.4203 | 1.3876 | 1.4102 |
| a product of the rows, rate 0.001 | 1.3636 | 1.3382 | 1.3537 |
| LEARN (the weave) | 1.2748 | 1.2396 | 1.2427 |
| the lab's best, every reader (22 times the time, 109 MB more) | 0.9137 | 0.8771 | 0.8374 |

A tab reads its figure cold: the first judged chunks in their names' order until 5,000
bytes (5,470 bytes, four chunks). On the first three, from a fresh start, LEARN read 1.3695
against the mix's 1.4922 (8.2% fewer); its plain step alone, 1.4088; everything forgotten at
each chunk, 1.3890; without homing, 1.3801.

**What shipped** (`programs/weave`, `Node::reading`). LEARN, as measured: before each byte
the weave is given the node's counts' row and each kept card's, in their names' order. It
makes two rows more of them (their sum, weighed by what each gave lately, and the most any
gives), raises every row over a floor of its own to a weight it learns, multiplies them
with a learned constant for each byte, and learns from the byte that came: the weights by a
plain step and a second-order one drawn home to their long-run average, the floors and the
constants down their slopes. 526 numbers with thirteen rows. It sees rows and bytes and can
name nothing else (a crate of its own: the compiler holds that), begins from the same
numbers at every reading and keeps nothing, so a figure is made of what the node holds now.

**The mix keeps; the weave reads.** Cards are kept, credited and told by the plain mix,
unchanged, its keep rule and ledger and gift verdicts to the last bit: every labx figure was
measured on cards the mix kept, it costs no tries, and the open node's keep rule, which two
reviews passed and which is all a stranger is told, stays as it was. The window's title is
the weave's figure, and beside it what the cards' plain mix and counting alone read the
same text at. Keeping by the weave is a later phase, measured first and reviewed for the
open node before it ships.

**Ways of looking read no gift.** The mix judges a card by counts no gift is in. The weave
reads by the same: each kept way of looking holds what the judged text sees of its counts
from before the gifts are folded in (`Kept::seen`, copied slot by slot, so it reads alike to
the last bit), remade wherever the judged chances are, never by a gift kept later. A text
written for a look (the held-out text with a space after every byte) moved the figure 2.6%
the wrong way, by the counts' row alone, where a live writer's reading fell 31%.

**The floats.** A figure is set beside other devices', so the weave uses only IEEE's basic
operations, a square root, a floor, and a logarithm and exponential of its own (`fx`), in
loops of a fixed order; the rows of the counts and of the ways of looking are made from
integer counts, and rows go in their names' order. The same rows and bytes give the same
bits natively and in every browser (wasm has no fused multiply-add, and Rust makes none).
caps.sh fails the build on any std float function whose last bits the platform's library
decides (every one std has, called as a method, by `f64::` or by `<f64>::`; it first tries
itself on a line of each), a fused multiply-add or other intrinsic, shared mutable state, a
hash map, a clock or any dependency in the crate. The weave and labx's own arithmetic (the
platform's ln and exp) read a test stream 2e-14 bits apart on a byte at most. Two things
this does not reach. A network's row (a device's own node only: the open node keeps none,
and a stranger's network is never taken) comes from its forward pass, which uses the
platform's exp and tanh, so a device's own figure with a network kept may differ in its
last bits natively and in a browser: only the open figure is promised alike on every
device. And which cards a node keeps is the plain mix's, with the platform's log2, as are
the gift verdicts, unchanged: at an exact tie two devices could keep differently, and then
read different figures; holding the same, they read the same.

**The clock.** A reading is long, so it is made only when asked: while a window has said
within 45 s that it shows the loom, once the open node has text to judge by, the pool asks
for the figures once in 30 s (`v`), at the node's next line. The node reads at every such
line and at every text it is asked to write, never skipped; the open node only where what
it holds changed (`Node::key`, all of it public). Never at a node's event: a card kept for a
device's own text must not show as a longer line after it, the pause the open loom's first
review closed. What still shows is how busy a device is, which this page already accepts:
a reading's length follows how many cards a node keeps before it is full, its networks and
its window, as every try's cost already does. A figure read before the node's cards last
changed is of other cards, and is not said: a page loaded anew showed for half a minute a
figure read before its profile's cards came back (2.343 bits a byte, the counts' row alone,
beside a mix at 1.705), as though the weave read worse than the mix; until the node reads
again the window shows the plain mix's figure.

**Measured** (`lab`'s `weaves web/tape/seed.txt`, the PC, natively; the node labx measured:
the page's seed, 240 tries by the dice 7, twelve cards). The window: the weave 1.3762 bits a
byte, the mix 1.4989, 8.19% fewer. Every held-out chunk read as labx read them, one weave
carried: judged 1.2748 against the mix's 1.4203 (10.24% fewer), test 1.2396 against 1.3876
(10.66%), labx's figures to the fourth decimal. The window's six ways of looking that read
all the text hold 995 KB of counts for it (100 to 230 KB each). A reading took 0.94 s (171
us a byte: 33 for the rows, 138 for the weave) and 1.54 s with the machine busy; labx's
LEARN took 47 us a byte, and most of the difference is the weave's own logarithm and
exponential (17.8 and 19.3 ns against the platform's 7.9 and 7.6). Not yet seen: a reading
as wasm (in a browser and under WASI, which decides whether the figures come every 30 s or
every 60), and the laptop's runs of the plan's shipping gate.

**Writing.** A text asked of a node is drawn from its weave, which begins where the node's
reading ended and learns from how the text begins, never from what it draws. Held to the
language it writes whole programs as before. Begun as no program begins, the weave hedges:
after `))) so it goes ` a writer from the node's reading gives the bytes past 127 from 5% to
22% of its chances, where the mix gave them 0.002%, since the surprise drives the sum of its
weights from 1.6 to 0.16 (from the fixed start, one surprising byte turns them negative), so
a free text had bytes that are no text's. A writer now draws only a byte the cards' plain mix
gives at least 1e-5 (`write::EXPECTED`, or the mix's likeliest where it gives none that
much), and judges the others last, only where the language lets none of those follow: after
that beginning eight dice each wrote plain text, where with the guard taken out the test
fails.

Left for later phases, each to be measured first on the cold window: a cheaper logarithm (fx's
costs twice the platform's, and the weave is four fifths of a reading; one read from a table
changes the figures' last bits, so it ships with new golden figures of its own); a public
start (the numbers LEARN ends with on held-out public text, shipped as constants); this text's
and the tape's long contexts as rows; sse's tables after the weave; recall of what was read;
what knows applang, kept by measurement; keeping by the weave; networks as rows on a device
that trains them. The lab's best reader joins all of them, 32-36% under the mix.

## The pair: a node beside a model, a byte at a time (2026-12-26)

The measurements above ("byte by byte") joined a node with a model made into a card, which
costs two passes of the model a byte. `programs/loom/src/pair.rs` joins them at about a pass a
token, a fifth of that. It is the code a tab runs.

**What crosses.** For each token of a text, cut as the model's tokenizer cuts it: how long the
token is, and what the model thought likely there, from the tokens before it alone. Before each
byte a reader needs only sums over the likely tokens that begin with the bytes read so far: how
many of them end there, and how many go on with each byte. So those sums are what crosses, for
each place in the token that came: a chance a byte, down to three in 100,000. Thousands of
tokens count (4,096 are asked of the server), in some hundred bytes a token. Where the model is
unsure whether the token ends at the bytes read so far (a chance of 0.1 or more), and it does
not, it makes one more pass and says what it would have thought likely had it ended: a *look*.
And at the end of a chunk one number, what the model alone spent on it: the sum of its exact
chances of the tokens that came. Never one token's own, which would tell the reader the future.

**How it is read.** Before each byte but the first the pair is told whether the token stopped
(a flag), then the byte; where the model was unsure of a stop the byte comes first, read by both
answers weighed together, and the flag after it, when the byte has all but said it. What the
likely tokens leave out is an escape: its bytes are drawn from the node's row, and it stops after
each with chance 0.4. So every text under every cut stays possible.

**Two joins, both read, one chosen by measuring.** Summed: flag and byte as one symbol, the
model's chance and the node's weighed by what each gave lately, a fiftieth handed round.
Multiplied: the two rows raised to two learned weights and made to sum to one, the flag moved by
which answer the node's row fits better. Multiplied won everywhere, and is what a tab reads by.

**It cannot cheat.** In a world of three symbols and twelve tokens that begin one another, the
chances of every text of five and of six symbols under every way of cutting it, from a fresh
start and from a moved one, with none, one, four or all of the tokens known and what is unlikely
at a place said or not, sum to 1 within 1e-9 for the model's say alone and for both joins. A
model that looks ahead (it always counts the token that comes) is caught by the same sum.

**What crosses was first a list of tokens**, 64 and then 255 of them, each with its chance. On
program text it did; on prose it lost: beside this project's own notes, 6% of the tokens were in
no list, and the pair spent 4.5% *more* bits than the 7B alone. Naming the long tail by its first
bytes halved the loss. Then the question was turned round: not which tokens, but what does the
reader ask of them? Only sums. Beside the 0.5B on those notes they take 50 bytes a byte of text
where the lists of 255 took 450, and leave out one token in a hundred where the lists left out
nine; and the loss turned into a gain, there and beside the 7B (below).

**The gate, passed.** `lab`'s `served` reads the seed's held-out texts with a real model's server,
a pass a token, and scores the pair beside a real node (240 tries of a tab, reading by its
weave). The figure to beat is what the model alone spends on whole tokens, its exact chance of
each. The bar was 70% of what the model's exact chances of every byte, summed with the node's,
had gained. Qwen2.5-Coder-0.5B on a processor, no looks:

| bits a byte | node | 0.5B alone | the two, summed | multiplied | fewer | of the exact gain |
|---|---|---|---|---|---|---|
| judged, 40 texts (68 KB) | 1.328 | 0.878 | 0.779 | 0.740 | 15.7% | 110% |
| tested, 32 texts (54 KB) | 1.321 | 0.886 | 0.782 | 0.742 | 16.2% | 110% |

All 72 read better together than by the model alone. The records take 40 bytes a byte of text,
and one token in two hundred is left to the escape. Looks are worth about half a point more
(18.1% for 17.6% on the first five texts) for 9% more passes. The first way, by lists of tokens,
read the same 40 at 13.7% fewer and the 32 tested texts at 14.8%.

**Text only the device holds** (this project's own notes, the chunks a node holds out; the node
learned the rest, no model has seen it). The node alone is far behind a model on prose, and
helps it all the same:

| bits a byte, our own notes | node | 0.5B alone | the two | fewer |
|---|---|---|---|---|
| judged (8 KB) | 2.246 | 1.681 | 1.614 | 4.0% |
| tested (8 KB) | 2.081 | 1.572 | 1.483 | 5.7% |

**A 7B** (Qwen2.5-Coder-7B, briefly, on the PC; few texts, so the figures are rough; this table and
the one above were read with looks, where the model is asked what follows inside a token, unlike the
gate's: without them the first row is 17.35%, our notes beside the 0.5B 3.8% and 5.4%):

| bits a byte | node | 7B alone | the two | fewer |
|---|---|---|---|---|
| shown nothing first, five judged texts (6.5 KB) | 1.372 | 0.676 | 0.556 | 17.8% |
| shown 64 KB of the seed first, the same five | 1.372 | 0.349 | 0.338 | 3.0% |
| our own notes, two chunks (8 KB), shown nothing first | 2.246 | 1.407 | 1.366 | 2.9% |
| our own notes, the same two, shown others of them first | 2.246 | 1.148 | 1.147 | 0.05% |

So the thesis holds where the model has not seen what the device knows, and not where it has
been given it: a 7B shown others of our own notes gains nothing from the node (one text of two
read better, one worse). What the node knows, a long prompt carries too, at the price of the
model reading it. A node that is worth something there as well is step 3 of the plan. The live
figure is of a model that is shown nothing first, and the window says so.

**What a text begins after matters.** Begun after its end-of-text token, by our own choice, the
0.5B read about 40% worse (1,028 bits on a text it reads in 733 after nothing and 738 after a line's
end): Qwen's tokenizer begins a text with nothing. A text is now begun after a line's end, after
whatever the server itself says its model begins with.

**Live** (`programs/pool/src/model/read.rs`, `loom/pair.rs`; the worker's `beside.rs`). A device whose
window shows the loom asks a model its person shares, on the device itself or on one linked to it
and theirs (never a stranger's), to read the text every device holds out: 5 KB of what cards are
judged by, then 5 KB of what they are only tested on, a chunk at a time. The model's device
sends the records as they come, and works a second and rests as long; a question put to that
model goes first. The device's node reads beside them and says three figures: its own, the
model's, the two together. By a switch in the window, off each time the page loads, the model
reads up to four chunks of the person's own held-out text too. That text goes to the device that
shares the model and no other, and that tab forgets it once it is read (the model's own server
may hold the last one until it reads something else); the records of the seed's chunks are kept,
for the next device that asks. The node keeps no card for the model's sake and says nothing of it.
In two linked tabs on one machine, the 0.5B on its processor: 0.748 bits a byte together on the
5.8 KB only tested on, where the model alone spent 0.845 and the node, minutes old, 1.291, 11.5%
fewer; on a page of prose of the person's own, where that node had learned only the seed's
programs, 1.704 against 1.703: nothing. Turned off in the middle of that page, the switch
stopped the model within a second.

**A reader who wrote none of it** went through it before it shipped, driving the code from a crate
of its own. No way was found for a stranger to get a text, a record or a figure, or to cause a
read. Eleven things were wrong, each fixed with a test that fails without the fix (tried). The
two that mattered: the Assistant could turn on the reading of a person's own files without
asking (it asks now), and a stranger could tell from the time between two asks that a model is
near, since every five minutes one line of the node's took twice as long. A text read beside a
model now takes the place of a slice of training, one a line; and a stranger's ping is answered
once a second, on this tab's clock.

Known and left:

- How busy a tab is still shows to a stranger who times it, as before; a text's reading and a
  slice of training take about as long, not exactly.
- A chunk of a person's own text cut inside a letter (most of them, in text whose letters are two
  or three bytes) is not read by the model.
- A tab trusts its own person's other devices to say what their model said.

## The two write together (2026-12-27)

Step 2 of the plan: a device with only a node and one that runs a strong model write one text.

**Reading better is not writing better.** The first way tried was the pair's own: each token
drawn by the two rows multiplied, as they read. It writes no more whole lines right than the
model does. Shown the text before, each says what comes next by its likeliest token, and a line
counts when all of it is right:

| lines right | the model alone | the pair |
|---|---|---|
| 0.5B, 72 held-out texts (judged, tested) | 27.9%, 27.2% | 28.2%, 26.2% |
| 7B, shown nothing first | 40.4% | 40.0% |
| 7B, shown the seed first | 52.5% | 52.5% |

(The 7B's are of both walked a byte at a time, so that the way of walking is not what is
measured.) A node sixteen in a hundred better at saying how likely what came was moves few of
the first places: it knows how sure to be, not what to say. So the product is no part of what a
tab writes by. (`loom::pair` keeps it, tested; `lab`'s `writes hits` measures it.)

**What a weak device has that the model lacks** is what it holds, and what it can check. So
`programs/loom/src/two.rs`:

1. *It shows the model pages.* Of the texts it holds it takes those nearest what was typed
   (`pages.rs`: runs of six bytes they share, each worth more the fewer pages have it), 4 KB of
   them, the nearest last, and sets them before the beginning.
2. *It holds a program to the language.* The model writes 48 tokens at a time and says, at each
   place, up to 24 it thought likely. The device goes along them by applang's grammar, and at the
   first that no program could go on with takes the likeliest that one could.
3. *It compiles it.* Once the program is whole, a name or a type that is wrong sends it back to
   the place, to take what else the model thought likely there; eight times at most.

The device spends next to nothing (going along a run takes under a millisecond). The model
writes again what follows a cut, and what it wrote past one is lost: a text cut often costs it
more than its own did, and the window says how many tokens each took.

**Pages chosen near beat pages chosen blindly, and both beat none.** The 0.5B reading held-out
texts, bits a byte, and the lines it gets right by its likeliest tokens, after the first quarter
of each; what shares over a third of a text's runs with it was never shown:

| shown first | 16 programs | lines right | our own notes, 4 chunks |
|---|---|---|---|
| nothing | 0.642 | 33.4% | 1.506 |
| 4 KB chosen blindly | 0.512 | 32.8% | 1.495 |
| 4 KB nearest | 0.487 | 35.5% | 1.387 |

On programs most of the gain is seeing the language at all; on notes no model has seen, all of it
is the choosing: 7.9% fewer bits where pages chosen blindly save 0.7%.

**Programs finished.** The IQ suite's held-out tasks (tiers 1 to 3, programs of 400 to 2,400 bytes,
the same ones for each way: `lab`'s `finish`): the model is given what was asked and the first
half of a program that does it, and writes the rest, its likeliest token each time. `iq score`
grades it: does it compile, does it run clean, does it pass the task's own check, which it never
sees. The pages are programs of the suite's trained-on families, none that shares over a third of
the one asked for.

| | compile | run clean | pass |
|---|---|---|---|
| 0.5B alone, 40 programs | 13 | 0 | 0 |
| shown pages, not held | 7 | 4 | 0 |
| held and compiled, shown nothing | 15 | 1 | 0 |
| **the two** (all three) | 23 | 14 | 0 |
| 3B alone, 24 programs | 4 | 0 | 0 |
| **the two** (all three) | **21** | **17** | **5** |

A 3B that has never seen applang finishes none of 24 programs, even given half of each; with a device
beside it that holds other programs and the language's own compiler it finishes five, and
seventeen run. (Seventeen to none is no chance; five to none alone would be, one time in sixteen.)
Of the twelve that ran and failed, most missed a word the check looks for, one only at the
check's 38th line. That is what a weak device is worth to a strong one here: not its arithmetic,
but what it holds and what it can check. Neither half does it: shown pages and not held, the 0.5B
compiles less often than alone; held and shown nothing, most of what compiles shows nothing on the
screen. The two took 8,928 tokens where the 3B alone took 9,673, for they stop where the program is
whole, and half as long again (188 s a program against 130, three threads each), the pages being
read. (The 0.5B ran before a program here could hold an emoji; one of its 160 texts had a letter
past plain ones that the model wrote.)

**Facts.** `lab`'s `finish HOST facts`: 24 facts of this project's own notes (`programs/lab/facts.txt`), each asked for
by a sentence that breaks off before it, in other words than the notes use; the notes are 153
pages. The 0.5B says none shown nothing, none shown pages chosen blindly, and 17 shown the
nearest (two of those after another number, a wrong one).

**Live** (`programs/pool/src/loom/two.rs`, the device that asks; `model/run.rs`, the one that shares
the model). In the Loom window a person types how a text begins and presses Write. With a model of
theirs near, on this device or one linked to it, the two write it together, then the model writes
it alone, with no page shown and nothing held; and as before the node writes one by itself. The
three stand under each other with what the language says of each, the tokens the model wrote and
the seconds. What crosses is the prompt, each run of 48 tokens with what else was likely (some
kilobytes), and where a run is cut. The device that shares the model judges nothing and keeps the
text only while it writes; a chat goes first, and what the model was reading waits. The pages are
those every device has; the person's own files are among them only by the switch that lets a
model read them, and turned off in the middle it stops the text they were shown for. A stranger's
device is neither asked nor answered, and a text a stranger gave is never set before a model.

**A letter may be several tokens.** llama-server says nothing of a token that ends inside a letter:
of an emoji's three it lists the last alone, with the bytes of all. So an emoji lost its first
tokens, in what was shown and in what the model went on from; and the pair, live since the day
before, could not read a text that has one. The tokens are asked for beside the chances now and set
beside them, a letter's up to the nearest that ends as it does (two thumbs in a row are the same two
tokens twice); and where the pair is told nothing of a place it asks once more with another token
written there, which moves none of the chances.

**A reader who wrote none of it** went through it before it shipped, driving two linked devices from
a crate of its own: eleven things were wrong, each fixed with a test that fails without the fix
(tried). The two that mattered: turning off the switch for one's own files did not stop a text they
had been shown for, and the Assistant could send what was typed without asking, by Enter, where
a model had come near since it last looked at the screen. Sending is another word now than writing
here, the button that sends is another button, and Enter asks whichever shows. The others were a
broken-off program called whole after going back, a text cut in more than 64 places given up, a
cost said too low, and words that were not true in every state. The same reader then went through
the fixes and found six more, five of them about letters: the same emoji twice ended the writing
with a false reason, and a program with one in a label was cut short, for the hold took plain
characters only where applang takes any in a string. Those are fixed and tried the same way.

**In two linked tabs** (the 0.5B on three threads of a processor, the page as built), begun
`state goats = 0; label "Goats: " + goats; button "Add a goat" {`: the two wrote a counter with a
second button that empties it, a whole program whose names and types check, in 48 tokens and 14
seconds, most of them the model reading the pages it is shown; the model alone wrote `state goats++;`
inside the button, no program, in 48 tokens and 3.5 seconds. Begun `The vet of the goats
is Doctor`, with a note about a goat shed among the first tab's own files: with the switch off,
"Doctor Smith", from nowhere; with it on, the name the note has, and what else it says of them.

## The device runs what they wrote, and the models mend it (2026-12-27)

A program that is whole and compiles may still stop when it is run, show nothing, or leave out what
it began: 4 of the 24 the two finished above ran no further, and more ran and did not do what was
asked. So the device runs it (`programs/loom/src/mend.rs`), at no cost to the model, as a person
would try it: three times, with its buttons pressed, its boxes typed in, its keys and its clock
(`applang::smoke`). It looks, in this order, for

1. what does not compile, or stops when it runs, and where;
2. a program that shows nothing;
3. a state or a function that is named and never read;
4. a word the ask says is to be shown ("a label says Ready") and no string of the program holds.

The last two are signs, not proofs, so they were tried first on the 1,698 programs of the suite
that are right, what was asked set before each: 4 have the first and 29 the second, 2% in all.

**All that is right is kept.** The model is not asked for the program again: it writes the one
statement that is wrong, or the state or function that is missing, or what comes after the end,
after a line of comment that says what is wanted, in 16 tokens at a time. What it writes is held to
the language, put in its place and run, and kept only if the program then comes farther; else the
next likeliest way to begin is tried, four for each wrong and sixteen in all (one, where something is
lacking: asked again, a model names it in a line that is of no use). A statement said twice, or
helped by none of the four, the device leaves out itself; a model that writes nothing has taken
nothing out. It ends where nothing is wrong, where nothing helps, or where running it has cost sixty
million steps (a few seconds). So the program never comes out worse by the device's own measure, and
what the person typed is never touched. (A program that lacked something was at first also written
anew whole. In 9 tries that helped 4 times, each time the same program, and one of those hid the
button that starts it; a reader who wrote none of this showed it could cost any working program its
buttons for one word of the ask. It is gone.)

**Any number of models mend one program at once.** What is wrong is a place and a way to tell at once
whether it is right now, and that is work many can share without being told what to do. Once one
model has written the program, every device of the person's that shares a model is asked, each for
another try at the same wrong: devices with the same model go through its likeliest ways between
them, another model goes through its own. The first piece with which the program comes farther is
put in, the others are told that what they are at is for a program that is no more, and all go on
from the new one. None is told of another. One thing is waited for: while the model that wrote the
program writes the way it thinks likeliest, what another wrote sooner is held, and taken only if that
does not come as far. A device that goes away or falls silent gives its try back, and another with the
same model makes it; if it was writing the program, the next one writes it. Before each ask the
device looks again whether that one shares the same model still. Strangers are asked nothing. (Which
model is the strongest no device says yet: the fastest writes.)

**A program that goes round is ended.** A small model may say one thing for ever. Tried in three
linked tabs, a 0.5B wrote a counter and then the same label sixty times, till it had no more
tokens; told the language does not allow what it wants next, it wrote spaces instead, up to 480 of
them. None of the 1,698 right programs says the same whole lines three times running (blank space
not counted), and none has more than 3 tokens of blank space in a row. So where one that is written
does the first, the device ends it after the first of them; and past 4 blank tokens it takes what
else the model might have written, or ends the program if it is whole. And after a cut the model is
asked for a run of 16 tokens, not 48: what is cut once is often cut again, and all past a cut was
written for nothing. One start that had cost 912 tokens costs 368.

**What it is worth: they run; they are not more often right.** 48 held-out programs, half of each
given, written by a 3B and a device as above, then mended by that 3B alone (the processor of a PC,
three threads to a model):

| of 48 | as written | mended |
|---|---|---|
| compile and run without stopping | 36 | **46** |
| nothing wrong the device can see | 26 | **38** |
| pass the task's own check | 8 | 8 |

(Read again on 2026-12-28 by a reader who wrote none of it: the first count was made with an older
checker for 24 of the programs, which said 28 and 40; the device's checker as it ships says 26 and
38, the same twelve more.) So being run is worth ten programs in 48 that someone can open and use, for about a seventh of the
tokens the writing took, and none that does all it was asked: that is not something a run can tell.
Of the 20 that something was wrong with, 12 came out with nothing wrong, 3 better, 3 as they were,
and 2 still do not run (one divides by a box nobody has typed in, the other shows nothing).

**A second model beside it adds nothing yet.** 18 of those 20, mended by several at once:

| | the 3B | and a 0.5B | two servers with the 3B |
|---|---|---|---|
| nothing wrong any more, of 18 | 11 | 11 | 11 |
| tries | 51 | 114 | 61 |
| tokens written | 3,679 | 9,791 | 4,031 |

Two pieces the 0.5B wrote were kept, in 2 of the 18 programs; the first two elevens differ in just
those two, one each way. (This said at first that not one was: the log named the model whose piece
had just come, where the device had put in one held back from the 0.5B while it waited. A reader who
wrote none of it found that on 2026-12-28; the log now names whose piece is put in, `Mend::by`.)
In one the 0.5B's piece came to nothing wrong by writing the whole window twice; in the other it led
where nothing the 3B wrote could go on, which the 3B alone had not. Nor is a second 3B shown to save time:
with nothing else running, five of the programs took one server 357 seconds and two 427, for both
were on one PC, and most of that is a model reading the pages it is shown, which each has to do. Two
real devices would not slow each other; how much sooner they would be is not measured. So this shows
that any number of models can be at one program, none told what another does, with no harm seen. It
does not show that another adds: what a weak device adds here is still the pages, the language and
the run, which are not a model's. (The message of the commit that built this, `6fd1f91`, says two
devices took fewer seconds. That was measured while the PC did other work, and is wrong.)

**Tried in three linked tabs**, two of them each with a 0.5B on this PC's processor. Begun with a
label that calls `milk(goats)`, a function nobody wrote: the two wrote on, the device ran it ("there is
no function `milk`"), both models were asked for the function, the first way was kept, and the
window said "It runs. ... Once it was run, 1 piece was written anew." The model alone wrote
`state goats++;` inside the button: no program.

**Read three times by a reader who wrote none of it**, each time with tests of their own and chance
programs by the thousand; 26 things found, each fixed with a test that fails without the fix. Among
them: what a person typed could go to a server they had named since; a weaker model's piece could
take the place of a better one not yet written; and what had been written was wiped when the next
device refused.

## Many models, one program: what choosing is worth (2026-12-27)

The next step was to be more than two models. The first question is what the others should do. The
plainest answer, each writes the whole program and the device picks one, was tried on answers
this project already had, with no model run: 246 held-out tasks of the IQ suite, each answered
once by GLM (a strong model in a cloud), four times by a 3B trained here, four times by the same
3B held to the grammar, and twice by the 3B untrained: 2,706 programs. A weak device can choose
without a model: it runs them all as a person would (each button, each two, numbers typed, keys,
squares, time), and two programs are as near as what they then say is the same (`lab`'s `agree`; an
old laptop takes 40 seconds for all of them). It keeps those that run clean and takes the one the
others are nearest to.

| passes the task's own check, of 246 | |
|---|---|
| the 3B, one answer | 12.0 |
| the 3B, four: one that runs clean | 15.8 |
| the 3B, four: one that runs clean, nearest the others | 17.1 |
| the 3B, four: any (nothing chooses better) | 28 |
| GLM, one answer | **107** |
| GLM and the eight, nearest the others | 41.3 |
| GLM and the eight, GLM's unless it does not run clean | **108.2** |
| GLM and the eight, nearest the others, GLM's vote weighed as five more | 109.2 |
| GLM and the eight: any | 112 |

- **Weak models voting as equals beside a strong one do harm.** Eight wrong programs agree with each
  other, and outvote the right one. Weighed so that GLM's vote counts for more, and with GLM's answer
  put aside only where it does not run, they add a task or two: 108.2 and 109.2 where GLM alone
  passes 107. (This said at first that no weight beat GLM's answer, and gave 105.2 for the rule
  above: the script that counted it put GLM's answer aside wherever the device saw anything wrong
  with it, not only where it did not run. A reader who wrote none of it recounted, 2026-12-28.)
- **Even the best choice would add little there**: 5 tasks in 246, for eight more programs written.
- Among equals, being run is worth a third more passes. Being near the others too is not shown to
  add: better than one at random on 15 tasks, worse on 6 (p = 0.08), and against one that runs
  clean, 9 and 6.

So the others are not to write whole programs. What is left for them is what the two already do in
parts: to try, each its own way, the one place the device found wrong, where the device can tell at
once whether it helped; and to show the pages their own devices hold.

## Recall: all a device holds, at every length (2026-12-28)

Step 3 of the plan: a better node. Beside a strong model the node's reader decides what a weak
device is worth, and a node read with counts of a few bytes back and the twelve cards it keeps:
what only it holds, which no model was trained on, it saw a little of. Cards are worth a point
at most to a strong reader (above). So the node now remembers instead (`programs/recall`):

- **Every place of all it learns from, sorted by the text before it, read backwards.** What
  followed any run of bytes, from one to the longest ever seen before, is one stretch of that
  array, found by binary search: the last 1 to 48 bytes, the word, the two words before, the
  line, the line above, the bracket open, the longest run, in all it holds and in the text so far.
  Beside the runs, small tables of what a run cannot see (the line's indent, the call a word is
  in, the bytes above). Each sight gives a row; the rows are multiplied, each to a weight chosen
  by how often its sight was seen and how many kinds followed, learned as it reads.
- **Its weights are learned before it reads** by reading 64 KB of what it holds again, each chunk
  as if never seen with all else held: without that, beside the 7B, 18.8% fewer where it now
  gives 22.1%; a quarter of the seed gains nine tenths of what two rounds over all of it gain.
- **One row more of the weave.** The mix keeps cards as before; the weave multiplies the counts,
  the cards and the recall. Never what a stranger gave (a gift's chunks are not recalled), and
  never what it wrote itself: a byte drawn is read past and no run is matched to it, or the node
  wrote `label x == x == x == ...` to the end, its own last words being the likeliest.
- **The same bits on every device**: the weave's own logarithm and exponential, as its gate
  holds. Built natively over the seed in 3 to 4 seconds on the old laptop, 3.6 MB; only when a
  reading or a writer needs it, and again only when the text it learns from changes, at most
  4 MB of it (about 2 seconds a megabyte). The node's figure is kept while what it holds is the
  same, and a text it writes goes on from where that reading left both weave and recall. The Loom
  program is 33 KB larger (325 KB). A long run of one byte reads at a quarter of the speed of code.

Measured beside the 7B's recorded chances (no model run): five held-out programs of the seed,
and two 4 KB chunks of this project's notes the node holds out, so the figures are rough. (The
first two rows' middle column can be made again in seconds: the records are kept in
`evals/pair/`, read by `served beside` through the reader a tab runs. On 2026-12-29 it gave
21.51% and 3.97%, and 0.30% for the fifth row, the same as the program these were first
measured with. One of the five programs, "Fast clock", had a near-copy among the texts the
node learns from, which an outside review found that day; with the copies out of the tape
the first two rows are 19.07% and 2.53%: "What an outside reader found", at the end.)

| fewer bits than the 7B alone | today's node | with recall | the recall alone |
|---|---|---|---|
| programs, the model shown nothing | 17.8% | **21.5%** | 22.1% |
| programs, shown the seed's nearest pages | 3.0% | **4.0%** | 4.3% |
| our notes | 2.9% | **3.7%** | 3.8% |
| our notes, the device holding the rest of the docs too | 2.9% | **4.3%** | 4.8% |
| our notes, the model shown others of them | 0.05% | **0.3%** | 0.4% |
| the same, the device holding the rest of the docs | 0.05% | **0.66%** | 0.9% |

And where the 0.5B gate was passed (above), the 72 texts with the same lists and the same seed as
that table: the node alone 1.103 bits a byte where it was 1.328, the two 0.692 where they were
0.740: **21.2% fewer** than the 0.5B alone on the 40 judged texts (15.7% before) and **22.6%** on
the 32 tested (16.2%); all 72 better. (This said 18.1% and 20.2% at first, from the shorter lists
the laptop holds, set beside the table's figures from the longer ones: not like for like, as a
reader who wrote none of it found; the figures here are read again like for like.) On our own notes beside the 0.5B, 4.9% and 6.4% fewer (4.0% and 5.7%). The node's own
figure on a tab's first window, 1.196 bits a byte where its weave read 1.376; in a browser the
Loom window read 1.192.

- **The more a device holds, the more it adds**: holding the rest of the docs doubles what the
  node adds on our notes when the model was shown others of them. That is the thesis's direction:
  the weak device's gift is its own text, and recall makes the gift grow with the text.
- **The hard case is still small.** A model shown the nearest pages already holds most of what
  recall would bring.
- **Cards add nothing beside a strong model once the node recalls.** The recall alone reads a
  little better beside the 7B in every case above, the weave with cards a little better alone
  (1.176 bits a byte to 1.179). One reader is kept for both; giving the pair the recall's row
  alone is a third of a point, for later.
- What did not help: joining node and model by weights chosen by how long the run is or by how
  sure either is; starting the recall's weight in the weave high (the weave finds it within a
  text); a faster or slower rate for the pair's product.

**Read by a reader who wrote none of it**, with a harness of their own that counts by looking at
every place (bytes of zero, bytes drawn, the release block size, 48 KB of chunks): no count wrong,
nothing that sends a person's own text anywhere, nothing that differs between devices. Changed on
their word: what the recall holds is capped (a person's own files could have made it take a tab
half a minute), a chunk past the cap no longer drops all after it, writing goes on from the
reading's recall as it does from its weave, the figure kept is keyed by how much text is judged
too, and two places are told apart by at most 512 bytes before them (no run longer told anything).

## What an outside reader found (2026-12-29)

A reader with no part in the work reviewed the repository at `61b4159`: the tests, the gates,
the live site, the server functions, the notes. Each of its claims was checked against the
source before anything was changed; nearly all held. What touches the loom:

**The tape taught other tellings of texts it holds out.** The seed held programs told twice
under one title, and for seven of them one telling fell among the chunks a node learns from
and the other among those it judges or tests by. Of the held-out "Clock face", 79% of the bytes
were whole lines of a learned "Fast clock"; of "Fuel log" 75%; of "Neutron for two" 55%; of the
held-out "Fast clock" 30%; "Coup" 25%, "Bath filler" 23%, "Milk teeth" 18%; and one "Assembler"
was there twice, byte for byte. A recall finds such lines at once, so a node's figure on those
texts was no figure for text it had not seen, and "Fast clock" is one of the five programs the
7B was read on. The seven learned tellings are out of `web/tape/seed.txt` (212 texts, 386,091
bytes, 263,095 of them learned from; it was 219, 399,503 and 274,232). The 72 held-out chunks
are byte for byte as they were, so every reading kept of them still fits. A test holds the tape
to it (`the_tape_teaches_no_other_telling_of_a_text_it_holds_out`): of a held-out chunk, under
a quarter may be whole lines of one learned chunk of another text. What is left shares 21% at
most (two games of dominoes, which are two programs).

**The pair's figures, read again** (`evals/pair/`, `served beside`: the 7B's records as they
cross a link, kept in the repository, read by the reader a tab runs, in seconds):

| fewer bits than the 7B alone, five programs (6.5 KB) | as published | the tape cleaned |
|---|---|---|
| the model shown nothing | 21.51% | **19.07%** |
| the model shown 64 KB of the tape | 3.97% | **2.53%** |
| the fifth program alone, shown nothing | 33.0% | 22.1% |

The node alone reads the five at 1.238 bits a byte where it read 1.176, the fifth at 1.451 where
it read 1.070. The rows on our own notes are as they were (their node learns other text). The
recall crate's notes said 21.6% and 0.8% where these notes said 21.5% and 0.66%: the crate's
were the stale ones.

**A figure on text nothing is chosen by** (`Node::tested`). Every figure a node showed was read
on the text it keeps cards by, and `docs/literature.md` had it among what must not be claimed:
"a figure on text that selection has seen overstates". The tape has always held a third kind of
chunk, tested on and never judged by; the open node now reads as much of it as it judges by
(5.8 KB of the seed's, the same on every device), the same way, when its figure is asked for,
says it beside its figure, and the window shows it: "Text it chooses nothing by, it reads at".
No rule reads it. A node of the cleaned tape, on compusophy's PC:

| bits a byte | the text it judges by (5.5 KB) | the text it only tests on (5.8 KB) |
|---|---|---|
| no card kept | 1.2068 | **1.1034** |
| the 12 cards 40 tries keep | 1.1998 | 1.1100 |
| the 12 cards 240 tries keep | 1.1988 | 1.1079 |

So the cards save 0.7% of the bits on the text they were kept by, and cost 0.4% to 0.6% on
text they never met: beside the recall they are fitted to the 5 KB they were chosen on, and
add nothing past it. It is what the pair found beside a strong model ("cards add nothing
beside a strong model once the node recalls"), now seen with no model at all. Two texts of
about 5 KB each, read once, so the size of it is rough and its sign is what to take. The keep
rule is as it was; what to judge a card by, now that the node recalls, is the question this
leaves (more judged text; a second held-out part a card must also hold on; or no card kept
that the recall's row makes idle).

**A stranger from another network.** `docs/literature.md` had it among what was not yet seen.
With `?debug` the platform now marks a link's life (the kinds of address it found, never an
address; its states; whether it opened), and `tools/tab` drives a headless Chrome over its
debugging port: a guest's tab that joins the public loom by the line a tab keeps once its
person switches that on. Run on a GitHub runner against the live page
(`.github/workflows/browser.yml`, started by hand), twice on 2026-12-29: the laptop at home,
left joined, answered the runner's offer and the link opened after 15 seconds the first time
and 30 the second, and stayed open while the runner did (ten minutes, then three). The
laptop's own log of the second: connected 6 seconds after it took the offer, 150 messages in
before the runner left. Both ends found a host address and one a STUN server gave them, and
there is no relay. The link the other way round, the runner answering the laptop's offer,
went to checking and no further, both times: Firefox offering to a Chromium, as on one network
(above). Each offer the runner then left waiting found no one in 30 to 150 seconds: no other
device was there. So a stranger on a network not compusophy's has met the loom; what is not
yet seen is a phone on its carrier's network (where a relay would be missed first), several
strangers at once, and days of it with the maker's devices off.

**In a real browser, by a machine.** The same workflow's other job loads the live page in the
runner's Chrome and waits for its first frame: the first test of the platform layer that no
person runs. Until then every test stopped at the browser's edge.

**The keep rule's logarithm is the weave's own.** The mix, by which a card is kept, credited
and a gift judged, spent its bits by the platform's log2, as the note on the weave above
says: in a browser that is the module's own code, the same everywhere, but a node run natively
(the lab; one day a machine booted into the colony) takes its C library's, and at an exact
tie could keep another card than a tab would. It is now `weave::fx::log2` in both places
(`mix.rs`, and the gift verdicts in `node.rs`), and the gate that holds the weave and the
recall to their own floats holds the mix too. Every test of the loom reads as before. What
still turns on the platform is a small network's forward pass (exp, tanh), which only a
device's own node keeps.

## The law: what a library is worth as it grows (2026-12-30)

The direction (DESIGN.md, "What is next", 8) is that a colony's model is a memory: text on
every disk, indexed, whose counts add. It stands on one question, asked here before anything
is built on it: does a larger library keep paying, beside a model?

**The text.** enwik9: the first billion bytes of an English Wikipedia of 2006, the usual text
for bits a byte. Eight texts are held out, 17,655 bytes in all, each from a line's start to a
line's end, spread over its last tenth. A library is its first 1 MB, then 2, 4 ... 512: it
never holds what is read.

**The readers.** Recall alone (`programs/recall`): all the library holds, in shards whose
counts add, and the text so far, as a node's reading uses it. A model alone: its own chance of
each token that came, through a llama-server (`served lists`, `served looks`). And the pair
(`loom::pair`): the model's chances of each byte multiplied with recall's, by weights learned
as they read, as a tab reads beside a model. `lab`'s `law` does all three. On a laptop of 2014
(four cores, 16 GB), on its CPU.

| library | recall alone | Qwen2.5-Coder 0.5B: 1.1222 alone | fewer | Qwen2.5 3B: 0.7949 alone | fewer | Qwen3.5 4B: 0.8027 alone | fewer | Qwen3.5 9B: 0.7276 alone | fewer |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 MB | 1.7509 | 1.0730 | 4.39% | 0.7718 | 2.90% | 0.7732 | 3.68% | 0.7086 | 2.61% |
| 2 MB | 1.6709 | 1.0638 | 5.20% | 0.7677 | 3.42% | 0.7690 | 4.20% | 0.7058 | 3.00% |
| 4 MB | 1.6009 | 1.0539 | 6.09% | 0.7602 | 4.37% | 0.7631 | 4.93% | 0.7012 | 3.63% |
| 8 MB | 1.5278 | 1.0365 | 7.63% | 0.7509 | 5.53% | 0.7536 | 6.11% | 0.6935 | 4.69% |
| 16 MB | 1.4784 | 1.0280 | 8.39% | 0.7479 | 5.91% | 0.7502 | 6.54% | 0.6913 | 4.98% |
| 32 MB | 1.4277 | 1.0169 | 9.38% | 0.7436 | 6.45% | 0.7451 | 7.17% | 0.6872 | 5.55% |
| 64 MB | 1.3754 | 1.0054 | 10.40% | 0.7393 | 6.99% | 0.7427 | 7.47% | 0.6852 | 5.82% |
| 128 MB | 1.3455 | 0.9983 | 11.04% | 0.7362 | 7.38% | 0.7396 | 7.86% | 0.6831 | 6.12% |
| 256 MB | 1.2860 | 0.9821 | 12.48% | 0.7299 | 8.18% | 0.7340 | 8.56% | 0.6782 | 6.78% |
| 512 MB | 1.2374 | 0.9659 | 13.93% | 0.7239 | 8.93% | 0.7278 | 9.33% | 0.6729 | 7.51% |
| 858 MB | 1.1161 | 0.9106 | 18.85% | 0.6832 | 14.06% | 0.6868 | 14.44% | 0.6361 | 12.58% |

Bits a byte; "fewer" is how many fewer bits the pair spends than the model alone. The 4B's
column and the last row were read on 2026-12-31, the 9B's on 2027-01-01, from a shelf on the
laptop's disk ("The shelf", below), which gave every other figure here again to the last digit;
858 MB is all of the text that lies before the held-out tenth.

**What it says.** The line does not go flat. Over nine doublings recall alone loses 0.057 bits
a byte a doubling, and 0.049 at the last. Beside the smaller model each doubling is worth one
point more (1.06 on average, 1.45 at the last); beside the larger, two thirds of a point
(0.67, and 0.75 at the last); beside the 9B, half a point (0.54, and 0.73 at the last). The
last doublings pay as well as the first.

**The last row says something else.** From 512 MB to 858 is three quarters of a doubling, and
it is worth five points to every model: as much as the five doublings before it. Text by text
(`law sweep ... each`), it is one text of the eight. The first held-out text begins in the
middle of a page, and at 858 MB the library holds that page's first half: beside the 3B it
goes from 8.3% fewer bits to 34.6%, and recall alone on it from 1.60 bits a byte to 0.95. The
other seven move by a point or less for 346 MB more of Wikipedia.

**Text by text, at 512 MB**, the gain is where the text is a machine's and not a person's:

| the text | 0.5B | 3B | 4B | 9B |
| --- | ---: | ---: | ---: | ---: |
| the dump's own scaffolding: pages that are redirects, titles, numbers, dates | 26.6% | 21.8% | 19.9% | 19.3% |
| titles and scaffolding, then prose | 23.9% | 19.6% | 30.5% | 18.9% |
| a list of outside links | 15.0% | 10.0% | 8.9% | 8.1% |
| a list of names, each a link | 12.0% | 8.3% | 6.9% | 6.5% |
| prose with a page's title in it | 14.8% | 7.3% | 7.4% | 6.6% |
| prose, many links | 11.7% | 4.0% | 2.6% | 1.5% |
| prose (a life) | 6.0% | 2.7% | 1.3% | 1.4% |
| prose (an industry) | 4.1% | 1.3% | 1.6% | 1.3% |

Half a gigabyte of Wikipedia is worth 1 to 4% on a page of Wikipedia's prose beside a 3B, a
4B or a 9B, and about 20 to 30% on what a program wrote. So the table above is mostly the
second, and a library pays by what it holds near the text read: the same page, the same
scaffolding. A larger one pays more only as far as it holds more of that ("The law's other
half", below, found the same from the other side).

**What it does not say.**
- This is the hard case, and it shows: every model here was trained on Wikipedia. Beside a 7B
  model that had seen nothing of the text, a node holding a quarter of a megabyte saved 19.1%
  ("Recall", above); here half a gigabyte saves 8.9% beside a 3B. Text newer than the models
  is measured below.
- A stronger model takes less from the library, but strength is not a model's size: the 4B
  reads this text no better alone than the 3B does (0.803 bits a byte against 0.795) and
  takes as much. The 9B does read it better (0.728, 8% fewer bits than the 3B) and takes less,
  not nothing: 7.5% at 512 MB to the 3B's 8.9%, and 12.6% to 14.1% at all of it.
- A small model with the library is not the larger model: 0.966 bits a byte against the 3B's
  0.795 alone. At the last doubling's rate it would take about ten more, most of a terabyte,
  and nothing here says the rate holds that far.
- Eight texts are few. Each figure is one reading of the same 17,655 bytes: the trend over
  ten sizes is the finding, not any one size's second decimal.
- Recall takes about ten bytes of memory a byte held, so 512 MB is what this laptop's memory
  holds. Past it a library is on disk ("The shelf", below), and in time on more than one
  device.

## The law's other half: news newer than the models (2026-12-31)

The other half of the question: text the models cannot have seen, where a memory was expected
to be worth most. It is worth least.

**The text.** English Wikinews, the dump of 2026-12-01 (the project closed that May): 21,315
dated articles, each as prose (`lab::news`: no markup, no list of sources, no links to later
articles; its headline and dateline kept). The sixteen newest of 1,500 bytes or more are held
out, 27,091 bytes, dated January 7 to May 3, 2026. The library is every article made before
the first of them, 45.7 MB, the newest first: its first half megabyte reaches back to June
2024, which no Qwen2.5 has seen, and all of it back to 2004. Of the held-out texts' windows of
40 bytes, the library holds 0.6% word for word. Same laptop, same readers.

| library, newest first | recall alone | 0.5B: 1.0614 alone | fewer | 3B: 0.7823 alone | fewer | 4B: 0.7994 alone | fewer |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 128 KB | 2.0793 | 1.0726 | -1.06% | 0.7895 | -0.92% | 0.8054 | -0.74% |
| 256 KB | 1.9514 | 1.0673 | -0.56% | 0.7868 | -0.57% | 0.8029 | -0.43% |
| 512 KB | 1.8364 | 1.0579 | 0.33% | 0.7826 | -0.04% | 0.7987 | 0.09% |
| 1 MB | 1.7541 | 1.0526 | 0.83% | 0.7805 | 0.23% | 0.7960 | 0.43% |
| 2 MB | 1.7115 | 1.0495 | 1.11% | 0.7811 | 0.16% | 0.7950 | 0.55% |
| 4 MB | 1.6653 | 1.0472 | 1.34% | 0.7813 | 0.13% | 0.7953 | 0.51% |
| 8 MB | 1.6135 | 1.0467 | 1.39% | 0.7814 | 0.12% | 0.7942 | 0.65% |
| 16 MB | 1.5803 | 1.0458 | 1.47% | 0.7811 | 0.16% | 0.7949 | 0.57% |
| 32 MB | 1.5561 | 1.0451 | 1.53% | 0.7809 | 0.18% | 0.7945 | 0.62% |
| 43.6 MB (all) | 1.5437 | 1.0457 | 1.48% | 0.7819 | 0.05% | 0.7953 | 0.52% |

**What it says.** Beside twenty years of older news, the smallest model reads this year's news
1.5% better, the 4B half a percent and the 3B not at all; a small library costs both a little (the pair learns
what the node's row is worth as it reads, and pays while it learns). Recall alone still
gains with every doubling, 0.04 bits a byte, and none of that reaches a model: what older
news teaches about news, a model has. Wikipedia at 32 MB gave 9.4% and 6.5%.

**Text by text**, beside all of it: from 2.1% worse to 4.3% better for the smaller model,
from 2.1% worse to 3.7% better for the larger. The one clear gain is an obituary of a
musician, 5.7% of whose windows of 40 bytes the library holds (it has written of him
before). The rest are events the library has never heard of: an election, a court ruling, a
match.

**A control: news the models have read** (`law news ... 2019`). Was this year's news worth
little because it is new? The same cut made at the end of 2019, years before any model here
stopped learning: the sixteen newest articles of 1,500 bytes or more (October 28 to December
30, 2019), beside every article before them, 42.9 MB back to 2004, which holds 0.5% of their
windows of 40 bytes word for word. One text is left out (a token of the model's ends inside
a letter of it, where no chances can be asked; `law` leaves such a text out for every model
and says so): fifteen, 25,780 bytes.

| library, newest first | recall alone | 0.5B: 1.0280 alone | fewer | 3B: 0.7155 alone | fewer |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 128 KB | 1.9688 | 1.0272 | 0.08% | 0.7158 | -0.05% |
| 256 KB | 1.8515 | 1.0246 | 0.33% | 0.7158 | -0.04% |
| 512 KB | 1.7601 | 1.0199 | 0.79% | 0.7143 | 0.17% |
| 1 MB | 1.7115 | 1.0183 | 0.95% | 0.7137 | 0.25% |
| 2 MB | 1.6470 | 1.0159 | 1.18% | 0.7130 | 0.35% |
| 4 MB | 1.5981 | 1.0143 | 1.34% | 0.7127 | 0.39% |
| 8 MB | 1.5613 | 1.0137 | 1.39% | 0.7126 | 0.40% |
| 16 MB | 1.5231 | 1.0100 | 1.75% | 0.7129 | 0.36% |
| 32 MB | 1.4959 | 1.0081 | 1.94% | 0.7123 | 0.43% |
| 40.9 MB (all) | 1.4809 | 1.0068 | 2.06% | 0.7124 | 0.43% |

The same, within half a point: 2.1% and 0.4% beside news the models may have read, for 1.5%
and 0.1% beside news they cannot have. So it was never newness. What a library of old news
lacks is nearness to the next article, whenever that was written.

**So the law is nearness, not size.** A memory pays by what it holds that is near the text
being read: the same story, the same project, the same page. A device's own programs beside
a 7B model: 19.1% from a quarter of a megabyte. A project's Rust beside the rest of it: 12 to
16% from 5.8 MB, and nothing from 16 MB of others'. The first half of the page being read:
35%; a second copy of the page: 45%. A dump's scaffolding beside more of it: 20 to 30%.
Wikipedia's prose beside a quarter of a gigabyte of Wikipedia's prose: nothing. Old news
beside new news: nothing. Size counts only as the chance that something near is held. This
is what the literature says of every memory beside a model (`docs/literature.md`: kNN-LM's
gains sit in names, facts and near-copies; SILO's are largest where the datastore is of the
text's own kind), and it was the hope here that plain size would do more. It does not.

**A story's last article, the library holding the story so far** (`law news ... related`).
The library above ended months before its texts and held nothing of their stories. So:
sixteen articles that each name an earlier article as related news and that none after them
names (August 2023 to December 2025, thirteen of them from June 2024 on; 27,142 bytes), beside
every other article, the newest first. The story so far comes in with the first megabyte.

| library, newest first | recall alone | 0.5B: 1.0263 alone | fewer | 3B: 0.7485 alone | fewer | 4B: 0.7411 alone | fewer |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 128 KB | 2.0378 | 1.0359 | -0.93% | 0.7489 | -0.06% | 0.7474 | -0.85% |
| 512 KB | 1.7692 | 1.0209 | 0.53% | 0.7443 | 0.57% | 0.7428 | -0.22% |
| 1 MB | 1.6451 | 1.0109 | 1.50% | 0.7411 | 0.99% | 0.7392 | 0.26% |
| 4 MB | 1.5730 | 1.0109 | 1.51% | 0.7422 | 0.84% | 0.7390 | 0.28% |
| 16 MB | 1.4902 | 1.0088 | 1.71% | 0.7425 | 0.80% | 0.7393 | 0.24% |
| 43.6 MB (all) | 1.4441 | 1.0058 | 2.00% | 0.7432 | 0.71% | 0.7396 | 0.20% |

Half a point more than news of other things beside the two older models: 2.0% and 0.7%, for
1.5% and 0.1%. Beside the 4B it is no more: 0.2%, for 0.5%. It comes when the story does, and
more news after that adds nothing beside the 3B or the 4B. The best text gains 3 to 4%. People who write news write each article anew: of these texts' windows of 40 bytes the
library holds 0.7% word for word, stories and all, so a memory of exact runs finds a story's
names and little else. What a model wants of an earlier article is what it says, and that is
not a run of bytes.

**A project's own code** (`law code`), where a memory should be nearest. Sixteen Rust files of
this repository, spread over it by their paths, each from its start to about 1,500 bytes
(24,575 bytes, plain ASCII). The library is the project's other files in no order, 5.8 MB of
Rust, and after them 16.7 MB of others' Rust: the nineteen crates in the laptop's cargo
registry (`syn`, `web-sys`, `futures` and the like), none of which this project uses. The
repository is of 2026: no model here was trained on it.

| library | recall alone | 0.5B coder: 1.2460 alone | fewer | 3B: 1.0989 alone | fewer | 4B: 1.0814 alone | fewer | 9B: 1.0327 alone | fewer |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 128 KB of the project | 2.1525 | 1.2001 | 3.69% | 1.0777 | 1.93% | 1.0668 | 1.35% | 1.0244 | 0.81% |
| 256 KB | 2.0009 | 1.1856 | 4.85% | 1.0657 | 3.02% | 1.0568 | 2.28% | 1.0132 | 1.89% |
| 512 KB | 1.8312 | 1.1603 | 6.88% | 1.0457 | 4.84% | 1.0362 | 4.18% | 0.9957 | 3.59% |
| 1 MB | 1.7228 | 1.1382 | 8.65% | 1.0285 | 6.41% | 1.0195 | 5.72% | 0.9815 | 4.96% |
| 2 MB | 1.5720 | 1.0978 | 11.90% | 0.9971 | 9.26% | 0.9890 | 8.54% | 0.9527 | 7.75% |
| 4 MB | 1.4266 | 1.0582 | 15.07% | 0.9672 | 11.98% | 0.9597 | 11.26% | 0.9255 | 10.38% |
| 6 MB: the whole project (5.5 MB) and half a megabyte of others' code | 1.3996 | 1.0491 | 15.80% | 0.9596 | 12.67% | 0.9520 | 11.97% | 0.9185 | 11.06% |
| the project and 10 MB of others' code | 1.4212 | 1.0633 | 14.67% | 0.9718 | 11.56% | 0.9642 | 10.83% | 0.9299 | 9.96% |
| the project and all 16.7 MB of it | 1.4434 | 1.0699 | 14.13% | 0.9764 | 11.14% | 0.9687 | 10.42% | 0.9342 | 9.54% |
| others' code alone, 16 MB | 2.4027 | 1.2532 | -0.58% | 1.1177 | -1.72% | | | | |

This is the law said plainly. The project's own files: three points for every doubling of
how much of it is held, up to all of it: 15.8%, 12.7%, 12.0% and 11.1%. Others' code in the
same language: less than nothing, alone, and it takes a point and a half away when added to
the project. Fifteen of the sixteen files gain, 6% to 25% beside the smallest model and 6% to
20% beside the 4B; the one that does not is arithmetic (a font's rasterizer). Beside the 9B
all sixteen gain, 1% to 18%, that one least. It is not copying: of the texts' windows of 40
bytes the library holds 5.6%, and the three files it holds none of gain 10%, 15% and 20%.
What a project's other files hold is its own names and its own ways, which no model has and no
other code does. And a stronger model takes a little less, not nothing: the 9B reads this
code 4.5% better alone than the 4B, and the whole project is worth 11.1% beside it for 12.0%.

**Wikipedia as prose** (`law prose`): the hard half again without what a program wrote. The
same dump's pages as prose (no links, templates, tables or XML): sixteen pages of its last
tenth held out, 27,213 bytes, beside the pages before that tenth, 586 MB of prose, shelved
and swept.

| library | recall alone | 0.5B: 1.0066 alone | fewer | 3B: 0.6998 alone | fewer | 4B: 0.6983 alone | fewer |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 MB | 1.8791 | 1.0140 | -0.74% | 0.7052 | -0.77% | 0.7044 | -0.86% |
| 8 MB | 1.6895 | 1.0076 | -0.10% | 0.7039 | -0.59% | 0.7035 | -0.74% |
| 64 MB | 1.5445 | 0.9969 | 0.97% | 0.7016 | -0.26% | 0.7004 | -0.29% |
| 256 MB | 1.4687 | 0.9913 | 1.52% | 0.7014 | -0.23% | 0.7002 | -0.27% |
| 512 MB | 1.3981 | 0.9598 | 4.65% | 0.6822 | 2.51% | 0.6804 | 2.57% |

A quarter of a gigabyte of an encyclopedia's prose is worth nothing beside a 3B or a 4B reading
another page of it, and a point and a half beside a 0.5B. The last row is one page again: the
library holds 53% of one text's windows of 40 bytes word for word (a second page of the same
words under another title, which the last doubling brings in), and that text gains 46%, 44%
and 45%; the other fifteen come to nothing beside the 3B and the 4B. So the 9% to 14% of "The law" was the
dump's markup and scaffolding, and what a library of prose adds to a model that reads prose is
a copy, when it holds one.

**What it does not say.**
- That others' code is never near. This project uses none of those crates; a file that calls
  a crate may well gain from the crate's own source. Not measured.
- Sixteen texts, each read once.

**Tried, and no better.** The pair losing a point or two where the library knows nothing
looked like a fault to mend: the product's weights were given a set for each of six bands of
how sure the node's row is, so that an unsure row could weigh nothing. It read worse
everywhere (news 1.28% and -0.19% for 1.48% and 0.05%; Wikipedia at 38 MB 9.29% and 6.15% for
9.54% and 6.52%; the kept 7B records 18.5% for 19.07%), and where the node's weight starts
changes nothing past the second decimal. One weight for the node's row stays.

## The shelf: a library on disk, asked part by part (2026-12-31)

Recall held what fit in memory: ten bytes a byte, half a gigabyte of text on a 16 GB laptop.
A library is to be larger than any memory, and on more than one device. So what is held is
no longer asked a byte at a time: a text to be read is asked of a part of the library all at
once, and the part tells.

**A shard is a file.** `recall::index::Shard::save` writes a shard's text and its places
sorted, five bytes for each byte held; `Shard::open` makes the rest from them in a pass and
checks a sum over the bytes (a disk's faults, not a stranger's intent: a device opens only
what it saved). Sorting is done once. `law shelve` names each file by the SHA-256 of its
text, so libraries that begin alike share files, and reads the corpus as it goes: a library
larger than memory is shelved as a small one is.

**What a part tells** (`recall::tell`). Given texts, a part (one shard, or as many as are in
memory) says for each place of each text how long the longest run it holds is, and what
followed each run and each sight of the tables that a reading looks at there. The runs'
lengths are the text's own doing (the last 4, 6, 12, 24, 48 bytes, the word, the line, the
bracket), but for the longest, which is the part's. Once, it says what followed each run of
one and two signs, and how often it holds each byte. Nothing of the texts is counted. A text
that is one of the part's own chunks is left out of all it tells (`Here::without`), which is
how the weights are learned on a chunk "as if never seen". Each list of what followed is said
once, however many places it followed at.

**What parts tell adds** (`Told::add`): counts sum and the longest run is the longer, in any
order. `Held::beside` then reads beside the sum as `Held::with` of the whole library reads,
to the bit. The test cuts a library into several shards, saves and opens each, asks each by
itself, adds what they tell in both orders, and compares every chance of every byte of three
texts with the library held at once, the weights' warm-up included. Four faults put in on
purpose (the tables left untold, a warm chunk's bytes left in, a chunk apart counting itself,
the shortest runs left untold) each fail it.

**Measured.** On the desktop, 38 MB of enwik9 in three shards: `law read` (sort and hold: 26
seconds on four threads, 370 MB) and `law sweep` (open, tell, let go: 9 seconds on two) give
the same figures. On the laptop of 2014, beside its models' reading and on one thread at the
lowest priority: 858 MB shelved as 58 shards in 24 minutes (25 seconds a shard), 3.5 GB on its
spinning disk; the law's whole curve swept from it gave the ten figures of the night
before, read in memory, to the last digit, and an eleventh at 858 MB that memory could not
hold. Sweeping 858 MB for 82 KB of text asked took 11 minutes on that one thread.

**What it costs.** What three shards tell of 82 KB of text takes 23 MB (a seventh of what it
took before each list was said once): 280 bytes for a byte asked, more than a link should
carry and the next thing to shrink. A sweep reads every shard from end to end. That is what a
spinning disk does well and why an old machine with a large disk can be a shelf; it is no
way to answer one byte's question, which is what the shards a device keeps in memory are
for. And after the law's other half, the question a shelf must answer first is not "what
followed this" of every shard, but which shards hold anything near the text at all.

## Use, not bits: who writes (2026-12-31)

The law is in bits: how surely a reader held what came. A person who asks for the rest of a
line gets what the writer thought likeliest, and the line is right only if every token of it
is. So the code test again, counted as use (`law rest`, `law pages`, `law wrote`;
`lab::lines`): of the bytes, the tokens and the lines of a text, how many each way of writing
would have written, the text before given. A line right is what going on from the line's
start by the likeliest each time would write. It needs no pass of a model beyond its lists.

**The text.** Twenty-four Rust files of this repository, spread over it by their paths; of
each, what follows its first 1,500 bytes up to 3,000: 35,927 bytes, 817 lines. The model is
shown the file's first half and recall reads it, so both go on from the same place. The
library is the project's other files, 5.7 MB. It holds 10.3% of the texts' windows of 40
bytes word for word, and three files are near copies of others (84%, 52% and 37% of their
windows). Recall alone reads the texts in 1.188 bits a byte; it gives 0.95 or more to its
likeliest byte at 52.2% of the places, and is right at 98.7% of those. Same laptop.

**The ways of writing, beside a 0.5B coder shown the file's first half** (0.8282 bits a byte
alone, 0.7116 as a pair: 14.1% fewer).

| who writes | bytes right | tokens | lines |
| :--- | ---: | ---: | ---: |
| the model, by its likeliest token | | 61.6% | 22.2% |
| the model, a byte at a time | 82.3% | 63.7% | 23.7% |
| the node alone | 76.8% | 48.2% | 13.2% |
| the pair's product | 83.7% | 65.7% | 23.4% |
| the node where it is 0.95 sure, else the model | 84.7% | 65.6% | 23.3% |
| the surer of the two | 86.2% | 66.6% | 24.6% |
| who was right more often when each was so sure | 86.0% | 66.5% | 24.5% |
| the same, told how long a run the node knows | 85.9% | 66.3% | 25.5% |
| the node where it knows the last 32 bytes | 83.3% | 65.9% | 25.5% |
| who was right at the last places they differed | 83.4% | 64.3% | 26.7% |
| the node where it knows 32 bytes and was right lately | 83.3% | 66.0% | 27.2% |
| whichever is right (no way of writing: their ceiling) | 89.3% | 72.9% | 31.0% |

"A byte at a time" is the model alone walked as the pair walks it: given a token's bytes so
far, its likeliest next. It is the fair row to set the others against, and an easier count
than whole tokens. Every way below it writes the model's byte unless it says otherwise, and
each learns only from bytes already read.

**The same beside a 3B and a 4B**, which no rule here was made on (alone 0.6810 and 0.6542
bits a byte; as pairs 0.6126 and 0.5922, 10.0% and 9.5% fewer):

| who writes | 3B: bytes | lines | 4B: bytes | lines |
| :--- | ---: | ---: | ---: | ---: |
| the model, by its likeliest token | | 24.4% | | 26.2% |
| the model, a byte at a time | 85.5% | 26.4% | 86.0% | 27.3% |
| the pair's product | 86.2% | 25.5% | 86.5% | 27.2% |
| the surer of the two | 87.8% | 26.8% | 88.0% | 27.8% |
| the node where it knows the last 32 bytes | 86.2% | 27.5% | 86.6% | 27.7% |
| the node where it knows 32 bytes and was right lately | 86.2% | 29.4% | 86.7% | 30.1% |
| whichever is right | 90.7% | 33.3% | 90.9% | 34.6% |

Every finding below repeats beside both: the product writes no more lines (3B: 13 gained,
14 lost; 4B: 17 and 20); the surer one mends bytes (14.5 wrong in a hundred to 12.2, 14.0
to 12.0) and hardly a line; the last rule adds lines (25 gained, 1 lost; 25 and 2), in the
near copies (24.0% to 47.9%, 24.0% to 49.0%) and nowhere else (26.8% to 26.9%, 27.7% to
27.6%); and the nearest pieces shown save 3.0% and 4.9% of the model's bits and no lines
(24.5% for 24.4%, 26.2% for 26.2%). Pieces drawn blindly, read beside the 3B, save no bits
(0.5% more) and cost lines (22.6%: 11 gained, 25 lost).

**A better model does not take the memory's lines.** The larger writes more of them itself
(23.7%, 26.4% and 27.3% by 0.5B, 3B and 4B), and the last rule still adds about as many on
top: 3.5, 3.0 and 2.8 in a hundred.

**What it says.**

- **The product reads; it does not write.** It spends 14% fewer bits than the model, and
  writes one byte in a hundred more and no more lines (line by line against the model's own
  tokens, stops counted: 19 lines gained, 22 lost). What a project's other files give a
  model in bits is spread thin: it is a little surer nearly everywhere, and that seldom
  changes which byte is likeliest.
- **The node knows what the model does not, and the product does not find it.** Either one
  is right at 89.3% of the bytes, the model at 82.3%: seven bytes in a hundred are the
  node's alone (and twelve the model's alone). Letting the surer one write finds over half
  of them: 86.2%, a fifth fewer wrong bytes than the model's 17.7 in a hundred. On the
  sixteen file heads of "The law", which none of this was made on, the same rule takes
  wrong bytes from 27.1 to 20.1 in a hundred beside the 0.5B, 23.8 to 18.6 beside the 3B
  and 23.8 to 18.7 beside the 4B. A fifth to a quarter fewer, beside every model.
- **Whole lines come from copies, and only from copies.** Fewer wrong bytes are not more
  lines right: the surer one mends a byte in lines that are wrong elsewhere, and spoils a
  few the model had. By files:

  | lines right | lines | the model, a byte at a time | the surer | the node where it knows 32 bytes | and was right lately |
  | :--- | ---: | ---: | ---: | ---: | ---: |
  | the three near-copy files | 96 | 19.8% | 43.8% | 52.1% | 49.0% |
  | the other twenty-one | 721 | 24.3% | 22.1% | 21.9% | 24.3% |

  Where the library holds a near copy the node writes two and a half times the lines the
  model does. Elsewhere every rule that lets the node write on its own word costs lines:
  a run of 32 bytes known is often a line that begins as another did and ends otherwise.
  The one rule that costs nothing is to let the node write where it knows the run *and*
  has been right at the last places the two differed: it earns the pen. 27.2% of all lines
  for 23.7% (31 gained, 3 lost), all of it in the copies. On the file heads, which hold no
  near copy, the same rule changes nothing (11.3% to 11.5%, 14.3% to 13.9%, 14.8% to
  14.6% beside the three models), as it should.
- **Showing the nearest text is worth more a byte than counting it, and ends at the
  model's window.**

  | the 0.5B is shown, before the file's first half | alone | the pair | lines, its tokens | a byte at a time | the node where it copies, lately right |
  | :--- | ---: | ---: | ---: | ---: | ---: |
  | nothing | 0.8282 | 0.7116 | 22.2% | 23.7% | 27.2% |
  | 4 KB: the project's nearest pieces | 0.7999 | 0.7028 | 22.4% | 24.0% | 26.9% |
  | 4 KB of its pieces, drawn blindly | 0.8279 | 0.7151 | 20.1% | 21.9% | 25.2% |

  The nearest pieces (1 KB each, by the rare runs of 6 bytes they share with the first
  half: `loom::pages`) save the model 3.4% of its bits and write no more lines (21 gained,
  19 lost). The same 4 KB counted by the node and not shown save 1.4%: a model makes more
  of a page than counts do. But a page costs the model a pass a token and its window ends,
  and counts have neither limit: the whole project counted saves 14.1% with nothing shown
  and 15.1% with both (the next section says how little of it need be fetched). Blind
  pieces cost lines (4 gained, 21 lost; beside the 3B 11 gained, 25 lost): what is shown
  and is not near is in the way.

**So use obeys the law, more sharply than bits do.** A project's own names and ways lower
the bits by 11 to 16% and write nothing. A near copy writes lines. What a memory is for,
when it writes, is what it has seen before nearly word for word; and it can tell when that
is: by how long a run it knows, and by having been right.

**What this changes.** The pair that reads should stay the product. The pair that writes
should choose: the node's byte where it is copying and has earned it, the model's
elsewhere. And what crosses a link (DESIGN.md, the ask) is what followed, with how long a
run was known at each place, which a shelf's part already tells (`recall::tell`); or the
near text itself, to be counted at home (the next section). A page shown adds little where
the model knows the language and has the file before it. (Pages that teach a model a
language it has never seen are another matter: applang's, in "The two write together".)

**What it does not say.**
- One project, twenty-four files, 817 lines; a 0.5B, a 3B and a 4B.
- The rules that choose were made on the 0.5B's reading of these files. The 3B's and the
  4B's readings of the same files repeat them, so they are not one model's accident; and on
  the file heads,
  which hold no near copy, the last rule does no harm. That the lines repeat on other
  files, with other near copies, is not shown.
- Every count is of the next byte or token with the true text before it. What a writer left
  alone for a whole function does is not measured. And "right lately" needs the truth as it
  comes: it is a rule for going on beside a person who writes, each line they keep or mend
  telling who was right, not for a writer left alone.
- Three near-copy files of twenty-four is this repository's share, not a law.
- Not what a better choice of text to show would do (the nearest to what was just written,
  asked again as the writing goes), nor a larger model's use of it.
- Not speed. The node is 0.95 sure of half the bytes and right of 98.7% of those; a model
  that only checked those runs would make fewer passes. Not measured.

**Known before.** Text of the same repository shown to a large model raises its exact
lines (RepoCoder, RepoBench and CrossCodeEval, 2023). A gate that chooses between copying
and the model is the pointer sentinel (Merity et al. 2016), and a memory trusted by how
good its match is, is kNN-LM made adaptive (Drozdov et al. 2022). Runs drafted from text
already seen and checked by the model are prompt lookup decoding (llama.cpp's `lookup`).
None of it is new; it is measured here for a node of the loom beside small models, on a
project no model has seen.

## What to ask for: the nearest megabyte (2026-12-31)

DESIGN.md's third step, the ask, was to be a device asking another what followed, place by
place. A shelf's part tells 280 bytes for every byte asked ("The shelf"): for a file of 3 KB
that is 840 KB from each part, and it serves that one reading. But the law says only what is
near pays. So before building it: what if a device asks for the near text itself, once, and
counts it at home?

**The measure** (`law wrote ... near`). The texts and the 0.5B of "Use, not bits". For each
text its whole library is now so many bytes of the project's pieces (1 KB of whole lines)
nearest the file's first half, by the rare runs of 6 bytes they share
(`loom::pages::nearest`): a library fetched for the text, not held. Beside it, the same
bytes taken blindly, from the library's start.

| library | blind: recall alone | fewer beside the 0.5B | lines | the nearest: recall alone | fewer | lines |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4 KB | | | | 2.5970 | 1.35% | 24.1% |
| 16 KB | 2.2352 | 1.05% | 23.7% | 2.0751 | 5.03% | 25.5% |
| 64 KB | 1.9606 | 1.85% | 23.6% | 1.6756 | 8.28% | 26.3% |
| 256 KB | 1.7115 | 3.06% | 23.6% | 1.3899 | 11.44% | 26.8% |
| 1 MB | 1.4331 | 8.47% | 26.4% | 1.2403 | 13.54% | 27.1% |
| all 5.7 MB | 1.1881 | 14.07% | 27.2% | | | |

(Lines: the node writing where it knows the last 32 bytes and was right lately; the model
alone, a byte at a time, 23.7%.)

**What it says.** The nearest 64 KB, which is one message of a link, is worth a megabyte
held blindly (8.3% for 8.5%): sixteen times less text for the same. The nearest megabyte is
worth the project: 13.5% of its 14.1%, and its lines (27.1% for 27.2%). So a device that holds nothing
of a project reads and writes a file of it nearly as one that holds it all, for a megabyte
fetched once.

**So the ask is "what do you hold near this", answered in text, where text may cross.**
Between one person's devices, and for text given to everyone, it may. Asked once for a
file and again as the file grows, not once a byte, so a slow link is no matter. What is
fetched is held, so text spreads to where it is asked for (step 4 without anyone deciding
it), and the same question put to two holders of the same text gives the same pieces, which
is a receipt (step 5). Where text may not cross, a stranger's own, what followed is all
that may, as before: chances, never text, and only from a part that holds something near.

**What it does not say.**
- One project and one small model; the nearest is chosen by the file's first half alone.
- The asker here shows what it asks about. Between strangers that is step 7's matter.
- Nearness by shared runs finds text nearly alike. What is near in meaning and not in
  bytes (step 6) it does not find, and news had nothing else.

**Known before.** Text found by a search and shown to a model is retrieval as everyone does
it. A small store built for each input from what a search finds near it, and read as
kNN-LM reads its store, is known from translation (Dai et al. 2023). Here it is the form a
link's question takes, with its figures.

## The keys a memory spares, and Studio's code (2026-12-31)

Lines right asks for a whole line at once. A person writing is helped by less: the rest of a
word, of a call, of a line they have written before. So the same texts once more, counted in
keys, and with no model at all.

**The measure** (`law wrote`; `Recall::offer`). A person writes a text a key a byte. Where
they stand, the node (recall alone) says what it would go on with: its likeliest byte, again
and again, for as long as each has a chance of 0.95 or more, to the line's end at most. An
offer of three bytes or more that is right to its end is taken with one key and spares the
rest. One with a wrong byte in it is passed over, and counted once however long it stays.
The offers are the node's own going on from where the person stands, not read off the true
text.

| what the node holds | offers | right | keys spared |
| :--- | ---: | ---: | ---: |
| twenty-four Rust files' second halves, 35,927 bytes: | | | |
| the project's other files, 5.6 MB | 2,504 | 94.6% | 30.0% |
| its megabyte nearest each file | 2,517 | 93.8% | 29.8% |
| its 256 KB nearest each | 2,304 | 93.0% | 26.1% |
| its 64 KB nearest each | 2,093 | 92.0% | 22.2% |
| 512 KB of it, taken blindly | 2,040 | 95.2% | 22.0% |
| sixteen files from their start, 24,575 bytes: the project and half a megabyte of others' code | 1,429 | 93.6% | 20.5% |
| twenty-four applang programs past their first lines, 40,830 bytes: | | | |
| the tape's other programs, 329 KB | 2,861 | 94.5% | 25.6% |
| 64 KB of them | 2,443 | 93.5% | 20.6% |
| the language's three examples, 5 KB | 2,025 | 87.6% | 15.7% |
| twenty-four of the tape's later programs, 42,013 bytes: | | | |
| what Studio is built with: the examples and the tape's first 34 programs, 68 KB | 2,488 | 93.7% | 21.6% |
| the examples alone | 2,008 | 89.1% | 15.7% |

(The applang rows are every eighth program of `web/tape/seed.txt` held out, on compusophy's
PC; the rest on the laptop. Offering at 0.8 instead spares 37% of the Rust's keys and is right
84 times in a hundred.)

**What it says.** A device with no model spares a person three keys in ten of their own
project's code, and nineteen of twenty things it offers are right. It is the law again, in
keys: the megabyte nearest the file is worth the whole project, and the nearest 64 KB what
half a megabyte taken blindly is. And it starts from nothing: holding three small programs,
it learns the one in front of it as it is written and spares one key in six.

**Built: Studio's code offers how a line goes on.** Where the caret stands at a line's end
and this device is sure of what comes next, the rest shows faint after the caret, and Tab,
or a press on it, types it (`programs/studio/src/offer.rs`). It reads the language's examples, the first
programs of the public tape (34 of them, 64 KB, cut into Studio when it is built:
`programs/studio/build.rs`), the apps in `/apps` and the person's own, and the program as it
is written; no model, no network, and nothing leaves the device. So a device that has made
nothing yet is offered by the table's 21.6%. In the protocol a Code may now say what it offers
(`uiwire::Offer`, a kind of its own, 32, so that a Code that offers nothing is still the
kind every desktop reads); the desktop shows it only for the text the program saw, with the
caret where it was offered (`ui::Code::set_offer`). Tried in a browser on the built page: a
line of another app comes back whole after its first eleven keys.

**Asked of linked devices** (2027-01-01). Between one person's devices the text is already
there: a device that shares tells each linked device what it holds, and the other takes it
for its node to learn from ("In the OS", above). What was missing is that Studio never saw
it. So now, as code is written, Studio asks its own device's pool what the linked devices
hold nearest it (`uiwire::Request::Near`, at the first edit and every 64 after), and the
pool answers with whole texts of theirs, the nearest first, 64 KB at most (`Pool::near`, by
`loom::pages::nearest`); Studio learns from those that compile and from nothing else. So a
phone with no app of its own offers by what a desktop wrote.

- Both devices have "Share text with linked devices" on, as for the node; it is off again
  when a page loads. With it off nothing of theirs is told; a Studio already open keeps
  what it was told until it asks again or is closed.
- Tried in two browser tabs linked by a code: an app written on one, and in the other's
  Studio, on a counter of its own, the rest of one of its lines offered in grey and typed
  by Tab.
- Nothing of what is being written crosses a link: the question stops at the device's own
  pool (step 7's matter does not arise).
- Only what came from linked devices is answered, never the seed, never a stranger's (text
  does not cross a public link) and never a gift. Only Studio's windows are answered.
- A friend's device that is linked and shares can make Studio offer a line its owner
  wrote. applang reaches nothing outside its window, and a line is typed only by Tab or a
  press.

**What it does not say.**
- Keys are not time: an offer asks a look, and a person does not write a byte at a time in
  order. No person was timed.
- What Studio holds of the tape is its first 64 KB, fixed when it is built. The tape a
  device's loom holds, which grows by what people give, is not yet Studio's to read (it is
  the pool's); with all of today's the figure is the table's 25.6%. And past half a megabyte
  of apps it should take the nearest, not the first it finds.
- Rust's rows are one project, applang's one tape.
- A phone has no Tab: there a press on the offer types it (so does a click). Tried with a
  mouse in a browser; not yet on a phone in a hand.

**Known before.** Code is repetitive enough for counts to predict (Hindle et al. 2012), and
most so within a project and a file (Tu, Su and Devanbu 2014): completion from n-grams and
a cache is as old as that. Here it is the loom's recall, on any device, with its figures.
