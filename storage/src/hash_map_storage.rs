use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use slog::{debug, info, Logger};
use tokio::sync::{mpsc, Mutex};

use crate::storage::{State, Storage};

/// The most states that may be kept with no subscriber at all (see
/// [`State::retain_without_subscribers`]). Beyond this the longest-abandoned
/// ones are dropped, so memory held on behalf of people who have left is
/// bounded no matter how many keys the caller allows.
const MAX_UNOBSERVED_STATES: usize = 128;

#[allow(clippy::type_complexity)]
pub struct HashMapStorage<S: State> {
    logger: Logger,
    state_map: Arc<Mutex<HashMap<Vec<u8>, (S, Instant)>>>,
    subscribers: Arc<Mutex<HashMap<Vec<u8>, HashMap<usize, mpsc::UnboundedSender<S::Message>>>>>,
    num_games_created: Arc<Mutex<u64>>,
    _data: PhantomData<S>,
}

impl<S: State> HashMapStorage<S> {
    pub fn new(logger: Logger) -> Self {
        Self {
            logger,
            state_map: Arc::new(Mutex::new(HashMap::new())),
            subscribers: Arc::new(Mutex::new(HashMap::new())),
            num_games_created: Arc::new(Mutex::new(0)),
            _data: PhantomData,
        }
    }

    fn publish(
        s: &mut HashMap<Vec<u8>, HashMap<usize, mpsc::UnboundedSender<S::Message>>>,
        key: &[u8],
        message: S::Message,
    ) {
        if let Some(subscribers) = s.get_mut(key) {
            let mut send_failed = false;
            for (_, subscriber) in subscribers.iter_mut() {
                if subscriber.send(message.clone()).is_err() {
                    send_failed |= true;
                }
            }
            if send_failed {
                subscribers.retain(|_, subscriber| !subscriber.is_closed());
            }
            if subscribers.is_empty() {
                s.remove(key);
            }
        }
    }
}

impl<S: State> Clone for HashMapStorage<S> {
    fn clone(&self) -> Self {
        Self {
            logger: self.logger.clone(),
            state_map: Arc::clone(&self.state_map),
            subscribers: Arc::clone(&self.subscribers),
            num_games_created: Arc::clone(&self.num_games_created),
            _data: PhantomData,
        }
    }
}

#[async_trait]
impl<S: State> Storage<S, ()> for HashMapStorage<S> {
    async fn put(self, state: S) -> Result<(), ()> {
        let mut m = self.state_map.lock().await;
        if !m.contains_key(state.key()) {
            *self.num_games_created.lock().await += 1;
            info!(self.logger, "Initializing state"; "key" => stringify(state.key()));
        }
        m.insert(state.key().to_vec(), (state, Instant::now()));
        Ok(())
    }

    async fn put_cas(self, expected_version: u64, state: S) -> Result<(), ()> {
        let mut m = self.state_map.lock().await;
        if !m.contains_key(state.key()) {
            *self.num_games_created.lock().await += 1;
            info!(self.logger, "Initializing state"; "key" => stringify(state.key()));
        }
        if m.get(state.key()).map(|s| s.0.version()).unwrap_or(0) == expected_version {
            if state.version() != expected_version {
                m.insert(state.key().to_vec(), (state, Instant::now()));
                if expected_version == 0 {
                    let mut n = self.num_games_created.lock().await;
                    *n += 1;
                }
            }
            Ok(())
        } else {
            Err(())
        }
    }

    async fn get(self, key: Vec<u8>) -> Result<S, ()> {
        let m = self.state_map.lock().await;
        Ok(m.get(&key)
            .cloned()
            .unwrap_or_else(|| (S::new_from_key(key), Instant::now()))
            .0)
    }

    async fn execute_operation_with_messages<E2, F>(
        self,
        key: Vec<u8>,
        operation: F,
    ) -> Result<u64, E2>
    where
        E2: From<()> + Send,
        F: FnOnce(S) -> Result<(S, Vec<S::Message>), E2> + Send + 'static,
    {
        let mut m = self.state_map.lock().await;
        let s = m
            .get(&key)
            .cloned()
            .unwrap_or_else(|| (S::new_from_key(key.clone()), Instant::now()));
        // We're holding the lock, so nobody can actually contend with us. So,
        // we don't need to compare-and-set the relevant version.
        let old_v = s.0.version();
        let (new_state, messages) = operation(s.0)?;
        let new_v = new_state.version();
        if new_v != old_v {
            if !m.contains_key(&key) {
                *self.num_games_created.lock().await += 1;
                info!(self.logger, "Initializing state"; "key" => stringify(&key));
            }
            m.insert(key.clone(), (new_state, Instant::now()));
        }
        // Take the subscriber lock BEFORE giving up the state lock, so that
        // messages go out in the order the states were written. Releasing the
        // state lock first let a second operation write, and then win the race
        // to publish — its newer state arrived first and was overwritten on
        // every client by the older one that followed. (State lock, then
        // subscriber lock, is the order every other method here uses.)
        let mut s = self.subscribers.lock().await;
        drop(m);
        for m in messages {
            Self::publish(&mut *s, &key, m);
        }
        Ok(new_v)
    }

    async fn subscribe(
        self,
        key: Vec<u8>,
        subscriber_id: usize,
    ) -> Result<mpsc::UnboundedReceiver<S::Message>, ()> {
        info!(self.logger, "Subscribing listener"; "key" => stringify(&key), "subscriber_id" => subscriber_id);
        let mut s = self.subscribers.lock().await;
        let (tx, rx) = mpsc::unbounded_channel();
        let ss = s.entry(key).or_default();
        ss.insert(subscriber_id, tx);
        Ok(rx)
    }

    async fn publish(self, key: Vec<u8>, message: S::Message) -> Result<(), ()> {
        let mut s = self.subscribers.lock().await;
        Self::publish(&mut *s, &key, message);
        Ok(())
    }

    async fn publish_to_single_subscriber(
        self,
        key: Vec<u8>,
        subscriber_id: usize,
        message: S::Message,
    ) -> Result<(), ()> {
        let s = self.subscribers.lock().await;
        if let Some(sender) = s.get(&key).and_then(|ss| ss.get(&subscriber_id)) {
            sender.send(message).map(|_| ()).map_err(|_| ())
        } else {
            Err(())
        }
    }

    async fn unsubscribe(self, key: Vec<u8>, subscriber_id: usize) {
        info!(self.logger, "Unsubscribing listener"; "key" => stringify(&key), "subscriber_id" => subscriber_id);
        let mut m = self.state_map.lock().await;
        let mut s = self.subscribers.lock().await;
        let should_cleanup_key = if let Some(ss) = s.get_mut(&key) {
            if ss.contains_key(&subscriber_id) {
                ss.remove(&subscriber_id);
            }
            ss.is_empty()
        } else {
            false
        };
        if should_cleanup_key {
            s.remove(&key);
            match m.get_mut(&key) {
                // Worth keeping for someone to come back to (see
                // `State::retain_without_subscribers`). Restart its idle clock so
                // `prune`'s abandoned-state grace period is measured from the
                // moment the last subscriber left, not from the last update.
                Some((state, touched)) if state.retain_without_subscribers() => {
                    info!(self.logger, "Retaining unobserved state"; "key" => stringify(&key), "subscriber_id" => subscriber_id);
                    *touched = Instant::now();
                    // Observed states are bounded by the number of live
                    // subscribers; unobserved ones are not, so bound them here.
                    // Otherwise retention would let the map grow to whatever
                    // the caller's key cap allows, all of it held in memory.
                    let mut unobserved: Vec<(Instant, Vec<u8>)> = m
                        .iter()
                        .filter(|(k, _)| s.get(*k).map(|ss| ss.is_empty()).unwrap_or(true))
                        .map(|(k, (_, t))| (*t, k.to_vec()))
                        .collect();
                    if unobserved.len() > MAX_UNOBSERVED_STATES {
                        unobserved.sort();
                        let excess = unobserved.len() - MAX_UNOBSERVED_STATES;
                        for (_, stale) in unobserved.into_iter().take(excess) {
                            info!(self.logger, "Evicting oldest unobserved state"; "key" => stringify(&stale));
                            m.remove(&stale);
                        }
                    }
                }
                _ => {
                    info!(self.logger, "Cleaning up state"; "key" => stringify(&key), "subscriber_id" => subscriber_id);
                    m.remove(&key);
                }
            }
        }
    }

    async fn evict_oldest_unobserved(self) -> bool {
        let mut m = self.state_map.lock().await;
        let s = self.subscribers.lock().await;
        let oldest = m
            .iter()
            .filter(|(key, _)| s.get(*key).map(|ss| ss.is_empty()).unwrap_or(true))
            .min_by_key(|(_, (_, touched))| *touched)
            .map(|(key, _)| key.to_vec());
        match oldest {
            Some(key) => {
                info!(self.logger, "Evicting unobserved state for capacity"; "key" => stringify(&key));
                m.remove(&key);
                true
            }
            None => false,
        }
    }

    async fn get_all_keys(self) -> Result<Vec<Vec<u8>>, ()> {
        let m = self.state_map.lock().await;
        Ok(m.keys().map(|k| k.to_vec()).collect())
    }

    async fn get_states_created(self) -> Result<u64, ()> {
        let n = self.num_games_created.lock().await;
        Ok(*n)
    }

    #[allow(clippy::if_same_then_else)]
    async fn prune(self) {
        // We walk through the key-space and remove any states which are
        // not updated in at least 2 hours.
        // We also remove any subscribers which have disconnected, and
        // subscribers for whom the game is no longer connected.
        let mut m = self.state_map.lock().await;
        let mut s = self.subscribers.lock().await;
        let mut to_prune = vec![];
        for (k, (_, t)) in m.iter() {
            if t.elapsed() > Duration::from_secs(2 * 3600) {
                to_prune.push(k.to_vec());
            } else if s.get(k).map(|ss| ss.is_empty()).unwrap_or(true)
                && t.elapsed() > Duration::from_secs(3600)
            {
                to_prune.push(k.to_vec());
            }
        }
        for k in &to_prune {
            m.remove(k);
            s.remove(k);
        }
        debug!(self.logger, "Ending prune"; "num_states_pruned" => to_prune.len());
    }

    async fn stats(self) -> Result<(usize, usize), ()> {
        let m = self.state_map.lock().await;
        let s = self.subscribers.lock().await;
        Ok((m.len(), s.values().map(|v| v.len()).sum()))
    }
}

fn stringify(str_like: &[u8]) -> &str {
    std::str::from_utf8(str_like).unwrap_or("not utf-8")
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use slog::{o, Discard, Logger};

    use super::HashMapStorage;
    use crate::storage::{State, Storage};

    /// A minimal state whose `keep` flag stands in for "a game in progress".
    #[derive(Clone, Serialize, Deserialize)]
    struct Room {
        key: Vec<u8>,
        version: u64,
        keep: bool,
    }

    impl State for Room {
        type Message = String;

        fn key(&self) -> &[u8] {
            &self.key
        }

        fn version(&self) -> u64 {
            self.version
        }

        fn new_from_key(key: Vec<u8>) -> Self {
            Room {
                key,
                version: 0,
                keep: false,
            }
        }

        fn retain_without_subscribers(&self) -> bool {
            self.keep
        }
    }

    fn storage() -> HashMapStorage<Room> {
        HashMapStorage::new(Logger::root(Discard, o!()))
    }

    async fn create(storage: &HashMapStorage<Room>, key: &[u8], keep: bool) {
        storage
            .clone()
            .put(Room {
                key: key.to_vec(),
                version: 1,
                keep,
            })
            .await
            .unwrap();
    }

    /// Subscribers must see states in the order they were written. Each
    /// operation here publishes the version it wrote; with operations racing on
    /// several threads, a subscriber must never receive a version lower than one
    /// it has already seen.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn messages_are_published_in_the_order_states_are_written() {
        let storage = storage();
        create(&storage, b"room", true).await;
        let mut seen = storage
            .clone()
            .subscribe(b"room".to_vec(), 1)
            .await
            .unwrap();

        let writers: Vec<_> = (0..8)
            .map(|_| {
                let storage = storage.clone();
                tokio::spawn(async move {
                    for _ in 0..500 {
                        storage
                            .clone()
                            .execute_operation_with_messages::<(), _>(
                                b"room".to_vec(),
                                |mut room| {
                                    room.version += 1;
                                    let announced = room.version.to_string();
                                    Ok((room, vec![announced]))
                                },
                            )
                            .await
                            .unwrap();
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.await.unwrap();
        }

        let mut last = 0u64;
        let mut received = 0;
        while let Ok(message) = seen.try_recv() {
            let version: u64 = message.parse().unwrap();
            assert!(
                version > last,
                "version {version} was delivered after version {last}"
            );
            last = version;
            received += 1;
        }
        assert_eq!(received, 8 * 500);
    }

    #[tokio::test]
    async fn the_last_unsubscribe_discards_only_states_that_do_not_ask_to_be_kept() {
        let storage = storage();
        create(&storage, b"lobby", false).await;
        create(&storage, b"game", true).await;
        for key in [&b"lobby"[..], &b"game"[..]] {
            let _rx = storage.clone().subscribe(key.to_vec(), 1).await.unwrap();
            storage.clone().unsubscribe(key.to_vec(), 1).await;
        }

        let keys = storage.clone().get_all_keys().await.unwrap();
        assert_eq!(keys, vec![b"game".to_vec()]);
    }

    #[tokio::test]
    async fn unobserved_states_are_bounded_oldest_first() {
        let storage = storage();
        let total = super::MAX_UNOBSERVED_STATES + 5;
        for index in 0..total {
            let key = format!("game-{index:04}").into_bytes();
            create(&storage, &key, true).await;
            let _rx = storage.clone().subscribe(key.clone(), index).await.unwrap();
            storage.clone().unsubscribe(key, index).await;
        }

        let mut keys = storage.clone().get_all_keys().await.unwrap();
        keys.sort();
        assert_eq!(keys.len(), super::MAX_UNOBSERVED_STATES);
        // The five that were abandoned first are the ones that went.
        assert_eq!(keys[0], b"game-0005".to_vec());
    }

    #[tokio::test]
    async fn a_state_with_another_subscriber_is_never_discarded() {
        let storage = storage();
        create(&storage, b"lobby", false).await;
        let _first = storage
            .clone()
            .subscribe(b"lobby".to_vec(), 1)
            .await
            .unwrap();
        let _second = storage
            .clone()
            .subscribe(b"lobby".to_vec(), 2)
            .await
            .unwrap();
        storage.clone().unsubscribe(b"lobby".to_vec(), 1).await;

        assert_eq!(storage.clone().get_all_keys().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn eviction_takes_the_longest_abandoned_state_and_spares_observed_ones() {
        let storage = storage();
        // Created in this order, so `old` has been untouched the longest.
        create(&storage, b"old", true).await;
        create(&storage, b"new", true).await;
        create(&storage, b"watched", true).await;
        let _rx = storage
            .clone()
            .subscribe(b"watched".to_vec(), 7)
            .await
            .unwrap();

        assert!(storage.clone().evict_oldest_unobserved().await);
        let mut keys = storage.clone().get_all_keys().await.unwrap();
        keys.sort();
        assert_eq!(keys, vec![b"new".to_vec(), b"watched".to_vec()]);

        assert!(storage.clone().evict_oldest_unobserved().await);
        assert_eq!(
            storage.clone().get_all_keys().await.unwrap(),
            vec![b"watched".to_vec()]
        );

        // Only an observed state is left: nothing may be evicted.
        assert!(!storage.clone().evict_oldest_unobserved().await);
        assert_eq!(storage.clone().get_all_keys().await.unwrap().len(), 1);
    }
}
