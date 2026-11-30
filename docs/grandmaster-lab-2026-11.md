# Grandmaster lab — can the search be made stronger? (2026-11)

**Short answer.** Faster, yes: the search is 1.39× quicker with identical play
(see [`audit-2026-11-27.md`](audit-2026-11-27.md)), and more search does buy
better moves. Stronger per unit of search: seven ideas were measured at the
level of individual decisions, and six change nothing measurable — including a
corrected belief about what the declarer buried, a large and real error in the
search's picture of the deal, at 16 worlds and at 64. The seventh, a more
cautious rule for overruling the playbook (the *evidence gate*), is a small gain
at no cost: positive in all five runs, +0.07 to +0.12 points per decision
depending on the oracle, with the pooled interval clear of zero under both — and
in a head-to-head match at 16 worlds it beats the ungated search 54.5% to 45.5%
(+4.5 points a hand). At 64 worlds the two are indistinguishable (51.2%), as
expected of a rule whose bar falls with depth. On that evidence — a gain where
the search is shallow, no cost where it is deep — it was **turned on by default
for the Grandmaster tier and ✨ on 2026-11-30** (`GM_FEATURES=none` turns it
off). No
*different* algorithm out-plays Grandmaster; this is Grandmaster, using its own
rollouts more carefully.

The more useful result is about the search itself: it is far noisier than the
repo's documents assume. Run twice on different sampled worlds, a 16-world
Grandmaster search disagrees with itself on 45% of moves, and at that depth it
is not measurably better than playing the playbook's first choice without
searching at all. It earns about half a point per decision by 48 worlds.

This was authorised as a new initiative after the
[2026-07-11 closure](strategy/four-player-bot-exploration-closure-2026-07-11.md),
which ended the previous program with "no candidate proved superior to Enoch-0".
Nothing here reopens that program's slots or seeds; every seed below is new
(`0x11A…`–`0x11F…`, `0xCA11…`). During the measurements no bot's default behaviour changed: every new
mechanism was **off**, behind a per-contestant feature flag. Afterwards, on the
owner's instruction to act on the recommendations, the one that earned it — the
evidence gate — became Grandmaster's default, and ✨ was given its full 3.5 s.
Every "Grandmaster" number below is of the ungated search unless it says
otherwise. (One internal
change is on for everyone and is distribution-neutral: each sampled world now
draws from its own random stream. Fixed-seed outputs differ from earlier builds.)

An independent reviewer was then asked to break this work rather than confirm
it. Several of its findings changed the conclusions; they are folded in below
and listed under [What the review changed](#what-the-review-changed).

## The instrument

Win-rate cannot resolve small effects in this game — the closure document's own
numbers show intervals of ±6 points of level utility at 300 mirrored decks.
`core/examples/gm_lab.rs` adds two measurements with more power, plus a
conventional match mode. They run the search at **fixed work** (a set number of
worlds, a deadline that never binds), so two arms can share a process and
machine load is irrelevant.

* **`calib` — is the belief right?** Compares where hidden cards really are with
  where the sampler puts them, from an honest seat's view, at four points in the
  hand. Reports aggregates (trumps per seat, kitty contents, voids) and one
  direct score: the share of hidden cards a sampled world places with their true
  holder.
* **`regret` — are the decisions better?** Runs two search configurations on the
  same real positions. Where they choose differently, both choices are scored by
  rolling the *true* deal forward (24 playbook rollouts, common random numbers).
  The deal is held fixed, so deal luck cancels. Reported as the mean over deals
  of the per-decision difference, with a bootstrap interval that resamples whole
  deals.
* **`match`** — paired mirrored-deck head-to-head, multi-threaded.

### What the instrument can and cannot see

Three kinds of control bound what a `regret` number means. Read every result
below against them.

| control (Grandmaster shape) | A − B, points per decision | 95% interval | decisions | choices differ |
|---|---|---|---|---|
| perfect information vs honest search, 16 worlds | **+0.945** | [+0.58, +1.31] | 2,004 | 50.2% |
| 48-world search vs the playbook's first choice (no search) | **+0.507** | [+0.18, +0.85] | 2,054 | 43.6% |
| 48 worlds vs 16 worlds | **+0.314** | [+0.09, +0.56] | 2,034 | 29.9% |
| 16-world search vs the playbook's first choice (no search) | +0.128 | [−0.08, +0.34] | 6,784 | 45.4% |
| *the same search twice, different sampled worlds*, 4 worlds | +0.063 | [−0.06, +0.19] | 16,393 | **47.3%** |
| *the same search twice, different sampled worlds*, 16 worlds | −0.120 | [−0.41, +0.19] | 2,079 | **44.7%** |
| *the same search twice, different sampled worlds*, 48 worlds | −0.390 | [−0.73, −0.05] | 1,017 | **37.9%** |

* **The scale.** Perfect information is worth about a point per decision. The
  search itself is worth half a point at 48 worlds and is not distinguishable
  from *no search at all* at 16. An improvement worth having is a few tenths of
  a point; 300 deals resolve about ±0.3 and 2,000 about ±0.1.
* **The search is noisy.** Given a fresh draw of worlds, a 16-world Grandmaster
  search changes its own move in 45% of decisions, and a 48-world one in 38%.
  Any change to *how worlds are sampled* therefore changes about that share of
  moves for no reason, and its real effect has to be found underneath.
* **The intervals are about right, and no better than that.** By symmetry the
  identical-arms rows are exactly zero in truth, yet the 48-world one excludes
  zero. Checked directly on the 2,400-deal run
  (`docs/artifacts/grandmaster-lab-2026-11/interval_coverage.py`): the bootstrap
  half-width matches normal theory, and intervals on random 150- and 300-deal
  sub-samples miss at the nominal 5%; but of 16 disjoint 150-deal chunks 3
  exclude zero where 0.8 are expected, and per-deal differences are heavy-tailed
  (kurtosis 6.6). An interval from a few hundred deals that only just clears
  zero is a reason to run more deals, not a result.
* **The oracle is not neutral.** A choice is scored by rolling the true deal out
  with one fixed policy. Scoring the *same* 941 disagreements between playbook
  rollouts and neutral rollouts gives +0.07 with a playbook oracle and −0.28 with
  a neutral one: each oracle favours the arm that searched with its policy. For
  comparisons that change the rollout policy that is a systematic error of about
  ±0.3. For comparisons that change only the belief or the allocation of work
  (everything else below) both arms share a rollout policy and the bias has no
  preferred direction — but "how good was this move if everyone plays the
  playbook from here" remains a proxy for strength, not strength.
* **The +0.945 is a generous ceiling, and not a like-for-like one.** The
  perfect-information arm is the Omniscient tier's search: besides seeing the
  deal, it considers leads the honest arm filters out, drops throws the real
  hands prove would fail, and takes the best rollout average outright where the
  honest arm blends a fifth of the playbook prior into its choice. It is also
  scored on the very deal it searched. What an honest sampler could reach is a
  *perfect posterior*, which is unmeasured and lower.
* **Sub-group lines have no intervals.** The tool prints leads / follows / teams /
  stages for orientation. Two identical arms produced sub-group means from −1.1
  to +0.2; nothing is concluded from them here.
* Positions come from greedy-playbook self-play, with the kitty buried by the
  Enoch rule unless stated, and the harness has the eventual kitty-holder bid
  first and once. Per-decision values do not add up to a per-hand margin.

## Finding 1 — the search's picture of the declarer is wrong

The determinizer deals the hidden cards uniformly at random, subject to hard
constraints (card counts, voids already shown). So it treats the kitty as eight
random cards and the seat that picked it up as an average hand. Neither is true:
that seat kept what it wanted and buried the rest.

At the opening lead, over 400 deals:

| | reality | uniform belief | with kitty inference |
|---|---|---|---|
| trumps held by the kitty-holder | 11.4 | 7.8 | 10.4 |
| trumps in the kitty | 0.0 | 2.7 | 0.0 |
| side suits the kitty-holder is already void in | 0.79 | 0.01 | 0.66 |
| kitty cards in a suit the kitty-holder holds none of | 4.3 | 0.0 | 3.6 |
| points in the kitty | 19.1 | 15.2 | 18.2 |
| trumps held by each other seat | 8.0 | 8.5 | 8.5 |

The uniform belief has the declarer three and a half trumps light and never
void, when it is in fact void in a side suit in three deals out of four before a
card is played. The error persists all hand, because the kitty's eight positions
are a growing share of the unknown cards: with seven cards left the uniform
sampler still puts 2.9 trumps in the kitty.

**Kitty inference** (`EnochFeatures::KITTY_INFERENCE`,
`determinize::sample_hidden_hands_with_kitty_inference`) models the burial. The
kitty-holder's hand and the kitty are drawn as one pool, the burial rule is
applied to that seat's whole original holding, and the split is kept only if it
is consistent with everything the seat has since played and shown. Which rule to
apply is public — a bot's tier is shown to everyone, and each tier buries
deterministically; a human is modelled with the Enoch rule. It never returns
fewer worlds than the base sampler.

It is an approximation to the posterior, not the posterior, in three ways:

* **It ignores the bidding.** The seat that won the declaration is not an
  average hand even before the kitty. That is the remaining gap in the table:
  10.4 trumps believed against 11.4 real, and half a trump too many for everyone
  else. (Part of the 11.4 is this harness, where the kitty-holder always bids
  first.)
* **Late in the hand the exact test often fails**, and it falls back to pools
  whose kitty positions are merely trump-free (the one fact every burial shares),
  re-split by the rule but not reweighted. Share of sampled worlds that are exact
  draws / approximations / plain fallbacks: 100 / 0 / 0% at 25 cards,
  98 / 2 / 0% at 19, 80 / 17 / 3% at 13, 60 / 29 / 12% at 7.
* **It assumes the right burial rule.** Burying with the *plain* rule
  (Easy/Expert's: no points buried, no suit voided) while the inference assumes
  the Enoch rule keeps the trump facts right, but the inference then believes in
  18 kitty points (real: 0) and 0.65 voids (real: 0.07) — worse than the uniform
  belief on both. For bot opponents the rule is known exactly and this cannot
  happen. For a human it can; a mixture of rules would be the honest model and is
  not built.

Belief accuracy through the hand (share of hidden cards placed with their true
holder; all cards / "power" cards — jokers, trump-rank, aces, kings):

| cards left | uniform | kitty inference | play inference | both |
|---|---|---|---|---|
| 25 | 38.2 / 39.6 | 40.4 / 42.9 | 38.6 / 40.7 | 40.9 / 44.0 |
| 19 | 37.9 / 39.4 | 42.1 / 43.2 | 38.9 / 40.3 | 43.2 / 44.5 |
| 13 | 37.4 / 39.6 | 44.2 / 45.0 | 38.2 / 39.8 | 45.5 / 46.1 |
| 7 | 37.9 / 37.6 | 49.8 / 45.8 | 40.9 / 40.2 | 52.4 / 48.2 |

Even with both, more than half the hidden cards are in the wrong hand.

## Finding 2 — correcting the belief does not improve decisions

| comparison | A − B, points per decision | 95% interval | decisions | choices differ |
|---|---|---|---|---|
| kitty inference vs uniform, 16 worlds | −0.184 | [−0.46, +0.09] | 2,054 | 34.9% |
| kitty inference vs uniform, 16 worlds (confirmation) | +0.032 | [−0.07, +0.12] | 13,696 | 33.4% |
| rule-consistent worlds only vs uniform, 16 worlds | −0.014 | [−0.15, +0.13] | 6,833 | 29.3% |
| kitty + play inference vs uniform, 48 worlds | +0.157 | [−0.18, +0.51] | 2,071 | 41.8% |
| kitty inference (corrected sampler, paired worlds) vs uniform, 64 worlds | +0.144 | [−0.04, +0.33] | 2,724 | 28.4% |
| the same, confirmation on 1,200 further deals | +0.003 | [−0.11, +0.12] | 8,197 | 28.9% |

**At 16 worlds: nothing, and nothing could show.** Three belief corrections,
the largest run resolving ±0.1, all sit on zero. The controls say why: a 16-world
search re-decides 45% of its moves on any fresh draw of worlds, so a better
*distribution* of worlds is buried under the luck of *which* sixteen were drawn.
("Choices differ in 33%" for kitty inference is exactly that: the three positions
in four where the inference applies, times the noise rate.) The first version of
this document read these nulls as "belief accuracy is not the bottleneck". On
their own they do not show that — only that it is not the bottleneck at 16
worlds, where nothing about the worlds can be.

**At 64 worlds: nothing either.** This was the review's open question, so it was
run with the corrected sampler and paired worlds. The first 400 deals came out
at +0.14, not clear of zero, and matched an earlier +0.16 at 48 worlds closely
enough to look like the start of a result. The pre-declared confirmation on
1,200 fresh deals came out at +0.003. Pooled, the corrected sampler at 64 worlds
is +0.05 ± 0.10 (95%): at most half of what tripling the search buys, and
consistent with nothing.

So the original conclusion stands after all, on better evidence than it was
first given: at the depths measured, fixing a three-trump error in the search's
picture of the declarer does not make it choose better moves. The likely reading
is that a decision turns on *which particular cards* a particular opponent holds
— who has the ace, who can beat this — and aggregate structure rarely changes
which of eight candidates comes out on top. The placement table says the same
from the other side: after all the inference, more than half the hidden cards
are still in the wrong hand.

The episode is also the best illustration here of why a few hundred deals are
not enough: two independent runs agreed on +0.15 and it was noise.

## Finding 3 — play-based inference is sound, weak and expensive

`core/src/bot/inference.rs` (`EnochFeatures::PLAY_INFERENCE`) is the technique the
trick-taking literature credits with the largest gains for determinized search:
prefer sampled worlds that explain how the other seats have played. A sampled
world plus the public history fixes every seat's hand at every earlier moment, so
the history can be replayed inside the world; at each past decision the playbook
ranks that seat's options as *it* would have seen them, and the world is scored
by how highly the plays actually made were ranked. Worlds are then drawn by
batch importance resampling (sample a few, keep one in proportion to its score).

Two things it established:

* **Most of the worlds the base sampler produces mid-hand are impossible.**
  Replaying the history through the rules engine rejects them: an observed
  follow would have been illegal with those cards, or an observed lead would
  have been cut down as a failed throw. Over 400 deals the share of uniformly
  sampled worlds ruled out this way is 2% at the opening, **60% with 19 cards
  left, 62% with 13, and 47% with 7**. This part needs no model of the opponent.
  The base sampler enforces card counts and shown voids, but not what a follow
  implies about pairs and tractors, nor what a successful throw implies about
  everyone else's cards. The July program's `compound-follow` and
  `failed-throw-witness` flags close the same gap by a different route (1.4%,
  1.3% and 0.6% impossible) — and, per the table in Finding 2, playing only in
  possible worlds changes nothing measurable at 16 worlds.
* **The belief barely moves.** At a batch of 4 the placement score rises by one
  to three points over uniform; at a batch of 64 — far too slow to use, and
  measured on only 60 deals — by up to four mid-hand and nine at the end.
  Discarding only the impossible worlds, with no model of the opponent, moves it
  by under one point. The playbook's top choice is the same for most holdings,
  so most plays say little.

The true deal must never be ruled out. For two-deck play that holds
(`the_true_deal_is_never_ruled_out`). The review found a case where it did not:
with three or more decks the same lead can be *read* more than one way (AAAKK as
a triple and a pair, or as a tractor and a single), the readings can have
different winners, and the replay used the engine's default reading rather than
the one the leader chose. Leads are now replayed under their recorded reading
(`the_true_deal_is_not_ruled_out_by_a_lead_read_differently_from_the_default`).

Its cost is a full replay per candidate world: roughly a fifth of a world's
simulation cost mid-hand and most of it late, multiplied by the batch.

## Finding 4 — changes at the root

| comparison (16 worlds unless stated) | A − B, points per decision | 95% interval | decisions | choices differ |
|---|---|---|---|---|
| playbook rollouts vs neutral rollouts, playbook oracle | +0.074 | [−0.25, +0.40] | 2,036 | 46.2% |
| the same choices, neutral oracle | −0.281 | [−0.63, +0.06] | 2,036 | 46.2% |
| 12 root candidates vs 8 (1.5× the work) | +0.022 | [−0.09, +0.14] | 2,032 | 5.5% |
| sequential halving vs flat allocation, equal work | +0.019 | [−0.07, +0.10] | 13,655 | 20.9% |
| evidence gate (1 standard error) vs prior blend | +0.093 | [−0.06, +0.24] | 4,088 | 21.3% |
| evidence gate (2 standard errors) vs prior blend | +0.041 | [−0.18, +0.27] | 4,088 | 37.3% |
| evidence gate (1 standard error) vs prior blend, 48 worlds | +0.094 | [−0.12, +0.30] | 1,377 | 19.2% |
| evidence gate (1 standard error), confirmation, playbook oracle | **+0.130** | [+0.02, +0.24] | 10,258 | 22.6% |
| the same choices, neutral oracle | +0.095 | [−0.02, +0.21] | 10,258 | 22.6% |
| evidence gate (1 standard error), replication on 3,000 fresh deals, neutral oracle | +0.066 | [−0.01, +0.14] | 20,509 | 22.7% |

* **Rollout policy:** no evidence either way; the answer flips with the oracle,
  which is the instrument's limit, not a finding about the policy.
* **A wider root does nothing.** Candidates nine to twelve almost never win.
* **Sequential halving** (`EnochFeatures::SEQUENTIAL_HALVING`) spends the same
  rollouts on a shrinking field — all eight candidates for six worlds, the best
  four for ten more, the best two for twenty more — so the finalists are compared
  over 36 worlds instead of 16. Both arms see identical worlds until the first
  elimination, so this comparison was paired from the start, and it is the
  tightest null here: at most a third of what tripling the worlds buys. Putting
  the work where the contest is does not substitute for more work.
* **Evidence gate** (`EnochFeatures::EVIDENCE_GATE`). The search's final choice
  blends a fixed fifth of the playbook prior into the rollout averages, whether
  those averages come from 16 worlds or 400. The gate instead keeps the
  playbook's first choice unless another candidate beats it *on the same worlds*
  by more than a set number of standard errors — evidence in proportion to the
  noise actually observed. Both arms run identical rollouts and differ only in
  the last line, so this is the most tightly paired comparison here. At one
  standard error it comes out +0.09 at both 16 and 48 worlds, neither clear of
  zero; at two it is indistinguishable from the blend. A positive estimate is
  what the playbook oracle would produce for *any* rule that plays the playbook's
  move more often (it scored the 16-world search +0.13 over the playbook where
  the neutral oracle scored it +0.33), so it was confirmed under both oracles on
  the same 1,500 deals, and then replicated on 3,000 fresh deals under the
  oracle that should penalise it. Five runs, two depths, two oracles, every
  estimate between +0.07 and +0.13. Pooled over independent deals it is
  +0.12 ± 0.09 under the playbook oracle and +0.08 ± 0.06 under the neutral one
  (95%); where the two rules disagree the gate's move scores higher in 53% of
  cases (2,088 to 1,825 in the replication). After the kitty-inference episode
  that pattern — the same sign and size on every fresh set of deals — is the
  standard, and this is the one change here that meets it: roughly **a tenth of
  a point per decision, a third of what tripling the search buys, for no extra
  work**.

  The regret oracle is a proxy, so the gate was then played head to head against
  the ungated search — 300 mirrored decks, both orientations, 16 worlds, fixed
  work (`match_gate_vs_gm_w16.txt`):

  | gated vs ungated Grandmaster | 16 worlds, 300 decks | 64 worlds, 200 decks |
  |---|---|---|
  | win rate | **54.5%** (95%: 51.5–57.5) | 51.2% (95%: 48.0–54.8) |
  | point margin per hand | **+4.5** (95%: +2.2 to +6.9) | +0.5 (95%: −2.4 to +3.4) |
  | level utility per hand | +0.117 (95%: +0.050 to +0.182) | +0.025 (95%: −0.055 to +0.107) |

  At 16 worlds that is what +0.1 per decision predicts (about 25 decisions a
  hand for each of two partners), and it is the first head-to-head result in
  this repository's search experiments whose interval excludes zero. At 64
  worlds the effect is no longer detectable: the gate's bar falls as worlds
  accumulate, so with enough of them it converges on the old rule. The gate is
  therefore a gain where the search is shallow — ✨, a loaded server, the
  time-starved opening leads — and neutral where it is deep. It changes
  Grandmaster's character (it overrules the playbook less often at low depth)
  and is now its default.

## What the review changed

The reviewer's findings on the experiments, and what was done about each:

* *The two regret arms were not paired, and "choices differ in 33%" was the
  search's own noise.* Correct. The comment claiming the arms shared a rollout
  stream was wrong: the kitty-inference sampler draws a different number of
  random numbers, so the streams diverged from the first world. Each world now
  forks its own stream, the noise floor is measured directly (the control rows
  above), and the conclusion drawn from the 16-world nulls is narrowed
  accordingly.
* *"Kitty inference draws from the right posterior" was false three ways.*
  Correct. One was a sampler bias and is fixed (shown voids were enforced before
  hand and kitty were re-split, so a declarer who had buried a whole suit was
  under-weighted); one is reduced (four times as many exact attempts; the shares
  are now reported); one stands and is stated (bidding).
* *Play inference could rule out the true deal.* Correct; fixed (Finding 3).
* *The +0.945 "ceiling" was described as the same search with the true deal, and
  used as the headroom available to an honest sampler.* Both corrected above.
* *"Speed is the one lever that demonstrably works" and "1.39× ≈ +0.1" were
  extrapolations.* Correct: the 16→48 world result does not say what 1.39× buys
  at production world counts, and the repo's own record is that Grandmaster's 3×
  budget only ties Enoch. Withdrawn; see the conclusions.
* *Provenance.* The calibration outputs were not committed, and the regret
  outputs came from builds older than the commit. Every calibration was re-run on
  the final build and is committed; `docs/artifacts/grandmaster-lab-2026-11/README.md`
  says which build produced each file.

It tried and failed to break: the sign convention, the oracle's units, the
deal-clustered bootstrap, the calibration tallies, the honesty of both samplers,
and card conservation in every sampled world.

## What this rules in and out

* **More search is the one lever that is established**, and only in the range
  measured: no search → 16 worlds → 48 worlds is worth roughly +0.1, then +0.3.
  What the audit's 1.39× speed-up buys at production depth (about 30 worlds on an
  opening lead for ✨, about 90 for a Grandmaster bot, the 400 cap late in the
  hand) was not measured, and returns must diminish. There is more speed to
  have: the profile is now dominated by allocation and hashing, which a dense
  card-indexed representation would remove.
* **Low-depth search is noise around the playbook.** Any decision made on a
  couple of dozen worlds — the ✨ advisor's opening leads, anything on a loaded
  machine — is close to a coin-flip among the playbook's top candidates. That
  argued for giving ✨ the 3.5 s it is allowed, which it now gets by default, and
  for the evidence gate; it still argues against reading much into any single
  suggestion.
* **Where the work goes at the root does not matter**: a wider candidate list
  and sequential halving are both clean nulls.
* **How the root's answer is used does.** The evidence gate is the one measured
  improvement to Grandmaster: about +0.1 per decision on every fresh set of
  deals and under both oracles, 54.5% of hands head to head at 16 worlds, and no
  detectable difference at 64. It is now the default for the Grandmaster tier and ✨ (`GM_FEATURES=none` restores
  the old rule). The cost is one of character, not strength: at low depth it
  makes Grandmaster play the playbook's move more often, which narrows the
  "different style from Enoch" the tier is advertised with. It matters most
  where the worlds are fewest, which is ✨.
* **Belief accuracy at the level of aggregates is not the bottleneck** — not at
  16 worlds, where it could not be, and not at 64, where it could. Further work
  on *where the trumps are* is unlikely to pay.
* **The +0.95 between honest and perfect-information play is not headroom an
  honest search can claim.** How much of it a perfect posterior would recover is
  unknown. Reaching for it means a sampler that can actually move through the
  posterior — MCMC over card swaps with an incremental likelihood — rather than
  resampling a handful of draws, and Finding 3 says the playbook's choices carry
  little information to sample from.
* **Nothing here out-plays Grandmaster.** The honest tiers still share one
  heuristic space; a different algorithm would need a different source of
  knowledge, and the July program's learned-value attempts were adverse.

## Reproducing

```bash
# belief
cargo run --release --example gm_lab -- calib 400 0xCA11B 6
cargo run --release --example gm_lab -- calib 400 0xCA11B 6 kitty-inference
cargo run --release --example gm_lab -- calib 400 0xCA11B 6 play-inference
GM_LAB_KITTY=easy cargo run --release --example gm_lab -- calib 300 0xCA11C 6 kitty-inference
# controls
cargo run --release --example gm_lab -- regret 300 0x11A3000 omni:w=16 gm:w=16
cargo run --release --example gm_lab -- regret 300 0x11A5000 gm:w=48 gm:w=16
cargo run --release --example gm_lab -- regret 1000 0x1200000 gm:w=16 gm:w=0
cargo run --release --example gm_lab -- regret 300 0x11D0000 gm:w=16,s=1 gm:w=16
GM_LAB_DUMP=aa.csv cargo run --release --example gm_lab -- regret 2400 0x11E0000 gm:w=4,s=1 gm:w=4
python3 docs/artifacts/grandmaster-lab-2026-11/interval_coverage.py aa.csv 150
# candidates
cargo run --release --example gm_lab -- regret 400 0x11F0000 gm:w=64,f=kitty-inference gm:w=64
cargo run --release --example gm_lab -- regret 2000 0x11C0000 gm:w=16,f=sequential-halving gm:w=16
cargo run --release --example gm_lab -- regret 1500 0x1220000 gm:w=16,f=evidence-gate gm:w=16
GM_LAB_ORACLE=heuristic cargo run --release --example gm_lab -- regret 3000 0x1240000 gm:w=16,f=evidence-gate gm:w=16
cargo run --release --example gm_lab -- regret 1200 0x1230000 gm:w=64,f=kitty-inference gm:w=64
cargo run --release --example gm_lab -- match 300 0x1250000 gm:w=16,f=evidence-gate gm:w=16
cargo run --release --example gm_lab -- regret 1000 0x11A8000 gm:w=16,f=compound-follow+failed-throw-witness gm:w=16
```

Results are not byte-reproducible (hash-map iteration order leaks into
tie-breaks, and the per-world random streams changed during this work); compare
intervals. A 2,000-deal 16-world run takes about 40 minutes on four cores.

## Sources

Reading was limited to search-result summaries; the papers themselves could not
be fetched from this environment, so no formula or number is quoted from them.

* Buro, Long, Furtak, Sturtevant — *Improving State Evaluation, Inference, and
  Search in Trick-Based Card Games* (IJCAI 2009).
* Rebstock, Solinas, Buro, Sturtevant — *Policy Based Inference in Trick-Taking
  Card Games* (CoG 2019, arXiv:1905.10911).
* Solinas, Rebstock, Buro — *Improving Search with Supervised Learning in
  Trick-Based Card Games* (AAAI 2019, arXiv:1903.09604).
* Cazenave, Ventos — *The αμ Search Algorithm for the Game of Bridge*
  (arXiv:1911.07960); Arjonilla, Saffidine — *Perfect Information Monte Carlo
  with Postponing Reasoning* (arXiv:2408.02380). Both address strategy fusion in
  searches that solve each sampled world with perfect information; this search
  rolls worlds out with an honest policy instead, so the problem they fix is
  largely absent here.
* Sagers, Winands, Soemers — *Anytime Sequential Halving in Monte-Carlo Tree
  Search* (arXiv:2411.07171). The July program tried root allocation by racing
  (`paired-racing-v1`/`v2`) and measured it by win-rate only; Finding 4 measures
  the plain version at the decision level.
* Shan — *ShengJi+: Playing Tractor with Deep Reinforcement Learning* (UC
  Berkeley EECS-2023-127).
