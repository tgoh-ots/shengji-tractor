import * as React from "react";
import { AppStateContext } from "./AppStateProvider";
import websocketHandler from "./websocketHandler";
import { TimerContext } from "./TimerProvider";
import memoize from "./memoize";
import WasmContext from "./WasmContext";
import { isWasmAvailable } from "./detectWasm";
import { GameMessage } from "./gen-types";
import { createSocketSlot } from "./socketSlot";
import { createReplyWatchdog } from "./replyWatchdog";
import {
  RejoinTarget,
  clearRejoinTarget,
  createJoinTracker,
  loadRejoinTarget,
  saveRejoinTarget,
} from "./rejoin";

import type { JSX } from "react";

interface SendOptions {
  /**
   * Skip the 5-second "no reply => we must be disconnected" watchdog for this
   * message. Set it for requests the server may legitimately take longer than
   * that to answer — today only the play suggestion, whose reply waits for a
   * global CPU slot and then runs a full search. Without this, a slow (but
   * perfectly healthy) suggestion makes the whole app flash "reconnecting".
   * Such requests must carry their own timeout for the UI they drive
   * (SLOW_REPLY_TIMEOUT_MS), and the provider must be told what their reply
   * looks like (see `handleMessage`).
   */
  slowReply?: boolean;
}

interface Context {
  send: (value: any, options?: SendOptions) => void;
  /**
   * Ask the server for a seat: sends the JoinRoom handshake. Once the server
   * confirms it, this room + name becomes the seat that is silently re-joined
   * after a drop or a reload.
   */
  join: (roomName: string, name: string) => void;
  reconnectNow: () => void;
}

export const WebsocketContext = React.createContext<Context>({
  send: () => {},
  join: () => {},
  reconnectNow: () => {},
});

interface IProps {
  children: JSX.Element[] | JSX.Element;
}

interface IBlobToArrayBufferQueue {
  enqueue: (blob: Blob, handler: (arr: ArrayBuffer) => void) => void;
}

const getFileReader: () => IBlobToArrayBufferQueue = memoize(() => {
  const queue: Array<{ blob: Blob; handler: (arr: ArrayBuffer) => void }> = [];
  const fr = new FileReader();
  fr.onload = () => {
    const next = queue.shift();
    if (next !== undefined) {
      next.handler(fr.result as ArrayBuffer);
      if (queue.length > 0) {
        fr.readAsArrayBuffer(queue[0].blob);
      }
    }
  };
  return {
    enqueue: (blob: Blob, handler: (arr: ArrayBuffer) => void) => {
      queue.push({ blob, handler });
      if (
        queue.length > 0 &&
        (fr.readyState === FileReader.EMPTY ||
          fr.readyState === FileReader.DONE)
      ) {
        fr.readAsArrayBuffer(queue[0].blob);
      }
    },
  };
});

const getBlobArrayBuffer: () => IBlobToArrayBufferQueue = memoize(() => {
  const queue: Array<{ blob: Blob; handler: (arr: ArrayBuffer) => void }> = [];
  const inflight: number[] = [];
  const onload = (arr: ArrayBuffer): void => {
    const next = queue.shift();
    if (next !== undefined) {
      inflight.shift();
      next.handler(arr);
      if (queue.length > 0) {
        inflight.push(0);
        queue[0].blob.arrayBuffer().then(onload, (err) => console.log(err));
      }
    }
  };
  return {
    enqueue: (blob: Blob, handler: (arr: ArrayBuffer) => void) => {
      queue.push({ blob, handler });
      if (inflight.length === 0 && queue.length > 0) {
        inflight.push(0);
        blob.arrayBuffer().then(onload, (err) => console.log(err));
      }
    },
  };
});

const joinRoomMessage = (target: RejoinTarget): string =>
  JSON.stringify({
    room_name: target.roomName,
    name: target.name,
    disable_compression: !isWasmAvailable(),
  });

const WebsocketProvider: React.FunctionComponent<
  React.PropsWithChildren<IProps>
> = (props: IProps) => {
  const { state, updateState } = React.useContext(AppStateContext);
  const { decodeWireFormat } = React.useContext(WasmContext);
  const { setTimeout, clearTimeout } = React.useContext(TimerContext);

  // Auto-reconnect bookkeeping. On an unexpected drop while seated in a room we
  // recreate the socket (exponential backoff) and replay the JoinRoom handshake
  // to reclaim the same seat. A `Kicked` message or a deliberate leave suppress
  // reconnection.
  const deliberateCloseRef = React.useRef<boolean>(false);
  const reconnectAttemptsRef = React.useRef<number>(0);
  const reconnectTimerRef = React.useRef<number | null>(null);
  const connectRef = React.useRef<() => void>(() => {});

  // Because state/updateState are passed in and change every time something
  // happens, we need to maintain a reference to these props to prevent stale
  // closures which may happen if state/updateState is changed between when an
  // event listener is registered and when it fires.
  // https://reactjs.org/docs/hooks-faq.html#why-am-i-seeing-stale-props-or-state-inside-my-function
  //
  // NOTE: `stateRef` is only as fresh as the last render. Never derive an
  // update from it; pass `updateState` a function instead (see the message
  // handler below).
  const stateRef = React.useRef(state);
  const updateStateRef = React.useRef(updateState);
  const setTimeoutRef = React.useRef(setTimeout);
  const clearTimeoutRef = React.useRef(clearTimeout);

  React.useEffect(() => {
    stateRef.current = state;
    updateStateRef.current = updateState;
  }, [state, updateState]);

  React.useEffect(() => {
    setTimeoutRef.current = setTimeout;
    clearTimeoutRef.current = clearTimeout;
  }, [setTimeout, clearTimeout]);

  // THE socket. Opening a new one closes and silences the previous one, so
  // there is never more than one live connection (see socketSlot.ts).
  const [slot] = React.useState(() => createSocketSlot<WebSocket>());

  // We expect a response back from the server within 5 seconds of a request.
  // Otherwise, we should assume we have lost our websocket connection (see
  // replyWatchdog.ts for how slow replies are accommodated).
  const [watchdog] = React.useState(() =>
    createReplyWatchdog({
      setTimeout: (fn, delay) => setTimeoutRef.current(fn, delay),
      clearTimeout: (id) => clearTimeoutRef.current(id),
      now: () => Date.now(),
      onSilence: () => updateStateRef.current({ connected: false }),
    }),
  );

  // The seat (room + name) the server has confirmed for us, which is what gets
  // re-joined on a fresh socket (see rejoin.ts).
  const [joins] = React.useState(() =>
    createJoinTracker(loadRejoinTarget(), {
      save: saveRejoinTarget,
      clear: clearRejoinTarget,
    }),
  );

  React.useEffect(() => {
    const computeUri = (): string => {
      // Resolution order for the game WebSocket host:
      //   1. window._WEBSOCKET_HOST  — injected at runtime by the backend's
      //      /runtime.js (set from the WEBSOCKET_HOST env var). Present for the
      //      single-service deploy.
      //   2. process.env.WEBSOCKET_HOST — baked into the bundle at build time via
      //      webpack DefinePlugin. Used by a standalone frontend (e.g. Vercel).
      //   3. same-origin — the original default.
      const runtimeWebsocketHost = (window as any)._WEBSOCKET_HOST;
      const bakedWebsocketHost = process.env.WEBSOCKET_HOST;
      return runtimeWebsocketHost !== undefined && runtimeWebsocketHost !== null
        ? runtimeWebsocketHost
        : bakedWebsocketHost !== undefined &&
            bakedWebsocketHost !== null &&
            bakedWebsocketHost !== ""
          ? bakedWebsocketHost
          : (location.protocol === "https:" ? "wss://" : "ws://") +
            location.host +
            location.pathname +
            (location.pathname.endsWith("/") ? "api" : "/api");
    };

    // Only ever called for the CURRENT socket's close (a superseded socket is
    // silenced), so there is no newer connection to pile on to.
    const scheduleReconnect = (): void => {
      // Only auto-reconnect after an UNEXPECTED drop while seated in a room.
      if (deliberateCloseRef.current) {
        return;
      }
      if (stateRef.current.roomName.length !== 16) {
        return;
      }
      if (reconnectTimerRef.current !== null) {
        return;
      }
      updateStateRef.current({ reconnecting: true });
      const attempt = reconnectAttemptsRef.current;
      const delay = Math.min(1000 * 2 ** attempt, 10000);
      reconnectAttemptsRef.current = attempt + 1;
      reconnectTimerRef.current = window.setTimeout(() => {
        reconnectTimerRef.current = null;
        connectRef.current();
      }, delay);
    };

    // A decoded frame from the current socket.
    const handleMessage = (ws: WebSocket, message: GameMessage): void => {
      if (message && typeof message === "object" && "Kicked" in message) {
        deliberateCloseRef.current = true;
        ws.close();
        return;
      }
      if ("PlaySuggestion" in message) {
        // The one `slowReply` request there is today has been answered.
        watchdog.slowReplyReceived();
      }
      // Game state only goes to a seated player, so the first `State` after a
      // handshake confirms the join; an `Error` instead means it was refused.
      const joined = "State" in message ? joins.stateReceived() : null;
      const refused = "Error" in message && joins.errorReceived();
      // A FUNCTION update: frames can arrive back to back, before React has
      // rendered the previous one, and each must build on the one before it
      // (e.g. two chat lines must both end up in `messages`).
      updateStateRef.current((current) => ({
        connected: true,
        everConnected: true,
        reconnecting: false,
        ...websocketHandler(current, message, (msg) => {
          ws.send(JSON.stringify(msg));
        }),
        // What we are seated as is what the server confirmed, not whatever the
        // form fields hold by now.
        ...(joined !== null
          ? { roomName: joined.roomName, name: joined.name }
          : null),
        // No seat: drop any game we were showing, which lands on the join form.
        ...(refused ? { gameState: null } : null),
      }));
    };

    const connect = (): void => {
      // Whatever the previous socket was still waiting for died with it.
      watchdog.reset();
      joins.socketReset();

      slot.open(() => new WebSocket(computeUri()), {
        open: (ws) => {
          reconnectAttemptsRef.current = 0;
          updateStateRef.current({
            connected: true,
            everConnected: true,
            reconnecting: false,
          });
          // Auto-replay the JoinRoom handshake whenever we hold a seat. This
          // covers BOTH:
          //   * a reconnect after an unexpected drop (the JoinRoom form isn't
          //     mounted, so it can't send the handshake itself), and
          //   * a fresh page load / tab restore of a room we had joined — we
          //     silently reclaim the same seat by name instead of dumping the
          //     player back on the JoinRoom screen.
          // The server treats a rejoin under an existing name as idempotent (see
          // shengji_handler::register_user), so this is safe even if we're the
          // first to (re)create the room. Without a seat (nothing joined yet: a
          // room that was only generated, typed or linked to, a name still
          // being typed) we skip this and let the JoinRoom form drive the first
          // handshake.
          const target = joins.target();
          if (target !== null) {
            joins.requested(target);
            ws.send(joinRoomMessage(target));
          }
        },

        close: () => {
          watchdog.reset();
          updateStateRef.current({ connected: false });
          scheduleReconnect();
        },

        message: (ws, event: MessageEvent, isCurrent) => {
          watchdog.frameReceived();

          // Check if the message is text (uncompressed JSON) or binary (compressed)
          if (typeof event.data === "string") {
            // Plain text JSON message (uncompressed)
            try {
              handleMessage(ws, JSON.parse(event.data));
            } catch (e) {
              console.error("Failed to parse JSON message:", e);
            }
          } else {
            // Binary message (compressed)
            const f = (buf: ArrayBuffer): void => {
              // Decoding is asynchronous: the socket may have been superseded
              // since the frame arrived, and a dead socket's frames must not
              // touch the state.
              if (!isCurrent()) {
                return;
              }
              // Mirror the text branch's error handling: decodeWireFormat
              // (zstd decompress + JSON.parse) can throw on a corrupt frame, and
              // an uncaught throw here escapes the queue callback and can stall
              // the message pump for queued frames.
              try {
                handleMessage(
                  ws,
                  decodeWireFormat(new Uint8Array(buf)) as GameMessage,
                );
              } catch (e) {
                console.error("Failed to decode binary message:", e);
              }
            };

            if (event.data.arrayBuffer !== undefined) {
              const b2a = getBlobArrayBuffer();
              b2a.enqueue(event.data, f);
            } else {
              const frs = getFileReader();
              frs.enqueue(event.data, f);
            }
          }
        },
      });
    };

    connectRef.current = connect;
    connect();

    return () => {
      watchdog.reset();
      if (reconnectTimerRef.current !== null) {
        window.clearTimeout(reconnectTimerRef.current);
        reconnectTimerRef.current = null;
      }
      // Don't leave a live socket (and its handlers) behind.
      slot.release();
    };
  }, []);

  const send = (value: any, options?: SendOptions): void => {
    watchdog.requestSent(options);
    slot.current()?.send(JSON.stringify(value));
  };

  const join = (roomName: string, name: string): void => {
    const target = { roomName, name };
    joins.requested(target);
    watchdog.requestSent();
    slot.current()?.send(joinRoomMessage(target));
  };

  // Manual "Reconnect now" — reset backoff and reconnect immediately, replaying
  // the JoinRoom handshake. Used by the disconnected/reconnecting UI. Safe to
  // press at any time, any number of times: `connect` replaces the socket it
  // finds (still CONNECTING, or open but presumed dead) instead of adding one.
  const reconnectNow = (): void => {
    deliberateCloseRef.current = false;
    reconnectAttemptsRef.current = 0;
    if (reconnectTimerRef.current !== null) {
      window.clearTimeout(reconnectTimerRef.current);
      reconnectTimerRef.current = null;
    }
    updateStateRef.current({ reconnecting: true });
    connectRef.current();
  };

  // TODO(read this from consumers instead of globals)
  (window as any).send = send;

  return (
    <WebsocketContext.Provider value={{ send, join, reconnectNow }}>
      {props.children}
    </WebsocketContext.Provider>
  );
};

export default WebsocketProvider;
