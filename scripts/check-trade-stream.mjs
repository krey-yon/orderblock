import assert from "node:assert/strict";
import test from "node:test";
import { TradeStream } from "../src/lib/orderblock/trade-stream.ts";

function batch(first, count) {
  return Array.from({ length: count }, (_, i) => ({
    eventKey: String(first + count - i - 1),
    mintIn: "SOL",
    mintOut: "token",
  }));
}

test("25 trades/s in batches are released once, in order, alongside the tape", () => {
  const stream = new TradeStream([]);
  const seen = [];
  for (let t = 0; t < 6000; t += 10) {
    if (t % 200 === 0) stream.push(batch(t / 40, 5), t);
    const trades = stream.advance(t);
    seen.push(...trades);
    if (t >= 1000) assert.equal(stream.getRate(), 25);
    assert.equal(stream.getLast("token"), stream.getTape()[0]);
  }
  assert.deepEqual(seen, batch(0, 150).reverse());
  stream.advance(7000);
  assert.equal(stream.getRate(), 0);
});

test("bounded burst catch-up, subscription changes and history never replay old trades", () => {
  const stream = new TradeStream([]);
  stream.push(batch(0, 600), 10);
  assert.equal(stream.advance(250).length, 400);
  assert.deepEqual(stream.getTape(), batch(200, 400));
  assert.equal(stream.getRate(), 600);
  stream.push(batch(600, 150), 300);
  stream.reset(batch(0, 1));
  assert.deepEqual(stream.advance(1000), []);
  assert.equal(stream.getRate(), 0);
  assert.equal(stream.getLast("token").eventKey, "0");
});
