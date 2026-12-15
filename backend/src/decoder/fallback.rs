use super::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DecodedSwapEvent, RpcTransaction, SPL_TOKEN_PROGRAM_ID,
    TOKEN_2022_PROGRAM_ID, UnknownVariantRecord,
};
use super::swap_context::{Movement, SwapTransaction};
use crate::venues;
use base64::Engine as _;
use std::collections::{HashMap, HashSet};

const SYSTEM_PROGRAM_ID: &str = "11111111111111111111111111111111";
const ATA_PROGRAM_ID: &str = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL";
const COMPUTE_BUDGET_ID: &str = "ComputeBudget111111111111111111111111111111";

fn is_runtime_or_program(key: &str, program_id: &str) -> bool {
    key == program_id
        || key == SPL_TOKEN_PROGRAM_ID
        || key == TOKEN_2022_PROGRAM_ID
        || key == SYSTEM_PROGRAM_ID
        || key == ATA_PROGRAM_ID
        || key == COMPUTE_BUDGET_ID
        || key.starts_with("Sysvar")
        || venues::trading_program(key).is_some()
}

fn token_zero_first(input: &str, output: &str) -> Option<bool> {
    let bytes = |mint: &str| {
        let mut key = [0u8; 32];
        (bs58::decode(mint).onto(&mut key).ok()? == key.len()).then_some(key)
    };
    Some(bytes(input)? < bytes(output)?)
}

fn resolve_mint<'a>(context: &SwapTransaction<'a>, movement: &Movement) -> Option<&'a str> {
    movement
        .mint
        .and_then(|idx| context.keys.get(idx).copied())
        .or_else(|| context.mints.get(&movement.source).copied())
        .or_else(|| context.mints.get(&movement.destination).copied())
}

struct VerifiedBidirectionalSwap<'a> {
    trader_owner: &'a str,
    pool_owner: &'a str,
    mint_in: &'a str,
    mint_out: &'a str,
    amount_in: u64,
    amount_out: u64,
}

fn prove_bidirectional_swap<'a>(
    context: &SwapTransaction<'a>,
    movements: &[Movement],
) -> Option<VerifiedBidirectionalSwap<'a>> {
    // Guard 1: 2..=4 direct-child SPL movements, all must be transfers (no MintTo / Burn).
    if !(2..=4).contains(&movements.len()) || movements.iter().any(|m| !m.is_transfer) {
        return None;
    }

    // Guard 2 & 3: Positive amounts, known mint + distinct src/dst owners, aggregated across exactly 2 mints.
    let mut distinct_mints: Vec<&'a str> = Vec::with_capacity(2);
    let mut mint_flows: HashMap<&'a str, (&'a str, &'a str, u64)> = HashMap::new();

    for m in movements {
        if m.amount == 0 {
            return None;
        }
        let mint = resolve_mint(context, m)?;
        let src_owner = *context.owners.get(&m.source)?;
        let dst_owner = *context.owners.get(&m.destination)?;
        if src_owner == dst_owner {
            return None;
        }

        if let Some(entry) = mint_flows.get_mut(mint) {
            if entry.0 != src_owner || entry.1 != dst_owner {
                return None;
            }
            entry.2 = entry.2.checked_add(m.amount)?;
        } else {
            distinct_mints.push(mint);
            if distinct_mints.len() > 2 {
                return None;
            }
            mint_flows.insert(mint, (src_owner, dst_owner, m.amount));
        }
    }

    if distinct_mints.len() != 2 {
        return None;
    }

    let mint_a = distinct_mints[0];
    let mint_b = distinct_mints[1];
    let (a_src, a_dst, sum_a) = *mint_flows.get(mint_a)?;
    let (b_src, b_dst, sum_b) = *mint_flows.get(mint_b)?;

    // Guard 4: Strict bidirectional counterparty match (rejects LP deposit/withdraw/fee claims).
    if a_src != b_dst || a_dst != b_src || sum_a == 0 || sum_b == 0 {
        return None;
    }

    // If fee payer sent mint_b rather than mint_a (reverse-ordered vault payout), flip leg orientation.
    let fee_payer = context.keys.first().copied();
    let b_is_input = fee_payer == Some(b_src) && fee_payer != Some(a_src);
    if b_is_input {
        Some(VerifiedBidirectionalSwap {
            trader_owner: b_src,
            pool_owner: b_dst,
            mint_in: mint_b,
            mint_out: mint_a,
            amount_in: sum_b,
            amount_out: sum_a,
        })
    } else {
        Some(VerifiedBidirectionalSwap {
            trader_owner: a_src,
            pool_owner: a_dst,
            mint_in: mint_a,
            mint_out: mint_b,
            amount_in: sum_a,
            amount_out: sum_b,
        })
    }
}

fn select_pool_pubkey<'a>(
    context: &SwapTransaction<'a>,
    accounts: &[usize],
    program_id: &str,
    swap: &VerifiedBidirectionalSwap<'a>,
    movements: &[Movement],
) -> &'a str {
    let fee_payer = context.keys.first().copied();
    let pool_owner_in_accounts = accounts.iter().any(|&idx| {
        context
            .keys
            .get(idx)
            .copied()
            .is_some_and(|k| k == swap.pool_owner)
    });
    if pool_owner_in_accounts
        && !is_runtime_or_program(swap.pool_owner, program_id)
        && fee_payer != Some(swap.pool_owner)
    {
        return swap.pool_owner;
    }

    for &idx in accounts {
        let Some(candidate) = context.keys.get(idx).copied() else {
            continue;
        };
        if candidate == swap.trader_owner
            || candidate == swap.mint_in
            || candidate == swap.mint_out
            || is_runtime_or_program(candidate, program_id)
        {
            continue;
        }
        let is_token_acct = movements.iter().any(|m| {
            context.keys.get(m.source).copied() == Some(candidate)
                || context.keys.get(m.destination).copied() == Some(candidate)
        });
        if !is_token_acct {
            return candidate;
        }
    }

    swap.pool_owner
}

/// Layer 3 universal fallback across all 30 registered DEX programs:
/// rescues unrecognized/upgraded swap discriminators when direct-child SPL/Token-2022 transfers
/// prove a strict bidirectional swap between a trader and a pool, and logs discriminator drift.
pub(super) fn decode_unhandled_swaps(
    signature: &str,
    tx: &RpcTransaction,
    decoded_paths: &HashSet<String>,
    known_unknown_paths: &HashSet<String>,
) -> (Vec<DecodedSwapEvent>, Vec<UnknownVariantRecord>) {
    let mut swaps = Vec::new();
    let mut unknowns = Vec::new();

    let Some(context) = SwapTransaction::matching(tx, |_| true) else {
        return (swaps, unknowns);
    };

    for scope in context.matching_instructions(|_| true) {
        let path = scope.path();
        if decoded_paths.contains(&path) {
            continue;
        }

        let Ok(raw) = bs58::decode(&scope.instruction.data).into_vec() else {
            continue;
        };
        if raw.len() >= 16 && raw[0..8] == ANCHOR_EVENT_CPI_TAG {
            continue;
        }

        let movements: Vec<_> = scope.movements(&context.keys).collect();
        let Some(proved) = prove_bidirectional_swap(&context, &movements) else {
            continue;
        };

        let pool_pubkey = select_pool_pubkey(
            &context,
            &scope.instruction.accounts,
            scope.program.program_id,
            &proved,
            &movements,
        );
        let Some(swap_for_y) = token_zero_first(proved.mint_in, proved.mint_out) else {
            continue;
        };
        let (token_x_mint, token_y_mint) = if swap_for_y {
            (proved.mint_in, proved.mint_out)
        } else {
            (proved.mint_out, proved.mint_in)
        };

        if !known_unknown_paths.contains(&path) {
            let disc_len = raw.len().min(8);
            let disc_hex = raw[..disc_len]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join("");
            unknowns.push(UnknownVariantRecord {
                signature: signature.to_string(),
                instruction_path: path.clone(),
                discriminator_hex: format!("{}:{disc_hex}", scope.program.id),
                slot: tx.slot,
                block_time: Some(context.block_time),
                raw_b64: base64::engine::general_purpose::STANDARD.encode(&raw),
            });
        }

        swaps.push(DecodedSwapEvent {
            venue: scope.program.id.to_string(),
            signature: signature.to_string(),
            instruction_path: path,
            event_ordinal: 0,
            slot: tx.slot,
            block_time: context.block_time,
            pool_pubkey: pool_pubkey.to_string(),
            trader_wallet: proved.trader_owner.to_string(),
            variant: "universal_spl_fallback".to_string(),
            swap_for_y,
            token_x_mint: token_x_mint.to_string(),
            token_y_mint: token_y_mint.to_string(),
            mint_in: proved.mint_in.to_string(),
            mint_out: proved.mint_out.to_string(),
            raw_amount_in: proved.amount_in,
            raw_amount_out: proved.amount_out,
            fee_raw: 0,
            protocol_fee_raw: 0,
            fee_bps: 0,
        });
    }

    (swaps, unknowns)
}
