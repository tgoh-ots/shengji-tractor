import * as React from "react";
import {
  Settings,
  ISuitOverrides,
  DEFAULT_POINT_CARD_ICON,
  DEFAULT_TRUMP_CARD_ICON,
} from "./state/Settings";
import { CompactPicker } from "react-color";
import {
  SettingsSection,
  SettingRow,
  SettingButton,
  SettingToggleRow,
} from "./SettingsWidgets";
import { useTranslation } from "./i18n";

import type { JSX } from "react";

const Picker = React.lazy(async () => await import("emoji-picker-react"));

interface IProps {
  settings: Settings;
  onChangeSettings: (settings: Settings) => void;
}

const SettingsPane = (props: IProps): JSX.Element => {
  const { settings } = props;
  const { t } = useTranslation();
  const toggle = (partialSettings: Partial<Settings>) => (): void => {
    props.onChangeSettings({ ...props.settings, ...partialSettings });
  };

  const [link, setLink] = React.useState<string>("");

  const setChatLink = (event: React.SyntheticEvent): void => {
    event.preventDefault();
    if (link.length > 0) {
      (window as any).send({ Action: { SetChatLink: link } });
    } else {
      (window as any).send({ Action: { SetChatLink: null } });
    }
    setLink("");
  };

  return (
    <div className="settings">
      <SettingsSection
        title={t("prefs.appearance")}
        subtitle={t("prefs.appearance.subtitle")}
      >
        <SettingToggleRow
          name="four-color-mode"
          label={t("toolbar.fourColor")}
          hint={t("prefs.fourColor.hint")}
          checked={settings.fourColor}
          onChange={toggle({ fourColor: !settings.fourColor })}
        />
        <SettingToggleRow
          name="svg-cards"
          label={t("prefs.svgCards")}
          checked={settings.svgCards}
          onChange={toggle({ svgCards: !settings.svgCards })}
        />
        <SettingToggleRow
          name="show-card-labels"
          label={t("prefs.showCardLabels")}
          checked={settings.showCardLabels}
          onChange={toggle({ showCardLabels: !settings.showCardLabels })}
        />
        <SettingRow
          label={t("prefs.pointCardIcon")}
          hint={t("prefs.pointCardIcon.hint")}
        >
          <EmojiPicker
            value={settings.pointCardIcon}
            setEmoji={(emoji) => toggle({ pointCardIcon: emoji })()}
            setDefault={toggle({ pointCardIcon: DEFAULT_POINT_CARD_ICON })}
          />
        </SettingRow>
        <SettingRow label={t("prefs.trumpCardIcon")}>
          <EmojiPicker
            value={settings.trumpCardIcon}
            setEmoji={(emoji) => toggle({ trumpCardIcon: emoji })()}
            setDefault={toggle({ trumpCardIcon: DEFAULT_TRUMP_CARD_ICON })}
          />
        </SettingRow>
        <SettingRow
          label={t("prefs.suitColors")}
          hint={t("prefs.suitColors.hint")}
        >
          {settings.svgCards ? (
            <span className="text-sm text-[var(--text-secondary)]">
              {t("prefs.suitColors.disabled")}
            </span>
          ) : (
            <SuitOverrides
              suitColors={settings.suitColorOverrides}
              setSuitColors={(newOverrides: ISuitOverrides) =>
                props.onChangeSettings({
                  ...props.settings,
                  suitColorOverrides: newOverrides,
                })
              }
            />
          )}
        </SettingRow>
        <SettingToggleRow
          name="disable-suit-highlights"
          label={t("prefs.disableSuitHighlights")}
          checked={settings.disableSuitHighlights}
          onChange={toggle({
            disableSuitHighlights: !settings.disableSuitHighlights,
          })}
        />
      </SettingsSection>

      <SettingsSection
        title={t("prefs.layout")}
        subtitle={t("prefs.layout.subtitle")}
      >
        <SettingToggleRow
          name="reverse-card-order"
          label={t("prefs.reverseCardOrder")}
          checked={settings.reverseCardOrder}
          onChange={toggle({ reverseCardOrder: !settings.reverseCardOrder })}
        />
        <SettingToggleRow
          name="separate-cards-by-suit"
          label={t("prefs.separateBySuit")}
          checked={settings.separateCardsBySuit}
          onChange={toggle({
            separateCardsBySuit: !settings.separateCardsBySuit,
          })}
        />
        <SettingToggleRow
          name="show-trick-in-player-order"
          label={t("prefs.trickInPlayerOrder")}
          checked={settings.showTrickInPlayerOrder}
          onChange={toggle({
            showTrickInPlayerOrder: !settings.showTrickInPlayerOrder,
          })}
        />
        <SettingToggleRow
          name="show-points-above-game"
          label={t("prefs.pointsAbove")}
          hint={t("prefs.pointsAbove.hint")}
          checked={settings.showPointsAboveGame}
          onChange={toggle({
            showPointsAboveGame: !settings.showPointsAboveGame,
          })}
        />
        <SettingToggleRow
          name="hide-chat-box"
          label={t("prefs.hideChat")}
          checked={settings.hideChatBox}
          onChange={toggle({ hideChatBox: !settings.hideChatBox })}
        />
      </SettingsSection>

      <SettingsSection
        title={t("prefs.gameplay")}
        subtitle={t("prefs.gameplay.subtitle")}
      >
        <SettingToggleRow
          name="show-last-trick"
          label={t("prefs.showLastTrick")}
          checked={settings.showLastTrick}
          onChange={toggle({ showLastTrick: !settings.showLastTrick })}
        />
        <SettingToggleRow
          name="unset-auto-play-when-winner-changes"
          label={t("prefs.unsetAutoplay")}
          checked={settings.unsetAutoPlayWhenWinnerChanges}
          onChange={toggle({
            unsetAutoPlayWhenWinnerChanges:
              !settings.unsetAutoPlayWhenWinnerChanges,
          })}
        />
        <SettingToggleRow
          name="beep-on-turn"
          label={t("prefs.beepOnTurn")}
          checked={settings.beepOnTurn}
          onChange={toggle({ beepOnTurn: !settings.beepOnTurn })}
        />
        <SettingToggleRow
          name="play-sound-when-drawing-card"
          label={t("prefs.drawSound")}
          checked={settings.playDrawCardSound}
          onChange={toggle({
            playDrawCardSound: !settings.playDrawCardSound,
          })}
        />
        <SettingRow label={t("prefs.autodrawSpeed")}>
          <select
            className="sj-input !min-h-[40px] w-full !py-1 sm:w-auto sm:min-w-[10rem]"
            value={
              settings.autodrawSpeedMs !== null ? settings.autodrawSpeedMs : ""
            }
            onChange={(e) =>
              toggle({ autodrawSpeedMs: parseInt(e.target.value) })()
            }
          >
            <option value="250">{t("prefs.autodrawSpeed.default")}</option>
            <option value="500">{t("prefs.autodrawSpeed.slow")}</option>
            <option value="10">{t("prefs.autodrawSpeed.fast")}</option>
          </select>
        </SettingRow>
      </SettingsSection>

      <SettingsSection
        title={t("prefs.advanced")}
        subtitle={t("prefs.advanced.subtitle")}
      >
        <SettingToggleRow
          name="show-player-name"
          label={t("prefs.showPlayerName")}
          checked={settings.showPlayerName}
          onChange={toggle({ showPlayerName: !settings.showPlayerName })}
        />
        <SettingToggleRow
          name="show-debug-info"
          label={t("prefs.showDebug")}
          checked={settings.showDebugInfo}
          onChange={toggle({ showDebugInfo: !settings.showDebugInfo })}
        />
        <SettingRow
          label={t("prefs.voiceLink")}
          hint={t("prefs.voiceLink.hint")}
        >
          <input
            type="text"
            className="sj-input !min-h-[40px] w-full !py-1 sm:w-[14rem]"
            value={link}
            onChange={(evt) => {
              evt.preventDefault();
              setLink(evt.target.value);
            }}
            placeholder={t("prefs.voiceLink.placeholder")}
          />
          <SettingButton onClick={setChatLink}>
            {t("prefs.voiceLink.set")}
          </SettingButton>
        </SettingRow>
      </SettingsSection>
    </div>
  );
};

const SuitOverrides = (props: {
  suitColors: ISuitOverrides;
  setSuitColors: (overrides: ISuitOverrides) => void;
}): JSX.Element => {
  const { t } = useTranslation();
  const suits: Array<keyof ISuitOverrides> = ["♢", "♡", "♤", "♧", "🃟", "🃏"];
  const labels = [
    "♦",
    "♥",
    "♠",
    "♣",
    t("prefs.suitColors.littleJoker"),
    t("prefs.suitColors.bigJoker"),
  ];
  return (
    <div className="flex flex-wrap items-center gap-2">
      {suits.map((suit, idx) => (
        <SuitColorPicker
          key={suit}
          suit={suit}
          label={labels[idx]}
          suitColor={props.suitColors[suit]}
          setSuitColor={(color: string) => {
            const n = { ...props.suitColors };
            n[suit] = color;
            props.setSuitColors(n);
          }}
        />
      ))}
      <SettingButton
        onClick={(evt) => {
          evt.preventDefault();
          props.setSuitColors({});
        }}
      >
        {t("prefs.reset")}
      </SettingButton>
    </div>
  );
};

const SuitColorPicker = (props: {
  suit: string;
  label: string;
  suitColor?: string;
  setSuitColor: (color: string) => void;
}): JSX.Element => {
  const [showPicker, setShowPicker] = React.useState<boolean>(false);
  return (
    <>
      <span
        className={props.suit}
        style={{
          color: props.suitColor,
          cursor: "pointer",
          fontWeight: 700,
          fontSize: "1.1rem",
          minWidth: "1.4rem",
          textAlign: "center",
        }}
        onClick={() => setShowPicker(true)}
      >
        {props.label}
      </span>
      {showPicker ? (
        <div style={{ position: "absolute", zIndex: 10 }}>
          <div
            style={{ position: "fixed", top: 0, left: 0, right: 0, bottom: 0 }}
            onClick={() => setShowPicker(false)}
          />
          <CompactPicker
            color={props.suitColor}
            onChangeComplete={(c: any) => props.setSuitColor(c.hex)}
          />
        </div>
      ) : null}
    </>
  );
};

const EmojiPicker = (props: {
  value: string;
  setEmoji: (emoji: string) => void;
  setDefault: () => void;
}): JSX.Element => {
  const [showPicker, setShowPicker] = React.useState<boolean>(false);
  const { t } = useTranslation();
  return (
    <div className="flex flex-wrap items-center gap-2">
      {props.value !== "" && (
        <span className="text-lg leading-none">{props.value}</span>
      )}
      <SettingButton onClick={() => setShowPicker(!showPicker)}>
        {showPicker ? t("prefs.icon.hide") : t("prefs.icon.pick")}
      </SettingButton>
      <SettingButton onClick={props.setDefault}>
        {t("prefs.icon.default")}
      </SettingButton>
      {props.value !== "" && (
        <SettingButton onClick={() => props.setEmoji("")}>
          {t("prefs.icon.none")}
        </SettingButton>
      )}
      {showPicker && (
        <div className="w-full">
          <React.Suspense fallback={"…"}>
            <Picker
              onEmojiClick={(emoji) => {
                props.setEmoji(emoji.emoji);
              }}
            />
          </React.Suspense>
        </div>
      )}
    </div>
  );
};

export default SettingsPane;
