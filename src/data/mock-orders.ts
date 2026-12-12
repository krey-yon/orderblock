import type {
  OrderDetailResponse,
  OrderExecutionFill,
  OrderRecord,
  OrderSide,
  OrdersResponse,
  OrdersSummary,
  OrderStatus,
  OrderVenue,
} from "@/types/order";

const SYMBOLS = [
  "NVDA",
  "AAPL",
  "MSFT",
  "AMZN",
  "META",
  "GOOGL",
  "TSLA",
  "AMD",
  "AVGO",
  "NFLX",
  "CRM",
  "ORCL",
] as const;

const VENUES: readonly OrderVenue[] = ["ARCA", "NASDAQ", "IEX", "BATS", "MEMX"];
const STATUSES: readonly OrderStatus[] = [
  "OPEN",
  "PARTIAL",
  "FILLED",
  "CANCELLED",
];
const BASE_EPOCH_MS = Date.UTC(2026, 11, 4, 14, 0, 0);

/**
 * Deterministic LCG PRNG so seeded datasets never drift across SSR/CSR boundaries.
 */
function nextSeed(seed: number): number {
  return (seed * 1664525 + 1013904223) >>> 0;
}

function generateInitialOrders(count = 5000): OrderRecord[] {
  const rows: OrderRecord[] = new Array(count);
  let seed = 0x9e3779b9;

  for (let i = 0; i < count; i++) {
    seed = nextSeed(seed);
    const symbol = SYMBOLS[seed % SYMBOLS.length];

    seed = nextSeed(seed);
    const side: OrderSide = (seed & 1) === 0 ? "BUY" : "SELL";

    seed = nextSeed(seed);
    const venue = VENUES[seed % VENUES.length];

    seed = nextSeed(seed);
    const statusRoll = seed % 100;
    const status: OrderStatus =
      statusRoll < 38
        ? "OPEN"
        : statusRoll < 60
          ? "PARTIAL"
          : statusRoll < 88
            ? "FILLED"
            : "CANCELLED";

    seed = nextSeed(seed);
    const basePrice = 85 + (seed % 720) + ((seed >>> 8) % 99) / 100;
    const price = Math.round(basePrice * 100) / 100;

    seed = nextSeed(seed);
    const size = ((seed % 40) + 1) * 25;

    const filledSize =
      status === "FILLED"
        ? size
        : status === "PARTIAL"
          ? Math.max(25, Math.floor((size * ((seed % 7) + 2)) / 10 / 25) * 25)
          : 0;

    seed = nextSeed(seed);
    const latencyMs = Math.round((1.4 + (seed % 480) / 20) * 10) / 10;

    rows[i] = {
      id: `OB-${String(100001 + i)}`,
      symbol,
      side,
      status,
      venue,
      price,
      size,
      filledSize,
      latencyMs,
      updatedAt: new Date(BASE_EPOCH_MS - i * 1500).toISOString(),
    };
  }

  return rows;
}

export function computeOrdersSummary(orders: readonly OrderRecord[]): OrdersSummary {
  let openCount = 0;
  let filledCount = 0;
  let partialCount = 0;
  let cancelledCount = 0;
  let totalNotional = 0;
  let latencySum = 0;

  for (let i = 0; i < orders.length; i++) {
    const order = orders[i];
    if (order.status === "OPEN") openCount++;
    else if (order.status === "FILLED") filledCount++;
    else if (order.status === "PARTIAL") partialCount++;
    else cancelledCount++;

    totalNotional += order.price * order.size;
    latencySum += order.latencyMs;
  }

  return {
    totalCount: orders.length,
    openCount,
    filledCount,
    partialCount,
    cancelledCount,
    totalNotional: Math.round(totalNotional * 100) / 100,
    avgLatencyMs:
      orders.length > 0 ? Math.round((latencySum / orders.length) * 10) / 10 : 0,
  };
}

// Module-level store shared by Server Components and Route Handlers in Node runtime.
const globalStore = globalThis as typeof globalThis & {
  __orderblockOrders?: OrderRecord[];
};

function getOrderStore(): OrderRecord[] {
  if (!globalStore.__orderblockOrders) {
    globalStore.__orderblockOrders = generateInitialOrders(5000);
  }
  return globalStore.__orderblockOrders;
}

export function getOrdersSnapshot(): OrdersResponse {
  const orders = getOrderStore();
  return {
    orders: orders.map((order) => ({ ...order })),
    summary: computeOrdersSummary(orders),
    generatedAt: new Date(BASE_EPOCH_MS).toISOString(),
  };
}

export function getOrderDetailSnapshot(id: string): OrderDetailResponse | null {
  const orders = getOrderStore();
  const order = orders.find((item) => item.id === id);
  if (!order) return null;

  const fills: OrderExecutionFill[] = [];
  if (order.filledSize > 0) {
    const firstChunk = Math.max(25, Math.floor(order.filledSize * 0.6));
    const secondChunk = order.filledSize - firstChunk;
    fills.push({
      fillId: `${order.id}-F1`,
      venue: order.venue,
      price: order.price,
      qty: firstChunk,
      liquidity: order.side === "BUY" ? "MAKER" : "TAKER",
      timestamp: order.updatedAt,
    });
    if (secondChunk > 0) {
      fills.push({
        fillId: `${order.id}-F2`,
        venue: VENUES[(VENUES.indexOf(order.venue) + 2) % VENUES.length],
        price: Math.round((order.price + 0.02) * 100) / 100,
        qty: secondChunk,
        liquidity: "TAKER",
        timestamp: order.updatedAt,
      });
    }
  }

  const venueIdx = VENUES.indexOf(order.venue);
  const routeHops = [
    "EDGE-GW-01",
    `SOR-${order.symbol}`,
    VENUES[(venueIdx + 1) % VENUES.length],
    order.venue,
  ];

  return {
    order: { ...order },
    fills,
    routeHops,
    fetchedAt: new Date().toISOString(),
  };
}

export function updateOrderStatusInStore(
  id: string,
  nextStatus: OrderStatus,
): OrderRecord | null {
  if (!STATUSES.includes(nextStatus)) {
    return null;
  }

  const orders = getOrderStore();
  const index = orders.findIndex((item) => item.id === id);
  if (index === -1) return null;

  const current = orders[index];
  const nextFilledSize =
    nextStatus === "FILLED"
      ? current.size
      : nextStatus === "OPEN"
        ? 0
        : nextStatus === "PARTIAL"
          ? Math.max(25, Math.floor(current.size / 2))
          : current.filledSize;

  const updated: OrderRecord = {
    ...current,
    status: nextStatus,
    filledSize: nextFilledSize,
    updatedAt: new Date().toISOString(),
  };

  orders[index] = updated;
  return { ...updated };
}
