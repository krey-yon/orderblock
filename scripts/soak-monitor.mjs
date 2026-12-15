#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { performance } from 'node:perf_hooks';

const DEFAULTS = {
  url: 'https://api.specter.kreyon.in',
  durationSec: 180,
  intervalSec: 5,
  snapshotEverySec: 15,
  outPrefix: '/tmp/ob-soak',
  timeoutMs: 20000,
  snapshotTimeoutMs: 30000,
};

const USAGE = `Usage: node scripts/soak-monitor.mjs [options]

Poll /health and /ready, and periodically request the all-market 5m gainers snapshot.
Write raw JSON samples as NDJSON plus a Markdown summary. No environment variables or
credentials are read, and response bodies are not written to disk.

Options:
  --url <base-url>              API base URL (default: ${DEFAULTS.url})
  --duration <seconds>          Total polling duration (default: ${DEFAULTS.durationSec})
  --interval <seconds>          Time between sample starts (default: ${DEFAULTS.intervalSec})
  --snapshot-every <seconds>    Snapshot cadence; 0 disables snapshots (default: ${DEFAULTS.snapshotEverySec})
  --out-prefix <path>           Output prefix; writes <prefix>.samples.jsonl and <prefix>.md
                                (default: ${DEFAULTS.outPrefix})
  --timeout-ms <ms>             Timeout for /health and /ready requests (default: ${DEFAULTS.timeoutMs})
  --snapshot-timeout-ms <ms>    Timeout for snapshot requests (default: ${DEFAULTS.snapshotTimeoutMs})
  -h, --help                    Show this help

Example:
  node scripts/soak-monitor.mjs --url https://api.specter.kreyon.in \\
    --duration 180 --interval 5 --snapshot-every 15 --out-prefix /tmp/ob-soak
`;

const SHUTDOWN = new AbortController();
let stopSignal = null;

function parsePositiveNumber(name, raw, { allowZero = false } = {}) {
  const value = Number(raw);
  if (!Number.isFinite(value) || (allowZero ? value < 0 : value <= 0)) {
    throw new Error(`--${name} must be a ${allowZero ? 'non-negative' : 'positive'} number`);
  }
  return value;
}

function parseArgs(argv) {
  const opts = { ...DEFAULTS };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--help' || arg === '-h') return { help: true, opts };
    if (!arg.startsWith('--')) throw new Error(`unexpected argument: ${arg}`);
    let name;
    let raw;
    const eq = arg.indexOf('=');
    if (eq >= 0) {
      name = arg.slice(2, eq);
      raw = arg.slice(eq + 1);
    } else {
      name = arg.slice(2);
      raw = argv[i + 1];
      i += 1;
      if (raw === undefined) throw new Error(`missing value for --${name}`);
    }
    switch (name) {
      case 'url':
        opts.url = raw;
        break;
      case 'out-prefix':
        opts.outPrefix = raw;
        break;
      case 'duration':
        opts.durationSec = parsePositiveNumber(name, raw);
        break;
      case 'interval':
        opts.intervalSec = parsePositiveNumber(name, raw);
        break;
      case 'snapshot-every':
        opts.snapshotEverySec = parsePositiveNumber(name, raw, { allowZero: true });
        break;
      case 'timeout-ms':
        opts.timeoutMs = parsePositiveNumber(name, raw);
        break;
      case 'snapshot-timeout-ms':
        opts.snapshotTimeoutMs = parsePositiveNumber(name, raw);
        break;
      default:
        throw new Error(`unknown option --${name}`);
    }
  }
  if (!opts.outPrefix || !opts.outPrefix.trim()) throw new Error('--out-prefix must not be empty');
  const parsed = new URL(opts.url);
  if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') {
    throw new Error('--url must use http:// or https://');
  }
  const basePath = parsed.pathname.replace(/\/+$/, '');
  const base = `${parsed.protocol}//${parsed.host}${basePath}`;
  opts.base = base;
  opts.endpoints = {
    health: `${base}/health`,
    ready: `${base}/ready`,
    snapshot: `${base}/api/v1/snapshot?market=all&window=5m&ranking=gainers`,
  };
  opts.outPrefix = path.resolve(opts.outPrefix);
  opts.samplesPath = `${opts.outPrefix}.samples.jsonl`;
  opts.summaryPath = `${opts.outPrefix}.md`;
  return { help: false, opts };
}

function isObject(value) {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function numberOrNull(value) {
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function stringOrNull(value) {
  return typeof value === 'string' ? value : null;
}

function booleanOrNull(value) {
  return typeof value === 'boolean' ? value : null;
}

function round(value, digits = 3) {
  if (!Number.isFinite(value)) return null;
  const factor = 10 ** digits;
  return Math.round(value * factor) / factor;
}

function sanitizeText(value, maxLength = 160) {
  let text = String(value ?? '')
    .replace(/https?:\/\/[^\s"'<>]+/gi, '[url]')
    .replace(/[\u0000-\u001f\u007f]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
  if (text.length > maxLength) text = `${text.slice(0, maxLength - 3)}...`;
  return text;
}

function decodeBasicEntities(text) {
  return text
    .replace(/&amp;/gi, '&')
    .replace(/&lt;/gi, '<')
    .replace(/&gt;/gi, '>')
    .replace(/&quot;/gi, '"')
    .replace(/&#39;|&apos;/gi, "'");
}

function htmlTitle(text) {
  const match = /<title[^>]*>([\s\S]*?)<\/title>/i.exec(text);
  if (!match) return '';
  return sanitizeText(decodeBasicEntities(match[1].replace(/<[^>]+>/g, ' ')), 80);
}

function networkErrorText(error) {
  const code = error?.cause?.code || error?.code || '';
  const name = error?.name || 'Error';
  const message = error?.message || 'fetch failed';
  return sanitizeText(`${name}${code ? ` (${code})` : ''}: ${message}`, 140);
}

function sleep(ms) {
  if (ms <= 0 || SHUTDOWN.signal.aborted) return Promise.resolve();
  return new Promise((resolve) => {
    let timer;
    const finish = () => {
      clearTimeout(timer);
      SHUTDOWN.signal.removeEventListener('abort', finish);
      resolve();
    };
    timer = setTimeout(finish, ms);
    SHUTDOWN.signal.addEventListener('abort', finish, { once: true });
  });
}

async function requestJson(url, timeoutMs) {
  const started = performance.now();
  if (SHUTDOWN.signal.aborted) {
    return {
      transport: {
        httpStatus: null, ttfbMs: null, totalMs: 0, bodyBytes: null, contentType: null,
        errorKind: 'shutdown', error: 'aborted by monitor shutdown',
      },
      json: null, text: null, parseError: null,
    };
  }
  const controller = new AbortController();
  let timedOut = false;
  const timer = setTimeout(() => {
    timedOut = true;
    controller.abort();
  }, timeoutMs);
  const onShutdown = () => controller.abort();
  SHUTDOWN.signal.addEventListener('abort', onShutdown, { once: true });

  try {
    let response;
    let ttfbMs;
    let totalMs;
    try {
      response = await fetch(url, {
        method: 'GET',
        headers: { accept: 'application/json', 'user-agent': 'orderblock-soak-monitor/1.0' },
        signal: controller.signal,
      });
      ttfbMs = round(performance.now() - started, 2);
      const contentType = response.headers.get('content-type') || null;
      const text = await response.text();
      totalMs = round(performance.now() - started, 2);
      const bodyBytes = Buffer.byteLength(text, 'utf8');
      let json = null;
      let parseError = null;
      try {
        json = JSON.parse(text);
      } catch (error) {
        parseError = error;
      }
      return {
        transport: {
          httpStatus: response.status, ttfbMs, totalMs, bodyBytes, contentType,
          errorKind: null, error: null,
        },
        json, text, parseError,
      };
    } catch (error) {
      totalMs = round(performance.now() - started, 2);
      let errorKind = 'network';
      if (timedOut) errorKind = 'timeout';
      else if (SHUTDOWN.signal.aborted) errorKind = 'shutdown';
      const detail = errorKind === 'timeout'
        ? `timeout after ${Math.round(timeoutMs)} ms`
        : errorKind === 'shutdown'
          ? 'aborted by monitor shutdown'
          : `network error: ${networkErrorText(error)}`;
      return {
        transport: {
          httpStatus: response?.status ?? null,
          ttfbMs: response ? round(ttfbMs, 2) : null,
          totalMs, bodyBytes: null,
          contentType: response?.headers?.get('content-type') || null,
          errorKind, error: detail,
        },
        json: null, text: null, parseError: null,
      };
    }
  } finally {
    clearTimeout(timer);
    SHUTDOWN.signal.removeEventListener('abort', onShutdown);
  }
}

function responseFailure(r, expectedStatuses, validator, label) {
  const t = r.transport;
  if (t.errorKind) {
    return { ok: false, errorKind: t.errorKind, error: t.error };
  }
  if (r.parseError) {
    const html = /html/i.test(t.contentType || '') || /^\s*</.test(r.text || '');
    if (html) {
      const title = htmlTitle(r.text || '');
      return {
        ok: false,
        errorKind: 'html_error',
        error: sanitizeText(`HTTP ${t.httpStatus} HTML${title ? ` ("${title}")` : ''}`, 140),
      };
    }
    if (expectedStatuses.includes(t.httpStatus)) {
      return {
        ok: false,
        errorKind: 'json_parse',
        error: sanitizeText(`HTTP ${t.httpStatus} invalid JSON: ${r.parseError.message}`, 140),
      };
    }
    return {
      ok: false,
      errorKind: 'http_error',
      error: `HTTP ${t.httpStatus} non-JSON response`,
    };
  }
  if (!expectedStatuses.includes(t.httpStatus)) {
    return { ok: false, errorKind: 'http_error', error: `HTTP ${t.httpStatus} JSON` };
  }
  if (!validator(r.json)) {
    return {
      ok: false,
      errorKind: 'unexpected_payload',
      error: `HTTP ${t.httpStatus} JSON missing expected ${label} fields`,
    };
  }
  return { ok: true, errorKind: null, error: null };
}

function baseTransportFrom(r, classification) {
  return {
    attempted: true,
    ok: classification.ok,
    httpStatus: r.transport.httpStatus,
    ttfbMs: r.transport.ttfbMs,
    totalMs: r.transport.totalMs,
    bodyBytes: r.transport.bodyBytes,
    contentType: r.transport.contentType,
    errorKind: classification.errorKind,
    error: classification.error,
  };
}

async function pollHealth(url, timeoutMs) {
  const r = await requestJson(url, timeoutMs);
  const valid = (json) =>
    isObject(json) && isObject(json.ingest) && isObject(json.providers) &&
    isObject(json.readiness) && isObject(json.metrics);
  const classification = responseFailure(r, [200], valid, 'health');
  const out = baseTransportFrom(r, classification);
  if (!classification.ok) return out;

  const json = r.json;
  const ingest = json.ingest;
  const providers = json.providers;
  const readiness = json.readiness;
  const metrics = json.metrics;
  const endpoints = Array.isArray(providers.rpcEndpointStats)
    ? providers.rpcEndpointStats.filter(isObject).map((ep) => ({
        label: stringOrNull(ep.label) ?? 'unknown',
        requests: numberOrNull(ep.requests),
        throttles: numberOrNull(ep.throttles),
        failures: numberOrNull(ep.failures),
        inCooldown: booleanOrNull(ep.inCooldown),
      }))
    : null;
  const capture = Array.isArray(metrics.venueDecoderCapture)
    ? metrics.venueDecoderCapture.filter(isObject).map((entry) => ({
        venue: stringOrNull(entry.venue) ?? 'unknown',
        decodedSwaps: numberOrNull(entry.decodedSwaps),
        unknownVariants: numberOrNull(entry.unknownVariants),
        decodedVsUnknownRatio: numberOrNull(entry.decodedVsUnknownRatio),
      }))
    : null;
  const queues = Array.isArray(metrics.queueDepths)
    ? metrics.queueDepths.filter(isObject).map((q) => ({
        queue: stringOrNull(q.queue) ?? 'unknown',
        depth: numberOrNull(q.depth),
      }))
    : null;

  return {
    ...out,
    service: stringOrNull(json.service),
    status: stringOrNull(json.status),
    uptimeSecs: numberOrNull(json.uptimeSecs),
    cluster: stringOrNull(json.cluster),
    commitment: stringOrNull(json.commitment),
    ingest: {
      wsConnected: booleanOrNull(ingest.wsConnected),
      backfillComplete: booleanOrNull(ingest.backfillComplete),
      coverageStatus: stringOrNull(ingest.coverageStatus),
      coverageStartTime: numberOrNull(ingest.coverageStartTime),
      lastCoveredSlot: numberOrNull(ingest.lastCoveredSlot),
      lastCoveredBlockTime: numberOrNull(ingest.lastCoveredBlockTime),
      pendingCount: numberOrNull(ingest.pendingCount),
      queueAgeMs: numberOrNull(ingest.queueAgeMs),
      swapsRetained: numberOrNull(ingest.swapsRetained),
      poolsKnown: numberOrNull(ingest.poolsKnown),
      mintsKnown: numberOrNull(ingest.mintsKnown),
      rpcRequests: numberOrNull(ingest.rpcRequests),
      rpcFailures: numberOrNull(ingest.rpcFailures),
      rpcThrottles: numberOrNull(ingest.rpcThrottles),
      unknownVariantsCount: numberOrNull(ingest.unknownVariantsCount),
    },
    readiness: {
      ready: booleanOrNull(readiness.ready),
      reasons: Array.isArray(readiness.reasons) ? readiness.reasons.map(String) : null,
      lastBlockAgeSecs: numberOrNull(readiness.lastBlockAgeSecs),
      maxLastBlockAgeSecs: numberOrNull(readiness.maxLastBlockAgeSecs),
      unresolvedSlots: numberOrNull(readiness.unresolvedSlots),
      oldestGapAgeSecs: numberOrNull(readiness.oldestGapAgeSecs),
    },
    providers: {
      rpcEndpoints: numberOrNull(providers.rpcEndpoints),
      rpcDailyRequests: numberOrNull(providers.rpcDailyRequests),
      rpcDailyBudget: numberOrNull(providers.rpcDailyBudget),
      rpcRequests: numberOrNull(providers.rpcRequests),
      rpcFailures: numberOrNull(providers.rpcFailures),
      rpcThrottles: numberOrNull(providers.rpcThrottles),
      coingeckoRequests: numberOrNull(providers.coingeckoRequests),
      coingeckoFailures: numberOrNull(providers.coingeckoFailures),
      endpoints,
    },
    metrics: {
      slotsFetched: numberOrNull(metrics.slotsFetched),
      slotsRetried: numberOrNull(metrics.slotsRetried),
      slotsAbandoned: numberOrNull(metrics.slotsAbandoned),
      gaps: numberOrNull(metrics.gaps),
      gapsResolved: numberOrNull(metrics.gapsResolved),
      gapsExpired: numberOrNull(metrics.gapsExpired),
      queues,
      venueDecoderCapture: capture,
    },
  };
}

async function pollReady(url, timeoutMs) {
  const r = await requestJson(url, timeoutMs);
  const valid = (json) =>
    isObject(json) && typeof json.ready === 'boolean' && Array.isArray(json.reasons);
  const classification = responseFailure(r, [200, 503], valid, 'readiness');
  const out = baseTransportFrom(r, classification);
  if (!classification.ok) return out;
  const json = r.json;
  return {
    ...out,
    ready: booleanOrNull(json.ready),
    reasons: Array.isArray(json.reasons) ? json.reasons.map(String) : null,
    lastBlockAgeSecs: numberOrNull(json.lastBlockAgeSecs),
    maxLastBlockAgeSecs: numberOrNull(json.maxLastBlockAgeSecs),
    unresolvedSlots: numberOrNull(json.unresolvedSlots),
    oldestGapAgeSecs: numberOrNull(json.oldestGapAgeSecs),
  };
}

async function pollSnapshot(url, timeoutMs) {
  const r = await requestJson(url, timeoutMs);
  const valid = (json) =>
    isObject(json) && Array.isArray(json.rows) && Array.isArray(json.tape);
  const classification = responseFailure(r, [200], valid, 'snapshot');
  const out = baseTransportFrom(r, classification);
  if (!classification.ok) return out;
  const json = r.json;
  const totalExecutions = numberOrNull(json.totalExecutions);
  return {
    ...out,
    completeness: stringOrNull(json.completeness),
    pricedFraction: numberOrNull(json.pricedFraction),
    venueVolumeUsd: numberOrNull(json.venueVolumeUsd),
    totalExecutions,
    swaps: totalExecutions,
    uniqueSignatures: numberOrNull(json.uniqueSignatures),
    rows: json.rows.length,
    tape: json.tape.length,
    asOf: numberOrNull(json.asOf),
    coverageStart: numberOrNull(json.coverageStart),
    seq: numberOrNull(json.seq),
  };
}

function sumNullable(values) {
  const finite = values.filter((value) => typeof value === 'number' && Number.isFinite(value));
  return finite.length > 0 ? finite.reduce((total, value) => total + value, 0) : null;
}

function deriveSample(sample) {
  const { health, ready } = sample;
  const healthOk = health?.ok === true;
  const readyOk = ready?.ok === true;
  const ingest = healthOk ? health.ingest : null;
  const healthReadiness = healthOk ? health.readiness : null;

  const coverageSpanSecs = ingest &&
    typeof ingest.lastCoveredBlockTime === 'number' &&
    typeof ingest.coverageStartTime === 'number'
    ? ingest.lastCoveredBlockTime - ingest.coverageStartTime
    : null;
  const blockAgeSecs = healthReadiness?.lastBlockAgeSecs ?? (readyOk ? ready.lastBlockAgeSecs : null) ?? null;
  const unresolvedSlots = healthReadiness?.unresolvedSlots ?? (readyOk ? ready.unresolvedSlots : null) ?? null;
  const readyValue = healthReadiness?.ready ?? (readyOk ? ready.ready : null) ?? null;
  const readyReasons = healthReadiness?.reasons ?? (readyOk ? ready.reasons : null) ?? null;
  const cooldownEndpointCount = healthOk && Array.isArray(health.providers.endpoints)
    ? health.providers.endpoints.filter((ep) => ep.inCooldown === true).length
    : null;

  let decodedSwapsTotal = null;
  let unknownVariantsTotal = null;
  let decoderUnknownSharePct = null;
  let topUnknownVenues = [];
  if (healthOk && Array.isArray(health.metrics.venueDecoderCapture)) {
    const capture = health.metrics.venueDecoderCapture;
    decodedSwapsTotal = sumNullable(capture.map((entry) => entry.decodedSwaps));
    unknownVariantsTotal = sumNullable(capture.map((entry) => entry.unknownVariants));
    if (decodedSwapsTotal !== null && unknownVariantsTotal !== null && decodedSwapsTotal + unknownVariantsTotal > 0) {
      decoderUnknownSharePct = (unknownVariantsTotal / (decodedSwapsTotal + unknownVariantsTotal)) * 100;
    }
    topUnknownVenues = [...capture]
      .filter((entry) => (entry.unknownVariants ?? 0) > 0)
      .sort((a, b) => (b.unknownVariants ?? 0) - (a.unknownVariants ?? 0) || a.venue.localeCompare(b.venue))
      .slice(0, 8);
  }

  return {
    coverageSpanSecs,
    blockAgeSecs,
    cooldownEndpointCount,
    ready: readyValue,
    readinessReasons: readyReasons,
    unresolvedSlots,
    decoderDecodedSwapsTotal: decodedSwapsTotal,
    decoderUnknownVariantsTotal: unknownVariantsTotal,
    decoderUnknownSharePct,
    topUnknownVenues,
  };
}

function buildSample(sampleIndex, startedAt, elapsedMs, health, ready, snapshot) {
  const sample = {
    sample: sampleIndex,
    startedAt,
    elapsedMs: round(elapsedMs, 1),
    health,
    ready,
    snapshot,
  };
  sample.derived = deriveSample(sample);
  return sample;
}

function getPoints(samples, accessor) {
  const points = [];
  for (const sample of samples) {
    let value;
    try {
      value = accessor(sample);
    } catch {
      value = null;
    }
    if (typeof value === 'number' && Number.isFinite(value)) {
      points.push({ t: sample.elapsedMs / 1000, value });
    }
  }
  return points;
}

function seriesStats(points) {
  if (points.length === 0) return null;
  const values = points.map((point) => point.value);
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  const median = sorted.length % 2 === 1 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
  return {
    count: values.length,
    first: values[0],
    last: values[values.length - 1],
    delta: values[values.length - 1] - values[0],
    min: sorted[0],
    median,
    max: sorted[sorted.length - 1],
  };
}

function counterMovement(points) {
  let increase = 0;
  let resetCount = 0;
  let spanSec = 0;
  for (let i = 1; i < points.length; i += 1) {
    const dt = points[i].t - points[i - 1].t;
    if (!(dt > 0)) continue;
    const diff = points[i].value - points[i - 1].value;
    if (diff >= 0) {
      increase += diff;
      spanSec += dt;
    } else {
      resetCount += 1;
    }
  }
  return {
    increase,
    resetCount,
    spanSec,
    ratePerSec: spanSec > 0 ? increase / spanSec : null,
  };
}

function fmtNum(value, decimals = 0) {
  if (value === null || value === undefined || !Number.isFinite(value)) return 'n/a';
  const rounded = decimals === 0 ? Math.round(value) : value;
  return rounded.toLocaleString('en-US', {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

function fmt(value, format = 'int', options = {}) {
  const { delta = false } = options;
  if (value === null || value === undefined || !Number.isFinite(value)) return 'n/a';
  const negative = value < 0;
  const abs = Math.abs(value);
  let body;
  switch (format) {
    case 'seconds':
      body = `${fmtNum(abs, 1)} s`;
      break;
    case 'ms':
      body = `${fmtNum(abs, 0)} ms`;
      break;
    case 'usd':
      body = `$${fmtNum(abs, 2)}`;
      break;
    case 'fraction':
      body = fmtNum(abs, 4);
      break;
    case 'pct':
      body = `${fmtNum(abs, 2)}%`;
      break;
    case 'bytes':
      body = `${fmtNum(abs, 0)} B`;
      break;
    case 'int':
    default:
      body = fmtNum(abs, 0);
      break;
  }
  const sign = negative ? '-' : delta && value > 0 ? '+' : '';
  return `${sign}${body}`;
}

function fmtRate(value, unit) {
  if (value === null || value === undefined || !Number.isFinite(value)) return 'n/a';
  return `${fmtNum(value, 2)} ${unit}`;
}

function fmtPct(value, decimals = 2) {
  return value !== null && Number.isFinite(value) ? `${fmtNum(value, decimals)}%` : 'n/a';
}

function countValues(values) {
  const counts = new Map();
  for (const value of values) {
    if (value === null || value === undefined) continue;
    const key = String(value);
    counts.set(key, (counts.get(key) || 0) + 1);
  }
  return counts;
}

function countsToString(counts, order = 'lex') {
  if (!counts || counts.size === 0) return 'none';
  const entries = [...counts.entries()];
  if (order === 'numeric') entries.sort((a, b) => Number(a[0]) - Number(b[0]));
  else if (order === 'count') entries.sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  else entries.sort((a, b) => a[0].localeCompare(b[0]));
  return entries.map(([key, count]) => `${key} x ${count}`).join(', ');
}

function reasonCounts(samples, accessor) {
  const counts = new Map();
  for (const sample of samples) {
    const reasons = accessor(sample);
    if (!Array.isArray(reasons)) continue;
    for (const reason of reasons) {
      const key = String(reason);
      counts.set(key, (counts.get(key) || 0) + 1);
    }
  }
  return counts;
}

function firstLastDelta(stats, format) {
  if (!stats) return 'n/a';
  return `${fmt(stats.first, format)} -> ${fmt(stats.last, format)} (${fmt(stats.delta, format, { delta: true })})`;
}

function metricRow(label, stats, format) {
  if (!stats) return `| ${label} | n/a | n/a | n/a | n/a | n/a | n/a |`;
  return `| ${label} | ${fmt(stats.first, format)} | ${fmt(stats.last, format)} | ${fmt(stats.delta, format, { delta: true })} | ${fmt(stats.min, format)} | ${fmt(stats.median, format)} | ${fmt(stats.max, format)} |`;
}

function endpointSummaries(healthValid) {
  const byLabel = new Map();
  for (const sample of healthValid) {
    const t = sample.elapsedMs / 1000;
    const endpoints = sample.health.providers?.endpoints;
    if (!Array.isArray(endpoints)) continue;
    for (const ep of endpoints) {
      const label = ep.label;
      if (!byLabel.has(label)) {
        byLabel.set(label, {
          label, requests: [], throttles: [], failures: [], cooldownSamples: 0,
          cooldownEntries: 0, startedInCooldown: false, previousCooldown: null,
        });
      }
      const state = byLabel.get(label);
      if (typeof ep.requests === 'number') state.requests.push({ t, value: ep.requests });
      if (typeof ep.throttles === 'number') state.throttles.push({ t, value: ep.throttles });
      if (typeof ep.failures === 'number') state.failures.push({ t, value: ep.failures });
      if (ep.inCooldown === true) {
        state.cooldownSamples += 1;
        if (state.previousCooldown === null) state.startedInCooldown = true;
        else if (state.previousCooldown === false) state.cooldownEntries += 1;
      }
      if (typeof ep.inCooldown === 'boolean') state.previousCooldown = ep.inCooldown;
    }
  }
  return [...byLabel.values()]
    .sort((a, b) => a.label.localeCompare(b.label, undefined, { numeric: true }))
    .map((state) => ({
      ...state,
      requestStats: seriesStats(state.requests),
      throttleStats: seriesStats(state.throttles),
      failureStats: seriesStats(state.failures),
    }));
}

function formatHttpStatuses(samples, surface) {
  const counts = new Map();
  for (const sample of samples) {
    const result = sample[surface];
    if (!result || result.attempted === false) continue;
    if (result.httpStatus !== null && result.httpStatus !== undefined) {
      const key = String(result.httpStatus);
      counts.set(key, (counts.get(key) || 0) + 1);
    }
  }
  return counts.size > 0 ? countsToString(counts, 'numeric') : 'no HTTP response';
}

function buildSummary(samples, opts, meta) {
  const lines = [];
  const surfaces = [
    ['health', '/health'],
    ['ready', '/ready'],
    ['snapshot', '/snapshot'],
  ];
  const healthValid = samples.filter((sample) => sample.health?.ok === true);
  const readyValid = samples.filter((sample) => sample.ready?.ok === true);
  const snapshotAttempts = samples.filter((sample) => sample.snapshot?.attempted === true);
  const snapshotValid = snapshotAttempts.filter((sample) => sample.snapshot.ok === true);
  const lastHealth = healthValid[healthValid.length - 1] ?? null;
  const firstHealth = healthValid[0] ?? null;
  const firstElapsed = samples.length > 0 ? samples[0].elapsedMs : 0;
  const lastElapsed = samples.length > 0 ? samples[samples.length - 1].elapsedMs : 0;
  const observedSpanSec = samples.length > 1 ? Math.max(0, (lastElapsed - firstElapsed) / 1000) : 0;
  const runStatus = meta.stopSignal
    ? `stopped early by ${meta.stopSignal}`
    : meta.fatalError
      ? `stopped by fatal error: ${meta.fatalError}`
      : 'completed target duration';

  lines.push('# OrderBlock soak monitor summary', '');
  lines.push(`- Source: \`${opts.base}\``);
  lines.push(`- Generated: \`${new Date().toISOString()}\``);
  lines.push(`- Run status: ${runStatus}`);
  lines.push(`- Target: duration ${fmtNum(opts.durationSec, 1)} s, interval ${fmtNum(opts.intervalSec, 1)} s, snapshot every ${opts.snapshotEverySec > 0 ? `${fmtNum(opts.snapshotEverySec, 1)} s` : 'disabled'}`);
  lines.push(`- Timeouts: /health and /ready ${fmtNum(opts.timeoutMs, 0)} ms; snapshot ${fmtNum(opts.snapshotTimeoutMs, 0)} ms`);
  lines.push(`- Observed samples: ${samples.length}; first-to-last sample span ${fmtNum(observedSpanSec, 1)} s (${fmtNum(observedSpanSec / 60, 2)} min); wall time ${fmtNum(meta.wallMs / 1000, 1)} s`);
  lines.push(`- Raw samples: \`${opts.samplesPath}\``);
  if (firstHealth) {
    lines.push(`- Service observed: \`${firstHealth.health.service ?? 'unknown'}\`, cluster \`${firstHealth.health.cluster ?? 'unknown'}\`, commitment \`${firstHealth.health.commitment ?? 'unknown'}\`; uptime ${fmt(firstHealth.health.uptimeSecs, 'int')} -> ${fmt(lastHealth.health.uptimeSecs, 'int')} s`);
  }
  if (meta.skippedCycles > 0) lines.push(`- Monitor skipped ${meta.skippedCycles} scheduled cycle(s) after request overruns`);
  if (meta.runtimeErrors.length > 0) {
    lines.push(`- Monitor runtime errors: ${meta.runtimeErrors.length} (${sanitizeText(meta.runtimeErrors.slice(0, 3).join('; '), 240)})`);
  }
  if (meta.fatalError) lines.push(`- Fatal error: ${sanitizeText(meta.fatalError, 240)}`);

  lines.push('', '## Availability and errors', '');
  if (samples.length === 0) {
    lines.push('No samples were collected. Check the source URL, run status, and monitor errors above.');
  } else {
    lines.push('| Surface | Attempts | OK / valid | Errors | HTTP statuses |', '|---|---:|---:|---:|---|');
    for (const [surface, label] of surfaces) {
      const attempted = samples.filter((sample) => {
        const result = sample[surface];
        return Boolean(result) && result.attempted !== false;
      });
      const ok = attempted.filter((sample) => sample[surface].ok === true).length;
      lines.push(`| \`${label}\` | ${attempted.length} | ${ok} | ${attempted.length - ok} | ${formatHttpStatuses(samples, surface)} |`);
    }
    const errorCounts = new Map();
    for (const [surface] of surfaces) {
      for (const sample of samples) {
        const result = sample[surface];
        if (result?.attempted === false || result?.ok === true || !result) continue;
        const kind = result.errorKind || 'unknown';
        errorCounts.set(kind, (errorCounts.get(kind) || 0) + 1);
      }
    }
    lines.push('');
    lines.push(`- Error kinds across surfaces: ${countsToString(errorCounts)}.`);
    const firstErrors = [];
    for (const [surface, label] of surfaces) {
      const failed = samples.find((sample) => {
        const result = sample[surface];
        return result && result.attempted !== false && result.ok !== true;
      });
      if (failed) firstErrors.push(`\`${label}\` ${failed[surface].error || failed[surface].errorKind || 'unknown error'}`);
    }
    if (firstErrors.length > 0) lines.push(`- First error per failing surface: ${firstErrors.join('; ')}.`);
    if (snapshotAttempts.length > 0) {
      lines.push(`- Snapshot success rate: ${snapshotValid.length}/${snapshotAttempts.length} (${fmtPct((snapshotValid.length / snapshotAttempts.length) * 100)}).`);
    } else {
      lines.push('- Snapshot success rate: no snapshot attempts.');
    }
  }

  lines.push('', '## Readiness', '');
  if (samples.length === 0) {
    lines.push('n/a');
  } else {
    const readyBodyCounts = countValues(readyValid.map((sample) => sample.ready.ready));
    const readyReasons = reasonCounts(readyValid, (sample) => sample.ready.reasons);
    const healthReadyCounts = countValues(healthValid.map((sample) => sample.health.readiness?.ready));
    const healthReasons = reasonCounts(healthValid, (sample) => sample.health.readiness?.reasons);
    const wsCounts = countValues(healthValid.map((sample) => sample.health.ingest?.wsConnected));
    const coverageCounts = countValues(healthValid.map((sample) => sample.health.ingest?.coverageStatus));
    const backfillCounts = countValues(healthValid.map((sample) => sample.health.ingest?.backfillComplete));
    lines.push(`- \`/ready\` body (${readyValid.length} valid sample(s)): ready ${countsToString(readyBodyCounts)}; reasons: ${countsToString(readyReasons, 'count')}.`);
    lines.push(`- \`/health.readiness\` (${healthValid.length} valid sample(s)): ready ${countsToString(healthReadyCounts)}; reasons: ${countsToString(healthReasons, 'count')}.`);
    lines.push(`- WebSocket connected: ${countsToString(wsCounts)}. Coverage status: ${countsToString(coverageCounts)}. Backfill complete: ${countsToString(backfillCounts)}.`);
    lines.push('', 'Readiness timeline shows the first sample, each change in readiness/WebSocket/coverage state, and the last sample.', '');
    lines.push('| Elapsed | UTC | `/ready` result | `/ready` reasons | `/health` readiness | WebSocket | Coverage | Unresolved | Block age |', '|---:|---|---|---|---|---|---|---:|---:|');
    const readyResult = (sample) => {
      const result = sample.ready;
      if (!result?.attempted) return 'not attempted';
      if (result.ok) return `${result.httpStatus} ready=${result.ready}`;
      return `${result.httpStatus ?? 'no HTTP'} invalid (${result.errorKind || 'error'})`;
    };
    const timelineKey = (sample) => {
      const ready = sample.ready;
      const health = sample.health;
      return JSON.stringify([
        ready?.attempted,
        ready?.httpStatus,
        ready?.ok,
        ready?.ready,
        ready?.reasons,
        ready?.errorKind,
        health?.ok,
        health?.httpStatus,
        health?.errorKind,
        health?.readiness?.ready,
        health?.readiness?.reasons,
        health?.ingest?.wsConnected,
        health?.ingest?.coverageStatus,
      ]);
    };
    const timelineRows = [];
    let previousKey = null;
    samples.forEach((sample, index) => {
      const key = timelineKey(sample);
      if (index === 0 || key !== previousKey) {
        if (timelineRows.length === 0 || timelineRows[timelineRows.length - 1].sample !== sample) {
          timelineRows.push({ sample, key });
        }
      }
      previousKey = key;
    });
    const lastSample = samples[samples.length - 1];
    if (timelineRows[timelineRows.length - 1]?.sample !== lastSample) {
      timelineRows.push({ sample: lastSample, key: timelineKey(lastSample) });
    }
    for (const { sample } of timelineRows) {
      const ready = sample.ready;
      const health = sample.health;
      const readyReasonsText = ready?.ok
        ? (ready.reasons?.length ? ready.reasons.join(', ') : 'none')
        : '-';
      const healthReadinessText = health?.ok
        ? `ready=${health.readiness?.ready} [${health.readiness?.reasons?.length ? health.readiness.reasons.join(', ') : 'none'}]`
        : `invalid (${health?.errorKind || 'error'})`;
      const utcTime = typeof sample.startedAt === 'string' ? sample.startedAt.slice(11, 19) : 'n/a';
      lines.push(`| ${fmtNum(sample.elapsedMs / 1000, 1)} s | ${utcTime} | ${readyResult(sample)} | ${readyReasonsText} | ${healthReadinessText} | ${health?.ok ? health.ingest?.wsConnected : '-'} | ${health?.ok ? health.ingest?.coverageStatus : '-'} | ${sample.derived?.unresolvedSlots ?? '-'} | ${fmt(sample.derived?.blockAgeSecs, 'seconds')} |`);
    }
  }

  const healthSpecs = [
    ['Uptime', (s) => s.health.uptimeSecs, 'seconds', false],
    ['Coverage span (derived: lastCoveredBlockTime - coverageStartTime)', (s) => s.derived.coverageSpanSecs, 'seconds', false],
    ['Swaps retained', (s) => s.health.ingest.swapsRetained, 'int', false],
    ['Block age', (s) => s.derived.blockAgeSecs, 'seconds', false],
    ['Queue age', (s) => s.health.ingest.queueAgeMs, 'ms', false],
    ['Pending signatures', (s) => s.health.ingest.pendingCount, 'int', false],
    ['Unresolved slots', (s) => s.derived.unresolvedSlots, 'int', false],
    ['RPC requests (`providers`, cumulative)', (s) => s.health.providers.rpcRequests, 'int', true],
    ['RPC failures (`providers`, cumulative)', (s) => s.health.providers.rpcFailures, 'int', true],
    ['RPC throttles (`providers`, cumulative)', (s) => s.health.providers.rpcThrottles, 'int', true],
    ['RPC daily requests (`providers`, cumulative)', (s) => s.health.providers.rpcDailyRequests, 'int', true],
    ['CoinGecko requests (cumulative)', (s) => s.health.providers.coingeckoRequests, 'int', true],
    ['CoinGecko failures (cumulative)', (s) => s.health.providers.coingeckoFailures, 'int', true],
    ['Slots fetched', (s) => s.health.metrics.slotsFetched, 'int', true],
    ['Slots retried', (s) => s.health.metrics.slotsRetried, 'int', true],
    ['Slots abandoned', (s) => s.health.metrics.slotsAbandoned, 'int', true],
    ['Decoder unknown variants (derived sum)', (s) => s.derived.decoderUnknownVariantsTotal, 'int', true],
    ['Decoder unknown share (derived)', (s) => s.derived.decoderUnknownSharePct, 'pct', false],
  ];
  const resetSeries = [];
  lines.push('', '## Health and ingest metrics', '');
  lines.push('Backend-reported values except rows marked derived. Δ is last minus first sample value.');
  lines.push('', '| Metric | First | Last | Δ (last - first) | Min | Median | Max |', '|---|---:|---:|---:|---:|---:|---:|');
  for (const [label, accessor, format, cumulative] of healthSpecs) {
    const points = getPoints(samples, accessor);
    const stats = seriesStats(points);
    lines.push(metricRow(label, stats, format));
    if (cumulative) {
      const movement = counterMovement(points);
      if (movement.resetCount > 0) resetSeries.push(`${label} (${movement.resetCount})`);
    }
  }

  const rpcRequests = counterMovement(getPoints(samples, (s) => s.health.providers.rpcRequests));
  const rpcFailures = counterMovement(getPoints(samples, (s) => s.health.providers.rpcFailures));
  const rpcThrottles = counterMovement(getPoints(samples, (s) => s.health.providers.rpcThrottles));
  const cgRequests = counterMovement(getPoints(samples, (s) => s.health.providers.coingeckoRequests));
  const cgFailures = counterMovement(getPoints(samples, (s) => s.health.providers.coingeckoFailures));
  const dailyPoints = getPoints(samples, (s) => s.health.providers.rpcDailyRequests);
  const dailyStats = seriesStats(dailyPoints);
  const dailyBudget = lastHealth?.health.providers.rpcDailyBudget ?? null;
  const rpcRate = observedSpanSec > 0 ? rpcRequests.increase / observedSpanSec : null;
  const cgRate = observedSpanSec > 0 ? cgRequests.increase / observedSpanSec : null;
  const rpcThrottleRate = rpcRequests.increase > 0 ? (rpcThrottles.increase / rpcRequests.increase) * 100 : null;
  const rpcFailureRate = rpcRequests.increase > 0 ? (rpcFailures.increase / rpcRequests.increase) * 100 : null;
  const cgFailureRate = cgRequests.increase > 0 ? (cgFailures.increase / cgRequests.increase) * 100 : null;

  lines.push('', '## Provider budgets and rates', '');
  lines.push('Rates below are derived from counter movements between consecutive valid `/health` samples, divided by observed elapsed span.');
  lines.push('');
  lines.push(`- RPC request rate: ${fmtRate(rpcRate, 'req/s')} from +${fmtNum(rpcRequests.increase)} request(s) over ${fmtNum(observedSpanSec, 1)} s.`);
  lines.push(`- RPC throttle rate: ${fmtPct(rpcThrottleRate)} (+${fmtNum(rpcThrottles.increase)} throttles / +${fmtNum(rpcRequests.increase)} requests).`);
  lines.push(`- RPC failure rate: ${fmtPct(rpcFailureRate)} (+${fmtNum(rpcFailures.increase)} failures / +${fmtNum(rpcRequests.increase)} requests).`);
  lines.push(`- CoinGecko request rate: ${fmtRate(cgRate, 'req/s')} from +${fmtNum(cgRequests.increase)} request(s); failure rate: ${fmtPct(cgFailureRate)} (+${fmtNum(cgFailures.increase)} / +${fmtNum(cgRequests.increase)}).`);
  if (dailyStats) {
    let dailyLine = `- Daily RPC requests (backend-reported counter): ${fmtNum(dailyStats.first)} -> ${fmtNum(dailyStats.last)} (${fmt(dailyStats.delta, 'int', { delta: true })}).`;
    if (dailyBudget !== null) {
      const usedPct = (dailyStats.last / dailyBudget) * 100;
      const remaining = dailyBudget - dailyStats.last;
      dailyLine += ` Budget: ${fmtNum(dailyBudget)}; used at last sample: ${fmtPct(usedPct)}; remaining: ${fmtNum(remaining)}.`;
      if (rpcRate !== null && rpcRate > 0) {
        const projectedDay = rpcRate * 86400;
        dailyLine += ` At the observed RPC rate (derived projection, not a measurement): ${fmtNum(projectedDay)} requests/24 h (${fmtPct((projectedDay / dailyBudget) * 100, 1)} of budget).`;
        if (remaining > 0) dailyLine += ` Remaining budget headroom equals ${fmtNum(remaining / rpcRate / 3600, 2)} hour(s) at that rate.`;
        else dailyLine += ' The backend-reported daily counter is at or above budget.';
      }
    } else {
      dailyLine += ' Daily budget: not reported (`rpcDailyBudget` is null).';
    }
    lines.push(dailyLine);
  } else {
    lines.push('- Daily RPC requests: n/a (no valid `/health` sample reported the counter).');
  }

  const endpoints = endpointSummaries(healthValid);
  lines.push('', '## RPC endpoints and cooldowns', '');
  if (endpoints.length === 0) {
    lines.push('No per-endpoint telemetry was available in valid `/health` samples.');
  } else {
    lines.push(`Cooldown entries count false -> true transitions between consecutive valid \`/health\` samples. Sampling every ${fmtNum(opts.intervalSec, 1)} s can miss shorter cooldowns.`);
    lines.push('', '| Endpoint | Requests (first -> last, Δ) | Throttles (first -> last, Δ) | Failures (first -> last, Δ) | Throttle rate | Failure rate | Cooldown samples | Cooldown entries |', '|---|---:|---:|---:|---:|---:|---:|---:|');
    const totalEntries = endpoints.reduce((sum, ep) => sum + ep.cooldownEntries, 0);
    const inCooldown = endpoints.filter((ep) => ep.cooldownSamples > 0).map((ep) => ep.label);
    for (const ep of endpoints) {
      const throttleRate = ep.requestStats && ep.requestStats.delta > 0
        ? (ep.throttleStats.delta / ep.requestStats.delta) * 100
        : null;
      const failureRate = ep.requestStats && ep.requestStats.delta > 0
        ? (ep.failureStats.delta / ep.requestStats.delta) * 100
        : null;
      lines.push(`| ${ep.label} | ${firstLastDelta(ep.requestStats, 'int')} | ${firstLastDelta(ep.throttleStats, 'int')} | ${firstLastDelta(ep.failureStats, 'int')} | ${fmtPct(throttleRate)} | ${fmtPct(failureRate)} | ${ep.cooldownSamples} | ${ep.cooldownEntries} |`);
    }
    const cooldownSamples = healthValid.filter((sample) => (sample.derived?.cooldownEndpointCount ?? 0) > 0).length;
    lines.push('');
    lines.push(`- Observed cooldown entries (false -> true transitions): ${totalEntries}. Endpoints ever observed in cooldown: ${inCooldown.length > 0 ? inCooldown.join(', ') : 'none'}. Valid health samples with at least one endpoint in cooldown: ${cooldownSamples}/${healthValid.length}.`);
    const startedCooling = endpoints.filter((ep) => ep.startedInCooldown).map((ep) => ep.label);
    if (startedCooling.length > 0) lines.push(`- Already in cooldown at the first valid sample (not counted as a transition): ${startedCooling.join(', ')}.`);
  }

  const snapshotSpecs = [
    ['TTFB until response headers', (s) => s.snapshot.ttfbMs, 'ms'],
    ['Total request time', (s) => s.snapshot.totalMs, 'ms'],
    ['Payload bytes (decoded body)', (s) => s.snapshot.bodyBytes, 'bytes'],
    ['pricedFraction (0-1)', (s) => s.snapshot.pricedFraction, 'fraction'],
    ['Venue volume (USD)', (s) => s.snapshot.venueVolumeUsd, 'usd'],
    ['Swaps (`totalExecutions`)', (s) => s.snapshot.totalExecutions, 'int'],
    ['Unique signatures', (s) => s.snapshot.uniqueSignatures, 'int'],
    ['Rows', (s) => s.snapshot.rows, 'int'],
    ['Tape items', (s) => s.snapshot.tape, 'int'],
  ];
  lines.push('', '## Snapshot metrics', '');
  if (snapshotValid.length === 0) {
    lines.push(snapshotAttempts.length > 0 ? 'No successful snapshot responses; no payload metrics to summarize.' : 'No snapshot attempts were made.');
  } else {
    lines.push(`Values cover ${snapshotValid.length} successful snapshot attempt(s) to all-market 5m gainers. Δ is last minus first successful value.`);
    lines.push('', '| Metric | First | Last | Δ (last - first) | Min | Median | Max |', '|---|---:|---:|---:|---:|---:|---:|');
    for (const [label, accessor, format] of snapshotSpecs) {
      lines.push(metricRow(label, seriesStats(getPoints(samples, accessor)), format));
    }
    const firstSnap = snapshotValid[0].snapshot;
    const lastSnap = snapshotValid[snapshotValid.length - 1].snapshot;
    if (firstSnap.completeness !== undefined || lastSnap.completeness !== undefined) {
      lines.push('');
      lines.push(`- Snapshot completeness: ${firstSnap.completeness ?? 'n/a'} -> ${lastSnap.completeness ?? 'n/a'}; sequence: ${firstSnap.seq ?? 'n/a'} -> ${lastSnap.seq ?? 'n/a'}.`);
    }
  }

  lines.push('', '## Decoder capture unknown variants', '');
  const decoderUnknownPoints = getPoints(samples, (s) => s.derived.decoderUnknownVariantsTotal);
  const decoderDecodedPoints = getPoints(samples, (s) => s.derived.decoderDecodedSwapsTotal);
  const decoderUnknownStats = seriesStats(decoderUnknownPoints);
  const decoderDecodedStats = seriesStats(decoderDecodedPoints);
  const decoderShare = lastHealth?.derived?.decoderUnknownSharePct ?? null;
  const topUnknown = lastHealth?.derived?.topUnknownVenues ?? [];
  if (!lastHealth || !Array.isArray(lastHealth.health.metrics.venueDecoderCapture)) {
    lines.push('No `venueDecoderCapture` telemetry was available in valid `/health` samples.');
  } else {
    lines.push('Aggregate counts and share are derived from backend `venueDecoderCapture` entries. Leading venues are ranked by `unknownVariants` in the last valid `/health` sample.');
    lines.push('');
    lines.push(`- Aggregate (derived): decoded swaps ${firstLastDelta(decoderDecodedStats, 'int')}; unknown variants ${firstLastDelta(decoderUnknownStats, 'int')}; unknown share at last sample ${fmt(decoderShare, 'pct')}.`);
    if (topUnknown.length === 0) {
      lines.push('- No unknown variants were reported in the last valid sample.');
    } else {
      lines.push('', '| Venue | Unknown variants (first -> last, Δ) | Decoded swaps (first -> last, Δ) | decodedVsUnknownRatio (last) |', '|---|---:|---:|---:|');
      for (const venue of topUnknown) {
        const name = venue.venue;
        const unknownStats = seriesStats(getPoints(healthValid, (sample) => {
          const entries = sample.health.metrics.venueDecoderCapture;
          if (!Array.isArray(entries)) return null;
          return entries.find((entry) => entry.venue === name)?.unknownVariants ?? null;
        }));
        const decodedStats = seriesStats(getPoints(healthValid, (sample) => {
          const entries = sample.health.metrics.venueDecoderCapture;
          if (!Array.isArray(entries)) return null;
          return entries.find((entry) => entry.venue === name)?.decodedSwaps ?? null;
        }));
        lines.push(`| ${name} | ${firstLastDelta(unknownStats, 'int')} | ${firstLastDelta(decodedStats, 'int')} | ${fmt(venue.decodedVsUnknownRatio, 'fraction')} |`);
      }
    }
  }

  lines.push('', '## Notes and caveats', '');
  lines.push('- Derived metrics in this summary: coverage span, fallback-resolved block age and unresolved slots, counter rates, throttle/failure rates, endpoint cooldown transition counts, decoder aggregate totals/share, and budget projections. Raw samples mark computed fields under `derived`.');
  lines.push(`- Cooldown entries require an observed false -> true transition between valid \`/health\` samples; transitions shorter than the ${fmtNum(opts.intervalSec, 1)} s interval can be missed.`);
  lines.push('- Snapshot TTFB ends when fetch receives response headers. Payload bytes are decoded UTF-8 body bytes, not compressed wire bytes.');
  lines.push('- Daily RPC requests and budget are backend-reported. Projections assume the observed rate continues and ignore UTC-day rollovers, process restarts, and provider plan changes.');
  lines.push('- The monitor does not read environment variables, send credentials, or write response bodies. Error strings are sanitized and HTML failures contribute only status, content type, and `<title>`.');
  if (resetSeries.length > 0) {
    lines.push(`- Counter resets/decreases were observed between consecutive samples in: ${resetSeries.join('; ')}. Table Δ values remain last minus first; rate calculations use positive interval increases.`);
  }
  if (meta.runtimeErrors.length > 200) {
    lines.push(`- Many runtime errors occurred (${meta.runtimeErrors.length}); inspect the monitor output.`);
  }
  return `${lines.join('\n')}\n`;
}

function logProgress(sample) {
  const t = `${(sample.elapsedMs / 1000).toFixed(1)}s`;
  const healthText = sample.health?.ok
    ? `${sample.health.httpStatus} ok`
    : `${sample.health?.httpStatus ?? 'ERR'} ${sample.health?.errorKind || 'error'}`;
  const readyText = sample.ready?.ok
    ? `${sample.ready.httpStatus} ready=${sample.ready.ready}`
    : `${sample.ready?.httpStatus ?? 'ERR'} ${sample.ready?.errorKind || 'error'}`;
  let snapshotText = 'skipped';
  if (sample.snapshot?.attempted) {
    snapshotText = sample.snapshot.ok
      ? `${sample.snapshot.httpStatus} rows=${sample.snapshot.rows} tape=${sample.snapshot.tape} ${fmtNum(sample.snapshot.totalMs, 0)}ms`
      : `${sample.snapshot.httpStatus ?? 'ERR'} ${sample.snapshot.errorKind || 'error'}`;
  }
  console.log(`[soak] t=${t} sample=${sample.sample} health=${healthText} ready=${readyText} snapshot=${snapshotText}`);
}

function writeFlushed(filePath, content) {
  const fd = fs.openSync(filePath, 'w');
  try {
    fs.writeSync(fd, content);
    fs.fsyncSync(fd);
  } finally {
    fs.closeSync(fd);
  }
}

async function run() {
  let parsed;
  try {
    parsed = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`soak-monitor: ${error.message}\n\n${USAGE}`);
    process.exitCode = 2;
    return;
  }
  if (parsed.help) {
    process.stdout.write(USAGE);
    return;
  }
  const { opts } = parsed;

  for (const signal of ['SIGINT', 'SIGTERM']) {
    process.on(signal, () => {
      if (stopSignal) return;
      stopSignal = signal;
      SHUTDOWN.abort();
      console.error(`[soak] received ${signal}; stopping and flushing outputs`);
    });
  }

  fs.mkdirSync(path.dirname(opts.outPrefix), { recursive: true });
  let samplesFd = fs.openSync(opts.samplesPath, 'w');
  const meta = { stopSignal: null, fatalError: null, skippedCycles: 0, runtimeErrors: [], wallMs: 0 };
  const samples = [];
  const runStartMono = performance.now();
  const runStartWallMs = Date.now();
  const intervalMs = opts.intervalSec * 1000;
  const durationMs = opts.durationSec * 1000;
  const snapshotIntervalMs = opts.snapshotEverySec * 1000;

  console.log(`[soak] polling ${opts.base} for ${fmtNum(opts.durationSec, 1)}s every ${fmtNum(opts.intervalSec, 1)}s; snapshots every ${opts.snapshotEverySec > 0 ? `${fmtNum(opts.snapshotEverySec, 1)}s` : 'disabled'}; raw=${opts.samplesPath}`);

  let nextSnapshotDue = runStartMono;
  let cycle = 0;
  try {
    while (!stopSignal) {
      const due = runStartMono + cycle * intervalMs;
      if (due - runStartMono > durationMs + 0.5) break;
      const now = performance.now();
      if (now > due + intervalMs) {
        const skipTo = Math.max(cycle + 1, Math.ceil((now - runStartMono - 0.5) / intervalMs));
        meta.skippedCycles += skipTo - cycle;
        cycle = skipTo;
        continue;
      }
      const wait = due - now;
      if (wait > 0) await sleep(wait);
      if (stopSignal) break;

      const cycleStartMono = performance.now();
      const startedAt = new Date().toISOString();
      const elapsedMs = cycleStartMono - runStartMono;
      let takeSnapshot = false;
      if (snapshotIntervalMs > 0 && due >= nextSnapshotDue - 1) {
        takeSnapshot = true;
        while (nextSnapshotDue <= due + 1) nextSnapshotDue += snapshotIntervalMs;
      }

      let health;
      let ready;
      let snapshot;
      try {
        health = await pollHealth(opts.endpoints.health, opts.timeoutMs);
        if (stopSignal) break;
        ready = await pollReady(opts.endpoints.ready, opts.timeoutMs);
        if (stopSignal) break;
        if (takeSnapshot) {
          snapshot = await pollSnapshot(opts.endpoints.snapshot, opts.snapshotTimeoutMs);
          if (stopSignal) break;
        } else {
          snapshot = { attempted: false };
        }
        const sample = buildSample(samples.length, startedAt, elapsedMs, health, ready, snapshot);
        fs.writeSync(samplesFd, `${JSON.stringify(sample)}\n`);
        fs.fsyncSync(samplesFd);
        samples.push(sample);
        logProgress(sample);
      } catch (error) {
        const message = sanitizeText(`${error?.name || 'Error'}: ${error?.message || error}`, 200);
        meta.runtimeErrors.push(message);
        console.error(`[soak] cycle error at ${fmtNum(elapsedMs / 1000, 1)}s: ${message}`);
      }
      cycle += 1;
    }
  } catch (error) {
    meta.fatalError = sanitizeText(`${error?.name || 'Error'}: ${error?.message || error}`, 240);
    console.error(`[soak] fatal error: ${meta.fatalError}`);
    process.exitCode = 1;
  } finally {
    meta.stopSignal = stopSignal;
    meta.wallMs = performance.now() - runStartMono;
    try {
      fs.fsyncSync(samplesFd);
    } catch {
      // The descriptor may already be invalid only if the filesystem failed earlier.
    }
    try {
      fs.closeSync(samplesFd);
    } catch {
      // Preserve the original failure path.
    }
    samplesFd = null;
    try {
      const summary = buildSummary(samples, opts, meta);
      writeFlushed(opts.summaryPath, summary);
      console.error(`[soak] run ${meta.stopSignal ? `stopped by ${meta.stopSignal}` : meta.fatalError ? 'failed' : 'completed'}: ${samples.length} sample(s), wall ${fmtNum(meta.wallMs / 1000, 1)}s, started ${new Date(runStartWallMs).toISOString()}`);
      console.error(`[soak] raw samples: ${opts.samplesPath}`);
      console.error(`[soak] summary: ${opts.summaryPath}`);
    } catch (error) {
      const message = sanitizeText(`${error?.name || 'Error'}: ${error?.message || error}`, 240);
      console.error(`[soak] failed to write summary: ${message}`);
      process.exitCode = 1;
    }
  }
}

await run();
