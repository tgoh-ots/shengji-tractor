use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use shengji_core::interactive::InteractiveGame;
use shengji_mechanics::types::PlayerID;
use shengji_types::GameMessage;
use storage::Storage;

use crate::serving_types::VersionedGame;

pub async fn try_read_file<M: serde::de::DeserializeOwned>(path: &'_ str) -> Result<M, io::Error> {
    let mut f = tokio::fs::File::open(path).await?;
    let mut data = vec![];
    f.read_to_end(&mut data).await?;
    Ok(serde_json::from_slice(&data)?)
}

pub async fn try_read_file_opt<M: serde::de::DeserializeOwned>(
    path: &'_ str,
) -> Result<Option<M>, io::Error> {
    match try_read_file(path).await {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Write the state dump so that `path` always holds a COMPLETE dump: the new
/// contents go to a sibling temporary file, are flushed to disk, and only then
/// replace the old file in one rename.
///
/// It used to open `path` with `File::create`, which truncates it first. A
/// process killed between the truncate and the end of the write — which is what
/// a deploy or an out-of-memory kill does — left an empty or half-written dump,
/// and the next start restored nothing.
pub async fn write_state_to_disk<M: serde::ser::Serialize>(
    path: &'_ str,
    state: &HashMap<String, M>,
) -> std::io::Result<()> {
    let json = serde_json::to_vec(state)?;
    let temporary = format!("{path}.tmp");
    let written = async {
        let mut f = tokio::fs::File::create(&temporary).await?;
        f.write_all(&json).await?;
        f.sync_all().await?;
        drop(f);
        tokio::fs::rename(&temporary, path).await
    }
    .await;
    if written.is_err() {
        let _ = tokio::fs::remove_file(&temporary).await;
    }
    written
}

/// A cheap-enough identity for "is this the same game position?": the state's
/// own wire encoding. `None` (it would not encode) never equals anything, so an
/// unencodable state always counts as changed.
fn game_fingerprint(game: &shengji_core::game_state::GameState) -> Option<Vec<u8>> {
    serde_json::to_vec(game).ok()
}

/// Run a read-only operation. The `u64` handed to `operation` is the room's
/// GAME version (see [`VersionedGame::game_version`]) — the value to pass back to
/// [`execute_operation_at_version`].
pub async fn execute_immutable_operation<S, E, F>(
    ws_id: usize,
    room_name: &str,
    backend_storage: S,
    operation: F,
    action_description: &'static str,
) -> bool
where
    S: Storage<VersionedGame, E>,
    E: Send,
    F: FnOnce(&InteractiveGame, u64) -> Result<Vec<GameMessage>, anyhow::Error> + Send + 'static,
{
    let room_name_ = room_name.as_bytes().to_vec();

    let res = backend_storage
        .clone()
        .execute_operation_with_messages::<EitherError<E>, _>(
            room_name_.clone(),
            move |versioned_game| {
                let g = InteractiveGame::new_from_state(versioned_game.game);
                let msgs = operation(&g, versioned_game.game_version).map_err(EitherError::E2)?;
                Ok((
                    VersionedGame {
                        game: g.into_state(),
                        room_name: versioned_game.room_name,
                        monotonic_id: versioned_game.monotonic_id,
                        game_version: versioned_game.game_version,
                        associated_websockets: versioned_game.associated_websockets,
                    },
                    msgs,
                ))
            },
        )
        .await;
    match res {
        Ok(_) => true,
        Err(EitherError::E(_)) => {
            let err = GameMessage::Error(format!("Failed to {action_description}"));
            let _ = backend_storage
                .publish_to_single_subscriber(room_name_, ws_id, err)
                .await;
            false
        }
        Err(EitherError::E2(msg)) => {
            let err = GameMessage::Error(format!("Failed to {action_description}: {msg}"));
            let _ = backend_storage
                .publish_to_single_subscriber(room_name_, ws_id, err)
                .await;
            false
        }
    }
}

pub async fn execute_operation<S, E, F>(
    ws_id: usize,
    room_name: &str,
    backend_storage: S,
    operation: F,
    action_description: &'static str,
) -> bool
where
    S: Storage<VersionedGame, E>,
    E: Send,
    F: FnOnce(
            &mut InteractiveGame,
            u64,
            &mut HashMap<PlayerID, Vec<usize>>,
        ) -> Result<Vec<GameMessage>, anyhow::Error>
        + Send
        + 'static,
{
    let room_name_ = room_name.as_bytes().to_vec();

    let res = backend_storage
        .clone()
        .execute_operation_with_messages::<EitherError<E>, _>(
            room_name_.clone(),
            move |versioned_game| {
                let before = game_fingerprint(&versioned_game.game);
                let mut g = InteractiveGame::new_from_state(versioned_game.game);
                let mut associated_websockets = versioned_game.associated_websockets;
                let mut msgs = operation(
                    &mut g,
                    versioned_game.monotonic_id,
                    &mut associated_websockets,
                )
                .map_err(EitherError::E2)?;
                let game = g.into_state();
                // Only a change to the GAME invalidates a move a bot is planning
                // from an earlier snapshot. A reconnect, a disconnect or a setting
                // written back unchanged goes through here too, and used to
                // discard (and restart) a multi-second search every time.
                let game_changed = before.is_none() || game_fingerprint(&game) != before;
                msgs.push(GameMessage::State {
                    state: game.clone(),
                });
                Ok((
                    VersionedGame {
                        room_name: versioned_game.room_name,
                        game,
                        associated_websockets,
                        monotonic_id: versioned_game.monotonic_id + 1,
                        game_version: versioned_game.game_version + u64::from(game_changed),
                    },
                    msgs,
                ))
            },
        )
        .await;
    match res {
        Ok(_) => true,
        Err(EitherError::E(_)) => {
            let err = GameMessage::Error(format!("Failed to {action_description}"));
            let _ = backend_storage
                .publish_to_single_subscriber(room_name_, ws_id, err)
                .await;
            false
        }
        Err(EitherError::E2(msg)) => {
            let err = GameMessage::Error(format!("Failed to {action_description}: {msg}"));
            let _ = backend_storage
                .publish_to_single_subscriber(room_name_, ws_id, err)
                .await;
            false
        }
    }
}

/// Outcome of an operation that is conditional on the room still having the
/// version from which an expensive result was computed.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum VersionedOperationOutcome {
    /// The expected version matched and the operation was applied.
    Applied,
    /// The room changed after the caller took its snapshot.  Nothing was
    /// mutated or published; the caller should take a fresh snapshot.
    Stale,
    /// The room was still at the expected version, but the operation itself
    /// declined to act.  Nothing was mutated or published.  Unlike [`Self::Stale`]
    /// a fresh snapshot would be IDENTICAL, so retrying cannot help: the caller
    /// must stop rather than re-plan the same step forever.
    Declined,
    /// Storage or the operation itself failed.  An error was sent to the
    /// initiating subscriber, matching [`execute_operation`].
    Failed,
}

/// Apply a mutation only if the GAME is still at `expected_version` (the value
/// [`execute_immutable_operation`] reported when the snapshot was taken).
///
/// Bot search runs outside the storage lock.  Checking only that the same seat
/// is still responsible is insufficient: a takeback or exchange operation can
/// change the position while leaving the same actor and broad action kind.  A
/// monotonic compare-and-set makes the computed move belong to exactly the
/// position it was planned from.  The comparison is on the game version, not
/// the write version, so writes that leave the game untouched (connection
/// bookkeeping) do not make a result stale.  A stale result is a true no-op: it
/// does not bump any version and does not publish a duplicate State message.
pub async fn execute_operation_at_version<S, E, F>(
    ws_id: usize,
    room_name: &str,
    backend_storage: S,
    expected_version: u64,
    operation: F,
    action_description: &'static str,
) -> VersionedOperationOutcome
where
    S: Storage<VersionedGame, E>,
    E: Send,
    F: FnOnce(
            &mut InteractiveGame,
            &mut HashMap<PlayerID, Vec<usize>>,
        ) -> Result<Option<Vec<GameMessage>>, anyhow::Error>
        + Send
        + 'static,
{
    let room_name_ = room_name.as_bytes().to_vec();
    let applied = Arc::new(AtomicBool::new(false));
    let applied_in_operation = Arc::clone(&applied);
    let version_matched = Arc::new(AtomicBool::new(false));
    let version_matched_in_operation = Arc::clone(&version_matched);

    let res = backend_storage
        .clone()
        .execute_operation_with_messages::<EitherError<E>, _>(
            room_name_.clone(),
            move |versioned_game| {
                if versioned_game.game_version != expected_version {
                    // Return the state byte-for-byte unchanged.  Storage only
                    // writes when the version differs, and there are no messages
                    // to publish, so this is a genuine stale-result drop.
                    return Ok((versioned_game, vec![]));
                }
                version_matched_in_operation.store(true, Ordering::Release);

                let mut game = InteractiveGame::new_from_state(versioned_game.game);
                let mut associated_websockets = versioned_game.associated_websockets;
                let messages =
                    operation(&mut game, &mut associated_websockets).map_err(EitherError::E2)?;
                let Some(mut messages) = messages else {
                    return Ok((
                        VersionedGame {
                            room_name: versioned_game.room_name,
                            game: game.into_state(),
                            associated_websockets,
                            monotonic_id: versioned_game.monotonic_id,
                            game_version: versioned_game.game_version,
                        },
                        vec![],
                    ));
                };
                let game = game.into_state();
                messages.push(GameMessage::State {
                    state: game.clone(),
                });
                applied_in_operation.store(true, Ordering::Release);
                Ok((
                    VersionedGame {
                        room_name: versioned_game.room_name,
                        game,
                        associated_websockets,
                        monotonic_id: versioned_game.monotonic_id + 1,
                        game_version: versioned_game.game_version + 1,
                    },
                    messages,
                ))
            },
        )
        .await;

    match res {
        Ok(_) if applied.load(Ordering::Acquire) => VersionedOperationOutcome::Applied,
        Ok(_) if version_matched.load(Ordering::Acquire) => VersionedOperationOutcome::Declined,
        Ok(_) => VersionedOperationOutcome::Stale,
        Err(EitherError::E(_)) => {
            let err = GameMessage::Error(format!("Failed to {action_description}"));
            let _ = backend_storage
                .publish_to_single_subscriber(room_name_, ws_id, err)
                .await;
            VersionedOperationOutcome::Failed
        }
        Err(EitherError::E2(msg)) => {
            let err = GameMessage::Error(format!("Failed to {action_description}: {msg}"));
            let _ = backend_storage
                .publish_to_single_subscriber(room_name_, ws_id, err)
                .await;
            VersionedOperationOutcome::Failed
        }
    }
}

enum EitherError<E> {
    E(E),
    E2(anyhow::Error),
}
impl<E> From<E> for EitherError<E> {
    fn from(e: E) -> Self {
        EitherError::E(e)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    use slog::{o, Drain, Logger};
    use storage::{HashMapStorage, Storage};

    use super::{execute_operation_at_version, VersionedOperationOutcome};
    use crate::serving_types::VersionedGame;

    fn test_storage() -> HashMapStorage<VersionedGame> {
        let logger = Logger::root(slog::Discard.fuse(), o!());
        HashMapStorage::new(logger)
    }

    fn state(version: u64) -> VersionedGame {
        VersionedGame {
            room_name: b"room".to_vec(),
            game: shengji_core::game_state::GameState::Initialize(
                shengji_core::game_state::initialize_phase::InitializePhase::new(),
            ),
            associated_websockets: HashMap::new(),
            monotonic_id: version,
            game_version: version,
        }
    }

    /// The dump on disk is replaced in one step, never truncated in place, so a
    /// process killed mid-write leaves the previous complete dump behind.
    #[tokio::test]
    async fn the_state_dump_is_replaced_atomically() {
        use super::{try_read_file, write_state_to_disk};

        let dir = std::env::temp_dir().join(format!("shengji-dump-test-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let path = dir.join("state.json");
        let path = path.to_str().unwrap();

        let first: HashMap<String, u32> = HashMap::from([("a".to_string(), 1)]);
        write_state_to_disk(path, &first).await.unwrap();
        assert_eq!(
            try_read_file::<HashMap<String, u32>>(path).await.unwrap(),
            first
        );

        let second: HashMap<String, u32> =
            HashMap::from([("a".to_string(), 2), ("b".to_string(), 3)]);
        write_state_to_disk(path, &second).await.unwrap();
        assert_eq!(
            try_read_file::<HashMap<String, u32>>(path).await.unwrap(),
            second
        );
        // Nothing is left behind, and the write never went through `path` itself.
        assert!(!std::path::Path::new(&format!("{path}.tmp")).exists());

        // A write that cannot complete (the temporary file's directory is gone)
        // leaves the previous dump exactly as it was.
        let missing = dir.join("no-such-dir").join("state.json");
        assert!(write_state_to_disk(missing.to_str().unwrap(), &second)
            .await
            .is_err());
        assert_eq!(
            try_read_file::<HashMap<String, u32>>(path).await.unwrap(),
            second
        );
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn versioned_operation_is_a_true_noop_when_stale_or_declined() {
        let storage = test_storage();
        storage.clone().put(state(3)).await.unwrap();

        let called = Arc::new(AtomicBool::new(false));
        let called_in_op = Arc::clone(&called);
        let outcome = execute_operation_at_version(
            1,
            "room",
            storage.clone(),
            2,
            move |_, _| {
                called_in_op.store(true, Ordering::Release);
                Ok(Some(vec![]))
            },
            "test operation",
        )
        .await;
        assert_eq!(outcome, VersionedOperationOutcome::Stale);
        assert!(!called.load(Ordering::Acquire));
        assert_eq!(
            storage
                .clone()
                .get(b"room".to_vec())
                .await
                .unwrap()
                .monotonic_id,
            3
        );

        let outcome = execute_operation_at_version(
            1,
            "room",
            storage.clone(),
            3,
            |_, _| Ok(None),
            "test operation",
        )
        .await;
        // Same no-op, but reported distinctly: the version DID match, so a fresh
        // snapshot would be identical and the caller must not simply retry.
        assert_eq!(outcome, VersionedOperationOutcome::Declined);
        assert_eq!(storage.get(b"room".to_vec()).await.unwrap().monotonic_id, 3);
    }

    /// A bot's move is planned from a snapshot and applied seconds later. In
    /// between, players reconnect and disconnect: writes that touch only the
    /// connection bookkeeping. Those must not make the planned move stale — they
    /// used to, so every bit of connection churn threw a finished search away —
    /// while a write that changes the game still must.
    #[tokio::test]
    async fn only_a_change_to_the_game_makes_a_planned_move_stale() {
        use super::{execute_immutable_operation, execute_operation};
        use shengji_mechanics::types::PlayerID;
        use std::sync::atomic::AtomicU64;

        let storage = test_storage();
        storage.clone().put(state(3)).await.unwrap();

        // The planner's snapshot.
        let planned_from = Arc::new(AtomicU64::new(u64::MAX));
        let sink = Arc::clone(&planned_from);
        execute_immutable_operation(
            1,
            "room",
            storage.clone(),
            move |_, version| {
                sink.store(version, Ordering::Release);
                Ok(vec![])
            },
            "snapshot",
        )
        .await;
        let planned_from = planned_from.load(Ordering::Acquire);

        // Connection churn: a socket is recorded, then dropped again.
        for _ in 0..3 {
            assert!(
                execute_operation(
                    1,
                    "room",
                    storage.clone(),
                    |_, _, sockets| {
                        sockets.entry(PlayerID(0)).or_default().push(7);
                        Ok(vec![])
                    },
                    "connect",
                )
                .await
            );
        }
        let after_churn = storage.clone().get(b"room".to_vec()).await.unwrap();
        assert!(after_churn.monotonic_id > 3, "every write is still ordered");
        assert_eq!(after_churn.game_version, planned_from);

        // ...so the move planned before the churn still applies,
        let outcome = execute_operation_at_version(
            1,
            "room",
            storage.clone(),
            planned_from,
            |_, _| Ok(Some(vec![])),
            "apply planned move",
        )
        .await;
        assert_eq!(outcome, VersionedOperationOutcome::Applied);

        // ...and a second move planned from the same snapshot does not: the
        // first one changed the game.
        let outcome = execute_operation_at_version(
            1,
            "room",
            storage.clone(),
            planned_from,
            |_, _| Ok(Some(vec![])),
            "apply planned move twice",
        )
        .await;
        assert_eq!(outcome, VersionedOperationOutcome::Stale);

        // A human action that changes the game does too.
        let current = storage
            .clone()
            .get(b"room".to_vec())
            .await
            .unwrap()
            .game_version;
        assert!(
            execute_operation(
                1,
                "room",
                storage.clone(),
                |game, _, _| {
                    game.register("someone".to_string())?;
                    Ok(vec![])
                },
                "join",
            )
            .await
        );
        let outcome = execute_operation_at_version(
            1,
            "room",
            storage.clone(),
            current,
            |_, _| Ok(Some(vec![])),
            "apply after a real change",
        )
        .await;
        assert_eq!(outcome, VersionedOperationOutcome::Stale);
    }
}
