import ObjectUtils from "./util/object";

export interface State<T> {
  loadDefault: () => T;
  persist: (before: T, after: T) => void;
}

export const noPersistence = <T>(loadDefault: () => T): State<T> => {
  return {
    loadDefault,
    persist: () => {},
  };
};

/**
 * A state change: either the fields to overwrite, or a function that derives
 * them from the CURRENT state.
 */
export type StateUpdate<S> = Partial<S> | ((current: S) => Partial<S>);

export interface Store<S> {
  get: () => S;
  /** Applies `update` and returns the resulting state. */
  update: (update: StateUpdate<S>) => S;
}

/**
 * Holds the authoritative copy of a state object and applies updates to it
 * SYNCHRONOUSLY, so an update that is derived from the current state always
 * sees the effect of the update before it.
 *
 * React's render state can't be that copy: it only changes once React gets
 * round to rendering, so several updates made in one tick (websocket frames
 * arriving back to back) would each be derived from the same stale state and
 * overwrite one another.
 *
 * A function update is called exactly once, at the time of the call (not during
 * a React render), so it may have side effects.
 */
export const createStore = <S extends object>(
  initial: S,
  persist: (before: S, after: S) => void,
): Store<S> => {
  let current = initial;
  return {
    get: () => current,
    update: (update: StateUpdate<S>): S => {
      const before = current;
      const changes = typeof update === "function" ? update(before) : update;
      current = { ...before, ...changes };
      persist(before, current);
      return current;
    },
  };
};

export const combineState = <S extends object>(object: {
  [K in keyof S]: State<S[K]>;
}): State<S> => {
  return {
    loadDefault: (): any =>
      ObjectUtils.mapValues(object, (p: State<any>): any => p.loadDefault()),
    persist: (before: any, after: any) => {
      Object.keys(after).forEach((k: string): any => {
        if (before[k] !== after[k]) {
          object[k as keyof S].persist(before[k], after[k]);
        }
      });
    },
  };
};
