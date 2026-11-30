/*
 * The game log in the player's language.
 *
 * Every broadcast arrives with the server's own English sentence AND the typed
 * data it was built from (`variant`, `actor`, `actor_name`). English mode shows
 * the server's sentence untouched. Any other language is rendered here, from
 * the data, through the `log.*` templates of the i18n tables: one template per
 * variant, or one per case (`log.<Variant>.<case>`) where the server's sentence
 * depends on a value. The cases mirror `MessageVariant::to_string` in
 * core/src/message.rs; keep the two in step.
 *
 * A line is only rendered when it can be rendered WHOLE. If the variant is one
 * this client does not know, a value has no template, or a player id cannot be
 * resolved to a name any more, `renderLogLine` returns null and the caller
 * falls back to the server's sentence. A broken line is never shown.
 */

import type { BroadcastMessage, GameState, MessageVariant } from "./gen-types";
import type { TranslateFn } from "./i18n";

export type LogVariantType = MessageVariant["type"];

/** The name of the player with this id, if the client (still) knows them. */
export type NameOf = (playerId: number) => string | undefined;

/** Who is who, from the game state the client holds. */
export const playerNames = (gameState: GameState | null): NameOf => {
  const names = new Map<number, string>();
  if (gameState !== null) {
    const phase =
      "Initialize" in gameState
        ? gameState.Initialize
        : "Draw" in gameState
          ? gameState.Draw
          : "Exchange" in gameState
            ? gameState.Exchange
            : gameState.Play;
    [...phase.propagated.players, ...phase.propagated.observers].forEach(
      (player) => names.set(player.id, player.name),
    );
  }
  return (playerId) => names.get(playerId);
};

/**
 * Chat lines the server emits as fixed English text (not as typed data),
 * matched exactly.
 */
const FIXED_CHAT_LINES = new Map<string, string>([
  ["BEEP", "chat.fixed.beep"],
  ["Is everyone ready?", "chat.fixed.readyCheck"],
  ["I'm ready!", "chat.fixed.ready"],
]);

/** The i18n key for one of the server's fixed chat lines, else null. */
export const fixedChatLineKey = (message: string): string | null =>
  FIXED_CHAT_LINES.get(message) ?? null;

type Vars = Record<string, string | number>;

interface Line {
  /** The template, without the `log.` prefix. */
  key: string;
  vars: Vars;
}

/**
 * Which template a broadcast uses, and with what. `name` resolves a player id
 * (and records it if it could not). Returns null for a variant that is not
 * rendered from a plain template.
 */
const describe = (
  data: BroadcastMessage,
  name: (playerId: number) => string,
  t: TranslateFn,
): Line | null => {
  const v = data.variant;
  const line = (key: string, vars: Vars = {}): Line => ({
    key,
    vars: { actor: data.actor_name, ...vars },
  });

  switch (v.type) {
    // Rendered by ChatMessage itself, with the cards as inline elements.
    case "MadeBid":
    case "PlayedCards":
    case "EndOfGameKittyReveal":
    case "GameScoringParametersChanged":
    case "BotChat":
      return null;

    case "ResetRequested":
    case "ResetCanceled":
    case "ResettingGame":
    case "StartingGame":
    case "TookBackPlay":
    case "TookBackBid":
    case "PickedUpCards":
    case "PutDownCards":
    case "RevealedCardFromKitty":
    case "GameEndedEarly":
    case "GameFinished":
    case "BonusLevelEarned":
      return line(v.type);

    case "TrickWon":
      return v.points === 0
        ? line("TrickWon.noPoints", { winner: name(v.winner) })
        : line("TrickWon.points", {
            winner: name(v.winner),
            points: v.points,
          });
    case "RankAdvanced":
      return line("RankAdvanced", {
        player: name(v.player),
        rank: v.new_rank,
      });
    case "AdvancementBlocked":
      return line("AdvancementBlocked", {
        player: name(v.player),
        rank: v.rank,
      });
    case "NewLandlordForNextGame":
      return line("NewLandlordForNextGame", { landlord: name(v.landlord) });
    case "PointsInKitty":
      return line("PointsInKitty", {
        points: v.points,
        multiplier: v.multiplier,
      });
    case "KittyScored":
      return v.awarded_to_landlord_team
        ? line("KittyScored.defending", {
            winner: name(v.winner),
            points: v.kitty_points,
          })
        : line("KittyScored.attacking", {
            winner: name(v.winner),
            total: v.kitty_points * v.multiplier,
            points: v.kitty_points,
            multiplier: v.multiplier,
          });
    case "JoinedGame":
      return line("JoinedGame", { player: name(v.player) });
    case "JoinedGameAgain":
      return line(`JoinedGameAgain.${v.game_shadowing_policy}`, {
        player: name(v.player),
      });
    case "JoinedTeam":
      return line(
        v.already_joined ? "JoinedTeam.alreadyJoined" : "JoinedTeam.joined",
        { player: name(v.player) },
      );
    case "LeftGame":
      return line("LeftGame", { name: v.name });
    case "AddedBot": {
      // The label the lobby shows for this tier.
      const difficultyKey = `ai.difficulty.${v.difficulty}`;
      const difficulty = t(difficultyKey);
      if (difficulty === difficultyKey) {
        // A tier this client has no label for.
        return null;
      }
      return line("AddedBot", { player: name(v.player), difficulty });
    }
    case "RemovedBot":
      return line("RemovedBot", { name: v.name });
    case "RenamedBot":
      return line("RenamedBot", { from: v.from, to: v.to });

    case "KittySizeSet":
      return v.size == null
        ? line("KittySizeSet.default")
        : line("KittySizeSet.size", { size: v.size });
    case "NumDecksSet":
      return v.num_decks == null
        ? line("NumDecksSet.default")
        : line("NumDecksSet.count", { n: v.num_decks });
    case "NumFriendsSet":
      return v.num_friends == null
        ? line("NumFriendsSet.default")
        : line("NumFriendsSet.count", { n: v.num_friends });
    case "SpecialDecksSet":
      return line(
        v.special_decks.length === 0
          ? "SpecialDecksSet.standard"
          : "SpecialDecksSet.changed",
      );
    case "GameModeSet": {
      if (v.game_mode === "Tractor") {
        return line("GameModeSet.Tractor");
      }
      const friends = v.game_mode.FindingFriends.num_friends;
      if (friends == null) {
        return line("GameModeSet.FindingFriends");
      }
      return friends === 1
        ? line("GameModeSet.FindingFriendsOne")
        : line("GameModeSet.FindingFriendsMany", { n: friends });
    }
    case "ShouldRevealKittyAtEndOfGameSet":
      return line(
        v.should_reveal
          ? "ShouldRevealKittyAtEndOfGameSet.enabled"
          : "ShouldRevealKittyAtEndOfGameSet.disabled",
      );
    case "SetDefendingPointVisibility":
      return line(
        v.visible
          ? "SetDefendingPointVisibility.visible"
          : "SetDefendingPointVisibility.hidden",
      );
    case "SetCardVisibility":
      return line(
        v.visible ? "SetCardVisibility.visible" : "SetCardVisibility.hidden",
      );
    case "HideThrowHaltingPlayer":
      return line(
        v.set
          ? "HideThrowHaltingPlayer.hidden"
          : "HideThrowHaltingPlayer.shown",
      );
    case "SetLandlord":
      return v.landlord == null
        ? line("SetLandlord.byBid")
        : line("SetLandlord.player", { landlord: name(v.landlord) });
    case "SetLandlordEmoji":
      return line("SetLandlordEmoji", { emoji: v.emoji });
    case "SetRank":
      return line("SetRank", { rank: v.rank });
    case "SetMetaRank":
      return line("SetMetaRank", { metarank: v.metarank });
    case "SetMaxRank":
      return line("SetMaxRank", { rank: v.rank });
    case "ThrowFailed":
      return v.better_player == null
        ? line("ThrowFailed.anonymous", { cards: v.original_cards.join("") })
        : line("ThrowFailed.named", {
            cards: v.original_cards.join(""),
            player: name(v.better_player),
          });
    case "EndOfGameSummary":
      return line(
        v.landlord_won
          ? "EndOfGameSummary.landlordWon"
          : "EndOfGameSummary.landlordLost",
        { points: v.non_landlords_points },
      );
    case "TractorRequirementsChanged":
      return line("TractorRequirementsChanged", {
        count: v.tractor_requirements.min_count,
        length: v.tractor_requirements.min_length,
      });
    case "CompoundFormatsSet":
      return v.compound_formats.rainbows == null
        ? line("CompoundFormatsSet.disabled")
        : line("CompoundFormatsSet.enabled", {
            n: v.compound_formats.rainbows,
          });

    // One template per value of the setting.
    case "AdvancementPolicySet":
    case "FriendSelectionPolicySet":
    case "MultipleJoinPolicySet":
    case "FirstLandlordSelectionPolicySet":
    case "BidPolicySet":
    case "BidReinforcementPolicySet":
    case "JokerBidPolicySet":
    case "KittyTheftPolicySet":
    case "KittyBidPolicySet":
    case "TrickDrawPolicySet":
    case "ThrowEvaluationPolicySet":
    case "PlayTakebackPolicySet":
    case "BidTakebackPolicySet":
    case "GameShadowingPolicySet":
    case "GameStartPolicySet":
      return line(`${v.type}.${v.policy}`);
    case "GameVisibilitySet":
      return line(`GameVisibilitySet.${v.visibility}`);
    case "KittyPenaltySet":
      return line(`KittyPenaltySet.${v.kitty_penalty}`);
    case "ThrowPenaltySet":
      return line(`ThrowPenaltySet.${v.throw_penalty}`);
    case "JackVariation":
      return line(`JackVariation.${v.variation}`);
    case "BombPolicySet":
      return line(`BombPolicySet.${v.bomb_policy}`);

    default: {
      // Every variant in gen-types is handled above (this fails to compile
      // when one is added). At runtime this is a variant from a newer server.
      const unhandled: never = v;
      void unhandled;
      return null;
    }
  }
};

/**
 * The log line for a broadcast in `t`'s language, or null if it cannot be
 * rendered completely (see the note at the top of this file).
 */
export const renderLogLine = (
  t: TranslateFn,
  data: BroadcastMessage,
  nameOf: NameOf,
): string | null => {
  let unresolved = false;
  const name = (playerId: number): string => {
    const resolved = nameOf(playerId);
    if (resolved === undefined) {
      unresolved = true;
      return "";
    }
    return resolved;
  };

  let line: Line | null;
  try {
    line = describe(data, name, t);
  } catch {
    // Data in a shape this client does not expect (a newer server).
    return null;
  }
  if (line === null || unresolved) {
    return null;
  }
  const key = `log.${line.key}`;
  // `t` answers with the key itself when there is no such template: a value
  // (of a setting, say) that this client has never heard of.
  if (t(key) === key) {
    return null;
  }
  return t(key, line.vars);
};
