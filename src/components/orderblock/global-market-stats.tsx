"use client";

import { memo, useCallback, useEffect, useRef, useState } from "react";
import styles from "./global-market-stats.module.css";

interface GlobalMarketSnapshot {
  coins: number;
  exchanges: number;
  marketCapUsd: number;
  change24h: number;
  volume24hUsd: number;
  btcDominance: number;
  ethDominance: number;
  updatedAt: number;
  fearGreed: { value: number; sentiment: string } | null;
}

const POLL_MS = 5 * 60 * 1000;
const STALE_AFTER_SECS = 30 * 60;

function compactUsd(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value)) return "—";
  const abs = Math.abs(value);
  const units: Array<[number, string]> = [[1e12, "T"], [1e9, "B"], [1e6, "M"], [1e3, "K"]];
  const unit = units.find(([threshold]) => abs >= threshold);
  if (unit) return `$${(value / unit[0]).toFixed(3)}${unit[1]}`;
  return `$${value.toFixed(0)}`;
}

function compactCount(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value)) return "—";
  return new Intl.NumberFormat("en-US").format(value);
}

function formatChange(value: number | null | undefined): string {
  if (value == null || !Number.isFinite(value)) return "—";
  return `${value > 0 ? "+" : ""}${value.toFixed(1)}%`;
}

function formatTimestamp(epochSeconds: number | null | undefined): string {
  if (!epochSeconds || !Number.isFinite(epochSeconds)) return "Time unavailable";
  return new Date(epochSeconds * 1000).toLocaleTimeString("en-GB", {
    timeZone: "UTC", hour: "2-digit", minute: "2-digit", timeZoneName: "short",
  });
}

function validSnapshot(value: unknown): value is GlobalMarketSnapshot {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<GlobalMarketSnapshot>;
  return [candidate.coins, candidate.exchanges, candidate.marketCapUsd, candidate.change24h,
    candidate.volume24hUsd, candidate.btcDominance, candidate.ethDominance, candidate.updatedAt]
    .every((item) => typeof item === "number" && Number.isFinite(item)) &&
    (candidate.fearGreed === null || (typeof candidate.fearGreed === "object" &&
      typeof candidate.fearGreed.value === "number" && typeof candidate.fearGreed.sentiment === "string"));
}

export const GlobalMarketStats = memo(function GlobalMarketStats() {
  const [snapshot, setSnapshot] = useState<GlobalMarketSnapshot | null>(null);
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));
  const [unavailable, setUnavailable] = useState(false);
  const controllerRef = useRef<AbortController | null>(null);
  const inFlightRef = useRef(false);

  const refresh = useCallback(async () => {
    if (document.visibilityState !== "visible" || inFlightRef.current) return;
    inFlightRef.current = true;
    const controller = new AbortController();
    controllerRef.current = controller;
    try {
      const response = await fetch("/api/v1/global", {
        cache: "no-store",
        signal: controller.signal,
      });
      if (!response.ok) throw new Error(`Global market request failed (${response.status})`);
      const payload: unknown = await response.json();
      if (!validSnapshot(payload)) throw new Error("Global market response was invalid");
      setSnapshot(payload);
      setUnavailable(false);
    } catch {
      if (!controller.signal.aborted) setUnavailable(true);
    } finally {
      if (controllerRef.current === controller) controllerRef.current = null;
      inFlightRef.current = false;
    }
  }, []);

  useEffect(() => {
    const initialRefresh = window.setTimeout(() => { void refresh(); }, 0);
    const poll = window.setInterval(() => {
      setNow(Math.floor(Date.now() / 1000));
      if (document.visibilityState === "visible") void refresh();
    }, POLL_MS);
    const onVisibility = () => {
      if (document.visibilityState === "visible") {
        setNow(Math.floor(Date.now() / 1000));
        void refresh();
      }
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.clearTimeout(initialRefresh);
      window.clearInterval(poll);
      document.removeEventListener("visibilitychange", onVisibility);
      controllerRef.current?.abort();
    };
  }, [refresh]);

  const isStale = snapshot !== null && now - snapshot.updatedAt > STALE_AFTER_SECS;
  const unavailableLabel = unavailable && !snapshot ? "Global market data unavailable" : "Global market data loading";
  const changeTone = snapshot?.change24h == null ? "" : snapshot.change24h >= 0 ? styles.positive : styles.negative;
  const fearGreed = snapshot?.fearGreed;
  const title = snapshot
    ? `Global market data from CoinGecko · updated ${formatTimestamp(snapshot.updatedAt)}${isStale ? " · stale" : ""}`
    : unavailableLabel;

  return (
    <div className={`${styles.bar} global-market-stats`} role="region" aria-label="Global crypto market stats" title={title}>
      <div className={styles.items}>
        <span className={styles.brand}>GLOBAL</span>
        <Stat label="Coins" value={compactCount(snapshot?.coins)} />
        <Stat label="Exchanges" value={compactCount(snapshot?.exchanges)} />
        <Stat label="Market Cap" value={compactUsd(snapshot?.marketCapUsd)} />
        <Stat label="24h" value={formatChange(snapshot?.change24h)} valueClass={changeTone} />
        <Stat label="24h Vol" value={compactUsd(snapshot?.volume24hUsd)} />
        <Stat label="Dominance" value={snapshot ? `BTC ${snapshot.btcDominance.toFixed(1)}%  ETH ${snapshot.ethDominance.toFixed(2)}%` : "—"} />
        <Stat label="Fear & Greed"
          value={fearGreed ? `${fearGreed.sentiment.replaceAll("_", " ").replace(/\b\w/g, c => c.toUpperCase())} (${fearGreed.value})` : "—"}
          valueClass={fearGreed?.sentiment.includes("fear") ? styles.negative : fearGreed?.sentiment.includes("greed") ? styles.positive : ""} />
        <span className={`${styles.state} ${isStale ? styles.stale : ""}`} aria-live="polite">
          {isStale ? "STALE" : snapshot ? formatTimestamp(snapshot.updatedAt) : unavailable ? "UNAVAILABLE" : "SYNCING"}
        </span>
        <a className={styles.source} href="https://www.coingecko.com/" target="_blank" rel="noreferrer" aria-label="Market data provided by CoinGecko">
          CoinGecko
        </a>
      </div>
    </div>
  );
});

function Stat({ label, value, valueClass = "" }: { label: string; value: string; valueClass?: string }) {
  return (
    <span className={styles.stat}>
      <span className={styles.label}>{label}</span>
      <b className={valueClass}>{value}</b>
    </span>
  );
}
