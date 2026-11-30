import { createSerialQueue } from "./serialQueue";

// A "blob" whose read can be resolved or rejected by hand.
interface FakeBlob {
  name: string;
  read: () => Promise<string>;
  resolve: (value: string) => void;
  reject: (error: unknown) => void;
  reads: number;
}

const blob = (name: string): FakeBlob => {
  let resolve: (value: string) => void = () => {};
  let reject: (error: unknown) => void = () => {};
  const promise = new Promise<string>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  const fake: FakeBlob = {
    name,
    reads: 0,
    read: () => {
      fake.reads += 1;
      return promise;
    },
    resolve,
    reject,
  };
  return fake;
};

const settle = async (): Promise<void> => {
  for (let i = 0; i < 10; i++) {
    await Promise.resolve();
  }
};

const setup = () => {
  const delivered: string[] = [];
  const errors: unknown[] = [];
  const queue = createSerialQueue<FakeBlob, string>(
    (item) => item.read(),
    (error) => errors.push(error),
  );
  const enqueue = (item: FakeBlob): void =>
    queue.enqueue(item, (result) => delivered.push(result));
  return { delivered, errors, enqueue };
};

describe("serialQueue", () => {
  it("delivers results in arrival order, one read at a time", async () => {
    const { delivered, enqueue } = setup();
    const a = blob("a");
    const b = blob("b");
    enqueue(a);
    enqueue(b);

    // `b` is not even read until `a` is done, so it cannot overtake it.
    expect(b.reads).toBe(0);
    b.resolve("B");
    await settle();
    expect(delivered).toEqual([]);

    a.resolve("A");
    await settle();
    expect(delivered).toEqual(["A", "B"]);
  });

  it("skips a frame whose read fails instead of stalling behind it", async () => {
    const { delivered, errors, enqueue } = setup();
    const bad = blob("bad");
    const good = blob("good");
    const later = blob("later");
    enqueue(bad);
    enqueue(good);

    bad.reject(new Error("corrupt"));
    good.resolve("GOOD");
    await settle();

    expect(delivered).toEqual(["GOOD"]);
    expect(errors).toHaveLength(1);

    // And the queue is still alive for frames that arrive afterwards.
    enqueue(later);
    later.resolve("LATER");
    await settle();
    expect(delivered).toEqual(["GOOD", "LATER"]);
  });

  it("survives a read that throws synchronously", async () => {
    const delivered: string[] = [];
    const errors: unknown[] = [];
    const queue = createSerialQueue<string, string>(
      (item) => {
        if (item === "bad") {
          throw new Error("no arrayBuffer()");
        }
        return Promise.resolve(item.toUpperCase());
      },
      (error) => errors.push(error),
    );
    queue.enqueue("bad", (r) => delivered.push(r));
    queue.enqueue("ok", (r) => delivered.push(r));
    await settle();

    expect(delivered).toEqual(["OK"]);
    expect(errors).toHaveLength(1);
  });

  it("survives a handler that throws", async () => {
    const delivered: string[] = [];
    const errors: unknown[] = [];
    const queue = createSerialQueue<string, string>(
      (item) => Promise.resolve(item),
      (error) => errors.push(error),
    );
    queue.enqueue("first", () => {
      throw new Error("handler blew up");
    });
    queue.enqueue("second", (r) => delivered.push(r));
    await settle();

    expect(delivered).toEqual(["second"]);
    expect(errors).toHaveLength(1);
  });
});
