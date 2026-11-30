import * as React from "react";
import { WebsocketContext } from "./WebsocketProvider";
import { GameState } from "./gen-types";
import { useTranslation } from "./i18n";

import type { JSX } from "react";

interface IProps {
  state: GameState;
  name: string;
}

const ResetButton = (props: IProps): JSX.Element => {
  const { send } = React.useContext(WebsocketContext);
  const { t } = useTranslation();

  let requester: string | undefined = undefined;
  if ("Draw" in props.state) {
    const state = props.state.Draw;
    requester = state.propagated.players.find(
      (player) => player.id === state.player_requested_reset,
    )?.name;
  } else if ("Exchange" in props.state) {
    const state = props.state.Exchange;
    requester = state.propagated.players.find(
      (player) => player.id === state.player_requested_reset,
    )?.name;
  } else if ("Play" in props.state) {
    const state = props.state.Play;
    requester = state.propagated.players.find(
      (player) => player.id === state.player_requested_reset,
    )?.name;
  }

  if (requester == null) {
    return (
      <div className="reset-block">
        <a
          href={window.location.href}
          onClick={(evt) => {
            evt.preventDefault();
            send({ Action: "ResetGame" });
          }}
          title={t("reset.requestTitle")}
        >
          {t("reset.request")}
        </a>
      </div>
    );
  } else if (requester === props.name) {
    return (
      <div className="reset-block">
        <p>{t("reset.waiting")}</p>
        <a
          href={window.location.href}
          onClick={(evt) => {
            evt.preventDefault();
            send({ Action: "CancelResetGame" });
          }}
          title={t("reset.continueTitle")}
        >
          {t("reset.cancel")}
        </a>
      </div>
    );
  } else {
    return (
      <div className="reset-block">
        <p>{t("reset.wants", { name: requester })}</p>
        <a
          href={window.location.href}
          onClick={() => {
            send({ Action: "ResetGame" });
          }}
          title={t("reset.acceptTitle")}
          style={{
            marginRight: "8px",
          }}
        >
          {t("reset.accept")}
        </a>
        <a
          href={window.location.href}
          onClick={(evt) => {
            evt.preventDefault();
            send({ Action: "CancelResetGame" });
          }}
          title={t("reset.continueTitle")}
        >
          {t("reset.cancel")}
        </a>
      </div>
    );
  }
};

export default ResetButton;
