import websocketHandler from "./websocketHandler";
import { createStore } from "./State";
import type { AppState } from "./AppStateProvider";
import type { GameMessage } from "./gen-types";

const baseState = (): AppState => ({
  settings: {} as AppState["settings"],
  gameStatistics: {} as AppState["gameStatistics"],
  connected: true,
  everConnected: true,
  reconnecting: false,
  roomName: "0123456789abcdef",
  name: "alice",
  gameState: null,
  headerMessages: [],
  errors: [],
  messages: [],
  confetti: null,
  playSuggestion: null,
  changeLogLastViewed: 0,
});

const chat = (from: string, message: string): GameMessage => ({
  Message: { from, message },
});

// What WebsocketProvider does with each decoded frame: a FUNCTION update, so
// the handlers reduce against the store's current state.
const receive = (
  store: ReturnType<typeof createStore<AppState>>,
  message: GameMessage,
): void => {
  store.update((current) => websocketHandler(current, message, () => {}));
};

describe("frames arriving back to back", () => {
  it("keeps every chat line when several frames land before a render", () => {
    const store = createStore<AppState>(baseState(), () => {});

    // No React render happens between these: nothing refreshes a "latest
    // state" snapshot for the second and third frame to start from.
    receive(store, chat("bob", "one"));
    receive(store, chat("carol", "two"));
    receive(store, chat("bob", "three"));

    expect(store.get().messages.map((m) => m.message)).toEqual([
      "one",
      "two",
      "three",
    ]);
  });

  it("composes frames that touch different parts of the state", () => {
    const store = createStore<AppState>(baseState(), () => {});

    receive(store, chat("bob", "hello"));
    receive(store, { Error: "that card is not in your hand" });
    receive(store, { Header: { messages: ["maintenance at noon"] } });
    receive(store, { Error: "another problem" });

    const state = store.get();
    expect(state.messages.map((m) => m.message)).toEqual(["hello"]);
    expect(state.errors).toEqual([
      "that card is not in your hand",
      "another problem",
    ]);
    expect(state.headerMessages).toEqual(["maintenance at noon"]);
  });

  it("loses a frame if each one is reduced against the same stale state", () => {
    // The shape of the old bug, kept as a contrast: both frames start from the
    // state as of the last render, and the second overwrites the first.
    const rendered = baseState();
    const first = websocketHandler(rendered, chat("bob", "one"), () => {});
    const second = websocketHandler(rendered, chat("carol", "two"), () => {});
    const merged = { ...rendered, ...first, ...second };
    expect(merged.messages.map((m) => m.message)).toEqual(["two"]);
  });
});

describe("createStore", () => {
  it("applies function updates to the latest state, one after another", () => {
    const store = createStore({ count: 0, label: "a" }, () => {});
    store.update((s) => ({ count: s.count + 1 }));
    store.update((s) => ({ count: s.count + 1 }));
    store.update({ label: "b" });
    expect(store.get()).toEqual({ count: 2, label: "b" });
  });

  it("calls a function update exactly once", () => {
    const store = createStore({ count: 0 }, () => {});
    const update = jest.fn((s: { count: number }) => ({ count: s.count + 1 }));
    store.update(update);
    expect(update).toHaveBeenCalledTimes(1);
  });

  it("returns the new state and reports each change to persist", () => {
    const persist = jest.fn();
    const store = createStore({ count: 0 }, persist);
    const next = store.update({ count: 5 });
    expect(next).toEqual({ count: 5 });
    expect(persist).toHaveBeenCalledWith({ count: 0 }, { count: 5 });
  });
});

describe("the confetti message", () => {
  const result = (confetti: boolean) => ({
    confetti,
    is_defending: true,
    is_landlord: false,
    rank: "A",
    ranks_up: 1,
    won_game: true,
  });
  const finished = (winners: string[]): GameMessage => ({
    Broadcast: {
      message: "The game has finished",
      data: {
        actor: 0,
        actor_name: "alice",
        variant: {
          type: "GameFinished",
          result: {
            ...Object.fromEntries(winners.map((name) => [name, result(true)])),
            zed: result(false),
          },
        },
      },
    },
  });
  const confettiFor = (winners: string[]): string | null => {
    const store = createStore<AppState>(baseState(), () => {});
    receive(store, finished(winners));
    return store.get().confetti;
  };

  it("names the winners as it always has (English)", () => {
    expect(confettiFor(["alice"])).toBe(
      "alice successfully defended on the final level!",
    );
    expect(confettiFor(["alice", "bob"])).toBe(
      "alice and bob successfully defended on the final level!",
    );
    expect(confettiFor(["alice", "bob", "carol"])).toBe(
      "alice, bob and carol successfully defended on the final level!",
    );
  });

  it("shows nothing when nobody defended the final level", () => {
    expect(confettiFor([])).toBeNull();
  });
});
