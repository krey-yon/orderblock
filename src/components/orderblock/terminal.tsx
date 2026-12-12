"use client";

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import dynamic from "next/dynamic";
import {
  drawAxisCanvas,
  drawLadderCanvas,
  drawLensCanvas,
  drawPlumeCanvas,
  drawPulseCanvas,
  drawSpineCanvas,
  drawWallsCanvas,
} from "@/components/orderblock/canvas-drawers";
import { FloatingDock } from "@/components/orderblock/floating-dock";
import type { InspectorState } from "@/components/orderblock/inspector-popup";
import { StockSearch } from "@/components/orderblock/stock-search";
import { TicketList } from "@/components/orderblock/ticket-list";
import { TileGrid } from "@/components/orderblock/tile-grid";
import { drawTrades, enqueueTrades, type TradePulse } from "./trade-pulses";
import { TradeStrip, TradeTapeDrawer } from "@/components/orderblock/trade-tape-drawer";
import {
  adaptMeteoraSnapshot,
  formatSignedPct,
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
  TradeTapeItem,
} from "@/types/meteora";
import type { ThemeMode } from "@/types/orderblock";

const loadInspectorPopup = () =>
  import("@/components/orderblock/inspector-popup").then((m) => m.InspectorPopup);
const loadMobileTerminal = () =>
  import("@/components/orderblock/mobile-terminal").then((m) => m.MobileTerminal);

// Hover-only and mobile-only surfaces stay out of the first-load chunk.
const InspectorPopup = dynamic(loadInspectorPopup, {
  ssr: false,
  loading: () => <div id="inspector" />,
});
const MobileTerminal = dynamic(loadMobileTerminal, { ssr: false });

interface OrderBlockTerminalProps {
  marketControls: React.ReactNode;
  marketLabel: string;
  tradeQueue: React.RefObject<TradeTapeItem[]>;
  snapshot: SnapshotPayload;
  detail: TokenDetailPayload | null;
  connectionState: FeedConnectionState;
  lastUpdatedAt: number | null;
  activeWindow: TimeWindow;
  activeRanking: RankingMode;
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
    for (const st of items) {
      const pts = st.ptsPath;
      for (let i = 0; i < pts.length - 1; i++) {
        if (pts[i].isGap || pts[i + 1].isGap) continue;
        if (sx < pts[i].x - 16 || sx > pts[i + 1].x + 16) continue;
        const d = distToSegment(
          sx,
          sy,
          pts[i].x,
          pts[i].y,
          pts[i + 1].x,
          pts[i + 1].y,
        );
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
  tradeQueue,
  snapshot,
  detail,
  connectionState,
  lastUpdatedAt,
  activeWindow,
  activeRanking,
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

  const cvPulseRef = useRef<HTMLCanvasElement | null>(null);
  const cvAxisRef = useRef<HTMLCanvasElement | null>(null);
  const cvPlumeRef = useRef<HTMLCanvasElement | null>(null);
  const cvWallsRef = useRef<HTMLCanvasElement | null>(null);
  const cvLadderRef = useRef<HTMLCanvasElement | null>(null);
  const cvLensRef = useRef<HTMLCanvasElement | null>(null);
  const cvSpineRef = useRef<HTMLCanvasElement | null>(null);
  const pulses = useRef<TradePulse[]>([]);
  const cvFxRef = useRef<HTMLCanvasElement | null>(null);

  // Shifted left (`left: 0`) to reserve space for Floating Dock cleanly
  const [stageLayout, setStageLayout] = useState<{
    left: number;
    top: number;
    scale: number;
    tx: number;
    isMobile: boolean;
    dockLeft: number | null;
    drawerRight: number | null;
  }>({
    left: 0,
    top: 0,
    scale: 1,
    tx: 1.35277,
    isMobile: false,
    dockLeft: null,
    drawerRight: null,
  });

  const [pinnedMint, setPinnedMint] = useState<string | null>(null);
  const [inspector, setInspector] = useState<InspectorState | null>(null);
  const [activeTrace, setActiveTrace] = useState<LivePlumeItem[]>([]);
  const [brushedMints, setBrushedMints] = useState<Set<string>>(() => new Set());
  const [brushedGroup, setBrushedGroup] = useState<string | null>(null);
  const [flowCursorPointer, setFlowCursorPointer] = useState(false);

  const [searchOpen, setSearchOpen] = useState(false);
  const [searchSignal, setSearchSignal] = useState(0);
  const [tapeOpen, setTapeOpen] = useState(false);

  const flowHoverMintRef = useRef<string | null>(null);
  const activeTraceRef = useRef<LivePlumeItem[]>([]);
  const themeRef = useRef<ThemeMode>(theme);
  const stageHiddenRef = useRef(false);
  const stageRectRef = useRef<DOMRect | null>(null);
  const drawDataRef = useRef<() => void>(() => {});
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
    [snapshot.rows, snapshot.cards, snapshot.groups, snapshot.searchUniverse],
  );

  useEffect(() => {
    pulses.current = [];
  }, [activeWindow, activeRanking, snapshot.subscriptionId]);

  useEffect(() => {
    const trades = tradeQueue.current.splice(0);
    if (trades.length) enqueueTrades(pulses.current, trades, adapted.byMint);
  }, [adapted, tradeQueue, snapshot.tape]);

  useEffect(() => {
    activeTraceRef.current = activeTrace;
  }, [activeTrace]);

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

  // Keyboard shortcut Cmd+K / Ctrl+K for token search
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen((prev) => !prev);
        setSearchSignal((s) => s + 1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  // 1. Scale #stage uniformly shifted left (`left: 0`) with right reserve for Floating Dock
  useLayoutEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const updateLayout = () => {
      const vw = el.clientWidth;
      const vh = el.clientHeight;
      if (!vw || !vh) return;
      const isMobile = vw < 768;
      const rightReserve = isMobile ? 0 : 198;
      const bottomReserve = isMobile ? 64 : 36;
      const availW = Math.max(320, vw - rightReserve);
      const availH = Math.max(240, vh - bottomReserve);
      const s = Math.min(availW / 1920, availH / 1200);
      const tx = Math.max(1.05, Math.min(1.45, 0.96 / s));
      const dockLeft = isMobile ? null : vw - 186;
      const drawerRight = dockLeft !== null ? Math.max(16, vw - dockLeft + 10) : null;
      const next = {
        left: Math.max(0, (availW - 1920 * s) / 2),
        top: Math.max(0, (availH - 1200 * s) / 2),
        scale: s,
        tx,
        isMobile,
        dockLeft,
        drawerRight,
      };
      setStageLayout((prev) =>
        prev.left === next.left &&
        prev.top === next.top &&
        prev.scale === next.scale &&
        prev.tx === next.tx &&
        prev.isMobile === next.isMobile &&
        prev.dockLeft === next.dockLeft &&
        prev.drawerRight === next.drawerRight
          ? prev
          : next,
      );
    };

    updateLayout();
    const ro = new ResizeObserver(updateLayout);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Cache the stage rect per layout change instead of reading it on every
  // pointer event (a forced layout read at pointer frequency).
  useLayoutEffect(() => {
    stageRectRef.current = stageRef.current?.getBoundingClientRect() ?? null;
  }, [stageLayout]);

  useEffect(() => {
    stageHiddenRef.current = stageLayout.isMobile;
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
    if (cvLadderRef.current) drawLadderCanvas(cvLadderRef.current, theme);
    if (cvSpineRef.current) drawSpineCanvas(cvSpineRef.current, theme);
  }, [theme]);

  // 4. Data-driven stage canvases
  useEffect(() => {
    const drawData = () => {
      if (cvPulseRef.current) drawPulseCanvas(cvPulseRef.current, snapshot, theme);
      if (cvAxisRef.current)
        drawAxisCanvas(cvAxisRef.current, adapted.minRet, adapted.maxRet, theme);
      if (cvPlumeRef.current)
        drawPlumeCanvas(cvPlumeRef.current, adapted.plumeItems, snapshot, theme);
      if (cvWallsRef.current) drawWallsCanvas(cvWallsRef.current, snapshot, theme);
      if (cvLensRef.current)
        drawLensCanvas(cvLensRef.current, adapted.plumeItems, theme);
    };

    drawData();
    drawDataRef.current = drawData;
  }, [adapted, snapshot, theme]);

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
    let spineT = 0;
    let rafId = 0;
    const motes = Array.from({ length: 42 }, (_, i) => ({
      t: (i * 0.6180339) % 1,
      spd: 0.00055 + (i % 7) * 0.00014,
      yOff: ((i * 29) % 440) - 220,
      isBull: i % 2 === 0,
      r: i % 4 === 0 ? 1.8 : 1.15,
    }));

    const frame = () => {
      if (document.hidden || stageHiddenRef.current) {
        if (document.hidden) pulses.current = [];
        rafId = requestAnimationFrame(frame);
        return;
      }
      ctx.clearRect(0, 0, w, h);
      const isLight = themeRef.current === "light";
      const bull = isLight ? "14,159,99" : "25,229,140";
      const bullHi = isLight ? "8,122,74" : "124,255,196";
      const bear = isLight ? "226,61,79" : "255,59,92";
      const bearHi = isLight ? "194,29,60" : "255,154,168";
      const spineCol = isLight ? "88,86,242" : "232,241,255";

      // Subtle ambient flow motes drifting left-to-gate matching template depth
      for (const m of motes) {
        m.t = (m.t + m.spd) % 1;
        const mx = (66 + m.t * (690 - 66)) * sx;
        const spread = Math.sin(m.t * Math.PI) * m.yOff;
        const my = (702.857 + (m.isBull ? -Math.abs(spread) : Math.abs(spread)) * 0.85) * sy;
        const alpha = Math.sin(m.t * Math.PI) * (isLight ? 0.28 : 0.36);
        if (alpha > 0.02) {
          ctx.fillStyle = `rgba(${m.isBull ? bullHi : bearHi},${alpha.toFixed(2)})`;
          ctx.beginPath();
          ctx.arc(mx, my, m.r * sx, 0, Math.PI * 2);
          ctx.fill();
        }
      }

      spineT = (spineT + 0.0032) % 1;
      const px = (66 + spineT * (1354 - 66)) * sx;
      let py: number;
      if (px / sx <= 690) py = 702.857 * sy;
      else if (px / sx >= 810) py = 596 * sy;
      else {
        const u = (px / sx - 690) / 120;
        const s = u * u * (3 - 2 * u);
        py = (702.857 + (596 - 702.857) * s) * sy;
      }
      const g = ctx.createRadialGradient(px, py, 0, px, py, 16);
      g.addColorStop(0, `rgba(${spineCol},0.9)`);
      g.addColorStop(1, `rgba(${spineCol},0)`);
      ctx.fillStyle = g;
      ctx.beginPath();
      ctx.arc(px, py, 16, 0, Math.PI * 2);
      ctx.fill();

      const trace = activeTraceRef.current;
      if (trace.length) {
        const isSingle = trace.length === 1;
        const pulseA = 0.78 + 0.22 * Math.sin(performance.now() * 0.005);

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
      rafId = requestAnimationFrame(frame);
    };

    rafId = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(rafId);
  }, []);

  const brushMint = useCallback(
    (mint: string, group?: string) => {
      const found = adapted.byMint.get(mint);
      setActiveTrace(found ? [found] : []);
      setBrushedMints(new Set([mint]));
      setBrushedGroup(group ?? found?.row.category ?? null);
    },
    [adapted.byMint],
  );

  const brushGroup = useCallback(
    (groupId: string) => {
      const matching = adapted.plumeItems.filter(
        (u) => u.row.category === groupId,
      );
      setActiveTrace(matching);
      setBrushedMints(new Set(matching.map((u) => u.mint)));
      setBrushedGroup(groupId);
    },
    [adapted.plumeItems],
  );

  const clearBrush = useCallback(() => {
    if (pinnedMint) return;
    setActiveTrace([]);
    setBrushedMints(new Set());
    setBrushedGroup(null);
  }, [pinnedMint]);

  const unpinAll = useCallback(() => {
    setPinnedMint(null);
    setInspector(null);
    setActiveTrace([]);
    setBrushedMints(new Set());
    setBrushedGroup(null);
    onInspectMint(null);
  }, [onInspectMint]);

  // Click outside interactive elements clears pin
  useEffect(() => {
    const handleDocClick = (e: MouseEvent) => {
      const target = e.target as Element | null;
      if (
        target?.closest(
          "#obFind,.ob-dock,.dock-telemetry,.ob-tape-drawer,#inspector",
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

  const handleHoverTile = (tile: LiveTileItem) => {
    if (!pinnedMint) {
      setInspector({
        row: tile.row,
        anchorLeft: tile.x,
        anchorTop: tile.y,
        anchorWidth: tile.w,
        pinned: false,
      });
      onInspectMint(tile.mint);
    }
    brushMint(tile.mint, tile.row.category);
  };

  const handleLeaveTile = () => {
    if (!pinnedMint) setInspector(null);
    clearBrush();
  };

  const handleClickTile = (tile: LiveTileItem) => {
    if (pinnedMint === tile.mint) {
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
      onInspectMint(tile.mint);
    }
  };

  const handleHoverTicket = (tk: LiveTicketItem) => {
    if (!pinnedMint) {
      setInspector({
        row: tk.row,
        anchorLeft: 1368,
        anchorTop: tk.top,
        anchorWidth: 528,
        pinned: false,
      });
      onInspectMint(tk.mint);
    }
    brushMint(tk.mint, tk.row.category);
  };

  const handleLeaveTicket = () => {
    if (!pinnedMint) setInspector(null);
    clearBrush();
  };

  const handleClickTicket = (tk: LiveTicketItem) => {
    if (pinnedMint === tk.mint) {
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
      onInspectMint(tk.mint);
    }
  };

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
    const r = stageRef.current?.getBoundingClientRect();
    if (!r || !r.width || !r.height) return { x: 0, y: 0 };
    return {
      x: ((clientX - r.left) / r.width) * 1920,
      y: ((clientY - r.top) / r.height) * 1200,
    };
  };

  const handleStageMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    if (pinnedMint) return;
    const target = e.target as Element | null;
    if (target?.closest(".tile,.ticket,.bridge,#chips .chip,#obFind,#inspector")) {
      if (flowHoverMintRef.current) {
        flowHoverMintRef.current = null;
        setFlowCursorPointer(false);
      }
      return;
    }
    const { x, y } = toStageCoords(e.clientX, e.clientY);
    const hit = findFlowLineAt(adapted.plumeItems, x, y);
    if (hit) {
      setFlowCursorPointer(true);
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
      setFlowCursorPointer(false);
      setInspector(null);
      clearBrush();
    }
  };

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
  const leadGroup = snapshot.groups[0] ?? null;
  const pinnedRow = pinnedMint
    ? snapshot.searchUniverse.find((r) => r.mint === pinnedMint) ??
      snapshot.rows.find((r) => r.mint === pinnedMint) ??
      null
    : null;

  return (
    <div ref={containerRef} className="ob-terminal" id="terminal">
      <div id="atmo" aria-hidden="true" />
      <div id="grain" aria-hidden="true" />

      {isFixtureMode ? (
        <div className="ob-fixture-banner">
          FIXTURE PREVIEW — NOT LIVE MAINNET DATA
        </div>
      ) : null}

      <div
        ref={stageRef}
        id="stage"
        className={`t3off crest2 amb${isBrushing ? " brush" : ""}`}
        aria-label={snapshot.venue}
        style={
          {
            width: "1920px",
            height: "1200px",
            left: `${stageLayout.left}px`,
            top: `${stageLayout.top}px`,
            transform: `scale(${stageLayout.scale})`,
            display: stageLayout.isMobile ? "none" : undefined,
            cursor: flowCursorPointer ? "pointer" : undefined,
            "--tx": stageLayout.tx.toFixed(5),
            "--txc": "1.3",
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

        {/* Crest: Breadth, Leading Benchmark & Venue Status */}
        <div id="crest">
          <div
            className="blk pulse tight"
            style={{ left: "24px", top: "12px", width: "672px", height: "82px" }}
            role="img"
            aria-label={`${snapshot.breadth.totalObserved} observed tokens (${snapshot.breadth.eligible} eligible, ${snapshot.breadth.excluded} excluded): ${snapshot.breadth.advancing} advancing, ${snapshot.breadth.declining} declining`}
          >
            <canvas
              ref={cvPulseRef}
              className="pcv"
              id="cvPulse"
              width={960}
              height={117}
              style={{ width: "672px", height: "82px" }}
            />
            <div className="pcount">
              <div className="pc b">
                <span className="k">
                  <svg viewBox="0 0 8 8">
                    <path d="M4 1.2l3.2 5.4H.8z" />
                  </svg>
                  ADVANCING
                </span>
                <b>{snapshot.breadth.advancing}</b>
              </div>
              <div className="pc r">
                <span className="k">
                  <svg viewBox="0 0 8 8">
                    <path d="M4 6.8L.8 1.4h6.4z" />
                  </svg>
                  DECLINING
                </span>
                <b>{snapshot.breadth.declining}</b>
              </div>
            </div>
            <i className="pz" style={{ left: "298px", top: "47px" }} />
            <div
              className={`ptag ${(leadGroup?.returnPct ?? 0) >= 0 ? "up" : "dn"}`}
              data-sec={leadGroup?.id ?? "none"}
              style={{
                left: "290px",
                top: "1px",
                opacity: 1,
                maxWidth: "235px",
                overflow: "hidden",
                textOverflow: "ellipsis",
                whiteSpace: "nowrap",
              }}
              title={
                leadGroup
                  ? `${leadGroup.label} · ${leadGroup.benchmark}`
                  : snapshot.venue
              }
            >
              <b>
                {leadGroup
                  ? `${leadGroup.label} (${leadGroup.advancing}/${leadGroup.eligible})`
                  : marketLabel}
              </b>
              <span className="v">
                {leadGroup
                  ? formatSignedPct(leadGroup.returnPct)
                  : snapshot.asOf > 0
                    ? formatUtcClock(snapshot.asOf)
                    : "SYNC"}
              </span>
            </div>
          </div>
        </div>

        {/* Plume Canvases */}
        <div id="plumeWrap">
          <canvas
            ref={cvAxisRef}
            className="cv dimmable"
            width={94}
            height={1532}
            id="cvAxis"
            style={{ left: 0, top: "92px", width: "66px", height: "1072px" }}
          />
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
          <canvas
            ref={cvWallsRef}
            className="cv dimmable"
            width={772}
            height={1555}
            id="cvWalls"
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
                title={`${group.label} · Benchmark: ${group.benchmark}`}
                onMouseEnter={() => brushGroup(group.id)}
                onMouseLeave={clearBrush}
              >
                <div className="r1">
                  <span className="cap">
                    {group.label} ({group.advancing}/{group.eligible})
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
          theme={theme}
          brushedMints={brushedMints}
          revealedTiles={adapted.tiles.length}
          revealedRets={adapted.tiles.length}
          onHoverTile={handleHoverTile}
          onLeaveTile={handleLeaveTile}
          onClickTile={handleClickTile}
        />

        {/* Up to 6 Featured Cards */}
        <TicketList
          tickets={adapted.tickets}
          theme={theme}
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
            width={2744}
            height={1715}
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
        <InspectorPopup inspector={inspector} detail={detail} theme={theme} />
      </div>

      {/* Virtualized Mint/Symbol Search Popover */}
      {stageLayout.isMobile ? (
        <MobileTerminal
          snapshot={snapshot}
          detail={detail}
          connectionState={connectionState}
          pinnedMint={pinnedMint}
          onSelectMint={(mint) => {
            setPinnedMint(mint);
            onInspectMint(mint);
          }}
        />
      ) : null}

      <StockSearch
        items={adapted.searchItems}
        inputRef={searchInputRef}
        onSelectMint={handleSelectSearchMint}
        openSignal={searchSignal}
        visible={searchOpen}
        onClose={() => setSearchOpen(false)}
      />

      {/* Right / Bottom Floating Dock */}
      <TradeStrip tape={snapshot.tape} onOpen={() => setTapeOpen(true)} />
      <FloatingDock
        marketControls={marketControls}
        marketLabel={marketLabel}
        snapshot={snapshot}
        connectionState={connectionState}
        lastUpdatedAt={lastUpdatedAt}
        window={activeWindow}
        ranking={activeRanking}
        searchOpen={searchOpen}
        tapeOpen={tapeOpen}
        dockLeft={stageLayout.dockLeft}
        drawerRight={stageLayout.drawerRight}
        onChangeWindow={handleWindowSwitch}
        onChangeRanking={onChangeRanking}
        onToggleSearch={() => {
          setSearchOpen((prev) => !prev);
          setSearchSignal((s) => s + 1);
        }}
        onToggleTape={() => setTapeOpen((prev) => !prev)}
      />

      {/* Live Finalized Trade Tape Drawer */}
      <TradeTapeDrawer
        marketLabel={marketLabel}
        open={tapeOpen}
        tape={snapshot.tape}
        pinnedMint={pinnedMint}
        pinnedSymbol={pinnedRow?.symbol ?? null}
        drawerRight={stageLayout.drawerRight}
        onClose={() => setTapeOpen(false)}
        onClearPin={unpinAll}
      />
    </div>
  );
}
