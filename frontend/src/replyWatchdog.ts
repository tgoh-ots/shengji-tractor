/*
 * The "no reply => we must be disconnected" watchdog.
 *
 * Every request gets some frame back from the server, so after sending one we
 * expect to hear something within REPLY_TIMEOUT_MS; silence beyond that is
 * treated as a lost connection.
 *
 * One kind of request is legitimately slow: the play suggestion (✨), whose
 * reply waits for a global CPU slot and then runs a full search. It is sent as
 * `slowReply` and does not arm the watchdog. But the server works through one
 * socket's messages IN ORDER, so anything sent while that slow reply is still
 * outstanding (a chat line, the play itself) is not answered until the slow one
 * has been. Holding those requests to the plain timeout would declare a
 * perfectly healthy connection lost, so while a slow reply is outstanding the
 * watchdog allows for it as well.
 */

/** Silence after an ordinary request that means the socket is dead. */
export const REPLY_TIMEOUT_MS = 5000;

/**
 * How long a `slowReply` request is given. The sender must give up on its own
 * UI after the same time (SuggestPlayButton does), which is why it is exported.
 */
export const SLOW_REPLY_TIMEOUT_MS = 15000;

interface Deps {
  setTimeout: (fn: () => void, delay: number) => number;
  clearTimeout: (id: number) => void;
  now: () => number;
  /** No frame arrived in time: assume the connection is gone. */
  onSilence: () => void;
}

export interface ReplyWatchdog {
  /** A request was sent to the server. */
  requestSent: (options?: { slowReply?: boolean }) => void;
  /** A frame arrived (any frame): the socket is alive. */
  frameReceived: () => void;
  /** The answer to the outstanding `slowReply` request arrived. */
  slowReplyReceived: () => void;
  /** The socket was replaced or torn down: nothing is outstanding any more. */
  reset: () => void;
}

export const createReplyWatchdog = (deps: Deps): ReplyWatchdog => {
  let timer: number | null = null;
  // When the outstanding slow reply stops being waited for; null if none is.
  let slowReplyDeadline: number | null = null;

  const disarm = (): void => {
    if (timer !== null) {
      deps.clearTimeout(timer);
      timer = null;
    }
  };

  return {
    requestSent: (options) => {
      if (options?.slowReply === true) {
        // A slow answer is not evidence of a dead socket, so this request does
        // not start a countdown of its own. A countdown already running for an
        // EARLIER request is left alone: the server answers that one first.
        slowReplyDeadline = deps.now() + SLOW_REPLY_TIMEOUT_MS;
        return;
      }
      disarm();
      const slowReplyAllowance =
        slowReplyDeadline === null
          ? 0
          : Math.max(0, slowReplyDeadline - deps.now());
      const id = deps.setTimeout(() => {
        if (timer === id) {
          timer = null;
          deps.onSilence();
        }
      }, slowReplyAllowance + REPLY_TIMEOUT_MS);
      timer = id;
    },
    frameReceived: disarm,
    slowReplyReceived: () => {
      slowReplyDeadline = null;
    },
    reset: () => {
      disarm();
      slowReplyDeadline = null;
    },
  };
};
