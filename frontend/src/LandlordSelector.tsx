import * as React from "react";
import { Player } from "./gen-types";
import { SettingRow, SettingSelect } from "./SettingsWidgets";
import { useTranslation } from "./i18n";

import type { JSX } from "react";

interface IProps {
  landlordId: number | null | undefined;
  onChange: (newLandlord: number | null | undefined) => void;
  players: Player[];
}
const LandlordSelector = (props: IProps): JSX.Element => {
  const { t } = useTranslation();
  const handleChange = (e: React.ChangeEvent<HTMLSelectElement>): void => {
    if (e.target.value === "") {
      props.onChange(null);
    } else {
      props.onChange(parseInt(e.target.value, 10));
    }
  };

  return (
    <SettingRow label={t("settings.landlord")} htmlFor="landlord-selector">
      <SettingSelect
        id="landlord-selector"
        value={props.landlordId === null ? "" : props.landlordId}
        onChange={handleChange}
      >
        <option value="">{t("settings.landlord.byBid")}</option>
        {props.players.map((player: Player) => (
          <option value={player.id} key={player.id}>
            {player.name}
          </option>
        ))}
      </SettingSelect>
    </SettingRow>
  );
};

export default LandlordSelector;
