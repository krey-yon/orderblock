export type OrderSide = "bu" | "be";
export type TicketSide = "buy" | "sell";
export type ThemeMode = "dark" | "light";

export interface SectorItem {
  s: string;
  pc: number;
  up: number;
  tot: number;
  y: number;
}

export interface TileItem {
  col: 1 | 2 | 3 | 4;
  side: OrderSide;
  pk?: boolean;
  rk: string;
  mg?: string;
  tk: string;
  nm: string;
  sec: string;
  pc: string;
  v: number;
  ltp: string;
  pts: string;
  pctl: string;
  conv: number;
  pips: number;
  oi: string;
  bu: string;
  dl: string;
  vwap: string;
  ob: string;
  z: string;
  s1: string;
  r1: string;
  r2?: string;
  s2?: string;
  s3?: string;
  s4?: string;
  rr: string;
  rule: string;
  x: number;
  y: number;
  w: number;
  h: number;
  ba: number;
  op: number;
  obTop?: number;
  obH?: number;
}

export interface TicketPlanCell {
  cls: string;
  k: string;
  v: string;
}

export interface TicketStripItem {
  cls: string;
  k: string;
  v: string;
}

export interface TicketRrConfig {
  r0w: number;
  mw: number;
  r1l: number;
  r1w: number;
  tk1: number;
  tk2: number;
}

export interface TicketRlLine {
  t: number;
  w: number;
  d: number;
}

export interface TicketPosBox {
  t: number;
  h: number;
  bg: string;
  bc: string;
}

export interface TicketMlab {
  cls: string;
  l: number;
  t: number;
  k: string;
  v: string;
}

export interface TicketChartConfig {
  w: number;
  h: number;
  cw: number;
  ch: number;
  ob: {
    l: number;
    t: number;
    w: number;
    h: number;
    tl: number;
    tt: number;
  };
  rls: TicketRlLine[];
  pos?: TicketPosBox[];
  svg: string;
  mlabs: TicketMlab[];
  lp: {
    l: number;
    t: number;
  };
  lgTop: string;
  lgBot: string;
  lgLeft: string;
  lgMax: string;
}

export interface TicketItem {
  side: TicketSide;
  rank: "p1" | "p2" | "p3";
  hero: boolean;
  top: number;
  h: number;
  bridgeY: number;
  sc: string;
  hi: string;
  hot: string;
  grad: string;
  mg: string;
  tk: string;
  nm: string;
  pill: "BULLISH" | "BEARISH";
  conv: number;
  pips: number;
  pc: string;
  ltp: string;
  pts: string;
  pctl?: string;
  bu: string;
  oi: string;
  dl: string;
  dlUnit: string;
  plan?: TicketPlanCell[];
  rr?: TicketRrConfig;
  stripTop?: number;
  infoH?: number;
  oneLine?: boolean;
  strip?: TicketStripItem[][];
  chart: TicketChartConfig;
}

export interface Point2D {
  x: number;
  y: number;
}

export interface LensBezier {
  sx: number;
  sy: number;
  cp1x: number;
  cp1y: number;
  cp2x: number;
  cp2y: number;
  ex: number;
  ey: number;
}

export interface UniverseStock {
  side: OrderSide;
  rk: string;
  rankNum: number;
  tk: string;
  nm: string;
  sec: string;
  pc: string;
  v: number;
  ltp: string;
  ptsStr: string;
  pts?: string;
  oi: string;
  bu: string;
  dl: string;
  isTop: boolean;
  nowY: number;
  ptsPath: Point2D[];
  lens: LensBezier | null;
  ticketEnd: Point2D | null;
  crestX: number;
  crestY: number;
  // Top-40 fields
  col?: 1 | 2 | 3 | 4;
  pk?: boolean;
  mg?: string;
  pctl?: string;
  conv?: number;
  pips?: number;
  vwap?: string;
  ob?: string;
  z?: string;
  s1?: string;
  r1?: string;
  r2?: string;
  s2?: string;
  s3?: string;
  s4?: string;
  rr?: string;
  rule?: string;
  x?: number;
  y?: number;
  w?: number;
  h?: number;
}

export interface SearchStockItem {
  tk: string;
  nm: string;
  sec: string;
  pc: string;
  side: OrderSide;
  status: string;
  pk: boolean;
}

export interface GateMoteSeed {
  lx: string;
  ty: string;
  dx: string;
  dy: string;
  md: string;
  mdl: string;
  mo: string;
}

export interface OrderBlockSnapshot {
  sectors: SectorItem[];
  tiles: TileItem[];
  tickets: TicketItem[];
  universe: UniverseStock[];
  searchItems: SearchStockItem[];
  bullishCount: number;
  bearishCount: number;
  leadingSector: {
    s: string;
    pc: string;
  };
  topGateMotes: GateMoteSeed[];
  botGateMotes: GateMoteSeed[];
}
