"use client";

import type {
  ClientWsMessage,
  DeltaPayload,
  FeedConnectionState,
  RankingMode,
  ServerWsMessage,
  SnapshotPayload,
  TimeWindow,
  TokenDetailPayload,
  TokenRow,
  TradeTapeItem,
} from "@/types/meteora";

const MAX_TAPE_ITEMS = 400;

export interface LiveTerminalState {
  connectionState: FeedConnectionState;
  lastUpdatedAt: number | null;
  lastError: string | null;
  snapshot: SnapshotPayload | null;
  detail: TokenDetailPayload | null;
  reconnectAttempt: number;
}

type StateListener = (state: LiveTerminalState) => void;

function applyDeltaToSnapshot(prev: SnapshotPayload, delta: DeltaPayload): SnapshotPayload {
  const rowMap = new Map<string, TokenRow>();
  for (const row of prev.rows) {
    rowMap.set(row.mint, row);
  }
  for (const mint of delta.removals) {
    rowMap.delete(mint);
  }
  for (const row of delta.upserts) {
    rowMap.set(row.mint, row);
  }

  const nextRows = [...rowMap.values()].sort((a, b) => a.rank - b.rank);

  return {
    ...prev,
    seq: delta.seq,
    asOf: delta.asOf,
    coverageStart: delta.coverageStart === undefined ? prev.coverageStart : delta.coverageStart,
    completeness: delta.completeness ?? prev.completeness,
    telemetry: delta.telemetry ?? prev.telemetry,
    pricedFraction: delta.pricedFraction ?? prev.pricedFraction,
    venueVolumeUsd: delta.venueVolumeUsd ?? prev.venueVolumeUsd,
    venueBuyShare: delta.venueBuyShare === undefined ? prev.venueBuyShare : delta.venueBuyShare,
    totalExecutions: delta.totalExecutions ?? prev.totalExecutions,
    uniqueSignatures: delta.uniqueSignatures ?? prev.uniqueSignatures,
    breadth: delta.breadth ?? prev.breadth,
    groups: delta.groups ?? prev.groups,
    pulsePoints: delta.pulsePoints ?? prev.pulsePoints,
    rows: nextRows,
    cards: delta.cards ?? prev.cards,
    searchUniverse: delta.searchUniverse ?? prev.searchUniverse,
  };
}

function mergeTrades(existing: TradeTapeItem[], incoming: TradeTapeItem[]): TradeTapeItem[] {
  const seen = new Set<string>();
  const merged: TradeTapeItem[] = [];
  for (const item of [...incoming, ...existing]) {
    if (seen.has(item.eventKey)) continue;
    seen.add(item.eventKey);
    merged.push(item);
  }
  merged.sort((a, b) => b.blockTime - a.blockTime || b.slot - a.slot || b.eventOrdinal - a.eventOrdinal);
  return merged.slice(0, MAX_TAPE_ITEMS);
}

export class MeteoraSocketClient {
  onTapeReset?: (tape: TradeTapeItem[]) => void;
  onTrades?: (trades: TradeTapeItem[]) => void;
  private ws: WebSocket | null = null;
  private listeners = new Set<StateListener>();
  private state: LiveTerminalState = {
    connectionState: "connecting",
    lastUpdatedAt: null,
    lastError: null,
    snapshot: null,
    detail: null,
    reconnectAttempt: 0,
  };

  private market: string;
  private window: TimeWindow = "5m";
  private ranking: RankingMode = "gainers";
  private search: string = "";
  private inspectedMint: string | null = null;

  private activeRequestId: string | null = null;
  private activeSubscriptionId: string | null = null;
  private activeInspectRequestId: string | null = null;
  private reqCounter = 0;
  private restRequestId = 0;

  private publishTimer: ReturnType<typeof setTimeout> | null = null;
  private reconnectAttempt = 0;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private pingTimer: ReturnType<typeof setInterval> | null = null;
  private restPollTimer: ReturnType<typeof setInterval> | null = null;
  private closed = false;
  private resetTapeOnNextSnapshot = false;
  private readonly compactDeltas: boolean;

  constructor(
    initialSnapshot?: SnapshotPayload | null,
    initialMarket = "meteora",
    options: { compactDeltas?: boolean } = {},
  ) {
    this.market = initialSnapshot?.market ?? initialMarket;
    this.compactDeltas = options.compactDeltas ?? true;
    if (initialSnapshot) {
      this.window = initialSnapshot.window;
      this.ranking = initialSnapshot.ranking;
      this.state.snapshot = initialSnapshot;
      this.state.connectionState = initialSnapshot.completeness;
    }
  }

  subscribeListener(fn: StateListener): () => void {
    this.listeners.add(fn);
    fn(this.state);
    return () => {
      this.listeners.delete(fn);
    };
  }

  private publish = () => {
    if (this.publishTimer) clearTimeout(this.publishTimer);
    this.publishTimer = null;
    for (const listener of this.listeners) listener(this.state);
  };

  // Advance the sequence immediately. Deliver adjacent delta and trade messages
  // together, without postponing the deadline when another message arrives.
  private emit(partial: Partial<LiveTerminalState>, batch = false) {
    this.state = { ...this.state, ...partial };
    if (!batch) this.publish();
    else this.publishTimer ??= setTimeout(this.publish, 64);
  }

  private nextRequestId(prefix: string): string {
    this.reqCounter += 1;
    return `${prefix}-${this.reqCounter}-${Date.now()}`;
  }

  connect() {
    if (typeof window === "undefined") return;
    this.closed = false;
    if (!this.state.snapshot) {
      void this.fetchRestSnapshot();
    }
    this.openSocket();
  }

  disconnect() {
    this.closed = true;
    this.restRequestId++;
    if (this.publishTimer) clearTimeout(this.publishTimer);
    this.publishTimer = null;
    this.stopRestFallback();
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (this.pingTimer) {
      clearInterval(this.pingTimer);
      this.pingTimer = null;
    }
    if (this.ws) {
      try {
        this.ws.close(1000, "client unmount");
      } catch {
        // ignore close errors
      }
      this.ws = null;
    }
  }

  setSubscription(next: {
    market?: string;
    window?: TimeWindow;
    ranking?: RankingMode;
    search?: string;
    mint?: string | null;
  }) {
    let resubscribe = false;
    if (next.market && next.market !== this.market) {
      this.market = next.market;
      this.inspectedMint = null;
      this.activeInspectRequestId = null;
      this.resetTapeOnNextSnapshot = true;
      this.emit({ snapshot: null, detail: null, connectionState: "synchronizing" });
      resubscribe = true;
    }
    if (next.window && next.window !== this.window) {
      this.window = next.window;
      this.inspectedMint = null;
      this.resetTapeOnNextSnapshot = true;
      this.emit({ detail: null, connectionState: "synchronizing" });
      resubscribe = true;
    }
    if (next.ranking && next.ranking !== this.ranking) {
      this.ranking = next.ranking;
      this.inspectedMint = null;
      this.activeInspectRequestId = null;
      this.emit({ detail: null, connectionState: "synchronizing" });
      resubscribe = true;
    }
    if (next.search !== undefined && next.search !== this.search) {
      this.search = next.search;
      resubscribe = true;
    }
    if (next.mint !== undefined) {
      this.inspectedMint = next.mint;
      if (!next.mint) {
        this.emit({ detail: null });
      }
    }

    if (resubscribe) {
      this.sendSubscribe();
      if (this.ws?.readyState !== WebSocket.OPEN) {
        void this.fetchRestSnapshot();
      }
    } else if (next.mint) {
      this.inspectMint(next.mint);
    }
  }

  private startRestFallback() {
    if (this.closed || this.restPollTimer || typeof window === "undefined") return;
    void this.fetchRestSnapshot();
    this.restPollTimer = setInterval(() => {
      if (this.ws?.readyState === WebSocket.OPEN) {
        this.stopRestFallback();
        return;
      }
      void this.fetchRestSnapshot();
    }, 3000);
  }

  private stopRestFallback() {
    if (this.restPollTimer) {
      clearInterval(this.restPollTimer);
      this.restPollTimer = null;
    }
  }

  private async fetchRestSnapshot() {
    const request = ++this.restRequestId;
    try {
      const qs = new URLSearchParams({
        market: this.market,
        window: this.window,
        ranking: this.ranking,
      });
      if (this.search.trim()) qs.set("search", this.search.trim());
      const res = await fetch(`/api/v1/snapshot?${qs.toString()}`, {
        cache: "no-store",
      });
      if (!res.ok || this.closed) return;
      const data = (await res.json()) as SnapshotPayload;
      if (request !== this.restRequestId || this.activeSubscriptionId) return;
      if (data.market !== this.market || data.window !== this.window || data.ranking !== this.ranking) return;
      const priorTape = this.resetTapeOnNextSnapshot ? [] : (this.state.snapshot?.tape ?? []);
      this.resetTapeOnNextSnapshot = false;
      const tape = mergeTrades(data.tape, priorTape);
      this.onTapeReset?.(tape);
      this.emit({
        snapshot: { ...data, tape },
        connectionState: data.completeness,
        lastUpdatedAt: Date.now(),
        lastError: null,
      });
    } catch {
      // Ignore transient REST fallback errors while reconnecting
    }
  }

  inspectMint(mint: string | null) {
    this.inspectedMint = mint;
    if (!mint) {
      this.activeInspectRequestId = null;
      this.emit({ detail: null });
      return;
    }
    if (!this.activeSubscriptionId) return;
    const reqId = this.nextRequestId("ins");
    this.activeInspectRequestId = reqId;
    this.send({
      type: "inspect",
      requestId: reqId,
      mint,
      window: this.window,
    });
  }

  private getWsUrl(): string {
    const explicit = process.env.NEXT_PUBLIC_WS_URL;
    if (explicit) return explicit;
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const hostname = window.location.hostname;
    const isLocalHost = hostname === "localhost" || hostname === "127.0.0.1" || hostname === "::1";
    // Local Rust binds IPv4; pin the socket to IPv4 to avoid localhost resolving to Next on IPv6.
    if (isLocalHost && (window.location.port === "3000" || window.location.port === "3001")) {
      return `${proto}//127.0.0.1:3000/ws`;
    }
    return `${proto}//${window.location.host}/ws`;
  }

  private openSocket() {
    if (this.closed) return;
    if (this.ws && (this.ws.readyState === WebSocket.OPEN || this.ws.readyState === WebSocket.CONNECTING)) {
      return;
    }

    if (!this.state.snapshot) this.emit({ connectionState: "connecting" });

    const socket = new WebSocket(this.getWsUrl());
    this.ws = socket;

    let lastMessage = Date.now();
    socket.onopen = () => {
      if (socket !== this.ws || this.closed) return;
      lastMessage = Date.now();
      this.reconnectAttempt = 0;
      this.emit({ lastError: null, connectionState: "synchronizing", reconnectAttempt: 0 });
      this.sendSubscribe();

      if (this.pingTimer) clearInterval(this.pingTimer);
      this.pingTimer = setInterval(() => {
        if (socket.readyState === WebSocket.OPEN) {
          // The server sends a heartbeat every 15s, including on idle markets.
          if (Date.now() - lastMessage > 35000) {
            socket.close(4000, "Feed heartbeat timeout");
            return;
          }
          this.send({ type: "ping", requestId: null });
        }
      }, 20_000);
    };

    socket.onmessage = (event) => {
      if (socket !== this.ws || this.closed) return;
      try {
        const msg = JSON.parse(String(event.data)) as ServerWsMessage;
        lastMessage = Date.now();
        this.handleMessage(msg);
      } catch {
        // Ignore malformed frame
      }
    };

    socket.onerror = () => {
      if (socket !== this.ws || this.closed) return;
      this.startRestFallback();
      this.emit({
        connectionState: "disconnected",
        lastError: "WebSocket transport error",
      });
    };

    socket.onclose = () => {
      if (socket !== this.ws || this.closed) return;
      this.activeSubscriptionId = null;
      if (this.pingTimer) {
        clearInterval(this.pingTimer);
        this.pingTimer = null;
      }
      this.ws = null;

      this.startRestFallback();
      this.reconnectAttempt = Math.min(this.reconnectAttempt + 1, 7);
      this.emit({
        connectionState: "disconnected",
        reconnectAttempt: this.reconnectAttempt,
      });
      const baseMs = Math.min(500 * 2 ** this.reconnectAttempt, 15_000);
      const jitter = Math.floor(Math.random() * 450);
      this.reconnectTimer = setTimeout(() => this.openSocket(), baseMs + jitter);
    };
  }

  retryNow() {
    if (this.closed) return;
    if (this.reconnectTimer) {
      clearTimeout(this.reconnectTimer);
      this.reconnectTimer = null;
    }
    if (this.ws) {
      const previous = this.ws;
      this.ws = null;
      try {
        previous.close();
      } catch {
        // ignore close errors
      }
    }
    this.reconnectAttempt = 0;
    this.emit({ connectionState: "synchronizing", lastError: null, reconnectAttempt: 0 });
    this.openSocket();
    this.startRestFallback();
  }

  private sendSubscribe() {
    const reqId = this.nextRequestId("sub");
    this.activeRequestId = reqId;
    if (this.state.connectionState !== "synchronizing") this.emit({ connectionState: "synchronizing" });
    this.activeSubscriptionId = null;
    this.activeInspectRequestId = this.inspectedMint ? reqId : null;
    this.restRequestId++;
    this.send({
      type: "subscribe",
      requestId: reqId,
      market: this.market,
      window: this.window,
      ranking: this.ranking,
      mint: this.inspectedMint,
      search: this.search.trim() ? this.search.trim() : null,
      compactDeltas: this.compactDeltas,
    });
  }

  private send(msg: ClientWsMessage) {
    if (this.ws?.readyState === WebSocket.OPEN) {
      this.ws.send(JSON.stringify(msg));
    }
  }

  private handleMessage(msg: ServerWsMessage) {
    const now = Date.now();
    switch (msg.type) {
      case "snapshot": {
        if (msg.requestId !== this.activeRequestId || msg.market !== this.market ||
            msg.window !== this.window || msg.ranking !== this.ranking) {
          return; // Discard late snapshot from superseded window/ranking subscription
        }
        this.stopRestFallback();
        this.activeSubscriptionId = msg.subscriptionId;
        const priorTape = this.resetTapeOnNextSnapshot ? [] : (this.state.snapshot?.tape ?? []);
        this.resetTapeOnNextSnapshot = false;
        const tape = mergeTrades(msg.tape, priorTape);
        this.onTapeReset?.(tape);
        this.emit({
          snapshot: { ...msg, tape },
          connectionState: msg.completeness,
          lastUpdatedAt: now,
          lastError: null,
        });
        return;
      }
      case "delta": {
        if (msg.subscriptionId !== this.activeSubscriptionId) {
          return;
        }
        const current = this.state.snapshot;
        if (!current) return;
        if (msg.seq <= current.seq) return;
        if (msg.prevSeq !== current.seq) {
          // Sequence gap -> request fresh snapshot
          this.sendSubscribe();
          return;
        }
        const updated = applyDeltaToSnapshot(current, msg);
        this.emit({
          snapshot: updated,
          connectionState: msg.completeness ?? current.completeness,
          lastUpdatedAt: now,
        }, true);
        return;
      }
      case "trades": {
        if (msg.subscriptionId !== this.activeSubscriptionId) {
          return;
        }
        const current = this.state.snapshot;
        if (!current) return;
        const seen = new Set(current.tape.map(item => item.eventKey));
        const fresh = msg.trades.filter(item => {
          if (seen.has(item.eventKey)) return false;
          seen.add(item.eventKey);
          return true;
        });
        if (!fresh.length) return;
        this.onTrades?.(fresh);
        // Dedicated tape consumers paint independently of the ranking tree.
        // Keep history for reconnects without publishing a full React update.
        if (this.onTapeReset && this.onTrades) {
          this.state = { ...this.state, snapshot: { ...current, tape: fresh.concat(current.tape).slice(0, MAX_TAPE_ITEMS) }, lastUpdatedAt: now };
          return;
        }
        this.emit({
          snapshot: {
            ...current,
            tape: mergeTrades(current.tape, msg.trades),
          },
          lastUpdatedAt: now,
        }, true);
        return;
      }
      case "detail": {
        if (msg.subscriptionId !== this.activeSubscriptionId || msg.requestId !== this.activeInspectRequestId) {
          return;
        }
        this.emit({
          detail: msg.detail,
          lastUpdatedAt: now,
        });
        return;
      }
      case "heartbeat":
        return;
      case "resync_required": {
        if (!this.activeSubscriptionId || msg.subscriptionId === this.activeSubscriptionId) {
          this.sendSubscribe();
        }
        return;
      }
      case "error": {
        this.emit({ lastError: msg.message });
      }
    }
  }
}
