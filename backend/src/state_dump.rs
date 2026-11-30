use std::collections::HashMap;
use std::sync::Arc;

use axum::{Extension, Json};
use serde::{Deserialize, Serialize};
use slog::{error, info, o, Logger};
use tokio::sync::Mutex;

use shengji_core::game_state::GameState;
use shengji_core::settings::GameVisibility;
use shengji_types::GameMessage;
use storage::{HashMapStorage, Storage};

use crate::{
    serving_types::VersionedGame,
    utils::{try_read_file, try_read_file_opt, write_state_to_disk},
    DUMP_PATH, MESSAGE_PATH, ROOT_LOGGER,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InMemoryStats {
    num_games_created: usize,
    header_messages: Vec<String>,
}

impl InMemoryStats {
    pub fn header_messages(&self) -> &[String] {
        &self.header_messages
    }
}

#[derive(Serialize, Deserialize)]
pub struct PublicGameInfo {
    name: String,
    num_players: usize,
}

pub async fn load_dump_file<S: Storage<VersionedGame, E>, E: Send + std::fmt::Debug>(
    logger: Logger,
    backend_storage: S,
) -> Result<usize, anyhow::Error> {
    let dump = try_read_file_opt::<HashMap<String, serde_json::Value>>(&DUMP_PATH).await?;
    match dump {
        Some(dump) => Ok(restore_rooms(logger, backend_storage, dump).await),
        None => Ok(0),
    }
}

/// Put every decodable room of a state dump into storage; returns how many.
async fn restore_rooms<S: Storage<VersionedGame, E>, E: Send + std::fmt::Debug>(
    logger: Logger,
    backend_storage: S,
    dump: HashMap<String, serde_json::Value>,
) -> usize {
    let mut num_games_loaded = 0usize;

    // One room per entry, each on its own: a room this build can no longer
    // decode (a state written by an older or newer version) is logged and
    // skipped. It used to abort the whole restore, losing every room after it.
    for (room_name, v) in dump {
        let game = match serde_json::from_value(v) {
            Ok(game) => game,
            Err(e) => {
                error!(logger, "Skipping a room that could not be decoded";
                    "room" => &room_name, "error" => format!("{e}"));
                continue;
            }
        };
        let stored = backend_storage
            .clone()
            .put(VersionedGame {
                room_name: room_name.as_bytes().to_vec(),
                game,
                associated_websockets: HashMap::new(),
                monotonic_id: 1,
                game_version: 0,
            })
            .await;
        if stored.is_ok() {
            num_games_loaded += 1;
        } else {
            error!(logger, "Failed to upsert initial game state"; "room" => &room_name);
        }
    }

    num_games_loaded
}

pub async fn load_state(
) -> Result<(HashMapStorage<VersionedGame>, Arc<Mutex<InMemoryStats>>), anyhow::Error> {
    let backend_storage = HashMapStorage::new(ROOT_LOGGER.new(o!("component" => "storage")));

    let init_logger = ROOT_LOGGER.new(o!("dump_path" => &*DUMP_PATH));
    match load_dump_file(init_logger.clone(), backend_storage.clone()).await {
        Ok(n) => {
            info!(init_logger, "Loaded games from state dump"; "num_games" => n);
        }
        Err(e) => {
            error!(init_logger, "failed to load games from disk {:?}", e);
        }
    };

    let stats = Arc::new(Mutex::new(InMemoryStats::default()));

    match try_read_file_opt::<Vec<String>>(&MESSAGE_PATH).await {
        Ok(Some(messages)) => {
            let mut stats = stats.lock().await;
            stats.header_messages = messages;
        }
        Ok(None) => (),
        Err(e) => {
            error!(init_logger, "Failed to open message file"; "error" => format!("{e:?}"));
        }
    }

    Ok((backend_storage, stats))
}

pub async fn dump_state(
    Extension(backend_storage): Extension<HashMapStorage<VersionedGame>>,
    Extension(stats): Extension<Arc<Mutex<InMemoryStats>>>,
) -> Result<Json<HashMap<String, GameState>>, &'static str> {
    let mut state_dump: HashMap<String, GameState> = HashMap::new();

    let header_messages = try_read_file::<Vec<String>>(&MESSAGE_PATH)
        .await
        .unwrap_or_default();
    let send_header_messages = {
        let mut stats = stats.lock().await;
        if stats.header_messages != header_messages {
            stats.header_messages.clone_from(&header_messages);
            true
        } else {
            false
        }
    };

    backend_storage.clone().prune().await;

    let (num_games, num_players_online_now) = backend_storage
        .clone()
        .stats()
        .await
        .map_err(|_| "failed to get current number of games and players")?;
    let keys = backend_storage
        .clone()
        .get_all_keys()
        .await
        .map_err(|_| "failed to get ongoing games")?;

    let mut num_players = 0;
    let mut num_observers = 0;
    let mut num_skipped_games = 0usize;
    let mut num_processed_games = 0usize;

    for room_name in keys {
        if let Ok(versioned_game) = backend_storage.clone().get(room_name.clone()).await {
            num_players += versioned_game.game.players().len();
            num_observers += versioned_game.game.observers().len();
            if let Ok(name) = String::from_utf8(room_name.clone()) {
                state_dump.insert(name, versioned_game.game);
            }
            num_processed_games += 1;
        } else {
            num_skipped_games += 1;
        }

        if send_header_messages {
            let _ = backend_storage
                .clone()
                .publish(
                    room_name.clone(),
                    GameMessage::Header {
                        messages: header_messages.clone(),
                    },
                )
                .await;
        }
    }

    let logger = ROOT_LOGGER.new(o!(
        "dump_path" => &*DUMP_PATH,
        "num_games" => num_games,
        "num_processed_games" => num_processed_games,
        "num_skipped_games" => num_skipped_games,
        "num_players" => num_players,
        "num_observers" => num_observers,
        "num_online_players" => num_players_online_now,
    ));

    // Best-effort attempt to write the full state to disk, for fun.
    match write_state_to_disk(&DUMP_PATH, &state_dump).await {
        Ok(()) => {
            info!(logger, "Dumped state to disk");
        }
        Err(e) => {
            error!(logger, "Failed to dump state to disk"; "error" => format!("{e:?}"));
        }
    }

    Ok(Json(state_dump))
}

pub async fn public_games(
    Extension(backend_storage): Extension<HashMapStorage<VersionedGame>>,
) -> Result<Json<Vec<PublicGameInfo>>, &'static str> {
    let mut public_games: Vec<PublicGameInfo> = Vec::new();

    backend_storage.clone().prune().await;
    let keys = backend_storage
        .clone()
        .get_all_keys()
        .await
        .map_err(|_| "failed to get ongoing games")?;
    for room_name in keys {
        if let Ok(versioned_game) = backend_storage.clone().get(room_name.clone()).await {
            // A game whose players have all gone is kept for a while so they can
            // come back to it, but it is not a table a stranger should be sent
            // to: nobody is there.
            let anyone_connected = versioned_game
                .associated_websockets
                .values()
                .any(|sockets| !sockets.is_empty());
            if !anyone_connected {
                continue;
            }
            if let GameVisibility::Public = versioned_game.game.game_visibility() {
                if let Ok(name) = String::from_utf8(room_name.clone()) {
                    public_games.push(PublicGameInfo {
                        name,
                        num_players: versioned_game.game.players().len(),
                    });
                }
            }
        }
    }

    public_games.sort_by_key(|p| (-(p.num_players as isize), p.name.clone()));
    Ok(Json(public_games))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use slog::{o, Drain, Logger};
    use storage::{HashMapStorage, Storage};

    use super::restore_rooms;
    use crate::serving_types::VersionedGame;

    /// One room the current build cannot decode must not cost every other room
    /// in the dump. It used to: the first decode error aborted the restore.
    #[tokio::test]
    async fn an_undecodable_room_does_not_abort_the_restore() {
        let logger = Logger::root(slog::Discard.fuse(), o!());
        let storage = HashMapStorage::<VersionedGame>::new(logger.clone());
        let good = serde_json::to_value(shengji_core::game_state::GameState::Initialize(
            shengji_core::game_state::initialize_phase::InitializePhase::new(),
        ))
        .unwrap();
        let mut dump = HashMap::new();
        for name in ["a", "b", "c", "d"] {
            dump.insert(name.to_string(), good.clone());
        }
        dump.insert(
            "from-another-version".to_string(),
            serde_json::json!({"NoSuchPhase": {}}),
        );

        assert_eq!(restore_rooms(logger, storage.clone(), dump).await, 4);
        let mut keys = storage.get_all_keys().await.unwrap();
        keys.sort();
        assert_eq!(
            keys,
            [b"a".to_vec(), b"b".to_vec(), b"c".to_vec(), b"d".to_vec()]
        );
    }
}
