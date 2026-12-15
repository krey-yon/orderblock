export type TimeWindow = "5m" | "15m" | "1h" | "6h";

export type RankingMode = "gainers" | "losers" | "most_traded" | "top_sellers";

export type CompletenessStatus = "synchronizing" | "partial" | "current";

export type FeedConnectionState =
  | "connecting"
  | "synchronizing"
  | "partial"
  | "current"
  | "disconnected";

export interface ThresholdsInfo {
  minLiquidityUsd: number;
  minSwapsWindow: number;
  quoteFreshnessSecs: number;
  baselineFreshnessSecs: number;
}

export interface BreadthInfo {
  advancing: number;
  declining: number;
  unchanged: number;
  eligible: number;
  excluded: number;
  totalObserved: number;
}

export interface GroupMetric {
  id: string;
  label: string;
  benchmark: string;
  returnPct: number | null;
  advancing: number;
  eligible: number;
  volumeUsd: number;
}

export interface TokenRow {
  rank: number;
  mint: string;
  symbol: string;
  name: string;
  category: string;
  quoteMint: string | null;
  quoteSymbol: string | null;
  decimals: number;
  priceUsd: number | null;
  baselinePriceUsd: number | null;
  returnPct: number | null;
  buyUsd: number;
  sellUsd: number;
  volumeUsd: number;
  netFlowUsd: number;
  swaps: number;
  uniqueSignatures: number;
  unpricedSwaps: number;
  liquidityUsd: number | null;
  referencePool: string | null;
  eligible: boolean;
  venues?: string[];
  vwapUsd?: number | null;
  directionalCvdUsd?: number;
  ofiScore?: number;
  arbVolumeUsd?: number;
  whaleNetFlowUsd?: number;
  whaleSwaps?: number;
  sweepCount?: number;
  sandwichCount?: number;
  sparkline: Array<number | null>;
  cardOhlcv?: OhlcvCandle[];
}

export interface TradeTapeItem {
  eventKey: string;
  signature: string;
  instructionPath: string;
  eventOrdinal: number;
  slot: number;
  blockTime: number;
  poolPubkey: string;
  venue?: string;
  mintIn: string;
  mintOut: string;
  symbolIn: string;
  symbolOut: string;
  rawAmountIn: string;
  rawAmountOut: string;
  decimalsIn: number;
  decimalsOut: number;
  uiAmountIn: number;
  uiAmountOut: number;
  usdAmount: number | null;
  isPriced: boolean;
  quoteMint: string | null;
  variant: string;
  traderWallet: string | null;
  isArb?: boolean;
  isWhale?: boolean;
  isSweep?: boolean;
  isSandwich?: boolean;
}

export interface OhlcvCandle {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volumeUsd: number;
  swaps: number;
}

export interface PoolContribution {
  poolPubkey: string;
  venue?: string;
  tokenXMint: string;
  tokenYMint: string;
  pairLabel: string;
  binStep: number | null;
  liquidityUsd: number | null;
  swaps: number;
  volumeUsd: number;
  buyUsd: number;
  sellUsd: number;
}

export interface TokenDetailPayload {
  mint: string;
  symbol: string;
  name: string;
  category: string;
  window: TimeWindow;
  asOf: number;
  priceUsd: number | null;
  returnPct: number | null;
  vwapUsd: number | null;
  directionalCvdUsd?: number;
  ofiScore?: number;
  arbVolumeUsd?: number;
  whaleNetFlowUsd?: number;
  sweepCount?: number;
  sandwichCount?: number;
  buyUsd: number;
  sellUsd: number;
  volumeUsd: number;
  netFlowUsd: number;
  swapsCount: number;
  uniqueSignaturesCount: number;
  distinctTradersCount: number;
  liquidityUsd: number | null;
  referencePool: string | null;
  ohlcv: OhlcvCandle[];
  poolContributions: PoolContribution[];
  recentSwaps: TradeTapeItem[];
}

export interface IngestTelemetry {
  wsConnected: boolean;
  backfillComplete: boolean;
  coverageStatus: CompletenessStatus;
  coverageStartTime: number;
  lastCoveredSlot: number;
  lastCoveredBlockTime: number;
  pendingCount: number;
  queueAgeMs: number;
  rpcThrottles: number;
  unknownVariantsCount: number;
  swapsRetained: number;
  poolsKnown: number;
  mintsKnown: number;
}

export interface MarketProgram {
  id: string;
  label: string;
  protocol: string;
  programId: string;
}

export interface SnapshotPayload {
  market: string;
  schemaVersion: number;
  subscriptionId: string;
  seq: number;
  window: TimeWindow;
  ranking: RankingMode;
  asOf: number;
  coverageStart: number | null;
  venue: string;
  programId: string;
  decoderCommit: string;
  idlVersion: string;
  dammV2ProgramId?: string;
  dammV2IdlVersion?: string;
  completeness: CompletenessStatus;
  pricedFraction: number;
  venueVolumeUsd: number;
  venueBuyShare: number | null;
  totalExecutions: number;
  uniqueSignatures: number;
  thresholds: ThresholdsInfo;
  breadth: BreadthInfo;
  groups: GroupMetric[];
  pulsePoints: Array<number | null>;
  rows: TokenRow[];
  cards: TokenRow[];
  searchUniverse: TokenRow[];
  tape: TradeTapeItem[];
  telemetry?: IngestTelemetry;
}

export interface DeltaPayload {
  type: "delta";
  subscriptionId: string;
  prevSeq: number;
  seq: number;
  asOf: number;
  coverageStart?: number | null;
  completeness?: CompletenessStatus;
  telemetry?: IngestTelemetry;
  pricedFraction?: number;
  venueVolumeUsd?: number;
  venueBuyShare?: number | null;
  totalExecutions?: number;
  uniqueSignatures?: number;
  breadth?: BreadthInfo;
  groups?: GroupMetric[];
  pulsePoints?: Array<number | null>;
  upserts: TokenRow[];
  removals: string[];
  cards?: TokenRow[];
  searchUniverse?: TokenRow[];
}

export type ServerWsMessage =
  | ({ type: "snapshot"; requestId: string } & SnapshotPayload)
  | DeltaPayload
  | { type: "trades"; subscriptionId: string; seq: number; trades: TradeTapeItem[] }
  | { type: "detail"; requestId: string; subscriptionId: string; detail: TokenDetailPayload }
  | { type: "heartbeat"; asOf: number; seq: number; serverTime: number }
  | { type: "resync_required"; subscriptionId: string; reason: string }
  | { type: "error"; requestId?: string | null; message: string };

export type ClientWsMessage =
  | {
      type: "subscribe";
      requestId: string;
      market?: string;
      window: TimeWindow;
      ranking: RankingMode;
      mint?: string | null;
      search?: string | null;
      compactDeltas?: boolean;
    }
  | {
      type: "inspect";
      requestId: string;
      mint: string;
      window?: TimeWindow | null;
    }
  | {
      type: "ping";
      requestId?: string | null;
    };
