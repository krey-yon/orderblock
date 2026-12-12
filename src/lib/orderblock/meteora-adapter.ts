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
  cw: number;
  ch: number;
  chartW: number;
  chartH: number;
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
  minRet: number;
  maxRet: number;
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
  return `${sign}${Math.abs(val).toFixed(2)}%`;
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
  switch (venue) {
    case "dlmm":
      return "DLMM";
    case "damm_v2":
      return "DAMM v2";
    case "dlmm_pro":
      return "DLMM Pro";
    case "damm_v1":
      return "DAMM v1";
    case "dbc":
      return "DBC";
    case "orca_whirlpool":
      return "Whirlpools";
    case "orca_whirlpool_immutable":
      return "Immutable Whirlpools";
    case "orca_swap_v1":
      return "Orca V1";
    case "orca_swap_v2":
      return "Orca V2";
    case "orca_wavebreak":
      return "Wavebreak";
    case "raydium_amm_v4":
      return "AMM v4";
    case "raydium_cpmm":
      return "CPMM";
    case "raydium_clmm":
      return "CLMM";
    case "raydium_launchlab":
      return "LaunchLab";
    case "raydium_stable":
      return "Stable AMM";
    default:
      return venue ? venue.toUpperCase() : "DLMM";
  }
}

export function formatVenueList(venues?: string[] | null): string {
  if (!venues || venues.length === 0) return "DLMM";
  return venues.map((v) => formatVenueBadge(v)).join(" + ");
}

export function createEmptySnapshot(
  window: TimeWindow = "5m",
  ranking: RankingMode = "gainers",
  completeness: CompletenessStatus = "synchronizing",
  market = "meteora",
  venue = "Solana Mainnet · Meteora Aggregated (DLMM · DAMM v2 · DLMM Pro · DAMM v1 · DBC)",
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
    programId: "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo",
    decoderCommit: "1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1",
    idlVersion: "0.12.0",
    dammV2ProgramId: "cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG",
    dammV2IdlVersion: "10e8ca3171e467265438bad0de234f5e487c962d (v0.2.5)",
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

const BULL_SLOTS: SlotBox[] = [
  // Column 1 (3 Hero Bull)
  { col: 1, x: 816, y: 120, w: 224, h: 112, pk: true },
  { col: 1, x: 816, y: 244, w: 224, h: 112, pk: true },
  { col: 1, x: 816, y: 368, w: 224, h: 112, pk: true },
  // Column 2 (4)
  { col: 2, x: 1052, y: 120, w: 124, h: 86, pk: false },
  { col: 2, x: 1052, y: 214, w: 124, h: 86, pk: false },
  { col: 2, x: 1052, y: 308, w: 124, h: 86, pk: false },
  { col: 2, x: 1052, y: 402, w: 124, h: 86, pk: false },
  // Column 3 (5)
  { col: 3, x: 1188, y: 120, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 196, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 272, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 348, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 424, w: 80, h: 68, pk: false },
  // Column 4 (8)
  { col: 4, x: 1278, y: 120, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 168, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 216, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 264, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 312, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 360, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 408, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 456, w: 56, h: 42, pk: false },
];

const BEAR_SLOTS: SlotBox[] = [
  // Column 1 (3 Hero Bear)
  { col: 1, x: 816, y: 716, w: 224, h: 112, pk: true },
  { col: 1, x: 816, y: 840, w: 224, h: 112, pk: true },
  { col: 1, x: 816, y: 964, w: 224, h: 112, pk: true },
  // Column 2 (4)
  { col: 2, x: 1052, y: 716, w: 124, h: 86, pk: false },
  { col: 2, x: 1052, y: 810, w: 124, h: 86, pk: false },
  { col: 2, x: 1052, y: 904, w: 124, h: 86, pk: false },
  { col: 2, x: 1052, y: 998, w: 124, h: 86, pk: false },
  // Column 3 (5)
  { col: 3, x: 1188, y: 716, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 792, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 868, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 944, w: 80, h: 68, pk: false },
  { col: 3, x: 1188, y: 1020, w: 80, h: 68, pk: false },
  // Column 4 (8)
  { col: 4, x: 1278, y: 716, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 764, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 812, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 860, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 908, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 956, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 1004, w: 56, h: 42, pk: false },
  { col: 4, x: 1278, y: 1052, w: 56, h: 42, pk: false },
];

const TICKET_SLOTS: Array<{
  rank: "p1" | "p2" | "p3";
  hero: boolean;
  top: number;
  h: number;
  bridgeY: number;
  chartW: number;
  chartH: number;
}> = [
  { rank: "p1", hero: true, top: 24, h: 252, bridgeY: 146, chartW: 314, chartH: 136 },
  { rank: "p2", hero: false, top: 290, h: 128, bridgeY: 350, chartW: 310, chartH: 76 },
  { rank: "p3", hero: false, top: 432, h: 128, bridgeY: 494, chartW: 310, chartH: 76 },
  { rank: "p1", hero: true, top: 626, h: 252, bridgeY: 748, chartW: 314, chartH: 136 },
  { rank: "p2", hero: false, top: 892, h: 128, bridgeY: 952, chartW: 310, chartH: 76 },
  { rank: "p3", hero: false, top: 1034, h: 128, bridgeY: 1094, chartW: 310, chartH: 76 },
];

function isBullRow(row: TokenRow): boolean {
  if (row.returnPct !== null) return row.returnPct >= 0;
  return row.netFlowUsd >= 0;
}

export function adaptMeteoraSnapshot(snapshot: SnapshotPayload): AdaptedStageModel {
  const zeroY = 702.857;
  const minY = 112;
  const maxY = 1144;

  // Determine return Y scale dynamically from observed data
  let minRet = -3;
  let maxRet = 3;
  const allRows = snapshot.searchUniverse.length ? snapshot.searchUniverse : snapshot.rows;
  for (const r of allRows) {
    if (r.returnPct !== null && Number.isFinite(r.returnPct)) {
      if (r.returnPct < minRet) minRet = Math.max(-50, Math.floor(r.returnPct));
      if (r.returnPct > maxRet) maxRet = Math.min(50, Math.ceil(r.returnPct));
    }
  }
  const posSpan = Math.max(1, maxRet);
  const negSpan = Math.max(1, Math.abs(minRet));

  const retToY = (retPct: number | null, netFlowUsd: number): number => {
    if (retPct === null || !Number.isFinite(retPct)) {
      // Fall back to bounded net-flow direction near spine if return is unavailable
      const nudge = Math.max(-0.5, Math.min(0.5, netFlowUsd / 25_000));
      return zeroY - nudge * 60;
    }
    if (retPct >= 0) {
      const frac = Math.min(1, retPct / posSpan);
      return zeroY - frac * (zeroY - minY);
    }
    const frac = Math.min(1, Math.abs(retPct) / negSpan);
    return zeroY + frac * (maxY - zeroY);
  };

  // Partition up to 40 displayed rows into bull slots (top half) and bear slots (bottom half).
  const bullRows: TokenRow[] = [];
  const bearRows: TokenRow[] = [];
  for (const row of snapshot.rows.slice(0, 40)) {
    if (isBullRow(row) && bullRows.length < BULL_SLOTS.length) {
      bullRows.push(row);
    } else if (!isBullRow(row) && bearRows.length < BEAR_SLOTS.length) {
      bearRows.push(row);
    } else if (bullRows.length < BULL_SLOTS.length) {
      bullRows.push(row);
    } else if (bearRows.length < BEAR_SLOTS.length) {
      bearRows.push(row);
    }
  }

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
      };
      tiles.push(tile);
      tileByMint.set(row.mint, tile);
    });
  };

  placeTiles(bullRows, BULL_SLOTS);
  placeTiles(bearRows, BEAR_SLOTS);

  // Place up to 6 featured cards (3 bullish slots + 3 bearish/remaining slots)
  const cardSource = snapshot.cards.length ? snapshot.cards : snapshot.rows.slice(0, 6);
  const topCardRows: TokenRow[] = [];
  const botCardRows: TokenRow[] = [];
  for (const row of cardSource) {
    if (isBullRow(row) && topCardRows.length < 3) {
      topCardRows.push(row);
    } else if (!isBullRow(row) && botCardRows.length < 3) {
      botCardRows.push(row);
    } else if (topCardRows.length < 3) {
      topCardRows.push(row);
    } else if (botCardRows.length < 3) {
      botCardRows.push(row);
    }
  }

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
      cw: Math.round(slot.chartW * 1.43),
      ch: Math.round(slot.chartH * 1.43),
      chartW: slot.chartW,
      chartH: slot.chartH,
    };
    tickets.push(t);
    ticketByMint.set(row.mint, t);
  };

  topCardRows.forEach((row, idx) => buildTicket(row, idx, idx + 1));
  botCardRows.forEach((row, idx) => buildTicket(row, 3 + idx, idx + 1));

  // Build plume paths from up to 210 observed tokens across [66, 592] -> gate [690] -> lens -> tile
  const plumeSource = allRows.length ? allRows.slice(0, 210) : snapshot.rows;
  const plumeItems: LivePlumeItem[] = [];
  const byMint = new Map<string, LivePlumeItem>();

  plumeSource.forEach((row, idx) => {
    const nowY = retToY(row.returnPct, row.netFlowUsd);
    const side: "bu" | "be" = isBullRow(row) ? "bu" : "be";
    const spk = row.sparkline;
    const ptsPath: StagePoint[] = [];

    // Compute baseline from first valid sparkline observation (or baselinePriceUsd)
    const firstValid =
      row.baselinePriceUsd && row.baselinePriceUsd > 0
        ? row.baselinePriceUsd
        : spk.find((v): v is number => v !== null && v > 0) ?? null;

    if (spk.length >= 2 && firstValid && firstValid > 0) {
      const steps = spk.length;
      for (let i = 0; i < steps; i++) {
        const px = 66 + (i / (steps - 1)) * (592 - 66);
        const val = spk[i];
        if (val === null || val <= 0) {
          ptsPath.push({ x: px, y: zeroY, isGap: true });
        } else {
          const pct = ((val - firstValid) / firstValid) * 100;
          ptsPath.push({ x: px, y: retToY(pct, row.netFlowUsd), isGap: false });
        }
      }
    } else {
      ptsPath.push({ x: 66, y: zeroY, isGap: false });
      ptsPath.push({ x: 592, y: nowY, isGap: false });
    }

    const tile = tileByMint.get(row.mint);
    const ticket = ticketByMint.get(row.mint);
    const lens: LiveLensCurve | null = tile
      ? {
          sx: GATE_X,
          sy: nowY,
          cp1x: GATE_X + 64,
          cp1y: nowY,
          cp2x: tile.x - 56,
          cp2y: tile.y + tile.h / 2,
          ex: tile.x,
          ey: tile.y + tile.h / 2,
        }
      : null;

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
      ? Math.min(640, 124 + upGroupIdx++ * 42)
      : Math.min(1110, 732 + dnGroupIdx++ * 42);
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
    minRet,
    maxRet,
  };
}
