"use client";

import { useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import { ordersQueryOptions, selectOrdersRows } from "@/lib/query/orders";
import type { OrderVenue } from "@/types/order";

interface VenueStat {
  venue: OrderVenue;
  count: number;
  notional: number;
  avgLatencyMs: number;
}

const COMPACT_USD = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  notation: "compact",
  maximumFractionDigits: 1,
});

export function AnalyticsDrawer() {
  const { data: orders } = useQuery({
    ...ordersQueryOptions,
    select: selectOrdersRows,
  });

  const venueStats = useMemo<VenueStat[]>(() => {
    if (!orders || orders.length === 0) return [];

    const buckets = new Map<
      OrderVenue,
      { count: number; notional: number; latencySum: number }
    >();

    for (let i = 0; i < orders.length; i++) {
      const order = orders[i];
      const existing = buckets.get(order.venue);
      if (existing) {
        existing.count += 1;
        existing.notional += order.price * order.size;
        existing.latencySum += order.latencyMs;
      } else {
        buckets.set(order.venue, {
          count: 1,
          notional: order.price * order.size,
          latencySum: order.latencyMs,
        });
      }
    }

    return Array.from(buckets.entries())
      .map(([venue, stat]) => ({
        venue,
        count: stat.count,
        notional: stat.notional,
        avgLatencyMs: Math.round((stat.latencySum / stat.count) * 10) / 10,
      }))
      .toSorted((a, b) => b.notional - a.notional);
  }, [orders]);

  const maxNotional = venueStats[0]?.notional ?? 1;

  return (
    <section className="rounded-lg border border-zinc-200 bg-white p-4 shadow-xs dark:border-zinc-800 dark:bg-zinc-900/70">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-200 pb-3 dark:border-zinc-800">
        <div>
          <h2 className="text-sm font-semibold text-zinc-900 dark:text-zinc-100">
            Venue Execution Breakdown
          </h2>
          <p className="text-xs text-zinc-500 dark:text-zinc-400">
            Code-split via <code className="font-mono">next/dynamic</code> —
            loaded only when expanded, sharing the hydrated TanStack Query cache.
          </p>
        </div>
        <span className="rounded border border-violet-500/30 bg-violet-500/10 px-2 py-0.5 font-mono text-[11px] text-violet-700 dark:text-violet-300">
          Lazy Chunk
        </span>
      </div>

      <div className="mt-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
        {venueStats.map((stat) => {
          const widthPct = Math.max(8, Math.round((stat.notional / maxNotional) * 100));
          return (
            <div
              key={stat.venue}
              className="rounded-md border border-zinc-200 bg-zinc-50/70 p-3 dark:border-zinc-800 dark:bg-zinc-950/60"
            >
              <div className="flex items-center justify-between">
                <span className="font-mono text-xs font-semibold text-zinc-900 dark:text-zinc-100">
                  {stat.venue}
                </span>
                <span className="font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
                  {stat.avgLatencyMs}ms
                </span>
              </div>
              <p className="mt-1 font-mono text-sm font-semibold text-zinc-900 dark:text-zinc-50">
                {COMPACT_USD.format(stat.notional)}
              </p>
              <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
                <div
                  className="h-full rounded-full bg-sky-500 transition-[width] duration-300"
                  style={{ width: `${widthPct}%` }}
                />
              </div>
              <p className="mt-1.5 text-[11px] text-zinc-500 dark:text-zinc-400">
                {stat.count.toLocaleString("en-US")} orders
              </p>
            </div>
          );
        })}
      </div>
    </section>
  );
}
