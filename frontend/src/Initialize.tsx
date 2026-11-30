import * as React from "react";
import { Tooltip } from "react-tooltip";
import ReactModal from "react-modal";
import { EmojiStyle } from "emoji-picker-react";
import ReadyCheck from "./ReadyCheck";
import LandlordSelector from "./LandlordSelector";
import NumDecksSelector from "./NumDecksSelector";
import KittySizeSelector from "./KittySizeSelector";
import RankSelector from "./RankSelector";
import Kicker from "./Kicker";
import ArrayUtils from "./util/array";
import { RandomizePlayersButton } from "./RandomizePlayersButton";
import {
  CompoundFormats,
  InitializePhase,
  Player,
  PropagatedState,
  Deck,
  TractorRequirements,
} from "./gen-types";
import { WebsocketContext } from "./WebsocketProvider";

import Header from "./Header";
import Players from "./Players";
import AddAIPlayer from "./AddAIPlayer";
import { useTranslation } from "./i18n";
import { GameScoringSettings } from "./ScoringSettings";
import {
  SettingsSection,
  SettingRow,
  SettingSelect,
  SettingInput,
  SettingButton,
} from "./SettingsWidgets";

import type { JSX } from "react";

const Picker = React.lazy(async () => await import("emoji-picker-react"));

interface IDifficultyProps {
  state: InitializePhase;
  setFriendSelectionPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setMultipleJoinPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setAdvancementPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setMaxRank: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setHideLandlordsPoints: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setHidePlayedCards: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setKittyPenalty: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setThrowPenalty: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setPlayTakebackPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setBidTakebackPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
}

const contentStyle: React.CSSProperties = {
  position: "absolute",
  top: "50%",
  left: "50%",
  width: "min(680px, 92vw)",
  transform: "translate(-50%, -50%)",
  padding: "0",
};

interface ISettingsModalProps {
  title: string;
  subtitle?: string;
  isOpen: boolean;
  onClose: () => void;
  children: React.ReactNode;
}

/*
 * Shared themed wrapper around ReactModal for the "advanced settings" groups.
 * Gives every settings modal a consistent header, padding, and Done button.
 */
const SettingsModal = (props: ISettingsModalProps): JSX.Element => {
  const { t } = useTranslation();
  return (
    <ReactModal
      isOpen={props.isOpen}
      onRequestClose={props.onClose}
      shouldCloseOnOverlayClick
      shouldCloseOnEsc
      style={{ content: contentStyle }}
    >
      <div className="flex max-h-[85dvh] flex-col">
        <div className="flex items-start justify-between gap-3 border-b border-[var(--border-subtle)] p-4 sm:p-5">
          <div>
            <h2 className="m-0 text-lg font-bold tracking-tight text-[var(--text-primary)]">
              {props.title}
            </h2>
            {props.subtitle !== undefined ? (
              <p className="m-0 mt-1 text-xs text-[var(--text-secondary)]">
                {props.subtitle}
              </p>
            ) : null}
          </div>
          <button
            type="button"
            aria-label={t("settings.close")}
            className="sj-btn sj-btn-ghost !min-h-[36px] !px-3 !text-[var(--text-primary)]"
            onClick={props.onClose}
          >
            ✕
          </button>
        </div>
        <div className="flex flex-col gap-3 overflow-y-auto p-4 sm:p-5">
          {props.children}
        </div>
        <div className="border-t border-[var(--border-subtle)] p-3 text-right sm:p-4">
          <button
            type="button"
            className="sj-btn sj-btn-primary !min-h-[40px]"
            onClick={props.onClose}
          >
            {t("settings.done")}
          </button>
        </div>
      </div>
    </ReactModal>
  );
};

const DifficultySettings = (props: IDifficultyProps): JSX.Element => {
  const { t } = useTranslation();
  const [modalOpen, setModalOpen] = React.useState<boolean>(false);
  const s = (
    <>
      <SettingRow label={t("settings.friendSelection")}>
        <SettingSelect
          value={props.state.propagated.friend_selection_policy}
          onChange={props.setFriendSelectionPolicy}
        >
          <option value="Unrestricted">
            {t("settings.friendSelection.Unrestricted")}
          </option>
          <option value="TrumpsIncluded">
            {t("settings.friendSelection.TrumpsIncluded")}
          </option>
          <option value="HighestCardNotAllowed">
            {t("settings.friendSelection.HighestCardNotAllowed")}
          </option>
          <option value="PointCardNotAllowed">
            {t("settings.friendSelection.PointCardNotAllowed")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.multipleJoin")}>
        <SettingSelect
          value={props.state.propagated.multiple_join_policy}
          onChange={props.setMultipleJoinPolicy}
        >
          <option value="Unrestricted">
            {t("settings.multipleJoin.Unrestricted")}
          </option>
          <option value="NoDoubleJoin">
            {t("settings.multipleJoin.NoDoubleJoin")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.advancement")}>
        <SettingSelect
          value={props.state.propagated.advancement_policy}
          onChange={props.setAdvancementPolicy}
        >
          <option value="Unrestricted">
            {t("settings.advancement.Unrestricted")}
          </option>
          <option value="FullyUnrestricted">
            {t("settings.advancement.FullyUnrestricted")}
          </option>
          <option value="DefendPoints">
            {t("settings.advancement.DefendPoints")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.maxRank")}>
        <SettingSelect
          value={props.state.propagated.max_rank}
          onChange={props.setMaxRank}
        >
          <option value="NT">{t("settings.maxRank.NT")}</option>
          <option value="A">A</option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.pointVisibility")}>
        <SettingSelect
          value={props.state.propagated.hide_landlord_points ? "hide" : "show"}
          onChange={props.setHideLandlordsPoints}
        >
          <option value="show">{t("settings.pointVisibility.show")}</option>
          <option value="hide">{t("settings.pointVisibility.hide")}</option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.playedCards")}>
        <SettingSelect
          value={props.state.propagated.hide_played_cards ? "hide" : "show"}
          onChange={props.setHidePlayedCards}
        >
          <option value="show">{t("settings.playedCards.show")}</option>
          <option value="hide">{t("settings.playedCards.hide")}</option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.kittyPenalty")}>
        <SettingSelect
          value={props.state.propagated.kitty_penalty}
          onChange={props.setKittyPenalty}
        >
          <option value="Times">{t("settings.kittyPenalty.Times")}</option>
          <option value="Power">{t("settings.kittyPenalty.Power")}</option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.throwPenalty")}>
        <SettingSelect
          value={props.state.propagated.throw_penalty}
          onChange={props.setThrowPenalty}
        >
          <option value="None">{t("settings.throwPenalty.None")}</option>
          <option value="TenPointsPerAttempt">
            {t("settings.throwPenalty.TenPointsPerAttempt")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.playTakeback")}>
        <SettingSelect
          value={props.state.propagated.play_takeback_policy}
          onChange={props.setPlayTakebackPolicy}
        >
          <option value="AllowPlayTakeback">
            {t("settings.playTakeback.AllowPlayTakeback")}
          </option>
          <option value="NoPlayTakeback">
            {t("settings.playTakeback.NoPlayTakeback")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.bidTakeback")}>
        <SettingSelect
          value={props.state.propagated.bid_takeback_policy}
          onChange={props.setBidTakebackPolicy}
        >
          <option value="AllowBidTakeback">
            {t("settings.bidTakeback.AllowBidTakeback")}
          </option>
          <option value="NoBidTakeback">
            {t("settings.bidTakeback.NoBidTakeback")}
          </option>
        </SettingSelect>
      </SettingRow>
    </>
  );

  return (
    <SettingRow
      label={t("settings.difficulty.label")}
      hint={t("settings.difficulty.hint")}
    >
      <SettingButton
        onClick={(evt) => {
          evt.preventDefault();
          setModalOpen(true);
        }}
      >
        {t("settings.open")}
      </SettingButton>
      <SettingsModal
        title={t("settings.difficulty.label")}
        subtitle={t("settings.difficulty.subtitle")}
        isOpen={modalOpen}
        onClose={() => setModalOpen(false)}
      >
        {s}
      </SettingsModal>
    </SettingRow>
  );
};

interface IDeckSettings {
  decks: Deck[];
  setSpecialDecks: (specialDecks: Deck[]) => void;
}

const DeckSettings = (props: IDeckSettings): JSX.Element => {
  const { t } = useTranslation();
  const [modalOpen, setModalOpen] = React.useState<boolean>(false);
  const isNotDefault = (d: Deck): boolean =>
    !(d.min === "2" && !d.exclude_big_joker && !d.exclude_small_joker);
  const onChange = (decks: Deck[]): void => {
    // exclude the decks that are the same as default
    const filtered = decks.filter((d) => isNotDefault(d));
    props.setSpecialDecks(filtered);
  };

  const setDeckAtIndex = (deck: Deck, index: number): void => {
    const newDecks = [...props.decks];
    newDecks[index] = deck;
    onChange(newDecks);
  };
  const numbers = [
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "10",
    "J",
    "Q",
    "K",
    "A",
  ];

  const s = (
    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
      {props.decks.map((d, i) => (
        <div
          key={i}
          className="rounded-[var(--radius-xl)] border border-[var(--border-subtle)] bg-[var(--surface-panel-soft)] p-3"
        >
          <div className="mb-2 flex items-center justify-between">
            <span className="text-sm font-semibold text-[var(--text-primary)]">
              {t("settings.deck.name", { n: i + 1 })}
            </span>
            <span
              className={
                "sj-chip !py-0.5 !text-xs" +
                (isNotDefault(d) ? " sj-chip-accent" : "")
              }
            >
              {isNotDefault(d)
                ? t("settings.deck.modified")
                : t("settings.deck.standard")}
            </span>
          </div>
          <div className="flex flex-col gap-2">
            <label className="flex items-center justify-between gap-2 text-sm text-[var(--text-primary)]">
              <span>{t("settings.deck.includeBigJoker")}</span>
              <input
                type="checkbox"
                className="h-4 w-4 accent-[var(--accent)]"
                checked={!d.exclude_big_joker}
                onChange={(evt) =>
                  setDeckAtIndex(
                    { ...d, exclude_big_joker: !evt.target.checked },
                    i,
                  )
                }
              />
            </label>
            <label className="flex items-center justify-between gap-2 text-sm text-[var(--text-primary)]">
              <span>{t("settings.deck.includeSmallJoker")}</span>
              <input
                type="checkbox"
                className="h-4 w-4 accent-[var(--accent)]"
                checked={!d.exclude_small_joker}
                onChange={(evt) =>
                  setDeckAtIndex(
                    { ...d, exclude_small_joker: !evt.target.checked },
                    i,
                  )
                }
              />
            </label>
            <label className="flex items-center justify-between gap-2 text-sm text-[var(--text-primary)]">
              <span>{t("settings.deck.minCard")}</span>
              <SettingSelect
                className="!min-w-[5rem] sm:!min-w-[5rem]"
                value={d.min}
                onChange={(evt) =>
                  setDeckAtIndex({ ...d, min: evt.target.value }, i)
                }
              >
                {numbers.map((n) => (
                  <option key={n} value={n}>
                    {n}
                  </option>
                ))}
              </SettingSelect>
            </label>
          </div>
        </div>
      ))}
    </div>
  );

  return (
    <SettingRow
      label={t("settings.deckCustomization.label")}
      hint={t("settings.deckCustomization.hint")}
    >
      <SettingButton
        onClick={(evt) => {
          evt.preventDefault();
          setModalOpen(true);
        }}
      >
        {t("settings.open")}
      </SettingButton>
      <SettingsModal
        title={t("settings.deckCustomization.title")}
        subtitle={t("settings.deckCustomization.subtitle")}
        isOpen={modalOpen}
        onClose={() => setModalOpen(false)}
      >
        {s}
      </SettingsModal>
    </SettingRow>
  );
};

interface ITractorRequirementsProps {
  tractorRequirements: TractorRequirements;
  numDecks: number;
  onChange: (requirements: TractorRequirements) => void;
}

const TractorRequirementsE = (
  props: ITractorRequirementsProps,
): JSX.Element => {
  const { t } = useTranslation();
  return (
    <SettingRow label={t("settings.tractorRequirements")}>
      <div className="flex flex-wrap items-center gap-2 text-sm text-[var(--text-primary)]">
        <SettingInput
          type="number"
          className="!w-16"
          onChange={(v) =>
            props.onChange({
              ...props.tractorRequirements,
              min_count: v.target.valueAsNumber,
            })
          }
          value={props.tractorRequirements.min_count}
          min="2"
          max={props.numDecks}
        />
        <span>{t("settings.tractorRequirements.wide")}</span>
        <SettingInput
          type="number"
          className="!w-16"
          onChange={(v) =>
            props.onChange({
              ...props.tractorRequirements,
              min_length: v.target.valueAsNumber,
            })
          }
          value={props.tractorRequirements.min_length}
          min="2"
          max="12"
        />
        <span>{t("settings.tractorRequirements.long")}</span>
      </div>
    </SettingRow>
  );
};

interface IScoringSettings {
  state: InitializePhase;
  decks: Deck[];
}
const ScoringSettings = (props: IScoringSettings): JSX.Element => {
  const { t } = useTranslation();
  const [modalOpen, setModalOpen] = React.useState<boolean>(false);
  return (
    <SettingRow
      label={t("settings.scoring.label")}
      hint={t("settings.scoring.hint")}
    >
      <SettingButton
        onClick={(evt) => {
          evt.preventDefault();
          setModalOpen(true);
        }}
      >
        {t("settings.open")}
      </SettingButton>
      <SettingsModal
        title={t("settings.scoring.label")}
        subtitle={t("settings.scoring.subtitle")}
        isOpen={modalOpen}
        onClose={() => setModalOpen(false)}
      >
        <GameScoringSettings
          params={props.state.propagated.game_scoring_parameters!}
          decks={props.decks}
        />
      </SettingsModal>
    </SettingRow>
  );
};

interface IUncommonSettings {
  state: InitializePhase;
  numDecksEffective: number;
  setBidPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setBidReinforcementPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setJokerBidPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setShouldRevealKittyAtEndOfGame: (
    v: React.ChangeEvent<HTMLSelectElement>,
  ) => void;
  setFirstLandlordSelectionPolicy: (
    v: React.ChangeEvent<HTMLSelectElement>,
  ) => void;
  setGameStartPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setGameShadowingPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setKittyBidPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setJackVariation: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setHideThrowHaltingPlayer: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setTractorRequirements: (v: TractorRequirements) => void;
  setBombPolicy: (v: React.ChangeEvent<HTMLSelectElement>) => void;
  setCompoundFormats: (v: CompoundFormats) => void;
}

const UncommonSettings = (props: IUncommonSettings): JSX.Element => {
  const { t } = useTranslation();
  const [modalOpen, setModalOpen] = React.useState<boolean>(false);
  const s = (
    <>
      <SettingRow label={t("settings.shadowing")}>
        <SettingSelect
          value={props.state.propagated.game_shadowing_policy}
          onChange={props.setGameShadowingPolicy}
        >
          <option value="AllowMultipleSessions">
            {t("settings.shadowing.AllowMultipleSessions")}
          </option>
          <option value="SingleSessionOnly">
            {t("settings.shadowing.SingleSessionOnly")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.gameStart")}>
        <SettingSelect
          value={props.state.propagated.game_start_policy}
          onChange={props.setGameStartPolicy}
        >
          <option value="AllowAnyPlayer">
            {t("settings.gameStart.AllowAnyPlayer")}
          </option>
          <option value="AllowLandlordOnly">
            {t("settings.gameStart.AllowLandlordOnly")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.firstLandlord")}>
        <SettingSelect
          value={props.state.propagated.first_landlord_selection_policy}
          onChange={props.setFirstLandlordSelectionPolicy}
        >
          <option value="ByWinningBid">
            {t("settings.firstLandlord.ByWinningBid")}
          </option>
          <option value="ByFirstBid">
            {t("settings.firstLandlord.ByFirstBid")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.kittyBid")}>
        <SettingSelect
          value={props.state.propagated.kitty_bid_policy}
          onChange={props.setKittyBidPolicy}
        >
          <option value="FirstCard">{t("settings.kittyBid.FirstCard")}</option>
          <option value="FirstCardOfLevelOrHighest">
            {t("settings.kittyBid.FirstCardOfLevelOrHighest")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.bidPolicy")}>
        <SettingSelect
          value={props.state.propagated.bid_policy}
          onChange={props.setBidPolicy}
        >
          <option value="JokerOrHigherSuit">
            {t("settings.bidPolicy.JokerOrHigherSuit")}
          </option>
          <option value="JokerOrGreaterLength">
            {t("settings.bidPolicy.JokerOrGreaterLength")}
          </option>
          <option value="GreaterLength">
            {t("settings.bidPolicy.GreaterLength")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.bidReinforcement")}>
        <SettingSelect
          value={props.state.propagated.bid_reinforcement_policy}
          onChange={props.setBidReinforcementPolicy}
        >
          <option value="ReinforceWhileWinning">
            {t("settings.bidReinforcement.ReinforceWhileWinning")}
          </option>
          <option value="ReinforceWhileEquivalent">
            {t("settings.bidReinforcement.ReinforceWhileEquivalent")}
          </option>
          <option value="OverturnOrReinforceWhileWinning">
            {t("settings.bidReinforcement.OverturnOrReinforceWhileWinning")}
          </option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.jokerBid")}>
        <SettingSelect
          value={props.state.propagated.joker_bid_policy}
          onChange={props.setJokerBidPolicy}
        >
          <option value="BothTwoOrMore">
            {t("settings.jokerBid.BothTwoOrMore")}
          </option>
          <option value="BothNumDecks">
            {t("settings.jokerBid.BothNumDecks")}
          </option>
          <option value="LJNumDecksHJNumDecksLessOne">
            {t("settings.jokerBid.LJNumDecksHJNumDecksLessOne")}
          </option>
          <option value="Disabled">{t("settings.jokerBid.Disabled")}</option>
        </SettingSelect>
      </SettingRow>
      <TractorRequirementsE
        tractorRequirements={props.state.propagated.tractor_requirements!}
        numDecks={props.numDecksEffective}
        onChange={(req) => props.setTractorRequirements(req)}
      />
      {props.numDecksEffective >= 4 && (
        <SettingRow label={t("settings.bombs")} hint={t("settings.bombs.hint")}>
          <SettingSelect
            value={props.state.propagated.bomb_policy ?? "NoBombs"}
            onChange={props.setBombPolicy}
          >
            <option value="NoBombs">{t("settings.disabled")}</option>
            <option value="AllowBombs">{t("settings.bombs.AllowBombs")}</option>
            <option value="AllowBombsSuitFollowing">
              {t("settings.bombs.AllowBombsSuitFollowing")}
            </option>
          </SettingSelect>
        </SettingRow>
      )}
      <SettingRow
        label={t("settings.rainbows")}
        hint={t("settings.rainbows.hint")}
      >
        <SettingSelect
          value={
            props.state.propagated.compound_formats?.rainbows != null
              ? "enabled"
              : "disabled"
          }
          onChange={(evt) => {
            if (evt.target.value === "enabled") {
              props.setCompoundFormats({
                rainbows:
                  props.state.propagated.compound_formats?.rainbows ??
                  (props.state.propagated.num_decks ?? 2) * 2 + 1,
              });
            } else {
              props.setCompoundFormats({ rainbows: null });
            }
          }}
        >
          <option value="disabled">{t("settings.disabled")}</option>
          <option value="enabled">{t("settings.enabled")}</option>
        </SettingSelect>
        {props.state.propagated.compound_formats?.rainbows != null && (
          <label className="flex items-center gap-1.5 text-sm text-[var(--text-secondary)]">
            {t("settings.rainbows.minCards")}
            <SettingInput
              type="number"
              className="!w-16"
              min={4}
              value={props.state.propagated.compound_formats.rainbows}
              onChange={(evt) => {
                const n = parseInt(evt.target.value, 10);
                if (!isNaN(n) && n >= 4) {
                  props.setCompoundFormats({ rainbows: n });
                }
              }}
            />
          </label>
        )}
      </SettingRow>
      <SettingRow label={t("settings.revealKitty")}>
        <SettingSelect
          value={
            props.state.propagated.should_reveal_kitty_at_end_of_game
              ? "show"
              : "hide"
          }
          onChange={props.setShouldRevealKittyAtEndOfGame}
        >
          <option value="hide">{t("settings.revealKitty.hide")}</option>
          <option value="show">{t("settings.revealKitty.show")}</option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.throwHalting")}>
        <SettingSelect
          value={
            props.state.propagated.hide_throw_halting_player ? "hide" : "show"
          }
          onChange={props.setHideThrowHaltingPlayer}
        >
          <option value="hide">{t("settings.throwHalting.hide")}</option>
          <option value="show">{t("settings.throwHalting.show")}</option>
        </SettingSelect>
      </SettingRow>
      <SettingRow label={t("settings.jackVariation")}>
        <SettingSelect
          value={props.state.propagated.jack_variation}
          onChange={props.setJackVariation}
        >
          <option value="SingleJack">
            {t("settings.jackVariation.SingleJack")}
          </option>
          <option value="Disabled">
            {t("settings.jackVariation.Disabled")}
          </option>
        </SettingSelect>
      </SettingRow>
    </>
  );
  return (
    <SettingRow label={t("settings.more.label")} hint={t("settings.more.hint")}>
      <SettingButton
        onClick={(evt) => {
          evt.preventDefault();
          setModalOpen(true);
        }}
      >
        {t("settings.open")}
      </SettingButton>
      <SettingsModal
        title={t("settings.more.label")}
        subtitle={t("settings.more.subtitle")}
        isOpen={modalOpen}
        onClose={() => setModalOpen(false)}
      >
        {s}
      </SettingsModal>
    </SettingRow>
  );
};

interface IProps {
  state: InitializePhase;
  name: string;
}

const Initialize = (props: IProps): JSX.Element => {
  const { send } = React.useContext(WebsocketContext);
  const { t } = useTranslation();
  const [showPicker, setShowPicker] = React.useState<boolean>(false);
  const setGameMode = (evt: React.ChangeEvent<HTMLSelectElement>): void => {
    evt.preventDefault();
    if (evt.target.value === "Tractor") {
      send({ Action: { SetGameMode: "Tractor" } });
    } else {
      send({
        Action: {
          SetGameMode: {
            FindingFriends: {
              num_friends: null,
            },
          },
        },
      });
    }
  };

  const setNumFriends = (evt: React.ChangeEvent<HTMLSelectElement>): void => {
    evt.preventDefault();
    if (evt.target.value === "") {
      send({
        Action: {
          SetGameMode: {
            FindingFriends: {
              num_friends: null,
            },
          },
        },
      });
    } else {
      const num = parseInt(evt.target.value, 10);
      send({
        Action: {
          SetGameMode: {
            FindingFriends: {
              num_friends: num,
            },
          },
        },
      });
    }
  };

  const onSelectString =
    (action: string): ((evt: React.ChangeEvent<HTMLSelectElement>) => void) =>
    (evt: React.ChangeEvent<HTMLSelectElement>): void => {
      evt.preventDefault();
      if (evt.target.value !== "") {
        send({ Action: { [action]: evt.target.value } });
      }
    };

  const onSelectStringDefault =
    (
      action: string,
      defaultValue: null | string,
    ): ((evt: React.ChangeEvent<HTMLSelectElement>) => void) =>
    (evt: React.ChangeEvent<HTMLSelectElement>): void => {
      evt.preventDefault();
      if (evt.target.value !== "") {
        send({ Action: { [action]: evt.target.value } });
      } else {
        send({ Action: { [action]: defaultValue } });
      }
    };

  const setFriendSelectionPolicy = onSelectString("SetFriendSelectionPolicy");
  const setMultipleJoinPolicy = onSelectString("SetMultipleJoinPolicy");
  const setFirstLandlordSelectionPolicy = onSelectString(
    "SetFirstLandlordSelectionPolicy",
  );
  const setBidPolicy = onSelectString("SetBidPolicy");
  const setBidReinforcementPolicy = onSelectString("SetBidReinforcementPolicy");
  const setJokerBidPolicy = onSelectString("SetJokerBidPolicy");
  const setKittyTheftPolicy = onSelectString("SetKittyTheftPolicy");
  const setKittyBidPolicy = onSelectString("SetKittyBidPolicy");
  const setTrickDrawPolicy = onSelectString("SetTrickDrawPolicy");
  const setThrowEvaluationPolicy = onSelectString("SetThrowEvaluationPolicy");
  const setPlayTakebackPolicy = onSelectString("SetPlayTakebackPolicy");
  const setGameShadowingPolicy = onSelectString("SetGameShadowingPolicy");
  const setGameStartPolicy = onSelectString("SetGameStartPolicy");
  const setBidTakebackPolicy = onSelectString("SetBidTakebackPolicy");
  const setGameVisibility = onSelectString("SetGameVisibility");

  const setShouldRevealKittyAtEndOfGame = (
    evt: React.ChangeEvent<HTMLSelectElement>,
  ): void => {
    evt.preventDefault();
    if (evt.target.value !== "") {
      send({
        Action: {
          SetShouldRevealKittyAtEndOfGame: evt.target.value === "show",
        },
      });
    }
  };
  const setHideThrowHaltingPlayer = (
    evt: React.ChangeEvent<HTMLSelectElement>,
  ): void => {
    evt.preventDefault();
    if (evt.target.value !== "") {
      send({
        Action: {
          SetHideThrowHaltingPlayer: evt.target.value === "hide",
        },
      });
    }
  };
  const setJackVariation = (
    evt: React.ChangeEvent<HTMLSelectElement>,
  ): void => {
    evt.preventDefault();
    if (evt.target.value !== "") {
      send({
        Action: {
          SetJackVariation: evt.target.value,
        },
      });
    }
  };
  const setBombPolicy = onSelectString("SetBombPolicy");

  const setKittyPenalty = onSelectStringDefault("SetKittyPenalty", null);
  const setAdvancementPolicy = onSelectStringDefault(
    "SetAdvancementPolicy",
    "Unrestricted",
  );
  const setMaxRank = onSelectStringDefault("SetMaxRank", "NT");
  const setThrowPenalty = onSelectStringDefault("SetThrowPenalty", null);

  const setHideLandlordsPoints = (
    evt: React.ChangeEvent<HTMLSelectElement>,
  ): void => {
    evt.preventDefault();
    send({ Action: { SetHideLandlordsPoints: evt.target.value === "hide" } });
  };

  const setHidePlayedCards = (
    evt: React.ChangeEvent<HTMLSelectElement>,
  ): void => {
    evt.preventDefault();
    send({ Action: { SetHidePlayedCards: evt.target.value === "hide" } });
  };

  const startGame = (evt: React.SyntheticEvent): void => {
    evt.preventDefault();
    send({ Action: "StartGame" });
  };

  const setEmoji = (emoji: string): void => {
    send({
      Action: {
        SetLandlordEmoji: emoji,
      },
    });
  };

  const modeAsString =
    props.state.propagated.game_mode === "Tractor"
      ? "Tractor"
      : "FindingFriends";
  const numFriends =
    props.state.propagated.game_mode === "Tractor" ||
    props.state.propagated.game_mode.FindingFriends.num_friends === null
      ? ""
      : props.state.propagated.game_mode.FindingFriends.num_friends;
  const decksEffective =
    props.state.propagated.num_decks !== undefined &&
    props.state.propagated.num_decks !== null &&
    props.state.propagated.num_decks > 0
      ? props.state.propagated.num_decks
      : Math.max(Math.floor(props.state.propagated.players.length / 2), 1);
  const decks = [...(props.state.propagated.special_decks || [])];
  while (decks.length < decksEffective) {
    decks.push({
      exclude_big_joker: false,
      exclude_small_joker: false,
      min: "2",
    });
  }
  decks.length = decksEffective;

  let currentPlayer = props.state.propagated.players.find(
    (p: Player) => p.name === props.name,
  );
  if (currentPlayer === undefined) {
    currentPlayer = props.state.propagated.observers.find(
      (p) => p.name === props.name,
    );
  }
  if (currentPlayer === undefined) {
    currentPlayer = {
      id: -1,
      name: props.name,
      level: "",
      metalevel: 0,
    };
  }

  const landlordIndex = props.state.propagated.players.findIndex(
    (p: Player) => p.id === props.state.propagated.landlord,
  );
  const saveGameSettings = (evt: React.SyntheticEvent): void => {
    evt.preventDefault();
    localStorage.setItem(
      "gameSettingsInLocalStorage",
      JSON.stringify(props.state.propagated),
    );
  };

  const setGameSettings = (gameSettings: PropagatedState): void => {
    if (gameSettings !== null) {
      let kittySizeSet = false;
      let kittySize = null;
      for (const [key, value] of Object.entries(gameSettings)) {
        switch (key) {
          case "game_mode":
            send({
              Action: {
                SetGameMode: value,
              },
            });
            break;
          case "num_decks":
            send({
              Action: {
                SetNumDecks: value,
              },
            });
            if (kittySizeSet) {
              // reset the size again, as setting deck num resets kitty_size to default
              send({
                Action: {
                  SetKittySize: kittySize,
                },
              });
            }
            break;
          case "special_decks":
            send({
              Action: {
                SetSpecialDecks: value,
              },
            });
            break;
          case "kitty_size":
            send({
              Action: {
                SetKittySize: value,
              },
            });
            kittySizeSet = true;
            kittySize = value;
            break;
          case "friend_selection_policy":
            send({
              Action: {
                SetFriendSelectionPolicy: value,
              },
            });
            break;
          case "multiple_join_policy":
            send({
              Action: {
                SetMultipleJoinPolicy: value,
              },
            });
            break;
          case "first_landlord_selection_policy":
            send({
              Action: {
                SetFirstLandlordSelectionPolicy: value,
              },
            });
            break;
          case "hide_landlord_points":
            send({
              Action: {
                SetHideLandlordsPoints: value,
              },
            });
            break;
          case "hide_played_cards":
            send({ Action: { SetHidePlayedCards: value } });
            break;
          case "advancement_policy":
            send({
              Action: {
                SetAdvancementPolicy: value,
              },
            });
            break;
          case "max_rank":
            send({
              Action: {
                SetMaxRank: value,
              },
            });
            break;
          case "kitty_bid_policy":
            send({
              Action: {
                SetKittyBidPolicy: value,
              },
            });
            break;
          case "kitty_penalty":
            send({
              Action: {
                SetKittyPenalty: value,
              },
            });
            break;
          case "kitty_theft_policy":
            send({
              Action: {
                SetKittyTheftPolicy: value,
              },
            });
            break;
          case "throw_penalty":
            send({
              Action: {
                SetThrowPenalty: value,
              },
            });
            break;
          case "trick_draw_policy":
            send({
              Action: {
                SetTrickDrawPolicy: value,
              },
            });
            break;
          case "throw_evaluation_policy":
            send({
              Action: {
                SetThrowEvaluationPolicy: value,
              },
            });
            break;
          case "landlord_emoji":
            send({
              Action: {
                SetLandlordEmoji: value,
              },
            });
            break;
          case "bid_policy":
            send({
              Action: {
                SetBidPolicy: value,
              },
            });
            break;
          case "bid_reinforcement_policy":
            send({
              Action: {
                SetBidReinforcementPolicy: value,
              },
            });
            break;
          case "joker_bid_policy":
            send({
              Action: {
                SetJokerBidPolicy: value,
              },
            });
            break;
          case "should_reveal_kitty_at_end_of_game":
            send({
              Action: {
                SetShouldRevealKittyAtEndOfGame: value,
              },
            });
            break;
          case "hide_throw_halting_player":
            send({ Action: { SetHideThrowHaltingPlayer: value } });
            break;
          case "jack_variation":
            send({ Action: { SetJackVariation: value } });
            break;
          case "game_scoring_parameters":
            send({
              Action: {
                SetGameScoringParameters: value,
              },
            });
            break;
          case "play_takeback_policy":
            send({
              Action: {
                SetPlayTakebackPolicy: value,
              },
            });
            break;
          case "bid_takeback_policy":
            send({
              Action: {
                SetBidTakebackPolicy: value,
              },
            });
            break;
          case "game_shadowing_policy":
            send({
              Action: {
                SetGameShadowingPolicy: value,
              },
            });
            break;
          case "game_start_policy":
            send({
              Action: {
                SetGameStartPolicy: value,
              },
            });
            break;
          case "tractor_requirements":
            send({
              Action: {
                SetTractorRequirements: value,
              },
            });
            break;
          case "game_visibility":
            send({
              Action: {
                SetGameVisibility: value,
              },
            });
            break;
          case "compound_formats":
            send({
              Action: {
                SetCompoundFormats: value,
              },
            });
            break;
        }
      }
    }
  };

  const loadGameSettings = (evt: React.SyntheticEvent): void => {
    evt.preventDefault();
    const settings = localStorage.getItem("gameSettingsInLocalStorage");
    if (settings !== null) {
      let gameSettings: PropagatedState;
      try {
        gameSettings = JSON.parse(settings);

        const fetchAsync = async (): Promise<void> => {
          const fetchResult = await fetch("default_settings.json");
          const fetchJSON = await fetchResult.json();
          const combined = { ...fetchJSON, ...gameSettings };
          if (
            combined.bonus_level_policy !== undefined &&
            combined.game_scoring_parameters !== undefined &&
            combined.bonus_level_policy !==
              combined.game_scoring_parameters.bonus_level_policy
          ) {
            combined.game_scoring_parameters.bonus_level_policy =
              combined.bonus_level_policy;
          }
          setGameSettings(combined);
        };

        fetchAsync().catch((e) => {
          console.error(e);
          localStorage.setItem(
            "gameSettingsInLocalStorage",
            JSON.stringify(props.state.propagated),
          );
        });
      } catch {
        localStorage.setItem(
          "gameSettingsInLocalStorage",
          JSON.stringify(props.state.propagated),
        );
      }
    }
  };

  const resetGameSettings = (evt: React.SyntheticEvent): void => {
    evt.preventDefault();

    const fetchAsync = async (): Promise<void> => {
      const fetchResult = await fetch("default_settings.json");
      const fetchJSON = await fetchResult.json();
      setGameSettings(fetchJSON);
    };

    fetchAsync().catch((e) => console.error(e));
  };

  return (
    <div>
      <Header
        gameMode={props.state.propagated.game_mode}
        chatLink={props.state.propagated.chat_link}
      />
      <div className="sj-panel mb-4 p-4">
        <Players
          players={props.state.propagated.players}
          observers={props.state.propagated.observers}
          bots={props.state.propagated.bots}
          landlord={props.state.propagated.landlord}
          gameMode={props.state.propagated.game_mode}
          next={null}
          movable={true}
          name={props.name}
        />
        <p className="mt-3 text-sm text-[var(--text-secondary)]">
          {t("lobby.shareLink")}{" "}
          <a
            href={window.location.href}
            target="_blank"
            rel="noreferrer"
            className="text-[var(--accent)] underline"
          >
            <code>{window.location.href}</code>
          </a>
        </p>
      </div>
      <AddAIPlayer />
      <div className="mb-4 flex flex-wrap items-center gap-2">
        {props.state.propagated.players.length >= 4 ? (
          <>
            <button
              className="sj-btn sj-btn-primary"
              disabled={
                props.state.propagated.game_start_policy ===
                  "AllowLandlordOnly" &&
                landlordIndex !== -1 &&
                props.state.propagated.players[landlordIndex].name !==
                  props.name
              }
              onClick={startGame}
            >
              {t("lobby.start")}
            </button>
            <ReadyCheck />
          </>
        ) : (
          <h2 className="m-0 text-lg font-semibold text-[var(--text-on-felt-soft)]">
            {t("lobby.waiting")}
          </h2>
        )}
        <RandomizePlayersButton players={props.state.propagated.players}>
          {t("lobby.randomize")}
        </RandomizePlayersButton>
        <Kicker
          players={props.state.propagated.players}
          onKick={(playerId: number) => send({ Kick: playerId })}
        />
      </div>
      <div className="game-settings">
        <h2 className="mb-3 text-xl font-bold tracking-tight text-[var(--text-on-felt)]">
          {t("settings.title")}
        </h2>

        <SettingsSection
          title={t("settings.section.players.title")}
          subtitle={t("settings.section.players.subtitle")}
        >
          <SettingRow
            label={t("settings.gameMode")}
            htmlFor="game-mode-selector"
          >
            <SettingSelect
              id="game-mode-selector"
              value={modeAsString}
              onChange={setGameMode}
            >
              <option value="Tractor">{t("app.title.tractor")}</option>
              <option value="FindingFriends">
                {t("app.title.findingFriends")}
              </option>
            </SettingSelect>
          </SettingRow>
          {props.state.propagated.game_mode !== "Tractor" ? (
            <SettingRow
              label="Number of friends"
              htmlFor="num-friends-selector"
            >
              <SettingSelect
                id="num-friends-selector"
                value={numFriends}
                onChange={setNumFriends}
              >
                <option value="">default</option>
                {ArrayUtils.range(
                  Math.max(
                    Math.floor(props.state.propagated.players.length / 2) - 1,
                    0,
                  ),
                  (idx) => (
                    <option value={idx + 1} key={idx}>
                      {idx + 1}
                    </option>
                  ),
                )}
              </SettingSelect>
            </SettingRow>
          ) : null}
        </SettingsSection>

        <SettingsSection
          title={t("settings.section.decks.title")}
          subtitle={t("settings.section.decks.subtitle")}
        >
          <NumDecksSelector
            numPlayers={props.state.propagated.players.length}
            numDecks={props.state.propagated.num_decks}
            onChange={(newNumDecks: number | null) =>
              send({ Action: { SetNumDecks: newNumDecks } })
            }
          />
          <DeckSettings
            decks={decks}
            setSpecialDecks={(d) => send({ Action: { SetSpecialDecks: d } })}
          />
          <KittySizeSelector
            numPlayers={props.state.propagated.players.length}
            decks={decks}
            kittySize={props.state.propagated.kitty_size}
            onChange={(newKittySize: number | null) =>
              send({ Action: { SetKittySize: newKittySize } })
            }
          />
          <SettingRow
            label={t("settings.kittyTheft")}
            htmlFor="kitty-theft-selector"
          >
            <SettingSelect
              id="kitty-theft-selector"
              value={props.state.propagated.kitty_theft_policy}
              onChange={setKittyTheftPolicy}
            >
              <option value="AllowKittyTheft">
                {t("settings.kittyTheft.AllowKittyTheft")}
              </option>
              <option value="NoKittyTheft">
                {t("settings.kittyTheft.NoKittyTheft")}
              </option>
            </SettingSelect>
          </SettingRow>
        </SettingsSection>

        <SettingsSection
          title={t("settings.section.gameplay.title")}
          subtitle={t("settings.section.gameplay.subtitle")}
        >
          <SettingRow
            label={t("settings.trickDraw")}
            htmlFor="trick-draw-selector"
          >
            <SettingSelect
              id="trick-draw-selector"
              value={props.state.propagated.trick_draw_policy}
              onChange={setTrickDrawPolicy}
            >
              <option value="NoProtections">
                {t("settings.trickDraw.NoProtections")}
              </option>
              <option value="LongerTuplesProtected">
                {t("settings.trickDraw.LongerTuplesProtected")}
              </option>
              <option value="OnlyDrawTractorOnTractor">
                {t("settings.trickDraw.OnlyDrawTractorOnTractor")}
              </option>
              <option value="LongerTuplesProtectedAndOnlyDrawTractorOnTractor">
                {t(
                  "settings.trickDraw.LongerTuplesProtectedAndOnlyDrawTractorOnTractor",
                )}
              </option>
              <option value="NoFormatBasedDraw">
                {t("settings.trickDraw.NoFormatBasedDraw")}
              </option>
            </SettingSelect>
          </SettingRow>
          <SettingRow
            label={t("settings.throwEvaluation")}
            htmlFor="throw-eval-selector"
          >
            <SettingSelect
              id="throw-eval-selector"
              value={props.state.propagated.throw_evaluation_policy}
              onChange={setThrowEvaluationPolicy}
            >
              <option value="All">{t("settings.throwEvaluation.All")}</option>
              <option value="Highest">
                {t("settings.throwEvaluation.Highest")}
              </option>
              <option value="TrickUnitLength">
                {t("settings.throwEvaluation.TrickUnitLength")}
              </option>
            </SettingSelect>
          </SettingRow>
        </SettingsSection>

        <SettingsSection
          title={t("settings.section.advanced.title")}
          subtitle={t("settings.section.advanced.subtitle")}
        >
          <ScoringSettings state={props.state} decks={decks} />
          <UncommonSettings
            state={props.state}
            numDecksEffective={decksEffective}
            setBidPolicy={setBidPolicy}
            setBidReinforcementPolicy={setBidReinforcementPolicy}
            setJokerBidPolicy={setJokerBidPolicy}
            setShouldRevealKittyAtEndOfGame={setShouldRevealKittyAtEndOfGame}
            setHideThrowHaltingPlayer={setHideThrowHaltingPlayer}
            setFirstLandlordSelectionPolicy={setFirstLandlordSelectionPolicy}
            setGameStartPolicy={setGameStartPolicy}
            setGameShadowingPolicy={setGameShadowingPolicy}
            setKittyBidPolicy={setKittyBidPolicy}
            setJackVariation={setJackVariation}
            setTractorRequirements={(requirements) =>
              send({ Action: { SetTractorRequirements: requirements } })
            }
            setBombPolicy={setBombPolicy}
            setCompoundFormats={(formats) =>
              send({ Action: { SetCompoundFormats: formats } })
            }
          />
          <DifficultySettings
            state={props.state}
            setFriendSelectionPolicy={setFriendSelectionPolicy}
            setMultipleJoinPolicy={setMultipleJoinPolicy}
            setAdvancementPolicy={setAdvancementPolicy}
            setMaxRank={setMaxRank}
            setHideLandlordsPoints={setHideLandlordsPoints}
            setHidePlayedCards={setHidePlayedCards}
            setKittyPenalty={setKittyPenalty}
            setThrowPenalty={setThrowPenalty}
            setPlayTakebackPolicy={setPlayTakebackPolicy}
            setBidTakebackPolicy={setBidTakebackPolicy}
          />
          <SettingRow
            label={t("settings.visibility")}
            hint={t("settings.visibility.hint")}
            htmlFor="visibility-selector"
          >
            <SettingSelect
              id="visibility-selector"
              value={props.state.propagated.game_visibility}
              onChange={setGameVisibility}
            >
              <option value={"Unlisted"}>
                {t("settings.visibility.Unlisted")}
              </option>
              <option value={"Public"}>
                {t("settings.visibility.Public")}
              </option>
            </SettingSelect>
          </SettingRow>
        </SettingsSection>

        <SettingsSection
          title={t("settings.section.continuation.title")}
          subtitle={t("settings.section.continuation.subtitle")}
        >
          <LandlordSelector
            players={props.state.propagated.players}
            landlordId={props.state.propagated.landlord}
            onChange={(newLandlord: number | null) =>
              send({ Action: { SetLandlord: newLandlord } })
            }
          />
          <RankSelector
            rank={currentPlayer.level}
            metaRank={currentPlayer.metalevel}
            onChangeRank={(newRank: string) =>
              send({ Action: { SetRank: newRank } })
            }
            onChangeMetaRank={(newMetaRank: number) =>
              send({ Action: { SetMetaRank: newMetaRank } })
            }
          />
        </SettingsSection>

        <SettingsSection
          title={t("settings.section.misc.title")}
          subtitle={t("settings.section.misc.subtitle")}
        >
          <SettingRow
            label={t("settings.landlordLabel")}
            hint={
              <>
                {t("settings.landlordLabel.currently")}{" "}
                <span className="font-semibold text-[var(--text-primary)]">
                  {props.state.propagated.landlord_emoji !== null &&
                  props.state.propagated.landlord_emoji !== undefined &&
                  props.state.propagated.landlord_emoji !== ""
                    ? props.state.propagated.landlord_emoji
                    : t("play.declarerMark")}
                </span>
              </>
            }
          >
            <SettingButton
              onClick={() => {
                setShowPicker(!showPicker);
              }}
            >
              {showPicker
                ? t("settings.landlordLabel.hide")
                : t("settings.landlordLabel.pick")}
            </SettingButton>
            <SettingButton
              disabled={props.state.propagated.landlord_emoji == null}
              onClick={() => {
                send({ Action: { SetLandlordEmoji: null } });
              }}
            >
              {t("settings.landlordLabel.default")}
            </SettingButton>
          </SettingRow>
          {showPicker ? (
            <React.Suspense fallback={"..."}>
              <Picker
                onEmojiClick={(ecd) => setEmoji(ecd.emoji)}
                emojiStyle={EmojiStyle.NATIVE}
              />
            </React.Suspense>
          ) : null}
          <SettingRow
            label={t("settings.manage")}
            hint={t("settings.manage.hint")}
          >
            <SettingButton
              data-tooltip-id="saveTip"
              data-tooltip-content={t("settings.manage.saveTip")}
              onClick={saveGameSettings}
            >
              {t("settings.manage.save")}
            </SettingButton>
            <Tooltip id="saveTip" place="top" />
            <SettingButton
              data-tooltip-id="loadTip"
              data-tooltip-content={t("settings.manage.loadTip")}
              onClick={loadGameSettings}
            >
              {t("settings.manage.load")}
            </SettingButton>
            <Tooltip id="loadTip" place="top" />
            <SettingButton
              data-tooltip-id="resetTip"
              data-tooltip-content={t("settings.manage.resetTip")}
              data-ti="resetTip"
              onClick={resetGameSettings}
            >
              {t("settings.manage.reset")}
            </SettingButton>
            <Tooltip id="resetTip" place="top" />
          </SettingRow>
        </SettingsSection>
      </div>
    </div>
  );
};

export default Initialize;
