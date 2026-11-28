//! Play-based inference: prefer sampled worlds that EXPLAIN the play so far.
//!
//! The base determinizer ([`crate::bot::determinize`]) treats every assignment of
//! the hidden cards that breaks no hard rule as equally likely. But how the
//! other seats have PLAYED is evidence about what they hold: a seat that ducked
//! a trick it could cheaply have won probably has no winner in that suit; a seat
//! that led low from a suit probably is not sitting on its ace. Human players
//! reason this way constantly, and it is the single technique the trick-taking
//! literature credits with the largest gains for determinized search (Kermit's
//! Skat player: Buro et al. 2009; "Policy Based Inference", Rebstock et al. 2019).
//!
//! Method. A sampled world fixes every seat's current cards, and the public
//! history says exactly which cards each seat has played, so the world also fixes
//! every seat's hand at every earlier moment. Rebuild the start of the hand,
//! replay the history trick by trick, and at each past decision by another seat
//! ask the playbook policy to rank that seat's options *as that seat would have
//! seen them*. A world in which the plays actually made were the policy's top
//! choices is a better explanation than one in which they were its fifth.
//!
//! * The score is `Σ ln P(observed play)`, with `P` geometric in the play's RANK
//!   (`ρ^rank`, normalised). Rank, not the policy's raw score, because the
//!   scores have no calibrated scale; and deliberately soft (`ρ = 0.4`, so the
//!   top choice gets ~60%), because real opponents — search bots, humans — only
//!   approximately follow the playbook.
//! * A replay that the rules engine REJECTS (an observed follow would have been
//!   illegal with those cards, or an observed lead would have been cut down as a
//!   failed throw) is hard evidence: that world did not happen. The true deal can
//!   never be rejected this way, since the engine accepted every play when it was
//!   made.
//! * Worlds are then drawn by batch importance resampling: sample a handful of
//!   candidates, pick one with probability proportional to its likelihood. That
//!   needs no global normaliser, so it works inside a search that does not know
//!   in advance how many worlds its time budget allows.
//!
//! # Honesty invariant
//!
//! Everything here is computed from the observer's own redacted view (the public
//! play history) and from worlds the determinizer sampled from that view. Each
//! replayed decision is ranked from the acting seat's OWN perspective inside the
//! sampled world. No real hidden card is ever consulted.

use std::sync::OnceLock;

use rand::Rng;

use shengji_mechanics::hands::Hands;
use shengji_mechanics::types::{Card, PlayerID};

use crate::bot::determinize::DeterminizedWorld;
use crate::bot::enoch::EnochFeatures;
use crate::bot::heuristics;
use crate::game_state::play_phase::PlayPhase;
use crate::settings::GameMode;

/// Tuning for the inference. Read once from the environment so experiments can
/// sweep it without a rebuild; the defaults are the documented behaviour.
#[derive(Clone, Copy, Debug)]
pub struct InferenceConfig {
    /// Candidate worlds drawn per world actually searched.
    pub batch: usize,
    /// How many of the most recent tricks (including the one in progress) are
    /// scored. `0` scores the whole hand.
    pub window_tricks: usize,
    /// Geometric decay over ranks: the policy's r-th choice gets weight `ρ^r`.
    /// `1.0` switches the opponent model off entirely — every play is then
    /// equally likely, no ranking is computed, and only the model-free part
    /// remains: worlds the rules prove impossible are discarded.
    pub decay: f64,
}

impl Default for InferenceConfig {
    fn default() -> Self {
        InferenceConfig {
            batch: 4,
            window_tricks: 0,
            decay: 0.4,
        }
    }
}

pub fn inference_config() -> InferenceConfig {
    static CONFIG: OnceLock<InferenceConfig> = OnceLock::new();
    *CONFIG.get_or_init(|| {
        let default = InferenceConfig::default();
        let read = |name: &str| std::env::var(name).ok();
        InferenceConfig {
            batch: read("SHENGJI_PI_BATCH")
                .and_then(|v| v.parse().ok())
                .filter(|batch| (1..=64).contains(batch))
                .unwrap_or(default.batch),
            window_tricks: read("SHENGJI_PI_WINDOW")
                .and_then(|v| v.parse().ok())
                .unwrap_or(default.window_tricks),
            decay: read("SHENGJI_PI_DECAY")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|decay| decay.is_finite() && *decay > 0.0 && *decay <= 1.0)
                .unwrap_or(default.decay),
        }
    })
}

/// What the play so far says about one sampled world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Evidence {
    /// Nothing can be concluded (a game mode whose teams change mid-hand, a
    /// snapshot without attributed history, hidden played cards).
    NotApplicable,
    /// The world is impossible: replaying the public history in it breaks the
    /// rules of the game.
    Inconsistent,
    /// `Σ ln P(observed play)` over the scored decisions.
    LogLikelihood(f64),
}

fn same_cards(a: &[Card], b: &[Card]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut a: Vec<char> = a.iter().map(|card| card.as_char()).collect();
    let mut b: Vec<char> = b.iter().map(|card| card.as_char()).collect();
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

/// `ln P(the seat plays `observed`)` under the playbook policy with a geometric
/// preference over its ranking.
fn action_log_probability(sim: &PlayPhase, actor: PlayerID, observed: &[Card], decay: f64) -> f64 {
    let ranked = if sim.trick().played_cards().is_empty() {
        heuristics::ranked_leads_enoch_for_rollout_with_features(sim, actor, EnochFeatures::empty())
    } else {
        heuristics::ranked_follows_enoch_for_rollout_with_features(
            sim,
            actor,
            EnochFeatures::empty(),
        )
    };
    let listed = ranked
        .iter()
        .position(|candidate| same_cards(&candidate.cards, observed));
    // A forced play says nothing about the hand it was forced from. (The list
    // is capped well above one, so a single entry is the whole legal set.)
    if ranked.len() == 1 && listed.is_some() {
        return 0.0;
    }
    // A play the policy did not even propose ranks just below everything it did.
    let options = ranked.len() + 1;
    let rank = listed.unwrap_or(ranked.len());
    // Normalised truncated geometric: (1 − ρ) ρ^rank / (1 − ρ^options).
    (1.0 - decay).ln() + rank as f64 * decay.ln() - (1.0 - decay.powi(options as i32)).ln()
}

/// Score how well `world` (a full assignment of the cards hidden from `me`)
/// explains the public play history of `view`.
pub fn evidence_for_world(
    view: &PlayPhase,
    world: &PlayPhase,
    me: PlayerID,
    config: InferenceConfig,
) -> Evidence {
    // Teams must be fixed for the whole hand: the policy ranks plays by who is a
    // partner, and in Finding Friends that is itself hidden until revealed.
    if !matches!(view.game_mode(), GameMode::Tractor) || !view.public_history_complete() {
        return Evidence::NotApplicable;
    }
    let history = view.public_play_history();
    let current = view.trick().played_cards();
    if history.is_empty() && current.is_empty() {
        return Evidence::NotApplicable;
    }
    // How each lead was READ is public and must be replayed as recorded: with
    // three or more decks the same cards can be a triple and a pair or a tractor
    // and a single, the two readings can have different winners, and the engine's
    // default reading is not always the one the leader chose. Replaying the
    // default would judge the true deal impossible. Snapshots from before the
    // readings were recorded cannot be replayed faithfully.
    let recorded_formats = view.public_trick_formats();
    let lead_format = |trick_index: usize| {
        if trick_index < history.len() {
            recorded_formats.get(trick_index).and_then(Option::as_ref)
        } else {
            view.trick().trick_format()
        }
    };
    let tricks_to_replay = history.len() + usize::from(!current.is_empty());
    if (0..tricks_to_replay).any(|trick_index| lead_format(trick_index).is_none()) {
        return Evidence::NotApplicable;
    }
    if history
        .iter()
        .flatten()
        .chain(current)
        .any(|entry| entry.cards.contains(&Card::Unknown))
    {
        return Evidence::NotApplicable;
    }

    // Each seat's hand at the START of play: what it holds in this world now,
    // plus everything it has been seen to play.
    let mut hands = Hands::new(view.propagated().players().iter().map(|p| p.id));
    hands.set_trump(view.trump());
    for player in view.propagated().players() {
        let Ok(held) = world.hands().get(player.id) else {
            return Evidence::NotApplicable;
        };
        let held: Vec<Card> = Card::cards(held.iter()).copied().collect();
        if hands.add(player.id, held).is_err() {
            return Evidence::NotApplicable;
        }
    }
    for entry in history.iter().flatten().chain(current) {
        if hands.add(entry.id, entry.cards.iter().copied()).is_err() {
            return Evidence::NotApplicable;
        }
    }
    let Ok(mut sim) = world.rewound_to_start_of_play(hands) else {
        return Evidence::NotApplicable;
    };

    let tricks = history.len() + 1;
    let first_scored = if config.window_tricks == 0 {
        0
    } else {
        tricks.saturating_sub(config.window_tricks)
    };
    let mut log_likelihood = 0.0;
    for (index, trick) in history
        .iter()
        .map(Vec::as_slice)
        .chain(std::iter::once(current))
        .enumerate()
    {
        for (position, entry) in trick.iter().enumerate() {
            if sim.trick().next_player() != Some(entry.id) {
                return Evidence::Inconsistent;
            }
            if config.decay < 1.0 && index >= first_scored && entry.id != me {
                log_likelihood +=
                    action_log_probability(&sim, entry.id, &entry.cards, config.decay);
            }
            // The full rules check on purpose: an observed follow that would be
            // ILLEGAL with this world's cards proves the world wrong. A lead is
            // replayed under the reading it was actually given.
            let hint = if position == 0 {
                lead_format(index).map(|format| format.units())
            } else {
                None
            };
            if sim
                .play_cards_with_hint(entry.id, &entry.cards, hint)
                .is_err()
            {
                return Evidence::Inconsistent;
            }
            // A lead that this world's hands would have cut down as a failed
            // throw is not the lead everyone watched succeed.
            match sim.trick().played_cards().last() {
                Some(played) if same_cards(&played.cards, &entry.cards) => {}
                _ => return Evidence::Inconsistent,
            }
        }
        if index < history.len() && sim.finish_trick().is_err() {
            return Evidence::Inconsistent;
        }
    }
    Evidence::LogLikelihood(log_likelihood)
}

/// Draw `config.batch` candidate worlds from `sample` and return one of them,
/// chosen with probability proportional to how well it explains the play so far
/// (batch importance resampling). Impossible candidates are never chosen while a
/// possible one exists.
///
/// This never returns fewer worlds than `sample` itself would: if the evidence
/// has nothing to say, or every candidate is ruled out, the first candidate is
/// returned unchanged.
pub fn sample_world_explaining_play<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    config: InferenceConfig,
    mut sample: impl FnMut(&mut R) -> Option<DeterminizedWorld>,
) -> Option<DeterminizedWorld> {
    let first = sample(rng)?;
    let first_evidence = evidence_for_world(view, &first.play, me, config);
    if first_evidence == Evidence::NotApplicable {
        return Some(first);
    }
    let mut candidates = vec![(first, first_evidence)];
    for _ in 1..config.batch.max(1) {
        if let Some(world) = sample(rng) {
            let evidence = evidence_for_world(view, &world.play, me, config);
            candidates.push((world, evidence));
        }
    }

    let best = candidates
        .iter()
        .filter_map(|(_, evidence)| match evidence {
            Evidence::LogLikelihood(value) => Some(*value),
            _ => None,
        })
        .fold(f64::NEG_INFINITY, f64::max);
    if !best.is_finite() {
        // Every candidate was ruled out: fall back to an ordinary sample rather
        // than starve the search of a world.
        return candidates.into_iter().next().map(|(world, _)| world);
    }
    let weights: Vec<f64> = candidates
        .iter()
        .map(|(_, evidence)| match evidence {
            Evidence::LogLikelihood(value) => (value - best).exp(),
            _ => 0.0,
        })
        .collect();
    let total: f64 = weights.iter().sum();
    let mut pick = rng.gen::<f64>() * total;
    let mut chosen = weights.len() - 1;
    for (index, weight) in weights.iter().enumerate() {
        if pick < *weight {
            chosen = index;
            break;
        }
        pick -= weight;
    }
    // A zero-weight (impossible) candidate can only be `chosen` through
    // floating-point slack at the very end of the scan; step back to a real one.
    while weights[chosen] == 0.0 && chosen > 0 {
        chosen -= 1;
    }
    candidates.into_iter().nth(chosen).map(|(world, _)| world)
}

#[cfg(test)]
mod tests {
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    use super::{evidence_for_world, sample_world_explaining_play, Evidence, InferenceConfig};
    use crate::bot::determinize::sample_hidden_hands;
    use crate::bot::harness::{play_one_hand_with_config_audited, HarnessConfig, PlayBrain, Seat};
    use crate::bot::BotDifficulty;
    use crate::game_state::play_phase::PlayPhase;
    use crate::game_state::GameState;
    use shengji_mechanics::types::PlayerID;

    /// Real mid-hand positions from seeded self-play: `(true position, seat on turn)`.
    fn positions(deals: u64) -> Vec<(PlayPhase, PlayerID)> {
        let seat = Seat {
            play: PlayBrain::EnochGreedy,
            bid: BotDifficulty::Enoch,
            kitty: BotDifficulty::Enoch,
        };
        let mut captured = Vec::new();
        for deal in 0..deals {
            let mut rng = StdRng::seed_from_u64(0x1AFE_0000 + deal);
            let mut decision = 0usize;
            play_one_hand_with_config_audited(
                &[seat; 4],
                &HarnessConfig::default(),
                &mut rng,
                &mut |state, actor, _| {
                    if decision % 9 == 4 {
                        captured.push((state.clone(), actor));
                    }
                    decision += 1;
                },
            );
        }
        captured
    }

    fn view_for(truth: &PlayPhase, observer: PlayerID) -> PlayPhase {
        match GameState::Play(truth.clone()).for_player(observer) {
            GameState::Play(view) => view,
            _ => unreachable!("the play phase redacts to the play phase"),
        }
    }

    /// The soundness property the whole method rests on: the deal that actually
    /// happened must never be ruled out. Every play in the history was accepted
    /// by the rules engine when it was made, so replaying it in the true world
    /// must be accepted again.
    #[test]
    fn the_true_deal_is_never_ruled_out() {
        let config = InferenceConfig::default();
        let positions = positions(6);
        assert!(positions.len() > 40, "only {} positions", positions.len());
        let mut scored = 0;
        for (truth, observer) in &positions {
            let view = view_for(truth, *observer);
            match evidence_for_world(&view, truth, *observer, config) {
                Evidence::Inconsistent => panic!("the true deal was judged impossible"),
                Evidence::LogLikelihood(value) => {
                    assert!(
                        value.is_finite() && value <= 0.0,
                        "bad log-likelihood {value}"
                    );
                    scored += 1;
                }
                Evidence::NotApplicable => {}
            }
        }
        assert!(scored > 30, "only {scored} positions were actually scored");
    }

    /// The same property with three decks, where a lead can be READ more than
    /// one way. AAAKK led as a triple and a pair is beaten by a trump triple and
    /// pair; read as the engine's default (a tractor and a single) it is not, so
    /// a replay that ignored the recorded reading found a different winner and
    /// ruled the true deal out — for every observer, with or without the policy
    /// model.
    #[test]
    fn the_true_deal_is_not_ruled_out_by_a_lead_read_differently_from_the_default() {
        use crate::settings::{GameMode, PropagatedState};
        use shengji_mechanics::deck::Deck;
        use shengji_mechanics::hands::Hands;
        use shengji_mechanics::trick::{TractorRequirements, TrickUnit};
        use shengji_mechanics::types::{Card, Number::*, Suit::*, Trump};

        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        propagated.set_num_decks(Some(3)).unwrap();
        let trump = Trump::Standard {
            suit: Hearts,
            number: Two,
        };
        let card = |suit, number| Card::Suited { suit, number };
        let lead = [
            card(Clubs, Ace),
            card(Clubs, Ace),
            card(Clubs, Ace),
            card(Clubs, King),
            card(Clubs, King),
        ];
        let ruff = [
            card(Hearts, Five),
            card(Hearts, Five),
            card(Hearts, Five),
            card(Hearts, Nine),
            card(Hearts, Nine),
        ];
        let third = [Three, Four, Five, Six, Seven].map(|number| card(Clubs, number));
        let fourth = [Eight, Nine, Ten, Jack, Queen].map(|number| card(Clubs, number));
        let mut hands = Hands::new(ids.iter().copied());
        hands.set_trump(trump);
        let deal = [
            (lead, [Three, Four]),
            (ruff, [Five, Six]),
            (third, [Seven, Eight]),
            (fourth, [Nine, Ten]),
        ];
        for (id, (played, kept)) in ids.iter().zip(deal) {
            let rest = kept.map(|number| card(Diamonds, number));
            hands
                .add(*id, played.into_iter().chain(rest).collect::<Vec<_>>())
                .unwrap();
        }
        let mut play = PlayPhase::new(
            propagated,
            3,
            GameMode::Tractor,
            hands,
            vec![],
            trump,
            ids[0],
            ids[0],
            vec![ids[0], ids[2]],
            vec![],
            vec![Deck::default(); 3],
            vec![],
        )
        .unwrap();

        let triple_and_pair =
            TrickUnit::find_plays(trump, TractorRequirements::default(), lead.iter().copied())
                .into_iter()
                .find(|units| {
                    units.len() == 2
                        && units
                            .iter()
                            .all(|unit| matches!(unit, TrickUnit::Repeated { .. }))
                })
                .expect("a triple and a pair is a valid reading of AAAKK");
        play.play_cards_with_hint(ids[0], &lead, Some(&triple_and_pair))
            .unwrap();
        play.play_cards(ids[1], &ruff).unwrap();
        play.play_cards(ids[2], &third).unwrap();
        play.play_cards(ids[3], &fourth).unwrap();
        play.finish_trick().unwrap();
        assert_eq!(
            play.trick().next_player(),
            Some(ids[1]),
            "the ruff wins under the reading the leader chose"
        );
        play.play_cards(ids[1], &[card(Diamonds, Five)]).unwrap();

        for observer in [ids[0], ids[2], ids[3]] {
            let view = view_for(&play, observer);
            for config in [
                InferenceConfig::default(),
                InferenceConfig {
                    decay: 1.0,
                    ..InferenceConfig::default()
                },
            ] {
                assert!(
                    matches!(
                        evidence_for_world(&view, &play, observer, config),
                        Evidence::LogLikelihood(_)
                    ),
                    "the true deal must stay possible for {observer:?}"
                );
            }
        }
    }

    /// The evidence must carry information: on average the true deal explains
    /// the observed play better than a world dealt at random does. (The history
    /// here was produced by the very policy the model assumes, so this is the
    /// model's best case — if it failed here it would be worthless anywhere.)
    #[test]
    fn the_true_deal_explains_the_play_better_than_a_random_one() {
        let config = InferenceConfig::default();
        let mut rng = StdRng::seed_from_u64(0xE71D);
        let (mut truth_total, mut sampled_total, mut compared, mut impossible) = (0.0, 0.0, 0, 0);
        for (truth, observer) in positions(6) {
            let view = view_for(&truth, observer);
            let Evidence::LogLikelihood(actual) =
                evidence_for_world(&view, &truth, observer, config)
            else {
                continue;
            };
            for _ in 0..3 {
                let Some(world) = sample_hidden_hands(&view, observer, &mut rng) else {
                    continue;
                };
                match evidence_for_world(&view, &world.play, observer, config) {
                    Evidence::LogLikelihood(sampled) => {
                        truth_total += actual;
                        sampled_total += sampled;
                        compared += 1;
                    }
                    Evidence::Inconsistent => impossible += 1,
                    Evidence::NotApplicable => {}
                }
            }
        }
        assert!(compared > 60, "only {compared} comparisons");
        assert!(
            truth_total > sampled_total,
            "true deals scored {truth_total:.1} in total, random ones {sampled_total:.1}"
        );
        // Not asserted, but worth seeing with --nocapture: how many random worlds
        // the replay proves impossible outright.
        println!("compared={compared} impossible={impossible}");
    }

    /// Resampling may only ever REORDER preference among worlds; it must hand
    /// back a world whenever the underlying sampler can.
    #[test]
    fn resampling_never_loses_a_world() {
        let config = InferenceConfig::default();
        let mut rng = StdRng::seed_from_u64(0x0BA7);
        for (truth, observer) in positions(3) {
            let view = view_for(&truth, observer);
            let world = sample_world_explaining_play(&view, observer, &mut rng, config, |rng| {
                sample_hidden_hands(&view, observer, rng)
            })
            .expect("the base sampler succeeds here, so resampling must too");
            // Whatever was chosen is a full, legal assignment of the same sizes.
            for player in truth.propagated().players() {
                assert_eq!(
                    world
                        .play
                        .hands()
                        .get(player.id)
                        .unwrap()
                        .values()
                        .sum::<usize>(),
                    truth
                        .hands()
                        .get(player.id)
                        .unwrap()
                        .values()
                        .sum::<usize>(),
                );
            }
            assert_eq!(
                world.play.hands().get(observer).unwrap(),
                truth.hands().get(observer).unwrap(),
                "the observer's own hand must be untouched"
            );
        }
    }
}
