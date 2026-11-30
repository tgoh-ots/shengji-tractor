import * as React from "react";
import { Player } from "./gen-types";
import { useTranslation } from "./i18n";

import type { JSX } from "react";

interface IProps {
  onKick: (playerId: number) => void;
  players: Player[];
}
const Kicker = (props: IProps): JSX.Element => {
  const { t } = useTranslation();
  const [selection, setSelection] = React.useState<number | null>(null);

  const handleChange = (e: React.ChangeEvent<HTMLSelectElement>): void => {
    setSelection(e.target.value === "" ? null : parseInt(e.target.value, 10));
  };

  return (
    <label className="kicker flex items-center gap-2 text-sm text-[var(--text-on-felt-soft)]">
      <span>{t("lobby.kick.label")}</span>
      <select
        className="sj-input !min-h-[40px] !py-1"
        value={selection === null ? "" : selection}
        onChange={handleChange}
        aria-label={t("lobby.kick.label")}
      >
        <option value="" />
        {props.players.map((player) => (
          <option value={player.id} key={player.id}>
            {player.name}
          </option>
        ))}
      </select>
      <button
        type="button"
        className="sj-btn !min-h-[40px] !px-3 !py-1 !text-sm"
        onClick={() => {
          // Compare against null, not truthiness: player id 0 (the room's
          // first player) is a valid selection.
          if (selection !== null) {
            props.onKick(selection);
          }
        }}
        disabled={selection === null}
      >
        {t("lobby.kick")}
      </button>
    </label>
  );
};

export default Kicker;
