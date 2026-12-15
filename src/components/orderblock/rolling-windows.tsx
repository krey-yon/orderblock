import { useEffect, useState } from "react";
import type {
  FeedConnectionState,
  SnapshotPayload,
  TimeWindow,
  TokenRow,
} from "@/types/meteora";
import { momentum, partial, rate, tone, windowLabel, windows, type Coverage } from "./card-metrics";

type WindowState =
  | { status: "loading" }
  | { status: "ready"; row: TokenRow; coverage: Coverage; stale: boolean }
  | { status: "empty"; coverage: Coverage; stale: boolean }
  | { status: "error" };

function loadingStates(): Record<TimeWindow, WindowState> {
  return Object.fromEntries(
    windows.map((window) => [window, { status: "loading" } satisfies WindowState]),
  ) as Record<TimeWindow, WindowState>;
}

function stateTitle(window: TimeWindow, state: WindowState, incomplete?: boolean) {
  const count = state.status === "ready" ? state.row.swaps : undefined;
  const base = windowLabel(window, count, incomplete);
  if (state.status === "loading") return `${base} · loading`;
  if (state.status === "error") return `${base} · unavailable`;
  if (state.status === "empty") {
    return state.stale ? `${base} · no data · stale` : `${base} · no data in this window`;
  }
  return state.stale ? `${base} · stale` : base;
}

export function RollingWindows({
  snapshot,
  row,
  connectionState,
}: {
  snapshot: SnapshotPayload;
  row: TokenRow;
  connectionState?: FeedConnectionState;
}) {
  const { market, ranking, window: current } = snapshot;
  const { mint } = row;
  const [others, setOthers] = useState<Record<TimeWindow, WindowState>>(loadingStates);
  useEffect(() => {
    const controller = new AbortController();
    async function refresh(window: TimeWindow) {
      const query = new URLSearchParams({ market, ranking, window, search: mint });
      let next: WindowState;
      try {
        const res = await fetch(`/api/v1/snapshot?${query}`, {
          signal: AbortSignal.any([controller.signal, AbortSignal.timeout(8000)]),
          cache: "no-store",
        });
        if (!res.ok) throw new Error(`snapshot ${res.status}`);
        const data: SnapshotPayload = await res.json();
        if (data.market !== market || data.window !== window) {
          throw new Error("snapshot scope mismatch");
        }
        const coverage: Coverage = {
          window,
          asOf: data.asOf,
          coverageStart: data.coverageStart,
          completeness: data.completeness,
        };
        const found = data.searchUniverse.find(r => r.mint === mint);
        next = found
          ? { status: "ready", row: found, coverage, stale: false }
          : { status: "empty", coverage, stale: false };
      } catch {
        next = { status: "error" };
      }
      if (controller.signal.aborted) return;
      setOthers(prev => {
        if (next.status !== "error") return { ...prev, [window]: next };
        const previous = prev[window];
        if (previous.status === "ready" || previous.status === "empty") {
          return { ...prev, [window]: { ...previous, stale: true } };
        }
        return { ...prev, [window]: next };
      });
    }
    const update = () => {
      if (!document.hidden) for (const w of windows) if (w !== current) void refresh(w);
    };
    update();
    const id = setInterval(update, 15000);
    return () => { controller.abort(); clearInterval(id); };
  }, [market, ranking, current, mint]);

  const selected: WindowState = {
    status: "ready",
    row,
    coverage: snapshot,
    stale: connectionState === "disconnected",
  };

  return <div className="window-list">
    {windows.map(w => {
      const state = w === current ? selected : others[w];
      const r = state.status === "ready" ? state.row : undefined;
      const coverage =
        state.status === "ready" || state.status === "empty" ? state.coverage : undefined;
      const incomplete = coverage ? partial(coverage) : undefined;
      const stale =
        (state.status === "ready" || state.status === "empty") && state.stale;
      const cellClass = [
        w === current ? "selected" : "",
        `is-${state.status}`,
        stale ? "is-stale" : "",
      ].filter(Boolean).join(" ");
      const statusClass = `window-status is-${state.status}${stale ? " is-stale" : ""}`;
      let statusText: string;
      if (state.status === "loading") statusText = "Loading…";
      else if (state.status === "error") statusText = "Unavailable";
      else if (state.status === "empty") statusText = stale ? "No data · stale" : "No data";
      else statusText = `${rate(state.row, state.coverage)}/min${state.stale ? " · stale" : ""}`;
      return <div key={w} className={cellClass}
        title={stateTitle(w, state, incomplete)}>
        <span>{w} {incomplete && <em>◐</em>}<small>n={r?.swaps ?? "—"}</small></span>
        <b style={{ color: tone(r && r.swaps >= 10 ? r.returnPct : null) }}>{r ? momentum(r) : "—"}</b>
        <small className={statusClass}>{statusText}</small>
      </div>;
    })}
  </div>;
}
