"use client";

import dynamic from "next/dynamic";
import { useState } from "react";
import { BarChart3, ChevronDown, ChevronUp, Cpu } from "lucide-react";
import { QueryProvider } from "@/components/providers/query-provider";
import { OrderDetailPanel } from "@/components/workbench/order-detail-panel";
import { OrdersVirtualTable } from "@/components/workbench/orders-virtual-table";
import { SummaryStrip } from "@/components/workbench/summary-strip";

// Code-split secondary analytics bundle; downloaded only when toggled open
const DynamicAnalyticsDrawer = dynamic(
  () =>
    import("@/components/workbench/analytics-drawer").then(
      (mod) => mod.AnalyticsDrawer,
    ),
  {
    ssr: false,
    loading: () => (
      <div className="h-44 animate-pulse rounded-lg border border-zinc-200 bg-zinc-100 dark:border-zinc-800 dark:bg-zinc-900" />
    ),
  },
);

export function OrderWorkbench() {
  const [selectedOrderId, setSelectedOrderId] = useState<string | null>(
    "OB-100001",
  );
  const [showAnalytics, setShowAnalytics] = useState(false);

  return (
    <QueryProvider>
    <div className="mx-auto flex w-full max-w-7xl flex-col gap-5 px-4 py-6 sm:px-6">
      <header className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <div className="flex items-center gap-2">
            <span className="inline-flex items-center gap-1 rounded-full border border-sky-500/30 bg-sky-500/10 px-2.5 py-0.5 font-mono text-[11px] font-medium text-sky-700 dark:text-sky-300">
              <Cpu className="h-3 w-3" />
              Next.js 16 + TanStack Client Architecture
            </span>
          </div>
          <h1 className="mt-2 text-2xl font-semibold tracking-tight text-zinc-950 dark:text-zinc-50">
            Orderblock Execution Workbench
          </h1>
          <p className="mt-1 text-sm text-zinc-600 dark:text-zinc-400">
            Hydrated SSR prefetch, TanStack Query deduplication &amp; optimistic
            rollback, TanStack Table v9 tree-shaken features, and 60fps row
            virtualization.
          </p>
        </div>

        <button
          type="button"
          onClick={() => setShowAnalytics((prev) => !prev)}
          className="inline-flex items-center gap-2 rounded-lg border border-zinc-200 bg-white px-3.5 py-2 text-xs font-medium text-zinc-800 shadow-xs transition hover:bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800"
        >
          <BarChart3 className="h-4 w-4 text-violet-500" />
          <span>Venue Analytics (Code-Split)</span>
          {showAnalytics ? (
            <ChevronUp className="h-3.5 w-3.5 text-zinc-400" />
          ) : (
            <ChevronDown className="h-3.5 w-3.5 text-zinc-400" />
          )}
        </button>
      </header>

      <SummaryStrip />

      {showAnalytics ? <DynamicAnalyticsDrawer /> : null}

      <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_340px]">
        <OrdersVirtualTable
          selectedOrderId={selectedOrderId}
          onSelectOrder={setSelectedOrderId}
        />
        <OrderDetailPanel selectedOrderId={selectedOrderId} />
      </div>
    </div>
    </QueryProvider>
  );
}
