"use client";

import { useEffect, useRef } from "react";
import { ExternalLink, X } from "lucide-react";
import {
  formatUsdCompact,
  formatUtcClock,
  formatVenueBadge,
  shortMint,
} from "@/lib/orderblock/meteora-adapter";
import type { TradeTapeItem } from "@/types/meteora";

interface TradeTapeDrawerProps {
  marketLabel: string;
  open: boolean;
  tape: TradeTapeItem[];
  pinnedMint: string | null;
  pinnedSymbol: string | null;
  drawerRight: number | null;
  onClose: () => void;
  onClearPin: () => void;
}

export function tradeSide(item: TradeTapeItem, pinnedMint?: string | null) {
  const mint = pinnedMint || (item.quoteMint === item.mintIn ? item.mintOut :
    item.quoteMint === item.mintOut ? item.mintIn : null);
  if (mint === item.mintOut) return "buy";
  if (mint === item.mintIn) return "sell";
  return "swap";
}

export function TradeStrip({ tape, onOpen }: { tape: TradeTapeItem[]; onOpen: () => void }) {
  return (
    <button type="button" className="trade-strip" onClick={onOpen} aria-label="Open finalized trades">
      <strong>Trade tape</strong>
      {!tape.length && <span>Waiting for finalized swaps…</span>}
      {tape.slice(0, 10).map(item => {
        const side = tradeSide(item);
        const symbol = side === "buy" ? item.symbolOut : side === "sell" ? item.symbolIn :
          item.symbolIn + " → " + item.symbolOut;
        return (
          <span key={item.eventKey}>
            <b className={side}>{side}</b>
            {symbol} {item.isPriced && formatUsdCompact(item.usdAmount)}
            <em>{formatVenueBadge(item.venue)}</em>
          </span>
        );
      })}
    </button>
  );
}

function formatQty(val: number): string {
  if (!Number.isFinite(val)) return "—";
  if (val >= 1_000_000) return `${(val / 1_000_000).toFixed(2)}M`;
  if (val >= 1_000) return `${(val / 1_000).toFixed(2)}K`;
  if (val >= 1) return val.toFixed(2);
  return val.toFixed(4);
}

export function TradeTapeDrawer({
  marketLabel,
  open,
  tape,
  pinnedMint,
  pinnedSymbol,
  drawerRight,
  onClose,
  onClearPin,
}: TradeTapeDrawerProps) {
  const closeBtnRef = useRef<HTMLButtonElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;
    prevFocusRef.current = document.activeElement as HTMLElement | null;
    closeBtnRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      prevFocusRef.current?.focus();
    };
  }, [open, onClose]);

  if (!open) return null;

  // Deduplicate defensively by eventKey and cap rendered rows at 100
  const seen = new Set<string>();
  const rows: TradeTapeItem[] = [];
  for (const item of tape) {
    if (seen.has(item.eventKey)) continue;
    seen.add(item.eventKey);
    if (pinnedMint && item.mintIn !== pinnedMint && item.mintOut !== pinnedMint) {
      continue;
    }
    rows.push(item);
    if (rows.length >= 100) break;
  }

  return (
    <section
      id="obTapeDrawer"
      className="ob-tape-drawer"
      role="dialog"
      aria-labelledby="obTapeDrawerTitle"
      style={drawerRight !== null ? { right: `${drawerRight}px` } : undefined}
    >
      <header className="tape-hd">
        <div>
          <h3 id="obTapeDrawerTitle">TRADE TAPE · {marketLabel}</h3>
          <p>
            {pinnedMint ? (
              <>
                Filtered to <strong>{pinnedSymbol || shortMint(pinnedMint)}</strong>{" "}
                <button type="button" className="tape-clr" onClick={onClearPin}>
                  Show all
                </button>
              </>
            ) : (
              "Latest finalized swap executions across mainnet pools"
            )}
          </p>
        </div>
        <button
          type="button"
          ref={closeBtnRef}
          className="tape-close"
          onClick={onClose}
          aria-label="Close trade tape"
        >
          <X size={16} />
        </button>
      </header>

      <div className="tape-cols" role="row">
        <span role="columnheader">UTC</span>
        <span role="columnheader">DIR · PAIR</span>
        <span role="columnheader">SIZE</span>
        <span role="columnheader">USD</span>
        <span role="columnheader">POOL / TX</span>
      </div>

      <div className="tape-body" role="rowgroup">
        {rows.length === 0 ? (
          <div className="tape-empty">
            No decoded finalized swaps in tape yet. Live stream is listening…
          </div>
        ) : (
          rows.map((item) => {
            const side = tradeSide(item, pinnedMint);
            const dirLabel = side.toUpperCase();
            const dirCls = side === "swap" ? "neutral" : side;

            return (
              <div className="tape-row" key={item.eventKey} role="row">
                <span className="t-utc" role="cell">{formatUtcClock(item.blockTime).replace(" UTC", "")}</span>
                <span className="t-pair" role="cell">
                  <em className={`t-dir ${dirCls}`}>{dirLabel}</em>{" "}
                  <strong>{item.symbolIn}</strong>→<strong>{item.symbolOut}</strong>
                </span>
                <span className="t-sz" role="cell">
                  {formatQty(item.uiAmountIn)}→{formatQty(item.uiAmountOut)}
                </span>
                <span className="t-usd" role="cell">
                  {item.isPriced ? formatUsdCompact(item.usdAmount) : "—"}
                </span>
                <span className="t-links" role="cell">
                  <em style={{ opacity: 0.78, fontStyle: "normal", marginRight: "4px" }}>
                    {formatVenueBadge(item.venue)}
                  </em>
                  <span>{shortMint(item.poolPubkey)}</span>
                  <a
                    href={`https://solscan.io/tx/${encodeURIComponent(item.signature)}`}
                    target="_blank"
                    rel="noreferrer"
                    title={item.signature}
                    aria-label={`View transaction ${shortMint(item.signature)} on Solscan`}
                  >
                    <ExternalLink size={12} />
                  </a>
                </span>
              </div>
            );
          })
        )}
      </div>
    </section>
  );
}
