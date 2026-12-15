import type { SnapshotPayload, TimeWindow, TokenRow } from "@/types/meteora";
import { formatSignedPct, formatUsdCompact } from "@/lib/orderblock/meteora-adapter";

export const windows = ["5m", "15m", "1h", "6h"] as const;
const minutes = { "5m": 5, "15m": 15, "1h": 60, "6h": 360 };
export type Coverage = Pick<SnapshotPayload, "window" | "asOf" | "coverageStart" | "completeness">;

function observedMinutes(s: Coverage) {
  return s.coverageStart == null
    ? s.completeness === "current" ? minutes[s.window] : 0
    : Math.max(0, Math.min(minutes[s.window], (s.asOf - s.coverageStart) / 60));
}

export function partial(s: Coverage) {
  return s.completeness !== "current" || observedMinutes(s) < minutes[s.window];
}

export function rate(r: TokenRow, s: Coverage) {
  const duration = observedMinutes(s);
  return duration && r.swaps >= 10 ? formatUsdCompact(r.volumeUsd / duration) : "—";
}

export function momentum(r: TokenRow) {
  return r.swaps >= 10 ? formatSignedPct(r.returnPct) : "—";
}

export function tone(value?: number | null) {
  return !value ? "var(--ink)" : value > 0 ? "var(--bull-hi)" : "var(--bear-hi)";
}

export function windowLabel(window: TimeWindow, count: number | undefined, incomplete?: boolean) {
  return `${window} rolling · n=${count ?? "—"}${incomplete ? " · partial coverage" : ""} · returns and volume rate require 10 swaps`;
}
