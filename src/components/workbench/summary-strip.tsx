"use client";

import { useQuery } from "@tanstack/react-query";
import { ordersQueryOptions, selectOrdersSummary } from "@/lib/query/orders";

const NUMBER_FORMAT = new Intl.NumberFormat("en-US");
const CURRENCY_COMPACT_FORMAT = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  notation: "compact",
  maximumFractionDigits: 2,
});

export function SummaryStrip() {
  // Shares ['orders', 'list'] cache key (deduped) and subscribes only to `summary`
  const { data: summary, isFetching } = useQuery({
    ...ordersQueryOptions,
    select: selectOrdersSummary,
  });

  if (!summary) {
    return (
      <div className="grid grid-cols-2 gap-3 sm:grid-cols-5">
        {Array.from({ length: 5 }).map((_, index) => (
          <div
            key={index}
            className="h-20 animate-pulse rounded-lg border border-zinc-200 bg-zinc-100 dark:border-zinc-800 dark:bg-zinc-900"
          />
        ))}
      </div>
    );
  }

  const cards = [
    {
      label: "Total Orders",
      value: NUMBER_FORMAT.format(summary.totalCount),
      hint: "1 deduped query",
    },
    {
      label: "Open / Partial",
      value: `${NUMBER_FORMAT.format(summary.openCount)} / ${NUMBER_FORMAT.format(summary.partialCount)}`,
      hint: "Optimistic-ready",
    },
    {
      label: "Filled",
      value: NUMBER_FORMAT.format(summary.filledCount),
      hint: `${NUMBER_FORMAT.format(summary.cancelledCount)} cancelled`,
    },
    {
      label: "Gross Notional",
      value: CURRENCY_COMPACT_FORMAT.format(summary.totalNotional),
      hint: "Single-pass aggregate",
    },
    {
      label: "Mean Latency",
      value: `${summary.avgLatencyMs} ms`,
      hint: isFetching ? "Syncing..." : "Cache fresh",
    },
  ];

  return (
    <section
      aria-label="Orderbook Summary"
      className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-5"
    >
      {cards.map((card) => (
        <div
          key={card.label}
          className="rounded-lg border border-zinc-200 bg-white px-4 py-3 shadow-xs dark:border-zinc-800 dark:bg-zinc-900/70"
        >
          <p className="text-xs font-medium text-zinc-500 dark:text-zinc-400">
            {card.label}
          </p>
          <p className="mt-1 font-mono text-lg font-semibold tracking-tight text-zinc-950 dark:text-zinc-50">
            {card.value}
          </p>
          <p className="mt-0.5 text-[11px] text-zinc-500 dark:text-zinc-400">
            {card.hint}
          </p>
        </div>
      ))}
    </section>
  );
}
