export type OrderSide = "BUY" | "SELL";
export type OrderStatus = "OPEN" | "PARTIAL" | "FILLED" | "CANCELLED";
export type OrderVenue = "ARCA" | "NASDAQ" | "IEX" | "BATS" | "MEMX";

export interface OrderRecord {
  id: string;
  symbol: string;
  side: OrderSide;
  status: OrderStatus;
  venue: OrderVenue;
  price: number;
  size: number;
  filledSize: number;
  latencyMs: number;
  updatedAt: string;
}

export interface OrdersSummary {
  totalCount: number;
  openCount: number;
  filledCount: number;
  partialCount: number;
  cancelledCount: number;
  totalNotional: number;
  avgLatencyMs: number;
}

export interface OrdersResponse {
  orders: OrderRecord[];
  summary: OrdersSummary;
  generatedAt: string;
}

export interface OrderExecutionFill {
  fillId: string;
  venue: OrderVenue;
  price: number;
  qty: number;
  liquidity: "MAKER" | "TAKER";
  timestamp: string;
}

export interface OrderDetailResponse {
  order: OrderRecord;
  fills: OrderExecutionFill[];
  routeHops: string[];
  fetchedAt: string;
}
