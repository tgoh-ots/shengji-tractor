import * as React from "react";
import gameStatistics, { GameStatistics } from "./state/GameStatistics";
import settings, { Settings } from "./state/Settings";
import { GameState } from "./gen-types";
import { Message } from "./ChatMessage";
import {
  State,
  StateUpdate,
  combineState,
  createStore,
  noPersistence,
} from "./State";
import { numberLocalStorageState } from "./localStorageState";
import { loadInitialRoomName, loadStoredName } from "./rejoin";

import type { JSX } from "react";

/**
 * The server's reply to a "suggest a play" (✨) request: the cards the
 * Grandmaster policy advises for THIS player, computed from their own
 * redacted view. `cards` is empty when no advice was available.
 *
 * `id` is a monotonic counter so that two consecutive, identical suggestions
 * still read as distinct events. Like `confetti`, this is transient: the play UI
 * consumes it and clears it back to `null`.
 */
export interface PlaySuggestion {
  cards: string[];
  id: number;
}

export interface AppState {
  settings: Settings;
  gameStatistics: GameStatistics;
  connected: boolean;
  everConnected: boolean;
  reconnecting: boolean;
  roomName: string;
  name: string;
  gameState: GameState | null;
  headerMessages: string[];
  errors: string[];
  messages: Message[];
  confetti: string | null;
  playSuggestion: PlaySuggestion | null;
  changeLogLastViewed: number;
}

// The room and name fields start out as whatever lets a returning player carry
// on: the room from the URL hash (a shared "…/#<roomid>" link, or the room we
// were in before a reload), else the room of the seat we hold; and the name we
// last joined under. See rejoin.ts.
//
// Neither field is persisted from here. They are edited freely on the join form
// (generated, typed, picked from the public list), and persisting those edits
// used to turn a room that was never joined, and a half-typed name, into the
// seat the app silently re-joins on the next connect. The seat is persisted by
// the WebsocketProvider, once the server has confirmed the join.
const appState: State<AppState> = combineState({
  settings,
  gameStatistics,
  connected: noPersistence(() => false),
  everConnected: noPersistence(() => false),
  reconnecting: noPersistence(() => false),
  roomName: noPersistence(loadInitialRoomName),
  name: noPersistence(loadStoredName),
  changeLogLastViewed: numberLocalStorageState("change_log_last_viewed"),
  gameState: noPersistence<GameState | null>(() => null),
  headerMessages: noPersistence<string[]>(() => []),
  errors: noPersistence<string[]>(() => []),
  messages: noPersistence<Message[]>(() => []),
  confetti: noPersistence<string | null>(() => null),
  playSuggestion: noPersistence<PlaySuggestion | null>(() => null),
});

interface Context {
  state: AppState;
  /**
   * Pass the fields to change, or a function deriving them from the current
   * state. Use the function form whenever the change depends on what is already
   * there (appending to a list, ...): it is applied against the latest state,
   * even if React has not rendered the previous update yet.
   */
  updateState: (update: StateUpdate<AppState>) => void;
}

export const AppStateContext = React.createContext<Context>({
  state: appState.loadDefault(),
  updateState: () => {},
});

export const SettingsContext = React.createContext<Settings>(
  appState.loadDefault().settings,
);

export const AppStateConsumer = AppStateContext.Consumer;

interface IProps {
  children: React.ReactNode;
}
const AppStateProvider = (props: IProps): JSX.Element => {
  // The store is the source of truth; React's `state` is a copy of it for
  // rendering. Updates are applied to the store synchronously, so consecutive
  // updates compose even when several land before React renders (see
  // `createStore`).
  const [store] = React.useState(() =>
    createStore<AppState>(appState.loadDefault(), appState.persist),
  );
  const [state, setState] = React.useState<AppState>(() => store.get());
  const updateState = (update: StateUpdate<AppState>): void => {
    setState(store.update(update));
  };

  // If we recovered the room from localStorage (no hash was present on boot),
  // mirror it back into the URL hash so the address bar stays shareable and a
  // later `goHome()` (which clears the hash + reloads) behaves consistently.
  React.useEffect(() => {
    if (
      state.roomName.length === 16 &&
      window.location.hash.slice(1, 17) !== state.roomName
    ) {
      window.location.hash = state.roomName;
    }
    // Only on mount: subsequent room changes already sync the hash at their call
    // site (Root's setRoomName / ResetButton), and we don't want to fight a
    // deliberate hash clear.
  }, []);
  return (
    <AppStateContext.Provider value={{ state, updateState }}>
      <SettingsContext.Provider value={state.settings}>
        {props.children}
      </SettingsContext.Provider>
    </AppStateContext.Provider>
  );
};
export default AppStateProvider;
