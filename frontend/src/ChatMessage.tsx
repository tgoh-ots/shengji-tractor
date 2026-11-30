import * as React from "react";
import InlineCard from "./InlineCard";
import classNames from "classnames";
import ArrayUtil from "./util/array";
import { BroadcastMessage } from "./gen-types";
import { Lang, TranslateFn, useTranslation } from "./i18n";
import { NameOf, fixedChatLineKey, renderLogLine } from "./gameLog";

import type { JSX } from "react";

export interface Message {
  from: string;
  message: string;
  data?: BroadcastMessage;
  from_game?: boolean;
}

/*
 * Fills a template whose {slots} are React nodes (cards rendered inline), so
 * that each language can put them where its word order wants them.
 */
const fill = (
  template: string,
  slots: Record<string, React.ReactNode>,
): React.ReactNode[] =>
  template.split(/(\{[A-Za-z_][A-Za-z0-9_]*\})/).map((part, idx) => {
    const slot = part.slice(1, -1);
    return part.startsWith("{") &&
      Object.prototype.hasOwnProperty.call(slots, slot) ? (
      <React.Fragment key={idx}>{slots[slot]}</React.Fragment>
    ) : (
      part
    );
  });

interface RenderContext {
  t: TranslateFn;
  lang: Lang;
  nameOf: NameOf;
}

/*
 * The text of a line that has no inline cards. English mode shows what the
 * server sent, as it always has. Any other language renders the line from the
 * broadcast's typed data (see gameLog.ts), and falls back to the server's
 * English text whenever that cannot be done completely.
 */
const lineText = (message: Message, ctx: RenderContext): string => {
  if (ctx.lang === "en") {
    return message.message;
  }
  if (message.data !== undefined) {
    return renderLogLine(ctx.t, message.data, ctx.nameOf) ?? message.message;
  }
  const fixedKey = fixedChatLineKey(message.message);
  return fixedKey !== null ? ctx.t(fixedKey) : message.message;
};

const renderMessage = (message: Message, ctx: RenderContext): JSX.Element => {
  const { t } = ctx;
  const variant = message.data?.variant;
  switch (variant?.type) {
    case "MadeBid":
      return (
        <span>
          {fill(t("log.MadeBid"), {
            actor: message.data?.actor_name,
            cards: ArrayUtil.range(variant.count, (i) => (
              <InlineCard card={variant.card} key={i} />
            )),
          })}
        </span>
      );
    case "PlayedCards":
      return (
        <span>
          {fill(t("log.PlayedCards"), {
            actor: message.data?.actor_name,
            cards: variant.cards.map((card, i) => (
              <InlineCard card={card} key={i} />
            )),
          })}
        </span>
      );
    case "EndOfGameKittyReveal":
      return (
        <span>
          {fill(t("log.EndOfGameKittyReveal"), {
            cards: variant.cards.map((card, i) => (
              <InlineCard card={card} key={i} />
            )),
          })}
        </span>
      );
    case "GameScoringParametersChanged":
      return renderScoringMessage(message, t);
    case "BotChat":
      // Render as if the bot typed it: "<bot name>: <text>".
      return (
        <span>
          {fill(t("log.BotChat"), { from: variant.from, text: variant.text })}
        </span>
      );
    default:
      return <span>{lineText(message, ctx)}</span>;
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
          <span key={changes.length}>{t("chat.scoring.bonusEnabled")}</span>,
        );
      } else {
        changes.push(
          <span key={changes.length}>{t("chat.scoring.bonusDisabled")}</span>,
        );
      }
    }
    return (
      <span>
        {fill(t("log.GameScoringParametersChanged"), {
          actor: message.data?.actor_name,
          changes,
        })}
      </span>
    );
  } else {
    return <></>;
  }
};

interface IProps {
  message: Message;
  /** Resolves the player ids a log line mentions (see gameLog.ts). */
  nameOf: NameOf;
}
const ChatMessage = (props: IProps): JSX.Element => {
  const { message, nameOf } = props;
  const { t, lang } = useTranslation();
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
        {renderMessage(message, { t, lang, nameOf })}
      </p>
    </>
  );
};

export default ChatMessage;
