"use client";

import { LastTrade, TradeRate } from "./live-trades";

import { momentum, rate, windows } from "./card-metrics";
import { RollingWindows } from "./rolling-windows";

import { useEffect, useRef } from "react";
import {
  formatSignedPct,
  formatSignedUsdCompact,
  formatUsdCompact,
  formatUsdPrice,
  formatUtcClock,
  formatVenueName,
  makeMonogram,
  shortMint,
} from "@/lib/orderblock/meteora-adapter";
import type {
  FeedConnectionState,
  SnapshotPayload,
  TimeWindow,
  TokenDetailPayload,
  TokenRow,
} from "@/types/meteora";

interface MobileTerminalProps {
  snapshot: SnapshotPayload;
  detail: TokenDetailPayload | null;
  connectionState: FeedConnectionState;
  pinnedMint: string | null;
  loading?: boolean;
  onRetry?: () => void;
  onChangeWindow?: (window: TimeWindow) => void;
  onChangeMarket?: (market: string) => void;
  onSelectMint: (mint: string | null) => void;
}

export function MobileTerminal({
  snapshot,
  detail,
  connectionState,
  pinnedMint,
  loading = false,
  onRetry,
  onChangeWindow,
  onChangeMarket,
  onSelectMint,
}: MobileTerminalProps) {
  const pinnedRow: TokenRow | null = pinnedMint
    ? snapshot.searchUniverse.find((r) => r.mint === pinnedMint) ??
      snapshot.rows.find((r) => r.mint === pinnedMint) ??
      null
    : null;

  const activeDetail =
    pinnedRow && detail && detail.mint === pinnedRow.mint && detail.window === snapshot.window ? detail : null;

  const cards = snapshot.cards.length
    ? snapshot.cards.slice(0, 6)
    : snapshot.rows.slice(0, 6);
  const gridRows = snapshot.rows.slice(0, 40);

  const sheetCloseRef = useRef<HTMLButtonElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);
  const onSelectMintRef = useRef(onSelectMint);

  useEffect(() => {
    onSelectMintRef.current = onSelectMint;
  }, [onSelectMint]);

  useEffect(() => {
    if (!pinnedMint) return;
    prevFocusRef.current = document.activeElement as HTMLElement | null;
    sheetCloseRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onSelectMintRef.current(null);
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      prevFocusRef.current?.focus();
    };
  }, [pinnedMint]);

  const offlineEmpty = !loading && cards.length === 0 && gridRows.length === 0 && connectionState === "disconnected";
  const showEmpty = !loading && cards.length === 0 && gridRows.length === 0;

  return (
    <div
      className="ob-mobile-shell"
      role="region"
      aria-label="Solana market terminal"
      aria-busy={loading || undefined}
    >
      {/* Sticky Summary Header */}
      <header className="mob-hdr">
        <div className="mob-hdr-top">
          <div className="mob-venue">
            <span
              className={`mob-dot st-${connectionState}`}
              role="status"
              aria-label={`Feed ${connectionState}`}
            />
            <strong>{formatVenueName(snapshot.venue)}</strong>
            <span className="mob-sub">{snapshot.window}</span>
          </div>
          <span className="mob-utc">{formatUtcClock(snapshot.asOf)}</span>
        </div>
        <div className="mob-breadth">
          <div className="mob-bstat bull">
            <span>ADV</span>
            <b>{loading ? "—" : snapshot.breadth.advancing}</b>
          </div>
          <div className="mob-bstat bear">
            <span>DEC</span>
            <b>{loading ? "—" : snapshot.breadth.declining}</b>
          </div>
          <div className="mob-bstat">
            <span>VOL</span>
            <b>{loading ? "—" : formatUsdCompact(snapshot.venueVolumeUsd)}</b>
          </div>
          <div className="mob-bstat">
            <span>EXEC</span>
            <b>{loading ? "—" : snapshot.totalExecutions}</b>
          </div>
        </div>
      </header>

      {!loading && connectionState === "disconnected" && !offlineEmpty ? (
        <div className="mob-offline-banner" role="status">
          Offline · showing last known data while reconnecting
        </div>
      ) : null}

      {showEmpty ? (
        <section className="mob-empty" role="region" aria-label={offlineEmpty ? "Connection lost" : "No market data"}>
          <strong>{offlineEmpty ? "Connection lost" : `No swaps in the last ${snapshot.window}`}</strong>
          <p>
            {offlineEmpty
              ? "The live stream is offline. Last known data stays visible while reconnecting."
              : snapshot.market === "all"
                ? "The indexer has no finalized executions for this window yet."
                : "This venue has no indexed executions for the selected window."}
          </p>
          <div className="mob-empty-actions">
            {offlineEmpty
              ? onRetry && <button type="button" onClick={onRetry}>Retry</button>
              : windows
                  .filter((w) => w !== snapshot.window)
                  .map((w) => (
                    <button key={w} type="button" onClick={() => onChangeWindow?.(w)}>
                      Try {w}
                    </button>
                  ))}
            {!offlineEmpty && snapshot.market !== "all" && onChangeMarket ? (
              <button type="button" onClick={() => onChangeMarket("all")}>All Markets</button>
            ) : null}
          </div>
        </section>
      ) : null}

      {/* Scrollable Group Chips */}
      {!showEmpty && snapshot.groups.length > 0 ? (
        <div className="mob-chips">
          {snapshot.groups.slice(0, 10).map((g) => {
            const up = (g.returnPct ?? 0) >= 0;
            return (
              <div key={g.id} className={`mob-chip ${up ? "up" : "dn"}`}>
                <span>{g.label}</span>
                <b>{formatSignedPct(g.returnPct)}</b>
              </div>
            );
          })}
        </div>
      ) : null}

      {/* Featured Cards */}
      {!showEmpty && <section className="mob-sec">
        <div className="mob-sec-hd">
          <span role="heading" aria-level={2}>FEATURED FLOW ({loading ? "—" : cards.length})</span>
          <TradeRate />
          <span>{loading ? "SYNCING" : snapshot.completeness.toUpperCase()}</span>
        </div>
        <div className="mob-cards">
          {loading ? [0, 1, 2].map((idx) => (
            <div key={idx} className="mob-skel-card" aria-hidden="true">
              <i className="sk sk-line w35" />
              <i className="sk sk-line w60 tall" />
              <i className="sk sk-line w80" />
            </div>
          )) : cards.map((r, idx) => {
            const isBu = (r.returnPct ?? r.netFlowUsd) >= 0;
            return (
              <button
                type="button"
                key={r.mint}
                data-mint={r.mint}
                className={`mob-card ${isBu ? "buy" : "sell"}`}
                onClick={() => onSelectMint(r.mint)}
              >
                <div className="mob-card-top">
                  <div className="mob-card-id">
                    <span className="mob-pill">#{String(idx + 1).padStart(2, "0")}</span>
                    <span className="mob-mg">{makeMonogram(r.symbol, r.mint)}</span>
                    <div>
                      <div className="mob-sym">{r.symbol}</div>
                      <div className="mob-name">
                        {r.name} · {shortMint(r.mint)}
                      </div>
                    </div>
                  </div>
                  <div className="mob-card-px">
                    <div className="mob-pc">{momentum(r)}</div>
                    <div className="mob-ltp">{formatUsdPrice(r.priceUsd)}</div>
                  </div>
                </div>
                <LastTrade mint={r.mint} compact />
                <div className="mob-card-meta">
                  <span>BUY {formatUsdCompact(r.buyUsd)}</span>
                  <span>SELL {formatUsdCompact(r.sellUsd)}</span>
                  <span>NET {formatSignedUsdCompact(r.netFlowUsd)}</span>
                  <span>{r.swaps} sw</span>
                </div>
              </button>
            );
          })}
        </div>
      </section>}

      {/* Ranked Mosaic Grid */}
      {!showEmpty && <section className="mob-sec">
        <div className="mob-sec-hd">
          <span role="heading" aria-level={2}>RANKED UNIVERSE ({loading ? "—" : gridRows.length})</span>
          <span>{loading ? "—" : snapshot.breadth.totalObserved} SEEN</span>
        </div>
        <div className="mob-grid">
          {loading ? [0, 1, 2, 3].map((idx) => (
            <div key={idx} className="mob-skel-tile" aria-hidden="true">
              <i className="sk sk-line w45" />
              <i className="sk sk-line w65 tall" />
              <i className="sk sk-line w80" />
            </div>
          )) : gridRows.map((r, idx) => {
            const isBu = (r.returnPct ?? r.netFlowUsd) >= 0;
            return (
              <button
                type="button"
                key={r.mint}
                data-mint={r.mint}
                className={`mob-tile ${isBu ? "buy" : "sell"}`}
                onClick={() => onSelectMint(r.mint)}
              >
                <div className="mob-tile-r1">
                  <strong>{r.symbol}</strong>
                  <span>#{String(idx + 1).padStart(2, "0")}</span>
                </div>
                <div className="mob-tile-pc">{momentum(r)}</div>
                <div className="mob-tile-sub">
                  <span>{rate(r, snapshot)}/min</span>
                  <span>{r.swaps} sw</span>
                </div>
              </button>
            );
          })}
        </div>
      </section>}

      {/* Mobile Inspector Bottom Sheet */}
      {pinnedRow ? (
        <div id="mobInspectorSheet" className="mob-sheet" role="dialog" aria-label="Token Inspector">
          <div className="mob-sheet-hd">
            <div>
              <strong>{pinnedRow.symbol}</strong>{" "}
              <span>
                {pinnedRow.name} · {shortMint(pinnedRow.mint)}
              </span>
            </div>
            <button
              ref={sheetCloseRef}
              type="button"
              onClick={() => onSelectMint(null)}
              aria-label="Close token inspector"
            >
              ✕
            </button>
          </div>
          <RollingWindows
            key={snapshot.market + snapshot.window + pinnedRow.mint}
            row={pinnedRow}
            snapshot={snapshot}
            connectionState={connectionState}
          />
          <div className="coverage-note">Rolling · ◐ Partial · n = swaps · Minimum 10</div>
          <div className="mob-sheet-grid">
            <div>
              <label>PRICE</label>
              <span>{formatUsdPrice(pinnedRow.priceUsd)}</span>
            </div>
            <div>
              <label>RETURN</label>
              <span>{momentum(pinnedRow)}</span>
            </div>
            <div>
              <label>VWAP</label>
              <span>{formatUsdPrice(pinnedRow.vwapUsd ?? activeDetail?.vwapUsd)}</span>
            </div>
            <div>
              <label>NET FLOW</label>
              <span>{formatSignedUsdCompact(pinnedRow.netFlowUsd)}</span>
            </div>
            <div>
              <label>SWAPS / SIGS</label>
              <span>
                {activeDetail ? activeDetail.swapsCount : pinnedRow.swaps} /{" "}
                {activeDetail
                  ? activeDetail.uniqueSignaturesCount
                  : pinnedRow.uniqueSignatures}
              </span>
            </div>
            <div>
              <label>LIQUIDITY</label>
              <span>{formatUsdCompact(pinnedRow.liquidityUsd)}</span>
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
