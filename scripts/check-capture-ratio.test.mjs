import assert from "node:assert/strict";
import test from "node:test";
import { DatabaseSync } from "node:sqlite";
import { mkdtemp, rm } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import {
  UsageError,
  compareCapture,
  describeExternalSource,
  fetchBackendSnapshot,
  fetchExternalTrades,
  loadLocalSwapsFromSqlite,
  parseCliArgs,
  parseCoinGeckoTradesPage,
  parseDurationSeconds,
  parseTimestamp,
  parseTokenPools,
  renderMarkdownReport,
  resolveCoinGeckoConfig,
  resolveTimeBounds,
  runCheck,
  sanitizeText,
} from "./check-capture-ratio.mjs";

const POOL_A = "PoolA1111111111111111111111111111111111111111";
const POOL_B = "PoolB2222222222222222222222222222222222222222";
const TOKEN_X = "TokenX111111111111111111111111111111111111111";
const TOKEN_Y = "TokenY222222222222222222222222222222222222222";
const SECRET = "super-secret-test-key";

function trade(pool, signature, blockTime, slot, mintIn = TOKEN_X, mintOut = TOKEN_Y, extra = {}) {
  return { pool, signature, blockTime, slot, mintIn, mintOut, ...extra };
}

async function makeTempDb(rows) {
  const dir = await mkdtemp(path.join(os.tmpdir(), "capture-ratio-test-"));
  const dbPath = path.join(dir, "swaps.db");
  const db = new DatabaseSync(dbPath);
  db.exec(`CREATE TABLE swaps (
    signature TEXT NOT NULL,
    block_time INTEGER NOT NULL,
    slot INTEGER NOT NULL,
    pool_pubkey TEXT NOT NULL,
    mint_in TEXT NOT NULL,
    mint_out TEXT NOT NULL
  )`);
  const insert = db.prepare(
    "INSERT INTO swaps (signature, block_time, slot, pool_pubkey, mint_in, mint_out) VALUES (?, ?, ?, ?, ?, ?)",
  );
  for (const row of rows) {
    insert.run(row.signature, row.blockTime, row.slot, row.pool, row.mintIn, row.mintOut);
  }
  db.close();
  return { dir, dbPath };
}

test("compareCapture matches by pool and signature, dedupes keys, and computes ratio math", () => {
  const fromSec = 1000;
  const toSec = 1060;
  const local = [
    trade(POOL_A, "s1", 1010, 10),
    trade(POOL_A, "s2", 1020, 20),
    trade(POOL_A, "s2", 1020, 20),
    trade(POOL_A, "s3", 1030, 30),
    trade(POOL_A, "localOnly", 1040, 40),
    trade(POOL_A, "old", 999, 9),
    trade(POOL_B, "s1", 1015, 15),
  ];
  const external = [
    trade(POOL_A, "s1", 1010, 10),
    trade(POOL_A, "s2", 1020, 20),
    trade(POOL_A, "s1", 1010, 10),
    trade(POOL_A, "s3", 1030, 30),
    trade(POOL_A, "extOnly1", 1050, 50),
    trade(POOL_A, "extOnly2", 1055, 55),
    trade(POOL_A, "afterWindow", 1061, 61),
  ];

  const result = compareCapture({
    localSwaps: local,
    externalTrades: external,
    fromSec,
    toSec,
    pools: [POOL_A],
  });

  assert.equal(result.localCount, 4);
  assert.equal(result.externalCount, 5);
  assert.equal(result.matchedSignatures, 3);
  assert.equal(result.externalOnlyCount, 2);
  assert.equal(result.localOnlyCount, 1);
  assert.equal(result.captureRatio, 0.6);
  assert.equal(result.localSwapRows, 5);
  assert.equal(result.externalTradeRows, 6);
  assert.deepEqual(
    result.externalOnlyKeys.map((entry) => entry.signature),
    ["extOnly1", "extOnly2"],
  );
  assert.deepEqual(
    result.localOnlyKeys.map((entry) => entry.signature),
    ["localOnly"],
  );
});

test("same signature on two pools stays distinct and empty external gives null ratio", () => {
  const local = [trade(POOL_A, "shared", 1010, 10), trade(POOL_B, "shared", 1011, 11)];
  const external = [trade(POOL_A, "shared", 1010, 10)];
  const result = compareCapture({
    localSwaps: local,
    externalTrades: external,
    fromSec: 1000,
    toSec: 1020,
    pools: [POOL_A, POOL_B],
  });
  assert.equal(result.localCount, 2);
  assert.equal(result.externalCount, 1);
  assert.equal(result.matchedSignatures, 1);
  assert.equal(result.localOnlyCount, 1);
  assert.equal(result.externalOnlyCount, 0);
  assert.equal(result.captureRatio, 1);

  const empty = compareCapture({
    localSwaps: local,
    externalTrades: [],
    fromSec: 1000,
    toSec: 1020,
    pools: [POOL_A, POOL_B],
  });
  assert.equal(empty.externalCount, 0);
  assert.equal(empty.captureRatio, null);
  assert.equal(empty.localOnlyCount, 2);
});

test("slot bounds and mint filters apply to both sides", () => {
  const local = [
    trade(POOL_A, "inRange", 1010, 10, TOKEN_X, TOKEN_Y),
    trade(POOL_A, "tooEarlySlot", 1011, 9, TOKEN_X, TOKEN_Y),
    trade(POOL_A, "otherMint", 1012, 11, TOKEN_Y, "TokenZ"),
  ];
  const external = [
    trade(POOL_A, "inRange", 1010, 10, TOKEN_X, TOKEN_Y),
    trade(POOL_A, "tooLateSlot", 1013, 15, TOKEN_X, TOKEN_Y),
    trade(POOL_A, "otherMint", 1012, 11, TOKEN_Y, "TokenZ"),
  ];
  const result = compareCapture({
    localSwaps: local,
    externalTrades: external,
    fromSec: 1000,
    toSec: 1020,
    fromSlot: 10,
    toSlot: 12,
    pools: [POOL_A],
    mints: [TOKEN_X],
  });
  assert.equal(result.localCount, 1);
  assert.equal(result.externalCount, 1);
  assert.equal(result.matchedSignatures, 1);
  assert.equal(result.captureRatio, 1);
});

test("parseCoinGeckoTradesPage maps attributes, cursor, and skips malformed rows", () => {
  const payload = {
    data: [
      {
        id: "t1",
        type: "trade",
        attributes: {
          block_number: 481858257,
          block_timestamp: "2026-12-15T15:32:35Z",
          tx_hash: "sigOne",
          kind: "buy",
          from_token_address: TOKEN_Y,
          to_token_address: TOKEN_X,
          volume_in_usd: "12.5",
          is_anomalous: false,
        },
      },
      {
        attributes: {
          block_timestamp: "2026-12-15T15:32:36Z",
          tx_hash: "",
        },
      },
      {
        attributes: {
          block_timestamp: "not-a-date",
          tx_hash: "sigBadTime",
        },
      },
    ],
    meta: { next_cursor: "next-page-token" },
  };
  const parsed = parseCoinGeckoTradesPage(payload, POOL_A);
  assert.equal(parsed.trades.length, 1);
  assert.equal(parsed.skipped, 2);
  assert.equal(parsed.nextCursor, "next-page-token");
  const mapped = parsed.trades[0];
  assert.equal(mapped.pool, POOL_A);
  assert.equal(mapped.signature, "sigOne");
  assert.equal(mapped.blockTime, Date.parse("2026-12-15T15:32:35Z") / 1000);
  assert.equal(mapped.slot, 481858257);
  assert.equal(mapped.mintIn, TOKEN_Y);
  assert.equal(mapped.mintOut, TOKEN_X);
  assert.equal(mapped.volumeUsd, 12.5);
});

test("parseTokenPools dedupes and honors limit", () => {
  const payload = {
    data: [
      { attributes: { address: POOL_A, name: "A/X", reserve_in_usd: "100.5" }, relationships: { dex: { data: { id: "pumpswap" } } } },
      { attributes: { address: POOL_A, name: "duplicate" }, relationships: { dex: { data: { id: "orca" } } } },
      { attributes: { address: POOL_B, name: "B/X" }, relationships: { dex: { data: { id: "raydium" } } } },
    ],
  };
  const pools = parseTokenPools(payload, { token: TOKEN_X, limit: 1 });
  assert.equal(pools.length, 1);
  assert.deepEqual(pools[0], {
    address: POOL_A,
    dex: "pumpswap",
    name: "A/X",
    reserveUsd: 100.5,
    discoveredForToken: TOKEN_X,
  });
});

test("fetchExternalTrades paginates by cursor, stops after window start, and redacts key on error", async () => {
  const config = {
    plan: "pro",
    baseUrl: "https://pro-api.coingecko.com/api/v3",
    apiKey: SECRET,
    headerName: "x-cg-pro-api-key",
  };
  const requests = [];
  const fetchImpl = async (url, init) => {
    requests.push({ url, headers: init.headers });
    assert.equal(init.headers["x-cg-pro-api-key"], SECRET);
    const parsed = new URL(url);
    const cursor = parsed.searchParams.get("cursor");
    if (cursor === null) {
      return new Response(
        JSON.stringify({
          data: [
            { attributes: { block_timestamp: "2026-12-15T15:33:00Z", tx_hash: "s1", block_number: 5, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
            { attributes: { block_timestamp: "2026-12-15T15:33:10Z", tx_hash: "s2", block_number: 6, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
          ],
          meta: { next_cursor: "cursor-1" },
        }),
        { status: 200 },
      );
    }
    assert.equal(cursor, "cursor-1");
    return new Response(
      JSON.stringify({
        data: [
          { attributes: { block_timestamp: "2026-12-15T15:33:20Z", tx_hash: "s3", block_number: 7, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
          { attributes: { block_timestamp: "2026-12-15T15:32:00Z", tx_hash: "tooOld", block_number: 3, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
        ],
        meta: { next_cursor: "cursor-2" },
      }),
      { status: 200 },
    );
  };
  const fromSec = Date.parse("2026-12-15T15:32:30Z") / 1000;
  const toSec = Date.parse("2026-12-15T15:33:30Z") / 1000;
  const result = await fetchExternalTrades({
    pools: [POOL_A],
    fromSec,
    toSec,
    maxPages: 5,
    config,
    fetchImpl,
    timeoutMs: 5000,
  });

  assert.equal(requests.length, 2);
  assert.equal(requests.some((entry) => entry.url.includes("cursor-2")), false);
  assert.deepEqual(result.trades.map((entry) => entry.signature), ["s1", "s2", "s3"]);
  assert.equal(result.pagination.pagesFetched, 2);
  assert.equal(result.pagination.truncated, false);
  assert.equal(result.pagination.reachedWindowStart, true);

  const truncated = await fetchExternalTrades({
    pools: [POOL_A],
    fromSec,
    toSec,
    maxPages: 1,
    config,
    fetchImpl,
    timeoutMs: 5000,
  });
  assert.equal(truncated.pagination.truncated, true);
  assert.equal(truncated.trades.length, 2);

  const error = await fetchExternalTrades({
    pools: [POOL_A],
    fromSec,
    toSec,
    maxPages: 1,
    config,
    fetchImpl: async () => new Response(`upstream rejected ${SECRET}`, { status: 401 }),
    timeoutMs: 5000,
  }).then(
    () => null,
    (err) => err,
  );
  assert.ok(error);
  assert.match(error.message, /HTTP 401/);
  assert.equal(error.message.includes(SECRET), false);
  assert.match(error.message, /\[REDACTED\]/);
});

test("env config requires a key and report metadata never exposes it", () => {
  assert.throws(
    () => resolveCoinGeckoConfig({ env: {}, fileVars: {} }),
    (err) => err instanceof UsageError && /COINGECKO_API_KEY is missing/.test(err.message),
  );
  const config = resolveCoinGeckoConfig({
    env: { COINGECKO_PLAN: "demo", COINGECKO_API_KEY: SECRET },
    fileVars: {},
  });
  assert.equal(config.plan, "demo");
  assert.equal(config.baseUrl, "https://api.coingecko.com/api/v3");
  assert.equal(config.headerName, "x-cg-demo-api-key");
  const described = describeExternalSource(config);
  assert.equal(JSON.stringify(described).includes(SECRET), false);
  assert.equal(described.keyConfigured, true);
});

test("duration, timestamp parsing, CLI flags, and help affordances are validated", () => {
  assert.equal(parseDurationSeconds("60s"), 60);
  assert.equal(parseDurationSeconds("5m"), 300);
  assert.equal(parseDurationSeconds("1h"), 3600);
  assert.equal(parseDurationSeconds("120"), 120);
  assert.throws(() => parseDurationSeconds("5d"), UsageError);
  assert.equal(parseTimestamp("1700000000", "--from"), 1700000000);
  assert.equal(parseTimestamp("2023-11-14T22:13:20Z", "--from"), 1700000000);
  const bounds = resolveTimeBounds({ from: null, to: null, window: "1m" }, 60, 2000);
  assert.deepEqual(bounds, { fromSec: 1940, toSec: 2000, windowSeconds: 60 });
  assert.throws(() => resolveTimeBounds({ from: "2000", to: "1000" }, 60, 3000), UsageError);

  const parsed = parseCliArgs([
    "--db", "x.db",
    "--pool", POOL_A,
    "--pool", POOL_B,
    "--json",
    "--max-pages=3",
    "--window", "2m",
  ]);
  assert.deepEqual(parsed.pools, [POOL_A, POOL_B]);
  assert.equal(parsed.format, "json");
  assert.equal(parsed.maxPages, "3");
  assert.equal(parsed.window, "2m");
  assert.throws(() => parseCliArgs(["--bogus"]), UsageError);
  assert.throws(() => parseCliArgs(["--pool"]), UsageError);
});

test("runCheck compares a temp SQLite DB against mocked CoinGecko pages without network", async () => {
  const fromSec = Date.parse("2026-12-15T15:32:00Z") / 1000;
  const toSec = Date.parse("2026-12-15T15:33:00Z") / 1000;
  const localRows = [
    trade(POOL_A, "s1", fromSec, 100),
    trade(POOL_A, "s2", fromSec + 10, 110),
    trade(POOL_A, "s2", fromSec + 11, 111),
    trade(POOL_A, "s3", fromSec + 20, 120),
    trade(POOL_A, "localOnly", fromSec + 25, 125),
    trade(POOL_A, "padding", fromSec + 26, 126),
    trade(POOL_A, "outside", fromSec - 5, 90),
  ];
  const { dir, dbPath } = await makeTempDb(localRows);
  const originalFetch = globalThis.fetch;
  const urls = [];
  const mockFetch = async (url, init) => {
    urls.push(String(url));
    assert.equal(init.headers["x-cg-pro-api-key"], SECRET);
    const parsed = new URL(url);
    if (parsed.pathname.endsWith(`/tokens/${TOKEN_X}/pools`)) {
      return new Response(
        JSON.stringify({
          data: [
            {
              attributes: { address: POOL_A, name: "A/X", reserve_in_usd: "1000" },
              relationships: { dex: { data: { id: "pumpswap" } } },
            },
          ],
        }),
        { status: 200 },
      );
    }
    assert.match(parsed.pathname, /\/pools\/PoolA1111111111111111111111111111111111111111\/trades$/);
    const cursor = parsed.searchParams.get("cursor");
    if (cursor === null) {
      return new Response(
        JSON.stringify({
          data: [
            { attributes: { block_timestamp: "2026-12-15T15:32:05Z", tx_hash: "s1", block_number: 101, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
            { attributes: { block_timestamp: "2026-12-15T15:32:15Z", tx_hash: "s2", block_number: 115, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
            { attributes: { block_timestamp: "2026-12-15T15:32:25Z", tx_hash: "extOnly1", block_number: 125, from_token_address: TOKEN_Y, to_token_address: TOKEN_X } },
          ],
          meta: { next_cursor: "cursor-1" },
        }),
        { status: 200 },
      );
    }
    assert.equal(cursor, "cursor-1");
    return new Response(
      JSON.stringify({
        data: [
          { attributes: { block_timestamp: "2026-12-15T15:32:30Z", tx_hash: "s3", block_number: 130, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
          { attributes: { block_timestamp: "2026-12-15T15:32:35Z", tx_hash: "extOnly2", block_number: 135, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
          { attributes: { block_timestamp: "2026-12-15T15:32:40Z", tx_hash: "s1", block_number: 140, from_token_address: TOKEN_X, to_token_address: TOKEN_X } },
          { attributes: { block_timestamp: "2026-12-15T15:31:55Z", tx_hash: "olderThanWindow", block_number: 99, from_token_address: TOKEN_X, to_token_address: TOKEN_Y } },
        ],
        meta: { next_cursor: "cursor-2" },
      }),
      { status: 200 },
    );
  };

  try {
    const options = {
      ...parseCliArgs([
        "--db", dbPath,
        "--token", TOKEN_X,
        "--window", "60s",
        "--to", String(toSec),
        "--format", "json",
      ]),
    };
    options.maxPoolsPerToken = 1;
    const result = await runCheck(options, {
      fetchImpl: mockFetch,
      env: { COINGECKO_API_KEY: SECRET, COINGECKO_PLAN: "pro", COINGECKO_BASE_URL: "https://pro-api.coingecko.com/api/v3" },
      envFileVars: {},
      nowSec: toSec,
    });

    assert.equal(urls.length, 3);
    assert.equal(urls.some((url) => url.includes("cursor-2")), false);
    assert.equal(urls.some((url) => url.includes(SECRET)), false);

    const report = result.report;
    assert.equal(report.localCount, 5);
    assert.equal(report.externalCount, 5);
    assert.equal(report.matchedSignatures, 3);
    assert.equal(report.externalOnlyCount, 2);
    assert.equal(report.localOnlyCount, 2);
    assert.equal(report.captureRatio, 0.6);
    assert.equal(report.localSwapRows, 6);
    assert.equal(report.externalTradeRows, 6);
    assert.equal(report.pagination.pagesFetched, 2);
    assert.equal(report.pagination.truncated, false);
    assert.equal(report.pagination.reachedWindowStart, true);
    assert.equal(report.pools[0], POOL_A);
    assert.equal(report.poolMetadata[0].dex, "pumpswap");
    assert.equal(report.sampleWindow.fromIso, "2026-12-15T15:32:00.000Z");
    assert.equal(report.sampleWindow.toIso, "2026-12-15T15:33:00.000Z");
    assert.equal(result.content.includes(SECRET), false);
    assert.equal(JSON.stringify(report).includes(SECRET), false);

    const parsed = JSON.parse(result.content);
    assert.equal(parsed.captureRatio, 0.6);
    assert.deepEqual(parsed.externalOnlySample.map((entry) => entry.signature), ["extOnly1", "extOnly2"]);

    const markdown = renderMarkdownReport(report);
    assert.match(markdown, /Local captured signatures \| 5/);
    assert.match(markdown, /External indexed signatures \| 5/);
    assert.match(markdown, /Matched signatures \| 3/);
    assert.match(markdown, /External-only \(not in local window\) \| 2/);
    assert.match(markdown, /Local-only \(not in external sample\) \| 2/);
    assert.match(markdown, /60\.00% \(0\.600000\)/);
    assert.match(markdown, /not full-network/);
  } finally {
    globalThis.fetch = originalFetch;
    await rm(dir, { recursive: true, force: true });
  }
});

test("loadLocalSwapsFromSqlite is read-only and fetchBackendSnapshot parses tape", async () => {
  const { dir, dbPath } = await makeTempDb([
    trade(POOL_A, "dbSig", 1010, 10, TOKEN_X, TOKEN_Y),
    trade(POOL_A, "dbSig", 1011, 11, TOKEN_X, TOKEN_Y),
  ]);
  try {
    const rows = await loadLocalSwapsFromSqlite({
      dbPath,
      fromSec: 1000,
      toSec: 1020,
      pools: [POOL_A],
      mints: [TOKEN_X],
    });
    assert.equal(rows.length, 2);
    assert.equal(rows[0].pool, POOL_A);
    assert.equal(rows[0].blockTime, 1010);
    assert.equal(rows[0].slot, 10);

    const snapshot = await fetchBackendSnapshot({
      backendUrl: "https://backend.test",
      fetchImpl: async (url) => {
        assert.match(String(url), /^https:\/\/backend\.test\/api\/v1\/snapshot\?/);
        return new Response(
          JSON.stringify({
            asOf: 1060,
            window: "5m",
            tape: [
              {
                signature: "tapeSig",
                poolPubkey: POOL_A,
                blockTime: 1050,
                slot: 50,
                mintIn: TOKEN_X,
                mintOut: TOKEN_Y,
              },
            ],
          }),
          { status: 200 },
        );
      },
    });
    assert.equal(snapshot.tapeLength, 1);
    assert.equal(snapshot.swaps[0].signature, "tapeSig");
    assert.equal(snapshot.swaps[0].pool, POOL_A);
    assert.equal(snapshot.swaps[0].blockTime, 1050);

    const httpError = await fetchBackendSnapshot({
      backendUrl: "https://backend.test",
      fetchImpl: async () => new Response("<html><title>Site not available</title></html>", { status: 503 }),
    }).then(
      () => null,
      (err) => err,
    );
    assert.ok(httpError);
    assert.match(httpError.message, /HTTP 503/);
    assert.match(httpError.message, /Site not available/);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("sanitizeText strips HTML noise and redacts secrets", () => {
  const text = sanitizeText("<style>.x{color:red}</style><html><body>bad key super-secret-test-key</body></html>", [SECRET]);
  assert.equal(text, "bad key [REDACTED]");
});
