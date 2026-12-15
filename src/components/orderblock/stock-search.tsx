"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { shortMint, type LiveSearchItem } from "@/lib/orderblock/meteora-adapter";

const ROW_HEIGHT_PX = 36;
const LISTBOX_ID = "obf-listbox";
const optionId = (mint: string) => `obf-opt-${mint}`;

interface StockSearchProps {
  items: LiveSearchItem[];
  inputRef: React.RefObject<HTMLInputElement | null>;
  onSelectMint: (mint: string) => void;
  openSignal: number;
  visible: boolean;
  onClose: () => void;
  loading?: boolean;
  disconnected?: boolean;
}

/**
 * Wrapper keeps the query text across open/close and skips mounting the list
 * (and its virtualizer) while the popover is closed.
 */
export function StockSearch(props: StockSearchProps) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);

  if (!props.visible) return null;

  return (
    <StockSearchContent
      {...props}
      query={query}
      onQueryChange={(next) => {
        setQuery(next);
        setActiveIndex(0);
      }}
      activeIndex={activeIndex}
      onActiveIndexChange={setActiveIndex}
    />
  );
}

interface StockSearchContentProps extends StockSearchProps {
  query: string;
  onQueryChange: (next: string) => void;
  activeIndex: number;
  onActiveIndexChange: (next: number) => void;
}

function StockSearchContent({
  items,
  inputRef,
  onSelectMint,
  openSignal,
  onClose,
  query,
  onQueryChange,
  activeIndex,
  onActiveIndexChange,
  loading = false,
  disconnected = false,
}: StockSearchContentProps) {
  "use no memo";
  const rootRef = useRef<HTMLDivElement | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);

  const trimmedQuery = query.trim();

  // Same semantics as the previous TanStack includesString global filter:
  // case-insensitive substring over symbol, name, mint and category, OR across
  // columns, original order preserved.
  const filteredRows = useMemo(() => {
    const q = trimmedQuery.toLowerCase();
    if (!q) return items;
    return items.filter((item) =>
      [item.symbol, item.name, item.mint, item.category].some((value) =>
        value.toLowerCase().includes(q),
      ),
    );
  }, [items, trimmedQuery]);

  const visibleRows = useMemo(
    () => (trimmedQuery ? filteredRows : filteredRows.slice(0, 24)),
    [filteredRows, trimmedQuery],
  );

  // eslint-disable-next-line react-hooks/incompatible-library
  const rowVirtualizer = useVirtualizer({
    count: visibleRows.length,
    getScrollElement: () => listRef.current,
    estimateSize: () => ROW_HEIGHT_PX,
    overscan: 6,
  });

  useEffect(() => {
    if (openSignal > 0) {
      onActiveIndexChange(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [openSignal, inputRef, onActiveIndexChange]);

  useEffect(() => {
    const handleOutside = (e: MouseEvent) => {
      const target = e.target as Element | null;
      if (target?.closest("[data-dock-search-trigger]")) return;
      if (!rootRef.current?.contains(target)) {
        onClose();
      }
    };
    document.addEventListener("click", handleOutside);
    return () => document.removeEventListener("click", handleOutside);
  }, [onClose]);

  const clampedActiveIndex =
    visibleRows.length === 0
      ? -1
      : Math.min(activeIndex, visibleRows.length - 1);

  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape") {
      onClose();
      document.querySelector<HTMLElement>("[data-dock-search-trigger]")?.focus();
      return;
    }
    if (e.key === "ArrowDown" && visibleRows.length > 0) {
      e.preventDefault();
      const next = (clampedActiveIndex + 1) % visibleRows.length;
      onActiveIndexChange(next);
      rowVirtualizer.scrollToIndex(next, { align: "auto" });
    } else if (e.key === "ArrowUp" && visibleRows.length > 0) {
      e.preventDefault();
      const prev =
        (clampedActiveIndex - 1 + visibleRows.length) % visibleRows.length;
      onActiveIndexChange(prev);
      rowVirtualizer.scrollToIndex(prev, { align: "auto" });
    } else if (e.key === "Enter" && clampedActiveIndex >= 0) {
      e.preventDefault();
      const chosen = visibleRows[clampedActiveIndex];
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
          onChange={(e) => onQueryChange(e.target.value)}
          onKeyDown={handleKeyDown}
          placeholder="Search token symbol, name, or Solana mint…"
          aria-label="Search market tokens by symbol, name, or mint"
          role="combobox"
          aria-expanded={true}
          aria-controls={LISTBOX_ID}
          aria-autocomplete="list"
          aria-activedescendant={
            clampedActiveIndex >= 0
              ? optionId(visibleRows[clampedActiveIndex].mint)
              : undefined
          }
        />
        <kbd>ESC</kbd>
      </div>

      <div className="obf-l" ref={listRef} role="listbox" id={LISTBOX_ID} aria-busy={loading || undefined}>
        {visibleRows.length === 0 ? (
          <div className="obf-none" role="status">
            {loading
              ? "Loading indexed tokens…"
              : items.length === 0
                ? disconnected
                  ? "Offline · waiting for indexed tokens"
                  : "No indexed tokens in this window yet"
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
              const row = visibleRows[virtualRow.index];
              if (!row) return null;
              const isSelected = virtualRow.index === clampedActiveIndex;
              return (
                <div
                  key={row.mint}
                  id={optionId(row.mint)}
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
                  onMouseEnter={() => onActiveIndexChange(virtualRow.index)}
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
