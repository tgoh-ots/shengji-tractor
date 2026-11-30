import * as React from "react";
import { GameStatistics } from "./state/GameStatistics";
import styled from "styled-components";
import { TranslateFn, useTranslation } from "./i18n";

import type { JSX } from "react";

const Row = styled.div`
  display: table-row;
  line-height: 23px;
`;
const LabelCell = styled.div`
  display: table-cell;
  padding-right: 2em;
  font-weight: bold;
`;
const Cell = styled.div`
  display: table-cell;
`;

const percentage = (
  numerator: number,
  denominator: number,
  t: TranslateFn,
): string => {
  if (denominator > 0) {
    return ((numerator / denominator) * 100).toFixed(2) + "%";
  }
  return t("stats.na");
};

const ranksPerGame = (
  ranks: number,
  numGames: number,
  t: TranslateFn,
): string => {
  if (numGames > 0) {
    return (ranks / numGames).toFixed(3);
  }
  return t("stats.na");
};

interface RowIProps {
  label: string;
  numPlayed: number;
  numWon: number;
}

const GameStatisticsRow = ({
  label,
  numPlayed,
  numWon,
}: RowIProps): JSX.Element => {
  const { t } = useTranslation();
  return (
    <Row>
      <LabelCell>{label}</LabelCell>
      <Cell>{numPlayed}</Cell>
      <Cell>{numWon}</Cell>
      <Cell>{percentage(numWon, numPlayed, t)}</Cell>
    </Row>
  );
};

interface IProps {
  gameStatistics: GameStatistics;
}

const GameStatisticsPane = (props: IProps): JSX.Element => {
  const { gameStatistics } = props;
  const { t } = useTranslation();

  const gamesPlayedAsAttacking =
    gameStatistics.gamesPlayed - gameStatistics.gamesPlayedAsDefending;
  const gamesWonAsAttacking =
    gameStatistics.gamesWon - gameStatistics.gamesWonAsDefending;

  return (
    <div className="gameStatistics">
      <h3>{t("stats.wins")}</h3>
      <div style={{ display: "table" }}>
        <Row>
          <Cell />
          <LabelCell>{t("stats.played")}</LabelCell>
          <LabelCell>{t("stats.won")}</LabelCell>
          <LabelCell>{t("stats.percentage")}</LabelCell>
        </Row>
        <GameStatisticsRow
          label={t("stats.attacking")}
          numPlayed={gamesPlayedAsAttacking}
          numWon={gamesWonAsAttacking}
        />
        <GameStatisticsRow
          label={t("stats.defending")}
          numPlayed={gameStatistics.gamesPlayedAsDefending}
          numWon={gameStatistics.gamesWonAsDefending}
        />
        <GameStatisticsRow
          label={t("stats.asLandlord")}
          numPlayed={gameStatistics.gamesPlayedAsLandlord}
          numWon={gameStatistics.gamesWonAsLandlord}
        />
        <GameStatisticsRow
          label={t("stats.total")}
          numPlayed={gameStatistics.gamesPlayed}
          numWon={gameStatistics.gamesWon}
        />
      </div>
      <h3>{t("stats.rankUp")}</h3>
      <div style={{ display: "table" }}>
        <Row>
          <LabelCell>{t("stats.ranksPerGame")}</LabelCell>
          <Cell>
            {ranksPerGame(
              gameStatistics.ranksUp,
              gameStatistics.gamesPlayed,
              t,
            )}
          </Cell>
        </Row>
        <Row>
          <LabelCell>{t("stats.ranksPerWin")}</LabelCell>
          <Cell>
            {ranksPerGame(gameStatistics.ranksUp, gameStatistics.gamesWon, t)}
          </Cell>
        </Row>
      </div>
    </div>
  );
};

export default GameStatisticsPane;
