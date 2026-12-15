"use client";

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { StreamContext, TradeRate } from "./live-trades";
import type { TradeStream } from "@/lib/orderblock/trade-stream";
import { PanelLeft, Search } from "lucide-react";
import dynamic from "next/dynamic";
import {
  drawLadderCanvas,
  drawLensCanvas,
  drawPlumeCanvas,
  drawSpineCanvas,
} from "@/components/orderblock/canvas-drawers";
import type { PaletteMarketOption } from "@/components/orderblock/command-palette";
import { FloatingDock } from "@/components/orderblock/floating-dock";
import type { InspectorState } from "@/components/orderblock/inspector-popup";
import { MobileTerminal } from "@/components/orderblock/mobile-terminal";
import { GlobalMarketStats } from "./global-market-stats";
import { StockSearch } from "@/components/orderblock/stock-search";
import { TicketList } from "@/components/orderblock/ticket-list";
import { TileGrid } from "@/components/orderblock/tile-grid";
import { LiveStatusChip, StageEmpty, StageSkeleton } from "@/components/orderblock/terminal-states";
import { drawTrades, enqueueTrades, type TradePulse } from "./trade-pulses";
import { RecentTrades, TradeStrip, TradeTapeDrawer } from "@/components/orderblock/trade-tape-drawer";
import {
  adaptMeteoraSnapshot,
  formatSignedPct,
  formatUsdCompact,
  formatVenueName,
  formatUtcClock,
  GATE_X,
  type LivePlumeItem,
  type LiveTicketItem,
  type LiveTileItem,
} from "@/lib/orderblock/meteora-adapter";
import type {
  FeedConnectionState,
  RankingMode,
  SnapshotPayload,
  TimeWindow,
  TokenDetailPayload,
} from "@/types/meteora";
import type { ThemeMode } from "@/types/orderblock";

const loadInspectorPopup = () =>
  import("@/components/orderblock/inspector-popup").then((m) => m.InspectorPopup);
const loadCommandPalette = () =>
  import("@/components/orderblock/command-palette").then((m) => m.CommandPalette);

// Hover-only surface stays out of the first-load chunk; it is warmed on idle.
const InspectorPopup = dynamic(loadInspectorPopup, {
  ssr: false,
  loading: () => <div id="inspector" />,
});
const CommandPalette = dynamic(loadCommandPalette, {
  ssr: false,
  loading: () => null,
});

interface OrderBlockTerminalProps {
  marketControls: React.ReactNode;
  marketLabel: string;
  availableMarkets?: PaletteMarketOption[];
  stream: TradeStream;
  snapshot: SnapshotPayload;
  detail: TokenDetailPayload | null;
  connectionState: FeedConnectionState;
  lastUpdatedAt: number | null;
  reconnectAttempt?: number;
  loading?: boolean;
  onRetry?: () => void;
  activeWindow: TimeWindow;
  activeRanking: RankingMode;
  onChangeMarket?: (market: string) => void;
  onChangeWindow: (w: TimeWindow) => void;
  onChangeRanking: (r: RankingMode) => void;
  onInspectMint: (mint: string | null) => void;
  theme: ThemeMode;
  isFixtureMode?: boolean;
}

function distToSegment(
  px: number,
  py: number,
  x1: number,
  y1: number,
  x2: number,
  y2: number,
): number {
  const dx = x2 - x1;
  const dy = y2 - y1;
  const len2 = dx * dx + dy * dy;
  if (!len2) return Math.hypot(px - x1, py - y1);
  const t = Math.max(0, Math.min(1, ((px - x1) * dx + (py - y1) * dy) / len2));
  return Math.hypot(px - (x1 + t * dx), py - (y1 + t * dy));
}

function findFlowLineAt(
  items: LivePlumeItem[],
  sx: number,
  sy: number,
): LivePlumeItem | null {
  let best: LivePlumeItem | null = null;
  let bestDist = 13;

  if (sx >= 66 && sx <= 592 && sy >= 90 && sy <= 1185) {
    // Routes fan along a deterministic bend from the beacon to nowY, so only the
    // three segments near the pointer can be the closest hit.
    const zeroY = 702.857;
    const center = Math.floor(((sx - 66) / 526) * 32);
    const first = Math.max(0, center - 1);
    const last = Math.min(31, center + 1);
    for (const st of items) {
      for (let k = first; k <= last; k++) {
        const t0 = k / 32;
        const t1 = (k + 1) / 32;
        const x1 = 66 + 526 * t0;
        const x2 = 66 + 526 * t1;
        if (sx < x1 - 16 || sx > x2 + 16) continue;
        const y1 = zeroY + (st.nowY - zeroY) * t0 * (2 - t0);
        const y2 = zeroY + (st.nowY - zeroY) * t1 * (2 - t1);
        const d = distToSegment(sx, sy, x1, y1, x2, y2);
        if (d < bestDist) {
          bestDist = d;
          best = st;
        }
      }
    }
  } else if (sx > 592 && sx <= 692 && sy >= 96 && sy <= 1160) {
    for (const st of items) {
      const d = Math.abs(sy - st.nowY);
      if (d < bestDist) {
        bestDist = d;
        best = st;
      }
    }
  } else if (sx > 692 && sx <= 1168 && sy >= 16 && sy <= 1180) {
    for (const st of items) {
      if (!st.lens) continue;
      const l = st.lens;
      let prevX = l.sx;
      let prevY = l.sy;
      for (let k = 1; k <= 12; k++) {
        const u = k / 12;
        const m = 1 - u;
        const cx =
          m * m * m * l.sx +
          3 * m * m * u * l.cp1x +
          3 * m * u * u * l.cp2x +
          u * u * u * l.ex;
        const cy =
          m * m * m * l.sy +
          3 * m * m * u * l.cp1y +
          3 * m * u * u * l.cp2y +
          u * u * u * l.ey;
        const d = distToSegment(sx, sy, prevX, prevY, cx, cy);
        if (d < bestDist) {
          bestDist = d;
          best = st;
        }
        prevX = cx;
        prevY = cy;
      }
    }
  }

  return best;
}

export function OrderBlockTerminal({
  marketControls,
  marketLabel,
  availableMarkets = [],
  stream,
  snapshot,
  detail,
  connectionState,
  lastUpdatedAt,
  reconnectAttempt = 0,
  loading = false,
  onRetry,
  activeWindow,
  activeRanking,
  onChangeMarket,
  onChangeWindow,
  onChangeRanking,
  onInspectMint,
  theme,
  isFixtureMode = false,
}: OrderBlockTerminalProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const stageRef = useRef<HTMLDivElement | null>(null);
  const lightRef = useRef<HTMLDivElement | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const cvPlumeRef = useRef<HTMLCanvasElement | null>(null);
  const cvLadderRef = useRef<HTMLCanvasElement | null>(null);
  const cvLensRef = useRef<HTMLCanvasElement | null>(null);
  const cvSpineRef = useRef<HTMLCanvasElement | null>(null);
  const pulses = useRef<TradePulse[]>([]);
  const cvFxRef = useRef<HTMLCanvasElement | null>(null);

  const [stageLayout, setStageLayout] = useState<{
    left: number;
    top: number;
    scale: number;
    tx: number;
    isMobile: boolean;
    tapeWidth: number;
  }>({
    left: 0,
    top: 0,
    scale: 1,
    tx: 1.35277,
    isMobile: false,
    tapeWidth: 0,
  });

  const [pinnedMint, setPinnedMint] = useState<string | null>(null);
  const [inspector, setInspector] = useState<InspectorState | null>(null);
  const [activeTrace, setActiveTrace] = useState<LivePlumeItem[]>([]);
  const [brushedMints, setBrushedMints] = useState<Set<string>>(() => new Set());
  const [brushedGroup, setBrushedGroup] = useState<string | null>(null);
  const [flowCursorPointer, setFlowCursorPointer] = useState(false);

  const [searchOpen, setSearchOpen] = useState(false);
  const [searchSignal, setSearchSignal] = useState(0);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [showFeed, setShowFeed] = useState(true);
  const [tapeOpen, setTapeOpen] = useState(false);
  const closeTape = useCallback(() => setTapeOpen(false), []);

  const flowHoverMintRef = useRef<string | null>(null);
  const flowCursorRef = useRef(false);
  const activeTraceRef = useRef<LivePlumeItem[]>([]);
  const wakeFxRef = useRef<() => void>(() => {});
  const drawnGeometryRef = useRef("");
  const themeRef = useRef<ThemeMode>(theme);
  const stageRectRef = useRef<DOMRect | null>(null);
  const drawDataRef = useRef<() => void>(() => {});
  const tapeUserWidthRef = useRef<number | null>(null);
  const relayoutRef = useRef<() => void>(() => {});
  const moveRafRef = useRef(0);
  const pendingMoveRef = useRef<{
    x: number;
    y: number;
    target: Element | null;
  } | null>(null);

  // The adapter reads only these snapshot fields, so tape-only frames reuse
  // the previous model instead of rebuilding every canvas input.
  const adapted = useMemo(
    () => adaptMeteoraSnapshot(snapshot),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- adapter reads exactly these fields
    [snapshot.rows, snapshot.cards, snapshot.groups, snapshot.searchUniverse, snapshot.breadth],
  );

  const noData = snapshot.rows.length === 0 && snapshot.cards.length === 0;
  const showSkeleton =
    noData &&
    connectionState !== "disconnected" &&
    (loading ||
      connectionState === "connecting" ||
      connectionState === "synchronizing");
  const showEmptyPanel = !showSkeleton && noData;
  const statusText = showSkeleton
    ? "Loading live market data"
    : connectionState === "disconnected"
      ? "Connection lost. Reconnecting."
      : showEmptyPanel
        ? `No swaps in the last ${snapshot.window}`
        : connectionState === "connecting" || connectionState === "synchronizing"
          ? "Updating live market data"
          : "";

  const routes = useRef(adapted.byMint);
  const plumeItemsRef = useRef(adapted.plumeItems);
  const tileByMintRef = useRef(adapted.tileByMint);
  const pinnedMintRef = useRef<string | null>(pinnedMint);
  const onInspectMintRef = useRef(onInspectMint);
  useLayoutEffect(() => {
    routes.current = adapted.byMint;
    plumeItemsRef.current = adapted.plumeItems;
    tileByMintRef.current = adapted.tileByMint;
    pinnedMintRef.current = pinnedMint;
    onInspectMintRef.current = onInspectMint;
  }, [adapted, pinnedMint, onInspectMint]);

  const plumeGeometryKey = useMemo(() => {
    let key = `${snapshot.window}|${theme}`;
    for (const item of adapted.plumeItems) {
      key += `|${item.mint}:${item.side}:${item.isTop ? 1 : 0}:${item.isCard ? 1 : 0}:${Math.round(item.nowY * 100)}:${item.lens ? `${Math.round(item.lens.ex)}:${Math.round(item.lens.ey)}` : ""}`;
    }
    return key;
  }, [adapted.plumeItems, snapshot.window, theme]);

  useEffect(() => {
    pulses.current = [];
  }, [activeWindow, activeRanking, snapshot.subscriptionId]);

  useEffect(() => {
    const timer = window.setInterval(() => {
      const rate = stream.getRate();
      const speed = Math.min(3, Math.sqrt(1 + rate / 10));
      stageRef.current?.querySelectorAll(".beacon .ring").forEach(ring => {
        for (const animation of ring.getAnimations()) {
          animation.updatePlaybackRate(animation.playbackRate * .7 + speed * .3);
        }
      });
    }, 1000);
    return () => clearInterval(timer);
  }, [stream]);

  useEffect(() => {
    activeTraceRef.current = activeTrace.flatMap(item => adapted.byMint.get(item.mint) ?? []);
    wakeFxRef.current();
  }, [activeTrace, adapted.byMint]);

  useEffect(() => {
    themeRef.current = theme;
  }, [theme]);

  // Clear pin and inspector safely when rolling window or ranking changes
  const handleWindowSwitch = useCallback(
    (nextWindow: TimeWindow) => {
      setPinnedMint(null);
      setInspector(null);
      setActiveTrace([]);
      setBrushedMints(new Set());
      setBrushedGroup(null);
      onInspectMint(null);
      onChangeWindow(nextWindow);
    },
    [onChangeWindow, onInspectMint],
  );

  // Keyboard shortcut Cmd+K / Ctrl+K opens the Command Palette
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen(false);
        setPaletteOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // Warm hover and command-palette chunks after first paint
  useEffect(() => {
    const id = setTimeout(() => {
      void loadInspectorPopup();
      void loadCommandPalette();
    }, 1500);
    return () => clearTimeout(id);
  }, []);

  // Fit the stage between the trade feed and the actual dock bounds.
  useLayoutEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const dock = el.querySelector<HTMLElement>(".ob-dock");
    const updateLayout = () => {
      const vw = el.clientWidth;
      const vh = el.clientHeight;
      if (!vw || !vh) return;
      const isMobile = vw < 768;
      const autoTapeWidth = showFeed && vw >= 900 ? Math.min(320, Math.round(vw * 0.2)) : 0;
      const tapeWidth = autoTapeWidth
        ? Math.min(
            Math.max(tapeUserWidthRef.current ?? autoTapeWidth, 160),
            Math.max(160, Math.round(vw * 0.45)),
          )
        : 0;
      const railWidth = isMobile ? 0 : (dock?.offsetWidth ?? 0);
      const header = isMobile ? 28 : 70;
      const availW = Math.max(320, vw - tapeWidth - railWidth);
      const availH = Math.max(240, vh - header);
      const s = Math.min(availW / 1920, availH / 1200);
      const tx = Math.max(1.05, Math.min(1.45, 0.96 / s));
      const next = {
        left: railWidth + tapeWidth + Math.max(0, (availW - 1920 * s) / 2),
        top: header + Math.max(0, (availH - 1200 * s) / 2),
        scale: s,
        tx,
        isMobile,
        tapeWidth,
      };
      setStageLayout((prev) =>
        prev.left === next.left &&
        prev.top === next.top &&
        prev.scale === next.scale &&
        prev.tx === next.tx &&
        prev.isMobile === next.isMobile &&
        prev.tapeWidth === next.tapeWidth
          ? prev
          : next,
      );
    };

    updateLayout();
    relayoutRef.current = updateLayout;
    const ro = new ResizeObserver(updateLayout);
    ro.observe(el);
    if (dock) ro.observe(dock);
    return () => ro.disconnect();
  }, [showFeed]);

  const handleTapeResize = useCallback((next: number) => {
    tapeUserWidthRef.current = next;
    relayoutRef.current();
  }, []);

  // Cache the stage rect per layout change instead of reading it on every
  // pointer event (a forced layout read at pointer frequency).
  useLayoutEffect(() => {
    stageRectRef.current = stageRef.current?.getBoundingClientRect() ?? null;
  }, [stageLayout]);

  useEffect(() => {
  }, [stageLayout.isMobile]);

  // 2. Ambient parallax on #lyLight, coalesced to one write per frame
  useEffect(() => {
    let raf = 0;
    let dx = 0;
    let dy = 0;
    const apply = () => {
      raf = 0;
      if (lightRef.current) {
        lightRef.current.style.transform = `translate3d(${dx}px, ${dy}px, 0)`;
      }
    };
    const handleMove = (e: MouseEvent) => {
      dx = (e.clientX / window.innerWidth - 0.5) * 18;
      dy = (e.clientY / window.innerHeight - 0.5) * 18;
      if (!raf) raf = requestAnimationFrame(apply);
    };
    window.addEventListener("mousemove", handleMove, { passive: true });
    return () => {
      window.removeEventListener("mousemove", handleMove);
      if (raf) cancelAnimationFrame(raf);
    };
  }, []);

  // 3. Theme-only stage canvases
  useEffect(() => {
    if (stageLayout.isMobile) return;
    if (cvLadderRef.current) drawLadderCanvas(cvLadderRef.current, theme);
    if (cvSpineRef.current) drawSpineCanvas(cvSpineRef.current, theme);
  }, [theme, stageLayout.isMobile]);

  // 4. Data-driven stage canvases. Price/volume updates often leave every route's
  // geometry unchanged, so only repaint when the plume/lens geometry key changes.
  useEffect(() => {
    if (stageLayout.isMobile) return;
    const drawData = (force = false) => {
      if (!force && drawnGeometryRef.current === plumeGeometryKey) return;
      drawnGeometryRef.current = plumeGeometryKey;
      if (cvPlumeRef.current)
        drawPlumeCanvas(cvPlumeRef.current, adapted.plumeItems, snapshot, theme);
      if (cvLensRef.current)
        drawLensCanvas(cvLensRef.current, adapted.plumeItems, theme);
    };

    drawDataRef.current = () => drawData(true);
    const raf = requestAnimationFrame(() => drawData());
    return () => cancelAnimationFrame(raf);
  }, [adapted, snapshot, theme, plumeGeometryKey, stageLayout.isMobile]);

  // Repaint once after webfonts settle, not on every data update
  useEffect(() => {
    void document.fonts?.ready.then(() => drawDataRef.current());
  }, []);

  // 5. 60fps #cvFx live comet + trace-back aura loop
  useEffect(() => {
    const cv = cvFxRef.current;
    const root = containerRef.current;
    if (!cv || !root) return;
    const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
    const ctx = cv.getContext("2d");
    if (!ctx) return;

    const w = cv.width;
    const h = cv.height;
    const sx = w / 1920;
    const sy = h / 1200;
    let rafId = 0;
    let painted = false;
    const drawFrame = (now: number) => {
      const batch = stream.advance(now);
      if (!stageLayout.isMobile && batch.length && !motion.matches) {
        enqueueTrades(pulses.current, batch, routes.current, stream.getRate());
      }
      if (stageLayout.isMobile) {
        painted = false;
        return;
      }
      const active = pulses.current.length > 0 || activeTraceRef.current.length > 0;
      if (!active) {
        if (painted) {
          painted = false;
          ctx.clearRect(0, 0, w, h);
        }
        return;
      }
      painted = true;
      ctx.clearRect(0, 0, w, h);
      const isLight = themeRef.current === "light";
      const bull = isLight ? "14,159,99" : "25,229,140";
      const bullHi = isLight ? "8,122,74" : "124,255,196";
      const bear = isLight ? "226,61,79" : "255,59,92";
      const bearHi = isLight ? "194,29,60" : "255,154,168";
      const trace = activeTraceRef.current;
      if (trace.length) {
        const isSingle = trace.length === 1;
        const pulseA = motion.matches ? 1 : 0.78 + 0.22 * Math.sin(performance.now() * 0.005);

        trace.forEach((st) => {
          const isBu = st.side === "bu";
          const col = isBu ? bull : bear;
          const hiCol = isBu ? bullHi : bearHi;

          ctx.beginPath();
          let drawing = false;
          st.ptsPath.forEach((p) => {
            if (p.isGap) {
              drawing = false;
              return;
            }
            const ppx = p.x * sx;
            const ppy = p.y * sy;
            if (!drawing) {
              ctx.moveTo(ppx, ppy);
              drawing = true;
            } else {
              ctx.lineTo(ppx, ppy);
            }
          });
          if (drawing) {
            ctx.lineTo(GATE_X * sx, st.nowY * sy);
          } else {
            ctx.moveTo(GATE_X * sx, st.nowY * sy);
          }
          if (st.lens) {
            const l = st.lens;
            ctx.bezierCurveTo(
              l.cp1x * sx,
              l.cp1y * sy,
              l.cp2x * sx,
              l.cp2y * sy,
              l.ex * sx,
              l.ey * sy,
            );
            if (st.ticketEnd) {
              ctx.lineTo(st.ticketEnd.x * sx, st.ticketEnd.y * sy);
            }
          }

          if (isSingle) {
            ctx.save();
            ctx.lineCap = "round";
            ctx.lineJoin = "round";
            ctx.shadowColor = `rgba(${col},${0.85 * pulseA})`;
            ctx.shadowBlur = 24;
            ctx.strokeStyle = `rgba(${col},${0.25 * pulseA})`;
            ctx.lineWidth = 12;
            ctx.stroke();

            ctx.shadowBlur = 10;
            ctx.strokeStyle = `rgba(${hiCol},${0.72 * pulseA})`;
            ctx.lineWidth = 4.5;
            ctx.stroke();

            ctx.strokeStyle = isLight
              ? `rgba(${hiCol},0.98)`
              : "rgba(244,250,255,0.95)";
            ctx.lineWidth = 2;
            ctx.stroke();
            ctx.restore();

            ctx.fillStyle = isLight ? `rgba(${hiCol},0.95)` : "#FFFFFF";
            ctx.fillRect(593 * sx, st.nowY * sy - 1.5, 96 * sx, 3);
          } else {
            ctx.save();
            ctx.shadowColor = `rgba(${col},0.7)`;
            ctx.shadowBlur = 10;
            ctx.strokeStyle = `rgba(${hiCol},0.85)`;
            ctx.lineWidth = 2.2;
            ctx.stroke();
            ctx.restore();
            ctx.fillStyle = isLight
              ? `rgba(${hiCol},0.9)`
              : "rgba(255,255,255,0.92)";
            ctx.fillRect(593 * sx, st.nowY * sy - 1.5, 96 * sx, 2.6);
          }
        });
      }

      drawTrades(ctx, root, pulses.current, motion.matches);
    };
    const frame = (now: number) => {
      rafId = 0;
      drawFrame(now);
      if (
        pulses.current.length > 0 ||
        activeTraceRef.current.length > 0 ||
        stream.hasPendingWork()
      ) {
        rafId = requestAnimationFrame(frame);
      }
    };
    const ensureFrame = () => {
      if (rafId || document.hidden) return;
      rafId = requestAnimationFrame(frame);
    };
    wakeFxRef.current = ensureFrame;
    const unsubscribeWake = stream.subscribeWake(ensureFrame);
    const syncVisibility = () => {
      cancelAnimationFrame(rafId);
      rafId = 0;
      if (document.hidden) {
        pulses.current.length = 0;
        painted = false;
      } else {
        // Resume with the current tape without replaying background trades.
        stream.advance(performance.now() + 250);
        ensureFrame();
      }
    };
    syncVisibility();
    document.addEventListener("visibilitychange", syncVisibility);
    return () => {
      cancelAnimationFrame(rafId);
      document.removeEventListener("visibilitychange", syncVisibility);
      unsubscribeWake();
      if (wakeFxRef.current === ensureFrame) wakeFxRef.current = () => {};
      pulses.current.length = 0;
    };
  }, [stageLayout.isMobile, stream]);

  const brushMint = useCallback((mint: string, group?: string) => {
    const found = routes.current.get(mint);
    setActiveTrace(found ? [found] : []);
    setBrushedMints(new Set([mint]));
    setBrushedGroup(group ?? found?.row.category ?? null);
  }, []);

  const brushGroup = useCallback((groupId: string) => {
    const matching = plumeItemsRef.current.filter(
      (u) => u.row.category === groupId,
    );
    setActiveTrace(matching);
    setBrushedMints(new Set(matching.map((u) => u.mint)));
    setBrushedGroup(groupId);
  }, []);

  const clearBrush = useCallback(() => {
    if (pinnedMintRef.current) return;
    setActiveTrace([]);
    setBrushedMints(new Set());
    setBrushedGroup(null);
  }, []);

  const unpinAll = useCallback(() => {
    setPinnedMint(null);
    setInspector(null);
    setActiveTrace([]);
    setBrushedMints(new Set());
    setBrushedGroup(null);
    onInspectMintRef.current(null);
  }, []);

  // Click outside interactive elements clears pin
  useEffect(() => {
    const handleDocClick = (e: MouseEvent) => {
      const target = e.target as Element | null;
      if (
        target?.closest(
          "#obFind,#obCmdPalette,.terminal-bar,.ob-dock,.dock-telemetry,.ob-tape-drawer,.recent-trades,#inspector",
        )
      ) {
        return;
      }
      if (pinnedMint) {
        unpinAll();
      }
    };
    document.addEventListener("click", handleDocClick);
    return () => document.removeEventListener("click", handleDocClick);
  }, [pinnedMint, unpinAll]);

  const handleHoverTile = useCallback((tile: LiveTileItem) => {
    if (!pinnedMintRef.current) {
      setInspector({
        row: tile.row,
        anchorLeft: tile.x,
        anchorTop: tile.y,
        anchorWidth: tile.w,
        pinned: false,
      });
      onInspectMintRef.current(tile.mint);
    }
    brushMint(tile.mint, tile.row.category);
  }, [brushMint]);

  const handleLeaveTile = useCallback(() => {
    if (!pinnedMintRef.current) setInspector(null);
    clearBrush();
  }, [clearBrush]);

  const handleClickTile = useCallback((tile: LiveTileItem) => {
    if (pinnedMintRef.current === tile.mint) {
      unpinAll();
    } else {
      setPinnedMint(tile.mint);
      setInspector({
        row: tile.row,
        anchorLeft: tile.x,
        anchorTop: tile.y,
        anchorWidth: tile.w,
        pinned: true,
      });
      brushMint(tile.mint, tile.row.category);
      onInspectMintRef.current(tile.mint);
    }
  }, [brushMint, unpinAll]);

  const handleHoverTicket = useCallback((tk: LiveTicketItem) => {
    if (!pinnedMintRef.current) {
      setInspector({
        row: tk.row,
        anchorLeft: 1368,
        anchorTop: tk.top,
        anchorWidth: 528,
        pinned: false,
      });
      onInspectMintRef.current(tk.mint);
    }
    brushMint(tk.mint, tk.row.category);
  }, [brushMint]);

  const handleLeaveTicket = useCallback(() => {
    if (!pinnedMintRef.current) setInspector(null);
    clearBrush();
  }, [clearBrush]);

  const handleClickTicket = useCallback((tk: LiveTicketItem) => {
    if (pinnedMintRef.current === tk.mint) {
      unpinAll();
    } else {
      setPinnedMint(tk.mint);
      setInspector({
        row: tk.row,
        anchorLeft: 1368,
        anchorTop: tk.top,
        anchorWidth: 528,
        pinned: true,
      });
      brushMint(tk.mint, tk.row.category);
      onInspectMintRef.current(tk.mint);
    }
  }, [brushMint, unpinAll]);

  const handleSelectSearchMint = (mint: string) => {
    const row =
      snapshot.searchUniverse.find((r) => r.mint === mint) ??
      snapshot.rows.find((r) => r.mint === mint);
    if (!row) return;
    const tile = adapted.tileByMint.get(mint);
    setPinnedMint(mint);
    setInspector({
      row,
      anchorLeft: tile ? tile.x : 340,
      anchorTop: tile ? tile.y : 260,
      anchorWidth: tile ? tile.w : 180,
      pinned: true,
    });
    brushMint(mint, row.category);
    onInspectMint(mint);
  };

  const toStageCoords = (clientX: number, clientY: number) => {
    const r = stageRectRef.current;
    if (!r || !r.width || !r.height) return { x: 0, y: 0 };
    return {
      x: ((clientX - r.left) / r.width) * 1920,
      y: ((clientY - r.top) / r.height) * 1200,
    };
  };

  const setFlowCursor = (next: boolean) => {
    if (flowCursorRef.current === next) return;
    flowCursorRef.current = next;
    setFlowCursorPointer(next);
  };

  const processStageMove = (
    clientX: number,
    clientY: number,
    target: Element | null,
  ) => {
    if (pinnedMint) return;
    if (target?.closest(".tile,.ticket,.bridge,#chips .chip,#obFind,#inspector")) {
      if (flowHoverMintRef.current) {
        flowHoverMintRef.current = null;
        setFlowCursor(false);
      }
      return;
    }
    const { x, y } = toStageCoords(clientX, clientY);
    const hit = findFlowLineAt(adapted.plumeItems, x, y);
    if (hit) {
      setFlowCursor(true);
      if (flowHoverMintRef.current !== hit.mint) {
        flowHoverMintRef.current = hit.mint;
        brushMint(hit.mint, hit.row.category);
        const tile = adapted.tileByMint.get(hit.mint);
        setInspector({
          row: hit.row,
          anchorLeft: tile ? tile.x : Math.min(560, x),
          anchorTop: tile ? tile.y : y,
          anchorWidth: tile ? tile.w : 0,
          pinned: false,
        });
        onInspectMint(hit.mint);
      }
    } else if (flowHoverMintRef.current) {
      flowHoverMintRef.current = null;
      setFlowCursor(false);
      setInspector(null);
      clearBrush();
    }
  };

  const handleStageMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    pendingMoveRef.current = {
      x: e.clientX,
      y: e.clientY,
      target: e.target as Element | null,
    };
    if (moveRafRef.current) return;
    moveRafRef.current = requestAnimationFrame(() => {
      moveRafRef.current = 0;
      const pending = pendingMoveRef.current;
      if (pending) processStageMove(pending.x, pending.y, pending.target);
    });
  };

  useEffect(() => {
    return () => {
      if (moveRafRef.current) cancelAnimationFrame(moveRafRef.current);
    };
  }, []);

  const handleStageClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const target = e.target as Element | null;
    if (target?.closest(".tile,.ticket,.bridge,#chips .chip,#obFind,#inspector")) {
      return;
    }
    const { x, y } = toStageCoords(e.clientX, e.clientY);
    const hit = findFlowLineAt(adapted.plumeItems, x, y);
    if (hit) {
      e.stopPropagation();
      if (pinnedMint === hit.mint) {
        unpinAll();
      } else {
        setPinnedMint(hit.mint);
        brushMint(hit.mint, hit.row.category);
        const tile = adapted.tileByMint.get(hit.mint);
        setInspector({
          row: hit.row,
          anchorLeft: tile ? tile.x : Math.min(560, x),
          anchorTop: tile ? tile.y : y,
          anchorWidth: tile ? tile.w : 0,
          pinned: true,
        });
        onInspectMint(hit.mint);
      }
    }
  };

  const isBrushing = activeTrace.length > 0;
  const pinnedRow = useMemo(
    () =>
      pinnedMint
        ? snapshot.searchUniverse.find((r) => r.mint === pinnedMint) ??
          snapshot.rows.find((r) => r.mint === pinnedMint) ??
          null
        : null,
    [pinnedMint, snapshot.searchUniverse, snapshot.rows],
  );

  const liveInspector = useMemo(() => {
    if (!inspector) return null;
    const mint = inspector.row.mint;
    const row = adapted.byMint.get(mint)?.row ?? snapshot.searchUniverse.find(row => row.mint === mint);
    if (!row) return null;
    if (inspector.pinned) return { ...inspector, row };
    const tile = adapted.tileByMint.get(mint);
    const ticket = adapted.tickets.find(ticket => ticket.mint === mint);
    if (inspector.anchorLeft === 1368 && ticket) return { ...inspector, row, anchorTop: ticket.top };
    if (tile) return { ...inspector, row, anchorLeft: tile.x, anchorTop: tile.y, anchorWidth: tile.w };
    return { ...inspector, row };
  }, [inspector, adapted, snapshot.searchUniverse]);

  return (
    <StreamContext.Provider value={stream}>
    <div ref={containerRef} className="ob-terminal" id="terminal">
      <div id="atmo" aria-hidden="true" />
      <div id="grain" aria-hidden="true" />
      <span className="ob-sr-only" role="status" aria-live="polite">
        {statusText}
      </span>
      <LiveStatusChip
        connectionState={connectionState}
        asOf={snapshot.asOf}
        lastUpdatedAt={lastUpdatedAt}
        reconnectAttempt={reconnectAttempt}
        onRetry={onRetry}
      />

      <GlobalMarketStats />
      <header className="terminal-bar">
        <button type="button" className="terminal-search" data-dock-search-trigger
          onClick={() => { setSearchOpen(true); setSearchSignal(value => value + 1); }}>
          <Search size={14} /> Search tokens <kbd>⌘ K</kbd>
        </button>
        <strong>{marketLabel}</strong>
        <span>{snapshot.window} volume <b>{showSkeleton ? "—" : formatUsdCompact(snapshot.venueVolumeUsd)}</b></span>
        <span className="terminal-executions">Swaps <b>{showSkeleton ? "—" : snapshot.totalExecutions.toLocaleString("en-US")}</b></span>
        <TradeRate />
        <TradeStrip
          loading={showSkeleton}
          disconnected={connectionState === "disconnected"}
          onOpen={() => setTapeOpen(true)}
        />
        <time>{snapshot.asOf ? formatUtcClock(snapshot.asOf) : "Syncing"}</time>
        <button type="button" className="feed-toggle" aria-pressed={showFeed}
          onClick={() => setShowFeed(value => !value)} title="Toggle recent trades panel">
          <PanelLeft size={14} /> Trades
        </button>
      </header>
      {isFixtureMode ? (
        <div className="ob-fixture-banner">
          FIXTURE PREVIEW — NOT LIVE MAINNET DATA
        </div>
      ) : null}

      <div
        ref={stageRef}
        id="stage"
        className={`t3off crest2 amb${isBrushing ? " brush" : ""}`}
        role="region"
        aria-label={formatVenueName(snapshot.venue)}
        aria-busy={showSkeleton || undefined}
        style={
          {
            left: `${stageLayout.left}px`,
            top: `${stageLayout.top}px`,
            transform: `scale(${stageLayout.scale})`,
            display: stageLayout.isMobile ? "none" : undefined,
            cursor: flowCursorPointer ? "pointer" : undefined,
            "--tx": stageLayout.tx.toFixed(5),
          } as React.CSSProperties
        }
        onMouseMove={handleStageMouseMove}
        onClick={handleStageClick}
      >
        <div className="L" id="lyBase" />
        <div ref={lightRef} className="L" id="lyLight" />
        <div className="L" id="lyHalves" />
        <div className="L" id="lyVig" />
        <div id="topRail" className="in" />

        <div id="crest">
          <div className="flow-summary">
            <span>Incoming flow<TradeRate /></span>
            <span>Advancing<b className="up">{snapshot.breadth.advancing}</b></span>
            <span>Declining<b className="dn">{snapshot.breadth.declining}</b></span>
            <span>Eligible<b>{snapshot.breadth.eligible}</b></span>
          </div>
        </div>
        <div id="plumeWrap">
          <canvas
            ref={cvPlumeRef}
            className="cv dimmable"
            width={772}
            height={1555}
            id="cvPlume"
            style={{
              left: "60px",
              top: "94px",
              width: "540px",
              height: "1088px",
            }}
          />
        </div>

        {/* Live Group / Category Chips */}
        <div id="chips">
          {adapted.chips.map(({ group, y }) => {
            const ret = group.returnPct;
            const dir = ret === null || ret >= 0 ? "up" : "dn";
            const isHot = brushedGroup === group.id;
            return (
              <div
                key={group.id}
                className={`chip ${dir}${isHot ? " hot" : ""}`}
                data-sec={group.id}
                style={{ left: "72px", top: `${y}px` }}
                title={`${group.label} · ${group.advancing}/${group.eligible} advancing · Benchmark: ${group.benchmark}`}
                tabIndex={0}
                aria-label={`${group.label}, benchmark ${group.benchmark}, ${formatSignedPct(ret)}`}
                onMouseEnter={() => brushGroup(group.id)}
                onMouseLeave={clearBrush}
                onFocus={() => brushGroup(group.id)}
                onBlur={clearBrush}
              >
                <div className="r1">
                  <span className="cap">
                    {group.label}
                  </span>
                  <span className="v">{formatSignedPct(ret)}</span>
                </div>
              </div>
            );
          })}
        </div>

        <div id="idxTags" />

        {/* Ladder, Lens, Spine */}
        <div id="ladderWrap">
          <canvas
            ref={cvLadderRef}
            className="cv dimmable"
            width={169}
            height={1532}
            id="cvLadder"
            style={{
              left: "584px",
              top: "92px",
              width: "118px",
              height: "1072px",
            }}
          />
          <canvas
            ref={cvLensRef}
            className="cv dimmable"
            width={986}
            height={1715}
            id="cvLens"
            style={{
              left: "686px",
              top: 0,
              width: "690px",
              height: "1200px",
            }}
          />
          <canvas
            ref={cvSpineRef}
            className="cv"
            width={2687}
            height={267}
            id="cvSpine"
            style={{
              left: "40px",
              top: "556px",
              width: "1880px",
              height: "186.857px",
            }}
          />
        </div>

        {/* Nodes & Live Snapshot Counts */}
        <div id="nodes">
          <div
            className="nowglow"
            id="nowGlow"
            style={{ left: "590.5px", top: "96px", height: "1056px" }}
          />
          <div
            className="nowline"
            id="nowLine"
            style={{ left: "590px", top: "96px", height: "1056px" }}
          />
          <div
            className="node beacon"
            id="nBeacon"
            style={{
              left: "66px",
              top: "702.857px",
              width: "6px",
              height: "6px",
            }}
          >
            <div className="ring" />
          </div>
          <div
            className="node dia st"
            id="nNow"
            style={{
              left: "590px",
              top: "702.857px",
              width: "6.22px",
              height: "6.22px",
            }}
          />
          <div
            className="node st"
            id="nGate"
            style={{
              left: "690px",
              top: "702.857px",
              width: "10px",
              height: "10px",
            }}
          />
          <div
            className="node st"
            id="nLens"
            style={{
              left: "810px",
              top: "596px",
              width: "12px",
              height: "12px",
            }}
          />
          <div
            className="reactor in"
            id="nReactor"
            style={{ left: "1354px", top: "596px" }}
          >
            <div className="pressure" style={{ opacity: Math.min(1, Math.log1p(snapshot.telemetry?.pendingCount ?? 0) / 6) }}>
              <div className="halo" />
            </div>
            <div className="halo" />
            <svg width="40" height="40" viewBox="0 0 40 40">
              <g className="r1">
                <circle
                  cx="20"
                  cy="20"
                  r="11"
                  fill="none"
                  stroke="rgba(232,241,255,.75)"
                  strokeWidth="1.2"
                  strokeDasharray="3 3"
                />
              </g>
              <g className="r2">
                <circle
                  cx="20"
                  cy="20"
                  r="17"
                  fill="none"
                  stroke="rgba(169,184,255,.55)"
                  strokeWidth="1"
                  strokeDasharray="6 4"
                />
              </g>
            </svg>
            <div className="core" />
          </div>

          <div
            className="cnt c209 in"
            id="cnt210"
            style={{ left: "583px", top: "694.857px" }}
            title={`Observed mints: ${snapshot.breadth.totalObserved} (${snapshot.breadth.eligible} eligible, ${snapshot.breadth.excluded} excluded)`}
          >
            <i
              className="ld"
              style={{
                left: 0,
                top: 0,
                width: "6.4px",
                transform: "rotate(51.3deg)",
              }}
            />
            <b className="bl-r">{snapshot.breadth.totalObserved}</b>
          </div>
          <div
            className="cnt c40 in"
            id="cnt40"
            style={{ left: "698px", top: "694.857px" }}
            title="Ranked mosaic tiles"
          >
            <i
              className="ld"
              style={{
                left: 0,
                top: 0,
                width: "6.0px",
                transform: "rotate(131.6deg)",
              }}
            />
            <b className="bl">{adapted.tiles.length}</b>
          </div>
          <div
            className="cnt c6 in"
            id="cnt6"
            style={{ left: "1374px", top: "596px" }}
            title="Featured token cards"
          >
            <i
              className="ld"
              style={{
                left: 0,
                top: 0,
                width: "11.0px",
                transform: "rotate(180deg)",
              }}
            />
            <b className="ml">{adapted.tickets.length}</b>
          </div>

          <div
            className="gwin"
            id="gwinTop"
            style={{
              left: "593px",
              top: "104px",
              width: "96px",
              height: "99.8095px",
            }}
          >
            {Array.from({
              length: Math.min(10, Math.max(2, snapshot.breadth.advancing)),
            }).map((_, idx) => (
              <i
                key={idx}
                className="gmote ob-bull"
                style={
                  {
                    left: `${6 + ((idx * 17) % 64)}px`,
                    top: `${8 + ((idx * 19) % 82)}px`,
                    "--dx": `${16 + (idx % 5) * 4}px`,
                    "--dy": `${((idx % 3) - 1) * 3}px`,
                    "--md": `${8.5 + (idx % 4) * 1.3}s`,
                    "--mdl": `${-(idx * 1.1)}s`,
                    "--mo": 0.72,
                  } as React.CSSProperties
                }
              />
            ))}
          </div>

          <div
            className="gwin"
            id="gwinBot"
            style={{
              left: "593px",
              top: "1052.19px",
              width: "96px",
              height: "99.8095px",
            }}
          >
            {Array.from({
              length: Math.min(10, Math.max(2, snapshot.breadth.declining)),
            }).map((_, idx) => (
              <i
                key={idx}
                className="gmote ob-bear"
                style={
                  {
                    left: `${8 + ((idx * 13) % 64)}px`,
                    top: `${8 + ((idx * 23) % 82)}px`,
                    "--dx": `${16 + (idx % 5) * 4}px`,
                    "--dy": `${((idx % 3) - 1) * 3}px`,
                    "--md": `${8.8 + (idx % 4) * 1.2}s`,
                    "--mdl": `${-(idx * 1.3)}s`,
                    "--mo": 0.72,
                  } as React.CSSProperties
                }
              />
            ))}
          </div>
        </div>

        {/* Up to 40 Mosaic Tiles */}
        <TileGrid
          tiles={adapted.tiles}
          brushedMints={brushedMints}
          revealedTiles={adapted.tiles.length}
          revealedRets={adapted.tiles.length}
          onHoverTile={handleHoverTile}
          onLeaveTile={handleLeaveTile}
          onClickTile={handleClickTile}
        />

        {/* Up to 6 Featured Cards */}
        <TicketList
          key={`${snapshot.market}-${snapshot.window}-${snapshot.ranking}`}
          snapshot={snapshot}
          tickets={adapted.tickets}
          brushedMints={brushedMints}
          revealedBridges={adapted.tickets.length}
          revealedTickets={adapted.tickets.length}
          onHoverTicket={handleHoverTicket}
          onLeaveTicket={handleLeaveTicket}
          onClickTicket={handleClickTicket}
        />

        {/* Live FX & Trace-Back Overlay */}
        <div id="fxWrap">
          <canvas
            ref={cvFxRef}
            className="cv"
            width={1920}
            height={1200}
            id="cvFx"
            style={{
              left: 0,
              top: 0,
              width: "1920px",
              height: "1200px",
            }}
          />
        </div>

        {/* Hover / Pinned Token Inspector */}
        <InspectorPopup
          snapshot={snapshot}
          connectionState={connectionState}
          onClose={unpinAll}
          inspector={liveInspector}
          detail={detail}
        />

        {showSkeleton ? <StageSkeleton /> : null}
        {showEmptyPanel ? (
          <StageEmpty
            window={snapshot.window}
            market={snapshot.market}
            marketLabel={marketLabel}
            partial={snapshot.completeness !== "current"}
            offline={connectionState === "disconnected"}
            onChangeWindow={handleWindowSwitch}
            onChangeMarket={onChangeMarket}
            onRetry={onRetry}
          />
        ) : null}
      </div>

      {/* Virtualized Mint/Symbol Search Popover */}
      {stageLayout.isMobile ? (
        <MobileTerminal
          snapshot={snapshot}
          detail={detail}
          connectionState={connectionState}
          pinnedMint={pinnedMint}
          loading={showSkeleton}
          onRetry={onRetry}
          onChangeWindow={handleWindowSwitch}
          onChangeMarket={onChangeMarket}
          onSelectMint={(mint) => {
            setPinnedMint(mint);
            onInspectMint(mint);
          }}
        />
      ) : null}

      <StockSearch
        items={adapted.searchItems}
        inputRef={searchInputRef}
        loading={showSkeleton}
        disconnected={connectionState === "disconnected"}
        onSelectMint={handleSelectSearchMint}
        openSignal={searchSignal}
        visible={searchOpen}
        onClose={() => setSearchOpen(false)}
      />

      {/* Right / Bottom Floating Dock */}
      {stageLayout.tapeWidth ? (
        <RecentTrades
          key={snapshot.subscriptionId}
          width={stageLayout.tapeWidth}
          loading={showSkeleton}
          disconnected={connectionState === "disconnected"}
          onResize={handleTapeResize}
        />
      ) : null}
      <FloatingDock
        marketControls={marketControls}
        marketLabel={marketLabel}
        snapshot={snapshot}
        connectionState={connectionState}
        lastUpdatedAt={lastUpdatedAt}
        reconnectAttempt={reconnectAttempt}
        window={activeWindow}
        ranking={activeRanking}
        searchOpen={searchOpen}
        tapeOpen={tapeOpen}
        onChangeWindow={handleWindowSwitch}
        onChangeRanking={onChangeRanking}
        onToggleSearch={() => {
          setPaletteOpen(false);
          setSearchOpen((prev) => !prev);
          setSearchSignal((s) => s + 1);
        }}
        onOpenPalette={() => {
          setSearchOpen(false);
          setPaletteOpen(true);
        }}
        onToggleTape={() => setTapeOpen((prev) => !prev)}
      />

      {paletteOpen ? (
        <CommandPalette
          open={paletteOpen}
          tokens={snapshot.searchUniverse.length ? snapshot.searchUniverse : snapshot.rows}
          markets={availableMarkets}
          activeMarket={snapshot.market}
          activeWindow={activeWindow}
          activeRanking={activeRanking}
          onClose={() => setPaletteOpen(false)}
          onSelectMint={handleSelectSearchMint}
          onChangeMarket={(nextMarket) => onChangeMarket?.(nextMarket)}
          onChangeWindow={handleWindowSwitch}
          onChangeRanking={onChangeRanking}
          onToggleTape={() => setTapeOpen((prev) => !prev)}
        />
      ) : null}

      {/* Live Finalized Trade Tape Drawer */}
      {tapeOpen && <TradeTapeDrawer
        key={JSON.stringify([snapshot.subscriptionId, pinnedMint, tapeOpen])}
        marketLabel={marketLabel}
        open={tapeOpen}
        loading={showSkeleton}
        disconnected={connectionState === "disconnected"}
        pinnedMint={pinnedMint}
        pinnedSymbol={pinnedRow?.symbol ?? null}
        onClose={closeTape}
        onClearPin={unpinAll}
      />}
    </div>
    </StreamContext.Provider>
  );
}