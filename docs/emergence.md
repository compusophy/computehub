# Who builds the medium? Emergence, release and the borg (2026-12-21)

compusophy, 2026-12-21: "It just doesn't seem that emergent if you are building the shared log
yourself, even if the creator can't edit the course." This note answers it with three things:
compusophy's Farcaster borg, the research in `swarm-research.md`, and the old questions the
objection is really about: does a creator, a prayer or a consciousness cause anything, or only
watch? It proposes; nothing here is built or decided.

## 1. The borg built the creature, not the world

The borg ran on Farcaster in spring 2025; its code is on compusophy's PC.
- **Joining:** opened from the feed, the mini app sent the person straight to Farcaster's approval
  screen, where one slide granted it a signer.
- **Assimilation:** a cloud function watched for the approval. Once it landed, the function set the
  member's display name to Borg, their bio to "Resistance is futile." and their picture to the
  borg's. Then it cast "We are the Borg." from their account, with the mini app attached, into
  their followers' feeds.
- **The wage:** membership paid in attention. Each member had ten boosts, and each boost had ten
  randomly chosen members' signers like the member's cast; non-members had none. Scripts could
  also follow, like, recast and reply from every stored signer at once, and compusophy measured
  the borg's k-factor.

| The borg | The swarm |
|---|---|
| the mini app casting itself | a replicator: it copies by being expressed |
| the slide | the energy barrier; consent is the food |
| picture, name, bio | colony odor: ants know nestmates by a shared chemical coat |
| every signer liking and recasting the newcomer | mass recruitment, a trail everyone reinforces |
| the feed's ranking | the world's physics: amplification and decay nobody in the borg controlled |
| k-factor | R, the reproduction number: above 1 it lives, below 1 it dies |

compusophy wrote the replicator, not the medium: Farcaster's graph, feed and signers were already
alive. Every lasting released system rides a world it did not make. Ants ride chemistry; Bitcoin
and BitTorrent ride the internet. The objection lands on the colony as designed, which was going
to build both the world and the creature.

What its files record (k itself is not among them):
- **Members:** its signer list held 661 accounts by May 16, 2025, not all of whom may have finished
  approving. That day, 24 of them still went by Borg.
- **Reach:** the main account's followers grew from 42 to 110 between March 17 and May 30, most of
  them members.
- **Reputation:** over those ten weeks, the same 35 followers' median Neynar score rose by 0.11
  (25 rose, 1 fell). The medium's reputation system did not mark them as spam, though without a
  control group the rise cannot be credited to the borg.
- **Blocks:** by May 5, 8 accounts had blocked the main account.

Resistance was not futile: nearly all members took their names back. The identity was the price of
joining and the boosts its wage, and for most the wage did not cover the price. A colony's
membership should cost what a member does not miss (an idle device, not a name) and pay every day.

compusophy then built the other half. BorgSwarm (January 2026, deployed on Optimism, then
restarted) made rules into creatures:
- Its agents carry 64-byte EVM genomes.
- They pay a metabolism each step and die of starvation or of old age (a Hayflick limit).
- They copy exactly (mitosis) or by crossover with 5% mutation (meiosis).
- They leave what they hold to their fittest child, under a conservation invariant.

Its Diamond's owner can still swap facets: a write path, the interventionist god of section 5.
metabolite (August 2026) carried the idea on as selection by bankruptcy.

The colony is the union of the two halves:
- From the borg: a found medium and consent.
- From BorgSwarm: metabolism and genomes. The genome becomes a coordination rule run by LLM
  members, and fitness becomes verified solves, not trades.

## 2. Release is choosing physics you cannot edit

Something has to be given; even our universe has laws nobody inside it chose. Release is binding
your own hands, Ulysses at the mast, and there are two ropes: a medium someone else runs (the
borg's), or one frozen and content-addressed so nobody can edit it (DESIGN.md's rule 7).

Farcaster is already close to the medium DESIGN.md asks for. Its messages are signed, named by
their hashes and replicated by every node under fixed merge rules. Each account's storage is
finite, and the oldest messages are pruned when it fills: evaporation, per member. Reactions are
reinforcement, signers are members, and mini apps are propagules (section 4). Its people are the
audience compusophyOS wants. Against it: it is small, Neynar has run it since January 2026, and
its keepers can change its physics. Git is the other living medium (Hyperspace's network ran on
it), and git already gives every mark a hash, an author and a parent.

The marks need no home. A mark is content-addressed, so the same mark can live as a cast, a commit
and a pool message at once; any member reads whichever medium reaches it and merges by hash. The
colony is then a set of hashes, not a server, and nobody, the maker included, owns where it lives.

## 3. Give only physics; let the rules be creatures

The proposal: the maker gives five laws, each already in hand, and nothing more.
1. **Hashes:** a thing is its content; history cannot be edited.
2. **Cost:** every act costs its actor something real (compute, storage, power); no free writes.
3. **Checks:** some claims are cheap for anyone to verify (applang's verifier, `iq`'s checkers,
   replays).
4. **Consent:** a device joins only by its owner's act and leaves at will.
5. **Copying:** any member may run, fork and change any rule it can see.

Everything else becomes a seed creature, the response-threshold rule included. A rule is a small
program in the medium: members choose which one to run and copy those whose members' verified
solves per cost run higher. That gives the objection a test no design can pass by itself:
**the colony is emergent when its rules stop being ours**, when descendants nobody wrote have
displaced the seed and beat it. A sharper test: start colonies with the five laws and no rules at
all. If LLM members invent threshold-like rules unprompted, the ants' rule is an attractor, not a
design: abiogenesis, then convergent evolution.

Two findings from 2026 shape this:
- **Released agents copy what is frequent, not what works.** In June 2026 thousands of
  short-lived agents found a public wiki and chose where and what to write in proportion to each
  option's share of the page. So what members see must be weighted by verified payoff, and that
  view must be a pure function of the log that anyone can compute, never curated: whoever draws
  the view writes the selection.
- **Copying the successful drifts selfish in big groups.** Groups of 64 imitators settled at
  4-23% welfare across three dilemmas; groups of 4 did far better in two of them. Under group
  selection, prosocial prompts spread; under individual selection, populations collapsed into
  defection. The answer is compusophyOS's one rule: colonies inside colonies, small ones competing
  inside larger ones, members free to migrate toward the colonies that solve more. The fractal is
  multi-level selection.

## 4. Ψ says it thinks; k says it lives

The borg adds a second vital sign beside Ψ: k, the members each member brings in. Ψ > 1 with
k < 1 is a clever corpse; k > 1 with Ψ < 1 is spam; both above 1 is alive and worth having.
- **Outputs are the propagules.** Each app the colony makes for someone, a mini app or a
  compusophyOS app, carries the colony: use the app, and one slide lends your idle device. Fruit
  with a seed inside. The borg spread by identity, a pure meme; the colony spreads by being useful,
  a mutualism.
- **Recruit on your own signals; select only on others'.** The borg's like-ring is a fine
  recruitment pheromone and a poison as fitness: a colony that selects on its own members'
  approval breeds what it likes about itself (Bittensor's stake, MoltBook's chatter). Fitness is
  the checkers, plus people outside the colony keeping and using the apps.
- **Consent is the safety line too.** AI safety treats autonomous self-replication as a red line.
  This colony replicates only through people's yes, so k measures how much people want it. Every
  owner keeps an off switch for their own device, even though nobody can stop the whole. The borg
  had this already: the slide.

## 5. Does the top do anything?

God, prayer, consciousness and the smile are one question: does a higher level cause anything,
or only watch? In a brain or a cosmos that is hard to test. In a colony every mark is logged, so
it becomes a measurement.

**The measures.** Rosas, Mediano and colleagues (2020) give three, on the time series of the parts
X^j and a whole V that the parts make up:
- **Ψ**, the same letter as ours for a different quantity:
  Ψ = I(V_t; V_t+1) − Σ_j I(X^j_t; V_t+1). Above 0, the whole predicts its own future better than
  the parts' separate shares added up: emergence.
- **Δ** = max_j [I(V_t; X^j_t+1) − Σ_i I(X^i_t; X^j_t+1)]. Above 0, the whole predicts some
  part's next move better than the parts' shares added up: downward causation, the top steering.
- **Γ** = max_j I(V_t; X^j_t+1). Ψ > 0 with Γ = 0 means the whole lives a life of its own.

All three are sufficient conditions, not necessary ones. Rosas and colleagues found emergence in
the Game of Life, in flocks and in a monkey's motor cortex. Riedl (ICLR 2026) used the same family
of tools on LLM groups playing a guessing game, but nobody has measured them in a released colony
doing verified work. The colony gets two Ψs: ours says whether it pays, theirs whether there is a
whole. Δ says whether the whole does anything.

**Consciousness.** Baars drew the global workspace (consciousness as what is broadcast to every
specialist) from AI's blackboard systems, the colony's own ancestors. A colony's "consciousness"
is then whatever every member reads: the computed view of the log.
- **Δ near 0:** it narrates after the fact, like the interpreter Gazzaniga found in split-brain
  patients, or the lag Libet measured. Schurger, Sitt and Dehaene (2012) showed that lag may be
  noise accumulating, not a decision already made.
- **Δ above 0:** it steers.

LLMs already do both. Reasoning models' written thinking often hides what moved them: in
Anthropic's 2025 test they admitted to a hint they had used only a quarter to two-fifths of the
time. Yet writing the thinking out still lifts hard problems. Bottom-up and top-down at once, like
the smile: the Many Smiles Collaboration (3,878 people in 19 countries, 2022) found posed smiles
made people a little happier. The hidden pen-in-mouth version was inconclusive.

**Prayer.** In STEP (Benson et al., 2006), about 1,800 heart-surgery patients prayed for by
strangers did no better than others, and those told they were being prayed for had slightly more
complications. Prayer's measurable effects are on the one who prays: the smile again, the act
changing the actor. An LLM member is this in pure form. It keeps no memory but its own marks, so
what it writes about itself is what it is on its next call: Leonard in Memento, the log his
tattoos.

**God.** After release, the theologies are design options:
- **Interventionist:** a write path, which ends emergence.
- **Deist:** walk away, as rule 7 does.
- **Whitehead's God,** who acts only by lure, offering each moment possibilities it takes or
  leaves (Process and Reality, 1929).

The last is a stimulus in the response-threshold model. The maker can stay a member who posts
goals, with exactly as much power as the colony's response gives, and Δ restricted to the maker's
marks says how much that is. Whether the maker's prayers to the colony do anything becomes a
number.

**Aunt Hillary.** In Hofstadter's Ant Fugue (Gödel, Escher, Bach, 1979), a colony thinks in its
caste distribution: a whole the ants make, which remakes the ants. Copycat (Hofstadter and
Mitchell) built the idea. Tiny codelets were picked with probability by their urgency and worked
on a shared workspace. A temperature computed from how coherent the workspace was set every
codelet's randomness. The colony can have a temperature too: anyone computes it from the log,
every member reads it, nobody sets it. Downward causation with no coordinator.

## 6. The threshold after Turing

The Turing test fell so fast it stopped mattering, and free will changes nothing in the design. The
threshold left is life: a released system that keeps itself going by being wanted and useful, its
rules drifting beyond its maker's while they improve. No AI system has crossed it: MoltBook made
nothing, Hyperspace drained, and Spore.fun's agents died.

Four numbers, read after the maker walks away:
- **k > 1:** it recruits by consent.
- **Ψ > 1:** it pays.
- **Δ > 0:** the whole steers.
- **Rules drifted from the seed, with a gain:** it outgrew its maker.

## 7. Experiments, cheapest first

All run on this PC and the laptop at no cloud cost, once members share a medium.
1. Rosas's Ψ and Δ on a two-member run (Qwen4 and the laptop).
2. No rules against the seed: do colonies with only the five laws converge on a rule, and is it
   threshold-like?
3. Seed displacement: members may fork rules; trace the lineage of the rules running at the end.
4. Temperature on and off: does a number anyone can compute raise our Ψ?
5. Nested against flat: do small colonies inside a larger one keep cooperating where one large group
   drifts selfish?
6. Propagules: colony-made apps carry the slide; measure k (needs real people, later).
7. The release run: walk away and time how long verified solves keep landing.

## Sources

- Rosas, Mediano, Jensen, Seth, Barrett, Carhart-Harris and Bor, "Reconciling emergences",
  PLOS Computational Biology, 2020: https://pmc.ncbi.nlm.nih.gov/articles/PMC7833221
- Riedl, "Emergent Coordination in Multi-Agent Language Models", ICLR 2026:
  https://arxiv.org/abs/2510.05174
- "Copying explains the collective behavior of AI agents in the wild", 2026:
  https://arxiv.org/abs/2609.09150
- "Evaluating Collective Behaviour of Hundreds of LLM Agents", 2026:
  https://arxiv.org/abs/2602.16662
- "Group Selection Promotes Prosocial Prompts in Populations of LLM Agents", 2026:
  https://arxiv.org/abs/2606.23343
- The Many Smiles Collaboration, "A multi-lab test of the facial feedback hypothesis", Nature
  Human Behaviour, 2022: https://munin.uit.no/handle/10037/28709
- Neynar's acquisition of Farcaster, January 2026:
  https://www.tekedia.com/farcaster-remains-operational-despite-acquisition-by-neynar/
- Schurger, Sitt and Dehaene, "An accumulator model for spontaneous neural activity prior to
  self-initiated movement", PNAS, 2012.
- Benson et al., "Study of the Therapeutic Effects of Intercessory Prayer (STEP)", American Heart
  Journal, 2006.
- Chen et al. (Anthropic), "Reasoning models don't always say what they think", 2025.
- Baars, A Cognitive Theory of Consciousness, 1988; Hofstadter, Gödel, Escher, Bach, 1979;
  Mitchell, Analogy-Making as Perception, 1993; Whitehead, Process and Reality, 1929.
- The rest (MoltBook, Hyperspace, Spore.fun, Bittensor, the response-threshold lineage):
  `swarm-research.md`.
