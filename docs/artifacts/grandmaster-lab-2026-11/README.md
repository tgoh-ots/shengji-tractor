# Raw outputs for `docs/grandmaster-lab-2026-11.md`

Verbatim `gm_lab` output. The first line of each file is the command's own
header (mode, deals, seed, arms). Two builds produced them:

**Final build** (paired per-world random streams, corrected kitty-inference
sampler, the committed tool's output format):

| file | what |
|---|---|
| `calib_uniform.txt` | belief of the base sampler, 400 deals |
| `calib_kitty_inference.txt` | with kitty inference (reports exact / approximate / not-applied shares) |
| `calib_play_inference.txt` | with play inference, batch 4 |
| `calib_kitty_and_play_inference.txt` | both |
| `calib_rule_consistent.txt` | `compound-follow` + `failed-throw-witness` |
| `calib_kitty_inference_wrong_model.txt` | kitty buried by the plain rule, inference assuming the Enoch rule (`GM_LAB_KITTY=easy`) |
| `calib_play_inference_batch64.txt` | `SHENGJI_PI_BATCH=64`, 60 deals |
| `calib_play_inference_consistency_only.txt` | `SHENGJI_PI_DECAY=1.0`: impossible worlds discarded, no opponent model |
| `regret_noise_w4.txt`, `regret_noise_w4_per_deal.csv` | identical arms, different sampled worlds, 2,400 deals; the per-deal sums behind the interval-coverage check (`python3 interval_coverage.py regret_noise_w4_per_deal.csv 150`) |
| `regret_w16_vs_prior.txt`, `regret_w48_vs_prior.txt` | the search vs the playbook's first choice with no search (`gm:w=0`) |
| `regret_w16_vs_prior_oracle_heuristic.txt` | the same at 16 worlds, scored by the neutral oracle |
| `regret_gate1_vs_gm_w16.txt`, `regret_gate2_vs_gm_w16.txt`, `regret_gate1_vs_gm_w48.txt` | evidence gate at 1 and 2 standard errors (`SHENGJI_GATE_SIGMAS`) vs the prior blend |
| `regret_gate1_vs_gm_w16_big.txt`, `regret_gate1_vs_gm_w16_oracle_heuristic.txt` | the 1,500-deal confirmation, the same choices scored by each oracle |
| `regret_gate1_vs_gm_w16_replication_oracle_heuristic.txt` | replication on 3,000 fresh deals, neutral oracle |
| `match_gate_vs_gm_w16.txt`, `match_gate_vs_gm_w64.txt` | head-to-head: gated vs ungated Grandmaster on mirrored decks |
| `regret_ki2_vs_gm_w64.txt`, `regret_ki2_vs_gm_w64_confirm.txt` | corrected kitty inference vs uniform at 64 worlds: first 400 deals, then the 1,200-deal confirmation |

**Earlier builds** (one shared random stream per decision, so two arms that
sample worlds differently were NOT paired; kitty inference as first written;
some headers print `oracle_rollouts=24` where the committed tool prints
`oracle=EnochHeuristicx24`):

| file | what |
|---|---|
| `regret_omni_vs_gm_w16.txt` | perfect information vs honest search |
| `regret_w48_vs_w16.txt` | 48 worlds vs 16 |
| `regret_noise_w16.txt`, `regret_noise_w48.txt` | identical arms, different sampled worlds |
| `regret_ki_vs_gm_w16.txt`, `regret_ki_vs_gm_w16_big.txt` | kitty inference (first version) vs uniform |
| `regret_kipi_vs_gm_w48.txt` | kitty + play inference vs uniform, 48 worlds |
| `regret_hard_vs_gm_w16.txt` | rule-consistent worlds only vs uniform |
| `regret_rpenoch_vs_gm_oracle_enoch.txt`, `…_oracle_heuristic.txt` | playbook vs neutral rollouts, scored by each oracle |
| `regret_c12_vs_c8.txt` | 12 root candidates vs 8 |
| `regret_halving_vs_gm_w16.txt` | sequential halving vs flat allocation (both arms sample identically, so this one was paired in either build) |

The sub-group lines at the end of each regret file carry no intervals and were
not used for any conclusion.
