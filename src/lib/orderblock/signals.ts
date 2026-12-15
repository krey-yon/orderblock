import type { SnapshotPayload, TokenRow } from "@/types/meteora";

export type SignalSide = "bull" | "bear";

export type SignalFlag = "trap" | "late" | "stretched" | "confirmed";

/** Display priority: the most cautionary flag wins the limited tile space. */
export const SIGNAL_FLAG_ORDER: readonly SignalFlag[] = [
  "trap",
  "late",
  "stretched",
  "confirmed",
];

export const SIGNAL_FLAG_LABEL: Record<SignalFlag, string> = {
  trap: "TRAP",
  late: "LATE",
  stretched: "STRETCH",
  confirmed: "CONF",
};

export const SIGNAL_FLAG_HINT: Record<SignalFlag, string> = {
  trap: "Large move on thin volume: breakout suspect",
  late: "Same side as the crowded tape",
  stretched: "Price 2+ sigma from VWAP: poor timing",
  confirmed: "Large move with volume expansion",
};

/**
 * Per-token composite of the three perspectives:
 * trend sets direction, mean reversion sets timing, risk sets conviction.
 */
export interface RowSignals {
  mint: string;
  side: SignalSide;
  /** -1..1. Sign is direction; magnitude is agreement across factors. */
  ensemble: number;
  /** -1..1 signed return rank, falling back to net-flow direction. */
  trend: number;
  /** 0..1, 1 when price sits at its mean, 0 when it is 2.5 sigma away. */
  timing: number;
  /** 0..1 relative participation this window. */
  volume: number;
  /** 0..1 liquidity rank. */
  risk: number;
  /** 0..1, 1 when the token is not on the crowded side of the tape. */
  contrarian: number;
  /** 0..1 weighted quality the ensemble magnitude is built from. */
  agreement: number;
  /** Price distance from VWAP in sparkline standard deviations. */
  stretchZ: number | null;
  flags: SignalFlag[];
}

export interface MarketSignals {
  /** -1..1 advancing minus declining share of eligible tokens. */
  skew: number;
  /** Set only when one side dominates and the sample is large enough. */
  crowdedSide: SignalSide | null;
  /** Advancing plus declining count the skew was computed from. */
  sample: number;
  rows: Map<string, RowSignals>;
}

const CROWD_MIN_SAMPLE = 8;
const CROWD_SKEW = 0.6;
const STRETCH_Z = 2;
const MOVE_HOT = 0.6;
const VOLUME_HOT = 0.6;
const VOLUME_COLD = 0.35;

const WEIGHTS = {
  timing: 0.35,
  volume: 0.25,
  risk: 0.2,
  contrarian: 0.2,
} as const;

interface SignalContext {
  returnRank: (value: number) => number;
  moveRank: (value: number) => number;
  volumeRank: (value: number) => number;
  liquidityRank: (value: number) => number;
  crowdedSide: SignalSide | null;
}

/** Fraction of values at or below `value`, in 0..1. Empty input is neutral. */
function ranker(values: number[]): (value: number) => number {
  const sorted = [...values].sort((a, b) => a - b);
  return (value) => {
    if (sorted.length === 0) return 0.5;
    let lo = 0;
    let hi = sorted.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (sorted[mid] <= value) lo = mid + 1;
      else hi = mid;
    }
    return lo / sorted.length;
  };
}

function stretchZ(row: TokenRow): number | null {
  const vwap = row.vwapUsd;
  if (row.priceUsd === null || vwap === undefined || vwap === null || vwap <= 0) {
    return null;
  }
  const sparkline = row.sparkline;
  let sum = 0;
  let count = 0;
  for (let i = 0; i < sparkline.length; i++) {
    const v = sparkline[i];
    if (v !== null && Number.isFinite(v) && v > 0) {
      sum += v;
      count++;
    }
  }
  if (count < 2) return null;
  const mean = sum / count;
  let variance = 0;
  for (let i = 0; i < sparkline.length; i++) {
    const v = sparkline[i];
    if (v !== null && Number.isFinite(v) && v > 0) {
      const delta = v - mean;
      variance += delta * delta;
    }
  }
  variance /= count;
  if (variance <= 0) return null;
  return (row.priceUsd - vwap) / Math.sqrt(variance);
}

function rowSignals(row: TokenRow, ctx: SignalContext): RowSignals {
  const side: SignalSide =
    row.returnPct !== null
      ? row.returnPct >= 0
        ? "bull"
        : "bear"
      : row.netFlowUsd >= 0
        ? "bull"
        : "bear";

  const trend =
    row.returnPct !== null
      ? 2 * ctx.returnRank(row.returnPct) - 1
      : 0.3 * Math.sign(row.netFlowUsd);
  const volume = ctx.volumeRank(row.volumeUsd);
  const risk =
    row.liquidityUsd === null ? 0.25 : ctx.liquidityRank(row.liquidityUsd);
  const z = stretchZ(row);
  const timing = z === null ? 0.5 : 1 - Math.min(1, Math.abs(z) / STRETCH_Z);
  const contrarian =
    ctx.crowdedSide === null ? 0.6 : side === ctx.crowdedSide ? 0.2 : 1;

  const agreement =
    WEIGHTS.timing * timing +
    WEIGHTS.volume * volume +
    WEIGHTS.risk * risk +
    WEIGHTS.contrarian * contrarian;
  const strength = Math.abs(trend);
  const ensemble = Math.sign(trend) * agreement * (0.4 + 0.6 * strength);

  const moveRank =
    row.returnPct === null ? 0 : ctx.moveRank(Math.abs(row.returnPct));
  const flags: SignalFlag[] = [];
  if (moveRank >= MOVE_HOT && volume >= VOLUME_HOT) flags.push("confirmed");
  if (moveRank >= MOVE_HOT && volume <= VOLUME_COLD) flags.push("trap");
  if (ctx.crowdedSide !== null && side === ctx.crowdedSide) flags.push("late");
  if (z !== null && Math.abs(z) >= STRETCH_Z) flags.push("stretched");
  flags.sort(
    (a, b) => SIGNAL_FLAG_ORDER.indexOf(a) - SIGNAL_FLAG_ORDER.indexOf(b),
  );

  return {
    mint: row.mint,
    side,
    ensemble,
    trend,
    timing,
    volume,
    risk,
    contrarian,
    agreement,
    stretchZ: z,
    flags,
  };
}

export function computeMarketSignals(snapshot: SnapshotPayload): MarketSignals {
  const rows = snapshot.searchUniverse.length
    ? snapshot.searchUniverse
    : snapshot.rows;

  const returns = rows.flatMap((r) => (r.returnPct === null ? [] : [r.returnPct]));
  const ctx: Omit<SignalContext, "crowdedSide"> = {
    returnRank: ranker(returns),
    moveRank: ranker(returns.map(Math.abs)),
    volumeRank: ranker(rows.map((r) => r.volumeUsd).filter((v) => v > 0)),
    liquidityRank: ranker(
      rows.flatMap((r) => (r.liquidityUsd === null ? [] : [r.liquidityUsd])),
    ),
  };

  const { advancing, declining } = snapshot.breadth;
  const sample = advancing + declining;
  const skew = sample > 0 ? (advancing - declining) / sample : 0;
  const crowdedSide: SignalSide | null =
    sample >= CROWD_MIN_SAMPLE && skew >= CROWD_SKEW
      ? "bull"
      : sample >= CROWD_MIN_SAMPLE && skew <= -CROWD_SKEW
        ? "bear"
        : null;

  const fullCtx: SignalContext = { ...ctx, crowdedSide };
  const signals = new Map<string, RowSignals>();
  for (const row of rows) {
    signals.set(row.mint, rowSignals(row, fullCtx));
  }

  return { skew, crowdedSide, sample, rows: signals };
}

export function neutralSignals(mint: string): RowSignals {
  return {
    mint,
    side: "bull",
    ensemble: 0,
    trend: 0,
    timing: 0.5,
    volume: 0,
    risk: 0,
    contrarian: 0.6,
    agreement: 0,
    stretchZ: null,
    flags: [],
  };
}

export function formatEnsemble(score: number): string {
  const clamped = Math.max(-1, Math.min(1, score));
  return `${clamped >= 0 ? "+" : "−"}${Math.abs(clamped).toFixed(2)}`;
}
