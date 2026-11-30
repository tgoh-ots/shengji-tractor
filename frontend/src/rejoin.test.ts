import {
  createJoinTracker,
  RejoinTarget,
  resolveInitialRoomName,
  resolveRejoinTarget,
} from "./rejoin";

const room = "0123456789abcdef"; // 16 chars
const other = "fedcba9876543210";

describe("resolveRejoinTarget (the seat reclaimed on boot)", () => {
  it("is the last confirmed join when there is no hash", () => {
    expect(resolveRejoinTarget("", room, "alice")).toEqual({
      roomName: room,
      name: "alice",
    });
  });

  it("is the last confirmed join when the hash is that same room (reload)", () => {
    expect(resolveRejoinTarget("#" + room, room, "alice")).toEqual({
      roomName: room,
      name: "alice",
    });
  });

  it("is nothing for a link to a room that was never joined", () => {
    // A remembered name plus a room in the URL used to be enough to join it.
    expect(resolveRejoinTarget("#" + other, room, "alice")).toBeNull();
    expect(resolveRejoinTarget("#" + other, null, "alice")).toBeNull();
  });

  it("is nothing without a joined room", () => {
    expect(resolveRejoinTarget("", null, "alice")).toBeNull();
    expect(resolveRejoinTarget("", "short", "alice")).toBeNull();
  });

  it("is nothing without a name", () => {
    expect(resolveRejoinTarget("", room, null)).toBeNull();
    expect(resolveRejoinTarget("", room, "")).toBeNull();
  });

  it("agrees with the room the app starts on", () => {
    const cases: Array<[string, string | null]> = [
      ["", room],
      ["#", room],
      ["#tooShort", room],
      ["#" + room, room],
      ["#" + other, room],
      ["#" + other, null],
      ["", null],
    ];
    cases.forEach(([hash, joinedRoom]) => {
      const target = resolveRejoinTarget(hash, joinedRoom, "alice");
      if (target !== null) {
        expect(target.roomName).toBe(resolveInitialRoomName(hash, joinedRoom));
      }
    });
  });
});

describe("createJoinTracker (what counts as a joined seat)", () => {
  const setup = (initial: RejoinTarget | null = null) => {
    const saved: RejoinTarget[] = [];
    let clears = 0;
    const tracker = createJoinTracker(initial, {
      save: (target) => saved.push(target),
      clear: () => {
        clears += 1;
      },
    });
    return { tracker, saved, clears: () => clears };
  };
  const alice = { roomName: room, name: "alice" };

  it("starts without a seat, and a mere request does not create one", () => {
    const { tracker, saved } = setup();
    expect(tracker.target()).toBeNull();

    // The handshake was sent, but the server has not answered: a reconnect at
    // this point must not replay it.
    tracker.requested(alice);
    expect(tracker.target()).toBeNull();
    expect(saved).toEqual([]);
  });

  it("holds and persists the seat once the server sends game state", () => {
    const { tracker, saved } = setup();
    tracker.requested(alice);

    expect(tracker.stateReceived()).toEqual(alice);

    expect(tracker.target()).toEqual(alice);
    expect(saved).toEqual([alice]);
  });

  it("persists once per join, not on every later state frame", () => {
    const { tracker, saved } = setup();
    tracker.requested(alice);
    tracker.stateReceived();

    expect(tracker.stateReceived()).toBeNull();
    expect(tracker.stateReceived()).toBeNull();

    expect(saved).toEqual([alice]);
  });

  it("does not take a refused join as a seat", () => {
    const { tracker, saved } = setup();
    tracker.requested(alice);

    expect(tracker.errorReceived()).toBe(true);

    expect(tracker.target()).toBeNull();
    expect(saved).toEqual([]);
    // Game state that turns up later is not an answer to that handshake.
    expect(tracker.stateReceived()).toBeNull();
    expect(tracker.target()).toBeNull();
  });

  it("gives up a held seat when re-joining it is refused", () => {
    const { tracker, clears } = setup(alice);
    tracker.requested(alice);

    expect(tracker.errorReceived()).toBe(true);

    expect(tracker.target()).toBeNull();
    expect(clears()).toBe(1);
  });

  it("ignores errors that are not the answer to a handshake", () => {
    const { tracker, clears } = setup();
    tracker.requested(alice);
    tracker.stateReceived();

    // An ordinary rejected action while seated.
    expect(tracker.errorReceived()).toBe(false);

    expect(tracker.target()).toEqual(alice);
    expect(clears()).toBe(0);
  });

  it("drops a pending request when the socket is replaced", () => {
    const { tracker, saved } = setup();
    tracker.requested(alice);
    tracker.socketReset();

    // State arriving on the NEW socket does not confirm the old handshake.
    expect(tracker.stateReceived()).toBeNull();
    expect(tracker.target()).toBeNull();
    expect(saved).toEqual([]);
  });

  it("keeps the seat across a socket replacement, to be replayed", () => {
    const { tracker } = setup();
    tracker.requested(alice);
    tracker.stateReceived();
    tracker.socketReset();
    expect(tracker.target()).toEqual(alice);
  });
});
