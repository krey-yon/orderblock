"use client";

const MARKET_ICONS: Record<string, string> = {
  all: "/icons/solana.png",
  meteora: "/icons/meteora.png",
  orca: "/icons/orca.png",
  raydium: "/icons/raydium.png",
};

interface MarketIconProps {
  id: string;
  label: string;
  size?: number;
}

/** Venue icon only. The venue name is exposed on hover via the title attribute. */
export function MarketIcon({ id, label, size = 16 }: MarketIconProps) {
  const src = MARKET_ICONS[id] ?? null;
  if (!src) {
    return (
      <span className="ob-market-icon-fallback" aria-hidden="true">
        {label.slice(0, 2).toUpperCase()}
      </span>
    );
  }
  return (
    // eslint-disable-next-line @next/next/no-img-element -- 16px static venue glyph, the image optimizer adds a request hop for no gain
    <img
      className="ob-market-icon"
      src={src}
      alt=""
      title={label}
      aria-hidden="true"
      width={size}
      height={size}
    />
  );
}
