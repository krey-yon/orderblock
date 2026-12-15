use super::dlmm::{
    RpcCompiledInstruction, RpcTransaction, RpcTxMeta, SPL_TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID,
};
use crate::venues::{self, Protocol, TradingProgram};
use std::collections::HashMap;

pub(super) struct SwapTransaction<'a> {
    tx: &'a RpcTransaction,
    pub(super) meta: &'a RpcTxMeta,
    pub(super) block_time: i64,
    pub(super) keys: Vec<&'a str>,
    pub(super) mints: HashMap<usize, &'a str>,
    pub(super) owners: HashMap<usize, &'a str>,
}

pub(super) struct SwapInstruction<'a> {
    outer: usize,
    inner: Option<usize>,
    pub(super) instruction: &'a RpcCompiledInstruction,
    pub(super) program: &'static TradingProgram,
    depth: u32,
    following: &'a [RpcCompiledInstruction],
}

impl<'a> SwapInstruction<'a> {
    pub(super) fn path(&self) -> String {
        let outer = self.outer;
        self.inner
            .map_or_else(|| outer.to_string(), |inner| format!("{outer}.{inner}"))
    }

    // Jup Lend sends the output through its liquidity program. Stop at
    // sibling boundaries and never attribute a router's other legs to this pool.
    pub(super) fn liquidity_transfers(&self, keys: &[&str], liquidity: &str) -> Vec<Movement> {
        let mut inside = false;
        let mut result = Vec::new();
        for ix in self.following {
            let depth = ix.stack_height.unwrap_or(2);
            if depth <= self.depth {
                break;
            }
            if depth == self.depth + 1 {
                inside = keys.get(ix.program_id_index).copied() == Some(liquidity);
            } else if inside
                && depth == self.depth + 2
                && let Some(movement) = token_movement(ix, keys)
                && movement.is_transfer
            {
                result.push(movement);
            }
        }
        result
    }

    pub(super) fn movements(&self, keys: &[&str]) -> impl Iterator<Item = Movement> {
        self.following
            .iter()
            .take_while(|ix| ix.stack_height.unwrap_or(2) > self.depth)
            .filter(|ix| ix.stack_height.unwrap_or(2) == self.depth + 1)
            .filter_map(|ix| token_movement(ix, keys))
    }
}

impl<'a> SwapTransaction<'a> {
    pub(super) fn new(tx: &'a RpcTransaction, protocol: Protocol) -> Option<Self> {
        Self::matching(tx, |program| program.protocol == protocol)
    }

    pub(super) fn matching(
        tx: &'a RpcTransaction,
        accepts: impl Fn(&TradingProgram) -> bool,
    ) -> Option<Self> {
        let meta = tx.meta.as_ref().filter(|meta| meta.err.is_none())?;
        let block_time = tx.block_time?;
        let message = &tx.transaction.message;
        let mut keys: Vec<_> = message.account_keys.iter().map(String::as_str).collect();
        if let Some(loaded) = &meta.loaded_addresses {
            keys.extend(
                loaded
                    .writable
                    .iter()
                    .chain(&loaded.readonly)
                    .map(String::as_str),
            );
        }
        if !keys
            .iter()
            .any(|key| venues::trading_program(key).is_some_and(&accepts))
        {
            return None;
        }
        let mints = meta
            .pre_token_balances
            .iter()
            .chain(&meta.post_token_balances)
            .map(|balance| (balance.account_index, balance.mint.as_str()))
            .collect();
        let owners = meta
            .pre_token_balances
            .iter()
            .chain(&meta.post_token_balances)
            .filter_map(|balance| {
                let owner = balance.owner.as_deref().filter(|o| !o.is_empty())?;
                Some((balance.account_index, owner))
            })
            .collect();
        Some(Self {
            tx,
            meta,
            block_time,
            keys,
            mints,
            owners,
        })
    }

    pub(super) fn instructions(
        &self,
        protocol: Protocol,
    ) -> impl Iterator<Item = SwapInstruction<'a>> + '_ {
        self.matching_instructions(move |program| program.protocol == protocol)
    }

    pub(super) fn matching_instructions(
        &self,
        accepts: impl Fn(&TradingProgram) -> bool + Copy + 'static,
    ) -> impl Iterator<Item = SwapInstruction<'a>> + '_ {
        self.tx
            .transaction
            .message
            .instructions
            .iter()
            .enumerate()
            .flat_map(move |(outer, instruction)| {
                let children = self
                    .meta
                    .inner_instructions
                    .iter()
                    .find(|group| group.index == outer)
                    .map(|group| group.instructions.as_slice())
                    .unwrap_or_default();
                std::iter::once((None, instruction, 1, children))
                    .chain(children.iter().enumerate().map(|(inner, instruction)| {
                        (
                            Some(inner),
                            instruction,
                            instruction.stack_height.unwrap_or(2),
                            &children[inner + 1..],
                        )
                    }))
                    .filter_map(move |(inner, instruction, depth, following)| {
                        let program = self
                            .keys
                            .get(instruction.program_id_index)
                            .and_then(|key| venues::trading_program(key))?;
                        accepts(program).then_some(SwapInstruction {
                            outer,
                            inner,
                            instruction,
                            program,
                            depth,
                            following,
                        })
                    })
            })
    }
}

pub(super) struct Movement {
    pub(super) source: usize,
    pub(super) destination: usize,
    pub(super) mint: Option<usize>,
    pub(super) amount: u64,
    pub(super) is_transfer: bool,
}

pub(super) fn amount_at(data: &[u8], offset: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        data.get(offset..offset + 8)?.try_into().ok()?,
    ))
}

fn token_movement(ix: &RpcCompiledInstruction, keys: &[&str]) -> Option<Movement> {
    let program = *keys.get(ix.program_id_index)?;
    if !matches!(program, SPL_TOKEN_PROGRAM_ID | TOKEN_2022_PROGRAM_ID) {
        return None;
    }
    let data = bs58::decode(&ix.data).into_vec().ok()?;
    let (destination, mint, offset) = match data.as_slice() {
        [3, ..] => (1, None, 1),     // Transfer
        [12, ..] => (2, Some(1), 1), // TransferChecked
        [26, 1, ..] if program == TOKEN_2022_PROGRAM_ID => (2, Some(1), 2),
        [7 | 14, ..] => (1, Some(0), 1), // MintTo / MintToChecked
        [8 | 15, ..] => (1, Some(1), 1), // Burn / BurnChecked
        _ => return None,
    };
    Some(Movement {
        source: *ix.accounts.first()?,
        destination: *ix.accounts.get(destination)?,
        mint: mint.and_then(|i| ix.accounts.get(i).copied()),
        amount: amount_at(&data, offset)?,
        is_transfer: matches!(data[0], 3 | 12 | 26),
    })
}

pub(super) struct Fill<'a> {
    pub(super) pool: &'a str,
    pub(super) input: &'a str,
    pub(super) output: &'a str,
    pub(super) amount_in: u64,
    pub(super) amount_out: u64,
    pub(super) a_to_b: bool,
}

pub(super) struct Invocation<'a> {
    pub(super) accounts: &'a [usize],
    pub(super) keys: &'a [&'a str],
    pub(super) mints: &'a HashMap<usize, &'a str>,
    pub(super) movements: &'a [Movement],
}

impl<'a> Invocation<'a> {
    pub(super) fn key(&self, account: usize) -> Option<&'a str> {
        self.keys.get(*self.accounts.get(account)?).copied()
    }

    fn movement(&self, from: usize, to: usize) -> Option<(&'a str, u64)> {
        let mut matching = self
            .movements
            .iter()
            .filter_map(|movement| self.amount(movement, (from, to)));
        let (mint, first) = matching.next()?;
        Some((
            mint,
            matching.try_fold(first, |sum, (other_mint, amount)| {
                (mint == other_mint).then_some(())?;
                sum.checked_add(amount)
            })?,
        ))
    }

    pub(super) fn amount(
        &self,
        movement: &Movement,
        (from, to): (usize, usize),
    ) -> Option<(&'a str, u64)> {
        let from = *self.accounts.get(from)?;
        let to = *self.accounts.get(to)?;
        if movement.source != from || movement.destination != to || movement.amount == 0 {
            return None;
        }
        let mint = movement
            .mint
            .and_then(|index| self.keys.get(index))
            .or_else(|| self.mints.get(&from))
            .or_else(|| self.mints.get(&to))?;
        Some((mint, movement.amount))
    }

    pub(super) fn fill(
        &self,
        pool: usize,
        input: (usize, usize),
        output: (usize, usize),
        a_to_b: bool,
    ) -> Option<Fill<'a>> {
        let (input, amount_in) = self.movement(input.0, input.1)?;
        let (output, amount_out) = self.movement(output.0, output.1)?;
        if input == output {
            return None;
        }
        Some(Fill {
            pool: self.key(pool)?,
            input,
            output,
            amount_in,
            amount_out,
            a_to_b,
        })
    }
}
