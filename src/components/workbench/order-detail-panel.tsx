"use client";

import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { AlertCircle, ArrowRight, CheckCircle2, RotateCcw, Zap } from "lucide-react";
import { computeOrdersSummary } from "@/data/mock-orders";
import { orderKeys } from "@/lib/query/keys";
import {
  orderDetailQueryOptions,
  patchOrderStatus,
} from "@/lib/query/orders";
import type {
  OrderDetailResponse,
  OrdersResponse,
  OrderStatus,
} from "@/types/order";

const STATUS_ACTIONS: readonly OrderStatus[] = [
  "OPEN",
  "PARTIAL",
  "FILLED",
  "CANCELLED",
];

function computeOptimisticFilledSize(
  size: number,
  currentFilled: number,
  nextStatus: OrderStatus,
): number {
  if (nextStatus === "FILLED") return size;
  if (nextStatus === "OPEN") return 0;
  if (nextStatus === "PARTIAL") return Math.max(25, Math.floor(size / 2));
  return currentFilled;
}

export function OrderDetailPanel({
  selectedOrderId,
}: {
  selectedOrderId: string | null;
}) {
  const queryClient = useQueryClient();
  const [simulateFailure, setSimulateFailure] = useState(false);

  const detailQuery = useQuery({
    ...orderDetailQueryOptions(selectedOrderId ?? "__none__"),
    enabled: selectedOrderId !== null,
  });

  const statusMutation = useMutation({
    mutationFn: (vars: {
      id: string;
      status: OrderStatus;
      simulateFailure: boolean;
    }) => patchOrderStatus(vars),
    onMutate: async ({ id, status }) => {
      await Promise.all([
        queryClient.cancelQueries({ queryKey: orderKeys.list() }),
        queryClient.cancelQueries({ queryKey: orderKeys.detail(id) }),
      ]);

      const previousList = queryClient.getQueryData<OrdersResponse>(
        orderKeys.list(),
      );
      const previousDetail = queryClient.getQueryData<OrderDetailResponse>(
        orderKeys.detail(id),
      );

      const updatedAt = new Date().toISOString();

      if (previousList) {
        const nextOrders = previousList.orders.map((order) => {
          if (order.id !== id) return order;
          return {
            ...order,
            status,
            filledSize: computeOptimisticFilledSize(
              order.size,
              order.filledSize,
              status,
            ),
            updatedAt,
          };
        });

        queryClient.setQueryData<OrdersResponse>(orderKeys.list(), {
          ...previousList,
          orders: nextOrders,
          summary: computeOrdersSummary(nextOrders),
        });
      }

      if (previousDetail) {
        queryClient.setQueryData<OrderDetailResponse>(orderKeys.detail(id), {
          ...previousDetail,
          order: {
            ...previousDetail.order,
            status,
            filledSize: computeOptimisticFilledSize(
              previousDetail.order.size,
              previousDetail.order.filledSize,
              status,
            ),
            updatedAt,
          },
        });
      }

      return { id, previousList, previousDetail };
    },
    onError: (_error, _variables, context) => {
      if (!context) return;
      if (context.previousList) {
        queryClient.setQueryData(orderKeys.list(), context.previousList);
      }
      if (context.previousDetail) {
        queryClient.setQueryData(
          orderKeys.detail(context.id),
          context.previousDetail,
        );
      }
    },
    onSettled: (_data, _error, variables) => {
      void queryClient.invalidateQueries({ queryKey: orderKeys.list() });
      void queryClient.invalidateQueries({
        queryKey: orderKeys.detail(variables.id),
      });
    },
  });

  if (!selectedOrderId) {
    return (
      <aside className="flex h-full flex-col justify-between rounded-lg border border-dashed border-zinc-300 bg-zinc-50/70 p-5 dark:border-zinc-800 dark:bg-zinc-900/40">
        <div>
          <p className="text-xs font-semibold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
            Execution Inspector
          </p>
          <h2 className="mt-1 text-base font-semibold text-zinc-900 dark:text-zinc-100">
            Hover or click any order row
          </h2>
          <p className="mt-2 text-sm leading-relaxed text-zinc-600 dark:text-zinc-400">
            Hovering a row triggers{" "}
            <code className="rounded bg-zinc-200/70 px-1 py-0.5 font-mono text-xs dark:bg-zinc-800">
              queryClient.prefetchQuery
            </code>{" "}
            so opening an order renders from the TanStack Query cache with zero
            loading delay.
          </p>
        </div>

        <div className="mt-6 rounded-md border border-zinc-200 bg-white p-3 text-xs text-zinc-600 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-400">
          <p className="font-medium text-zinc-800 dark:text-zinc-200">
            Included Client Optimizations
          </p>
          <ul className="mt-2 space-y-1.5">
            <li>• SSR HydrationBoundary (zero initial waterfall)</li>
            <li>• Virtualized 5,000-row table (~16 DOM rows)</li>
            <li>• Deferred search + non-blocking transitions</li>
            <li>• Optimistic mutations with cache rollback</li>
          </ul>
        </div>
      </aside>
    );
  }

  const detail = detailQuery.data;

  return (
    <aside className="flex h-full flex-col justify-between rounded-lg border border-zinc-200 bg-white p-4 shadow-xs dark:border-zinc-800 dark:bg-zinc-900/70">
      <div>
        <div className="flex items-start justify-between gap-2 border-b border-zinc-200 pb-3 dark:border-zinc-800">
          <div>
            <div className="flex items-center gap-2">
              <h2 className="font-mono text-base font-semibold text-zinc-950 dark:text-zinc-50">
                {selectedOrderId}
              </h2>
              {detail ? (
                <span className="rounded border border-zinc-200 bg-zinc-100 px-1.5 py-0.5 font-mono text-[11px] font-medium text-zinc-700 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-300">
                  {detail.order.symbol}
                </span>
              ) : null}
            </div>
            <p className="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
              {detailQuery.isFetching
                ? "Refreshing detail query..."
                : "Served from TanStack Query cache"}
            </p>
          </div>
          <Zap className="h-4 w-4 text-sky-500" />
        </div>

        {detailQuery.isLoading ? (
          <div className="mt-4 space-y-3">
            <div className="h-16 animate-pulse rounded-md bg-zinc-100 dark:bg-zinc-800" />
            <div className="h-24 animate-pulse rounded-md bg-zinc-100 dark:bg-zinc-800" />
          </div>
        ) : detail ? (
          <div className="mt-4 space-y-4">
            <div className="grid grid-cols-2 gap-2.5 text-xs">
              <div className="rounded-md border border-zinc-200 bg-zinc-50 p-2.5 dark:border-zinc-800 dark:bg-zinc-950/60">
                <span className="text-zinc-500 dark:text-zinc-400">Side / Venue</span>
                <p className="mt-0.5 font-mono font-semibold text-zinc-900 dark:text-zinc-100">
                  {detail.order.side} · {detail.order.venue}
                </p>
              </div>
              <div className="rounded-md border border-zinc-200 bg-zinc-50 p-2.5 dark:border-zinc-800 dark:bg-zinc-950/60">
                <span className="text-zinc-500 dark:text-zinc-400">Fill Progress</span>
                <p className="mt-0.5 font-mono font-semibold text-zinc-900 dark:text-zinc-100">
                  {detail.order.filledSize} / {detail.order.size}
                </p>
              </div>
            </div>

            <div>
              <p className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Optimistic Status Mutation
              </p>
              <div className="mt-2 grid grid-cols-2 gap-2">
                {STATUS_ACTIONS.map((status) => {
                  const isActive = detail.order.status === status;
                  return (
                    <button
                      key={status}
                      type="button"
                      disabled={statusMutation.isPending || isActive}
                      onClick={() =>
                        statusMutation.mutate({
                          id: detail.order.id,
                          status,
                          simulateFailure,
                        })
                      }
                      className={
                        isActive
                          ? "rounded-md border border-sky-500 bg-sky-500/15 px-2.5 py-1.5 font-mono text-xs font-semibold text-sky-700 dark:text-sky-300"
                          : "rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 font-mono text-xs font-medium text-zinc-700 transition hover:bg-zinc-100 disabled:opacity-50 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-300 dark:hover:bg-zinc-800"
                      }
                    >
                      {status}
                    </button>
                  );
                })}
              </div>

              <label className="mt-3 flex cursor-pointer items-center gap-2 text-xs text-zinc-600 dark:text-zinc-400">
                <input
                  type="checkbox"
                  checked={simulateFailure}
                  onChange={(event) => setSimulateFailure(event.target.checked)}
                  className="h-3.5 w-3.5 rounded border-zinc-300 accent-rose-600"
                />
                <span>Simulate 503 failure (test optimistic rollback)</span>
              </label>

              {statusMutation.isError ? (
                <div className="mt-2.5 flex items-start gap-2 rounded-md border border-rose-500/30 bg-rose-500/10 p-2.5 text-xs text-rose-700 dark:text-rose-300">
                  <RotateCcw className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                  <span>{statusMutation.error.message}</span>
                </div>
              ) : statusMutation.isSuccess ? (
                <div className="mt-2.5 flex items-center gap-2 rounded-md border border-emerald-500/30 bg-emerald-500/10 p-2 text-xs text-emerald-700 dark:text-emerald-300">
                  <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
                  <span>Committed and cache synchronized</span>
                </div>
              ) : null}
            </div>

            <div>
              <p className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Smart Order Route Hops
              </p>
              <div className="mt-2 flex flex-wrap items-center gap-1.5">
                {detail.routeHops.map((hop, index) => (
                  <span key={hop} className="inline-flex items-center gap-1.5">
                    <span className="rounded border border-zinc-200 bg-zinc-50 px-1.5 py-0.5 font-mono text-[11px] text-zinc-700 dark:border-zinc-800 dark:bg-zinc-950 dark:text-zinc-300">
                      {hop}
                    </span>
                    {index < detail.routeHops.length - 1 ? (
                      <ArrowRight className="h-3 w-3 text-zinc-400" />
                    ) : null}
                  </span>
                ))}
              </div>
            </div>

            <div>
              <p className="text-xs font-medium text-zinc-700 dark:text-zinc-300">
                Execution Fills ({detail.fills.length})
              </p>
              {detail.fills.length === 0 ? (
                <p className="mt-1.5 text-xs text-zinc-500 dark:text-zinc-400">
                  No fills recorded yet for this order.
                </p>
              ) : (
                <div className="mt-2 space-y-1.5">
                  {detail.fills.map((fill) => (
                    <div
                      key={fill.fillId}
                      className="flex items-center justify-between rounded border border-zinc-200 bg-zinc-50 px-2.5 py-1.5 font-mono text-[11px] dark:border-zinc-800 dark:bg-zinc-950"
                    >
                      <span className="text-zinc-700 dark:text-zinc-300">
                        {fill.venue} · {fill.liquidity}
                      </span>
                      <span className="text-zinc-900 dark:text-zinc-100">
                        {fill.qty} @ ${fill.price.toFixed(2)}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        ) : (
          <div className="mt-4 flex items-center gap-2 text-xs text-rose-600 dark:text-rose-400">
            <AlertCircle className="h-4 w-4" />
            <span>Unable to load order detail.</span>
          </div>
        )}
      </div>

      <p className="mt-4 border-t border-zinc-200 pt-2.5 font-mono text-[11px] text-zinc-500 dark:border-zinc-800 dark:text-zinc-400">
        Query key: [&quot;orders&quot;, &quot;detail&quot;, &quot;{selectedOrderId}&quot;]
      </p>
    </aside>
  );
}
