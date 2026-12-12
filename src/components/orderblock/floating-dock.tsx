"use client";

import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  Activity,
  ArrowDownRight,
  ArrowUpRight,
  BarChart3,
  Clock,
  Flame,
  Info,
  ListOrdered,
  Search,
} from "lucide-react";
import { MarketIcon } from "@/components/orderblock/market-icon";
import {
  formatUsdCompact,
  formatUtcClock,
  shortMint,
} from "@/lib/orderblock/meteora-adapter";
import type {
  FeedConnectionState,
  RankingMode,
  SnapshotPayload,
  TimeWindow,
} from "@/types/meteora";

const WINDOWS: TimeWindow[] = ["5m", "15m", "1h", "6h"];

const RANKINGS: Array<{
  id: RankingMode;
  label: string;
  shortLabel: string;
}> = [
  { id: "gainers", label: "Top Gainers", shortLabel: "Gain" },
  { id: "losers", label: "Top Losers", shortLabel: "Loss" },
  { id: "most_traded", label: "Most Traded", shortLabel: "Vol" },
  { id: "top_sellers", label: "Top Sellers", shortLabel: "Sell" },
];

interface FloatingDockProps {
  marketControls: ReactNode;
  marketLabel: string;
  snapshot: SnapshotPayload;
  connectionState: FeedConnectionState;
  lastUpdatedAt: number | null;
  window: TimeWindow;
  ranking: RankingMode;
  searchOpen: boolean;
  tapeOpen: boolean;
  dockLeft: number | null;
  drawerRight: number | null;
  onChangeWindow: (w: TimeWindow) => void;
  onChangeRanking: (r: RankingMode) => void;
  onToggleSearch: () => void;
  onToggleTape: () => void;
}

function statusMeta(state: FeedConnectionState): {
  label: string;
  tone: "live" | "warn" | "sync" | "off";
} {
  switch (state) {
    case "current":
      return { label: "CURRENT", tone: "live" };
    case "partial":
      return { label: "PARTIAL", tone: "warn" };
    case "synchronizing":
    case "connecting":
      return { label: "SYNCING", tone: "sync" };
    case "disconnected":
      return { label: "OFFLINE", tone: "off" };
  }
}

export function FloatingDock({
  marketControls,
  marketLabel,
  snapshot,
  connectionState,
  lastUpdatedAt,
  window: activeWindow,
  ranking,
  searchOpen,
  tapeOpen,
  dockLeft,
  drawerRight,
  onChangeWindow,
  onChangeRanking,
  onToggleSearch,
  onToggleTape,
}: FloatingDockProps) {
  const [marketsOpen, setMarketsOpen] = useState(false);
  const [infoOpen, setInfoOpen] = useState(false);
  const st = statusMeta(connectionState);
  const prevInfoFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!infoOpen) return;
    prevInfoFocusRef.current = document.activeElement as HTMLElement | null;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setInfoOpen(false);
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      prevInfoFocusRef.current?.focus();
    };
  }, [infoOpen]);

  const renderRankingIcon = (mode: RankingMode) => {
    switch (mode) {
      case "gainers":
        return <ArrowUpRight size={14} />;
      case "losers":
        return <ArrowDownRight size={14} />;
      case "most_traded":
        return <Flame size={14} />;
      case "top_sellers":
        return <BarChart3 size={14} />;
    }
  };

  return (
    <>
      <aside
        className="ob-dock"
        aria-label="Market terminal controls"
        style={
          dockLeft !== null
            ? { left: `${dockLeft}px`, right: "auto" }
            : undefined
        }
      >
        <div className="dock-brand"><i aria-hidden="true" />OrderBlock</div>
        <button type="button" className="dock-btn dock-market-toggle"
          aria-expanded={marketsOpen} aria-controls="dockMarkets" aria-label={marketLabel} title={marketLabel}
          onClick={() => setMarketsOpen(!marketsOpen)}>
          <MarketIcon id={snapshot.market} label={marketLabel} size={14} />
        </button>
        <div id="dockMarkets" className={marketsOpen ? "dock-markets open" : "dock-markets"}>
          {marketControls}
        </div>
        <div className={`dock-status tone-${st.tone}`} role="status" aria-live="polite" title={snapshot.venue}>
          <span className="dock-dot" aria-hidden="true" />
          <span className="dock-st-lbl">{st.label}</span>
          <span className="dock-utc">
            {snapshot.asOf > 0 ? formatUtcClock(snapshot.asOf) : "—"}
          </span>
        </div>

        <div className="dock-sep" />

        {/* Rolling Timeline Window Group */}
        <div className="dock-group" role="group" aria-label="Rolling time window">
          <div className="dock-group-hd">
            <Clock size={11} />
            <span>Window</span>
          </div>
          {WINDOWS.map((w) => (
            <button
              key={w}
              type="button"
              className={`dock-btn${activeWindow === w ? " active" : ""}`}
              onClick={() => onChangeWindow(w)}
              aria-pressed={activeWindow === w}
            >
              {w}
            </button>
          ))}
        </div>

        <div className="dock-sep" />

        {/* Ranking Mode Group */}
        <div className="dock-group" role="group" aria-label="Ranking mode">
          <div className="dock-group-hd">
            <Activity size={11} />
            <span>Ranking</span>
          </div>
          {RANKINGS.map((r) => (
            <button
              key={r.id}
              type="button"
              className={`dock-btn dock-rank${ranking === r.id ? " active" : ""}`}
              onClick={() => onChangeRanking(r.id)}
              aria-pressed={ranking === r.id}
              title={r.label}
            >
              {renderRankingIcon(r.id)}
              <span>{r.shortLabel}</span>
            </button>
          ))}
        </div>

        <div className="dock-sep" />

        {/* Utility Triggers */}
        <div className="dock-group dock-actions">
          <button
            type="button"
            data-dock-search-trigger
            className={`dock-btn dock-action${searchOpen ? " active" : ""}`}
            onClick={onToggleSearch}
            title="Search token by symbol, name, or mint (Cmd+K)"
            aria-label="Search token"
          >
            <Search size={14} />
            <span>Find</span>
          </button>

          <button
            type="button"
            className={`dock-btn dock-action${tapeOpen ? " active" : ""}`}
            onClick={() => { setInfoOpen(false); onToggleTape(); }}
            title="Toggle live trade tape"
            aria-label="Toggle live trade tape"
            aria-expanded={tapeOpen}
            aria-controls="obTapeDrawer"
          >
            <ListOrdered size={14} />
            <span>Tape</span>
            <em className="dock-badge">{snapshot.tape.length}</em>
          </button>

          <button
            type="button"
            className={`dock-btn dock-action${infoOpen ? " active" : ""}`}
            onClick={() => { if (tapeOpen) onToggleTape(); setInfoOpen(!infoOpen); }}
            title="Venue coverage & telemetry"
            aria-label="Venue coverage and telemetry"
            aria-expanded={infoOpen}
            aria-controls="dockTelemetry"
          >
            <Info size={14} />
            <span>Info</span>
          </button>
        </div>
      </aside>

      {infoOpen ? (
        <div
          id="dockTelemetry"
          className="dock-telemetry"
          role="dialog"
          aria-label="Venue Telemetry"
          style={
            drawerRight !== null ? { right: `${drawerRight}px` } : undefined
          }
        >
          <div className="dt-hd">
            <strong>{snapshot.venue}</strong>
            <button type="button" onClick={() => setInfoOpen(false)} aria-label="Close venue telemetry">
              ✕
            </button>
          </div>
          {snapshot.programId ? (
            <div className="dt-row">
              <span>Program</span>
              <span title={snapshot.programId}>{shortMint(snapshot.programId)}</span>
            </div>
          ) : null}
          {snapshot.idlVersion ? (
            <div className="dt-row">
              <span>IDL / SDK</span>
              <span>v{snapshot.idlVersion} · {snapshot.decoderCommit.slice(0, 8)}</span>
            </div>
          ) : null}
          <div className="dt-row">
            <span>As-Of UTC</span>
            <span>{formatUtcClock(snapshot.asOf)}</span>
          </div>
          <div className="dt-row">
            <span>Coverage Start</span>
            <span>{formatUtcClock(snapshot.coverageStart)}</span>
          </div>
          <div className="dt-row">
            <span>Venue Vol ({activeWindow})</span>
            <span>{formatUsdCompact(snapshot.venueVolumeUsd)}</span>
          </div>
          <div className="dt-row">
            <span>Venue Buy Share</span>
            <span>
              {snapshot.venueBuyShare !== null
                ? `${(snapshot.venueBuyShare * 100).toFixed(1)}%`
                : "—"}
            </span>
          </div>
          <div className="dt-row">
            <span>Executions / Sigs</span>
            <span>
              {snapshot.totalExecutions} / {snapshot.uniqueSignatures}
            </span>
          </div>
          <div className="dt-row">
            <span>Priced Share</span>
            <span>{(snapshot.pricedFraction * 100).toFixed(1)}%</span>
          </div>
          <div className="dt-row">
            <span>Breadth Eligible</span>
            <span>
              {snapshot.breadth.eligible} elig · {snapshot.breadth.excluded} excl
            </span>
          </div>
          <div className="dt-row">
            <span>Thresholds</span>
            <span>
              Liq ≥ {formatUsdCompact(snapshot.thresholds.minLiquidityUsd)} ·{" "}
              {snapshot.thresholds.minSwapsWindow}+ sw
            </span>
          </div>
          {snapshot.telemetry ? (
            <>
              <div className="dt-row">
                <span>Pending / Throttles</span>
                <span>
                  {snapshot.telemetry.pendingCount} /{" "}
                  {snapshot.telemetry.rpcThrottles}
                </span>
              </div>
              <div className="dt-row">
                <span>Pools / Mints</span>
                <span>
                  {snapshot.telemetry.poolsKnown.toLocaleString()} /{" "}
                  {snapshot.telemetry.mintsKnown.toLocaleString()}
                </span>
              </div>
            </>
          ) : null}
          {connectionState === "disconnected" && lastUpdatedAt ? (
            <div className="dt-warn">
              Stale · Last update{" "}
              {formatUtcClock(Math.floor(lastUpdatedAt / 1000))}
            </div>
          ) : null}
        </div>
      ) : null}
    </>
  );
}
