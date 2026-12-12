"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import {
  columnFilteringFeature,
  createColumnHelper,
  createFilteredRowModel,
  filterFn_includesString,
  globalFilteringFeature,
  tableFeatures,
  useTable,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { shortMint, type LiveSearchItem } from "@/lib/orderblock/meteora-adapter";

const ROW_HEIGHT_PX = 36;

const searchTableFeatures = tableFeatures({
  columnFilteringFeature,
  globalFilteringFeature,
  filteredRowModel: createFilteredRowModel(),
  filterFns: {
    includesString: filterFn_includesString,
  },
});

const columnHelper = createColumnHelper<
  typeof searchTableFeatures,
  LiveSearchItem
>();

const SEARCH_COLUMNS = columnHelper.columns([
  columnHelper.accessor("symbol", { header: "Symbol" }),
  columnHelper.accessor("name", { header: "Name" }),
  columnHelper.accessor("mint", { header: "Mint" }),
  columnHelper.accessor("category", { header: "Group" }),
]);

interface StockSearchProps {
  items: LiveSearchItem[];
  inputRef: React.RefObject<HTMLInputElement | null>;
  onSelectMint: (mint: string) => void;
  openSignal: number;
  visible: boolean;
  onClose: () => void;
}

export function StockSearch({
  items,
  inputRef,
  onSelectMint,
  openSignal,
  visible,
  onClose,
}: StockSearchProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);

  const rootRef = useRef<HTMLDivElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);

  const trimmedQuery = query.trim();

  const table = useTable({
    features: searchTableFeatures,
    columns: SEARCH_COLUMNS,
    data: items,
    state: {
      globalFilter: trimmedQuery,
    },
    globalFilterFn: "includesString",
  });

  const filteredRows = table.getFilteredRowModel().rows;
  const visibleRows = useMemo(
    () => (trimmedQuery ? filteredRows : filteredRows.slice(0, 24)),
    [filteredRows, trimmedQuery],
  );

  const rowVirtualizer = useVirtualizer({
    count: visibleRows.length,
    getScrollElement: () => listRef.current,
    estimateSize: () => ROW_HEIGHT_PX,
    overscan: 6,
  });

  useEffect(() => {
    if (visible && openSignal > 0) {
      setActiveIndex(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [openSignal, visible, inputRef]);

  useEffect(() => {
    if (!visible) return;
    const handleOutside = (e: MouseEvent) => {
      const target = e.target as Element | null;
      if (target?.closest("[data-dock-search-trigger]")) return;
      if (!rootRef.current?.contains(target)) {
        onClose();
      }
    };
    document.addEventListener("click", handleOutside);
    return () => document.removeEventListener("click", handleOutside);
  }, [visible, onClose]);

  if (!visible) return null;

  const clampedActiveIndex =
    visibleRows.length === 0
      ? -1
      : Math.min(activeIndex, visibleRows.length - 1);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape") {
      onClose();
      inputRef.current?.blur();
      return;
    }
    if (e.key === "ArrowDown" && visibleRows.length > 0) {
      e.preventDefault();
      const next = (clampedActiveIndex + 1) % visibleRows.length;
      setActiveIndex(next);
      rowVirtualizer.scrollToIndex(next, { align: "auto" });
    } else if (e.key === "ArrowUp" && visibleRows.length > 0) {
      e.preventDefault();
      const prev =
        (clampedActiveIndex - 1 + visibleRows.length) % visibleRows.length;
      setActiveIndex(prev);
      rowVirtualizer.scrollToIndex(prev, { align: "auto" });
    } else if (e.key === "Enter" && clampedActiveIndex >= 0) {
      e.preventDefault();
      const chosen = visibleRows[clampedActiveIndex]?.original;
      if (chosen) {
        onSelectMint(chosen.mint);
        onClose();
      }
    }
  };

  const virtualItems = rowVirtualizer.getVirtualItems();

  return (
    <div id="obFind" className="open" ref={rootRef}>
      <div className="obf-f">
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle cx="11" cy="11" r="7" />
          <path d="M20 20l-3.5-3.5" />
        </svg>
        <input
          ref={inputRef}
          type="text"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setActiveIndex(0);
          }}
          onKeyDown={handleKeyDown}
          placeholder="Search token symbol, name, or Solana mint…"
          aria-label="Search market tokens by symbol, name, or mint"
        />
        <kbd>ESC</kbd>
      </div>

      <div className="obf-l" ref={listRef} role="listbox">
        {visibleRows.length === 0 ? (
          <div className="obf-none">
            {items.length === 0
              ? "Waiting for indexed tokens in window…"
              : "No matching mint or symbol"}
          </div>
        ) : (
          <div
            style={{
              height: `${rowVirtualizer.getTotalSize()}px`,
              position: "relative",
              width: "100%",
            }}
          >
            {virtualItems.map((virtualRow) => {
              const row = visibleRows[virtualRow.index]?.original;
              if (!row) return null;
              const isSelected = virtualRow.index === clampedActiveIndex;
              return (
                <div
                  key={row.mint}
                  role="option"
                  aria-selected={isSelected}
                  className={`obf-r${isSelected ? " on" : ""} ${row.side === "up" ? "up" : row.side === "dn" ? "dn" : ""}`}
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: `${ROW_HEIGHT_PX}px`,
                    transform: `translateY(${virtualRow.start}px)`,
                  }}
                  onMouseEnter={() => setActiveIndex(virtualRow.index)}
                  onClick={() => {
                    onSelectMint(row.mint);
                    onClose();
                  }}
                >
                  <span className="tk">{row.symbol}</span>
                  <span className="nm">
                    {row.name} · <em>{shortMint(row.mint)}</em>
                  </span>
                  <span className={`pc ${row.side === "up" ? "up" : row.side === "dn" ? "dn" : ""}`}>
                    {row.pcText}
                  </span>
                  <span className="st">{row.volumeLabel}</span>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
