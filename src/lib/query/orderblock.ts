import { queryOptions } from "@tanstack/react-query";
import { orderblockKeys } from "@/lib/query/keys";
import type { OrderBlockSnapshot } from "@/types/orderblock";

export async function fetchOrderBlockSnapshot(
  signal?: AbortSignal,
): Promise<OrderBlockSnapshot> {
  const response = await fetch("/api/orderblock", { signal });
  if (!response.ok) {
    throw new Error(`Failed to load OrderBlock snapshot (${response.status})`);
  }
  return (await response.json()) as OrderBlockSnapshot;
}

export const orderblockSnapshotQueryOptions = queryOptions({
  queryKey: orderblockKeys.snapshot(),
  queryFn: ({ signal }) => fetchOrderBlockSnapshot(signal),
  staleTime: 60_000,
});
