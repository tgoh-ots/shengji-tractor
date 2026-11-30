import * as React from "react";
import { WebsocketContext } from "./WebsocketProvider";
import { useTranslation } from "./i18n";

import type { JSX } from "react";

const ReadyCheck = (): JSX.Element => {
  const { send } = React.useContext(WebsocketContext);
  const { t } = useTranslation();

  return (
    <button
      type="button"
      className="sj-btn"
      onClick={() =>
        confirm(t("lobby.readyCheck.confirm")) && send("ReadyCheck")
      }
    >
      {t("lobby.readyCheck")}
    </button>
  );
};

export default ReadyCheck;
