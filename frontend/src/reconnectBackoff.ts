/*
 * How long to wait before the next automatic reconnect attempt.
 *
 * The wait doubles with every attempt and is only wound back once the
 * connection has proved to be worth something: the server CONFIRMED our seat
 * (the first `State` frame after the handshake), or the user asked to reconnect
 * by hand.
 *
 * A socket merely OPENING proves nothing. A server that accepts the connection
 * and then closes it again (it refuses the handshake, it is restarting, a proxy
 * in front of it is up while it is not) would otherwise be retried every second
 * for as long as the tab stays open.
 */

const BASE_DELAY_MS = 1000;
const MAX_DELAY_MS = 10000;

export interface ReconnectBackoff {
  /** The wait before the next attempt. Each call backs off further. */
  nextDelay: () => number;
  /** The connection proved good (or the user took over): start over. */
  reset: () => void;
}

export const createReconnectBackoff = (): ReconnectBackoff => {
  let attempts = 0;
  return {
    nextDelay: () => {
      const delay = Math.min(BASE_DELAY_MS * 2 ** attempts, MAX_DELAY_MS);
      attempts += 1;
      return delay;
    },
    reset: () => {
      attempts = 0;
    },
  };
};
