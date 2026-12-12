import {
  formatUtcShort,
  type LivePlumeItem,
  type LiveTicketItem,
  type LiveTileItem,
} from "@/lib/orderblock/meteora-adapter";
import type {
  SnapshotPayload,
  TimeWindow,
  TokenDetailPayload,
} from "@/types/meteora";
import type { ThemeMode } from "@/types/orderblock";

function getMonoFontFamily(): string {
  if (typeof window === "undefined") return '"JetBrains Mono", monospace';
  const resolved = getComputedStyle(document.documentElement)
    .getPropertyValue("--font-num-family")
    .trim();
  return resolved ? `${resolved}, monospace` : '"JetBrains Mono", monospace';
}

function windowDurationSecs(win: TimeWindow): number {
  switch (win) {
    case "5m":
      return 300;
    case "15m":
      return 900;
    case "1h":
      return 3600;
    case "6h":
      return 21_600;
  }
}

export function drawPulseCanvas(
  cv: HTMLCanvasElement,
  snapshot: SnapshotPayload,
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const isLight = theme === "light";
  const bull = isLight ? "14,159,99" : "25,229,140";
  const bear = isLight ? "226,61,79" : "255,59,92";
  const spineRgb = isLight ? "28,38,64" : "232,241,255";

  const w = cv.width;
  const h = cv.height;
  ctx.clearRect(0, 0, w, h);
  const midY = (47 / 82) * h;
  const zeroX = (298 / 672) * w;

  // Baseline hairline
  ctx.strokeStyle = `rgba(${spineRgb},0.22)`;
  ctx.lineWidth = 1.2;
  ctx.beginPath();
  ctx.moveTo(0, midY);
  ctx.lineTo(w - 110, midY);
  ctx.stroke();

  const source = snapshot.searchUniverse.length
    ? snapshot.searchUniverse
    : snapshot.rows;

  const negReturns = source
    .filter((r) => r.returnPct !== null && r.returnPct < 0)
    .map((r) => r.returnPct as number)
    .sort((a, b) => a - b); // most negative left -> closest to 0 right
  const posReturns = source
    .filter((r) => r.returnPct !== null && r.returnPct > 0)
    .map((r) => r.returnPct as number)
    .sort((a, b) => a - b); // smallest positive near zeroX -> max right

  const maxAbsNeg = Math.max(1, ...negReturns.map((v) => Math.abs(v)));
  const maxPos = Math.max(1, ...posReturns);

  if (negReturns.length > 0) {
    negReturns.forEach((val, idx) => {
      const frac = negReturns.length === 1 ? 0.5 : idx / (negReturns.length - 1);
      const px = 14 + frac * (zeroX - 22);
      const mag = Math.min(1, Math.abs(val) / maxAbsNeg) * (midY * 0.68);
      const py = midY + 4 + mag;
      ctx.strokeStyle = `rgba(${bear},0.35)`;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(px, midY);
      ctx.lineTo(px, py);
      ctx.stroke();
      ctx.fillStyle = `rgba(${bear},0.9)`;
      ctx.beginPath();
      ctx.arc(px, py, 2.2, 0, Math.PI * 2);
      ctx.fill();
    });
  }

  if (posReturns.length > 0) {
    posReturns.forEach((val, idx) => {
      const frac = posReturns.length === 1 ? 0.5 : idx / (posReturns.length - 1);
      const px = zeroX + 10 + frac * (w - zeroX - 135);
      const mag = Math.min(1, val / maxPos) * (midY * 0.8);
      const py = midY - 4 - mag;
      ctx.strokeStyle = `rgba(${bull},0.35)`;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(px, midY);
      ctx.lineTo(px, py);
      ctx.stroke();
      ctx.fillStyle = `rgba(${bull},0.92)`;
      ctx.beginPath();
      ctx.arc(px, py, 2.2, 0, Math.PI * 2);
      ctx.fill();
    });
  }

  // Group breadth/return leader beam
  const leaderGroup = snapshot.groups.find((g) => g.returnPct !== null);
  if (leaderGroup && leaderGroup.returnPct !== null) {
    const isUp = leaderGroup.returnPct >= 0;
    const mag = Math.min(1, Math.abs(leaderGroup.returnPct) / (isUp ? maxPos : maxAbsNeg));
    const bx = isUp
      ? zeroX + 12 + mag * (w - zeroX - 142)
      : 16 + (1 - mag) * (zeroX - 24);
    ctx.strokeStyle = "rgba(111,163,255,0.72)";
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.moveTo(zeroX, midY);
    ctx.lineTo(bx, midY);
    ctx.stroke();
    ctx.fillStyle = "rgba(111,163,255,0.95)";
    ctx.beginPath();
    ctx.arc(bx, midY, 2.6, 0, Math.PI * 2);
    ctx.fill();
  }
}

export function drawAxisCanvas(
  cv: HTMLCanvasElement,
  minRet: number,
  maxRet: number,
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const isLight = theme === "light";
  const bull = isLight ? "14,159,99" : "25,229,140";
  const bear = isLight ? "226,61,79" : "255,59,92";
  const spineRgb = isLight ? "28,38,64" : "232,241,255";
  const ink3 = isLight ? "rgba(95,107,128,0.85)" : "rgba(94,108,130,0.9)";

  const w = cv.width;
  const h = cv.height;
  ctx.clearRect(0, 0, w, h);
  const sx = w / 66;
  const sy = h / 1072;
  const zeroY = (702.857 - 92) * sy;

  ctx.fillStyle = `rgba(${bull},0.75)`;
  ctx.fillRect(10 * sx, 20 * sy, 2 * sx, zeroY - 26 * sy);
  ctx.fillStyle = `rgba(${bear},0.75)`;
  ctx.fillRect(10 * sx, zeroY + 6 * sy, 2 * sx, h - zeroY - 42 * sy);

  const posMax = Math.max(1, maxRet);
  const negMax = Math.max(1, Math.abs(minRet));
  const posFracs = [1.0, 0.66, 0.33];
  const negFracs = [0.33, 0.66, 1.0];

  const ticks: Array<{ l: string; y: number; z?: boolean }> = [
    ...posFracs.map((f) => ({
      l: `+${(posMax * f).toFixed(posMax * f >= 10 ? 0 : 1)}`,
      y: 20 + (1 - f) * (610.857 - 26),
    })),
    { l: "0%", y: 610.857, z: true },
    ...negFracs.map((f) => ({
      l: `−${(negMax * f).toFixed(negMax * f >= 10 ? 0 : 1)}`,
      y: 610.857 + f * (1030 - 610.857),
    })),
  ];

  ctx.font = `600 ${Math.round(11 * sx)}px ${getMonoFontFamily()}`;
  ctx.textAlign = "right";
  ctx.textBaseline = "middle";
  ticks.forEach((t) => {
    const ty = t.y * sy;
    ctx.strokeStyle = t.z
      ? `rgba(${spineRgb},0.65)`
      : `rgba(${spineRgb},0.22)`;
    ctx.lineWidth = t.z ? 1.6 : 1;
    ctx.beginPath();
    ctx.moveTo(w - 10 * sx, ty);
    ctx.lineTo(w, ty);
    ctx.stroke();
    ctx.fillStyle = t.z ? `rgba(${spineRgb},0.95)` : ink3;
    ctx.fillText(t.l, w - 14 * sx, ty);
  });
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
  ctx.clearRect(0, 0, w, h);
  const sx = w / 540;
  const sy = h / 1088;
  const startX = 6 * sx;
  const endX = 530 * sx;
  const zeroY = (702.857 - 94) * sy;

  // Subtle background grid funnel
  for (let x = startX + 16; x < endX - 6; x += 8) {
    const progress = (x - startX) / (endX - startX);
    const topReach = zeroY - (1 - Math.pow(1 - progress, 1.8)) * (zeroY - 12 * sy);
    const botReach =
      zeroY + (1 - Math.pow(1 - progress, 1.8)) * (h - 32 * sy - zeroY);
    const alpha = (0.05 + progress * 0.1).toFixed(2);
    // fillStyle depends only on the column, not on y: set it once per column
    ctx.fillStyle = `rgba(${bull},${alpha})`;
    for (let y = topReach; y < zeroY; y += 8) {
      ctx.fillRect(x, y, 2, 2);
    }
    ctx.fillStyle = `rgba(${bear},${alpha})`;
    for (let y = zeroY + 4; y < botReach; y += 8) {
      ctx.fillRect(x, y, 2, 2);
    }
  }

  // Blue horizontal benchmark reference beams for top active groups
  const groupBeams = snapshot.groups
    .filter((g) => g.returnPct !== null)
    .slice(0, 2);
  groupBeams.forEach((gItem) => {
    const ret = gItem.returnPct as number;
    const clamped = Math.max(-5, Math.min(5, ret));
    const by =
      clamped >= 0
        ? zeroY - (clamped / 5) * (zeroY - 40 * sy)
        : zeroY + (Math.abs(clamped) / 5) * (h - 50 * sy - zeroY);
    const grad = ctx.createLinearGradient(startX, 0, endX, 0);
    grad.addColorStop(0, "rgba(47,107,255,0)");
    grad.addColorStop(0.35, "rgba(47,107,255,0.45)");
    grad.addColorStop(1, "rgba(111,163,255,0.68)");
    ctx.strokeStyle = grad;
    ctx.lineWidth = 2.2;
    ctx.beginPath();
    ctx.moveTo(startX + 40, by);
    ctx.lineTo(endX, by);
    ctx.stroke();
  });

  // Draw real token return trajectories, breaking cleanly across `isGap` segments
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
      ? `rgba(${st.isTop ? bullHi : bull},${st.isTop ? 0.56 : 0.25})`
      : `rgba(${st.isTop ? bearHi : bear},${st.isTop ? 0.56 : 0.25})`;
    ctx.lineWidth = st.isTop ? 1.5 : 1.0;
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

  // Real UTC rolling window timestamps along bottom edge
  const endTs =
    snapshot.asOf > 0 ? snapshot.asOf : Math.floor(Date.now() / 1000);
  const span = windowDurationSecs(snapshot.window);
  const startTs = endTs - span;
  const steps = 5;
  ctx.font = `600 ${Math.round(11 * sx)}px ${getMonoFontFamily()}`;
  for (let i = 0; i <= steps; i++) {
    const frac = i / steps;
    const xPos = (6 + frac * (532 - 6)) * sx;
    const ts = Math.round(startTs + frac * span);
    ctx.textAlign = i === 0 ? "left" : i === steps ? "right" : "center";
    ctx.strokeStyle = `rgba(${spineRgb},0.22)`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(xPos, h - 22 * sy);
    ctx.lineTo(xPos, h - 16 * sy);
    ctx.stroke();
    ctx.fillStyle = i === steps ? `rgba(${spineRgb},0.95)` : ink3;
    ctx.fillText(
      i === steps ? `${formatUtcShort(ts)} UTC` : formatUtcShort(ts),
      xPos,
      h - 6 * sy,
    );
  }
}

export function drawWallsCanvas(
  cv: HTMLCanvasElement,
  snapshot: SnapshotPayload,
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const isLight = theme === "light";
  const bull = isLight ? "14,159,99" : "25,229,140";
  const bear = isLight ? "226,61,79" : "255,59,92";
  const spineRgb = isLight ? "28,38,64" : "232,241,255";

  const w = cv.width;
  const h = cv.height;
  ctx.clearRect(0, 0, w, h);
  const sx = w / 540;
  const sy = h / 1088;
  const topGateY1 = (104 - 94) * sy;
  const botGateY2 = (1052.19 + 99.81 - 94) * sy;
  const zeroY = (702.857 - 94) * sy;

  // Clean structural right edge guide
  const g = ctx.createLinearGradient(512 * sx, 0, 534 * sx, 0);
  g.addColorStop(0, "rgba(0,0,0,0)");
  g.addColorStop(1, `rgba(${spineRgb},0.08)`);
  ctx.fillStyle = g;
  ctx.fillRect(512 * sx, topGateY1, 22 * sx, botGateY2 - topGateY1);

  // Data-driven volume/flow density histogram binned by observed return along right gate edge
  const rows = snapshot.searchUniverse.length ? snapshot.searchUniverse : snapshot.rows;
  if (!rows.length) return;

  const bins = 28;
  const spanY = Math.max(1, botGateY2 - topGateY1);
  const binVol = new Array<number>(bins).fill(0);
  const binBull = new Array<number>(bins).fill(0);

  for (const r of rows) {
    const vol = Math.max(0, r.volumeUsd);
    if (vol <= 0) continue;
    const ret = r.returnPct ?? (r.netFlowUsd >= 0 ? 1 : -1);
    const norm = Math.max(0, Math.min(1, 0.5 - ret / 24));
    const idx = Math.max(0, Math.min(bins - 1, Math.floor(norm * (bins - 1))));
    binVol[idx] += vol;
    if (ret >= 0) binBull[idx] += vol;
  }

  const maxBin = Math.max(1, ...binVol);
  const barH = Math.max(4, (spanY / bins) * 0.65);
  for (let i = 0; i < bins; i++) {
    if (binVol[i] <= 0) continue;
    const frac = Math.min(1, Math.sqrt(binVol[i] / maxBin));
    const bw = Math.max(4, frac * 34) * sx;
    const by = topGateY1 + (i / bins) * spanY;
    const isUp = by <= zeroY || binBull[i] >= binVol[i] * 0.5;
    ctx.fillStyle = `rgba(${isUp ? bull : bear},${(0.18 + frac * 0.48).toFixed(2)})`;
    ctx.fillRect(534 * sx - bw, by, bw, barH);
  }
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

  ctx.beginPath();
  ctx.moveTo(lx0, lyTop);
  ctx.bezierCurveTo(
    lx0 + 74 * sx,
    lyTop + 34 * sy,
    lx1,
    lyMid - 64 * sy,
    lx1,
    lyMid,
  );
  ctx.bezierCurveTo(
    lx1,
    lyMid + 64 * sy,
    lx0 + 74 * sx,
    lyBot - 34 * sy,
    lx0,
    lyBot,
  );
  ctx.quadraticCurveTo(lx0 + 18 * sx, lyMid, lx0, lyTop);
  ctx.closePath();
  ctx.fillStyle = isLight ? "rgba(15,23,42,0.88)" : "#020306";
  ctx.fill();
  ctx.strokeStyle = isLight
    ? "rgba(28,38,64,0.35)"
    : "rgba(232,241,255,0.16)";
  ctx.lineWidth = 1.4;
  ctx.stroke();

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

function drawSparklinePath(
  ctx: CanvasRenderingContext2D,
  values: Array<number | null>,
  w: number,
  h: number,
  padX: number,
  padY: number,
  strokeCss: string,
  lineWidth: number,
) {
  const valid = values.filter((v): v is number => v !== null && Number.isFinite(v));
  if (valid.length === 0) return;

  const min = Math.min(...valid);
  const max = Math.max(...valid);
  const span = max - min || 1;
  const steps = Math.max(2, values.length);

  ctx.beginPath();
  let drawing = false;
  let lastPt: { x: number; y: number } | null = null;
  for (let i = 0; i < values.length; i++) {
    const val = values[i];
    const px = padX + (i / (steps - 1)) * (w - padX * 2);
    if (val === null || !Number.isFinite(val)) {
      drawing = false;
      continue;
    }
    const norm = (val - min) / span;
    const py = h - padY - norm * (h - padY * 2);
    if (!drawing) {
      ctx.moveTo(px, py);
      drawing = true;
    } else {
      ctx.lineTo(px, py);
    }
    lastPt = { x: px, y: py };
  }
  ctx.strokeStyle = strokeCss;
  ctx.lineWidth = lineWidth;
  ctx.stroke();

  if (lastPt) {
    ctx.fillStyle = strokeCss;
    ctx.beginPath();
    ctx.arc(lastPt.x, lastPt.y, lineWidth + 1.2, 0, Math.PI * 2);
    ctx.fill();
  }
}

export function drawTileCanvas(
  cv: HTMLCanvasElement,
  t: LiveTileItem,
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const isBu = t.side === "bu";
  const w = cv.width;
  const h = cv.height;
  const isLight = theme === "light";
  const bullRgb = isLight ? "14,159,99" : "25,229,140";
  const bearRgb = isLight ? "226,61,79" : "255,59,92";
  const hiRgb = isBu
    ? isLight
      ? "8,122,74"
      : "124,255,196"
    : isLight
      ? "194,29,60"
      : "255,154,168";

  ctx.clearRect(0, 0, w, h);

  // Proportional Buy vs Sell USD bar along bottom edge (real swap volume split)
  const totalFlow = t.row.buyUsd + t.row.sellUsd;
  if (totalFlow > 0) {
    const buyFrac = t.row.buyUsd / totalFlow;
    const barH = 3;
    const buyW = w * buyFrac;
    ctx.fillStyle = `rgba(${bullRgb},0.55)`;
    ctx.fillRect(0, h - barH, buyW, barH);
    ctx.fillStyle = `rgba(${bearRgb},0.55)`;
    ctx.fillRect(buyW, h - barH, w - buyW, barH);
  }

  drawSparklinePath(
    ctx,
    t.row.sparkline,
    w,
    h,
    4,
    8,
    `rgba(${hiRgb},0.78)`,
    1.8,
  );
}

export function drawTicketChart(
  cv: HTMLCanvasElement,
  tk: LiveTicketItem,
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const w = cv.width;
  const h = cv.height;
  const isBu = tk.side === "buy";
  const isLight = theme === "light";
  const hi = isBu
    ? isLight
      ? "8,122,74"
      : "124,255,196"
    : isLight
      ? "194,29,60"
      : "255,154,168";
  const vwapCol = isLight
    ? "rgba(37,99,235,0.65)"
    : "rgba(111,163,255,0.72)";
  ctx.clearRect(0, 0, w, h);

  // Horizontal grid hairlines matching output/orderblock.html
  ctx.strokeStyle = isLight
    ? "rgba(15,23,42,0.06)"
    : "rgba(255,255,255,0.05)";
  ctx.lineWidth = 1;
  for (let i = 1; i <= 4; i++) {
    const gy = Math.round((h / 5) * i) + 0.5;
    ctx.beginPath();
    ctx.moveTo(0, gy);
    ctx.lineTo(w, gy);
    ctx.stroke();
  }

  const candles = tk.row.cardOhlcv;
  if (candles && candles.length >= 2) {
    const lows = candles.map((c) => c.low);
    const highs = candles.map((c) => c.high);
    const minP = Math.min(...lows);
    const maxP = Math.max(...highs);
    const spanP = maxP - minP || minP * 0.005 || 1;
    const maxVol = Math.max(1, ...candles.map((c) => c.volumeUsd));
    const padX = 10;
    const topPad = 12;
    const botPad = 24;
    const plotH = h - topPad - botPad;
    const toY = (v: number) => topPad + plotH - ((v - minP) / spanP) * plotH;
    const step = (w - padX * 2) / candles.length;
    const cw = Math.max(3, Math.min(10, step * 0.6));

    // Flow zone around latest close
    const lastClose = candles[candles.length - 1].close;
    const zoneY = toY(lastClose) - h * 0.08;
    ctx.fillStyle = isBu ? "rgba(25,229,140,0.09)" : "rgba(255,59,92,0.09)";
    ctx.fillRect(0, zoneY, w, h * 0.16);

    candles.forEach((c, idx) => {
      const cx = padX + idx * step + step / 2;
      const up = c.close >= c.open;
      const cCol = up
        ? isLight
          ? "#0E9F63"
          : "#19E58C"
        : isLight
          ? "#E23D4F"
          : "#FF3B5C";

      const vh = (c.volumeUsd / maxVol) * (botPad - 6);
      ctx.fillStyle = up ? "rgba(25,229,140,0.22)" : "rgba(255,59,92,0.22)";
      ctx.fillRect(cx - cw / 2, h - vh - 2, cw, vh);

      ctx.strokeStyle = cCol;
      ctx.lineWidth = 1.3;
      ctx.beginPath();
      ctx.moveTo(cx, toY(c.high));
      ctx.lineTo(cx, toY(c.low));
      ctx.stroke();

      const yO = toY(c.open);
      const yC = toY(c.close);
      ctx.fillStyle = cCol;
      ctx.fillRect(
        cx - cw / 2,
        Math.min(yO, yC),
        cw,
        Math.max(2.5, Math.abs(yC - yO)),
      );
    });

    if (tk.row.vwapUsd && tk.row.vwapUsd >= minP && tk.row.vwapUsd <= maxP) {
      const vy = toY(tk.row.vwapUsd);
      ctx.setLineDash([4, 3]);
      ctx.strokeStyle = vwapCol;
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.moveTo(0, vy);
      ctx.lineTo(w, vy);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // Close curve overlay for crisp live legibility
    drawSparklinePath(
      ctx,
      candles.map((c) => c.close),
      w,
      h,
      padX + step / 2,
      topPad,
      `rgba(${hi},0.88)`,
      1.5,
    );
    return;
  }

  const spk = tk.row.sparkline;
  const valid = spk.filter((v): v is number => v !== null && Number.isFinite(v));
  if (valid.length === 0) return;

  const min = Math.min(...valid);
  const max = Math.max(...valid);
  const span = max - min || min * 0.005 || 1;
  const padX = 10;
  const padY = 14;
  const steps = Math.max(2, spk.length);
  const toX = (i: number) => padX + (i / (steps - 1)) * (w - padX * 2);
  const toY = (v: number) => h - padY - ((v - min) / span) * (h - padY * 2);

  // Subtle horizontal flow zone band around latest price
  const lastVal = valid[valid.length - 1];
  const zoneY = toY(lastVal) - h * 0.08;
  ctx.fillStyle = isBu ? "rgba(25,229,140,0.09)" : "rgba(255,59,92,0.09)";
  ctx.fillRect(0, zoneY, w, h * 0.16);

  // Draw real bucketed candlesticks across observed non-null intervals
  let prevCloseVal: number | null = null;
  let cumSum = 0;
  let cumCnt = 0;
  const meanPts: Array<{ x: number; y: number } | null> = [];

  for (let i = 0; i < spk.length; i++) {
    const val = spk[i];
    if (val === null || !Number.isFinite(val)) {
      meanPts.push(null);
      continue;
    }
    const cx = toX(i);
    const openVal = prevCloseVal ?? val;
    const closeVal = val;
    const yOpen = toY(openVal);
    const yClose = toY(closeVal);
    const up = closeVal >= openVal;
    const cCol = up
      ? isLight
        ? "#0E9F63"
        : "#19E58C"
      : isLight
        ? "#E23D4F"
        : "#FF3B5C";

    ctx.strokeStyle = cCol;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(cx, Math.min(yOpen, yClose) - 4);
    ctx.lineTo(cx, Math.max(yOpen, yClose) + 4);
    ctx.stroke();

    ctx.fillStyle = cCol;
    ctx.fillRect(
      cx - 3.5,
      Math.min(yOpen, yClose),
      7,
      Math.max(3, Math.abs(yClose - yOpen)),
    );

    prevCloseVal = closeVal;
    cumSum += val;
    cumCnt += 1;
    meanPts.push({ x: cx, y: toY(cumSum / cumCnt) });
  }

  // Running mean / VWAP proxy curve across non-null buckets
  ctx.beginPath();
  let drawingMean = false;
  for (const pt of meanPts) {
    if (!pt) {
      drawingMean = false;
      continue;
    }
    if (!drawingMean) {
      ctx.moveTo(pt.x, pt.y);
      drawingMean = true;
    } else {
      ctx.lineTo(pt.x, pt.y);
    }
  }
  ctx.strokeStyle = vwapCol;
  ctx.lineWidth = 1.4;
  ctx.stroke();

  drawSparklinePath(
    ctx,
    spk,
    w,
    h,
    padX,
    padY,
    `rgba(${hi},0.92)`,
    1.8,
  );
}

export function drawTicketRail(
  cv: HTMLCanvasElement,
  tk: LiveTicketItem,
  theme: ThemeMode,
) {
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  const w = cv.width;
  const h = cv.height;
  const isLight = theme === "light";
  const bull = isLight ? "14,159,99" : "25,229,140";
  const bear = isLight ? "226,61,79" : "255,59,92";

  ctx.clearRect(0, 0, w, h);
  const total = tk.row.buyUsd + tk.row.sellUsd;
  const buyFrac = total > 0 ? tk.row.buyUsd / total : 0.5;
  const usableH = h - 24;
  const splitY = 12 + usableH * (1 - buyFrac);

  // Buy portion top (bull), Sell portion bottom (bear)
  ctx.fillStyle = `rgba(${bull},0.72)`;
  ctx.fillRect(6, 12, w - 12, Math.max(0, splitY - 12));
  ctx.fillStyle = `rgba(${bear},0.72)`;
  ctx.fillRect(6, splitY, w - 12, Math.max(0, h - 12 - splitY));
}

export function drawInspectorSparkline(
  spk: HTMLCanvasElement,
  row: LivePlumeItem["row"],
  theme: ThemeMode,
) {
  const sctx = spk.getContext("2d");
  if (!sctx) return;
  const isBu = (row.returnPct ?? row.netFlowUsd) >= 0;
  const isLight = theme === "light";
  const hi = isBu
    ? isLight
      ? "8,122,74"
      : "124,255,196"
    : isLight
      ? "194,29,60"
      : "255,154,168";

  sctx.clearRect(0, 0, spk.width, spk.height);
  drawSparklinePath(
    sctx,
    row.sparkline,
    spk.width,
    spk.height,
    3,
    4,
    `rgb(${hi})`,
    2,
  );
}

export function drawInspectorChart(
  ic: HTMLCanvasElement,
  row: LivePlumeItem["row"],
  detail: TokenDetailPayload | null,
  theme: ThemeMode,
) {
  const ictx = ic.getContext("2d");
  if (!ictx) return;
  const isBu = (row.returnPct ?? row.netFlowUsd) >= 0;
  const isLight = theme === "light";
  const hi = isBu
    ? isLight
      ? "8,122,74"
      : "124,255,196"
    : isLight
      ? "194,29,60"
      : "255,154,168";
  const vwapCol = isLight ? "rgba(37,99,235,0.75)" : "rgba(111,163,255,0.85)";
  const ink3 = isLight ? "rgba(95,107,128,0.85)" : "rgba(154,168,189,0.75)";

  const iw = ic.width;
  const ih = ic.height;
  ictx.clearRect(0, 0, iw, ih);

  ictx.strokeStyle = isLight
    ? "rgba(15,23,42,0.06)"
    : "rgba(255,255,255,0.05)";
  ictx.lineWidth = 1;
  for (let g = 1; g <= 4; g++) {
    const gy = Math.round((ih / 5) * g) + 0.5;
    ictx.beginPath();
    ictx.moveTo(0, gy);
    ictx.lineTo(iw, gy);
    ictx.stroke();
  }

  const candles = detail?.ohlcv ?? [];
  if (candles.length === 0) {
    drawSparklinePath(ictx, row.sparkline, iw, ih, 12, 18, `rgb(${hi})`, 2.2);
    ictx.font = `600 13px ${getMonoFontFamily()}`;
    ictx.fillStyle = ink3;
    ictx.textAlign = "left";
    ictx.fillText(detail ? "No OHLCV buckets in window" : "Loading OHLCV…", 14, 24);
    return;
  }

  const lows = candles.map((c) => c.low);
  const highs = candles.map((c) => c.high);
  const minP = Math.min(...lows);
  const maxP = Math.max(...highs);
  const span = maxP - minP || minP * 0.01 || 1;
  const maxVol = Math.max(1, ...candles.map((c) => c.volumeUsd));
  const topPad = 14;
  const botPad = 36;
  const plotH = ih - topPad - botPad;
  const toY = (p: number) => topPad + plotH - ((p - minP) / span) * plotH;

  const step = (iw - 24) / Math.max(1, candles.length);
  const candleW = Math.max(3, Math.min(12, step * 0.58));

  candles.forEach((c, idx) => {
    const cx = 12 + idx * step + step / 2;
    const up = c.close >= c.open;
    const col = up
      ? isLight
        ? "#0E9F63"
        : "#19E58C"
      : isLight
        ? "#E23D4F"
        : "#FF3B5C";

    // Volume bar in bottom strip
    const vh = (c.volumeUsd / maxVol) * (botPad - 8);
    ictx.fillStyle = up ? "rgba(25,229,140,0.22)" : "rgba(255,59,92,0.22)";
    ictx.fillRect(cx - candleW / 2, ih - vh - 4, candleW, vh);

    // Wick & body
    ictx.strokeStyle = col;
    ictx.lineWidth = 1.4;
    ictx.beginPath();
    ictx.moveTo(cx, toY(c.high));
    ictx.lineTo(cx, toY(c.low));
    ictx.stroke();

    const yO = toY(c.open);
    const yC = toY(c.close);
    ictx.fillStyle = col;
    ictx.fillRect(
      cx - candleW / 2,
      Math.min(yO, yC),
      candleW,
      Math.max(2, Math.abs(yC - yO)),
    );
  });

  // Draw VWAP horizontal reference line if available
  if (detail?.vwapUsd && detail.vwapUsd >= minP && detail.vwapUsd <= maxP) {
    const vy = toY(detail.vwapUsd);
    ictx.setLineDash([5, 4]);
    ictx.strokeStyle = vwapCol;
    ictx.lineWidth = 1.4;
    ictx.beginPath();
    ictx.moveTo(0, vy);
    ictx.lineTo(iw, vy);
    ictx.stroke();
    ictx.setLineDash([]);
  }
}
