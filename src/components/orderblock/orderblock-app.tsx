"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { MarketIcon } from "@/components/orderblock/market-icon";
import { OrderBlockTerminal } from "@/components/orderblock/terminal";
import { createEmptySnapshot, formatVenueName } from "@/lib/orderblock/meteora-adapter";
import {
  buildReplaySnapshot,
  buildReplayTokenDetail,
  REPLAY_FIXTURE_EPOCH,
  retimeReplaySnapshot,
} from "@/lib/orderblock/replay";
import { TradeStream } from "@/lib/orderblock/trade-stream";
import { MeteoraSocketClient } from "@/lib/ws/meteora-socket";
import type {
  FeedConnectionState,
  MarketProgram,
  RankingMode,
  SnapshotPayload,
  TimeWindow,
  TokenDetailPayload,
} from "@/types/meteora";
import type { ThemeMode } from "@/types/orderblock";

const DEFAULT_THEME: ThemeMode = "dark";

function protocolLabel(protocol: string) {
  return formatVenueName(protocol);
}

interface OrderBlockAppProps {
  initialSnapshot: SnapshotPayload | null;
  initialPrograms: MarketProgram[] | null;
  isFixtureMode?: boolean;
}

export function OrderBlockApp({
  initialSnapshot,
  initialPrograms,
  isFixtureMode = false,
}: OrderBlockAppProps) {
  const [windowVal, setWindowVal] = useState<TimeWindow>(
    initialSnapshot?.window ?? "5m",
  );
  const [ranking, setRanking] = useState<RankingMode>(
    initialSnapshot?.ranking ?? "gainers",
  );
  const [market, setMarket] = useState(initialSnapshot?.market ?? "all");
  const [programs, setPrograms] = useState(initialPrograms);
  const [catalogStatus, setCatalogStatus] = useState<"loaded" | "loading" | "fallback">(
    initialPrograms && initialPrograms.length > 0 ? "loaded" : "loading",
  );
  const [snapshot, setSnapshot] = useState<SnapshotPayload | null>(initialSnapshot);
  const [replayNowSec, setReplayNowSec] = useState<number | null>(null);
  const protocols = useMemo(
    () => [
      ...new Set(
        programs && programs.length > 0
          ? programs.map((program) => program.protocol)
          : ["meteora", "orca", "raydium"],
      ),
    ],
    [programs],
  );
  const availableMarkets = useMemo(
    () => [
      { id: "all", label: "All Markets" },
      ...protocols.map((id) => ({ id, label: protocolLabel(id) })),
    ],
    [protocols],
  );
  const rawMarketLabel = market === "all"
    ? "All Markets"
    : protocolLabel(programs?.find((program) => program.id === market)?.protocol ?? market);
  const marketLabel = formatVenueName(rawMarketLabel);
  // Fixture mode rebuilds every control combination locally from the committed
  // replay fixture. The clock only advances asOf so the preview never looks stale.
  const replayBase = useMemo(
    () =>
      isFixtureMode
        ? buildReplaySnapshot(
            { market, window: windowVal, ranking },
            REPLAY_FIXTURE_EPOCH,
          )
        : null,
    [isFixtureMode, market, windowVal, ranking],
  );
  const replaySnapshot = useMemo(() => {
    if (!replayBase) return null;
    const nowSec =
      replayNowSec ?? initialSnapshot?.asOf ?? REPLAY_FIXTURE_EPOCH;
    return retimeReplaySnapshot(replayBase, nowSec);
  }, [replayBase, replayNowSec, initialSnapshot?.asOf]);
  // Keep the previous window/ranking snapshot visible while the resubscribe is
  // in flight so switching windows updates in place instead of blanking the stage.
  // A market switch still clears immediately because the venue data changed.
  const currentSnapshot = useMemo(() => {
    if (isFixtureMode && replaySnapshot) return replaySnapshot;
    if (snapshot && snapshot.market === market) return snapshot;
    return createEmptySnapshot(windowVal, ranking, "synchronizing", market, marketLabel);
  }, [isFixtureMode, replaySnapshot, snapshot, market, windowVal, ranking, marketLabel]);
  const [detail, setDetail] = useState<TokenDetailPayload | null>(null);
  const [connectionState, setConnectionState] = useState<FeedConnectionState>(() =>
    isFixtureMode ? "current" : initialSnapshot ? initialSnapshot.completeness : "connecting",
  );
  const [lastUpdatedAt, setLastUpdatedAt] = useState<number | null>(null);
  const [reconnectAttempt, setReconnectAttempt] = useState(0);
  const hasLiveSnapshot = isFixtureMode
    ? replaySnapshot !== null
    : snapshot !== null && snapshot.market === market;

  const [stream] = useState(() => new TradeStream(initialSnapshot?.tape ?? []));
  const clientRef = useRef<MeteoraSocketClient | null>(null);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", DEFAULT_THEME);
  }, []);

  useEffect(() => {
    if (!isFixtureMode) return;
    const tick = () => setReplayNowSec(Math.floor(Date.now() / 1000));
    tick();
    const timer = window.setInterval(tick, 4000);
    document.addEventListener("visibilitychange", tick);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", tick);
    };
  }, [isFixtureMode]);

  useEffect(() => {
    if (!isFixtureMode || !replaySnapshot) return;
    stream.reset(replaySnapshot.tape);
  }, [isFixtureMode, replaySnapshot, stream]);

  useEffect(() => {
    if (isFixtureMode) return;
    // A running terminal can outlive a backend deployment. Refresh the catalog
    // after hydration and on tab return, retaining the last good list on failure.
    const controller = new AbortController();
    let retry: ReturnType<typeof setTimeout> | null = null;
    let loading = false;
    const loadPrograms = async () => {
      if (retry) clearTimeout(retry);
      retry = null;
      if (document.hidden || loading) return;
      loading = true;
      try {
        const response = await fetch("/api/v1/markets", { signal: controller.signal, cache: "no-store" });
        if (response.ok) {
          const catalog = (await response.json()) as MarketProgram[];
          if (!Array.isArray(catalog) || !catalog.length || !catalog.every(item => typeof item?.protocol === "string")) throw new Error("Invalid market catalog");
          if (controller.signal.aborted) return;
          setPrograms(catalog);
          setCatalogStatus("loaded");
          retry = setTimeout(loadPrograms, 60_000);
          return;
        }
      } catch {
        if (controller.signal.aborted) return;
      } finally {
        loading = false;
      }
      if (!controller.signal.aborted) {
        setCatalogStatus((prev) => (prev === "loaded" ? "loaded" : "fallback"));
        retry = setTimeout(loadPrograms, 3000);
      }
    };
    document.addEventListener("visibilitychange", loadPrograms);
    void loadPrograms();
    return () => {
      document.removeEventListener("visibilitychange", loadPrograms);
      controller.abort();
      if (retry) clearTimeout(retry);
    };
  }, [isFixtureMode]);

  useEffect(() => {
    if (isFixtureMode) return;
    const client = new MeteoraSocketClient(initialSnapshot, "all");
    clientRef.current = client;
    client.onTrades = stream.push;
    client.onTapeReset = stream.reset;

    const unsub = client.subscribeListener((live) => {
      setSnapshot(live.snapshot);
      setDetail(live.detail);
      setConnectionState(live.connectionState);
      setLastUpdatedAt(live.lastUpdatedAt);
      setReconnectAttempt(live.reconnectAttempt);
    });

    client.connect();
    return () => {
      client.onTrades = undefined;
      client.onTapeReset = undefined;
      unsub();
      client.disconnect();
      clientRef.current = null;
    };
  }, [initialSnapshot, isFixtureMode, stream]);

  const handleChangeMarket = (nextMarket: string) => {
    if (nextMarket === market) return;
    if (isFixtureMode) {
      setMarket(nextMarket);
      setDetail(null);
      return;
    }
    stream.reset([]);
    setMarket(nextMarket);
    setDetail(null);
    clientRef.current?.setSubscription({ market: nextMarket });
  };

  const handleChangeWindow = (nextWindow: TimeWindow) => {
    setWindowVal(nextWindow);
    if (isFixtureMode) {
      setDetail(null);
      return;
    }
    clientRef.current?.setSubscription({ window: nextWindow });
  };

  const handleChangeRanking = (nextRanking: RankingMode) => {
    setRanking(nextRanking);
    if (isFixtureMode) {
      setDetail(null);
      return;
    }
    clientRef.current?.setSubscription({ ranking: nextRanking });
  };

  const handleInspectMint = (mint: string | null) => {
    if (isFixtureMode) {
      setDetail(mint ? buildReplayTokenDetail(currentSnapshot, mint) : null);
      return;
    }
    clientRef.current?.inspectMint(mint);
  };

  const marketControls = (
    <div className="ob-market-controls">
      <nav className="ob-market-tabs" aria-label="Markets">
        {["all", ...protocols].map((item) => {
          const label = item === "all" ? "All Markets" : protocolLabel(item);
          return (
            <button
              key={item}
              type="button"
              aria-pressed={market === item}
              aria-label={label}
              title={label}
              onClick={() => handleChangeMarket(item)}
            >
              <MarketIcon id={item} label={label} />
              <span>{label}</span>
            </button>
          );
        })}
      </nav>
      {catalogStatus !== "loaded" ? (
        <span
          className="ob-mono"
          role="status"
          aria-live="polite"
          style={{ fontSize: 10, opacity: 0.72, whiteSpace: "nowrap" }}
          title="Synchronizing full DEX market catalog from backend"
        >
          {catalogStatus === "loading" ? "Syncing venues…" : "Fallback venues · retrying"}
        </span>
      ) : null}
    </div>
  );

  return (
    <div className="ob-shell flush">
      <main className="main">
        <div className="page ob-market-workspace">
          <div className="ob-market-content">
            <OrderBlockTerminal
              key={market}
              marketControls={marketControls}
              marketLabel={marketLabel}
              availableMarkets={availableMarkets}
              stream={stream}
              snapshot={currentSnapshot}
              detail={detail}
              connectionState={connectionState}
              lastUpdatedAt={
                isFixtureMode
                  ? replayNowSec !== null
                    ? replayNowSec * 1000
                    : initialSnapshot
                      ? initialSnapshot.asOf * 1000
                      : null
                  : lastUpdatedAt
              }
              reconnectAttempt={reconnectAttempt}
              loading={!hasLiveSnapshot}
              onRetry={() => clientRef.current?.retryNow()}
              activeWindow={windowVal}
              activeRanking={ranking}
              onChangeMarket={handleChangeMarket}
              onChangeWindow={handleChangeWindow}
              onChangeRanking={handleChangeRanking}
              onInspectMint={handleInspectMint}
              theme={DEFAULT_THEME}
              isFixtureMode={isFixtureMode}
            />
          </div>
        </div>
      </main>
    </div>
  );
}
