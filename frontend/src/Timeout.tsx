import * as React from "react";
import { TimerContext } from "./TimerProvider";

interface Props {
  timeout: number;
  callback: () => void;
  /**
   * The thing the timer is counting down on (the errors shown, the confetti
   * message, ...). The countdown restarts when THIS changes, and only then.
   */
  resetKey?: unknown;
}

const Timeout = (props: Props): null => {
  const { setTimeout, clearTimeout } = React.useContext(TimerContext);

  // Callers pass a fresh closure on every render; keep the latest one without
  // letting it restart the countdown.
  const callbackRef = React.useRef(props.callback);
  React.useEffect(() => {
    callbackRef.current = props.callback;
  });

  // Deliberately NOT keyed on every render: the parents re-render on every
  // incoming frame, and a countdown that restarts each time never finishes
  // while frames arrive more often than `timeout`.
  React.useEffect(() => {
    const timeout = setTimeout(() => callbackRef.current(), props.timeout);
    return () => clearTimeout(timeout);
  }, [props.timeout, props.resetKey]);

  return null;
};

export default Timeout;
