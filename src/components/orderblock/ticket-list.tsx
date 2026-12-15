"use client";

import { LastTrade } from "./live-trades";

import { formatUsdCompact, type LiveTicketItem } from "@/lib/orderblock/meteora-adapter";
import { momentum, partial, rate, tone, windowLabel, type Coverage } from "./card-metrics";
import { memo } from "react";
import type { TimeWindow } from "@/types/meteora";

interface TicketRowProps {
  ticket: LiveTicketItem;
  isLit: boolean;
  isIn: boolean;
  window: TimeWindow;
  incomplete: boolean;
  rateText: string;
  onHover: (tk: LiveTicketItem) => void;
  onLeave: () => void;
  onClick: (tk: LiveTicketItem) => void;
}

const TicketRow = memo(function TicketRow({
  ticket: tk,
  isLit,
  isIn,
  window,
  incomplete,
  rateText,
  onHover,
  onLeave,
  onClick,
}: TicketRowProps) {
  const r = tk.row;
  const isBu = tk.side === "buy";
  const total = r.buyUsd + r.sellUsd;
  const change = momentum(r);
  return (
    <div
      className={`ticket ${tk.side} ${tk.rank} ${tk.hero ? "hero" : "std"} ${isBu ? "ob-bull" : "ob-bear"}${isLit ? " lit" : ""}${isIn ? " in" : ""}`}
      data-tk={r.symbol}
      data-mint={tk.mint}
      data-sec={r.category}
      role="button"
      tabIndex={0}
      aria-pressed={isLit}
      aria-label={`${r.symbol}, ticket #${tk.rk}, ${change}, ${tk.priceText}. Inspect token`}
      style={{
        left: "1368px",
        top: `${tk.top}px`,
        width: "528px",
        height: `${tk.h}px`,
      }}
      onMouseEnter={() => onHover(tk)}
      onMouseLeave={onLeave}
      onClick={(e) => {
        e.stopPropagation();
        onClick(tk);
      }}
      onFocus={() => onHover(tk)}
      onBlur={onLeave}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onClick(tk);
        }
      }}
    >
      <div className="gb" />
      <div className="quote-head">
        <strong title={r.name}>{r.symbol}</strong>
        <span title={windowLabel(window, r.swaps, incomplete)}>
          {window}{incomplete && " ◐"} · n={r.swaps}
        </span>
      </div>
      <div className="quote-body">
        <div>
          <div className="pc" style={{fontSize: Math.min(tk.hero ? 39 : 30, 280 / change.length)}}>{change}</div>
          <div className="ltp">{tk.priceText}</div>
        </div>
        <LastTrade mint={tk.mint} />
      </div>
      <div className="quote-stats">
        <span>Net flow<b style={{color: tone(r.netFlowUsd)}}>{tk.netFlowText}</b></span>
        <span>Vol / min<b>{rateText}</b></span>
        <span>Liquidity<b>{formatUsdCompact(r.liquidityUsd)}</b></span>
        <span>Buy USD<b>{total ? tk.buySharePct + "%" : "—"}</b></span>
      </div>
    </div>
  );
});

interface TicketListProps {
  snapshot: Coverage;
  tickets: LiveTicketItem[];
  brushedMints: Set<string>;
  revealedBridges: number;
  revealedTickets: number;
  onHoverTicket: (tk: LiveTicketItem) => void;
  onLeaveTicket: () => void;
  onClickTicket: (tk: LiveTicketItem) => void;
}

export function TicketList({
  snapshot,
  tickets,
  brushedMints,
  revealedBridges,
  revealedTickets,
  onHoverTicket,
  onLeaveTicket,
  onClickTicket,
}: TicketListProps) {
  const incomplete = partial(snapshot);
  return (
    <>
      <div id="bridges">
        {tickets.map((tk, idx) => {
          const isBu = tk.side === "buy";
          const isLit = brushedMints.has(tk.mint);
          const isIn = idx < revealedBridges;
          return (
            <div
              key={tk.mint}
              className={`bridge ${isBu ? "ob-bull" : "ob-bear"}${isLit ? " lit" : ""}${isIn ? " in" : ""}`}
              data-k={tk.row.symbol}
              data-mint={tk.mint}
              style={{
                left: "1340px",
                top: `${tk.bridgeY}px`,
                width: "28px",
              }}
            />
          );
        })}
      </div>

      <div id="tickets">
        {tickets.map((tk, idx) => {
          const isLit = brushedMints.has(tk.mint);
          const isIn = idx < revealedTickets;
          return (
            <TicketRow
              key={tk.mint}
              ticket={tk}
              isLit={isLit}
              isIn={isIn}
              window={snapshot.window}
              incomplete={incomplete}
              rateText={rate(tk.row, snapshot)}
              onHover={onHoverTicket}
              onLeave={onLeaveTicket}
              onClick={onClickTicket}
            />
          );
        })}
      </div>
    </>
  );
}
