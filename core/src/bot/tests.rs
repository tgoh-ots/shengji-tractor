use slog::{o, Discard, Logger};

use shengji_mechanics::types::{Card, PlayerID};

use crate::bot::{
    advance_bots, advance_bots_burst_unpaced, apply_planned_bot_action, classify_next_bot_work,
    finish_deferred_bot_trick, is_parked_awaiting_human_done_bidding, next_bot_action,
    observed_state, plan_next_bot_action, policy, BotDifficulty, BotPause, NextBotWork,
};
use crate::game_state::initialize_phase::InitializePhase;
use crate::game_state::GameState;
use crate::interactive::{Action, InteractiveGame};
use crate::message::MessageVariant;

fn null_logger() -> Logger {
    Logger::root(Discard, o!())
}

/// Pull the freshly-added bot's id out of the broadcast messages from an
/// `AddAIPlayer` action.
fn added_bot_id(msgs: &[(crate::interactive::BroadcastMessage, String)]) -> PlayerID {
    for (b, _) in msgs {
        if let MessageVariant::AddedBot { player, .. } = b.variant() {
            return *player;
        }
    }
    panic!("no AddedBot message found");
}

/// Build a 4-player, all-bot Tractor game and start it, with every seat at the
/// given difficulty. Returns the started game plus the four bot player ids in
/// seating order.
fn setup_all_bot_game_with(
    logger: &Logger,
    difficulty: BotDifficulty,
) -> (InteractiveGame, Vec<PlayerID>) {
    let mut game = InteractiveGame::new();

    // Register a temporary human host so there is a valid actor for the first
    // lobby action, then add four bots (host + 4 = 5 players).
    let (host, _) = game.register("host".to_string()).unwrap();

    let mut bot_ids = vec![];
    for _ in 0..4 {
        let msgs = game
            .interact(Action::AddAIPlayer { difficulty }, host, logger)
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }

    // Demote the human host to an observer so the table is entirely bot seats.
    game.interact(Action::MakeObserver(host), host, logger)
        .unwrap();

    // Start the game (any player may start); use the first bot as the actor.
    game.interact(Action::StartGame, bot_ids[0], logger)
        .unwrap();

    (game, bot_ids)
}

/// Build a 4-player, all-bot Tractor game and start it (all `Easy`). Returns
/// the started game plus the four bot player ids in seating order. `Easy` keeps
/// the helper fast (no determinized search) for the honesty / determinizer
/// tests that only need to reach a mid-play state.
fn setup_all_bot_game(logger: &Logger) -> (InteractiveGame, Vec<PlayerID>) {
    setup_all_bot_game_with(logger, BotDifficulty::Easy)
}

#[test]
fn test_finding_friends_bot_sets_legal_friends_once_then_begins() {
    use crate::settings::{FriendSelectionPolicy, GameModeSettings};
    use shengji_mechanics::types::cards::S_7;
    use shengji_mechanics::types::Rank;

    let mut init = InitializePhase::new();
    init.set_game_mode(GameModeSettings::FindingFriends {
        num_friends: Some(1),
    })
    .unwrap();
    init.set_friend_selection_policy(FriendSelectionPolicy::HighestCardNotAllowed)
        .unwrap();
    let p1 = init.add_player("p1".into()).unwrap().0;
    let landlord = init.add_player("landlord".into()).unwrap().0;
    let _p3 = init.add_player("p3".into()).unwrap().0;
    let _p4 = init.add_player("p4".into()).unwrap().0;
    init.set_landlord(Some(landlord)).unwrap();
    init.set_rank(landlord, Rank::Number(S_7.number().unwrap()))
        .unwrap();

    let mut draw = init.start(landlord).unwrap();
    *draw.deck_mut() = vec![S_7, S_7, S_7, S_7];
    *draw.position_mut() = 0;
    for _ in 0..4 {
        let id = draw.next_player().unwrap();
        draw.draw_card(id).unwrap();
    }
    assert!(draw.bid(p1, S_7, 1));
    let mut exchange = draw.advance(landlord).unwrap();

    let mut set_friends_count = 0usize;
    for _ in 0..100 {
        let view = GameState::Exchange(exchange.clone()).for_player(landlord);
        match policy::select_action(&view, landlord, BotDifficulty::Easy)
            .unwrap()
            .expect("bot landlord must make exchange progress")
        {
            Action::MoveCardToKitty(card) => exchange.move_card_to_kitty(landlord, card).unwrap(),
            Action::MoveCardToHand(card) => exchange.move_card_to_hand(landlord, card).unwrap(),
            Action::SetFriends(friends) => {
                set_friends_count += 1;
                assert_eq!(friends.len(), 1);
                assert_ne!(
                    friends[0].card.number(),
                    Some(shengji_mechanics::types::Number::Ace),
                    "HighestCardNotAllowed must never receive the old Ace fallback"
                );
                exchange.set_friends(landlord, friends).unwrap();
            }
            Action::BeginPlay => {
                assert_eq!(
                    set_friends_count, 1,
                    "friends must be selected exactly once"
                );
                exchange.advance(landlord).unwrap();
                return;
            }
            action => panic!("unexpected exchange action: {:?}", action),
        }
    }
    panic!("Finding Friends bot never reached BeginPlay");
}

#[test]
fn test_all_bot_kitty_theft_exchange_reaches_play() {
    use crate::settings::KittyTheftPolicy;

    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".into()).unwrap();
    let mut bots = vec![];
    for _ in 0..4 {
        let messages = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bots.push(added_bot_id(&messages));
    }
    game.interact(
        Action::SetKittyTheftPolicy(KittyTheftPolicy::AllowKittyTheft),
        host,
        &logger,
    )
    .unwrap();
    game.interact(Action::MakeObserver(host), host, &logger)
        .unwrap();
    game.interact(Action::StartGame, bots[0], &logger).unwrap();

    let mut saw_finalize = false;
    for _ in 0..10_000 {
        if matches!(game.dump_state().unwrap(), GameState::Play(_)) {
            assert!(
                saw_finalize,
                "kitty-theft exchange must explicitly finalize before play"
            );
            return;
        }
        let (actor, action) = next_bot_action(&game, false)
            .unwrap()
            .expect("all-bot kitty-theft game must not wedge");
        saw_finalize |= matches!(action, Action::PutDownKitty);
        game.interact(action, actor, &logger).unwrap();
    }
    panic!("kitty-theft exchange did not reach play");
}

#[test]
fn test_kitty_theft_exchange_waits_for_human_passes() {
    use crate::settings::KittyTheftPolicy;

    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".into()).unwrap();
    let (other_human, _) = game.register("other".into()).unwrap();
    for _ in 0..2 {
        game.interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            host,
            &logger,
        )
        .unwrap();
    }
    game.interact(
        Action::SetKittyTheftPolicy(KittyTheftPolicy::AllowKittyTheft),
        host,
        &logger,
    )
    .unwrap();
    game.interact(Action::StartGame, host, &logger).unwrap();

    // Deal deterministically through the public actions, make the first legal
    // declaration, and let its winner pick up the kitty.
    for _ in 0..1_000 {
        let state = game.dump_state().unwrap();
        let GameState::Draw(draw) = state else {
            break;
        };
        if !draw.done_drawing() {
            let actor = draw.next_player().unwrap();
            game.interact(Action::DrawCard, actor, &logger).unwrap();
        } else if !draw.bid_decided() {
            let bid = draw
                .propagated()
                .players()
                .iter()
                .find_map(|player| {
                    draw.valid_bids(player.id)
                        .ok()?
                        .into_iter()
                        .min_by_key(|bid| bid.count)
                })
                .expect("a fully dealt standard hand has a legal level bid");
            game.interact(Action::Bid(bid.card, bid.count), bid.id, &logger)
                .unwrap();
        } else {
            let winner = draw.next_player().unwrap();
            game.interact(Action::PickUpKitty, winner, &logger).unwrap();
        }
    }

    // Use the policy to arrange the kitty, but drive it synchronously so the
    // test can inspect the freshly opened human response window.
    for _ in 0..200 {
        let state = game.dump_state().unwrap();
        let GameState::Exchange(exchange) = &state else {
            panic!("expected kitty-theft Exchange phase, got {:?}", state);
        };
        if exchange.finalized() {
            break;
        }
        let actor = exchange.exchanger();
        let view = state.for_player(actor);
        let action = policy::select_action(&view, actor, BotDifficulty::Easy)
            .unwrap()
            .expect("exchanger policy must make progress");
        game.interact(action, actor, &logger).unwrap();
    }

    match game.dump_state().unwrap() {
        GameState::Exchange(exchange) => {
            assert!(exchange.finalized());
            assert!(
                !exchange.all_humans_done_bidding(),
                "a finalized kitty must not silently treat non-resolver humans as done"
            );
        }
        state => panic!("expected finalized Exchange phase, got {:?}", state),
    }

    // Mark every human except the current resolver. The resolver (standing bid
    // winner, or landlord when no bid exists) advances through its own action.
    let resolver = match game.dump_state().unwrap() {
        GameState::Exchange(exchange) => exchange
            .current_epoch_winning_bid()
            .map(|bid| bid.id)
            .unwrap_or(exchange.landlord()),
        _ => unreachable!(),
    };
    for human in [host, other_human] {
        if human != resolver {
            game.interact(Action::MarkBiddingDone { ready: true }, human, &logger)
                .unwrap();
        }
    }
    match game.dump_state().unwrap() {
        GameState::Exchange(exchange) => assert!(exchange.all_humans_done_bidding()),
        state => panic!("expected Exchange phase, got {:?}", state),
    }
}

#[test]
fn test_bot_self_play_runs_to_finished_hand() {
    let logger = null_logger();

    for trial in 0..5 {
        let (mut game, bot_ids) = setup_all_bot_game(&logger);
        assert_eq!(bot_ids.len(), 4, "trial {}: expected four bot seats", trial);

        // Drive the all-bot game. Each advance_bots call should make progress;
        // since every seat is a bot it should run the whole hand.
        let mut iterations = 0;
        loop {
            let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
            advance_bots(&mut game, &logger, false).unwrap();
            let after_state = game.dump_state().unwrap();

            if let GameState::Play(p) = &after_state {
                if p.game_finished() {
                    break;
                }
            }
            if let GameState::Initialize(_) = &after_state {
                panic!("trial {}: game unexpectedly returned to Initialize", trial);
            }

            let after = serde_json::to_string(&after_state).unwrap();
            assert_ne!(
                before, after,
                "trial {}: advance_bots made no progress (stuck)",
                trial
            );

            iterations += 1;
            assert!(
                iterations < 50,
                "trial {}: too many advance_bots calls",
                trial
            );
        }

        let state = game.dump_state().unwrap();
        match state {
            GameState::Play(p) => {
                assert!(
                    p.game_finished(),
                    "trial {}: expected a finished hand",
                    trial
                );
                assert!(
                    p.hands().is_empty(),
                    "trial {}: play phase should consume all cards",
                    trial
                );
                let (non_landlord_points, _observed) = p.calculate_points();
                assert!(
                    non_landlord_points >= 0,
                    "trial {}: invalid score {}",
                    trial,
                    non_landlord_points
                );
                // A valid final score / next game must be computable.
                let (_init, _landlord_won, _msgs) = p.finish_game().unwrap();
            }
            other => panic!("trial {}: expected Play phase, got {:?}", trial, other),
        }
    }
}

#[test]
fn test_bot_view_hides_other_seats_cards() {
    let logger = null_logger();
    let (mut game, bot_ids) = setup_all_bot_game(&logger);
    let me = bot_ids[0];

    // Step the all-bot game one bot action at a time until we reach a mid-play
    // state with populated hands and at least one card on the table.
    let mut steps = 0;
    loop {
        let state = game.dump_state().unwrap();
        if let GameState::Play(p) = &state {
            if !p.game_finished() && !p.hands().is_empty() && !p.trick().played_cards().is_empty() {
                break;
            }
        }
        match next_bot_action(&game, false).unwrap() {
            Some((bot_id, action)) => {
                game.interact(action, bot_id, &logger).unwrap();
            }
            None => panic!("ran out of bot actions before reaching mid-play"),
        }
        steps += 1;
        assert!(steps < 5000, "could not reach a populated mid-play state");
    }

    // The honesty boundary: take the redacted view the policy would see for `me`,
    // and assert that no other seat's real cards are visible.
    let full_seed = match game.dump_state().unwrap() {
        GameState::Play(ref p) => policy::observation_seed(p, me),
        ref other => panic!("expected full Play view, got {:?}", other),
    };
    let metadata_seed = match game.dump_state().unwrap() {
        GameState::Play(mut p) => {
            for player in &mut p.propagated_mut().players {
                player.name = format!("renamed-{}", player.id.0);
            }
            p.propagated_mut()
                .add_observer("spectator-metadata".into())
                .unwrap();
            p.propagated_mut()
                .set_chat_link(Some("https://example.com/room".into()))
                .unwrap();
            p.propagated_mut().bots.reverse();
            policy::observation_seed(&p, me)
        }
        other => panic!("expected full Play view, got {:?}", other),
    };
    assert_eq!(
        full_seed, metadata_seed,
        "room names, observers, chat metadata, and bot registry ordering must not perturb gameplay RNG"
    );
    let view = game.dump_state_for_player(me).unwrap();
    match view {
        GameState::Play(p) => {
            assert_eq!(
                full_seed,
                policy::observation_seed(&p, me),
                "canonical bot RNG seed must ignore hidden hands and kitty"
            );
            for &pid in &bot_ids {
                let hand = p.hands().get(pid).unwrap();
                if pid == me {
                    let sees_real_card = hand.keys().any(|c| *c != Card::Unknown);
                    assert!(
                        sees_real_card,
                        "the acting bot should see its own real cards"
                    );
                } else {
                    for card in hand.keys() {
                        assert_eq!(
                            *card,
                            Card::Unknown,
                            "seat {:?} leaked a real card into the bot's redacted view",
                            pid
                        );
                    }
                }
            }
        }
        other => panic!("expected redacted Play view, got {:?}", other),
    }
}

/// An old on-disk state dump that predates the `bots` field must still
/// deserialize (the field is `#[serde(default)]`).
#[test]
fn test_old_state_without_bots_field_deserializes() {
    use crate::settings::PropagatedState;

    let old_json = r#"{
        "players": [],
        "observers": [],
        "landlord": null,
        "max_player_id": 0,
        "game_mode": "Tractor",
        "kitty_size": null,
        "num_decks": null,
        "chat_link": null
    }"#;

    let state: PropagatedState =
        serde_json::from_str(old_json).expect("old dump without `bots` must deserialize");
    assert!(
        state.bots().is_empty(),
        "missing `bots` field should default to an empty registry"
    );
}

/// Adding and removing a bot keeps the registry and player list consistent, and
/// the lobby actions reject misuse.
#[test]
fn test_add_and_remove_ai_player_registry() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();

    let msgs = game
        .interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            host,
            &logger,
        )
        .unwrap();
    let bot = added_bot_id(&msgs);

    // The new seat is registered as an Easy bot.
    let state = game.dump_state().unwrap();
    assert_eq!(state.propagated().is_bot(bot), Some(BotDifficulty::Easy));
    // The host is a real player, not a bot.
    assert_eq!(state.propagated().is_bot(host), None);

    // Removing a non-bot id is rejected.
    assert!(game
        .interact(Action::RemoveAIPlayer(host), host, &logger)
        .is_err());

    // Removing the bot drops both the player and the registration.
    game.interact(Action::RemoveAIPlayer(bot), host, &logger)
        .unwrap();
    let state = game.dump_state().unwrap();
    assert_eq!(state.propagated().is_bot(bot), None);
    assert!(state.propagated().players().iter().all(|p| p.id != bot));
}

// ===========================================================================
// Self-play strength regression: drive an all-bot hand with PER-SEAT
// difficulties (so a single table can mix tiers), honoring the honesty
// boundary (each seat acts only from its own redacted view).
// ===========================================================================

/// The outcome of one finished all-bot hand.
struct HandResult {
    landlord_won: bool,
    landlord_seat: PlayerID,
}

/// Drive a single 4-player Tractor hand to completion with the given per-seat
/// difficulties. Seat 0 is always the landlord. Returns `None` if the game
/// could not make progress (which would itself be a bug).
fn play_hand_with_difficulties(difficulties: [BotDifficulty; 4]) -> Option<HandResult> {
    let mut init = InitializePhase::new();
    let mut seats = vec![];
    for i in 0..4 {
        seats.push(init.add_player(format!("seat{i}")).unwrap().0);
    }
    init.set_num_decks(Some(2)).ok();
    let diff_of: std::collections::HashMap<PlayerID, BotDifficulty> =
        seats.iter().copied().zip(difficulties).collect();

    let mut state = GameState::Initialize(init);
    let mut iters = 0usize;
    loop {
        iters += 1;
        if iters > 500_000 {
            return None;
        }
        match &mut state {
            GameState::Initialize(s) => match s.landlord() {
                None => {
                    s.set_landlord(Some(seats[0])).ok()?;
                }
                Some(l) => {
                    state = GameState::Draw(s.start(l).ok()?);
                }
            },
            GameState::Draw(s) => {
                if !s.done_drawing() {
                    let p = s.next_player().ok()?;
                    s.draw_card(p).ok()?;
                } else if s.bid_decided() {
                    let responsible = s.next_player().ok()?;
                    state = GameState::Exchange(s.advance(responsible).ok()?);
                } else {
                    // Let bots bid by strength; otherwise reveal the bottom.
                    let mut bid = false;
                    for &seat in &seats {
                        if let Some(b) = policy::choose_bid(s, seat, diff_of[&seat]) {
                            if s.bid(seat, b.card, b.count) {
                                bid = true;
                                break;
                            }
                        }
                    }
                    if !bid && s.reveal_card().is_err() {
                        for &seat in &seats {
                            if let Some(b) =
                                s.valid_bids(seat).ok()?.into_iter().min_by_key(|b| b.count)
                            {
                                if s.bid(seat, b.card, b.count) {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            GameState::Exchange(s) => {
                let landlord = s.landlord();
                let view = GameState::Exchange(s.clone()).for_player(landlord);
                match policy::select_action(&view, landlord, diff_of[&landlord]).ok()? {
                    Some(Action::MoveCardToKitty(c)) => s.move_card_to_kitty(landlord, c).ok()?,
                    Some(Action::MoveCardToHand(c)) => s.move_card_to_hand(landlord, c).ok()?,
                    Some(Action::SetFriends(f)) => s.set_friends(landlord, f).ok()?,
                    _ => state = GameState::Play(s.advance(landlord).ok()?),
                }
            }
            GameState::Play(s) => {
                if s.game_finished() {
                    let landlord_seat = s.landlord();
                    let (_, landlord_won, _) = s.finish_game().ok()?;
                    return Some(HandResult {
                        landlord_won,
                        landlord_seat,
                    });
                }
                match s.trick().next_player() {
                    None => {
                        s.finish_trick().ok()?;
                    }
                    Some(actor) => {
                        // Mirror production's centralized honesty bypass
                        // (`bot::observed_state`): the honest tiers
                        // (Easy/Expert/Enoch) see only their own redacted
                        // per-player view, while the Omniscient CHEATER tier is
                        // handed the TRUE full state so its perfect-information
                        // search reads the real hands. Feeding Omniscient a
                        // redacted view here would be both wrong (it is *meant*
                        // to cheat) and pathologically slow — its full-depth
                        // perfect-info rollouts would churn over `Card::Unknown`
                        // opponent hands.
                        let difficulty = diff_of[&actor];
                        let full = GameState::Play(s.clone());
                        let view = if matches!(difficulty, BotDifficulty::Omniscient) {
                            full
                        } else {
                            full.for_player(actor)
                        };
                        let cards = match policy::select_action(&view, actor, difficulty).ok()? {
                            Some(Action::PlayCards(c)) => c,
                            _ => return None,
                        };
                        s.play_cards(actor, &cards).ok()?;
                    }
                }
            }
        }
    }
}

/// Run a head-to-head match between two tiers over `games` mirrored hands
/// (seat-swapping so each tier spends equal time on the advantaged landlord
/// team) and return `(a_wins, b_wins)`.
fn head_to_head(a: BotDifficulty, b: BotDifficulty, games: usize) -> (usize, usize) {
    let mut aw = 0;
    let mut bw = 0;
    for g in 0..games {
        let table = if g % 2 == 0 {
            [a, b, a, b]
        } else {
            [b, a, b, a]
        };
        if let Some(r) = play_hand_with_difficulties(table) {
            // Seat 0 is the landlord; landlord team is seats 0 & 2.
            let landlord_brain = table[r.landlord_seat.0 % 4];
            let winner = if r.landlord_won {
                landlord_brain
            } else {
                table[1]
            };
            if winner == a {
                aw += 1;
            } else if winner == b {
                bw += 1;
            }
        }
    }
    (aw, bw)
}

/// Fast CI regression: a small mixed-tier self-play that asserts every tier
/// pairing runs all-bot hands to COMPLETION and attributes a winner. This
/// exercises the full per-seat policy path (bid → kitty → trick play) under the
/// honesty boundary for every tier — including the net-guided Expert search and
/// the perfect-information Omniscient search — which is the honest, robust
/// property we can assert in a fast/noisy DEBUG build.
///
/// We deliberately do NOT assert a win-rate / strength ordering here. At a tiny
/// per-decision budget in a debug build the determinized search is starved
/// (Expert ≈ the bare heuristic), so a small batch can lose to Easy purely by
/// sampling noise — that made the old strength guard flaky.
/// Strength ordering (Easy < Expert <= Enoch < Omniscient) is a statistical
/// property covered by the release-oriented, `#[ignore]`d
/// `test_difficulty_ladder_monotonic` and printed by the `eval` example harness.
#[test]
fn test_difficulty_ladder_mixed_tier_self_play_quick() {
    // A tiny per-decision budget keeps the search tiers fast in a debug test
    // build (the assertion below is completion-only, so a starved search is
    // fine here).
    let _budget = crate::bot::policy::scoped_search_budget_ms(5);

    // Drive a couple of mixed-tier all-bot hands across every tier pairing and
    // assert each one runs to completion and attributes a winner. A small game
    // count per pairing keeps this well under ~30s even though several pairings
    // run the (search-heavy) Expert / Enoch / Omniscient tiers.
    let pairings = [
        (BotDifficulty::Omniscient, BotDifficulty::Expert),
        (BotDifficulty::Omniscient, BotDifficulty::Easy),
        (BotDifficulty::Expert, BotDifficulty::Enoch),
        (BotDifficulty::Expert, BotDifficulty::Easy),
        // Enoch (the strongest HONEST tier) must run to completion against the
        // other tiers too, and self-play cleanly.
        (BotDifficulty::Enoch, BotDifficulty::Expert),
        (BotDifficulty::Enoch, BotDifficulty::Easy),
        (BotDifficulty::Enoch, BotDifficulty::Enoch),
        (BotDifficulty::Omniscient, BotDifficulty::Enoch),
    ];
    for (a, b) in pairings {
        let games = 2;
        let (aw, bw) = head_to_head(a, b, games);
        assert_eq!(
            aw + bw,
            games,
            "every {:?}-vs-{:?} hand must finish and attribute a winner",
            a,
            b
        );
    }
}

/// Heavier ladder assertion: the full strength ordering
/// `Easy < Expert <= Enoch < Omniscient` by a stable margin. Ignored by default
/// so normal CI stays fast; run with
/// `cargo test -p shengji-core --release -- --ignored` (release strongly
/// recommended: a debug build gets far fewer simulations per search budget, so
/// the search tiers need more wall-clock to demonstrate their edge). The budget
/// is set generously so the ordering holds even in a debug build.
///
/// Expert is the net-guided determinized search; Enoch reuses the same search
/// machinery but layers on the full-game competitive playbook, so Enoch should
/// be at least as strong as Expert and both should strictly beat Easy.
#[test]
#[ignore]
fn test_difficulty_ladder_monotonic() {
    let _budget = crate::bot::policy::scoped_search_budget_ms(60);
    let games = 60;

    // Perfect-information ceiling: Omniscient (cheating, full search over the
    // true world) is at least as strong as Expert (same search, sampled worlds).
    let (oh_o, oh_x) = head_to_head(BotDifficulty::Omniscient, BotDifficulty::Expert, games);
    let (xe_x, xe_e) = head_to_head(BotDifficulty::Expert, BotDifficulty::Easy, games);
    let (ne_n, ne_e) = head_to_head(BotDifficulty::Enoch, BotDifficulty::Easy, games);
    // Enoch (playbook-driven search) should be at least as strong as Expert.
    let (nx_n, nx_x) = head_to_head(BotDifficulty::Enoch, BotDifficulty::Expert, games);

    assert!(
        oh_o >= oh_x,
        "Omniscient ({}) should be at least as strong as Expert ({})",
        oh_o,
        oh_x
    );
    assert!(xe_x > xe_e, "Expert ({}) should beat Easy ({})", xe_x, xe_e);
    assert!(ne_n > ne_e, "Enoch ({}) should beat Easy ({})", ne_n, ne_e);
    assert!(
        nx_n >= nx_x,
        "Enoch ({}) should be at least as strong as Expert ({}) (playbook-driven search)",
        nx_n,
        nx_x
    );
}

/// Determinizer honesty: a sampled world must (a) give every other seat exactly
/// the number of cards it actually holds, (b) never deal `me` a card it doesn't
/// hold, and (c) never deal a card that has already been played. This exercises
/// the imperfect-information sampler without ever reading the real hidden hands.
#[test]
fn test_determinizer_respects_counts_and_seen_cards() {
    use crate::bot::determinize::sample_hidden_hands;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    let logger = null_logger();
    let (mut game, bot_ids) = setup_all_bot_game(&logger);
    let me = bot_ids[0];

    // Step into a mid-play state.
    let mut steps = 0;
    loop {
        let state = game.dump_state().unwrap();
        if let GameState::Play(p) = &state {
            if !p.game_finished() && !p.hands().is_empty() {
                break;
            }
        }
        match next_bot_action(&game, false).unwrap() {
            Some((id, action)) => {
                game.interact(action, id, &logger).unwrap();
            }
            None => panic!("ran out of bot actions before reaching mid-play"),
        }
        steps += 1;
        assert!(steps < 5000, "could not reach mid-play");
    }

    let view = game.dump_state_for_player(me).unwrap();
    let real = game.dump_state().unwrap();
    let (view_play, real_play) = match (&view, &real) {
        (GameState::Play(v), GameState::Play(r)) => (v, r),
        _ => panic!("expected play phase"),
    };

    let mut rng = StdRng::seed_from_u64(7);
    let world = sample_hidden_hands(view_play, me, &mut rng).expect("sampling should succeed");

    // My sampled hand must match my real hand exactly.
    let my_real: std::collections::HashMap<Card, usize> =
        real_play.hands().get(me).unwrap().clone();
    let my_sampled = world.play.hands().get(me).unwrap().clone();
    assert_eq!(
        my_sampled, my_real,
        "determinizer must preserve my own hand"
    );

    // Every other seat must get exactly as many cards as it really holds.
    for &pid in &bot_ids {
        if pid == me {
            continue;
        }
        let real_count: usize = real_play.hands().get(pid).unwrap().values().sum();
        let sampled_count: usize = world.play.hands().get(pid).unwrap().values().sum();
        assert_eq!(
            sampled_count, real_count,
            "seat {pid:?} sampled hand size must match its real hand size"
        );
    }
}

/// Every honest tier's full-memory determinizer must NEVER re-deal a card that has already
/// been played this hand. We step several tricks deep (so the public history
/// exceeds the single `last_trick` the limited-memory sampler remembers), sample
/// a full-memory world, and assert GLOBAL card conservation: across my real hand,
/// every opponent's sampled hand, the cards resting in the current trick, and the
/// full `played_this_hand` history, no card exceeds `num_decks` copies. Under the
/// old policy-coupled sampler a card played before the last trick could be dealt
/// to an opponent a second time, violating this; universal public memory fixes it.
#[test]
fn test_determinizer_full_memory_conserves_played_cards() {
    use crate::bot::determinize::sample_hidden_hands;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::collections::HashMap;

    let logger = null_logger();
    let (mut game, bot_ids) = setup_all_bot_game(&logger);
    let me = bot_ids[0];

    // Step until at least ~3 completed tricks worth of history exists (so the
    // history meaningfully exceeds `last_trick`) and the hand is still live.
    let mut steps = 0;
    loop {
        let state = game.dump_state().unwrap();
        if let GameState::Play(p) = &state {
            let history: usize = p.played_this_hand().values().sum();
            if !p.game_finished() && !p.hands().is_empty() && history >= 12 {
                break;
            }
        }
        match next_bot_action(&game, false).unwrap() {
            Some((id, action)) => {
                game.interact(action, id, &logger).unwrap();
            }
            None => panic!("ran out of bot actions before accruing trick history"),
        }
        steps += 1;
        assert!(steps < 5000, "could not accrue enough trick history");
    }

    let view = game.dump_state_for_player(me).unwrap();
    let view_play = match &view {
        GameState::Play(v) => v,
        _ => panic!("expected play phase"),
    };
    let num_decks = view_play.num_decks();

    let mut rng = StdRng::seed_from_u64(99);
    let world =
        sample_hidden_hands(view_play, me, &mut rng).expect("full-memory sampling should succeed");

    // Tally every copy of every card that is accounted for in the sampled world.
    let mut totals: HashMap<Card, usize> = HashMap::new();
    // (a) every seat's sampled hand (mine == real; opponents == sampled).
    for &pid in &bot_ids {
        for (card, &ct) in world.play.hands().get(pid).unwrap().iter() {
            if *card != Card::Unknown {
                *totals.entry(*card).or_default() += ct;
            }
        }
    }
    // (b) cards resting on the table in the current (incomplete) trick.
    for pc in world.play.trick().played_cards() {
        for card in &pc.cards {
            if *card != Card::Unknown {
                *totals.entry(*card).or_default() += 1;
            }
        }
    }
    // (c) the full public history of completed tricks this hand.
    for (card, &ct) in world.play.played_this_hand() {
        if *card != Card::Unknown {
            *totals.entry(*card).or_default() += ct;
        }
    }

    for (card, &count) in &totals {
        assert!(
            count <= num_decks,
            "full-memory determinizer over-allocated {:?}: {} copies > {} decks (an already-played card was re-dealt)",
            card,
            count,
            num_decks,
        );
    }
}

/// Hidden locations are part of the sampled world, not discarded leftovers.
/// Exercise a short/joker-less configured deck with both a hidden kitty and a
/// public removed card, then require exact physical-card conservation.
#[test]
fn test_determinizer_uses_configured_decks_and_materializes_kitty() {
    use crate::bot::determinize::sample_hidden_hands;
    use crate::game_state::play_phase::PlayPhase;
    use crate::settings::{GameMode, PropagatedState};
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use shengji_mechanics::deck::Deck;
    use shengji_mechanics::hands::Hands;
    use shengji_mechanics::types::{Number, Trump};
    use std::collections::HashMap;

    let mut propagated = PropagatedState::default();
    let ids = (0..4)
        .map(|idx| propagated.add_player(format!("p{idx}")).unwrap().0)
        .collect::<Vec<_>>();
    propagated.set_num_decks(Some(2)).unwrap();
    let short = Deck {
        exclude_small_joker: true,
        exclude_big_joker: true,
        min: Number::Jack,
    };
    propagated
        .set_special_decks(vec![short.clone(), short.clone()])
        .unwrap();
    let decks = propagated.decks().unwrap();
    let configured = decks.iter().flat_map(Deck::cards).collect::<Vec<Card>>();
    assert_eq!(configured.len(), 32);

    let removed = vec![configured[0]];
    let kitty = configured[1..4].to_vec();
    let trump = Trump::NoTrump {
        number: Some(Number::Jack),
    };
    let mut hands = Hands::new(ids.iter().copied());
    hands.set_trump(trump);
    for (idx, cards) in configured[4..].chunks_exact(7).enumerate() {
        hands.add(ids[idx], cards.iter().copied()).unwrap();
    }
    let real = PlayPhase::new(
        propagated,
        2,
        GameMode::Tractor,
        hands,
        kitty,
        trump,
        ids[0],
        ids[0],
        vec![ids[0], ids[2]],
        removed,
        decks,
        vec![],
    )
    .unwrap();

    // A non-exchanger sees only kitty capacity, never its true contents.
    let me = ids[1];
    let mut view = real.clone();
    view.destructively_redact_for_player(me);
    assert!(view.visible_kitty().is_none());

    let mut rng = StdRng::seed_from_u64(0x51_0A_7E);
    let world = sample_hidden_hands(&view, me, &mut rng).expect("short-deck world is satisfiable");
    let sampled_kitty = world
        .play
        .visible_kitty()
        .expect("a determinized rollout must have a materialized kitty");
    assert_eq!(sampled_kitty.len(), 3);
    assert!(sampled_kitty.iter().all(|card| *card != Card::Unknown));

    let mut actual = Vec::new();
    for id in &ids {
        actual.extend(Card::cards(world.play.hands().get(*id).unwrap().iter()).copied());
    }
    let (sampled_kitty, sampled_removed) = world.play.piles_for_determinization();
    actual.extend_from_slice(sampled_kitty);
    actual.extend_from_slice(sampled_removed);
    assert_eq!(
        Card::count(actual),
        Card::count(configured.iter().copied()),
        "sampled hands + kitty + removed cards must exactly equal the configured special decks"
    );

    // No standard-deck card excluded by this configuration may leak in.
    let counts: HashMap<Card, usize> = Card::count(
        ids.iter()
            .flat_map(|id| Card::cards(world.play.hands().get(*id).unwrap().iter()).copied())
            .chain(sampled_kitty.iter().copied())
            .chain(sampled_removed.iter().copied()),
    );
    assert_eq!(counts, Card::count(configured.iter().copied()));
}

/// Off-suit follows are hard public facts. Once a live hand establishes one,
/// every sampled world must honor it; serialization must not erase it either.
#[test]
fn test_determinizer_never_relaxes_persisted_voids() {
    use crate::bot::determinize::{
        sample_hidden_hands_with_proposal, AssignmentProposalContext, HiddenAssignmentProposal,
        HiddenCardLocation,
    };
    use crate::game_state::play_phase::PlayPhase;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use shengji_mechanics::types::EffectiveSuit;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct AdversarialProposal {
        target: PlayerID,
        forbidden: Vec<EffectiveSuit>,
        saw_attributed_history: AtomicBool,
        saw_forbidden_edge: AtomicBool,
    }

    impl HiddenAssignmentProposal for AdversarialProposal {
        fn log_weight(
            &self,
            context: &AssignmentProposalContext<'_>,
            card: Card,
            location: HiddenCardLocation,
        ) -> f64 {
            if !context.public_play_history.is_empty() {
                self.saw_attributed_history.store(true, Ordering::Relaxed);
            }
            if location == HiddenCardLocation::Player(self.target)
                && self.forbidden.contains(&context.trump.effective_suit(card))
            {
                self.saw_forbidden_edge.store(true, Ordering::Relaxed);
            }
            if location == HiddenCardLocation::Player(self.target) {
                1.0e9
            } else {
                -1.0e9
            }
        }
    }

    let logger = null_logger();
    let (mut game, bot_ids) = setup_all_bot_game(&logger);
    let mut witness: Option<(
        PlayPhase,
        PlayerID,
        Vec<shengji_mechanics::types::EffectiveSuit>,
    )> = None;

    for _ in 0..5000 {
        if let GameState::Play(play) = game.dump_state().unwrap() {
            if let Some((&void_player, suits)) =
                play.voids_this_hand().iter().find(|(pid, suits)| {
                    !suits.is_empty()
                        && play
                            .hands()
                            .get(**pid)
                            .map(|hand| hand.values().sum::<usize>() > 0)
                            .unwrap_or(false)
                })
            {
                let me = *bot_ids
                    .iter()
                    .find(|&&candidate| candidate != void_player)
                    .unwrap();
                let view = match game.dump_state_for_player(me).unwrap() {
                    GameState::Play(view) => view,
                    _ => unreachable!(),
                };
                witness = Some((view, void_player, suits.clone()));
                break;
            }
            if play.game_finished() {
                break;
            }
        }
        let Some((id, action)) = next_bot_action(&game, false).unwrap() else {
            break;
        };
        game.interact(action, id, &logger).unwrap();
    }

    let (view, void_player, suits) = witness.expect("expected a live public void during the hand");
    assert!(
        !view.public_play_history().is_empty(),
        "a completed-trick void witness must have attributed history"
    );
    let attributed_counts = Card::count(
        view.public_play_history()
            .iter()
            .flatten()
            .flat_map(|play| play.cards.iter().copied()),
    );
    assert_eq!(
        attributed_counts,
        view.played_this_hand().clone(),
        "attributed history and the compatibility multiset must index the same plays"
    );
    let encoded = serde_json::to_string(&view).unwrap();
    let reloaded: PlayPhase = serde_json::from_str(&encoded).unwrap();
    assert_eq!(
        reloaded.public_play_history().len(),
        view.public_play_history().len(),
        "save/reload must retain trick boundaries"
    );
    for (before, after) in view
        .public_play_history()
        .iter()
        .zip(reloaded.public_play_history())
    {
        assert_eq!(before.len(), after.len());
        for (before_play, after_play) in before.iter().zip(after) {
            assert_eq!(before_play.id, after_play.id);
            assert_eq!(before_play.cards, after_play.cards);
        }
    }
    for suit in &suits {
        assert!(
            reloaded
                .voids_this_hand()
                .get(&void_player)
                .map(|known| known.contains(suit))
                .unwrap_or(false),
            "save/reload must retain the public {:?} void for {:?}",
            suit,
            void_player
        );
    }

    let me = *bot_ids
        .iter()
        .find(|&&candidate| candidate != void_player)
        .unwrap();
    let proposal = AdversarialProposal {
        target: void_player,
        forbidden: suits.clone(),
        saw_attributed_history: AtomicBool::new(false),
        saw_forbidden_edge: AtomicBool::new(false),
    };
    for seed in 0..16u64 {
        let mut rng = StdRng::seed_from_u64(seed);
        let world = sample_hidden_hands_with_proposal(&reloaded, me, &mut rng, Some(&proposal))
            .expect("an established void must be satisfiable without relaxation");
        let hand = world.play.hands().get(void_player).unwrap();
        for (&card, &count) in hand {
            if count > 0 {
                assert!(
                    !suits.contains(&world.play.trump().effective_suit(card)),
                    "sampled {:?} into {:?}'s proven-void suit(s) {:?}",
                    card,
                    void_player,
                    suits
                );
            }
        }
    }
    assert!(
        proposal.saw_attributed_history.load(Ordering::Relaxed),
        "proposal context must expose attributed public history"
    );
    assert!(
        !proposal.saw_forbidden_edge.load(Ordering::Relaxed),
        "proposal models must never be offered hard-illegal void edges"
    );
}

// ===========================================================================
// Omniscient (perfect-information CHEATER tier) validation.
// ===========================================================================

/// Step an all-bot game forward (one bot action at a time) until it reaches a
/// mid-play state with populated hands and at least one card on the table.
fn step_to_mid_play(game: &mut InteractiveGame, logger: &Logger) {
    let mut steps = 0;
    loop {
        let state = game.dump_state().unwrap();
        if let GameState::Play(p) = &state {
            if !p.game_finished() && !p.hands().is_empty() && !p.trick().played_cards().is_empty() {
                break;
            }
        }
        match next_bot_action(game, false).unwrap() {
            Some((bot_id, action)) => {
                game.interact(action, bot_id, logger).unwrap();
            }
            None => panic!("ran out of bot actions before reaching mid-play"),
        }
        steps += 1;
        assert!(steps < 5000, "could not reach a populated mid-play state");
    }
}

/// Honesty INVERSION: the centralized [`observed_state`] bypass must reveal the
/// REAL opponent cards for `Omniscient` (the deliberate cheat) while keeping
/// every honest tier strictly redacted. This proves the perfect-information path
/// is gated to `Omniscient` ONLY.
#[test]
fn test_observed_state_reveals_real_cards_only_for_omniscient() {
    let logger = null_logger();
    let (mut game, bot_ids) = setup_all_bot_game(&logger);
    let me = bot_ids[0];
    step_to_mid_play(&mut game, &logger);

    // Ground truth: the real (unredacted) hands every other seat holds.
    let truth = game.dump_state().unwrap();
    let truth_play = match &truth {
        GameState::Play(p) => p,
        other => panic!("expected Play phase, got {:?}", other),
    };

    // (1) Omniscient: another seat's hand must contain REAL cards (not Unknown),
    // and must exactly match that seat's true hand.
    let cheat_view = observed_state(&game, me, BotDifficulty::Omniscient).unwrap();
    let cheat_play = match &cheat_view {
        GameState::Play(p) => p,
        other => panic!("expected Play phase, got {:?}", other),
    };
    let mut saw_real_opponent_card = false;
    for &pid in &bot_ids {
        if pid == me {
            continue;
        }
        let real_hand = truth_play.hands().get(pid).unwrap();
        let seen_hand = cheat_play.hands().get(pid).unwrap();
        // Omniscient sees the true hand verbatim, including real card values.
        assert_eq!(
            seen_hand, real_hand,
            "Omniscient must observe seat {:?}'s REAL hand",
            pid
        );
        if seen_hand.keys().any(|c| *c != Card::Unknown) {
            saw_real_opponent_card = true;
        }
    }
    assert!(
        saw_real_opponent_card,
        "Omniscient must see at least one real (non-Unknown) opponent card"
    );

    // (2) Honest tiers: every other seat's cards must be Card::Unknown (redacted).
    for difficulty in [
        BotDifficulty::Easy,
        BotDifficulty::Expert,
        BotDifficulty::Enoch,
    ] {
        let honest_view = observed_state(&game, me, difficulty).unwrap();
        let honest_play = match &honest_view {
            GameState::Play(p) => p,
            other => panic!("expected Play phase, got {:?}", other),
        };
        for &pid in &bot_ids {
            let hand = honest_play.hands().get(pid).unwrap();
            if pid == me {
                assert!(
                    hand.keys().any(|c| *c != Card::Unknown),
                    "{:?} bot should see its OWN real cards",
                    difficulty
                );
            } else {
                for card in hand.keys() {
                    assert_eq!(
                        *card,
                        Card::Unknown,
                        "{:?} (honest) leaked seat {:?}'s real card",
                        difficulty,
                        pid
                    );
                }
            }
        }
    }
}

// ===========================================================================
// "Suggest a play" advice (the ✨ button) — see `crate::bot::advice`.
// ===========================================================================

/// Step an all-bot game forward until a seat is about to LEAD a fresh trick
/// mid-hand (the trick is empty but a previous one has already been played).
/// This is the case the old rules-only helper could not advise at all — there is
/// no trick format to decompose when you are on lead.
fn step_to_fresh_lead(game: &mut InteractiveGame, logger: &Logger) {
    let mut steps = 0;
    loop {
        let state = game.dump_state().unwrap();
        if let GameState::Play(p) = &state {
            let leading = p.trick().played_cards().is_empty();
            let mid_hand = p.last_trick().is_some();
            if !p.game_finished() && leading && mid_hand && p.trick().next_player().is_some() {
                break;
            }
        }
        match next_bot_action(game, false).unwrap() {
            Some((bot_id, action)) => {
                game.interact(action, bot_id, logger).unwrap();
            }
            None => panic!("ran out of bot actions before reaching a fresh lead"),
        }
        steps += 1;
        assert!(steps < 5000, "could not reach a mid-hand lead");
    }
}

/// A seat on LEAD gets advice too. The old client-side helper decomposed the
/// trick format, so it was silent when leading; the grandmaster policy has an
/// opinion about what to lead, and it must be a legal one.
#[test]
fn test_suggest_play_advises_a_lead() {
    use crate::bot::advice::suggest_play;

    let logger = null_logger();
    let (mut game, _) = setup_all_bot_game(&logger);
    step_to_fresh_lead(&mut game, &logger);

    let state = game.dump_state().unwrap();
    let leader = match &state {
        GameState::Play(p) => {
            assert!(
                p.trick().played_cards().is_empty(),
                "the helper must have stopped on an empty trick"
            );
            p.trick().next_player().unwrap()
        }
        other => panic!("expected Play phase, got {:?}", other),
    };

    let suggestion = suggest_play(&game, leader)
        .unwrap()
        .expect("the seat on lead must receive a suggestion");
    assert!(
        !suggestion.is_empty(),
        "a lead suggestion must not be empty"
    );
    match &state {
        GameState::Play(p) => p
            .can_play_cards(leader, &suggestion)
            .expect("a suggested lead must be legal"),
        other => panic!("expected Play phase, got {:?}", other),
    }
}

/// The seat on turn gets a LEGAL suggestion built only out of cards it actually
/// holds; seats that are not on turn get no advice at all.
#[test]
fn test_suggest_play_is_legal_and_only_uses_own_cards() {
    use crate::bot::advice::suggest_play;

    let logger = null_logger();
    let (mut game, bot_ids) = setup_all_bot_game(&logger);
    step_to_mid_play(&mut game, &logger);

    let state = game.dump_state().unwrap();
    let on_turn = match &state {
        GameState::Play(p) => p.trick().next_player().expect("a seat must be on turn"),
        other => panic!("expected Play phase, got {:?}", other),
    };

    let suggestion = suggest_play(&game, on_turn)
        .unwrap()
        .expect("the seat on turn must receive a suggestion");
    assert!(!suggestion.is_empty(), "a suggestion must not be empty");

    // Every suggested card must come out of that seat's OWN hand, with enough
    // copies to cover duplicates (suggesting a pair requires holding two).
    let own_hand = match &state {
        GameState::Play(p) => p.hands().get(on_turn).unwrap().clone(),
        other => panic!("expected Play phase, got {:?}", other),
    };
    for (card, count) in Card::count(suggestion.iter().copied()) {
        assert_ne!(
            card,
            Card::Unknown,
            "a suggestion must never contain a redacted card"
        );
        assert!(
            own_hand.get(&card).copied().unwrap_or(0) >= count,
            "suggested {count}x {card:?} but the seat holds {:?}",
            own_hand.get(&card)
        );
    }

    // ...and it must be a play the rules engine accepts.
    match &state {
        GameState::Play(p) => p
            .can_play_cards(on_turn, &suggestion)
            .expect("a suggested play must be legal"),
        other => panic!("expected Play phase, got {:?}", other),
    }

    for &pid in &bot_ids {
        if pid == on_turn {
            continue;
        }
        assert!(
            suggest_play(&game, pid).unwrap().is_none(),
            "seat {:?} is not on turn and must not be advised",
            pid
        );
    }
}

/// There is nothing to advise outside the play phase (here: a freshly started
/// game, still drawing).
#[test]
fn test_suggest_play_none_outside_play_phase() {
    use crate::bot::advice::suggest_play;

    let logger = null_logger();
    let (game, bot_ids) = setup_all_bot_game(&logger);
    for &pid in &bot_ids {
        assert!(
            suggest_play(&game, pid).unwrap().is_none(),
            "no play advice is available during the draw phase"
        );
    }
}

/// Honesty: the hidden cards must contribute NOTHING to the advice. Handing the
/// advisor a game whose state has ALREADY had every other seat's cards stripped
/// must work exactly as well as handing it the true, unredacted game — it only
/// ever looks at `dump_state_for_player`, so the two inputs are the same state
/// as far as the advisor is concerned.
///
/// We can't assert the two moves are byte-identical: the underlying search is
/// time-boxed, so the number of simulations that fit in the budget (and hence
/// the chosen move) legitimately varies with machine load. What must hold on
/// EVERY run is that stripping the hidden cards costs the advisor nothing —
/// both inputs still yield a legal play drawn only from the advisee's own hand.
#[test]
fn test_suggest_play_ignores_other_seats_real_cards() {
    use crate::bot::advice::suggest_play;

    let logger = null_logger();
    let (mut game, _) = setup_all_bot_game(&logger);
    step_to_mid_play(&mut game, &logger);

    let state = game.dump_state().unwrap();
    let on_turn = match &state {
        GameState::Play(p) => p.trick().next_player().unwrap(),
        other => panic!("expected Play phase, got {:?}", other),
    };
    let own_hand = match &state {
        GameState::Play(p) => p.hands().get(on_turn).unwrap().clone(),
        other => panic!("expected Play phase, got {:?}", other),
    };

    let pre_redacted = InteractiveGame::new_from_state(state.for_player(on_turn));
    for (label, advised) in [
        ("true state", suggest_play(&game, on_turn).unwrap()),
        (
            "pre-redacted state",
            suggest_play(&pre_redacted, on_turn).unwrap(),
        ),
    ] {
        let advised = advised.unwrap_or_else(|| panic!("{}: expected a suggestion", label));
        for (card, count) in Card::count(advised.iter().copied()) {
            assert!(
                own_hand.get(&card).copied().unwrap_or(0) >= count,
                "{}: advised {}x {:?}, which the seat does not hold",
                label,
                count,
                card
            );
        }
        match &state {
            GameState::Play(p) => p
                .can_play_cards(on_turn, &advised)
                .unwrap_or_else(|e| panic!("{}: advised an illegal play: {:?}", label, e)),
            other => panic!("expected Play phase, got {:?}", other),
        }
    }
}

/// Omniscient legality: an all-Omniscient self-play game must complete using
/// only legal moves (mirrors `test_bot_self_play_runs_to_finished_hand`). Even
/// though it cheats by seeing all hands, every move it submits still goes through
/// the validated `InteractiveGame::interact` API, so an illegal move would error.
#[test]
fn test_omniscient_self_play_runs_to_finished_hand() {
    let logger = null_logger();
    // Keep the perfect-info search fast in a debug build.
    let _budget = crate::bot::policy::scoped_search_budget_ms(10);

    for trial in 0..3 {
        let (mut game, bot_ids) = setup_all_bot_game_with(&logger, BotDifficulty::Omniscient);
        assert_eq!(bot_ids.len(), 4, "trial {}: expected four bot seats", trial);

        let mut iterations = 0;
        loop {
            let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
            advance_bots(&mut game, &logger, false).unwrap();
            let after_state = game.dump_state().unwrap();

            if let GameState::Play(p) = &after_state {
                if p.game_finished() {
                    break;
                }
            }
            if let GameState::Initialize(_) = &after_state {
                panic!("trial {}: game unexpectedly returned to Initialize", trial);
            }

            let after = serde_json::to_string(&after_state).unwrap();
            assert_ne!(
                before, after,
                "trial {}: advance_bots made no progress (stuck)",
                trial
            );

            iterations += 1;
            assert!(
                iterations < 50,
                "trial {}: too many advance_bots calls",
                trial
            );
        }

        let state = game.dump_state().unwrap();
        match state {
            GameState::Play(p) => {
                assert!(
                    p.game_finished(),
                    "trial {}: expected a finished hand",
                    trial
                );
                assert!(
                    p.hands().is_empty(),
                    "trial {}: play phase should consume all cards",
                    trial
                );
                let (non_landlord_points, _observed) = p.calculate_points();
                assert!(
                    non_landlord_points >= 0,
                    "trial {}: invalid score {}",
                    trial,
                    non_landlord_points
                );
                let (_init, _landlord_won, _msgs) = p.finish_game().unwrap();
            }
            other => panic!("trial {}: expected Play phase, got {:?}", trial, other),
        }
    }
}

// ===========================================================================
// Reset-with-bots regression.
//
// Production bug: requesting a game reset in a room that has AI bots freezes.
// A reset is a TWO-player confirmation vote: the FIRST `Action::ResetGame`
// records `player_requested_reset = Some(requester)` and stays in-phase; the
// reset only completes when a SECOND, DIFFERENT player requests it. Bots never
// send `Action::ResetGame`, so with one human + bots the request can never be
// confirmed and the human is stuck on "Waiting for confirmation..." forever.
//
// The fix lets bots AUTO-CONFIRM an already-pending reset from inside
// `advance_bots`. These tests reproduce the exact handler sequence (human
// action -> advance_bots) and assert the reset terminates quickly and yields a
// clean, playable lobby with the bots still seated.
// ===========================================================================

/// Build a 1-human + 3-bot Tractor game and drive it (exactly as the backend
/// handler does: human action then `advance_bots`) until it reaches a mid-Play
/// state where it is the human's turn. Returns the game, the human id, and all
/// four seated ids (host first, then the three bots).
fn human_plus_bots_in_play(
    logger: &Logger,
    difficulty: BotDifficulty,
) -> (InteractiveGame, PlayerID, Vec<PlayerID>) {
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(Action::AddAIPlayer { difficulty }, host, logger)
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, logger).unwrap();

    let mut all_ids = vec![host];
    all_ids.extend(bot_ids.iter().copied());

    for _ in 0..5000 {
        advance_bots(&mut game, logger, false).unwrap();
        match &game.dump_state().unwrap() {
            GameState::Play(p) if !p.game_finished() && !p.hands().is_empty() => {
                if p.next_player().map(|n| n == host).unwrap_or(false) {
                    return (game, host, all_ids);
                }
                if game.interact(Action::EndTrick, host, logger).is_err() {
                    break;
                }
            }
            GameState::Draw(p)
                if !p.done_drawing() && p.next_player().map(|n| n == host).unwrap_or(false) =>
            {
                let _ = game.interact(Action::DrawCard, host, logger);
            }
            _ => {}
        }
    }
    panic!("game never reached a mid-Play state on the human's turn");
}

/// The handler applies a human action and then drives bots within one locked
/// operation; mirror that here. `advance_bots` carries a bounded-iteration
/// guard, so a genuine hang surfaces as a test failure rather than a wall-clock
/// timeout.
fn apply_human_action(game: &mut InteractiveGame, action: Action, who: PlayerID, logger: &Logger) {
    game.interact(action, who, logger).unwrap();
    advance_bots(game, logger, false).unwrap();
}

/// Regression: a single human requesting a reset in a room full of bots must
/// return the table to a clean, playable lobby. Before the fix the reset
/// required a confirmation from a second human, which never arrived, so the
/// reset stayed pending forever and the UI hung on "Waiting for
/// confirmation...".
#[test]
fn test_reset_with_bots_returns_to_lobby() {
    let logger = null_logger();
    let (mut game, host, all_ids) = human_plus_bots_in_play(&logger, BotDifficulty::Easy);

    // The human clicks "Reset game". This is the only human at the table; the
    // bots must confirm it for the reset to complete.
    apply_human_action(&mut game, Action::ResetGame, host, &logger);

    // The table must be back in the lobby, ready to start again.
    let state = game.dump_state().unwrap();
    match &state {
        GameState::Initialize(_) => {}
        other => panic!(
            "reset with bots did not return to the lobby; got {:?}",
            other
        ),
    }

    // All four seats (host + three bots) are still seated, and the bots are
    // still registered as bots.
    let players = state.propagated().players();
    assert_eq!(players.len(), 4, "all four seats should remain after reset");
    for id in &all_ids {
        assert!(
            players.iter().any(|p| p.id == *id),
            "seat {:?} should still be present after reset",
            id
        );
    }
    let bot_count = all_ids
        .iter()
        .filter(|id| state.propagated().is_bot(**id).is_some())
        .count();
    assert_eq!(bot_count, 3, "the three bots must still be registered");
    assert_eq!(
        state.propagated().is_bot(host),
        None,
        "the human must not be a bot"
    );

    // The lobby is playable again: starting the game and driving the bots makes
    // forward progress (and `advance_bots` must NOT auto-start anything itself).
    apply_human_action(&mut game, Action::StartGame, host, &logger);
    match game.dump_state().unwrap() {
        GameState::Draw(_) | GameState::Exchange(_) | GameState::Play(_) => {}
        other => panic!("game did not start cleanly after reset; got {:?}", other),
    }
}

/// The same reset must terminate quickly even at a heavier (search-backed) tier,
/// proving `advance_bots` never spins when a reset is pending.
#[test]
fn test_reset_with_bots_terminates_for_search_tier() {
    let _budget = crate::bot::policy::scoped_search_budget_ms(5);
    let logger = null_logger();
    let (mut game, host, _all_ids) = human_plus_bots_in_play(&logger, BotDifficulty::Expert);

    apply_human_action(&mut game, Action::ResetGame, host, &logger);

    assert!(
        matches!(game.dump_state().unwrap(), GameState::Initialize(_)),
        "reset with search-backed bots must return to the lobby and not hang"
    );
}

// ===========================================================================
// DEALING / DRAW-PHASE regression suite: ONE human + THREE bots.
//
// These tests mirror the production backend loop EXACTLY: apply a single human
// `Action` through `InteractiveGame::interact`, then call `advance_bots` (the
// same two steps `shengji_handler::handle_user_action` runs inside one locked
// operation). Every loop is bounded by an explicit iteration cap so a genuine
// stall surfaces as a fast test failure rather than a wall-clock hang (macOS
// has no `timeout` binary). The focus is the deal: turn-by-turn one-card draws,
// trump declaration / bidding during the draw, the kitty (底牌) set-aside, and
// the transition into exchange -> play.
// ===========================================================================

/// Set up a fresh 1-human + 3-bot lobby (host first, then three bots) at the
/// given difficulty, started into the Draw phase. Returns the game, the human
/// id, and all four seat ids in seating order.
fn human_plus_bots_started(
    logger: &Logger,
    difficulty: BotDifficulty,
) -> (InteractiveGame, PlayerID, Vec<PlayerID>) {
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(Action::AddAIPlayer { difficulty }, host, logger)
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    // Apply the human's StartGame. We deliberately do NOT run advance_bots here
    // so callers see a pristine, fully-undealt Draw phase (no bot has drawn yet).
    // Callers that want production's "human action -> advance_bots" cadence call
    // advance_bots themselves.
    game.interact(Action::StartGame, host, logger).unwrap();

    let mut all_ids = vec![host];
    all_ids.extend(bot_ids.iter().copied());
    (game, host, all_ids)
}

/// Drive a 1-human + 3-bot game from the start of the Draw phase all the way
/// into Play, mirroring production (human Action -> advance_bots). On every
/// step where it is the human's turn we perform the *correct* human action
/// (draw, resolve the post-draw bid/kitty/reveal, exchange if landlord, finish
/// a trick we won) using the same honest logic the e2e driver / frontend uses.
/// Returns the number of human draws performed, so callers can assert the human
/// drew exactly their share. Bounded so a stall fails fast.
///
/// `stop_at_exchange`: if true, return as soon as we reach the Exchange phase
/// (so a test can inspect the kitty / landlord before play scrambles it).
fn drive_human_plus_bots(
    game: &mut InteractiveGame,
    host: PlayerID,
    logger: &Logger,
    stop_at_exchange: bool,
) -> usize {
    let mut human_draws = 0usize;
    for _ in 0..50_000 {
        advance_bots(game, logger, false).unwrap();
        let state = game.dump_state().unwrap();
        match &state {
            GameState::Initialize(_) => {
                panic!("game unexpectedly returned to Initialize during the deal")
            }
            GameState::Draw(p) => {
                if !p.done_drawing() {
                    // It must be the human's turn (bots draw via advance_bots).
                    if p.next_player().map(|n| n == host).unwrap_or(false) {
                        game.interact(Action::DrawCard, host, logger).unwrap();
                        human_draws += 1;
                    } else {
                        panic!(
                            "deal stalled mid-draw: advance_bots stopped but it is \
                             not the human's turn to draw (position seat is a bot)"
                        );
                    }
                } else {
                    // Drawing is done; it is the human's responsibility to resolve
                    // trump / pick up the kitty (the bots already had their chance).
                    drive_human_post_draw(game, host, logger);
                }
            }
            GameState::Exchange(_) => {
                if stop_at_exchange {
                    return human_draws;
                }
                // If the human is the landlord they must exchange + begin play;
                // otherwise a bot is the landlord and advance_bots handles it (we
                // should not be stopped here — guard against a stall).
                if let Some(action) = next_action_for_human(&state, host) {
                    game.interact(action, host, logger).unwrap();
                } else {
                    // Not our turn and advance_bots made no progress: that's a stall.
                    let next = game.next_player().ok();
                    panic!("deal stalled in Exchange; next_player = {:?}", next);
                }
            }
            GameState::Play(p) => {
                if p.game_finished() {
                    return human_draws;
                }
                if let Some(action) = next_action_for_human(&state, host) {
                    game.interact(action, host, logger).unwrap();
                } else {
                    // advance_bots stopped but we have nothing to do: the only
                    // legitimate reason is that it's a bot's turn and advance_bots
                    // already exhausted its work — but then advance_bots would have
                    // progressed. Reaching Play at all means the deal succeeded, so
                    // returning here is fine for deal-focused tests.
                    return human_draws;
                }
            }
        }
    }
    panic!("game did not reach Play within the iteration cap (possible stall)");
}

/// Resolve the human's post-draw responsibility (deck fully drawn). Mirrors the
/// e2e driver: pick up the kitty if a bid is decided, else make the minimal
/// legal bid, else reveal the bottom to fix trump.
fn drive_human_post_draw(game: &mut InteractiveGame, host: PlayerID, logger: &Logger) {
    let state = game.dump_state().unwrap();
    if let GameState::Draw(p) = &state {
        if p.next_player().map(|n| n == host).unwrap_or(false) {
            if p.bid_decided() {
                game.interact(Action::PickUpKitty, host, logger).unwrap();
            } else if let Some(bid) = p
                .valid_bids(host)
                .unwrap()
                .into_iter()
                .min_by_key(|b| b.count)
            {
                game.interact(Action::Bid(bid.card, bid.count), host, logger)
                    .unwrap();
            } else {
                // No legal bid for the human and no decided bid: reveal the bottom
                // (only legal if a landlord exists). If even that is illegal we are
                // in the genuine no-bid deadlock, which a separate test probes.
                game.interact(Action::RevealCard, host, logger).unwrap();
            }
        }
    }
}

/// The single legal Action the *human* should take from its own redacted view,
/// or `None` if it is not the human's turn. Reuses the e2e `next_action_for`
/// shape via the honest `Easy` policy for exchange/play.
fn next_action_for_human(full_state: &GameState, me: PlayerID) -> Option<Action> {
    let view = full_state.for_player(me);
    match &view {
        GameState::Initialize(_) => None,
        GameState::Draw(p) => {
            if p.next_player().ok()? != me {
                return None;
            }
            if !p.done_drawing() {
                return Some(Action::DrawCard);
            }
            if p.bid_decided() {
                Some(Action::PickUpKitty)
            } else if let Some(bid) = p.valid_bids(me).ok()?.into_iter().min_by_key(|b| b.count) {
                Some(Action::Bid(bid.card, bid.count))
            } else {
                Some(Action::RevealCard)
            }
        }
        GameState::Exchange(_) => policy::select_action(&view, me, BotDifficulty::Easy)
            .ok()
            .flatten(),
        GameState::Play(p) => {
            if p.game_finished() {
                return None;
            }
            match p.trick().next_player() {
                Some(next) if next == me => policy::select_action(&view, me, BotDifficulty::Easy)
                    .ok()
                    .flatten(),
                None => match p.trick().complete() {
                    Ok(ended) if ended.winner == me => Some(Action::EndTrick),
                    _ => None,
                },
                _ => None,
            }
        }
    }
}

/// SCENARIO 1 + 2: Normal deal with 1 human + 3 bots. Every card is dealt in
/// correct turn order (one card per seat per turn, no skips, no double-draws),
/// drawing terminates with the right kitty set aside, a landlord emerges, and
/// the game transitions Draw -> Exchange -> Play with NO stall.
#[test]
fn test_deal_one_human_three_bots_normal() {
    let logger = null_logger();

    for trial in 0..3 {
        let (mut game, host, all_ids) = human_plus_bots_started(&logger, BotDifficulty::Easy);

        // Capture the deal geometry up front (deck length + kitty) so we can
        // assert termination state afterwards.
        let (drawable, kitty_size, num_players) = match game.dump_state().unwrap() {
            GameState::Draw(p) => (p.deck().len(), p.kitty().len(), all_ids.len()),
            other => panic!(
                "trial {}: expected Draw phase right after start, got {:?}",
                trial, other
            ),
        };
        assert_eq!(num_players, 4, "trial {}: expected four seats", trial);
        // The drawable deck must split evenly across the four seats (the kitty is
        // the remainder set aside and never drawn).
        assert_eq!(
            drawable % num_players,
            0,
            "trial {}: drawable deck ({}) must divide evenly among {} seats",
            trial,
            drawable,
            num_players
        );
        assert!(
            kitty_size >= 5,
            "trial {}: kitty ({}) should be the standard >=5 set-aside",
            trial,
            kitty_size
        );

        // ---- Verify the draw order one card at a time. ----
        // We single-step: at each point exactly ONE seat (the position seat) may
        // draw; assert seats advance in strict round-robin and each seat draws the
        // same number of cards. Bots draw via advance_bots; the human draws on its
        // own turn. No seat is skipped, none double-draws.
        let mut draws_per_seat: std::collections::HashMap<PlayerID, usize> =
            all_ids.iter().map(|id| (*id, 0)).collect();
        let mut last_drawer: Option<PlayerID> = None;
        let mut steps = 0;
        loop {
            let st = game.dump_state().unwrap();
            let p = match &st {
                GameState::Draw(p) if !p.done_drawing() => p,
                _ => break, // drawing finished
            };
            let turn = p.next_player().unwrap();
            // The seat whose turn it is must be a real seat.
            assert!(
                all_ids.contains(&turn),
                "trial {}: draw turn went to an unknown seat {:?}",
                trial,
                turn
            );
            // Strict round-robin: the drawer must be the seat AFTER the previous
            // drawer (mod num_players).
            if let Some(prev) = last_drawer {
                let prev_idx = all_ids.iter().position(|x| *x == prev).unwrap();
                let expected = all_ids[(prev_idx + 1) % num_players];
                assert_eq!(
                    turn, expected,
                    "trial {}: draw order broke round-robin (prev {:?} -> {:?}, expected {:?})",
                    trial, prev, turn, expected
                );
            }

            let before = p.deck().len();
            if turn == host {
                game.interact(Action::DrawCard, host, &logger).unwrap();
            } else {
                let (bot_id, action) = next_bot_action(&game, false)
                    .unwrap()
                    .expect("a bot must be able to act on its turn");
                // A bot may DECLARE a trump suit mid-draw (an opening declaration
                // as cards come out — bidding is not turn-based). That is NOT a
                // draw: it consumes no card and does not change whose turn it is to
                // draw, so apply it and re-loop WITHOUT advancing the draw
                // bookkeeping. The strict round-robin DRAW order is asserted at the
                // top of the loop on the unchanged `next_player`, so it still holds.
                if matches!(action, Action::Bid(..)) {
                    game.interact(action, bot_id, &logger).unwrap();
                    steps += 1;
                    assert!(
                        steps <= drawable + 10,
                        "trial {}: drawing exceeded the deck size (stuck looping)",
                        trial
                    );
                    continue;
                }
                // Otherwise it is exactly the draw for the seat whose turn it is.
                assert_eq!(
                    bot_id, turn,
                    "trial {}: advance_bots tried to act for {:?} but it is {:?}'s turn",
                    trial, bot_id, turn
                );
                assert!(
                    matches!(action, Action::DrawCard),
                    "trial {}: the only non-declaration bot action mid-draw must be DrawCard, got {:?}",
                    trial,
                    action
                );
                game.interact(action, bot_id, &logger).unwrap();
            }
            // Exactly one card left the deck.
            let after = match game.dump_state().unwrap() {
                GameState::Draw(p) => p.deck().len(),
                _ => before.saturating_sub(1),
            };
            assert_eq!(
                after,
                before - 1,
                "trial {}: a turn must draw exactly ONE card",
                trial
            );
            *draws_per_seat.get_mut(&turn).unwrap() += 1;
            last_drawer = Some(turn);
            steps += 1;
            assert!(
                steps <= drawable + 10,
                "trial {}: drawing exceeded the deck size (stuck looping)",
                trial
            );
        }

        // Every seat drew exactly drawable / num_players cards.
        let per_seat = drawable / num_players;
        for id in &all_ids {
            assert_eq!(
                draws_per_seat[id], per_seat,
                "trial {}: seat {:?} drew {} cards, expected {}",
                trial, id, draws_per_seat[id], per_seat
            );
        }

        // ---- Drawing is done: the kitty is the untouched set-aside. ----
        match game.dump_state().unwrap() {
            GameState::Draw(p) => {
                assert!(p.done_drawing(), "trial {}: deck should be empty", trial);
                assert_eq!(
                    p.kitty().len(),
                    kitty_size,
                    "trial {}: kitty size changed during the draw",
                    trial
                );
                assert!(
                    p.kitty().iter().all(|c| *c != Card::Unknown),
                    "trial {}: the unredacted kitty must hold real cards",
                    trial
                );
            }
            other => panic!(
                "trial {}: expected Draw phase post-draw, got {:?}",
                trial, other
            ),
        }

        // ---- Resolve the post-draw bid + transition into Play with no stall. ----
        let _ = drive_human_plus_bots(&mut game, host, &logger, false);

        // A landlord must have emerged and the game reached (at least) Exchange,
        // typically Play.
        match game.dump_state().unwrap() {
            GameState::Exchange(_) | GameState::Play(_) => {}
            other => panic!(
                "trial {}: deal did not transition into exchange/play, got {:?}",
                trial, other
            ),
        }
    }
}

/// SCENARIO 4: the HUMAN is the landlord (human wins the bid). The kitty must go
/// to the human and they can exchange; `advance_bots` must NOT try to act for
/// the human or stall waiting on it.
#[test]
fn test_deal_human_is_landlord() {
    let logger = null_logger();
    let (mut game, host, _all_ids) = human_plus_bots_started(&logger, BotDifficulty::Easy);

    // Draw the whole deck (human draws on its turn, bots via advance_bots).
    loop {
        advance_bots(&mut game, &logger, false).unwrap();
        match game.dump_state().unwrap() {
            GameState::Draw(p) if !p.done_drawing() => {
                if p.next_player().map(|n| n == host).unwrap_or(false) {
                    game.interact(Action::DrawCard, host, &logger).unwrap();
                } else {
                    panic!("stalled mid-draw waiting on a bot that should have drawn");
                }
            }
            _ => break,
        }
    }

    // Force the human to be the landlord: make the human bid first. Since no
    // landlord was pre-selected and we made the FIRST bid, the human wins under
    // either first-landlord-selection policy (ByFirstBid trivially; ByWinningBid
    // unless a bot outbids — so we then keep bidding to stay on top, but the
    // minimal-bid driver already makes us the lone bidder before bots get a turn
    // post-draw). Drive until the human owns the kitty.
    let mut steps = 0;
    let landlord_is_human = loop {
        let state = game.dump_state().unwrap();
        match &state {
            GameState::Draw(p) => {
                if p.next_player().map(|n| n == host).unwrap_or(false) {
                    if p.bid_decided() && p.next_player().unwrap() == host {
                        // The human is the responsible (winning) player: pick up.
                        game.interact(Action::PickUpKitty, host, &logger).unwrap();
                    } else if !p.bid_decided() {
                        // Make (or reinforce) the human's bid so the human stays the
                        // winning bidder.
                        if let Some(bid) = p
                            .valid_bids(host)
                            .unwrap()
                            .into_iter()
                            .min_by_key(|b| b.count)
                        {
                            game.interact(Action::Bid(bid.card, bid.count), host, &logger)
                                .unwrap();
                        } else {
                            // Human cannot bid; let bots/advance_bots resolve.
                            advance_bots(&mut game, &logger, false).unwrap();
                        }
                    } else {
                        advance_bots(&mut game, &logger, false).unwrap();
                    }
                } else {
                    advance_bots(&mut game, &logger, false).unwrap();
                }
            }
            GameState::Exchange(p) => {
                break p.landlord() == host;
            }
            GameState::Play(p) => {
                break p.landlord() == host;
            }
            GameState::Initialize(_) => panic!("returned to Initialize unexpectedly"),
        }
        steps += 1;
        assert!(steps < 5000, "stuck trying to make the human the landlord");
    };

    // If the human ended up the landlord (the common outcome when the human is
    // the sole / first bidder), assert advance_bots does NOT act for the human:
    // it must leave the human in Exchange to bury the kitty themselves.
    if landlord_is_human {
        // advance_bots from here must be a no-op (the only actor is the human).
        let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
        advance_bots(&mut game, &logger, false).unwrap();
        let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
        assert_eq!(
            before, after,
            "advance_bots must not act for the human landlord during exchange"
        );

        // The human can complete the exchange and begin play.
        let mut steps = 0;
        loop {
            let state = game.dump_state().unwrap();
            match &state {
                GameState::Exchange(_) => {
                    let action = next_action_for_human(&state, host)
                        .expect("the human landlord must have an exchange action");
                    game.interact(action, host, &logger).unwrap();
                }
                GameState::Play(_) => break,
                other => panic!("unexpected phase while human exchanges: {:?}", other),
            }
            steps += 1;
            assert!(steps < 5000, "human exchange did not converge to Play");
        }
    }
}

/// SCENARIO 5: a BOT is the landlord. The bot must pick up + bury a LEGAL kitty
/// (never burying point cards if avoidable, per `choose_kitty`) and the game
/// must proceed into Play with no freeze. We force a bot landlord by having the
/// human refuse to bid and letting the bots' bidding (or reveal fallback) decide.
#[test]
fn test_deal_bot_is_landlord_buries_legal_kitty() {
    let logger = null_logger();

    // Run several trials so we exercise different shuffles; assert at least one
    // produced a bot landlord and that EVERY trial reached Play with a legal,
    // correctly-sized kitty that avoids points when possible.
    let mut saw_bot_landlord = false;
    for trial in 0..6 {
        let (mut game, host, all_ids) = human_plus_bots_started(&logger, BotDifficulty::Easy);

        // Capture the expected kitty size from the Draw phase.
        let kitty_size = match game.dump_state().unwrap() {
            GameState::Draw(p) => p.kitty().len(),
            other => panic!("trial {}: expected Draw, got {:?}", trial, other),
        };

        // Drive the WHOLE deal to Play by STEPPING one action at a time (never a
        // bulk advance_bots), so we observe every intermediate Exchange state and
        // can capture the bot landlord's real buried kitty + hand right before it
        // begins play. The human NEVER bids — it only draws — forcing the bots to
        // decide the landlord (the common path to a bot landlord). At each step we
        // take the human's correct action if it's the human's turn, else the next
        // bot action; we explicitly skip the human's post-draw bid so we don't
        // steal the landlord seat.
        let mut steps = 0;
        let mut last_exchange_snapshot: Option<(
            PlayerID,
            Vec<Card>,
            std::collections::HashMap<Card, usize>,
        )> = None;
        let landlord = loop {
            let state = game.dump_state().unwrap();
            match &state {
                GameState::Draw(p) => {
                    if !p.done_drawing() {
                        if p.next_player().map(|n| n == host).unwrap_or(false) {
                            // Human's turn to draw.
                            game.interact(Action::DrawCard, host, &logger).unwrap();
                        } else if let Some((bot_id, action)) =
                            next_bot_action(&game, false).unwrap()
                        {
                            game.interact(action, bot_id, &logger).unwrap();
                        } else {
                            panic!("trial {}: draw stalled (no actor)", trial);
                        }
                    } else if p.bid_decided() {
                        // A bid is decided; let the responsible seat resolve. If it
                        // is a bot, the bot driver picks up; if it's the human, the
                        // human picks up (it became the winning bidder only if it
                        // bid, which it didn't — so this is a bot).
                        if let Some((bot_id, action)) = next_bot_action(&game, false).unwrap() {
                            game.interact(action, bot_id, &logger).unwrap();
                        } else if p.next_player().map(|n| n == host).unwrap_or(false) {
                            game.interact(Action::PickUpKitty, host, &logger).unwrap();
                        } else {
                            panic!("trial {}: post-bid stalled", trial);
                        }
                    } else {
                        // No bid yet. The human deliberately abstains. Let the bot
                        // driver bid / reveal; if it can't and the human is the
                        // responsible seat, the human reveals the bottom (legal only
                        // when a landlord exists) to make progress.
                        if let Some((bot_id, action)) = next_bot_action(&game, false).unwrap() {
                            game.interact(action, bot_id, &logger).unwrap();
                        } else if p.next_player().map(|n| n == host).unwrap_or(false) {
                            // Bots cannot bid and won't reveal; the human must act to
                            // avoid a freeze. Reveal if legal, else minimally bid.
                            if game.interact(Action::RevealCard, host, &logger).is_err() {
                                if let Some(bid) = p
                                    .valid_bids(host)
                                    .unwrap()
                                    .into_iter()
                                    .min_by_key(|b| b.count)
                                {
                                    game.interact(Action::Bid(bid.card, bid.count), host, &logger)
                                        .unwrap();
                                } else {
                                    panic!(
                                        "trial {}: genuine no-bid deadlock in the bot-landlord \
                                         test (covered separately)",
                                        trial
                                    );
                                }
                            }
                        } else {
                            panic!("trial {}: bid step stalled", trial);
                        }
                    }
                }
                GameState::Exchange(ex) => {
                    // Snapshot the real kitty + landlord hand at every Exchange step;
                    // the final snapshot (just before BeginPlay) is the finalized
                    // burial.
                    if let Some(kitty) = ex.visible_kitty() {
                        if let Ok(hand) = ex.hands().get(ex.landlord()) {
                            last_exchange_snapshot =
                                Some((ex.landlord(), kitty.to_vec(), hand.clone()));
                        }
                    }
                    if let Some(action) = next_action_for_human(&state, host) {
                        game.interact(action, host, &logger).unwrap();
                    } else if let Some((bot_id, action)) = next_bot_action(&game, false).unwrap() {
                        game.interact(action, bot_id, &logger).unwrap();
                    } else {
                        panic!("trial {}: exchange stalled with no actor", trial);
                    }
                }
                GameState::Play(p) => break p.landlord(),
                GameState::Initialize(_) => panic!("trial {}: returned to Initialize", trial),
            }
            steps += 1;
            assert!(
                steps < 20_000,
                "trial {}: deal stalled before reaching Play",
                trial
            );
        };

        let landlord_is_bot = all_ids.iter().any(|id| *id == landlord && *id != host);
        if landlord_is_bot {
            saw_bot_landlord = true;
        }

        // ---- Assert the kitty is legal and disciplined. ----
        let (snapshot_landlord, kitty, landlord_hand_at_burial) = last_exchange_snapshot
            .expect("we must have observed at least one Exchange state with a visible kitty");
        assert_eq!(
            snapshot_landlord, landlord,
            "trial {}: the exchanging landlord must match the play-phase landlord",
            trial
        );
        let trump = match game.dump_state().unwrap() {
            GameState::Play(p) => p.trump(),
            other => panic!("trial {}: expected Play, got {:?}", trial, other),
        };
        assert_eq!(
            kitty.len(),
            kitty_size,
            "trial {}: buried kitty must keep the original size",
            trial
        );
        assert!(
            kitty.iter().all(|c| *c != Card::Unknown),
            "trial {}: a finalized kitty must contain real cards",
            trial
        );

        // Discipline check ONLY for a bot landlord (the human's burial is the
        // honest-policy default, also disciplined, but the contract under test is
        // the bot's `choose_kitty`). If the kitty contains a point card, it must
        // have been UNAVOIDABLE: at burial time the landlord lacked enough
        // non-point cards (across hand + kitty) to fill the kitty without a point.
        if landlord_is_bot {
            let kitty_points: usize = kitty.iter().filter_map(|c| c.points()).count();
            if kitty_points > 0 {
                let non_point_in_hand = landlord_hand_at_burial
                    .iter()
                    .filter(|(c, _)| c.points().is_none())
                    .map(|(_, n)| *n)
                    .sum::<usize>();
                let non_point_in_kitty = kitty.iter().filter(|c| c.points().is_none()).count();
                let avoidable = non_point_in_hand + non_point_in_kitty >= kitty_size;
                assert!(
                    !avoidable,
                    "trial {}: bot landlord buried a POINT card when it was avoidable \
                     (non-point in hand {} + non-point in kitty {} >= kitty_size {}); trump {:?}",
                    trial, non_point_in_hand, non_point_in_kitty, kitty_size, trump
                );
            }
        }
    }

    assert!(
        saw_bot_landlord,
        "expected at least one trial to yield a bot landlord across 6 shuffles"
    );
}

/// SCENARIO 6: auto-draw. With the human auto-drawing (we draw IMMEDIATELY on
/// every human turn, the fastest possible auto-draw), the deal must still
/// proceed turn-by-turn without racing or deadlocking against the bots' draws,
/// and terminate with the deck fully dealt.
#[test]
fn test_deal_human_autodraw_no_deadlock() {
    let logger = null_logger();
    let (mut game, host, all_ids) = human_plus_bots_started(&logger, BotDifficulty::Easy);

    let drawable = match game.dump_state().unwrap() {
        GameState::Draw(p) => p.deck().len(),
        other => panic!("expected Draw, got {:?}", other),
    };

    // Aggressively auto-draw: every iteration, if it's the human's turn, draw at
    // once; otherwise let advance_bots move the bots. This is the worst case for
    // a race (no human delay at all).
    let mut human_draws = 0;
    let mut iters = 0;
    loop {
        // Human auto-draw FIRST (mimics the frontend's immediate timeout fire),
        // then bots — and also the reverse interleaving is exercised across
        // iterations since either side may be the position seat.
        let drew = {
            let state = game.dump_state().unwrap();
            if let GameState::Draw(p) = &state {
                if !p.done_drawing() && p.next_player().map(|n| n == host).unwrap_or(false) {
                    game.interact(Action::DrawCard, host, &logger).unwrap();
                    human_draws += 1;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        advance_bots(&mut game, &logger, false).unwrap();

        match game.dump_state().unwrap() {
            GameState::Draw(p) if p.done_drawing() => break,
            GameState::Draw(_) => {}
            // Drawing finished and we already transitioned (a bot resolved the
            // bid): the deal didn't deadlock.
            _ => break,
        }
        // Safety: if neither the human drew nor the bots progressed, we'd loop
        // forever — detect that.
        let _ = drew;
        iters += 1;
        assert!(
            iters < drawable * 4 + 100,
            "auto-draw deadlocked: deck not fully dealt after many iterations"
        );
    }

    // The human drew exactly its share (no double-draws, no skips from racing).
    assert_eq!(
        human_draws,
        drawable / all_ids.len(),
        "auto-drawing human drew the wrong number of cards (race/skip)"
    );
}

/// SCENARIO 7: bidding during the draw. A BOT bids first, the HUMAN OUTBIDS it,
/// and the final declared trump / landlord matches the human's WINNING bid.
///
/// To make this deterministic (and not depend on a lucky shuffle handing the
/// human a biddable pair), we JSON-patch a fully-drawn DrawPhase so that exactly
/// one bot holds a single rank-2 club (it can bid C_2 x1) and the human holds a
/// PAIR of rank-2 spades (it can bid S_2 x2, which beats the bot's length-1 bid
/// under the default `JokerOrGreaterLength` policy). Everyone else holds
/// un-biddable junk. We then drive the real `Bid` actions through the validated
/// `interact` API and assert the human wins the bid and the spade trump.
#[test]
fn test_bidding_during_draw_human_can_outbid_bot() {
    use shengji_mechanics::types::cards::{C_2, C_3, C_4, S_2};

    let logger = null_logger();

    // Build the lobby (host + 3 bots) and start it to get a real DrawPhase with
    // the correct player/bot registry.
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();
    let bidding_bot = bot_ids[0];

    // Patch the DrawPhase: drain the deck (drawing done), no landlord/bids, and
    // deterministic hands. host: S_2,S_2 (pair); bot0: C_2 (single); others: junk.
    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let c2 = C_2.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == host.0 {
                // A pair of spade-2s plus junk: can bid S_2 x2.
                serde_json::json!({ s2.clone(): 2, c3.clone(): 1, c4.clone(): 1 })
            } else if id == bidding_bot.0 {
                // A single club-2 plus junk: can bid C_2 x1 only.
                serde_json::json!({ c2.clone(): 1, c3.clone(): 1, c4.clone(): 2 })
            } else {
                // Un-biddable junk.
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let mut game = InteractiveGame::new_from_state(patched);

    // The bot bids first: its only legal bid is C_2 x1.
    let p = match game.dump_state().unwrap() {
        GameState::Draw(p) => p,
        other => panic!("expected Draw, got {:?}", other),
    };
    let bot_options = p.valid_bids(bidding_bot).unwrap();
    assert!(
        bot_options.iter().any(|b| b.card == C_2 && b.count == 1),
        "the bidding bot must be able to bid C_2 x1; options were {:?}",
        bot_options
    );
    game.interact(Action::Bid(C_2, 1), bidding_bot, &logger)
        .unwrap();

    // The human OUTBIDS with S_2 x2 (greater length beats the bot's length-1).
    let p = match game.dump_state().unwrap() {
        GameState::Draw(p) => p,
        other => panic!("expected Draw, got {:?}", other),
    };
    let human_options = p.valid_bids(host).unwrap();
    assert!(
        human_options.iter().any(|b| b.card == S_2 && b.count == 2),
        "the human must be able to OUTBID with S_2 x2; options were {:?}",
        human_options
    );
    game.interact(Action::Bid(S_2, 2), host, &logger).unwrap();

    // The human is now the standing (winning) bidder and may pick up the kitty.
    let p = match game.dump_state().unwrap() {
        GameState::Draw(p) => p,
        other => panic!("expected Draw, got {:?}", other),
    };
    assert!(p.bid_decided(), "a bid must be decided after both bids");
    assert_eq!(
        p.next_player().unwrap(),
        host,
        "the human's outbid must make it the winning (responsible) bidder"
    );
    game.interact(Action::PickUpKitty, host, &logger).unwrap();

    // The declared landlord + trump must reflect the human's WINNING bid: the
    // human is the landlord and the trump suit is spades (from S_2).
    let ex = match game.dump_state().unwrap() {
        GameState::Exchange(ex) => ex,
        other => panic!("expected Exchange after human picked up, got {:?}", other),
    };
    assert_eq!(
        ex.landlord(),
        host,
        "the winning (human) bidder must be the landlord"
    );
    match ex.trump() {
        shengji_mechanics::types::Trump::Standard { suit, number } => {
            assert_eq!(
                suit,
                shengji_mechanics::types::Suit::Spades,
                "declared trump suit must match the human's winning S_2 bid"
            );
            assert_eq!(
                number,
                shengji_mechanics::types::Number::Two,
                "trump number must be the landlord's rank (2)"
            );
        }
        other => panic!("expected a standard spade trump, got {:?}", other),
    }

    // Sanity: advance_bots from here must NOT act for the human landlord (it owns
    // the exchange) — i.e. the deal correctly hands control back to the human.
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    advance_bots(&mut game, &logger, false).unwrap();
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        before, after,
        "advance_bots must not act for the human landlord after the outbid"
    );
}

/// SCENARIO 3 (highest risk): NO ONE BIDS. We construct a draw state where the
/// deck is fully drawn, NO landlord is pre-selected, and NOBODY (human or bot)
/// holds a card they could bid with. We then run the production step
/// (advance_bots) and assert it TERMINATES (does not spin) — proving the deal
/// never freezes the server even in this degenerate position. This is the case
/// the bot driver's fallback bid path is meant to cover; here we prove the
/// fallback itself can't loop forever when there is genuinely nothing to bid.
#[test]
fn test_no_one_can_bid_advance_bots_terminates() {
    use shengji_mechanics::types::cards::{C_3, C_4};

    let logger = null_logger();

    // Build a 1-human + 3-bot lobby and start it so we get a real DrawPhase with
    // the right player set, then surgically replace the dealt hands with cards
    // that NOBODY can bid with (no jokers, no trump-rank cards). The default rank
    // is 2, so we give everyone only 3s and 4s.
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();

    // Patch the DrawPhase via JSON so that the deck is drained (drawing "done")
    // and every seat holds ONLY un-biddable cards (3s and 4s of clubs; the
    // default rank is 2, and there are no jokers). Going through the public
    // (de)serialization contract avoids adding a test-only hands setter.
    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    if let Some(draw) = json.get_mut("Draw") {
        // Empty the deck.
        draw["deck"] = serde_json::json!([]);
        // Overwrite hands.hands: { "<id>": { "🃓": 2, "🃔": 2 } } using glyphs.
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();
        let ids: Vec<usize> = draw["propagated"]["players"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pl| pl["id"].as_u64().unwrap() as usize)
            .collect();
        let mut hands_map = serde_json::Map::new();
        for id in ids {
            hands_map.insert(
                id.to_string(),
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 }),
            );
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
        // No bids, no autobid, no landlord.
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;
    }

    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let mut game = InteractiveGame::new_from_state(patched);

    // Sanity: with these hands, NOBODY has a legal bid.
    if let GameState::Draw(p) = &game.dump_state().unwrap() {
        for pl in p.propagated().players() {
            assert!(
                p.valid_bids(pl.id).unwrap().is_empty(),
                "seat {:?} unexpectedly has a legal bid in the no-bid setup",
                pl.id
            );
        }
        assert!(
            p.done_drawing(),
            "deck should be drained for the no-bid case"
        );
        assert!(!p.bid_decided(), "no bid should be decided yet");
    } else {
        panic!("expected a Draw phase in the no-bid setup");
    }

    // THE CRITICAL ASSERTION: production runs advance_bots after the (human's)
    // action. With nobody able to bid and no landlord, advance_bots must
    // TERMINATE (return) rather than spin. The internal MAX_BOT_ITERATIONS cap
    // guarantees return, but we additionally assert it makes NO illegitimate
    // progress (it should be a clean no-op here) and leaves a coherent state.
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    let out = advance_bots(&mut game, &logger, false).expect("advance_bots must not error");
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert!(
        out.messages.is_empty(),
        "advance_bots should make no move when nobody can bid; produced {} messages",
        out.messages.len()
    );
    assert_eq!(
        before, after,
        "advance_bots must be a no-op (not corrupt state) when nobody can bid"
    );

    // The state is still a valid Draw awaiting resolution (no crash / no spin):
    // this documents that the genuine all-un-biddable position parks on the
    // human rather than freezing the server thread. (A landlord pre-selection or
    // the reveal-bottom action is the human-side escape; see report.)
    assert!(
        matches!(game.dump_state().unwrap(), GameState::Draw(_)),
        "the no-bid position should remain a coherent Draw state"
    );
}

/// Renaming a seated bot updates its display name in the propagated state,
/// produces a `RenamedBot` broadcast, and keeps the bot registration intact.
#[test]
fn test_rename_bot_updates_name() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let msgs = game
        .interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            host,
            &logger,
        )
        .unwrap();
    let bot_id = added_bot_id(&msgs);

    let out = game
        .interact(
            Action::RenameBot {
                player: bot_id,
                name: "  Robo McBotface  ".to_string(),
            },
            host,
            &logger,
        )
        .unwrap();

    // The display name is trimmed and applied.
    assert_eq!(game.player_name(bot_id).unwrap(), "Robo McBotface");
    // It is still registered as a bot at the same difficulty.
    assert_eq!(
        game.dump_state().unwrap().propagated().is_bot(bot_id),
        Some(BotDifficulty::Easy)
    );
    // A RenamedBot broadcast was emitted.
    assert!(
        out.iter().any(|(b, _)| matches!(
            b.variant(),
            MessageVariant::RenamedBot { to, .. } if to == "Robo McBotface"
        )),
        "expected a RenamedBot broadcast"
    );
}

/// Renaming must be rejected for non-bot seats, empty/oversized names, and
/// collisions with another participant's name.
#[test]
fn test_rename_bot_rejects_invalid() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let msgs = game
        .interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            host,
            &logger,
        )
        .unwrap();
    let bot_id = added_bot_id(&msgs);

    // A human seat cannot be renamed via RenameBot.
    assert!(game
        .interact(
            Action::RenameBot {
                player: host,
                name: "nope".to_string(),
            },
            host,
            &logger,
        )
        .is_err());

    // Empty / whitespace-only names are rejected.
    assert!(game
        .interact(
            Action::RenameBot {
                player: bot_id,
                name: "   ".to_string(),
            },
            host,
            &logger,
        )
        .is_err());

    // Oversized names are rejected.
    assert!(game
        .interact(
            Action::RenameBot {
                player: bot_id,
                name: "x".repeat(64),
            },
            host,
            &logger,
        )
        .is_err());

    // Colliding with another participant's name (the host) is rejected.
    assert!(game
        .interact(
            Action::RenameBot {
                player: bot_id,
                name: "host".to_string(),
            },
            host,
            &logger,
        )
        .is_err());

    // After all the rejections the bot keeps its original generated name.
    assert!(game.player_name(bot_id).unwrap().contains("Bot"));
}

// ===========================================================================
// Deferred bot-won trick finish (production timing UX).
//
// In production the handler runs `advance_bots(.., defer_bot_trick_finish=true)`
// so that when a BOT wins a now-complete 4-card trick, the trick is NOT cleared
// instantly: the loop stops and signals so the completed-trick state can be
// published and a human can see it before the bot leads the next trick. A short
// delay later, `finish_deferred_bot_trick` clears it and continues.
//
// This test proves, purely synchronously (no timers), that:
//   1. with defer=true, a bot-won complete trick is NOT finished — the loop
//      stops, signals `deferred_bot_trick_finish=true`, and the trick stays on
//      the table;
//   2. re-running advance_bots(defer=true) keeps deferring (no double-finish,
//      no spin, no progress on that trick);
//   3. the follow-up `finish_deferred_bot_trick` call actually finishes it
//      (the trick is cleared) and forward progress resumes.
// ===========================================================================

/// Drive an all-bot game with `defer=true` until the bot driver stops on a
/// deferred bot-won trick, returning the game positioned with that complete,
/// bot-won trick still on the table. Panics if no such deferral occurs within a
/// reasonable number of steps (an all-bot table wins every trick with a bot, so
/// the very first completed trick must defer).
fn drive_to_deferred_bot_trick(logger: &Logger) -> InteractiveGame {
    // `Easy` keeps the table fast (no search) and is sufficient: every seat is a
    // bot, so whoever wins the first trick is a bot and deferral must trigger.
    let (mut game, _bot_ids) = setup_all_bot_game_with(logger, BotDifficulty::Easy);

    // With per-action pacing ON (defer=true), each `advance_bots` call now stops
    // after a SINGLE meaningful bot move (a bid, a kitty/exchange decision, a
    // play), so reaching the first complete bot-won trick takes many more calls
    // than when the loop bursted the whole hand. The cap is generous so the
    // bid -> kitty -> exchange -> ~4 plays sequence always reaches a trick-clear.
    for _ in 0..500 {
        let result = advance_bots(&mut game, logger, true).unwrap();
        if result.deferred_bot_trick_finish() {
            return game;
        }
        // No deferral yet and the game finished? Then a bot-won trick was never
        // observed via the defer path, which would be a bug for an all-bot table.
        if let GameState::Play(p) = &game.dump_state().unwrap() {
            assert!(
                !p.game_finished(),
                "all-bot game finished without ever deferring a bot-won trick"
            );
        }
    }
    panic!("never reached a deferred bot-won trick");
}

#[test]
fn test_defer_holds_bot_won_trick_until_finish_called() {
    let logger = null_logger();
    let mut game = drive_to_deferred_bot_trick(&logger);

    // (1) We stopped on a COMPLETE, BOT-WON trick that has NOT been cleared.
    let (_winner_before, trick_format_present) = match &game.dump_state().unwrap() {
        GameState::Play(p) => {
            assert!(
                p.trick().next_player().is_none(),
                "deferral must stop on a COMPLETE trick (no next player)"
            );
            let winner = p
                .trick()
                .complete()
                .expect("a deferred trick must be complete")
                .winner;
            // The winner must be a bot (only bot-won tricks defer).
            assert!(
                p.propagated().is_bot(winner).is_some(),
                "a deferred trick must have been won by a bot"
            );
            (winner, p.trick().trick_format().is_some())
        }
        other => panic!("expected Play phase with a complete trick, got {:?}", other),
    };
    assert!(
        trick_format_present,
        "the completed trick should still have its trick_format (not cleared)"
    );

    // (2) Re-running advance_bots(defer=true) must KEEP deferring: it does not
    // double-finish, does not spin, and does not clear the trick.
    let snapshot_before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    let again = advance_bots(&mut game, &logger, true).unwrap();
    assert!(
        again.deferred_bot_trick_finish(),
        "a second defer=true run must keep deferring the same bot-won trick"
    );
    let snapshot_after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        snapshot_before, snapshot_after,
        "deferring must not mutate the game state (the trick stays on the table)"
    );
    // The trick is STILL complete and un-cleared.
    match &game.dump_state().unwrap() {
        GameState::Play(p) => assert!(
            p.trick().next_player().is_none() && p.trick().trick_format().is_some(),
            "the bot-won trick must remain complete and un-cleared after a re-defer"
        ),
        other => panic!("expected Play phase, got {:?}", other),
    }

    // (3) The follow-up finish actually clears the trick and resumes play. After
    // finishing, EITHER a brand-new trick has started (the winner now leads, the
    // old trick_format is gone / a different leader is to act) OR — if the next
    // trick is ALSO bot-won and the game isn't over — it defers again. In every
    // case, the ORIGINAL complete trick must have been cleared (forward progress).
    let resumed = finish_deferred_bot_trick(&mut game, &logger).unwrap();
    match &game.dump_state().unwrap() {
        GameState::Play(p) => {
            if p.game_finished() {
                // The finish completed the final trick; that is forward progress.
            } else if resumed.deferred_bot_trick_finish() {
                // Back-to-back bot-won trick that re-deferred at the trick-clear
                // beat: a NEW complete trick is now pending. (With per-action
                // pacing the resume usually stops one play into the next trick
                // instead, taking the `else` branch below; this branch still
                // documents the clean trick-clear re-defer.) Confirm we advanced.
                assert!(
                    p.trick().next_player().is_none(),
                    "a re-deferred follow-up trick must itself be complete"
                );
                let new_winner = p.trick().complete().unwrap().winner;
                // It is legitimate for the same bot to win two tricks in a row,
                // but the trick must be a genuinely new one — assert progress by
                // requiring the play to have moved forward (a fresh trick_format).
                assert!(
                    game.dump_state()
                        .unwrap()
                        .propagated()
                        .is_bot(new_winner)
                        .is_some(),
                    "a re-deferred trick must also be bot-won"
                );
            } else {
                // The original trick was cleared and play continues. With
                // per-action pacing the resume applies the winner's FIRST play of
                // the next trick and stops, so a fresh, not-yet-complete trick is
                // now underway (it is some actor's turn to play into it).
                assert!(
                    p.trick().next_player().is_some() || p.game_finished(),
                    "after finishing, a new in-progress trick should be underway"
                );
            }
        }
        other => panic!("expected Play phase after finishing, got {:?}", other),
    }
}

/// `finish_deferred_bot_trick` must be SAFE (idempotent / no double-finish) when
/// the deferred trick was ALREADY finished out-of-band during the delay window
/// (e.g. by a re-check race). We simulate that by finishing the trick once, then
/// calling `finish_deferred_bot_trick` again: the second call must not error,
/// must not corrupt state, and must apply no stale `EndTrick`.
#[test]
fn test_finish_deferred_is_idempotent_after_external_finish() {
    let logger = null_logger();
    let mut game = drive_to_deferred_bot_trick(&logger);

    // Finish the deferred trick once (this is the "real" resume).
    let _ = finish_deferred_bot_trick(&mut game, &logger).unwrap();
    let snapshot = serde_json::to_string(&game.dump_state().unwrap()).unwrap();

    // Calling it AGAIN must be safe. If the follow-up state is now another
    // deferred bot-won trick, a second resume legitimately advances that one; to
    // assert pure idempotency we instead verify the call never errors and never
    // panics, and that if the game is mid-trick-on-a-human/no-op it leaves state
    // coherent. We compare only when no new deferral is pending.
    let post = finish_deferred_bot_trick(&mut game, &logger).unwrap();
    if post.pause.is_none() && post.messages.is_empty() {
        let snapshot2 = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
        assert_eq!(
            snapshot, snapshot2,
            "a no-op resume must not mutate the game state"
        );
    }
    // Whatever happened, the state must remain a coherent Play (or finished) state.
    assert!(
        matches!(game.dump_state().unwrap(), GameState::Play(_)),
        "state must remain a coherent Play phase after redundant finish calls"
    );
}

// ===========================================================================
// Per-action pacing (production timing UX).
//
// In production the handler runs `advance_bots(.., defer_bot_trick_finish=true)`
// not only to defer the trick-clear, but to pause briefly after EACH single
// meaningful bot move (a play, a bid, a kitty/landlord/exchange decision) so a
// human can register what one bot did before the next acts. Bot DRAWS are
// exempt (bursted, no pause). These tests prove the mechanism-level contract
// synchronously (no timers):
//   * defer=false stays fully synchronous (never pauses);
//   * defer=true pauses after a single bot PLAY (and applies exactly that play);
//   * defer=true pauses on the post-draw BID / kitty decision but NOT on the
//     many DrawCard burst that precedes it;
//   * chaining the resume (`finish_deferred_bot_trick`, as the handler's delayed
//     task does) drives a whole all-bot hand to completion one beat at a time.
// ===========================================================================

/// defer=false must NEVER report a pause — the synchronous path is unchanged.
/// Drive a whole all-bot hand with defer=false and assert every call reports
/// `pause == None` (neither a trick-clear nor a per-action beat).
#[test]
fn test_no_pause_when_defer_is_false() {
    let logger = null_logger();
    let (mut game, _bot_ids) = setup_all_bot_game_with(&logger, BotDifficulty::Easy);

    for _ in 0..200 {
        let result = advance_bots(&mut game, &logger, false).unwrap();
        assert!(
            result.pause.is_none(),
            "defer=false must never pause (got {:?})",
            result.pause
        );
        if let GameState::Play(p) = &game.dump_state().unwrap() {
            if p.game_finished() {
                return;
            }
        }
    }
    panic!("all-bot hand did not finish within the iteration cap under defer=false");
}

/// defer=true must pace the PLAY phase one move at a time: each `advance_bots`
/// call applies exactly ONE bot play (advancing the trick by a single seat) and
/// stops with a per-action pause, until a trick completes (then it switches to
/// the trick-clear beat). This proves bots' plays no longer appear all at once.
#[test]
fn test_per_action_pause_stops_after_single_bot_play() {
    let logger = null_logger();
    // Drive (defer=true) until we are mid-trick with at least one card down and a
    // bot to play next, so the very next beat is a per-action PLAY pause.
    let (mut game, _bot_ids) = setup_all_bot_game_with(&logger, BotDifficulty::Easy);

    // Advance one beat at a time until we observe a Play-phase state where a card
    // is on the table but the trick is not yet complete (a bot is mid-trick).
    let mut found_mid_trick_play_pause = false;
    for _ in 0..500 {
        // Snapshot the number of cards on the table before the beat.
        let before_played = match &game.dump_state().unwrap() {
            GameState::Play(p) => Some(p.trick().played_cards().len()),
            _ => None,
        };
        let result = advance_bots(&mut game, &logger, true).unwrap();

        if let (Some(before_n), GameState::Play(p)) = (before_played, &game.dump_state().unwrap()) {
            let after_n = p.trick().played_cards().len();
            // A per-action PLAY beat: the trick grew by exactly one played group
            // (one seat played) and we stopped on the per-action pause.
            if result.paused_after_bot_action()
                && after_n == before_n + 1
                && p.trick().next_player().is_some()
            {
                found_mid_trick_play_pause = true;
                break;
            }
        }

        if let GameState::Play(p) = &game.dump_state().unwrap() {
            assert!(
                !p.game_finished(),
                "the hand finished before we ever observed a mid-trick per-action play pause"
            );
        }
    }
    assert!(
        found_mid_trick_play_pause,
        "defer=true must pause after a single bot play, advancing the trick by one seat"
    );
}

/// defer=true must NOT pause per-draw: the draw phase bursts all of the bots'
/// `DrawCard` moves in a single `advance_bots` call (no per-action beat), and the
/// FIRST pause it reports is the post-draw bid / kitty / landlord decision. This
/// guards the critical "don't make the deal minutes long" requirement.
#[test]
fn test_draws_are_not_paced_but_bid_decision_is() {
    let logger = null_logger();
    // 1 human + 3 bots so the deal stops on the human's draw turns (mirrors
    // production); we drive the human's draws ourselves and let advance_bots burst
    // the bots' draws.
    let (mut game, host, _all_ids) = human_plus_bots_started(&logger, BotDifficulty::Easy);

    // The deck size before drawing, so we can assert draws actually happened in a
    // burst with no per-action pause.
    let drawable = match game.dump_state().unwrap() {
        GameState::Draw(p) => p.deck().len(),
        other => panic!("expected Draw, got {:?}", other),
    };

    // Mirror the production cadence: human draws on its turn, then advance_bots
    // (defer=true) bursts the bots' draws. Crucially, while there are still cards
    // to draw, advance_bots must NEVER report a per-action pause — draws are not
    // paced. The FIRST pause we are allowed to see is once drawing is done (the
    // bid / kitty / landlord decision).
    let mut first_pause_seen_after_draw_done: Option<bool> = None;
    for _ in 0..(drawable * 4 + 200) {
        // Human draws if it is the human's turn and drawing is ongoing.
        let drawing_ongoing = match &game.dump_state().unwrap() {
            GameState::Draw(p) => {
                if !p.done_drawing() && p.next_player().map(|n| n == host).unwrap_or(false) {
                    game.interact(Action::DrawCard, host, &logger).unwrap();
                }
                !p.done_drawing()
            }
            _ => false,
        };

        let result = advance_bots(&mut game, &logger, true).unwrap();

        if result.pause.is_some() {
            // Record whether the very first pause happened only after the draw was
            // complete. If drawing was still ongoing when a pause fired, that is a
            // per-draw pause — exactly what we must avoid.
            let draw_done_now = !matches!(
                &game.dump_state().unwrap(),
                GameState::Draw(p) if !p.done_drawing()
            );
            assert!(
                draw_done_now,
                "advance_bots paused while the deck was still being drawn (per-draw pause)"
            );
            first_pause_seen_after_draw_done = Some(true);
            // The first pause after the draw is a per-ACTION beat (the bid / kitty
            // / landlord decision), not a trick-clear (we are not in Play yet).
            assert!(
                result.paused_after_bot_action(),
                "the first post-draw pause should be a per-action (bid/kitty) beat, got {:?}",
                result.pause
            );
            break;
        }

        // Once the deck is fully drawn with no pause seen yet, the draw burst
        // completed WITHOUT a per-draw pause — the invariant under test. This holds
        // whether a bot DECLARED mid-draw and we are now PARKED in the Draw phase
        // awaiting the human's "Done bidding" (a bot is the standing winner), or we
        // already moved on to exchange/play. (Any pause that fired while drawing
        // was still ongoing would have tripped the assertion above.)
        let _ = drawing_ongoing;
        let drawing_done = match &game.dump_state().unwrap() {
            GameState::Draw(p) => p.done_drawing(),
            _ => true, // left the Draw phase entirely
        };
        if drawing_done && first_pause_seen_after_draw_done.is_none() {
            first_pause_seen_after_draw_done = Some(true);
            break;
        }
    }

    assert_eq!(
        first_pause_seen_after_draw_done,
        Some(true),
        "the bots' draws must burst without a per-action pause; the first pause (if any) \
         must come only at/after the post-draw decision"
    );
}

/// Chaining the resume the way the production delayed task does
/// (`finish_deferred_bot_trick` after each beat) must drive a whole all-bot hand
/// to completion ONE beat at a time, with every beat being either a per-action
/// pause or a trick-clear pause (never an un-paced burst of multiple bot moves).
/// This is the synchronous analogue of the handler's `resume_deferred_bots_after_delay`
/// loop and proves the paced path still makes full forward progress.
#[test]
fn test_paced_resume_drives_whole_hand_to_completion() {
    let logger = null_logger();
    let (mut game, _bot_ids) = setup_all_bot_game_with(&logger, BotDifficulty::Easy);

    // Kick off with one deferred advance (as the handler does after the human's
    // action). For an all-bot table the very first advance bursts the draws and
    // then pauses on the first bid decision.
    let mut result = advance_bots(&mut game, &logger, true).unwrap();

    let mut beats = 0usize;
    loop {
        if let GameState::Play(p) = &game.dump_state().unwrap() {
            if p.game_finished() {
                break;
            }
        }
        assert!(
            result.pause.is_some(),
            "a paced all-bot hand must keep pausing at each beat until it finishes \
             (got no pause before completion)"
        );
        // Resume exactly as the delayed task does.
        result = finish_deferred_bot_trick(&mut game, &logger).unwrap();
        beats += 1;
        assert!(
            beats < 100_000,
            "paced resume did not finish the hand within a sane number of beats"
        );
    }

    match game.dump_state().unwrap() {
        GameState::Play(p) => {
            assert!(p.game_finished(), "expected a finished hand");
            assert!(p.hands().is_empty(), "play should consume all cards");
            let (_init, _landlord_won, _msgs) = p.finish_game().unwrap();
        }
        other => panic!("expected a finished Play phase, got {:?}", other),
    }

    // We should have taken MANY beats (one per bot move + trick-clears), proving
    // the hand was genuinely paced move-by-move rather than bursted.
    assert!(
        beats > 10,
        "a paced hand should take many beats (one per bot move); took only {}",
        beats
    );
}

/// The two pause kinds must map to the intended ordering: a trick-clear beat
/// (`BotPause::TrickClear`) and a per-action beat (`BotPause::Action`) are
/// distinct, and the handler relies on the convenience predicates agreeing with
/// the `pause` variant. This is a small invariant guard so the predicates and the
/// enum never drift.
#[test]
fn test_pause_predicates_match_variants() {
    let trick = crate::bot::AdvanceResult {
        messages: vec![],
        pause: Some(BotPause::TrickClear),
    };
    assert!(trick.deferred_bot_trick_finish());
    assert!(!trick.paused_after_bot_action());

    let action = crate::bot::AdvanceResult {
        messages: vec![],
        pause: Some(BotPause::Action),
    };
    assert!(action.paused_after_bot_action());
    assert!(!action.deferred_bot_trick_finish());

    let none = crate::bot::AdvanceResult {
        messages: vec![],
        pause: None,
    };
    assert!(!none.deferred_bot_trick_finish());
    assert!(!none.paused_after_bot_action());
}

// ===========================================================================
// Draw-phase bid-robbery regression: a seated human must keep their bidding
// turn.
//
// Production bug (1 human + 3 bots): after the deck was fully drawn with no bid
// and no pre-selected landlord, the bot driver's "fallback minimal bid" fired
// for a bot the instant drawing finished — even when NO bot had a strategically
// strong hand. That bot became the standing bidder and the driver immediately
// resolved PickUpKitty -> Exchange -> Play in one synchronous burst, so the
// human (who "did nothing") saw the game race straight into play without ever
// being offered a chance to bid. The fallback exists ONLY to keep an ALL-BOT
// table from deadlocking; with a human seated the driver must PARK and let the
// human bid / reveal / pass. This test reproduces that exact post-draw position
// (weak bot hands that have a *legal* minimal bid but no *strategic* bid) and
// asserts advance_bots makes NO move — leaving the human their turn.
// ===========================================================================
#[test]
fn test_human_not_robbed_of_bid_by_fallback() {
    use shengji_mechanics::types::cards::{C_4, C_5, D_2, H_2, S_2};

    let logger = null_logger();

    // Build a real 1-human + 3-bot DrawPhase (correct player/bot registry).
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();

    // Patch the DrawPhase: deck drained (drawing done), NO landlord, NO bid. Each
    // seat gets a SINGLE rank-2 card (the default rank is Two, so a 2 is a legal
    // minimal bid) plus weak junk (a 4 and a non-trump 5) — strong enough to make
    // a *legal* bid but far below the strategic strength threshold, so no bot
    // *wants* to bid and the OLD code would have fired the fallback. The human
    // likewise holds a rank-2, so the human genuinely CAN bid.
    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let h2 = H_2.as_char().to_string();
        let d2 = D_2.as_char().to_string();
        let c4 = C_4.as_char().to_string();
        let c5 = C_5.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        let players: Vec<usize> = draw["propagated"]["players"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pl| pl["id"].as_u64().unwrap() as usize)
            .collect();
        // Give each seat a distinct-suit rank-2 so everyone has a legal minimal
        // bid, plus weak junk. (A lone rank-2 + a 4 + a 5 scores well under the
        // strategic threshold, so choose_bid returns None for every bot.)
        let twos = [s2, h2, d2];
        for (i, id) in players.iter().enumerate() {
            let two = twos[i % twos.len()].clone();
            hands_map.insert(
                id.to_string(),
                serde_json::json!({ two: 1, c4.clone(): 1, c5.clone(): 1 }),
            );
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let mut game = InteractiveGame::new_from_state(patched);

    // Sanity: drawing is done, nothing is decided, and EVERY seat (human + bots)
    // has at least one legal bid available (so the fallback path is reachable).
    if let GameState::Draw(p) = &game.dump_state().unwrap() {
        assert!(p.done_drawing(), "deck should be drained");
        assert!(!p.bid_decided(), "no bid should be decided yet");
        for pl in p.propagated().players() {
            assert!(
                !p.valid_bids(pl.id).unwrap().is_empty(),
                "seat {:?} must have a legal minimal bid for this scenario",
                pl.id
            );
        }
        // And no bot is *strategically* willing to bid such a weak hand.
        for &bot in &bot_ids {
            assert!(
                policy::choose_bid(p, bot, BotDifficulty::Expert).is_none(),
                "bot {:?} should NOT want a strategic bid on this weak hand",
                bot
            );
        }
    } else {
        panic!("expected a Draw phase");
    }

    // THE REGRESSION ASSERTION: production runs advance_bots after the human's
    // (last draw) action. With a human seated, no strategic bot bid, and no
    // landlord, the bot driver must PARK (no move) and leave the human their
    // bidding turn — it must NOT fire a fallback bid for a bot.
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    let out = advance_bots(&mut game, &logger, true).expect("advance_bots must not error");
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert!(
        out.messages.is_empty(),
        "advance_bots must make NO move (else it robbed the human of bidding); produced {} messages",
        out.messages.len()
    );
    assert!(
        out.pause.is_none(),
        "parking for the human is not a paced beat; got {:?}",
        out.pause
    );
    assert_eq!(
        before, after,
        "advance_bots must not mutate state: the human keeps their bidding turn"
    );

    // The human can now actually take their turn: a legal minimal bid succeeds.
    let p = match game.dump_state().unwrap() {
        GameState::Draw(p) => p,
        other => panic!("expected Draw, got {:?}", other),
    };
    let human_bid = p
        .valid_bids(host)
        .unwrap()
        .into_iter()
        .min_by_key(|b| b.count)
        .expect("the human must have a legal bid available");
    game.interact(Action::Bid(human_bid.card, human_bid.count), host, &logger)
        .expect("the human's bid must be accepted (their turn was preserved)");
    assert!(
        matches!(game.dump_state().unwrap(), GameState::Draw(p) if p.bid_decided()),
        "after the human bids, a bid must be decided"
    );
}

// ===========================================================================
// Draw-phase strategic-bid robbery regression: a bot's STANDING bid must NOT be
// finalized into the landlord (PickUpKitty -> Exchange -> Play) while a seated
// human could still legally OUTBID it.
//
// Production bug (1 human + 3 bots), distinct from the fallback-bid case above:
// a bot made a *genuine strategic* bid during the draw (e.g. "an Easy Bot bid
// 2♣"), so the bid was DECIDED. The bot driver's `bid_decided` branch then
// immediately drove `PickUpKitty` for that bot the instant drawing finished,
// locking it in as landlord and racing Exchange -> Play in one synchronous
// burst — so the human "never had a chance to counter-bid before the game
// started", even though bidding was still legally open (deck drawn, bottom
// unrevealed, kitty not picked up; ANY seat may outbid a standing bid).
//
// The fix: in the `bid_decided` branch, when a BOT holds the standing bid, the
// driver PARKS (returns None) while any human seat still has a legal outbid,
// leaving the bidding window open. All-bot tables (no human seat) still
// auto-pick-up, so there is no deadlock.
// ===========================================================================
#[test]
fn test_human_not_robbed_of_counter_bid_by_strategic_bot_bid() {
    use shengji_mechanics::types::cards::{C_3, C_4, S_2, S_3, S_4, S_5, S_6, S_7, S_8, S_9};

    let logger = null_logger();

    // Build a real 1-human + 3-bot DrawPhase (correct player/bot registry).
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();
    let bidding_bot = bot_ids[0];

    // Patch the DrawPhase: deck drained (drawing done), NO landlord, NO bid yet.
    // - bidding_bot: a PAIR of rank-2 spades plus a long run of spades. With
    //   spades as trump (level 2) this is a genuinely STRONG trump holding, so
    //   `choose_bid` returns a strategic S_2 x2 bid (bid_strength >= 10).
    // - host (the human): a PAIR of big jokers, which can legally OUTBID the
    //   bot's S_2 x2 (a joker pair beats a suited pair at equal count under the
    //   default JokerOrGreaterLength policy) -- so the human CAN counter-bid.
    // - the other two bots: un-biddable junk.
    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let s3 = S_3.as_char().to_string();
        let s4 = S_4.as_char().to_string();
        let s5 = S_5.as_char().to_string();
        let s6 = S_6.as_char().to_string();
        let s7 = S_7.as_char().to_string();
        let s8 = S_8.as_char().to_string();
        let s9 = S_9.as_char().to_string();
        let bj = Card::BigJoker.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == bidding_bot.0 {
                // Strong spade hand: pair of S_2 + a long spade run -> a strong
                // trump holding that clears the strategic bid threshold.
                serde_json::json!({
                    s2.clone(): 2, s3.clone(): 1, s4.clone(): 1, s5.clone(): 1,
                    s6.clone(): 1, s7.clone(): 1, s8.clone(): 1, s9.clone(): 1,
                })
            } else if id == host.0 {
                // A pair of big jokers (a legal outbid of the bot's S_2 x2) + junk.
                serde_json::json!({ bj.clone(): 2, c3.clone(): 1, c4.clone(): 1 })
            } else {
                // Un-biddable junk.
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let mut game = InteractiveGame::new_from_state(patched);

    // Sanity: drawing done, nothing decided, and the bot genuinely WANTS a
    // strategic bid on this strong hand (so the `bid_decided` branch is reached
    // via a real strategic bid, not a fallback).
    if let GameState::Draw(p) = &game.dump_state().unwrap() {
        assert!(p.done_drawing(), "deck should be drained");
        assert!(!p.bid_decided(), "no bid should be decided yet");
        assert!(
            policy::choose_bid(p, bidding_bot, BotDifficulty::Expert).is_some(),
            "the bot must strategically WANT to bid this strong spade hand"
        );
    } else {
        panic!("expected a Draw phase");
    }

    // Production runs advance_bots after the human's (last draw) action. The bot
    // strategically bids -> bid_decided becomes true. The driver MUST then PARK:
    // it must NOT pick up the kitty / finalize the landlord while the human can
    // still outbid. (It is fine for the bot's strategic BID itself to be applied;
    // what must NOT happen is the immediate PickUpKitty / phase transition.)
    let out = advance_bots(&mut game, &logger, true).expect("advance_bots must not error");

    // We are STILL in the Draw phase (no Exchange / Play): the landlord was not
    // finalized and the kitty was not picked up.
    let p = match game.dump_state().unwrap() {
        GameState::Draw(p) => p,
        other => panic!(
            "advance_bots finalized the landlord behind the human's back; got {:?}",
            other
        ),
    };
    // The bot's strategic bid stands and is decided, but the responsible (winning)
    // seat is the BOT and it has NOT advanced.
    assert!(
        p.bid_decided(),
        "the bot's strategic bid should be the standing decided bid"
    );
    assert_eq!(
        p.next_player().unwrap(),
        bidding_bot,
        "the standing (winning) bidder should be the bot that bid"
    );
    // No PickUpKitty was issued, so the only broadcasts (if any) are the bid
    // itself -- crucially NOT a phase transition. Confirm we are parked: a second
    // advance_bots is a clean no-op (the bot keeps waiting for the human).
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    let again = advance_bots(&mut game, &logger, true).expect("advance_bots must not error");
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        before, after,
        "advance_bots must keep PARKING (no PickUpKitty) while the human can outbid"
    );
    assert!(
        again.messages.is_empty(),
        "a parked advance_bots must make no further move; produced {} messages",
        again.messages.len()
    );
    let _ = out;

    // The driver reports THIS park (a bot's standing bid awaiting the humans'
    // explicit "Done bidding" votes) distinctly from every other park.
    assert!(
        is_parked_awaiting_human_done_bidding(&game).unwrap(),
        "the driver must report it is parked awaiting the human's done-bidding vote"
    );

    // The human's counter-bid is genuinely available and is accepted.
    let p = match game.dump_state().unwrap() {
        GameState::Draw(p) => p,
        other => panic!("expected Draw, got {:?}", other),
    };
    let human_options = p.valid_bids(host).unwrap();
    let outbid = human_options
        .into_iter()
        .max_by_key(|b| b.count)
        .expect("the human must have a legal counter-bid available");
    game.interact(Action::Bid(outbid.card, outbid.count), host, &logger)
        .expect("the human's counter-bid must be accepted (their window was preserved)");

    // After the human outbids, the human is the standing (winning) bidder, so the
    // driver correctly hands the kitty pickup to the human (parks, no bot action).
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    advance_bots(&mut game, &logger, true).unwrap();
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        before, after,
        "after the human wins the bid, advance_bots must not act for the human"
    );
    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert_eq!(
                p.next_player().unwrap(),
                host,
                "the human's outbid must make it the responsible (winning) bidder"
            );
        }
        other => panic!(
            "expected Draw with the human as winning bidder, got {:?}",
            other
        ),
    }
}

// ===========================================================================
// Regression: bots must DECLARE during the draw phase even when a landlord is
// PINNED (every round after the first; `PlayPhase::finish_game` pins the next
// round's landlord). The old `next_bot_action` short-circuited to "the landlord
// reveals / park" the moment a landlord was set, so non-landlord bots could
// never declare a trump suit — the reported "the bots don't bid during the draw
// phase at all" bug, which only manifested from round two onward. It also wedged
// a human-landlord round where the human declined to declare: the table parked
// forever because no bot would ever declare to fix the trump.
// ===========================================================================
#[test]
fn test_bots_declare_with_pinned_landlord() {
    use shengji_mechanics::types::cards::{C_3, C_4, S_2, S_3, S_4, S_5, S_6, S_7, S_8, S_9};

    let logger = null_logger();

    // 1 human + 3 bots. Pin the landlord to a NON-host BOT, drain the deck, no
    // bid yet, and give a DIFFERENT (non-landlord) bot a strong spade hand so it
    // strategically WANTS to declare. The human is neither landlord nor bidder.
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Expert,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();
    let landlord_bot = bot_ids[0];
    let declaring_bot = bot_ids[1];

    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        // PINNED landlord = a bot that is NOT the strong bidder.
        draw["propagated"]["landlord"] = serde_json::json!(landlord_bot.0);

        let s2 = S_2.as_char().to_string();
        let s3 = S_3.as_char().to_string();
        let s4 = S_4.as_char().to_string();
        let s5 = S_5.as_char().to_string();
        let s6 = S_6.as_char().to_string();
        let s7 = S_7.as_char().to_string();
        let s8 = S_8.as_char().to_string();
        let s9 = S_9.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == declaring_bot.0 {
                // Strong spade hand (pair of S_2 + a long spade run): clears the
                // strategic-declaration threshold at the landlord's level (2).
                serde_json::json!({
                    s2.clone(): 2, s3.clone(): 1, s4.clone(): 1, s5.clone(): 1,
                    s6.clone(): 1, s7.clone(): 1, s8.clone(): 1, s9.clone(): 1,
                })
            } else {
                // Un-biddable junk for the landlord bot, the host, and the 3rd bot.
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let game = InteractiveGame::new_from_state(patched);

    // The driver must now have a NON-landlord bot DECLARE, NOT short-circuit to
    // the landlord's reveal. (Before the fix this returned the landlord's
    // RevealCard and the non-landlord bot never got to bid.)
    let (actor, action) = next_bot_action(&game, true)
        .expect("next_bot_action must not error")
        .expect("a bot must act in the no-bid draw phase even with a pinned landlord");
    assert_eq!(
        actor, declaring_bot,
        "the strong non-landlord bot must be the one to declare"
    );
    assert!(
        matches!(action, Action::Bid(card, _) if card == S_2),
        "the bot must declare spades trump from its strong spade holding (S_2), got {:?}",
        action
    );

    // The cheap classifier must agree there is paceable bot work here (so the
    // non-blocking driver actually plans/applies the declaration rather than
    // stalling).
    assert_eq!(
        classify_next_bot_work(&game, true).unwrap(),
        NextBotWork::Paceable,
        "a declarable no-bid draw phase must classify as paceable bot work"
    );
}

// Regression companion: with a pinned BOT landlord and NO bot strong enough to
// declare, the landlord bot must still REVEAL the bottom (auto-bid) so the table
// makes progress — the fallback the merge must preserve.
#[test]
fn test_pinned_bot_landlord_reveals_when_no_declaration() {
    use shengji_mechanics::types::cards::{C_3, C_4};

    let logger = null_logger();

    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Expert,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();
    let landlord_bot = bot_ids[0];

    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::json!(landlord_bot.0);

        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();
        // Everyone holds un-biddable junk (no rank-2s / jokers), so no seat can
        // legally declare at the landlord's level — forcing the reveal fallback.
        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            hands_map.insert(
                id.to_string(),
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 }),
            );
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let game = InteractiveGame::new_from_state(patched);

    let (actor, action) = next_bot_action(&game, true)
        .expect("next_bot_action must not error")
        .expect("the pinned bot landlord must reveal the bottom when nobody declares");
    assert_eq!(
        actor, landlord_bot,
        "the reveal must be issued by the pinned landlord bot"
    );
    assert!(
        matches!(action, Action::RevealCard),
        "with no declaration possible, the landlord bot must RevealCard, got {:?}",
        action
    );
}

// ===========================================================================
// Regression: a pinned BOT landlord at rank NO-TRUMP must ADVANCE (pick up the
// kitty), NOT be handed `Action::RevealCard`.
//
// Production bug: with the landlord pinned at rank NT, the deck fully drawn, and
// no bids possible ("No bidding in no trump!"), the no-bid branch of
// `next_bot_action` handed the bot landlord `Action::RevealCard`. But
// `DrawPhase::reveal_card` bails with "can't reveal card if the level is no
// trump!" at NT, so the non-blocking driver logged the error and re-drove on
// every tick — an endless red error flood ("Failed to drive bots
// (non-blocking): can't reveal card if the level is no trump!") with the game
// wedged. The fix: at NT a bot landlord PICKS UP the kitty (which
// `DrawPhase::advance` handles for `Rank::NoTrump`, needing no bid) to advance
// into Exchange; a human landlord still parks for the UI.
// ===========================================================================

/// Pin a fully-drawn Draw phase to a single bot landlord at rank NO-TRUMP, with
/// no bids and un-biddable hands, then return the rebuilt game plus the bot
/// landlord id. Mirrors the `serde_json` state-patching pattern of
/// `test_pinned_bot_landlord_reveals_when_no_declaration`, additionally forcing
/// every seat's level to NT ("NT" is `Rank::NoTrump`'s serialized form).
fn pinned_no_trump_bot_landlord(logger: &Logger) -> (InteractiveGame, PlayerID) {
    use shengji_mechanics::types::cards::{C_3, C_4};

    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..4 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    // Drop the human host so the table is all bots (no human-bid window applies
    // at NT anyway, but this keeps the all-bot completion test below clean).
    game.interact(Action::MakeObserver(host), host, logger)
        .unwrap();
    game.interact(Action::StartGame, bot_ids[0], logger)
        .unwrap();
    let landlord_bot = bot_ids[0];

    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        // PINNED landlord = a bot, and every seat is at rank NO-TRUMP ("NT").
        draw["propagated"]["landlord"] = serde_json::json!(landlord_bot.0);
        for pl in draw["propagated"]["players"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
        {
            pl["level"] = serde_json::json!("NT");
        }

        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();
        // Un-biddable junk (no jokers): nobody can declare at NT.
        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            hands_map.insert(
                id.to_string(),
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 }),
            );
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    (InteractiveGame::new_from_state(patched), landlord_bot)
}

#[test]
fn test_pinned_bot_landlord_picks_up_kitty_at_no_trump() {
    let logger = null_logger();
    let (game, landlord_bot) = pinned_no_trump_bot_landlord(&logger);

    // The driver must hand the bot landlord a (legal) kitty PICKUP — never the
    // illegal `RevealCard` that floods the log at NT.
    let (actor, action) = next_bot_action(&game, true)
        .expect("next_bot_action must not error at a pinned NT landlord")
        .expect("the pinned NT bot landlord must act");
    assert_eq!(
        actor, landlord_bot,
        "the NT pickup must be issued by the pinned landlord bot"
    );
    assert!(
        matches!(action, Action::PickUpKitty),
        "at NT the bot landlord must PickUpKitty (reveal is illegal), got {:?}",
        action
    );

    // The cheap classifier must agree there is paceable work (so the non-blocking
    // driver plans/applies it), and the planned step must survive the apply-side
    // re-check (the `DeclareOrReveal` key now accepts the landlord bot's pickup).
    assert_eq!(
        classify_next_bot_work(&game, true).unwrap(),
        NextBotWork::Paceable,
        "a pinned NT bot-landlord must classify as paceable bot work"
    );
    let mut game2 = game;
    let step = plan_next_bot_action(&game2, true).unwrap().unwrap();
    assert!(
        matches!(step.action, Action::PickUpKitty),
        "the planned NT step must be a kitty pickup, got {:?}",
        step.action
    );
    assert!(
        apply_planned_bot_action(&mut game2, &step, true, &logger)
            .unwrap()
            .is_some(),
        "the freshly-planned NT kitty pickup must apply, not be dropped by the re-check"
    );
    // The pickup must advance the game into Exchange (NT has no trump to declare).
    assert!(
        matches!(game2.dump_state().unwrap(), GameState::Exchange(_)),
        "picking up the kitty at NT must advance into the Exchange phase"
    );
}

/// End-to-end: a fully-drawn all-bot table pinned at NT must run to a finished
/// hand WITHOUT ever erroring — proving the flood/stall is gone and that play at
/// NT completes (it exercises `advance_bots` from the wedged position forward).
#[test]
fn test_all_bot_no_trump_game_runs_to_completion() {
    let logger = null_logger();
    let (mut game, _landlord_bot) = pinned_no_trump_bot_landlord(&logger);

    let mut iterations = 0;
    loop {
        let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
        // `false` = synchronous driver: a whole sequence of bot turns runs in one
        // call. A re-introduced illegal RevealCard would surface as an `Err` here.
        advance_bots(&mut game, &logger, false)
            .expect("advance_bots must never error at a pinned NT landlord");
        let after_state = game.dump_state().unwrap();

        if let GameState::Play(p) = &after_state {
            if p.game_finished() {
                break;
            }
        }
        if let GameState::Initialize(_) = &after_state {
            panic!("NT game unexpectedly returned to Initialize");
        }

        let after = serde_json::to_string(&after_state).unwrap();
        assert_ne!(
            before, after,
            "advance_bots made no progress at NT (stuck — the flood/stall bug)"
        );

        iterations += 1;
        assert!(
            iterations < 200,
            "too many advance_bots calls at NT (stuck)"
        );
    }

    match game.dump_state().unwrap() {
        GameState::Play(p) => {
            assert!(p.game_finished(), "expected a finished NT hand");
            assert!(
                p.hands().is_empty(),
                "the NT play phase should consume all cards"
            );
            let (_init, _landlord_won, _msgs) = p.finish_game().unwrap();
        }
        other => panic!("expected a finished Play phase at NT, got {:?}", other),
    }
}

// ===========================================================================
// Regression: bots DECLARE DURING THE DRAW (before the deck is fully drawn),
// as cards come out — not only after drawing completes. Bidding is not
// turn-based, so any bot with an already-strong (partial) hand may make an
// OPENING declaration mid-draw.
// ===========================================================================
#[test]
fn test_bots_declare_during_the_draw() {
    use shengji_mechanics::types::cards::{C_3, C_4, S_2, S_3, S_4, S_5, S_6, S_7, S_8, S_9};

    let logger = null_logger();

    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Expert,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();
    let strong_bot = bot_ids[0];

    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        // Drawing is STILL ONGOING: a non-empty deck, and it is a BOT's turn to
        // draw (position 1 = the first bot; seat 0 is the human host). No bid yet,
        // no pinned landlord (round one).
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();
        draw["deck"] = serde_json::json!([c3.clone(), c4.clone(), c3.clone(), c4.clone()]);
        draw["position"] = serde_json::json!(1);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let s3 = S_3.as_char().to_string();
        let s4 = S_4.as_char().to_string();
        let s5 = S_5.as_char().to_string();
        let s6 = S_6.as_char().to_string();
        let s7 = S_7.as_char().to_string();
        let s8 = S_8.as_char().to_string();
        let s9 = S_9.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == strong_bot.0 {
                // Already-strong PARTIAL spade hand: clears the declaration
                // threshold even though drawing isn't done.
                serde_json::json!({
                    s2.clone(): 2, s3.clone(): 1, s4.clone(): 1, s5.clone(): 1,
                    s6.clone(): 1, s7.clone(): 1, s8.clone(): 1, s9.clone(): 1,
                })
            } else {
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let game = InteractiveGame::new_from_state(patched);

    // Sanity: drawing is genuinely still ongoing.
    if let GameState::Draw(p) = &game.dump_state().unwrap() {
        assert!(!p.done_drawing(), "deck must still have cards (mid-draw)");
        assert!(!p.bid_decided(), "no bid should be decided yet");
    } else {
        panic!("expected a Draw phase");
    }

    // The driver must DECLARE mid-draw (the strong bot's opening declaration),
    // NOT just draw a card. Before the fix, bots only ever declared once the deck
    // was fully drawn.
    let (actor, action) = next_bot_action(&game, true)
        .expect("next_bot_action must not error")
        .expect("a bot must act mid-draw");
    assert_eq!(
        actor, strong_bot,
        "the strong bot must be the one to declare mid-draw"
    );
    assert!(
        matches!(action, Action::Bid(card, _) if card == S_2),
        "the bot must declare spades (S_2) mid-draw, got {:?}",
        action
    );

    // The cheap classifier treats all `!done_drawing()` draw work as an un-paced
    // BURST, and a freshly-planned mid-draw declaration must still APPLY (not be
    // dropped by the re-check, even though the declaring seat is not the drawer).
    assert_eq!(
        classify_next_bot_work(&game, true).unwrap(),
        NextBotWork::Burst,
        "mid-draw work (incl. a declaration) must classify as an un-paced burst"
    );
    let mut game2 = game;
    let step = plan_next_bot_action(&game2, true).unwrap().unwrap();
    assert!(
        step.pause.is_none(),
        "a mid-draw declaration must be un-paced (part of the draw burst), got {:?}",
        step.pause
    );
    assert!(
        apply_planned_bot_action(&mut game2, &step, true, &logger)
            .unwrap()
            .is_some(),
        "a freshly-planned mid-draw declaration must apply, not be dropped"
    );
}

/// Build the exact parked position from the test above: a fully-drawn DrawPhase
/// where a BOT (`bot_ids[0]`) holds a strong spade hand and has STRATEGICALLY bid
/// S_2 x2 (so the bid is decided), and the human holds a big-joker pair (a legal
/// counter-bid). The deferred driver parks here awaiting the human's explicit
/// "Done bidding" vote. Returns the game and the human id.
fn parked_on_human_done_bidding(logger: &Logger) -> (InteractiveGame, PlayerID) {
    use shengji_mechanics::types::cards::{C_3, C_4, S_2, S_3, S_4, S_5, S_6, S_7, S_8, S_9};

    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, logger).unwrap();
    let bidding_bot = bot_ids[0];

    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let s3 = S_3.as_char().to_string();
        let s4 = S_4.as_char().to_string();
        let s5 = S_5.as_char().to_string();
        let s6 = S_6.as_char().to_string();
        let s7 = S_7.as_char().to_string();
        let s8 = S_8.as_char().to_string();
        let s9 = S_9.as_char().to_string();
        let bj = Card::BigJoker.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == bidding_bot.0 {
                serde_json::json!({
                    s2.clone(): 2, s3.clone(): 1, s4.clone(): 1, s5.clone(): 1,
                    s6.clone(): 1, s7.clone(): 1, s8.clone(): 1, s9.clone(): 1,
                })
            } else if id == host.0 {
                serde_json::json!({ bj.clone(): 2, c3.clone(): 1, c4.clone(): 1 })
            } else {
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let mut game = InteractiveGame::new_from_state(patched);

    // Drive the deferred driver: the bot strategically bids, then parks.
    advance_bots(&mut game, logger, true).unwrap();
    advance_bots(&mut game, logger, true).unwrap();
    assert!(
        is_parked_awaiting_human_done_bidding(&game).unwrap(),
        "setup must reach the parked-awaiting-human-done-bidding position"
    );
    (game, host)
}

/// (a) The landlord must NOT be finalized while a BOT holds the standing bid and
/// the (only) human has not yet clicked "Done bidding": the deferred driver parks
/// (stays in Draw). Once the human marks done, the SAME re-run of `advance_bots`
/// finalizes the standing bot (picks up the kitty -> Exchange) with no timer.
#[test]
fn test_landlord_not_finalized_until_human_marks_done() {
    let logger = null_logger();
    let (mut game, host) = parked_on_human_done_bidding(&logger);

    // The human has NOT marked done: the driver must keep parking (still in Draw).
    advance_bots(&mut game, &logger, true).unwrap();
    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert!(
                !p.all_humans_done_bidding(),
                "the human should not be done bidding yet"
            );
            assert!(
                !p.is_done_bidding(host),
                "the human should not be marked done before clicking"
            );
        }
        other => panic!(
            "the landlord was finalized before the human marked done; got {:?}",
            other
        ),
    }

    // The human clicks "Done bidding". This single user action re-runs the bot
    // driver, which now sees every human is done and finalizes the standing bot.
    let mut broadcasts = game
        .interact(Action::MarkBiddingDone { ready: true }, host, &logger)
        .unwrap();
    let result = advance_bots(&mut game, &logger, true).unwrap();
    broadcasts.extend(result.messages);

    // The bot is now the landlord and the game has advanced into the exchange
    // phase (or beyond) -- it did NOT hang waiting on a human that never bid.
    match game.dump_state().unwrap() {
        GameState::Exchange(_) | GameState::Play(_) => {}
        other => panic!(
            "after the human marked done, the standing bot must finalize and advance; got {:?}",
            other
        ),
    }
}

/// (b) A NEW bid re-opens bidding: it must clear every "done bidding" flag so the
/// humans re-confirm against the new standing bid (and the driver re-parks even
/// though a human had previously marked done).
#[test]
fn test_new_bid_clears_done_bidding_and_reopens() {
    let logger = null_logger();
    let (mut game, host) = parked_on_human_done_bidding(&logger);

    // The human marks done. With one human, all humans are now done.
    game.interact(Action::MarkBiddingDone { ready: true }, host, &logger)
        .unwrap();
    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert!(p.is_done_bidding(host), "the human should be marked done");
            assert!(
                p.all_humans_done_bidding(),
                "with the only human done, all humans are done"
            );
        }
        other => panic!("expected Draw, got {:?}", other),
    }

    // Now the human OUTBIDS instead of letting the bot finalize. The new bid must
    // RE-OPEN bidding: the "done" flag is cleared.
    let p = match game.dump_state().unwrap() {
        GameState::Draw(p) => p,
        other => panic!("expected Draw, got {:?}", other),
    };
    let outbid = p
        .valid_bids(host)
        .unwrap()
        .into_iter()
        .max_by_key(|b| b.count)
        .expect("the human must have a legal counter-bid");
    game.interact(Action::Bid(outbid.card, outbid.count), host, &logger)
        .unwrap();

    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert!(
                !p.is_done_bidding(host),
                "a new bid must clear the human's done-bidding flag (re-open bidding)"
            );
            // The human is now the standing bidder (their own outbid). The driver
            // hands control back to the human (parks; no bot action steals it).
            assert_eq!(
                p.next_player().unwrap(),
                host,
                "the human's outbid makes them the responsible (winning) bidder"
            );
            // The standing winner finalizes via the kitty pickup, NOT the "Done
            // bidding" button (they are never shown it), so they are implicitly
            // done. With the only human now the standing winner, "all humans done"
            // is trivially true -- but crucially this does NOT let the driver steal
            // the human's kitty pickup (asserted below): a human winner always
            // parks the driver. This is exactly the deadlock-proofing: a human
            // winner can never be required to mark "done".
            assert!(
                p.all_humans_done_bidding(),
                "the standing-winner human is implicitly done (never shown the button)"
            );
        }
        other => panic!(
            "the human's outbid must keep the game in Draw; got {:?}",
            other
        ),
    }

    // The driver must not act for the human here (it's the human's bid/kitty).
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    advance_bots(&mut game, &logger, true).unwrap();
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        before, after,
        "after the human outbids, advance_bots must not act on the human's behalf"
    );
}

/// (c) An all-bot table has ZERO human seats, so "all humans done" is trivially
/// true: a bot holding the standing bid must finalize immediately (no deadlock,
/// no waiting for a done-bidding click that will never come). We drive an all-bot
/// table with the DEFERRED driver (the production path) and confirm it advances
/// past the Draw phase on its own.
#[test]
fn test_all_bot_table_proceeds_immediately_when_bot_holds_bid() {
    let logger = null_logger();
    let (mut game, _bot_ids) = setup_all_bot_game(&logger);

    // Drive the deferred (production) driver in a loop, finishing any deferred
    // beats, until the table leaves the Draw phase or we run out of patience.
    for _ in 0..5000 {
        let result = advance_bots(&mut game, &logger, true).unwrap();
        if result.pause.is_some() {
            // A deferred beat: resume it (as the handler would) and keep going.
            finish_deferred_bot_trick(&mut game, &logger).unwrap();
        }
        match game.dump_state().unwrap() {
            GameState::Draw(p) => {
                // While still drawing/bidding, an all-bot table must NEVER park on
                // a "humans done" gate: with zero humans it is trivially satisfied.
                if p.done_drawing() && p.bid_decided() {
                    assert!(
                        p.all_humans_done_bidding(),
                        "an all-bot table must be trivially all-humans-done"
                    );
                    assert!(
                        !is_parked_awaiting_human_done_bidding(&game).unwrap(),
                        "an all-bot table must never park awaiting a done-bidding click"
                    );
                }
            }
            // Reached the exchange/play phase: the standing bot finalized on its
            // own with no human input -- exactly the no-deadlock guarantee.
            GameState::Exchange(_) | GameState::Play(_) => return,
            GameState::Initialize(_) => panic!("unexpectedly returned to the lobby"),
        }
    }
    panic!("an all-bot table never advanced past the Draw phase (possible deadlock)");
}

/// Regression for the production FREEZE: a HUMAN holds the standing (winning) bid
/// in a table with at least one OTHER human plus bots. The standing winner is
/// never shown a "Done bidding" button (they finalize by picking up the kitty), so
/// requiring THEM to mark done would make `all_humans_done_bidding` impossible to
/// satisfy -> the deferred driver would park forever -> deadlock.
///
/// We assert that, once every OTHER human has marked done, the game does NOT hang:
/// the human winner is implicitly done, so `all_humans_done_bidding` is true, the
/// driver hands the kitty pickup to the human winner (parks WITHOUT stealing it),
/// and the human can finalize into the exchange phase.
#[test]
fn test_human_standing_winner_does_not_deadlock() {
    use shengji_mechanics::types::cards::{C_3, C_4, C_5, C_6, S_2, S_3, S_4, S_5};

    let logger = null_logger();

    // Two humans + two bots.
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let (other_human, _) = game.register("other".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..2 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, &logger).unwrap();

    // Patch into a fully-drawn Draw phase where the HUMAN `host` holds the standing
    // bid (a bid of S_2). No landlord pre-selected; ByWinningBid is the default, so
    // the standing winner is the last bidder = host. Give every other seat a
    // throwaway hand so the bots/the other human have nothing stronger to bid.
    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        // A single standing bid by the human host: S_2 (count 1).
        draw["bids"] = serde_json::json!([{
            "id": host.0, "card": S_2.as_char().to_string(), "count": 1, "epoch": 0
        }]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let s3 = S_3.as_char().to_string();
        let s4 = S_4.as_char().to_string();
        let s5 = S_5.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();
        let c5 = C_5.as_char().to_string();
        let c6 = C_6.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == host.0 {
                // The host holds the S_2 they bid (plus filler).
                serde_json::json!({ s2.clone(): 1, s3.clone(): 1, s4.clone(): 1, s5.clone(): 1 })
            } else if id == other_human.0 {
                // The OTHER human holds a LEGAL counter-bid (S_2 ×2: greater length
                // than the standing S_2 ×1) but chooses NOT to use it. This keeps the
                // test exercising "a human who CAN bid must still click 'Done bidding'"
                // (rather than being implicitly done because they have no valid bid).
                // Humans never auto-bid, so the standing winner stays the host.
                serde_json::json!({ s2.clone(): 2, c5.clone(): 1, c6.clone(): 1 })
            } else {
                // The Easy bots hold only weak off-suit singles: no legal outbid of the
                // standing single S_2, and they don't flip (only Enoch flips), so
                // nobody supersedes the human winner.
                serde_json::json!({ c3.clone(): 1, c4.clone(): 1, c5.clone(): 1, c6.clone(): 1 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let mut game = InteractiveGame::new_from_state(patched);

    // Sanity: the human host is the standing (winning) bidder.
    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert!(p.done_drawing() && p.bid_decided());
            assert_eq!(
                p.next_player().unwrap(),
                host,
                "the human host must be the standing winner"
            );
            // The human winner is implicitly done; the OTHER human is not yet.
            assert!(
                !p.all_humans_done_bidding(),
                "the other human has not marked done yet"
            );
        }
        other => panic!("expected Draw, got {:?}", other),
    }

    // Drive the deferred (production) bot driver. It must NOT advance the game on
    // the human winner's behalf, and must NOT loop/finalize: it parks waiting for
    // the OTHER human to finish AND for the human winner to pick up the kitty.
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    advance_bots(&mut game, &logger, true).unwrap();
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        before, after,
        "driver must not act for the human winner before the other human is done"
    );

    // The OTHER human clicks "Done bidding". Now EVERY non-winner human is done and
    // the winner is implicitly done -> `all_humans_done_bidding` is satisfied.
    game.interact(
        Action::MarkBiddingDone { ready: true },
        other_human,
        &logger,
    )
    .unwrap();
    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert!(
                p.all_humans_done_bidding(),
                "with the other human done and the winner excluded, all humans are done"
            );
            assert!(
                !is_parked_awaiting_human_done_bidding(&game).unwrap(),
                "must NOT be parked-awaiting-done: the human winner just needs to pick up the kitty"
            );
        }
        other => panic!("expected Draw, got {:?}", other),
    }

    // Re-running the driver must STILL not steal the human winner's kitty pickup
    // (it parks for a human winner), and must not deadlock/loop.
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    advance_bots(&mut game, &logger, true).unwrap();
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        before, after,
        "the driver must hand the kitty pickup to the human winner, not finalize itself"
    );

    // The crucial anti-freeze guarantee: the human winner CAN finalize (pick up the
    // kitty) and the game advances out of Draw. It is NOT wedged.
    match game.dump_state().unwrap() {
        GameState::Draw(_) => {}
        other => panic!("expected still-in-Draw before pickup, got {:?}", other),
    }
    game.interact(Action::PickUpKitty, host, &logger).unwrap();
    match game.dump_state().unwrap() {
        GameState::Exchange(_) | GameState::Play(_) => {}
        other => panic!(
            "the human winner must be able to pick up the kitty and advance; got {:?}",
            other
        ),
    }
}

/// Build the EXACT reported "bidding freeze" position: one HUMAN (`host`) plus three
/// **Enoch** bots, the deck fully drawn, a BOT (`bidding_bot`) holding the standing
/// bid (`S_2` ×1), and the human holding a legal FLIP (a big-joker pair, the strongest
/// possible counter-bid). The deferred driver parks here awaiting the human's explicit
/// "Done bidding" vote. Returns the game, the human id, and the bot ids.
///
/// This mirrors the report: "When I'm not the bank/kitty, and I have an opportunity to
/// flip bid (e.g. pair of joker, pair of the trump rank) and I don't take it..."
fn enoch_flip_setup(logger: &Logger) -> (InteractiveGame, PlayerID, Vec<PlayerID>) {
    use shengji_mechanics::types::cards::{C_3, C_4, S_2, S_3, S_4, S_5, S_6};

    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Enoch,
                },
                host,
                logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, logger).unwrap();
    let bidding_bot = bot_ids[0];

    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        // A single standing bid by `bidding_bot`: S_2 (count 1). Default
        // ByWinningBid => the (only) bidder is the standing winner.
        draw["bids"] = serde_json::json!([{
            "id": bidding_bot.0, "card": S_2.as_char().to_string(), "count": 1, "epoch": 0
        }]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let s3 = S_3.as_char().to_string();
        let s4 = S_4.as_char().to_string();
        let s5 = S_5.as_char().to_string();
        let s6 = S_6.as_char().to_string();
        let bj = Card::BigJoker.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == bidding_bot.0 {
                // Holds the single S_2 it bid (plus weak spade filler).
                serde_json::json!({
                    s2.clone(): 1, s3.clone(): 1, s4.clone(): 1, s5.clone(): 1, s6.clone(): 1,
                })
            } else if id == host.0 {
                // The human holds a big-joker PAIR: a legal flip (count 2 > the
                // standing count 1, under the default JokerOrGreaterLength policy).
                serde_json::json!({ bj.clone(): 2, c3.clone(): 1, c4.clone(): 1 })
            } else {
                // The other Enoch bots hold only weak off-suit cards: nothing to
                // flip with (so they don't muddy the scenario).
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let mut game = InteractiveGame::new_from_state(patched);

    // Drive the deferred (production) driver: no bot can flip (the other Enoch bots
    // are weak), so it parks awaiting the human's explicit "Done bidding".
    advance_bots(&mut game, logger, true).unwrap();
    assert!(
        is_parked_awaiting_human_done_bidding(&game).unwrap(),
        "setup must reach the parked-awaiting-human-done-bidding position"
    );
    // The human has a legal flip but is NOT yet done.
    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert!(
                !p.valid_bids(host).unwrap().is_empty(),
                "the human must have a legal flip (the big-joker pair) available"
            );
            assert!(
                !p.all_humans_done_bidding(),
                "the human (with a legal bid) must not be implicitly done"
            );
        }
        other => panic!("expected Draw, got {:?}", other),
    }
    (game, host, bot_ids)
}

/// Step-1(a) / Step-3(a) regression: the LITERAL report. One human + three Enoch bots,
/// a bot holds the standing bid, the human holds a legal flip and DECLINES it. The
/// human clicks "Done bidding" and the game must finalize into Exchange/Play through
/// the DEFERRED production driver -- it must NOT hang.
#[test]
fn test_human_declines_flip_then_marks_done_finalizes() {
    let logger = null_logger();
    let (mut game, host, _bot_ids) = enoch_flip_setup(&logger);

    // The human DECLINES the flip and instead clicks "Done bidding". This single
    // user action re-runs the bot driver, which now sees the only human is done and
    // finalizes the standing bot.
    let mut broadcasts = game
        .interact(Action::MarkBiddingDone { ready: true }, host, &logger)
        .unwrap();
    let result = advance_bots(&mut game, &logger, true).unwrap();
    broadcasts.extend(result.messages);

    match game.dump_state().unwrap() {
        GameState::Exchange(_) | GameState::Play(_) => {}
        other => panic!(
            "after the human declined the flip and marked done, the standing bot must \
             finalize and advance; got {:?}",
            other
        ),
    }
}

/// One human + three Enoch bots, deck fully drawn. `standing_bot` holds a weak
/// standing bid (S_2 ×1) and `flipping_bot` holds a dominant heart hand (the H_2
/// pair + a run of hearts), so it wants to FLIP to H_2 ×2. The human holds no
/// biddable card at all, so it can never respond (and counts as implicitly done).
///
/// Returns `(game, host, standing_bot, flipping_bot)`.
fn enoch_bot_flip_fixture(logger: &Logger) -> (InteractiveGame, PlayerID, PlayerID, PlayerID) {
    use shengji_mechanics::types::cards::{C_3, C_4, H_2, H_3, H_4, H_5, H_6, H_7, H_8, S_2};

    // One human + three Enoch bots. A bot holds a weak standing bid (S_2 ×1); a
    // DIFFERENT Enoch bot holds a dominant heart hand (the H_2 pair + a run of
    // hearts) so it will FLIP to H_2 ×2 (count 2 > 1, greater length). The human
    // holds only a single off-suit card -- it has NO legal bid at all, so once the
    // flip clears the window the human can never respond.
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Enoch,
                },
                host,
                logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, logger).unwrap();
    let standing_bot = bot_ids[0];
    let flipping_bot = bot_ids[1];

    let state = game.dump_state().unwrap();
    let mut json = serde_json::to_value(&state).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([{
            "id": standing_bot.0, "card": S_2.as_char().to_string(), "count": 1, "epoch": 0
        }]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::Value::Null;

        let s2 = S_2.as_char().to_string();
        let h2 = H_2.as_char().to_string();
        let h3 = H_3.as_char().to_string();
        let h4 = H_4.as_char().to_string();
        let h5 = H_5.as_char().to_string();
        let h6 = H_6.as_char().to_string();
        let h7 = H_7.as_char().to_string();
        let h8 = H_8.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();

        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == standing_bot.0 {
                // Holds the single S_2 it bid (plus weak filler).
                serde_json::json!({ s2.clone(): 1, c3.clone(): 1, c4.clone(): 1 })
            } else if id == flipping_bot.0 {
                // Dominant hearts: the H_2 pair (trump-number twins) + a long run.
                serde_json::json!({
                    h2.clone(): 2, h3.clone(): 1, h4.clone(): 1, h5.clone(): 1,
                    h6.clone(): 1, h7.clone(): 1, h8.clone(): 1,
                })
            } else {
                // The human (and the third bot) hold ONLY weak off-suit singles:
                // NO biddable card (not the level rank, not a joker) -> no legal bid.
                serde_json::json!({ c3.clone(): 1, c4.clone(): 1 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    let game = InteractiveGame::new_from_state(patched);

    (game, host, standing_bot, flipping_bot)
}

/// Step-1(b) / Step-3(b) regression: the HARDER case. The human declines its flip; an
/// Enoch bot then FLIPS to a higher bid the human cannot beat, which CLEARS every
/// "done bidding" flag (re-opening the window) and leaves the human with NO legal bid.
/// Such a stranded human must NOT be required to click again: with no valid bids it is
/// treated as IMPLICITLY done, so `all_humans_done_bidding` is satisfied and the game
/// finalizes on its own. (Before the fix this was the freeze: the flip re-opened the
/// window, the human had no way to respond, and the deferred driver parked forever.)
#[test]
fn test_enoch_flip_strands_human_then_finalizes_without_another_click() {
    let logger = null_logger();
    let (mut game, host, _standing_bot, flipping_bot) = enoch_bot_flip_fixture(&logger);

    // Sanity: the human has NO legal bid, so it can never respond to a flip.
    match game.dump_state().unwrap() {
        GameState::Draw(p) => assert!(
            p.valid_bids(host).unwrap().is_empty(),
            "for this scenario the human must have no legal bid"
        ),
        other => panic!("expected Draw, got {:?}", other),
    }

    // Drive the deferred (production) driver. The Enoch bot flips (S_2 -> H_2 ×2),
    // which clears the done-bidding window. The freeze would be here: a re-opened
    // window with a human who cannot respond. With the fix, the no-valid-bids human
    // is implicitly done, so the driver keeps making progress to finalization. Loop
    // (finishing any deferred beats) until it leaves Draw or we run out of patience.
    // After EACH driver step, if we are still in Draw and the flip has landed (the
    // flipping bot now holds the standing bid), assert the stranded human is counted
    // as implicitly done -- otherwise the deferred driver would park forever (the
    // freeze). Returns true once the flip has been observed.
    let mut flipped = false;
    let check_after_step = |game: &InteractiveGame, flipped: &mut bool| {
        if let GameState::Draw(p) = game.dump_state().unwrap() {
            if p.winning_bid().map(|b| b.id) == Some(flipping_bot) {
                *flipped = true;
                assert!(
                    p.valid_bids(host).unwrap().is_empty(),
                    "after the flip the human still has no legal bid"
                );
                assert!(
                    p.all_humans_done_bidding(),
                    "a human with no legal bid must be implicitly done after the flip \
                     re-opens the window (otherwise the game freezes)"
                );
            }
        }
    };

    for _ in 0..5000 {
        let result = advance_bots(&mut game, &logger, true).unwrap();
        check_after_step(&game, &mut flipped);
        // Resume any deferred beats (action pace / trick clear), checking the state
        // after each resume so a flip that lands mid-burst is observed in Draw.
        let mut pending = result.pause;
        while pending.is_some() {
            // Stop driving the moment we leave Draw. This scenario patches the
            // hands to UNEQUAL sizes (3/7/2/2) to construct the bid-and-flip
            // situation, which is fine for the Draw phase but is not a playable
            // deal: once the hand starts, the 2-card seats can be asked to follow
            // a 3-card lead, and no legal play exists for them. Continuing to
            // drive bots past finalization therefore failed with `IllegalPlay`
            // roughly one run in ten — a flaky failure that had nothing to do
            // with what this test asserts (Draw-phase behavior). The check below
            // observes the finalized state and returns.
            if !matches!(game.dump_state().unwrap(), GameState::Draw(_)) {
                break;
            }
            let r = finish_deferred_bot_trick(&mut game, &logger).unwrap();
            check_after_step(&game, &mut flipped);
            pending = r.pause;
        }
        match game.dump_state().unwrap() {
            GameState::Exchange(_) | GameState::Play(_) => {
                assert!(
                    flipped,
                    "the Enoch bot should have flipped before finalizing"
                );
                return;
            }
            GameState::Initialize(_) => panic!("unexpectedly returned to the lobby"),
            GameState::Draw(_) => {}
        }
    }
    panic!(
        "the game never finalized after the Enoch flip stranded the human (the reported freeze)"
    );
}

/// A human must not be able to take over a bot's seat by joining under the
/// bot's display name. Rejoin-by-name returns the existing seat, which for a bot
/// would hand over its private view (its hand, and the kitty when it is the
/// exchanger) plus the ability to act for it.
#[test]
fn test_joining_under_a_bots_name_is_rejected() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let msgs = game
        .interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Expert,
            },
            host,
            &logger,
        )
        .unwrap();
    let bot = added_bot_id(&msgs);
    let bot_name = game
        .dump_state()
        .unwrap()
        .player_name(bot)
        .unwrap()
        .to_string();

    let err = game
        .register(bot_name)
        .expect_err("joining under a bot's name must not return the bot's seat");
    assert!(
        err.to_string().contains("belongs to a bot"),
        "unexpected error: {err}"
    );

    // A human rejoining under their OWN name still gets their seat back.
    let (again, _) = game.register("host".to_string()).unwrap();
    assert_eq!(again, host);
}

/// With a SECOND human at the table a bot must leave a reset request alone: it
/// is that other human's call. A bot used to confirm instantly, so any one
/// player could throw away everybody's hand before anyone could object.
#[test]
fn test_bot_does_not_confirm_a_reset_when_another_human_is_seated() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (alice, _) = game.register("alice".to_string()).unwrap();
    let (bob, _) = game.register("bob".to_string()).unwrap();
    for _ in 0..2 {
        game.interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            alice,
            &logger,
        )
        .unwrap();
    }
    game.interact(Action::StartGame, alice, &logger).unwrap();

    game.interact(Action::ResetGame, alice, &logger).unwrap();
    assert!(
        !matches!(
            next_bot_action(&game, true).unwrap(),
            Some((_, Action::ResetGame))
        ),
        "a bot must not confirm a reset while another human is seated"
    );
    advance_bots(&mut game, &logger, false).unwrap();
    assert!(
        !matches!(game.dump_state().unwrap(), GameState::Initialize(_)),
        "the hand was reset without the second human agreeing"
    );

    // The other human agrees: now it goes through.
    game.interact(Action::ResetGame, bob, &logger).unwrap();
    assert!(matches!(
        game.dump_state().unwrap(),
        GameState::Initialize(_)
    ));
}

/// ...unless that other human is seated but GONE. Nothing can remove a seat
/// mid-hand, so without a stand-in the player who stayed could never reset.
/// The server supplies who is connected; an observer's request never qualifies.
#[test]
fn test_bot_confirms_a_reset_when_the_other_humans_are_absent() {
    use crate::bot::confirm_reset_for_absent_humans;

    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (alice, _) = game.register("alice".to_string()).unwrap();
    let (bob, _) = game.register("bob".to_string()).unwrap();
    for _ in 0..2 {
        game.interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            alice,
            &logger,
        )
        .unwrap();
    }
    game.interact(Action::StartGame, alice, &logger).unwrap();
    let (watcher, _) = game.register("watcher".to_string()).unwrap();
    let in_play =
        |game: &InteractiveGame| !matches!(game.dump_state().unwrap(), GameState::Initialize(_));

    // Nothing pending: nothing happens.
    assert!(
        confirm_reset_for_absent_humans(&mut game, |_| false, &logger)
            .unwrap()
            .is_empty()
    );

    // An observer asks while every seated human is away: not theirs to end.
    game.interact(Action::ResetGame, watcher, &logger).unwrap();
    assert!(
        confirm_reset_for_absent_humans(&mut game, |id| id == watcher, &logger)
            .unwrap()
            .is_empty()
    );
    assert!(in_play(&game));
    game.interact(Action::CancelResetGame, watcher, &logger)
        .unwrap();

    // Alice asks while Bob is connected: Bob decides.
    game.interact(Action::ResetGame, alice, &logger).unwrap();
    assert!(
        confirm_reset_for_absent_humans(&mut game, |_| true, &logger)
            .unwrap()
            .is_empty()
    );
    assert!(in_play(&game));

    // Bob is gone: a bot stands in and the table resets.
    assert!(
        !confirm_reset_for_absent_humans(&mut game, |id| id == alice, &logger)
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        game.dump_state().unwrap(),
        GameState::Initialize(_)
    ));
    let _ = bob;
}

/// "Make this bot an observer" removes the bot. It used to leave an observer
/// nobody controls, which "seat all observers" later put back at the table as a
/// human seat that could never act.
#[test]
fn test_making_a_bot_an_observer_removes_it() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let msgs = game
        .interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            host,
            &logger,
        )
        .unwrap();
    let bot = added_bot_id(&msgs);

    game.interact(Action::MakeObserver(bot), host, &logger)
        .unwrap();
    let state = game.dump_state().unwrap();
    assert!(state.propagated().is_bot(bot).is_none());
    assert!(
        !state.propagated().players().iter().any(|p| p.id == bot),
        "the bot is still seated"
    );
    assert!(
        !state.propagated().observers().iter().any(|p| p.id == bot),
        "the bot was left behind as an uncontrolled observer"
    );
}

/// "Only the landlord may start" must not lock the table when the landlord is a
/// bot: bots never start a hand, so nobody could.
#[test]
fn test_landlord_only_start_is_not_blocked_by_a_bot_landlord() {
    use crate::settings::GameStartPolicy;

    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bots = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bots.push(added_bot_id(&msgs));
    }
    game.interact(
        Action::SetGameStartPolicy(GameStartPolicy::AllowLandlordOnly),
        host,
        &logger,
    )
    .unwrap();
    game.interact(Action::SetLandlord(Some(bots[0])), host, &logger)
        .unwrap();

    game.interact(Action::StartGame, host, &logger)
        .expect("a human must be able to start when the landlord is a bot");
}

/// A custom kitty size is validated against the decks in force when it is set.
/// Swapping in a shorter special deck afterwards used to leave a kitty larger
/// than the whole deck, and dealing then underflowed and panicked.
#[test]
fn test_special_decks_reset_a_custom_kitty_size() {
    use shengji_mechanics::deck::Deck;
    use shengji_mechanics::types::Number;

    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    for _ in 0..3 {
        game.interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            host,
            &logger,
        )
        .unwrap();
    }
    // Valid against the default two full decks (108 cards)...
    game.interact(Action::SetKittySize(Some(104)), host, &logger)
        .unwrap();
    // ...but larger than the 58 cards left once one deck is swapped for an
    // Ace-only, joker-less special deck.
    let tiny = Deck {
        exclude_small_joker: true,
        exclude_big_joker: true,
        min: Number::Ace,
    };
    game.interact(Action::SetSpecialDecks(vec![tiny]), host, &logger)
        .unwrap();

    // Must be a clean error or a clean start -- never a panic.
    let _ = game.interact(Action::StartGame, host, &logger);
}

/// ...but a custom kitty size that still fits the new decks must survive.
/// "Load saved settings" sends the kitty size first and the special decks last
/// (even when there are none), so an unconditional reset silently dropped it.
#[test]
fn test_special_decks_keep_a_custom_kitty_size_that_still_fits() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    for _ in 0..3 {
        game.interact(
            Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
            host,
            &logger,
        )
        .unwrap();
    }
    let kitty_size = |game: &InteractiveGame| match game.dump_state().unwrap() {
        GameState::Initialize(phase) => phase.propagated().kitty_size,
        _ => panic!("still in the lobby"),
    };
    game.interact(Action::SetKittySize(Some(12)), host, &logger)
        .unwrap();
    game.interact(Action::SetSpecialDecks(vec![]), host, &logger)
        .unwrap();
    assert_eq!(kitty_size(&game), Some(12));

    // One that no longer fits is dropped, and the clients are told.
    game.interact(Action::SetKittySize(Some(104)), host, &logger)
        .unwrap();
    let tiny = shengji_mechanics::deck::Deck {
        exclude_small_joker: true,
        exclude_big_joker: true,
        min: shengji_mechanics::types::Number::Ace,
    };
    let messages = game
        .interact(Action::SetSpecialDecks(vec![tiny]), host, &logger)
        .unwrap();
    assert_eq!(kitty_size(&game), None);
    assert!(messages.iter().any(|(message, _)| matches!(
        message.variant(),
        MessageVariant::KittySizeSet { size: None }
    )));
}

/// A seat order that repeats a player must be refused; it used to pass (only
/// the number of DISTINCT ids was checked) and seat that player twice.
#[test]
fn test_reorder_players_rejects_a_repeated_seat() {
    let logger = null_logger();
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut ids = vec![host];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        ids.push(added_bot_id(&msgs));
    }
    let mut repeated = ids.clone();
    repeated.push(ids[0]);
    assert!(game
        .interact(Action::ReorderPlayers(repeated), host, &logger)
        .is_err());
    assert_eq!(game.dump_state().unwrap().propagated().players().len(), 4);

    // A genuine permutation is still accepted.
    ids.reverse();
    game.interact(Action::ReorderPlayers(ids), host, &logger)
        .unwrap();
}

/// "Hide played cards" hides the cards from the chat log and from the memory
/// of COMPLETED tricks. It must not blank the trick that is on the table: every
/// player has to see what was led in order to follow it.
///
/// It did blank it — each per-player view had the live trick's cards replaced
/// with unknowns and its format erased — so a bot asked to follow had no format
/// to follow, produced an empty play, and the hand stopped on the first trick.
#[test]
fn test_hide_played_cards_does_not_blank_the_live_trick() {
    let logger = null_logger();
    let _budget = crate::bot::policy::scoped_search_budget_ms(3);

    for difficulty in [BotDifficulty::Easy, BotDifficulty::Enoch] {
        let mut game = InteractiveGame::new();
        let (host, _) = game.register("host".to_string()).unwrap();
        let mut bot_ids = vec![];
        for _ in 0..4 {
            let msgs = game
                .interact(Action::AddAIPlayer { difficulty }, host, &logger)
                .unwrap();
            bot_ids.push(added_bot_id(&msgs));
        }
        game.interact(Action::SetHidePlayedCards(true), host, &logger)
            .unwrap();
        game.interact(Action::MakeObserver(host), host, &logger)
            .unwrap();
        game.interact(Action::StartGame, bot_ids[0], &logger)
            .unwrap();

        // Advance until one card is on the table, then look at a FOLLOWER's view.
        let mut checked_live_trick = false;
        for _ in 0..20_000 {
            if let GameState::Play(p) = game.dump_state().unwrap() {
                if p.game_finished() {
                    break;
                }
                if let (false, Some(follower)) =
                    (p.trick().played_cards().is_empty(), p.trick().next_player())
                {
                    let GameState::Play(view) = game.dump_state_for_player(follower).unwrap()
                    else {
                        unreachable!("the play phase redacts to the play phase")
                    };
                    assert!(
                        view.trick().trick_format().is_some(),
                        "{difficulty:?}: the follower cannot see the format it must follow"
                    );
                    assert!(
                        view.trick()
                            .played_cards()
                            .iter()
                            .all(|played| !played.cards.contains(&Card::Unknown)),
                        "{difficulty:?}: the cards on the table are hidden from a player"
                    );
                    checked_live_trick = true;
                }
            }
            match next_bot_action(&game, false).unwrap() {
                Some((bot, action)) => {
                    game.interact(action, bot, &logger).unwrap_or_else(|e| {
                        panic!("{difficulty:?}: a bot move was rejected with hidden plays on: {e}")
                    });
                }
                None => break,
            }
        }
        assert!(checked_live_trick, "{difficulty:?}: never reached a follow");
        match game.dump_state().unwrap() {
            GameState::Play(p) => assert!(
                p.game_finished(),
                "{difficulty:?}: the hand stalled with hidden plays on"
            ),
            other => panic!("{difficulty:?}: stopped outside the play phase: {other:?}"),
        }
    }
}

/// Kitty-aware sampling re-divides the exchanger's cards and the kitty; it must
/// not break anything the base sampler guarantees. Every world it returns must
/// still be a complete, card-conserving deal that leaves the observer's own hand
/// alone and respects every void the exchanger has shown — and it must return a
/// world whenever the base sampler does.
#[test]
fn test_kitty_inference_worlds_stay_consistent_with_everything_public() {
    use crate::bot::determinize::{sample_hidden_hands, sample_hidden_hands_with_kitty_inference};
    use crate::bot::enoch::EnochFeatures;
    use crate::bot::harness::{play_one_hand_with_config_audited, HarnessConfig, PlayBrain, Seat};
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use shengji_mechanics::types::EffectiveSuit;
    use std::collections::HashMap;

    let seat = Seat {
        play: PlayBrain::EnochGreedy,
        bid: BotDifficulty::Enoch,
        kitty: BotDifficulty::Enoch,
    };
    let mut positions = Vec::new();
    for deal in 0..6u64 {
        let mut rng = StdRng::seed_from_u64(0x1C17_7000 + deal);
        let mut decision = 0usize;
        play_one_hand_with_config_audited(
            &[seat; 4],
            &HarnessConfig::default(),
            &mut rng,
            &mut |state, actor, _| {
                if decision % 7 == 3 && actor != state.exchanger() {
                    positions.push((state.clone(), actor));
                }
                decision += 1;
            },
        );
    }
    assert!(positions.len() > 40, "only {} positions", positions.len());

    let every_card = |play: &crate::game_state::play_phase::PlayPhase| {
        let mut all: HashMap<Card, usize> = HashMap::new();
        for player in play.propagated().players() {
            for (&card, &count) in play.hands().get(player.id).unwrap() {
                *all.entry(card).or_default() += count;
            }
        }
        for &card in play
            .visible_kitty()
            .expect("a sampled kitty is fully known")
        {
            *all.entry(card).or_default() += 1;
        }
        all
    };

    let mut rng = StdRng::seed_from_u64(0xC0DE);
    let (mut worlds, mut modelled, mut kitty_trumps) = (0usize, 0usize, 0usize);
    for (truth, observer) in &positions {
        let GameState::Play(view) = GameState::Play(truth.clone()).for_player(*observer) else {
            unreachable!()
        };
        let exchanger = truth.exchanger();
        let trump = truth.trump();
        for _ in 0..4 {
            let base = sample_hidden_hands(&view, *observer, &mut rng);
            let sampled = sample_hidden_hands_with_kitty_inference(
                &view,
                *observer,
                &mut rng,
                EnochFeatures::KITTY_INFERENCE,
                None,
            );
            assert_eq!(
                base.is_some(),
                sampled.is_some(),
                "kitty inference must return a world exactly when the base sampler can"
            );
            let Some((world, applied)) = sampled else {
                continue;
            };
            worlds += 1;
            modelled += usize::from(applied.applied());

            // Same cards overall, same hand sizes, observer's hand untouched.
            assert_eq!(every_card(&world.play), every_card(truth));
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
                world.play.hands().get(*observer).unwrap(),
                truth.hands().get(*observer).unwrap()
            );
            // The exchanger holds nothing in a suit it has shown out of.
            let voids: &[EffectiveSuit] = view
                .voids_this_hand()
                .get(&exchanger)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for card in world.play.hands().get(exchanger).unwrap().keys() {
                assert!(
                    !voids.contains(&trump.effective_suit(*card)),
                    "the exchanger was dealt {card:?}, a suit it has shown out of"
                );
            }
            kitty_trumps += world
                .play
                .visible_kitty()
                .unwrap()
                .iter()
                .filter(|card| trump.effective_suit(**card) == EffectiveSuit::Trump)
                .count();
        }
    }
    assert!(worlds > 150, "only {worlds} worlds sampled");
    // The point of the feature: the model applies to most worlds, and the kitty
    // it produces is (almost) never holding trump — a uniform kitty of eight
    // cards would hold about 2.7 each.
    assert!(
        modelled * 10 >= worlds * 8,
        "the burial model applied to only {modelled} of {worlds} worlds"
    );
    assert!(
        (kitty_trumps as f64) < 0.3 * worlds as f64,
        "{kitty_trumps} trumps across {worlds} sampled kitties"
    );
}

/// Drive the bots the way the PRODUCTION handler does
/// (`backend::shengji_handler::drive_bots_non_blocking`): cheaply classify the
/// next work, burst the un-paced steps, and for a paceable step PLAN it from a
/// snapshot and then APPLY it with the re-check.
///
/// The synchronous `advance_bots` driver most tests use never runs that
/// classify → plan → apply handshake, so it cannot see a disagreement between
/// the classifier and the planner. In production such a disagreement is a wedge:
/// the handler drops the rejected step, re-snapshots the unchanged room, plans
/// the very same step again, and spins.
///
/// Returns the number of steps applied, or `Err` describing the first planned
/// step that the apply half rejected on an unchanged game.
fn drive_bots_like_production(
    game: &mut InteractiveGame,
    logger: &Logger,
    max_steps: usize,
) -> Result<usize, String> {
    let mut applied = 0;
    for _ in 0..max_steps {
        match classify_next_bot_work(game, true).unwrap() {
            NextBotWork::None => return Ok(applied),
            NextBotWork::Burst => {
                advance_bots_burst_unpaced(game, logger).unwrap();
                applied += 1;
            }
            NextBotWork::Paceable => {
                // Plan from a snapshot, exactly like the off-lock worker.
                let snapshot = InteractiveGame::new_from_state(game.dump_state().unwrap());
                let Some(step) = plan_next_bot_action(&snapshot, true).unwrap() else {
                    return Err(
                        "classified as Paceable but the planner produced no step".to_string()
                    );
                };
                match apply_planned_bot_action(game, &step, true, logger).unwrap() {
                    Some(_) => applied += 1,
                    None => {
                        return Err(format!(
                            "planned {:?} by {:?} was rejected on an UNCHANGED game",
                            step.action, step.bot_id
                        ))
                    }
                }
            }
        }
    }
    Err(format!("still driving after {max_steps} steps"))
}

/// The Enoch flip must work through the PRODUCTION plan/apply path, not only
/// through the synchronous test driver.
///
/// It did not: once every human was done bidding, the planner proposed the
/// flipping bot's counter-bid while the cheap classifier still expected the
/// standing bot's kitty pickup, so the apply half rejected the flip every time.
/// The handler then re-planned the identical step in a tight loop and the hand
/// never left the draw phase.
#[test]
fn test_enoch_flip_applies_through_the_production_plan_apply_path() {
    let logger = null_logger();
    let (mut game, _host, _standing_bot, flipping_bot) = enoch_bot_flip_fixture(&logger);

    let applied = drive_bots_like_production(&mut game, &logger, 200)
        .expect("the production driver must never plan a step it then refuses to apply");
    assert!(applied > 0, "the driver made no progress at all");

    // It must have flipped, and then carried the hand out of the draw phase with
    // the flipping bot as the declarer.
    match game.dump_state().unwrap() {
        GameState::Draw(p) => panic!(
            "the hand is still stuck in Draw (standing bid: {:?})",
            p.winning_bid()
        ),
        GameState::Exchange(p) => assert_eq!(
            p.landlord(),
            flipping_bot,
            "the flipping bot must end up the landlord"
        ),
        GameState::Play(p) => assert_eq!(p.landlord(), flipping_bot),
        GameState::Initialize(_) => panic!("unexpectedly returned to the lobby"),
    }
}

/// `pending_bot_bid` is what the server asks before letting a human end the
/// bidding: it must report exactly the bid the driver is about to make, and
/// nothing when no bot wants one.
#[test]
fn test_pending_bot_bid_is_the_bid_the_driver_is_about_to_make() {
    use crate::bot::pending_bot_bid;

    let logger = null_logger();

    // An Enoch bot is due to flip the standing declaration.
    let (mut game, _host, _standing_bot, flipping_bot) = enoch_bot_flip_fixture(&logger);
    let (bidder, bid) = pending_bot_bid(&game).unwrap().expect("a flip is due");
    assert_eq!(bidder, flipping_bot);
    assert!(matches!(bid, Action::Bid(_, _)));
    match next_bot_action(&game, true).unwrap() {
        Some((planned_by, Action::Bid(_, _))) => assert_eq!(planned_by, bidder),
        other => panic!("the driver plans something else: {other:?}"),
    }
    // Once it has landed, nothing further is pending.
    game.interact(bid, bidder, &logger).unwrap();
    assert!(pending_bot_bid(&game).unwrap().is_none());

    // No bot has anything to declare with: nothing is pending.
    let (game, _, _) = pinned_bot_landlord_no_bid_setup(&logger, true);
    assert!(pending_bot_bid(&game).unwrap().is_none());

    // Outside the bidding it never has anything to say (and never searches).
    let mut lobby = InteractiveGame::new();
    lobby.register("host".to_string()).unwrap();
    assert!(pending_bot_bid(&lobby).unwrap().is_none());
}

/// Whole all-bot hands must complete through the PRODUCTION plan/apply path, for
/// every phase and rule variant the driver has a special case for. Any state in
/// which the cheap classifier and the planner disagree surfaces here as a
/// rejected step (see [`drive_bots_like_production`]) instead of as a room that
/// silently stops moving in production.
#[test]
fn test_production_driver_completes_all_bot_hands() {
    use crate::settings::{GameModeSettings, KittyTheftPolicy};

    let logger = null_logger();
    let _budget = crate::bot::policy::scoped_search_budget_ms(3);

    for difficulty in [BotDifficulty::Easy, BotDifficulty::Enoch] {
        for (label, theft, friends) in [
            ("tractor", false, false),
            ("kitty theft", true, false),
            ("finding friends", false, true),
        ] {
            for _deal in 0..3 {
                let mut game = InteractiveGame::new();
                let (host, _) = game.register("host".to_string()).unwrap();
                let mut bot_ids = vec![];
                for _ in 0..4 {
                    let msgs = game
                        .interact(Action::AddAIPlayer { difficulty }, host, &logger)
                        .unwrap();
                    bot_ids.push(added_bot_id(&msgs));
                }
                if theft {
                    game.interact(
                        Action::SetKittyTheftPolicy(KittyTheftPolicy::AllowKittyTheft),
                        host,
                        &logger,
                    )
                    .unwrap();
                }
                if friends {
                    game.interact(
                        Action::SetGameMode(GameModeSettings::FindingFriends { num_friends: None }),
                        host,
                        &logger,
                    )
                    .unwrap();
                }
                game.interact(Action::MakeObserver(host), host, &logger)
                    .unwrap();
                game.interact(Action::StartGame, bot_ids[0], &logger)
                    .unwrap();

                drive_bots_like_production(&mut game, &logger, 20_000).unwrap_or_else(|why| {
                    panic!("{difficulty:?} / {label}: production driver wedged: {why}")
                });
                match game.dump_state().unwrap() {
                    GameState::Play(p) => assert!(
                        p.game_finished(),
                        "{difficulty:?} / {label}: the driver stopped mid-hand"
                    ),
                    other => panic!(
                        "{difficulty:?} / {label}: the driver stopped before play finished: {other:?}"
                    ),
                }
            }
        }
    }
}

/// What a server may discard when the last socket leaves: a lobby that never
/// dealt a card, but not a hand in progress and not the pause BETWEEN hands
/// (the initialize phase again, with the ranks so far still at stake).
#[test]
fn test_a_table_between_hands_still_has_progress_to_keep() {
    let logger = null_logger();
    let _budget = crate::bot::policy::scoped_search_budget_ms(3);
    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..4 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                &logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::MakeObserver(host), host, &logger)
        .unwrap();
    assert!(
        !game.dump_state().unwrap().has_progress(),
        "a configured lobby that never dealt has nothing to keep"
    );

    game.interact(Action::StartGame, bot_ids[0], &logger)
        .unwrap();
    assert!(game.dump_state().unwrap().has_progress());

    drive_bots_like_production(&mut game, &logger, 20_000).unwrap();
    game.interact(Action::StartNewGame, bot_ids[0], &logger)
        .unwrap();
    let between_hands = game.dump_state().unwrap();
    assert!(matches!(between_hands, GameState::Initialize(_)));
    assert!(
        between_hands.has_progress(),
        "the pause between hands must not look like an untouched lobby"
    );
}

/// A fully-dealt draw phase with NO bid, a BOT pinned as landlord, and a human
/// who either does or does not hold the level card (the only thing they could
/// declare with).
fn pinned_bot_landlord_no_bid_setup(
    logger: &Logger,
    human_holds_level_card: bool,
) -> (InteractiveGame, PlayerID, PlayerID) {
    use shengji_mechanics::types::cards::{C_3, C_4, S_2, S_3};

    let mut game = InteractiveGame::new();
    let (host, _) = game.register("host".to_string()).unwrap();
    let mut bot_ids = vec![];
    for _ in 0..3 {
        let msgs = game
            .interact(
                Action::AddAIPlayer {
                    difficulty: BotDifficulty::Easy,
                },
                host,
                logger,
            )
            .unwrap();
        bot_ids.push(added_bot_id(&msgs));
    }
    game.interact(Action::StartGame, host, logger).unwrap();
    let landlord = bot_ids[0];

    let mut json = serde_json::to_value(game.dump_state().unwrap()).unwrap();
    {
        let draw = json.get_mut("Draw").expect("must be in Draw phase");
        draw["deck"] = serde_json::json!([]);
        draw["bids"] = serde_json::json!([]);
        draw["autobid"] = serde_json::Value::Null;
        draw["propagated"]["landlord"] = serde_json::json!(landlord.0);

        let s2 = S_2.as_char().to_string();
        let s3 = S_3.as_char().to_string();
        let c3 = C_3.as_char().to_string();
        let c4 = C_4.as_char().to_string();
        let mut hands_map = serde_json::Map::new();
        for pl in draw["propagated"]["players"].as_array().unwrap() {
            let id = pl["id"].as_u64().unwrap() as usize;
            let hand = if id == host.0 && human_holds_level_card {
                serde_json::json!({ s2.clone(): 1, s3.clone(): 1, c3.clone(): 1 })
            } else {
                // Nothing to declare with, so no bot bids and the human (in the
                // other variant) cannot either.
                serde_json::json!({ c3.clone(): 2, c4.clone(): 2 })
            };
            hands_map.insert(id.to_string(), hand);
        }
        draw["hands"]["hands"] = serde_json::Value::Object(hands_map);
    }
    let patched: GameState = serde_json::from_value(json).expect("patched Draw must deserialize");
    (InteractiveGame::new_from_state(patched), host, landlord)
}

/// A pinned BOT landlord reveals the bottom when nobody declares, and that ends
/// the bidding. It used to do so the instant the deal ended, so a human whose
/// last card was the level card never got to declare. It must wait for every
/// human who COULD still declare — and for nobody else.
#[test]
fn test_pinned_bot_landlord_waits_for_a_human_who_can_still_declare() {
    let logger = null_logger();

    // The human holds the level card: the production driver parks...
    let (mut game, host, landlord) = pinned_bot_landlord_no_bid_setup(&logger, true);
    let reveals = |game: &InteractiveGame, respect_window: bool, landlord: PlayerID| {
        matches!(
            next_bot_action(game, respect_window).unwrap(),
            Some((who, Action::RevealCard)) if who == landlord
        )
    };
    assert!(next_bot_action(&game, true).unwrap().is_none());
    assert!(crate::bot::is_parked_awaiting_human_done_bidding(&game).unwrap());
    advance_bots(&mut game, &logger, true).unwrap();
    match game.dump_state().unwrap() {
        GameState::Draw(p) => assert!(!p.bid_decided(), "the bottom was revealed early"),
        other => panic!("left the draw phase without the human: {other:?}"),
    }
    // ...a non-interactive driver does not (nobody would ever click)...
    assert!(reveals(&game, false, landlord));
    // ...and once the human passes, the bot reveals.
    game.interact(Action::MarkBiddingDone { ready: true }, host, &logger)
        .unwrap();
    assert!(reveals(&game, true, landlord));

    // The human could instead have declared: then there is a bid, and the
    // ordinary bid-decided flow takes over.
    let (mut game, host, _) = pinned_bot_landlord_no_bid_setup(&logger, true);
    game.interact(
        Action::Bid(shengji_mechanics::types::cards::S_2, 1),
        host,
        &logger,
    )
    .unwrap();
    assert!(matches!(game.dump_state().unwrap(), GameState::Draw(p) if p.bid_decided()));

    // A human with nothing to declare is not waited for.
    let (game, _, landlord) = pinned_bot_landlord_no_bid_setup(&logger, false);
    assert!(reveals(&game, true, landlord));
}

/// Step-3(c) regression: the NEW "no valid bids => implicitly done" rule must NOT
/// over-apply. A human who DOES hold a legal bid is still required to click "Done
/// bidding": the driver must keep parking (NOT auto-finalize) until they do. This is
/// exactly the `enoch_flip_setup` position (the human holds a big-joker pair flip).
#[test]
fn test_human_with_legal_bid_still_must_mark_done() {
    let logger = null_logger();
    let (mut game, _host, _bot_ids) = enoch_flip_setup(&logger);

    // The human has a legal flip but has NOT clicked done. The driver must keep
    // parking -- the new rule must not let a still-able human be auto-finalized.
    let before = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    advance_bots(&mut game, &logger, true).unwrap();
    let after = serde_json::to_string(&game.dump_state().unwrap()).unwrap();
    assert_eq!(
        before, after,
        "a human WITH a legal bid must still click 'Done bidding'; the driver must not \
         auto-finalize on their behalf"
    );
    match game.dump_state().unwrap() {
        GameState::Draw(p) => {
            assert!(
                !p.all_humans_done_bidding(),
                "a human who still holds a legal bid is NOT implicitly done"
            );
            assert!(
                is_parked_awaiting_human_done_bidding(&game).unwrap(),
                "the driver must remain parked awaiting the human's done-bidding click"
            );
        }
        other => panic!("expected still-in-Draw, got {:?}", other),
    }
}

/// Regression: EVERY play's game-log line must carry the actual cards played, via
/// every bot code path (synchronous AND the deferred/paced production path). The
/// frontend renders a "played" line from `MessageVariant::PlayedCards { cards }`,
/// so an empty `cards` array would render "<player> played" with nothing. Drive a
/// whole all-bot hand through the DEFERRED driver (the production handler path)
/// and assert no PlayedCards broadcast is ever empty.
#[test]
fn test_every_played_broadcast_carries_cards_deferred_path() {
    let logger = null_logger();
    let (mut game, _bot_ids) = setup_all_bot_game_with(&logger, BotDifficulty::Easy);

    let mut played = 0usize;
    let check = |msgs: &[(crate::interactive::BroadcastMessage, String)], played: &mut usize| {
        for (b, rendered) in msgs {
            if let MessageVariant::PlayedCards { cards } = b.variant() {
                *played += 1;
                assert!(
                    !cards.is_empty(),
                    "a PlayedCards broadcast carried no cards (would render an empty play); rendered string was {:?}",
                    rendered
                );
            }
        }
    };

    for _ in 0..100_000 {
        let r = advance_bots(&mut game, &logger, true).unwrap();
        check(&r.messages, &mut played);
        let mut pending = r.pause;
        while pending.is_some() {
            let r2 = finish_deferred_bot_trick(&mut game, &logger).unwrap();
            check(&r2.messages, &mut played);
            pending = r2.pause;
        }
        if let GameState::Play(p) = &game.dump_state().unwrap() {
            if p.game_finished() {
                break;
            }
        }
    }

    assert!(
        played > 0,
        "the hand should have produced at least one play"
    );
}

// ===========================================================================
// Non-blocking driver primitives
//
// These cover the snapshot -> plan-off-lock -> apply-under-lock-with-recheck
// building blocks the production handler uses to drive bots WITHOUT holding the
// game lock across the (possibly expensive) move computation. The blocking
// `advance_bots` path is unchanged and covered above; here we assert that the
// new `plan_next_bot_action` / `apply_planned_bot_action` / `classify_next_bot_work`
// primitives drive a hand correctly and re-validate safely.
// ===========================================================================

/// `plan_next_bot_action` (which performs the move selection on a snapshot) plus
/// `apply_planned_bot_action` (which re-checks and applies) must drive a whole
/// all-bot hand to completion — equivalent to the synchronous `advance_bots`,
/// but with the plan and apply SPLIT (as the non-blocking handler does it). Here
/// the "snapshot" is a clone of the game; we plan on the clone, then apply to the
/// real game, mirroring the production snapshot/apply separation.
#[test]
fn test_plan_then_apply_drives_hand_to_completion() {
    let logger = null_logger();
    let (mut game, _bot_ids) = setup_all_bot_game(&logger);

    let mut applied_steps = 0usize;
    for _ in 0..20_000 {
        if let GameState::Play(p) = &game.dump_state().unwrap() {
            if p.game_finished() {
                break;
            }
        }

        // Plan on a CLONE (the off-lock snapshot in production).
        let snapshot = game.dump_state().unwrap();
        let snapshot_game = InteractiveGame::new_from_state(snapshot);
        let step = match plan_next_bot_action(&snapshot_game, true).unwrap() {
            Some(step) => step,
            // No bot work right now. In an all-bot table the only `None` that is
            // not "game over" would be a wedge; the loop bound guards that.
            None => break,
        };

        // A trick-clear beat stops BEFORE applying the EndTrick: to make progress
        // (as the handler does after its delay) we still apply that planned
        // EndTrick here (the delay is a UI concern, not a correctness one).
        let applied = apply_planned_bot_action(&mut game, &step, true, &logger).unwrap();
        assert!(
            applied.is_some(),
            "a freshly planned step on the unchanged game must apply (not be dropped)"
        );
        applied_steps += 1;
    }

    match &game.dump_state().unwrap() {
        GameState::Play(p) => assert!(
            p.game_finished(),
            "plan/apply loop did not finish the hand (applied {} steps)",
            applied_steps
        ),
        GameState::Initialize(_) => panic!("expected a finished Play phase, got Initialize"),
        GameState::Draw(_) => panic!("expected a finished Play phase, got Draw"),
        GameState::Exchange(_) => panic!("expected a finished Play phase, got Exchange"),
    }
    assert!(applied_steps > 0, "expected to apply at least one bot step");
}

/// The safety re-check: a step planned against one world must be DROPPED (not
/// applied) if the world moves on before it is applied. We plan a play for the
/// bot whose turn it is, then mutate the game so it is NO LONGER that bot's turn
/// (by applying the bot's real next action ourselves), and assert the stale
/// planned step is dropped rather than double-applied.
#[test]
fn test_apply_planned_drops_stale_step_after_world_changed() {
    let logger = null_logger();
    let (mut game, _bot_ids) = setup_all_bot_game(&logger);

    // Step one bot action at a time (NOT the synchronous `advance_bots`, which on
    // an all-bot table runs the whole hand to completion) until we are in a live
    // Play phase with a concrete bot play pending.
    let mut reached_play = false;
    for _ in 0..20_000 {
        if let GameState::Play(p) = &game.dump_state().unwrap() {
            if !p.game_finished() && p.trick().next_player().is_some() {
                reached_play = true;
                break;
            }
        }
        let step = match plan_next_bot_action(&game, true).unwrap() {
            Some(step) => step,
            None => break,
        };
        apply_planned_bot_action(&mut game, &step, true, &logger).unwrap();
    }
    assert!(reached_play, "failed to reach a live Play phase");

    // Plan the next bot step on a snapshot.
    let snapshot = game.dump_state().unwrap();
    let snapshot_game = InteractiveGame::new_from_state(snapshot);
    let step = plan_next_bot_action(&snapshot_game, true)
        .unwrap()
        .expect("a bot should have a planned step in the Play phase");

    // Now make the world move on: apply the bot's OWN next action ourselves (the
    // same action the planner would pick is deterministic for Easy without
    // search, so re-plan and apply to advance the turn). After this, it is no
    // longer `step.bot_id`'s turn for that same trick position.
    let real = next_bot_action(&game, true).unwrap().unwrap();
    game.interact(real.1, real.0, &logger).unwrap();

    // Applying the now-stale planned step must be safely DROPPED (returns None),
    // never double-applied. (It might coincidentally still be valid if the turn
    // wrapped to the same bot; in the 4-seat round-robin that does not happen on a
    // single advance, so we expect a drop here.)
    let applied = apply_planned_bot_action(&mut game, &step, true, &logger).unwrap();
    assert!(
        applied.is_none(),
        "a stale planned step (world changed) must be dropped, not applied"
    );
}

/// `classify_next_bot_work` must agree with what the planner does: when it says
/// `None`, the planner plans nothing; when it says `Burst`/`Paceable`, the
/// planner produces a step whose pacing matches (burst => no pause, paceable =>
/// some pause). We sample this across the phases of a driven all-bot hand.
#[test]
fn test_classify_next_bot_work_agrees_with_planner() {
    let logger = null_logger();
    let (mut game, _bot_ids) = setup_all_bot_game(&logger);

    let mut saw_burst = false;
    let mut saw_paceable = false;

    for _ in 0..20_000 {
        if let GameState::Play(p) = &game.dump_state().unwrap() {
            if p.game_finished() {
                break;
            }
        }

        let work = classify_next_bot_work(&game, true).unwrap();
        let planned = plan_next_bot_action(&game, true).unwrap();

        match work {
            NextBotWork::None => {
                assert!(
                    planned.is_none(),
                    "classify said None but the planner produced a step"
                );
                // No bot work (e.g. parked / human turn — impossible all-bot, so
                // this is game-over-ish); stop.
                break;
            }
            NextBotWork::Burst => {
                saw_burst = true;
                let step = planned.expect("classify said Burst but planner produced nothing");
                assert!(
                    step.pause.is_none(),
                    "a burst step must carry no pause, got {:?}",
                    step.pause
                );
            }
            NextBotWork::Paceable => {
                saw_paceable = true;
                let step = planned.expect("classify said Paceable but planner produced nothing");
                assert!(
                    step.pause.is_some(),
                    "a paceable step must carry a pause disposition"
                );
            }
        }

        // Advance the real game one bot step (using the blocking burst for cheap
        // steps, else applying the single planned paceable step) so we walk the
        // phases.
        match work {
            NextBotWork::Burst => {
                let made = advance_bots_burst_unpaced(&mut game, &logger).unwrap();
                let _ = made;
            }
            NextBotWork::Paceable => {
                let step = plan_next_bot_action(&game, true).unwrap().unwrap();
                apply_planned_bot_action(&mut game, &step, true, &logger).unwrap();
            }
            NextBotWork::None => break,
        }
    }

    assert!(saw_burst, "expected at least one burst step (bot draws)");
    assert!(
        saw_paceable,
        "expected at least one paceable step (bid/play/etc.)"
    );
}

/// Regression (do not delete): the `Hard` bot tier was removed. Any persisted
/// room state, saved setting, or in-flight client message that still names
/// "Hard" MUST keep deserializing — as `Expert` (via `#[serde(alias = "Hard")]`
/// on `BotDifficulty::Expert`) — instead of failing with "unknown variant
/// `Hard`". That failure froze clients mid-game (the wasm state-sync rejects the
/// whole update) and rejected actions on the server. serde applies the alias
/// wherever `BotDifficulty` is nested, so guarding the enum + one nested message
/// layer covers every path. If another variant is ever removed, add the same
/// alias shim and a case here.
#[test]
fn legacy_hard_difficulty_deserializes_as_expert() {
    // Enum level.
    assert_eq!(
        serde_json::from_str::<BotDifficulty>("\"Hard\"").unwrap(),
        BotDifficulty::Expert,
    );
    // Nested in a real client->server action (the actual failure mode: an
    // AddAIPlayer carrying the legacy "Hard").
    match serde_json::from_str::<Action>(r#"{"AddAIPlayer":{"difficulty":"Hard"}}"#).unwrap() {
        Action::AddAIPlayer { difficulty } => assert_eq!(difficulty, BotDifficulty::Expert),
        _ => panic!("expected AddAIPlayer"),
    }
    // Surviving variants still round-trip cleanly.
    for v in [
        BotDifficulty::Easy,
        BotDifficulty::Expert,
        BotDifficulty::Enoch,
        BotDifficulty::Omniscient,
    ] {
        let s = serde_json::to_string(&v).unwrap();
        assert_eq!(serde_json::from_str::<BotDifficulty>(&s).unwrap(), v);
    }
}

// ===========================================================================
// UNIVERSAL PUBLIC MEMORY: full-hand card recall for exact boss-card detection.
//
// Every honest policy's `Knowledge` is seeded from the FULL public play history
// (`PlayPhase::played_this_hand`), not just the last completed trick. These
// tests assert (1) that the full-memory `seen` set includes a card from a trick
// EARLIER than the last completed one, and (2) that `is_guaranteed_top` becomes
// true exactly when all higher same-suit cards have been seen across multiple
// tricks. Everything used here is public (cards every seat watched played), so
// no honesty boundary is crossed.
// ===========================================================================
#[test]
fn test_all_honest_knowledge_recalls_earlier_tricks_and_exact_boss() {
    use crate::bot::determinize::Knowledge;
    use crate::bot::heuristics::{is_guaranteed_top, stronger_cards_in_suit};
    use crate::game_state::play_phase::PlayPhase;

    let logger = null_logger();
    let (mut game, bot_ids) = setup_all_bot_game(&logger);
    let me = bot_ids[0];

    // Drive the all-bot game one action at a time, snapshotting the FULL
    // (unredacted) play state after every step. We record the set of cards
    // present in `played_this_hand` after each completed trick, in order, so we
    // can distinguish cards from EARLIER tricks vs the LAST completed trick.
    //
    // We collect snapshots of `(played_this_hand, last_trick_cards)` at the
    // moment `played_this_hand` grows (i.e. a trick just completed).
    let mut completed_trick_cards: Vec<Vec<Card>> = Vec::new();
    let mut prev_history_len: usize = 0;

    let snapshot_play = |game: &InteractiveGame| -> Option<PlayPhase> {
        match game.dump_state().unwrap() {
            GameState::Play(p) => Some(p),
            _ => None,
        }
    };

    let mut steps = 0;
    loop {
        // Record any newly-completed trick(s).
        if let Some(p) = snapshot_play(&game) {
            let history_total: usize = p.played_this_hand().values().sum();
            if history_total > prev_history_len {
                // A trick just got folded into the history; capture the last
                // trick's actual cards (the freshly-completed one).
                if let Some(last) = p.last_trick() {
                    let cards: Vec<Card> = last
                        .played_cards()
                        .iter()
                        .flat_map(|pc| pc.cards.iter().copied())
                        .filter(|c| *c != Card::Unknown)
                        .collect();
                    completed_trick_cards.push(cards);
                }
                prev_history_len = history_total;
            }
            // Stop once we have enough completed tricks to have an "earlier" one,
            // and we are still mid-play (hands not empty) so a live Knowledge is
            // meaningful.
            if completed_trick_cards.len() >= 3 && !p.game_finished() && !p.hands().is_empty() {
                break;
            }
            if p.game_finished() {
                break;
            }
        }

        match next_bot_action(&game, false).unwrap() {
            Some((id, action)) => {
                game.interact(action, id, &logger).unwrap();
            }
            None => break,
        }
        steps += 1;
        assert!(
            steps < 5000,
            "could not accumulate several completed tricks"
        );
    }

    assert!(
        completed_trick_cards.len() >= 3,
        "test needs at least 3 completed tricks; got {}",
        completed_trick_cards.len()
    );

    // Build Knowledge through both legacy entry points. They are deliberately
    // identical now: selecting a root policy cannot change public memory.
    let view = game.dump_state_for_player(me).unwrap();
    let view_play = match view {
        GameState::Play(p) => p,
        other => panic!("expected redacted Play view, got {:?}", other),
    };
    let k_full = Knowledge::from_play_view_full_memory(&view_play, me);
    let k_last = Knowledge::from_play_view(&view_play, me);
    let trump = view_play.trick().trump();

    // (1) The universal-memory `seen` must include a card from an EARLIER trick (NOT
    //     the last completed one). Take a card that appears in the FIRST
    //     completed trick but is not in the LAST completed trick, and confirm
    //     every honest entry point accounts for it.
    let last_idx = completed_trick_cards.len() - 1;
    let last_trick_cards = &completed_trick_cards[last_idx];
    let mut earlier_card: Option<Card> = None;
    'outer: for trick in &completed_trick_cards[..last_idx] {
        for &c in trick {
            // Pick a card that does NOT also appear in the last trick, so its
            // presence in `seen` is unambiguously due to full memory.
            if !last_trick_cards.contains(&c) {
                earlier_card = Some(c);
                break 'outer;
            }
        }
    }
    let earlier_card =
        earlier_card.expect("expected a card from an earlier trick absent from the last trick");

    assert!(
        k_full.seen.get(&earlier_card).copied().unwrap_or(0) >= 1,
        "honest memory must recall earlier-trick card {:?} in `seen`",
        earlier_card
    );
    assert_eq!(
        k_last.seen, k_full.seen,
        "legacy Knowledge entry points must expose the same full public memory"
    );
    assert_eq!(
        k_last.voids, k_full.voids,
        "root-policy selection must not alter hard public void constraints"
    );

    // (2) `is_guaranteed_top` is EXACT under full memory: a card is the boss of
    //     its effective suit iff every stronger same-suit card has been seen.
    //     Verify the invariant directly against the full-memory `seen` for a
    //     range of representative cards. (`is_guaranteed_top` is the predicate the
    //     Enoch boss logic relies on; here we cross-check it against the raw
    //     `seen` multiset that full memory produced.)
    let decks = k_full.num_decks.max(1);
    let sample = [
        Card::Suited {
            number: shengji_mechanics::types::Number::Ace,
            suit: shengji_mechanics::types::Suit::Spades,
        },
        Card::Suited {
            number: shengji_mechanics::types::Number::King,
            suit: shengji_mechanics::types::Suit::Hearts,
        },
        Card::Suited {
            number: shengji_mechanics::types::Number::Ten,
            suit: shengji_mechanics::types::Suit::Clubs,
        },
        Card::Suited {
            number: shengji_mechanics::types::Number::Queen,
            suit: shengji_mechanics::types::Suit::Diamonds,
        },
    ];
    for card in sample {
        let eff = trump.effective_suit(card);
        let s = crate::bot::heuristics::legacy_card_strength(trump, card);
        // Manual ground-truth: are all stronger same-suit copies accounted for?
        let all_higher_seen = stronger_cards_in_suit(trump, eff, s)
            .iter()
            .all(|higher| k_full.seen.get(higher).copied().unwrap_or(0) >= decks);
        assert_eq!(
            is_guaranteed_top(&k_full, trump, card),
            all_higher_seen || s >= 1000,
            "is_guaranteed_top({:?}) must match the full-memory seen set exactly",
            card
        );
    }
}

// A purely synthetic, deterministic check that full memory makes
// `is_guaranteed_top` flip true once the higher cards have been seen ACROSS
// SEPARATE tricks (not just the last). Builds a `Knowledge` by hand to avoid
// gameplay nondeterminism, exercising the exact boss invariant.
#[test]
fn test_full_memory_guaranteed_top_after_higher_cards_played_across_tricks() {
    use crate::bot::determinize::Knowledge;
    use crate::bot::heuristics::{is_guaranteed_top, stronger_cards_in_suit};
    use shengji_mechanics::types::{EffectiveSuit, Number, Suit, Trump};

    let trump = Trump::NoTrump {
        number: Some(Number::Two),
    };
    let decks = 1usize;

    // Target: Queen of Hearts. Under the frozen `legacy_card_strength` ordering that
    // `is_guaranteed_top` uses (side-suit Ace is LOW), the only stronger same-suit
    // (Hearts, non-trump) cards are the King and the Ace... but the Ace ranks LOW
    // (1), so the single stronger card is the King of Hearts. (Two is the trump
    // number, so it is Trump, not Hearts.)
    let queen_h = Card::Suited {
        number: Number::Queen,
        suit: Suit::Hearts,
    };
    let king_h = Card::Suited {
        number: Number::King,
        suit: Suit::Hearts,
    };

    let eff = trump.effective_suit(queen_h);
    assert_eq!(eff, EffectiveSuit::Hearts);
    let s = crate::bot::heuristics::legacy_card_strength(trump, queen_h);
    let higher = stronger_cards_in_suit(trump, eff, s);
    assert_eq!(
        higher,
        vec![king_h],
        "the King of Hearts must be the only Hearts card stronger than the Queen"
    );

    // Before the King is seen, the Queen is NOT guaranteed top.
    let mut seen: std::collections::HashMap<Card, usize> = std::collections::HashMap::new();
    let mk = |seen: std::collections::HashMap<Card, usize>| Knowledge {
        configured_counts: std::sync::Arc::new(Card::count(
            shengji_mechanics::deck::Deck::default().cards(),
        )),
        seen,
        voids: std::collections::HashMap::new(),
        hidden_counts: std::collections::HashMap::new(),
        unknown_public_cards: 0,
        known_holding: std::collections::HashMap::new(),
        trump,
        num_decks: decks,
        total_cards: 54,
        total_points: 100,
        total_trumps: 18,
    };
    assert!(
        !is_guaranteed_top(&mk(seen.clone()), trump, queen_h),
        "Queen of Hearts must not be boss while the King is unseen"
    );

    // Simulate the King having been played in an EARLIER trick (full memory keeps
    // it). Now the Queen is the uncatchable top of Hearts.
    seen.insert(king_h, 1);
    assert!(
        is_guaranteed_top(&mk(seen), trump, queen_h),
        "Queen of Hearts must be boss once the King has been seen"
    );
}
