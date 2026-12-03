# Audit summary — November 2026

Everything that changed across the two audits and the follow-up that implemented
their recommendations. Branch `claude/friendly-gauss-neythl`, 28 commits on top
of `21aa754`. Not merged, not deployed.

Detail lives in two documents:

* [`audit-2026-11-27.md`](audit-2026-11-27.md) — bugs, performance, what was
  fixed afterwards, what is still open.
* [`grandmaster-lab-2026-11.md`](grandmaster-lab-2026-11.md) — the search
  experiments, with raw outputs in
  [`artifacts/grandmaster-lab-2026-11/`](artifacts/grandmaster-lab-2026-11/).

## Bots

* **Search speed.** 1.39× faster per rollout, with identical candidate sets
  (a differential test enforces that).
* **✨ suggestion.** Confirmed to run the Grandmaster search — same function and
  configuration as a seated Grandmaster bot, differing only in time — and a test
  now pins it. Its budget is 3.5 s (was 2.2 s).
* **Evidence gate, on by default for Grandmaster and ✨.** The search keeps the
  playbook's first choice unless another move beats it, on the same sampled
  worlds, by more than one standard error. `GM_FEATURES=none` turns it off.

  | gated vs old rule, head to head | 16 worlds (300 decks) | 64 worlds (200 decks) |
  |---|---|---|
  | win rate | 54.5% (95% CI 51.5–57.5) | 51.2% (48.0–54.8) |
  | points per hand | +4.5 (+2.2 to +6.9) | +0.5 (−2.4 to +3.4) |

  It helps where the search is shallow (✨, opening leads, a loaded server) and
  makes no detectable difference where it is deep.
* **Bidding.**
  * An Enoch/Grandmaster counter-bid no longer wedges the hand in the draw phase.
  * A pinned bot landlord waits for humans who can still declare before
    revealing the bottom.
  * A human can no longer end the bidding ahead of a bot bid that is already due.
* **Reset.** A bot confirms a reset only when no other human is seated or
  connected.

## Server

* A game, or a lobby with bots seated, survives its last socket closing —
  including between hands. An empty lobby is still discarded.
* Joining under a bot's name no longer takes over its seat.
* `/api/rpc` and the scoring settings can no longer be used to exhaust memory or
  pin a core. Seat caps apply to add-bot actions.
* Joins and disconnects no longer discard an in-flight bot search.
* The ✨ cooldown is per seat, so reconnecting does not reset it.
* A socket that stops reading is closed instead of queuing every broadcast.
* The state dump is written atomically, and one undecodable room no longer
  aborts the restore.
* States are published in the order they were written.
* Smaller fixes: a kitty-size crash, "hide played cards" blanking the live
  trick, landlord-only start with a bot landlord, duplicate seats on reorder,
  join refusals that clients without wasm could not read.

## Client

* Only one live socket at a time. Frames arriving back-to-back no longer
  overwrite each other.
* The lost-connection watchdog no longer trips during a ✨ request. Toasts and
  confetti dismiss on time.
* Reconnect backoff, `send` on a socket that is not open, and a stalled decode
  queue are fixed.
* Chinese mode is Chinese: lobby, settings, statistics, chat, and the whole game
  log (rendered client-side, falling back to the server's English line when a
  name cannot be resolved). English mode is unchanged.
* Small fixes: kick for the first player, the auto-draw toggle, the score legend.

## What the experiments found

A new tool, `core/examples/gm_lab.rs`, scores two search configurations on the
same positions against the true deal.

* A 16-world search changes its own move 45% of the time when re-run on
  different sampled worlds, and is not measurably better than playing the
  playbook's first choice with no search. 48 worlds is worth about +0.5 points
  per decision.
* The search's belief about the declarer is badly wrong (about 3.5 trumps too
  few; 2.7 trumps placed in a kitty that holds none). Correcting it changed
  nothing measurable, at 16 worlds or at 64.
* A wider candidate list, sequential halving and rule-consistent sampling all
  measured as no gain.
* Nothing other than the evidence gate improved Grandmaster, and no different
  algorithm out-played it.

An independent reviewer was asked to break both passes. It found five real
defects, two of them regressions from the first pass's own fixes; all are fixed.
It also showed several first-draft experimental claims were overstated, and the
write-up was corrected.

## Things to know before deploying

* Opening an invitation link no longer joins by itself, even with a remembered
  name; the join form is pre-filled. Only a seat the server confirmed is
  rejoined automatically.
* The evidence gate makes Grandmaster follow the playbook more often at low
  depth, which narrows its difference from Enoch.
* Fixed-seed bot outputs differ from earlier builds (each sampled world now has
  its own random stream). Play is statistically the same apart from the gate.
* Adding a server log message now needs a Chinese template in
  `frontend/src/gameLog.ts`; a test fails otherwise.
* One English string changed: the crash fallback reads "occurred", not "occured".
* A redeploy resets in-memory rooms, as before.

## Not done

* Tables of five or more, and Finding Friends specifics — out of scope by the
  owner's decision.
* A dense card representation for further search speed — a larger refactor.
* A few items left deliberately: minor room-retention edge cases, the watchdog's
  "please refresh" false alarm, a missing space in one English scoring log line.
  See §4b of the audit write-up.
* "No bid-takeback button" was reported but is not real; the control exists.

## Verification on the final tree

Rust: core 227 tests, backend 30 unit and 9 end-to-end (including the
hidden-card-leak gate), storage, mechanics, the baseline strength gate, clippy,
and the deny-warnings server build. Frontend: lint clean, 111 tests.
