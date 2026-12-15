use crate::db::MarketBlock;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy)]
struct Range {
    parent: i64,
    first_slot: i64,
    first_time: i64,
    last_time: i64,
}

#[derive(Default)]
pub(super) struct Coverage {
    seen: BTreeSet<i64>,
    by_end: BTreeMap<i64, Range>,
    end_by_parent: HashMap<i64, i64>,
}

impl Coverage {
    pub(super) fn insert(&mut self, block: MarketBlock) {
        if block.parent_slot >= block.slot || !self.seen.insert(block.slot) {
            return;
        }
        let mut end = block.slot;
        let mut range = Range {
            parent: block.parent_slot,
            first_slot: block.slot,
            first_time: block.block_time,
            last_time: block.block_time,
        };
        if let Some(previous) = self.by_end.remove(&range.parent) {
            self.end_by_parent.remove(&previous.parent);
            range.parent = previous.parent;
            range.first_slot = previous.first_slot;
            range.first_time = previous.first_time;
        }
        if let Some(next_end) = self.end_by_parent.remove(&block.slot) {
            let next = self.by_end.remove(&next_end).unwrap();
            end = next_end;
            range.last_time = next.last_time;
        }
        self.end_by_parent.insert(range.parent, end);
        self.by_end.insert(end, range);
    }

    pub(super) fn latest(&self) -> Option<(i64, i64, i64)> {
        let (&slot, range) = self
            .by_end
            .iter()
            .max_by_key(|(slot, range)| (**slot - range.first_slot, **slot))?;
        Some((slot, range.first_time, range.last_time))
    }

    pub(super) fn prune(&mut self, before_slot: i64) {
        self.seen = self.seen.split_off(&before_slot);
        while self
            .by_end
            .first_key_value()
            .is_some_and(|(&slot, _)| slot < before_slot)
        {
            let (_, range) = self.by_end.pop_first().unwrap();
            self.end_by_parent.remove(&range.parent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_missing_parent_and_tolerates_skipped_slots_and_replays() {
        let mut coverage = Coverage::default();
        for (slot, parent) in [(25, 24), (20, 19), (26, 25)] {
            coverage.insert(MarketBlock {
                slot,
                parent_slot: parent,
                block_time: slot * 10,
            });
        }
        assert_eq!(coverage.latest(), Some((26, 250, 260)));

        for (slot, parent) in [(24, 20), (24, 20), (19, 18)] {
            coverage.insert(MarketBlock {
                slot,
                parent_slot: parent,
                block_time: slot * 10,
            });
        }
        assert_eq!(coverage.latest(), Some((26, 190, 260)));
        coverage.prune(22);
        assert_eq!(coverage.latest(), Some((26, 190, 260)));
    }

    #[test]
    fn disconnected_newer_tip_does_not_shrink_reported_coverage() {
        let mut coverage = Coverage::default();
        for (slot, parent) in [(99, 98), (100, 99), (101, 100)] {
            coverage.insert(MarketBlock {
                slot,
                parent_slot: parent,
                block_time: slot + 1_000,
            });
        }
        // Finalized commits can complete out of slot order; a dangling tip must
        // not replace the longer contiguous chain with a zero-span range.
        coverage.insert(MarketBlock {
            slot: 103,
            parent_slot: 102,
            block_time: 1_103,
        });
        assert_eq!(coverage.latest(), Some((101, 1_099, 1_101)));

        coverage.insert(MarketBlock {
            slot: 102,
            parent_slot: 101,
            block_time: 1_102,
        });
        assert_eq!(coverage.latest(), Some((103, 1_099, 1_103)));
    }
}
