/* tslint:disable:max-classes-per-file variable-name forin */
import * as React from "react";
import { DrawPhase, Player, Trump } from "./gen-types";
import Header from "./Header";
import Players from "./Players";
import LabeledPlay from "./LabeledPlay";
import BeepButton from "./BeepButton";
import BidArea from "./BidArea";
import InlineCard from "./InlineCard";
import { translate as t } from "./i18n";

import type { JSX } from "react";

interface IDrawProps {
  state: DrawPhase;
  playDrawCardSound: boolean;
  autodrawSpeedMs: number | null;
  name: string;
  setTimeout: (fn: () => void, timeout: number) => number;
  clearTimeout: (id: number) => void;
}
interface IDrawState {
  autodraw: boolean;
}
class Draw extends React.Component<IDrawProps, IDrawState> {
  private could_draw: boolean = false;
  private timeout: number | null = null;
  private drawCardAudio: HTMLAudioElement | null = null;

  constructor(props: IDrawProps) {
    super(props);
    this.state = {
      autodraw: true,
    };
    this.drawCard = this.drawCard.bind(this);
    this.pickUpKitty = this.pickUpKitty.bind(this);
    this.revealCard = this.revealCard.bind(this);
    this.onAutodrawClicked = this.onAutodrawClicked.bind(this);
  }

  drawCard(): void {
    // Must be our turn AND the deck must still have cards. The deck check
    // matters because a previously-armed auto-draw timer can fire just after
    // the deck empties — and now that the "Done bidding" window keeps the draw
    // phase mounted with an empty deck, that stale fire would otherwise send a
    // DrawCard the server rejects with "no cards left in deck".
    const canDraw =
      this.props.state.propagated.players[this.props.state.position].name ===
        this.props.name && this.props.state.deck.length > 0;
    if (this.timeout !== null) {
      this.props.clearTimeout(this.timeout);
      this.timeout = null;
    }
    if (canDraw) {
      if (this.props.playDrawCardSound) {
        if (this.drawCardAudio === null) {
          this.drawCardAudio = new Audio(
            "434472_dersuperanton_taking-card.mp3",
          );
        }

        this.drawCardAudio.play();
      }
      (window as any).send({ Action: "DrawCard" });
      // After issuing a draw, the server advances any bots and broadcasts a new
      // state. In a game whose only other players are bots, that broadcast can
      // already have the turn back on us (the bots drew server-side in the same
      // operation), so `canDraw` never flips to false in between. The auto-draw
      // re-arm in render() keys off a false->true transition of `could_draw`, so
      // we must reset it here; otherwise auto-draw fires exactly once and stalls.
      this.could_draw = false;
    }
  }

  pickUpKitty(evt: React.SyntheticEvent): void {
    evt.preventDefault();
    (window as any).send({ Action: "PickUpKitty" });
  }

  revealCard(evt: React.SyntheticEvent): void {
    evt.preventDefault();
    (window as any).send({ Action: "RevealCard" });
  }

  onAutodrawClicked(evt: React.ChangeEvent<HTMLInputElement>): void {
    this.setState({
      autodraw: evt.target.checked,
    });
    if (evt.target.checked) {
      this.drawCard();
    } else {
      if (this.timeout !== null) {
        // The id came from the worker-backed timer passed in via props, so it
        // must be cleared there: the global `clearTimeout` does not know it, and
        // the armed draw used to fire anyway after auto-draw was switched off.
        this.props.clearTimeout(this.timeout);
        this.timeout = null;
      }
    }
  }

  render(): JSX.Element {
    const canDraw =
      this.props.state.propagated.players[this.props.state.position].name ===
        this.props.name && this.props.state.deck.length > 0;
    if (
      canDraw &&
      !this.could_draw &&
      this.timeout === null &&
      this.state.autodraw
    ) {
      this.timeout = this.props.setTimeout(
        () => {
          this.drawCard();
        },
        this.props.autodrawSpeedMs !== null ? this.props.autodrawSpeedMs : 700,
      );
    }
    this.could_draw = canDraw;

    let next =
      this.props.state.propagated.players[this.props.state.position].id;
    if (this.props.state.deck.length === 0) {
      // Deck fully drawn: the seat that finalizes bidding (picks up the kitty)
      // is the landlord. This MUST mirror the backend's DrawPhase::next_player
      // exactly. A pinned landlord (every round after the first, and any
      // pre-selected first landlord) takes precedence over the bids; only when
      // no landlord is pinned is the winner resolved from the bids by the
      // configured first-landlord-selection policy.
      //
      // The old code used the last *bidder* unconditionally, which was wrong
      // whenever a landlord was pinned: a human who DECLARED as a NON-landlord
      // looked like the standing winner here, so `isStandingWinner` was true,
      // their "Done bidding" button was hidden, and the game deadlocked — the
      // bot landlord parked forever waiting for a "Done bidding" click the human
      // could never make.
      const landlord = this.props.state.propagated.landlord;
      if (landlord !== null && landlord !== undefined) {
        next = landlord;
      } else if (this.props.state.bids.length > 0) {
        next =
          this.props.state.propagated.first_landlord_selection_policy ===
          "ByFirstBid"
            ? this.props.state.bids[0].id
            : this.props.state.bids[this.props.state.bids.length - 1].id;
      }
    }

    const players: { [playerId: number]: Player } = {};
    let playerId = -1;
    this.props.state.propagated.players.forEach((p) => {
      players[p.id] = p;
      if (p.name === this.props.name) {
        playerId = p.id;
      }
    });

    // The "Done bidding" window is open once the deck is fully drawn and a bid is
    // decided (a real bid or an auto-bid from revealing the bottom). It is offered
    // to every human EXCEPT the current standing (winning) bidder — that player
    // finalizes by picking up the kitty instead. Each human clicks it when
    // satisfied; the landlord is only finalized once every human is done (a new
    // bid re-opens the window and clears the flag server-side).
    const deckDrawn = this.props.state.deck.length === 0;
    const bidDecided =
      this.props.state.bids.length > 0 || this.props.state.autobid != null;
    const isStandingWinner = playerId >= 0 && next === playerId;
    // With a BOT pinned as landlord and no bid yet, the bot reveals the bottom
    // (ending the bidding) as soon as every human who could still declare has
    // passed — so that is a bidding window too, and needs the same button.
    const pinnedLandlord = this.props.state.propagated.landlord;
    const botLandlordWaiting =
      !bidDecided &&
      pinnedLandlord !== null &&
      pinnedLandlord !== undefined &&
      (this.props.state.propagated.bots ?? []).some(
        (bot) => bot.player_id === pinnedLandlord,
      );
    const showDoneBidding =
      playerId >= 0 &&
      deckDrawn &&
      ((bidDecided && !isStandingWinner) || botLandlordWaiting);
    const isDoneBidding =
      playerId >= 0 && (this.props.state.done_bidding ?? []).includes(playerId);

    const landlord = this.props.state.propagated.landlord;
    let trump: Trump | undefined;
    if (
      landlord !== null &&
      landlord !== undefined &&
      players[landlord] !== undefined
    ) {
      trump = {
        NoTrump: {
          number:
            players[landlord].level !== "NT" &&
            players[landlord].level !== undefined &&
            players[landlord].level !== null
              ? players[landlord].level
              : null,
        },
      };
    }
    return (
      <div>
        <Header
          gameMode={this.props.state.game_mode}
          chatLink={this.props.state.propagated.chat_link}
        />
        <Players
          players={this.props.state.propagated.players}
          observers={this.props.state.propagated.observers}
          bots={this.props.state.propagated.bots}
          landlord={landlord}
          next={next}
          name={this.props.name}
        />
        <BidArea
          bids={this.props.state.bids}
          autobid={this.props.state.autobid!}
          hands={this.props.state.hands}
          epoch={0}
          name={this.props.name}
          trump={trump}
          landlord={landlord!}
          players={this.props.state.propagated.players}
          bidPolicy={this.props.state.propagated.bid_policy!}
          bidReinforcementPolicy={
            this.props.state.propagated.bid_reinforcement_policy!
          }
          jokerBidPolicy={this.props.state.propagated.joker_bid_policy!}
          numDecks={this.props.state.num_decks}
          showDoneBidding={showDoneBidding}
          isDoneBidding={isDoneBidding}
          header={
            <>
              <h2 className="mb-2 text-base font-bold uppercase tracking-wide text-[var(--text-on-felt)]">
                {t("bid.remaining", { count: this.props.state.deck.length })}
              </h2>
              {this.props.state.removed_cards!.length > 0 ? (
                <p className="text-sm text-[var(--text-on-felt-soft)]">
                  {t("play.removedNote")}{" "}
                  {this.props.state.removed_cards!.map((c) => (
                    <InlineCard key={c} card={c} />
                  ))}
                </p>
              ) : null}
            </>
          }
          prefixButtons={
            <>
              <button
                onClick={(evt: React.SyntheticEvent) => {
                  evt.preventDefault();
                  this.drawCard();
                }}
                disabled={!canDraw}
                className="sj-btn sj-btn-primary"
              >
                {t("bid.drawCard")}
              </button>
              <label className="flex items-center gap-2 text-sm font-medium text-[var(--text-on-felt)]">
                <input
                  type="checkbox"
                  name="autodraw"
                  className="h-4 w-4 accent-[var(--accent)]"
                  checked={this.state.autodraw}
                  onChange={this.onAutodrawClicked}
                />
                {t("bid.autoDraw")}
              </label>
            </>
          }
          suffixButtons={
            <>
              <button
                onClick={this.pickUpKitty}
                disabled={
                  this.props.state.deck.length > 0 ||
                  (this.props.state.bids.length === 0 &&
                    this.props.state.autobid === null &&
                    !(
                      landlord !== null &&
                      landlord !== undefined &&
                      players[landlord]?.level === "NT"
                    )) ||
                  (landlord !== null && landlord !== playerId) ||
                  (landlord === null &&
                    ((this.props.state.propagated
                      .first_landlord_selection_policy === "ByWinningBid" &&
                      this.props.state.bids[this.props.state.bids.length - 1]
                        ?.id !== playerId) ||
                      (this.props.state.propagated
                        .first_landlord_selection_policy === "ByFirstBid" &&
                        this.props.state.bids[0]?.id !== playerId)))
                }
                className="sj-btn"
              >
                {t("bid.pickUpKitty")}
              </button>
              <button
                onClick={this.revealCard}
                disabled={
                  landlord === null ||
                  landlord === undefined ||
                  this.props.state.deck.length > 0 ||
                  this.props.state.bids.length > 0 ||
                  this.props.state.autobid !== null ||
                  (this.props.state.revealed_cards || 0) >=
                    this.props.state.kitty.length ||
                  (landlord !== null &&
                    landlord !== undefined &&
                    players[landlord]?.level === "NT")
                }
                className="sj-btn"
              >
                {t("bid.revealCard")}
              </button>
              <BeepButton />
            </>
          }
          bidTakeBacksEnabled={
            this.props.state.propagated.bid_takeback_policy ===
            "AllowBidTakeback"
          }
        />
        <LabeledPlay
          className="kitty"
          cards={this.props.state.kitty}
          trump={{ NoTrump: {} }}
          label={t("term.kitty")}
        />
      </div>
    );
  }
}

export default Draw;
