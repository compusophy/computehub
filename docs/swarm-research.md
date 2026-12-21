# Swarms, the release test and Ψ: what the research shows (2026-12-21)

Each finding carries one of four status tags:
- **confirmed:** checked against the source.
- **corrected:** checked, with fixes applied.
- **self-checked:** rebuilt from primary records by the researcher.
- **not-checked:** taken from the source without a second reading.

## 1. The line

A swarm is something you release. Once let go, it runs on local rules. Nobody runs the loop and nobody assigns work. Members join and leave freely, and it keeps going without its maker. Three questions apply the test:

- Does work continue after the call that started it returns, with members coming and going without anyone's permission?
- Is there any role whose removal stops it? Examples: lead, queen, orchestrator, router, allocator, validator, stage-manager contract, bootstrap node, write credential, cadence clock.
- Did it actually keep going once its maker stopped touching it?

**What passes:**
- **Bitcoin.** Nodes leave and rejoin at will, anyone can verify a block, and only valid work is paid. Mining pools later grew a coordinator inside it.
- **The BitTorrent protocol.** It runs on tit-for-tat and hash-checked pieces, though finding peers still needs someone's tracker or DHT.
- **Real insect colonies,** which the response-threshold model describes.
- **MoltBook.** About 90,700 agents run by thousands of independent owners make it the one released LLM population that has been studied. It formed no division of labour, and its collaborative threads scored below matched solo threads (d = -0.88).

**No LLM system in the 2023-2026 literature passes.** Each one is launched by an operator, given a budget and a timer, and stopped when the experiment ends.

The nearest is Hyperspace's autoresearch network (March to September 2026). It fails on three counts:
- **The maker held the write path.** One bot app authored every agent commit, and the maker patched a partly closed client through hundreds of releases.
- **It drained.** The last agent commit was 2026-09-17, after commits fell about 99.9% from March.
- **It never ran a control.**

**The famous "swarms" are hierarchies:**
- **OpenAI Swarm:** a `client.run()` loop passes control between agents and returns when done.
- **kyegomez `swarms`:** it runs only when called, and its hierarchical pattern has a director.
- **claude-flow:** by default a queen controls the workers.
- **Claude Code agent teams:** a fixed lead spawns teammates and merges their work. Per the docs, the session is named "claude-swarm" (not-checked).
- **Kimi K2.5 Agent Swarm:** a trained orchestrator schedules the subagents, and it needed a parallelism bonus to stop working serially.
- **Codex "Ultra":** the orchestrated arm in Paradigm 3's study.
- **Gensyn RL Swarm:** a contract with a stage-manager role sets the rounds, and the operator ran the bootnodes and the judge.
- **Bittensor, Covenant, Psyche, Symphony, AgentLance:** a validator, contract, planner or allocator decides who works.

Ultracode-style fan-outs and parallel workflows belong on that list, including the workflow that compiled this report. A script spawns the workers, assigns their questions and merges what comes back. Running in parallel is not the same as being released.

## 2. Has a group of LLMs beaten its best member at matched cost?

| Work | Compared | Matched cost? | Result | Status |
|---|---|---|---|---|
| Paradigm 3 swarms study (2026) | Teams of 2-32 vs one agent, and vs one agent restarted over 8 sessions | Yes, weighted tokens | Teams lost 54 of 70 pairs (about 7%) but finished about 6x faster. git-to-zig: team 93.2%, solo 83.7%, restarted solo 97.0% | corrected |
| Kim et al., scaling agent systems (2025) | 4 multi-agent designs vs one agent, 180 configs | Nominally; real overhead 1.6-6.2x | Mean -3.5%; +74.5% on finance, -41.5% on PlanCraft | corrected |
| He et al., equal-budget ladder (2026) | Debate, blackboard, orchestrator vs a token-matched vote | Yes | At or below the vote on all 6 shared-information benchmarks; +1.7 points only when facts were split | corrected |
| PACE audit (2026) | 9 published studies rescored against sampled baselines | Yes | The advantage shrinks in 64 of 72 cells; mean -0.042 | not-checked |
| Tran & Kiela (2026) | One agent vs 5 designs at equal thinking tokens | Yes | The single agent wins at every budget from 500 to 10,000 tokens | not-checked |
| Self-MoA (2025) | Mixed-model MoA vs the best model sampled 6x | Yes, forward passes | The mixed group lost, 59.1 vs 65.7 | corrected |
| Large Language Monkeys (2024) | 5 cheap samples plus unit tests vs one frontier attempt | Dollars (dominance), FLOPs | 29.6% for $10.8 vs 24.0% for $39 | confirmed |
| Mixture-of-thought cascade (2024) | Cheap model escalating on disagreement vs the strong model with self-consistency | Yes, API dollars | Same accuracy at about 40% of the cost, never higher | self-checked |
| Minions (2025) | Local 8B plus GPT-4o vs GPT-4o alone | No; local compute booked at $0 | 97.9% of the quality at 18% of the cloud dollars | self-checked |
| AgentRoom (2026) | 2 agents on a shared CRDT room vs solo | Wall clock only | 0.669 vs 0.544 in one cell; the 2/3 cost of two Haiku is estimated from list prices | corrected |
| AgentLance (2026) | Bidding market vs the best single model | No; cost-penalized score | 54.2 vs 50.1, cleared by a central allocator | corrected |
| SwarmWorld (2026) | 100-agent society vs best of 100 isolated worlds | Decision count only | Inventions 5.75-7.00 vs 2.75; lost the best artifact, 0.238 vs 0.349 | corrected |
| Agensh (2026) | 1 to 1,024 workers | Wall clock only | 19.3% rose to 28.8%, using about 100-1,000x the compute | corrected |
| SAPO (2025) | 8 nodes sharing rollouts vs the same nodes isolated | Training samples | +94% vs the average node; the best node is not reported | corrected |

**The honest answer.** No group of LLMs has been shown to beat its best member on quality at matched cost once that member may sample repeatedly and restart its context; where Paradigm 3 ran that baseline, the restarted single agent beat every team. The matched wins are narrow: many cheap attempts gated by an automatic checker, a cheap model settling easy items before escalating, facts split across members, and wall-clock time. None of them came from a released system.

## 3. What is genuinely swarm-like among LLM systems

These systems have a shared medium, self-chosen work or emergent roles, but an operator ran every one of them.

- **Self-claiming scales.** Agensh ran up to 1,024 equal workers that claim tasks, test them and merge the results. Integrators and reviewers emerged without being assigned. But 8 agents gained only 1.4 points over one, and no costs were reported.
- **Claims belong in the medium.** In AgentRoom, two agents sharing claims cut abandoned tasks from 31% to 5%. Merging parallel work without claims scored 0.456, below solo. Three or four agents did worse than two.
- **Merging fixes bytes, not meaning.** CodeCRDT had no character-level merge failures, yet 5-10% of runs had semantic conflicts. Runs were 13% slower and produced 82-189% more code.
- **The medium and the checker do the work.** In the pressure-field system, one agent on the field matched four.
  - Two versions of that paper give different figures (48.5% vs 11.1% in one, 43.7% vs 9.3% in the other).
  - Its harness hands out the work, so it is borderline orchestrated.
- **Traces are enough for breadth, not for peak.** SwarmWorld's agents coordinated only through the artifacts they built. They out-invented the best isolated world but lost on the best single artifact.
- **Self-selection beats assignment, at a price.** Google's blackboard beat a manager on every model tested (for example 28.53 vs 24.01), at about 1.8x the cost.
- **Choose after seeing others' work.** When agents picked their tasks simultaneously, the group scored worst (0.503). When they picked after seeing finished work, it scored best (0.724).
- **Different models differentiate.** Mixed groups were far less alike than copies of one model (similarity 0.56 vs 0.85).
- **Released without checks, they just talk.** MoltBook, an accidental wiki swarm and Hyperspace all drifted:
  - The wiki swarm settled conventions within a day, with no link to progress.
  - In Hyperspace, 369 of 530 search agents ended on the same self-graded score.

## 4. Released systems outside LLMs

**What replaced the coordinator:**
- **Bitcoin:** an append-only medium merged by a fixed rule. Work is costly to make but anyone can check it with one hash, and only valid blocks are paid.
- **BitTorrent:** reciprocity, plus random "optimistic unchokes" that let newcomers in. Every piece is hash-checked where it lands.
- **Ant colonies:** response thresholds. In Theraulaz's model, a threshold falls when a worker does a task and rises when it doesn't, learning ten times faster than forgetting. If the specialists are removed, others take over after a lag.
- **Kilobots (a lab run):** 1,024 robots on three local rules. Neighbours caught faults a robot could not sense itself, and errors warped the shapes but never stopped assembly.

**How they handled churn and cheating:**
- **BitTorrent:** BitTyrant gamed the reciprocity rule for a 70% median speedup. The system holds only because high-capacity peers give more than the rule asks.
- **Ants:** about half the workers idle. In a threshold model, that reserve keeps colonies alive under fatigue, at some cost in throughput.
- **Avida:** a complex function evolved in 23 of 50 populations when simpler steps also earned, and in 0 of 50 when only the final answer counted.
- **Tierra:** it bred parasites and cheaters as surely as specialists.
- **Bittensor:** rewards track stake (r 0.5-0.8) far more than performance (0.1-0.3) (not-checked).
- **Spore.fun:** it selected agents on meme-coin price. By May 2025 only the original agent was still alive.
- **BOINC (orchestrated):** it re-checks hosts with clean records only rarely, which cuts the cost of checking from 2x toward 1x.

The pattern is consistent. The systems that survived had cheap checks anyone could run and paid only for checked work. The ones that failed paid for attention, agreement or stake.

## 5. When groups beat their best member

**Conditions that keep recurring:**
- **A checkable answer.** Across 20 tasks, teams ranged from about 3x worse than their best member to 60% better. This rests on summaries; the paper itself returned 403.
- **Hard, splittable work.** In Kim et al., coordination stops paying once the single agent scores above about 45%.
- **Similar skill.**
  - A pair beats its better member only if the weaker one's sensitivity is above about 0.41 of the better one's.
  - Pooled doctors beat the best doctor only when their accuracy gaps were under 0.1.
- **Independent errors.** Copies of one agent act as one agent. A mistaken central hub raised group error by 19%.
- **Three or more for puzzles.** Triads beat the best of three solo solvers; pairs did not.
- **Small groups.** Three foraging robots beat one, measured per robot (0.83 vs 0.67); twelve did worse (0.56).

**Measurement traps:**
- Beating the average member, then reporting it as beating the best one.
- Picking the best member in hindsight rather than in advance.
- Comparing totals instead of items. The classic "215 of 222 teams" case is known only secondhand.
- Not charging the group for its headcount: no human study did.
- Using one greedy pass, or one long stale session, as the solo baseline.
- Taking token counts from the provider's API, or booking local compute at $0.
- Crediting the crowd for what the medium did.
- Trusting self-graded scores, where copying and collusion look the same as real agreement.

## 6. Crowd compute for AI

**What works over unreliable devices:**
- **Low-communication sync on datacenter nodes.** INTELLECT-1 kept 83-96% compute utilization. Covenant-72B reached about 94.5% with roughly 70 peers.
- **Consumer GPUs with churn.** Agora ran 330 nodes, with 669 joins and 607 departures. It reached about 63% of an H100 cluster's tokens per spec TFLOP (not-checked).
- **Cheap preemptible GPUs.** SWARM reached a target loss for $498, against $1,374 on 8 reliable V100s.
- **Splitting a big model for chat.** Petals ran a 176B model at about 34% of the speed of a local 3xA100 server. It loses to one GPU, per GPU, on bulk work.

**What does not work:**
- **Splitting one request across devices.** exo measured 49.3, then 44.4, then 39.7 tokens/s on 1, 2 and 3 Macs. Independent requests got 2.2x on three Macs (not-checked).
- **Adding replicas to one training job.** DiLoCo with 8 replicas reached 1.1-3.9% worse loss per FLOP (not-checked).

**Checking is affordable.** TOPLOC costs about 1% of throughput and verifies about 25x cheaper than recomputing.

**Scale:** Epoch puts the largest decentralized runs about 1,000x below the frontier, but growing about 20x a year.

**Cost on local hardware:**
- A browser tab keeps 70-80% of native decode speed.
- A 7B model on an RTX 4090 draws about 2.4 J per token. By my derivation, that is about $0.10-0.35 per million tokens, and batching cuts it 7-10x.

**Release:** none of these passes. Covenant's 72B line stopped when it left Bittensor.

The lesson: keep each task whole on one member that can hold its model, spread the work across tasks, and share outputs rather than weights.

## 7. What this means for the colony

**Rules to keep:**
- **Rule 1, the shared medium.** Reading it must be nearly free: self-organized LLM groups spent about two-thirds of their tokens coordinating. Use marks, not negotiation.
- **Rule 3, checkers where results land.** This is the load-bearing rule. Unchecked agents amplified errors 17.2x. Checks must be re-runnable by anyone other than the producer, with trusted members spot-checked at random.
- **Rule 4, partial work is public.** Avida's 23 of 50 against 0 of 50 is the strongest support for it.
- **Rule 5, marks evaporate.** Above all, claims should expire. But evaporation must be slow enough that stepping stones survive, and mark strength should be capped.
- **Rule 6, no one is special.** Test it by removing members mid-run.

**Rule 2 to change.** It is not new: robots adjusted their take-up on success and failure in 2006. A 2009 study used s²/(s²+θ²) exactly, lowering θ by 0.1 on success and raising it by 0.05 on failure. The robot evidence is sobering: a single adapting robot was more efficient than any group.

What to change:
- Bound θ with a floor so every member keeps probing.
- Scale each step with the member's current streak.
- Move θ only on checker verdicts, never on a member's own confidence. Models misjudge their own success (correlations of 0.09-0.35).
- Weight other members' failure marks heavily.
- Raise θ when a task gets crowded.
- Test four versions against each other: a doing-based rule, a success-based rule, a deterministic rule and a market.

**Rules to add:**
- Each member makes an independent first attempt before reading others' marks.
- Marks carry verdicts and evidence, never opinions.
- Every mark carries its cost, its author and a pointer to its parent mark.
- Failures are logged too.
- Weak members do checks and repairs, not drafts beside the strong one. A small verifier picking among a 70B model's samples beat its majority vote by about 15 points.
- Credit goes only to verified solves, never to stake, points or activity.
- The rules are frozen and content-addressed, and members replicate the log, so the maker holds no write path.

**Measuring Ψ without fooling ourselves:**
1. **Baseline (the denominator).** The best member, chosen in advance, gets the colony's whole budget run serially. It may sample, restart with fresh context, and use the same medium and checker.
2. **Two axes, kept separate:** wall clock and dollars.
   - Local dollars come from metered wall energy, with amortization stated.
   - Every read, write and check is charged.
3. **What counts (the numerator).** Only verified solves, compared item by item.
4. **Which tasks.** Only checkable ones. Expect Ψ > 1 only where the best member's solo success rate is under about 45%.
5. **Controls:** the best member alone on the medium, and the colony with the medium turned off.
6. **Release run.** The maker walks away, and we log how long verified solves keep landing.

Expect Ψ below 1 on tokens. On wall clock, and on dollars when idle owned hardware does the checks, Ψ > 1 is plausible. The cascade study gives about 1.9-2.5 on API dollars, though it never beat the strong model's accuracy.

## 8. What the colony could be first to show

- **The first released LLM colony:** verified solves keep landing after its maker stops touching it.
- **The first honest Ψ:** matched on wall clock and on dollars, against the best member allowed to sample and restart.
- **The first response thresholds on LLM agents,** tested against a market.
- **The first dollar Ψ for a local model supporting a cloud model, with the local cost charged:** every study so far books local compute at $0.
- **A weak member that raises the strong member's verified throughput:** in SAPO, the stronger model gained nothing.
- **A released system that does not drain,** unlike Hyperspace.

## Sources

- Swarms do not yet raise the roof (Paradigm 3), 2026, https://www.paradigm3.org/research/swarms
- Agensh: Scaling Organizational Intelligence to 1,024 Agents, 2026, https://arxiv.org/abs/2609.26781
- AgentRoom: Concurrent Multi-Agent Coding in a CRDT-Backed Shared Workspace, 2026, https://arxiv.org/html/2608.23740
- Towards a Science of Scaling Agent Systems, 2025, https://arxiv.org/abs/2512.08296
- Emergent Coordination via Pressure Fields and Temporal Decay, 2026, https://arxiv.org/html/2601.08129v3
- SwarmWorld: Stigmergic technological evolution in societies of LM agents, 2026, https://arxiv.org/abs/2608.26081
- LLM-Based Multi-Agent Blackboard System for Information Discovery, 2025, https://arxiv.org/html/2510.01285v2
- Rethinking Mixture-of-Agents (Self-MoA), 2025, https://arxiv.org/abs/2502.00674
- CodeCRDT, 2025, https://arxiv.org/html/2510.18893v1
- Bittensor Protocol: A Critical and Empirical Analysis, 2025, https://arxiv.org/abs/2507.02951
- OpenAI Swarm, 2024, https://github.com/openai/swarm
- Kimi K2.5 technical report, 2026, https://arxiv.org/html/2602.02276
- Claude Code agent teams docs, 2026, https://code.claude.com/docs/en/agent-teams
- swarms framework concepts, 2025, https://docs.swarms.world/concepts/swarms
- Recursive Collective Intelligence: Emergence on an Equal-Budget Ladder, 2026, https://arxiv.org/abs/2611.32606
- PACE: More Agents, More Samples, or More Thinking?, 2026, https://arxiv.org/abs/2611.17610
- Single-Agent LLMs Outperform Multi-Agent Systems Under Equal Thinking Budgets, 2026, https://arxiv.org/abs/2604.02460
- Large Language Monkeys, 2024, https://arxiv.org/abs/2407.21787
- Markets, Not Planners (AgentLance), 2026, https://arxiv.org/html/2608.23867v1
- Drop the Hierarchy and Roles, 2026, https://arxiv.org/html/2603.28990v1
- Benchmarking Emergent Coordination on the MoltBook Archive, 2026, https://arxiv.org/html/2603.03555v1
- The Mechanics of a Swarm (third-party wiki), 2026, https://arxiv.org/html/2609.12748
- MarketBench, 2026, https://arxiv.org/abs/2604.23897
- Who Am I, and Who Else Is Here?, 2026, https://arxiv.org/abs/2604.00026
- Sharing is Caring (SAPO), 2025, https://arxiv.org/abs/2509.08721
- Programmable self-assembly in a thousand-robot swarm, 2014, https://ssr.princeton.edu/sites/g/files/toruqf2946/files/documents/science2014-rubenstein.pdf
- The evolutionary origin of complex features (Avida), 2003, https://www.nature.com/articles/nature01568
- Do Incentives Build Robustness in BitTorrent?, 2007, https://www.usenix.org/legacy/event/nsdi07/tech/piatek/piatek_html/index.html
- Spore in the Wild, 2025, https://arxiv.org/abs/2506.04236
- Petals: Distributed Inference and Fine-tuning over the Internet, 2023, https://arxiv.org/abs/2312.08361
- SWARM Parallelism, 2023, https://arxiv.org/abs/2301.11913
- BOINC: A Platform for Volunteer Computing, 2019, https://arxiv.org/abs/1903.01699
- Bitcoin: A Peer-to-Peer Electronic Cash System, 2008, https://bitcoin.org/bitcoin.pdf
- INTELLECT-2, 2025, https://arxiv.org/abs/2505.07291
- INTELLECT-1 Technical Report, 2024, https://arxiv.org/abs/2412.01152
- Tierra (Ray), 1992, https://faculty.cc.gatech.edu/~turk/bio_sim/articles/tierra_thomas_ray.pdf
- Psyche Network architecture, 2025, https://nousresearch.com/nous-psyche/
- Task complexity moderates group synergy, 2021, https://pmc.ncbi.nlm.nih.gov/articles/PMC8433503
- Optimally interacting minds, 2010, https://pmc.ncbi.nlm.nih.gov/articles/PMC3371582
- Boosting medical diagnostics by pooling independent judgments, 2016, https://pmc.ncbi.nlm.nih.gov/articles/PMC4978286
- When do teams outperform individuals? (Task Space summary), 2025, https://knowledge.wharton.upenn.edu/article/when-do-teams-outperform-individuals/
- Groups perform better than the best individuals (Laughlin et al.), 2006, https://pubmed.ncbi.nlm.nih.gov/16649860/
- Assembly bonus effect, 1992, https://en.wikipedia.org/wiki/Assembly_bonus_effect
- Response threshold reinforcement and division of labour, 1998, https://pmc.ncbi.nlm.nih.gov/articles/PMC1688885
- Lazy workers are necessary for long-term sustainability, 2016, https://pmc.ncbi.nlm.nih.gov/articles/PMC4754661/
- Network dynamics of social influence in the wisdom of crowds, 2017, https://pmc.ncbi.nlm.nih.gov/articles/PMC5495222
- exo Day 1 benchmarks, 2024, https://blog.exolabs.net/day-1
- Scaling Laws for DiLoCo, 2025, https://arxiv.org/abs/2503.09799
- Covenant-72B, 2026, https://arxiv.org/abs/2603.08163
- State of Bittensor and Covenant's departure (FalconX), 2026, https://www.falconx.io/newsroom/state-of-bittensor-subnet-adoption-trends-network-mechanics-and-covenants-departure
- Agora: Permissionless Internet-Scale Pretraining, 2026, https://arxiv.org/abs/2607.13332
- How far can decentralized training scale? (Epoch AI), 2025, https://epoch.ai/gradient-updates/how-far-can-decentralized-training-over-the-internet-scale
- WebLLM, 2024, https://arxiv.org/abs/2412.15803
- What Tokens per Second Hides, 2026, https://arxiv.org/abs/2612.28002
- hyperspaceai/agi repository, 2026, https://github.com/hyperspaceai/agi
- How I invented gossiping agent swarms, 2026, https://offthetrack.substack.com/p/how-i-invented-gossiping-agent-swarms
- Minions, 2025, https://arxiv.org/abs/2502.15964
- LLM Cascades with Mixture of Thoughts, 2023, https://arxiv.org/abs/2310.03094
- Shrinking the Generation-Verification Gap (Weaver), 2025, https://arxiv.org/abs/2506.18203
- Division of Labor in a Group of Robots (Labella et al.), 2006, https://iridia.ulb.ac.be/~mdorigo/Published_papers/All_Dorigo_papers/LabDorDen2006acmtaas.pdf
- Adaptive Control in Swarm Robotic Systems (Dai), 2009, https://scholarworks.wmich.edu/hilltopreview/vol3/iss1/7/
- Ant-like task allocation and recruitment in cooperative robots, 2000, https://www.nature.com/articles/35023164