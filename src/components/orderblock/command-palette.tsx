"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { Search } from "lucide-react";
import {
  formatSignedPct,
  formatUsdCompact,
  shortMint,
} from "@/lib/orderblock/meteora-adapter";
import type { RankingMode, TimeWindow, TokenRow } from "@/types/meteora";

export interface PaletteMarketOption {
  id: string;
  label: string;
}

interface CommandPaletteProps {
  open: boolean;
  tokens: TokenRow[];
  markets: PaletteMarketOption[];
  activeMarket: string;
  activeWindow: TimeWindow;
  activeRanking: RankingMode;
  onClose: () => void;
  onSelectMint: (mint: string) => void;
  onChangeMarket: (market: string) => void;
  onChangeWindow: (window: TimeWindow) => void;
  onChangeRanking: (ranking: RankingMode) => void;
  onToggleTape: () => void;
}

type PaletteItem =
  | { kind: "token"; id: string; title: string; subtitle: string; badge: string; badgeTone?: "up" | "dn"; mint: string }
  | { kind: "market"; id: string; title: string; subtitle: string; badge: string; market: string }
  | { kind: "window"; id: string; title: string; subtitle: string; badge: string; window: TimeWindow }
  | { kind: "ranking"; id: string; title: string; subtitle: string; badge: string; ranking: RankingMode }
  | { kind: "action"; id: string; title: string; subtitle: string; badge: string; action: "tape" | "admin" };

const WINDOW_ITEMS: Array<{ id: TimeWindow; label: string }> = [
  { id: "5m", label: "5m rolling window" },
  { id: "15m", label: "15m rolling window" },
  { id: "1h", label: "1h rolling window" },
  { id: "6h", label: "6h rolling window" },
];

const RANKING_ITEMS: Array<{ id: RankingMode; label: string }> = [
  { id: "gainers", label: "Top Gainers ranking" },
  { id: "losers", label: "Top Losers ranking" },
  { id: "most_traded", label: "Most Traded ranking" },
  { id: "top_sellers", label: "Top Sellers ranking" },
];

export function CommandPalette(props: CommandPaletteProps) {
  if (!props.open) return null;
  return <CommandPaletteContent {...props} />;
}

function CommandPaletteContent({
  open,
  tokens,
  markets,
  activeMarket,
  activeWindow,
  activeRanking,
  onClose,
  onSelectMint,
  onChangeMarket,
  onChangeWindow,
  onChangeRanking,
  onToggleTape,
}: CommandPaletteProps) {
  const router = useRouter();
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const raf = requestAnimationFrame(() => {
      setQuery("");
      setActiveIndex(0);
      inputRef.current?.focus();
    });
    return () => cancelAnimationFrame(raf);
  }, [open]);

  const items = useMemo<PaletteItem[]>(() => {
    const q = query.trim().toLowerCase();
    const all: PaletteItem[] = [];

    for (const row of tokens) {
      const hay = `${row.symbol} ${row.name} ${row.mint} ${row.category}`.toLowerCase();
      if (!q || hay.includes(q)) {
        const up = (row.returnPct ?? row.netFlowUsd) >= 0;
        all.push({
          kind: "token",
          id: `tok-${row.mint}`,
          title: row.symbol,
          subtitle: `${row.name} · ${shortMint(row.mint)} · ${formatUsdCompact(row.volumeUsd)}`,
          badge: formatSignedPct(row.returnPct),
          badgeTone: up ? "up" : "dn",
          mint: row.mint,
        });
      }
      if (!q && all.length >= 10) break;
      if (q && all.length >= 16) break;
    }

    for (const m of markets) {
      const hay = `${m.label} ${m.id} market venue dex`.toLowerCase();
      if (!q || hay.includes(q)) {
        all.push({
          kind: "market",
          id: `mkt-${m.id}`,
          title: `Market: ${m.label}`,
          subtitle: activeMarket === m.id ? "Currently active" : "Switch venue filter",
          badge: "VENUE",
          market: m.id,
        });
      }
    }

    for (const w of WINDOW_ITEMS) {
      if (!q || `${w.id} ${w.label} window timeframe`.toLowerCase().includes(q)) {
        all.push({
          kind: "window",
          id: `win-${w.id}`,
          title: `Window: ${w.id}`,
          subtitle: activeWindow === w.id ? "Currently active" : w.label,
          badge: "TIME",
          window: w.id,
        });
      }
    }

    for (const r of RANKING_ITEMS) {
      if (!q || `${r.id} ${r.label} rank sort`.toLowerCase().includes(q)) {
        all.push({
          kind: "ranking",
          id: `rnk-${r.id}`,
          title: `Rank: ${r.label}`,
          subtitle: activeRanking === r.id ? "Currently active" : "Switch sort order",
          badge: "SORT",
          ranking: r.id,
        });
      }
    }

    if (!q || "trade tape drawer executions".includes(q)) {
      all.push({
        kind: "action",
        id: "act-tape",
        title: "Toggle Live Trade Tape",
        subtitle: "Open or close filtered finalized executions",
        badge: "PANEL",
        action: "tape",
      });
    }
    if (!q || "admin ops telemetry health gaps".includes(q)) {
      all.push({
        kind: "action",
        id: "act-admin",
        title: "Open Admin Telemetry (/admin)",
        subtitle: "17 DEX brands, RPC pool keys, gap & SQLite metrics",
        badge: "ROUTE",
        action: "admin",
      });
    }

    return all.slice(0, 24);
  }, [query, tokens, markets, activeMarket, activeWindow, activeRanking]);

  if (!open) return null;

  const clampedIdx = items.length === 0 ? -1 : Math.min(activeIndex, items.length - 1);

  const execute = (item: PaletteItem) => {
    switch (item.kind) {
      case "token":
        onSelectMint(item.mint);
        break;
      case "market":
        onChangeMarket(item.market);
        break;
      case "window":
        onChangeWindow(item.window);
        break;
      case "ranking":
        onChangeRanking(item.ranking);
        break;
      case "action":
        if (item.action === "tape") onToggleTape();
        else router.push("/admin");
        break;
    }
    onClose();
  };

  return (
    <div
      id="obCmdPalette"
      role="dialog"
      aria-modal="true"
      aria-label="Command palette"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      style={{
        position: "fixed",
        inset: 0,
        zIndex: 90,
        background: "rgba(6, 9, 14, 0.72)",
        backdropFilter: "blur(6px)",
        display: "flex",
        alignItems: "flex-start",
        justifyContent: "center",
        paddingTop: "min(14vh, 110px)",
      }}
    >
      <div
        style={{
          width: "min(580px, calc(100vw - 24px))",
          borderRadius: 12,
          border: "1px solid var(--hair)",
          background: "var(--panel)",
          boxShadow: "0 24px 64px rgba(0, 0, 0, 0.55)",
          overflow: "hidden",
        }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            gap: 10,
            padding: "11px 14px",
            borderBottom: "1px solid var(--hair)",
          }}
        >
          <Search size={15} style={{ opacity: 0.7 }} />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setActiveIndex(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              } else if (e.key === "ArrowDown" && items.length > 0) {
                e.preventDefault();
                setActiveIndex((clampedIdx + 1) % items.length);
              } else if (e.key === "ArrowUp" && items.length > 0) {
                e.preventDefault();
                setActiveIndex((clampedIdx - 1 + items.length) % items.length);
              } else if (e.key === "Enter" && clampedIdx >= 0) {
                e.preventDefault();
                execute(items[clampedIdx]);
              }
            }}
            placeholder="Jump to token, venue, timeframe, ranking, or /admin…"
            aria-label="Command palette search"
            style={{
              flex: 1,
              background: "transparent",
              border: 0,
              outline: "none",
              color: "var(--ink)",
              font: "500 13px/1.3 var(--f-ui)",
            }}
          />
          <kbd style={{ font: "600 10px/1 var(--f-num)", opacity: 0.6 }}>ESC</kbd>
        </div>

        <div style={{ maxHeight: 360, overflowY: "auto", padding: "6px" }}>
          {items.length === 0 ? (
            <div style={{ padding: "22px 12px", textAlign: "center", color: "var(--ink-3)", fontSize: 12 }}>
              No matching tokens, venues, or commands
            </div>
          ) : (
            items.map((item, idx) => {
              const selected = idx === clampedIdx;
              const badgeColor =
                item.kind === "token"
                  ? item.badgeTone === "up"
                    ? "var(--bull-hi)"
                    : "var(--bear-hi)"
                  : "var(--ink-3)";
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setActiveIndex(idx)}
                  onClick={() => execute(item)}
                  style={{
                    width: "100%",
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 10,
                    padding: "8px 10px",
                    borderRadius: 8,
                    border: 0,
                    textAlign: "left",
                    cursor: "pointer",
                    background: selected ? "rgba(154, 168, 189, 0.14)" : "transparent",
                    color: "var(--ink)",
                  }}
                >
                  <div style={{ minWidth: 0 }}>
                    <div style={{ font: "600 12px/1.2 var(--f-ui)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                      {item.title}
                    </div>
                    <div style={{ font: "500 10px/1.3 var(--f-num)", color: "var(--ink-3)", whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>
                      {item.subtitle}
                    </div>
                  </div>
                  <span
                    style={{
                      font: "600 10px/1 var(--f-num)",
                      color: badgeColor,
                      flexShrink: 0,
                    }}
                  >
                    {item.badge}
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
