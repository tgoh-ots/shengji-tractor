//! End-to-end WebSocket integration test for the Shengji backend.
//!
//! This boots the *real* Axum application (via [`shengji::build_app`], the same
//! router `main`/`run` serves) on a real `TcpListener`, then drives a full game
//! over an actual WebSocket using `tokio-tungstenite`. It validates the whole
//! stack end-to-end:
//!
//!   * the M1 lobby + bot driver (`AddAIPlayer`, `StartGame`, `advance_bots`),
//!   * the M2 bot brains (including the Omniscient CHEATER tier),
//!   * the M4 per-player redaction (`GameState::for_player`) on every State the
//!     server pushes to a human client.
//!
//! The single most important assertion is the **no-hidden-card-leakage** check:
//! every `GameMessage::State` the human receives must show every OTHER seat's
//! hand as `Card::Unknown` (the `🂠` glyph) / counts only — never a real card.
//! This holds even though one of the bots at the table is Omniscient and itself
//! sees everything: the cheat is confined to the bot's own decision-making and
//! must never leak onto the wire to the human.
//!
//! We deliberately join with `disable_compression: true` so the server emits
//! plain UTF-8 JSON (the normal path zstd-compresses with a trained dictionary),
//! letting the test parse messages directly.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use shengji::security::{OriginPolicy, ResourceLimits};
use shengji::serving_types::VersionedGame;
use shengji::state_dump::InMemoryStats;

use shengji_core::bot::{policy, BotDifficulty};
use shengji_core::game_state::GameState;
use shengji_core::interactive::Action;
use shengji_mechanics::types::{Card, PlayerID};
use storage::HashMapStorage;

/// The redaction glyph the server substitutes for every hidden card
/// (`Card::Unknown`). Any other card glyph appearing in a non-self seat's hand
/// would be a leak.
const UNKNOWN_CARD_GLYPH: &str = "🂠";

/// Boot the real app on an ephemeral port and return its address. The server
/// task runs for the lifetime of the test process.
async fn spawn_server() -> SocketAddr {
    // Allow ANY origin so the non-browser test client (which sends no Origin
    // header) is accepted by the WebSocket Origin guard.
    let origin_policy = OriginPolicy::from_raw("*");
    let logger = slog::Logger::root(slog::Discard, slog::o!());
    let backend_storage = HashMapStorage::<VersionedGame>::new(logger);
    let stats = Arc::new(Mutex::new(InMemoryStats::default()));
    let resource_limits = Arc::new(ResourceLimits::default());

    let app = shengji::build_app(backend_storage, stats, origin_policy, resource_limits);

    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let std_listener = listener.into_std().unwrap();
    std_listener.set_nonblocking(true).unwrap();

    tokio::spawn(async move {
        axum::Server::from_tcp(std_listener)
            .unwrap()
            .serve(app.into_make_service())
            .await
            .unwrap();
    });

    addr
}

/// Receive the next text/binary frame as parsed JSON, with a timeout. Returns
/// `None` on timeout or socket close.
async fn next_json<S>(socket: &mut S) -> Option<Value>
where
    S: StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(10), socket.next()).await;
        let msg = match frame {
            Ok(Some(Ok(m))) => m,
            // Timeout, close, or error -> no more useful frames.
            _ => return None,
        };
        match msg {
            WsMessage::Binary(b) => {
                // Uncompressed JSON because we joined with disable_compression.
                if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                    return Some(v);
                }
            }
            WsMessage::Text(t) => {
                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                    return Some(v);
                }
            }
            WsMessage::Ping(_) | WsMessage::Pong(_) => continue,
            WsMessage::Close(_) => return None,
            _ => continue,
        }
    }
}

/// Assert that a `GameMessage::State` JSON value never exposes another seat's
/// real cards to `me`: every seat other than `me` must have ONLY the
/// `Card::Unknown` glyph as hand keys. Returns the parsed [`GameState`] (for the
/// caller to act on) so we only deserialize once.
fn assert_no_leak_and_parse(state_msg: &Value, my_name: &str) -> Option<GameState> {
    let state_val = state_msg.get("State")?.get("state")?;
    let game: GameState = serde_json::from_value(state_val.clone())
        .expect("server State must deserialize into a GameState");

    // Resolve my own PlayerID by name within the propagated player list.
    let me = game
        .propagated()
        .players()
        .iter()
        .find(|p| p.name == my_name)
        .map(|p| p.id);

    // Walk the raw JSON for the hands map of whichever phase carries one. The
    // shape is `{ <Phase>: { "hands": { "hands": { "<playerId>": { "<glyph>": n } } } } }`.
    for phase in ["Draw", "Exchange", "Play"] {
        if let Some(phase_val) = state_val.get(phase) {
            if let Some(hands) = phase_val
                .get("hands")
                .and_then(|h| h.get("hands"))
                .and_then(|h| h.as_object())
            {
                for (pid_str, hand) in hands {
                    let pid: usize = pid_str.parse().unwrap();
                    let is_me = me.map(|m| m.0 == pid).unwrap_or(false);
                    if is_me {
                        continue;
                    }
                    let cards = hand.as_object().expect("hand must be an object");
                    for glyph in cards.keys() {
                        assert_eq!(
                            glyph, UNKNOWN_CARD_GLYPH,
                            "LEAK: seat {} exposed real card '{}' to human '{}' \
                             in the {} phase; only the redaction glyph is allowed",
                            pid, glyph, my_name, phase
                        );
                    }
                }
            }
        }
    }

    Some(game)
}

/// Send a `UserMessage::Action(action)` as JSON over the socket.
async fn send_action<S>(socket: &mut S, action: &Action)
where
    S: SinkExt<WsMessage> + Unpin,
    <S as futures::Sink<WsMessage>>::Error: std::fmt::Debug,
{
    let payload = json!({ "Action": action });
    socket
        .send(WsMessage::Text(serde_json::to_string(&payload).unwrap()))
        .await
        .expect("send action");
}

/// Send a `UserMessage::RequestPlaySuggestion` ("suggest a play") as JSON over
/// the socket. A unit variant serializes as a bare string.
async fn send_suggestion_request<S>(socket: &mut S)
where
    S: SinkExt<WsMessage> + Unpin,
    <S as futures::Sink<WsMessage>>::Error: std::fmt::Debug,
{
    socket
        .send(WsMessage::Text("\"RequestPlaySuggestion\"".to_string()))
        .await
        .expect("send suggestion request");
}

/// Send a `UserMessage::Message(text)` (a chat message) as JSON over the socket.
async fn send_chat<S>(socket: &mut S, text: &str)
where
    S: SinkExt<WsMessage> + Unpin,
    <S as futures::Sink<WsMessage>>::Error: std::fmt::Debug,
{
    let payload = json!({ "Message": text });
    socket
        .send(WsMessage::Text(serde_json::to_string(&payload).unwrap()))
        .await
        .expect("send chat");
}

/// Serializes the end-to-end tests against each other.
///
/// These tests boot a REAL server in this process and tune bot behaviour through
/// `SHENGJI_BOT_BUDGET_MS`, which is process-global — and they deliberately want
/// different values: the responsiveness test sets 3000ms so the bot genuinely
/// thinks, while the others set 10ms to stay fast. `cargo test` runs them in
/// parallel by default, so without this they race, and a test could silently run
/// under another's budget. That makes failures load-dependent and very hard to
/// attribute — exactly the kind of confusion you do not want around the
/// no-hidden-card-leakage assertion.
///
/// The core-crate tests solve this with a thread-local override
/// (`policy::scoped_search_budget_ms`), but that cannot work here: the search
/// runs on the server's own `spawn_blocking` workers, not the test's thread. So
/// these tests take a lock instead. They are slow but few, and serializing them
/// costs far less than a mystery failure.
async fn e2e_guard() -> tokio::sync::MutexGuard<'static, ()> {
    // A tokio mutex, not a std one: the guard is deliberately held for the whole
    // (async) test body, and std guards must not be held across an await.
    static E2E_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    // tokio's mutex does not poison, so a panicking test cannot cascade into the
    // rest of the suite.
    let guard = E2E_LOCK.lock().await;

    // Reset the bot knobs to a known fast baseline on EVERY acquisition.
    //
    // Serializing alone is not enough, because these are environment variables:
    // they persist after the test that set them. `e2e_chat_responsive_while_bot_thinks`
    // deliberately slows the bots down (3000ms budget, 1500ms pauses) so there is
    // a window in which one is thinking — and nothing put them back. Whichever
    // test ran next then drove the game with 1500ms pauses per bot action and
    // could fail to reach the Play phase inside its bounded loop, which surfaced
    // as an intermittent failure of the no-hidden-card-leakage test that had
    // nothing to do with leakage.
    //
    // Establishing the baseline here makes each test independent of run order; a
    // test that wants different values simply sets them after taking the guard.
    std::env::set_var("SHENGJI_BOT_BUDGET_MS", "10");
    std::env::set_var("SHENGJI_BOT_ACTION_PAUSE_MS", "0");
    std::env::set_var("SHENGJI_BOT_TRICK_PAUSE_MS", "0");

    guard
}

#[tokio::test]
async fn e2e_game_no_hidden_card_leakage() {
    let _serialized = e2e_guard().await;
    let addr = spawn_server().await;
    let url = format!("ws://{addr}/api");
    let (mut socket, _resp) = tokio_tungstenite::connect_async(&url)
        .await
        .expect("connect to /api websocket");

    let my_name = "human-001";
    // Room name MUST be exactly 16 characters (ROOM_NAME_BYTES).
    let room_name = "e2eroom_16chars_";
    assert_eq!(room_name.len(), 16, "room name must be exactly 16 chars");

    // Join the room with compression disabled so we receive plain JSON.
    let join = json!({
        "room_name": room_name,
        "name": my_name,
        "disable_compression": true,
    });
    socket
        .send(WsMessage::Text(join.to_string()))
        .await
        .expect("send JoinRoom");

    // Drain the initial burst until we've seen our first State (the lobby), so
    // we know registration succeeded. Bail out if the server only sends errors.
    let mut saw_initial_state = false;
    for _ in 0..20 {
        match next_json(&mut socket).await {
            Some(v) => {
                if let Some(err) = v.get("Error") {
                    panic!("server returned an error during join: {}", err);
                }
                if v.get("State").is_some() {
                    assert_no_leak_and_parse(&v, my_name);
                    saw_initial_state = true;
                    break;
                }
            }
            None => break,
        }
    }
    assert!(saw_initial_state, "never received an initial lobby State");

    // Add three AI players: a mix of tiers including at least one CHEATER
    // (Omniscient) and at least one honest tier. The human is player 1; these
    // fill the 4-seat table.
    for difficulty in [
        BotDifficulty::Omniscient,
        BotDifficulty::Expert,
        BotDifficulty::Easy,
    ] {
        send_action(&mut socket, &Action::AddAIPlayer { difficulty }).await;
    }

    // Keep the per-decision search budget tiny so the Omniscient/Expert bots play
    // fast and the test stays well within its time bound. (The server reads this
    // env var per decision.)
    std::env::set_var("SHENGJI_BOT_BUDGET_MS", "10");

    // Start the game.
    send_action(&mut socket, &Action::StartGame).await;

    // Drive the game. On each State we (a) assert no leakage, and (b) if it's our
    // turn, compute a LEGAL move from our own redacted view via the honest engine
    // policy and submit it. The server runs the bots via `advance_bots` after
    // each of our actions, so most of the table advances without us.
    let mut states_seen = 0usize;
    let mut actions_sent = 0usize;
    let mut reached_play_phase = false;
    let mut game_finished = false;
    let mut last_phase = String::new();

    // Bounded loop with a hard overall wall-clock deadline so it can NEVER hang
    // CI (the per-recv timeout already bounds each receive). We also stop early
    // once we've observed several in-Play States with zero leakage.
    let mut plays_made = 0usize;
    // Wall-clock budget for driving the hand. This is generous on purpose: the
    // loop is bounded by TIME, not by progress, so on a machine where the whole
    // workspace's tests are running in parallel the bots simply get through
    // fewer tricks per second. At 45s that produced an intermittent failure of
    // the `reached_play_phase` assertion below — which reads alarmingly like a
    // leak in the repo's flagship honesty test, but never was one.
    const DRIVE_DEADLINE: Duration = Duration::from_secs(150);
    let drive_started = Instant::now();
    while drive_started.elapsed() < DRIVE_DEADLINE {
        let msg = match next_json(&mut socket).await {
            Some(v) => v,
            None => break,
        };
        if let Some(err) = msg.get("Error") {
            // A transient/unexpected error: surface it for debugging but keep
            // going so a single hiccup doesn't fail the whole drive.
            eprintln!("server error message: {err}");
            continue;
        }
        let game = match assert_no_leak_and_parse(&msg, my_name) {
            Some(g) => g,
            None => continue, // not a State message
        };
        states_seen += 1;

        // Track phase progression.
        let phase = match &game {
            GameState::Initialize(_) => "Initialize",
            GameState::Draw(_) => "Draw",
            GameState::Exchange(_) => "Exchange",
            GameState::Play(p) => {
                if p.game_finished() {
                    game_finished = true;
                }
                "Play"
            }
        };
        if phase != last_phase {
            last_phase = phase.to_string();
        }
        if phase == "Play" {
            reached_play_phase = true;
        }
        if game_finished {
            break;
        }

        // Determine if it is our turn, and if so submit a legal move. We use the
        // HONEST policy (Easy) on our OWN redacted view: it only returns an
        // action when `next_player == me`, and the action is guaranteed legal.
        let me = match game
            .propagated()
            .players()
            .iter()
            .find(|p| p.name == my_name)
            .map(|p| p.id)
        {
            Some(id) => id,
            None => continue,
        };

        if let Some(action) = next_action_for(&game, me) {
            if reached_play_phase && matches!(action, Action::PlayCards(_)) {
                plays_made += 1;
            }
            send_action(&mut socket, &action).await;
            actions_sent += 1;
        }

        // The redaction contract is validated once we've seen several in-Play
        // States (non-empty hands) with zero leakage; stop early to stay fast.
        if reached_play_phase && plays_made >= 4 {
            break;
        }
    }

    // Assertions: the lobby accepted our bots and the game made real progress.
    assert!(
        states_seen > 0,
        "expected to receive State updates after starting the game"
    );
    assert!(
        reached_play_phase,
        "NOT A LEAK: every one of the {} observed states passed the redaction \
         check. This is the progress bound — the game never reached the Play \
         phase within {:?} (last phase {:?}, {} actions sent). Usually means the \
         machine was too loaded to play enough tricks in time.",
        states_seen, DRIVE_DEADLINE, last_phase, actions_sent
    );

    // Prefer a fully-finished hand, but solid progress + zero leakage is the
    // contractual minimum. Driving every last trick over a live socket with bot
    // timing is fiddly; reaching/clearing the Play phase already validates the
    // full stack (M1 driver + M2 brains + M4 redaction).
    if game_finished {
        eprintln!("e2e: hand ran to completion ({states_seen} states, {actions_sent} actions)");
    } else {
        eprintln!(
            "e2e: reached the Play phase with zero leakage ({states_seen} states, \
             {actions_sent} actions); did not drive to the final trick"
        );
    }

    // Close politely.
    let _ = socket.close(None).await;
}

/// Compute a single legal [`Action`] for `me` from its own (already redacted)
/// view, or `None` if it is not `me`'s turn. This reuses the production HONEST
/// bot policy — which itself only ever reads the redacted view — so the move is
/// guaranteed legal and the test client never needs to reimplement Shengji's
/// (substantial) move-legality rules.
fn next_action_for(view: &GameState, me: PlayerID) -> Option<Action> {
    // As a human client we always act HONESTLY from our redacted view. We drive
    // EVERY responsibility a seated player can have, so the table never stalls
    // waiting on us: draw, the post-draw bid / kitty pick-up / reveal, exchange
    // (if we are the landlord), play, and finishing a trick we won. (The
    // Omniscient cheat is gated entirely in the server; a human client never
    // sees hidden cards, so an honest tier on our redacted view is the right
    // driver. We use `Easy` — a pure heuristic with no search/model dependency —
    // to keep the e2e socket loop fast and self-contained.)
    match view {
        GameState::Initialize(_) => None,
        GameState::Draw(p) => {
            // When the deck is fully drawn and a bid is already decided, the
            // standing bidder may be a BOT. In that case `next_player()` is the bot
            // (not us), so we are not the actor — but the server now PARKS the bot
            // from finalizing the landlord until every human clicks "Done bidding".
            // As a satisfied human client, mark ourselves done so the table can
            // proceed (the old time-based grace is gone). We only send this once
            // (until a new bid re-opens bidding and clears the flag).
            if p.done_drawing()
                && p.bid_decided()
                && p.next_player().ok()? != me
                && !p.is_done_bidding(me)
            {
                return Some(Action::MarkBiddingDone { ready: true });
            }
            if p.next_player().ok()? != me {
                return None;
            }
            if !p.done_drawing() {
                return Some(Action::DrawCard);
            }
            // Drawing finished and it is our turn to resolve trump / the kitty.
            if p.bid_decided() {
                Some(Action::PickUpKitty)
            } else if let Some(bid) = p.valid_bids(me).ok()?.into_iter().min_by_key(|b| b.count) {
                Some(Action::Bid(bid.card, bid.count))
            } else {
                // No legal bid available to us: reveal the bottom card to fix trump.
                Some(Action::RevealCard)
            }
        }
        // Exchange decisions (only the landlord acts) are fully handled by the
        // honest policy.
        GameState::Exchange(_) => policy::select_action(view, me, BotDifficulty::Easy)
            .ok()
            .flatten(),
        GameState::Play(p) => {
            if p.game_finished() {
                return None;
            }
            match p.trick().next_player() {
                // Our turn to play: the honest policy returns a legal play.
                Some(next) if next == me => policy::select_action(view, me, BotDifficulty::Easy)
                    .ok()
                    .flatten(),
                // Trick complete: if we won it (and thus lead next), finish it.
                None => match p.trick().complete() {
                    Ok(ended) if ended.winner == me => Some(Action::EndTrick),
                    _ => None,
                },
                _ => None,
            }
        }
    }
}

/// End-to-end test for the "suggest a play" (✨) button.
///
/// A human drives into the Play phase, then — on their own turn — asks the
/// server for advice (`UserMessage::RequestPlaySuggestion`). We assert the full
/// contract of the reply:
///
///   * it comes back as a `GameMessage::PlaySuggestion` on the requester's own
///     socket, non-empty;
///   * every suggested card is one the requester ACTUALLY HOLDS — the advice is
///     computed from their own redacted view, so it can never surface a hidden
///     card (this is the honesty invariant reaching all the way to the wire);
///   * it is a LEGAL play — proven twice over: by the rules engine
///     (`PlayPhase::can_play_cards`) and by actually submitting it and watching
///     the server accept it and the hand shrink.
#[tokio::test]
async fn e2e_suggest_play_returns_legal_play_from_own_hand() {
    let _serialized = e2e_guard().await;
    // Keep the per-decision search budget tiny: both the bots' moves and the
    // suggestion itself run the time-boxed search.
    std::env::set_var("SHENGJI_BOT_BUDGET_MS", "10");

    let addr = spawn_server().await;
    let url = format!("ws://{addr}/api");
    let (mut socket, _resp) = tokio_tungstenite::connect_async(&url)
        .await
        .expect("connect to /api websocket");

    let my_name = "human-advice";
    let room_name = "adviceroom16chr_";
    assert_eq!(room_name.len(), 16, "room name must be exactly 16 chars");

    let join = json!({
        "room_name": room_name,
        "name": my_name,
        "disable_compression": true,
    });
    socket
        .send(WsMessage::Text(join.to_string()))
        .await
        .expect("send JoinRoom");

    let mut saw_initial_state = false;
    for _ in 0..20 {
        match next_json(&mut socket).await {
            Some(v) => {
                if v.get("State").is_some() {
                    saw_initial_state = true;
                    break;
                }
            }
            None => break,
        }
    }
    assert!(saw_initial_state, "never received an initial lobby State");

    // Easy bots keep the drive fast; the ADVICE always uses the grandmaster
    // (Enoch) policy regardless of which tiers are seated.
    for _ in 0..3 {
        send_action(
            &mut socket,
            &Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
        )
        .await;
    }
    send_action(&mut socket, &Action::StartGame).await;

    // Drive to the Play phase; on our first turn there, ask for advice instead
    // of playing, then submit exactly what we were advised.
    let mut requested = false;
    let mut suggested: Option<Vec<Card>> = None;
    let mut submitted = false;
    let mut hand_size_when_advised = 0usize;
    let mut accepted = false;
    let mut reached_play = false;
    // The position we were in when we asked, so we can independently check the
    // advice against the rules engine before submitting it.
    let mut position_when_advised: Option<GameState> = None;

    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(60) && !accepted {
        let msg = match next_json(&mut socket).await {
            Some(v) => v,
            None => break,
        };

        // The advice reply: validate it, then play it.
        if let Some(payload) = msg.get("PlaySuggestion") {
            let cards: Vec<Card> =
                serde_json::from_value(payload.get("cards").expect("cards field").clone())
                    .expect("PlaySuggestion.cards must deserialize as cards");
            assert!(
                !cards.is_empty(),
                "asked for advice on our own turn but got an empty suggestion"
            );
            assert!(
                cards.iter().all(|c| *c != Card::Unknown),
                "a suggestion must never contain a redacted card: {cards:?}"
            );
            // Independently confirm, against our OWN redacted view of the
            // position we asked about, that the advice is (a) drawn entirely
            // from cards we hold and (b) a legal play.
            match position_when_advised.as_ref().expect("position captured") {
                GameState::Play(p) => {
                    let me = p.propagated().players().iter().find(|x| x.name == my_name);
                    let me = me.expect("we are seated").id;
                    let hand = p.hands().get(me).expect("our own hand").clone();
                    for (card, count) in Card::count(cards.iter().copied()) {
                        assert!(
                            hand.get(&card).copied().unwrap_or(0) >= count,
                            "suggested {count}x {card:?} but our hand holds {:?}",
                            hand.get(&card)
                        );
                    }
                    p.can_play_cards(me, &cards)
                        .expect("the suggested play must be legal in the position we asked about");
                }
                other => panic!("expected to have asked during the Play phase, got {other:?}"),
            }
            suggested = Some(cards.clone());
            send_action(&mut socket, &Action::PlayCards(cards)).await;
            submitted = true;
            continue;
        }

        if let Some(err) = msg.get("Error") {
            assert!(
                !submitted,
                "the server rejected the play it suggested to us: {err}"
            );
            eprintln!("server error message: {err}");
            continue;
        }

        let game = match assert_no_leak_and_parse(&msg, my_name) {
            Some(g) => g,
            None => continue,
        };
        let me = match game
            .propagated()
            .players()
            .iter()
            .find(|p| p.name == my_name)
            .map(|p| p.id)
        {
            Some(id) => id,
            None => continue,
        };

        if let GameState::Play(p) = &game {
            if p.game_finished() {
                break;
            }
            reached_play = true;
            let my_hand_size: usize = p.hands().get(me).map(|h| h.values().sum()).unwrap_or(0);

            // Once the play we were advised has been applied, our hand must have
            // shrunk by exactly that many cards.
            if submitted {
                if let Some(cards) = &suggested {
                    if my_hand_size + cards.len() == hand_size_when_advised {
                        accepted = true;
                        break;
                    }
                }
                continue;
            }

            if p.trick().next_player() == Some(me) && !requested {
                // Our turn: the suggestion must be legal in THIS position, so
                // remember it and ask the server for advice.
                hand_size_when_advised = my_hand_size;
                position_when_advised = Some(game.clone());
                requested = true;
                send_suggestion_request(&mut socket).await;
                continue;
            }
            if requested {
                // Waiting on the advice; don't act.
                continue;
            }
        }

        if let Some(action) = next_action_for(&game, me) {
            send_action(&mut socket, &action).await;
        }
    }

    assert!(
        reached_play,
        "the game never reached the Play phase, so advice was never requested"
    );
    let cards = suggested.expect("never received a PlaySuggestion reply from the server");
    assert!(
        accepted,
        "the suggested play {cards:?} was never applied by the server"
    );

    let _ = socket.close(None).await;
}

/// Concurrency regression test: chat must stay responsive while a bot is mid
/// "thinking" (running its determinized search).
///
/// We seat the human plus three `Expert` bots (which run the time-boxed search) and
/// give the search a LARGE per-move budget. We drive into the Play phase, then —
/// at a moment when it is a BOT's turn (so a bot is computing its move off the
/// game lock) — send a chat message and assert the server echoes it back PROMPTLY,
/// well within the bot's search budget. Before the non-blocking refactor the bot
/// computation ran inside the held game lock on an async worker, so chat (and
/// every other room operation) stalled until the search finished; this test would
/// then see the echo only after ~the full budget. Now the search runs on a
/// blocking worker without the lock, so the echo returns quickly.
#[tokio::test]
async fn e2e_chat_responsive_while_bot_thinks() {
    let _serialized = e2e_guard().await;
    // Give the Expert-bot search a big budget so a bot's "thinking" window is wide
    // and unmistakable; and stretch the per-action pause so bots act slowly,
    // widening the window in which it is a bot's turn. (Set before the server
    // starts handling actions; the server reads these per decision.)
    std::env::set_var("SHENGJI_BOT_BUDGET_MS", "3000");
    std::env::set_var("SHENGJI_BOT_ACTION_PAUSE_MS", "1500");
    std::env::set_var("SHENGJI_BOT_TRICK_PAUSE_MS", "1500");

    let addr = spawn_server().await;
    let url = format!("ws://{addr}/api");
    let (mut socket, _resp) = tokio_tungstenite::connect_async(&url)
        .await
        .expect("connect to /api websocket");

    let my_name = "human-chat";
    let room_name = "chatroom_16char_";
    assert_eq!(room_name.len(), 16, "room name must be exactly 16 chars");

    let join = json!({
        "room_name": room_name,
        "name": my_name,
        "disable_compression": true,
    });
    socket
        .send(WsMessage::Text(join.to_string()))
        .await
        .expect("send JoinRoom");

    // Drain to the initial lobby State.
    let mut saw_initial_state = false;
    for _ in 0..20 {
        match next_json(&mut socket).await {
            Some(v) => {
                if v.get("State").is_some() {
                    saw_initial_state = true;
                    break;
                }
            }
            None => break,
        }
    }
    assert!(saw_initial_state, "never received an initial lobby State");

    // Seat three Expert bots (they run the determinized search) and start.
    for _ in 0..3 {
        send_action(
            &mut socket,
            &Action::AddAIPlayer {
                difficulty: BotDifficulty::Expert,
            },
        )
        .await;
    }
    send_action(&mut socket, &Action::StartGame).await;

    // Drive until we reach the Play phase, acting on our own turns. Then, on a
    // State where it is NOT our turn (a bot is/just-about-to be computing), fire a
    // chat message and time how long the echo takes to come back.
    let chat_text = "ping-while-thinking";
    let mut reached_play = false;
    let mut chat_latency: Option<Duration> = None;

    let overall = Instant::now();
    while overall.elapsed() < Duration::from_secs(60) && chat_latency.is_none() {
        let msg = match next_json(&mut socket).await {
            Some(v) => v,
            None => break,
        };
        if msg.get("Error").is_some() {
            continue;
        }
        let game = match assert_no_leak_and_parse(&msg, my_name) {
            Some(g) => g,
            None => continue,
        };

        let in_play = matches!(&game, GameState::Play(p) if !p.game_finished());
        if in_play {
            reached_play = true;
        }

        let me = match game
            .propagated()
            .players()
            .iter()
            .find(|p| p.name == my_name)
            .map(|p| p.id)
        {
            Some(id) => id,
            None => continue,
        };

        // If it is our turn, act so the table keeps moving toward / through Play.
        if let Some(action) = next_action_for(&game, me) {
            send_action(&mut socket, &action).await;
            continue;
        }

        // It is NOT our turn. Once we are in the Play phase, an Expert bot is now
        // computing its move (off the lock). Send a chat message and measure how
        // fast the server echoes it back. A responsive (non-blocking) server
        // returns it well within the 3s search budget; a lock-blocked one would
        // only echo it after the search completes.
        if reached_play {
            let sent_at = Instant::now();
            send_chat(&mut socket, chat_text).await;

            // Wait specifically for our chat echo (ignore the stream of State /
            // Broadcast messages the bots produce meanwhile).
            let deadline = Duration::from_secs(10);
            while sent_at.elapsed() < deadline {
                match next_json(&mut socket).await {
                    Some(v) => {
                        if let Some(m) = v.get("Message") {
                            if m.get("message").and_then(|x| x.as_str()) == Some(chat_text) {
                                chat_latency = Some(sent_at.elapsed());
                                break;
                            }
                        }
                    }
                    None => break,
                }
            }
        }
    }

    assert!(
        reached_play,
        "the game never reached the Play phase, so the bot-thinking window was never observed"
    );
    let latency = chat_latency.expect("never received the chat echo back from the server");

    // The Expert search budget is 3000ms. If the server held the game lock across the
    // bot computation (the old behavior), the chat echo would be delayed by ~the
    // full search. A non-blocking server echoes it back essentially immediately; we
    // assert comfortably under the budget to prove the lock is NOT held across the
    // compute. (Generous bound to avoid CI flakiness while still being far below
    // 3000ms.)
    assert!(
        latency < Duration::from_millis(1500),
        "chat echo took {:?}, which suggests it was blocked behind the bot's \
         search (budget 3000ms); chat should stay responsive while a bot thinks",
        latency
    );

    let _ = socket.close(None).await;
}

/// Open a socket, join `room_name` as `name` (compression off), and return the
/// socket WITHOUT consuming any of the server's replies.
async fn connect_and_join(
    addr: SocketAddr,
    room_name: &str,
    name: &str,
) -> tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>> {
    assert_eq!(room_name.len(), 16, "room name must be exactly 16 chars");
    let (mut socket, _resp) = tokio_tungstenite::connect_async(format!("ws://{addr}/api"))
        .await
        .expect("connect to /api websocket");
    let join = json!({
        "room_name": room_name,
        "name": name,
        "disable_compression": true,
    });
    socket
        .send(WsMessage::Text(join.to_string()))
        .await
        .expect("send JoinRoom");
    socket
}

/// Read frames until the next `State`, returning its JSON. Panics if the server
/// reports an error first or goes quiet.
async fn next_state<S>(socket: &mut S) -> Value
where
    S: StreamExt<Item = Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    for _ in 0..200 {
        match next_json(socket).await {
            Some(v) => {
                if let Some(err) = v.get("Error") {
                    panic!("server returned an error while waiting for a State: {err}");
                }
                if let Some(state) = v.get("State").and_then(|s| s.get("state")) {
                    return state.clone();
                }
            }
            None => break,
        }
    }
    panic!("never received a State");
}

/// A game in progress must outlive its last connected player.
///
/// The storage layer used to delete a room the instant its final socket closed.
/// For the common table — one human and three bots — that made any page refresh,
/// phone lock or network blip fatal: the client's automatic re-join landed in a
/// brand-new empty lobby. It also emptied every room before the host could ever
/// suspend, which defeated the suspend-on-idle setting in `fly.toml` (its whole
/// purpose is to keep rooms across an idle period).
#[tokio::test]
async fn e2e_started_game_survives_the_last_player_disconnecting() {
    let _serialized = e2e_guard().await;
    let addr = spawn_server().await;
    let room = "e2e_reconnect_rm";
    let me = "solo-human";

    let mut socket = connect_and_join(addr, room, me).await;
    let lobby = next_state(&mut socket).await;
    assert!(
        lobby.get("Initialize").is_some(),
        "expected the lobby first"
    );
    for _ in 0..3 {
        send_action(
            &mut socket,
            &Action::AddAIPlayer {
                difficulty: BotDifficulty::Easy,
            },
        )
        .await;
    }
    send_action(&mut socket, &Action::StartGame).await;

    // Wait until the hand has genuinely started.
    let mut started = false;
    for _ in 0..50 {
        if next_state(&mut socket).await.get("Initialize").is_none() {
            started = true;
            break;
        }
    }
    assert!(started, "the game never left the lobby");

    // The only human leaves (a refresh, a dropped connection, a locked phone).
    socket.close(None).await.expect("close the socket");
    drop(socket);
    // Give the server ample time to process the disconnect before we return.
    tokio::time::sleep(Duration::from_millis(500)).await;

    // ...and comes back under the same name.
    let mut socket = connect_and_join(addr, room, me).await;
    let state = next_state(&mut socket).await;
    assert!(
        state.get("Initialize").is_none(),
        "the in-progress game was destroyed when its last player disconnected; \
         the returning player was dropped into a fresh lobby"
    );
    // They must be back in THEIR seat: their own hand is visible again.
    let phase = state
        .as_object()
        .and_then(|o| o.values().next())
        .expect("a phase object");
    let players = phase["propagated"]["players"]
        .as_array()
        .expect("players array");
    assert!(
        players.iter().any(|p| p["name"] == me),
        "the returning player lost their seat: {players:?}"
    );
    let _ = socket.close(None).await;
}

/// An empty LOBBY, on the other hand, is still discarded immediately: nothing
/// has been dealt or set up, so there is nothing to lose, and keeping every
/// abandoned lobby would let anyone fill the room table just by connecting.
#[tokio::test]
async fn e2e_abandoned_lobby_is_discarded() {
    let _serialized = e2e_guard().await;
    let addr = spawn_server().await;
    let room = "e2e_lobby_gone__";

    let mut socket = connect_and_join(addr, room, "first").await;
    let lobby = next_state(&mut socket).await;
    assert!(lobby.get("Initialize").is_some());
    socket.close(None).await.expect("close the socket");
    drop(socket);
    tokio::time::sleep(Duration::from_millis(500)).await;

    let mut socket = connect_and_join(addr, room, "second").await;
    let state = next_state(&mut socket).await;
    let players = state["Initialize"]["propagated"]["players"]
        .as_array()
        .expect("a fresh lobby");
    assert_eq!(
        players.len(),
        1,
        "an abandoned lobby should have been discarded, but its players survived: {players:?}"
    );
    let _ = socket.close(None).await;
}

/// A lobby somebody has already seated bots in is set-up work, and survives its
/// last socket closing (a locked phone before pressing Start) just as a game in
/// progress does.
#[tokio::test]
async fn e2e_lobby_with_bots_survives_the_last_player_disconnecting() {
    let _serialized = e2e_guard().await;
    let addr = spawn_server().await;
    let room = "e2e_lobby_kept__";

    let mut socket = connect_and_join(addr, room, "first").await;
    let lobby = next_state(&mut socket).await;
    assert!(lobby.get("Initialize").is_some());
    send_action(
        &mut socket,
        &Action::AddAIPlayer {
            difficulty: BotDifficulty::Easy,
        },
    )
    .await;
    // Wait for the bot to appear so we know the lobby really was modified.
    let mut saw_bot = false;
    for _ in 0..20 {
        let state = next_state(&mut socket).await;
        if state["Initialize"]["propagated"]["players"]
            .as_array()
            .is_some_and(|players| players.len() == 2)
        {
            saw_bot = true;
            break;
        }
    }
    assert!(saw_bot, "the bot was never added");
    socket.close(None).await.expect("close the socket");
    drop(socket);
    tokio::time::sleep(Duration::from_millis(500)).await;

    // The same player comes back to the lobby they set up.
    let mut socket = connect_and_join(addr, room, "first").await;
    let state = next_state(&mut socket).await;
    let players = state["Initialize"]["propagated"]["players"]
        .as_array()
        .expect("still the lobby");
    assert_eq!(
        players.len(),
        2,
        "the lobby's set-up was lost when its last socket closed: {players:?}"
    );
    let _ = socket.close(None).await;
}

/// A join the server refuses BEFORE the room is entered must be answered in the
/// encoding the client asked for. A client without wasm cannot decompress and
/// says so in its handshake; it used to get a compressed error it could not
/// read, so a refused join showed nothing at all.
#[tokio::test]
async fn e2e_a_refused_join_is_readable_by_a_client_that_cannot_decompress() {
    let _serialized = e2e_guard().await;
    let addr = spawn_server().await;

    let (mut socket, _resp) = tokio_tungstenite::connect_async(format!("ws://{addr}/api"))
        .await
        .expect("connect to /api websocket");
    // Too short to be a room name: refused by the handshake itself.
    let join = json!({
        "room_name": "short",
        "name": "someone",
        "disable_compression": true,
    });
    socket
        .send(WsMessage::Text(join.to_string()))
        .await
        .expect("send JoinRoom");

    let reply = tokio::time::timeout(Duration::from_secs(5), socket.next())
        .await
        .expect("the server answered")
        .expect("a frame")
        .expect("no transport error");
    let bytes = match reply {
        WsMessage::Binary(bytes) => bytes.to_vec(),
        WsMessage::Text(text) => text.as_bytes().to_vec(),
        other => panic!("unexpected frame {other:?}"),
    };
    let decoded: Value =
        serde_json::from_slice(&bytes).expect("the refusal must be plain JSON, not compressed");
    assert_eq!(decoded["Error"], "invalid room or name");
    let _ = socket.close(None).await;
}

/// Joining under a bot's display name must be refused — and the refusal must
/// actually reach the client, rather than leaving it on a silent socket.
#[tokio::test]
async fn e2e_joining_under_a_bots_name_is_rejected_with_a_visible_error() {
    let _serialized = e2e_guard().await;
    let addr = spawn_server().await;
    let room = "e2e_bot_name_rm_";

    let mut host = connect_and_join(addr, room, "host").await;
    let _lobby = next_state(&mut host).await;
    send_action(
        &mut host,
        &Action::AddAIPlayer {
            difficulty: BotDifficulty::Expert,
        },
    )
    .await;
    let mut bot_name = None;
    for _ in 0..20 {
        let state = next_state(&mut host).await;
        if let Some(players) = state["Initialize"]["propagated"]["players"].as_array() {
            if let Some(bot) = players.iter().find(|p| p["name"] != "host") {
                bot_name = bot["name"].as_str().map(str::to_owned);
                break;
            }
        }
    }
    let bot_name = bot_name.expect("the bot never appeared in the lobby");

    let mut intruder = connect_and_join(addr, room, &bot_name).await;
    let mut refusal = None;
    for _ in 0..20 {
        match next_json(&mut intruder).await {
            Some(v) => {
                assert!(
                    v.get("State").is_none(),
                    "a socket joining as {bot_name:?} was sent game state: {v}"
                );
                if let Some(err) = v.get("Error") {
                    refusal = Some(err.to_string());
                    break;
                }
            }
            None => break,
        }
    }
    let refusal = refusal.expect("the refused join produced no visible error");
    assert!(
        refusal.contains("belongs to a bot"),
        "unexpected refusal text: {refusal}"
    );
    let _ = host.close(None).await;
}

/// Regression test for the critical leak fixed in the audit: the
/// `/full_state.json` route served the fully un-redacted `GameState` (every
/// player's hand, the kitty, the deck) for every room to any anonymous caller,
/// defeating the same honesty/redaction model `e2e_game_no_hidden_card_leakage`
/// protects on the WebSocket. The route must NOT be reachable; the
/// redaction-safe public lobby listing must still be.
#[tokio::test]
async fn full_state_json_route_is_not_exposed() {
    let _serialized = e2e_guard().await;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    let origin_policy = OriginPolicy::from_raw("*");
    let logger = slog::Logger::root(slog::Discard, slog::o!());
    let backend_storage = HashMapStorage::<VersionedGame>::new(logger);
    let stats = Arc::new(Mutex::new(InMemoryStats::default()));
    let resource_limits = Arc::new(ResourceLimits::default());
    let app = shengji::build_app(backend_storage, stats, origin_policy, resource_limits);

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/full_state.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::NOT_FOUND,
        "/full_state.json must not be exposed: it leaks every player's hidden hand"
    );

    let resp = app
        .oneshot(
            Request::builder()
                .uri("/public_games.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        resp.status(),
        StatusCode::OK,
        "the redaction-safe public lobby listing should remain reachable"
    );
}
