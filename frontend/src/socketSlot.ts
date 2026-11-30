/*
 * Owns THE live socket.
 *
 * The app talks to the server over exactly one WebSocket, but more than one
 * thing can ask for a new one: the reconnect timer, the "Reconnect now" button
 * (also while a previous attempt is still CONNECTING, or while a socket the
 * watchdog gave up on is in fact still open). If each request just opened
 * another socket, the old ones stayed alive with their handlers attached: every
 * broadcast arrived once per socket (duplicated chat lines), and a stale
 * socket's `close` flipped the app to "disconnected" over a healthy connection.
 *
 * So opening a socket here SUPERSEDES the previous one: it is closed, and from
 * that moment none of its events reach the handlers.
 */

export interface SocketLike {
  readyState: number;
  send: (data: string) => void;
  close: () => void;
  addEventListener: (type: string, listener: (event: any) => void) => void;
}

export interface SocketHandlers<S> {
  open: (socket: S) => void;
  close: (socket: S) => void;
  /**
   * `isCurrent` lets a handler that finishes its work later (decoding a binary
   * frame is asynchronous) check that the socket was not superseded meanwhile.
   */
  message: (socket: S, event: any, isCurrent: () => boolean) => void;
}

export interface SocketSlot<S> {
  current: () => S | null;
  /**
   * Closes and silences the current socket (if any), then creates the next one
   * and wires `handlers` to it.
   */
  open: (create: () => S, handlers: SocketHandlers<S>) => S;
  /**
   * Sends on the current socket if it is OPEN, and says whether it did. A
   * message is NOT sent (and nothing is thrown) while the socket is still
   * connecting, once it is closing or closed, or when there is none.
   */
  send: (data: string) => boolean;
  /** Closes and silences the current socket, leaving the slot empty. */
  release: () => void;
}

/** `WebSocket.OPEN`. */
const OPEN = 1;

export const createSocketSlot = <S extends SocketLike>(): SocketSlot<S> => {
  let current: S | null = null;

  const release = (): void => {
    const superseded = current;
    // Clear the slot BEFORE closing, so the close event this triggers is
    // already ignored.
    current = null;
    if (superseded !== null) {
      superseded.close();
    }
  };

  return {
    current: () => current,
    open: (create, handlers) => {
      release();
      const socket = create();
      current = socket;
      const isCurrent = (): boolean => current === socket;
      socket.addEventListener("open", () => {
        if (isCurrent()) {
          handlers.open(socket);
        }
      });
      socket.addEventListener("close", () => {
        if (isCurrent()) {
          handlers.close(socket);
        }
      });
      socket.addEventListener("message", (event: any) => {
        if (isCurrent()) {
          handlers.message(socket, event, isCurrent);
        }
      });
      return socket;
    },
    send: (data) => {
      // `WebSocket.send` throws while CONNECTING and silently discards once
      // CLOSING/CLOSED; neither is a message the server will answer.
      if (current === null || current.readyState !== OPEN) {
        return false;
      }
      current.send(data);
      return true;
    },
    release,
  };
};
