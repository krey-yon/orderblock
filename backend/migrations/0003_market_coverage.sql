CREATE TABLE market_blocks (
    scope TEXT NOT NULL,
    slot INTEGER NOT NULL,
    parent_slot INTEGER NOT NULL,
    block_time INTEGER NOT NULL,
    PRIMARY KEY (scope, slot)
) WITHOUT ROWID;

CREATE INDEX idx_market_blocks_time ON market_blocks (block_time);
