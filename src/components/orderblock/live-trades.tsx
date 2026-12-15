"use client";

import { createContext, useContext, useSyncExternalStore } from "react";
import type { TradeStream } from "@/lib/orderblock/trade-stream";
import { formatUsdCompact, formatUtcClock } from "@/lib/orderblock/meteora-adapter";

export const StreamContext = createContext<TradeStream | null>(null);

export function useLiveTape() {
  const stream = useContext(StreamContext)!;
  return useSyncExternalStore(stream.subscribe, stream.getTape, stream.getTape);
}

export function TradeRate() {
  const stream = useContext(StreamContext)!;
  const rate = useSyncExternalStore(stream.subscribe, stream.getRate, stream.getRate);
  return <span className="trade-rate" title="Unique WebSocket trades received in the last second">
    <b>{rate}</b> trades/s
  </span>;
}

export function LastTrade({ mint, compact = false }: { mint: string; compact?: boolean }) {
  const stream = useContext(StreamContext)!;
  const read = () => stream.getLast(mint);
  const trade = useSyncExternalStore(stream.subscribe, read, read);
  if (!trade) return compact ? null : <div className="last-trade"><small>Last trade</small>—</div>;
  const side = trade.mintOut === mint ? "buy" : "sell";
  const amount = trade.isPriced && trade.usdAmount != null ? formatUsdCompact(trade.usdAmount) : "—";
  return <div className={`last-trade ${side}${compact ? " compact" : ""}`} key={trade.eventKey}>
    {!compact && <small>Last trade · {formatUtcClock(trade.blockTime)}</small>}
    <b>{side} {amount}</b>
  </div>;
}
