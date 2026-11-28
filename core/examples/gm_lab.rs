//! Laboratory for Grandmaster-search experiments.
//!
//! Three measurements, in increasing cost and decreasing statistical power:
//!
//! * `calib`  — is the search's BELIEF about hidden cards right? Compares where
//!   the cards really are (who holds the trumps, what was buried) against what
//!   the hidden-hand sampler believes from an honest seat's view.
//! * `regret` — are its DECISIONS better? Runs two search configurations on the
//!   same real positions and, wherever they choose differently, scores both
//!   choices by rolling the TRUE deal forward. Deal luck cancels exactly (same
//!   position), so this resolves differences far smaller than win-rate can.
//! * `match`  — does it WIN more? Paired mirrored-deck head-to-head at fixed
//!   work, multi-threaded.
//!
//! Every search here runs at FIXED WORK (a set number of sampled worlds and a
//! deadline that never binds), so results do not depend on machine load and two
//! arms can be compared in one process. The one exception is an arm given a
//! clock (`t=<ms>`): that reproduces the production shape — the clock binds —
//! and is only meaningful on an otherwise idle machine.
//!
//! Usage:
//!   gm_lab calib  <deals> <seed> [worlds-per-observer] [features]
//!   gm_lab regret <deals> <seed> <armA> <armB> [oracle-rollouts]
//!   gm_lab match  <pairs> <seed> <armA> <armB>
//!
//! `GM_LAB_DUMP=<path>` makes `regret` write its per-deal sums as CSV.
//! `GM_LAB_KITTY=easy|expert|enoch` selects the rule that buries the kitty in
//! the generated deals (default `enoch`); `GM_LAB_ORACLE=enoch|heuristic` the
//! policy the `regret` oracle rolls the true deal out with; `GM_THREADS` the
//! worker count.
//!
//! An arm is `shape[:key=value,...]` — e.g. `gm:w=16`, `gm:w=16,f=kitty_prior`,
//! `enoch:w=24`. Shapes: `gm` (playbook prior, plain-heuristic FULL-hand
//! rollouts, 8 candidates), `enoch` (playbook prior + playbook 12-trick
//! rollouts, 6 candidates), and — for `regret` only — `omni`, the `gm` search run
//! on the TRUE deal as a value-of-information yardstick. Keys: `w` worlds,
//! `c` candidates, `r` rollout tricks (0 = whole hand), `rp` rollout policy
//! (`heuristic`|`enoch`), `f` Enoch feature names joined with `+`, `t` a clock
//! in milliseconds INSTEAD of a fixed world count, `s` a seed salt (`regret`
//! only: `gm:w=16,s=1` vs `gm:w=16` is the same search on different worlds).

use std::collections::HashMap;
use std::env;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rand::rngs::StdRng;
use rand::SeedableRng;

use shengji_core::bot::determinize::{sample_hidden_hands_with_kitty_inference, BurialFit};
use shengji_core::bot::enoch::EnochFeatures;
use shengji_core::bot::harness::{
    bootstrap_mean_ci, mean, play_one_hand, play_one_hand_with_config_audited, print_paired_ab,
    std_dev, HarnessConfig, PairedABResult, PlayBrain, Seat,
};
use shengji_core::bot::inference::{evidence_for_world, Evidence, InferenceConfig};
use shengji_core::bot::search::{
    evaluate_actions_in_true_world, sample_world_for_features, search_play_perfect_info,
    search_play_with_report, Policy, SearchConfig,
};
use shengji_core::bot::BotDifficulty;
use shengji_core::game_state::play_phase::PlayPhase;
use shengji_core::game_state::GameState;
use shengji_mechanics::types::{Card, EffectiveSuit, Number, PlayerID, Trump};

// ---------------------------------------------------------------------------
// Arms
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Arm {
    label: String,
    config: SearchConfig,
    /// EVALUATION ONLY: search the TRUE deal instead of sampled worlds (the
    /// Omniscient tier's search). Used as a yardstick — the value of knowing
    /// every hidden card is an upper bound on what any improvement to the
    /// search's BELIEF could ever be worth.
    sees_true_deal: bool,
}

fn parse_arm(spec: &str) -> Arm {
    let (shape, options) = spec.split_once(':').unwrap_or((spec, ""));
    let (policy, mut rollout_policy, mut rollout_tricks, mut max_candidates) = match shape {
        "gm" | "omni" => (Policy::EnochHeuristic, Policy::Heuristic, usize::MAX, 8),
        "enoch" => (Policy::EnochHeuristic, Policy::EnochHeuristic, 12, 6),
        other => panic!("unknown arm shape {other:?}; use gm, enoch or omni"),
    };
    let mut worlds = 16usize;
    let mut clock_ms: Option<u64> = None;
    let mut seed_salt = 0u64;
    let mut features = EnochFeatures::empty();
    for option in options.split(',').filter(|o| !o.is_empty()) {
        let (key, value) = option
            .split_once('=')
            .unwrap_or_else(|| panic!("arm option {option:?} must be key=value"));
        match key {
            "w" => worlds = value.parse().expect("w=<worlds>"),
            "c" => max_candidates = value.parse().expect("c=<candidates>"),
            "t" => clock_ms = Some(value.parse().expect("t=<milliseconds>")),
            "s" => seed_salt = value.parse().expect("s=<seed salt>"),
            "r" => {
                let tricks: usize = value.parse().expect("r=<rollout tricks>");
                rollout_tricks = if tricks == 0 { usize::MAX } else { tricks };
            }
            "f" => {
                features = EnochFeatures::parse(&value.replace('+', ","))
                    .unwrap_or_else(|e| panic!("bad feature list {value:?}: {e}"));
            }
            "rp" => {
                rollout_policy = match value {
                    "heuristic" => Policy::Heuristic,
                    "enoch" => Policy::EnochHeuristic,
                    other => panic!("rp={other:?}: use heuristic or enoch"),
                }
            }
            other => panic!("unknown arm option {other:?}"),
        }
    }
    Arm {
        label: spec.to_string(),
        sees_true_deal: shape == "omni",
        config: SearchConfig {
            // Generous on purpose: the fixed world count must bind, never the
            // clock, or the comparison would depend on machine load. `t=<ms>`
            // opts into the production shape instead — the clock binds, up to
            // the tier's world cap — for changes whose point is how they spend
            // a clock; such a run is only meaningful on an otherwise idle
            // machine, with both arms in the same process.
            time_budget: Duration::from_millis(clock_ms.unwrap_or(600_000)),
            require_full_work: clock_ms.is_none(),
            max_candidates,
            max_worlds: if clock_ms.is_some() { 400 } else { worlds },
            rollout_tricks,
            // Not a seed yet: `regret` mixes this salt into the per-position
            // seed, so two arms with different salts sample different worlds.
            seed: seed_salt,
            policy,
            rollout_policy,
            enoch_features: features,
        },
    }
}

fn seat_for(arm: &Arm) -> Seat {
    assert!(
        !arm.sees_true_deal,
        "the omni yardstick is only available to `regret`"
    );
    Seat {
        play: PlayBrain::Search(arm.config),
        // Both arms bid and bury identically, so only the PLAY differs.
        bid: BotDifficulty::Enoch,
        kitty: kitty_tier(),
    }
}

/// The tier whose rule buries the kitty in the deals this tool generates
/// (`GM_LAB_KITTY=easy|expert|enoch`, default `enoch`).
///
/// Harness seats are not registered as bots, so the kitty-inference model
/// treats every exchanger as a human and assumes the Enoch rule. Burying with a
/// DIFFERENT rule here is therefore a direct test of what the inference does
/// when its model of the opponent is wrong.
fn kitty_tier() -> BotDifficulty {
    match env::var("GM_LAB_KITTY").ok().as_deref() {
        Some("easy") => BotDifficulty::Easy,
        Some("expert") => BotDifficulty::Expert,
        None | Some("enoch") => BotDifficulty::Enoch,
        Some(other) => panic!("GM_LAB_KITTY={other:?}: use easy, expert or enoch"),
    }
}

/// The policy every seat follows when the oracle rolls the true deal forward
/// (`GM_LAB_ORACLE=enoch|heuristic`, default `enoch`).
///
/// The oracle's verdict is "how good was this move if everyone plays THIS policy
/// from here", so an arm whose own rollouts use the same policy is being marked
/// by a sympathetic examiner. Re-running a comparison under the other oracle is
/// the check that a result is not an artefact of that.
fn oracle_policy() -> Policy {
    match env::var("GM_LAB_ORACLE").ok().as_deref() {
        None | Some("enoch") => Policy::EnochHeuristic,
        Some("heuristic") => Policy::Heuristic,
        Some(other) => panic!("GM_LAB_ORACLE={other:?}: use enoch or heuristic"),
    }
}

fn threads() -> usize {
    env::var("GM_THREADS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
        })
}

// ---------------------------------------------------------------------------
// calib: belief vs truth
// ---------------------------------------------------------------------------

const CLASS_NAMES: [&str; 7] = [
    "joker",
    "trump-rank",
    "trump A/K",
    "trump low",
    "side Ace",
    "side point",
    "side low",
];

fn card_class(trump: Trump, card: Card) -> usize {
    let is_trump = trump.effective_suit(card) == EffectiveSuit::Trump;
    match card {
        Card::BigJoker | Card::SmallJoker => 0,
        Card::Suited { number, .. } => {
            if is_trump {
                if Some(number) == trump.number() {
                    1
                } else if matches!(number, Number::Ace | Number::King) {
                    2
                } else {
                    3
                }
            } else if number == Number::Ace {
                4
            } else if card.points().is_some() {
                5
            } else {
                6
            }
        }
        Card::Unknown => 6,
    }
}

/// Where a card sits relative to the two seats whose behaviour is public: the
/// seat that buried the kitty and the seat that declared trump.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Place {
    Exchanger,
    Declarer,
    Other,
    Kitty,
}

const PLACES: [Place; 4] = [
    Place::Exchanger,
    Place::Declarer,
    Place::Other,
    Place::Kitty,
];

#[derive(Default, Clone)]
struct WorldStats {
    /// cards[class][place]
    cards: [[f64; 4]; 7],
    /// slots[place]
    slots: [f64; 4],
    exchanger_trumps: Vec<f64>,
    declarer_trumps: Vec<f64>,
    other_trumps: Vec<f64>,
    kitty_trumps: Vec<f64>,
    kitty_points: Vec<f64>,
    exchanger_void_suits: Vec<f64>,
    /// Kitty cards of a side suit the exchanger holds none of — "it buried the
    /// whole suit", the case a void-aware belief must get right.
    kitty_in_exchanger_voids: Vec<f64>,
}

fn declarer_of(play: &PlayPhase) -> Option<PlayerID> {
    // The standing declaration is the last bid of the final epoch.
    let epoch = play.public_bids().iter().map(|b| b.epoch).max()?;
    play.public_bids()
        .iter()
        .rfind(|b| b.epoch == epoch)
        .map(|b| b.id)
}

/// Tally where the cards hidden from `observer` are in `world`. With
/// `observer = None` every hand and the kitty are tallied (the truth, from
/// nobody's point of view).
fn tally(world: &PlayPhase, observer: Option<PlayerID>, stats: &mut WorldStats) {
    let trump = world.trump();
    let exchanger = world.exchanger();
    let declarer = declarer_of(world).filter(|d| *d != exchanger);
    let place_index = |place: Place| PLACES.iter().position(|p| *p == place).unwrap();

    let mut other_trumps = 0.0;
    let mut other_seats = 0.0;
    let mut exchanger_holds = [true; 4];
    for player in world.propagated().players() {
        if Some(player.id) == observer {
            continue;
        }
        let place = if player.id == exchanger {
            Place::Exchanger
        } else if Some(player.id) == declarer {
            Place::Declarer
        } else {
            Place::Other
        };
        let hand = world.hands().get(player.id).unwrap();
        let mut trumps = 0.0;
        let mut suits_held = [false; 4];
        for (&card, &count) in hand {
            stats.cards[card_class(trump, card)][place_index(place)] += count as f64;
            stats.slots[place_index(place)] += count as f64;
            if trump.effective_suit(card) == EffectiveSuit::Trump {
                trumps += count as f64;
            } else if let Card::Suited { suit, .. } = card {
                suits_held[suit as usize] = true;
            }
        }
        match place {
            Place::Exchanger => {
                stats.exchanger_trumps.push(trumps);
                // Side suits (non-trump) the exchanger holds no card of.
                let trump_suit = trump.suit();
                let voids = shengji_mechanics::types::ALL_SUITS
                    .iter()
                    .filter(|suit| Some(**suit) != trump_suit && !suits_held[**suit as usize])
                    .count();
                stats.exchanger_void_suits.push(voids as f64);
                exchanger_holds = suits_held;
            }
            Place::Declarer => stats.declarer_trumps.push(trumps),
            Place::Other => {
                other_trumps += trumps;
                other_seats += 1.0;
            }
            Place::Kitty => unreachable!(),
        }
    }
    if other_seats > 0.0 {
        stats.other_trumps.push(other_trumps / other_seats);
    }

    if observer != Some(exchanger) {
        // A true or fully sampled world has no hidden kitty positions.
        let kitty = world.visible_kitty().unwrap_or(&[]);
        let mut trumps = 0.0;
        let mut points = 0.0;
        let mut in_voids = 0.0;
        for &card in kitty {
            stats.cards[card_class(trump, card)][place_index(Place::Kitty)] += 1.0;
            stats.slots[place_index(Place::Kitty)] += 1.0;
            if trump.effective_suit(card) == EffectiveSuit::Trump {
                trumps += 1.0;
            } else if let Card::Suited { suit, .. } = card {
                if !exchanger_holds[suit as usize] {
                    in_voids += 1.0;
                }
            }
            points += card.points().unwrap_or(0) as f64;
        }
        stats.kitty_trumps.push(trumps);
        stats.kitty_points.push(points);
        stats.kitty_in_exchanger_voids.push(in_voids);
    }
}

/// How many of the cards hidden from `observer` a sampled `world` puts in the
/// same place as `truth` does (a hand, or the kitty). Returned as `(placed
/// correctly, hidden)` for all cards and for "power" cards only — the jokers,
/// trump-rank cards, aces and kings whose location decides most tricks.
fn placement(truth: &PlayPhase, world: &PlayPhase, observer: PlayerID) -> ((f64, f64), (f64, f64)) {
    let trump = truth.trump();
    let is_power = |card: Card| match card {
        Card::BigJoker | Card::SmallJoker => true,
        Card::Suited { number, .. } => {
            Some(number) == trump.number() || matches!(number, Number::Ace | Number::King)
        }
        Card::Unknown => false,
    };
    let mut all = (0.0, 0.0);
    let mut power = (0.0, 0.0);
    let mut compare = |real: &HashMap<Card, usize>, sampled: &HashMap<Card, usize>| {
        for (&card, &count) in real {
            let matched = count.min(sampled.get(&card).copied().unwrap_or(0)) as f64;
            all.0 += matched;
            all.1 += count as f64;
            if is_power(card) {
                power.0 += matched;
                power.1 += count as f64;
            }
        }
    };
    for player in truth.propagated().players() {
        if player.id == observer {
            continue;
        }
        if let (Ok(real), Ok(sampled)) =
            (truth.hands().get(player.id), world.hands().get(player.id))
        {
            compare(real, sampled);
        }
    }
    if observer != truth.exchanger() {
        if let (Some(real), Some(sampled)) = (truth.visible_kitty(), world.visible_kitty()) {
            compare(
                &Card::count(real.iter().copied()),
                &Card::count(sampled.iter().copied()),
            );
        }
    }
    (all, power)
}

fn print_stats(title: &str, stats: &WorldStats) {
    println!("--- {title} ---");
    let line = |name: &str, xs: &[f64]| {
        if !xs.is_empty() {
            println!(
                "  {name:<28} mean {:>6.2}   sd {:>5.2}",
                mean(xs),
                std_dev(xs)
            );
        }
    };
    line("exchanger trumps", &stats.exchanger_trumps);
    line("declarer trumps (≠exchanger)", &stats.declarer_trumps);
    line("other seat trumps", &stats.other_trumps);
    line("exchanger void side suits", &stats.exchanger_void_suits);
    line("kitty trumps", &stats.kitty_trumps);
    line("kitty points", &stats.kitty_points);
    line(
        "kitty cards in exchanger voids",
        &stats.kitty_in_exchanger_voids,
    );

    // Lift: how much more (or less) often a slot at this place holds a card of
    // this class than an average hidden slot does. 1.00 = no information.
    let total_slots: f64 = stats.slots.iter().sum();
    println!(
        "  lift vs an average hidden slot   {:>9} {:>9} {:>9} {:>9}",
        "exchanger", "declarer", "other", "kitty"
    );
    for (class, name) in CLASS_NAMES.iter().enumerate() {
        let class_total: f64 = stats.cards[class].iter().sum();
        if class_total == 0.0 || total_slots == 0.0 {
            continue;
        }
        let base = class_total / total_slots;
        let lifts: Vec<String> = (0..4)
            .map(|place| {
                if stats.slots[place] == 0.0 {
                    "      -  ".to_string()
                } else {
                    format!(
                        "{:>9.2}",
                        stats.cards[class][place] / stats.slots[place] / base
                    )
                }
            })
            .collect();
        println!("    {name:<30} {}", lifts.join(" "));
    }
}

/// Hand sizes at which the belief is checked: the opening lead and then roughly
/// every quarter of the hand, to see how the gap evolves as evidence arrives.
const CALIB_STAGES: [usize; 4] = [25, 19, 13, 7];

fn run_calib(deals: usize, seed: u64, worlds: usize, features: EnochFeatures) {
    let seat = Seat {
        play: PlayBrain::EnochGreedy,
        bid: BotDifficulty::Enoch,
        kitty: kitty_tier(),
    };
    let mut truth_all = WorldStats::default();
    let mut truth: Vec<WorldStats> = vec![WorldStats::default(); CALIB_STAGES.len()];
    let mut sampled: Vec<WorldStats> = vec![WorldStats::default(); CALIB_STAGES.len()];
    // (exact, approximate, sampled) worlds per stage.
    let mut model_applied = vec![(0usize, 0usize, 0usize); CALIB_STAGES.len()];
    // (sampled worlds the public history proves impossible, worlds checked)
    let mut impossible = vec![(0usize, 0usize); CALIB_STAGES.len()];
    // (hidden cards placed with their true holder, hidden cards, the same for
    // "power" cards only)
    let mut placed = vec![(0.0f64, 0.0f64, 0.0f64, 0.0f64); CALIB_STAGES.len()];
    let mut rng = StdRng::seed_from_u64(seed ^ 0x5A17);

    for deal in 0..deals {
        let mut deal_rng = StdRng::seed_from_u64(seed.wrapping_add(deal as u64));
        // One position per stage: the first time a NON-exchanger seat is on turn
        // holding that many cards.
        let mut positions: Vec<Option<(PlayPhase, PlayerID)>> = vec![None; CALIB_STAGES.len()];
        let mut opening: Option<PlayPhase> = None;
        play_one_hand_with_config_audited(
            &[seat; 4],
            &HarnessConfig::default(),
            &mut deal_rng,
            &mut |state, actor, _| {
                if opening.is_none() {
                    opening = Some(state.clone());
                }
                if actor == state.exchanger() {
                    return;
                }
                let size = state
                    .hands()
                    .get(actor)
                    .map(|hand| hand.values().sum::<usize>())
                    .unwrap_or(0);
                if let Some(stage) = CALIB_STAGES.iter().position(|s| *s == size) {
                    if positions[stage].is_none() {
                        positions[stage] = Some((state.clone(), actor));
                    }
                }
            },
        );
        if let Some(opening) = &opening {
            tally(opening, None, &mut truth_all);
        }

        for (stage, position) in positions.into_iter().enumerate() {
            let Some((state, observer)) = position else {
                continue;
            };
            tally(&state, Some(observer), &mut truth[stage]);
            let GameState::Play(view) = GameState::Play(state.clone()).for_player(observer) else {
                unreachable!()
            };
            for _ in 0..worlds {
                // The burial model reports whether it applied; any other feature
                // mix goes through the sampler exactly as the search calls it.
                let world = if features == EnochFeatures::KITTY_INFERENCE {
                    sample_hidden_hands_with_kitty_inference(
                        &view, observer, &mut rng, features, None,
                    )
                } else {
                    sample_world_for_features(&view, observer, &mut rng, features)
                        .map(|world| (world, BurialFit::NotApplied))
                };
                if let Some((world, fit)) = world {
                    model_applied[stage].2 += 1;
                    model_applied[stage].0 += usize::from(fit == BurialFit::Exact);
                    model_applied[stage].1 += usize::from(fit == BurialFit::Approximate);
                    tally(&world.play, Some(observer), &mut sampled[stage]);
                    // Does replaying the public history in this world break
                    // the rules? (Model-free: the opponent model is switched off.)
                    let replay = evidence_for_world(
                        &view,
                        &world.play,
                        observer,
                        InferenceConfig {
                            decay: 1.0,
                            ..InferenceConfig::default()
                        },
                    );
                    if replay != Evidence::NotApplicable {
                        impossible[stage].1 += 1;
                        impossible[stage].0 += usize::from(replay == Evidence::Inconsistent);
                    }
                    let (all, power) = placement(&state, &world.play, observer);
                    placed[stage].0 += all.0;
                    placed[stage].1 += all.1;
                    placed[stage].2 += power.0;
                    placed[stage].3 += power.1;
                }
            }
        }
    }

    println!(
        "CALIB deals={deals} seed={seed:#x} worlds/position={worlds} features=[{features}]  (kitty buried by {:?}, Enoch bids, greedy play)",
        kitty_tier()
    );
    print_stats("TRUTH at the opening lead (all seats)", &truth_all);
    for (stage, cards) in CALIB_STAGES.iter().enumerate() {
        println!();
        print_stats(
            &format!("{cards} cards left — TRUTH hidden from a non-exchanger seat"),
            &truth[stage],
        );
        print_stats(
            &format!("{cards} cards left — SAMPLER belief of that seat"),
            &sampled[stage],
        );
        let (right, hidden, power_right, power_hidden) = placed[stage];
        if hidden > 0.0 {
            println!(
                "  hidden cards placed with their TRUE holder: {:.1}% of all, {:.1}% of power cards (jokers, trump-rank, A, K)",
                100.0 * right / hidden,
                100.0 * power_right / power_hidden.max(1.0)
            );
        }
        let (ruled_out, checked) = impossible[stage];
        if checked > 0 {
            println!(
                "  sampled worlds the public play history proves IMPOSSIBLE: {:.1}%",
                100.0 * ruled_out as f64 / checked as f64
            );
        }
        let (exact, approximate, total) = model_applied[stage];
        if features == EnochFeatures::KITTY_INFERENCE && total > 0 {
            println!(
                "  burial model: {:.1}% of sampled worlds exact, {:.1}% approximate, {:.1}% not applied",
                100.0 * exact as f64 / total as f64,
                100.0 * approximate as f64 / total as f64,
                100.0 * (total - exact - approximate) as f64 / total as f64
            );
        }
    }
}

// ---------------------------------------------------------------------------
// regret: decision quality against the true deal
// ---------------------------------------------------------------------------

struct Position {
    /// The real, unredacted position (used ONLY by the oracle).
    truth: PlayPhase,
    actor: PlayerID,
    deal: usize,
}

fn capture_positions(deals: usize, seed: u64, per_deal: usize) -> Vec<Position> {
    let seat = Seat {
        play: PlayBrain::EnochGreedy,
        bid: BotDifficulty::Enoch,
        kitty: kitty_tier(),
    };
    let mut positions = Vec::new();
    for deal in 0..deals {
        let mut deal_rng = StdRng::seed_from_u64(seed.wrapping_add(deal as u64));
        let mut decision_index = 0usize;
        // Sample decisions evenly through the hand: ~100 decisions per hand.
        let stride = (100 / per_deal.max(1)).max(1);
        let offset = deal % stride;
        play_one_hand_with_config_audited(
            &[seat; 4],
            &HarnessConfig::default(),
            &mut deal_rng,
            &mut |state, actor, _| {
                if decision_index % stride == offset {
                    positions.push(Position {
                        truth: state.clone(),
                        actor,
                        deal,
                    });
                }
                decision_index += 1;
            },
        );
    }
    positions
}

/// One compared decision: `(deal, differed, value_a − value_b, hand_size,
/// is_lead, on_landlord_team)`.
type RegretRow = (usize, bool, f64, usize, bool, bool);

fn run_regret(deals: usize, seed: u64, arm_a: &Arm, arm_b: &Arm, oracle_rollouts: usize) {
    let positions = capture_positions(deals, seed, 10);
    println!(
        "REGRET deals={deals} seed={seed:#x} positions={} A=[{}] B=[{}] oracle={:?}x{oracle_rollouts} kitty={:?} threads={}",
        positions.len(),
        arm_a.label,
        arm_b.label,
        oracle_policy(),
        kitty_tier(),
        threads()
    );
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<RegretRow>> = Mutex::new(Vec::new());

    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some(position) = positions.get(index) else {
                    break;
                };
                let GameState::Play(view) =
                    GameState::Play(position.truth.clone()).for_player(position.actor)
                else {
                    unreachable!()
                };
                let seed_for =
                    |salt: u64| seed ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt;
                // The SAME search seed for both arms unless one asks for another
                // (`s=<salt>`): when the arms differ only in how worlds are
                // sampled this pairs their rollout streams. Two otherwise
                // identical arms with different salts measure the search's own
                // noise — how often a different draw of worlds changes the move.
                let salted = |salt: u64| seed_for(1) ^ salt.wrapping_mul(0xD1B5_4A32_D192_ED03);
                let mut config_a = arm_a.config;
                config_a.seed = salted(arm_a.config.seed);
                let mut config_b = arm_b.config;
                config_b.seed = salted(arm_b.config.seed);
                let choose = |arm: &Arm, config: SearchConfig| {
                    if arm.sees_true_deal {
                        search_play_perfect_info(&position.truth, position.actor, config)
                    } else {
                        search_play_with_report(&view, position.actor, config).cards
                    }
                };
                let choice_a = choose(arm_a, config_a);
                let choice_b = choose(arm_b, config_b);
                let (Some(mut choice_a), Some(mut choice_b)) = (choice_a, choice_b) else {
                    continue;
                };
                choice_a.sort_by_key(|c| c.as_char());
                choice_b.sort_by_key(|c| c.as_char());
                let hand_size = view
                    .hands()
                    .get(position.actor)
                    .map(|h| h.values().sum::<usize>())
                    .unwrap_or(0);
                let is_lead = view.trick().played_cards().is_empty();
                let on_landlord_team = view.landlords_team().contains(&position.actor);
                let (differed, delta) = if choice_a == choice_b {
                    (false, 0.0)
                } else {
                    // Score both choices on the TRUE deal with common random
                    // numbers. This is evaluation tooling: it reads the real
                    // hidden hands, which no honest tier ever does.
                    match evaluate_actions_in_true_world(
                        &position.truth,
                        position.actor,
                        &[choice_a, choice_b],
                        oracle_rollouts,
                        oracle_policy(),
                        seed_for(2),
                    ) {
                        Some(values) => (true, values[0] - values[1]),
                        None => continue,
                    }
                };
                results.lock().unwrap().push((
                    position.deal,
                    differed,
                    delta,
                    hand_size,
                    is_lead,
                    on_landlord_team,
                ));
            });
        }
    });

    let results = results.into_inner().unwrap();
    let total = results.len();
    let differed = results.iter().filter(|r| r.1).count();
    // Decisions inside one deal are correlated, so the deal is the unit of
    // resampling: sum each deal's deltas, then bootstrap over deals.
    let mut per_deal: HashMap<usize, (f64, usize)> = HashMap::new();
    for (deal, _, delta, _, _, _) in &results {
        let entry = per_deal.entry(*deal).or_default();
        entry.0 += delta;
        entry.1 += 1;
    }
    let mut keys: Vec<_> = per_deal.keys().copied().collect();
    keys.sort_unstable();
    let deal_means: Vec<f64> = keys
        .iter()
        .map(|k| per_deal[k].0 / per_deal[k].1 as f64)
        .collect();
    let (lo, hi) = bootstrap_mean_ci(&deal_means, 4000, 0xB007);
    // `GM_LAB_DUMP=<path>`: one line per deal (`deal,decisions,sum of A−B`), so
    // the interval can be recomputed, or its coverage checked on sub-samples of
    // an identical-arms run, without re-running anything.
    if let Ok(path) = env::var("GM_LAB_DUMP") {
        let rows: String = keys
            .iter()
            .map(|k| format!("{k},{},{:.6}\n", per_deal[k].1, per_deal[k].0))
            .collect();
        std::fs::write(&path, format!("deal,decisions,sum_a_minus_b\n{rows}"))
            .unwrap_or_else(|e| panic!("cannot write {path}: {e}"));
    }
    println!(
        "  decisions={total}  differed={differed} ({:.1}%)  elapsed={:.0}s",
        100.0 * differed as f64 / total.max(1) as f64,
        started.elapsed().as_secs_f64()
    );
    println!(
        "  A − B true-deal value per decision (mean of per-deal means): {:+.3} pts   deal-bootstrap95 [{:+.3}, {:+.3}]   ({} deals)",
        mean(&deal_means),
        lo,
        hi,
        deal_means.len()
    );
    let conditional: Vec<f64> = results.iter().filter(|r| r.1).map(|r| r.2).collect();
    if !conditional.is_empty() {
        let wins = conditional.iter().filter(|d| **d > 0.0).count();
        let losses = conditional.iter().filter(|d| **d < 0.0).count();
        println!(
            "  where they differ: mean {:+.2} pts (sd {:.1});  A better {wins}, B better {losses}, equal {}",
            mean(&conditional),
            std_dev(&conditional),
            conditional.len() - wins - losses
        );
    }
    for (name, filter) in [
        (
            "leads",
            Box::new(|r: &RegretRow| r.4) as Box<dyn Fn(&_) -> bool>,
        ),
        ("follows", Box::new(|r: &RegretRow| !r.4)),
        ("landlord team", Box::new(|r: &RegretRow| r.5)),
        ("attackers", Box::new(|r: &RegretRow| !r.5)),
        ("early (≥17 cards)", Box::new(|r: &RegretRow| r.3 >= 17)),
        (
            "middle (9–16)",
            Box::new(|r: &RegretRow| (9..17).contains(&r.3)),
        ),
        ("late (≤8)", Box::new(|r: &RegretRow| r.3 <= 8)),
    ] {
        let subset: Vec<f64> = results.iter().filter(|r| filter(r)).map(|r| r.2).collect();
        let changed = results.iter().filter(|r| filter(r) && r.1).count();
        if !subset.is_empty() {
            println!(
                "    {name:<18} n={:<5} differed={:<4} mean A−B {:+.3}",
                subset.len(),
                changed,
                mean(&subset)
            );
        }
    }
}

// ---------------------------------------------------------------------------
// match: paired mirrored-deck head-to-head
// ---------------------------------------------------------------------------

/// One mirrored deck: `(deck index, [win indicator; 2 orientations], [point
/// margin; 2], [level utility; 2])`, all from arm A's point of view.
type DeckRow = (usize, [f64; 2], [f64; 2], [f64; 2]);

fn run_match(pairs: usize, seed: u64, arm_a: &Arm, arm_b: &Arm) {
    let seat_a = seat_for(arm_a);
    let seat_b = seat_for(arm_b);
    println!(
        "MATCH pairs={pairs} seed={seed:#x} A=[{}] B=[{}] threads={}",
        arm_a.label,
        arm_b.label,
        threads()
    );
    let started = Instant::now();
    let next = AtomicUsize::new(0);
    let decks: Mutex<Vec<DeckRow>> = Mutex::new(Vec::new());
    let failures = AtomicUsize::new(0);

    std::thread::scope(|scope| {
        for _ in 0..threads() {
            scope.spawn(|| loop {
                let deck = next.fetch_add(1, Ordering::Relaxed);
                if deck >= pairs {
                    break;
                }
                let deck_seed = seed.wrapping_add(deck as u64);
                // Orientation 1: A is the landlord team (seats 0 & 2).
                let first = play_one_hand(
                    &[seat_a, seat_b, seat_a, seat_b],
                    &mut StdRng::seed_from_u64(deck_seed),
                );
                // Orientation 2: the SAME deal with the roles swapped.
                let second = play_one_hand(
                    &[seat_b, seat_a, seat_b, seat_a],
                    &mut StdRng::seed_from_u64(deck_seed),
                );
                let (Some(first), Some(second)) = (first, second) else {
                    failures.fetch_add(1, Ordering::Relaxed);
                    continue;
                };
                let (won_1, margin_1) = first.subject_outcome(true);
                let (won_2, margin_2) = second.subject_outcome(false);
                decks.lock().unwrap().push((
                    deck,
                    [f64::from(u8::from(won_1)), f64::from(u8::from(won_2))],
                    [margin_1 as f64, margin_2 as f64],
                    [
                        first.subject_level_utility(true) as f64,
                        second.subject_level_utility(false) as f64,
                    ],
                ));
                let done = decks.lock().unwrap().len();
                if done.is_multiple_of(25) {
                    eprintln!(
                        "  [{done}/{pairs} decks, {:.0}s]",
                        started.elapsed().as_secs_f64()
                    );
                }
            });
        }
    });

    let mut decks = decks.into_inner().unwrap();
    decks.sort_by_key(|d| d.0);
    let a_wins = decks.iter().map(|d| d.1[0] + d.1[1]).sum::<f64>() as usize;
    let result = PairedABResult {
        label_a: arm_a.label.clone(),
        label_b: arm_b.label.clone(),
        pairs,
        completed_hands: decks.len() * 2,
        complete_pairs: decks.len(),
        a_wins,
        b_wins: decks.len() * 2 - a_wins,
        per_deck_winrate: decks.iter().map(|d| (d.1[0] + d.1[1]) / 2.0).collect(),
        per_deck_margin: decks.iter().map(|d| (d.2[0] + d.2[1]) / 2.0).collect(),
        per_deck_level_utility: decks.iter().map(|d| (d.3[0] + d.3[1]) / 2.0).collect(),
    };
    print_paired_ab(&result);
    let (margin_lo, margin_hi) = bootstrap_mean_ci(&result.per_deck_margin, 4000, 0xB007);
    let (level_lo, level_hi) = bootstrap_mean_ci(&result.per_deck_level_utility, 4000, 0xB007);
    println!(
        "  paired margin bootstrap95 [{margin_lo:+.2}, {margin_hi:+.2}] pts   level utility bootstrap95 [{level_lo:+.3}, {level_hi:+.3}]"
    );
    let as_landlord = mean(&decks.iter().map(|d| d.1[0]).collect::<Vec<_>>());
    let as_attacker = mean(&decks.iter().map(|d| d.1[1]).collect::<Vec<_>>());
    println!(
        "  A win-rate as landlord team {:.1}%, as attackers {:.1}%   failed decks: {}   elapsed {:.0}s",
        100.0 * as_landlord,
        100.0 * as_attacker,
        failures.load(Ordering::Relaxed),
        started.elapsed().as_secs_f64()
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let usage = "usage: gm_lab calib|regret|match ... (see the module docs)";
    let command = args.get(1).map(String::as_str).expect(usage);
    let count: usize = args.get(2).and_then(|s| s.parse().ok()).expect(usage);
    let seed: u64 = args
        .get(3)
        .and_then(|s| {
            s.strip_prefix("0x")
                .map(|hex| u64::from_str_radix(hex, 16).ok())
                .unwrap_or_else(|| s.parse().ok())
        })
        .expect(usage);
    match command {
        "calib" => {
            let worlds = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(8);
            let features = args
                .get(5)
                .map(|s| EnochFeatures::parse(&s.replace('+', ",")).expect("feature list"))
                .unwrap_or_else(EnochFeatures::empty);
            run_calib(count, seed, worlds, features);
        }
        "regret" => {
            let arm_a = parse_arm(args.get(4).expect(usage));
            let arm_b = parse_arm(args.get(5).expect(usage));
            let rollouts = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(24);
            run_regret(count, seed, &arm_a, &arm_b, rollouts);
        }
        "match" => {
            let arm_a = parse_arm(args.get(4).expect(usage));
            let arm_b = parse_arm(args.get(5).expect(usage));
            run_match(count, seed, &arm_a, &arm_b);
        }
        other => panic!("unknown command {other:?}; {usage}"),
    }
}
