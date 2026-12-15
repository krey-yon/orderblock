"use client";

import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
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
  Terminal,
} from "lucide-react";
import { MarketIcon } from "@/components/orderblock/market-icon";
import {
  formatUsdCompact,
  formatUtcClock,
  formatVenueName,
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
  reconnectAttempt?: number;
  window: TimeWindow;
  ranking: RankingMode;
  searchOpen: boolean;
  tapeOpen: boolean;
  onChangeWindow: (w: TimeWindow) => void;
  onChangeRanking: (r: RankingMode) => void;
  onToggleSearch: () => void;
  onOpenPalette?: () => void;
  onToggleTape: () => void;
}

interface ReadinessInfo {
  ready: boolean;
  reasons: string[];
  lastBlockAgeSecs: number | null;
  unresolvedSlots: number;
  oldestGapAgeSecs: number | null;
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
  reconnectAttempt = 0,
  window: activeWindow,
  ranking,
  searchOpen,
  tapeOpen,
  onChangeWindow,
  onChangeRanking,
  onToggleSearch,
  onOpenPalette,
  onToggleTape,
}: FloatingDockProps) {
  const [marketsOpen, setMarketsOpen] = useState(false);
  const [infoOpen, setInfoOpen] = useState(false);
  const [readiness, setReadiness] = useState<ReadinessInfo | null>(null);
  const st = statusMeta(connectionState);
  const statusTitle =
    connectionState === "disconnected"
      ? `Live stream disconnected${reconnectAttempt > 0 ? ` · reconnect attempt ${reconnectAttempt}` : ""}`
      : formatVenueName(snapshot.venue);
  const dock = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const groups = dock.current?.querySelectorAll<HTMLElement>(".dock-group[role=group], .ob-market-tabs");
    if (!groups) return;
    const position = () => groups.forEach(group => {
      const active = group.querySelector<HTMLElement>('[aria-pressed="true"]');
      if (!active || !active.offsetWidth) return;
      group.style.setProperty("--tab-x", active.offsetLeft + active.offsetWidth / 2 - 8 + "px");
      group.style.setProperty("--tab-y", active.offsetTop + active.offsetHeight - 2 + "px");
    });
    position();
    const observer = new ResizeObserver(position);
    groups.forEach(group => observer.observe(group));
    return () => observer.disconnect();
  }, [activeWindow, ranking, snapshot.market, marketLabel, marketsOpen]);
  const prevInfoFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    let alive = true;
    const pollReady = async () => {
      try {
        const res = await fetch("/ready", { cache: "no-store" });
        const body = (await res.json()) as ReadinessInfo;
        if (alive && typeof body?.ready === "boolean") {
          setReadiness(body);
        }
      } catch {
        // Ignore transient readiness poll failures
      }
    };
    void pollReady();
    const timer = window.setInterval(pollReady, 10_000);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, []);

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
        ref={dock}
        className="ob-dock"
        onPointerDown={event => {
          const button = (event.target as Element).closest("button");
          if (!button || event.button !== 0 || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
          const rect = button.getBoundingClientRect();
          const clip = document.createElement("i");
          clip.className = "ripple-clip";
          clip.setAttribute("aria-hidden", "true");
          const ripple = document.createElement("i");
          ripple.className = "press-ripple";
          ripple.style.left = event.clientX - rect.left + "px";
          ripple.style.top = event.clientY - rect.top + "px";
          clip.append(ripple);
          button.append(clip);
          const animation = ripple.animate([{ transform: "scale(0)", opacity: .36 }, { transform: "scale(1)", opacity: 0 }],
            { duration: 380, easing: "ease-out" });
          animation.onfinish = animation.oncancel = () => clip.remove();
        }}
        aria-label="Market terminal controls"
      >
        <div className="dock-top">
          <div className="dock-brand" title="OrderBlock">
            <i aria-hidden="true" />
            <span>OrderBlock</span>
          </div>
          <button type="button" className="dock-btn dock-market-toggle"
            aria-expanded={marketsOpen} aria-controls="dockMarkets" aria-label={marketLabel} title={marketLabel}
            onClick={() => setMarketsOpen(!marketsOpen)}>
            <MarketIcon id={snapshot.market} label={marketLabel} size={14} />
          </button>
          <div id="dockMarkets" className={marketsOpen ? "dock-markets open" : "dock-markets"}>
            {marketsOpen ? marketControls : null}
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

          <div className="dock-grow" />

          <div
            className={`dock-status tone-${st.tone}`}
            role="status"
            aria-live="polite"
            title={statusTitle}
            aria-label={`Feed ${st.label}${connectionState === "disconnected" && reconnectAttempt > 0 ? `, reconnect attempt ${reconnectAttempt}` : ""}`}
          >
            <span className="dock-dot" aria-hidden="true" />
            <span className="dock-st-lbl">{st.label}</span>
            {readiness && readiness.unresolvedSlots > 0 ? (
              <span
                className="dock-utc"
                style={{ color: "var(--amber)", marginLeft: 4 }}
                title={`Unresolved slot gaps: ${readiness.unresolvedSlots}`}
              >
                · {readiness.unresolvedSlots.toLocaleString()} gaps
              </span>
            ) : null}
            <span className="dock-utc">
              {snapshot.asOf > 0 ? formatUtcClock(snapshot.asOf) : "—"}
            </span>
          </div>
        </div>

        <div className="dock-bottom">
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

            {onOpenPalette ? (
              <button
                type="button"
                className="dock-btn dock-action"
                onClick={onOpenPalette}
                title="Open command palette (Cmd+K / Ctrl+K)"
                aria-label="Open command palette"
              >
                <Terminal size={13} />
                <span>⌘K</span>
              </button>
            ) : null}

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
        </div>
      </aside>

      {infoOpen ? (
        <div
          id="dockTelemetry"
          className="dock-telemetry"
          role="dialog"
          aria-label="Venue Telemetry"
        >
          <div className="dt-hd">
            <strong>{formatVenueName(snapshot.venue)}</strong>
            <button type="button" onClick={() => setInfoOpen(false)} aria-label="Close venue telemetry">
              ✕
            </button>
          </div>
          <div className="dt-row">
            <span>As-Of UTC</span>
            <span>{formatUtcClock(snapshot.asOf)}</span>
          </div>
          <div className="dt-row">
            <span>Coverage Start</span>
            <span>{formatUtcClock(snapshot.coverageStart)}</span>
          </div>
          <div className="dt-row">
            <span>Venue Vol ({snapshot.window})</span>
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
          {readiness ? (
            <>
              <div className="dt-row">
                <span>Data Health</span>
                <span style={{ color: readiness.ready ? "var(--bull-hi)" : "var(--amber)" }}>
                  {readiness.ready ? "READY" : "CATCHING UP"}
                </span>
              </div>
              <div className="dt-row">
                <span>Block Lag / Gaps</span>
                <span>
                  {readiness.lastBlockAgeSecs !== null ? `${readiness.lastBlockAgeSecs}s` : "—"} /{" "}
                  {readiness.unresolvedSlots.toLocaleString()}
                </span>
              </div>
              <div className="dt-row">
                <span>Ops Telemetry</span>
                <a href="/admin" style={{ color: "var(--bull-hi)", textDecoration: "underline" }}>
                  Open /admin →
                </a>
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
