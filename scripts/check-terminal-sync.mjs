import assert from "node:assert/strict";
import test from "node:test";
import { setTimeout as wait } from "node:timers/promises";
import { MeteoraSocketClient } from "../src/lib/ws/meteora-socket.ts";

test("terminal pairs adjacent messages and recovers from gaps and late subscriptions", async t => {
  const initial = {
    window: "5m", market: "all", ranking: "gainers", completeness: "current",
    seq: 1, rows: [], tape: [], coverageStart: 7, venueBuyShare: 0.4,
    breadth: { advancing: 2 }, groups: [{ id: "old-group" }], pulsePoints: [1],
    cards: [{ mint: "card" }], searchUniverse: [{ mint: "search" }],
    telemetry: { pendingCount: 1 }, pricedFraction: 0.75, venueVolumeUsd: 10,
    totalExecutions: 3, uniqueSignatures: 2,
  };
  const states = [];
  const trades = [];
  const sent = [];
  const sockets = [];
  const previous = { WebSocket: globalThis.WebSocket, window: globalThis.window };
  globalThis.window = { location: new URL("http://localhost:3001") };
  globalThis.WebSocket = class {
    static OPEN = 1;
    readyState = 1;
    constructor() { sockets.push(this); }
    send(payload) { sent.push(JSON.parse(payload)); }
    close() { this.readyState = 3; }
    receive(data) { this.onmessage({ data: JSON.stringify(data) }); }
  };
  const client = new MeteoraSocketClient(initial);
  t.after(() => {
    client.disconnect();
    Object.assign(globalThis, previous);
  });
  client.subscribeListener(state => states.push(state));
  client.onTrades = batch => trades.push(...batch);
  client.connect();
  const socket = sockets[0];
  socket.onopen();
  assert.equal(sent.at(-1).compactDeltas, true);
  const snapshot = { ...initial, type: "snapshot", requestId: sent.at(-1).requestId, subscriptionId: "first" };
  socket.receive(snapshot);
  const count = states.length;
  const delta = {
    type: "delta", subscriptionId: "first", prevSeq: 1, seq: 2,
    upserts: [], removals: [], completeness: "current",
  };
  const print = { eventKey: "unique", blockTime: 10 };
  const tape = { type: "trades", subscriptionId: "first", seq: 2, trades: [print] };
  socket.receive(delta);
  socket.receive(tape);
  socket.receive(tape);
  socket.receive(delta);
  await wait(90);
  assert.equal(states.length, count + 1);
  assert.equal(states.at(-1).snapshot.seq, 2);
  assert.equal(states.at(-1).snapshot.coverageStart, 7);
  assert.equal(states.at(-1).snapshot.venueBuyShare, 0.4);
  assert.deepEqual(states.at(-1).snapshot.groups, initial.groups);
  assert.deepEqual(states.at(-1).snapshot.pulsePoints, initial.pulsePoints);
  assert.deepEqual(states.at(-1).snapshot.cards, initial.cards);
  assert.deepEqual(states.at(-1).snapshot.searchUniverse, initial.searchUniverse);
  assert.deepEqual(states.at(-1).snapshot.breadth, initial.breadth);
  assert.deepEqual(states.at(-1).snapshot.telemetry, initial.telemetry);
  assert.deepEqual(states.at(-1).snapshot.tape, [print]);
  assert.deepEqual(trades, [print]);

  socket.receive({ ...delta, seq: 4, prevSeq: 3 });
  assert.equal(sent.length, 2);
  socket.receive({ type: "heartbeat" });
  assert.equal(states.at(-1).connectionState, "synchronizing");
  client.setSubscription({ window: "15m" });
  socket.receive({ ...snapshot, requestId: sent[1].requestId, seq: 5 });
  assert.equal(states.at(-1).snapshot.seq, 2);
  socket.receive({ ...snapshot, window: "15m", requestId: sent.at(-1).requestId, subscriptionId: "second", seq: 6 });
  assert.equal(states.at(-1).snapshot.window, "15m");
  assert.equal(states.at(-1).connectionState, "current");
  sockets[0].receive({
    ...delta, subscriptionId: "second", prevSeq: 6, seq: 7,
    coverageStart: null, venueBuyShare: null, completeness: "partial",
  });
  await wait(90);
  assert.equal(states.at(-1).snapshot.coverageStart, null);
  assert.equal(states.at(-1).snapshot.venueBuyShare, null);
  assert.equal(states.at(-1).connectionState, "partial");

  client.disconnect();
  client.connect();
  sockets[1].onopen();
  socket.onclose();
  sockets[1].receive({ ...snapshot, window: "15m", requestId: sent.at(-1).requestId, seq: 7 });
  assert.equal(states.at(-1).snapshot.seq, 7);
});
