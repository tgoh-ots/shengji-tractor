import * as React from "react";

import type { JSX } from "react";

/*
 * Lightweight bilingual (中文 / English) i18n.
 *
 * We avoid a heavyweight dependency in this first pass and use a small React
 * context instead. Strings are referenced by key everywhere in the UI; full
 * coverage isn't required for M3 but the structure makes it easy to add.
 *
 * The chosen language persists in localStorage under "lang".
 */

export type Lang = "en" | "zh";

type Dict = Record<string, string>;

const en: Dict = {
  // App shell / generic
  "app.title.tractor": "Tractor",
  "app.title.findingFriends": "Finding Friends",
  "app.documentTitle": "Play Tractor / Finding Friends online!",
  "app.welcome":
    "Welcome! This website helps you play Tractor / Finding Friends with other people online.",
  "app.connecting": "Connecting to the server...",
  "app.reconnecting": "Connection lost — reconnecting…",
  "app.reconnectNow": "Reconnect now",
  "app.disconnected":
    "It looks like you got disconnected from the server, please refresh! If the game is still ongoing, you should be able to re-join with the same name and pick up where you left off.",
  "app.refreshError":
    "An error has occurred, please try refreshing! If that doesn't resolve the issue, consider using the latest version of Mozilla Firefox or Google Chrome browsers.",
  "common.you": "You",
  "common.rank": "rank",

  // Brand / navigation
  "brand.home": "Leave room and return to the home screen",
  "brand.tractor": "Tractor",
  "brand.findingFriends": "Finding Friends",
  "gameMode.rules": "rules",
  "gameMode.strategy": "strategy",

  // Language / settings toggles
  "toolbar.language": "中文",
  "toolbar.settings": "Settings",
  "toolbar.fourColor": "Four-color suits",

  // Join / lobby
  "join.roomName": "Room Name",
  "join.playerName": "Player Name",
  "join.enterRoom": "Enter a room code",
  "join.enterName": "Enter your name here",
  "join.generateRoom": "Generate new room",
  "join.join": "Join (or create) the game!",
  "join.intro":
    "Welcome to the game! Enter your name above to create a new game, or (re-)join the game if it already exists.",
  "join.readRules": "read the rules",
  "join.readStrategy": "read the strategy guide",
  "join.shareIntro":
    "Once you are in the game, share the room link with at least three friends to start playing!",
  "lobby.shareLink":
    "Send link to other players to allow them to join the game:",
  "lobby.start": "Start game",
  "lobby.waiting": "Waiting for players...",
  "lobby.randomize": "Randomize player order",
  "lobby.team.yourTeam": "Your team",
  "lobby.team.opponents": "Opponents",
  "lobby.team.decidedInPlay": "Teams are decided during play.",
  "lobby.team.fixedHint": "Partners sit across from each other.",

  // Add-AI control
  "ai.heading": "Add a computer player",
  "ai.add": "Add bot",
  "ai.remove": "Remove",
  "ai.rename": "Rename",
  "ai.renameLabel": "Bot name",
  "ai.renameSave": "Save",
  "ai.renameCancel": "Cancel",
  "ai.difficulty": "Difficulty",
  "ai.difficulty.Easy": "Easy",
  "ai.difficulty.Expert": "Expert",
  "ai.difficulty.Enoch": "Enoch",
  "ai.difficulty.Grandmaster": "Grandmaster",
  "ai.difficulty.Omniscient": "Omniscient (cheats)",
  "ai.omniscientWarning": "Cheating tier: sees every player's hand.",
  "ai.botLabel": "Bot",

  // Shengji terms
  "term.trump": "Trump",
  "term.level": "Level",
  "term.banker": "Declarer",
  "term.kitty": "Kitty",
  "term.tractor": "Tractor",
  "term.pair": "Pair",
  "term.throw": "Throw",
  "term.points": "Points",
  "term.fenUnit": "pts",
  "term.noTrump": "No trump",

  // Play / status rail
  "rail.trump": "Trump",
  "rail.declarer": "Declarer",
  "rail.points": "Points",
  "rail.turn": "Turn",
  "rail.yourTurn": "Your turn",
  "rail.level": "Level",
  "play.declarerMark": "(declarer)",
  "play.finishTrick": "Finish trick",
  "play.takeBack": "Take back last play",
  "play.finishGame": "Finish game",
  "play.endEarly": "End game early",
  "play.yourHand": "Your hand",
  "play.confirmEndEarly":
    "Do you want to end the game early? There may still be points in the bottom...",
  "play.removedNote": "Note: these cards have been removed from the deck:",
  "play.cardsRemaining": "Cards remaining (that were not played):",
  "play.previousTrick": "Previous trick",
  "play.playSelected": "Play selected cards",
  "play.autoplay": "Autoplay selected cards",
  "play.cancelAutoplay": "Don't autoplay selected cards",
  "play.tapToConfirm": "Tap selected cards or press play to confirm",
  "play.multiInterpretation":
    "It looks like you are making a play that can be interpreted in multiple ways!",
  "play.whichDidYouMean": "Which of the following did you mean?",
  "play.seat.you": "You (bottom)",
  "play.seat.left": "Left",
  "play.seat.across": "Across",
  "play.seat.right": "Right",
  "play.waitingTurn": "Waiting for other players...",
  "play.needHelp": "Need help?",
  "play.rulesHelp": "What am I allowed to play?",
  "play.rulesHelpAria": "What can I play?",
  "play.suggest": "Suggest the strongest play",
  "play.suggestAria": "Suggest a play",
  "play.suggestThinking": "thinking…",
  "play.suggestNone": "no suggestion available",
  "play.suggestError": "couldn't get a suggestion",

  // Team / allegiance roles on the table
  "team.you": "You",
  "team.declarer": "Declarer",
  "team.declarerTitle": "Declarer — set the trump suit",
  "team.teammate": "Declarer's team",
  "team.teammateTitle": "On the declarer's team",
  "team.opponent": "Opponents",
  "team.opponentTitle": "On the opposing team",
  "team.unknown": "Unknown",
  "team.unknownTitle":
    "Allegiance not yet revealed — could be a friend or an opponent",
  "team.legend.declarerSide": "Declarer's side",
  "team.legend.opponents": "Opponents",
  "team.legend.unknown": "Unknown",
  "team.youAreDeclarerSide": "You're on the declarer's side",
  "team.youAreOpponents": "You're on the opposing side",

  // Trump display
  "trump.suitIs": "The trump suit is",
  "trump.rank": "rank",
  "trump.noTrumpRank": "No trump, rank {rank}",
  "trump.noTrump": "No trump",

  // Bidding
  "bid.title": "Bidding",
  "bid.round": "Bids (round {round} of bidding)",
  "bid.remaining": "Bids ({count} cards remaining in the deck)",
  "bid.fromBottom": "(from bottom)",
  "bid.noBidsYet": "No bids yet...",
  "bid.noBidsInNoTrump": "No bidding in no trump!",
  "bid.clickToBid": "Click a bid option to bid",
  "bid.loading": "Loading bid options...",
  "bid.noAvailable": "No available bids!",
  "bid.option": "Bid option {n}",
  "bid.takeBack": "Take back bid",
  "bid.drawCard": "Draw card",
  "bid.autoDraw": "auto-draw",
  "bid.pickUpKitty": "Pick up cards from the bottom",
  "bid.revealCard": "Reveal card from the bottom",
  "bid.doneBidding": "Done bidding",
  "bid.undoDoneBidding": "Not done bidding",
  "bid.waitingForOthers": "Waiting for other players to finish bidding…",
  "bid.yourMovePrompt":
    "Your move: bid higher above, or click “Done bidding” to let the game continue.",

  // Exchange
  "exchange.yourHand": "Your hand",
  "exchange.discarded": "Discarded cards {n} / {total}",
  "exchange.finalize": "Finalize exchanged cards",
  "exchange.start": "Start game",
  "exchange.pickFriends": "Pick friends",
  "exchange.waiting": "Waiting...",

  // Friends
  "friends.intro": "The person to play the {nth} {card} is a friend.",
  "friends.played": "{n} played in previous tricks.",

  // Points
  "points.title": "Points",
  "points.loading": "Loading scores...",
  "points.stolenFrom": "stolen from {name}'s team.",
  "points.nextThreshold": "(next threshold: {n} pts)",
  "points.willGoUp": "{name}'s team will go up {n} level(s)",
  "points.smallTeamBonus": ", including a small-team bonus",
  "points.neitherUp": "Neither team will go up a level",
  "points.attackingUp": "The attacking team will go up {n} level(s)",
  "points.yourTeam": "Your team",
  "points.opponents": "Opponents",

  // Lobby (Initialize and the components it renders)
  "lobby.readyCheck": "Check if everyone is ready!",
  "lobby.readyCheck.confirm": "Are you ready to start the game?",
  "lobby.kick.label": "Kick player",
  "lobby.kick": "Kick",
  "lobby.makeObserver": "Make observer",
  "lobby.makePlayer": "Make player",
  "lobby.joinChatAt": "Join the chat at",

  // Lobby: game settings
  "settings.title": "Game settings",
  "settings.interfaceTip": "Change user interface settings",
  "settings.open": "Open",
  "settings.close": "Close",
  "settings.done": "Done",
  "settings.defaultOption": "default",
  "settings.enabled": "Enabled",
  "settings.disabled": "Disabled",
  "settings.section.players.title": "Players & teams",
  "settings.section.players.subtitle":
    "Pick the game mode and, for Finding Friends, the team size.",
  "settings.section.decks.title": "Decks & kitty",
  "settings.section.decks.subtitle":
    "How many decks are in play and how the bottom cards work.",
  "settings.section.gameplay.title": "Gameplay rules",
  "settings.section.gameplay.subtitle":
    "How tricks, protections and throws are evaluated.",
  "settings.section.advanced.title": "Scoring & advanced",
  "settings.section.advanced.subtitle":
    "Open these panels to fine-tune scoring and less common rules.",
  "settings.section.continuation.title": "Continuation settings",
  "settings.section.continuation.subtitle":
    "Set the starting leader and your current rank.",
  "settings.section.misc.title": "Misc",
  "settings.section.misc.subtitle":
    "Cosmetic options and saving / loading settings.",
  "settings.gameMode": "Game mode",
  "settings.numDecks": "Number of decks",
  "settings.deckCustomization.label": "More deck customization",
  "settings.deckCustomization.hint":
    "Per-deck jokers and minimum card (short decks).",
  "settings.deckCustomization.title": "Deck customization",
  "settings.deckCustomization.subtitle":
    "Configure jokers and the minimum card for each deck.",
  "settings.deck.name": "Deck {n}",
  "settings.deck.modified": "modified",
  "settings.deck.standard": "standard",
  "settings.deck.includeBigJoker": "Include HJ (big joker)",
  "settings.deck.includeSmallJoker": "Include LJ (small joker)",
  "settings.deck.minCard": "Minimum card",
  "settings.kittySize": "Number of cards in the bottom",
  "settings.kittySize.loading": "Loading options…",
  "settings.kittySize.standard": "Standard",
  "settings.kittySize.cardsOne": "{n} card",
  "settings.kittySize.cardsMany": "{n} cards",
  "settings.kittySize.requiresRemoval": "Requires removing cards from the deck",
  "settings.kittyTheft": "Bids after cards are exchanged from the bottom",
  "settings.kittyTheft.AllowKittyTheft": "Allowed",
  "settings.kittyTheft.NoKittyTheft": "Not allowed",
  "settings.trickDraw": "Card protection policy",
  "settings.trickDraw.NoProtections": "No protections",
  "settings.trickDraw.LongerTuplesProtected":
    "Longer tuple (triple) is protected from shorter (pair)",
  "settings.trickDraw.OnlyDrawTractorOnTractor":
    "Only tractors can draw tractors",
  "settings.trickDraw.LongerTuplesProtectedAndOnlyDrawTractorOnTractor":
    "Longer tuples are protected from shorter, and only tractors can draw tractors",
  "settings.trickDraw.NoFormatBasedDraw":
    "No format-based requirements (pairs do not draw pairs)",
  "settings.throwEvaluation": "Multi-throw evaluation policy",
  "settings.throwEvaluation.All": "Subsequent throw must beat all cards to win",
  "settings.throwEvaluation.Highest":
    "Subsequent throw must beat highest card to win",
  "settings.throwEvaluation.TrickUnitLength":
    "Subsequent throw must beat largest component to win",
  "settings.scoring.label": "Scoring settings",
  "settings.scoring.hint": "Step size, deadzone and level thresholds.",
  "settings.scoring.subtitle":
    "Tune the point thresholds and how many levels each team gains.",
  "settings.more.label": "More game settings",
  "settings.more.hint": "Bidding, kitty, throws, bombs and other rule tweaks.",
  "settings.more.subtitle":
    "Less common rule tweaks for bidding, the kitty, throws and bombs.",
  "settings.shadowing": "Game shadowing policy",
  "settings.shadowing.AllowMultipleSessions":
    "Allow players to be shadowed by joining with the same name",
  "settings.shadowing.SingleSessionOnly": "Do not allow players to be shadowed",
  "settings.gameStart": "Game start policy",
  "settings.gameStart.AllowAnyPlayer": "Allow any player to start a game",
  "settings.gameStart.AllowLandlordOnly": "Allow only landlord to start a game",
  "settings.firstLandlord": "Landlord selection from bid",
  "settings.firstLandlord.ByWinningBid":
    "Winning bid decides both landlord and trump",
  "settings.firstLandlord.ByFirstBid":
    "First bid decides landlord, winning bid decides trump",
  "settings.kittyBid": "Trump policy for cards revealed from the bottom",
  "settings.kittyBid.FirstCard": "First card revealed",
  "settings.kittyBid.FirstCardOfLevelOrHighest":
    "First card revealed of the appropriate rank",
  "settings.bidPolicy": "Bid policy",
  "settings.bidPolicy.JokerOrHigherSuit":
    "Joker or higher suit bids to outbid non-joker bids with the same number of cards",
  "settings.bidPolicy.JokerOrGreaterLength":
    "Joker bids to outbid non-joker bids with the same number of cards",
  "settings.bidPolicy.GreaterLength":
    "All bids must have more cards than the previous bids",
  "settings.bidReinforcement": "Bid reinforcement policy",
  "settings.bidReinforcement.ReinforceWhileWinning":
    "The current winning bid can be reinforced",
  "settings.bidReinforcement.ReinforceWhileEquivalent":
    "A bid can be reinforced after it is overturned",
  "settings.bidReinforcement.OverturnOrReinforceWhileWinning":
    "The current winning bid can be overturned by the same bidder",
  "settings.jokerBid": "Joker bid policy",
  "settings.jokerBid.BothTwoOrMore":
    "At least two jokers (or number of decks) to bid no trump",
  "settings.jokerBid.BothNumDecks":
    "All the low or high jokers to bid no trump",
  "settings.jokerBid.LJNumDecksHJNumDecksLessOne":
    "All the low jokers or all but one high joker to bid no trump",
  "settings.jokerBid.Disabled": "No trump / joker bids disabled",
  "settings.tractorRequirements": "Tractor requirements",
  "settings.tractorRequirements.wide": "cards wide by",
  "settings.tractorRequirements.long": "tuples long",
  "settings.bombs": "Bomb cards",
  "settings.bombs.hint": "4+ identical cards beat any play of the same size.",
  "settings.bombs.AllowBombs": "Enabled (any suit, no suit-following required)",
  "settings.bombs.AllowBombsSuitFollowing": "Enabled (must follow suit)",
  "settings.rainbows": "Rainbow tricks",
  "settings.rainbows.hint": "Same rank across ≥4 suits.",
  "settings.rainbows.minCards": "Min cards",
  "settings.revealKitty": "Should reveal kitty at end of game",
  "settings.revealKitty.hide":
    "Do not reveal contents of the kitty at the end of the game in chat",
  "settings.revealKitty.show":
    "Reveal contents of the kitty at the end of the game in chat",
  "settings.throwHalting": "Show player which defeats throw",
  "settings.throwHalting.hide": "Hide the player who defeats a potential throw",
  "settings.throwHalting.show": "Show the player who defeats a potential throw",
  "settings.jackVariation": "Jacks variation",
  "settings.jackVariation.SingleJack":
    "Winning the last trick with a single J will set the leader's team to rank 2",
  "settings.jackVariation.Disabled": "Disable the J variation",
  "settings.difficulty.label": "Difficulty settings",
  "settings.difficulty.hint":
    "Friend selection, rank advancement, penalties and takebacks.",
  "settings.difficulty.subtitle":
    "Friend selection, rank advancement, point visibility, penalties and takebacks.",
  "settings.advancement": "Rank advancement policy",
  "settings.advancement.Unrestricted": "A must be defended",
  "settings.advancement.FullyUnrestricted": "Unrestricted",
  "settings.advancement.DefendPoints":
    "Points (5, 10, K) and A must be defended",
  "settings.maxRank": "Max rank",
  "settings.maxRank.NT": "No trump",
  "settings.pointVisibility": "Point visibility",
  "settings.pointVisibility.show": "Show all players' points",
  "settings.pointVisibility.hide": "Hide defending team's points",
  "settings.playedCards": "Played card visibility (in chat)",
  "settings.playedCards.show": "Show played cards in chat",
  "settings.playedCards.hide": "Hide played cards in chat",
  "settings.kittyPenalty": "Penalty for points left in the bottom",
  "settings.kittyPenalty.Times": "Twice the size of the last trick",
  "settings.kittyPenalty.Power":
    "Two to the power of the size of the last trick",
  "settings.throwPenalty": "Penalty for incorrect throws",
  "settings.throwPenalty.None": "No penalty",
  "settings.throwPenalty.TenPointsPerAttempt": "Ten points per bad throw",
  "settings.playTakeback": "Play takeback",
  "settings.playTakeback.AllowPlayTakeback": "Allow taking back plays",
  "settings.playTakeback.NoPlayTakeback": "Disallow taking back plays",
  "settings.bidTakeback": "Bid takeback",
  "settings.bidTakeback.AllowBidTakeback": "Allow bid takeback",
  "settings.bidTakeback.NoBidTakeback": "No bid takeback",
  "settings.visibility": "Game visibility",
  "settings.visibility.hint": "Public games are listed for anyone to join.",
  "settings.visibility.Unlisted": "Unlisted",
  "settings.visibility.Public": "Public",
  "settings.landlord": "Current leader",
  "settings.landlord.byBid": "determined by the bid",
  "settings.rank": "Your rank",
  "settings.rank.hint": "Tick the box to also set a meta-rank.",
  "settings.rank.showMeta": "show meta-rank",
  "settings.rank.meta": "meta",
  "settings.landlordLabel": "Landlord label",
  "settings.landlordLabel.currently": "Currently:",
  "settings.landlordLabel.hide": "Hide",
  "settings.landlordLabel.pick": "Pick",
  "settings.landlordLabel.default": "Default",
  "settings.manage": "Setting management",
  "settings.manage.hint":
    "Save the current settings to your browser, or restore them.",
  "settings.manage.save": "Save",
  "settings.manage.saveTip": "Save game settings",
  "settings.manage.load": "Load",
  "settings.manage.loadTip": "Load saved game settings",
  "settings.manage.reset": "Reset",
  "settings.manage.resetTip": "Reset game settings to defaults",

  // Lobby: scoring settings panel
  "scoring.loading": "Loading scoring settings...",
  "scoring.attackingWinsNoLevel": "Attacking team wins, but doesn't level up.",
  "scoring.defendingWinsOne": "Defending team wins, and goes up {n} level.",
  "scoring.defendingWinsMany": "Defending team wins, and goes up {n} levels.",
  "scoring.attackingWinsOne": "Attacking team wins, and goes up {n} level.",
  "scoring.attackingWinsMany": "Attacking team wins, and goes up {n} levels.",
  "scoring.hover": "Hover over the scores above for more details.",
  "scoring.stepSize": "Step size: {n} points",
  "scoring.baseStepSize": "Base step size: ",
  "scoring.defaultValue": "(default: {value})",
  "scoring.adjustment": "Adjustment to step size for {n} decks: ",
  "scoring.none": "none",
  "scoring.deadzone": "Number of steps where nobody gains a level: ",
  "scoring.turnover": "Number of steps for the attacking team to win: ",

  // Chat / game log
  "chat.gameSender": "GAME",
  "chat.placeholder": "Type a message…",
  "chat.send": "Send message",
  "chat.bid": "bid",
  "chat.played": "played",
  "chat.inKitty": "in kitty",
  "chat.scoring.updated": "updated the scoring parameters:",
  "chat.scoring.stepSize": "step size: {n} pts per deck",
  "chat.scoring.deadzone": "non-leveling steps: {n}",
  "chat.scoring.turnover": "steps to turnover: {n}",
  "chat.scoring.adjustmentSet":
    "step size adjustment for {decks} decks set to {value}",
  "chat.scoring.adjustmentRemoved": "adjustment for {decks} decks removed",
};

const zh: Dict = {
  "app.title.tractor": "升级",
  "app.title.findingFriends": "找朋友",
  "app.documentTitle": "在线游玩 升级 / 找朋友！",
  "app.welcome":
    "欢迎！本网站可以让你和朋友们在线游玩 升级 / 拖拉机 / 找朋友。",
  "app.connecting": "正在连接服务器…",
  "app.reconnecting": "连接已断开，正在重新连接…",
  "app.reconnectNow": "立即重连",
  "app.disconnected":
    "你似乎与服务器断开了连接，请刷新页面！如果游戏仍在进行，你可以用相同的名字重新加入并继续。",
  "app.refreshError":
    "出现了错误，请尝试刷新页面！如果仍未解决，请使用最新版本的 Firefox 或 Chrome 浏览器。",
  "common.you": "你",
  "common.rank": "级",

  "brand.home": "离开房间并返回主页",
  "brand.tractor": "Tractor",
  "brand.findingFriends": "Finding Friends",
  "gameMode.rules": "规则",
  "gameMode.strategy": "策略",

  "toolbar.language": "English",
  "toolbar.settings": "设置",
  "toolbar.fourColor": "四色花色",

  "join.roomName": "房间名",
  "join.playerName": "玩家名",
  "join.enterRoom": "输入房间号",
  "join.enterName": "在此输入你的名字",
  "join.generateRoom": "生成新房间",
  "join.join": "加入（或创建）游戏！",
  "join.intro":
    "欢迎！在上方输入你的名字来创建新游戏，或重新加入已存在的游戏。",
  "join.readRules": "阅读规则",
  "join.readStrategy": "阅读策略指南",
  "join.shareIntro": "进入游戏后，把房间链接分享给至少三位朋友即可开始！",
  "lobby.shareLink": "把链接发送给其他玩家，邀请他们加入游戏：",
  "lobby.start": "开始游戏",
  "lobby.waiting": "等待玩家中…",
  "lobby.randomize": "随机排序玩家",
  "lobby.team.yourTeam": "你的队伍",
  "lobby.team.opponents": "对方",
  "lobby.team.decidedInPlay": "队伍将在游戏中决定。",
  "lobby.team.fixedHint": "对家即为你的队友。",

  "ai.heading": "添加电脑玩家",
  "ai.add": "添加机器人",
  "ai.remove": "移除",
  "ai.rename": "重命名",
  "ai.renameLabel": "机器人名称",
  "ai.renameSave": "保存",
  "ai.renameCancel": "取消",
  "ai.difficulty": "难度",
  "ai.difficulty.Easy": "简单",
  "ai.difficulty.Expert": "专家",
  "ai.difficulty.Enoch": "Enoch（大师）",
  "ai.difficulty.Grandmaster": "宗师",
  "ai.difficulty.Omniscient": "全知（作弊）",
  "ai.omniscientWarning": "作弊难度：可以看到所有玩家的手牌。",
  "ai.botLabel": "机器人",

  "term.trump": "主牌",
  "term.level": "级牌",
  "term.banker": "庄家",
  "term.kitty": "底牌",
  "term.tractor": "拖拉机",
  "term.pair": "对子",
  "term.throw": "甩牌",
  "term.points": "分",
  "term.fenUnit": "分",
  "term.noTrump": "无主",

  "rail.trump": "主牌",
  "rail.declarer": "庄家",
  "rail.points": "分",
  "rail.turn": "出牌",
  "rail.yourTurn": "轮到你了",
  "rail.level": "级牌",
  "play.declarerMark": "(当庄)",
  "play.finishTrick": "结束本轮",
  "play.takeBack": "收回上次出牌",
  "play.finishGame": "结束游戏",
  "play.endEarly": "提前结束游戏",
  "play.yourHand": "你的手牌",
  "play.confirmEndEarly": "你确定要提前结束游戏吗？底牌里可能还有分…",
  "play.removedNote": "注意：以下牌已从牌堆中移除：",
  "play.cardsRemaining": "剩余未出的牌：",
  "play.previousTrick": "上一轮",
  "play.playSelected": "出选中的牌",
  "play.autoplay": "自动出选中的牌",
  "play.cancelAutoplay": "取消自动出牌",
  "play.tapToConfirm": "再次点击选中的牌或按出牌确认",
  "play.multiInterpretation": "你的出牌可以有多种理解方式！",
  "play.whichDidYouMean": "你指的是以下哪一种？",
  "play.seat.you": "你（下家）",
  "play.seat.left": "左家",
  "play.seat.across": "对家",
  "play.seat.right": "右家",
  "play.waitingTurn": "等待其他玩家…",
  "play.needHelp": "需要帮助吗？",
  "play.rulesHelp": "我可以出什么牌？",
  "play.rulesHelpAria": "我可以出什么牌？",
  "play.suggest": "推荐最佳出牌",
  "play.suggestAria": "推荐出牌",
  "play.suggestThinking": "思考中…",
  "play.suggestNone": "暂无推荐",
  "play.suggestError": "获取推荐失败",

  // Team / allegiance roles on the table
  "team.you": "你",
  "team.declarer": "庄家",
  "team.declarerTitle": "庄家 — 定下了主牌花色",
  "team.teammate": "庄家方",
  "team.teammateTitle": "属于庄家一方",
  "team.opponent": "对方",
  "team.opponentTitle": "属于对方（闲家）一方",
  "team.unknown": "未知",
  "team.unknownTitle": "身份尚未亮明 — 可能是朋友也可能是对方",
  "team.legend.declarerSide": "庄家方",
  "team.legend.opponents": "对方",
  "team.legend.unknown": "未知",
  "team.youAreDeclarerSide": "你属于庄家方",
  "team.youAreOpponents": "你属于对方",

  "trump.suitIs": "主牌花色为",
  "trump.rank": "级",
  "trump.noTrumpRank": "无主，级牌 {rank}",
  "trump.noTrump": "无主",

  "bid.title": "叫主",
  "bid.round": "叫牌（第 {round} 轮）",
  "bid.remaining": "叫牌（牌堆还剩 {count} 张）",
  "bid.fromBottom": "（来自底牌）",
  "bid.noBidsYet": "还没有人叫牌…",
  "bid.noBidsInNoTrump": "无主时不能叫牌！",
  "bid.clickToBid": "点击一个选项来叫牌",
  "bid.loading": "正在加载叫牌选项…",
  "bid.noAvailable": "没有可用的叫牌！",
  "bid.option": "叫牌选项 {n}",
  "bid.takeBack": "收回叫牌",
  "bid.drawCard": "摸牌",
  "bid.autoDraw": "自动摸牌",
  "bid.pickUpKitty": "拿起底牌",
  "bid.revealCard": "翻开底牌",
  "bid.doneBidding": "结束叫牌",
  "bid.undoDoneBidding": "继续叫牌",
  "bid.waitingForOthers": "等待其他玩家结束叫牌…",
  "bid.yourMovePrompt": "轮到你了：在上方加叫，或点击“结束叫牌”让游戏继续。",

  "exchange.yourHand": "你的手牌",
  "exchange.discarded": "已埋的牌 {n} / {total}",
  "exchange.finalize": "确认埋牌",
  "exchange.start": "开始游戏",
  "exchange.pickFriends": "选择朋友",
  "exchange.waiting": "等待中…",

  "friends.intro": "出第 {nth} 张 {card} 的玩家是朋友。",
  "friends.played": "已在之前的回合中出了 {n} 张。",

  "points.title": "分数",
  "points.loading": "正在加载分数…",
  "points.stolenFrom": "从 {name} 的队伍中夺得。",
  "points.nextThreshold": "（下一档：{n}分）",
  "points.willGoUp": "{name} 的队伍将升 {n} 级",
  "points.smallTeamBonus": "，包含小队加成",
  "points.neitherUp": "两队都不升级",
  "points.attackingUp": "进攻方将升 {n} 级",
  "points.yourTeam": "你的队伍",
  "points.opponents": "对方",

  // Lobby (Initialize and the components it renders)
  "lobby.readyCheck": "确认大家是否准备好！",
  "lobby.readyCheck.confirm": "准备好开始游戏了吗？",
  "lobby.kick.label": "踢出玩家",
  "lobby.kick": "踢出",
  "lobby.makeObserver": "设为旁观者",
  "lobby.makePlayer": "设为玩家",
  "lobby.joinChatAt": "加入聊天：",

  // Lobby: game settings
  "settings.title": "游戏设置",
  "settings.interfaceTip": "更改界面设置",
  "settings.open": "打开",
  "settings.close": "关闭",
  "settings.done": "完成",
  "settings.defaultOption": "默认",
  "settings.enabled": "开启",
  "settings.disabled": "关闭",
  "settings.section.players.title": "玩家与队伍",
  "settings.section.players.subtitle":
    "选择游戏模式；找朋友模式下还可设置队伍人数。",
  "settings.section.decks.title": "牌与底牌",
  "settings.section.decks.subtitle": "使用几副牌，以及底牌的规则。",
  "settings.section.gameplay.title": "出牌规则",
  "settings.section.gameplay.subtitle": "如何判定跟牌、牌型保护与甩牌。",
  "settings.section.advanced.title": "计分与高级设置",
  "settings.section.advanced.subtitle":
    "打开这些面板可调整计分和不常用的规则。",
  "settings.section.continuation.title": "续局设置",
  "settings.section.continuation.subtitle": "设置起始庄家和你当前的级数。",
  "settings.section.misc.title": "其他",
  "settings.section.misc.subtitle": "外观选项，以及保存 / 载入设置。",
  "settings.gameMode": "游戏模式",
  "settings.numDecks": "牌的副数",
  "settings.deckCustomization.label": "更多牌组设置",
  "settings.deckCustomization.hint": "每副牌的大小王和最小的牌（短牌）。",
  "settings.deckCustomization.title": "牌组设置",
  "settings.deckCustomization.subtitle":
    "设置每副牌是否包含大小王，以及最小的牌。",
  "settings.deck.name": "第 {n} 副牌",
  "settings.deck.modified": "已修改",
  "settings.deck.standard": "标准",
  "settings.deck.includeBigJoker": "包含大王",
  "settings.deck.includeSmallJoker": "包含小王",
  "settings.deck.minCard": "最小的牌",
  "settings.kittySize": "底牌张数",
  "settings.kittySize.loading": "正在加载选项…",
  "settings.kittySize.standard": "标准",
  "settings.kittySize.cardsOne": "{n} 张",
  "settings.kittySize.cardsMany": "{n} 张",
  "settings.kittySize.requiresRemoval": "需要从牌堆中移除一些牌",
  "settings.kittyTheft": "换底牌后继续叫牌（炒地皮）",
  "settings.kittyTheft.AllowKittyTheft": "允许",
  "settings.kittyTheft.NoKittyTheft": "不允许",
  "settings.trickDraw": "牌型保护规则",
  "settings.trickDraw.NoProtections": "无保护",
  "settings.trickDraw.LongerTuplesProtected":
    "较长的同张（三张）受保护，不必拆开去跟较短的（对子）",
  "settings.trickDraw.OnlyDrawTractorOnTractor": "只有拖拉机才能逼出拖拉机",
  "settings.trickDraw.LongerTuplesProtectedAndOnlyDrawTractorOnTractor":
    "较长的同张受保护，且只有拖拉机才能逼出拖拉机",
  "settings.trickDraw.NoFormatBasedDraw": "不按牌型跟牌（对子不逼对子）",
  "settings.throwEvaluation": "甩牌比较规则",
  "settings.throwEvaluation.All": "后出的牌必须大过甩牌中的每一张才能赢",
  "settings.throwEvaluation.Highest": "后出的牌必须大过甩牌中最大的一张才能赢",
  "settings.throwEvaluation.TrickUnitLength":
    "后出的牌必须大过甩牌中最大的牌型才能赢",
  "settings.scoring.label": "计分设置",
  "settings.scoring.hint": "每档分数、不升级区间和升级门槛。",
  "settings.scoring.subtitle": "调整分数门槛，以及各队升几级。",
  "settings.more.label": "更多游戏设置",
  "settings.more.hint": "叫牌、底牌、甩牌、炸弹等规则调整。",
  "settings.more.subtitle": "关于叫牌、底牌、甩牌和炸弹的不常用规则。",
  "settings.shadowing": "同名加入规则",
  "settings.shadowing.AllowMultipleSessions":
    "允许用相同的名字加入，从而同时查看该玩家的牌局",
  "settings.shadowing.SingleSessionOnly": "不允许用相同的名字同时加入",
  "settings.gameStart": "开始游戏的权限",
  "settings.gameStart.AllowAnyPlayer": "任何玩家都可以开始游戏",
  "settings.gameStart.AllowLandlordOnly": "只有庄家可以开始游戏",
  "settings.firstLandlord": "由叫牌决定庄家",
  "settings.firstLandlord.ByWinningBid": "最终叫牌成功者当庄并定主",
  "settings.firstLandlord.ByFirstBid": "最先叫牌者当庄，最终的叫牌定主",
  "settings.kittyBid": "翻底牌定主的规则",
  "settings.kittyBid.FirstCard": "翻出的第一张牌",
  "settings.kittyBid.FirstCardOfLevelOrHighest": "翻出的第一张级牌",
  "settings.bidPolicy": "叫牌规则",
  "settings.bidPolicy.JokerOrHigherSuit":
    "张数相同时，王或更大的花色可以压过非王的叫牌",
  "settings.bidPolicy.JokerOrGreaterLength":
    "张数相同时，只有王可以压过非王的叫牌",
  "settings.bidPolicy.GreaterLength": "每次叫牌的张数都必须多于之前的叫牌",
  "settings.bidReinforcement": "加固规则",
  "settings.bidReinforcement.ReinforceWhileWinning": "当前领先的叫牌可以加固",
  "settings.bidReinforcement.ReinforceWhileEquivalent": "叫牌被反主后仍可加固",
  "settings.bidReinforcement.OverturnOrReinforceWhileWinning":
    "当前领先的叫牌者可以自己反主",
  "settings.jokerBid": "用王叫无主的规则",
  "settings.jokerBid.BothTwoOrMore": "至少两张王（或与牌的副数相同）才能叫无主",
  "settings.jokerBid.BothNumDecks": "需要全部小王或全部大王才能叫无主",
  "settings.jokerBid.LJNumDecksHJNumDecksLessOne":
    "需要全部小王，或只差一张的全部大王才能叫无主",
  "settings.jokerBid.Disabled": "不能叫无主 / 不能用王叫牌",
  "settings.tractorRequirements": "拖拉机要求",
  "settings.tractorRequirements.wide": "张相同的牌，连续",
  "settings.tractorRequirements.long": "组",
  "settings.bombs": "炸弹",
  "settings.bombs.hint": "4 张或更多相同的牌可以压过任何同样张数的出牌。",
  "settings.bombs.AllowBombs": "开启（任意花色，无需跟花色）",
  "settings.bombs.AllowBombsSuitFollowing": "开启（必须跟花色）",
  "settings.rainbows": "彩虹牌型",
  "settings.rainbows.hint": "同一点数、至少 4 种花色。",
  "settings.rainbows.minCards": "最少张数",
  "settings.revealKitty": "游戏结束时是否公开底牌",
  "settings.revealKitty.hide": "游戏结束时不在聊天中公开底牌",
  "settings.revealKitty.show": "游戏结束时在聊天中公开底牌",
  "settings.throwHalting": "是否显示拦下甩牌的玩家",
  "settings.throwHalting.hide": "不显示拦下甩牌的玩家",
  "settings.throwHalting.show": "显示拦下甩牌的玩家",
  "settings.jackVariation": "J 的特殊规则",
  "settings.jackVariation.SingleJack":
    "用单张 J 赢下最后一轮时，庄家方退回到 2",
  "settings.jackVariation.Disabled": "不使用 J 的特殊规则",
  "settings.difficulty.label": "难度设置",
  "settings.difficulty.hint": "选朋友、升级、罚分，以及收回出牌 / 叫牌。",
  "settings.difficulty.subtitle":
    "选朋友、升级、分数显示、罚分，以及收回出牌 / 叫牌。",
  "settings.advancement": "升级规则",
  "settings.advancement.Unrestricted": "A 必打",
  "settings.advancement.FullyUnrestricted": "无限制",
  "settings.advancement.DefendPoints": "分牌（5、10、K）和 A 必打",
  "settings.maxRank": "最高级数",
  "settings.maxRank.NT": "无主",
  "settings.pointVisibility": "分数显示",
  "settings.pointVisibility.show": "显示所有玩家的分数",
  "settings.pointVisibility.hide": "隐藏庄家方的分数",
  "settings.playedCards": "出牌记录显示（聊天中）",
  "settings.playedCards.show": "在聊天中显示出过的牌",
  "settings.playedCards.hide": "在聊天中隐藏出过的牌",
  "settings.kittyPenalty": "底牌中留有分数时的罚分（扣底）",
  "settings.kittyPenalty.Times": "最后一轮出牌张数的两倍",
  "settings.kittyPenalty.Power": "2 的（最后一轮出牌张数）次方",
  "settings.throwPenalty": "甩牌失败的罚分",
  "settings.throwPenalty.None": "不罚分",
  "settings.throwPenalty.TenPointsPerAttempt": "每次甩牌失败罚 10 分",
  "settings.playTakeback": "收回出牌",
  "settings.playTakeback.AllowPlayTakeback": "允许收回出牌",
  "settings.playTakeback.NoPlayTakeback": "不允许收回出牌",
  "settings.bidTakeback": "收回叫牌",
  "settings.bidTakeback.AllowBidTakeback": "允许收回叫牌",
  "settings.bidTakeback.NoBidTakeback": "不允许收回叫牌",
  "settings.visibility": "房间是否公开",
  "settings.visibility.hint": "公开的游戏会显示在列表中，任何人都可以加入。",
  "settings.visibility.Unlisted": "不公开",
  "settings.visibility.Public": "公开",
  "settings.landlord": "当前庄家",
  "settings.landlord.byBid": "由叫牌决定",
  "settings.rank": "你的级数",
  "settings.rank.hint": "勾选后还可以设置轮次。",
  "settings.rank.showMeta": "显示轮次",
  "settings.rank.meta": "轮次",
  "settings.landlordLabel": "庄家标记",
  "settings.landlordLabel.currently": "当前：",
  "settings.landlordLabel.hide": "收起",
  "settings.landlordLabel.pick": "选择",
  "settings.landlordLabel.default": "默认",
  "settings.manage": "设置管理",
  "settings.manage.hint": "把当前设置保存到浏览器，或恢复已保存的设置。",
  "settings.manage.save": "保存",
  "settings.manage.saveTip": "保存游戏设置",
  "settings.manage.load": "载入",
  "settings.manage.loadTip": "载入已保存的游戏设置",
  "settings.manage.reset": "重置",
  "settings.manage.resetTip": "将游戏设置恢复为默认值",

  // Lobby: scoring settings panel
  "scoring.loading": "正在加载计分设置…",
  "scoring.attackingWinsNoLevel": "进攻方获胜，但不升级。",
  "scoring.defendingWinsOne": "庄家方获胜，升 {n} 级。",
  "scoring.defendingWinsMany": "庄家方获胜，升 {n} 级。",
  "scoring.attackingWinsOne": "进攻方获胜，升 {n} 级。",
  "scoring.attackingWinsMany": "进攻方获胜，升 {n} 级。",
  "scoring.hover": "把鼠标移到上方的分数上可查看详情。",
  "scoring.stepSize": "每档分数：{n} 分",
  "scoring.baseStepSize": "基础每档分数：",
  "scoring.defaultValue": "（默认：{value}）",
  "scoring.adjustment": "{n} 副牌时每档分数的调整：",
  "scoring.none": "无",
  "scoring.deadzone": "双方都不升级的档数：",
  "scoring.turnover": "进攻方获胜所需的档数：",

  // Chat / game log
  "chat.gameSender": "系统",
  "chat.placeholder": "输入消息…",
  "chat.send": "发送消息",
  "chat.bid": "叫牌",
  "chat.played": "出牌",
  "chat.inKitty": "在底牌中",
  "chat.scoring.updated": "更新了计分参数：",
  "chat.scoring.stepSize": "每档分数：每副牌 {n} 分",
  "chat.scoring.deadzone": "不升级的档数：{n}",
  "chat.scoring.turnover": "进攻方获胜所需的档数：{n}",
  "chat.scoring.adjustmentSet": "{decks} 副牌时每档分数的调整设为 {value}",
  "chat.scoring.adjustmentRemoved": "已移除 {decks} 副牌时的调整",
};

export const dictionaries: Record<Lang, Dict> = { en, zh };

const STORAGE_KEY = "lang";

const loadLang = (): Lang => {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY);
    if (stored === "en" || stored === "zh") {
      return stored;
    }
    // Fall back to the browser preference if it's Chinese.
    if (
      typeof navigator !== "undefined" &&
      navigator.language &&
      navigator.language.toLowerCase().startsWith("zh")
    ) {
      return "zh";
    }
  } catch {
    // ignore
  }
  return "en";
};

export type TranslateFn = (
  key: string,
  vars?: Record<string, string | number>,
) => string;

interface I18nContextValue {
  lang: Lang;
  setLang: (lang: Lang) => void;
  toggleLang: () => void;
  t: TranslateFn;
}

const noop = (): void => {};

export const I18nContext = React.createContext<I18nContextValue>({
  lang: "en",
  setLang: noop,
  toggleLang: noop,
  t: (key) => key,
});

interface IProps {
  children: React.ReactNode;
}

export const I18nProvider = (props: IProps): JSX.Element => {
  const [lang, setLangState] = React.useState<Lang>(() => loadLang());

  const setLang = React.useCallback((next: Lang) => {
    setLangState(next);
    try {
      window.localStorage.setItem(STORAGE_KEY, next);
    } catch {
      // ignore
    }
  }, []);

  React.useEffect(() => {
    document.documentElement.setAttribute("lang", lang === "zh" ? "zh" : "en");
  }, [lang]);

  const value = React.useMemo<I18nContextValue>(() => {
    const t: TranslateFn = (key, vars) => {
      const dict = dictionaries[lang];
      let str = dict[key] ?? dictionaries.en[key] ?? key;
      if (vars) {
        Object.entries(vars).forEach(([k, v]) => {
          str = str.replace(new RegExp(`\\{${k}\\}`, "g"), String(v));
        });
      }
      return str;
    };
    return {
      lang,
      setLang,
      toggleLang: () => setLang(lang === "en" ? "zh" : "en"),
      t,
    };
  }, [lang, setLang]);

  return (
    <I18nContext.Provider value={value}>{props.children}</I18nContext.Provider>
  );
};

export const useTranslation = (): I18nContextValue =>
  React.useContext(I18nContext);

/*
 * Non-hook translate helper for legacy class components (Draw / Exchange) that
 * can't consume the React context. It reads the persisted language directly.
 * Prefer `useTranslation` in function components.
 */
export const translate: TranslateFn = (key, vars) => {
  const lang = loadLang();
  const dict = dictionaries[lang];
  let str = dict[key] ?? dictionaries.en[key] ?? key;
  if (vars) {
    Object.entries(vars).forEach(([k, v]) => {
      str = str.replace(new RegExp(`\\{${k}\\}`, "g"), String(v));
    });
  }
  return str;
};
