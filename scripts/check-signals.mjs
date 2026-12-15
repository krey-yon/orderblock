import assert from "node:assert/strict";
import test from "node:test";
import {
  computeMarketSignals,
  formatEnsemble,
} from "../src/lib/orderblock/signals.ts";

function row(i, returnPct, volumeUsd, extra = {}) {
  return {
    mint: `m${i}`,
    returnPct,
    volumeUsd,
    liquidityUsd: 100_000,
    priceUsd: 1,
    vwapUsd: 1,
    sparkline: [1, 1, 1, 1],
    netFlowUsd: returnPct,
    ...extra,
  };
}

function snapshot(rows, breadth) {
  return { rows, searchUniverse: [], breadth };
}

const BREADTH_CROWDED = { advancing: 9, declining: 1 };
const BREADTH_BALANCED = { advancing: 5, declining: 5 };

function tenRows() {
  return [-5, -4, -3, -2, -1, 1, 2, 3, 4, 5].map((ret, i) =>
    row(i, ret, (i + 1) * 10),
  );
}

test("crowded tape marks the consensus side late and cuts its contrarian score", () => {
  const market = computeMarketSignals(
    snapshot(tenRows(), BREADTH_CROWDED),
  );
  assert.equal(market.crowdedSide, "bull");
  assert.equal(market.skew, 0.8);
  assert.equal(market.sample, 10);

  const bull = market.rows.get("m9");
  const bear = market.rows.get("m0");
  assert.ok(bull.flags.includes("late"));
  assert.ok(!bear.flags.includes("late"));
  assert.ok(bull.contrarian < bear.contrarian);
});

test("volume confirms a big move and flags a big move on thin volume as a trap", () => {
  const market = computeMarketSignals(
    snapshot(tenRows(), BREADTH_BALANCED),
  );
  const thin = market.rows.get("m0");
  const heavy = market.rows.get("m9");
  assert.ok(thin.flags.includes("trap"));
  assert.ok(!thin.flags.includes("confirmed"));
  assert.ok(heavy.flags.includes("confirmed"));
  assert.ok(!heavy.flags.includes("trap"));
});

test("ensemble follows direction, stays bounded, and agrees less when stretched", () => {
  const rows = tenRows();
  rows[1] = { ...rows[1], priceUsd: 2, vwapUsd: 1, sparkline: [0.9, 1, 1.1, 1.05] };
  const market = computeMarketSignals(snapshot(rows, BREADTH_BALANCED));

  for (const signals of market.rows.values()) {
    assert.ok(signals.ensemble >= -1 && signals.ensemble <= 1);
  }
  assert.ok(market.rows.get("m9").ensemble > 0);
  assert.ok(market.rows.get("m0").ensemble < 0);

  const stretched = market.rows.get("m1");
  assert.ok(stretched.flags.includes("stretched"));
  assert.ok(stretched.stretchZ > 2);
  assert.ok(stretched.timing < 0.5);
});

test("balanced breadth never reports a crowded side", () => {
  const market = computeMarketSignals(
    snapshot(tenRows(), BREADTH_BALANCED),
  );
  assert.equal(market.crowdedSide, null);
  assert.equal(market.skew, 0);
});

test("formatEnsemble signs, clamps and rounds", () => {
  assert.equal(formatEnsemble(0.62), "+0.62");
  assert.equal(formatEnsemble(-0.3), "−0.30");
  assert.equal(formatEnsemble(2), "+1.00");
  assert.equal(formatEnsemble(-2), "−1.00");
});
