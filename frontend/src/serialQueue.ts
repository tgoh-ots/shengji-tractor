/*
 * Reads items one at a time, in the order they were enqueued, and hands each
 * result to its handler.
 *
 * Websocket frames arrive as Blobs that have to be read asynchronously, and
 * they must be applied in arrival order, hence one read at a time. A read that
 * FAILS (or a handler that throws) is reported and skipped: one bad frame must
 * not leave every later frame stuck behind it.
 */

export interface SerialQueue<T, R> {
  enqueue: (item: T, handler: (result: R) => void) => void;
}

export const createSerialQueue = <T, R>(
  read: (item: T) => Promise<R>,
  onError: (error: unknown) => void,
): SerialQueue<T, R> => {
  const queue: Array<{ item: T; handler: (result: R) => void }> = [];
  let busy = false;

  const pump = (): void => {
    if (busy) {
      return;
    }
    const next = queue.shift();
    if (next === undefined) {
      return;
    }
    busy = true;
    let reading: Promise<R>;
    try {
      reading = read(next.item);
    } catch (error) {
      reading = Promise.reject(error);
    }
    reading
      .then(next.handler)
      .catch(onError)
      .then(() => {
        busy = false;
        pump();
      });
  };

  return {
    enqueue: (item, handler) => {
      queue.push({ item, handler });
      pump();
    },
  };
};
