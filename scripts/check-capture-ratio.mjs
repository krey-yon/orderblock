#!/usr/bin/env node
import { existsSync } from "node:fs";
import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const DEFAULT_ENV_FILE = fileURLToPath(new URL("../backend/.env", import.meta.url));
const SAMPLE_LIMIT = 20;
const DEFAULT_OPTIONS = {
  db: null,
  backendUrl: null,
  pools: [],
  tokens: [],
  mints: [],
  from: null,
  to: null,
  window: "5m",
  fromSlot: null,
  toSlot: null,
  maxPages: 10,
  maxPoolsPerToken: 3,
  envFile: null,
  format: "md",
  out: null,
  timeoutMs: 25000,
  help: false,
};

export class UsageError extends Error {}

export function parseCliArgs(argv) {
  const options = {
    ...DEFAULT_OPTIONS,
    pools: [],
    tokens: [],
    mints: [],
  };
  const valueFlags = new Map([
    ["--db", "db"],
    ["--backend-url", "backendUrl"],
    ["--from", "from"],
    ["--to", "to"],
    ["--window", "window"],
    ["--from-slot", "fromSlot"],
    ["--to-slot", "toSlot"],
    ["--max-pages", "maxPages"],
    ["--max-pools-per-token", "maxPoolsPerToken"],
    ["--dotenv", "envFile"],
    ["--format", "format"],
    ["--out", "out"],
    ["--timeout-ms", "timeoutMs"],
  ]);
  const listFlags = new Map([
    ["--pool", "pools"],
    ["--token", "tokens"],
    ["--mint", "mints"],
  ]);

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--help" || arg === "-h") {
      options.help = true;
      continue;
    }
    if (arg === "--json") {
      options.format = "json";
      continue;
    }
    if (arg === "--markdown") {
      options.format = "md";
      continue;
    }
    if (!arg.startsWith("--")) {
      throw new UsageError(`unexpected argument: ${arg}`);
    }

    const equals = arg.indexOf("=");
    const flag = equals === -1 ? arg : arg.slice(0, equals);
    const inlineValue = equals === -1 ? null : arg.slice(equals + 1);

    if (valueFlags.has(flag) || listFlags.has(flag)) {
      let value = inlineValue;
      if (value === null) {
        i += 1;
        if (i >= argv.length) {
          throw new UsageError(`missing value for ${flag}`);
        }
        value = argv[i];
      }
      if (typeof value !== "string" || value.length === 0) {
        throw new UsageError(`empty value for ${flag}`);
      }
      if (listFlags.has(flag)) {
        options[listFlags.get(flag)].push(value);
      } else {
        options[valueFlags.get(flag)] = value;
      }
      continue;
    }

    throw new UsageError(`unknown option: ${flag}`);
  }

  return options;
}

export function parseDurationSeconds(value) {
  const text = String(value).trim();
  const match = /^(\d+)([smh])?$/.exec(text);
  if (!match) {
    throw new UsageError(`invalid --window value "${value}" (use seconds or values like 30s, 5m, 1h)`);
  }
  const amount = Number.parseInt(match[1], 10);
  const unit = match[2] ?? "s";
  const multiplier = unit === "h" ? 3600 : unit === "m" ? 60 : 1;
  const seconds = amount * multiplier;
  if (!Number.isSafeInteger(seconds) || seconds <= 0) {
    throw new UsageError(`--window must be a positive duration, got "${value}"`);
  }
  return seconds;
}

export function parseTimestamp(value, flagName = "timestamp") {
  const text = String(value).trim();
  if (/^\d+$/.test(text)) {
    const seconds = Number.parseInt(text, 10);
    if (!Number.isSafeInteger(seconds)) {
      throw new UsageError(`invalid ${flagName} value "${value}"`);
    }
    return seconds;
  }
  const millis = Date.parse(text);
  if (!Number.isFinite(millis)) {
    throw new UsageError(`invalid ${flagName} value "${value}" (use unix seconds or ISO-8601)`);
  }
  return Math.floor(millis / 1000);
}

function parseIntegerFlag(value, flagName, { min, max, fallback }) {
  if (value === null || value === undefined) return fallback;
  const text = String(value).trim();
  if (!/^\d+$/.test(text)) {
    throw new UsageError(`${flagName} must be an integer, got "${value}"`);
  }
  const parsed = Number.parseInt(text, 10);
  if (!Number.isSafeInteger(parsed) || parsed < min || parsed > max) {
    throw new UsageError(`${flagName} must be between ${min} and ${max}, got "${value}"`);
  }
  return parsed;
}

export function resolveTimeBounds(options, durationSeconds, nowSec) {
  const fromRaw = options.from ?? null;
  const toRaw = options.to ?? null;
  let fromSec;
  let toSec;

  if (fromRaw !== null && toRaw !== null) {
    fromSec = parseTimestamp(fromRaw, "--from");
    toSec = parseTimestamp(toRaw, "--to");
  } else if (fromRaw !== null) {
    fromSec = parseTimestamp(fromRaw, "--from");
    toSec = nowSec;
  } else if (toRaw !== null) {
    toSec = parseTimestamp(toRaw, "--to");
    fromSec = toSec - durationSeconds;
  } else {
    toSec = nowSec;
    fromSec = toSec - durationSeconds;
  }

  if (fromSec > toSec) {
    throw new UsageError(`sample window start (${fromSec}) is after end (${toSec})`);
  }
  if (toSec - fromSec > 7 * 24 * 3600) {
    throw new UsageError("sample window is longer than 7 days; use a smaller --window/--from/--to range");
  }
  return { fromSec, toSec, windowSeconds: toSec - fromSec };
}

export function parseEnvFileText(text) {
  const vars = {};
  for (const rawLine of String(text).split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const assignment = line.startsWith("export ") ? line.slice(7).trim() : line;
    const eq = assignment.indexOf("=");
    if (eq <= 0) continue;
    const key = assignment.slice(0, eq).trim();
    if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(key)) continue;
    let value = assignment.slice(eq + 1).trim();
    if (
      value.length >= 2 &&
      ((value.startsWith('"') && value.endsWith('"')) ||
        (value.startsWith("'") && value.endsWith("'")))
    ) {
      value = value.slice(1, -1);
    }
    vars[key] = value;
  }
  return vars;
}

export function resolveCoinGeckoConfig({ env = process.env, fileVars = {} }) {
  const pick = (key) => {
    const fromEnv = env[key];
    if (fromEnv !== undefined && fromEnv !== "") return fromEnv;
    const fromFile = fileVars[key];
    return fromFile !== undefined && fromFile !== "" ? fromFile : "";
  };

  const rawPlan = pick("COINGECKO_PLAN").trim().toLowerCase();
  const plan = rawPlan === "" ? "pro" : rawPlan;
  if (plan !== "pro" && plan !== "demo") {
    throw new UsageError("COINGECKO_PLAN must be pro or demo");
  }

  const defaultBase =
    plan === "demo"
      ? "https://api.coingecko.com/api/v3"
      : "https://pro-api.coingecko.com/api/v3";
  const baseUrl = (pick("COINGECKO_BASE_URL").trim() || defaultBase).replace(/\/+$/, "");
  let parsedBase;
  try {
    parsedBase = new URL(baseUrl);
  } catch {
    throw new UsageError("COINGECKO_BASE_URL is not a valid URL");
  }
  if (parsedBase.protocol !== "http:" && parsedBase.protocol !== "https:") {
    throw new UsageError("COINGECKO_BASE_URL must use http or https");
  }

  const apiKey = pick("COINGECKO_API_KEY").trim();
  if (!apiKey) {
    throw new UsageError(
      "COINGECKO_API_KEY is missing; set it in the environment or provide backend/.env (or --dotenv)",
    );
  }

  const headerName = plan === "demo" ? "x-cg-demo-api-key" : "x-cg-pro-api-key";
  return { plan, baseUrl, apiKey, headerName };
}

export function describeExternalSource(config) {
  const parsed = new URL(config.baseUrl);
  return {
    provider: "coingecko-onchain",
    plan: config.plan,
    host: parsed.host,
    basePath: parsed.pathname.replace(/\/+$/, "") || "/",
    keyConfigured: Boolean(config.apiKey),
  };
}

export function sanitizeText(value, secrets = []) {
  let text = String(value ?? "");
  for (const secret of secrets) {
    if (typeof secret === "string" && secret.length > 0) {
      text = text.split(secret).join("[REDACTED]");
    }
  }
  text = text
    .replace(/<style[\s\S]*?<\/style>/gi, " ")
    .replace(/<script[\s\S]*?<\/script>/gi, " ")
    .replace(/<[^>]+>/g, " ")
    .replace(/[\u0000-\u001f\u007f]+/g, " ")
    .replace(/\s+/g, " ")
    .trim();
  return text.length > 240 ? `${text.slice(0, 240)}...` : text;
}

async function requestJson(url, { headers = {}, fetchImpl = globalThis.fetch, timeoutMs = 25000, secrets = [], label = "request" } = {}) {
  let response;
  try {
    response = await fetchImpl(url, {
      method: "GET",
      headers: { accept: "application/json", ...headers },
      signal: AbortSignal.timeout(timeoutMs),
    });
  } catch (err) {
    const detail = sanitizeText(err?.message ?? String(err), secrets);
    throw new Error(`${label} failed: ${detail || "network error"}`);
  }

  let text;
  try {
    text = await response.text();
  } catch (err) {
    const detail = sanitizeText(err?.message ?? String(err), secrets);
    throw new Error(`${label} response read failed: ${detail || "read error"}`);
  }

  if (!response.ok) {
    const snippet = sanitizeText(text, secrets);
    throw new Error(`${label} HTTP ${response.status}${snippet ? `: ${snippet}` : ""}`);
  }

  try {
    return JSON.parse(text);
  } catch {
    const snippet = sanitizeText(text, secrets);
    throw new Error(`${label} returned invalid JSON${snippet ? `: ${snippet}` : ""}`);
  }
}

export function parseTokenPools(payload, { token, limit }) {
  const rows = Array.isArray(payload?.data) ? payload.data : [];
  const pools = [];
  const seen = new Set();
  for (const row of rows) {
    const attrs = row?.attributes ?? {};
    const address = typeof attrs.address === "string" ? attrs.address : null;
    if (!address || seen.has(address)) continue;
    seen.add(address);
    const dex = row?.relationships?.dex?.data?.id;
    const rawReserve = attrs.reserve_in_usd;
    const reserveUsd = rawReserve !== undefined && rawReserve !== null && Number.isFinite(Number(rawReserve))
      ? Number(rawReserve)
      : null;
    pools.push({
      address,
      dex: typeof dex === "string" ? dex : null,
      name: typeof attrs.name === "string" ? attrs.name : null,
      reserveUsd,
      discoveredForToken: token,
    });
    if (pools.length >= limit) break;
  }
  return pools;
}

export async function fetchCoinGeckoTokenPools({ token, limit, config, fetchImpl, timeoutMs }) {
  const url = `${config.baseUrl}/onchain/networks/solana/tokens/${encodeURIComponent(token)}/pools?page=1&sort=h24_volume_usd_desc`;
  const payload = await requestJson(url, {
    headers: { [config.headerName]: config.apiKey },
    fetchImpl,
    timeoutMs,
    secrets: [config.apiKey],
    label: `CoinGecko token pools for ${token}`,
  });
  return parseTokenPools(payload, { token, limit });
}

export function parseCoinGeckoTradesPage(payload, pool) {
  const rows = Array.isArray(payload?.data) ? payload.data : [];
  const trades = [];
  let skipped = 0;
  for (const row of rows) {
    const attrs = row?.attributes;
    if (!attrs || typeof attrs !== "object") {
      skipped += 1;
      continue;
    }
    const signature = typeof attrs.tx_hash === "string" ? attrs.tx_hash.trim() : "";
    const blockTimeMs = Date.parse(attrs.block_timestamp);
    const blockTime = Number.isFinite(blockTimeMs) ? Math.floor(blockTimeMs / 1000) : NaN;
    if (!signature || !Number.isFinite(blockTime)) {
      skipped += 1;
      continue;
    }
    const slotNumber = Number(attrs.block_number);
    const slot = Number.isSafeInteger(slotNumber) && slotNumber >= 0 ? slotNumber : null;
    const rawVolume = attrs.volume_in_usd;
    const volumeUsd = rawVolume !== undefined && rawVolume !== null && Number.isFinite(Number(rawVolume))
      ? Number(rawVolume)
      : null;
    trades.push({
      pool,
      signature,
      blockTime,
      slot,
      mintIn: typeof attrs.from_token_address === "string" ? attrs.from_token_address : null,
      mintOut: typeof attrs.to_token_address === "string" ? attrs.to_token_address : null,
      kind: typeof attrs.kind === "string" ? attrs.kind : null,
      volumeUsd,
      anomalous: attrs.is_anomalous === true,
    });
  }
  const nextCursor =
    typeof payload?.meta?.next_cursor === "string" && payload.meta.next_cursor.length > 0
      ? payload.meta.next_cursor
      : null;
  return { trades, nextCursor, skipped };
}

async function fetchCoinGeckoTradesPage({ pool, cursor, config, fetchImpl, timeoutMs }) {
  const params = new URLSearchParams({ trade_volume_in_usd_greater_than: "0" });
  if (cursor) params.set("cursor", cursor);
  const url = `${config.baseUrl}/onchain/networks/solana/pools/${encodeURIComponent(pool)}/trades?${params.toString()}`;
  const payload = await requestJson(url, {
    headers: { [config.headerName]: config.apiKey },
    fetchImpl,
    timeoutMs,
    secrets: [config.apiKey],
    label: `CoinGecko trades for pool ${pool}`,
  });
  return parseCoinGeckoTradesPage(payload, pool);
}

function matchesMintFilter(item, mintSet) {
  if (mintSet.size === 0) return true;
  return (item.mintIn != null && mintSet.has(item.mintIn)) || (item.mintOut != null && mintSet.has(item.mintOut));
}

function matchesBounds(item, { fromSec, toSec, fromSlot = null, toSlot = null }) {
  if (!Number.isFinite(item.blockTime)) return false;
  if (item.blockTime < fromSec || item.blockTime > toSec) return false;
  if (fromSlot !== null || toSlot !== null) {
    if (!Number.isFinite(item.slot)) return false;
    if (fromSlot !== null && item.slot < fromSlot) return false;
    if (toSlot !== null && item.slot > toSlot) return false;
  }
  return true;
}

export async function fetchExternalTrades({
  pools,
  fromSec,
  toSec,
  fromSlot = null,
  toSlot = null,
  mints = [],
  maxPages,
  config,
  fetchImpl,
  timeoutMs,
}) {
  const mintSet = new Set(mints);
  const trades = [];
  const perPool = [];
  let pagesFetched = 0;
  let tradesScanned = 0;
  let skippedRows = 0;

  for (const pool of pools) {
    let cursor = null;
    let pages = 0;
    let scanned = 0;
    let poolSkipped = 0;
    let truncated = false;
    let reachedWindowStart = false;
    let historyExhausted = false;

    while (true) {
      if (pages >= maxPages) {
        truncated = true;
        break;
      }
      const page = await fetchCoinGeckoTradesPage({
        pool,
        cursor,
        config,
        fetchImpl,
        timeoutMs,
      });
      pages += 1;
      pagesFetched += 1;
      scanned += page.trades.length;
      tradesScanned += page.trades.length;
      skippedRows += page.skipped;
      poolSkipped += page.skipped;

      for (const trade of page.trades) {
        if (
          matchesBounds(trade, { fromSec, toSec, fromSlot, toSlot }) &&
          matchesMintFilter(trade, mintSet)
        ) {
          trades.push(trade);
        }
      }

      if (page.trades.length > 0) {
        let oldestTime = Infinity;
        let oldestSlot = Infinity;
        for (const trade of page.trades) {
          if (trade.blockTime < oldestTime) oldestTime = trade.blockTime;
          if (Number.isFinite(trade.slot) && trade.slot < oldestSlot) oldestSlot = trade.slot;
        }
        const passedTime = oldestTime < fromSec;
        const passedSlot = fromSlot !== null && Number.isFinite(oldestSlot) && oldestSlot < fromSlot;
        if (passedTime || passedSlot) {
          reachedWindowStart = true;
          break;
        }
      } else if (!page.nextCursor) {
        historyExhausted = true;
        break;
      }

      if (!page.nextCursor) {
        historyExhausted = true;
        break;
      }
      cursor = page.nextCursor;
      if (pages >= maxPages) {
        truncated = true;
        break;
      }
    }

    perPool.push({
      pool,
      pages,
      tradesScanned: scanned,
      skippedRows: poolSkipped,
      truncated,
      reachedWindowStart,
      historyExhausted,
    });
  }

  return {
    trades,
    pagination: {
      maxPagesPerPool: maxPages,
      pagesFetched,
      tradesScanned,
      skippedRows,
      truncated: perPool.some((entry) => entry.truncated),
      reachedWindowStart: perPool.length > 0 && perPool.every((entry) => entry.reachedWindowStart),
      historyExhausted: perPool.some((entry) => entry.historyExhausted),
      perPool,
    },
  };
}

export async function loadLocalSwapsFromSqlite({
  dbPath,
  fromSec,
  toSec,
  fromSlot = null,
  toSlot = null,
  pools,
  mints = [],
}) {
  if (!existsSync(dbPath)) {
    throw new Error(`local SQLite database not found: ${dbPath}`);
  }

  let DatabaseSync;
  try {
    ({ DatabaseSync } = await import("node:sqlite"));
  } catch {
    throw new Error("this Node.js runtime does not provide node:sqlite (Node 22.5+ is required for --db)");
  }

  let db;
  try {
    db = new DatabaseSync(dbPath, { readOnly: true });
    db.exec("PRAGMA busy_timeout = 5000");
    const where = ["block_time >= ?", "block_time <= ?"];
    const params = [fromSec, toSec];
    if (fromSlot !== null) {
      where.push("slot >= ?");
      params.push(fromSlot);
    }
    if (toSlot !== null) {
      where.push("slot <= ?");
      params.push(toSlot);
    }
    if (pools.length > 0) {
      where.push(`pool_pubkey IN (${pools.map(() => "?").join(",")})`);
      params.push(...pools);
    }
    if (mints.length > 0) {
      const placeholders = mints.map(() => "?").join(",");
      where.push(`(mint_in IN (${placeholders}) OR mint_out IN (${placeholders}))`);
      params.push(...mints, ...mints);
    }
    const sql = `SELECT signature, block_time, slot, pool_pubkey, mint_in, mint_out
      FROM swaps
      WHERE ${where.join(" AND ")}`;
    const rows = db.prepare(sql).all(...params);
    return rows.map((row) => ({
      signature: String(row.signature),
      blockTime: Number(row.block_time),
      slot: Number(row.slot),
      pool: String(row.pool_pubkey),
      mintIn: row.mint_in == null ? null : String(row.mint_in),
      mintOut: row.mint_out == null ? null : String(row.mint_out),
    }));
  } catch (err) {
    throw new Error(`failed to read local SQLite DB ${dbPath}: ${sanitizeText(err?.message ?? String(err))}`);
  } finally {
    try {
      db?.close();
    } catch {
      // closing a read-only handle must not hide the original result
    }
  }
}

function describeBackendBase(backendUrl) {
  let parsed;
  try {
    parsed = new URL(backendUrl);
  } catch {
    throw new UsageError("--backend-url must be a valid http(s) URL");
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw new UsageError("--backend-url must use http or https");
  }
  return parsed;
}

export async function fetchBackendSnapshot({ backendUrl, fetchImpl, timeoutMs = 25000 }) {
  const parsed = describeBackendBase(backendUrl);
  const basePath = parsed.pathname.replace(/\/+$/, "");
  const url = new URL(parsed.toString());
  url.username = "";
  url.password = "";
  url.pathname = `${basePath}/api/v1/snapshot`;
  url.search = new URLSearchParams({
    window: "5m",
    market: "all",
    ranking: "most_traded",
  }).toString();
  url.hash = "";

  const payload = await requestJson(url.toString(), {
    headers: {},
    fetchImpl,
    timeoutMs,
    secrets: [parsed.password, parsed.username].filter(Boolean),
    label: `backend snapshot ${url.host}`,
  });

  if (!payload || typeof payload !== "object" || !Array.isArray(payload.tape)) {
    throw new Error("backend snapshot response did not contain a tape array");
  }

  const swaps = [];
  for (const item of payload.tape) {
    if (!item || typeof item !== "object") continue;
    const signature = typeof item.signature === "string" ? item.signature.trim() : "";
    const pool = typeof item.poolPubkey === "string" ? item.poolPubkey : "";
    const blockTime = Number(item.blockTime);
    const slot = Number(item.slot);
    if (!signature || !pool || !Number.isFinite(blockTime)) continue;
    swaps.push({
      signature,
      blockTime: Math.floor(blockTime),
      slot: Number.isSafeInteger(slot) && slot >= 0 ? slot : null,
      pool,
      mintIn: typeof item.mintIn === "string" ? item.mintIn : null,
      mintOut: typeof item.mintOut === "string" ? item.mintOut : null,
    });
  }

  return {
    swaps,
    tapeLength: payload.tape.length,
    asOf: Number.isFinite(Number(payload.asOf)) ? Number(payload.asOf) : null,
    window: typeof payload.window === "string" ? payload.window : null,
  };
}

export function compareCapture({
  localSwaps,
  externalTrades,
  fromSec,
  toSec,
  fromSlot = null,
  toSlot = null,
  pools = [],
  mints = [],
}) {
  const bounds = { fromSec, toSec, fromSlot, toSlot };
  const poolSet = new Set(pools);
  const mintSet = new Set(mints);

  const filterRows = (rows) => {
    const filtered = [];
    for (const row of Array.isArray(rows) ? rows : []) {
      if (!row || typeof row.signature !== "string" || !row.signature) continue;
      if (typeof row.pool !== "string" || !row.pool) continue;
      if (poolSet.size > 0 && !poolSet.has(row.pool)) continue;
      if (!matchesBounds({ blockTime: Number(row.blockTime), slot: row.slot == null ? NaN : Number(row.slot) }, bounds)) {
        continue;
      }
      if (!matchesMintFilter(row, mintSet)) continue;
      filtered.push(row);
    }
    return filtered;
  };

  const localRows = filterRows(localSwaps);
  const externalRows = filterRows(externalTrades);

  const localByKey = new Map();
  for (const row of localRows) {
    const key = `${row.pool}:${row.signature}`;
    if (!localByKey.has(key)) {
      localByKey.set(key, { pool: row.pool, signature: row.signature });
    }
  }
  const externalByKey = new Map();
  for (const row of externalRows) {
    const key = `${row.pool}:${row.signature}`;
    if (!externalByKey.has(key)) {
      externalByKey.set(key, { pool: row.pool, signature: row.signature });
    }
  }

  const matchedKeys = [];
  const localOnlyKeys = [];
  const externalOnlyKeys = [];
  for (const [key, entry] of localByKey) {
    if (externalByKey.has(key)) matchedKeys.push(entry);
    else localOnlyKeys.push(entry);
  }
  for (const [key, entry] of externalByKey) {
    if (!localByKey.has(key)) externalOnlyKeys.push(entry);
  }
  const compareEntries = (a, b) =>
    a.pool === b.pool ? a.signature.localeCompare(b.signature) : a.pool.localeCompare(b.pool);
  matchedKeys.sort(compareEntries);
  localOnlyKeys.sort(compareEntries);
  externalOnlyKeys.sort(compareEntries);

  const localCount = localByKey.size;
  const externalCount = externalByKey.size;
  const matchedSignatures = matchedKeys.length;

  return {
    localCount,
    externalCount,
    matchedSignatures,
    externalOnlyCount: externalByKey.size - matchedSignatures,
    localOnlyCount: localByKey.size - matchedSignatures,
    captureRatio: externalCount > 0 ? matchedSignatures / externalCount : null,
    localSwapRows: localRows.length,
    externalTradeRows: externalRows.length,
    matchedKeys,
    externalOnlyKeys,
    localOnlyKeys,
  };
}

export function renderMarkdownReport(report) {
  const lines = [];
  lines.push("# Capture ratio check");
  lines.push("");
  lines.push(`- Generated: ${report.generatedAt}`);
  lines.push(`- Local source: ${report.localSource.label}`);
  lines.push(`- External source: ${report.externalSource.label}`);
  lines.push("");
  lines.push("## Sample window");
  lines.push("");
  lines.push(`- From: ${report.sampleWindow.fromIso} (unix ${report.sampleWindow.from})`);
  lines.push(`- To: ${report.sampleWindow.toIso} (unix ${report.sampleWindow.to})`);
  lines.push(`- Duration: ${report.sampleWindow.windowSeconds}s`);
  lines.push(
    `- Slots: ${
      report.sampleWindow.fromSlot === null && report.sampleWindow.toSlot === null
        ? "not filtered"
        : `${report.sampleWindow.fromSlot ?? "any"}..${report.sampleWindow.toSlot ?? "any"}`
    }`,
  );
  if (report.mints.length > 0) {
    lines.push(`- Mint filter: ${report.mints.map((mint) => `\`${mint}\``).join(", ")}`);
  }
  lines.push("");
  lines.push("## Pools");
  lines.push("");
  for (const pool of report.poolMetadata) {
    const extras = [];
    if (pool.dex) extras.push(pool.dex);
    if (pool.name) extras.push(pool.name);
    if (pool.source === "token-discovery" && pool.token) extras.push(`discovered via token ${pool.token}`);
    lines.push(`- \`${pool.address}\`${extras.length > 0 ? ` (${extras.join("; ")})` : ""}`);
  }
  lines.push("");
  lines.push("## Counts (unique `(pool, signature)` pairs)");
  lines.push("");
  lines.push("| Metric | Value |");
  lines.push("| --- | ---: |");
  lines.push(`| Local captured signatures | ${report.localCount} |`);
  lines.push(`| External indexed signatures | ${report.externalCount} |`);
  lines.push(`| Matched signatures | ${report.matchedSignatures} |`);
  lines.push(`| External-only (not in local window) | ${report.externalOnlyCount} |`);
  lines.push(`| Local-only (not in external sample) | ${report.localOnlyCount} |`);
  const ratioText =
    report.captureRatio === null
      ? "n/a (no external signatures)"
      : `${(report.captureRatio * 100).toFixed(2)}% (${report.captureRatio.toFixed(6)})`;
  lines.push(`| Capture ratio (matched / external) | ${ratioText} |`);
  lines.push("");
  lines.push(
    `Raw rows: ${report.localSwapRows} local swap rows, ${report.externalTradeRows} external trade rows.`,
  );
  lines.push("");
  lines.push("## External pagination");
  lines.push("");
  lines.push(
    `- Pages fetched: ${report.pagination.pagesFetched} (max ${report.pagination.maxPagesPerPool} per pool); rows scanned: ${report.pagination.tradesScanned}; skipped malformed rows: ${report.pagination.skippedRows}`,
  );
  lines.push(`- Reached window start while paginating: ${report.pagination.reachedWindowStart ? "yes" : "no"}`);
  lines.push(`- Truncated by page cap: ${report.pagination.truncated ? "yes" : "no"}`);
  lines.push(`- External history exhausted before window start: ${report.pagination.historyExhausted ? "yes" : "no"}`);
  lines.push("");
  if (report.warnings.length > 0) {
    lines.push("## Warnings");
    lines.push("");
    for (const warning of report.warnings) {
      lines.push(`- ${warning}`);
    }
    lines.push("");
  }
  lines.push("## Interpretation");
  lines.push("");
  lines.push(
    "- Capture ratio is matched unique `(pool, tx signature)` pairs divided by external unique `(pool, tx signature)` pairs for this sample window only. It is not full-network, full-volume, or per-instruction coverage.",
  );
  lines.push(
    "- External-only signatures are trades visible in the external index within the window that local swaps did not contain. Local-only signatures can come from external index lag or omissions, unsupported venues, timestamp/slot boundary differences, or tiny/anomalous trade filtering.",
  );
  lines.push(
    "- This is a small-sample spot check; do not present it as global decoder coverage or replace the internal `decodedVsUnknownRatio` telemetry.",
  );
  return `${lines.join("\n")}\n`;
}

function buildReport({
  options,
  bounds,
  localSource,
  externalSource,
  poolEntries,
  config,
  comparison,
  pagination,
  warnings,
  nowIso,
}) {
  const externalOnlySample = comparison.externalOnlyKeys.slice(0, SAMPLE_LIMIT);
  const localOnlySample = comparison.localOnlyKeys.slice(0, SAMPLE_LIMIT);
  return {
    schemaVersion: 1,
    generatedAt: nowIso,
    sampleWindow: {
      from: bounds.fromSec,
      to: bounds.toSec,
      fromIso: new Date(bounds.fromSec * 1000).toISOString(),
      toIso: new Date(bounds.toSec * 1000).toISOString(),
      windowSeconds: bounds.windowSeconds,
      fromSlot: options.fromSlot,
      toSlot: options.toSlot,
    },
    pools: poolEntries.map((pool) => pool.address),
    poolMetadata: poolEntries,
    mints: [...options.mints],
    localSource,
    externalSource: {
      ...externalSource,
      label: `CoinGecko onchain trades (${config.plan}) at ${externalSource.host}`,
    },
    localCount: comparison.localCount,
    externalCount: comparison.externalCount,
    matchedSignatures: comparison.matchedSignatures,
    externalOnlyCount: comparison.externalOnlyCount,
    localOnlyCount: comparison.localOnlyCount,
    captureRatio: comparison.captureRatio,
    localSwapRows: comparison.localSwapRows,
    externalTradeRows: comparison.externalTradeRows,
    externalOnlySample,
    localOnlySample,
    sampleLimit: SAMPLE_LIMIT,
    pagination,
    warnings,
  };
}

export async function runCheck(rawOptions, deps = {}) {
  const options = {
    ...DEFAULT_OPTIONS,
    ...rawOptions,
    pools: [...(rawOptions.pools ?? [])],
    tokens: [...(rawOptions.tokens ?? [])],
    mints: [...(rawOptions.mints ?? [])],
  };

  if (options.help) {
    return { help: true };
  }
  if (options.format !== "md" && options.format !== "json") {
    throw new UsageError("--format must be md or json");
  }
  if (options.pools.length === 0 && options.tokens.length === 0) {
    throw new UsageError("at least one --pool <pubkey> or --token <mint> is required");
  }
  if (!options.db && !options.backendUrl) {
    throw new UsageError("provide --db <path> and/or --backend-url <url> as the local swap source");
  }

  options.maxPages = parseIntegerFlag(options.maxPages, "--max-pages", {
    min: 1,
    max: 100,
    fallback: DEFAULT_OPTIONS.maxPages,
  });
  options.maxPoolsPerToken = parseIntegerFlag(options.maxPoolsPerToken, "--max-pools-per-token", {
    min: 1,
    max: 20,
    fallback: DEFAULT_OPTIONS.maxPoolsPerToken,
  });
  options.timeoutMs = parseIntegerFlag(options.timeoutMs, "--timeout-ms", {
    min: 1000,
    max: 120000,
    fallback: DEFAULT_OPTIONS.timeoutMs,
  });
  options.fromSlot = parseIntegerFlag(options.fromSlot, "--from-slot", {
    min: 0,
    max: Number.MAX_SAFE_INTEGER,
    fallback: null,
  });
  options.toSlot = parseIntegerFlag(options.toSlot, "--to-slot", {
    min: 0,
    max: Number.MAX_SAFE_INTEGER,
    fallback: null,
  });
  if (options.fromSlot !== null && options.toSlot !== null && options.fromSlot > options.toSlot) {
    throw new UsageError("--from-slot cannot be greater than --to-slot");
  }

  const unique = (values) => [...new Set(values.map((value) => value.trim()).filter(Boolean))];
  options.pools = unique(options.pools);
  options.tokens = unique(options.tokens);
  options.mints = unique(options.mints);

  const durationSeconds = parseDurationSeconds(options.window ?? DEFAULT_OPTIONS.window);
  const nowSec = deps.nowSec ?? Math.floor(Date.now() / 1000);
  const bounds = resolveTimeBounds(options, durationSeconds, nowSec);
  const nowIso = new Date((deps.nowMs ?? nowSec * 1000)).toISOString();

  let fileVars = deps.envFileVars ?? null;
  if (fileVars === null) {
    const explicitEnvFile = options.envFile !== null;
    const envFilePath = explicitEnvFile
      ? path.resolve(options.envFile)
      : (deps.defaultEnvFile ?? DEFAULT_ENV_FILE);
    if (explicitEnvFile || existsSync(envFilePath)) {
      try {
        fileVars = parseEnvFileText(await readFile(envFilePath, "utf8"));
      } catch (err) {
        if (explicitEnvFile) {
          throw new UsageError(`failed to read --dotenv ${options.envFile}: ${err?.code ?? "read error"}`);
        }
        fileVars = {};
      }
    } else {
      fileVars = {};
    }
  }

  const env = deps.env ?? process.env;
  const config = resolveCoinGeckoConfig({ env, fileVars });
  const fetchImpl = deps.fetchImpl ?? globalThis.fetch;
  const warnings = [];

  const poolEntries = [];
  const seenPools = new Set();
  for (const address of options.pools) {
    seenPools.add(address);
    poolEntries.push({
      address,
      dex: null,
      name: null,
      reserveUsd: null,
      source: "cli",
      token: null,
    });
  }
  for (const token of options.tokens) {
    const discovered = await fetchCoinGeckoTokenPools({
      token,
      limit: options.maxPoolsPerToken,
      config,
      fetchImpl,
      timeoutMs: options.timeoutMs,
    });
    if (discovered.length === 0) {
      warnings.push(`CoinGecko returned no pools for token ${token}`);
    }
    for (const pool of discovered) {
      if (seenPools.has(pool.address)) continue;
      seenPools.add(pool.address);
      poolEntries.push({
        ...pool,
        source: "token-discovery",
        token,
      });
    }
  }
  if (poolEntries.length === 0) {
    throw new Error("no target pools resolved from --pool/--token");
  }
  const pools = poolEntries.map((pool) => pool.address);

  let localRows = null;
  let localSource = null;
  if (options.db) {
    try {
      localRows = await loadLocalSwapsFromSqlite({
        dbPath: path.resolve(options.db),
        fromSec: bounds.fromSec,
        toSec: bounds.toSec,
        fromSlot: options.fromSlot,
        toSlot: options.toSlot,
        pools,
        mints: options.mints,
      });
      localSource = {
        kind: "sqlite",
        path: options.db,
        label: `SQLite read-only (\`${options.db}\`)`,
      };
    } catch (err) {
      if (!options.backendUrl) throw err;
      warnings.push(
        `local SQLite load failed, falling back to --backend-url: ${sanitizeText(err?.message ?? String(err), [config.apiKey])}`,
      );
    }
  }
  if (localRows === null) {
    const snapshot = await fetchBackendSnapshot({
      backendUrl: options.backendUrl,
      fetchImpl,
      timeoutMs: options.timeoutMs,
    });
    localRows = snapshot.swaps;
    const parsedBackend = describeBackendBase(options.backendUrl);
    const backendDisplay = `${parsedBackend.protocol}//${parsedBackend.host}${parsedBackend.pathname.replace(/\/+$/, "")}`;
    localSource = {
      kind: "backend",
      base: backendDisplay,
      endpoint: "/api/v1/snapshot",
      tapeLength: snapshot.tapeLength,
      asOf: snapshot.asOf,
      window: snapshot.window,
      label: `backend snapshot tape (\`${backendDisplay}\`, ${snapshot.tapeLength} tape rows)`,
    };
    warnings.push(
      "backend snapshot fallback reads the latest snapshot tape (backend caps it at 40 swaps across venues); results are a small recent sample, not a complete local index",
    );
  }

  const external = await fetchExternalTrades({
    pools,
    fromSec: bounds.fromSec,
    toSec: bounds.toSec,
    fromSlot: options.fromSlot,
    toSlot: options.toSlot,
    mints: options.mints,
    maxPages: options.maxPages,
    config,
    fetchImpl,
    timeoutMs: options.timeoutMs,
  });

  if (external.pagination.truncated) {
    warnings.push(
      `external pagination hit --max-pages ${options.maxPages} per pool before reaching the sample window start; externalCount may be incomplete and captureRatio can be understated`,
    );
  }
  if (external.pagination.skippedRows > 0) {
    warnings.push(
      `skipped ${external.pagination.skippedRows} malformed CoinGecko trade row(s) during parsing`,
    );
  }

  const comparison = compareCapture({
    localSwaps: localRows,
    externalTrades: external.trades,
    fromSec: bounds.fromSec,
    toSec: bounds.toSec,
    fromSlot: options.fromSlot,
    toSlot: options.toSlot,
    pools,
    mints: options.mints,
  });

  const report = buildReport({
    options,
    bounds,
    localSource,
    externalSource: {
      ...describeExternalSource(config),
      keyConfigured: true,
    },
    poolEntries,
    config,
    comparison,
    pagination: external.pagination,
    warnings,
    nowIso,
  });

  const content =
    options.format === "json"
      ? `${JSON.stringify(report, null, 2)}\n`
      : renderMarkdownReport(report);
  return { report, content };
}

const HELP_TEXT = `Usage: node scripts/check-capture-ratio.mjs --db <sqlite> --pool <pubkey> [options]

Compare locally decoded swaps against CoinGecko onchain trades for a recent sample window.

Required target flags (at least one):
  --pool <pubkey>                 Compare one pool; repeatable.
  --token <mint>                  Resolve top pools for a token via CoinGecko token->pools; repeatable.

Local source:
  --db <path>                     Read swaps from the local SQLite database (read-only, node:sqlite).
  --backend-url <url>             Fetch /api/v1/snapshot and compare its recent tape (fallback if --db is omitted or fails).
  --mint <mint>                   Restrict local and external rows to swaps touching a mint; repeatable.

Window:
  --window <duration>             Recent window ending at --to/now (default 5m; e.g. 60s, 5m, 1h).
  --from <unix|iso>               Explicit window start.
  --to <unix|iso>                 Explicit window end.
  --from-slot <n>                 Inclusive slot lower bound.
  --to-slot <n>                   Inclusive slot upper bound.

External/API:
  --max-pages <n>                 Max CoinGecko trade pages (300 rows each) per pool (default 10).
  --max-pools-per-token <n>       Max pools resolved per --token (default 3).
  --dotenv <path>                 Env file with COINGECKO_API_KEY/COINGECKO_PLAN/COINGECKO_BASE_URL (default backend/.env).
  --timeout-ms <n>                Per-request timeout in ms (default 25000).

Output:
  --format <md|json>              Report format (default md); --json and --markdown are aliases.
  --out <path>                    Also write the report to a file.
  -h, --help                      Show this help.

Counts use unique (pool, transaction signature) pairs: localCount is local captured signatures,
externalCount is external indexed signatures, matchedSignatures is the intersection,
externalOnlyCount = externalCount - matchedSignatures, localOnlyCount = localCount - matchedSignatures,
and captureRatio = matchedSignatures / externalCount (null when externalCount is 0).
The ratio is a sample-window check, not global coverage.

Examples:
  node scripts/check-capture-ratio.mjs --db ~/.cache/orderblock/data/orderblock.db --pool <pool> --window 2m --to $(($(date +%s)-15))
  node scripts/check-capture-ratio.mjs --db data/orderblock.db --token <mint> --window 5m --format json --out /tmp/capture.json
`;

async function main(argv = process.argv.slice(2)) {
  let options;
  try {
    options = parseCliArgs(argv);
  } catch (err) {
    process.stderr.write(`error: ${err.message}\n`);
    return 2;
  }
  if (options.help) {
    process.stdout.write(HELP_TEXT);
    return 0;
  }
  let result;
  try {
    result = await runCheck(options);
  } catch (err) {
    const message = sanitizeText(err?.message ?? String(err));
    process.stderr.write(`error: ${message}\n`);
    return err instanceof UsageError ? 2 : 1;
  }
  if (options.out) {
    try {
      await writeFile(options.out, result.content);
    } catch (err) {
      process.stderr.write(`error: failed to write --out ${options.out}: ${err?.code ?? "write error"}\n`);
      return 1;
    }
  }
  process.stdout.write(result.content);
  for (const warning of result.report?.warnings ?? []) {
    process.stderr.write(`warning: ${warning}\n`);
  }
  return 0;
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  main().then((code) => {
    if (code !== 0) process.exitCode = code;
  });
}
