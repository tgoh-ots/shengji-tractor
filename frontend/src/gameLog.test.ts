import * as fs from "fs";
import * as path from "path";
import { dictionaries, translateIn, TranslateFn } from "./i18n";
import {
  fixedChatLineKey,
  NameOf,
  playerNames,
  renderLogLine,
} from "./gameLog";
import type { BroadcastMessage, GameState, MessageVariant } from "./gen-types";

const tEn: TranslateFn = (key, vars) => translateIn("en", key, vars);
const tZh: TranslateFn = (key, vars) => translateIn("zh", key, vars);

const nameOf: NameOf = (id) => ({ 0: "alice", 1: "bob" })[id];
const broadcast = (variant: MessageVariant): BroadcastMessage => ({
  actor: 0,
  actor_name: "alice",
  variant,
});

// The variant names, read from the generated types themselves: a variant the
// server gains shows up here as soon as the types are regenerated.
const variantNames = (): string[] => {
  const source = fs.readFileSync(
    path.join(__dirname, "gen-types.d.ts"),
    "utf8",
  );
  const start = source.indexOf("export type MessageVariant =");
  // The union ends at the first `};` at member indentation.
  const end = source.indexOf("\n    };\n", start);
  expect(start).toBeGreaterThan(-1);
  expect(end).toBeGreaterThan(start);
  const names = Array.from(
    source.slice(start, end).matchAll(/\n {6}type: "([A-Za-z]+)";/g),
    (match) => match[1],
  );
  return names;
};

const templatesFor = (dict: Record<string, string>, variant: string) =>
  Object.keys(dict).filter(
    (key) => key === `log.${variant}` || key.startsWith(`log.${variant}.`),
  );

describe("game log templates", () => {
  const names = variantNames();

  it("finds the variants in gen-types.d.ts", () => {
    expect(names.length).toBeGreaterThanOrEqual(68);
    expect(names).toContain("TrickWon");
    expect(names).toContain("CompoundFormatsSet");
    expect(new Set(names).size).toBe(names.length);
  });

  it("has a Chinese template for every variant the server can send", () => {
    const missing = names.filter(
      (name) => templatesFor(dictionaries.zh, name).length === 0,
    );
    expect(missing).toEqual([]);
  });

  it("has no template for a variant that does not exist", () => {
    const stale = Object.keys(dictionaries.zh)
      .filter((key) => key.startsWith("log."))
      .filter((key) => !names.includes(key.split(".")[1]));
    expect(stale).toEqual([]);
  });

  it("uses the same {placeholders} in en and zh", () => {
    const placeholders = (value: string): string[] =>
      (value.match(/\{[A-Za-z]+\}/g) ?? []).sort();
    Object.keys(dictionaries.en)
      .filter((key) => key.startsWith("log."))
      .forEach((key) => {
        expect([key, placeholders(dictionaries.zh[key] ?? "")]).toEqual([
          key,
          placeholders(dictionaries.en[key]),
        ]);
      });
  });
});

// One entry per sentence `MessageVariant::to_string` (core/src/message.rs) can
// produce, with that sentence as the server words it for actor "alice" (id 0)
// and "bob" (id 1).
const CASES: Array<[MessageVariant, string]> = [
  [{ type: "ResetRequested" }, "alice requested game reset"],
  [{ type: "ResetCanceled" }, "alice canceled game reset"],
  [{ type: "ResettingGame" }, "alice reset the game"],
  [{ type: "StartingGame" }, "alice started the game"],
  [
    { type: "TrickWon", winner: 1, points: 0 },
    "bob wins the trick, but gets no points :(",
  ],
  [
    { type: "TrickWon", winner: 1, points: 25 },
    "bob wins the trick and gets 25 points",
  ],
  [
    { type: "RankAdvanced", player: 1, new_rank: "5" },
    "bob has advanced to rank 5",
  ],
  [
    { type: "AdvancementBlocked", player: 1, rank: "A" },
    "bob must defend on rank A",
  ],
  [
    { type: "NewLandlordForNextGame", landlord: 1 },
    "bob will start the next game",
  ],
  [
    { type: "PointsInKitty", points: 15, multiplier: 2 },
    "15 points were buried and are attached to the last trick, with a multiplier of 2",
  ],
  [
    {
      type: "KittyScored",
      kitty_points: 8,
      multiplier: 2,
      awarded_to_landlord_team: false,
      winner: 1,
    },
    "The kitty was worth 16 points (8 × 2), awarded to the attacking team (bob won the last trick)",
  ],
  [
    {
      type: "KittyScored",
      kitty_points: 8,
      multiplier: 2,
      awarded_to_landlord_team: true,
      winner: 1,
    },
    "The defending team kept the kitty (bob won the last trick); no 8-point bonus awarded to the attacking team",
  ],
  [{ type: "JoinedGame", player: 1 }, "bob has joined the game"],
  [
    {
      type: "JoinedGameAgain",
      player: 1,
      game_shadowing_policy: "SingleSessionOnly",
    },
    "bob has joined the game again, prior connection removed",
  ],
  [
    {
      type: "JoinedGameAgain",
      player: 1,
      game_shadowing_policy: "AllowMultipleSessions",
    },
    "bob is being shadowed",
  ],
  [
    { type: "JoinedTeam", player: 1, already_joined: false },
    "bob has joined the team",
  ],
  [
    { type: "JoinedTeam", player: 1, already_joined: true },
    "bob tried to join the team, but was already a member",
  ],
  [{ type: "LeftGame", name: "carol" }, "carol has left the game"],
  [
    { type: "AddedBot", player: 1, difficulty: "Expert" },
    "alice added a Expert bot (bob)",
  ],
  [{ type: "RemovedBot", name: "Bot 1" }, "Bot 1 (bot) has left the game"],
  [
    { type: "RenamedBot", from: "Bot 1", to: "R2" },
    "alice renamed bot Bot 1 to R2",
  ],
  [
    { type: "AdvancementPolicySet", policy: "FullyUnrestricted" },
    "alice removed all advancement restrictions",
  ],
  [
    { type: "AdvancementPolicySet", policy: "Unrestricted" },
    "alice required players to defend on A",
  ],
  [
    { type: "AdvancementPolicySet", policy: "DefendPoints" },
    "alice required players to defend on points and A",
  ],
  [
    { type: "KittySizeSet", size: 8 },
    "alice set the number of cards in the bottom to 8",
  ],
  [
    { type: "KittySizeSet", size: null },
    "alice set the number of cards in the bottom to default",
  ],
  [
    { type: "FriendSelectionPolicySet", policy: "Unrestricted" },
    "alice allowed any non-trump card to be selected as a friend",
  ],
  [
    { type: "FriendSelectionPolicySet", policy: "TrumpsIncluded" },
    "alice allowed any card to be selected as a friend",
  ],
  [
    { type: "FriendSelectionPolicySet", policy: "HighestCardNotAllowed" },
    "alice disallowed the highest non-trump card, as well as trump cards, from being selected as a friend",
  ],
  [
    { type: "FriendSelectionPolicySet", policy: "PointCardNotAllowed" },
    "alice disallowed point cards, as well as trump cards, from being selected as a friend",
  ],
  [
    { type: "MultipleJoinPolicySet", policy: "Unrestricted" },
    "alice allowed players to join the team multiple times",
  ],
  [
    { type: "MultipleJoinPolicySet", policy: "NoDoubleJoin" },
    "alice prevented players from joining the team multiple times",
  ],
  [
    { type: "FirstLandlordSelectionPolicySet", policy: "ByWinningBid" },
    "alice set winning bid to decide both landlord and trump",
  ],
  [
    { type: "FirstLandlordSelectionPolicySet", policy: "ByFirstBid" },
    "alice set first bid to decide landlord, winning bid to decide trump",
  ],
  [
    { type: "BidPolicySet", policy: "JokerOrHigherSuit" },
    "alice allowed joker or higher suit bids to outbid non-joker bids with the same number of cards",
  ],
  [
    { type: "BidPolicySet", policy: "JokerOrGreaterLength" },
    "alice allowed joker bids to outbid non-joker bids with the same number of cards",
  ],
  [
    { type: "BidPolicySet", policy: "GreaterLength" },
    "alice required all bids to have more cards than the previous bids",
  ],
  [
    { type: "BidReinforcementPolicySet", policy: "ReinforceWhileWinning" },
    "alice allowed reinforcing the winning bid",
  ],
  [
    { type: "BidReinforcementPolicySet", policy: "ReinforceWhileEquivalent" },
    "alice allowed reinforcing bids after they have been overturned",
  ],
  [
    {
      type: "BidReinforcementPolicySet",
      policy: "OverturnOrReinforceWhileWinning",
    },
    "alice allowed overturning your own bids",
  ],
  [
    { type: "JokerBidPolicySet", policy: "BothNumDecks" },
    "alice required no-trump bids to have every low or high joker",
  ],
  [
    { type: "JokerBidPolicySet", policy: "LJNumDecksHJNumDecksLessOne" },
    "alice required low no-trump bids to have every low joker (one less required for high joker)",
  ],
  [
    { type: "JokerBidPolicySet", policy: "BothTwoOrMore" },
    "alice required no-trump bids to have at least two low or high jokers",
  ],
  [
    { type: "JokerBidPolicySet", policy: "Disabled" },
    "alice disabled no-trump bids",
  ],
  [
    { type: "ShouldRevealKittyAtEndOfGameSet", should_reveal: true },
    "alice enabled the kitty to be revealed at the end of each game",
  ],
  [
    { type: "ShouldRevealKittyAtEndOfGameSet", should_reveal: false },
    "alice disabled the kitty from being revealed at the end of each game",
  ],
  [{ type: "NumDecksSet", num_decks: 3 }, "alice set the number of decks to 3"],
  [
    { type: "NumDecksSet", num_decks: null },
    "alice set the number of decks to default",
  ],
  [
    { type: "SpecialDecksSet", special_decks: [] },
    "alice set the decks to standard 54-card decks",
  ],
  [
    {
      type: "SpecialDecksSet",
      special_decks: [
        { exclude_big_joker: true, exclude_small_joker: false, min: "2" },
      ],
    },
    "alice changed the special deck settings",
  ],
  [
    { type: "NumFriendsSet", num_friends: 2 },
    "alice set the number of friends to 2",
  ],
  [
    { type: "NumFriendsSet", num_friends: null },
    "alice set the number of friends to default",
  ],
  [
    { type: "GameModeSet", game_mode: "Tractor" },
    "alice set the game mode to Tractor",
  ],
  [
    {
      type: "GameModeSet",
      game_mode: { FindingFriends: { num_friends: null } },
    },
    "alice set the game mode to Finding Friends",
  ],
  [
    { type: "GameModeSet", game_mode: { FindingFriends: { num_friends: 1 } } },
    "alice set the game mode to Finding Friends with 1 friend",
  ],
  [
    { type: "GameModeSet", game_mode: { FindingFriends: { num_friends: 3 } } },
    "alice set the game mode to Finding Friends with 3 friends",
  ],
  [{ type: "TookBackBid" }, "alice took back their last bid"],
  [{ type: "TookBackPlay" }, "alice took back their last play"],
  [
    { type: "ThrowFailed", original_cards: ["🃁", "🃂"], better_player: 1 },
    "alice tried to throw 🃁🃂, but bob can beat it",
  ],
  [
    { type: "ThrowFailed", original_cards: ["🃁", "🃂"], better_player: null },
    "alice tried to throw 🃁🃂, but someone can beat it",
  ],
  [
    { type: "SetDefendingPointVisibility", visible: true },
    "alice made the defending team's points visible",
  ],
  [
    { type: "SetDefendingPointVisibility", visible: false },
    "alice hid the defending team's points",
  ],
  [
    { type: "SetCardVisibility", visible: true },
    "alice made the played cards visible in the chat",
  ],
  [
    { type: "SetCardVisibility", visible: false },
    "alice hid the played cards from the chat",
  ],
  [
    { type: "SetLandlord", landlord: null },
    "alice set the leader to the winner of the bid",
  ],
  [{ type: "SetLandlord", landlord: 1 }, "alice set the leader to bob"],
  [{ type: "SetLandlordEmoji", emoji: "👑" }, "alice set landlord emoji to 👑"],
  [{ type: "SetRank", rank: "7" }, "alice set their rank to 7"],
  [{ type: "SetMetaRank", metarank: 2 }, "alice set their meta-rank to 2"],
  [{ type: "SetMaxRank", rank: "NT" }, "alice set the max rank to NT"],
  [
    { type: "KittyPenaltySet", kitty_penalty: "Times" },
    "alice set the penalty for points in the bottom to twice the size of the last trick",
  ],
  [
    { type: "KittyPenaltySet", kitty_penalty: "Power" },
    "alice set the penalty for points in the bottom to two to the power of the size of the last trick",
  ],
  [
    { type: "ThrowPenaltySet", throw_penalty: "None" },
    "alice removed the throw penalty",
  ],
  [
    { type: "ThrowPenaltySet", throw_penalty: "TenPointsPerAttempt" },
    "alice set the throw penalty to 10 points per throw",
  ],
  [
    { type: "KittyBidPolicySet", policy: "FirstCard" },
    "alice set the bid-from-bottom policy to be the first card revealed",
  ],
  [
    { type: "KittyBidPolicySet", policy: "FirstCardOfLevelOrHighest" },
    "alice set the bid-from-bottom policy to be the first card of the appropriate level, or the highest if none are found",
  ],
  [
    { type: "TrickDrawPolicySet", policy: "NoProtections" },
    "alice removed all protections (pair can draw triple)",
  ],
  [
    { type: "TrickDrawPolicySet", policy: "NoFormatBasedDraw" },
    "alice removed format-based forced-plays (pairs do not draw pairs)",
  ],
  [
    { type: "TrickDrawPolicySet", policy: "LongerTuplesProtected" },
    "alice protected longer tuples from being drawn out by shorter ones (pair does not draw triple)",
  ],
  [
    { type: "TrickDrawPolicySet", policy: "OnlyDrawTractorOnTractor" },
    "alice protected tractors from being drawn out by non-tractors",
  ],
  [
    {
      type: "TrickDrawPolicySet",
      policy: "LongerTuplesProtectedAndOnlyDrawTractorOnTractor",
    },
    "alice protected longer tuples from being drawn out by shorter ones, and tractors from being drawn out by non-tractors",
  ],
  [
    { type: "ThrowEvaluationPolicySet", policy: "All" },
    "alice set throws to be evaluated based on all of the cards",
  ],
  [
    { type: "ThrowEvaluationPolicySet", policy: "Highest" },
    "alice set throws to be evaluated based on the highest card",
  ],
  [
    { type: "ThrowEvaluationPolicySet", policy: "TrickUnitLength" },
    "alice set throws to be evaluated based on the longest component",
  ],
  [
    { type: "PlayTakebackPolicySet", policy: "AllowPlayTakeback" },
    "alice allowed taking back plays",
  ],
  [
    { type: "PlayTakebackPolicySet", policy: "NoPlayTakeback" },
    "alice disallowed taking back plays",
  ],
  [
    { type: "BidTakebackPolicySet", policy: "AllowBidTakeback" },
    "alice allowed taking back bids",
  ],
  [
    { type: "BidTakebackPolicySet", policy: "NoBidTakeback" },
    "alice disallowed taking back bids",
  ],
  [
    { type: "KittyTheftPolicySet", policy: "AllowKittyTheft" },
    "alice allowed stealing the bottom cards after the leader",
  ],
  [
    { type: "KittyTheftPolicySet", policy: "NoKittyTheft" },
    "alice disabled stealing the bottom cards after the leader",
  ],
  [
    { type: "GameShadowingPolicySet", policy: "AllowMultipleSessions" },
    "alice allowed players to be shadowed by joining with the same name",
  ],
  [
    { type: "GameShadowingPolicySet", policy: "SingleSessionOnly" },
    "alice prohibited players from being shadowed",
  ],
  [
    { type: "GameStartPolicySet", policy: "AllowAnyPlayer" },
    "alice allowed any player to start a game",
  ],
  [
    { type: "GameStartPolicySet", policy: "AllowLandlordOnly" },
    "alice allowed only landlord to start a game",
  ],
  [
    { type: "RevealedCardFromKitty" },
    "alice revealed a card from the bottom of the deck",
  ],
  [{ type: "PickedUpCards" }, "alice picked up the bottom cards"],
  [{ type: "PutDownCards" }, "alice put down the bottom cards"],
  [{ type: "GameFinished", result: {} }, "The game has finished"],
  [{ type: "GameEndedEarly" }, "alice ended the game early"],
  [
    { type: "BonusLevelEarned" },
    "Landlord team earned a bonus level for defending with a smaller team",
  ],
  [
    { type: "EndOfGameSummary", landlord_won: true, non_landlords_points: 35 },
    "Landlord team won, opposing team only collected 35 points",
  ],
  [
    { type: "EndOfGameSummary", landlord_won: false, non_landlords_points: 95 },
    "Landlord team lost, opposing team collected 95 points",
  ],
  [
    { type: "HideThrowHaltingPlayer", set: true },
    "alice hid the player who prevents throws",
  ],
  [
    { type: "HideThrowHaltingPlayer", set: false },
    "alice un-hid the player who prevents throws",
  ],
  [
    { type: "JackVariation", variation: "SingleJack" },
    "alice enabled the single jack variation",
  ],
  [
    { type: "JackVariation", variation: "Disabled" },
    "alice disabled the jack variation",
  ],
  [
    {
      type: "TractorRequirementsChanged",
      tractor_requirements: { min_count: 2, min_length: 3 },
    },
    "alice required tractors to be at least 2 cards wide by 3 tuples long",
  ],
  [
    { type: "GameVisibilitySet", visibility: "Public" },
    "alice listed the game publicly",
  ],
  [
    { type: "GameVisibilitySet", visibility: "Unlisted" },
    "alice unlisted the game",
  ],
  [
    { type: "BombPolicySet", bomb_policy: "AllowBombs" },
    "alice enabled bomb cards (any suit)",
  ],
  [
    { type: "BombPolicySet", bomb_policy: "AllowBombsSuitFollowing" },
    "alice enabled bomb cards (must follow suit)",
  ],
  [
    { type: "BombPolicySet", bomb_policy: "NoBombs" },
    "alice disabled bomb cards",
  ],
  [
    { type: "CompoundFormatsSet", compound_formats: { rainbows: 9 } },
    "alice enabled rainbow tricks (minimum 9 cards)",
  ],
  [
    { type: "CompoundFormatsSet", compound_formats: { rainbows: null } },
    "alice disabled rainbow tricks",
  ],
];

// These five carry cards (or a bot's own words) and are laid out by
// ChatMessage; `renderLogLine` leaves them alone.
const RENDERED_BY_CHAT_MESSAGE = [
  "MadeBid",
  "PlayedCards",
  "EndOfGameKittyReveal",
  "GameScoringParametersChanged",
  "BotChat",
];

describe("renderLogLine", () => {
  it("has a case for every variant", () => {
    const covered = new Set([
      ...CASES.map(([variant]) => variant.type as string),
      ...RENDERED_BY_CHAT_MESSAGE,
    ]);
    expect(variantNames().filter((name) => !covered.has(name))).toEqual([]);
  });

  it("mirrors the server's English sentence for every case", () => {
    CASES.forEach(([variant, serverSentence]) => {
      expect(renderLogLine(tEn, broadcast(variant), nameOf)).toBe(
        serverSentence,
      );
    });
  });

  it("renders every case completely in Chinese", () => {
    CASES.forEach(([variant, serverSentence]) => {
      const line = renderLogLine(tZh, broadcast(variant), nameOf);
      const context = `${variant.type}: ${String(line)}`;
      expect([context, line === null]).toEqual([context, false]);
      // No placeholder left behind, and actually Chinese.
      expect([context, /[{}]/.test(line as string)]).toEqual([context, false]);
      expect([context, /[一-鿿]/.test(line as string)]).toEqual([
        context,
        true,
      ]);
      // The same people are named as in the server's sentence.
      ["alice", "bob", "carol"].forEach((who) => {
        expect([context, who, (line as string).includes(who)]).toEqual([
          context,
          who,
          serverSentence.includes(who),
        ]);
      });
    });
  });

  it("reads naturally: representative lines", () => {
    const zh = (variant: MessageVariant): string | null =>
      renderLogLine(tZh, broadcast(variant), nameOf);

    expect(zh({ type: "StartingGame" })).toBe("alice 开始了游戏");
    expect(zh({ type: "TrickWon", winner: 1, points: 25 })).toBe(
      "bob 赢得本轮，得 25 分",
    );
    expect(zh({ type: "TrickWon", winner: 1, points: 0 })).toBe(
      "bob 赢得本轮，但没有得分 :(",
    );
    expect(zh({ type: "RankAdvanced", player: 1, new_rank: "5" })).toBe(
      "bob 升级到 5",
    );
    expect(zh({ type: "NewLandlordForNextGame", landlord: 1 })).toBe(
      "下一局由 bob 坐庄",
    );
    expect(
      zh({
        type: "KittyScored",
        kitty_points: 8,
        multiplier: 2,
        awarded_to_landlord_team: false,
        winner: 1,
      }),
    ).toBe("抠底成功：底牌计 16 分（8 × 2），归进攻方（bob 赢得最后一轮）");
    expect(zh({ type: "PutDownCards" })).toBe("alice 埋好了底牌");
    expect(
      zh({ type: "ThrowFailed", original_cards: ["🃁", "🃂"], better_player: 1 }),
    ).toBe("alice 想甩 🃁🃂，但 bob 能压住，甩牌失败");
    expect(zh({ type: "AddedBot", player: 1, difficulty: "Expert" })).toBe(
      "alice 添加了一个机器人（bob，难度：专家）",
    );
    expect(
      zh({
        type: "GameModeSet",
        game_mode: { FindingFriends: { num_friends: 1 } },
      }),
    ).toBe("alice 把游戏模式设为找朋友（1 位朋友）");
    expect(
      zh({
        type: "EndOfGameSummary",
        landlord_won: true,
        non_landlords_points: 35,
      }),
    ).toBe("庄家方获胜，对方只拿到 35 分");
  });

  it("takes names literally", () => {
    const awkward: NameOf = (id) => (id === 1 ? "$& {points}" : undefined);
    expect(
      renderLogLine(
        tZh,
        broadcast({ type: "TrickWon", winner: 1, points: 5 }),
        awkward,
      ),
    ).toBe("$& {points} 赢得本轮，得 5 分");
  });

  describe("falls back (returns null) rather than show a broken line", () => {
    it("when a player id cannot be resolved", () => {
      // Player 7 has left: the roster no longer knows the id.
      const mentioningSomeoneGone: MessageVariant[] = [
        { type: "TrickWon", winner: 7, points: 10 },
        { type: "JoinedGame", player: 7 },
        { type: "SetLandlord", landlord: 7 },
        { type: "ThrowFailed", original_cards: ["🃁"], better_player: 7 },
        { type: "AddedBot", player: 7, difficulty: "Easy" },
      ];
      mentioningSomeoneGone.forEach((variant) => {
        expect(renderLogLine(tZh, broadcast(variant), nameOf)).toBeNull();
      });
    });

    it("when the variant is unknown to this client", () => {
      const fromTheFuture = {
        type: "SomethingNew",
        detail: 1,
      } as unknown as MessageVariant;
      expect(renderLogLine(tZh, broadcast(fromTheFuture), nameOf)).toBeNull();
    });

    it("when a setting has a value this client has no template for", () => {
      const newPolicy = {
        type: "BidPolicySet",
        policy: "SomeNewPolicy",
      } as unknown as MessageVariant;
      expect(renderLogLine(tZh, broadcast(newPolicy), nameOf)).toBeNull();

      const newTier = {
        type: "AddedBot",
        player: 1,
        difficulty: "Legendary",
      } as unknown as MessageVariant;
      expect(renderLogLine(tZh, broadcast(newTier), nameOf)).toBeNull();
    });

    it("when the data is not shaped as expected", () => {
      const malformed = {
        type: "GameModeSet",
        game_mode: { SomethingElse: {} },
      } as unknown as MessageVariant;
      expect(renderLogLine(tZh, broadcast(malformed), nameOf)).toBeNull();
    });

    it("for the variants ChatMessage lays out itself", () => {
      expect(
        renderLogLine(
          tZh,
          broadcast({ type: "PlayedCards", cards: ["🃁"] }),
          nameOf,
        ),
      ).toBeNull();
    });
  });
});

describe("fixedChatLineKey", () => {
  it("recognises the server's three fixed chat lines, exactly", () => {
    expect(tZh(fixedChatLineKey("BEEP") as string)).toBe("嘀嘀！该你了");
    expect(tZh(fixedChatLineKey("Is everyone ready?") as string)).toBe(
      "大家准备好了吗？",
    );
    expect(tZh(fixedChatLineKey("I'm ready!") as string)).toBe("我准备好了！");
    // The English entries are the server's own words.
    ["BEEP", "Is everyone ready?", "I'm ready!"].forEach((line) => {
      expect(tEn(fixedChatLineKey(line) as string)).toBe(line);
    });
  });

  it("leaves everything else alone", () => {
    [
      "beep",
      "BEEP!",
      "I'm ready",
      "hello",
      "",
      "constructor",
      "toString",
    ].forEach((line) => {
      expect(fixedChatLineKey(line)).toBeNull();
    });
  });
});

describe("playerNames", () => {
  const propagated = {
    players: [
      { id: 0, name: "alice", level: "2", metalevel: 1 },
      { id: 1, name: "bob", level: "2", metalevel: 1 },
    ],
    observers: [{ id: 5, name: "olive", level: "2", metalevel: 1 }],
  };

  it("knows players and observers, in every phase", () => {
    (["Initialize", "Draw", "Exchange", "Play"] as const).forEach((phase) => {
      const names = playerNames({
        [phase]: { propagated },
      } as unknown as GameState);
      expect(names(0)).toBe("alice");
      expect(names(1)).toBe("bob");
      expect(names(5)).toBe("olive");
      expect(names(9)).toBeUndefined();
    });
  });

  it("knows nobody before there is a game", () => {
    expect(playerNames(null)(0)).toBeUndefined();
  });
});
