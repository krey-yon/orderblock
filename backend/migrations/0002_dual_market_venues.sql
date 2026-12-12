-- Add venue identification ('dlmm' | 'damm_v2') to pools and swaps for multi-venue Meteora indexing.
ALTER TABLE pools ADD COLUMN venue TEXT NOT NULL DEFAULT 'dlmm';
ALTER TABLE swaps ADD COLUMN venue TEXT NOT NULL DEFAULT 'dlmm';

CREATE INDEX IF NOT EXISTS idx_pools_venue ON pools(venue);
CREATE INDEX IF NOT EXISTS idx_swaps_venue_time ON swaps(venue, block_time DESC);
