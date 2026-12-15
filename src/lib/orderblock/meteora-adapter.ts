import {
  computeMarketSignals,
  neutralSignals,
  type MarketSignals,
  type RowSignals,
} from "@/lib/orderblock/signals";
import type {
  CompletenessStatus,
  GroupMetric,
  RankingMode,
  SnapshotPayload,
  TimeWindow,
  TokenRow,
} from "@/types/meteora";

export const GATE_X = 690;

export interface StagePoint {
  x: number;
  y: number;
  isGap: boolean;
}

export interface LiveLensCurve {
  sx: number;
  sy: number;
  cp1x: number;
  cp1y: number;
  cp2x: number;
  cp2y: number;
  ex: number;
  ey: number;
}

export interface LivePlumeItem {
  row: TokenRow;
  mint: string;
  side: "bu" | "be";
  ptsPath: StagePoint[];
  nowY: number;
  crestX: number;
  crestY: number;
  isTop: boolean;
  isCard: boolean;
  lens: LiveLensCurve | null;
  ticketEnd: { x: number; y: number } | null;
}

export interface LiveTileItem {
  row: TokenRow;
  mint: string;
  col: 1 | 2 | 3 | 4;
  pk: boolean;
  side: "bu" | "be";
  rk: string;
  mg: string;
  pcText: string;
  subLabel: string;
  buyPips: number;
  x: number;
  y: number;
  w: number;
  h: number;
  ba: number;
  op: number;
  obTop: number;
  obH: number;
  signals: RowSignals;
}

export interface LiveTicketItem {
  row: TokenRow;
  mint: string;
  rank: "p1" | "p2" | "p3";
  hero: boolean;
  side: "buy" | "sell";
  rk: string;
  mg: string;
  pcText: string;
  priceText: string;
  netFlowText: string;
  buySharePct: number;
  top: number;
  h: number;
  bridgeY: number;
}

export interface LiveGroupChip {
  group: GroupMetric;
  y: number;
}

export interface LiveSearchItem {
  mint: string;
  symbol: string;
  name: string;
  category: string;
  pcText: string;
  side: "up" | "dn" | "flat";
  swapsLabel: string;
  volumeLabel: string;
}

export interface AdaptedStageModel {
  plumeItems: LivePlumeItem[];
  byMint: Map<string, LivePlumeItem>;
  tiles: LiveTileItem[];
  tileByMint: Map<string, LiveTileItem>;
  tickets: LiveTicketItem[];
  chips: LiveGroupChip[];
  searchItems: LiveSearchItem[];
  market: MarketSignals;

}

export function formatUtcClock(epochSecs: number | null | undefined): string {
  if (!epochSecs || epochSecs <= 0) return "—";
  const d = new Date(epochSecs * 1000);
  const hh = String(d.getUTCHours()).padStart(2, "0");
  const mm = String(d.getUTCMinutes()).padStart(2, "0");
  const ss = String(d.getUTCSeconds()).padStart(2, "0");
  return `${hh}:${mm}:${ss} UTC`;
}

export function formatUtcShort(epochSecs: number | null | undefined): string {
  if (!epochSecs || epochSecs <= 0) return "—";
  const d = new Date(epochSecs * 1000);
  const hh = String(d.getUTCHours()).padStart(2, "0");
  const mm = String(d.getUTCMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

export function shortMint(mint: string | null | undefined): string {
  if (!mint) return "—";
  if (mint.length <= 10) return mint;
  return `${mint.slice(0, 4)}…${mint.slice(-4)}`;
}

export function formatSignedPct(val: number | null | undefined): string {
  if (val === null || val === undefined || Number.isNaN(val)) return "—";
  const sign = val > 0 ? "+" : val < 0 ? "−" : "";
  const magnitude = Math.abs(val);
  if (magnitude > 0 && magnitude < .0005) return `${val < 0 ? "↓" : "↑"}<0.001%`;
  return `${sign}${magnitude.toFixed(magnitude > 0 && magnitude < .005 ? 3 : 2)}%`;
}

export function formatUsdPrice(val: number | null | undefined): string {
  if (val === null || val === undefined || Number.isNaN(val)) return "—";
  if (val === 0) return "$0.00";
  const abs = Math.abs(val);
  if (abs >= 1000) return `$${val.toLocaleString("en-US", { maximumFractionDigits: 2 })}`;
  if (abs >= 1) return `$${val.toFixed(3)}`;
  if (abs >= 0.01) return `$${val.toFixed(4)}`;
  if (abs >= 0.0001) return `$${val.toFixed(6)}`;
  return `$${val.toExponential(2)}`;
}

export function formatUsdCompact(val: number | null | undefined): string {
  if (val === null || val === undefined || Number.isNaN(val)) return "—";
  const sign = val < 0 ? "−" : "";
  const abs = Math.abs(val);
  if (abs >= 1_000_000) return `${sign}$${(abs / 1_000_000).toFixed(2)}M`;
  if (abs >= 1_000) return `${sign}$${(abs / 1_000).toFixed(1)}K`;
  if (abs >= 1) return `${sign}$${abs.toFixed(0)}`;
  if (abs > 0) return `${sign}$${abs.toFixed(2)}`;
  return "$0";
}

export function formatSignedUsdCompact(val: number | null | undefined): string {
  if (val === null || val === undefined || Number.isNaN(val)) return "—";
  if (val > 0) return `+${formatUsdCompact(val)}`;
  if (val < 0) return formatUsdCompact(val);
  return "$0";
}

export function makeMonogram(symbol: string, mint: string): string {
  const cleaned = symbol.replace(/[^A-Za-z0-9]/g, "");
  if (cleaned.length >= 2) return cleaned.slice(0, 2).toUpperCase();
  if (cleaned.length === 1) return cleaned.toUpperCase();
  return mint.slice(0, 2).toUpperCase();
}

export function formatVenueBadge(venue?: string | null): string {
  if (!venue) return "—";
  const key = venue.toLowerCase();
  if (key === "meteora" || /^(dlmm|damm|dbc)(_|$)/.test(key)) return "Meteora";
  if (key === "orca" || key.startsWith("orca_")) return "Orca";
  if (key === "raydium" || key.startsWith("raydium_")) return "Raydium";
  return formatVenueName(venue);
}

export function formatVenueName(label?: string | null): string {
  if (!label) return "All Markets";
  const value = label.replace(/^Solana Mainnet\s*·\s*/i, "").split(" (")[0].trim();
  if (/^all markets$/i.test(value)) return "All Markets";
  const key = value.toLowerCase().replace(/[\s_-]+/g, "");
  const known: Record<string, string> = {
    meteora: "Meteora", orca: "Orca", raydium: "Raydium", pumpswap: "PumpSwap",
    manifest: "Manifest", humidifi: "HumidiFi", byreal: "Byreal", zerofi: "ZeroFi",
    pancakeswap: "PancakeSwap", metadao: "MetaDAO", hadron: "Hadron", juplend: "Jup Lend",
    omnipair: "Omnipair", saros: "Saros", fluxbeam: "FluxBeam", dexlab: "DexLab", defituna: "DefiTuna",
    dlmm: "Meteora", dlmmpro: "Meteora", dammv1: "Meteora", dammv2: "Meteora", dbc: "Meteora",
    whirlpools: "Orca", immutablewhirlpools: "Orca", orcav1: "Orca", orcav2: "Orca", wavebreak: "Orca",
    ammiv4: "Raydium", cpmm: "Raydium", clmm: "Raydium", launchlab: "Raydium", stableamm: "Raydium",
    tokenswapv1: "Orca", tokenswapv2: "Orca",
  };
  if (known[key]) return known[key];
  if (key.startsWith("saros")) return "Saros";
  if (key.startsWith("meteora")) return "Meteora";
  if (key.startsWith("orca")) return "Orca";
  if (key.startsWith("raydium")) return "Raydium";
  return value
    .split(/[._-]+/)
    .filter(Boolean)
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join(" ");
}

export function formatVenueList(venues?: string[] | null): string {
  if (!venues || venues.length === 0) return "—";
  return [...new Set(venues.map((v) => formatVenueBadge(v)))].join(" + ");
}

export function createEmptySnapshot(
  window: TimeWindow = "5m",
  ranking: RankingMode = "gainers",
  completeness: CompletenessStatus = "synchronizing",
  market = "meteora",
  venue = "Solana Mainnet · Meteora",
): SnapshotPayload {
  return {
    schemaVersion: 1,
    market,
    subscriptionId: "init",
    seq: 0,
    window,
    ranking,
    asOf: 0,
    coverageStart: null,
    venue,
    programId: "",
    decoderCommit: "1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1",
    idlVersion: "0.12.0",
    completeness,
    pricedFraction: 0,
    venueVolumeUsd: 0,
    venueBuyShare: null,
    totalExecutions: 0,
    uniqueSignatures: 0,
    thresholds: {
      minLiquidityUsd: 5000,
      minSwapsWindow: 2,
      quoteFreshnessSecs: 900,
      baselineFreshnessSecs: 1800,
    },
    breadth: {
      advancing: 0,
      declining: 0,
      unchanged: 0,
      eligible: 0,
      excluded: 0,
      totalObserved: 0,
    },
    groups: [],
    pulsePoints: [],
    rows: [],
    cards: [],
    searchUniverse: [],
    tape: [],
  };
}

// Stage column layout matching original 1920x1200 visual mosaic geometry.
// Top half = bullish / leading set; bottom half = bearish / lagging set.
interface SlotBox {
  col: 1 | 2 | 3 | 4;
  x: number;
  y: number;
  w: number;
  h: number;
  pk: boolean;
}

// Each half of the reference stage has a 562px stack with 6px gutters.
// The three largest tiles share their exact edges with the featured tickets.
function stageSlots(top: number, heights: number[][]): SlotBox[] {
  return heights.flatMap((column, i) => {
    const x = [1168, 1030, 910, 810][i];
    const w = [172, 132, 114, 94][i];
    let y = top;
    return column.map(h => {
      const slot = { col: ([1, 2, 3, 4] as const)[i], x, y, w, h, pk: i === 0 };
      y += h + 6;
      return slot;
    });
  });
}

const BULL_SLOTS = stageSlots(20, [
  [230, 164, 156], [139, 138, 135, 132], [111, 109, 108, 106, 104],
  [67, 67, 65, 65, 64, 64, 64, 64],
]);
const BEAR_SLOTS = stageSlots(610, [
  [230, 163, 157], [144, 136, 132, 132], [110, 109, 108, 107, 104],
  [67, 67, 67, 65, 64, 64, 64, 62],
]);
const TICKET_SLOTS = [BULL_SLOTS, BEAR_SLOTS].flatMap(slots =>
  slots.slice(0, 3).map(({ y, h }, index) => ({
    rank: (["p1", "p2", "p3"] as const)[index],
    hero: index === 0, top: y, h, bridgeY: y + h / 2,
  })),
);

export const SKELETON_TICKET_SLOTS = TICKET_SLOTS.map(({ top, h, hero }) => ({ top, h, hero }));

function skeletonSlots(slots: SlotBox[]) {
  const perColumn: Record<number, number> = { 1: 3, 2: 2, 3: 2, 4: 1 };
  const seen: Record<number, number> = { 1: 0, 2: 0, 3: 0, 4: 0 };
  return slots.filter((slot) => {
    if (seen[slot.col] >= perColumn[slot.col]) return false;
    seen[slot.col] += 1;
    return true;
  });
}

export const SKELETON_TILE_SLOTS = [
  ...skeletonSlots(BULL_SLOTS),
  ...skeletonSlots(BEAR_SLOTS),
].map(({ x, y, w, h, col, pk }) => ({ x, y, w, h, col, pk }));

function isBullRow(row: TokenRow): boolean {
  if (row.returnPct !== null) return row.returnPct >= 0;
  return row.netFlowUsd >= 0;
}

interface PlumeGeometry {
  signature: string;
  ptsPath: StagePoint[];
  lens: LiveLensCurve | null;
}
const plumeGeometryCache = new Map<string, PlumeGeometry>();
const tileObjectCache = new Map<string, LiveTileItem>();
const ticketObjectCache = new Map<string, LiveTicketItem>();
const OBJECT_CACHE_MAX = 1024;

function sameSignals(a: RowSignals, b: RowSignals): boolean {
  if (
    a.side !== b.side ||
    a.ensemble !== b.ensemble ||
    a.trend !== b.trend ||
    a.timing !== b.timing ||
    a.volume !== b.volume ||
    a.risk !== b.risk ||
    a.contrarian !== b.contrarian ||
    a.agreement !== b.agreement ||
    a.stretchZ !== b.stretchZ ||
    a.flags.length !== b.flags.length
  ) {
    return false;
  }
  for (let i = 0; i < a.flags.length; i++) {
    if (a.flags[i] !== b.flags[i]) return false;
  }
  return true;
}

function rememberBounded<T>(cache: Map<string, T>, key: string, value: T): void {
  if (cache.size >= OBJECT_CACHE_MAX) {
    const oldest = cache.keys().next().value;
    if (oldest !== undefined) cache.delete(oldest);
  }
  cache.set(key, value);
}

function reuseTile(candidate: LiveTileItem): LiveTileItem {
  const cached = tileObjectCache.get(candidate.mint);
  if (
    cached &&
    cached.row === candidate.row &&
    cached.col === candidate.col &&
    cached.pk === candidate.pk &&
    cached.side === candidate.side &&
    cached.rk === candidate.rk &&
    cached.mg === candidate.mg &&
    cached.pcText === candidate.pcText &&
    cached.subLabel === candidate.subLabel &&
    cached.buyPips === candidate.buyPips &&
    cached.x === candidate.x &&
    cached.y === candidate.y &&
    cached.w === candidate.w &&
    cached.h === candidate.h &&
    sameSignals(cached.signals, candidate.signals)
  ) {
    return cached;
  }
  rememberBounded(tileObjectCache, candidate.mint, candidate);
  return candidate;
}

function reuseTicket(candidate: LiveTicketItem): LiveTicketItem {
  const cached = ticketObjectCache.get(candidate.mint);
  if (
    cached &&
    cached.row === candidate.row &&
    cached.rank === candidate.rank &&
    cached.hero === candidate.hero &&
    cached.side === candidate.side &&
    cached.rk === candidate.rk &&
    cached.mg === candidate.mg &&
    cached.pcText === candidate.pcText &&
    cached.priceText === candidate.priceText &&
    cached.netFlowText === candidate.netFlowText &&
    cached.buySharePct === candidate.buySharePct &&
    cached.top === candidate.top &&
    cached.h === candidate.h &&
    cached.bridgeY === candidate.bridgeY
  ) {
    return cached;
  }
  rememberBounded(ticketObjectCache, candidate.mint, candidate);
  return candidate;
}

export function adaptMeteoraSnapshot(snapshot: SnapshotPayload): AdaptedStageModel {
  const zeroY = 702.857;
  const market = computeMarketSignals(snapshot);
  const signalsFor = (mint: string): RowSignals =>
    market.rows.get(mint) ?? neutralSignals(mint);

  // Keep the feed's order within each side, including cards outside the first 40.
  const universe = new Map<string, TokenRow>();
  for (const source of [snapshot.cards, snapshot.rows, snapshot.searchUniverse]) {
    for (const row of source) if (!universe.has(row.mint)) universe.set(row.mint, row);
  }
  const allRows = Array.from(universe.values());
  const bullRows = allRows.filter(isBullRow).slice(0, 20);
  const bearRows = allRows.filter(row => !isBullRow(row)).slice(0, 20);

  const tiles: LiveTileItem[] = [];
  const tileByMint = new Map<string, LiveTileItem>();

  const placeTiles = (items: TokenRow[], slots: SlotBox[]) => {
    items.forEach((row, idx) => {
      const slot = slots[idx];
      if (!slot) return;
      const side: "bu" | "be" = isBullRow(row) ? "bu" : "be";
      const totalFlow = row.buyUsd + row.sellUsd;
      const buyRatio = totalFlow > 0 ? row.buyUsd / totalFlow : 0.5;
      const buyPips = totalFlow > 0 ? Math.max(0, Math.min(5, Math.round(buyRatio * 5))) : 0;
      const subLabel =
        totalFlow > 0
          ? `NET ${formatSignedUsdCompact(row.netFlowUsd)}`
          : `${row.swaps} SWAPS`;

      const tile: LiveTileItem = {
        row,
        mint: row.mint,
        col: slot.col,
        pk: slot.pk,
        side,
        rk: String(idx + 1).padStart(2, "0"),
        mg: makeMonogram(row.symbol, row.mint),
        pcText: formatSignedPct(row.returnPct),
        subLabel,
        buyPips,
        x: slot.x,
        y: slot.y,
        w: slot.w,
        h: slot.h,
        ba: 1,
        op: 0.92,
        obTop: Math.round(slot.h * 0.42),
        obH: 14,
        signals: signalsFor(row.mint),
      };
      const stable = reuseTile(tile);
      tiles.push(stable);
      tileByMint.set(row.mint, stable);
    });
  };

  placeTiles(bullRows, BULL_SLOTS);
  placeTiles(bearRows, BEAR_SLOTS);

  const topCardRows = bullRows.slice(0, 3);
  const botCardRows = bearRows.slice(0, 3);

  const tickets: LiveTicketItem[] = [];
  const ticketByMint = new Map<string, LiveTicketItem>();

  const buildTicket = (row: TokenRow, slotIdx: number, sideNum: number) => {
    const slot = TICKET_SLOTS[slotIdx];
    if (!slot) return;
    const totalFlow = row.buyUsd + row.sellUsd;
    const buySharePct = totalFlow > 0 ? Math.round((row.buyUsd / totalFlow) * 100) : 50;
    const t: LiveTicketItem = {
      row,
      mint: row.mint,
      rank: slot.rank,
      hero: slot.hero,
      side: isBullRow(row) ? "buy" : "sell",
      rk: String(sideNum).padStart(2, "0"),
      mg: makeMonogram(row.symbol, row.mint),
      pcText: formatSignedPct(row.returnPct),
      priceText: formatUsdPrice(row.priceUsd),
      netFlowText: formatSignedUsdCompact(row.netFlowUsd),
      buySharePct,
      top: slot.top,
      h: slot.h,
      bridgeY: slot.bridgeY,
    };
    const stable = reuseTicket(t);
    tickets.push(stable);
    ticketByMint.set(row.mint, stable);
  };

  topCardRows.forEach((row, idx) => buildTicket(row, idx, idx + 1));
  botCardRows.forEach((row, idx) => buildTicket(row, 3 + idx, idx + 1));

  // Keep all visible targets routable, even in a very one-sided market.
  const plumeSource = allRows.filter((row, index) => index < 210 || tileByMint.has(row.mint));
  const plumeItems: LivePlumeItem[] = [];
  const byMint = new Map<string, LivePlumeItem>();
  const ranks = { bu: 0, be: 0 };
  const counts = { bu: 0, be: 0 };
  for (const row of plumeSource) counts[isBullRow(row) ? "bu" : "be"]++;

  plumeSource.forEach((row, idx) => {
    const side = isBullRow(row) ? "bu" : "be";
    const rank = ranks[side]++;
    const tile = tileByMint.get(row.mint);
    const fraction = (rank - 19) / Math.max(1, counts[side] - 19);
    const nowY = tile
      ? (side === "bu" ? 104 : 1152) + (side === "bu" ? 1 : -1) * rank * 99.8 / 19
      : zeroY + ((side === "bu" ? 204 : 1052) - zeroY) * (1 - fraction);
    const signature = `${side}:${nowY}:${tile ? `${tile.x}:${tile.y}:${tile.h}` : ""}`;
    let geometry = plumeGeometryCache.get(row.mint);
    if (!geometry || geometry.signature !== signature) {
      const ptsPath: StagePoint[] = [];
      for (let step = 0; step <= 32; step++) {
        const t = step / 32;
        const bend = t * (2 - t);
        ptsPath.push({ x: 66 + 526 * t, y: zeroY + (nowY - zeroY) * bend, isGap: false });
      }
      const lens: LiveLensCurve | null = tile
        ? {
            sx: GATE_X,
            sy: nowY,
            cp1x: GATE_X + (tile.x - GATE_X) * .42,
            cp1y: nowY,
            cp2x: GATE_X + (tile.x - GATE_X) * .62,
            cp2y: tile.y + tile.h / 2,
            ex: tile.x,
            ey: tile.y + tile.h / 2,
          }
        : null;
      geometry = { signature, ptsPath, lens };
      if (plumeGeometryCache.size >= OBJECT_CACHE_MAX) {
        const oldest = plumeGeometryCache.keys().next().value;
        if (oldest !== undefined) plumeGeometryCache.delete(oldest);
      }
      plumeGeometryCache.set(row.mint, geometry);
    }
    const { ptsPath, lens } = geometry;
    const ticket = ticketByMint.get(row.mint);

    const item: LivePlumeItem = {
      row,
      mint: row.mint,
      side,
      ptsPath,
      nowY,
      crestX: 24 + (idx / Math.max(1, plumeSource.length)) * 520,
      crestY: side === "bu" ? 32 : 60,
      isTop: Boolean(tile),
      isCard: Boolean(ticket),
      lens,
      ticketEnd: ticket ? { x: 1368, y: ticket.bridgeY } : null,
    };

    plumeItems.push(item);
    byMint.set(row.mint, item);
  });

  // Group chips along left column (separate bull/bear stacks within [124, 650] and [730, 1110])
  let upGroupIdx = 0;
  let dnGroupIdx = 0;
  const chips: LiveGroupChip[] = snapshot.groups.slice(0, 16).map((group) => {
    const isUp = (group.returnPct ?? 0) >= 0;
    const y = isUp
      ? 118 + upGroupIdx++ * 30
      : 746 + dnGroupIdx++ * 25;
    return { group, y };
  });

  const searchItems: LiveSearchItem[] = snapshot.searchUniverse.map((r) => ({
    mint: r.mint,
    symbol: r.symbol,
    name: r.name,
    category: r.category,
    pcText: formatSignedPct(r.returnPct),
    side:
      r.returnPct === null
        ? "flat"
        : r.returnPct >= 0
          ? "up"
          : "dn",
    swapsLabel: `${r.swaps} sw`,
    volumeLabel: formatUsdCompact(r.volumeUsd),
  }));

  return {
    plumeItems,
    byMint,
    tiles,
    tileByMint,
    tickets,
    chips,
    searchItems,
    market,
  };
}
