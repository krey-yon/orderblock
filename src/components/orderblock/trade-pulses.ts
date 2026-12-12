import { formatUsdCompact, GATE_X, type LivePlumeItem } from "@/lib/orderblock/meteora-adapter";
import type { TradeTapeItem } from "@/types/meteora";
import { tradeSide } from "./trade-tape-drawer";

type Point = { x: number; y: number };
export interface TradePulse {
  start: number;
  path: Point[];
  mint: string | null;
  color: string;
  label: string;
  radius: number;
}

function route(item?: LivePlumeItem): Point[] {
  // Off-board swaps still cross the spine to the central reactor.
  if (!item) return [
    { x: 66, y: 703 }, { x: 690, y: 703 }, { x: 810, y: 596 }, { x: 1354, y: 596 },
  ];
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

export function enqueueTrades(
  pulses: TradePulse[], trades: TradeTapeItem[], byMint: Map<string, LivePlumeItem>,
) {
  const now = performance.now();
  // Spread each finalized batch over one WS delivery interval.
  trades.forEach((trade, index) => {
    const side = tradeSide(trade);
    const mint = side === "buy" ? trade.mintOut : side === "sell" ? trade.mintIn : null;
    const token = mint ? byMint.get(mint) : undefined;
    const symbol = side === "buy" ? trade.symbolOut : side === "sell" ? trade.symbolIn :
      trade.symbolIn + "→" + trade.symbolOut;
    const amount = trade.isPriced ? trade.usdAmount : null;
    pulses.push({
      start: now + (trades.length - index - 1) * 460 / trades.length,
      path: route(token),
      mint,
      color: side === "buy" ? "#19e58c" : side === "sell" ? "#ff3b5c" : "#9abfff",
      label: symbol.slice(0, 18) + (amount == null ? "" : " " + formatUsdCompact(amount)),
      radius: 3 + Math.min(5, Math.log10(1 + (amount ?? 0))),
    });
  });
}

function pointAt(path: Point[], progress: number) {
  const pos = progress * (path.length - 1);
  const i = Math.min(Math.floor(pos), path.length - 2);
  const a = path[i], b = path[i + 1];
  return { x: a.x + (b.x - a.x) * (pos - i), y: a.y + (b.y - a.y) * (pos - i) };
}

function flash(root: HTMLElement, pulse: TradePulse, reduced: boolean) {
  const targets = pulse.mint
    ? root.querySelectorAll<HTMLElement>('[data-mint="' + CSS.escape(pulse.mint) + '"]:is(.tile,.ticket,.mob-card,.mob-tile)')
    : [];
  const color = pulse.color;
  for (const target of targets.length ? targets : root.querySelectorAll("#nReactor, .dock-dot")) {
    target.animate([
      { boxShadow: 'inset 0 0 0 2px ' + color + ', inset 0 0 38px ' + color + '70, 0 0 14px ' + color + '66' },
      { boxShadow: 'inset 0 0 0 1px ' + color + '00' },
    ], { duration: reduced ? 150 : 710, easing: "ease-out" });
  }
}

export function drawTrades(
  ctx: CanvasRenderingContext2D, root: HTMLElement, pulses: TradePulse[], reduced: boolean,
) {
  if (!pulses.length) return;
  const now = performance.now();
  const mobile = root.clientWidth < 768;
  ctx.save();
  ctx.scale(ctx.canvas.width / 1920, ctx.canvas.height / 1200);
  ctx.font = "bold 17px monospace";
  ctx.lineCap = "round";
  let remaining = 0;
  const labels: Point[] = [];
  for (const pulse of pulses) {
    const progress = (now - pulse.start) / 1120;
    if (progress < 0) {
      pulses[remaining++] = pulse;
      continue;
    }
    if (progress >= 1 || reduced || mobile) {
      if (progress < 1.5) flash(root, pulse, reduced);
      continue;
    }
    pulses[remaining++] = pulse;
    const head = pointAt(pulse.path, progress);
    ctx.strokeStyle = pulse.color;
    ctx.shadowColor = pulse.color;
    ctx.shadowBlur = pulses.length > 40 ? 0 : 10;
    ctx.beginPath();
    for (let i = 6; i >= 0; i--) {
      const p = pointAt(pulse.path, Math.max(0, progress - i * .012));
      ctx.lineTo(p.x, p.y);
    }
    ctx.lineWidth = 2.5;
    ctx.stroke();
    ctx.beginPath();
    ctx.fillStyle = "#fff";
    ctx.arc(head.x, head.y, pulse.radius, 0, Math.PI * 2);
    ctx.fill();
    if (labels.length < 10 && !labels.some(p =>
      Math.abs(p.y - head.y) < 24 && Math.abs(p.x - head.x) < 240
    )) {
      ctx.fillStyle = pulse.color;
      ctx.fillText(pulse.label, head.x + 9, head.y - 12);
      labels.push(head);
    }
  }
  pulses.length = remaining;
  ctx.restore();
}
