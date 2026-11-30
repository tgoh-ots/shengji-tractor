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
  "chat.scoring.stepSize": "step size: {n} pts per deck",
  "chat.scoring.deadzone": "non-leveling steps: {n}",
  "chat.scoring.turnover": "steps to turnover: {n}",
  "chat.scoring.adjustmentSet":
    "step size adjustment for {decks} decks set to {value}",
  "chat.scoring.adjustmentRemoved": "adjustment for {decks} decks removed",

  // App shell
  "app.loading": "loading...",
  "errors.dismiss": "Dismiss",
  "beep.unsupported": "Your browser doesn't support the beep feature! Beep!",
  "list.separator": ", ",
  "list.and": " and ",
  "confetti.defended": "{names} successfully defended on the final level!",

  // Join screen
  "join.setRoomName": "Set the room name",
  "rooms.title": "Public rooms",
  "rooms.subtitle":
    "Open games anyone can join — find new friends to play with.",
  "rooms.refresh": "Refresh",
  "rooms.none": "No public rooms available right now.",
  "rooms.players": "{n} players",

  // Reset game
  "reset.request": "Reset game",
  "reset.requestTitle":
    "Request to return to the game settings screen and re-deal all cards",
  "reset.waiting": "Waiting for confirmation...",
  "reset.wants": "{name} wants to reset the game",
  "reset.accept": "Accept",
  "reset.acceptTitle":
    "Return to the game settings screen and re-deal all cards",
  "reset.cancel": "Cancel",
  "reset.continueTitle": "Continue playing the game",

  // Interface settings (personal preferences)
  "prefs.title": "Interface settings",
  "prefs.subtitle": "Personal display, gameplay and accessibility preferences.",
  "prefs.appearance": "Appearance",
  "prefs.appearance.subtitle": "How cards are drawn.",
  "prefs.fourColor.hint": "Distinct colors for ♦ and ♣.",
  "prefs.svgCards": "Use SVG cards",
  "prefs.showCardLabels": "Always show card labels",
  "prefs.pointCardIcon": "Icon on point cards",
  "prefs.pointCardIcon.hint": "Shown on 5 / 10 / K.",
  "prefs.trumpCardIcon": "Icon on trump cards",
  "prefs.suitColors": "Suit color overrides",
  "prefs.suitColors.hint":
    "Customize individual suit colors (text cards only).",
  "prefs.suitColors.disabled": "Disabled with SVG cards",
  "prefs.suitColors.littleJoker": "LJ",
  "prefs.suitColors.bigJoker": "HJ",
  "prefs.reset": "Reset",
  "prefs.disableSuitHighlights": "Disable suit highlights",
  "prefs.layout": "Hand & layout",
  "prefs.layout.subtitle": "How your hand and the game board are arranged.",
  "prefs.reverseCardOrder": "Reverse card order in hand",
  "prefs.separateBySuit": "Separate cards by effective suit",
  "prefs.trickInPlayerOrder": "Show tricks in player order",
  "prefs.pointsAbove": "Show points bar above the game",
  "prefs.pointsAbove.hint": "Otherwise the points bar appears below.",
  "prefs.hideChat": "Hide chat box",
  "prefs.gameplay": "Gameplay",
  "prefs.gameplay.subtitle": "Last trick, autoplay and draw behavior.",
  "prefs.showLastTrick": "Show last trick",
  "prefs.unsetAutoplay": "Unset auto-play if the winner changes",
  "prefs.beepOnTurn": "Beep on your turn",
  "prefs.drawSound": "Play a sound when drawing a card",
  "prefs.autodrawSpeed": "Autodraw speed",
  "prefs.autodrawSpeed.default": "Default",
  "prefs.autodrawSpeed.slow": "Slow",
  "prefs.autodrawSpeed.fast": "Fast",
  "prefs.advanced": "Advanced",
  "prefs.advanced.subtitle": "Voice-chat link, title bar and debugging.",
  "prefs.showPlayerName": "Show player name in title bar",
  "prefs.showDebug": "Show debugging information",
  "prefs.voiceLink": "Voice chat link",
  "prefs.voiceLink.hint": "Share a link to a voice call with the room.",
  "prefs.voiceLink.placeholder": "https://… link to voice chat",
  "prefs.voiceLink.set": "Set",
  "prefs.icon.hide": "Hide",
  "prefs.icon.pick": "Pick",
  "prefs.icon.default": "Default",
  "prefs.icon.none": "No icon",

  // Game statistics
  "stats.wins": "win statistics",
  "stats.played": "played",
  "stats.won": "won",
  "stats.percentage": "percentage",
  "stats.attacking": "attacking",
  "stats.defending": "defending",
  "stats.asLandlord": "as landlord",
  "stats.total": "total",
  "stats.rankUp": "rank up statistics",
  "stats.ranksPerGame": "ranks/game",
  "stats.ranksPerWin": "ranks/win",
  "stats.na": "n/a",

  // Lobby settings that concern Finding Friends but show in every lobby
  "settings.friendSelection": "Friend selection restriction",
  "settings.friendSelection.Unrestricted": "Non-trump cards",
  "settings.friendSelection.TrumpsIncluded": "All cards, including trumps",
  "settings.friendSelection.HighestCardNotAllowed":
    "Non-trump cards, except the highest",
  "settings.friendSelection.PointCardNotAllowed":
    "Non-trump, non-point cards (except K when playing A)",
  "settings.multipleJoin": "Multiple joining policy",
  "settings.multipleJoin.Unrestricted":
    "Players can join the defending team multiple times.",
  "settings.multipleJoin.NoDoubleJoin":
    "Each player can only join the defending team once.",
  "scoring.smallTeamBonus": "Grant a bonus level for unexpectedly small team",
  "scoring.smallTeamOne":
    " If the team is unexpectedly small, they go up {n} level.",
  "scoring.smallTeamMany":
    " If the team is unexpectedly small, they go up {n} levels.",
  "chat.scoring.bonusEnabled": "small-team bonus enabled",
  "chat.scoring.bonusDisabled": "small-team bonus disabled",

  // Chat lines the server emits as fixed text
  "chat.fixed.beep": "BEEP",
  "chat.fixed.readyCheck": "Is everyone ready?",
  "chat.fixed.ready": "I'm ready!",

  // Game log: one entry (or one per case) for every broadcast variant.
  // English mirrors MessageVariant::to_string in core/src/message.rs; only
  // the first five are displayed in English mode (they carry inline cards).
  "log.MadeBid": "{actor} bid {cards}",
  "log.PlayedCards": "{actor} played {cards}",
  "log.EndOfGameKittyReveal": "{cards} in kitty",
  "log.GameScoringParametersChanged":
    "{actor} updated the scoring parameters: {changes}",
  "log.BotChat": "{from}: {text}",
  "log.ResetRequested": "{actor} requested game reset",
  "log.ResetCanceled": "{actor} canceled game reset",
  "log.ResettingGame": "{actor} reset the game",
  "log.StartingGame": "{actor} started the game",
  "log.TrickWon.noPoints": "{winner} wins the trick, but gets no points :(",
  "log.TrickWon.points": "{winner} wins the trick and gets {points} points",
  "log.RankAdvanced": "{player} has advanced to rank {rank}",
  "log.AdvancementBlocked": "{player} must defend on rank {rank}",
  "log.NewLandlordForNextGame": "{landlord} will start the next game",
  "log.PointsInKitty":
    "{points} points were buried and are attached to the last trick, with a multiplier of {multiplier}",
  "log.KittyScored.attacking":
    "The kitty was worth {total} points ({points} × {multiplier}), awarded to the attacking team ({winner} won the last trick)",
  "log.KittyScored.defending":
    "The defending team kept the kitty ({winner} won the last trick); no {points}-point bonus awarded to the attacking team",
  "log.JoinedGame": "{player} has joined the game",
  "log.JoinedGameAgain.SingleSessionOnly":
    "{player} has joined the game again, prior connection removed",
  "log.JoinedGameAgain.AllowMultipleSessions": "{player} is being shadowed",
  "log.JoinedTeam.joined": "{player} has joined the team",
  "log.JoinedTeam.alreadyJoined":
    "{player} tried to join the team, but was already a member",
  "log.LeftGame": "{name} has left the game",
  "log.AddedBot": "{actor} added a {difficulty} bot ({player})",
  "log.RemovedBot": "{name} (bot) has left the game",
  "log.RenamedBot": "{actor} renamed bot {from} to {to}",
  "log.AdvancementPolicySet.FullyUnrestricted":
    "{actor} removed all advancement restrictions",
  "log.AdvancementPolicySet.Unrestricted":
    "{actor} required players to defend on A",
  "log.AdvancementPolicySet.DefendPoints":
    "{actor} required players to defend on points and A",
  "log.KittySizeSet.size":
    "{actor} set the number of cards in the bottom to {size}",
  "log.KittySizeSet.default":
    "{actor} set the number of cards in the bottom to default",
  "log.FriendSelectionPolicySet.Unrestricted":
    "{actor} allowed any non-trump card to be selected as a friend",
  "log.FriendSelectionPolicySet.TrumpsIncluded":
    "{actor} allowed any card to be selected as a friend",
  "log.FriendSelectionPolicySet.HighestCardNotAllowed":
    "{actor} disallowed the highest non-trump card, as well as trump cards, from being selected as a friend",
  "log.FriendSelectionPolicySet.PointCardNotAllowed":
    "{actor} disallowed point cards, as well as trump cards, from being selected as a friend",
  "log.MultipleJoinPolicySet.Unrestricted":
    "{actor} allowed players to join the team multiple times",
  "log.MultipleJoinPolicySet.NoDoubleJoin":
    "{actor} prevented players from joining the team multiple times",
  "log.FirstLandlordSelectionPolicySet.ByWinningBid":
    "{actor} set winning bid to decide both landlord and trump",
  "log.FirstLandlordSelectionPolicySet.ByFirstBid":
    "{actor} set first bid to decide landlord, winning bid to decide trump",
  "log.BidPolicySet.JokerOrHigherSuit":
    "{actor} allowed joker or higher suit bids to outbid non-joker bids with the same number of cards",
  "log.BidPolicySet.JokerOrGreaterLength":
    "{actor} allowed joker bids to outbid non-joker bids with the same number of cards",
  "log.BidPolicySet.GreaterLength":
    "{actor} required all bids to have more cards than the previous bids",
  "log.BidReinforcementPolicySet.ReinforceWhileWinning":
    "{actor} allowed reinforcing the winning bid",
  "log.BidReinforcementPolicySet.ReinforceWhileEquivalent":
    "{actor} allowed reinforcing bids after they have been overturned",
  "log.BidReinforcementPolicySet.OverturnOrReinforceWhileWinning":
    "{actor} allowed overturning your own bids",
  "log.JokerBidPolicySet.BothNumDecks":
    "{actor} required no-trump bids to have every low or high joker",
  "log.JokerBidPolicySet.LJNumDecksHJNumDecksLessOne":
    "{actor} required low no-trump bids to have every low joker (one less required for high joker)",
  "log.JokerBidPolicySet.BothTwoOrMore":
    "{actor} required no-trump bids to have at least two low or high jokers",
  "log.JokerBidPolicySet.Disabled": "{actor} disabled no-trump bids",
  "log.ShouldRevealKittyAtEndOfGameSet.enabled":
    "{actor} enabled the kitty to be revealed at the end of each game",
  "log.ShouldRevealKittyAtEndOfGameSet.disabled":
    "{actor} disabled the kitty from being revealed at the end of each game",
  "log.SpecialDecksSet.standard":
    "{actor} set the decks to standard 54-card decks",
  "log.SpecialDecksSet.changed": "{actor} changed the special deck settings",
  "log.NumDecksSet.count": "{actor} set the number of decks to {n}",
  "log.NumDecksSet.default": "{actor} set the number of decks to default",
  "log.NumFriendsSet.count": "{actor} set the number of friends to {n}",
  "log.NumFriendsSet.default": "{actor} set the number of friends to default",
  "log.GameModeSet.Tractor": "{actor} set the game mode to Tractor",
  "log.GameModeSet.FindingFriends":
    "{actor} set the game mode to Finding Friends",
  "log.GameModeSet.FindingFriendsOne":
    "{actor} set the game mode to Finding Friends with 1 friend",
  "log.GameModeSet.FindingFriendsMany":
    "{actor} set the game mode to Finding Friends with {n} friends",
  "log.KittyTheftPolicySet.AllowKittyTheft":
    "{actor} allowed stealing the bottom cards after the leader",
  "log.KittyTheftPolicySet.NoKittyTheft":
    "{actor} disabled stealing the bottom cards after the leader",
  "log.GameVisibilitySet.Public": "{actor} listed the game publicly",
  "log.GameVisibilitySet.Unlisted": "{actor} unlisted the game",
  "log.TookBackPlay": "{actor} took back their last play",
  "log.TookBackBid": "{actor} took back their last bid",
  "log.ThrowFailed.named":
    "{actor} tried to throw {cards}, but {player} can beat it",
  "log.ThrowFailed.anonymous":
    "{actor} tried to throw {cards}, but someone can beat it",
  "log.SetDefendingPointVisibility.visible":
    "{actor} made the defending team's points visible",
  "log.SetDefendingPointVisibility.hidden":
    "{actor} hid the defending team's points",
  "log.SetCardVisibility.visible":
    "{actor} made the played cards visible in the chat",
  "log.SetCardVisibility.hidden": "{actor} hid the played cards from the chat",
  "log.SetLandlord.byBid": "{actor} set the leader to the winner of the bid",
  "log.SetLandlord.player": "{actor} set the leader to {landlord}",
  "log.SetLandlordEmoji": "{actor} set landlord emoji to {emoji}",
  "log.SetRank": "{actor} set their rank to {rank}",
  "log.SetMetaRank": "{actor} set their meta-rank to {metarank}",
  "log.SetMaxRank": "{actor} set the max rank to {rank}",
  "log.KittyPenaltySet.Times":
    "{actor} set the penalty for points in the bottom to twice the size of the last trick",
  "log.KittyPenaltySet.Power":
    "{actor} set the penalty for points in the bottom to two to the power of the size of the last trick",
  "log.ThrowPenaltySet.None": "{actor} removed the throw penalty",
  "log.ThrowPenaltySet.TenPointsPerAttempt":
    "{actor} set the throw penalty to 10 points per throw",
  "log.KittyBidPolicySet.FirstCard":
    "{actor} set the bid-from-bottom policy to be the first card revealed",
  "log.KittyBidPolicySet.FirstCardOfLevelOrHighest":
    "{actor} set the bid-from-bottom policy to be the first card of the appropriate level, or the highest if none are found",
  "log.TrickDrawPolicySet.NoProtections":
    "{actor} removed all protections (pair can draw triple)",
  "log.TrickDrawPolicySet.NoFormatBasedDraw":
    "{actor} removed format-based forced-plays (pairs do not draw pairs)",
  "log.TrickDrawPolicySet.LongerTuplesProtected":
    "{actor} protected longer tuples from being drawn out by shorter ones (pair does not draw triple)",
  "log.TrickDrawPolicySet.OnlyDrawTractorOnTractor":
    "{actor} protected tractors from being drawn out by non-tractors",
  "log.TrickDrawPolicySet.LongerTuplesProtectedAndOnlyDrawTractorOnTractor":
    "{actor} protected longer tuples from being drawn out by shorter ones, and tractors from being drawn out by non-tractors",
  "log.ThrowEvaluationPolicySet.All":
    "{actor} set throws to be evaluated based on all of the cards",
  "log.ThrowEvaluationPolicySet.Highest":
    "{actor} set throws to be evaluated based on the highest card",
  "log.ThrowEvaluationPolicySet.TrickUnitLength":
    "{actor} set throws to be evaluated based on the longest component",
  "log.PlayTakebackPolicySet.AllowPlayTakeback":
    "{actor} allowed taking back plays",
  "log.PlayTakebackPolicySet.NoPlayTakeback":
    "{actor} disallowed taking back plays",
  "log.BidTakebackPolicySet.AllowBidTakeback":
    "{actor} allowed taking back bids",
  "log.BidTakebackPolicySet.NoBidTakeback":
    "{actor} disallowed taking back bids",
  "log.GameShadowingPolicySet.AllowMultipleSessions":
    "{actor} allowed players to be shadowed by joining with the same name",
  "log.GameShadowingPolicySet.SingleSessionOnly":
    "{actor} prohibited players from being shadowed",
  "log.GameStartPolicySet.AllowAnyPlayer":
    "{actor} allowed any player to start a game",
  "log.GameStartPolicySet.AllowLandlordOnly":
    "{actor} allowed only landlord to start a game",
  "log.PickedUpCards": "{actor} picked up the bottom cards",
  "log.PutDownCards": "{actor} put down the bottom cards",
  "log.RevealedCardFromKitty":
    "{actor} revealed a card from the bottom of the deck",
  "log.GameEndedEarly": "{actor} ended the game early",
  "log.GameFinished": "The game has finished",
  "log.BonusLevelEarned":
    "Landlord team earned a bonus level for defending with a smaller team",
  "log.EndOfGameSummary.landlordWon":
    "Landlord team won, opposing team only collected {points} points",
  "log.EndOfGameSummary.landlordLost":
    "Landlord team lost, opposing team collected {points} points",
  "log.HideThrowHaltingPlayer.hidden":
    "{actor} hid the player who prevents throws",
  "log.HideThrowHaltingPlayer.shown":
    "{actor} un-hid the player who prevents throws",
  "log.JackVariation.SingleJack": "{actor} enabled the single jack variation",
  "log.JackVariation.Disabled": "{actor} disabled the jack variation",
  "log.TractorRequirementsChanged":
    "{actor} required tractors to be at least {count} cards wide by {length} tuples long",
  "log.BombPolicySet.AllowBombs": "{actor} enabled bomb cards (any suit)",
  "log.BombPolicySet.AllowBombsSuitFollowing":
    "{actor} enabled bomb cards (must follow suit)",
  "log.BombPolicySet.NoBombs": "{actor} disabled bomb cards",
  "log.CompoundFormatsSet.enabled":
    "{actor} enabled rainbow tricks (minimum {n} cards)",
  "log.CompoundFormatsSet.disabled": "{actor} disabled rainbow tricks",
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
  "chat.scoring.stepSize": "每档分数：每副牌 {n} 分",
  "chat.scoring.deadzone": "不升级的档数：{n}",
  "chat.scoring.turnover": "进攻方获胜所需的档数：{n}",
  "chat.scoring.adjustmentSet": "{decks} 副牌时每档分数的调整设为 {value}",
  "chat.scoring.adjustmentRemoved": "已移除 {decks} 副牌时的调整",

  // App shell
  "app.loading": "加载中…",
  "errors.dismiss": "关闭",
  "beep.unsupported": "你的浏览器不支持提示音功能！嘀！",
  "list.separator": "、",
  "list.and": " 和 ",
  "confetti.defended": "{names} 成功守住了最后一级！",

  // Join screen
  "join.setRoomName": "设置房间名",
  "rooms.title": "公开房间",
  "rooms.subtitle": "任何人都可以加入的公开游戏——找新朋友一起玩。",
  "rooms.refresh": "刷新",
  "rooms.none": "目前没有公开房间。",
  "rooms.players": "{n} 位玩家",

  // Reset game
  "reset.request": "重置游戏",
  "reset.requestTitle": "请求返回游戏设置界面并重新发牌",
  "reset.waiting": "等待确认…",
  "reset.wants": "{name} 想要重置游戏",
  "reset.accept": "同意",
  "reset.acceptTitle": "返回游戏设置界面并重新发牌",
  "reset.cancel": "取消",
  "reset.continueTitle": "继续游戏",

  // Interface settings (personal preferences)
  "prefs.title": "界面设置",
  "prefs.subtitle": "个人的显示、游戏和无障碍偏好设置。",
  "prefs.appearance": "外观",
  "prefs.appearance.subtitle": "牌面的显示方式。",
  "prefs.fourColor.hint": "♦ 和 ♣ 使用不同的颜色。",
  "prefs.svgCards": "使用 SVG 牌面",
  "prefs.showCardLabels": "始终显示牌的标签",
  "prefs.pointCardIcon": "分牌上的图标",
  "prefs.pointCardIcon.hint": "显示在 5 / 10 / K 上。",
  "prefs.trumpCardIcon": "主牌上的图标",
  "prefs.suitColors": "自定义花色颜色",
  "prefs.suitColors.hint": "分别设置各花色的颜色（仅文字牌面）。",
  "prefs.suitColors.disabled": "使用 SVG 牌面时不可用",
  "prefs.suitColors.littleJoker": "小王",
  "prefs.suitColors.bigJoker": "大王",
  "prefs.reset": "重置",
  "prefs.disableSuitHighlights": "关闭花色高亮",
  "prefs.layout": "手牌与布局",
  "prefs.layout.subtitle": "手牌和牌桌的排列方式。",
  "prefs.reverseCardOrder": "手牌倒序排列",
  "prefs.separateBySuit": "按实际花色把手牌分开",
  "prefs.trickInPlayerOrder": "按玩家座次显示出牌",
  "prefs.pointsAbove": "在牌桌上方显示分数条",
  "prefs.pointsAbove.hint": "否则分数条显示在下方。",
  "prefs.hideChat": "隐藏聊天框",
  "prefs.gameplay": "游戏",
  "prefs.gameplay.subtitle": "上一轮、自动出牌和摸牌的行为。",
  "prefs.showLastTrick": "显示上一轮",
  "prefs.unsetAutoplay": "赢家变化时取消自动出牌",
  "prefs.beepOnTurn": "轮到你时发出提示音",
  "prefs.drawSound": "摸牌时播放声音",
  "prefs.autodrawSpeed": "自动摸牌速度",
  "prefs.autodrawSpeed.default": "默认",
  "prefs.autodrawSpeed.slow": "慢",
  "prefs.autodrawSpeed.fast": "快",
  "prefs.advanced": "高级",
  "prefs.advanced.subtitle": "语音聊天链接、标题栏和调试。",
  "prefs.showPlayerName": "在标题栏显示玩家名",
  "prefs.showDebug": "显示调试信息",
  "prefs.voiceLink": "语音聊天链接",
  "prefs.voiceLink.hint": "把语音通话的链接分享给房间里的人。",
  "prefs.voiceLink.placeholder": "https://… 语音聊天链接",
  "prefs.voiceLink.set": "设置",
  "prefs.icon.hide": "收起",
  "prefs.icon.pick": "选择",
  "prefs.icon.default": "默认",
  "prefs.icon.none": "不显示图标",

  // Game statistics
  "stats.wins": "胜负统计",
  "stats.played": "局数",
  "stats.won": "胜局",
  "stats.percentage": "胜率",
  "stats.attacking": "进攻方",
  "stats.defending": "庄家方",
  "stats.asLandlord": "当庄",
  "stats.total": "合计",
  "stats.rankUp": "升级统计",
  "stats.ranksPerGame": "每局升级数",
  "stats.ranksPerWin": "每胜升级数",
  "stats.na": "暂无",

  // Lobby settings that concern Finding Friends but show in every lobby
  "settings.friendSelection": "选朋友牌的限制",
  "settings.friendSelection.Unrestricted": "只能选副牌",
  "settings.friendSelection.TrumpsIncluded": "任意牌，包括主牌",
  "settings.friendSelection.HighestCardNotAllowed": "副牌，但最大的除外",
  "settings.friendSelection.PointCardNotAllowed":
    "副牌且不是分牌（打 A 时可以选 K）",
  "settings.multipleJoin": "重复加入庄家方的规则",
  "settings.multipleJoin.Unrestricted": "玩家可以多次加入庄家方。",
  "settings.multipleJoin.NoDoubleJoin": "每位玩家只能加入庄家方一次。",
  "scoring.smallTeamBonus": "庄家方人数比预期少时多升一级（小队加成）",
  "scoring.smallTeamOne": "如果庄家方人数比预期少，则升 {n} 级。",
  "scoring.smallTeamMany": "如果庄家方人数比预期少，则升 {n} 级。",
  "chat.scoring.bonusEnabled": "已开启小队加成",
  "chat.scoring.bonusDisabled": "已关闭小队加成",

  // Chat lines the server emits as fixed text
  "chat.fixed.beep": "嘀嘀！该你了",
  "chat.fixed.readyCheck": "大家准备好了吗？",
  "chat.fixed.ready": "我准备好了！",

  // Game log: one entry (or one per case) for every broadcast variant.
  // English mirrors MessageVariant::to_string in core/src/message.rs; only
  // the first five are displayed in English mode (they carry inline cards).
  "log.MadeBid": "{actor} 叫牌 {cards}",
  "log.PlayedCards": "{actor} 出牌 {cards}",
  "log.EndOfGameKittyReveal": "底牌是 {cards}",
  "log.GameScoringParametersChanged": "{actor} 更新了计分参数：{changes}",
  "log.BotChat": "{from}: {text}",
  "log.ResetRequested": "{actor} 请求重置游戏",
  "log.ResetCanceled": "{actor} 取消了重置游戏的请求",
  "log.ResettingGame": "{actor} 重置了游戏",
  "log.StartingGame": "{actor} 开始了游戏",
  "log.TrickWon.noPoints": "{winner} 赢得本轮，但没有得分 :(",
  "log.TrickWon.points": "{winner} 赢得本轮，得 {points} 分",
  "log.RankAdvanced": "{player} 升级到 {rank}",
  "log.AdvancementBlocked": "{player} 必须打 {rank}，不能跳级",
  "log.NewLandlordForNextGame": "下一局由 {landlord} 坐庄",
  "log.PointsInKitty":
    "底牌里埋了 {points} 分，计入最后一轮，倍数为 {multiplier}",
  "log.KittyScored.attacking":
    "抠底成功：底牌计 {total} 分（{points} × {multiplier}），归进攻方（{winner} 赢得最后一轮）",
  "log.KittyScored.defending":
    "庄家方保住了底牌（{winner} 赢得最后一轮），进攻方没有拿到底牌的 {points} 分",
  "log.JoinedGame": "{player} 加入了游戏",
  "log.JoinedGameAgain.SingleSessionOnly":
    "{player} 重新加入了游戏，之前的连接已断开",
  "log.JoinedGameAgain.AllowMultipleSessions": "有人用 {player} 的名字加入旁观",
  "log.JoinedTeam.joined": "{player} 加入了庄家方",
  "log.JoinedTeam.alreadyJoined": "{player} 想加入庄家方，但已经是其中一员",
  "log.LeftGame": "{name} 离开了游戏",
  "log.AddedBot": "{actor} 添加了一个机器人（{player}，难度：{difficulty}）",
  "log.RemovedBot": "机器人 {name} 离开了游戏",
  "log.RenamedBot": "{actor} 把机器人 {from} 改名为 {to}",
  "log.AdvancementPolicySet.FullyUnrestricted": "{actor} 取消了所有升级限制",
  "log.AdvancementPolicySet.Unrestricted": "{actor} 设置为 A 必打",
  "log.AdvancementPolicySet.DefendPoints":
    "{actor} 设置为分牌（5、10、K）和 A 必打",
  "log.KittySizeSet.size": "{actor} 把底牌张数设为 {size}",
  "log.KittySizeSet.default": "{actor} 把底牌张数设为默认",
  "log.FriendSelectionPolicySet.Unrestricted":
    "{actor} 允许选任意副牌作为朋友牌",
  "log.FriendSelectionPolicySet.TrumpsIncluded":
    "{actor} 允许选任意牌作为朋友牌",
  "log.FriendSelectionPolicySet.HighestCardNotAllowed":
    "{actor} 禁止选主牌和最大的副牌作为朋友牌",
  "log.FriendSelectionPolicySet.PointCardNotAllowed":
    "{actor} 禁止选主牌和分牌作为朋友牌",
  "log.MultipleJoinPolicySet.Unrestricted": "{actor} 允许玩家多次加入庄家方",
  "log.MultipleJoinPolicySet.NoDoubleJoin": "{actor} 禁止玩家多次加入庄家方",
  "log.FirstLandlordSelectionPolicySet.ByWinningBid":
    "{actor} 设置为最终叫牌成功者当庄并定主",
  "log.FirstLandlordSelectionPolicySet.ByFirstBid":
    "{actor} 设置为最先叫牌者当庄，最终的叫牌定主",
  "log.BidPolicySet.JokerOrHigherSuit":
    "{actor} 设置为张数相同时，王或更大的花色可以压过非王的叫牌",
  "log.BidPolicySet.JokerOrGreaterLength":
    "{actor} 设置为张数相同时，只有王可以压过非王的叫牌",
  "log.BidPolicySet.GreaterLength":
    "{actor} 设置为每次叫牌的张数都必须多于之前的叫牌",
  "log.BidReinforcementPolicySet.ReinforceWhileWinning":
    "{actor} 允许加固当前领先的叫牌",
  "log.BidReinforcementPolicySet.ReinforceWhileEquivalent":
    "{actor} 允许在叫牌被反主后加固",
  "log.BidReinforcementPolicySet.OverturnOrReinforceWhileWinning":
    "{actor} 允许反自己的主",
  "log.JokerBidPolicySet.BothNumDecks":
    "{actor} 设置为需要全部小王或全部大王才能叫无主",
  "log.JokerBidPolicySet.LJNumDecksHJNumDecksLessOne":
    "{actor} 设置为需要全部小王才能叫无主（大王可以少一张）",
  "log.JokerBidPolicySet.BothTwoOrMore":
    "{actor} 设置为至少两张小王或两张大王才能叫无主",
  "log.JokerBidPolicySet.Disabled": "{actor} 禁止叫无主",
  "log.ShouldRevealKittyAtEndOfGameSet.enabled":
    "{actor} 设置为每局结束时公开底牌",
  "log.ShouldRevealKittyAtEndOfGameSet.disabled":
    "{actor} 设置为每局结束时不公开底牌",
  "log.SpecialDecksSet.standard": "{actor} 把每副牌设为标准的 54 张",
  "log.SpecialDecksSet.changed": "{actor} 修改了牌组设置",
  "log.NumDecksSet.count": "{actor} 把牌的副数设为 {n}",
  "log.NumDecksSet.default": "{actor} 把牌的副数设为默认",
  "log.NumFriendsSet.count": "{actor} 把朋友人数设为 {n}",
  "log.NumFriendsSet.default": "{actor} 把朋友人数设为默认",
  "log.GameModeSet.Tractor": "{actor} 把游戏模式设为升级",
  "log.GameModeSet.FindingFriends": "{actor} 把游戏模式设为找朋友",
  "log.GameModeSet.FindingFriendsOne":
    "{actor} 把游戏模式设为找朋友（1 位朋友）",
  "log.GameModeSet.FindingFriendsMany":
    "{actor} 把游戏模式设为找朋友（{n} 位朋友）",
  "log.KittyTheftPolicySet.AllowKittyTheft":
    "{actor} 允许炒地皮（庄家埋底后仍可叫牌）",
  "log.KittyTheftPolicySet.NoKittyTheft": "{actor} 禁止炒地皮",
  "log.GameVisibilitySet.Public": "{actor} 公开了这个房间",
  "log.GameVisibilitySet.Unlisted": "{actor} 把房间设为不公开",
  "log.TookBackPlay": "{actor} 收回了上次的出牌",
  "log.TookBackBid": "{actor} 收回了上次的叫牌",
  "log.ThrowFailed.named": "{actor} 想甩 {cards}，但 {player} 能压住，甩牌失败",
  "log.ThrowFailed.anonymous": "{actor} 想甩 {cards}，但有人能压住，甩牌失败",
  "log.SetDefendingPointVisibility.visible": "{actor} 设置为显示庄家方的分数",
  "log.SetDefendingPointVisibility.hidden": "{actor} 设置为隐藏庄家方的分数",
  "log.SetCardVisibility.visible": "{actor} 设置为在聊天中显示出过的牌",
  "log.SetCardVisibility.hidden": "{actor} 设置为在聊天中隐藏出过的牌",
  "log.SetLandlord.byBid": "{actor} 设置为由叫牌决定庄家",
  "log.SetLandlord.player": "{actor} 把庄家设为 {landlord}",
  "log.SetLandlordEmoji": "{actor} 把庄家标记设为 {emoji}",
  "log.SetRank": "{actor} 把自己的级数设为 {rank}",
  "log.SetMetaRank": "{actor} 把自己的轮次设为 {metarank}",
  "log.SetMaxRank": "{actor} 把最高级数设为 {rank}",
  "log.KittyPenaltySet.Times": "{actor} 把抠底的倍数设为最后一轮出牌张数的两倍",
  "log.KittyPenaltySet.Power":
    "{actor} 把抠底的倍数设为 2 的（最后一轮出牌张数）次方",
  "log.ThrowPenaltySet.None": "{actor} 取消了甩牌失败的罚分",
  "log.ThrowPenaltySet.TenPointsPerAttempt":
    "{actor} 把甩牌失败的罚分设为每次 10 分",
  "log.KittyBidPolicySet.FirstCard":
    "{actor} 设置为翻底牌定主时以翻出的第一张牌为准",
  "log.KittyBidPolicySet.FirstCardOfLevelOrHighest":
    "{actor} 设置为翻底牌定主时以第一张级牌为准，没有级牌则以最大的牌为准",
  "log.TrickDrawPolicySet.NoProtections":
    "{actor} 取消了所有牌型保护（对子可以逼出三张）",
  "log.TrickDrawPolicySet.NoFormatBasedDraw":
    "{actor} 取消了按牌型跟牌的要求（对子不逼对子）",
  "log.TrickDrawPolicySet.LongerTuplesProtected":
    "{actor} 设置为较长的同张受保护（对子不逼三张）",
  "log.TrickDrawPolicySet.OnlyDrawTractorOnTractor":
    "{actor} 设置为只有拖拉机才能逼出拖拉机",
  "log.TrickDrawPolicySet.LongerTuplesProtectedAndOnlyDrawTractorOnTractor":
    "{actor} 设置为较长的同张受保护，且只有拖拉机才能逼出拖拉机",
  "log.ThrowEvaluationPolicySet.All": "{actor} 设置为甩牌按所有的牌比大小",
  "log.ThrowEvaluationPolicySet.Highest":
    "{actor} 设置为甩牌按最大的一张牌比大小",
  "log.ThrowEvaluationPolicySet.TrickUnitLength":
    "{actor} 设置为甩牌按最长的牌型比大小",
  "log.PlayTakebackPolicySet.AllowPlayTakeback": "{actor} 允许收回出牌",
  "log.PlayTakebackPolicySet.NoPlayTakeback": "{actor} 禁止收回出牌",
  "log.BidTakebackPolicySet.AllowBidTakeback": "{actor} 允许收回叫牌",
  "log.BidTakebackPolicySet.NoBidTakeback": "{actor} 禁止收回叫牌",
  "log.GameShadowingPolicySet.AllowMultipleSessions":
    "{actor} 允许用相同的名字加入旁观",
  "log.GameShadowingPolicySet.SingleSessionOnly":
    "{actor} 禁止用相同的名字同时加入",
  "log.GameStartPolicySet.AllowAnyPlayer": "{actor} 允许任何玩家开始游戏",
  "log.GameStartPolicySet.AllowLandlordOnly":
    "{actor} 设置为只有庄家可以开始游戏",
  "log.PickedUpCards": "{actor} 拿起了底牌",
  "log.PutDownCards": "{actor} 埋好了底牌",
  "log.RevealedCardFromKitty": "{actor} 翻开了一张底牌",
  "log.GameEndedEarly": "{actor} 提前结束了本局",
  "log.GameFinished": "本局结束",
  "log.BonusLevelEarned": "庄家方以较少的人数守庄成功，多升一级",
  "log.EndOfGameSummary.landlordWon": "庄家方获胜，对方只拿到 {points} 分",
  "log.EndOfGameSummary.landlordLost": "庄家方失利，对方拿到了 {points} 分",
  "log.HideThrowHaltingPlayer.hidden": "{actor} 设置为不显示拦下甩牌的玩家",
  "log.HideThrowHaltingPlayer.shown": "{actor} 设置为显示拦下甩牌的玩家",
  "log.JackVariation.SingleJack": "{actor} 开启了单张 J 的特殊规则",
  "log.JackVariation.Disabled": "{actor} 关闭了 J 的特殊规则",
  "log.TractorRequirementsChanged":
    "{actor} 把拖拉机要求设为至少 {count} 张相同的牌、连续 {length} 组",
  "log.BombPolicySet.AllowBombs": "{actor} 开启了炸弹（任意花色）",
  "log.BombPolicySet.AllowBombsSuitFollowing":
    "{actor} 开启了炸弹（必须跟花色）",
  "log.BombPolicySet.NoBombs": "{actor} 关闭了炸弹",
  "log.CompoundFormatsSet.enabled": "{actor} 开启了彩虹牌型（至少 {n} 张）",
  "log.CompoundFormatsSet.disabled": "{actor} 关闭了彩虹牌型",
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

/*
 * Fills the {placeholders} of a template in ONE pass over the template, so a
 * substituted value is taken literally: a player called "$&" or "{n}" shows up
 * as typed instead of being treated as a pattern or filled in again.
 */
const interpolate = (
  template: string,
  vars: Record<string, string | number>,
): string =>
  template.replace(/\{([A-Za-z_][A-Za-z0-9_]*)\}/g, (placeholder, name) =>
    Object.prototype.hasOwnProperty.call(vars, name)
      ? String(vars[name])
      : placeholder,
  );

/** Looks `key` up in `lang` (falling back to English, then to the key). */
export const translateIn = (
  lang: Lang,
  key: string,
  vars?: Record<string, string | number>,
): string => {
  const template = dictionaries[lang][key] ?? dictionaries.en[key] ?? key;
  return vars === undefined ? template : interpolate(template, vars);
};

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
    const t: TranslateFn = (key, vars) => translateIn(lang, key, vars);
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
export const translate: TranslateFn = (key, vars) =>
  translateIn(loadLang(), key, vars);
