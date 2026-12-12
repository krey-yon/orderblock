"use client";

import { useDeferredValue, useMemo, useRef, useState, useTransition } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  columnFilteringFeature,
  columnVisibilityFeature,
  createColumnHelper,
  createFilteredRowModel,
  createSortedRowModel,
  filterFn_equalsString,
  filterFn_includesString,
  globalFilteringFeature,
  rowSortingFeature,
  sortFn_alphanumeric,
  sortFn_basic,
  tableFeatures,
  useTable,
  type ColumnFiltersState,
  type SortingState,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp, ArrowUpDown, RefreshCw, Search } from "lucide-react";
import {
  orderDetailQueryOptions,
  ordersQueryOptions,
  selectOrdersRows,
} from "@/lib/query/orders";
import type { OrderRecord, OrderStatus } from "@/types/order";

const ROW_HEIGHT_PX = 42;
const EMPTY_ORDERS: OrderRecord[] = [];
const STATUS_FILTERS: ReadonlyArray<"ALL" | OrderStatus> = [
  "ALL",
  "OPEN",
  "PARTIAL",
  "FILLED",
  "CANCELLED",
];

// Tree-shaken TanStack Table v9 feature bundle defined statically outside render
const orderTableFeatures = tableFeatures({
  columnFilteringFeature,
  globalFilteringFeature,
  rowSortingFeature,
  columnVisibilityFeature,
  filteredRowModel: createFilteredRowModel(),
  sortedRowModel: createSortedRowModel(),
  filterFns: {
    includesString: filterFn_includesString,
    equalsString: filterFn_equalsString,
  },
  sortFns: {
    alphanumeric: sortFn_alphanumeric,
    basic: sortFn_basic,
  },
});

const columnHelper = createColumnHelper<
  typeof orderTableFeatures,
  OrderRecord
>();

function statusPillClass(status: OrderStatus): string {
  switch (status) {
    case "FILLED":
      return "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300";
    case "PARTIAL":
      return "bg-amber-500/15 text-amber-700 dark:text-amber-300";
    case "OPEN":
      return "bg-sky-500/15 text-sky-700 dark:text-sky-300";
    case "CANCELLED":
      return "bg-zinc-500/15 text-zinc-600 dark:text-zinc-400";
  }
}

const COLUMNS = columnHelper.columns([
  columnHelper.accessor("id", {
    header: "Order ID",
    sortFn: "alphanumeric",
    cell: (info) => (
      <span className="font-mono text-xs font-medium text-zinc-900 dark:text-zinc-100">
        {info.getValue()}
      </span>
    ),
  }),
  columnHelper.accessor("symbol", {
    header: "Symbol",
    sortFn: "alphanumeric",
    cell: (info) => (
      <span className="font-mono text-xs font-semibold text-zinc-900 dark:text-zinc-50">
        {info.getValue()}
      </span>
    ),
  }),
  columnHelper.accessor("side", {
    header: "Side",
    sortFn: "alphanumeric",
    cell: (info) => {
      const side = info.getValue();
      return (
        <span
          className={
            side === "BUY"
              ? "font-mono text-xs font-semibold text-emerald-600 dark:text-emerald-400"
              : "font-mono text-xs font-semibold text-rose-600 dark:text-rose-400"
          }
        >
          {side}
        </span>
      );
    },
  }),
  columnHelper.accessor("status", {
    header: "Status",
    filterFn: "equalsString",
    sortFn: "alphanumeric",
    cell: (info) => {
      const status = info.getValue();
      return (
        <span
          className={`inline-flex rounded px-1.5 py-0.5 font-mono text-[11px] font-medium ${statusPillClass(status)}`}
        >
          {status}
        </span>
      );
    },
  }),
  columnHelper.accessor("venue", {
    header: "Venue",
    sortFn: "alphanumeric",
    cell: (info) => (
      <span className="font-mono text-xs text-zinc-600 dark:text-zinc-300">
        {info.getValue()}
      </span>
    ),
  }),
  columnHelper.accessor("price", {
    header: "Price",
    sortFn: "basic",
    cell: (info) => (
      <span className="font-mono text-xs tabular-nums text-zinc-900 dark:text-zinc-100">
        ${info.getValue().toFixed(2)}
      </span>
    ),
  }),
  columnHelper.accessor("size", {
    header: "Fill / Size",
    sortFn: "basic",
    cell: (info) => {
      const row = info.row.original;
      return (
        <span className="font-mono text-xs tabular-nums text-zinc-700 dark:text-zinc-300">
          {row.filledSize}/{row.size}
        </span>
      );
    },
  }),
  columnHelper.accessor("latencyMs", {
    header: "Latency",
    sortFn: "basic",
    cell: (info) => (
      <span className="font-mono text-xs tabular-nums text-zinc-500 dark:text-zinc-400">
        {info.getValue().toFixed(1)}ms
      </span>
    ),
  }),
]);

export function OrdersVirtualTable({
  selectedOrderId,
  onSelectOrder,
}: {
  selectedOrderId: string | null;
  onSelectOrder: (id: string) => void;
}) {
  const queryClient = useQueryClient();
  const [searchInput, setSearchInput] = useState("");
  const deferredSearch = useDeferredValue(searchInput);
  const [statusFilter, setStatusFilter] = useState<"ALL" | OrderStatus>("ALL");
  const [isPendingFilter, startFilterTransition] = useTransition();
  const [sorting, setSorting] = useState<SortingState>([]);

  const { data: orders = EMPTY_ORDERS, isFetching, refetch } = useQuery({
    ...ordersQueryOptions,
    select: selectOrdersRows,
  });

  const columnFilters = useMemo<ColumnFiltersState>(
    () =>
      statusFilter === "ALL" ? [] : [{ id: "status", value: statusFilter }],
    [statusFilter],
  );

  const table = useTable({
    features: orderTableFeatures,
    columns: COLUMNS,
    data: orders,
    state: {
      globalFilter: deferredSearch,
      columnFilters,
      sorting,
    },
    globalFilterFn: "includesString",
    onSortingChange: setSorting,
  });

  const isFilteringStale = searchInput !== deferredSearch || isPendingFilter;

  const handlePrefetchOrder = (id: string) => {
    void queryClient.prefetchQuery(orderDetailQueryOptions(id));
  };

  return (
    <section className="flex flex-col overflow-hidden rounded-lg border border-zinc-200 bg-white shadow-xs dark:border-zinc-800 dark:bg-zinc-900/70">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 px-4 py-3 dark:border-zinc-800">
        <div className="flex flex-1 flex-wrap items-center gap-2">
          <div className="relative min-w-[220px] flex-1 sm:max-w-xs">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-zinc-400" />
            <input
              type="search"
              value={searchInput}
              onChange={(event) => setSearchInput(event.target.value)}
              placeholder="Deferred search (symbol, ID, venue)..."
              aria-label="Search orders"
              className="w-full rounded-md border border-zinc-200 bg-zinc-50 py-1.5 pr-3 pl-8 text-xs text-zinc-900 placeholder:text-zinc-400 focus:border-sky-500 focus:bg-white focus:outline-none dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-100"
            />
          </div>

          <div
            role="group"
            aria-label="Filter by order status"
            className="flex flex-wrap items-center gap-1"
          >
            {STATUS_FILTERS.map((status) => {
              const active = statusFilter === status;
              return (
                <button
                  key={status}
                  type="button"
                  onClick={() =>
                    startFilterTransition(() => {
                      setStatusFilter(status);
                    })
                  }
                  className={
                    active
                      ? "rounded-md bg-zinc-900 px-2.5 py-1 font-mono text-[11px] font-medium text-white dark:bg-zinc-100 dark:text-zinc-900"
                      : "rounded-md border border-zinc-200 bg-white px-2.5 py-1 font-mono text-[11px] text-zinc-600 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-400 dark:hover:bg-zinc-800"
                  }
                >
                  {status}
                </button>
              );
            })}
          </div>
        </div>

        <button
          type="button"
          onClick={() => void refetch()}
          className="inline-flex items-center gap-1.5 rounded-md border border-zinc-200 bg-white px-2.5 py-1 text-xs font-medium text-zinc-700 transition hover:bg-zinc-100 dark:border-zinc-700 dark:bg-zinc-950 dark:text-zinc-300 dark:hover:bg-zinc-800"
        >
          <RefreshCw
            className={isFetching ? "h-3.5 w-3.5 animate-spin" : "h-3.5 w-3.5"}
          />
          <span>Sync</span>
        </button>
      </div>

      <VirtualizedTableViewport
        table={table}
        selectedOrderId={selectedOrderId}
        isFilteringStale={isFilteringStale}
        onSelectOrder={onSelectOrder}
        onPrefetchOrder={handlePrefetchOrder}
      />
    </section>
  );
}

function VirtualizedTableViewport({
  table,
  selectedOrderId,
  isFilteringStale,
  onSelectOrder,
  onPrefetchOrder,
}: {
  table: ReturnType<typeof useTable<typeof orderTableFeatures, OrderRecord>>;
  selectedOrderId: string | null;
  isFilteringStale: boolean;
  onSelectOrder: (id: string) => void;
  onPrefetchOrder: (id: string) => void;
}) {
  // TanStack Virtual returns unstable getters; opt out of React Compiler in this tight scroll loop
  "use no memo";

  const scrollContainerRef = useRef<HTMLDivElement>(null);
  const rows = table.getRowModel().rows;

  // eslint-disable-next-line react-hooks/incompatible-library
  const rowVirtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollContainerRef.current,
    estimateSize: () => ROW_HEIGHT_PX,
    getItemKey: (index) => rows[index].id,
    overscan: 8,
  });

  const virtualItems = rowVirtualizer.getVirtualItems();

  return (
    <>
      <div className="flex items-center justify-between border-b border-zinc-200 bg-zinc-50/60 px-4 py-1.5 text-[11px] text-zinc-500 dark:border-zinc-800 dark:bg-zinc-950/60 dark:text-zinc-400">
        <span>Click any column header to sort; hover row to prefetch detail</span>
        <span className="rounded border border-emerald-500/30 bg-emerald-500/10 px-2 py-0.5 font-mono text-emerald-700 dark:text-emerald-300">
          DOM: {virtualItems.length} / {rows.length.toLocaleString("en-US")} rows
        </span>
      </div>

      <div
        ref={scrollContainerRef}
        className="relative h-[500px] overflow-auto"
        style={{
          opacity: isFilteringStale ? 0.78 : 1,
          transition: "opacity 120ms ease",
        }}
      >
        <table className="w-full min-w-[740px] border-collapse text-left">
          <thead className="sticky top-0 z-10 grid border-b border-zinc-200 bg-zinc-50/95 backdrop-blur dark:border-zinc-800 dark:bg-zinc-950/95">
            {table.getHeaderGroups().map((headerGroup) => (
              <tr
                key={headerGroup.id}
                className="grid grid-cols-[110px_80px_70px_96px_88px_96px_110px_1fr]"
              >
                {headerGroup.headers.map((header) => {
                  const sorted = header.column.getIsSorted();
                  return (
                    <th
                      key={header.id}
                      className="px-3 py-2 text-[11px] font-semibold tracking-wider text-zinc-500 uppercase select-none dark:text-zinc-400"
                    >
                      <button
                        type="button"
                        onClick={header.column.getToggleSortingHandler()}
                        className="inline-flex items-center gap-1 hover:text-zinc-900 dark:hover:text-zinc-100"
                      >
                        <table.FlexRender header={header} />
                        {sorted === "asc" ? (
                          <ArrowUp className="h-3 w-3 text-sky-500" />
                        ) : sorted === "desc" ? (
                          <ArrowDown className="h-3 w-3 text-sky-500" />
                        ) : (
                          <ArrowUpDown className="h-3 w-3 opacity-40" />
                        )}
                      </button>
                    </th>
                  );
                })}
              </tr>
            ))}
          </thead>

          <tbody
            style={{
              display: "grid",
              height: `${rowVirtualizer.getTotalSize()}px`,
              position: "relative",
            }}
          >
            {virtualItems.map((virtualRow) => {
              const row = rows[virtualRow.index];
              const isSelected = row.original.id === selectedOrderId;

              return (
                <tr
                  key={row.id}
                  data-index={virtualRow.index}
                  onMouseEnter={() => onPrefetchOrder(row.original.id)}
                  onFocus={() => onPrefetchOrder(row.original.id)}
                  onClick={() => onSelectOrder(row.original.id)}
                  tabIndex={0}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" || event.key === " ") {
                      event.preventDefault();
                      onSelectOrder(row.original.id);
                    }
                  }}
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: `${virtualRow.size}px`,
                    transform: `translateY(${virtualRow.start}px)`,
                  }}
                  className={
                    isSelected
                      ? "grid cursor-pointer grid-cols-[110px_80px_70px_96px_88px_96px_110px_1fr] items-center border-b border-zinc-100 bg-sky-500/10 dark:border-zinc-800/80 dark:bg-sky-500/15"
                      : "grid cursor-pointer grid-cols-[110px_80px_70px_96px_88px_96px_110px_1fr] items-center border-b border-zinc-100 transition-colors hover:bg-zinc-50 dark:border-zinc-800/80 dark:hover:bg-zinc-800/40"
                  }
                >
                  {row.getVisibleCells().map((cell) => (
                    <td key={cell.id} className="truncate px-3 py-2">
                      <table.FlexRender cell={cell} />
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </>
  );
}
