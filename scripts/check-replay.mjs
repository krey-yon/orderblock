import assert from "node:assert/strict";
import test from "node:test";
import { readFile } from "node:fs/promises";
import {
  buildReplaySnapshot,
  buildReplayTokenDetail,
  REPLAY_FIXTURE_EPOCH,
  REPLAY_FIXTURE_PROGRAMS,
  REPLAY_RANKINGS,
  REPLAY_WINDOWS,
  replayFixtureProtocols,
  retimeReplaySnapshot,
} from "../src/lib/orderblock/replay.ts";

const NOW = 1_800_000_123;

function selection(overrides = {}) {
  return {
    market: "all",
    window: "5m",
    ranking: "gainers",
    ...overrides,
  };
}

test("replay fixture renders a complete deterministic snapshot for a fixed clock", () => {
  const first = buildReplaySnapshot(selection(), NOW);
  const second = buildReplaySnapshot(selection(), NOW);
  assert.deepEqual(first, second);
  assert.equal(first.market, "all");
  assert.equal(first.window, "5m");
  assert.equal(first.ranking, "gainers");
  assert.equal(first.asOf, NOW);
  assert.equal(first.coverageStart, NOW - 300);
  assert.equal(first.completeness, "current");
  assert.equal(first.subscriptionId, "replay-all-5m-gainers");
  assert.ok(first.rows.length >= 24, "enough rows for tiles and cards");
  assert.equal(first.cards.length, 6);
  assert.equal(first.searchUniverse.length, first.rows.length);
  assert.ok(first.tape.length >= 24, "enough tape items");
  assert.ok(first.groups.length >= 4);
  assert.ok(first.pulsePoints.length > 0);
  assert.ok(first.venueVolumeUsd > 0);
  assert.ok(first.pricedFraction > 0 && first.pricedFraction <= 1);
  assert.equal(first.venueBuyShare !== null, true);
  assert.equal(first.breadth.eligible, first.rows.length);
  assert.equal(
    first.breadth.advancing + first.breadth.declining + first.breadth.unchanged,
    first.breadth.eligible,
  );
  assert.equal(
    first.breadth.totalObserved,
    first.breadth.eligible + first.breadth.excluded,
  );
  assert.equal(first.telemetry?.coverageStatus, "current");
  assert.equal(first.telemetry?.lastCoveredBlockTime, NOW);
  assert.equal(first.telemetry?.pendingCount, 0);

  const mints = new Set();
  first.rows.forEach((row, index) => {
    assert.equal(row.rank, index + 1);
    assert.ok(row.mint.length >= 32);
    assert.ok(!mints.has(row.mint), "unique mint");
    mints.add(row.mint);
    assert.ok(row.symbol.length > 0 && row.name.length > 0);
    assert.ok(row.category.length > 0);
    assert.ok(row.priceUsd !== null && row.priceUsd > 0);
    assert.ok(row.returnPct !== null && Number.isFinite(row.returnPct));
    assert.ok(row.volumeUsd > 0);
    assert.ok(Math.abs(row.buyUsd + row.sellUsd - row.volumeUsd) < 0.05);
    assert.ok(Math.abs(row.netFlowUsd - (row.buyUsd - row.sellUsd)) < 0.05);
    assert.ok(row.swaps > 0 && row.uniqueSignatures > 0);
    assert.ok(row.liquidityUsd !== null && row.liquidityUsd > 0);
    assert.ok(Array.isArray(row.sparkline) && row.sparkline.length > 0);
    assert.ok(Array.isArray(row.venues) && row.venues.length > 0);
    assert.ok(typeof row.referencePool === "string" && row.referencePool.length > 0);
  });

  assert.equal(new Set(first.cards.map((row) => row.mint)).size, 6);
  for (const card of first.cards) {
    assert.ok(mints.has(card.mint));
  }
  assert.ok(first.cards.some((row) => (row.returnPct ?? 0) >= 0));
  assert.ok(first.cards.some((row) => (row.returnPct ?? 0) < 0));

  const universeSymbols = first.searchUniverse.map((row) => row.symbol);
  assert.deepEqual(universeSymbols, [...universeSymbols].sort((a, b) => a.localeCompare(b)));
  assert.deepEqual(
    first.searchUniverse.map((row) => row.mint).sort(),
    [...mints].sort(),
  );

  const tapeKeys = new Set();
  let previousTime = Infinity;
  for (const trade of first.tape) {
    assert.ok(!tapeKeys.has(trade.eventKey), "unique event key");
    tapeKeys.add(trade.eventKey);
    assert.ok(trade.eventKey.startsWith("replay:all:5m:gainers:"));
    assert.ok(trade.blockTime <= first.asOf);
    assert.ok(trade.blockTime <= previousTime, "newest first");
    previousTime = trade.blockTime;
    assert.ok(trade.signature.length >= 64);
    assert.ok(trade.mintIn !== trade.mintOut);
    assert.ok(trade.symbolIn.length > 0 && trade.symbolOut.length > 0);
    assert.ok(typeof trade.rawAmountIn === "string" && trade.rawAmountIn.length > 0);
    assert.ok(typeof trade.rawAmountOut === "string" && trade.rawAmountOut.length > 0);
    assert.ok(trade.usdAmount !== null && trade.usdAmount > 0);
    assert.equal(trade.isPriced, true);
    assert.ok(trade.uiAmountIn > 0 && trade.uiAmountOut > 0);
  }

  for (const group of first.groups) {
    assert.ok(group.id.length > 0 && group.label.length > 0);
    assert.ok(group.benchmark.length > 0);
    assert.ok(group.eligible > 0 && group.volumeUsd > 0);
  }
});

test("window, ranking and market controls produce deterministic transformed snapshots", () => {
  const base = buildReplaySnapshot(selection(), NOW);

  for (const window of REPLAY_WINDOWS) {
    const snap = buildReplaySnapshot(selection({ window }), NOW);
    assert.equal(snap.window, window);
    assert.equal(snap.subscriptionId, `replay-all-${window}-gainers`);
    assert.equal(snap.asOf, NOW);
    assert.equal(snap.rows.length, base.rows.length);
    if (window !== "5m") assert.notEqual(snap.seq, base.seq);
    assert.ok(snap.coverageStart < NOW);
  }

  const volumes = REPLAY_WINDOWS.map(
    (window) => buildReplaySnapshot(selection({ window }), NOW).venueVolumeUsd,
  );
  for (let i = 1; i < volumes.length; i++) {
    assert.ok(volumes[i] > volumes[i - 1], "longer window has more volume");
  }
  const swaps = REPLAY_WINDOWS.map(
    (window) => buildReplaySnapshot(selection({ window }), NOW).totalExecutions,
  );
  for (let i = 1; i < swaps.length; i++) {
    assert.ok(swaps[i] > swaps[i - 1], "longer window has more swaps");
  }
  const baseSol = base.rows.find((row) => row.symbol === "SOL");
  const longSol = buildReplaySnapshot(selection({ window: "6h" }), NOW).rows.find(
    (row) => row.symbol === "SOL",
  );
  assert.ok(longSol && baseSol);
  assert.ok(Math.abs(longSol.returnPct) > Math.abs(baseSol.returnPct));
  assert.ok(longSol.volumeUsd > baseSol.volumeUsd);

  for (const ranking of REPLAY_RANKINGS) {
    const snap = buildReplaySnapshot(selection({ ranking }), NOW);
    assert.equal(snap.ranking, ranking);
    assert.equal(snap.subscriptionId, `replay-all-5m-${ranking}`);
    assert.equal(snap.cards.length, 6);
    assert.equal(new Set(snap.rows.map((row) => row.mint)).size, snap.rows.length);
    for (let i = 1; i < snap.rows.length; i++) {
      const prev = snap.rows[i - 1];
      const curr = snap.rows[i];
      if (ranking === "gainers") {
        assert.ok((prev.returnPct ?? -Infinity) >= (curr.returnPct ?? -Infinity));
      } else if (ranking === "losers") {
        assert.ok((prev.returnPct ?? Infinity) <= (curr.returnPct ?? Infinity));
      } else if (ranking === "most_traded") {
        assert.ok(prev.volumeUsd >= curr.volumeUsd);
      } else {
        assert.ok(prev.netFlowUsd <= curr.netFlowUsd);
      }
    }
  }
  const rankedSnapshots = REPLAY_RANKINGS.map((ranking) =>
    buildReplaySnapshot(selection({ ranking }), NOW),
  );
  assert.notDeepEqual(rankedSnapshots[0].rows, rankedSnapshots[1].rows);
  assert.notDeepEqual(rankedSnapshots[2].rows, rankedSnapshots[3].rows);

  const protocols = replayFixtureProtocols();
  assert.ok(protocols.includes("meteora"));
  assert.ok(protocols.includes("orca"));
  assert.ok(protocols.includes("raydium"));
  const venueFamilies = {
    meteora: ["meteora", "dlmm", "damm_v2", "dlmm_pro", "dbc", "damm_v1"],
    orca: ["orca", "orca_whirlpool", "orca_wavebreak", "orca_swap_v2"],
    raydium: ["raydium", "raydium_cpmm", "raydium_clmm", "raydium_amm_v4"],
    pumpswap: ["pumpswap"],
  };
  for (const protocol of protocols) {
    const snap = buildReplaySnapshot(selection({ market: protocol }), NOW);
    assert.equal(snap.market, protocol);
    assert.equal(snap.subscriptionId, `replay-${protocol}-5m-gainers`);
    assert.ok(snap.rows.length > 0 && snap.rows.length < base.rows.length);
    assert.equal(snap.cards.length, 6);
    assert.equal(snap.searchUniverse.length, snap.rows.length);
    assert.equal(snap.breadth.eligible, snap.rows.length);
    const allowed = venueFamilies[protocol] ?? [];
    for (const row of snap.rows) {
      assert.ok(
        row.venues.some((venue) => allowed.includes(venue)),
        `${row.symbol} belongs to ${protocol}`,
      );
    }
    assert.ok(snap.tape.every((trade) => trade.eventKey.includes(`:${protocol}:`)));
    assert.notEqual(snap.venue, base.venue);
  }
});

test("token detail derives from fixture searchUniverse and tape", () => {
  const snap = buildReplaySnapshot(selection(), NOW);
  for (const row of snap.searchUniverse) {
    const detail = buildReplayTokenDetail(snap, row.mint);
    assert.ok(detail, `detail for ${row.symbol}`);
    assert.equal(detail.mint, row.mint);
    assert.equal(detail.symbol, row.symbol);
    assert.equal(detail.window, snap.window);
    assert.equal(detail.asOf, snap.asOf);
    assert.equal(detail.priceUsd, row.priceUsd);
    assert.equal(detail.returnPct, row.returnPct);
    assert.equal(detail.volumeUsd, row.volumeUsd);
    assert.equal(detail.swapsCount, row.swaps);
    assert.ok(detail.distinctTradersCount > 0);
    assert.equal(detail.ohlcv.length, 24);
    for (let i = 0; i < detail.ohlcv.length; i++) {
      const candle = detail.ohlcv[i];
      assert.ok(candle.high >= Math.max(candle.open, candle.close));
      assert.ok(candle.low <= Math.min(candle.open, candle.close));
      assert.ok(candle.volumeUsd > 0 && candle.swaps > 0);
      if (i > 0) assert.ok(candle.time > detail.ohlcv[i - 1].time);
    }
    assert.ok(detail.poolContributions.length > 0);
    for (const pool of detail.poolContributions) {
      assert.equal(pool.tokenXMint, row.mint);
      assert.ok(pool.pairLabel.includes(row.symbol));
      assert.ok(pool.volumeUsd > 0);
    }
    assert.ok(detail.recentSwaps.length > 0);
    for (const trade of detail.recentSwaps) {
      assert.ok(trade.mintIn === row.mint || trade.mintOut === row.mint);
      assert.ok(snap.tape.some((entry) => entry.eventKey === trade.eventKey));
    }
  }
  assert.equal(buildReplayTokenDetail(snap, "missing-mint"), null);
  assert.equal(buildReplayTokenDetail(snap, ""), null);

  const scoped = buildReplaySnapshot(selection({ market: "orca", window: "1h", ranking: "losers" }), NOW);
  const scopedRow = scoped.searchUniverse[0];
  const scopedDetail = buildReplayTokenDetail(scoped, scopedRow.mint);
  assert.ok(scopedDetail);
  assert.equal(scopedDetail.window, "1h");
  assert.ok(scopedDetail.ohlcv.length === 24);
});

test("replay timestamps stay fresh and retiming matches a fresh build", () => {
  const fixed = buildReplaySnapshot(selection(), REPLAY_FIXTURE_EPOCH);
  const retimed = retimeReplaySnapshot(fixed, NOW);
  const fresh = buildReplaySnapshot(selection(), NOW);
  assert.deepEqual(retimed, fresh);
  assert.equal(retimed.asOf, NOW);
  assert.equal(retimed.coverageStart, fixed.coverageStart + (NOW - REPLAY_FIXTURE_EPOCH));
  assert.equal(retimed.telemetry?.lastCoveredBlockTime, NOW);
  assert.equal(retimed.telemetry?.coverageStartTime, fresh.coverageStart);
  assert.equal(retimed.tape[0].blockTime, fixed.tape[0].blockTime + (NOW - REPLAY_FIXTURE_EPOCH));
  assert.equal(retimed.tape[0].blockTime, NOW - 2);
  assert.ok(retimed.tape[0].blockTime < NOW);
  assert.equal(retimeReplaySnapshot(fixed, REPLAY_FIXTURE_EPOCH), fixed);
  assert.ok(retimed.tape.every((trade) => trade.blockTime <= retimed.asOf));

  const later = buildReplaySnapshot(selection(), NOW + 5000);
  assert.ok(later.tape[0].blockTime > fresh.tape[0].blockTime);
  assert.deepEqual(
    later.rows.map((row) => row.mint),
    fresh.rows.map((row) => row.mint),
    "clock ticks do not reorder rows",
  );
});

test("fixture programs and replay path require no live backend or socket", async () => {
  const ids = new Set();
  const protocols = new Set();
  for (const program of REPLAY_FIXTURE_PROGRAMS) {
    assert.ok(!ids.has(program.id));
    ids.add(program.id);
    protocols.add(program.protocol);
    assert.ok(program.label.length > 0);
    assert.ok(program.programId.length > 0);
  }
  assert.ok(protocols.size >= 3);
  assert.deepEqual([...protocols].sort(), [...replayFixtureProtocols()].sort());

  const previous = { fetch: globalThis.fetch, WebSocket: globalThis.WebSocket };
  let liveCalls = 0;
  globalThis.fetch = () => {
    liveCalls += 1;
    throw new Error("fixture path attempted a live request");
  };
  globalThis.WebSocket = class {
    constructor() {
      liveCalls += 1;
      throw new Error("fixture path attempted a live socket");
    }
  };
  try {
    const snap = buildReplaySnapshot(selection({ market: "meteora", window: "15m", ranking: "most_traded" }), NOW);
    retimeReplaySnapshot(snap, NOW + 4000);
    buildReplayTokenDetail(snap, snap.searchUniverse[0].mint);
  } finally {
    globalThis.fetch = previous.fetch;
    globalThis.WebSocket = previous.WebSocket;
  }
  assert.equal(liveCalls, 0);

  const replaySource = await readFile(
    new URL("../src/lib/orderblock/replay.ts", import.meta.url),
    "utf8",
  );
  assert.ok(!/\bfetch\s*\(/.test(replaySource), "replay fixture has no fetch");
  assert.ok(!/new\s+WebSocket/.test(replaySource), "replay fixture has no WebSocket");
  assert.ok(!/\/api\/v1/.test(replaySource), "replay fixture has no backend API");
  assert.ok(!/\/ready/.test(replaySource) && !/\/health/.test(replaySource));

  const appSource = await readFile(
    new URL("../src/components/orderblock/orderblock-app.tsx", import.meta.url),
    "utf8",
  );
  const fixtureGuards = appSource.match(/if \(isFixtureMode\) return;/g) ?? [];
  assert.ok(fixtureGuards.length >= 2, "catalog fetch and socket effect are skipped in fixture mode");
  const catalogGuard = appSource.indexOf("if (isFixtureMode) return;");
  const marketFetch = appSource.indexOf('fetch("/api/v1/markets"');
  assert.ok(catalogGuard >= 0 && marketFetch > catalogGuard, "market catalog fetch is guarded");
  const socketGuard = appSource.indexOf("if (isFixtureMode) return;", catalogGuard + 1);
  const socketClient = appSource.indexOf("new MeteoraSocketClient");
  assert.ok(socketGuard > catalogGuard && socketClient > socketGuard, "socket creation is guarded");
  assert.ok(appSource.includes("buildReplayTokenDetail"));

  const pageSource = await readFile(
    new URL("../src/app/page.tsx", import.meta.url),
    "utf8",
  );
  const branchStart = pageSource.indexOf("if (isFixtureMode) {");
  const branchEnd = pageSource.indexOf("const [initialSnapshot, programs]", branchStart);
  assert.ok(branchStart >= 0 && branchEnd > branchStart, "page has fixture branch before live loads");
  const branch = pageSource.slice(branchStart, branchEnd);
  assert.ok(branch.includes("buildReplaySnapshot"));
  assert.ok(branch.includes("REPLAY_FIXTURE_PROGRAMS"));
  assert.ok(!branch.includes("loadMarketData"));

  const terminalSource = await readFile(
    new URL("../src/components/orderblock/terminal.tsx", import.meta.url),
    "utf8",
  );
  assert.ok(terminalSource.includes("FIXTURE PREVIEW — NOT LIVE MAINNET DATA"));
});
