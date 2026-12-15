CREATE TABLE slot_gaps (
    scope TEXT NOT NULL,
    slot INTEGER NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 1 CHECK (attempts > 0),
    next_retry_at INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (scope, slot)
) WITHOUT ROWID;

CREATE INDEX idx_slot_gaps_due ON slot_gaps (scope, next_retry_at, slot);
