import {
  createReplyWatchdog,
  REPLY_TIMEOUT_MS,
  SLOW_REPLY_TIMEOUT_MS,
} from "./replyWatchdog";

// A hand-rolled clock: timers fire, in order, as time is advanced.
const makeClock = () => {
  let now = 0;
  let nextId = 1;
  const timers = new Map<number, { at: number; fn: () => void }>();
  return {
    now: () => now,
    setTimeout: (fn: () => void, delay: number): number => {
      const id = nextId++;
      timers.set(id, { at: now + delay, fn });
      return id;
    },
    clearTimeout: (id: number): void => {
      timers.delete(id);
    },
    advanceTo: (target: number): void => {
      for (;;) {
        const due = Array.from(timers.entries())
          .filter(([, timer]) => timer.at <= target)
          .sort((a, b) => a[1].at - b[1].at)[0];
        if (due === undefined) {
          break;
        }
        timers.delete(due[0]);
        now = due[1].at;
        due[1].fn();
      }
      now = target;
    },
  };
};

const setup = () => {
  const clock = makeClock();
  const silences: number[] = [];
  const watchdog = createReplyWatchdog({
    setTimeout: clock.setTimeout,
    clearTimeout: clock.clearTimeout,
    now: clock.now,
    onSilence: () => silences.push(clock.now()),
  });
  return { clock, silences, watchdog };
};

describe("replyWatchdog", () => {
  it("has the timeouts the UI was built around", () => {
    expect(REPLY_TIMEOUT_MS).toBe(5000);
    expect(SLOW_REPLY_TIMEOUT_MS).toBe(15000);
  });

  describe("ordinary requests (unchanged behaviour)", () => {
    it("reports silence 5s after a request that got no reply", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent();
      clock.advanceTo(4999);
      expect(silences).toEqual([]);
      clock.advanceTo(60000);
      expect(silences).toEqual([5000]);
    });

    it("stays quiet when any frame arrives in time", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent();
      clock.advanceTo(3000);
      watchdog.frameReceived();
      clock.advanceTo(60000);
      expect(silences).toEqual([]);
    });

    it("restarts the countdown on each request", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent();
      clock.advanceTo(4000);
      watchdog.requestSent();
      clock.advanceTo(8999);
      expect(silences).toEqual([]);
      clock.advanceTo(9000);
      expect(silences).toEqual([9000]);
    });

    it("reset() cancels a running countdown", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent();
      watchdog.reset();
      clock.advanceTo(60000);
      expect(silences).toEqual([]);
    });
  });

  describe("slow replies (the play suggestion)", () => {
    it("never reports silence for the slow request itself", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent({ slowReply: true });
      clock.advanceTo(60000);
      expect(silences).toEqual([]);
    });

    it("does not fire when another message is sent while the slow reply is pending", () => {
      const { clock, silences, watchdog } = setup();
      // ✨ clicked; the server is busy with it for the next 8 seconds and
      // answers nothing else on this socket until it is done.
      watchdog.requestSent({ slowReply: true });
      clock.advanceTo(1000);
      // The player sends a chat line meanwhile.
      watchdog.requestSent();

      // 5s after the chat line: this is where "reconnecting" used to flash.
      clock.advanceTo(7999);
      expect(silences).toEqual([]);

      // The suggestion arrives, then the reply to the chat line.
      clock.advanceTo(8000);
      watchdog.frameReceived();
      watchdog.slowReplyReceived();
      watchdog.frameReceived();
      clock.advanceTo(60000);
      expect(silences).toEqual([]);
    });

    it("still notices a dead socket, once the slow reply had its time", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent({ slowReply: true });
      clock.advanceTo(1000);
      watchdog.requestSent();
      clock.advanceTo(60000);
      // The slow reply is given until 15s; the usual 5s of silence follow.
      expect(silences).toEqual([SLOW_REPLY_TIMEOUT_MS + REPLY_TIMEOUT_MS]);
    });

    it("is back to 5s once the slow reply has arrived", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent({ slowReply: true });
      clock.advanceTo(3000);
      watchdog.frameReceived();
      watchdog.slowReplyReceived();

      clock.advanceTo(4000);
      watchdog.requestSent();
      clock.advanceTo(60000);
      expect(silences).toEqual([9000]);
    });

    it("is back to 5s once the slow reply's time is up", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent({ slowReply: true });
      clock.advanceTo(SLOW_REPLY_TIMEOUT_MS + 1000);
      watchdog.requestSent();
      clock.advanceTo(60000);
      expect(silences).toEqual([SLOW_REPLY_TIMEOUT_MS + 1000 + 5000]);
    });

    it("leaves the countdown of an EARLIER request running", () => {
      const { clock, silences, watchdog } = setup();
      // The server answers this one before it starts on the suggestion, so its
      // 5 seconds still apply.
      watchdog.requestSent();
      clock.advanceTo(100);
      watchdog.requestSent({ slowReply: true });
      clock.advanceTo(60000);
      expect(silences).toEqual([5000]);
    });

    it("reset() forgets the outstanding slow reply", () => {
      const { clock, silences, watchdog } = setup();
      watchdog.requestSent({ slowReply: true });
      watchdog.reset();
      watchdog.requestSent();
      clock.advanceTo(60000);
      expect(silences).toEqual([5000]);
    });
  });
});
