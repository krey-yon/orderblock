import { Suspense } from "react";
import { connection } from "next/server";
import { OrderBlockApp } from "@/components/orderblock/orderblock-app";
import type { MarketProgram, SnapshotPayload } from "@/types/meteora";

async function loadMarketData<T>(path: string): Promise<T | null> {
  const base = process.env.BACKEND_INTERNAL_URL || "http://127.0.0.1:3000";
  try {
    const res = await fetch(`${base}/api/v1/${path}`, {
      cache: "no-store",
      signal: AbortSignal.timeout(2500),
    });
    if (!res.ok) return null;
    return (await res.json()) as T;
  } catch {
    return null;
  }
}

async function HydratedOrderBlock({
  searchParamsPromise,
}: {
  searchParamsPromise: Promise<{ fixture?: string }>;
}) {
  await connection();
  const [initialSnapshot, programs, sp] = await Promise.all([
    loadMarketData<SnapshotPayload>("snapshot?market=all&window=5m&ranking=gainers"),
    loadMarketData<MarketProgram[]>("markets"),
    searchParamsPromise,
  ]);
  const isFixtureMode = sp?.fixture === "1";
  return (
    <OrderBlockApp
      initialSnapshot={initialSnapshot}
      initialPrograms={programs}
      isFixtureMode={isFixtureMode}
    />
  );
}

function OrderBlockShellFallback() {
  return (
    <div className="ob-shell flush">
      <main className="main">
        <div className="page">
          <div className="ob-terminal" />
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
