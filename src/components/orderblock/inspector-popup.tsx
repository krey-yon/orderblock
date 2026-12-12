"use client";

import { useEffect, useRef } from "react";
import {
  drawInspectorChart,
  drawInspectorSparkline,
} from "@/components/orderblock/canvas-drawers";
import {
  formatSignedPct,
  formatSignedUsdCompact,
  formatUsdCompact,
  formatUsdPrice,
  formatUtcClock,
  formatVenueBadge,
  makeMonogram,
  shortMint,
} from "@/lib/orderblock/meteora-adapter";
import type { TokenDetailPayload, TokenRow } from "@/types/meteora";
import type { ThemeMode } from "@/types/orderblock";

export interface InspectorState {
  row: TokenRow;
  anchorLeft: number;
  anchorTop: number;
  anchorWidth: number;
  pinned: boolean;
}

interface InspectorPopupProps {
  inspector: InspectorState | null;
  detail: TokenDetailPayload | null;
  theme: ThemeMode;
}

export function InspectorPopup({
  inspector,
  detail,
  theme,
}: InspectorPopupProps) {
  const spkRef = useRef<HTMLCanvasElement | null>(null);
  const chartRef = useRef<HTMLCanvasElement | null>(null);

  const activeDetail =
    inspector && detail && detail.mint === inspector.row.mint ? detail : null;

  useEffect(() => {
    if (!inspector) return;
    if (spkRef.current) {
      drawInspectorSparkline(spkRef.current, inspector.row, theme);
    }
    if (chartRef.current) {
      drawInspectorChart(chartRef.current, inspector.row, activeDetail, theme);
    }
  }, [inspector, activeDetail, theme]);

  if (!inspector) {
    return <div id="inspector" />;
  }

  const { row: r, anchorLeft, anchorTop, anchorWidth, pinned } = inspector;
  const isBu = (r.returnPct ?? r.netFlowUsd) >= 0;
  const hiRgb = isBu
    ? theme === "light"
      ? "8,122,74"
      : "124,255,196"
    : theme === "light"
      ? "194,29,60"
      : "255,154,168";
  const grad = isBu ? "#0E7A49" : "#A3172E";
  const mgText = makeMonogram(r.symbol, r.mint);

  const onRight = anchorLeft > 1200;
  const inspLeft = onRight
    ? Math.max(16, anchorLeft - 560)
    : Math.min(1320, anchorLeft + anchorWidth + 16);
  const inspTop = Math.max(16, Math.min(pinned ? 390 : 620, anchorTop - 16));

  return (
    <div
      id="inspector"
      data-face={onRight ? "r" : "l"}
      className={`wide on${pinned ? " pinned" : ""} ${isBu ? "ob-bull" : "ob-bear"}`}
      role="region"
      aria-label={`Token inspector: ${r.symbol}`}
      style={{
        left: `${inspLeft}px`,
        top: `${inspTop}px`,
        width: "540px",
      }}
      onClick={(e) => e.stopPropagation()}
    >
      <div className="h">
        <div
          className="mg"
          style={{
            background: `linear-gradient(135deg,${grad},#0A0F17)`,
          }}
        >
          {mgText}
        </div>
        <div style={{ minWidth: 0 }}>
          <div className="t">{r.symbol}</div>
          <div className="n">
            {r.name} · {r.category} · {shortMint(r.mint)}
          </div>
        </div>
      </div>

      <div className="row px">
        <span className="lp">{formatUsdPrice(r.priceUsd)}</span>
        <span style={{ color: `rgb(${hiRgb})` }}>
          {formatSignedPct(r.returnPct)} · {formatUsdCompact(r.volumeUsd)} VOL
        </span>
      </div>

      <div className="g2">
        <div className="row">
          <span className="k">VWAP</span>
          <span>{formatUsdPrice(activeDetail?.vwapUsd)}</span>
        </div>
        <div className="row">
          <span className="k">NET FLOW</span>
          <span style={{ color: `rgb(${hiRgb})` }}>
            {formatSignedUsdCompact(r.netFlowUsd)}
          </span>
        </div>
        <div className="row">
          <span className="k">BUY / SELL</span>
          <span>
            {formatUsdCompact(r.buyUsd)} / {formatUsdCompact(r.sellUsd)}
          </span>
        </div>
        <div className="row">
          <span className="k">EXEC / SIGS</span>
          <span>
            {activeDetail ? activeDetail.swapsCount : r.swaps} /{" "}
            {activeDetail ? activeDetail.uniqueSignaturesCount : r.uniqueSignatures}
          </span>
        </div>
        <div className="row">
          <span className="k">TRADERS</span>
          <span>
            {activeDetail && activeDetail.distinctTradersCount > 0
              ? activeDetail.distinctTradersCount
              : "—"}
          </span>
        </div>
        <div className="row">
          <span className="k">LIQUIDITY</span>
          <span>{formatUsdCompact(r.liquidityUsd)}</span>
        </div>
        <div className="row note full">
          <span className="k">MINT</span>
          <span style={{ fontFamily: "var(--f-num)", fontSize: "0.88em" }}>
            {r.mint}
          </span>
        </div>
      </div>

      <canvas
        ref={spkRef}
        className="spk"
        aria-hidden="true"
        width={177}
        height={34}
        style={{ width: "124px", height: "24px" }}
      />

      <div
        className={`ichart ${isBu ? "ob-bull" : "ob-bear"}`}
        style={{ width: "510px", height: "160px" }}
      >
        <canvas
          ref={chartRef}
          aria-hidden="true"
          width={728}
          height={228}
          style={{ width: "510px", height: "160px" }}
        />
      </div>

      {activeDetail && activeDetail.poolContributions.length > 0 ? (
        <div style={{ marginTop: "8px" }}>
          <div className="row">
            <span className="k">POOL CONTRIBUTIONS</span>
            <span className="k">SWAPS · VOL</span>
          </div>
          {activeDetail.poolContributions.slice(0, 3).map((p) => (
            <div className="row" key={p.poolPubkey}>
              <span>
                {p.pairLabel} · {formatVenueBadge(p.venue)}
                {p.binStep !== null && p.binStep > 0 ? ` (${p.binStep}bps)` : ""}
              </span>
              <span>
                {p.swaps} · {formatUsdCompact(p.volumeUsd)}
              </span>
            </div>
          ))}
        </div>
      ) : null}

      {activeDetail && activeDetail.recentSwaps.length > 0 ? (
        <div style={{ marginTop: "8px" }}>
          <div className="row">
            <span className="k">LATEST SWAPS</span>
            <span className="k">USD · TX</span>
          </div>
          {activeDetail.recentSwaps.slice(0, 4).map((sw) => {
            const isBuy = sw.mintOut === r.mint;
            return (
              <div className="row" key={sw.eventKey}>
                <span style={{ color: isBuy ? "var(--bull-hi)" : "var(--bear-hi)" }}>
                  {isBuy ? "BUY" : "SELL"} · {sw.symbolIn}→{sw.symbolOut} ·{" "}
                  {formatUtcClock(sw.blockTime)}
                </span>
                <span>
                  {formatUsdCompact(sw.usdAmount)}{" "}
                  <a
                    href={`https://solscan.io/tx/${encodeURIComponent(sw.signature)}`}
                    target="_blank"
                    rel="noreferrer"
                    style={{
                      color: "var(--ink-2)",
                      textDecoration: "underline",
                    }}
                  >
                    {shortMint(sw.signature)}
                  </a>
                </span>
              </div>
            );
          })}
        </div>
      ) : null}
    </div>
  );
}
