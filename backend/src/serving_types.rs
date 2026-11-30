use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use shengji_core::interactive::Action;
use shengji_mechanics::types::{CardInfo, PlayerID};
use shengji_types::GameMessage;
use storage::State;

#[derive(Serialize, Deserialize, Clone)]
pub struct VersionedGame {
    pub(crate) room_name: Vec<u8>,
    pub(crate) game: shengji_core::game_state::GameState,
    pub(crate) associated_websockets: HashMap<PlayerID, Vec<usize>>,
    /// Bumped by EVERY write, including ones that only touch the connection
    /// bookkeeping. This is what storage and subscribers order by.
    pub(crate) monotonic_id: u64,
    /// Bumped only when `game` itself changed. This is what a bot's precomputed
    /// move is checked against: a join, a disconnect or a setting written back
    /// unchanged leaves the position the move was planned from intact, and must
    /// not throw away a search that took seconds.
    #[serde(default)]
    pub(crate) game_version: u64,
}

impl State for VersionedGame {
    type Message = GameMessage;

    fn version(&self) -> u64 {
        self.monotonic_id
    }

    fn key(&self) -> &[u8] {
        &self.room_name
    }

    fn new_from_key(key: Vec<u8>) -> Self {
        VersionedGame {
            room_name: key,
            game: shengji_core::game_state::GameState::Initialize(
                shengji_core::game_state::initialize_phase::InitializePhase::new(),
            ),
            associated_websockets: HashMap::new(),
            monotonic_id: 0,
            game_version: 0,
        }
    }

    /// A table with a hand under way, with finished hands behind it, or with
    /// bots already seated outlives its last connected player; an empty lobby
    /// that never dealt a card does not.
    ///
    /// Discarding a started game on the final disconnect made a page refresh,
    /// a locked phone, or a network blip fatal for the most common table (one
    /// human, three bots): the client's automatic re-join landed in a new empty
    /// lobby. That includes the pause BETWEEN hands, when the state is back in
    /// the initialize phase but the ranks so far are still at stake. A fresh
    /// lobby has nothing to lose, and keeping every abandoned one would let
    /// anybody fill the room table just by connecting.
    fn retain_without_subscribers(&self) -> bool {
        // A lobby somebody has seated bots in is set-up work worth coming back
        // to as well (a locked phone before pressing Start). The cap on
        // unobserved rooms bounds what that can cost.
        self.game.has_progress() || !self.game.bots().is_empty()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JoinRoom {
    pub(crate) room_name: String,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) disable_compression: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum UserMessage {
    Message(String),
    Action(Action),
    Kick(PlayerID),
    Beep,
    ReadyCheck,
    Ready,
    /// Ask for advice on what to play right now ("suggest a play"). Answered
    /// with a `GameMessage::PlaySuggestion` sent ONLY back to the requesting
    /// socket, computed by the Grandmaster policy from the requester's
    /// own redacted view. Purely advisory — it never mutates the game.
    RequestPlaySuggestion,
}

#[derive(Clone, Serialize)]
pub struct CardsBlob {
    pub cards: Vec<CardInfo>,
}
