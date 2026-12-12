"use client";

import { Fragment, useEffect, useRef } from "react";
import { drawTileCanvas } from "@/components/orderblock/canvas-drawers";
import type { LiveTileItem } from "@/lib/orderblock/meteora-adapter";
import type { ThemeMode } from "@/types/orderblock";

interface TileGridProps {
  tiles: LiveTileItem[];
  theme: ThemeMode;
  brushedMints: Set<string>;
  revealedTiles: number;
  revealedRets: number;
  onHoverTile: (tile: LiveTileItem) => void;
  onLeaveTile: () => void;
  onClickTile: (tile: LiveTileItem) => void;
}

export function TileGrid({
  tiles,
  theme,
  brushedMints,
  revealedTiles,
  revealedRets,
  onHoverTile,
  onLeaveTile,
  onClickTile,
}: TileGridProps) {
  const canvasRefs = useRef<Map<string, HTMLCanvasElement>>(new Map());

  useEffect(() => {
    tiles.forEach((tile) => {
      const cv = canvasRefs.current.get(tile.mint);
      if (cv) drawTileCanvas(cv, tile, theme);
    });
  }, [tiles, theme]);

  let retIndex = 0;

  return (
    <div id="tiles">
      {tiles.map((t, idx) => {
        const isBu = t.side === "bu";
        const scRgb = isBu
          ? theme === "light"
            ? "14,159,99"
            : "25,229,140"
          : theme === "light"
            ? "226,61,79"
            : "255,59,92";
        const cw = Math.round(t.w * 1.43);
        const ch = Math.round(t.h * 1.43);
        const isLit = brushedMints.has(t.mint);
        const isIn = idx < revealedTiles;
        const mgSize = t.h > 200 ? 31 : 26;
        const mgFs = t.h > 200 ? 15.5 : 13;
        const sym = t.row.symbol;
        const longTk = sym.length >= 8;
        const tkrFs = t.h > 200 ? 27.05 : longTk ? 19.5 : 24.35;
        const pcFs = t.h > 200 ? 20.29 : 17.5;
        const c2TkrFs = sym.length >= 8 ? 18.2 : 24.35;
        const c3TkrFs = sym.length >= 8 ? 16.5 : 22.03;
        const c4TkrFs = sym.length >= 7 ? 14.0 : 18.17;

        const currentRetIdx = t.pk ? retIndex++ : -1;
        const isRetIn = t.pk ? currentRetIdx < revealedRets : false;

        return (
          <Fragment key={t.mint}>
            <div
              className={`tile c${t.col}${t.pk ? " pk" : ""} ${t.side} ${isBu ? "ob-bull" : "ob-bear"}${isLit ? " lit" : ""}${isIn ? " in" : ""}`}
              data-tk={sym}
              data-mint={t.mint}
              data-sec={t.row.category}
              role="button"
              tabIndex={0}
              aria-pressed={isLit}
              aria-label={`${t.row.symbol}, ${t.row.category}, ${t.pcText} return. Inspect token`}
              style={
                {
                  left: `${t.x}px`,
                  top: `${t.y}px`,
                  width: `${t.w}px`,
                  height: `${t.h}px`,
                  "--ba": t.ba,
                } as React.CSSProperties
              }
              onMouseEnter={() => onHoverTile(t)}
              onMouseLeave={onLeaveTile}
              onClick={(e) => {
                e.stopPropagation();
                onClickTile(t);
              }}
              onFocus={() => onHoverTile(t)}
              onBlur={onLeaveTile}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  onClickTile(t);
                }
              }}
            >
              <canvas
                ref={(el) => {
                  if (el) canvasRefs.current.set(t.mint, el);
                  else canvasRefs.current.delete(t.mint);
                }}
                width={cw}
                height={ch}
                style={{
                  width: `${t.w}px`,
                  height: `${t.h}px`,
                  opacity: t.op,
                }}
              />
              <div className="bd" />
              {t.pk ? (
                <div
                  className="obpulse"
                  style={{
                    left: "28px",
                    top: `${t.obTop}px`,
                    height: `${t.obH}px`,
                    right: 0,
                  }}
                />
              ) : null}

              {t.col === 1 ? (
                <>
                  <div className="plate">
                    <div className="row1">
                      <div
                        className="mg"
                        style={{
                          width: `${mgSize}px`,
                          height: `${mgSize}px`,
                          fontSize: `${mgFs}px`,
                          background: `linear-gradient(135deg,rgba(${scRgb},.34),rgba(10,15,23,.92) 85%)`,
                          border: `1px solid rgba(${scRgb},.5)`,
                        }}
                      >
                        {t.mg}
                      </div>
                      <div className="tw">
                        <div className="tkr" style={{ fontSize: `${tkrFs}px` }}>
                          {sym}
                        </div>
                        <div className="pc" style={{ fontSize: `${pcFs}px` }}>
                          {t.pcText}
                        </div>
                      </div>
                    </div>
                    <div className="sub">
                      <span className="buc" style={{ fontSize: "11.9px" }}>
                        {t.subLabel}
                      </span>
                      <span className="pips" title="Buy-side USD share">
                        {Array.from({ length: 5 }).map((_, p) => (
                          <i key={p} className={p < t.buyPips ? "on" : ""} />
                        ))}
                      </span>
                    </div>
                  </div>
                  <div
                    className="rk"
                    style={{ fontSize: "12.85px", top: "37px" }}
                  >
                    {t.rk}
                  </div>
                </>
              ) : t.col === 2 ? (
                <>
                  <div className="plate">
                    <div className="tkr" style={{ fontSize: `${c2TkrFs}px` }}>
                      {sym}
                    </div>
                    <div className="pc" style={{ fontSize: "16.23px" }}>
                      {t.pcText}
                    </div>
                    <div className="sub">
                      <span
                        className="buc"
                        style={{
                          fontSize: "10.2px",
                          letterSpacing: "0.045em",
                        }}
                      >
                        {t.subLabel}
                      </span>
                    </div>
                  </div>
                  <div
                    className="rk"
                    style={{ fontSize: "12.85px", top: "32px" }}
                  >
                    {t.rk}
                  </div>
                </>
              ) : t.col === 3 ? (
                <>
                  <div className="plate">
                    <div className="tkr" style={{ fontSize: `${c3TkrFs}px` }}>
                      {sym}
                    </div>
                    <div className="pc" style={{ fontSize: "14.02px" }}>
                      {t.pcText}
                    </div>
                  </div>
                  <div
                    className="rk"
                    style={{ fontSize: "12.17px", top: "29px" }}
                  >
                    {t.rk}
                  </div>
                </>
              ) : (
                <>
                  <div className="plate">
                    <div className="tkr" style={{ fontSize: `${c4TkrFs}px` }}>
                      {sym}
                    </div>
                    <div className="pc" style={{ fontSize: "13.53px" }}>
                      {t.pcText}
                    </div>
                  </div>
                  <div
                    className="rk"
                    style={{
                      fontSize: "12.17px",
                      top: `${isBu ? 25 : 28}px`,
                    }}
                  >
                    {t.rk}
                  </div>
                </>
              )}

              <div className="br tl" />
              <div className="br tr" />
              <div className="br bl" />
              <div className="br brr" />
              {t.pk ? <div className="latch" /> : null}
            </div>

            {t.pk ? (
              <div
                className={`ret${isRetIn ? " in" : ""}`}
                data-tk={sym}
                data-mint={t.mint}
                style={{
                  left: `${t.x - 5}px`,
                  top: `${t.y - 5}px`,
                  width: `${t.w + 10}px`,
                  height: `${t.h + 10}px`,
                }}
              >
                <i />
                <i />
                <i />
                <i />
              </div>
            ) : null}
          </Fragment>
        );
      })}
    </div>
  );
}
