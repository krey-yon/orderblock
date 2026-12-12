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

const MAX_TAPE_ITEMS = 120;

export interface LiveTerminalState {
  connectionState: FeedConnectionState;
  lastUpdatedAt: number | null;
  lastError: string | null;
  snapshot: SnapshotPayload | null;
  detail: TokenDetailPayload | null;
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
    coverageStart: delta.coverageStart,
    completeness: delta.completeness,
    telemetry: delta.telemetry ?? prev.telemetry,
    pricedFraction: delta.pricedFraction,
    venueVolumeUsd: delta.venueVolumeUsd,
    venueBuyShare: delta.venueBuyShare,
    totalExecutions: delta.totalExecutions,
    uniqueSignatures: delta.uniqueSignatures,
    breadth: delta.breadth,
    groups: delta.groups,
    pulsePoints: delta.pulsePoints,
    rows: nextRows,
    cards: delta.cards,
    searchUniverse: delta.searchUniverse,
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
  onTrades?: (trades: TradeTapeItem[]) => void;
  private ws: WebSocket | null = null;
  private listeners = new Set<StateListener>();
  private state: LiveTerminalState = {
    connectionState: "connecting",
    lastUpdatedAt: null,
    lastError: null,
    snapshot: null,
    detail: null,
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

  private reconnectAttempt = 0;
  private reconnectTimer: ReturnType<typeof setTimeout> | null = null;
  private pingTimer: ReturnType<typeof setInterval> | null = null;
  private restPollTimer: ReturnType<typeof setInterval> | null = null;
  private closed = false;

  constructor(initialSnapshot?: SnapshotPayload | null, initialMarket = "meteora") {
    this.market = initialSnapshot?.market ?? initialMarket;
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

  private emit(partial: Partial<LiveTerminalState>) {
    this.state = { ...this.state, ...partial };
    for (const listener of this.listeners) {
      listener(this.state);
    }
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
      this.emit({ snapshot: null, detail: null, connectionState: "synchronizing" });
      resubscribe = true;
    }
    if (next.window && next.window !== this.window) {
      this.window = next.window;
      this.inspectedMint = null;
      this.emit({ detail: null });
      resubscribe = true;
    }
    if (next.ranking && next.ranking !== this.ranking) {
      this.ranking = next.ranking;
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
      this.emit({
        snapshot: data,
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

    this.emit({
      connectionState: this.state.snapshot ? "disconnected" : "connecting",
    });

    const socket = new WebSocket(this.getWsUrl());
    this.ws = socket;

    socket.onopen = () => {
      this.reconnectAttempt = 0;
      this.emit({ lastError: null });
      this.sendSubscribe();

      if (this.pingTimer) clearInterval(this.pingTimer);
      this.pingTimer = setInterval(() => {
        if (this.ws?.readyState === WebSocket.OPEN) {
          this.send({ type: "ping", requestId: null });
        }
      }, 20_000);
    };

    socket.onmessage = (event) => {
      try {
        const msg = JSON.parse(String(event.data)) as ServerWsMessage;
        this.handleMessage(msg);
      } catch {
        // Ignore malformed frame
      }
    };

    socket.onerror = () => {
      this.startRestFallback();
      this.emit({
        connectionState: this.state.snapshot ? this.state.snapshot.completeness : "disconnected",
        lastError: "WebSocket transport error",
      });
    };

    socket.onclose = () => {
      this.activeSubscriptionId = null;
      if (this.pingTimer) {
        clearInterval(this.pingTimer);
        this.pingTimer = null;
      }
      this.ws = null;
      if (this.closed) return;

      this.startRestFallback();
      this.emit({
        connectionState: this.state.snapshot ? this.state.snapshot.completeness : "disconnected",
      });
      this.reconnectAttempt = Math.min(this.reconnectAttempt + 1, 7);
      const baseMs = Math.min(500 * 2 ** this.reconnectAttempt, 15_000);
      const jitter = Math.floor(Math.random() * 450);
      this.reconnectTimer = setTimeout(() => this.openSocket(), baseMs + jitter);
    };
  }

  private sendSubscribe() {
    const reqId = this.nextRequestId("sub");
    this.activeRequestId = reqId;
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
        if (msg.requestId !== this.activeRequestId || msg.market !== this.market) {
          return; // Discard late snapshot from superseded window/ranking subscription
        }
        this.stopRestFallback();
        this.activeSubscriptionId = msg.subscriptionId;
        this.emit({
          snapshot: msg,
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
        if (msg.prevSeq !== current.seq && msg.seq !== current.seq) {
          // Sequence gap -> request fresh snapshot
          this.sendSubscribe();
          return;
        }
        const updated = applyDeltaToSnapshot(current, msg);
        this.emit({
          snapshot: updated,
          connectionState: msg.completeness,
          lastUpdatedAt: now,
        });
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
        if (fresh.length) this.onTrades?.(fresh);
        this.emit({
          snapshot: {
            ...current,
            seq: Math.max(current.seq, msg.seq),
            tape: mergeTrades(current.tape, msg.trades),
          },
          lastUpdatedAt: now,
        });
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
      case "heartbeat": {
        this.emit({
          connectionState: this.state.snapshot ? this.state.snapshot.completeness : "synchronizing",
        });
        return;
      }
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
