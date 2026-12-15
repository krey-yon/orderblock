"use client";

import { useEffect, useState } from "react";
import type { FeedConnectionState, TimeWindow } from "@/types/meteora";
import {
  SKELETON_TICKET_SLOTS,
  SKELETON_TILE_SLOTS,
} from "@/lib/orderblock/meteora-adapter";
import { windows } from "./card-metrics";

const STALE_AFTER_SECS = 15;

export function StageSkeleton() {
  return (
    <div className="stage-skeleton" aria-hidden="true">
      {[0, 1, 2, 3, 4].map((idx) => (
        <div
          key={`chip-${idx}`}
          className="sk-chip"
          style={{ left: 72, top: 118 + idx * 30 }}
        >
          <i className="sk sk-line w60" />
          <i className="sk sk-line w28" />
        </div>
      ))}
      {SKELETON_TILE_SLOTS.map((slot, idx) => (
        <div
          key={`tile-${idx}`}
          className={`sk-tile c${slot.col}${slot.pk ? " pk" : ""}`}
          style={{
            left: `${slot.x}px`,
            top: `${slot.y}px`,
            width: `${slot.w}px`,
            height: `${slot.h}px`,
          }}
        >
          <i className="sk sk-line w45" />
          <i className="sk sk-line w70 tall" />
          <i className="sk sk-line w55" />
        </div>
      ))}
      {SKELETON_TICKET_SLOTS.map((slot, idx) => (
        <div
          key={`ticket-${idx}`}
          className={`sk-ticket${slot.hero ? " hero" : ""}`}
          style={{ left: "1368px", top: `${slot.top}px`, height: `${slot.h}px` }}
        >
          <div className="sk-ticket-head">
            <i className="sk sk-line w28" />
            <i className="sk sk-line w18" />
          </div>
          <div className="sk-ticket-body">
            <i className="sk sk-line w45 tall" />
            <i className="sk sk-line w28" />
          </div>
          <div className="sk-ticket-stats">
            <i className="sk sk-line w20" />
            <i className="sk sk-line w20" />
            <i className="sk sk-line w20" />
            <i className="sk sk-line w20" />
          </div>
        </div>
      ))}
    </div>
  );
}

interface StageEmptyProps {
  window: TimeWindow;
  market: string;
  marketLabel: string;
  partial?: boolean;
  offline?: boolean;
  onChangeWindow: (window: TimeWindow) => void;
  onChangeMarket?: (market: string) => void;
  onRetry?: () => void;
}

export function StageEmpty({
  window,
  market,
  marketLabel,
  partial,
  offline,
  onChangeWindow,
  onChangeMarket,
  onRetry,
}: StageEmptyProps) {
  const allMarkets = market === "all";
  const title = offline
    ? "Connection lost"
    : allMarkets
      ? `No swaps in the last ${window}`
      : `No swaps on ${marketLabel} in the last ${window}`;
  const body = offline
    ? "The live stream is offline. Last known data is kept on screen while the terminal reconnects."
    : allMarkets
      ? "The indexer has no finalized executions for this window yet. Try a wider window or wait for the next block."
      : "This venue has no indexed executions for the selected window. Try another window or switch back to All Markets.";

  return (
    <div
      className="term-empty"
      role="region"
      aria-label={offline ? "Connection lost" : "No market data for this window"}
    >
      <strong>{title}</strong>
      <p>{body}</p>
      {partial && !offline ? (
        <span className="term-empty-note">Coverage is still syncing.</span>
      ) : null}
      <div className="term-empty-actions">
        {offline
          ? onRetry && (
              <button type="button" onClick={onRetry}>
                Retry connection
              </button>
            )
          : windows
              .filter((w) => w !== window)
              .map((w) => (
                <button key={w} type="button" onClick={() => onChangeWindow(w)}>
                  Try {w}
                </button>
              ))}
        {!offline && !allMarkets && onChangeMarket ? (
          <button type="button" onClick={() => onChangeMarket("all")}>
            All Markets
          </button>
        ) : null}
      </div>
    </div>
  );
}

interface LiveStatusChipProps {
  connectionState: FeedConnectionState;
  asOf: number;
  lastUpdatedAt: number | null;
  reconnectAttempt: number;
  onRetry?: () => void;
}

export function LiveStatusChip({
  connectionState,
  asOf,
  lastUpdatedAt,
  reconnectAttempt,
  onRetry,
}: LiveStatusChipProps) {
  const [nowSec, setNowSec] = useState<number | null>(null);

  useEffect(() => {
    const tick = () => setNowSec(Math.floor(Date.now() / 1000));
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, []);

  const referenceSecs =
    asOf > 0
      ? asOf
      : lastUpdatedAt
        ? Math.floor(lastUpdatedAt / 1000)
        : null;
  const ageSecs =
    nowSec === null || referenceSecs === null
      ? null
      : Math.max(0, nowSec - referenceSecs);
  const disconnected = connectionState === "disconnected";
  const stale =
    connectionState === "current" && ageSecs !== null && ageSecs > STALE_AFTER_SECS;

  if (!disconnected && !stale) return null;

  const label = disconnected ? "OFFLINE" : "STALE";
  return (
    <div
      className={`term-status-chip ${disconnected ? "offline" : "stale"}`}
      role="status"
      title={
        disconnected
          ? "Live stream disconnected. Reconnecting automatically."
          : "No fresh market update in the expected interval."
      }
    >
      <i aria-hidden="true" />
      <span>
        {label}
        {ageSecs !== null ? ` · ${ageSecs}s` : ""}
        {disconnected && reconnectAttempt > 0 ? ` · retry ${reconnectAttempt}` : ""}
      </span>
      {onRetry ? (
        <button type="button" onClick={onRetry}>
          Retry
        </button>
      ) : null}
    </div>
  );
}
