"use client";

import { useEffect, useRef } from "react";
import {
  drawTicketChart,
  drawTicketRail,
} from "@/components/orderblock/canvas-drawers";
import {
  formatUsdCompact,
  formatVenueList,
  shortMint,
  type LiveTicketItem,
} from "@/lib/orderblock/meteora-adapter";
import type { ThemeMode } from "@/types/orderblock";

interface TicketListProps {
  tickets: LiveTicketItem[];
  theme: ThemeMode;
  brushedMints: Set<string>;
  revealedBridges: number;
  revealedTickets: number;
  onHoverTicket: (tk: LiveTicketItem) => void;
  onLeaveTicket: () => void;
  onClickTicket: (tk: LiveTicketItem) => void;
}

export function TicketList({
  tickets,
  theme,
  brushedMints,
  revealedBridges,
  revealedTickets,
  onHoverTicket,
  onLeaveTicket,
  onClickTicket,
}: TicketListProps) {
  const chartRefs = useRef<Map<string, HTMLCanvasElement>>(new Map());
  const railRefs = useRef<Map<string, HTMLCanvasElement>>(new Map());

  useEffect(() => {
    tickets.forEach((tk) => {
      const cc = chartRefs.current.get(tk.mint);
      const rail = railRefs.current.get(tk.mint);
      if (cc) drawTicketChart(cc, tk, theme);
      if (rail) drawTicketRail(rail, tk, theme);
    });
  }, [tickets, theme]);

  return (
    <>
      <div id="bridges">
        {tickets.map((tk, idx) => {
          const isBu = tk.side === "buy";
          const isLit = brushedMints.has(tk.mint);
          const isIn = idx < revealedBridges;
          return (
            <div
              key={tk.mint}
              className={`bridge ${isBu ? "ob-bull" : "ob-bear"}${isLit ? " lit" : ""}${isIn ? " in" : ""}`}
              data-k={tk.row.symbol}
              data-mint={tk.mint}
              style={{
                left: "1340px",
                top: `${tk.bridgeY}px`,
                width: "28px",
              }}
            />
          );
        })}
      </div>

      <div id="tickets">
        {tickets.map((tk, idx) => {
          const r = tk.row;
          const isBu = tk.side === "buy";
          const scRgb = isBu
            ? theme === "light"
              ? "14,159,99"
              : "25,229,140"
            : theme === "light"
              ? "226,61,79"
              : "255,59,92";
          const isLit = brushedMints.has(tk.mint);
          const isIn = idx < revealedTickets;

          const ringSize = tk.hero ? 36 : 28;
          const ringR = tk.hero ? 16.5 : 12.75;
          const ringC = tk.hero ? 103.67 : 80.11;
          const ringStroke = tk.hero ? 3 : 2.5;
          const dashOff = (ringC * (1 - tk.buySharePct / 100)).toFixed(2);
          const buyPct = Math.max(0, Math.min(100, tk.buySharePct));
          const sellPct = 100 - buyPct;
          const buyPips = Math.max(0, Math.min(5, Math.round(buyPct / 20)));
          const grad = isBu ? "#0E7A49" : "#A3172E";

          // Compute live beacon position inside chart canvas from sparkline
          const spk = r.sparkline;
          const validVals = spk.filter((v): v is number => v !== null && Number.isFinite(v));
          let lpLeft = tk.chartW - 22;
          let lpTop = tk.chartH / 2;
          if (validVals.length >= 2) {
            const min = Math.min(...validVals);
            const max = Math.max(...validVals);
            const span = max - min || 1;
            let lastIdx = spk.length - 1;
            while (lastIdx >= 0 && spk[lastIdx] === null) lastIdx--;
            if (lastIdx >= 0 && spk[lastIdx] !== null) {
              const norm = ((spk[lastIdx] as number) - min) / span;
              lpLeft = 8 + (lastIdx / Math.max(1, spk.length - 1)) * (tk.chartW - 16);
              lpTop = tk.chartH - 12 - norm * (tk.chartH - 24);
            }
          }

          const pcIsDash = tk.pcText === "—";

          return (
            <div
              key={tk.mint}
              className={`ticket ${tk.side} ${tk.rank} ${tk.hero ? "hero" : "std"} ${isBu ? "ob-bull" : "ob-bear"}${isLit ? " lit" : ""}${isIn ? " in" : ""}`}
              data-tk={r.symbol}
              data-mint={tk.mint}
              data-sec={r.category}
              role="button"
              tabIndex={0}
              aria-pressed={isLit}
              aria-label={`${r.symbol}, ticket #${tk.rk}, ${tk.pcText}, ${tk.priceText}. Inspect token`}
              style={{
                left: "1368px",
                top: `${tk.top}px`,
                width: "528px",
                height: `${tk.h}px`,
              }}
              onMouseEnter={() => onHoverTicket(tk)}
              onMouseLeave={onLeaveTicket}
              onClick={(e) => {
                e.stopPropagation();
                onClickTicket(tk);
              }}
              onFocus={() => onHoverTicket(tk)}
              onBlur={onLeaveTicket}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onClickTicket(tk);
                }
              }}
            >
              <div className="gb" />
              {tk.hero ? (
                <>
                  <div className="sheen" />
                  <div className="spec" />
                </>
              ) : null}
              <div className={`acc${tk.side === "buy" ? " pulse" : ""}`} />

              {tk.hero ? (
                <div
                  className="plan"
                  style={
                    {
                      left: "32px",
                      top: "168px",
                      width: "484px",
                      "--vfs": "18.26px",
                      "--lfs": "12.85px",
                    } as React.CSSProperties
                  }
                >
                  <div
                    className="cells"
                    style={{ "--vfs": "15.39px" } as React.CSSProperties}
                  >
                    <div className="pcell t1">
                      <div className="k">BUY USD</div>
                      <div className="v">{formatUsdCompact(r.buyUsd)}</div>
                    </div>
                    <div className="pcell sl">
                      <div className="k">SELL USD</div>
                      <div className="v">{formatUsdCompact(r.sellUsd)}</div>
                    </div>
                    <div className="pcell en">
                      <div className="k">NET FLOW</div>
                      <div className="v">{tk.netFlowText}</div>
                    </div>
                    <div className="pcell en">
                      <div className="k">LIQUIDITY</div>
                      <div className="v">{formatUsdCompact(r.liquidityUsd)}</div>
                    </div>
                    <div className="pcell rr">
                      <div className="k">SWAPS / TX</div>
                      <div className="v">
                        {r.swaps} / {r.uniqueSignatures}
                      </div>
                    </div>
                  </div>
                  <div
                    className="rrbar"
                    title={`Buy share ${buyPct}% / Sell share ${sellPct}%`}
                  >
                    <i
                      className="r0"
                      style={{
                        left: "0%",
                        width: `${buyPct}%`,
                        background:
                          theme === "light"
                            ? "linear-gradient(90deg,#0E9F63,#087A4A)"
                            : "linear-gradient(90deg,#19E58C,#7CFFC4)",
                      }}
                    />
                    <i
                      className="r1"
                      style={{
                        left: `${buyPct}%`,
                        width: `${sellPct}%`,
                        background:
                          theme === "light"
                            ? "linear-gradient(90deg,#E23D4F,#C21D3C)"
                            : "linear-gradient(90deg,#FF3B5C,#FF9AA8)",
                      }}
                    />
                  </div>
                </div>
              ) : (
                <div
                  className="lvlstrip nosep"
                  style={
                    {
                      left: "32px",
                      width: "484px",
                      "--vfs": "15.39px",
                      "--lfs": "12.59px",
                      top: "94px",
                    } as React.CSSProperties
                  }
                >
                  <span className="g t1">
                    <span className="k">BUY</span>
                    <span className="v">{formatUsdCompact(r.buyUsd)}</span>
                  </span>
                  <span className="sp">·</span>
                  <span className="g sl">
                    <span className="k">SELL</span>
                    <span className="v">{formatUsdCompact(r.sellUsd)}</span>
                  </span>
                  <span className="sp">·</span>
                  <span className="g en">
                    <span className="k">NET</span>
                    <span className="v">{tk.netFlowText}</span>
                  </span>
                  <span className="sp">·</span>
                  <span className="g rr">
                    <span className="k">SW</span>
                    <span className="v">{r.swaps}</span>
                  </span>
                </div>
              )}

              {/* Left Info Block matching output/orderblock.html geometry */}
              {tk.hero ? (
                <div
                  className="ab info"
                  style={{
                    left: "32px",
                    top: "11px",
                    width: "164px",
                    height: "148px",
                  }}
                >
                  <div className="rowa">
                    <div
                      className="mg"
                      style={{
                        width: "32px",
                        height: "32px",
                        fontSize: "14px",
                        background: `linear-gradient(135deg,${grad},#0A0F17)`,
                        border: `1px solid rgba(${scRgb},.5)`,
                      }}
                    >
                      {tk.mg}
                    </div>
                    <div className="idc">
                      <div
                        className="tkr"
                        style={{
                          fontSize: `${r.symbol.length >= 7 ? 21 : 26}px`,
                        }}
                      >
                        {r.symbol}
                      </div>
                      <div className="nm" title={`${r.name} · ${r.mint}`}>
                        {r.name}
                      </div>
                    </div>
                  </div>
                  <div className="rowb">
                    <div
                      className="pill"
                      style={{ height: "30px", fontSize: "16.79px" }}
                    >
                      #{tk.rk}
                    </div>
                    <div className="cgrp" title="Buy-side USD share">
                      <div
                        className="cring"
                        style={{
                          width: `${ringSize}px`,
                          height: `${ringSize}px`,
                        }}
                      >
                        <svg width={ringSize} height={ringSize}>
                          <circle
                            cx={ringSize / 2}
                            cy={ringSize / 2}
                            r={ringR}
                            fill="none"
                            stroke="rgba(255,255,255,.09)"
                            strokeWidth={ringStroke}
                          />
                          <circle
                            className="fg"
                            cx={ringSize / 2}
                            cy={ringSize / 2}
                            r={ringR}
                            fill="none"
                            stroke={`rgb(${scRgb})`}
                            strokeWidth={ringStroke}
                            strokeLinecap="round"
                            strokeDasharray={ringC}
                            strokeDashoffset={dashOff}
                            style={{
                              filter: `drop-shadow(rgba(${scRgb},.8) 0 0 3px)`,
                            }}
                          />
                        </svg>
                        <div className="rv" style={{ fontSize: "13px" }}>
                          {buyPct}
                        </div>
                      </div>
                      <div className="pips v">
                        {Array.from({ length: 5 }).map((_, p) => (
                          <i key={p} className={p < buyPips ? "on" : ""} />
                        ))}
                      </div>
                    </div>
                  </div>
                  <div className="rowc">
                    <div
                      className="pc hero-pc"
                      style={{
                        fontSize: `${pcIsDash ? 32 : tk.pcText.length >= 7 ? 38 : 44}px`,
                      }}
                    >
                      {tk.pcText}
                    </div>
                  </div>
                  <div className="rowd">
                    <span className="ltp" style={{ fontSize: "15.39px" }}>
                      {tk.priceText}
                    </span>
                    <span className="pts" style={{ fontSize: "13.5px" }}>
                      {formatUsdCompact(r.volumeUsd)}
                    </span>
                    <span className="pctl" style={{ fontSize: "12px" }}>
                      {r.swaps} sw
                    </span>
                  </div>
                </div>
              ) : (
                <div
                  className="ab info"
                  style={{
                    left: "32px",
                    top: "9px",
                    width: "166px",
                    height: "80px",
                  }}
                >
                  <div className="rowa">
                    <div
                      className="mg"
                      style={{
                        width: "26px",
                        height: "26px",
                        fontSize: "12px",
                        background: `linear-gradient(135deg,${grad},#0A0F17)`,
                        border: `1px solid rgba(${scRgb},.5)`,
                      }}
                    >
                      {tk.mg}
                    </div>
                    <div
                      className="tkr"
                      style={{
                        fontSize: `${r.symbol.length >= 7 ? 18 : 22}px`,
                      }}
                    >
                      {r.symbol}
                    </div>
                  </div>
                  <div className="rowb">
                    <div
                      className="pill"
                      style={{ height: "27px", fontSize: "16.79px" }}
                    >
                      #{tk.rk}
                    </div>
                    <div className="cgrp" title="Buy-side USD share">
                      <div
                        className="cring"
                        style={{
                          width: `${ringSize}px`,
                          height: `${ringSize}px`,
                        }}
                      >
                        <svg width={ringSize} height={ringSize}>
                          <circle
                            cx={ringSize / 2}
                            cy={ringSize / 2}
                            r={ringR}
                            fill="none"
                            stroke="rgba(255,255,255,.09)"
                            strokeWidth={ringStroke}
                          />
                          <circle
                            className="fg"
                            cx={ringSize / 2}
                            cy={ringSize / 2}
                            r={ringR}
                            fill="none"
                            stroke={`rgb(${scRgb})`}
                            strokeWidth={ringStroke}
                            strokeLinecap="round"
                            strokeDasharray={ringC}
                            strokeDashoffset={dashOff}
                            style={{
                              filter: `drop-shadow(rgba(${scRgb},.8) 0 0 3px)`,
                            }}
                          />
                        </svg>
                        <div className="rv" style={{ fontSize: "11.5px" }}>
                          {buyPct}
                        </div>
                      </div>
                      <div className="pips v">
                        {Array.from({ length: 5 }).map((_, p) => (
                          <i key={p} className={p < buyPips ? "on" : ""} />
                        ))}
                      </div>
                    </div>
                  </div>
                  <div className="rowc" style={{ gap: "6px" }}>
                    <div className="pc" style={{ fontSize: "19.5px" }}>
                      {tk.pcText}
                    </div>
                    <div className="lp2">
                      <div className="ltp" style={{ fontSize: "13px" }}>
                        {tk.priceText}
                      </div>
                      <div className="pts" style={{ fontSize: "11.5px" }}>
                        {formatUsdCompact(r.volumeUsd)}
                      </div>
                    </div>
                  </div>
                </div>
              )}

              <div
                className="chart"
                style={{
                  left: `${tk.hero ? 202 : 206}px`,
                  top: `${tk.hero ? 12 : 9}px`,
                  width: `${tk.chartW}px`,
                  height: `${tk.chartH}px`,
                }}
              >
                <canvas
                  ref={(el) => {
                    if (el) chartRefs.current.set(tk.mint, el);
                    else chartRefs.current.delete(tk.mint);
                  }}
                  width={tk.cw}
                  height={tk.ch}
                  className="cc"
                  style={{ width: `${tk.chartW}px`, height: `${tk.chartH}px` }}
                />

                {validVals.length > 0 ? (
                  <div
                    className="ov lp"
                    style={{ left: `${lpLeft}px`, top: `${lpTop}px` }}
                  />
                ) : null}

                <div
                  className="ovl lg2"
                  style={{
                    left: "8px",
                    bottom: "6px",
                    maxWidth: "240px",
                  }}
                >
                  <span className="buc" style={{ fontSize: "11.5px" }}>
                    {r.category} · {formatVenueList(r.venues)}
                  </span>
                  <span className="oi" style={{ fontSize: "12px" }}>
                    VOL {formatUsdCompact(r.volumeUsd)} · {shortMint(r.referencePool)}
                  </span>
                </div>
              </div>

              <canvas
                ref={(el) => {
                  if (el) railRefs.current.set(tk.mint, el);
                  else railRefs.current.delete(tk.mint);
                }}
                className="rail"
                width={29}
                height={Math.round(tk.h * 1.43)}
                style={{ width: "20px", height: `${tk.h}px` }}
              />
              <div className="railsep" />
            </div>
          );
        })}
      </div>
    </>
  );
}
