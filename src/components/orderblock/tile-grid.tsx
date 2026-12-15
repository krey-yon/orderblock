"use client";

import { LastTrade } from "./live-trades";

import { momentum, tone } from "./card-metrics";
import { formatUsdPrice } from "@/lib/orderblock/meteora-adapter";
import { Fragment, memo } from "react";
import type { LiveTileItem } from "@/lib/orderblock/meteora-adapter";
import {
  formatEnsemble,
  SIGNAL_FLAG_HINT,
  SIGNAL_FLAG_LABEL,
  type RowSignals,
} from "@/lib/orderblock/signals";

function SignalRow({
  signals,
  maxFlags,
}: {
  signals: RowSignals;
  maxFlags: number;
}) {
  const tone = signals.ensemble >= 0 ? "pos" : "neg";
  return (
    <div className="sigrow">
      <span
        className={`sig ${tone}`}
        title={`Ensemble ${formatEnsemble(signals.ensemble)}: agreement ${signals.agreement.toFixed(2)} · timing ${signals.timing.toFixed(2)} · volume ${signals.volume.toFixed(2)} · risk ${signals.risk.toFixed(2)}`}
      >
        {formatEnsemble(signals.ensemble)}
      </span>
      {signals.flags.slice(0, maxFlags).map((flag) => (
        <span key={flag} className={`sig flag ${flag}`} title={SIGNAL_FLAG_HINT[flag]}>
          {SIGNAL_FLAG_LABEL[flag]}
        </span>
      ))}
    </div>
  );
}

interface TileRowProps {
  tile: LiveTileItem;
  isLit: boolean;
  isIn: boolean;
  isRetIn: boolean;
  onHover: (tile: LiveTileItem) => void;
  onLeave: () => void;
  onClick: (tile: LiveTileItem) => void;
}

const TileRow = memo(function TileRow({
  tile: t,
  isLit,
  isIn,
  isRetIn,
  onHover,
  onLeave,
  onClick,
}: TileRowProps) {
  const isBu = t.side === "bu";
  const sym = t.row.symbol;
  const change = momentum(t.row);

  return (
    <Fragment>
      <div
        className={`tile c${t.col}${t.pk ? " pk" : ""} ${t.side} ${isBu ? "ob-bull" : "ob-bear"}${isLit ? " lit" : ""}${isIn ? " in" : ""}`}
        data-tk={sym}
        data-mint={t.mint}
        data-sec={t.row.category}
        role="button"
        tabIndex={0}
        aria-pressed={isLit}
        aria-label={`${t.row.symbol}, ${t.row.category}, ${change} return. Inspect token`}
        style={
          {
            left: `${t.x}px`,
            top: `${t.y}px`,
            width: `${t.w}px`,
            height: `${t.h}px`,
            "--ba": t.ba,
          } as React.CSSProperties
        }
        onMouseEnter={() => onHover(t)}
        onMouseLeave={onLeave}
        onClick={(e) => {
          e.stopPropagation();
          onClick(t);
        }}
        onFocus={() => onHover(t)}
        onBlur={onLeave}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            onClick(t);
          }
        }}
      >
        <div className="bd" />
        <div className="tile-copy">
          <div className="tile-id"><span className="tkr">{sym}</span><small>{t.rk}</small></div>
          <div className="pc" style={{ fontSize: Math.min([0,25,21,17,14][t.col], (t.w - 16) / (.62 * change.length)) }}>{change}</div>
          {t.col <= 2 && <div className="tile-flow" style={{color: tone(t.row.netFlowUsd)}}>{t.subLabel}</div>}
          {t.col === 1 && <div className="tile-price">{formatUsdPrice(t.row.priceUsd)} · {t.row.swaps} sw</div>}
          {t.col === 2 && <div className="tile-price">{t.row.swaps} swaps</div>}
          {t.col === 3 && <div className="tile-price">{t.row.swaps} sw</div>}
          {t.h > 200 && t.row.swaps >= 10 && <SignalRow signals={t.signals} maxFlags={1} />}
        </div>
        {t.col < 4 && <LastTrade mint={t.mint} compact />}
      </div>

      {t.pk ? (
        <div
          className={`ret${isRetIn ? " in" : ""}`}
          data-tk={sym}
          data-mint={t.mint}
          style={{
            left: `${t.x - 5}px`,
            top: `${t.y - 5}px`,
            width: `${t.w + 10}px`,
            height: `${t.h + 10}px`,
          }}
        >
          <i />
          <i />
          <i />
          <i />
        </div>
      ) : null}
    </Fragment>
  );
});

interface TileGridProps {
  tiles: LiveTileItem[];
  brushedMints: Set<string>;
  revealedTiles: number;
  revealedRets: number;
  onHoverTile: (tile: LiveTileItem) => void;
  onLeaveTile: () => void;
  onClickTile: (tile: LiveTileItem) => void;
}

export function TileGrid({
  tiles,
  brushedMints,
  revealedTiles,
  revealedRets,
  onHoverTile,
  onLeaveTile,
  onClickTile,
}: TileGridProps) {
  let retIndex = 0;

  return (
    <div id="tiles">
      {tiles.map((t, idx) => {
        const isLit = brushedMints.has(t.mint);
        const isIn = idx < revealedTiles;
        const currentRetIdx = t.pk ? retIndex++ : -1;
        const isRetIn = t.pk ? currentRetIdx < revealedRets : false;
        return (
          <TileRow
            key={t.mint}
            tile={t}
            isLit={isLit}
            isIn={isIn}
            isRetIn={isRetIn}
            onHover={onHoverTile}
            onLeave={onLeaveTile}
            onClick={onClickTile}
          />
        );
      })}
    </div>
  );
}
