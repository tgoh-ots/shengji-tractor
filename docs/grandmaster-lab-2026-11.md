# Grandmaster lab — can the search be made stronger? (2026-11)

**Short answer.** Faster, yes: the search is 1.39× quicker with identical play
(see [`audit-2026-11-27.md`](audit-2026-11-27.md)). Stronger per unit of search,
no — not by anything tried here. The search's *belief* about hidden cards turned
out to be badly wrong in a specific, fixable way, and fixing it made **no
measurable difference to its decisions**. That is a real result, measured to
±0.1 points per decision against a +0.95 ceiling, and it narrows where the
remaining strength can be.

This was authorised as a new initiative after the
[2026-07-11 closure](strategy/four-player-bot-exploration-closure-2026-07-11.md),
which ended the previous program with "no candidate proved superior to Enoch-0".
Nothing here reopens that program's slots or seeds; every seed below is new
(`0x11A…`, `0xCA11…`). Nothing here claims superiority over Enoch or Grandmaster,
and no bot's default behaviour changed: both new mechanisms ship **off**, behind
per-contestant feature flags.

## The instrument

Win-rate cannot resolve small effects in this game — the closure document's own
numbers show intervals of ±6 points of level utility at 300 mirrored decks.
`core/examples/gm_lab.rs` adds two measurements with far more power, plus a
conventional match mode. All run the search at **fixed work** (a set number of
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
  The deal is held fixed, so deal luck cancels exactly. Reported as points per
  decision with a bootstrap interval that resamples whole deals.
* **`match`** — paired mirrored-deck head-to-head, multi-threaded.

Two yardsticks calibrate `regret`, so a null there means something:

| comparison (Grandmaster shape) | A − B, points per decision | 95% interval | decisions |
|---|---|---|---|
| perfect information vs honest search, 16 worlds | **+0.945** | [+0.58, +1.31] | 2,004 |
| 48 worlds vs 16 worlds | **+0.314** | [+0.09, +0.56] | 2,034 |

The first is an upper bound on what *any* improvement to the belief could be
worth: the same search, handed the true deal. It is worth most on leads (+2.4)
and least on follows (+0.5). The second shows the instrument sees an *honest*
improvement too: tripling the search is worth a third of that ceiling. (On a
logarithmic scale that puts the audit's 1.39× speed-up at very roughly +0.1.)

Caveats on the instrument, stated once:

* The oracle scores a choice by playbook rollouts of the true deal. It measures
  "how good was this move if everyone plays the playbook from here", which is a
  proxy for strength, not strength. The perfect-information arm is selected by
  nearly the same criterion it is scored on, so +0.945 is a generous ceiling.
* Positions come from greedy-playbook self-play, with the kitty buried by the
  Enoch rule unless stated.
* Per-decision values do not add up to a per-hand margin: a hand's decisions are
  not independent, and later ones can recover earlier ones.

## Finding 1 — the search's picture of the declarer is wrong

The determinizer deals the hidden cards uniformly at random, subject to hard
constraints (card counts, voids already shown). So it treats the kitty as eight
random cards and the seat that picked it up as an average hand. Neither is true:
that seat kept what it wanted and buried the rest.

At the opening lead, over 400 deals:

| | reality | uniform belief | with kitty inference |
|---|---|---|---|
| trumps held by the kitty-holder | 11.4 | 8.3 | 10.4 |
| trumps in the kitty | 0.0 | 2.7 | 0.0 |
| side suits the kitty-holder is already void in | 0.79 | 0.00 | 0.68 |
| points in the kitty | 19.1 | 14.8 | 18.0 |
| trumps held by each other seat | 8.0 | 8.3 | 8.5 |

The uniform belief has the declarer three trumps light and never void, when it
is in fact void in a side suit in three deals out of four before a card is
played. The error persists all hand, because the kitty's eight positions are a
growing share of the unknown cards: with seven cards left the uniform sampler
still puts 2.5 trumps in the kitty.

**Kitty inference** (`EnochFeatures::KITTY_INFERENCE`,
`determinize::sample_hidden_hands_with_kitty_inference`) draws from the right
posterior instead. The kitty-holder's original 33 cards *were* a uniform draw,
so: sample its still-hidden cards uniformly, apply the burial rule to the full
33, and keep the split only if it is consistent with the cards that seat has
since played. Which rule to apply is public — a bot's tier is shown to everyone,
and each tier buries deterministically; a human is modelled with the Enoch rule.
Late in the hand almost no uniform sample survives that test, so it falls back to
worlds whose kitty is merely trump-free (the one fact every burial shares) and
re-splits those. It never returns fewer worlds than the base sampler.

Belief accuracy through the hand (share of hidden cards placed with their true
holder; all cards / "power" cards — jokers, trump-rank, aces, kings):

| cards left | uniform | kitty inference | play inference | both |
|---|---|---|---|---|
| 25 | 38.2 / 39.5 | 40.2 / 42.4 | 38.7 / 40.4 | 40.7 / 43.6 |
| 19 | 37.9 / 39.1 | 41.6 / 42.7 | 38.9 / 39.8 | 42.3 / 43.5 |
| 13 | 37.4 / 39.4 | 43.6 / 45.5 | 38.5 / 40.0 | 44.6 / 46.8 |
| 7 | 37.8 / 37.3 | 48.0 / 45.6 | 40.6 / 40.2 | 50.7 / 48.1 |

**When the model of the opponent is wrong.** Burying with the *plain* rule
(Easy/Expert's: no points buried, no suit voided) while the inference assumes
the Enoch rule: the trump facts stay right (kitty trumps 0.0, kitty-holder trumps
10.4 vs 11.2 real), but the inference now believes in 18 kitty points (real: 0)
and 0.66 voids (real: 0.07) — worse than the uniform belief on both. For bot
opponents the rule is known exactly and this cannot happen. For a human it can,
and a mixture of rules would be the honest model; that is not built.

## Finding 2 — the better belief does not improve decisions

| comparison | A − B, points per decision | 95% interval | decisions | differed |
|---|---|---|---|---|
| kitty inference vs uniform, 16 worlds | −0.184 | [−0.459, +0.090] | 2,054 | 34.9% |
| kitty inference vs uniform, 16 worlds (confirmation) | **+0.032** | [−0.065, +0.124] | 13,696 | 33.4% |
| kitty + play inference vs uniform, 48 worlds | +0.157 | [−0.183, +0.505] | 2,071 | 41.8% |
| kitty + play inference vs uniform, 16 worlds (confirmation) | PENDING_KIPI16 | PENDING_KIPI16_CI | PENDING_KIPI16_N | PENDING_KIPI16_DIFF |
| rule-consistent worlds only vs uniform, 16 worlds | PENDING_HARD | PENDING_HARD_CI | PENDING_HARD_N | PENDING_HARD_DIFF |

The first run looked mildly negative; seven times the data shows it was noise.
Kitty inference is worth between −0.07 and +0.12 points per decision — at most an
eighth of what perfect information is worth, and consistent with nothing. No
subgroup (leads, follows, either team, any stage of the hand) departs from zero.

Why a large correction to the belief buys nothing is not established. The most
likely reading: what a decision turns on is *which particular cards* a particular
opponent holds — who has the ace, who can beat this — and aggregate structure,
even a three-trump error about one seat, rarely changes which of eight candidate
moves comes out on top. The placement table says the same thing from the other
side: after all the inference, six hidden cards in ten are still in the wrong
hand.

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
  left, 62% with 13, and 47% with 7**. The true deal is never rejected
  (`the_true_deal_is_never_ruled_out`), and this part needs no model of the
  opponent. The base sampler enforces card counts and shown voids, but not what
  a follow implies about pairs and tractors, nor what a successful throw implies
  about everyone else's cards. (The July program's `compound-follow` and
  `failed-throw-witness` flags address the same gap by a different route; see
  the last row of the table in Finding 2.)
* **The belief barely moves.** At a batch of 4 the placement score rises by one
  to three points; at a batch of 64 — far too slow to use — by three to eight.
  Discarding only the impossible worlds moves it by under one point. The
  playbook's top choice is the same for most holdings, so most plays say little.

Its cost is a full replay per candidate world: roughly a fifth of a world's
simulation cost mid-hand and most of it late, multiplied by the batch.

## What this rules in and out

* **Speed is the one lever that demonstrably works**, and there is more of it:
  the profile is now dominated by allocation and hashing, which a dense
  card-indexed representation would remove.
* **Belief accuracy at the level of aggregates is not the bottleneck.** Further
  work on *where the trumps are* is unlikely to pay.
* **The remaining headroom (+0.95 per decision) is in specific card locations.**
  Getting at it needs a sampler that can actually reach the posterior — MCMC over
  card swaps with an incremental likelihood (each seat's likelihood depends only
  on its own hand, so a swap between two seats re-scores only those two) — rather
  than resampling a handful of uniform draws. That is a larger project than this
  one, and its payoff is bounded by how informative the playbook's choices are,
  which Finding 3 suggests is "not very".
* **Nothing here out-plays Grandmaster.** The honest tiers still share one
  heuristic space.

## Reproducing

```bash
cargo run --release --example gm_lab -- calib 400 0xCA11B 6
cargo run --release --example gm_lab -- calib 400 0xCA11B 6 kitty-inference
GM_LAB_KITTY=easy cargo run --release --example gm_lab -- calib 300 0xCA11C 6 kitty-inference
cargo run --release --example gm_lab -- regret 300 0x11A3000 omni:w=16 gm:w=16
cargo run --release --example gm_lab -- regret 2000 0x11A1000 gm:w=16,f=kitty-inference gm:w=16
cargo run --release --example gm_lab -- regret 300 0x11A5000 gm:w=48 gm:w=16
cargo run --release --example gm_lab -- regret 300 0x11A6000 gm:w=48,f=kitty-inference+play-inference gm:w=48
```

Results are not byte-reproducible (hash-map iteration order leaks into
tie-breaks); compare intervals. The 2,000-deal run takes about 40 minutes on four
cores.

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
  Search* (arXiv:2411.07171). Root allocation by racing was already tried and
  rejected in the July program (`paired-racing-v1`/`v2`).
* Shan — *ShengJi+: Playing Tractor with Deep Reinforcement Learning* (UC
  Berkeley EECS-2023-127).
