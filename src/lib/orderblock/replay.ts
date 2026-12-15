import type {
  BreadthInfo,
  GroupMetric,
  IngestTelemetry,
  MarketProgram,
  OhlcvCandle,
  PoolContribution,
  RankingMode,
  SnapshotPayload,
  TimeWindow,
  TokenDetailPayload,
  TokenRow,
  TradeTapeItem,
} from "@/types/meteora";

export interface ReplaySelection {
  market: string;
  window: TimeWindow;
  ranking: RankingMode;
}

export const REPLAY_FIXTURE_EPOCH = 1_797_345_000;
export const REPLAY_WINDOWS: TimeWindow[] = ["5m", "15m", "1h", "6h"];
export const REPLAY_RANKINGS: RankingMode[] = [
  "gainers",
  "losers",
  "most_traded",
  "top_sellers",
];

export const REPLAY_FIXTURE_PROGRAMS: MarketProgram[] = [
  {
    id: "dlmm",
    label: "DLMM",
    protocol: "meteora",
    programId: "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo",
  },
  {
    id: "damm_v2",
    label: "DAMM v2",
    protocol: "meteora",
    programId: "cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG",
  },
  {
    id: "orca_whirlpool",
    label: "Whirlpools",
    protocol: "orca",
    programId: "whirLbMiicVdio4qvUfM5KAg6Ct8VwpYzGff3uctyCc",
  },
  {
    id: "raydium_cpmm",
    label: "CPMM",
    protocol: "raydium",
    programId: "CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C",
  },
  {
    id: "raydium_clmm",
    label: "CLMM",
    protocol: "raydium",
    programId: "CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK",
  },
  {
    id: "pumpswap",
    label: "PumpSwap",
    protocol: "pumpswap",
    programId: "pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA",
  },
];

const USDC_MINT = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
const SOL_MINT = "So11111111111111111111111111111111111111112";
const BASE58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

const MARKET_VENUES: Record<string, readonly string[]> = {
  meteora: ["meteora", "dlmm", "damm_v2", "dlmm_pro", "dbc", "damm_v1"],
  orca: ["orca", "orca_whirlpool", "orca_wavebreak", "orca_swap_v2"],
  raydium: ["raydium", "raydium_cpmm", "raydium_clmm", "raydium_amm_v4"],
  pumpswap: ["pumpswap"],
};

const MARKET_LABELS: Record<string, string> = {
  all: "All Markets",
  meteora: "Solana Mainnet · Meteora",
  orca: "Solana Mainnet · Orca",
  raydium: "Solana Mainnet · Raydium",
  pumpswap: "Solana Mainnet · PumpSwap",
};

const VENUE_SETS: readonly (readonly string[])[] = [
  ["dlmm", "orca_whirlpool"],
  ["dlmm", "raydium_cpmm"],
  ["raydium_clmm", "pumpswap"],
  ["dlmm", "orca_whirlpool", "pumpswap"],
];

const WINDOW_FACTORS: Record<
  TimeWindow,
  { flow: number; count: number; ret: number }
> = {
  "5m": { flow: 1, count: 1, ret: 1 },
  "15m": { flow: 2.35, count: 2.6, ret: 1.16 },
  "1h": { flow: 6.8, count: 8.9, ret: 1.38 },
  "6h": { flow: 21.5, count: 34, ret: 1.72 },
};

const WINDOW_SECONDS: Record<TimeWindow, number> = {
  "5m": 300,
  "15m": 900,
  "1h": 3600,
  "6h": 21600,
};

interface ReplaySeed {
  symbol: string;
  name: string;
  category: string;
  priceUsd: number;
  returnPct: number;
  volumeUsd: number;
  buyShare: number;
  liquidityUsd: number;
  decimals: number;
  quoteSymbol: "USDC" | "SOL";
  mint?: string;
}

const REPLAY_SEEDS: ReplaySeed[] = [
  { symbol: "SOL", name: "Solana", category: "Majors", priceUsd: 178.42, returnPct: 2.84, volumeUsd: 48_200_000, buyShare: 0.57, liquidityUsd: 412_000_000, decimals: 9, quoteSymbol: "USDC", mint: SOL_MINT },
  { symbol: "BONK", name: "Bonk", category: "Memes", priceUsd: 0.0000234, returnPct: -4.18, volumeUsd: 18_400_000, buyShare: 0.43, liquidityUsd: 88_000_000, decimals: 5, quoteSymbol: "USDC", mint: "DezXAZ8z7PnrnRJjz3wXBoRgixCa6xjnB7YaB1pPB263" },
  { symbol: "JUP", name: "Jupiter", category: "DeFi", priceUsd: 0.8421, returnPct: 5.62, volumeUsd: 9_850_000, buyShare: 0.61, liquidityUsd: 62_000_000, decimals: 6, quoteSymbol: "USDC", mint: "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN" },
  { symbol: "WIF", name: "dogwifhat", category: "Memes", priceUsd: 2.31, returnPct: -5.62, volumeUsd: 7_940_000, buyShare: 0.41, liquidityUsd: 46_000_000, decimals: 6, quoteSymbol: "USDC", mint: "EKpQGSJtjMFqKZ9KQanSqYXRcF8fBopzLHYxdM65zcjm" },
  { symbol: "JTO", name: "Jito", category: "LSTs", priceUsd: 2.94, returnPct: 4.18, volumeUsd: 4_120_000, buyShare: 0.59, liquidityUsd: 38_000_000, decimals: 6, quoteSymbol: "USDC", mint: "jtojtomepa8beP8AuQc6eXt5FriJwfFMwQx2v2f9mCL" },
  { symbol: "POPCAT", name: "Popcat", category: "Memes", priceUsd: 1.12, returnPct: -6.87, volumeUsd: 4_860_000, buyShare: 0.39, liquidityUsd: 34_000_000, decimals: 6, quoteSymbol: "USDC", mint: "7GCihgDB8fe6KNjn2MYtkzZcRjQy3t9GHdC8uHYmW2hr" },
  { symbol: "PYTH", name: "Pyth Network", category: "Infra", priceUsd: 0.318, returnPct: 3.47, volumeUsd: 3_760_000, buyShare: 0.56, liquidityUsd: 24_000_000, decimals: 6, quoteSymbol: "USDC", mint: "HZ1JovNiVvGrGNiiYvEozEVgZ58xaU3RKwX8eACQBCt3" },
  { symbol: "FARTCOIN", name: "Fartcoin", category: "Memes", priceUsd: 0.742, returnPct: -3.54, volumeUsd: 6_720_000, buyShare: 0.44, liquidityUsd: 41_000_000, decimals: 6, quoteSymbol: "USDC" },
  { symbol: "RAY", name: "Raydium", category: "DeFi", priceUsd: 4.62, returnPct: 6.73, volumeUsd: 6_240_000, buyShare: 0.63, liquidityUsd: 54_000_000, decimals: 6, quoteSymbol: "USDC", mint: "4k3Dyjzvzp8eMZWUXbBCjEvwSkkk59S5iCNLY3QrkX6R" },
  { symbol: "TRUMP", name: "OFFICIAL TRUMP", category: "Memes", priceUsd: 11.42, returnPct: -2.86, volumeUsd: 9_240_000, buyShare: 0.46, liquidityUsd: 62_000_000, decimals: 6, quoteSymbol: "USDC", mint: "6p6xgHyF7AeE6TZkSmFsko444wqoP15icUSqi2jfGiPN" },
  { symbol: "ORCA", name: "Orca", category: "DeFi", priceUsd: 3.18, returnPct: 2.95, volumeUsd: 1_420_000, buyShare: 0.58, liquidityUsd: 18_000_000, decimals: 6, quoteSymbol: "USDC", mint: "orcaEKTdK7LKz57vaAYr9QeNsVEPfiu6QeMU1kektZE" },
  { symbol: "PENGU", name: "Pudgy Penguins", category: "Memes", priceUsd: 0.0312, returnPct: -5.14, volumeUsd: 2_340_000, buyShare: 0.42, liquidityUsd: 21_000_000, decimals: 6, quoteSymbol: "USDC", mint: "2zMMhcVQEXDtdE6vsFS7S7D5oUodfJHE8vd1gnBouauv" },
  { symbol: "JLP", name: "Jupiter Perps LP", category: "DeFi", priceUsd: 5.87, returnPct: 1.24, volumeUsd: 2_890_000, buyShare: 0.54, liquidityUsd: 98_000_000, decimals: 6, quoteSymbol: "USDC", mint: "27G8MtK7VtTcCHkpASjSDdkWWYfoqT6ggEuKidVJidD4" },
  { symbol: "SPX", name: "SPX6900", category: "Memes", priceUsd: 0.892, returnPct: -7.42, volumeUsd: 3_180_000, buyShare: 0.38, liquidityUsd: 27_000_000, decimals: 6, quoteSymbol: "USDC" },
  { symbol: "mSOL", name: "Marinade Staked SOL", category: "LSTs", priceUsd: 205.16, returnPct: 2.61, volumeUsd: 3_140_000, buyShare: 0.55, liquidityUsd: 120_000_000, decimals: 9, quoteSymbol: "SOL", mint: "mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So" },
  { symbol: "GME", name: "GameStop", category: "Memes", priceUsd: 0.00486, returnPct: -4.76, volumeUsd: 1_540_000, buyShare: 0.41, liquidityUsd: 9_000_000, decimals: 6, quoteSymbol: "USDC" },
  { symbol: "JitoSOL", name: "Jito Staked SOL", category: "LSTs", priceUsd: 211.48, returnPct: 2.78, volumeUsd: 2_680_000, buyShare: 0.56, liquidityUsd: 142_000_000, decimals: 9, quoteSymbol: "SOL", mint: "J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kG" },
  { symbol: "MEW", name: "cat in a dogs world", category: "Memes", priceUsd: 0.00624, returnPct: -3.18, volumeUsd: 1_260_000, buyShare: 0.44, liquidityUsd: 11_000_000, decimals: 6, quoteSymbol: "USDC", mint: "MEW1gQWJ3nEXg2qgERiKu7FAFj79PHvQVREQUzScPP5" },
  { symbol: "TNSR", name: "Tensor", category: "Gaming", priceUsd: 0.562, returnPct: 7.24, volumeUsd: 1_980_000, buyShare: 0.64, liquidityUsd: 12_000_000, decimals: 6, quoteSymbol: "USDC", mint: "TNSRxcUxoT9xBG3de7PiJyTDYu7kskLqcpddxnEZ4U" },
  { symbol: "BOME", name: "BOOK OF MEME", category: "Memes", priceUsd: 0.00294, returnPct: -6.24, volumeUsd: 2_140_000, buyShare: 0.4, liquidityUsd: 13_000_000, decimals: 6, quoteSymbol: "USDC", mint: "ukHH6c7mMyiWCf1b9pnWe25TSpkDDt3H5pQZgZ74J82" },
  { symbol: "DRIFT", name: "Drift Protocol", category: "DeFi", priceUsd: 1.24, returnPct: 4.86, volumeUsd: 1_640_000, buyShare: 0.6, liquidityUsd: 22_000_000, decimals: 6, quoteSymbol: "USDC", mint: "DriFtupJYLTosbwoN8koMbEYSx54aFAVLddWsbksjwg7" },
  { symbol: "W", name: "Wormhole", category: "Infra", priceUsd: 0.184, returnPct: -2.42, volumeUsd: 2_760_000, buyShare: 0.46, liquidityUsd: 36_000_000, decimals: 6, quoteSymbol: "USDC", mint: "85VBFQZC9TZkfaptBWjvUw7YbZjy52A6mjtPGjstQAmQ" },
  { symbol: "GRASS", name: "Grass", category: "AI", priceUsd: 2.16, returnPct: 8.42, volumeUsd: 3_420_000, buyShare: 0.66, liquidityUsd: 28_000_000, decimals: 6, quoteSymbol: "USDC", mint: "Grass7B4RdKfBCjTKgSqnXkqjwiGvQyFbuSCUJr3XXjs" },
  { symbol: "MPLX", name: "Metaplex", category: "Infra", priceUsd: 0.268, returnPct: -1.86, volumeUsd: 860_000, buyShare: 0.47, liquidityUsd: 15_000_000, decimals: 6, quoteSymbol: "USDC", mint: "METAewgxyPbgwsseH8T16a39CQ5VyVxZi9zXiDPY18m" },
  { symbol: "KMNO", name: "Kamino", category: "DeFi", priceUsd: 0.0946, returnPct: 3.95, volumeUsd: 2_240_000, buyShare: 0.58, liquidityUsd: 31_000_000, decimals: 6, quoteSymbol: "USDC", mint: "KMNo3nJsBXfcpJTVhZcXLW7RmTwTt4GVFE7suUBo9sS" },
  { symbol: "PONKE", name: "Ponke", category: "Memes", priceUsd: 0.194, returnPct: -8.14, volumeUsd: 1_480_000, buyShare: 0.37, liquidityUsd: 12_000_000, decimals: 6, quoteSymbol: "USDC" },
  { symbol: "RENDER", name: "Render", category: "AI", priceUsd: 6.48, returnPct: 2.12, volumeUsd: 5_680_000, buyShare: 0.53, liquidityUsd: 76_000_000, decimals: 6, quoteSymbol: "USDC", mint: "rndrizKT3MK1iimdxRdWabcF7Zg7AR5T4nud4EkHBof" },
  { symbol: "SLERF", name: "SLERF", category: "Memes", priceUsd: 0.0824, returnPct: -5.32, volumeUsd: 780_000, buyShare: 0.41, liquidityUsd: 7_000_000, decimals: 6, quoteSymbol: "USDC" },
  { symbol: "HNT", name: "Helium", category: "Infra", priceUsd: 3.42, returnPct: 1.86, volumeUsd: 1_120_000, buyShare: 0.52, liquidityUsd: 19_000_000, decimals: 6, quoteSymbol: "USDC", mint: "hntyVP6YFm1Hg25TN9WGLqM12b8TQmcknKrdu1oxWux" },
  { symbol: "PNUT", name: "Peanut the Squirrel", category: "Memes", priceUsd: 0.228, returnPct: -4.42, volumeUsd: 2_980_000, buyShare: 0.42, liquidityUsd: 24_000_000, decimals: 6, quoteSymbol: "USDC", mint: "2qEHjDLDLbuBgRYvsxhc5D6uDWAivNFZGan56P1tpump" },
  { symbol: "IO", name: "io.net", category: "AI", priceUsd: 1.86, returnPct: 5.34, volumeUsd: 1_760_000, buyShare: 0.62, liquidityUsd: 14_000_000, decimals: 6, quoteSymbol: "USDC" },
  { symbol: "GIGA", name: "GigaChad", category: "Memes", priceUsd: 0.0186, returnPct: -3.62, volumeUsd: 920_000, buyShare: 0.43, liquidityUsd: 16_000_000, decimals: 6, quoteSymbol: "USDC" },
];

function hashString(input: string): number {
  let hash = 2166136261;
  for (let i = 0; i < input.length; i++) {
    hash ^= input.charCodeAt(i);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

function rand01(seed: string): number {
  return hashString(seed) / 4294967296;
}

function round(value: number, digits: number): number {
  const factor = 10 ** digits;
  return Math.round(value * factor) / factor;
}

function deterministicBase58(seed: string, length: number): string {
  let state = hashString(seed) || 1;
  let out = "";
  for (let i = 0; i < length; i++) {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    state >>>= 0;
    out += BASE58[state % BASE58.length];
  }
  return out;
}

function replayMint(symbol: string): string {
  return deterministicBase58(`replay-mint:${symbol}`, 44);
}

function buildBaseRows(): TokenRow[] {
  return REPLAY_SEEDS.map((seed, index) => {
    const mint = seed.mint ?? replayMint(seed.symbol);
    const quoteMint = seed.quoteSymbol === "USDC" ? USDC_MINT : SOL_MINT;
    const venues = [...VENUE_SETS[index % VENUE_SETS.length]];
    const buyUsd = seed.volumeUsd * seed.buyShare;
    const sellUsd = seed.volumeUsd - buyUsd;
    const netFlowUsd = buyUsd - sellUsd;
    const swaps = Math.max(4, Math.round(seed.volumeUsd / 1600 + (index % 5) * 7));
    const uniqueSignatures = Math.max(1, swaps - Math.round(swaps * 0.08));
    const baselinePriceUsd = seed.priceUsd / (1 + seed.returnPct / 100);
    const sparkline: Array<number | null> = [];
    const points = 24;
    for (let step = 0; step < points; step++) {
      const t = step / (points - 1);
      const trend = baselinePriceUsd + (seed.priceUsd - baselinePriceUsd) * t;
      const noise = (rand01(`${seed.symbol}:spark:${step}`) - 0.5) * 0.016;
      sparkline.push(round(Math.max(trend * (1 + noise), seed.priceUsd * 0.01), 8));
    }
    sparkline[0] = round(baselinePriceUsd, 8);
    sparkline[points - 1] = seed.priceUsd;
    return {
      rank: index + 1,
      mint,
      symbol: seed.symbol,
      name: seed.name,
      category: seed.category,
      quoteMint,
      quoteSymbol: seed.quoteSymbol,
      decimals: seed.decimals,
      priceUsd: seed.priceUsd,
      baselinePriceUsd: round(baselinePriceUsd, 8),
      returnPct: seed.returnPct,
      buyUsd: round(buyUsd, 2),
      sellUsd: round(sellUsd, 2),
      volumeUsd: round(seed.volumeUsd, 2),
      netFlowUsd: round(netFlowUsd, 2),
      swaps,
      uniqueSignatures,
      unpricedSwaps: 0,
      liquidityUsd: seed.liquidityUsd,
      referencePool:
        deterministicBase58(`replay-pool:${mint}`, 43) + "p",
      eligible: true,
      venues,
      vwapUsd: round(seed.priceUsd * (1 - seed.returnPct / 240), 8),
      directionalCvdUsd: round(netFlowUsd * 0.82, 2),
      ofiScore: round(
        Math.max(-1, Math.min(1, (seed.buyShare - 0.5) * 3.4)),
        3,
      ),
      arbVolumeUsd: round(seed.volumeUsd * 0.038, 2),
      whaleNetFlowUsd: round(netFlowUsd * 0.34, 2),
      whaleSwaps: Math.max(1, Math.round(swaps * 0.12)),
      sweepCount: index % 4,
      sandwichCount: index % 3,
      sparkline,
    };
  });
}

const BASE_ROWS: TokenRow[] = buildBaseRows();

function normalizeSelection(selection: ReplaySelection): ReplaySelection {
  return {
    market: selection.market || "all",
    window: REPLAY_WINDOWS.includes(selection.window)
      ? selection.window
      : "5m",
    ranking: REPLAY_RANKINGS.includes(selection.ranking)
      ? selection.ranking
      : "gainers",
  };
}

function rowMatchesMarket(row: TokenRow, market: string): boolean {
  if (market === "all") return true;
  const allowed = MARKET_VENUES[market];
  if (!allowed) return true;
  return (row.venues ?? []).some((venue) => allowed.includes(venue));
}

function scaleRow(row: TokenRow, window: TimeWindow): TokenRow {
  const factor = WINDOW_FACTORS[window];
  const volumeUsd = round(row.volumeUsd * factor.flow, 2);
  const buyUsd = round(row.buyUsd * factor.flow, 2);
  const sellUsd = round(volumeUsd - buyUsd, 2);
  const returnPct =
    row.returnPct === null ? null : round(row.returnPct * factor.ret, 4);
  const swaps = Math.max(1, Math.round(row.swaps * factor.count));
  const uniqueSignatures = Math.max(
    1,
    Math.min(swaps, Math.round(row.uniqueSignatures * factor.count)),
  );
  const price = row.priceUsd;
  const baselinePriceUsd =
    price !== null && returnPct !== null
      ? round(price / (1 + returnPct / 100), 8)
      : row.baselinePriceUsd;
  const vwapUsd =
    row.vwapUsd !== null && row.vwapUsd !== undefined
      ? round(row.vwapUsd * (1 + (factor.ret - 1) * 0.04), 8)
      : row.vwapUsd;
  return {
    ...row,
    baselinePriceUsd,
    returnPct,
    buyUsd,
    sellUsd,
    volumeUsd,
    netFlowUsd: round(buyUsd - sellUsd, 2),
    swaps,
    uniqueSignatures,
    vwapUsd,
    directionalCvdUsd:
      row.directionalCvdUsd !== undefined
        ? round(row.directionalCvdUsd * factor.flow, 2)
        : undefined,
    arbVolumeUsd:
      row.arbVolumeUsd !== undefined
        ? round(row.arbVolumeUsd * factor.flow, 2)
        : undefined,
    whaleNetFlowUsd:
      row.whaleNetFlowUsd !== undefined
        ? round(row.whaleNetFlowUsd * factor.flow, 2)
        : undefined,
    whaleSwaps:
      row.whaleSwaps !== undefined
        ? Math.max(1, Math.round(row.whaleSwaps * factor.count))
        : undefined,
    sweepCount:
      row.sweepCount !== undefined
        ? Math.round(row.sweepCount * factor.ret)
        : undefined,
    sandwichCount:
      row.sandwichCount !== undefined
        ? Math.round(row.sandwichCount * factor.ret)
        : undefined,
  };
}

function compareSymbol(a: TokenRow, b: TokenRow): number {
  return a.symbol.localeCompare(b.symbol);
}

function sortRows(rows: TokenRow[], ranking: RankingMode): TokenRow[] {
  const sorted = [...rows];
  switch (ranking) {
    case "gainers":
      sorted.sort(
        (a, b) =>
          (b.returnPct ?? -Infinity) - (a.returnPct ?? -Infinity) ||
          compareSymbol(a, b),
      );
      break;
    case "losers":
      sorted.sort(
        (a, b) =>
          (a.returnPct ?? Infinity) - (b.returnPct ?? Infinity) ||
          compareSymbol(a, b),
      );
      break;
    case "most_traded":
      sorted.sort(
        (a, b) => b.volumeUsd - a.volumeUsd || compareSymbol(a, b),
      );
      break;
    case "top_sellers":
      sorted.sort(
        (a, b) => a.netFlowUsd - b.netFlowUsd || compareSymbol(a, b),
      );
      break;
  }
  return sorted.map((row, index) => ({ ...row, rank: index + 1 }));
}

function buildBreadth(rows: TokenRow[], market: string): BreadthInfo {
  let advancing = 0;
  let declining = 0;
  let unchanged = 0;
  for (const row of rows) {
    const delta = row.returnPct ?? row.netFlowUsd;
    if (delta > 0) advancing += 1;
    else if (delta < 0) declining += 1;
    else unchanged += 1;
  }
  const eligible = rows.length;
  const excluded = market === "all" ? 18 : Math.max(2, Math.round(eligible * 0.3));
  return {
    advancing,
    declining,
    unchanged,
    eligible,
    excluded,
    totalObserved: eligible + excluded,
  };
}

function slugify(value: string): string {
  return value
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

function buildGroups(rows: TokenRow[]): GroupMetric[] {
  interface GroupAccumulator {
    label: string;
    advancing: number;
    eligible: number;
    volumeUsd: number;
    weightedReturn: number;
    topMember: TokenRow;
  }
  const groups = new Map<string, GroupAccumulator>();
  for (const row of rows) {
    const existing = groups.get(row.category);
    const weight = Math.max(row.volumeUsd, 1);
    const ret = row.returnPct ?? 0;
    if (!existing) {
      groups.set(row.category, {
        label: row.category,
        advancing: ret > 0 ? 1 : 0,
        eligible: 1,
        volumeUsd: row.volumeUsd,
        weightedReturn: ret * weight,
        topMember: row,
      });
    } else {
      existing.advancing += ret > 0 ? 1 : 0;
      existing.eligible += 1;
      existing.volumeUsd += row.volumeUsd;
      existing.weightedReturn += ret * weight;
      if (row.volumeUsd > existing.topMember.volumeUsd) {
        existing.topMember = row;
      }
    }
  }
  return [...groups.entries()]
    .map(([label, group]) => ({
      id: slugify(label),
      label,
      benchmark: group.topMember.symbol,
      returnPct:
        group.volumeUsd > 0
          ? round(group.weightedReturn / group.volumeUsd, 3)
          : null,
      advancing: group.advancing,
      eligible: group.eligible,
      volumeUsd: round(group.volumeUsd, 2),
    }))
    .sort((a, b) => b.volumeUsd - a.volumeUsd || a.id.localeCompare(b.id))
    .slice(0, 12);
}

function buildPulsePoints(
  selection: ReplaySelection,
  rows: TokenRow[],
): Array<number | null> {
  if (!rows.length) return [];
  const key = `${selection.market}:${selection.window}:${selection.ranking}`;
  const totalVolume = rows.reduce((sum, row) => sum + row.volumeUsd, 0);
  const scale = Math.max(1000, totalVolume / 24);
  let level = 0;
  const points: Array<number | null> = [];
  for (let i = 0; i < 36; i++) {
    const drift = (rand01(`${key}:pulse:${i}`) - 0.47) * scale;
    level = round(level * 0.86 + drift, 2);
    points.push(level);
  }
  return points;
}

function buildTape(
  rows: TokenRow[],
  selection: ReplaySelection,
  asOf: number,
): TradeTapeItem[] {
  if (!rows.length) return [];
  const count = Math.max(28, rows.length);
  const scale = Math.sqrt(WINDOW_FACTORS[selection.window].flow);
  const key = `${selection.market}:${selection.window}:${selection.ranking}`;
  const tape: TradeTapeItem[] = [];
  for (let i = 0; i < count; i++) {
    const row = rows[(i * 5 + 3) % rows.length];
    const isBuy = rand01(`${key}:tape:${i}:side`) >= 0.38;
    const quoteSymbol = row.quoteSymbol ?? "USDC";
    const quoteMint = row.quoteMint ?? USDC_MINT;
    const quoteDecimals = quoteSymbol === "SOL" ? 9 : 6;
    const averageTrade = row.volumeUsd / Math.max(row.swaps, 1);
    const usdAmount = round(
      Math.max(
        12,
        averageTrade * (0.35 + rand01(`${key}:tape:${i}:size`) * 1.45) * scale,
      ),
      2,
    );
    const tokenPrice = row.priceUsd ?? 1;
    const tokenAmount = round(usdAmount / Math.max(tokenPrice, 1e-12), 6);
    const quoteAmount = round(usdAmount, 6);
    const tokenIsIn = !isBuy;
    const mintIn = tokenIsIn ? row.mint : quoteMint;
    const mintOut = tokenIsIn ? quoteMint : row.mint;
    const symbolIn = tokenIsIn ? row.symbol : quoteSymbol;
    const symbolOut = tokenIsIn ? quoteSymbol : row.symbol;
    const decimalsIn = tokenIsIn ? row.decimals : quoteDecimals;
    const decimalsOut = tokenIsIn ? quoteDecimals : row.decimals;
    const uiAmountIn = tokenIsIn ? tokenAmount : quoteAmount;
    const uiAmountOut = tokenIsIn ? quoteAmount : tokenAmount;
    const blockTime = asOf - 2 - i * 3 - (i % 3);
    const signature = deterministicBase58(`${key}:sig:${i}`, 88);
    tape.push({
      eventKey: `replay:${key}:${i}`,
      signature,
      instructionPath: "swap",
      eventOrdinal: i,
      slot: 312_000_000 - i * 3 - (i % 2),
      blockTime,
      poolPubkey: row.referencePool ?? deterministicBase58(`pool:${row.mint}`, 44),
      venue: row.venues?.[0] ?? "dlmm",
      mintIn,
      mintOut,
      symbolIn,
      symbolOut,
      rawAmountIn: Math.max(1, Math.round(uiAmountIn * 10 ** decimalsIn)).toString(),
      rawAmountOut: Math.max(1, Math.round(uiAmountOut * 10 ** decimalsOut)).toString(),
      decimalsIn,
      decimalsOut,
      uiAmountIn,
      uiAmountOut,
      usdAmount,
      isPriced: true,
      quoteMint,
      variant: "replay_swap",
      traderWallet: deterministicBase58(`${key}:wallet:${i % 12}`, 44),
      isArb: i % 11 === 0,
      isWhale: usdAmount > averageTrade * 1.35,
      isSweep: i % 9 === 0,
      isSandwich: i % 13 === 0,
    });
  }
  return tape.sort(
    (a, b) =>
      b.blockTime - a.blockTime ||
      b.slot - a.slot ||
      b.eventOrdinal - a.eventOrdinal,
  );
}

export function buildReplaySnapshot(
  selectionInput: ReplaySelection,
  nowSec: number = REPLAY_FIXTURE_EPOCH,
): SnapshotPayload {
  const selection = normalizeSelection(selectionInput);
  const asOf =
    Number.isFinite(nowSec) && nowSec > 0
      ? Math.floor(nowSec)
      : REPLAY_FIXTURE_EPOCH;
  const scopedRows = BASE_ROWS.filter((row) =>
    rowMatchesMarket(row, selection.market),
  ).map((row) => scaleRow(row, selection.window));
  const ranked = sortRows(scopedRows, selection.ranking);
  const bullCards = ranked
    .filter((row) => (row.returnPct ?? row.netFlowUsd) >= 0)
    .slice(0, 3);
  const bearCards = ranked
    .filter((row) => (row.returnPct ?? row.netFlowUsd) < 0)
    .slice(0, 3);
  const cards = [...bullCards, ...bearCards];
  const searchUniverse = [...ranked].sort(compareSymbol);
  const breadth = buildBreadth(ranked, selection.market);
  const groups = buildGroups(ranked);
  const tape = buildTape(ranked, selection, asOf);
  const venueVolumeUsd = round(
    ranked.reduce((sum, row) => sum + row.volumeUsd, 0),
    2,
  );
  const buyVolume = ranked.reduce((sum, row) => sum + row.buyUsd, 0);
  const totalExecutions = ranked.reduce((sum, row) => sum + row.swaps, 0);
  const uniqueSignatures = ranked.reduce(
    (sum, row) => sum + row.uniqueSignatures,
    0,
  );
  const pricedRows = ranked.filter(
    (row) => row.priceUsd !== null && row.priceUsd > 0,
  ).length;
  const pricedFraction = ranked.length ? round(pricedRows / ranked.length, 4) : 0;
  const windowIndex = REPLAY_WINDOWS.indexOf(selection.window);
  const rankingIndex = REPLAY_RANKINGS.indexOf(selection.ranking);
  const telemetry: IngestTelemetry = {
    wsConnected: false,
    backfillComplete: true,
    coverageStatus: "current",
    coverageStartTime: asOf - WINDOW_SECONDS[selection.window],
    lastCoveredSlot: 312_000_000,
    lastCoveredBlockTime: asOf,
    pendingCount: 0,
    queueAgeMs: 0,
    rpcThrottles: 0,
    unknownVariantsCount: 0,
    swapsRetained: totalExecutions,
    poolsKnown: Math.max(2, Math.round(ranked.length * 2.4)),
    mintsKnown: ranked.length + 18,
  };
  return {
    market: selection.market,
    schemaVersion: 1,
    subscriptionId: `replay-${selection.market}-${selection.window}-${selection.ranking}`,
    seq: 1000 + ranked.length * 10 + windowIndex * 100 + rankingIndex * 10,
    window: selection.window,
    ranking: selection.ranking,
    asOf,
    coverageStart: asOf - WINDOW_SECONDS[selection.window],
    venue: MARKET_LABELS[selection.market] ?? selection.market,
    programId: "replay-fixture",
    decoderCommit: "replay-fixture",
    idlVersion: "0.12.0",
    dammV2ProgramId: "replay-fixture",
    dammV2IdlVersion: "0.12.0",
    completeness: "current",
    pricedFraction,
    venueVolumeUsd,
    venueBuyShare: venueVolumeUsd > 0 ? round(buyVolume / venueVolumeUsd, 4) : null,
    totalExecutions,
    uniqueSignatures,
    thresholds: {
      minLiquidityUsd: 5000,
      minSwapsWindow: 2,
      quoteFreshnessSecs: 900,
      baselineFreshnessSecs: 1800,
    },
    breadth,
    groups,
    pulsePoints: buildPulsePoints(selection, ranked),
    rows: ranked,
    cards,
    searchUniverse,
    tape,
    telemetry,
  };
}

function findReplayRow(snapshot: SnapshotPayload, mint: string): TokenRow | null {
  for (const source of [snapshot.searchUniverse, snapshot.rows, snapshot.cards]) {
    const found = source.find((row) => row.mint === mint);
    if (found) return found;
  }
  return null;
}

function buildReplayCandles(
  snapshot: SnapshotPayload,
  row: TokenRow,
): OhlcvCandle[] {
  const price = row.priceUsd ?? row.vwapUsd ?? 1;
  const samples = row.sparkline.filter(
    (point): point is number => typeof point === "number" && point > 0,
  );
  const series = samples.length >= 2 ? samples : [price, price];
  const count = 24;
  const step = Math.max(1, Math.floor(WINDOW_SECONDS[snapshot.window] / count));
  const startTime = snapshot.asOf - step * (count - 1);
  const candles: OhlcvCandle[] = [];
  for (let i = 0; i < count; i++) {
    const t = i / (count - 1);
    const sampleIndex = t * (series.length - 1);
    const lowIndex = Math.floor(sampleIndex);
    const highIndex = Math.min(series.length - 1, lowIndex + 1);
    const blend = sampleIndex - lowIndex;
    const close =
      series[lowIndex] + (series[highIndex] - series[lowIndex]) * blend;
    const previousT = Math.max(0, (i - 1) / (count - 1));
    const prevSample = previousT * (series.length - 1);
    const prevLow = Math.floor(prevSample);
    const prevHigh = Math.min(series.length - 1, prevLow + 1);
    const prevBlend = prevSample - prevLow;
    const open =
      i === 0
        ? series[0]
        : series[prevLow] + (series[prevHigh] - series[prevLow]) * prevBlend;
    const spread = 0.003 + rand01(`${row.mint}:candle:${i}`) * 0.006;
    const high = Math.max(open, close) * (1 + spread);
    const low = Math.max(Math.min(open, close) * (1 - spread), 1e-12);
    const volumeWeight = 0.6 + rand01(`${row.mint}:candle-vol:${i}`) * 0.9;
    candles.push({
      time: startTime + i * step,
      open: round(open, 8),
      high: round(high, 8),
      low: round(low, 8),
      close: round(close, 8),
      volumeUsd: round(
        (row.volumeUsd / count) * volumeWeight * (i === count - 1 ? 1.3 : 1),
        2,
      ),
      swaps: Math.max(1, Math.round((row.swaps / count) * volumeWeight)),
    });
  }
  return candles;
}

function buildReplayPools(row: TokenRow): PoolContribution[] {
  const venues = row.venues && row.venues.length > 0 ? row.venues : ["dlmm"];
  const weights = venues.map((_, index) => 1 / (index + 1));
  const weightSum = weights.reduce((sum, value) => sum + value, 0);
  const totalFlow = row.buyUsd + row.sellUsd;
  const buyRatio = totalFlow > 0 ? row.buyUsd / totalFlow : 0.5;
  const quoteSymbol = row.quoteSymbol ?? "USDC";
  return venues.map((venue, index) => {
    const share = weights[index] / weightSum;
    const volumeUsd = round(row.volumeUsd * share, 2);
    const buyUsd = round(volumeUsd * buyRatio, 2);
    return {
      poolPubkey:
        (row.referencePool ?? deterministicBase58(`pool:${row.mint}`, 44)) +
        `-${index}`,
      venue,
      tokenXMint: row.mint,
      tokenYMint: row.quoteMint ?? USDC_MINT,
      pairLabel: `${row.symbol}/${quoteSymbol}`,
      binStep: index === 0 ? 4 : 8 + index * 7,
      liquidityUsd:
        row.liquidityUsd !== null ? round(row.liquidityUsd * share, 2) : null,
      swaps: Math.max(1, Math.round(row.swaps * share)),
      volumeUsd,
      buyUsd,
      sellUsd: round(volumeUsd - buyUsd, 2),
    };
  });
}

export function retimeReplaySnapshot(
  snapshot: SnapshotPayload,
  nowSec: number,
): SnapshotPayload {
  const asOf =
    Number.isFinite(nowSec) && nowSec > 0
      ? Math.floor(nowSec)
      : snapshot.asOf;
  const delta = asOf - snapshot.asOf;
  if (delta === 0) return snapshot;
  return {
    ...snapshot,
    asOf,
    coverageStart:
      snapshot.coverageStart !== null ? snapshot.coverageStart + delta : null,
    telemetry: snapshot.telemetry
      ? {
          ...snapshot.telemetry,
          coverageStartTime: snapshot.telemetry.coverageStartTime + delta,
          lastCoveredBlockTime: asOf,
        }
      : undefined,
    tape: snapshot.tape.map((trade) => ({
      ...trade,
      blockTime: trade.blockTime + delta,
    })),
  };
}

export function buildReplayTokenDetail(
  snapshot: SnapshotPayload,
  mint: string,
): TokenDetailPayload | null {
  if (!mint) return null;
  const row = findReplayRow(snapshot, mint);
  if (!row) return null;
  const recentSwaps = snapshot.tape
    .filter((trade) => trade.mintIn === mint || trade.mintOut === mint)
    .slice(0, 6);
  return {
    mint: row.mint,
    symbol: row.symbol,
    name: row.name,
    category: row.category,
    window: snapshot.window,
    asOf: snapshot.asOf,
    priceUsd: row.priceUsd,
    returnPct: row.returnPct,
    vwapUsd: row.vwapUsd ?? row.priceUsd,
    directionalCvdUsd: row.directionalCvdUsd,
    ofiScore: row.ofiScore,
    arbVolumeUsd: row.arbVolumeUsd,
    whaleNetFlowUsd: row.whaleNetFlowUsd,
    sweepCount: row.sweepCount,
    sandwichCount: row.sandwichCount,
    buyUsd: row.buyUsd,
    sellUsd: row.sellUsd,
    volumeUsd: row.volumeUsd,
    netFlowUsd: row.netFlowUsd,
    swapsCount: row.swaps,
    uniqueSignaturesCount: row.uniqueSignatures,
    distinctTradersCount: Math.max(
      1,
      Math.round(row.uniqueSignatures * 0.74),
    ),
    liquidityUsd: row.liquidityUsd,
    referencePool: row.referencePool,
    ohlcv: buildReplayCandles(snapshot, row),
    poolContributions: buildReplayPools(row),
    recentSwaps,
  };
}

export function replayFixtureProtocols(): string[] {
  return [...new Set(REPLAY_FIXTURE_PROGRAMS.map((program) => program.protocol))];
}
