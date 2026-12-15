import { Suspense } from "react";
import { connection } from "next/server";
import { OrderBlockApp } from "@/components/orderblock/orderblock-app";
import {
  buildReplaySnapshot,
  REPLAY_FIXTURE_PROGRAMS,
} from "@/lib/orderblock/replay";
import type { MarketProgram, SnapshotPayload } from "@/types/meteora";

interface ServerCacheEntry {
  at: number;
  data: unknown;
}

const SERVER_CACHE_LIMIT = 16;
const marketDataCache = new Map<string, ServerCacheEntry>();
const marketDataInflight = new Map<string, Promise<unknown>>();

function rememberServerEntry(key: string, data: unknown) {
  if (marketDataCache.size >= SERVER_CACHE_LIMIT) {
    const oldest = marketDataCache.keys().next().value;
    if (oldest !== undefined) marketDataCache.delete(oldest);
  }
  marketDataCache.set(key, { at: Date.now(), data });
}

async function loadMarketData<T>(
  path: string,
  ttlMs: number,
  staleFallbackMs: number,
): Promise<T | null> {
  const base = process.env.BACKEND_INTERNAL_URL || "http://127.0.0.1:3000";
  const url = `${base}/api/v1/${path}`;
  const cached = marketDataCache.get(url);
  if (cached && Date.now() - cached.at < ttlMs) return cached.data as T;

  const pending = marketDataInflight.get(url);
  if (pending) return pending as Promise<T | null>;

  const request = (async (): Promise<T | null> => {
    try {
      const res = await fetch(url, {
        cache: "no-store",
        signal: AbortSignal.timeout(2500),
      });
      if (!res.ok) throw new Error(`backend ${res.status}`);
      const data = (await res.json()) as T;
      rememberServerEntry(url, data);
      return data;
    } catch {
      if (cached && Date.now() - cached.at <= staleFallbackMs) {
        return cached.data as T;
      }
      return null;
    } finally {
      marketDataInflight.delete(url);
    }
  })();

  marketDataInflight.set(url, request);
  return request;
}

async function HydratedOrderBlock({
  searchParamsPromise,
}: {
  searchParamsPromise: Promise<{ fixture?: string }>;
}) {
  await connection();
  const sp = await searchParamsPromise;
  const isFixtureMode = sp?.fixture === "1";
  if (isFixtureMode) {
    const initialSnapshot = buildReplaySnapshot({
      market: "all",
      window: "5m",
      ranking: "gainers",
    });
    return (
      <OrderBlockApp
        initialSnapshot={initialSnapshot}
        initialPrograms={REPLAY_FIXTURE_PROGRAMS}
        isFixtureMode
      />
    );
  }
  const [initialSnapshot, programs] = await Promise.all([
    loadMarketData<SnapshotPayload>(
      "snapshot?market=all&window=5m&ranking=gainers",
      2_000,
      30_000,
    ),
    loadMarketData<MarketProgram[]>("markets", 60_000, 600_000),
  ]);
  return (
    <OrderBlockApp
      initialSnapshot={initialSnapshot}
      initialPrograms={programs}
      isFixtureMode={false}
    />
  );
}

function OrderBlockShellFallback() {
  return (
    <div className="ob-shell flush">
      <main className="main">
        <div className="page ob-market-workspace">
          <div className="ob-market-content">
            <div className="ob-terminal">
              <div id="atmo" aria-hidden="true" />
              <div className="ssr-skeleton" aria-hidden="true">
                <div className="ssr-topbar">
                  <i className="sk sk-line w28" />
                  <i className="sk sk-line w18" />
                  <i className="sk sk-line w18" />
                </div>
                <div className="ssr-flow">
                  {[0, 1, 2, 3].map((idx) => (
                    <div key={idx} className="ssr-flow-cell">
                      <i className="sk sk-line w45" />
                      <i className="sk sk-line w70 tall" />
                    </div>
                  ))}
                </div>
                <div className="ssr-tiles">
                  {[0, 1, 2, 3, 4, 5].map((idx) => (
                    <div key={idx} className="ssr-tile">
                      <i className="sk sk-line w45" />
                      <i className="sk sk-line w70 tall" />
                      <i className="sk sk-line w55" />
                    </div>
                  ))}
                </div>
                <div className="ssr-tickets">
                  {[0, 1].map((idx) => (
                    <div key={idx} className="ssr-ticket">
                      <div className="ssr-ticket-head">
                        <i className="sk sk-line w28" />
                        <i className="sk sk-line w18" />
                      </div>
                      <div className="ssr-ticket-body">
                        <i className="sk sk-line w45 tall" />
                        <i className="sk sk-line w28" />
                      </div>
                      <div className="ssr-ticket-stats">
                        <i className="sk sk-line w20" />
                        <i className="sk sk-line w20" />
                        <i className="sk sk-line w20" />
                        <i className="sk sk-line w20" />
                      </div>
                    </div>
                  ))}
                </div>
              </div>
              <span className="ob-sr-only" role="status">
                Loading market terminal
              </span>
            </div>
          </div>
        </div>
      </main>
    </div>
  );
}

export default function HomePage({
  searchParams,
}: {
  searchParams: Promise<{ fixture?: string }>;
}) {
  return (
    <Suspense fallback={<OrderBlockShellFallback />}>
      <HydratedOrderBlock searchParamsPromise={searchParams} />
    </Suspense>
  );
}
