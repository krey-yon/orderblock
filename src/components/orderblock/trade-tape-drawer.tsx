"use client";

import { useLiveTape, TradeRate } from "./live-trades";
import { memo, useEffect, useMemo, useRef, useState, type RefObject } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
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
  loading?: boolean;
  disconnected?: boolean;
  pinnedMint: string | null;
  pinnedSymbol: string | null;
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

// Hold only the list being read. The terminal and its bounded live tape keep updating.
function useTapeScroll<T extends HTMLElement>(tape: TradeTapeItem[], externalRef?: RefObject<T | null>) {
  const internalRef = useRef<T>(null);
  const ref = externalRef ?? internalRef;
  const [held, setHeld] = useState<TradeTapeItem[] | null>(null);
  const follow = () => {
    if (ref.current) ref.current.scrollTop = 0;
    setHeld(null);
  };
  return {
    visibleTape: held ?? tape,
    scrollProps: {
      ref,
      onScroll: (event: React.UIEvent<T>) => {
        const atTop = event.currentTarget.scrollTop <= 1;
        if (atTop && held) setHeld(null);
        else if (!atTop && !held) setHeld(tape);
      },
    },
    resume: held && (
      <button type="button" className="tape-resume" onClick={follow}>
        ↑ Back to live
      </button>
    ),
  };
}

function TradeValue({ item }: { item: TradeTapeItem }) {
  return <>{item.isPriced && item.usdAmount != null ? formatUsdCompact(item.usdAmount) : "—"}</>;
}

const RecentRow = memo(function RecentRow({ item }: { item: TradeTapeItem }) {
  const side = tradeSide(item);
  const pair = `${item.symbolIn} → ${item.symbolOut}`;
  return (
    <li data-side={side} data-print={item.eventKey}>
      <a
        href={`https://solscan.io/tx/${encodeURIComponent(item.signature)}`}
        target="_blank"
        rel="noreferrer"
        title={`${pair} · View transaction on Solscan`}
      >
        <span className={side}>{side}</span>
        <strong>
          {pair}
          {item.isWhale ? <em style={{ marginLeft: 4, fontSize: 9, color: "var(--amber)" }}>W</em> : null}
          {item.isArb ? <em style={{ marginLeft: 4, fontSize: 9, opacity: 0.65 }}>ARB</em> : null}
          {item.isSandwich ? <em style={{ marginLeft: 4, fontSize: 9, color: "var(--bear-hi)" }}>MEV</em> : null}
        </strong>
        <b className={`print-usd ${side}`}><TradeValue item={item} /></b>
        <small>{formatVenueBadge(item.venue)}</small>
        <time>{formatUtcClock(item.blockTime)}</time>
      </a>
    </li>
  );
});

export const RecentTrades = memo(function RecentTrades({ width, loading = false, disconnected = false, onResize }: {
  width: number;
  loading?: boolean;
  disconnected?: boolean;
  onResize: (width: number) => void;
}) {
  const tape = useLiveTape();
  const { visibleTape, scrollProps, resume } = useTapeScroll<HTMLOListElement>(tape);
  const [dragging, setDragging] = useState(false);
  const dragRef = useRef<{ startX: number; startW: number } | null>(null);
  const rafRef = useRef(0);
  const showSkeleton = loading && visibleTape.length === 0;
  const showEmptyState = !loading && visibleTape.length === 0;

  useEffect(() => () => cancelAnimationFrame(rafRef.current), []);

  const clamp = (w: number) => Math.round(Math.min(Math.max(w, 160), 560));

  const moveTo = (clientX: number) => {
    const drag = dragRef.current;
    if (!drag) return;
    const next = clamp(drag.startW + clientX - drag.startX);
    cancelAnimationFrame(rafRef.current);
    rafRef.current = requestAnimationFrame(() => onResize(next));
  };

  const endDrag = () => {
    dragRef.current = null;
    setDragging(false);
    document.body.style.removeProperty("cursor");
    document.body.style.removeProperty("user-select");
  };

  return (
    <aside
      className={`recent-trades${dragging ? " dragging" : ""}`}
      style={{ width }}
      aria-label="Recent trades"
      aria-busy={loading || undefined}
    >
      <div
        className="recent-trades-resizer"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize recent trades"
        aria-valuemin={160}
        aria-valuemax={560}
        aria-valuenow={Math.round(width)}
        tabIndex={0}
        onPointerDown={(e) => {
          e.preventDefault();
          dragRef.current = { startX: e.clientX, startW: width };
          setDragging(true);
          document.body.style.cursor = "col-resize";
          document.body.style.userSelect = "none";
          e.currentTarget.setPointerCapture(e.pointerId);
        }}
        onPointerMove={(e) => moveTo(e.clientX)}
        onPointerUp={endDrag}
        onPointerCancel={endDrag}
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft") {
            e.preventDefault();
            onResize(clamp(width - 16));
          } else if (e.key === "ArrowRight") {
            e.preventDefault();
            onResize(clamp(width + 16));
          }
        }}
      />
      <div className="feed-title">Trades <TradeRate /></div>
      <ol {...scrollProps}>
        {showSkeleton
          ? Array.from({ length: 6 }, (_, idx) => (
              <li key={`sk-${idx}`} className="feed-skel" aria-hidden="true">
                <i className="sk sk-line w35" />
                <i className="sk sk-line w70 tall" />
                <i className="sk sk-line w45" />
              </li>
            ))
          : null}
        {showEmptyState && (
          <li className={disconnected ? "feed-state offline" : "feed-state"} role="status">
            {disconnected
              ? "Connection lost. Reconnecting…"
              : "Waiting for finalized swaps…"}
          </li>
        )}
        {!showSkeleton &&
          (resume ? visibleTape : visibleTape.slice(0, 56)).map(item =>
            <RecentRow key={item.eventKey} item={item} />
          )}
      </ol>
      {resume}
    </aside>
  );
});

export function TradeStrip({
  onOpen,
  loading = false,
  disconnected = false,
}: {
  onOpen: () => void;
  loading?: boolean;
  disconnected?: boolean;
}) {
  const tape = useLiveTape();
  return (
    <button
      type="button"
      className="trade-strip"
      onClick={onOpen}
      aria-label="Open finalized trades"
      aria-busy={loading || undefined}
    >
      <strong>Trade tape</strong>
      {!tape.length && (
        <span className="trade-strip-state" role="status">
          {loading
            ? "Loading live trades…"
            : disconnected
              ? "Connection lost · reconnecting…"
              : "Waiting for finalized swaps…"}
        </span>
      )}
      {tape.slice(0, 10).map(item => {
        const side = tradeSide(item);
        const symbol = side === "buy" ? item.symbolOut : side === "sell" ? item.symbolIn :
          item.symbolIn + " → " + item.symbolOut;
        return (
          <span key={item.eventKey} data-print={item.eventKey}>
            <b className={side}>{side}</b>
            <span className="print-value">{symbol} {item.isPriced && formatUsdCompact(item.usdAmount)}</span>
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

const TAPE_ROW_HEIGHT_PX = 34;

export function TradeTapeDrawer({
  marketLabel,
  open,
  loading = false,
  disconnected = false,
  pinnedMint,
  pinnedSymbol,
  onClose,
  onClearPin,
}: TradeTapeDrawerProps) {
  "use no memo";
  const tape = useLiveTape();
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const { visibleTape, scrollProps, resume } = useTapeScroll<HTMLDivElement>(tape, scrollRef);
  const [sideFilter, setSideFilter] = useState<"all" | "buy" | "sell">("all");
  const [signalFilter, setSignalFilter] = useState<"all" | "whale" | "sweep" | "mev">("all");
  const [hideArb, setHideArb] = useState(false);
  const [venueFilter, setVenueFilter] = useState<string>("all");
  const closeBtnRef = useRef<HTMLButtonElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  const venueOptions = useMemo(() => {
    const set = new Set<string>();
    for (const item of visibleTape) {
      if (item.venue) set.add(item.venue);
    }
    return [...set].sort();
  }, [visibleTape]);

  // Deduplicate defensively by eventKey and cap rendered rows at 400
  const rows = useMemo(() => {
    const seen = new Set<string>();
    const next: TradeTapeItem[] = [];
    for (const item of visibleTape) {
      if (seen.has(item.eventKey)) continue;
      seen.add(item.eventKey);
      if (pinnedMint && item.mintIn !== pinnedMint && item.mintOut !== pinnedMint) {
        continue;
      }
      if (hideArb && item.isArb) continue;
      if (venueFilter !== "all" && item.venue !== venueFilter) continue;
      if (signalFilter === "whale" && !item.isWhale) continue;
      if (signalFilter === "sweep" && !item.isSweep) continue;
      if (signalFilter === "mev" && !item.isSandwich) continue;
      const itemSide = tradeSide(item, pinnedMint);
      if (sideFilter !== "all" && itemSide !== sideFilter) continue;
      next.push(item);
      if (next.length >= 400) break;
    }
    return next;
  }, [visibleTape, pinnedMint, hideArb, venueFilter, signalFilter, sideFilter]);

  // TanStack Virtual returns unstable getters; opt out of React Compiler in this tight scroll loop
  // eslint-disable-next-line react-hooks/incompatible-library
  const rowVirtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => TAPE_ROW_HEIGHT_PX,
    getItemKey: (index) => rows[index]?.eventKey ?? index,
    overscan: 8,
  });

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

  const virtualItems = rowVirtualizer.getVirtualItems();
  const showSkeleton = loading && rows.length === 0;

  return (
    <section
      id="obTapeDrawer"
      className="ob-tape-drawer"
      role="dialog"
      aria-labelledby="obTapeDrawerTitle"
      aria-busy={loading || undefined}
    >
      <header className="tape-hd">
        <div>
          <h3 id="obTapeDrawerTitle">TRADE TAPE · {marketLabel} <TradeRate /></h3>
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

      {disconnected && rows.length > 0 ? (
        <div className="tape-banner offline" role="status">
          Offline · showing last known trades while reconnecting
        </div>
      ) : loading && rows.length > 0 ? (
        <div className="tape-banner syncing" role="status">
          Syncing live trade tape…
        </div>
      ) : null}

      <div
        style={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          gap: 6,
          padding: "7px 14px",
          borderBottom: "1px solid var(--hair)",
          font: "600 10px/1 var(--f-num)",
        }}
      >
        {(["all", "buy", "sell"] as const).map((sideOpt) => (
          <button
            key={sideOpt}
            type="button"
            className="tape-clr"
            aria-pressed={sideFilter === sideOpt}
            onClick={() => setSideFilter(sideOpt)}
            style={{
              opacity: sideFilter === sideOpt ? 1 : 0.6,
              borderColor: sideFilter === sideOpt ? "var(--ink-2)" : undefined,
            }}
          >
            {sideOpt.toUpperCase()}
          </button>
        ))}
        <span style={{ opacity: 0.3 }}>|</span>
        {(["all", "whale", "sweep", "mev"] as const).map((sigOpt) => (
          <button
            key={sigOpt}
            type="button"
            className="tape-clr"
            aria-pressed={signalFilter === sigOpt}
            onClick={() => setSignalFilter(sigOpt)}
            style={{
              opacity: signalFilter === sigOpt ? 1 : 0.6,
              borderColor: signalFilter === sigOpt ? "var(--amber)" : undefined,
            }}
          >
            {sigOpt === "all" ? "ALL FLOW" : sigOpt.toUpperCase()}
          </button>
        ))}
        <button
          type="button"
          className="tape-clr"
          aria-pressed={hideArb}
          onClick={() => setHideArb((prev) => !prev)}
          style={{
            opacity: hideArb ? 1 : 0.6,
            borderColor: hideArb ? "var(--bull-hi)" : undefined,
          }}
        >
          {hideArb ? "ARB HIDDEN" : "HIDE ARB"}
        </button>
        {venueOptions.length > 0 ? (
          <select
            aria-label="Filter trade tape by venue"
            value={venueFilter}
            onChange={(e) => setVenueFilter(e.target.value)}
            style={{
              marginLeft: "auto",
              background: "var(--panel)",
              color: "var(--ink)",
              border: "1px solid var(--hair)",
              borderRadius: 5,
              padding: "3px 6px",
              font: "600 10px/1.2 var(--f-num)",
            }}
          >
            <option value="all">All venues</option>
            {venueOptions.map((v) => (
              <option key={v} value={v}>
                {formatVenueBadge(v)}
              </option>
            ))}
          </select>
        ) : null}
      </div>

      <div className="tape-cols" role="row">
        <span role="columnheader">UTC</span>
        <span role="columnheader">DIR · PAIR</span>
        <span role="columnheader">SIZE</span>
        <span role="columnheader">USD</span>
        <span role="columnheader">POOL / TX</span>
      </div>

      <div className="tape-body" role="rowgroup" {...scrollProps}>
        {showSkeleton ? (
          <div className="tape-skeleton" aria-hidden="true">
            {Array.from({ length: 6 }, (_, idx) => (
              <div key={idx} className="tape-skel-row">
                <i className="sk sk-line w70" />
                <i className="sk sk-line w60 tall" />
                <i className="sk sk-line w80" />
                <i className="sk sk-line w70" />
                <i className="sk sk-line w50" />
              </div>
            ))}
          </div>
        ) : rows.length === 0 ? (
          <div className={`tape-empty${disconnected ? " offline" : ""}`} role="status">
            {disconnected
              ? "Connection lost. Reconnecting…"
              : "No decoded finalized swaps in tape yet. Live stream is listening…"}
          </div>
        ) : (
          <div
            role="presentation"
            style={{
              height: `${rowVirtualizer.getTotalSize()}px`,
              position: "relative",
              width: "100%",
            }}
          >
            {virtualItems.map((virtualRow) => {
              const item = rows[virtualRow.index];
              if (!item) return null;
              const side = tradeSide(item, pinnedMint);
              const dirLabel = side.toUpperCase();
              const dirCls = side === "swap" ? "neutral" : side;

              return (
                <div
                  className="tape-row"
                  key={item.eventKey}
                  data-index={virtualRow.index}
                  data-print={item.eventKey}
                  data-side={side}
                  role="row"
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: `${virtualRow.size}px`,
                    transform: `translateY(${virtualRow.start}px)`,
                  }}
                >
                  <span className="t-utc" role="cell">{formatUtcClock(item.blockTime).replace(" UTC", "")}</span>
                  <span className="t-pair" role="cell">
                    <em className={`t-dir ${dirCls}`}>{dirLabel}</em>{" "}
                    <strong>{item.symbolIn}</strong>→<strong>{item.symbolOut}</strong>
                    {item.isWhale ? (
                      <em className="t-dir" style={{ marginLeft: 5, color: "var(--amber)", borderColor: "var(--amber)" }}>
                        WHALE
                      </em>
                    ) : null}
                    {item.isSweep ? (
                      <em className="t-dir" style={{ marginLeft: 4, color: "var(--bull-hi)", borderColor: "var(--bull-hi)" }}>
                        SWEEP
                      </em>
                    ) : null}
                    {item.isArb ? (
                      <em className="t-dir neutral" style={{ marginLeft: 4, opacity: 0.75 }}>
                        ARB
                      </em>
                    ) : null}
                    {item.isSandwich ? (
                      <em className="t-dir sell" style={{ marginLeft: 4 }}>
                        MEV
                      </em>
                    ) : null}
                  </span>
                  <span className="t-sz" role="cell">
                    {formatQty(item.uiAmountIn)}→{formatQty(item.uiAmountOut)}
                  </span>
                  <span className={`t-usd print-usd ${side}`} role="cell">
                    <TradeValue item={item} />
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
            })}
          </div>
        )}
      </div>
      {resume}
    </section>
  );
}
