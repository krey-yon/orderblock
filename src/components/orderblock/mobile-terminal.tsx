"use client";

import { useEffect, useRef } from "react";
import {
  formatSignedPct,
  formatSignedUsdCompact,
  formatUsdCompact,
  formatUsdPrice,
  formatUtcClock,
  makeMonogram,
  shortMint,
} from "@/lib/orderblock/meteora-adapter";
import type {
  FeedConnectionState,
  SnapshotPayload,
  TokenDetailPayload,
  TokenRow,
} from "@/types/meteora";

interface MobileTerminalProps {
  snapshot: SnapshotPayload;
  detail: TokenDetailPayload | null;
  connectionState: FeedConnectionState;
  pinnedMint: string | null;
  onSelectMint: (mint: string | null) => void;
}

export function MobileTerminal({
  snapshot,
  detail,
  connectionState,
  pinnedMint,
  onSelectMint,
}: MobileTerminalProps) {
  const pinnedRow: TokenRow | null = pinnedMint
    ? snapshot.searchUniverse.find((r) => r.mint === pinnedMint) ??
      snapshot.rows.find((r) => r.mint === pinnedMint) ??
      null
    : null;

  const activeDetail =
    pinnedRow && detail && detail.mint === pinnedRow.mint ? detail : null;

  const cards = snapshot.cards.length
    ? snapshot.cards.slice(0, 6)
    : snapshot.rows.slice(0, 6);
  const gridRows = snapshot.rows.slice(0, 40);

  const sheetCloseRef = useRef<HTMLButtonElement | null>(null);
  const prevFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!pinnedMint) return;
    prevFocusRef.current = document.activeElement as HTMLElement | null;
    sheetCloseRef.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onSelectMint(null);
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      prevFocusRef.current?.focus();
    };
  }, [pinnedMint, onSelectMint]);

  return (
    <div className="ob-mobile-shell" role="region" aria-label="Solana market terminal">
      {/* Sticky Summary Header */}
      <header className="mob-hdr">
        <div className="mob-hdr-top">
          <div className="mob-venue">
            <span
              className={`mob-dot st-${connectionState}`}
              role="status"
              aria-label={`Feed ${connectionState}`}
            />
            <strong>{snapshot.venue.replace("Solana Mainnet · ", "").split(" (")[0]}</strong>
            <span className="mob-sub">{snapshot.window}</span>
          </div>
          <span className="mob-utc">{formatUtcClock(snapshot.asOf)}</span>
        </div>
        <div className="mob-breadth">
          <div className="mob-bstat bull">
            <span>ADV</span>
            <b>{snapshot.breadth.advancing}</b>
          </div>
          <div className="mob-bstat bear">
            <span>DEC</span>
            <b>{snapshot.breadth.declining}</b>
          </div>
          <div className="mob-bstat">
            <span>VOL</span>
            <b>{formatUsdCompact(snapshot.venueVolumeUsd)}</b>
          </div>
          <div className="mob-bstat">
            <span>EXEC</span>
            <b>{snapshot.totalExecutions}</b>
          </div>
        </div>
      </header>

      {/* Scrollable Group Chips */}
      {snapshot.groups.length > 0 ? (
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
      <section className="mob-sec">
        <div className="mob-sec-hd">
          <span role="heading" aria-level={2}>FEATURED FLOW ({cards.length})</span>
          <span>{snapshot.completeness.toUpperCase()}</span>
        </div>
        <div className="mob-cards">
          {cards.map((r, idx) => {
            const isBu = (r.returnPct ?? r.netFlowUsd) >= 0;
            const totalFlow = r.buyUsd + r.sellUsd;
            const buyPct =
              totalFlow > 0 ? Math.round((r.buyUsd / totalFlow) * 100) : 50;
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
                    <div className="mob-pc">{formatSignedPct(r.returnPct)}</div>
                    <div className="mob-ltp">{formatUsdPrice(r.priceUsd)}</div>
                  </div>
                </div>
                <div className="mob-card-bar">
                  <i style={{ width: `${buyPct}%` }} />
                </div>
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
      </section>

      {/* Ranked Mosaic Grid */}
      <section className="mob-sec">
        <div className="mob-sec-hd">
          <span role="heading" aria-level={2}>RANKED UNIVERSE ({gridRows.length})</span>
          <span>{snapshot.breadth.totalObserved} SEEN</span>
        </div>
        <div className="mob-grid">
          {gridRows.map((r, idx) => {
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
                <div className="mob-tile-pc">{formatSignedPct(r.returnPct)}</div>
                <div className="mob-tile-sub">
                  <span>{formatUsdCompact(r.volumeUsd)} vol</span>
                  <span>{r.swaps} sw</span>
                </div>
              </button>
            );
          })}
        </div>
      </section>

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
          <div className="mob-sheet-grid">
            <div>
              <label>PRICE</label>
              <span>{formatUsdPrice(pinnedRow.priceUsd)}</span>
            </div>
            <div>
              <label>RETURN</label>
              <span>{formatSignedPct(pinnedRow.returnPct)}</span>
            </div>
            <div>
              <label>VWAP</label>
              <span>{formatUsdPrice(activeDetail?.vwapUsd)}</span>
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
