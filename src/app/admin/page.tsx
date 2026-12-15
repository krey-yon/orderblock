"use client";

import { useEffect, useRef, useState } from "react";

interface RpcEndpointTelemetry {
  label: string;
  requests: number;
  throttles: number;
  failures: number;
  inCooldown: boolean;
}

interface HealthIngest {
  wsConnected: boolean;
  backfillComplete: boolean;
  coverageStatus: string;
  coverageStartTime: number;
  lastCoveredSlot: number;
  lastCoveredBlockTime: number;
  pendingCount: number;
  queueAgeMs: number;
  rpcThrottles: number;
  rpcRequests: number;
  rpcFailures: number;
  unknownVariantsCount: number;
  swapsRetained: number;
  poolsKnown: number;
  mintsKnown: number;
}

interface Readiness {
  ready: boolean;
  reasons: string[];
  lastBlockAgeSecs: number | null;
  maxLastBlockAgeSecs: number;
  unresolvedSlots: number;
  oldestGapAgeSecs: number | null;
}

interface Providers {
  rpcEndpoints: number;
  rpcEndpointStats?: RpcEndpointTelemetry[];
  rpcDailyRequests?: number;
  rpcDailyBudget?: number | null;
  rpcRequests: number;
  rpcFailures: number;
  rpcThrottles: number;
  coingeckoRequests: number;
  coingeckoFailures: number;
}

interface Metrics {
  unknownDecimalSkips: number;
  gaps: number;
  gapsResolved?: number;
  gapsExpired?: number;
  decodedPrimary?: number;
  decodedFallback?: number;
  decodedFeeEnriched?: number;
}

interface Health {
  status: string;
  uptimeSecs: number;
  cluster: string;
  commitment?: string;
  ingest: HealthIngest;
  readiness?: Readiness;
  metrics?: Metrics;
  providers: Providers;
}

interface AdminMarketRow {
  id: string;
  label: string;
  programCount: number;
  executions: number;
  uniqueSignatures: number;
  pricedExecutions: number;
  pricedFraction: number;
  volumeUsd: number;
  activeTokens: number;
}

interface AdminSummary {
  status: string;
  uptimeSecs: number;
  cluster: string;
  commitment?: string;
  window: string;
  seq: number;
  completeness: string;
  coverageSpanSecs: number | null;
  dbSizeBytes: number | null;
  ingest: HealthIngest;
  readiness: Readiness;
  providers: Providers;
  metrics: Metrics;
  markets: AdminMarketRow[];
}

interface Rates {
  swapsPerSec: number;
  rpcPerSec: number;
  cgPerSec: number;
  rpcFailPct: number;
  cgFailPct: number;
}

interface LogRow {
  id: number;
  t: number;
  swapsPerSec: number;
  rpcD: number;
  rpcF: number;
  cgD: number;
  cgF: number;
  rpcFailPct: number;
  cgFailPct: number;
  queueAgeMs: number;
  ws: boolean;
}

async function fetchJson<T>(url: string): Promise<T | null> {
  try {
    const res = await fetch(url, { cache: "no-store" });
    if (!res.ok) return null;
    return (await res.json()) as T;
  } catch {
    return null;
  }
}

function fmtInt(n: number | null | undefined): string {
  if (n === null || n === undefined || !Number.isFinite(n)) return "–";
  return Math.round(n).toLocaleString("en-US");
}

function fmtPct(n: number | null | undefined, digits = 1): string {
  if (n === null || n === undefined || !Number.isFinite(n)) return "–";
  return `${n.toFixed(digits)}%`;
}

function fmtRate(n: number | null | undefined): string {
  if (n === null || n === undefined || !Number.isFinite(n)) return "–";
  return n.toFixed(1);
}

function fmtUsd(n: number | null | undefined): string {
  if (n === null || n === undefined || !Number.isFinite(n)) return "–";
  if (n >= 1e9) return `$${(n / 1e9).toFixed(2)}B`;
  if (n >= 1e6) return `$${(n / 1e6).toFixed(2)}M`;
  if (n >= 1e3) return `$${(n / 1e3).toFixed(1)}K`;
  return `$${n.toFixed(0)}`;
}

function fmtBytes(bytes: number | null | undefined): string {
  if (bytes === null || bytes === undefined || !Number.isFinite(bytes)) return "–";
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(2)} GB`;
  if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${bytes} B`;
}

function fmtDuration(secs: number | null | undefined): string {
  if (secs === null || secs === undefined || !Number.isFinite(secs)) return "–";
  if (secs < 60) return `${Math.round(secs)}s`;
  if (secs < 3600) return `${Math.floor(secs / 60)}m ${Math.round(secs % 60)}s`;
  return `${(secs / 3600).toFixed(1)}h`;
}

function fmtClock(secs: number | null | undefined): string {
  if (!secs || secs <= 0) return "–";
  const d = new Date(secs * 1000);
  return d.toISOString().slice(11, 19);
}

function fmtAgo(secs: number | null | undefined): string {
  if (!secs || secs <= 0) return "–";
  const delta = Math.max(0, Math.floor(Date.now() / 1000) - secs);
  if (delta < 60) return `${delta}s ago`;
  if (delta < 3600) return `${Math.floor(delta / 60)}m ago`;
  return `${Math.floor(delta / 3600)}h ago`;
}

function tone(value: number, warn: number, bad: number): string {
  if (value >= bad) return "bad";
  if (value >= warn) return "warn";
  return "ok";
}

export default function AdminPage() {
  const [health, setHealth] = useState<Health | null>(null);
  const [summary, setSummary] = useState<AdminSummary | null>(null);
  const [rates, setRates] = useState<Rates | null>(null);
  const [log, setLog] = useState<LogRow[]>([]);
  const [tick, setTick] = useState(0);
  const prevRef = useRef<{
    t: number;
    swaps: number;
    rpcReq: number;
    rpcFail: number;
    cgReq: number;
    cgFail: number;
  } | null>(null);
  const logId = useRef(0);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", "dark");
  }, []);

  useEffect(() => {
    let alive = true;
    let busy = false;
    let n = 0;

    const run = async () => {
      if (busy) return;
      busy = true;
      n += 1;
      try {
        const [h, s] = await Promise.all([
          fetchJson<Health>("/health"),
          n === 1 || n % 3 === 0
            ? fetchJson<AdminSummary>("/api/v1/admin/summary?window=5m")
            : Promise.resolve(null),
        ]);

        if (!alive) return;
        if (s) {
          setSummary(s);
        }
        if (h) {
          setHealth(h);
          const now = Date.now();
          const sample = {
            t: now,
            swaps: h.ingest.swapsRetained,
            rpcReq: h.providers.rpcRequests,
            rpcFail: h.providers.rpcFailures,
            cgReq: h.providers.coingeckoRequests,
            cgFail: h.providers.coingeckoFailures,
          };
          const prev = prevRef.current;
          prevRef.current = sample;
          if (prev) {
            const dt = Math.max(0.5, (now - prev.t) / 1000);
            const rpcD = sample.rpcReq - prev.rpcReq;
            const rpcF = sample.rpcFail - prev.rpcFail;
            const cgD = sample.cgReq - prev.cgReq;
            const cgF = sample.cgFail - prev.cgFail;
            const next: Rates = {
              swapsPerSec: (sample.swaps - prev.swaps) / dt,
              rpcPerSec: rpcD / dt,
              cgPerSec: cgD / dt,
              rpcFailPct: rpcD > 0 ? (rpcF / rpcD) * 100 : 0,
              cgFailPct: cgD > 0 ? (cgF / cgD) * 100 : 0,
            };
            setRates(next);
            setTick((t) => t + 1);
            setLog((rows) =>
              [
                {
                  id: ++logId.current,
                  t: now,
                  swapsPerSec: next.swapsPerSec,
                  rpcD,
                  rpcF,
                  cgD,
                  cgF,
                  rpcFailPct: next.rpcFailPct,
                  cgFailPct: next.cgFailPct,
                  queueAgeMs: h.ingest.queueAgeMs,
                  ws: h.ingest.wsConnected,
                },
                ...rows,
              ].slice(0, 80),
            );
          }
        }
      } finally {
        busy = false;
      }
    };

    void run();
    const id = window.setInterval(run, 1000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, []);

  const ingest = health?.ingest ?? summary?.ingest;
  const providers = health?.providers ?? summary?.providers;
  const readiness = health?.readiness ?? summary?.readiness;
  const metrics = health?.metrics ?? summary?.metrics;
  const rpcFailPct = providers && providers.rpcRequests > 0
    ? (providers.rpcFailures / providers.rpcRequests) * 100
    : 0;
  const cgFailPct = providers && providers.coingeckoRequests > 0
    ? (providers.coingeckoFailures / providers.coingeckoRequests) * 100
    : 0;
  const marketRows = summary?.markets ?? [];
  const aggregate = marketRows.find((row) => row.id === "all");
  const uptime = health?.uptimeSecs ?? summary?.uptimeSecs ?? 0;

  return (
    <main className="adm">
      <style>{CSS}</style>

      <header className="adm-hd">
        <div className="adm-brand">
          <i />
          <span>OrderBlock</span>
          <b>Admin</b>
        </div>
        <div className="adm-hd-meta">
          <span className={`adm-pill ${ingest?.wsConnected ? "ok" : "bad"}`}>
            <em /> WS {ingest?.wsConnected ? "connected" : "down"}
          </span>
          <span
            className={`adm-pill ${readiness?.ready ? "ok" : "warn"}`}
            title={readiness?.reasons?.join(", ") || "ready"}
          >
            <em /> {readiness?.ready ? "ready" : `not ready (${readiness?.reasons?.join(", ") || "syncing"})`}
          </span>
          <span className={`adm-pill ${ingest?.coverageStatus === "current" ? "ok" : "warn"}`}>
            coverage {ingest?.coverageStatus ?? "–"}
          </span>
          <span className="adm-mono">uptime {Math.floor(uptime / 60)}m</span>
          <span className="adm-mono">{health?.cluster ?? "–"}</span>
        </div>
      </header>

      <section className="adm-kpis">
        <Kpi label="Indexed swaps / sec" value={fmtRate(rates?.swapsPerSec)} sub={`${fmtInt((rates?.swapsPerSec ?? 0) * 60)} / min`} tone="ok" />
        <Kpi
          label="Helius RPC failure rate"
          value={`${fmtPct(rpcFailPct)}`}
          sub={`${fmtInt(providers?.rpcFailures)} / ${fmtInt(providers?.rpcRequests)} calls · ${providers?.rpcEndpoints ?? 1} keys · ${fmtInt(providers?.rpcThrottles)} throttled`}
          tone={tone(rpcFailPct, 2, 10)}
        />
        <Kpi
          label="CoinGecko failure rate"
          value={fmtPct(cgFailPct)}
          sub={`${fmtInt(providers?.coingeckoFailures)} / ${fmtInt(providers?.coingeckoRequests)} calls`}
          tone={tone(cgFailPct, 2, 10)}
        />
        <Kpi
          label="Unresolved slot gaps"
          value={fmtInt(readiness?.unresolvedSlots)}
          sub={`oldest ${fmtDuration(readiness?.oldestGapAgeSecs)} · resolved ${fmtInt(metrics?.gapsResolved)}`}
          tone={tone(readiness?.unresolvedSlots ?? 0, 1, 200)}
        />
        <Kpi
          label="Retained swaps"
          value={fmtInt(ingest?.swapsRetained)}
          sub={`seq ${fmtInt(summary?.seq)} · DB ${fmtBytes(summary?.dbSizeBytes)}`}
          tone="ok"
        />
        <Kpi
          label="RPC calls / sec"
          value={fmtRate(rates?.rpcPerSec)}
          sub={`today ${fmtInt(providers?.rpcDailyRequests)}${providers?.rpcDailyBudget ? ` / ${fmtInt(providers.rpcDailyBudget)}` : ""} · CG ${fmtRate(rates?.cgPerSec)}/s`}
          tone="ok"
        />
      </section>

      <section className="adm-grid">
        <div className="adm-card">
          <h3>
            All DEX brands · 5m window
            <span className="adm-mono adm-h3-sub">
              {marketRows.length > 0 ? `${marketRows.length - 1} brands` : "loading…"}
            </span>
          </h3>
          <table className="adm-table">
            <thead>
              <tr>
                <th>Brand</th>
                <th>Programs</th>
                <th>Swaps</th>
                <th>Sigs</th>
                <th>Share</th>
                <th>Priced</th>
                <th>Volume</th>
                <th>Tokens</th>
              </tr>
            </thead>
            <tbody>
              {marketRows.length === 0 ? (
                <tr><td colSpan={8} className="adm-empty">Loading venue summary…</td></tr>
              ) : marketRows.map((row) => {
                const share = aggregate && aggregate.executions > 0 && row.id !== "all"
                  ? (row.executions / aggregate.executions) * 100
                  : row.id === "all" ? 100 : 0;
                return (
                  <tr key={row.id}>
                    <td className="adm-mkt">{row.label}</td>
                    <td className="adm-num">{fmtInt(row.programCount)}</td>
                    <td className="adm-num">{fmtInt(row.executions)}</td>
                    <td className="adm-num">{fmtInt(row.uniqueSignatures)}</td>
                    <td className="adm-num">{row.id === "all" ? "–" : fmtPct(share)}</td>
                    <td className="adm-num">{fmtPct(row.pricedFraction * 100)}</td>
                    <td className="adm-num">{fmtUsd(row.volumeUsd)}</td>
                    <td className="adm-num">{fmtInt(row.activeTokens)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <p className="adm-note">
            Single-pass 5-minute summary across all 17 supported DEX brands from{" "}
            <code>/api/v1/admin/summary</code>. Aggregate rate above is the derivative of retained swaps.
          </p>
        </div>

        <div className="adm-card adm-side">
          <h3>API providers</h3>
          <ProviderBar label={`Helius RPC (${providers?.rpcEndpoints ?? 1} endpoints)`} req={providers?.rpcRequests} fail={providers?.rpcFailures} pct={rpcFailPct} />
          <ProviderBar label="CoinGecko" req={providers?.coingeckoRequests} fail={providers?.coingeckoFailures} pct={cgFailPct} />
          <div className="adm-api-rows">
            <div><span>RPC throttled</span><b>{fmtInt(providers?.rpcThrottles)}</b></div>
            <div><span>RPC calls (daily)</span><b>{fmtInt(providers?.rpcDailyRequests)}{providers?.rpcDailyBudget ? <em> / {fmtInt(providers.rpcDailyBudget)}</em> : null}</b></div>
            <div><span>RPC calls (total)</span><b>{fmtInt(providers?.rpcRequests)}</b></div>
            <div><span>RPC failures</span><b>{fmtInt(providers?.rpcFailures)}</b></div>
            <div><span>CoinGecko calls</span><b>{fmtInt(providers?.coingeckoRequests)}</b></div>
            <div><span>CoinGecko failures</span><b>{fmtInt(providers?.coingeckoFailures)}</b></div>
          </div>

          {providers?.rpcEndpointStats && providers.rpcEndpointStats.length > 0 ? (
            <>
              <h3 className="adm-h3-gap">RPC pool keys</h3>
              <div className="adm-api-rows">
                {providers.rpcEndpointStats.map((ep) => (
                  <div key={ep.label}>
                    <span>{ep.label}</span>
                    <b>
                      {fmtInt(ep.requests)} req · {fmtInt(ep.throttles)} 429 · {fmtInt(ep.failures)} err{" "}
                      <em className={ep.inCooldown ? "dn" : "up"}>{ep.inCooldown ? "cooldown" : "ready"}</em>
                    </b>
                  </div>
                ))}
              </div>
            </>
          ) : null}

          <h3 className="adm-h3-gap">Backend &amp; storage state</h3>
          <div className="adm-api-rows">
            <div><span>RPC commitment</span><b>{summary?.commitment ?? health?.commitment ?? "–"}</b></div>
            <div>
              <span>Decoder layers</span>
              <b>
                {fmtInt(metrics?.decodedPrimary)} pri · {fmtInt(metrics?.decodedFallback)} fb · {fmtInt(metrics?.decodedFeeEnriched)} fee
              </b>
            </div>
            <div><span>Last covered slot</span><b>{fmtInt(ingest?.lastCoveredSlot)}</b></div>
            <div><span>Block time</span><b>{fmtClock(ingest?.lastCoveredBlockTime)} <em>{fmtAgo(ingest?.lastCoveredBlockTime)}</em></b></div>
            <div><span>Coverage start</span><b>{fmtClock(ingest?.coverageStartTime)} <em>{fmtDuration(summary?.coverageSpanSecs)}</em></b></div>
            <div><span>Backfill</span><b className={ingest?.backfillComplete ? "up" : "dn"}>{ingest?.backfillComplete ? "complete" : "running"}</b></div>
            <div><span>Unresolved gaps</span><b>{fmtInt(readiness?.unresolvedSlots)} <em>oldest {fmtDuration(readiness?.oldestGapAgeSecs)}</em></b></div>
            <div><span>Gaps resolved / exp</span><b>{fmtInt(metrics?.gapsResolved)} / {fmtInt(metrics?.gapsExpired)}</b></div>
            <div><span>SQLite size</span><b>{fmtBytes(summary?.dbSizeBytes)}</b></div>
            <div><span>Pools / mints</span><b>{fmtInt(ingest?.poolsKnown)} / {fmtInt(ingest?.mintsKnown)}</b></div>
            <div><span>Unknown variants</span><b>{fmtInt(ingest?.unknownVariantsCount)}</b></div>
            <div><span>Pending signatures</span><b>{fmtInt(ingest?.pendingCount)}</b></div>
          </div>
        </div>

        <div className="adm-card adm-wide">
          <h3>
            Sample log
            <span className="adm-mono adm-h3-sub">1s samples · rendered {tick > 0 ? "live" : "waiting"}</span>
          </h3>
          <div className="adm-logwrap">
            <table className="adm-table adm-log">
              <thead>
                <tr>
                  <th>UTC</th>
                  <th>Swaps/s</th>
                  <th>RPC Δ calls</th>
                  <th>RPC Δ fail</th>
                  <th>RPC fail %</th>
                  <th>CG Δ calls</th>
                  <th>CG Δ fail</th>
                  <th>CG fail %</th>
                  <th>Queue</th>
                  <th>WS</th>
                </tr>
              </thead>
              <tbody>
                {log.length === 0 ? (
                  <tr><td colSpan={10} className="adm-empty">Collecting samples…</td></tr>
                ) : log.map((row) => (
                  <tr key={row.id}>
                    <td className="adm-mono">{new Date(row.t).toISOString().slice(11, 19)}</td>
                    <td className="adm-num">{row.swapsPerSec.toFixed(1)}</td>
                    <td className="adm-num">{fmtInt(row.rpcD)}</td>
                    <td className={`adm-num ${row.rpcF > 0 ? "dn" : ""}`}>{fmtInt(row.rpcF)}</td>
                    <td className={`adm-num ${row.rpcFailPct > 10 ? "dn" : row.rpcFailPct > 2 ? "warn-t" : ""}`}>{fmtPct(row.rpcFailPct)}</td>
                    <td className="adm-num">{fmtInt(row.cgD)}</td>
                    <td className={`adm-num ${row.cgF > 0 ? "dn" : ""}`}>{fmtInt(row.cgF)}</td>
                    <td className={`adm-num ${row.cgFailPct > 10 ? "dn" : row.cgFailPct > 2 ? "warn-t" : ""}`}>{fmtPct(row.cgFailPct)}</td>
                    <td className="adm-num">{fmtInt(row.queueAgeMs / 1000)}s</td>
                    <td><span className={`adm-tag ${row.ws ? "ok" : "bad"}`}>{row.ws ? "up" : "down"}</span></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      </section>
    </main>
  );
}

function Kpi({ label, value, sub, tone: t }: { label: string; value: string; sub: string; tone: string }) {
  return (
    <div className={`adm-kpi ${t}`}>
      <span className="adm-kpi-l">{label}</span>
      <b>{value}</b>
      <span className="adm-kpi-s">{sub}</span>
    </div>
  );
}

function ProviderBar({ label, req, fail, pct }: { label: string; req?: number; fail?: number; pct: number }) {
  const width = Math.min(100, Math.max(0, pct));
  return (
    <div className="adm-prov">
      <div className="adm-prov-hd">
        <span>{label}</span>
        <b className={pct > 10 ? "dn" : pct > 2 ? "warn-t" : "up"}>{fmtPct(pct)}</b>
      </div>
      <div className="adm-bar"><i style={{ width: `${width}%` }} className={pct > 10 ? "bad" : pct > 2 ? "warn" : "ok"} /></div>
      <div className="adm-prov-ft">
        <span>{fmtInt(fail)} failed</span>
        <span>{fmtInt(req)} calls</span>
      </div>
    </div>
  );
}

const CSS = `
.adm {
  min-height: 100dvh;
  padding: 18px 22px 40px;
  display: flex;
  flex-direction: column;
  gap: 14px;
  max-width: 1600px;
  margin: 0 auto;
}
.adm-hd { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
.adm-brand { display: flex; align-items: center; gap: 10px; font: 700 18px/1 var(--f-ui); letter-spacing: -.4px; }
.adm-brand i {
  width: 18px; height: 3px; background: var(--bull);
  box-shadow: 3px 5px var(--bull), 0 10px var(--bear);
  transform: translateY(-5px);
}
.adm-brand b {
  font: 700 9px/1 var(--f-num); letter-spacing: .16em; text-transform: uppercase;
  color: var(--bull-hi); border: 1px solid rgba(25,229,140,.35);
  background: rgba(25,229,140,.08); padding: 5px 7px; border-radius: 5px;
}
.adm-hd-meta { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.adm-mono { font: 500 10px/1 var(--f-num); color: var(--ink-3); }
.adm-pill {
  display: inline-flex; align-items: center; gap: 6px;
  padding: 5px 8px; border-radius: 999px;
  border: 1px solid var(--hair);
  font: 600 9px/1 var(--f-num); letter-spacing: .08em; text-transform: uppercase;
  color: var(--ink-2);
}
.adm-pill em { width: 5px; height: 5px; border-radius: 50%; background: currentColor; }
.adm-pill.ok { color: var(--bull-hi); border-color: rgba(25,229,140,.3); }
.adm-pill.warn { color: var(--amber); border-color: rgba(246,183,60,.35); }
.adm-pill.bad { color: var(--bear-hi); border-color: rgba(255,59,92,.35); }

.adm-kpis { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: 10px; }
.adm-kpi {
  display: flex; flex-direction: column; gap: 5px;
  padding: 10px 12px;
  border: 1px solid var(--hair);
  border-radius: 10px;
  background: var(--panel);
  min-width: 0;
}
.adm-kpi-l { font: 600 8.5px/1.2 var(--f-ui); letter-spacing: .1em; text-transform: uppercase; color: var(--ink-3); }
.adm-kpi b { font: 650 22px/1 var(--f-num); letter-spacing: -.5px; color: var(--ink); }
.adm-kpi-s { font: 500 9px/1.2 var(--f-num); color: var(--ink-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.adm-kpi.ok b { color: var(--bull-hi); }
.adm-kpi.warn b { color: var(--amber); }
.adm-kpi.bad b { color: var(--bear-hi); }

.adm-grid { display: grid; grid-template-columns: minmax(0, 1fr) 340px; gap: 12px; align-items: start; }
.adm-card {
  border: 1px solid var(--hair);
  border-radius: 12px;
  background: var(--panel);
  padding: 14px;
  min-width: 0;
}
.adm-card h3 {
  margin: 0 0 10px;
  display: flex; align-items: center; justify-content: space-between; gap: 10px;
  font: 650 12px/1 var(--f-ui); letter-spacing: .02em; color: var(--ink);
}
.adm-h3-sub { color: var(--ink-3); }
.adm-h3-gap { margin-top: 18px; }
.adm-side { display: flex; flex-direction: column; }
.adm-wide { grid-column: 1 / -1; }

.adm-table { width: 100%; border-collapse: collapse; }
.adm-table th {
  text-align: left; padding: 6px 8px;
  font: 600 8px/1 var(--f-ui); letter-spacing: .1em; text-transform: uppercase; color: var(--ink-3);
  border-bottom: 1px solid var(--hair);
  white-space: nowrap;
}
.adm-table td { padding: 7px 8px; border-bottom: 1px solid rgba(154,168,189,.06); font: 500 11px/1.2 var(--f-num); color: var(--ink-2); white-space: nowrap; }
.adm-table tr:last-child td { border-bottom: 0; }
.adm-mkt { color: var(--ink); font-weight: 600; font-family: var(--f-ui); }
.adm-num { font-variant-numeric: tabular-nums; text-align: right; }
.adm-table th:not(:first-child) { text-align: right; }
.adm-log th:last-child { text-align: left; }
.adm-num.up, .up { color: var(--bull-hi); }
.adm-num.dn, .dn { color: var(--bear-hi); }
.warn-t { color: var(--amber); }
.adm-tag {
  display: inline-block; padding: 3px 6px; border-radius: 4px;
  font: 600 8px/1 var(--f-num); letter-spacing: .08em; text-transform: uppercase;
  border: 1px solid var(--hair); color: var(--ink-3);
}
.adm-tag.ok { color: var(--bull-hi); border-color: rgba(25,229,140,.3); background: rgba(25,229,140,.06); }
.adm-tag.warn { color: var(--amber); border-color: rgba(246,183,60,.3); }
.adm-tag.bad { color: var(--bear-hi); border-color: rgba(255,59,92,.3); }
.adm-note { margin: 10px 0 0; font: 500 9.5px/1.4 var(--f-ui); color: var(--ink-3); }

.adm-prov { margin-bottom: 14px; }
.adm-prov-hd { display: flex; justify-content: space-between; align-items: baseline; font: 600 10px/1 var(--f-ui); color: var(--ink-2); margin-bottom: 6px; }
.adm-prov-hd b { font: 650 12px/1 var(--f-num); }
.adm-bar { height: 5px; border-radius: 3px; background: rgba(154,168,189,.12); overflow: hidden; }
.adm-bar i { display: block; height: 100%; border-radius: 3px; background: var(--bull); transition: width .3s ease; }
.adm-bar i.warn { background: var(--amber); }
.adm-bar i.bad { background: var(--bear); }
.adm-prov-ft { display: flex; justify-content: space-between; margin-top: 5px; font: 500 8.5px/1 var(--f-num); color: var(--ink-3); }

.adm-api-rows { display: flex; flex-direction: column; }
.adm-api-rows > div { display: flex; justify-content: space-between; align-items: baseline; gap: 10px; padding: 6px 0; border-bottom: 1px solid rgba(154,168,189,.06); }
.adm-api-rows > div:last-child { border-bottom: 0; }
.adm-api-rows span { font: 500 10px/1.2 var(--f-ui); color: var(--ink-3); }
.adm-api-rows b { font: 600 11px/1.2 var(--f-num); color: var(--ink); text-align: right; }
.adm-api-rows em { font-style: normal; color: var(--ink-3); font-size: 9px; }

.adm-logwrap { max-height: 380px; overflow-y: auto; scrollbar-width: thin; }
.adm-log td { font-size: 10px; padding: 5px 8px; }
.adm-log th { position: sticky; top: 0; background: var(--panel); z-index: 1; }
.adm-empty { text-align: center; color: var(--ink-3); padding: 24px 0; }

@media (max-width: 1100px) {
  .adm-kpis { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .adm-grid { grid-template-columns: minmax(0, 1fr); }
}
@media (max-width: 640px) {
  .adm { padding: 12px 10px 30px; }
  .adm-kpis { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .adm-card { padding: 10px; }
  .adm-table th, .adm-table td { padding: 5px 5px; }
}
`;
