import {
  type LivePlumeItem,
} from "@/lib/orderblock/meteora-adapter";
import type { SnapshotPayload } from "@/types/meteora";
import type { ThemeMode } from "@/types/orderblock";

let monoFontCache: string | null = null;

function getMonoFontFamily(): string {
  if (monoFontCache) return monoFontCache;
  if (typeof window === "undefined") return '"JetBrains Mono", monospace';
  const resolved = getComputedStyle(document.documentElement)
    .getPropertyValue("--font-num-family")
    .trim();
  monoFontCache = resolved ? `${resolved}, monospace` : '"JetBrains Mono", monospace';
  return monoFontCache;
}

const staticLayerCache = new Map<string, HTMLCanvasElement>();
const STATIC_LAYER_CACHE_MAX = 4;

function getStaticLayer(
  key: string,
  width: number,
  height: number,
  paint: (ctx: CanvasRenderingContext2D) => void,
): HTMLCanvasElement | null {
  if (typeof document === "undefined") return null;
  const cached = staticLayerCache.get(key);
  if (cached) return cached;
  const layer = document.createElement("canvas");
  layer.width = width;
  layer.height = height;
  const ctx = layer.getContext("2d");
  if (!ctx) return null;
  paint(ctx);
  if (staticLayerCache.size >= STATIC_LAYER_CACHE_MAX) {
    const oldest = staticLayerCache.keys().next().value;
    if (oldest !== undefined) staticLayerCache.delete(oldest);
  }
  staticLayerCache.set(key, layer);
  return layer;
}

export function drawPlumeCanvas(
  cv: HTMLCanvasElement,
  items: LivePlumeItem[],
  snapshot: SnapshotPayload,
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const isLight = theme === "light";
  const bull = isLight ? "14,159,99" : "25,229,140";
  const bullHi = isLight ? "8,122,74" : "124,255,196";
  const bear = isLight ? "226,61,79" : "255,59,92";
  const bearHi = isLight ? "194,29,60" : "255,154,168";
  const spineRgb = isLight ? "28,38,64" : "232,241,255";
  const ink3 = isLight ? "rgba(95,107,128,0.85)" : "rgba(94,108,130,0.9)";

  const w = cv.width;
  const h = cv.height;
  const sx = w / 540;
  const sy = h / 1088;
  const startX = 6 * sx;
  const endX = 530 * sx;
  const zeroY = (702.857 - 94) * sy;

  ctx.clearRect(0, 0, w, h);
  const gridLayer = getStaticLayer(`plume-grid:${w}x${h}:${theme}`, w, h, (grid) => {
    // Subtle background grid funnel
    for (let x = startX + 16; x < endX - 6; x += 8) {
      const progress = (x - startX) / (endX - startX);
      const topReach = zeroY - (1 - Math.pow(1 - progress, 1.8)) * (zeroY - 12 * sy);
      const botReach =
        zeroY + (1 - Math.pow(1 - progress, 1.8)) * (h - 32 * sy - zeroY);
      const alpha = (0.05 + progress * 0.1).toFixed(2);
      // fillStyle depends only on the column, not on y: set it once per column
      grid.fillStyle = `rgba(${bull},${alpha})`;
      for (let y = topReach; y < zeroY; y += 8) {
        grid.fillRect(x, y, 2, 2);
      }
      grid.fillStyle = `rgba(${bear},${alpha})`;
      for (let y = zeroY + 4; y < botReach; y += 8) {
        grid.fillRect(x, y, 2, 2);
      }
    }
  });
  if (gridLayer) ctx.drawImage(gridLayer, 0, 0);

  // The fan routes trades to ranked tokens.
  items.forEach((st) => {
    const isUp = st.side === "bu";
    ctx.beginPath();
    let drawing = false;
    st.ptsPath.forEach((p) => {
      if (p.isGap) {
        drawing = false;
        return;
      }
      const px = (p.x - 60) * sx;
      const py = (p.y - 94) * sy;
      if (!drawing) {
        ctx.moveTo(px, py);
        drawing = true;
      } else {
        ctx.lineTo(px, py);
      }
    });
    ctx.strokeStyle = isUp
      ? `rgba(${st.isTop ? bullHi : bull},${st.isTop ? 0.25 : 0.095})`
      : `rgba(${st.isTop ? bearHi : bear},${st.isTop ? 0.25 : 0.095})`;
    ctx.lineWidth = st.isTop ? 1.4 : 1.05;
    ctx.stroke();
  });

  // 0% zero-return spine
  const spGrad = ctx.createLinearGradient(startX, 0, endX, 0);
  spGrad.addColorStop(0, `rgba(${spineRgb},0.9)`);
  spGrad.addColorStop(1, `rgba(${spineRgb},0.55)`);
  ctx.strokeStyle = spGrad;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(startX, zeroY);
  ctx.lineTo(endX, zeroY);
  ctx.stroke();

  ctx.font = `600 ${Math.round(12 * sx)}px ${getMonoFontFamily()}`;
  ctx.fillStyle = ink3;
  ctx.fillText(`${items.length} ROUTES  /  ${snapshot.window.toUpperCase()}`, startX, h - 6 * sy);
  ctx.textAlign = "right";
  ctx.fillText("RANK BY SIDE", endX, h - 6 * sy);
  ctx.textAlign = "left";
}

export function drawLadderCanvas(cv: HTMLCanvasElement, theme: ThemeMode) {
  const ctxL = cv.getContext("2d");
  if (!ctxL) return;
  const isLight = theme === "light";
  const bullHi = isLight ? "8,122,74" : "124,255,196";
  const bearHi = isLight ? "194,29,60" : "255,154,168";
  const spineRgb = isLight ? "28,38,64" : "232,241,255";

  const wl = cv.width;
  const hl = cv.height;
  ctxL.clearRect(0, 0, wl, hl);
  const sxL = wl / 118;
  const syL = hl / 1072;

  const gTop1 = (104 - 92) * syL;
  const gTop2 = (104 + 99.81 - 92) * syL;
  const gBot1 = (1052.19 - 92) * syL;
  const gBot2 = (1052.19 + 99.81 - 92) * syL;

  const topCol = `rgba(${bullHi},0.62)`;
  const botCol = `rgba(${bearHi},0.62)`;
  const midCol = `rgba(${spineRgb},0.22)`;

  for (let y = gTop1; y <= gBot2; y += 4.0) {
    const inTop = y >= gTop1 && y <= gTop2;
    const inBot = y >= gBot1 && y <= gBot2;
    let len: number;
    if (inTop || inBot) {
      len = 94 * sxL;
    } else {
      const frac = (y - gTop2) / (gBot1 - gTop2);
      const arch = Math.sin(frac * Math.PI);
      len = (92 - arch * 68) * sxL;
    }
    ctxL.fillStyle = inTop ? topCol : inBot ? botCol : midCol;
    ctxL.fillRect(9 * sxL, y, len, 1.8);
  }

  function drawBracket(y1: number, y2: number, col: string) {
    if (!ctxL) return;
    ctxL.strokeStyle = col;
    ctxL.lineWidth = 1.6;
    const x1 = 9 * sxL;
    const x2 = 105 * sxL;
    const arm = 12 * sxL;
    ctxL.beginPath();
    ctxL.moveTo(x1, y1 + arm);
    ctxL.lineTo(x1, y1);
    ctxL.lineTo(x1 + arm, y1);
    ctxL.moveTo(x2 - arm, y1);
    ctxL.lineTo(x2, y1);
    ctxL.lineTo(x2, y1 + arm);
    ctxL.moveTo(x1, y2 - arm);
    ctxL.lineTo(x1, y2);
    ctxL.lineTo(x1 + arm, y2);
    ctxL.moveTo(x2 - arm, y2);
    ctxL.lineTo(x2, y2);
    ctxL.lineTo(x2, y2 - arm);
    ctxL.stroke();
  }
  drawBracket(gTop1, gTop2, `rgba(${bullHi},0.85)`);
  drawBracket(gBot1, gBot2, `rgba(${bearHi},0.85)`);
}

export function drawLensCanvas(
  cv: HTMLCanvasElement,
  items: LivePlumeItem[],
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const isLight = theme === "light";
  const bull = isLight ? "14,159,99" : "25,229,140";
  const bullHi = isLight ? "8,122,74" : "124,255,196";
  const bear = isLight ? "226,61,79" : "255,59,92";
  const bearHi = isLight ? "194,29,60" : "255,154,168";

  const w = cv.width;
  const h = cv.height;
  ctx.clearRect(0, 0, w, h);
  const sx = w / 690;
  const sy = h / 1200;

  const lx0 = (690 - 686) * sx;
  const lx1 = (810 - 686) * sx;
  const lyTop = 204 * sy;
  const lyBot = 1052 * sy;
  const lyMid = 596 * sy;

  const lensBase = getStaticLayer(`lens-base:${w}x${h}:${theme}`, w, h, (base) => {
    base.beginPath();
    base.moveTo(lx0, lyTop);
    base.bezierCurveTo(
      lx0 + 74 * sx,
      lyTop + 34 * sy,
      lx1,
      lyMid - 64 * sy,
      lx1,
      lyMid,
    );
    base.bezierCurveTo(
      lx1,
      lyMid + 64 * sy,
      lx0 + 74 * sx,
      lyBot - 34 * sy,
      lx0,
      lyBot,
    );
    base.quadraticCurveTo(lx0 + 18 * sx, lyMid, lx0, lyTop);
    base.closePath();
    base.fillStyle = isLight ? "rgba(15,23,42,0.88)" : "#020306";
    base.fill();
    base.strokeStyle = isLight
      ? "rgba(28,38,64,0.35)"
      : "rgba(232,241,255,0.16)";
    base.lineWidth = 1.4;
    base.stroke();
  });
  if (lensBase) ctx.drawImage(lensBase, 0, 0);

  items
    .filter((s) => s.lens)
    .forEach((st, idx) => {
      const l = st.lens!;
      const isBu = st.side === "bu";
      const startX = (l.sx - 686) * sx;
      const gateY = l.sy * sy;
      const cp1x = (l.cp1x - 686) * sx;
      const cp2x = (l.cp2x - 686) * sx;
      const endX = (l.ex - 686) * sx;
      const endY = l.ey * sy;

      ctx.beginPath();
      ctx.moveTo(startX, gateY);
      ctx.bezierCurveTo(cp1x, gateY, cp2x, endY, endX, endY);
      ctx.strokeStyle = isBu
        ? `rgba(${bull},${st.isCard ? 0.58 : 0.25})`
        : `rgba(${bear},${st.isCard ? 0.58 : 0.25})`;
      ctx.lineWidth = st.isCard ? 1.5 : 1.0;
      ctx.stroke();

      if (idx % 3 === 0 || st.isCard) {
        const u = 0.52;
        const bx =
          Math.pow(1 - u, 3) * startX +
          3 * Math.pow(1 - u, 2) * u * cp1x +
          3 * (1 - u) * u * u * cp2x +
          Math.pow(u, 3) * endX;
        const by =
          Math.pow(1 - u, 3) * gateY +
          3 * Math.pow(1 - u, 2) * u * gateY +
          3 * (1 - u) * u * u * endY +
          Math.pow(u, 3) * endY;
        ctx.fillStyle = isBu
          ? `rgba(${bullHi},0.9)`
          : `rgba(${bearHi},0.9)`;
        ctx.beginPath();
        ctx.arc(bx, by, st.isCard ? 2.4 : 1.7, 0, Math.PI * 2);
        ctx.fill();
      }
    });
}

export function drawSpineCanvas(cv: HTMLCanvasElement, theme: ThemeMode) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const isLight = theme === "light";
  const w = cv.width;
  const h = cv.height;
  ctx.clearRect(0, 0, w, h);
  const sx = w / 1880;
  const sy = h / 186.857;
  const xBeacon = (66 - 40) * sx;
  const xGate = (690 - 40) * sx;
  const xLens = (810 - 40) * sx;
  const xEnd = (1896 - 40) * sx;
  const yLow = (702.857 - 556) * sy;
  const yMid = (596 - 556) * sy;

  ctx.beginPath();
  ctx.moveTo(xBeacon, yLow);
  ctx.lineTo(xGate, yLow);
  ctx.bezierCurveTo(
    xGate + 58 * sx,
    yLow,
    xLens - 58 * sx,
    yMid,
    xLens,
    yMid,
  );
  ctx.lineTo(xEnd, yMid);

  ctx.strokeStyle = isLight
    ? "rgba(88,86,242,0.22)"
    : "rgba(169,184,255,0.28)";
  ctx.lineWidth = 6;
  ctx.stroke();

  ctx.strokeStyle = isLight
    ? "rgba(28,38,64,0.85)"
    : "rgba(232,241,255,0.9)";
  ctx.lineWidth = 1.6;
  ctx.stroke();
}
