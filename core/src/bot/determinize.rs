//! Card / void tracking and a determinizer for imperfect-information search.
//!
//! # Honesty invariant
//!
//! Everything in this module is derived only from the acting player's redacted
//! [`PlayPhase`]. Opponents' cards and a hidden kitty are represented there by
//! [`Card::Unknown`]; this module replaces those placeholders with one sampled
//! world. Sampling enforces the exact configured deck multiset, visible cards,
//! public removed cards, pile capacities, proven effective-suit voids, and the
//! rejected cards explicitly exposed by failed throws. It never consults the
//! real hidden hands or kitty.
//!
//! This is consistency with the constraints encoded here, not every inference a
//! perfect rules reasoner could derive. Week-1 feature controls independently add
//! bid ownership, authoritative compound-follow implications, failed-throw
//! `better_player` witnesses, and Finding-Friends occurrences; the frozen default
//! retains the earlier conservation/void/failed-card constraints.

use std::collections::HashMap;
use std::sync::Arc;

use rand::seq::{index, SliceRandom};
use rand::Rng;

use shengji_mechanics::hands::Hands;
use shengji_mechanics::trick::{PlayCards, PlayedCards, Trick, TrickFormat};
use shengji_mechanics::types::{Card, EffectiveSuit, PlayerID, Trump};

use crate::bot::enoch::EnochFeatures;
use crate::game_state::play_phase::{follow_proves_void, PlayPhase};
use crate::settings::GameMode;

/// A determinized "world": a complete assignment of every hidden card location
/// consistent with the public constraints encoded by [`Knowledge`].
pub struct DeterminizedWorld {
    pub play: PlayPhase,
}

/// Information available from a player's redacted view.
pub struct Knowledge {
    /// Every visible physical card. These copies are removed from the configured
    /// deck before hidden locations are filled.
    pub seen: HashMap<Card, usize>,
    /// Hard, publicly established per-seat effective-suit voids.
    pub voids: HashMap<PlayerID, Vec<EffectiveSuit>>,
    /// Number of unknown card placeholders in each opponent hand.
    pub hidden_counts: HashMap<PlayerID, usize>,
    /// Identity-hidden cards that have already left all hands. They consume
    /// configured physical copies but are never assigned back to a live hand.
    pub unknown_public_cards: usize,
    /// Public lower bounds on cards still held by a seat. A failed throw reveals
    /// every rejected card even though those cards return to the thrower's hand.
    pub known_holding: HashMap<PlayerID, HashMap<Card, usize>>,
    pub trump: Trump,
    /// Retained for public-card boss logic. Exact deck composition is used by
    /// the sampler itself; this count remains the compatibility summary used by
    /// existing heuristic features.
    pub num_decks: usize,
    /// Exact configured physical-copy counts, including short/joker-less and
    /// heterogeneous special decks. Shared behind an `Arc` with the owning
    /// `PlayPhase`'s cached deck invariants: this map is identical for every
    /// `Knowledge` built from the same hand, and rebuilding it per ply was a
    /// measurable share of bot CPU.
    pub configured_counts: Arc<HashMap<Card, usize>>,
    pub total_cards: usize,
    pub total_points: usize,
    pub total_trumps: usize,
}

fn observe_revealed_holding(
    holdings: &mut HashMap<PlayerID, HashMap<Card, usize>>,
    played: &PlayedCards,
) {
    // Fast path. This function is called for EVERY entry in the whole play
    // history on every rollout ply (see `Knowledge::infer_revealed_holdings`), so
    // at trick 20 it runs ~80 times per ply. Its only two effects are to subtract
    // from an ALREADY-EXISTING entry for this seat, and to record cards revealed
    // by a FAILED THROW. When neither applies there is provably nothing to do —
    // and that is the overwhelmingly common case, since failed throws are rare.
    // Returning here avoids two `HashMap` allocations per call.
    if played.bad_throw_cards.is_empty() && !holdings.contains_key(&played.id) {
        return;
    }
    let holding = holdings.entry(played.id).or_default();
    // Cards actually played leave the hand, including copies revealed by an
    // earlier failed throw. Counted in place rather than via `Card::count` so the
    // common path does not allocate a temporary map.
    if !holding.is_empty() {
        for card in played.cards.iter() {
            if let Some(known) = holding.get_mut(card) {
                *known = known.saturating_sub(1);
            }
        }
    }
    holding.retain(|_, count| *count > 0);
    // The rejected portion remains held. Repeated revelations are lower bounds,
    // so take the maximum rather than double-counting copies.
    for (card, count) in Card::count(played.bad_throw_cards.iter().copied()) {
        if card == Card::Unknown {
            continue;
        }
        let known = holding.entry(card).or_default();
        *known = (*known).max(count);
    }
}

impl Knowledge {
    /// Derive all honest information from a redacted play view.
    ///
    /// Full public memory is unconditional. It is a property of the observation,
    /// not of the root ranking policy or bot tier: every honest player saw every
    /// completed play and every off-suit follow.
    pub fn from_play_view(p: &PlayPhase, me: PlayerID) -> Self {
        Self::from_play_view_with_features(p, me, EnochFeatures::empty())
    }

    /// Feature-gated Week-1 counterpart. The default constructor above remains
    /// byte-for-byte Enoch-0 behavior; candidate evidence cannot leak into the
    /// frozen control arm.
    pub fn from_play_view_with_features(
        p: &PlayPhase,
        me: PlayerID,
        features: EnochFeatures,
    ) -> Self {
        let trump = p.trick().trump();
        // These five facts are constant for the whole hand, so they are derived
        // once per `PlayPhase` and shared (see `play_phase::DeckInvariants`).
        // Rebuilding them here used to cost ~25% of all bot CPU, because this
        // function runs once per ply of every rollout in every sampled world.
        let invariants = p.deck_invariants();
        let configured_counts = invariants
            .map(|i| Arc::clone(&i.counts))
            .unwrap_or_default();
        let total_cards = invariants.map(|i| i.total_cards).unwrap_or(0);
        let total_points = invariants.map(|i| i.total_points).unwrap_or(0);
        let total_trumps = invariants.map(|i| i.total_trumps).unwrap_or(0);
        let hands = p.hands();
        // Sized for every distinct card face up front: this map is rebuilt on
        // every rollout ply, and growing it from empty re-hashed its contents
        // three or four times per build.
        let mut seen: HashMap<Card, usize> = HashMap::with_capacity(64);
        let mut hidden_counts: HashMap<PlayerID, usize> =
            HashMap::with_capacity(p.propagated().players().len());
        let mut unknown_public_cards = 0usize;
        // Only the friend-revelation hypothesis reads this second tally, so it
        // is only built when that feature is on (it doubled the per-ply hashing
        // for every other caller).
        let track_public_plays = features.contains(EnochFeatures::FRIEND_REVELATION);
        let mut visible_public_plays: HashMap<Card, usize> = HashMap::new();

        let note_visible = |seen: &mut HashMap<Card, usize>, card: Card, count: usize| {
            if card != Card::Unknown {
                *seen.entry(card).or_insert(0) += count;
            }
        };

        // Treat only the observer's own held-card identities as visible, even if
        // this function is called on a materialized sampled world during a
        // rollout. Hand sizes are public, so every other seat contributes that
        // many hidden slots. This makes the observation boundary structural and
        // avoids an expensive deep redaction clone on every simulated ply.
        for player in p.propagated().players() {
            let Ok(hand) = hands.get(player.id) else {
                continue;
            };
            if player.id == me {
                for (&card, &count) in hand {
                    note_visible(&mut seen, card, count);
                }
            } else {
                hidden_counts.insert(player.id, hand.values().copied().sum());
            }
        }

        // Current table cards and the complete accumulated public history are
        // distinct locations: current cards enter the history only at trick end.
        for played in p.trick().played_cards() {
            for &card in &played.cards {
                if card == Card::Unknown {
                    unknown_public_cards += 1;
                } else {
                    note_visible(&mut seen, card, 1);
                    if track_public_plays {
                        *visible_public_plays.entry(card).or_default() += 1;
                    }
                }
            }
        }
        for (&card, &count) in p.played_this_hand() {
            if card == Card::Unknown {
                unknown_public_cards += count;
            } else {
                note_visible(&mut seen, card, count);
                if track_public_plays {
                    *visible_public_plays.entry(card).or_default() += count;
                }
            }
        }

        if track_public_plays {
            // A revealed friend proves the called occurrence left a hand even in
            // rooms that hide the completed play identities. Skipped occurrences
            // are public too. Fix only the deficit beyond already-visible plays;
            // the remaining anonymous positions stay sampled as out-of-hand
            // cards, so no player identity or unplayed holding is invented.
            let mut called_lower_bounds: HashMap<Card, usize> = HashMap::new();
            if let GameMode::FindingFriends { friends, .. } = p.game_mode() {
                for friend in friends {
                    let occurred = if friend.player_id.is_some() {
                        friend.initial_skip.saturating_add(1)
                    } else {
                        friend.initial_skip.saturating_sub(friend.skip)
                    };
                    let lower = called_lower_bounds.entry(friend.card).or_default();
                    *lower = (*lower).max(occurred);
                }
            }
            let mut bounds = called_lower_bounds.into_iter().collect::<Vec<_>>();
            bounds.sort_by_key(|(card, _)| card.as_char());
            for (card, lower_bound) in bounds {
                let visible = visible_public_plays.get(&card).copied().unwrap_or(0);
                let recovered = lower_bound
                    .saturating_sub(visible)
                    .min(unknown_public_cards);
                if recovered > 0 {
                    note_visible(&mut seen, card, recovered);
                    unknown_public_cards -= recovered;
                }
            }
        }

        // Out-of-hand piles may contain a mixture of known cards and Unknown
        // placeholders. Known copies are removed now; unknown positions become
        // explicit matching slots below.
        let (kitty, removed) = p.piles_for_determinization();
        // The exchanger legitimately saw the kitty. For every other observer,
        // ignore materialized identities even in a sampled world; its size remains
        // part of the hidden-location template. Removed cards are public.
        if p.exchanger() == me {
            for &card in kitty {
                note_visible(&mut seen, card, 1);
            }
        }
        for &card in removed {
            note_visible(&mut seen, card, 1);
        }

        let mut known_holding = Self::infer_revealed_holdings(p, me);
        if features.contains(EnochFeatures::BID_OWNERSHIP) {
            Self::merge_bid_holdings(p, me, &mut known_holding);
        }

        Knowledge {
            seen,
            voids: Self::infer_voids(p, me),
            hidden_counts,
            unknown_public_cards,
            known_holding,
            trump,
            num_decks: p.num_decks(),
            configured_counts,
            total_cards,
            total_points,
            total_trumps,
        }
    }

    /// A public bid proves that its owner held the shown physical copies at the
    /// time of the declaration. Only bids from the final exchange epoch by a
    /// non-exchanger are safe current-hand constraints: an earlier exchanger may
    /// have moved the card through the kitty. Copies publicly played since the
    /// bid are subtracted before the lower bound is merged.
    fn merge_bid_holdings(
        p: &PlayPhase,
        me: PlayerID,
        holdings: &mut HashMap<PlayerID, HashMap<Card, usize>>,
    ) {
        if !p.public_history_complete() {
            // An old snapshot has unattributed played cards. Any of them could
            // have consumed the declared copy, so no current lower bound is safe.
            return;
        }
        let Some(final_epoch) = p.public_bids().iter().map(|bid| bid.epoch).max() else {
            return;
        };
        let mut played_by_seat: HashMap<PlayerID, HashMap<Card, usize>> = HashMap::new();
        let mut unknown_by_seat: HashMap<PlayerID, usize> = HashMap::new();
        for played in p
            .public_play_history()
            .iter()
            .flatten()
            .chain(p.trick().played_cards())
        {
            let counts = played_by_seat.entry(played.id).or_default();
            for (card, count) in Card::count(played.cards.iter().copied()) {
                if card == Card::Unknown {
                    *unknown_by_seat.entry(played.id).or_default() += count;
                } else {
                    *counts.entry(card).or_default() += count;
                }
            }
        }

        for bid in p.public_bids() {
            if bid.epoch != final_epoch || bid.id == me || bid.id == p.exchanger() {
                continue;
            }
            let already_played = played_by_seat
                .get(&bid.id)
                .and_then(|cards| cards.get(&bid.card))
                .copied()
                .unwrap_or(0);
            let possibly_played_hidden = unknown_by_seat.get(&bid.id).copied().unwrap_or(0);
            let remaining = bid
                .count
                .saturating_sub(already_played.saturating_add(possibly_played_hidden));
            if remaining == 0 {
                continue;
            }
            let known = holdings
                .entry(bid.id)
                .or_default()
                .entry(bid.card)
                .or_default();
            *known = (*known).max(remaining);
        }
    }

    pub fn configured_copies(&self, card: Card) -> usize {
        self.configured_counts.get(&card).copied().unwrap_or(0)
    }

    /// Compatibility alias. Full public memory is now universal, so both
    /// constructors intentionally return identical knowledge.
    pub fn from_play_view_full_memory(p: &PlayPhase, me: PlayerID) -> Self {
        Self::from_play_view(p, me)
    }

    fn infer_revealed_holdings(
        p: &PlayPhase,
        me: PlayerID,
    ) -> HashMap<PlayerID, HashMap<Card, usize>> {
        let mut holdings = HashMap::new();
        for trick in p.public_play_history() {
            for played in trick {
                observe_revealed_holding(&mut holdings, played);
            }
        }
        for played in p.trick().played_cards() {
            observe_revealed_holding(&mut holdings, played);
        }
        holdings.remove(&me);
        holdings.retain(|_, cards| !cards.is_empty());
        holdings
    }

    /// Infer hard void constraints from all completed tricks plus the current
    /// in-progress trick. An off-suit card is observed only after the player has
    /// exhausted the led effective suit, so that suit cannot legally be assigned
    /// back to their remaining hand.
    fn infer_voids(p: &PlayPhase, me: PlayerID) -> HashMap<PlayerID, Vec<EffectiveSuit>> {
        let trump = p.trick().trump();
        let mut voids: HashMap<PlayerID, Vec<EffectiveSuit>> = HashMap::new();

        for (&pid, suits) in p.voids_this_hand() {
            if pid == me {
                continue;
            }
            for &suit in suits {
                let entry = voids.entry(pid).or_default();
                if !entry.contains(&suit) {
                    entry.push(suit);
                }
            }
        }

        // The current trick has not yet been folded into `voids_this_hand`.
        let played = p.trick().played_cards();
        if let Some(format) = p.trick().trick_format() {
            let led_suit = format.suit();
            for pc in played.iter().skip(1) {
                if pc.id == me {
                    continue;
                }
                if follow_proves_void(
                    pc,
                    trump,
                    led_suit,
                    format.is_rainbow(),
                    p.propagated().bomb_policy,
                ) {
                    let entry = voids.entry(pc.id).or_default();
                    if !entry.contains(&led_suit) {
                        entry.push(led_suit);
                    }
                }
            }
        }

        // Canonical order makes diagnostics and serialized state stable.
        for suits in voids.values_mut() {
            suits.sort_unstable();
            suits.dedup();
        }
        voids
    }

    /// Exact hidden multiset: configured cards minus every visible physical copy.
    fn hidden_pool(&self, configured_cards: &[Card]) -> Option<Vec<Card>> {
        let mut remaining_seen = self.seen.clone();
        let mut pool = Vec::with_capacity(configured_cards.len());
        for &card in configured_cards {
            match remaining_seen.get_mut(&card) {
                Some(count) if *count > 0 => *count -= 1,
                _ => pool.push(card),
            }
        }
        if remaining_seen.values().any(|&count| count != 0) {
            // The view claims a visible card copy that the configured decks do
            // not contain. Refuse to invent an impossible world.
            return None;
        }
        Some(pool)
    }
}

/// A hidden physical location a proposal model may score. Duplicate capacity
/// slots at one location receive the same model likelihood; exact matching still
/// owns conservation and hand-size constraints.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum HiddenCardLocation {
    Player(PlayerID),
    Kitty,
    /// A kitty position that is assumed NOT to hold a trump (see
    /// [`EnochFeatures::KITTY_INFERENCE`]): nobody who picks up the kitty buries
    /// trump back into it.
    TrumpFreeKitty,
    Removed,
    PublicPlayed,
}

/// Honest context exposed to an optional hidden-location proposal model.
pub struct AssignmentProposalContext<'a> {
    pub observer: PlayerID,
    pub trump: Trump,
    /// The same redacted view supplied to the determinizer. This gives a future
    /// proposal public role/score/rule context without creating another feature
    /// contract or granting access to the true world.
    pub view: &'a PlayPhase,
    pub public_play_history: &'a [Vec<PlayedCards>],
    pub current_trick: &'a [PlayedCards],
    pub voids: &'a HashMap<PlayerID, Vec<EffectiveSuit>>,
    pub hidden_counts: &'a HashMap<PlayerID, usize>,
    pub knowledge: &'a Knowledge,
}

/// Optional proposal over hidden card locations. The unnormalized log likelihood
/// only orders edges already admitted by the hard constraint solver. It can
/// neither introduce an impossible assignment nor remove a legal edge. Returning
/// `0.0` for every input is the neutral/uniform proposal.
pub trait HiddenAssignmentProposal: Send + Sync {
    fn log_weight(
        &self,
        context: &AssignmentProposalContext<'_>,
        card: Card,
        location: HiddenCardLocation,
    ) -> f64;

    /// Batched hook used by learned proposals so one inference scores every
    /// `(card, location)` edge in a sampled world. The default preserves the
    /// simple scalar implementation for heuristic/test proposals.
    fn batch_log_weights(
        &self,
        context: &AssignmentProposalContext<'_>,
        cards: &[Card],
        slots: &[HiddenCardLocation],
    ) -> Vec<Vec<f64>> {
        cards
            .iter()
            .map(|&card| {
                slots
                    .iter()
                    .map(|&location| {
                        if location_accepts(location, card, context.trump, context.voids) {
                            self.log_weight(context, card, location)
                        } else {
                            0.0
                        }
                    })
                    .collect()
            })
            .collect()
    }
}

fn location_accepts(
    location: HiddenCardLocation,
    card: Card,
    trump: Trump,
    voids: &HashMap<PlayerID, Vec<EffectiveSuit>>,
) -> bool {
    match location {
        HiddenCardLocation::Player(pid) => !voids
            .get(&pid)
            .map(|suits| suits.contains(&trump.effective_suit(card)))
            .unwrap_or(false),
        HiddenCardLocation::TrumpFreeKitty => trump.effective_suit(card) != EffectiveSuit::Trump,
        HiddenCardLocation::Kitty
        | HiddenCardLocation::Removed
        | HiddenCardLocation::PublicPlayed => true,
    }
}

/// Random weighted edge order for each card. Exponential-race keys yield a
/// uniform random permutation when all log weights are zero and favor locations
/// with higher proposed likelihood otherwise. Every hard-legal edge remains.
fn proposal_edge_order<R: Rng>(
    cards: &[Card],
    slots: &[HiddenCardLocation],
    context: &AssignmentProposalContext<'_>,
    log_weights: Option<&[Vec<f64>]>,
    rng: &mut R,
) -> Vec<Vec<usize>> {
    if log_weights.is_none() {
        // Fast neutral path used in production today: one uniformly shuffled slot
        // order plus the already shuffled card order. Avoid drawing O(cards ×
        // slots) random numbers per determinization until a proposal is enabled.
        let mut order = (0..slots.len()).collect::<Vec<_>>();
        order.shuffle(rng);
        return vec![order; cards.len()];
    }

    cards
        .iter()
        .enumerate()
        .map(|(card_idx, &card)| {
            let mut edges = slots
                .iter()
                .enumerate()
                .filter(|(_, &location)| {
                    location_accepts(location, card, context.trump, context.voids)
                })
                .map(|(slot_idx, &_location)| {
                    let raw = log_weights
                        .and_then(|weights| weights.get(card_idx))
                        .and_then(|weights| weights.get(slot_idx))
                        .copied()
                        .unwrap_or(0.0);
                    // Invalid model output is neutral. Clamping avoids numerical
                    // overflow and ensures no learned score becomes a hard mask.
                    let log_weight = if raw.is_finite() {
                        raw.clamp(-20.0, 20.0)
                    } else {
                        0.0
                    };
                    let weight = log_weight.exp();
                    let uniform_open = 1.0 - rng.gen::<f64>(); // (0, 1]
                    let priority = -uniform_open.ln() / weight;
                    (slot_idx, priority)
                })
                .collect::<Vec<_>>();
            edges.sort_by(|(a_idx, a), (b_idx, b)| a.total_cmp(b).then_with(|| a_idx.cmp(b_idx)));
            edges.into_iter().map(|(slot_idx, _)| slot_idx).collect()
        })
        .collect()
}

/// One augmenting-path step for exact card-to-location bipartite matching. Pile
/// slots accept any card; player slots reject cards in proven-void suits. Unlike
/// the former greedy fallback, this can rearrange earlier choices and therefore
/// never needs to violate a void merely because the first shuffled deal dead-ended.
#[allow(clippy::too_many_arguments)]
fn augment_card(
    card_idx: usize,
    cards: &[Card],
    slots: &[HiddenCardLocation],
    edge_order: &[Vec<usize>],
    trump: Trump,
    voids: &HashMap<PlayerID, Vec<EffectiveSuit>>,
    visited_slots: &mut [bool],
    slot_to_card: &mut [Option<usize>],
) -> bool {
    for &slot_idx in &edge_order[card_idx] {
        let location = slots[slot_idx];
        if visited_slots[slot_idx] || !location_accepts(location, cards[card_idx], trump, voids) {
            continue;
        }
        visited_slots[slot_idx] = true;
        let previous = slot_to_card[slot_idx];
        if previous.is_none()
            || augment_card(
                previous.unwrap(),
                cards,
                slots,
                edge_order,
                trump,
                voids,
                visited_slots,
                slot_to_card,
            )
        {
            slot_to_card[slot_idx] = Some(card_idx);
            return true;
        }
    }
    false
}

/// Exact uniform rejection sampler over labeled card copies and labeled slots.
/// A uniformly shuffled permutation conditioned on every edge being legal is a
/// uniform draw from feasible matchings. Late-hand void constraints often accept
/// quickly; pathological cases fall back to the feasibility matcher + MCMC below.
fn rejection_matching<R: Rng>(
    cards: &[Card],
    slots: &[HiddenCardLocation],
    trump: Trump,
    voids: &HashMap<PlayerID, Vec<EffectiveSuit>>,
    attempts: usize,
    rng: &mut R,
) -> Option<Vec<Option<usize>>> {
    let mut card_indices: Vec<usize> = (0..cards.len()).collect();
    for _ in 0..attempts {
        card_indices.shuffle(rng);
        if slots
            .iter()
            .zip(&card_indices)
            .all(|(&location, &card_idx)| location_accepts(location, cards[card_idx], trump, voids))
        {
            return Some(card_indices.iter().copied().map(Some).collect());
        }
    }
    None
}

fn safe_log_weight(log_weights: Option<&[Vec<f64>]>, card: usize, slot: usize) -> f64 {
    log_weights
        .and_then(|weights| weights.get(card))
        .and_then(|weights| weights.get(slot))
        .copied()
        .filter(|weight| weight.is_finite())
        .unwrap_or(0.0)
        .clamp(-20.0, 20.0)
}

/// Metropolis permutation moves over an already-feasible matching. The neutral
/// target is uniform over legal labeled assignments; with a proposal it targets
/// the product of the proposal's legal edge weights. Multi-slot permutations
/// permit alternating cycles that pair swaps alone cannot traverse. This is a
/// bounded mixing fallback—not a proof of an exact posterior—and is deliberately
/// preceded by exact rejection sampling whenever that succeeds.
fn refine_matching<R: Rng>(
    cards: &[Card],
    slots: &[HiddenCardLocation],
    trump: Trump,
    voids: &HashMap<PlayerID, Vec<EffectiveSuit>>,
    log_weights: Option<&[Vec<f64>]>,
    rng: &mut R,
    slot_to_card: &mut [Option<usize>],
) {
    let n = slots.len();
    if n < 2 {
        return;
    }
    let steps = n.saturating_mul(24).min(50_000);
    let max_width = n.min(8);
    for _ in 0..steps {
        let width = if max_width == 2 {
            2
        } else {
            rng.gen_range(2..=max_width)
        };
        let selected = index::sample(rng, n, width).into_vec();
        let mut proposed_cards: Vec<usize> = selected
            .iter()
            .filter_map(|&slot| slot_to_card[slot])
            .collect();
        if proposed_cards.len() != width {
            continue;
        }
        proposed_cards.shuffle(rng);
        if !selected
            .iter()
            .zip(&proposed_cards)
            .all(|(&slot, &card_idx)| location_accepts(slots[slot], cards[card_idx], trump, voids))
        {
            continue;
        }

        let log_ratio: f64 = selected
            .iter()
            .zip(&proposed_cards)
            .map(|(&slot, &new_card)| {
                let old_card = slot_to_card[slot].expect("matching slot is populated");
                safe_log_weight(log_weights, new_card, slot)
                    - safe_log_weight(log_weights, old_card, slot)
            })
            .sum();
        if log_ratio >= 0.0 || rng.gen::<f64>() < log_ratio.exp() {
            for (&slot, &card_idx) in selected.iter().zip(&proposed_cards) {
                slot_to_card[slot] = Some(card_idx);
            }
        }
    }
}

fn materialize_unknowns(template: &[Card], sampled: Vec<Card>) -> Option<Vec<Card>> {
    let mut sampled = sampled.into_iter();
    let mut result = Vec::with_capacity(template.len());
    for &card in template {
        result.push(if card == Card::Unknown {
            sampled.next()?
        } else {
            card
        });
    }
    if sampled.next().is_some() {
        return None;
    }
    Some(result)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PublicPlayEvidence {
    id: PlayerID,
    cards: Vec<Card>,
    bad_throw_cards: Vec<Card>,
}

fn public_play_evidence(view: &PlayPhase) -> Vec<PublicPlayEvidence> {
    view.public_play_history()
        .iter()
        .flat_map(|trick| trick.iter())
        .chain(view.trick().played_cards().iter())
        .map(|played| PublicPlayEvidence {
            id: played.id,
            cards: played.cards.clone(),
            bad_throw_cards: played.bad_throw_cards.clone(),
        })
        .collect()
}

/// One complete, jointly constrained hypothesis for the cards that remain out
/// of the observer's sight. A particle stores whole locations, rather than
/// independent per-card marginals, so deck conservation, hand capacities,
/// exposed failed-throw holdings, and suit voids remain true together. It does
/// not add the omitted bid, compound-follow, or `better_player` implications
/// selected by the per-search Week-1 evidence mask.
#[derive(Clone, Debug)]
struct HiddenParticle {
    hands: HashMap<PlayerID, Vec<Card>>,
    kitty: Vec<Card>,
    removed: Vec<Card>,
}

impl HiddenParticle {
    fn from_world(
        view: &PlayPhase,
        knowledge: &Knowledge,
        world: &DeterminizedWorld,
    ) -> Option<Self> {
        let mut hands = HashMap::new();
        for &pid in knowledge.hidden_counts.keys() {
            let cards = world
                .play
                .hands()
                .get(pid)
                .ok()?
                .iter()
                .flat_map(|(&card, &count)| std::iter::repeat_n(card, count))
                .collect::<Vec<_>>();
            hands.insert(pid, cards);
        }
        let (kitty_template, removed_template) = view.piles_for_determinization();
        let (world_kitty, world_removed) = world.play.piles_for_determinization();
        if kitty_template.len() != world_kitty.len()
            || removed_template.len() != world_removed.len()
        {
            return None;
        }
        let kitty = kitty_template
            .iter()
            .zip(world_kitty)
            .filter_map(|(&template, &card)| (template == Card::Unknown).then_some(card))
            .collect();
        let removed = removed_template
            .iter()
            .zip(world_removed)
            .filter_map(|(&template, &card)| (template == Card::Unknown).then_some(card))
            .collect();
        let particle = Self {
            hands,
            kitty,
            removed,
        };
        particle.is_compatible(view, knowledge).then_some(particle)
    }

    fn observe(&mut self, observer: PlayerID, evidence: &[PublicPlayEvidence]) -> bool {
        for play in evidence {
            if play.id == observer {
                continue;
            }
            let Some(hand) = self.hands.get_mut(&play.id) else {
                return false;
            };
            for &card in &play.cards {
                if card == Card::Unknown {
                    // Identity-hidden play requires a combinatorial transition,
                    // not an arbitrary deletion. Drop the particle and let the
                    // exact fresh sampler handle that uncommon ruleset.
                    return false;
                }
                let Some(index) = hand.iter().position(|held| *held == card) else {
                    return false;
                };
                hand.swap_remove(index);
            }
        }
        true
    }

    fn is_compatible(&self, view: &PlayPhase, knowledge: &Knowledge) -> bool {
        let (kitty_template, removed_template) = view.piles_for_determinization();
        if self.kitty.len()
            != kitty_template
                .iter()
                .filter(|card| **card == Card::Unknown)
                .count()
            || self.removed.len()
                != removed_template
                    .iter()
                    .filter(|card| **card == Card::Unknown)
                    .count()
        {
            return false;
        }

        let mut accounted = knowledge.seen.clone();
        for (&pid, &expected) in &knowledge.hidden_counts {
            let Some(cards) = self.hands.get(&pid) else {
                return false;
            };
            if cards.len() != expected
                || cards.iter().any(|&card| {
                    card == Card::Unknown
                        || !location_accepts(
                            HiddenCardLocation::Player(pid),
                            card,
                            knowledge.trump,
                            &knowledge.voids,
                        )
                })
            {
                return false;
            }
            let held = Card::count(cards.iter().copied());
            if knowledge.known_holding.get(&pid).is_some_and(|required| {
                required
                    .iter()
                    .any(|(card, count)| held.get(card).copied().unwrap_or(0) < *count)
            }) {
                return false;
            }
            for (&card, &count) in &held {
                *accounted.entry(card).or_default() += count;
            }
        }
        if self.hands.len() != knowledge.hidden_counts.len()
            || self
                .kitty
                .iter()
                .chain(&self.removed)
                .any(|card| *card == Card::Unknown)
        {
            return false;
        }
        for &card in self.kitty.iter().chain(&self.removed) {
            *accounted.entry(card).or_default() += 1;
        }
        accounted == *knowledge.configured_counts
    }

    fn materialize(&self, view: &PlayPhase, knowledge: &Knowledge) -> Option<DeterminizedWorld> {
        if !self.is_compatible(view, knowledge) {
            return None;
        }
        let mut hands = Hands::new(view.propagated().players().iter().map(|player| player.id));
        hands.set_trump(knowledge.trump);
        for player in view.propagated().players() {
            let visible = view
                .hands()
                .get(player.id)
                .ok()?
                .iter()
                .filter(|(card, _)| **card != Card::Unknown)
                .flat_map(|(&card, &count)| std::iter::repeat_n(card, count));
            hands.add(player.id, visible).ok()?;
            if let Some(hidden) = self.hands.get(&player.id) {
                hands.add(player.id, hidden.iter().copied()).ok()?;
            }
        }
        let (kitty_template, removed_template) = view.piles_for_determinization();
        let kitty = materialize_unknowns(kitty_template, self.kitty.clone())?;
        let removed = materialize_unknowns(removed_template, self.removed.clone())?;
        Some(DeterminizedWorld {
            play: view.clone_with_determinized_cards(hands, kitty, removed),
        })
    }
}

/// Experimental sequential Monte-Carlo approximation scoped to one observer
/// and one hand.
///
/// New public plays condition every retained whole-world particle by removing
/// the revealed cards from the hypothesized holder. Incompatible particles are
/// discarded; survivors are revalidated against the current exact hard
/// constraints. Fresh joint-matching samples continuously rejuvenate the
/// reservoir. The current reveal transition is not multiplicity-weighted for
/// duplicate physical copies, so this is not an exact posterior and must remain
/// behind an explicit runtime opt-in. This type contains no true hidden state.
pub struct PersistentBelief {
    observer: PlayerID,
    evidence: Vec<PublicPlayEvidence>,
    particles: Vec<HiddenParticle>,
    capacity: usize,
    fresh_samples_seen: usize,
}

impl PersistentBelief {
    pub fn new(observer: PlayerID, capacity: usize) -> Self {
        Self {
            observer,
            evidence: Vec::new(),
            particles: Vec::new(),
            capacity: capacity.max(1),
            fresh_samples_seen: 0,
        }
    }

    fn synchronize(&mut self, view: &PlayPhase, knowledge: &Knowledge) {
        let evidence = public_play_evidence(view);
        let extends_previous = evidence.len() >= self.evidence.len()
            && evidence[..self.evidence.len()] == self.evidence;
        if !extends_previous {
            // A takeback, restored older snapshot, or a colliding cache key must
            // never be interpreted as negative evidence about hidden cards.
            self.particles.clear();
            self.fresh_samples_seen = 0;
        } else {
            let new_evidence = &evidence[self.evidence.len()..];
            let evidence_changed = !new_evidence.is_empty();
            let previous_len = self.particles.len();
            let observer = self.observer;
            self.particles.retain_mut(|particle| {
                particle.observe(observer, new_evidence) && particle.is_compatible(view, knowledge)
            });
            if evidence_changed || self.particles.len() != previous_len {
                // Counts from the pre-conditioning reservoir are not valid for
                // replacement probabilities in the newly conditioned set.
                self.fresh_samples_seen = self.particles.len();
            }
        }
        self.evidence = evidence;
    }

    fn insert<R: Rng>(&mut self, particle: HiddenParticle, rng: &mut R) {
        self.fresh_samples_seen = self.fresh_samples_seen.saturating_add(1);
        if self.particles.len() < self.capacity {
            self.particles.push(particle);
            return;
        }
        // Reservoir replacement prevents early-hand particles from permanently
        // monopolizing the set as fresh exact assignments arrive.
        let index = rng.gen_range(0..self.fresh_samples_seen);
        if index < self.capacity {
            self.particles[index] = particle;
        }
    }

    fn existing_world<R: Rng>(
        &self,
        view: &PlayPhase,
        knowledge: &Knowledge,
        rng: &mut R,
    ) -> Option<DeterminizedWorld> {
        self.particles.choose(rng)?.materialize(view, knowledge)
    }

    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }
}

fn restore_public_play(
    hands: &mut HashMap<PlayerID, HashMap<Card, usize>>,
    tainted: &mut Vec<PlayerID>,
    played: &PlayedCards,
) {
    if played.cards.contains(&Card::Unknown) {
        if !tainted.contains(&played.id) {
            tainted.push(played.id);
        }
        return;
    }
    let hand = hands.entry(played.id).or_default();
    for (card, count) in Card::count(played.cards.iter().copied()) {
        *hand.entry(card).or_default() += count;
    }
}

fn witness_can_halt_throw(
    view: &PlayPhase,
    hands: &HashMap<PlayerID, HashMap<Card, usize>>,
    leader: &PlayedCards,
    witness: PlayerID,
) -> bool {
    if witness == leader.id
        || leader.bad_throw_cards.is_empty()
        || leader
            .cards
            .iter()
            .chain(&leader.bad_throw_cards)
            .any(|card| *card == Card::Unknown)
    {
        return false;
    }
    let Some(leader_hand) = hands.get(&leader.id) else {
        return false;
    };
    let Some(witness_hand) = hands.get(&witness) else {
        return false;
    };
    let Some(attempted_format) = leader.attempted_format.as_ref() else {
        // Older public histories did not retain a human's format hint. Replaying
        // with a newly chosen decomposition could false-reject the true deal, so
        // omit this correlated constraint for that historical event.
        return true;
    };
    let mut mechanics_hands = Hands::new([leader.id, witness]);
    mechanics_hands.set_trump(view.trump());
    let leader_cards = Card::cards(leader_hand.iter()).copied().collect::<Vec<_>>();
    let witness_cards = Card::cards(witness_hand.iter())
        .copied()
        .collect::<Vec<_>>();
    if mechanics_hands.add(leader.id, leader_cards).is_err()
        || mechanics_hands.add(witness, witness_cards).is_err()
    {
        return false;
    }
    let mut attempted = leader.cards.clone();
    attempted.extend_from_slice(&leader.bad_throw_cards);
    let rules = view.propagated();
    let mut trick = Trick::new(view.trump(), [leader.id, witness], rules.bomb_policy);
    if trick
        .play_cards(PlayCards {
            id: leader.id,
            hands: &mut mechanics_hands,
            cards: &attempted,
            trick_draw_policy: rules.trick_draw_policy,
            throw_eval_policy: rules.throw_evaluation_policy,
            format_hint: Some(attempted_format.units()),
            hide_throw_halting_player: false,
            tractor_requirements: rules.tractor_requirements,
            bomb_policy: rules.bomb_policy,
            compound_formats: rules.compound_formats.clone(),
        })
        .is_err()
    {
        return false;
    }
    trick
        .played_cards()
        .first()
        .and_then(|played| played.better_player)
        == Some(witness)
}

fn validate_public_trick_reverse(
    view: &PlayPhase,
    plays: &[PlayedCards],
    format: Option<&TrickFormat>,
    hands: &mut HashMap<PlayerID, HashMap<Card, usize>>,
    tainted: &mut Vec<PlayerID>,
    features: EnochFeatures,
) -> bool {
    for (index, played) in plays.iter().enumerate().rev() {
        restore_public_play(hands, tainted, played);
        if index > 0
            && features.contains(EnochFeatures::COMPOUND_FOLLOW)
            && !tainted.contains(&played.id)
        {
            let Some(format) = format else {
                // An old snapshot lacks the authoritative decomposition. It is
                // safer to omit this evidence than reconstruct a potentially
                // different user-selected throw format.
                continue;
            };
            let Some(hand) = hands.get(&played.id) else {
                return false;
            };
            if !format.is_legal_play(
                hand,
                &played.cards,
                view.propagated().trick_draw_policy,
                view.propagated().bomb_policy,
            ) {
                return false;
            }
        }
        if index == 0 && features.contains(EnochFeatures::FAILED_THROW_WITNESS) {
            if let Some(witness) = played.better_player {
                if !tainted.contains(&played.id)
                    && !tainted.contains(&witness)
                    && !witness_can_halt_throw(view, hands, played, witness)
                {
                    return false;
                }
            }
        }
    }
    true
}

fn friend_revelation_is_consistent(view: &PlayPhase) -> bool {
    let GameMode::FindingFriends { friends, .. } = view.game_mode() else {
        return true;
    };
    let public_plays = view
        .public_play_history()
        .iter()
        .flatten()
        .chain(view.trick().played_cards())
        .collect::<Vec<_>>();
    if public_plays
        .iter()
        .any(|played| played.cards.contains(&Card::Unknown))
    {
        return true;
    }
    friends.iter().all(|friend| {
        let owners = public_plays
            .iter()
            .flat_map(|played| {
                played
                    .cards
                    .iter()
                    .filter(move |card| **card == friend.card)
                    .map(move |_| played.id)
            })
            .collect::<Vec<_>>();
        match friend.player_id {
            // NoDoubleJoin can consume one or more called occurrences without
            // assigning this slot. A later occurrence may therefore be the one
            // that publicly revealed `owner`.
            Some(owner) => owners
                .iter()
                .skip(friend.initial_skip)
                .any(|candidate| *candidate == owner),
            // Under NoDoubleJoin a called occurrence by somebody already on the
            // landlord team intentionally leaves `player_id` unset. Absence is
            // therefore not a hard negative ownership constraint.
            None => true,
        }
    })
}

fn history_constraints_satisfied(
    view: &PlayPhase,
    world: &PlayPhase,
    features: EnochFeatures,
) -> bool {
    if features.contains(EnochFeatures::FRIEND_REVELATION) && !friend_revelation_is_consistent(view)
    {
        return false;
    }
    if !features.contains(EnochFeatures::COMPOUND_FOLLOW)
        && !features.contains(EnochFeatures::FAILED_THROW_WITNESS)
    {
        return true;
    }

    let mut hands = HashMap::new();
    for player in world.propagated().players() {
        let Ok(hand) = world.hands().get(player.id) else {
            return false;
        };
        hands.insert(
            player.id,
            hand.iter()
                .filter(|(card, _)| **card != Card::Unknown)
                .map(|(card, count)| (*card, *count))
                .collect(),
        );
    }
    let mut tainted = Vec::new();
    if !validate_public_trick_reverse(
        view,
        view.trick().played_cards(),
        view.trick().trick_format(),
        &mut hands,
        &mut tainted,
        features,
    ) {
        return false;
    }
    for (index, plays) in view.public_play_history().iter().enumerate().rev() {
        let format = view
            .public_trick_formats()
            .get(index)
            .and_then(Option::as_ref);
        if !validate_public_trick_reverse(view, plays, format, &mut hands, &mut tainted, features) {
            return false;
        }
    }
    true
}

/// Draw from an experimental persistent-particle approximation mixed with fresh
/// joint constrained samples. Retained-particle reuse is biased for duplicate
/// card identities until reveal conditioning is multiplicity-weighted. The
/// public search entry point therefore calls this only after
/// `SHENGJI_PERSISTENT_BELIEF=1`. Learned proposals use fresh inference because
/// their score changes with every new schema-v2 history row.
pub fn sample_hidden_hands_with_persistent_belief<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    proposal: Option<&dyn HiddenAssignmentProposal>,
    belief: &mut PersistentBelief,
) -> Option<DeterminizedWorld> {
    if belief.observer != me {
        return None;
    }
    let knowledge = Knowledge::from_play_view(view, me);
    belief.synchronize(view, &knowledge);

    if proposal.is_none() && !belief.particles.is_empty() && rng.gen_ratio(1, 3) {
        if let Some(world) = belief.existing_world(view, &knowledge, rng) {
            return Some(world);
        }
    }

    let fresh = sample_hidden_hands_with_proposal(view, me, rng, proposal);
    if let Some(world) = fresh {
        if let Some(particle) = HiddenParticle::from_world(view, &knowledge, &world) {
            belief.insert(particle, rng);
        }
        return Some(world);
    }
    if proposal.is_none() {
        belief.existing_world(view, &knowledge, rng)
    } else {
        None
    }
}

/// Sample a complete assignment of all hidden cards to opponent hands, kitty,
/// and (if redacted) removed-card positions.
///
/// Returns `None` when the redacted state and configured deck have no assignment
/// satisfying all capacities and hard void constraints. Callers should then use
/// their policy-prior fallback; impossible evidence is never silently relaxed.
pub fn sample_hidden_hands<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
) -> Option<DeterminizedWorld> {
    sample_hidden_hands_with_proposal(view, me, rng, None)
}

/// Sample with an optional belief proposal. Proposal weights change posterior
/// preference only; the same exact matcher enforces all public hard constraints.
pub fn sample_hidden_hands_with_proposal<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    proposal: Option<&dyn HiddenAssignmentProposal>,
) -> Option<DeterminizedWorld> {
    sample_hidden_hands_with_proposal_and_features(view, me, rng, proposal, EnochFeatures::empty())
}

/// Sample a world under an explicit Enoch-1 public-evidence ablation. Correlated
/// history constraints are rejection conditions over otherwise exact physical
/// assignments. The caller owns the bounded retry/deadline loop, so one rejected
/// assignment cannot overrun a decision budget invisibly.
pub fn sample_hidden_hands_with_features<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    features: EnochFeatures,
) -> Option<DeterminizedWorld> {
    sample_hidden_hands_with_features_and_proposal(view, me, rng, features, None)
}

/// Feature-aware sampler with the same optional learned proposal used by the
/// control path. This keeps hard-evidence ablations from silently changing the
/// base assignment distribution whenever a proposal artifact is loaded.
pub fn sample_hidden_hands_with_features_and_proposal<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    features: EnochFeatures,
    proposal: Option<&dyn HiddenAssignmentProposal>,
) -> Option<DeterminizedWorld> {
    sample_hidden_hands_with_proposal_and_features(view, me, rng, proposal, features)
}

/// How many freshly sampled worlds [`sample_hidden_hands_with_kitty_inference`]
/// will try to reconcile with the burial model before giving up and returning a
/// plain constraint-consistent world.
/// Uniform holdings tried against the exact burial test before giving up on
/// it. A try is cheap next to the rollouts a world is then used for, and mid-
/// hand most holdings fail the test, so this is generous: at six, more than
/// half of mid-hand worlds fell through to the approximation below.
const KITTY_INFERENCE_ATTEMPTS: usize = 24;
/// Trump-free-kitty holdings drawn for the approximate stage.
const KITTY_INFERENCE_APPROX_ATTEMPTS: usize = 6;

/// How the base sampler should lay out one draw.
#[derive(Clone, Copy, Default)]
struct BaseSample {
    /// Hidden kitty positions only accept non-trump cards.
    trump_free_kitty: bool,
    /// Do NOT hold this seat's hand to the suits it has shown out of. Only for a
    /// caller that treats `hand ∪ kitty` as one pool and re-divides it, and
    /// enforces those voids on the result: a seat that buried its whole holding
    /// in a suit is void in it BECAUSE those cards are in the pool. Barring them
    /// from the hand positions would let them into the pool only through the
    /// eight kitty positions, and so under-weight exactly those holdings.
    pooled_with_kitty: Option<PlayerID>,
}

/// The cards the seat that handled the kitty would have buried out of `pool`
/// (its 25 dealt cards plus the 8 it picked up).
///
/// Which policy to use is PUBLIC knowledge: a bot seat's tier is shown to every
/// player, and each tier buries with a fixed, deterministic rule. A human is
/// modelled with the Enoch rule, which was transcribed from a strong human
/// player's kitty discipline (keep every trump and ace, void a short side suit,
/// bury points only in proportion to the hand's strength).
fn modelled_burial(view: &PlayPhase, exchanger: PlayerID, pool: &[Card]) -> Vec<Card> {
    use crate::bot::{heuristics, BotDifficulty};
    let kitty_size = view.kitty_size();
    match view.propagated().is_bot(exchanger) {
        Some(BotDifficulty::Easy | BotDifficulty::Expert) => {
            heuristics::choose_kitty(pool, view.trump(), kitty_size)
        }
        Some(BotDifficulty::Enoch | BotDifficulty::Grandmaster | BotDifficulty::Omniscient)
        | None => heuristics::choose_kitty_enoch(pool, view.trump(), kitty_size),
    }
}

/// How the burial rule is conditioned on the cards the exchanger has already
/// been seen to play (cards it demonstrably KEPT).
#[derive(Clone, Copy, PartialEq, Eq)]
enum BurialConditioning {
    /// Apply the rule to the exchanger's whole original holding — unplayed
    /// cards, kitty AND the cards it has played — and accept the sample only if
    /// the rule buries none of the played cards. Exact, but as the hand goes on
    /// fewer and fewer uniformly drawn holdings survive that test.
    Exact,
    /// Apply the rule only to the cards whose location is still unknown
    /// (unplayed cards + kitty). Always produces a split, and still keeps what
    /// matters most — no trumps or aces in the kitty, low side cards buried —
    /// but it sees the played cards' suits as shorter than they were. Used when
    /// `Exact` has rejected every sample.
    UnplayedOnly,
}

/// Why a sampled world could not be reconciled with the burial model.
enum KittyResplit {
    /// The position gives the model nothing to say (the observer buried the
    /// kitty itself, part of it is public, or play history is unavailable).
    /// Retrying cannot help.
    NotApplicable,
    /// THIS sampled world contradicts the model — the model would have buried a
    /// card the exchanger has since been seen to play, or would have kept a card
    /// of a suit the exchanger has shown out of. Another sample may fit.
    Contradicted,
    Resplit(Box<PlayPhase>),
}

/// Re-divide one sampled world's `exchanger hand ∪ kitty` the way the exchanger
/// would actually have divided it.
///
/// The base sampler deals the hidden cards uniformly, so it treats the kitty as
/// eight random cards and the exchanger as an average hand. Neither is true:
/// the exchanger picked the kitty up, kept what it wanted and buried the rest.
/// At the opening lead that makes a large difference to exactly the facts a
/// search needs — over 600 dealt hands the exchanger really held 11.6 trumps
/// (the uniform belief: 8.3), the kitty really held none (belief: 2.7), and the
/// exchanger had already voided a side suit in 77% of deals (belief: ~0%).
///
/// The honest posterior is "a uniformly random 33-card holding, split by the
/// burial rule, consistent with everything seen since". This draws from it by
/// taking the uniform sample's 33 cards and re-applying the rule, rejecting
/// samples the subsequent play has ruled out.
/// Whether the burial model has anything to say from this seat: somebody else
/// buried a kitty that is still wholly hidden, and everything that seat has
/// played since is on record.
fn kitty_model_applies(view: &PlayPhase, me: PlayerID) -> bool {
    let exchanger = view.exchanger();
    let (kitty_template, _) = view.piles_for_determinization();
    exchanger != me
        && !kitty_template.is_empty()
        && kitty_template.iter().all(|card| *card == Card::Unknown)
        && view.public_history_complete()
        && !view
            .public_play_history()
            .iter()
            .flatten()
            .chain(view.trick().played_cards())
            .any(|entry| entry.id == exchanger && entry.cards.contains(&Card::Unknown))
}

fn resplit_exchanger_and_kitty(
    view: &PlayPhase,
    me: PlayerID,
    world: &PlayPhase,
    knowledge: &Knowledge,
    conditioning: BurialConditioning,
) -> KittyResplit {
    let exchanger = view.exchanger();
    let (kitty_template, _) = view.piles_for_determinization();
    if !kitty_model_applies(view, me) {
        return KittyResplit::NotApplicable;
    }

    // Everything the exchanger has been seen to play came out of the hand it
    // KEPT, so it constrains what could have been buried.
    let mut played: Vec<Card> = Vec::new();
    for entry in view
        .public_play_history()
        .iter()
        .flatten()
        .chain(view.trick().played_cards())
        .filter(|entry| entry.id == exchanger)
    {
        if entry.cards.contains(&Card::Unknown) {
            return KittyResplit::NotApplicable;
        }
        played.extend(entry.cards.iter().copied());
    }

    let Ok(sampled_hand) = world.hands().get(exchanger) else {
        return KittyResplit::NotApplicable;
    };
    let (sampled_kitty, sampled_removed) = world.piles_for_determinization();
    let mut available: HashMap<Card, usize> = sampled_hand.clone();
    for &card in sampled_kitty {
        *available.entry(card).or_default() += 1;
    }
    let mut pool: Vec<Card> = Card::cards(available.iter()).copied().collect();
    if conditioning == BurialConditioning::Exact {
        pool.extend(played.iter().copied());
    }
    // The burial rule breaks ties by position, so hand it a canonical order
    // rather than a hash-map iteration order.
    pool.sort_by_key(|card| card.as_char());

    let buried = modelled_burial(view, exchanger, &pool);
    if buried.len() != kitty_template.len() {
        return KittyResplit::Contradicted;
    }
    for &card in &buried {
        match available.get_mut(&card) {
            Some(count) if *count > 0 => *count -= 1,
            // Only reachable through a card the exchanger has PLAYED: the rule
            // would have buried it, yet it was demonstrably kept.
            _ => return KittyResplit::Contradicted,
        }
    }
    available.retain(|_, count| *count > 0);

    // What is left is the exchanger's hand. It must still respect everything
    // public: no card of a suit it has shown out of, and every card a failed
    // throw exposed.
    if available.keys().any(|&card| {
        !location_accepts(
            HiddenCardLocation::Player(exchanger),
            card,
            knowledge.trump,
            &knowledge.voids,
        )
    }) {
        return KittyResplit::Contradicted;
    }
    if knowledge
        .known_holding
        .get(&exchanger)
        .is_some_and(|required| {
            required
                .iter()
                .any(|(card, count)| available.get(card).copied().unwrap_or(0) < *count)
        })
    {
        return KittyResplit::Contradicted;
    }

    let mut hands = Hands::new(view.propagated().players().iter().map(|p| p.id));
    hands.set_trump(knowledge.trump);
    for player in view.propagated().players() {
        let cards: Vec<Card> = if player.id == exchanger {
            Card::cards(available.iter()).copied().collect()
        } else {
            match world.hands().get(player.id) {
                Ok(hand) => Card::cards(hand.iter()).copied().collect(),
                Err(_) => return KittyResplit::NotApplicable,
            }
        };
        if hands.add(player.id, cards).is_err() {
            return KittyResplit::NotApplicable;
        }
    }
    KittyResplit::Resplit(Box::new(view.clone_with_determinized_cards(
        hands,
        buried,
        sampled_removed.to_vec(),
    )))
}

/// How a world returned by [`sample_hidden_hands_with_kitty_inference`] relates
/// to the burial model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurialFit {
    /// A draw from the modelled posterior: a uniform holding that the burial
    /// rule splits consistently with everything the exchanger has played.
    Exact,
    /// The rule was applied, but to a biased proposal (trump-free kitty
    /// positions, not reweighted) and possibly to the unplayed cards only.
    Approximate,
    /// An ordinary constraint-consistent world: the model had nothing to say,
    /// or nothing sampled fit it.
    NotApplied,
}

impl BurialFit {
    pub fn applied(self) -> bool {
        self != BurialFit::NotApplied
    }
}

/// Sample a hidden world whose kitty is what its holder would have buried (the
/// [`EnochFeatures::KITTY_INFERENCE`] hypothesis). See
/// [`resplit_exchanger_and_kitty`] for the model and the measurements behind it.
///
/// Returns the world and how the burial model was applied to it. When no
/// sampled world fits the model within [`KITTY_INFERENCE_ATTEMPTS`] tries — or
/// the model has nothing to say about this position — the result is an ordinary
/// constraint-consistent sample, so this can never return fewer worlds than the
/// base sampler does.
///
/// HONEST: it reads `view` (the observer's own redacted state) and the public
/// tier of the exchanging seat, and nothing else.
pub fn sample_hidden_hands_with_kitty_inference<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    features: EnochFeatures,
    proposal: Option<&dyn HiddenAssignmentProposal>,
) -> Option<(DeterminizedWorld, BurialFit)> {
    let base_features = features.without(EnochFeatures::KITTY_INFERENCE);
    let plain = BaseSample::default();
    if !kitty_model_applies(view, me) {
        return sample_hidden_hands_inner(view, me, rng, proposal, base_features, plain)
            .map(|world| (world, BurialFit::NotApplied));
    }
    let knowledge = Knowledge::from_play_view_with_features(view, me, base_features);
    let accept = |play: PlayPhase, fit: BurialFit| {
        history_constraints_satisfied(view, &play, base_features)
            .then_some((DeterminizedWorld { play }, fit))
    };
    // The exchanger's hand and the kitty are drawn as ONE pool (see
    // `BaseSample::pooled_with_kitty`); the re-split enforces its voids. Such a
    // draw is never returned as it stands.
    let pooled = Some(view.exchanger());

    // 1. EXACT. The exchanger's original 33 cards were a uniform draw (bidding
    //    aside — see the module notes), so a uniform draw of its still-hidden
    //    cards, split by the rule and kept only when that split is consistent
    //    with everything it has played and shown since, is a draw from that
    //    posterior.
    for _ in 0..KITTY_INFERENCE_ATTEMPTS {
        let Some(world) = sample_hidden_hands_inner(
            view,
            me,
            rng,
            proposal,
            base_features,
            BaseSample {
                trump_free_kitty: false,
                pooled_with_kitty: pooled,
            },
        ) else {
            break;
        };
        match resplit_exchanger_and_kitty(
            view,
            me,
            &world.play,
            &knowledge,
            BurialConditioning::Exact,
        ) {
            KittyResplit::Resplit(play) => {
                if let Some(accepted) = accept(*play, BurialFit::Exact) {
                    return Some(accepted);
                }
            }
            KittyResplit::NotApplicable => break,
            KittyResplit::Contradicted => {}
        }
    }

    // 2. APPROXIMATE. Deep into a hand few uniform draws survive step 1: the
    //    exchanger has played many cards, and a uniform draw of the rest usually
    //    gives it so many trumps that the rule would have had to bury cards it
    //    is known to have kept. Those rejections are information — its
    //    remaining cards are trump-poorer than a uniform draw — so falling back
    //    to a uniform world would discard exactly what was just learned. Draw
    //    instead from pools whose kitty positions are trump-free (the one fact
    //    every burial shares), which moves the belief most of the way, and
    //    re-split those; first exactly, then by the rule applied to the unplayed
    //    cards. NOT a draw from the posterior: the proposal is not reweighted.
    let mut constrained: Vec<DeterminizedWorld> = Vec::new();
    for _ in 0..KITTY_INFERENCE_APPROX_ATTEMPTS {
        match sample_hidden_hands_inner(
            view,
            me,
            rng,
            proposal,
            base_features,
            BaseSample {
                trump_free_kitty: true,
                pooled_with_kitty: pooled,
            },
        ) {
            Some(world) => constrained.push(world),
            // "No trumps in the kitty" is unsatisfiable here (or simply wrong, if
            // a trump really was buried): stop asking for it.
            None => break,
        }
    }
    for conditioning in [BurialConditioning::Exact, BurialConditioning::UnplayedOnly] {
        for world in &constrained {
            if let KittyResplit::Resplit(play) =
                resplit_exchanger_and_kitty(view, me, &world.play, &knowledge, conditioning)
            {
                if let Some(accepted) = accept(*play, BurialFit::Approximate) {
                    return Some(accepted);
                }
            }
        }
    }
    // 3. Nothing fit: an ordinary constraint-consistent world — with a trump-free
    //    kitty if one exists — so this never returns fewer worlds than the base
    //    sampler would.
    sample_hidden_hands_inner(
        view,
        me,
        rng,
        proposal,
        base_features,
        BaseSample {
            trump_free_kitty: true,
            pooled_with_kitty: None,
        },
    )
    .or_else(|| sample_hidden_hands_inner(view, me, rng, proposal, base_features, plain))
    .map(|world| (world, BurialFit::NotApplied))
}

fn sample_hidden_hands_with_proposal_and_features<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    proposal: Option<&dyn HiddenAssignmentProposal>,
    features: EnochFeatures,
) -> Option<DeterminizedWorld> {
    sample_hidden_hands_inner(view, me, rng, proposal, features, BaseSample::default())
}

/// The base constrained sampler; `layout` adjusts one draw (see [`BaseSample`]).
fn sample_hidden_hands_inner<R: Rng>(
    view: &PlayPhase,
    me: PlayerID,
    rng: &mut R,
    proposal: Option<&dyn HiddenAssignmentProposal>,
    features: EnochFeatures,
    layout: BaseSample,
) -> Option<DeterminizedWorld> {
    let trump_free_kitty = layout.trump_free_kitty;
    let mut knowledge = Knowledge::from_play_view_with_features(view, me, features);
    if let Some(seat) = layout.pooled_with_kitty {
        knowledge.voids.remove(&seat);
    }
    let configured_cards = view.configured_cards_for_determinization()?;
    let (kitty_template, removed_template) = view.piles_for_determinization();
    let kitty_template = kitty_template.to_vec();
    let removed_template = removed_template.to_vec();
    let mut pool = knowledge.hidden_pool(&configured_cards)?;
    let original_hidden_counts = knowledge.hidden_counts.clone();
    let mut residual_hidden_counts = original_hidden_counts.clone();
    let mut fixed_assignment: HashMap<PlayerID, Vec<Card>> = original_hidden_counts
        .keys()
        .copied()
        .map(|pid| (pid, Vec::new()))
        .collect();

    // Reserve failed-throw cards in the seat that publicly revealed them. These
    // are lower bounds only; all remaining copies continue through the sampler.
    let mut revealed: Vec<_> = knowledge.known_holding.iter().collect();
    revealed.sort_by_key(|(pid, _)| pid.0);
    for (&pid, cards) in revealed {
        let residual = residual_hidden_counts.get_mut(&pid)?;
        let mut cards: Vec<_> = cards.iter().collect();
        cards.sort_by_key(|(card, _)| card.as_char());
        for (&card, &count) in cards {
            if count > *residual
                || !location_accepts(
                    HiddenCardLocation::Player(pid),
                    card,
                    knowledge.trump,
                    &knowledge.voids,
                )
            {
                return None;
            }
            for _ in 0..count {
                let index = pool.iter().position(|candidate| *candidate == card)?;
                pool.swap_remove(index);
                fixed_assignment.get_mut(&pid)?.push(card);
            }
            *residual -= count;
        }
    }
    pool.shuffle(rng);

    let mut targets: Vec<(PlayerID, usize)> = residual_hidden_counts
        .iter()
        .map(|(&pid, &count)| (pid, count))
        .collect();
    targets.sort_by_key(|(pid, _)| pid.0);

    let mut slots = Vec::with_capacity(pool.len());
    for &(pid, count) in &targets {
        slots.extend(std::iter::repeat_n(HiddenCardLocation::Player(pid), count));
    }
    slots.extend(std::iter::repeat_n(
        if trump_free_kitty {
            HiddenCardLocation::TrumpFreeKitty
        } else {
            HiddenCardLocation::Kitty
        },
        kitty_template
            .iter()
            .filter(|&&c| c == Card::Unknown)
            .count(),
    ));
    slots.extend(std::iter::repeat_n(
        HiddenCardLocation::Removed,
        removed_template
            .iter()
            .filter(|&&c| c == Card::Unknown)
            .count(),
    ));
    slots.extend(std::iter::repeat_n(
        HiddenCardLocation::PublicPlayed,
        knowledge.unknown_public_cards,
    ));

    // Every configured physical card must have exactly one location. A mismatch
    // catches stale/custom-deck assumptions instead of dropping leftovers.
    if pool.len() != slots.len() {
        return None;
    }
    let proposal_context = AssignmentProposalContext {
        observer: me,
        trump: knowledge.trump,
        view,
        public_play_history: view.public_play_history(),
        current_trick: view.trick().played_cards(),
        voids: &knowledge.voids,
        hidden_counts: &residual_hidden_counts,
        knowledge: &knowledge,
    };
    let proposal_weights = proposal
        .map(|model| model.batch_log_weights(&proposal_context, &pool, &slots))
        .filter(|weights| {
            weights.len() == pool.len() && weights.iter().all(|row| row.len() == slots.len())
        });
    let weighted = proposal_weights.is_some();
    // Most early-hand worlds have no established voids: a shuffled pool zipped
    // to fixed slots is already an exact uniform assignment and avoids cubic
    // augmenting-path work. With voids, try exact conditional rejection first.
    // (A trump-free kitty is itself a constraint, so it also needs the matcher.)
    let mut exact_uniform = knowledge.voids.is_empty() && !trump_free_kitty;
    let mut slot_to_card = if exact_uniform {
        (0..pool.len()).map(Some).collect::<Vec<_>>()
    } else {
        match rejection_matching(
            &pool,
            &slots,
            knowledge.trump,
            &knowledge.voids,
            if pool.len() > 256 { 16 } else { 96 },
            rng,
        ) {
            Some(matching) => {
                exact_uniform = true;
                matching
            }
            None => vec![None; slots.len()],
        }
    };

    if slot_to_card.iter().any(Option::is_none) {
        let edge_order = proposal_edge_order(
            &pool,
            &slots,
            &proposal_context,
            proposal_weights.as_deref(),
            rng,
        );
        for card_idx in 0..pool.len() {
            let mut visited_slots = vec![false; slots.len()];
            if !augment_card(
                card_idx,
                &pool,
                &slots,
                &edge_order,
                knowledge.trump,
                &knowledge.voids,
                &mut visited_slots,
                &mut slot_to_card,
            ) {
                return None;
            }
        }
    }
    if !exact_uniform || weighted {
        refine_matching(
            &pool,
            &slots,
            knowledge.trump,
            &knowledge.voids,
            proposal_weights.as_deref(),
            rng,
            &mut slot_to_card,
        );
    }

    let mut assignment = fixed_assignment;
    let mut sampled_kitty = Vec::new();
    let mut sampled_removed = Vec::new();
    let mut sampled_public_played = Vec::new();
    for (&location, card_idx) in slots.iter().zip(slot_to_card.into_iter()) {
        let card = pool[card_idx?];
        match location {
            HiddenCardLocation::Player(pid) => assignment.get_mut(&pid)?.push(card),
            HiddenCardLocation::Kitty | HiddenCardLocation::TrumpFreeKitty => {
                sampled_kitty.push(card)
            }
            HiddenCardLocation::Removed => sampled_removed.push(card),
            HiddenCardLocation::PublicPlayed => sampled_public_played.push(card),
        }
    }
    if sampled_public_played.len() != knowledge.unknown_public_cards {
        return None;
    }

    for (&pid, &expected) in &original_hidden_counts {
        if assignment.get(&pid).map(Vec::len) != Some(expected) {
            return None;
        }
    }

    // Build complete hands from any visible cards plus the sampled hidden cards.
    let mut hands = Hands::new(view.propagated().players().iter().map(|p| p.id));
    hands.set_trump(knowledge.trump);
    for player in view.propagated().players() {
        let visible = view
            .hands()
            .get(player.id)
            .ok()?
            .iter()
            .filter(|(card, _)| **card != Card::Unknown)
            .flat_map(|(&card, &count)| std::iter::repeat_n(card, count))
            .collect::<Vec<_>>();
        hands.add(player.id, visible).ok()?;
        if let Some(cards) = assignment.remove(&player.id) {
            hands.add(player.id, cards).ok()?;
        }
    }

    let kitty = materialize_unknowns(&kitty_template, sampled_kitty)?;
    let removed = materialize_unknowns(&removed_template, sampled_removed)?;
    let play = view.clone_with_determinized_cards(hands, kitty, removed);
    history_constraints_satisfied(view, &play, features).then_some(DeterminizedWorld { play })
}

#[cfg(test)]
mod sampler_calibration_tests {
    use super::{
        friend_revelation_is_consistent, history_constraints_satisfied, observe_revealed_holding,
        refine_matching, rejection_matching, sample_hidden_hands_with_features,
        validate_public_trick_reverse, witness_can_halt_throw, HiddenCardLocation, HiddenParticle,
        Knowledge, PersistentBelief,
    };
    use crate::bot::enoch::EnochFeatures;
    use crate::game_state::play_phase::PlayPhase;
    use crate::settings::{Friend, GameMode, MultipleJoinPolicy, PropagatedState};
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use shengji_mechanics::bidding::Bid;
    use shengji_mechanics::deck::Deck;
    use shengji_mechanics::hands::Hands;
    use shengji_mechanics::trick::{
        CompoundFormats, PlayedCards, TractorRequirements, TrickFormat, TrickUnit,
    };
    use shengji_mechanics::types::{Card, EffectiveSuit, Number, PlayerID, Suit, Trump};
    use std::collections::HashMap;

    #[test]
    fn failed_throw_revelations_follow_the_card_until_it_is_played() {
        let player = PlayerID(7);
        let three = Card::Suited {
            suit: Suit::Clubs,
            number: Number::Three,
        };
        let four = Card::Suited {
            suit: Suit::Clubs,
            number: Number::Four,
        };
        let mut holdings = HashMap::new();
        observe_revealed_holding(
            &mut holdings,
            &PlayedCards {
                id: player,
                cards: vec![],
                bad_throw_cards: vec![three, three, four],
                better_player: None,
                attempted_format: None,
            },
        );
        observe_revealed_holding(
            &mut holdings,
            &PlayedCards {
                id: player,
                cards: vec![three, four],
                bad_throw_cards: vec![],
                better_player: None,
                attempted_format: None,
            },
        );
        assert_eq!(holdings[&player].get(&three), Some(&1));
        assert!(!holdings[&player].contains_key(&four));
    }

    #[test]
    fn ordinary_plays_do_not_create_revealed_holdings() {
        // The hot path: a seat with no recorded revelation playing an ordinary
        // (non-failed-throw) card must be a pure no-op. This is the fast path that
        // skips two per-call HashMap allocations, and it runs for every entry in
        // the whole play history on every rollout ply.
        let player = PlayerID(3);
        let three = Card::Suited {
            suit: Suit::Clubs,
            number: Number::Three,
        };
        let mut holdings: HashMap<PlayerID, HashMap<Card, usize>> = HashMap::new();
        observe_revealed_holding(
            &mut holdings,
            &PlayedCards {
                id: player,
                cards: vec![three, three],
                bad_throw_cards: vec![],
                better_player: None,
                attempted_format: None,
            },
        );
        assert!(
            holdings.is_empty(),
            "an ordinary play must not record (or even allocate) a holding entry"
        );
    }

    #[test]
    fn repeated_copies_are_decremented_once_per_physical_card() {
        // Guards the switch from `Card::count` + a single saturating_sub to an
        // in-place per-copy decrement: both must consume exactly one revealed copy
        // per physical card played, and must saturate rather than wrap.
        let player = PlayerID(5);
        let three = Card::Suited {
            suit: Suit::Clubs,
            number: Number::Three,
        };
        let mut holdings = HashMap::new();
        observe_revealed_holding(
            &mut holdings,
            &PlayedCards {
                id: player,
                cards: vec![],
                bad_throw_cards: vec![three, three, three],
                better_player: None,
                attempted_format: None,
            },
        );
        assert_eq!(holdings[&player].get(&three), Some(&3));
        observe_revealed_holding(
            &mut holdings,
            &PlayedCards {
                id: player,
                cards: vec![three, three],
                bad_throw_cards: vec![],
                better_player: None,
                attempted_format: None,
            },
        );
        assert_eq!(holdings[&player].get(&three), Some(&1));
        // Over-playing the revealed count saturates at zero and drops the entry.
        observe_revealed_holding(
            &mut holdings,
            &PlayedCards {
                id: player,
                cards: vec![three, three, three],
                bad_throw_cards: vec![],
                better_player: None,
                attempted_format: None,
            },
        );
        assert!(holdings[&player].is_empty());
    }

    #[test]
    fn bid_ownership_is_an_isolated_current_holding_constraint() {
        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        propagated.set_num_decks(Some(1)).unwrap();
        let deck = Deck::default();
        let configured = deck.cards().collect::<Vec<_>>();
        let kitty = configured[..2].to_vec();
        let trump = Trump::NoTrump { number: None };
        let mut hands = Hands::new(ids.iter().copied());
        hands.set_trump(trump);
        for (index, cards) in configured[2..].chunks_exact(13).enumerate() {
            hands.add(ids[index], cards.iter().copied()).unwrap();
        }
        let bidder = ids[2];
        let bid_card = hands.get(bidder).unwrap().keys().copied().next().unwrap();
        let exchanger_bid_card = hands.get(ids[0]).unwrap().keys().copied().next().unwrap();
        let mut view = PlayPhase::new(
            propagated,
            1,
            GameMode::Tractor,
            hands,
            kitty,
            trump,
            ids[0],
            ids[0],
            vec![ids[0], ids[2]],
            vec![],
            vec![deck],
            vec![
                Bid {
                    id: ids[0],
                    card: exchanger_bid_card,
                    count: 1,
                    epoch: 0,
                },
                Bid {
                    id: bidder,
                    card: bid_card,
                    count: 1,
                    epoch: 0,
                },
            ],
        )
        .unwrap();
        let observer = ids[1];
        view.destructively_redact_for_player(observer);

        let control = Knowledge::from_play_view(&view, observer);
        assert!(!control.known_holding.contains_key(&bidder));
        let candidate =
            Knowledge::from_play_view_with_features(&view, observer, EnochFeatures::BID_OWNERSHIP);
        assert_eq!(candidate.known_holding[&bidder][&bid_card], 1);

        // The exchanger may have buried the shown card, so the same public bid
        // must never become an unsound current-hand constraint for that seat.
        let exchanger_view =
            Knowledge::from_play_view_with_features(&view, observer, EnochFeatures::BID_OWNERSHIP);
        assert!(!exchanger_view.known_holding.contains_key(&ids[0]));

        // A legacy snapshot with unattributed play history cannot prove that a
        // declared copy is still held. The feature must fail open and leave a
        // physically valid world sample available.
        let mut incomplete_json = serde_json::to_value(&view).unwrap();
        incomplete_json["public_history_complete"] = serde_json::Value::Bool(false);
        let incomplete: PlayPhase = serde_json::from_value(incomplete_json).unwrap();
        let incomplete_knowledge = Knowledge::from_play_view_with_features(
            &incomplete,
            observer,
            EnochFeatures::BID_OWNERSHIP,
        );
        assert!(!incomplete_knowledge.known_holding.contains_key(&bidder));
        assert!(sample_hidden_hands_with_features(
            &incomplete,
            observer,
            &mut StdRng::seed_from_u64(17),
            EnochFeatures::BID_OWNERSHIP,
        )
        .is_some());
    }

    fn ambiguous_hinted_throw_position() -> (PlayPhase, Vec<PlayerID>) {
        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        // Five decks make the deliberately ambiguous holding physically valid:
        // the leader owns three copies of the four and the witness owns two.
        propagated.set_num_decks(Some(5)).unwrap();
        let trump = Trump::NoTrump { number: None };
        let card = |number| Card::Suited {
            suit: Suit::Clubs,
            number,
        };
        let attempted = [
            card(Number::Three),
            card(Number::Three),
            card(Number::Four),
            card(Number::Four),
            card(Number::Four),
        ];
        let hint = TrickUnit::find_plays(
            trump,
            TractorRequirements::default(),
            attempted.iter().copied(),
        )
        .into_iter()
        .find(|units| {
            units.len() == 2
                && units
                    .iter()
                    .all(|unit| matches!(unit, TrickUnit::Repeated { .. }))
                && units.iter().map(TrickUnit::size).sum::<usize>() == attempted.len()
        })
        .expect("a pair plus triple is a valid alternative to tractor plus singleton");

        let mut hands = Hands::new(ids.iter().copied());
        hands.set_trump(trump);
        hands.add(ids[0], attempted).unwrap();
        hands
            .add(ids[1], [card(Number::Four), card(Number::Four)])
            .unwrap();
        hands
            .add(ids[2], [card(Number::Five), card(Number::Five)])
            .unwrap();
        hands
            .add(ids[3], [card(Number::Six), card(Number::Six)])
            .unwrap();
        let mut play = PlayPhase::new(
            propagated,
            5,
            GameMode::Tractor,
            hands,
            vec![],
            trump,
            ids[0],
            ids[0],
            vec![ids[0], ids[2]],
            vec![],
            vec![Deck::default(); 5],
            vec![],
        )
        .unwrap();
        play.play_cards_with_hint(ids[0], &attempted, Some(&hint))
            .unwrap();
        let lead = &play.trick().played_cards()[0];
        assert_eq!(lead.better_player, Some(ids[1]));
        assert!(lead.attempted_format.is_some());
        assert_eq!(lead.cards.len(), 2);
        assert_eq!(lead.bad_throw_cards.len(), 3);
        play.play_cards(ids[1], &[card(Number::Four), card(Number::Four)])
            .unwrap();
        play.play_cards(ids[2], &[card(Number::Five), card(Number::Five)])
            .unwrap();
        play.play_cards(ids[3], &[card(Number::Six), card(Number::Six)])
            .unwrap();
        play.finish_trick().unwrap();
        (play, ids)
    }

    #[test]
    fn true_world_survives_reverse_validation_of_an_ambiguous_hinted_throw() {
        let (real, ids) = ambiguous_hinted_throw_position();
        let mut view = real.clone();
        view.destructively_redact_for_player(ids[2]);
        let features = EnochFeatures::FAILED_THROW_WITNESS.union(EnochFeatures::COMPOUND_FOLLOW);
        assert!(history_constraints_satisfied(&view, &real, features));
    }

    #[test]
    fn hidden_throw_cards_taint_history_instead_of_rejecting_the_true_world() {
        let (real, ids) = ambiguous_hinted_throw_position();
        let mut view = real.clone();
        view.propagated_mut().hide_played_cards(true).unwrap();
        view.destructively_redact_for_player(ids[2]);
        assert!(view
            .public_play_history()
            .iter()
            .flatten()
            .flat_map(|played| played.cards.iter().chain(&played.bad_throw_cards))
            .all(|card| *card == Card::Unknown));

        let knowledge = Knowledge::from_play_view(&view, ids[2]);
        assert!(knowledge
            .known_holding
            .values()
            .all(|holding| !holding.contains_key(&Card::Unknown)));
        let features = EnochFeatures::FAILED_THROW_WITNESS.union(EnochFeatures::COMPOUND_FOLLOW);
        assert!(history_constraints_satisfied(&view, &real, features));
    }

    #[test]
    fn friend_revelation_accepts_pending_and_no_double_join_occurrences() {
        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        propagated.set_num_decks(Some(2)).unwrap();
        propagated
            .set_multiple_join_policy(MultipleJoinPolicy::NoDoubleJoin)
            .unwrap();
        let trump = Trump::NoTrump { number: None };
        let club = |number| Card::Suited {
            suit: Suit::Clubs,
            number,
        };
        let diamond = |number| Card::Suited {
            suit: Suit::Diamonds,
            number,
        };
        let called = club(Number::Three);
        let mut hands = Hands::new(ids.iter().copied());
        hands.set_trump(trump);
        for (id, cards) in [
            (
                ids[0],
                vec![called, club(Number::Seven), diamond(Number::Three)],
            ),
            (
                ids[1],
                vec![club(Number::Four), called, diamond(Number::Four)],
            ),
            (
                ids[2],
                vec![
                    club(Number::Five),
                    club(Number::Eight),
                    diamond(Number::Five),
                ],
            ),
            (
                ids[3],
                vec![club(Number::Six), club(Number::Six), diamond(Number::Six)],
            ),
        ] {
            hands.add(id, cards).unwrap();
        }
        let mut play = PlayPhase::new(
            propagated,
            2,
            GameMode::FindingFriends {
                num_friends: 1,
                friends: vec![Friend {
                    card: called,
                    skip: 0,
                    initial_skip: 0,
                    player_id: None,
                }],
            },
            hands,
            vec![],
            trump,
            ids[0],
            ids[0],
            vec![ids[0]],
            vec![],
            vec![Deck::default(), Deck::default()],
            vec![],
        )
        .unwrap();

        play.play_cards(ids[0], &[called]).unwrap();
        assert!(friend_revelation_is_consistent(&play));
        for (id, card) in [
            (ids[1], club(Number::Four)),
            (ids[2], club(Number::Five)),
            (ids[3], club(Number::Six)),
        ] {
            play.play_cards(id, &[card]).unwrap();
        }
        play.finish_trick().unwrap();
        let GameMode::FindingFriends { friends, .. } = play.game_mode() else {
            unreachable!()
        };
        assert!(friends[0].player_id.is_none());
        assert!(friend_revelation_is_consistent(&play));

        for (id, card) in [
            (ids[3], club(Number::Six)),
            (ids[0], club(Number::Seven)),
            (ids[1], called),
            (ids[2], club(Number::Eight)),
        ] {
            play.play_cards(id, &[card]).unwrap();
        }
        play.finish_trick().unwrap();
        let GameMode::FindingFriends { friends, .. } = play.game_mode() else {
            unreachable!()
        };
        assert_eq!(friends[0].player_id, Some(ids[1]));
        assert!(friend_revelation_is_consistent(&play));

        let mut hidden = play.clone();
        hidden.propagated_mut().hide_played_cards(true).unwrap();
        hidden.destructively_redact_for_player(ids[2]);
        assert!(friend_revelation_is_consistent(&hidden));
        let baseline = Knowledge::from_play_view(&hidden, ids[2]);
        let friend_evidence = Knowledge::from_play_view_with_features(
            &hidden,
            ids[2],
            EnochFeatures::FRIEND_REVELATION,
        );
        assert_eq!(
            friend_evidence.seen.get(&called).copied().unwrap_or(0),
            baseline.seen.get(&called).copied().unwrap_or(0) + 1,
            "the public join must recover the hidden called-card occurrence"
        );
        assert_eq!(
            friend_evidence.unknown_public_cards + 1,
            baseline.unknown_public_cards
        );
    }

    #[test]
    fn identity_hidden_completed_cards_are_conserved_out_of_live_hands() {
        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        propagated.set_num_decks(Some(1)).unwrap();
        let deck = Deck::default();
        let configured = deck.cards().collect::<Vec<_>>();
        let kitty = configured[..2].to_vec();
        let trump = Trump::NoTrump { number: None };
        let mut hands = Hands::new(ids.iter().copied());
        hands.set_trump(trump);
        for (index, cards) in configured[2..].chunks_exact(13).enumerate() {
            hands.add(ids[index], cards.iter().copied()).unwrap();
        }
        let mut play = PlayPhase::new(
            propagated,
            1,
            GameMode::Tractor,
            hands,
            kitty,
            trump,
            ids[0],
            ids[0],
            vec![ids[0], ids[2]],
            vec![],
            vec![deck],
            vec![],
        )
        .unwrap();
        let lead = *play.hands().get(ids[0]).unwrap().keys().next().unwrap();
        play.play_cards(ids[0], &[lead]).unwrap();
        let led_suit = play.trick().trick_format().unwrap().suit();
        for &id in &ids[1..] {
            let hand = play.hands().get(id).unwrap();
            let follow = hand
                .keys()
                .copied()
                .find(|card| trump.effective_suit(*card) == led_suit)
                .or_else(|| hand.keys().copied().next())
                .unwrap();
            play.play_cards(id, &[follow]).unwrap();
        }
        play.finish_trick().unwrap();
        play.propagated_mut().hide_played_cards(true).unwrap();
        play.destructively_redact_for_player(ids[1]);
        let knowledge = Knowledge::from_play_view(&play, ids[1]);
        assert_eq!(knowledge.unknown_public_cards, 4);
        let world = sample_hidden_hands_with_features(
            &play,
            ids[1],
            &mut StdRng::seed_from_u64(0x000A_110C),
            EnochFeatures::empty(),
        )
        .expect("anonymous played-card slots must preserve a feasible world");
        for id in ids {
            assert_eq!(
                world.play.hands().get(id).unwrap().values().sum::<usize>(),
                12
            );
        }
    }

    #[test]
    fn compound_follow_rejects_a_sampled_pair_contradicting_public_singles() {
        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        propagated.set_num_decks(Some(1)).unwrap();
        let deck = Deck::default();
        let configured = deck.cards().collect::<Vec<_>>();
        let kitty = configured[..2].to_vec();
        let trump = Trump::NoTrump { number: None };
        let mut mechanics_hands = Hands::new(ids.iter().copied());
        mechanics_hands.set_trump(trump);
        for (index, cards) in configured[2..].chunks_exact(13).enumerate() {
            mechanics_hands
                .add(ids[index], cards.iter().copied())
                .unwrap();
        }
        let view = PlayPhase::new(
            propagated,
            1,
            GameMode::Tractor,
            mechanics_hands,
            kitty,
            trump,
            ids[0],
            ids[0],
            vec![ids[0], ids[2]],
            vec![],
            vec![deck],
            vec![],
        )
        .unwrap();
        let card = |number| Card::Suited {
            suit: Suit::Clubs,
            number,
        };
        let three = card(Number::Three);
        let four = card(Number::Four);
        let five = card(Number::Five);
        let six = card(Number::Six);
        let format = TrickFormat::from_cards(
            trump,
            TractorRequirements::default(),
            &[three, three],
            None,
            CompoundFormats::default(),
        )
        .unwrap();
        let plays = vec![
            PlayedCards {
                id: ids[0],
                cards: vec![three, three],
                bad_throw_cards: vec![],
                better_player: None,
                attempted_format: None,
            },
            PlayedCards {
                id: ids[1],
                cards: vec![five, six],
                bad_throw_cards: vec![],
                better_player: None,
                attempted_format: None,
            },
        ];

        let mut contradictory = HashMap::from([
            (ids[0], HashMap::new()),
            (ids[1], HashMap::from([(four, 2)])),
        ]);
        assert!(!validate_public_trick_reverse(
            &view,
            &plays,
            Some(&format),
            &mut contradictory,
            &mut vec![],
            EnochFeatures::COMPOUND_FOLLOW,
        ));

        let mut compatible = HashMap::from([(ids[0], HashMap::new()), (ids[1], HashMap::new())]);
        assert!(validate_public_trick_reverse(
            &view,
            &plays,
            Some(&format),
            &mut compatible,
            &mut vec![],
            EnochFeatures::COMPOUND_FOLLOW,
        ));
    }

    #[test]
    fn failed_throw_witness_must_be_able_to_halt_the_attempted_unit() {
        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        propagated.set_num_decks(Some(1)).unwrap();
        let deck = Deck::default();
        let configured = deck.cards().collect::<Vec<_>>();
        let kitty = configured[..2].to_vec();
        let trump = Trump::NoTrump { number: None };
        let mut mechanics_hands = Hands::new(ids.iter().copied());
        mechanics_hands.set_trump(trump);
        for (index, cards) in configured[2..].chunks_exact(13).enumerate() {
            mechanics_hands
                .add(ids[index], cards.iter().copied())
                .unwrap();
        }
        let view = PlayPhase::new(
            propagated,
            1,
            GameMode::Tractor,
            mechanics_hands,
            kitty,
            trump,
            ids[0],
            ids[0],
            vec![ids[0], ids[2]],
            vec![],
            vec![deck],
            vec![],
        )
        .unwrap();
        let card = |number| Card::Suited {
            suit: Suit::Clubs,
            number,
        };
        let three = card(Number::Three);
        let four = card(Number::Four);
        let five = card(Number::Five);
        let leader = PlayedCards {
            id: ids[0],
            cards: vec![three, three],
            bad_throw_cards: vec![five],
            better_player: Some(ids[1]),
            attempted_format: TrickFormat::from_cards(
                trump,
                TractorRequirements::default(),
                &[three, three, five],
                None,
                CompoundFormats::default(),
            )
            .ok(),
        };
        let can_halt = HashMap::from([
            (ids[0], HashMap::from([(three, 2), (five, 1)])),
            (ids[1], HashMap::from([(four, 2)])),
        ]);
        assert!(witness_can_halt_throw(&view, &can_halt, &leader, ids[1]));

        let cannot_halt = HashMap::from([
            (ids[0], HashMap::from([(three, 2), (five, 1)])),
            (ids[1], HashMap::from([(three, 1)])),
        ]);
        assert!(!witness_can_halt_throw(
            &view,
            &cannot_halt,
            &leader,
            ids[1],
        ));
    }

    #[test]
    fn persistent_particle_conditions_across_completed_tricks() {
        let mut propagated = PropagatedState::default();
        let ids = (0..4)
            .map(|index| propagated.add_player(format!("p{index}")).unwrap().0)
            .collect::<Vec<_>>();
        propagated.set_num_decks(Some(1)).unwrap();
        let deck = Deck::default();
        let configured = deck.cards().collect::<Vec<_>>();
        let kitty = configured[..2].to_vec();
        let trump = Trump::NoTrump { number: None };
        let mut hands = Hands::new(ids.iter().copied());
        hands.set_trump(trump);
        for (index, cards) in configured[2..].chunks_exact(13).enumerate() {
            hands.add(ids[index], cards.iter().copied()).unwrap();
        }
        let mut real = PlayPhase::new(
            propagated,
            1,
            GameMode::Tractor,
            hands,
            kitty.clone(),
            trump,
            ids[0],
            ids[0],
            vec![ids[0], ids[2]],
            vec![],
            vec![deck],
            vec![],
        )
        .unwrap();
        let observer = ids[1];
        let hidden_hands = ids
            .iter()
            .copied()
            .filter(|pid| *pid != observer)
            .map(|pid| {
                let cards = real
                    .hands()
                    .get(pid)
                    .unwrap()
                    .iter()
                    .flat_map(|(&card, &count)| std::iter::repeat_n(card, count))
                    .collect();
                (pid, cards)
            })
            .collect();
        let mut belief = PersistentBelief::new(observer, 8);
        belief.particles.push(HiddenParticle {
            hands: hidden_hands,
            kitty,
            removed: vec![],
        });

        for completed in 1..=2 {
            for _ in 0..ids.len() {
                let player = real.next_player().unwrap();
                let legal = real
                    .hands()
                    .get(player)
                    .unwrap()
                    .keys()
                    .copied()
                    .find(|card| real.can_play_cards(player, &[*card]).is_ok())
                    .expect("a singleton follow must exist");
                real.play_cards(player, &[legal]).unwrap();
            }
            real.finish_trick().unwrap();
            assert_eq!(real.public_trick_formats().len(), completed);
            assert!(real.public_trick_formats()[completed - 1].is_some());
            let mut view = real.clone();
            view.destructively_redact_for_player(observer);
            let knowledge = Knowledge::from_play_view(&view, observer);
            belief.fresh_samples_seen = 99;
            belief.synchronize(&view, &knowledge);
            assert_eq!(belief.particle_count(), 1);
            assert_eq!(belief.fresh_samples_seen, 1);
            assert_eq!(belief.evidence.len(), completed * ids.len());
            assert!(belief.particles[0].is_compatible(&view, &knowledge));
            for (&pid, &count) in &knowledge.hidden_counts {
                assert_eq!(belief.particles[0].hands[&pid].len(), count);
            }
        }
    }

    #[test]
    fn exact_rejection_is_balanced_over_small_feasible_matchings() {
        let cards = vec![
            Card::Suited {
                suit: Suit::Clubs,
                number: Number::Three,
            },
            Card::Suited {
                suit: Suit::Diamonds,
                number: Number::Four,
            },
            Card::Suited {
                suit: Suit::Spades,
                number: Number::Five,
            },
        ];
        let slots = vec![
            HiddenCardLocation::Player(PlayerID(0)),
            HiddenCardLocation::Player(PlayerID(1)),
            HiddenCardLocation::Player(PlayerID(2)),
        ];
        let trump = Trump::NoTrump { number: None };
        let voids = HashMap::from([
            (PlayerID(1), vec![EffectiveSuit::Clubs]),
            (PlayerID(2), vec![EffectiveSuit::Diamonds]),
        ]);
        let mut counts: HashMap<Vec<usize>, usize> = HashMap::new();
        for seed in 0..6_000u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            let assignment = rejection_matching(&cards, &slots, trump, &voids, 96, &mut rng)
                .expect("small constrained graph should accept");
            let key: Vec<usize> = assignment.into_iter().map(Option::unwrap).collect();
            *counts.entry(key).or_default() += 1;
        }
        assert_eq!(counts.len(), 3);
        for count in counts.values() {
            assert!(
                (1_750..=2_250).contains(count),
                "uniform target is ~2000 per matching, got {:?}",
                counts
            );
        }
    }

    #[test]
    fn weighted_refinement_tracks_enumerable_two_by_two_target() {
        let cards = vec![
            Card::Suited {
                suit: Suit::Clubs,
                number: Number::Three,
            },
            Card::Suited {
                suit: Suit::Diamonds,
                number: Number::Four,
            },
        ];
        let slots = vec![HiddenCardLocation::Kitty, HiddenCardLocation::Removed];
        // Identity has total log weight 2; swap has 0, so the exact identity
        // probability is exp(2)/(exp(2)+1) ~= 0.881.
        let weights = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
        let voids = HashMap::new();
        let mut identity = 0usize;
        let trials = 4_000usize;
        for seed in 0..trials as u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            let mut assignment = vec![Some(0), Some(1)];
            refine_matching(
                &cards,
                &slots,
                Trump::NoTrump { number: None },
                &voids,
                Some(&weights),
                &mut rng,
                &mut assignment,
            );
            identity += usize::from(assignment == [Some(0), Some(1)]);
        }
        let observed = identity as f64 / trials as f64;
        let expected = 2.0f64.exp() / (2.0f64.exp() + 1.0);
        assert!(
            (observed - expected).abs() < 0.03,
            "weighted target {:.3}, observed {:.3}",
            expected,
            observed
        );
    }
}
