"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { MarketIcon } from "@/components/orderblock/market-icon";
import { OrderBlockTerminal } from "@/components/orderblock/terminal";
import { createEmptySnapshot } from "@/lib/orderblock/meteora-adapter";
import { MeteoraSocketClient } from "@/lib/ws/meteora-socket";
import type {
  FeedConnectionState,
  MarketProgram,
  RankingMode,
  SnapshotPayload,
  TimeWindow,
  TokenDetailPayload,
  TradeTapeItem,
} from "@/types/meteora";
import type { ThemeMode } from "@/types/orderblock";

const DEFAULT_THEME: ThemeMode = "dark";

function protocolLabel(protocol: string) {
  return protocol.charAt(0).toUpperCase() + protocol.slice(1);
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
  const [snapshot, setSnapshot] = useState<SnapshotPayload | null>(initialSnapshot);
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
  const marketLabel = market === "all"
    ? "All Markets"
    : programs?.find((program) => program.id === market)?.label ?? protocolLabel(market);
  // Keep the empty snapshot identity stable between renders while a market
  // switch is in flight; otherwise every heartbeat re-runs the adapter and
  // every canvas effect on an empty stage.
  const currentSnapshot = useMemo(
    () =>
      snapshot?.market === market
        ? snapshot
        : createEmptySnapshot(windowVal, ranking, "synchronizing", market, marketLabel),
    [snapshot, market, windowVal, ranking, marketLabel],
  );
  const [detail, setDetail] = useState<TokenDetailPayload | null>(null);
  const [connectionState, setConnectionState] = useState<FeedConnectionState>(
    initialSnapshot ? initialSnapshot.completeness : "connecting",
  );
  const [lastUpdatedAt, setLastUpdatedAt] = useState<number | null>(null);

  const tradeQueue = useRef<TradeTapeItem[]>([]);
  const clientRef = useRef<MeteoraSocketClient | null>(null);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", DEFAULT_THEME);
  }, []);

  useEffect(() => {
    if (initialPrograms) return;
    const controller = new AbortController();
    let retry: ReturnType<typeof setTimeout> | null = null;
    const loadPrograms = async () => {
      retry = null;
      try {
        const response = await fetch("/api/v1/markets", { signal: controller.signal, cache: "no-store" });
        if (response.ok) {
          const catalog = (await response.json()) as MarketProgram[];
          if (!controller.signal.aborted) setPrograms(catalog);
          return;
        }
      } catch {
        if (controller.signal.aborted) return;
      }
      if (!controller.signal.aborted) retry = setTimeout(loadPrograms, 3000);
    };
    void loadPrograms();
    return () => {
      controller.abort();
      if (retry) clearTimeout(retry);
    };
  }, [initialPrograms]);

  useEffect(() => {
    const client = new MeteoraSocketClient(initialSnapshot, "all");
    clientRef.current = client;
    client.onTrades = (trades) => {
      if (!document.hidden) tradeQueue.current.push(...trades);
    };

    const unsub = client.subscribeListener((live) => {
      setSnapshot(live.snapshot);
      setDetail(live.detail);
      setConnectionState(live.connectionState);
      setLastUpdatedAt(live.lastUpdatedAt);
    });

    client.connect();
    return () => {
      client.onTrades = undefined;
      unsub();
      client.disconnect();
      clientRef.current = null;
    };
  }, [initialSnapshot]);

  const handleChangeMarket = (nextMarket: string) => {
    if (nextMarket === market) return;
    tradeQueue.current = [];
    setMarket(nextMarket);
    setDetail(null);
    clientRef.current?.setSubscription({ market: nextMarket });
  };

  const handleChangeWindow = (nextWindow: TimeWindow) => {
    tradeQueue.current = [];
    setWindowVal(nextWindow);
    clientRef.current?.setSubscription({ window: nextWindow });
  };

  const handleChangeRanking = (nextRanking: RankingMode) => {
    tradeQueue.current = [];
    setRanking(nextRanking);
    clientRef.current?.setSubscription({ ranking: nextRanking });
  };

  const handleInspectMint = (mint: string | null) => {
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
            </button>
          );
        })}
      </nav>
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
              tradeQueue={tradeQueue}
              snapshot={currentSnapshot}
              detail={detail}
              connectionState={connectionState}
              lastUpdatedAt={lastUpdatedAt}
              activeWindow={windowVal}
              activeRanking={ranking}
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
