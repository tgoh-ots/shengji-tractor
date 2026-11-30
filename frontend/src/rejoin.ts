/*
 * Which seat (room + player name) this browser may silently reclaim.
 *
 * The server re-seats a player by name, so replaying the JoinRoom handshake on
 * a fresh socket (after a drop, a reload, a restored tab) puts a player straight
 * back in their seat. That is only right for a seat the player really holds:
 * the room and name of a join the server CONFIRMED. A room that was merely
 * generated, typed, or opened from a link, and a name that is still being
 * typed, pre-fill the join form and nothing more.
 */

export interface RejoinTarget {
  roomName: string;
  name: string;
}

/** Matches the server's ROOM_NAME_BYTES. */
const ROOM_NAME_LENGTH = 16;

// The room of the seat we hold. A NEW key: the old "room_name" key was written
// on every change of the room field (generated, typed, clicked), so its values
// say nothing about whether that room was ever joined.
const JOINED_ROOM_KEY = "joined_room";
const LEGACY_ROOM_KEY = "room_name";
// The name of the seat we hold; it also pre-fills the join form.
const NAME_KEY = "name";

const isRoomName = (value: unknown): value is string =>
  typeof value === "string" && value.length === ROOM_NAME_LENGTH;

const roomFromHash = (hash: string): string | null => {
  // Strip the leading '#', cap at the room-name length.
  const fromHash = hash.slice(1, ROOM_NAME_LENGTH + 1);
  return isRoomName(fromHash) ? fromHash : null;
};

/**
 * The room the app starts on. The URL hash wins (a shared "…/#<room>" link, or
 * the room we were in before a reload); without one we fall back to the room of
 * the seat we hold. Anything else is empty, which lands on the join form.
 */
export const resolveInitialRoomName = (
  hash: string,
  joinedRoom: unknown,
): string => roomFromHash(hash) ?? (isRoomName(joinedRoom) ? joinedRoom : "");

/**
 * The seat to reclaim on boot, if any: the last confirmed join, unless the URL
 * points at a different room (a link to a room we never joined is an
 * invitation, not a seat).
 */
export const resolveRejoinTarget = (
  hash: string,
  joinedRoom: unknown,
  joinedName: unknown,
): RejoinTarget | null => {
  if (!isRoomName(joinedRoom)) {
    return null;
  }
  if (typeof joinedName !== "string" || joinedName.length === 0) {
    return null;
  }
  const hashRoom = roomFromHash(hash);
  if (hashRoom !== null && hashRoom !== joinedRoom) {
    return null;
  }
  return { roomName: joinedRoom, name: joinedName };
};

const readStorage = (key: string): string | null => {
  try {
    return window.localStorage.getItem(key);
  } catch {
    // Storage disabled / private mode: behave as if nothing was stored.
    return null;
  }
};

export const loadInitialRoomName = (): string =>
  resolveInitialRoomName(window.location.hash, readStorage(JOINED_ROOM_KEY));

export const loadStoredName = (): string => readStorage(NAME_KEY) ?? "";

export const loadRejoinTarget = (): RejoinTarget | null =>
  resolveRejoinTarget(
    window.location.hash,
    readStorage(JOINED_ROOM_KEY),
    readStorage(NAME_KEY),
  );

export const saveRejoinTarget = (target: RejoinTarget): void => {
  try {
    window.localStorage.setItem(JOINED_ROOM_KEY, target.roomName);
    window.localStorage.setItem(NAME_KEY, target.name);
  } catch {
    // Ignore storage failures; we just won't auto-rejoin after a reload.
  }
};

/** Forgets the seat (the name stays, as a convenience for the join form). */
export const clearRejoinTarget = (): void => {
  try {
    window.localStorage.removeItem(JOINED_ROOM_KEY);
    window.localStorage.removeItem(LEGACY_ROOM_KEY);
  } catch {
    // Ignore storage failures.
  }
};

interface RejoinStorage {
  save: (target: RejoinTarget) => void;
  clear: () => void;
}

export interface JoinTracker {
  /** The seat we hold, i.e. the handshake to replay on a fresh socket. */
  target: () => RejoinTarget | null;
  /** A JoinRoom handshake was sent on the current socket. */
  requested: (target: RejoinTarget) => void;
  /** The socket was replaced: whatever handshake was pending died with it. */
  socketReset: () => void;
  /**
   * A `State` frame arrived. The server only sends game state to a seated
   * player, so the first one after a handshake confirms the join: remember and
   * persist it. Returns the seat that was just confirmed, else null.
   */
  stateReceived: () => RejoinTarget | null;
  /**
   * An `Error` frame arrived. Before any game state, that is the server
   * refusing the handshake (room full, reserved name, ...). If it was the seat
   * we hold that got refused, there is no seat to reclaim any more: forget it
   * rather than replaying a handshake that can only fail again. Returns whether
   * a pending join was refused.
   */
  errorReceived: () => boolean;
}

export const createJoinTracker = (
  initial: RejoinTarget | null,
  storage: RejoinStorage,
): JoinTracker => {
  let joined = initial;
  let pending: RejoinTarget | null = null;
  return {
    target: () => joined,
    requested: (target) => {
      pending = target;
    },
    socketReset: () => {
      pending = null;
    },
    stateReceived: () => {
      if (pending === null) {
        return null;
      }
      joined = pending;
      pending = null;
      storage.save(joined);
      return joined;
    },
    errorReceived: () => {
      if (pending === null) {
        return false;
      }
      if (
        joined !== null &&
        joined.roomName === pending.roomName &&
        joined.name === pending.name
      ) {
        joined = null;
        storage.clear();
      }
      pending = null;
      return true;
    },
  };
};
