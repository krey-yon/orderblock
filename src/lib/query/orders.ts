import { queryOptions } from "@tanstack/react-query";
import { orderKeys } from "@/lib/query/keys";
import type {
  OrderDetailResponse,
  OrderRecord,
  OrdersResponse,
  OrdersSummary,
  OrderStatus,
} from "@/types/order";

export async function fetchOrders(signal?: AbortSignal): Promise<OrdersResponse> {
  const response = await fetch("/api/orders", { signal });
  if (!response.ok) {
    throw new Error(`Failed to load orders (${response.status})`);
  }
  return (await response.json()) as OrdersResponse;
}

export async function fetchOrderDetail(
  id: string,
  signal?: AbortSignal,
): Promise<OrderDetailResponse> {
  const response = await fetch(`/api/orders/${encodeURIComponent(id)}`, {
    signal,
  });
  if (!response.ok) {
    throw new Error(`Failed to load order ${id} (${response.status})`);
  }
  return (await response.json()) as OrderDetailResponse;
}

export async function patchOrderStatus(params: {
  id: string;
  status: OrderStatus;
  simulateFailure?: boolean;
}): Promise<{ order: OrderRecord }> {
  const query = params.simulateFailure ? "?fail=1" : "";
  const response = await fetch(
    `/api/orders/${encodeURIComponent(params.id)}${query}`,
    {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ status: params.status }),
    },
  );

  if (!response.ok) {
    const payload = (await response.json().catch(() => null)) as {
      error?: string;
    } | null;
    throw new Error(
      payload?.error ?? `Order update failed (${response.status})`,
    );
  }

  return (await response.json()) as { order: OrderRecord };
}

export const ordersQueryOptions = queryOptions({
  queryKey: orderKeys.list(),
  queryFn: ({ signal }) => fetchOrders(signal),
  staleTime: 30_000,
});

export function orderDetailQueryOptions(id: string) {
  return queryOptions({
    queryKey: orderKeys.detail(id),
    queryFn: ({ signal }) => fetchOrderDetail(id, signal),
    staleTime: 20_000,
  });
}

// Fine-grained selectors so components subscribe only to the slice they render
export const selectOrdersSummary = (data: OrdersResponse): OrdersSummary =>
  data.summary;

export const selectOrdersRows = (data: OrdersResponse): OrderRecord[] =>
  data.orders;
