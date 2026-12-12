"use client";

import { useEffect, useRef, useState } from "react";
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
    initialSnapshot?.window ?? "1h",
  );
  const [ranking, setRanking] = useState<RankingMode>(
    initialSnapshot?.ranking ?? "gainers",
  );
  const [market, setMarket] = useState(initialSnapshot?.market ?? "all");
  const [programs, setPrograms] = useState(initialPrograms);
  const [snapshot, setSnapshot] = useState<SnapshotPayload | null>(initialSnapshot);
  const protocol = programs?.find((program) => program.id === market)?.protocol ?? market;
  const protocols = [...new Set(["meteora", "orca", "raydium", ...(programs ?? []).map((program) => program.protocol)])];
  const marketLabel = market === "all"
    ? "All Markets"
    : programs?.find((program) => program.id === market)?.label ?? protocolLabel(market);
  const currentSnapshot = snapshot?.market === market
    ? snapshot
    : createEmptySnapshot(windowVal, ranking, "synchronizing", market, marketLabel);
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
    const loadPrograms = async () => {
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
      if (!controller.signal.aborted) setTimeout(loadPrograms, 3000);
    };
    void loadPrograms();
    return () => controller.abort();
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
        <button type="button" aria-pressed={market === "all"} onClick={() => handleChangeMarket("all")}>
          All Markets
        </button>
        {protocols.map((item) => (
          <button key={item} type="button" aria-pressed={protocol === item} onClick={() => handleChangeMarket(item)}>
            {protocolLabel(item)}
          </button>
        ))}
      </nav>
      {market !== "all" && programs?.some((program) => program.protocol === protocol) && (
        <nav className="ob-market-tabs ob-market-programs" aria-label={`${protocolLabel(protocol)} markets`}>
          <button type="button" aria-pressed={market === protocol} onClick={() => handleChangeMarket(protocol)}>
            All {protocolLabel(protocol)}
          </button>
          {programs.filter((program) => program.protocol === protocol).map((program) => (
            <button key={program.id} type="button" aria-pressed={market === program.id}
              title={program.programId} onClick={() => handleChangeMarket(program.id)}>
              {program.label}
            </button>
          ))}
        </nav>
      )}
    </div>
  );

  return (
    <div className="ob-shell flush">
      <div className="main">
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
      </div>
    </div>
  );
}
