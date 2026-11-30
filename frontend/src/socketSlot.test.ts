import { createSocketSlot, SocketHandlers } from "./socketSlot";

const CONNECTING = 0;
const OPEN = 1;
const CLOSED = 3;

// Just enough of a WebSocket: listeners, a readyState, and a `close` that
// fires the close event (synchronously, which is the harshest ordering for the
// code under test).
class FakeSocket {
  readyState = CONNECTING;
  closeCalls = 0;
  sent: string[] = [];
  private readonly listeners: Record<string, Array<(event: any) => void>> = {};

  addEventListener(type: string, listener: (event: any) => void): void {
    (this.listeners[type] = this.listeners[type] ?? []).push(listener);
  }

  emit(type: string, event: any = {}): void {
    (this.listeners[type] ?? []).forEach((listener) => listener(event));
  }

  connected(): void {
    this.readyState = OPEN;
    this.emit("open");
  }

  // Like the real thing: throws while CONNECTING.
  send(data: string): void {
    if (this.readyState === CONNECTING) {
      throw new Error("InvalidStateError: still in CONNECTING state");
    }
    this.sent.push(data);
  }

  close(): void {
    this.closeCalls += 1;
    if (this.readyState !== CLOSED) {
      this.readyState = CLOSED;
      this.emit("close");
    }
  }
}

const setup = () => {
  const sockets: FakeSocket[] = [];
  const calls: string[] = [];
  const handlers: SocketHandlers<FakeSocket> = {
    open: (socket) => calls.push(`open:${sockets.indexOf(socket)}`),
    close: (socket) => calls.push(`close:${sockets.indexOf(socket)}`),
    message: (socket, event) =>
      calls.push(`message:${sockets.indexOf(socket)}:${event.data}`),
  };
  const slot = createSocketSlot<FakeSocket>();
  // What `connect()` in WebsocketProvider does.
  const connect = (): FakeSocket =>
    slot.open(() => {
      const socket = new FakeSocket();
      sockets.push(socket);
      return socket;
    }, handlers);
  const live = (): FakeSocket[] =>
    sockets.filter((socket) => socket.readyState !== CLOSED);
  return { slot, sockets, calls, connect, live };
};

describe("socketSlot: there is only ever one live socket", () => {
  it("delivers the current socket's events", () => {
    const { calls, connect } = setup();
    const socket = connect();
    socket.connected();
    socket.emit("message", { data: "hello" });
    socket.close();
    expect(calls).toEqual(["open:0", "message:0:hello", "close:0"]);
  });

  it("closes a socket that is still CONNECTING when another is opened", () => {
    const { slot, connect, live } = setup();
    const first = connect();
    expect(first.readyState).toBe(CONNECTING);

    const second = connect();

    expect(first.closeCalls).toBe(1);
    expect(first.readyState).toBe(CLOSED);
    expect(live()).toEqual([second]);
    expect(slot.current()).toBe(second);
  });

  it("closes an OPEN socket when another is opened ('Reconnect now')", () => {
    const { connect, live } = setup();
    const first = connect();
    first.connected();

    const second = connect();

    expect(first.readyState).toBe(CLOSED);
    expect(live()).toEqual([second]);
  });

  it("never lets a superseded socket reach the handlers", () => {
    const { calls, connect } = setup();
    const first = connect();
    first.connected();
    calls.length = 0;

    const second = connect();
    // Superseding closed `first`; its close event must NOT be reported, or the
    // app would show "disconnected" over the healthy new connection.
    expect(calls).toEqual([]);

    // Nor anything else it still emits (a frame in flight, a late open).
    first.emit("message", { data: "stale" });
    first.emit("open");
    first.emit("close");
    expect(calls).toEqual([]);

    second.connected();
    second.emit("message", { data: "fresh" });
    expect(calls).toEqual(["open:1", "message:1:fresh"]);
  });

  it("delivers a broadcast once, however often 'Reconnect now' was pressed", () => {
    const { sockets, calls, connect, live } = setup();
    connect().connected();
    for (let press = 0; press < 4; press++) {
      // Some presses land while the previous attempt is still CONNECTING,
      // others once it is open.
      const socket = connect();
      if (press % 2 === 0) {
        socket.connected();
      }
    }
    sockets[sockets.length - 1].connected();
    calls.length = 0;

    // The server broadcasts a chat line to every socket it still knows about.
    sockets.forEach((socket) => socket.emit("message", { data: "chat line" }));

    expect(live()).toHaveLength(1);
    expect(calls).toEqual([`message:${sockets.length - 1}:chat line`]);
  });

  it("tells a slow message handler that its socket was superseded", () => {
    const sockets: FakeSocket[] = [];
    const stillCurrent: Array<() => boolean> = [];
    const slot = createSocketSlot<FakeSocket>();
    const connect = (): FakeSocket =>
      slot.open(
        () => {
          const socket = new FakeSocket();
          sockets.push(socket);
          return socket;
        },
        {
          open: () => {},
          close: () => {},
          // A binary frame is decoded asynchronously; the handler keeps
          // `isCurrent` to check again when the decode completes.
          message: (_socket, _event, isCurrent) => stillCurrent.push(isCurrent),
        },
      );

    const first = connect();
    first.connected();
    first.emit("message", { data: "binary frame" });
    expect(stillCurrent[0]()).toBe(true);

    connect();
    expect(stillCurrent[0]()).toBe(false);
  });

  it("release() closes and silences the socket", () => {
    const { slot, calls, connect, live } = setup();
    const socket = connect();
    socket.connected();
    calls.length = 0;

    slot.release();

    expect(live()).toEqual([]);
    expect(slot.current()).toBeNull();
    socket.emit("message", { data: "late" });
    expect(calls).toEqual([]);
  });
});

describe("socketSlot.send: only an OPEN socket carries a message", () => {
  it("sends on an open socket and says so", () => {
    const { slot, connect } = setup();
    const socket = connect();
    socket.connected();

    expect(slot.send("hello")).toBe(true);
    expect(socket.sent).toEqual(["hello"]);
  });

  it("neither throws nor sends while the socket is still CONNECTING", () => {
    const { slot, connect } = setup();
    const socket = connect();

    expect(slot.send("too early")).toBe(false);
    expect(socket.sent).toEqual([]);
  });

  it("does not send on a closed socket", () => {
    const { slot, connect } = setup();
    const socket = connect();
    socket.connected();
    socket.close();

    expect(slot.send("too late")).toBe(false);
    expect(socket.sent).toEqual([]);
  });

  it("does not send when there is no socket", () => {
    const { slot } = setup();
    expect(slot.send("nobody home")).toBe(false);
  });

  it("sends on the current socket, never a superseded one", () => {
    const { slot, connect } = setup();
    const first = connect();
    first.connected();
    const second = connect();
    second.connected();

    expect(slot.send("hello")).toBe(true);
    expect(first.sent).toEqual([]);
    expect(second.sent).toEqual(["hello"]);
  });
});
