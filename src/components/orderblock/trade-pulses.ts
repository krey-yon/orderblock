import { formatUsdCompact, GATE_X, type LivePlumeItem } from "@/lib/orderblock/meteora-adapter";
import type { TradeTapeItem } from "@/types/meteora";
import { tradeSide } from "./trade-tape-drawer";

type Point = { x: number; y: number };
export interface TradePulse {
  start: number;
  route: Route;
  lane: number;
  duration: number;
  echo: boolean;
  arrived?: boolean;
  showLabel?: boolean;
  mint: string | null;
  color: string;
  label: string;
  radius: number;
}

function route(item?: LivePlumeItem, offset = 0): Point[] {
  // Unranked trades fan into the gate on their own lanes.
  if (!item) {
    const points = Array.from({ length: 33 }, (_, i) => {
      const t = i / 32;
      return { x: 66 + 624 * t, y: 703 + offset * Math.sin(Math.PI * t / 2) };
    });
    return points;
  }
  const path: Point[] = item.ptsPath.filter(p => !p.isGap);
  if (!path.length || path[0].x > 66) path.unshift({ x: 66, y: 703 });
  path.push({ x: 592, y: item.nowY }, { x: GATE_X, y: item.nowY });
  const lens = item.lens;
  if (lens) {
    for (let i = 1; i <= 12; i++) {
      const t = i / 12;
      const u = 1 - t;
      const bezier = (a: number, b: number, c: number, d: number) =>
        u ** 3 * a + 3 * u ** 2 * t * b + 3 * u * t ** 2 * c + t ** 3 * d;
      path.push({
        x: bezier(lens.sx, lens.cp1x, lens.cp2x, lens.ex),
        y: bezier(lens.sy, lens.cp1y, lens.cp2y, lens.ey),
      });
    }
  }
  return path;
}

const MAX_PULSES = 80;
const STEPS = 144;
const ROUTE_CACHE_MAX = 512;
const routeCache = new Map<string, { signature: string; route: Route }>();
let laneIndex = 0;

type Route = ReturnType<typeof sampleRoute>;

// Uniform distance samples keep sparse routes and curved paths at the same speed.
function sampleRoute(item?: LivePlumeItem, offset = 0) {
  const points = route(item, offset);
  const distances = [0];
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1], b = points[i];
    distances.push(distances[i - 1] + Math.hypot(b.x - a.x, b.y - a.y));
  }
  const length = distances[distances.length - 1];
  const gate = points.findIndex(p => p.x === GATE_X);
  let i = 1;
  const samples = Array.from({ length: STEPS + 1 }, (_, step) => {
    const d = length * step / STEPS;
    while (i < points.length - 1 && distances[i] < d) i++;
    const a = points[i - 1], b = points[i];
    const span = distances[i] - distances[i - 1] || 1;
    const dx = (b.x - a.x) / span, dy = (b.y - a.y) / span;
    return { x: a.x + dx * (d - distances[i - 1]), y: a.y + dy * (d - distances[i - 1]), dx, dy };
  });
  return { samples, length, gate: distances[gate] / length, gateY: points[gate].y };
}

const fallback = Array.from({ length: 24 }, (_, i) =>
  sampleRoute(undefined, (i % 2 ? 1 : -1) * (32 + Math.floor(i / 2) * 33)));

function getRoute(item: LivePlumeItem | undefined, side: string) {
  if (!item) return fallback[(laneIndex % 12) * 2 + (side === "sell" ? 1 : side === "buy" ? 0 : laneIndex % 2)];
  // Adapter rebuilds create fresh item objects each tick; cache by stable geometry instead of identity.
  const signature = [
    item.side,
    item.nowY.toFixed(3),
    item.lens ? `${item.lens.ex.toFixed(2)}:${item.lens.ey.toFixed(2)}` : "",
  ].join("|");
  const cached = routeCache.get(item.mint);
  if (cached && cached.signature === signature) return cached.route;
  const result = sampleRoute(item);
  if (routeCache.size >= ROUTE_CACHE_MAX) {
    const oldest = routeCache.keys().next().value;
    if (oldest !== undefined) routeCache.delete(oldest);
  }
  routeCache.set(item.mint, { signature, route: result });
  return result;
}

export function enqueueTrades(
  pulses: TradePulse[], trades: TradeTapeItem[], byMint: Map<string, LivePlumeItem>, rate: number,
) {
  const now = performance.now();
  const speed = 1.25 + Math.min(1.45, Math.sqrt(rate) * .14);
  const count = Math.min(trades.length, MAX_PULSES - pulses.length);
  for (let index = 0; index < count; index++) {
    const trade = trades[Math.floor(index * trades.length / count)];
    const primary = tradeSide(trade);
    const mint = primary === "buy" ? trade.mintOut : primary === "sell" ? trade.mintIn :
      byMint.has(trade.mintOut) ? trade.mintOut : byMint.has(trade.mintIn) ? trade.mintIn : null;
    const side = tradeSide(trade, mint);
    const token = mint ? byMint.get(mint) : undefined;
    const symbol = side === "buy" ? trade.symbolOut : side === "sell" ? trade.symbolIn :
      trade.symbolIn + "→" + trade.symbolOut;
    const amount = trade.isPriced ? trade.usdAmount : null;
    const size = Math.min(5, Math.log10(1 + (amount ?? 0)));
    const path = getRoute(token, side);
    pulses.push({
      start: now,
      route: path,
      lane: [1, -1, 2, -2][laneIndex++ % 4],
      duration: Math.max(360, path.length / speed),
      echo: rate < 12 && (amount ?? 0) >= 10000,
      mint,
      color: side === "buy" ? "#19e58c" : side === "sell" ? "#ff3b5c" : "#9abfff",
      label: symbol.slice(0, 18) + (amount == null ? "" : " " + formatUsdCompact(amount)),
      radius: 3 + size,
    });
  }
}

const lastFlash = new WeakMap<Element, number>();

function flash(root: HTMLElement, pulse: TradePulse) {
  const targets = pulse.mint
    ? root.querySelectorAll<HTMLElement>('[data-mint="' + CSS.escape(pulse.mint) + '"]:is(.tile,.ticket,.mob-card,.mob-tile)')
    : [];
  const color = pulse.color;
  for (const target of targets.length ? targets : root.querySelectorAll("#nReactor, .dock-dot")) {
    const now = performance.now();
    if (now - (lastFlash.get(target) ?? -Infinity) < 230) continue;
    lastFlash.set(target, now);
    target.animate([
      { boxShadow: 'inset 0 0 0 1px ' + color + '00' },
      { boxShadow: 'inset 0 0 0 2px ' + color + ', inset 0 0 38px ' + color + '70, 0 0 14px ' + color + '33', offset: .15 },
      { boxShadow: 'inset 0 0 0 1px ' + color + '00' },
    ], { duration: 225, easing: "ease-out" });
  }
}

export function drawTrades(
  ctx: CanvasRenderingContext2D, root: HTMLElement, pulses: TradePulse[], reduced: boolean,
) {
  if (!pulses.length) return;
  if (reduced || root.clientWidth < 768) {
    pulses.length = 0;
    return;
  }
  const now = performance.now();
  ctx.save();
  ctx.scale(ctx.canvas.width / 1920, ctx.canvas.height / 1200);
  ctx.font = "600 14px monospace";
  ctx.lineCap = "round";
  let remaining = 0;
  const labels: Point[] = [];
  for (const pulse of pulses) {
    const { route, duration, lane, color, radius } = pulse;
    const elapsed = now - pulse.start;
    const sinceGate = elapsed - route.gate * duration;
    const replay = elapsed - duration;
    const impact = sinceGate >= 0 && sinceGate < 170;
    if (replay >= 0 && !pulse.arrived) {
      pulse.arrived = true;
      if (replay < 300) flash(root, pulse);
    }
    if (replay >= 0 && !impact && (!pulse.echo || replay >= duration)) continue;
    pulses[remaining++] = pulse;
    if (elapsed < 0) continue;
    ctx.strokeStyle = ctx.fillStyle = ctx.shadowColor = color;
    ctx.shadowBlur = 0;
    if (impact) {
      const t = sinceGate / 170;
      ctx.globalAlpha = (1 - t) ** 2;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.arc(GATE_X, route.gateY, radius + 24 * t, 0, Math.PI * 2);
      ctx.stroke();
      if (sinceGate < 120) {
        ctx.globalAlpha = .7 * (1 - sinceGate / 120);
        ctx.fillRect(GATE_X - 4, route.gateY - 16, 8, 32);
      }
    }
    if (replay >= 0 && (!pulse.echo || replay >= duration)) continue;
    const pos = STEPS * (replay >= 0 ? replay : elapsed) / duration;
    const edge = Math.min(1, pos / 8, (STEPS - pos) / 7);
    const strength = edge * (.5 + radius / 16) * (replay >= 0 ? .3 : 1);
    // Interpolate the lane normal and the tail together to avoid snapping at sample boundaries.
    let x = 0, y = 0;
    for (let j = 0; j <= 10; j++) {
      const t = Math.max(0, pos - j);
      const index = Math.min(STEPS - 1, Math.floor(t));
      const a = route.samples[index], b = route.samples[index + 1];
      const u = t - index;
      const px = a.x + (b.x - a.x) * u - lane * (a.dy + (b.dy - a.dy) * u);
      const py = a.y + (b.y - a.y) * u + lane * (a.dx + (b.dx - a.dx) * u);
      if (!j) {
        x = px;
        y = py;
        ctx.beginPath();
        ctx.moveTo(x, y);
        continue;
      }
      const fade = 1 - (j - 1) / 10;
      ctx.globalAlpha = strength * fade;
      ctx.lineWidth = radius * .66 * fade;
      ctx.lineTo(px, py);
      ctx.stroke();
      if (!t) break;
      ctx.beginPath();
      ctx.moveTo(px, py);
    }
    ctx.globalAlpha = strength * .22;
    ctx.beginPath();
    ctx.arc(x, y, radius * 1.7, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = strength;
    ctx.beginPath();
    ctx.arc(x, y, radius, 0, Math.PI * 2);
    ctx.fill();
    ctx.globalAlpha = strength;
    ctx.beginPath();
    ctx.fillStyle = "#fff";
    ctx.arc(x, y, radius * .52, 0, Math.PI * 2);
    ctx.fill();
    if (replay >= 0 || x <= 110 || x >= 540) continue;
    pulse.showLabel ??= labels.length < 3 && !labels.some(p =>
      Math.abs(p.y - y) < 24 && Math.abs(p.x - x) < 240
    );
    if (pulse.showLabel) {
      ctx.globalAlpha *= Math.min(1, (x - 110) / 55, (540 - x) / 65);
      ctx.fillStyle = "#06090fed";
      ctx.fillRect(x + 6, y - 26, Math.min(186, pulse.label.length * 8.6 + 10), 20);
      ctx.fillStyle = color;
      ctx.fillText(pulse.label, x + 10, y - 11, 176);
      labels.push({ x, y });
    }
  }
  pulses.length = remaining;
  ctx.restore();
}
