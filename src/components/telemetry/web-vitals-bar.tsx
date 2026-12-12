"use client";

import { useCallback, useEffect, useState } from "react";
import { useReportWebVitals } from "next/web-vitals";
import { useQueryClient } from "@tanstack/react-query";
import { Activity, Database, Gauge } from "lucide-react";

interface VitalSnapshot {
  value: number;
  rating: "good" | "needs-improvement" | "poor";
}

type VitalName = "LCP" | "INP" | "CLS" | "FCP" | "TTFB";

const TRACKED_VITALS: readonly VitalName[] = ["LCP", "INP", "CLS", "FCP", "TTFB"];

function formatVital(name: VitalName, value: number): string {
  if (name === "CLS") return value.toFixed(3);
  return `${Math.round(value)}ms`;
}

function ratingBadgeClass(rating: VitalSnapshot["rating"]): string {
  if (rating === "good") {
    return "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300";
  }
  if (rating === "needs-improvement") {
    return "border-amber-500/30 bg-amber-500/10 text-amber-700 dark:text-amber-300";
  }
  return "border-rose-500/30 bg-rose-500/10 text-rose-700 dark:text-rose-300";
}

export function WebVitalsBar() {
  const queryClient = useQueryClient();
  const [vitals, setVitals] = useState<Partial<Record<VitalName, VitalSnapshot>>>(
    {},
  );
  const [cacheStats, setCacheStats] = useState<{
    queries: number;
    fetching: number;
  }>({ queries: 0, fetching: 0 });

  // Stable callback reference prevents duplicate Web Vitals listener registration
  const handleWebVital = useCallback(
    (metric: {
      name: string;
      value: number;
      rating: "good" | "needs-improvement" | "poor";
    }) => {
      if (!TRACKED_VITALS.includes(metric.name as VitalName)) return;
      const key = metric.name as VitalName;
      setVitals((prev) => ({
        ...prev,
        [key]: { value: metric.value, rating: metric.rating },
      }));
    },
    [],
  );

  useReportWebVitals(handleWebVital);

  useEffect(() => {
    const syncCacheStats = () => {
      const queries = queryClient.getQueryCache().getAll();
      let fetching = 0;
      for (let i = 0; i < queries.length; i++) {
        if (queries[i].state.fetchStatus === "fetching") fetching++;
      }
      setCacheStats((prev) =>
        prev.queries === queries.length && prev.fetching === fetching
          ? prev
          : { queries: queries.length, fetching },
      );
    };

    syncCacheStats();
    return queryClient.getQueryCache().subscribe(syncCacheStats);
  }, [queryClient]);

  return (
    <div className="border-b border-zinc-200 bg-zinc-50/90 backdrop-blur dark:border-zinc-800 dark:bg-zinc-950/90">
      <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-3 px-4 py-2 text-xs sm:px-6">
        <div className="flex items-center gap-2 text-zinc-600 dark:text-zinc-400">
          <Gauge className="h-3.5 w-3.5 text-zinc-500" />
          <span className="font-medium text-zinc-800 dark:text-zinc-200">
            Client Telemetry
          </span>
          <span className="hidden text-zinc-400 sm:inline">•</span>
          <span className="hidden sm:inline">React Compiler + RSC Hydration</span>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {TRACKED_VITALS.map((name) => {
            const snap = vitals[name];
            return (
              <span
                key={name}
                className={
                  snap
                    ? `inline-flex items-center gap-1 rounded border px-1.5 py-0.5 font-mono ${ratingBadgeClass(snap.rating)}`
                    : "inline-flex items-center gap-1 rounded border border-zinc-200 bg-white px-1.5 py-0.5 font-mono text-zinc-500 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-400"
                }
              >
                <span>{name}</span>
                <span>{snap ? formatVital(name, snap.value) : "—"}</span>
              </span>
            );
          })}

          <span className="inline-flex items-center gap-1.5 rounded border border-zinc-200 bg-white px-2 py-0.5 font-mono text-zinc-700 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300">
            <Database className="h-3 w-3 text-sky-500" />
            <span>Cache: {cacheStats.queries}</span>
          </span>

          <span className="inline-flex items-center gap-1.5 rounded border border-zinc-200 bg-white px-2 py-0.5 font-mono text-zinc-700 dark:border-zinc-800 dark:bg-zinc-900 dark:text-zinc-300">
            <Activity
              className={
                cacheStats.fetching > 0
                  ? "h-3 w-3 animate-pulse text-amber-500"
                  : "h-3 w-3 text-emerald-500"
              }
            />
            <span>In-Flight: {cacheStats.fetching}</span>
          </span>
        </div>
      </div>
    </div>
  );
}
