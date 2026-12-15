-- The backend queries swaps only by block_time (startup load and retention prune).
-- Pool/mint lookups happen in the in-memory analytics engine, so these three
-- indexes only add write amplification and disk footprint.
DROP INDEX IF EXISTS idx_swaps_pool_time;
DROP INDEX IF EXISTS idx_swaps_mint_in_time;
DROP INDEX IF EXISTS idx_swaps_mint_out_time;
