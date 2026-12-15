"use client";

import { LastTrade } from "./live-trades";

import { useEffect } from "react";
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
import type { FeedConnectionState, TokenDetailPayload, TokenRow, SnapshotPayload } from "@/types/meteora";
import { momentum, partial, rate, tone } from "./card-metrics";
import { RollingWindows } from "./rolling-windows";
import { X } from "lucide-react";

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
  snapshot: SnapshotPayload;
  connectionState?: FeedConnectionState;
  onClose: () => void;
}

export function InspectorPopup({ inspector, detail, snapshot, connectionState, onClose }: InspectorPopupProps) {
  const pinned = inspector?.pinned;
  useEffect(() => {
    if (!pinned) return;
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("keydown", escape);
    return () => document.removeEventListener("keydown", escape);
  }, [pinned, onClose]);
  if (!inspector) return <div id="inspector" />;

  const { row: r, anchorLeft, anchorTop, anchorWidth } = inspector;
  const activeDetail = detail?.mint === r.mint && detail.window === snapshot.window ? detail : null;
  const isBu = (r.returnPct ?? r.netFlowUsd) >= 0;
  const onRight = anchorLeft > 1200;
  const total = r.buyUsd + r.sellUsd;
  const buy = total ? Math.round(100 * r.buyUsd / total) : null;
  const cvd = r.directionalCvdUsd ?? activeDetail?.directionalCvdUsd;
  const ofi = r.ofiScore ?? activeDetail?.ofiScore;
  return (
    <div id="inspector" data-face={onRight ? "r" : "l"}
      className={`wide on${pinned ? " pinned" : ""} ${isBu ? "ob-bull" : "ob-bear"}`}
      role="region" aria-label={`Token inspector: ${r.symbol}`}
      style={{
        left: onRight ? anchorLeft - 556 : Math.min(1320, anchorLeft + anchorWidth + 16),
        top: Math.max(16, Math.min(pinned ? 284 : 720, anchorTop - 16)),
        width: 540,
      }}
      onClick={e => e.stopPropagation()}
    >
      <div className="h">
        <div className="mg" style={{background: isBu ? "#0E7A49" : "#A3172E"}}>{makeMonogram(r.symbol, r.mint)}</div>
        <div style={{minWidth: 0, flex: 1}}>
          <div className="t">{r.symbol}</div>
          <div className="n">{r.name} · {r.category} · {shortMint(r.mint)}</div>
        </div>
        {pinned && <button aria-label="Close inspector" onClick={onClose}><X size={20}/></button>}
      </div>
      <div className="inspect-price">
        <div>
          <strong>{formatUsdPrice(r.priceUsd)}</strong>
          <div style={{color: tone(r.swaps >= 10 ? r.returnPct : null)}}>{momentum(r)} · {snapshot.window} rolling</div>
        </div>
        <LastTrade mint={r.mint} />
      </div>
      {pinned ? <>
        <RollingWindows
          key={snapshot.market + snapshot.window + r.mint}
          snapshot={snapshot}
          row={r}
          connectionState={connectionState}
        />
        <div className="coverage-note">◐ Partial coverage · n = swaps · 10 needed for return and rate</div>
      </> : <div className="coverage-note">n={r.swaps} · {rate(r,snapshot)}/min {partial(snapshot) && "· ◐ Partial coverage"} · Click to compare windows</div>}
      <div className="row">
        <span style={{color: "var(--bull-hi)"}}>Buy {formatUsdCompact(r.buyUsd)} {buy != null && `· ${buy}%`}</span>
        <span style={{color: "var(--bear-hi)"}}>Sell {formatUsdCompact(r.sellUsd)}</span>
      </div>
      <div className="inspect-data">
        <span>Net flow<b style={{color: tone(r.netFlowUsd)}}>{formatSignedUsdCompact(r.netFlowUsd)}</b></span>
        <span>Liquidity<b>{formatUsdCompact(r.liquidityUsd)}</b></span>
        <span>VWAP<b>{formatUsdPrice(r.vwapUsd ?? activeDetail?.vwapUsd)}</b></span>
        <span>CVD ex-arb<b style={{color: tone(cvd)}}>{formatSignedUsdCompact(cvd)}</b></span>
        <span>OFI<b style={{color: tone(ofi)}}>{ofi == null ? "—" : formatSignedPct(ofi * 100)}</b></span>
        <span>Traders<b>{activeDetail?.distinctTradersCount || "—"}</b></span>
        {pinned && <>
          <span>Whale flow<b>{formatSignedUsdCompact(r.whaleNetFlowUsd ?? activeDetail?.whaleNetFlowUsd)}</b></span>
          <span>Sweeps / MEV<b>{r.sweepCount ?? activeDetail?.sweepCount ?? "—"} / {r.sandwichCount ?? activeDetail?.sandwichCount ?? "—"}</b></span>
          <span>Arb volume<b>{formatUsdCompact(r.arbVolumeUsd ?? activeDetail?.arbVolumeUsd)}</b></span>
        </>}
      </div>
      {pinned && <div className="inspect-details">
        <div className="coverage-note">{r.mint}</div>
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
      </div>}
    </div>
  );
}