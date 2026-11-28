//! Fixed-WORK micro-benchmark for the determinized search hot path.
//!
//! Every strength benchmark in this directory is time-boxed, so it cannot tell
//! you how fast the search itself is: a slower rollout just completes fewer
//! worlds inside the same budget. This one inverts that. It captures real
//! mid-hand positions from seeded deals, then runs the search on each with a
//! FIXED number of worlds/candidates and a deadline far enough away that it
//! never binds, and reports wall time per rollout.
//!
//! That makes it the right tool for two jobs:
//!
//!   * measuring a performance change (run before and after; the work is
//!     identical, so the ratio of the times is the speed-up), and
//!   * profiling (`valgrind --tool=callgrind` on a small run).
//!
//! Usage:
//!   cargo run --release --example search_bench -- [deals] [worlds] [mode] [seed]
//!
//! `mode` is `gm` (Grandmaster shape: playbook prior, plain-heuristic full-hand
//! rollouts, 8 candidates), `enoch` (playbook prior + playbook 12-trick
//! rollouts, 6 candidates) or `expert` (net prior, heuristic 12-trick rollouts).

use std::env;
use std::time::{Duration, Instant};

use rand::rngs::StdRng;
use rand::SeedableRng;

use shengji_core::bot::enoch::EnochFeatures;
use shengji_core::bot::harness::{
    play_one_hand_with_config_audited, HarnessConfig, PlayBrain, Seat,
};
use shengji_core::bot::search::{search_play_with_report, Policy, SearchConfig};
use shengji_core::bot::BotDifficulty;
use shengji_core::game_state::play_phase::PlayPhase;
use shengji_core::game_state::GameState;
use shengji_mechanics::types::PlayerID;

/// Hand sizes (cards left in the actor's hand) at which a position is captured:
/// the opening lead, then roughly every quarter of the hand.
const CAPTURE_AT: [usize; 4] = [25, 19, 13, 7];

fn capture_positions(deals: usize, seed: u64) -> Vec<(PlayPhase, PlayerID, usize)> {
    let seat = Seat {
        play: PlayBrain::EnochGreedy,
        bid: BotDifficulty::Enoch,
        kitty: BotDifficulty::Enoch,
    };
    let seats = [seat; 4];
    let mut positions = Vec::new();
    for deal in 0..deals {
        let mut rng = StdRng::seed_from_u64(seed.wrapping_add(deal as u64));
        let mut wanted = CAPTURE_AT.to_vec();
        play_one_hand_with_config_audited(
            &seats,
            &HarnessConfig::default(),
            &mut rng,
            &mut |state, actor, _| {
                let size = state
                    .hands()
                    .get(actor)
                    .map(|hand| hand.values().sum::<usize>())
                    .unwrap_or(0);
                // Capture leads only: a lead has the widest candidate set, so it
                // is the costliest (and most budget-starved) kind of decision.
                if state.trick().played_cards().is_empty() {
                    if let Some(index) = wanted.iter().position(|&want| want == size) {
                        wanted.remove(index);
                        if let GameState::Play(view) =
                            GameState::Play(state.clone()).for_player(actor)
                        {
                            positions.push((view, actor, size));
                        }
                    }
                }
            },
        );
    }
    positions
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let deals: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(4);
    let worlds: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(16);
    let mode = args.get(3).map(String::as_str).unwrap_or("gm");
    let seed: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0xBE7C);

    let (policy, rollout_policy, rollout_tricks, max_candidates) = match mode {
        "gm" => (Policy::EnochHeuristic, Policy::Heuristic, usize::MAX, 8),
        "enoch" => (Policy::EnochHeuristic, Policy::EnochHeuristic, 12, 6),
        "expert" => (Policy::Net, Policy::Heuristic, 12, 6),
        other => panic!("unknown mode {other:?}; use gm, enoch or expert"),
    };

    let positions = capture_positions(deals, seed);
    println!(
        "SEARCH BENCH mode={mode} deals={deals} worlds={worlds} positions={}",
        positions.len()
    );

    let mut total_time = Duration::ZERO;
    let mut total_rollouts = 0usize;
    let mut by_size: Vec<(usize, Duration, usize)> =
        CAPTURE_AT.iter().map(|&s| (s, Duration::ZERO, 0)).collect();
    for (index, (view, actor, size)) in positions.iter().enumerate() {
        let config = SearchConfig {
            // Generous: the fixed world count must bind, never the clock.
            time_budget: Duration::from_secs(600),
            require_full_work: true,
            max_candidates,
            max_worlds: worlds,
            rollout_tricks,
            seed: 0x5EED ^ index as u64,
            policy,
            rollout_policy,
            enoch_features: EnochFeatures::empty(),
        };
        let start = Instant::now();
        let report = search_play_with_report(view, *actor, config);
        let elapsed = start.elapsed();
        let rollouts = report.telemetry.candidate_evaluations;
        total_time += elapsed;
        total_rollouts += rollouts;
        if let Some(bucket) = by_size.iter_mut().find(|(s, _, _)| s == size) {
            bucket.1 += elapsed;
            bucket.2 += rollouts;
        }
    }

    for (size, time, rollouts) in &by_size {
        if *rollouts > 0 {
            println!(
                "  hand={size:>2} cards: {rollouts:>6} rollouts  {:>8.1} ms  {:>7.3} ms/rollout",
                time.as_secs_f64() * 1e3,
                time.as_secs_f64() * 1e3 / *rollouts as f64,
            );
        }
    }
    println!(
        "TOTAL {total_rollouts} rollouts in {:.1} ms = {:.3} ms/rollout",
        total_time.as_secs_f64() * 1e3,
        total_time.as_secs_f64() * 1e3 / total_rollouts.max(1) as f64,
    );
}
