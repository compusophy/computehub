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
(`seek`); if one does it answers that tab's offer as a paired tab would, else it leaves its own
(`wait`) and asks for the answer, seeking again each time so two that arrive together still
meet (and if each answered the other, both drop the same one of the two links). Three such
links at most; it is off again when the page reloads, unless the device is let loose
(it keeps going with every window closed): that one joins again by itself.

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
with a Stop of its own.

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
  tenth the gift rule allows the counts.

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
its window, as every try's cost already does.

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
a free text has bytes that are no text's. `says` before and after is to measure it.

Left for later phases, each to be measured first on the cold window: a public start (the
numbers LEARN ends with on held-out public text, shipped as constants); this text's and the
tape's long contexts as rows; sse's tables after the weave; recall of what was read; what
knows applang, kept by measurement; keeping by the weave; networks as rows on a device that
trains them. The lab's best reader joins all of them, 32-36% under the mix.
