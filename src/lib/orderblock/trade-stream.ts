import type { TradeTapeItem } from "@/types/meteora";

const CAPACITY = 400;
const NOTIFY_INTERVAL_MS = 80;

// WS batches arrive newest first. Release them in execution order, with an
// upper bound on visual latency even if a whole block arrives in one frame.
export class TradeStream {
  private pending: { trade: TradeTapeItem; due: number }[] = [];
  private listeners = new Set<() => void>();
  private wakeListeners = new Set<() => void>();
  private arrivals: { time: number; count: number }[] = [];
  private latest = new Map<string, TradeTapeItem>();
  private rate = 0;
  private tape: TradeTapeItem[];
  private lastNotify = -Infinity;
  private dirty = false;

  constructor(initial: TradeTapeItem[]) {
    this.tape = initial;
    this.index(initial);
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  };
  subscribeWake = (listener: () => void) => {
    this.wakeListeners.add(listener);
    return () => { this.wakeListeners.delete(listener); };
  };
  getTape = () => this.tape;
  getRate = () => this.rate;
  getLast = (mint: string) => this.latest.get(mint);
  hasPendingWork = () => this.pending.length > 0 || this.arrivals.length > 0;

  private index(batch: TradeTapeItem[]) {
    for (let i = batch.length - 1; i >= 0; i--) {
      const trade = batch[i];
      this.latest.set(trade.mintIn, trade);
      this.latest.set(trade.mintOut, trade);
    }
    if (this.latest.size > CAPACITY * 2) {
      this.latest.clear();
      this.index(this.tape);
    }
  }

  reset = (tape: TradeTapeItem[]) => {
    this.pending = [];
    this.arrivals = [];
    this.rate = 0;
    this.latest.clear();
    this.tape = tape.slice(0, CAPACITY);
    this.index(this.tape);
    this.dirty = false;
    this.lastNotify = -Infinity;
    this.listeners.forEach(fn => fn());
  };

  push = (batch: TradeTapeItem[], now = performance.now()) => {
    if (!batch.length) return;
    this.arrivals.push({ time: now, count: batch.length });
    const start = Math.max(now, this.pending.at(-1)?.due ?? now);
    const count = Math.min(CAPACITY, batch.length);
    const step = Math.min(32, Math.max(0, now + 240 - start) / count);
    for (let i = count - 1; i >= 0; i--) {
      this.pending.push({ trade: batch[i], due: start + (count - i - 1) * step });
    }
    if (this.pending.length > CAPACITY) this.pending.splice(0, this.pending.length - CAPACITY);
    this.wakeListeners.forEach(fn => fn());
  };

  advance(now: number) {
    let n = 0;
    while (n < this.pending.length && this.pending[n].due <= now) n++;
    const batch = this.pending.splice(0, n).reverse().map(entry => entry.trade);
    if (batch.length) {
      this.tape = batch.concat(this.tape).slice(0, CAPACITY);
      this.index(batch);
    }
    while (this.arrivals.length && this.arrivals[0].time <= now - 1000) this.arrivals.shift();
    const rate = this.arrivals.reduce((sum, entry) => sum + entry.count, 0);
    if (batch.length || rate !== this.rate) {
      this.rate = rate;
      this.dirty = true;
    }
    // Pacing can release trades every frame; throttle React store notifications
    // so the tape panel updates smoothly without re-rendering at 60Hz.
    if (this.dirty && (now - this.lastNotify >= NOTIFY_INTERVAL_MS || !this.hasPendingWork())) {
      this.dirty = false;
      this.lastNotify = now;
      this.listeners.forEach(fn => fn());
    }
    return batch;
  }
}
