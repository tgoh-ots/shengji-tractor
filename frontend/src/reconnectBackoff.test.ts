import { createReconnectBackoff } from "./reconnectBackoff";

const delays = (
  backoff: ReturnType<typeof createReconnectBackoff>,
  count: number,
): number[] => Array.from({ length: count }, () => backoff.nextDelay());

describe("reconnectBackoff", () => {
  it("doubles from one second up to a ten second cap", () => {
    expect(delays(createReconnectBackoff(), 7)).toEqual([
      1000, 2000, 4000, 8000, 10000, 10000, 10000,
    ]);
  });

  it("keeps backing off across attempts that are never confirmed", () => {
    // A server that accepts the socket and closes it again: every attempt
    // "connects", none is confirmed, so nothing resets the wait in between.
    const backoff = createReconnectBackoff();
    const waits: number[] = [];
    for (let attempt = 0; attempt < 6; attempt++) {
      waits.push(backoff.nextDelay());
      // ...socket opens, server closes it, no join confirmed...
    }
    expect(waits).toEqual([1000, 2000, 4000, 8000, 10000, 10000]);
  });

  it("starts over once the connection is confirmed good", () => {
    const backoff = createReconnectBackoff();
    delays(backoff, 4);

    backoff.reset();

    expect(delays(backoff, 2)).toEqual([1000, 2000]);
  });
});
