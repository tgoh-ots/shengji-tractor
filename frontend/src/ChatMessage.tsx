import * as React from "react";
import InlineCard from "./InlineCard";
import classNames from "classnames";
import ArrayUtil from "./util/array";
import { BroadcastMessage } from "./gen-types";
import { TranslateFn, useTranslation } from "./i18n";

import type { JSX } from "react";

export interface Message {
  from: string;
  message: string;
  data?: BroadcastMessage;
  from_game?: boolean;
}

const renderMessage = (message: Message, t: TranslateFn): JSX.Element => {
  const variant = message.data?.variant;
  switch (variant?.type) {
    case "MadeBid":
      return (
        <span>
          {message.data?.actor_name} {t("chat.bid")}{" "}
          {ArrayUtil.range(variant.count, (i) => (
            <InlineCard card={variant.card} key={i} />
          ))}
        </span>
      );
    case "PlayedCards":
      return (
        <span>
          {message.data?.actor_name} {t("chat.played")}{" "}
          {variant.cards.map((card, i) => (
            <InlineCard card={card} key={i} />
          ))}
        </span>
      );
    case "EndOfGameKittyReveal":
      return (
        <span>
          {variant.cards.map((card, i) => (
            <InlineCard card={card} key={i} />
          ))}{" "}
          {t("chat.inKitty")}
        </span>
      );
    case "GameScoringParametersChanged":
      return renderScoringMessage(message, t);
    case "BotChat":
      // Render as if the bot typed it: "<bot name>: <text>".
      return (
        <span>
          {variant.from}: {variant.text}
        </span>
      );
    default:
      return <span>{message.message}</span>;
  }
};

const renderScoringMessage = (
  message: Message,
  t: TranslateFn,
): JSX.Element => {
  const changes = [];
  const variant = message.data?.variant;
  if (variant?.type === "GameScoringParametersChanged") {
    if (
      variant.old_parameters.step_size_per_deck !==
      variant.parameters.step_size_per_deck
    ) {
      changes.push(
        <span key={changes.length}>
          {t("chat.scoring.stepSize", {
            n: variant.parameters.step_size_per_deck,
          })}
        </span>,
      );
    }
    if (
      variant.old_parameters.deadzone_size !== variant.parameters.deadzone_size
    ) {
      changes.push(
        <span key={changes.length}>
          {t("chat.scoring.deadzone", {
            n: variant.parameters.deadzone_size,
          })}{" "}
        </span>,
      );
    }
    if (
      variant.old_parameters.num_steps_to_non_landlord_turnover !==
      variant.parameters.num_steps_to_non_landlord_turnover
    ) {
      changes.push(
        <span key={changes.length}>
          {t("chat.scoring.turnover", {
            n: variant.parameters.num_steps_to_non_landlord_turnover,
          })}{" "}
        </span>,
      );
    }
    for (const k in variant.parameters.step_adjustments) {
      const adj = variant.parameters.step_adjustments[k];
      if (adj !== variant.old_parameters.step_adjustments[k]) {
        changes.push(
          <span key={changes.length}>
            {t("chat.scoring.adjustmentSet", { decks: k, value: adj })}{" "}
          </span>,
        );
      }
    }
    for (const k in variant.old_parameters.step_adjustments) {
      const adj = variant.parameters.step_adjustments[k];
      if (adj === undefined || adj === null || adj === 0) {
        changes.push(
          <span key={changes.length}>
            {t("chat.scoring.adjustmentRemoved", { decks: k })}{" "}
          </span>,
        );
      }
    }
    if (
      variant.old_parameters.bonus_level_policy !==
      variant.parameters.bonus_level_policy
    ) {
      if (
        variant.parameters.bonus_level_policy ===
        "BonusLevelForSmallerLandlordTeam"
      ) {
        changes.push(
          <span key={changes.length}>small-team bonus enabled</span>,
        );
      } else {
        changes.push(
          <span key={changes.length}>small-team bonus disabled</span>,
        );
      }
    }
    return (
      <span>
        {message.data?.actor_name} {t("chat.scoring.updated")} {changes}
      </span>
    );
  } else {
    return <></>;
  }
};

interface IProps {
  message: Message;
}
const ChatMessage = (props: IProps): JSX.Element => {
  const { message } = props;
  const { t } = useTranslation();
  return (
    <>
      {message.data?.variant.type === "StartingGame" ? (
        <p
          className={classNames("message", {
            "game-message": message.from_game,
          })}
        >
          🚜 🚜 🚜 🚜 🚜 🚜 🚜 🚜 🚜 🚜 🚜 🚜
        </p>
      ) : null}
      <p
        className={classNames("message", { "game-message": message.from_game })}
      >
        {/* BotChat already renders "<bot name>: <text>" itself, so don't
            prepend the broadcast "GAME: " prefix in that case. */}
        {"from" in message && message.data?.variant.type !== "BotChat" && (
          <span>
            {message.from_game ? t("chat.gameSender") : message.from}:{" "}
          </span>
        )}
        {renderMessage(message, t)}
      </p>
    </>
  );
};

export default ChatMessage;
