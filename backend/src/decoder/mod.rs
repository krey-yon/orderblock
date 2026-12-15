mod amm;
mod classic;
mod concentrated;
pub mod damm_v1;
pub mod damm_v2;
pub mod dbc;
pub mod dlmm;
pub mod dlmm_pro;
mod fallback;
pub(crate) mod orca;
pub(crate) mod pumpswap;
pub(crate) mod raydium;
mod swap_context;
mod vault_swaps;

use std::collections::{HashMap, HashSet};

use damm_v1::{
    DAMM_V1_PROGRAM_ID, extract_swap_accounts as extract_damm_v1_accounts,
    is_known_non_swap as is_damm_v1_non_swap, parse_spl_token_transfer,
    swap_variant_name as damm_v1_swap_variant,
};
use damm_v2::{
    DAMM_V2_PROGRAM_ID, EVT_SWAP2_DISCRIMINATOR, extract_swap_accounts as extract_damm_v2_accounts,
    is_known_non_swap as is_damm_v2_non_swap, parse_evt_swap2,
    swap_variant_name as damm_v2_swap_variant,
};
use dbc::{
    DBC_PROGRAM_ID, extract_swap_accounts as extract_dbc_accounts,
    is_known_non_swap as is_dbc_non_swap, parse_dbc_cpi_event,
    swap_variant_name as dbc_swap_variant,
};
use dlmm::{
    ANCHOR_EVENT_CPI_TAG, DLMM_PROGRAM_ID, DecodedSwapEvent, ParsedSwapEvt, RpcCompiledInstruction,
    RpcTransaction, SWAP_EVENT_DISCRIMINATOR, SWAP2_EVENT_DISCRIMINATOR, TxDecodeOutput,
    UnknownVariantRecord, is_known_non_swap as is_dlmm_non_swap, parse_swap_v1_event,
    parse_swap_v2_event, swap_variant_name as dlmm_swap_variant, unknown_discriminator_record,
};
use dlmm_pro::{
    DLMM_PRO_PROGRAM_ID, EVT_SWAP_DISCRIMINATOR as DLMM_PRO_EVT_SWAP_DISC,
    extract_swap_accounts as extract_dlmm_pro_accounts, is_known_non_swap as is_dlmm_pro_non_swap,
    parse_evt_swap as parse_dlmm_pro_evt_swap, swap_variant_name as dlmm_pro_swap_variant,
};

pub fn decode_trade_transaction(signature: &str, tx: &RpcTransaction) -> TxDecodeOutput {
    let mut output = decode_meteora_transaction(signature, tx);
    for mut other in [
        orca::decode_orca(signature, tx),
        raydium::decode_raydium(signature, tx),
    ] {
        output.swaps.append(&mut other.swaps);
        output.unknown_variants.append(&mut other.unknown_variants);
        for (mint, decimals) in other.mint_decimal_hints {
            output.mint_decimal_hints.entry(mint).or_insert(decimals);
        }
    }
    output.swaps.extend(vault_swaps::decode(signature, tx));

    let decoded_paths: HashSet<String> = output
        .swaps
        .iter()
        .map(|swap| swap.instruction_path.clone())
        .collect();
    let known_unknown_paths: HashSet<String> = output
        .unknown_variants
        .iter()
        .map(|unk| unk.instruction_path.clone())
        .collect();
    let (fallback_swaps, fallback_unknowns) =
        fallback::decode_unhandled_swaps(signature, tx, &decoded_paths, &known_unknown_paths);
    output.swaps.extend(fallback_swaps);
    output.unknown_variants.extend(fallback_unknowns);

    if output.swaps.len() > 1 {
        output.swaps.sort_by_cached_key(|swap| {
            let mut path = swap.instruction_path.split('.');
            let outer = path
                .next()
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0);
            let inner = path.next().and_then(|value| value.parse::<usize>().ok());
            (outer, inner, swap.event_ordinal)
        });
    }
    output
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MeteoraVenue {
    Dlmm,
    DammV2,
    DlmmPro,
    DammV1,
    Dbc,
}

impl MeteoraVenue {
    fn as_str(self) -> &'static str {
        match self {
            MeteoraVenue::Dlmm => "dlmm",
            MeteoraVenue::DammV2 => "damm_v2",
            MeteoraVenue::DlmmPro => "dlmm_pro",
            MeteoraVenue::DammV1 => "damm_v1",
            MeteoraVenue::Dbc => "dbc",
        }
    }
}

#[derive(Debug, Clone)]
struct MeteoraChildTransfer {
    mint: String,
    src_owner: Option<String>,
    dst_owner: Option<String>,
    amount: u64,
}

#[derive(Debug, Clone, Default)]
struct AccountTokenBalance {
    mint: String,
    owner: Option<String>,
    pre: Option<u64>,
    post: Option<u64>,
}

#[derive(Debug, Clone)]
struct SwapFrame {
    venue: MeteoraVenue,
    instruction_path: String,
    stack_height: u32,
    variant: &'static str,
    pool_pubkey: String,
    token_x_mint: String,
    token_y_mint: String,
    fallback_user: String,
    swap_v1: Option<ParsedSwapEvt>,
    swap_v2: Option<ParsedSwapEvt>,
    damm_v1_src_token: String,
    damm_v1_dst_token: String,
    damm_v1_src_index: Option<usize>,
    damm_v1_dst_index: Option<usize>,
    damm_v1_in: u64,
    damm_v1_out: u64,
    child_transfers: Vec<MeteoraChildTransfer>,
    invocation_accounts: HashSet<usize>,
    has_malformed_cpi_event: bool,
}

impl SwapFrame {
    #[allow(clippy::too_many_arguments)]
    fn new(
        venue: MeteoraVenue,
        instruction_path: String,
        stack_height: u32,
        variant: &'static str,
        pool_pubkey: String,
        token_x_mint: String,
        token_y_mint: String,
        fallback_user: String,
    ) -> Self {
        Self {
            venue,
            instruction_path,
            stack_height,
            variant,
            pool_pubkey,
            token_x_mint,
            token_y_mint,
            fallback_user,
            swap_v1: None,
            swap_v2: None,
            damm_v1_src_token: String::new(),
            damm_v1_dst_token: String::new(),
            damm_v1_src_index: None,
            damm_v1_dst_index: None,
            damm_v1_in: 0,
            damm_v1_out: 0,
            child_transfers: Vec::new(),
            invocation_accounts: HashSet::new(),
            has_malformed_cpi_event: false,
        }
    }

    fn with_accounts(mut self, accounts: &[usize]) -> Self {
        self.invocation_accounts.extend(accounts.iter().copied());
        self
    }
}

fn account_balance_delta(
    account_balances: &HashMap<usize, AccountTokenBalance>,
    index: usize,
) -> Option<(u64, u64)> {
    let balance = account_balances.get(&index)?;
    let pre = balance.pre?;
    let post = balance.post?;
    Some(if post >= pre {
        (0, post - pre)
    } else {
        (pre - post, 0)
    })
}

fn user_balance_swap(
    frame: &SwapFrame,
    account_balances: &HashMap<usize, AccountTokenBalance>,
) -> Option<(bool, u64, u64)> {
    let user = frame.fallback_user.as_str();
    if user.is_empty() {
        return None;
    }
    let mut x_pre = 0u64;
    let mut x_post = 0u64;
    let mut y_pre = 0u64;
    let mut y_post = 0u64;
    let mut saw_x = false;
    let mut saw_y = false;
    for &index in &frame.invocation_accounts {
        let Some(balance) = account_balances.get(&index) else {
            continue;
        };
        if balance.owner.as_deref() != Some(user) {
            continue;
        }
        let (Some(pre), Some(post)) = (balance.pre, balance.post) else {
            continue;
        };
        if balance.mint == frame.token_x_mint {
            x_pre = x_pre.checked_add(pre)?;
            x_post = x_post.checked_add(post)?;
            saw_x = true;
        } else if balance.mint == frame.token_y_mint {
            y_pre = y_pre.checked_add(pre)?;
            y_post = y_post.checked_add(post)?;
            saw_y = true;
        }
    }
    if !saw_x || !saw_y {
        return None;
    }
    let delta_x = i128::from(x_post) - i128::from(x_pre);
    let delta_y = i128::from(y_post) - i128::from(y_pre);
    if delta_x < 0 && delta_y > 0 {
        Some((
            true,
            u64::try_from(-delta_x).ok()?,
            u64::try_from(delta_y).ok()?,
        ))
    } else if delta_y < 0 && delta_x > 0 {
        Some((
            false,
            u64::try_from(-delta_y).ok()?,
            u64::try_from(delta_x).ok()?,
        ))
    } else {
        None
    }
}

fn has_conflicting_swap(output: &TxDecodeOutput, frame: &SwapFrame) -> bool {
    output.swaps.iter().any(|swap| {
        swap.instruction_path == frame.instruction_path
            || (swap.trader_wallet == frame.fallback_user
                && ((swap.mint_in == frame.token_x_mint && swap.mint_out == frame.token_y_mint)
                    || (swap.mint_in == frame.token_y_mint && swap.mint_out == frame.token_x_mint)))
    })
}

fn flush_frame(
    frame: SwapFrame,
    signature: &str,
    slot: u64,
    block_time: i64,
    account_balances: &HashMap<usize, AccountTokenBalance>,
    output: &mut TxDecodeOutput,
) {
    if frame.venue == MeteoraVenue::DammV1 {
        let mut amount_in = frame.damm_v1_in;
        let mut amount_out = frame.damm_v1_out;
        if let (Some(src_index), Some(dst_index)) =
            (frame.damm_v1_src_index, frame.damm_v1_dst_index)
            && let (Some((src_decrease, _)), Some((_, dst_increase))) = (
                account_balance_delta(account_balances, src_index),
                account_balance_delta(account_balances, dst_index),
            )
            && src_decrease > 0
            && dst_increase > 0
            && account_balances
                .get(&src_index)
                .is_some_and(|balance| balance.mint == frame.token_x_mint)
            && account_balances
                .get(&dst_index)
                .is_some_and(|balance| balance.mint == frame.token_y_mint)
        {
            amount_in = src_decrease;
            amount_out = dst_increase;
        }
        if amount_in == 0
            || amount_out == 0
            || frame.token_x_mint.is_empty()
            || frame.token_y_mint.is_empty()
            || frame.token_x_mint == frame.token_y_mint
        {
            return;
        }
        output.swaps.push(DecodedSwapEvent {
            venue: frame.venue.as_str().to_string(),
            signature: signature.to_string(),
            instruction_path: frame.instruction_path,
            event_ordinal: 0,
            slot,
            block_time,
            pool_pubkey: frame.pool_pubkey,
            trader_wallet: frame.fallback_user,
            variant: frame.variant.to_string(),
            swap_for_y: true,
            token_x_mint: frame.token_x_mint.clone(),
            token_y_mint: frame.token_y_mint.clone(),
            mint_in: frame.token_x_mint,
            mint_out: frame.token_y_mint,
            raw_amount_in: amount_in,
            raw_amount_out: amount_out,
            fee_raw: 0,
            protocol_fee_raw: 0,
            fee_bps: 0,
        });
        return;
    }

    // `swap2` on DLMM emits both `Swap` and `Swap2Evt` inside one invocation; prefer `swap_v2`.
    if let Some(evt) = frame.swap_v2.as_ref().or(frame.swap_v1.as_ref()) {
        let (mint_in, mint_out) = if evt.swap_for_y {
            (frame.token_x_mint.clone(), frame.token_y_mint.clone())
        } else {
            (frame.token_y_mint.clone(), frame.token_x_mint.clone())
        };
        if evt.amount_in > 0 && evt.amount_out > 0 && !mint_in.is_empty() && !mint_out.is_empty() {
            let pool_pubkey = if evt.lb_pair.is_empty() {
                frame.pool_pubkey.clone()
            } else {
                evt.lb_pair.clone()
            };
            let trader_wallet = if evt.from.is_empty() {
                frame.fallback_user.clone()
            } else {
                evt.from.clone()
            };
            output.swaps.push(DecodedSwapEvent {
                venue: frame.venue.as_str().to_string(),
                signature: signature.to_string(),
                instruction_path: frame.instruction_path.clone(),
                event_ordinal: 0,
                slot,
                block_time,
                pool_pubkey,
                trader_wallet,
                variant: frame.variant.to_string(),
                swap_for_y: evt.swap_for_y,
                token_x_mint: String::new(),
                token_y_mint: String::new(),
                mint_in,
                mint_out,
                raw_amount_in: evt.amount_in,
                raw_amount_out: evt.amount_out,
                fee_raw: evt.fee,
                protocol_fee_raw: evt.protocol_fee,
                fee_bps: evt.fee_bps,
            });
            return;
        }
    }

    if frame.token_x_mint.is_empty()
        || frame.token_y_mint.is_empty()
        || frame.token_x_mint == frame.token_y_mint
    {
        return;
    }

    let mut x_amount = 0u64;
    let mut y_amount = 0u64;
    let mut x_from_user = false;
    let mut y_to_user = false;
    let mut y_from_user = false;
    let mut x_to_user = false;
    let mut first_seen_mint: Option<&str> = None;

    for t in &frame.child_transfers {
        if t.amount == 0 {
            continue;
        }
        if t.mint == frame.token_x_mint {
            if first_seen_mint.is_none() {
                first_seen_mint = Some(frame.token_x_mint.as_str());
            }
            x_amount = x_amount.saturating_add(t.amount);
            if t.src_owner.as_deref() == Some(frame.fallback_user.as_str()) {
                x_from_user = true;
            }
            if t.dst_owner.as_deref() == Some(frame.fallback_user.as_str()) {
                x_to_user = true;
            }
        } else if t.mint == frame.token_y_mint {
            if first_seen_mint.is_none() {
                first_seen_mint = Some(frame.token_y_mint.as_str());
            }
            y_amount = y_amount.saturating_add(t.amount);
            if t.src_owner.as_deref() == Some(frame.fallback_user.as_str()) {
                y_from_user = true;
            }
            if t.dst_owner.as_deref() == Some(frame.fallback_user.as_str()) {
                y_to_user = true;
            }
        }
    }

    if x_amount > 0 && y_amount > 0 {
        let swap_for_y = if x_from_user || y_to_user {
            true
        } else if y_from_user || x_to_user {
            false
        } else {
            first_seen_mint == Some(frame.token_x_mint.as_str())
        };

        let (mint_in, mint_out, raw_amount_in, raw_amount_out) = if swap_for_y {
            (frame.token_x_mint, frame.token_y_mint, x_amount, y_amount)
        } else {
            (frame.token_y_mint, frame.token_x_mint, y_amount, x_amount)
        };

        output.unknown_variants.push(UnknownVariantRecord {
            signature: signature.to_string(),
            instruction_path: frame.instruction_path.clone(),
            discriminator_hex: format!("{}:event_cpi_drift", frame.venue.as_str()),
            slot,
            block_time: Some(block_time),
            raw_b64: String::new(),
        });

        output.swaps.push(DecodedSwapEvent {
            venue: frame.venue.as_str().to_string(),
            signature: signature.to_string(),
            instruction_path: frame.instruction_path,
            event_ordinal: 0,
            slot,
            block_time,
            pool_pubkey: frame.pool_pubkey,
            trader_wallet: frame.fallback_user,
            variant: format!("{}_spl_fallback", frame.variant),
            swap_for_y,
            token_x_mint: String::new(),
            token_y_mint: String::new(),
            mint_in,
            mint_out,
            raw_amount_in,
            raw_amount_out,
            fee_raw: 0,
            protocol_fee_raw: 0,
            fee_bps: 0,
        });
        return;
    }

    let Some((swap_for_y, raw_amount_in, raw_amount_out)) =
        user_balance_swap(&frame, account_balances)
    else {
        return;
    };
    if has_conflicting_swap(output, &frame) {
        return;
    }
    let (pool_pubkey, trader_wallet) = frame
        .swap_v2
        .as_ref()
        .or(frame.swap_v1.as_ref())
        .map(|evt| {
            (
                if evt.lb_pair.is_empty() {
                    frame.pool_pubkey.clone()
                } else {
                    evt.lb_pair.clone()
                },
                if evt.from.is_empty() {
                    frame.fallback_user.clone()
                } else {
                    evt.from.clone()
                },
            )
        })
        .unwrap_or_else(|| (frame.pool_pubkey.clone(), frame.fallback_user.clone()));
    let (mint_in, mint_out) = if swap_for_y {
        (frame.token_x_mint.clone(), frame.token_y_mint.clone())
    } else {
        (frame.token_y_mint.clone(), frame.token_x_mint.clone())
    };
    output.unknown_variants.push(UnknownVariantRecord {
        signature: signature.to_string(),
        instruction_path: frame.instruction_path.clone(),
        discriminator_hex: format!("{}:event_cpi_drift", frame.venue.as_str()),
        slot,
        block_time: Some(block_time),
        raw_b64: String::new(),
    });
    output.swaps.push(DecodedSwapEvent {
        venue: frame.venue.as_str().to_string(),
        signature: signature.to_string(),
        instruction_path: frame.instruction_path,
        event_ordinal: 0,
        slot,
        block_time,
        pool_pubkey,
        trader_wallet,
        variant: format!("{}_balance_fallback", frame.variant),
        swap_for_y,
        token_x_mint: String::new(),
        token_y_mint: String::new(),
        mint_in,
        mint_out,
        raw_amount_in,
        raw_amount_out,
        fee_raw: 0,
        protocol_fee_raw: 0,
        fee_bps: 0,
    });
}

/// Decode swaps across all 5 Meteora programs (DLMM, DAMM v2, DLMM Pro, DAMM v1, DBC) in one pass.
/// Excludes failed transactions, deposits, withdrawals, migrations, and fee claims.
pub fn decode_meteora_transaction(signature: &str, tx: &RpcTransaction) -> TxDecodeOutput {
    let mut output = TxDecodeOutput::default();
    let Some(meta) = tx.meta.as_ref() else {
        return output;
    };

    if meta.err.is_some() {
        return output;
    }

    let Some(block_time) = tx.block_time else {
        return output;
    };

    let mut acct_to_mint: HashMap<usize, String> = HashMap::new();
    let mut acct_to_owner: HashMap<usize, String> = HashMap::new();
    for bal in meta
        .pre_token_balances
        .iter()
        .chain(meta.post_token_balances.iter())
    {
        output
            .mint_decimal_hints
            .entry(bal.mint.clone())
            .or_insert(bal.ui_token_amount.decimals);
        acct_to_mint
            .entry(bal.account_index)
            .or_insert_with(|| bal.mint.clone());
        if let Some(owner) = bal.owner.as_deref().filter(|o| !o.is_empty()) {
            acct_to_owner
                .entry(bal.account_index)
                .or_insert_with(|| owner.to_string());
        }
    }

    let mut account_balances: HashMap<usize, AccountTokenBalance> = HashMap::new();
    for balance in &meta.pre_token_balances {
        let entry = account_balances.entry(balance.account_index).or_default();
        if entry.mint.is_empty() {
            entry.mint = balance.mint.clone();
        }
        if entry.owner.is_none() {
            entry.owner = balance
                .owner
                .as_deref()
                .filter(|owner| !owner.is_empty())
                .map(str::to_string);
        }
        entry.pre = balance.ui_token_amount.amount.parse::<u64>().ok();
    }
    for balance in &meta.post_token_balances {
        let entry = account_balances.entry(balance.account_index).or_default();
        if entry.mint.is_empty() {
            entry.mint = balance.mint.clone();
        }
        if entry.owner.is_none() {
            entry.owner = balance
                .owner
                .as_deref()
                .filter(|owner| !owner.is_empty())
                .map(str::to_string);
        }
        entry.post = balance.ui_token_amount.amount.parse::<u64>().ok();
    }

    let mut keys = tx.transaction.message.account_keys.clone();
    if let Some(loaded) = meta.loaded_addresses.as_ref() {
        keys.extend(loaded.writable.iter().cloned());
        keys.extend(loaded.readonly.iter().cloned());
    }

    let mut inner_by_outer: HashMap<usize, &[RpcCompiledInstruction]> = HashMap::new();
    for group in &meta.inner_instructions {
        inner_by_outer.insert(group.index, group.instructions.as_slice());
    }

    for (outer_idx, outer_ix) in tx.transaction.message.instructions.iter().enumerate() {
        let mut stack: Vec<SwapFrame> = Vec::new();
        let outer_path = outer_idx.to_string();
        process_instruction(
            outer_ix,
            1,
            &outer_path,
            &keys,
            &acct_to_mint,
            &acct_to_owner,
            signature,
            tx.slot,
            block_time,
            &mut stack,
            &mut output,
        );

        if let Some(inners) = inner_by_outer.get(&outer_idx) {
            for (inner_idx, inner_ix) in inners.iter().enumerate() {
                let sh = inner_ix.stack_height.unwrap_or(2);
                while let Some(top) = stack.last() {
                    if sh <= top.stack_height {
                        let popped = stack.pop().unwrap();
                        flush_frame(
                            popped,
                            signature,
                            tx.slot,
                            block_time,
                            &account_balances,
                            &mut output,
                        );
                    } else {
                        break;
                    }
                }
                if let Some(frame) = stack.last_mut()
                    && sh > frame.stack_height
                {
                    frame
                        .invocation_accounts
                        .extend(inner_ix.accounts.iter().copied());
                }
                let path = format!("{outer_idx}.{inner_idx}");
                process_instruction(
                    inner_ix,
                    sh,
                    &path,
                    &keys,
                    &acct_to_mint,
                    &acct_to_owner,
                    signature,
                    tx.slot,
                    block_time,
                    &mut stack,
                    &mut output,
                );
            }
        }

        while let Some(popped) = stack.pop() {
            flush_frame(
                popped,
                signature,
                tx.slot,
                block_time,
                &account_balances,
                &mut output,
            );
        }
    }

    for swap in &mut output.swaps {
        if swap.swap_for_y {
            swap.token_x_mint = swap.mint_in.clone();
            swap.token_y_mint = swap.mint_out.clone();
        } else {
            swap.token_x_mint = swap.mint_out.clone();
            swap.token_y_mint = swap.mint_in.clone();
        }
    }

    output
}

#[allow(clippy::too_many_arguments)]
fn process_instruction(
    ix: &RpcCompiledInstruction,
    stack_height: u32,
    path: &str,
    keys: &[String],
    acct_to_mint: &HashMap<usize, String>,
    acct_to_owner: &HashMap<usize, String>,
    signature: &str,
    slot: u64,
    block_time: i64,
    stack: &mut Vec<SwapFrame>,
    output: &mut TxDecodeOutput,
) {
    let Some(program_id) = keys.get(ix.program_id_index) else {
        return;
    };

    // Track SPL Token / Token-2022 inner transfers for an active Meteora swap frame.
    if let Some(frame) = stack.last_mut()
        && ((frame.venue == MeteoraVenue::DammV1 && stack_height > frame.stack_height)
            || stack_height == frame.stack_height + 1)
        && let Some(transfer) = parse_spl_token_transfer(program_id, ix, keys)
    {
        if frame.venue == MeteoraVenue::DammV1 {
            if transfer.source == frame.damm_v1_src_token {
                frame.damm_v1_in = frame.damm_v1_in.saturating_add(transfer.amount);
            } else if transfer.destination == frame.damm_v1_dst_token {
                frame.damm_v1_out = frame.damm_v1_out.saturating_add(transfer.net_amount());
            }
        } else if transfer.amount > 0
            && let Some(mint) = transfer
                .mint
                .or_else(|| acct_to_mint.get(&transfer.source_index).cloned())
                .or_else(|| acct_to_mint.get(&transfer.dest_index).cloned())
        {
            frame.child_transfers.push(MeteoraChildTransfer {
                mint,
                src_owner: acct_to_owner.get(&transfer.source_index).cloned(),
                dst_owner: acct_to_owner.get(&transfer.dest_index).cloned(),
                amount: transfer.amount,
            });
        }
        return;
    }

    let venue = if program_id == DLMM_PROGRAM_ID {
        MeteoraVenue::Dlmm
    } else if program_id == DAMM_V2_PROGRAM_ID {
        MeteoraVenue::DammV2
    } else if program_id == DLMM_PRO_PROGRAM_ID {
        MeteoraVenue::DlmmPro
    } else if program_id == DAMM_V1_PROGRAM_ID {
        MeteoraVenue::DammV1
    } else if program_id == DBC_PROGRAM_ID {
        MeteoraVenue::Dbc
    } else {
        return;
    };

    let Ok(raw) = bs58::decode(&ix.data).into_vec() else {
        return;
    };
    if raw.len() < 8 {
        return;
    }

    if raw.len() >= 16 && raw[0..8] == ANCHOR_EVENT_CPI_TAG {
        if let Some(frame) = stack.last_mut()
            && frame.venue == venue
            && stack_height == frame.stack_height + 1
        {
            let ev_disc = &raw[8..16];
            let payload = &raw[16..];
            match venue {
                MeteoraVenue::Dlmm => {
                    if ev_disc == SWAP_EVENT_DISCRIMINATOR {
                        if let Some(parsed) = parse_swap_v1_event(payload) {
                            frame.swap_v1 = Some(parsed);
                        } else {
                            frame.has_malformed_cpi_event = true;
                        }
                    } else if ev_disc == SWAP2_EVENT_DISCRIMINATOR {
                        if let Some(parsed) = parse_swap_v2_event(payload) {
                            frame.swap_v2 = Some(parsed);
                        } else {
                            frame.has_malformed_cpi_event = true;
                        }
                    }
                }
                MeteoraVenue::DammV2 => {
                    if ev_disc == EVT_SWAP2_DISCRIMINATOR {
                        if let Some(parsed) = parse_evt_swap2(payload) {
                            frame.swap_v2 = Some(parsed);
                        } else {
                            frame.has_malformed_cpi_event = true;
                        }
                    }
                }
                MeteoraVenue::DlmmPro => {
                    if ev_disc == DLMM_PRO_EVT_SWAP_DISC {
                        if let Some(parsed) = parse_dlmm_pro_evt_swap(payload) {
                            frame.swap_v2 = Some(parsed);
                        } else {
                            frame.has_malformed_cpi_event = true;
                        }
                    }
                }
                MeteoraVenue::Dbc => {
                    if let Some(parsed) = parse_dbc_cpi_event(ev_disc, payload) {
                        frame.swap_v2 = Some(parsed);
                    } else {
                        frame.has_malformed_cpi_event = true;
                    }
                }
                MeteoraVenue::DammV1 => {}
            }
        }
        return;
    }

    match venue {
        MeteoraVenue::Dlmm => {
            if let Some(variant) = dlmm_swap_variant(&raw) {
                if ix.accounts.len() >= 11 {
                    stack.push(
                        SwapFrame::new(
                            venue,
                            path.to_string(),
                            stack_height,
                            variant,
                            keys.get(ix.accounts[0]).cloned().unwrap_or_default(),
                            keys.get(ix.accounts[6]).cloned().unwrap_or_default(),
                            keys.get(ix.accounts[7]).cloned().unwrap_or_default(),
                            keys.get(ix.accounts[10]).cloned().unwrap_or_default(),
                        )
                        .with_accounts(&ix.accounts),
                    );
                }
                return;
            }
            if is_dlmm_non_swap(&raw) {
                return;
            }
        }
        MeteoraVenue::DammV2 => {
            if let Some(variant) = damm_v2_swap_variant(&raw) {
                if let Some((pool_pubkey, token_a_mint, token_b_mint, payer)) =
                    extract_damm_v2_accounts(ix, keys)
                {
                    stack.push(
                        SwapFrame::new(
                            venue,
                            path.to_string(),
                            stack_height,
                            variant,
                            pool_pubkey,
                            token_a_mint,
                            token_b_mint,
                            payer,
                        )
                        .with_accounts(&ix.accounts),
                    );
                }
                return;
            }
            if is_damm_v2_non_swap(&raw) {
                return;
            }
        }
        MeteoraVenue::DlmmPro => {
            if let Some(variant) = dlmm_pro_swap_variant(&raw) {
                if let Some((pool_pubkey, token_x_mint, token_y_mint, user)) =
                    extract_dlmm_pro_accounts(ix, keys)
                {
                    stack.push(
                        SwapFrame::new(
                            venue,
                            path.to_string(),
                            stack_height,
                            variant,
                            pool_pubkey,
                            token_x_mint,
                            token_y_mint,
                            user,
                        )
                        .with_accounts(&ix.accounts),
                    );
                }
                return;
            }
            if is_dlmm_pro_non_swap(&raw) {
                return;
            }
        }
        MeteoraVenue::Dbc => {
            if let Some(variant) = dbc_swap_variant(&raw) {
                if let Some((pool_pubkey, base_mint, quote_mint, payer)) =
                    extract_dbc_accounts(ix, keys)
                {
                    stack.push(
                        SwapFrame::new(
                            venue,
                            path.to_string(),
                            stack_height,
                            variant,
                            pool_pubkey,
                            base_mint,
                            quote_mint,
                            payer,
                        )
                        .with_accounts(&ix.accounts),
                    );
                }
                return;
            }
            if is_dbc_non_swap(&raw) {
                return;
            }
        }
        MeteoraVenue::DammV1 => {
            if let Some(variant) = damm_v1_swap_variant(&raw) {
                if let Some(meta) = extract_damm_v1_accounts(ix, keys, acct_to_mint) {
                    let mut frame = SwapFrame::new(
                        venue,
                        path.to_string(),
                        stack_height,
                        variant,
                        meta.pool_pubkey,
                        meta.mint_in,
                        meta.mint_out,
                        meta.user,
                    );
                    frame.damm_v1_src_token = meta.user_source_token;
                    frame.damm_v1_dst_token = meta.user_destination_token;
                    frame.damm_v1_src_index = Some(meta.user_source_token_index);
                    frame.damm_v1_dst_index = Some(meta.user_destination_token_index);
                    frame = frame.with_accounts(&ix.accounts);
                    stack.push(frame);
                }
                return;
            }
            if is_damm_v1_non_swap(&raw) {
                return;
            }
        }
    }

    output.unknown_variants.push(unknown_discriminator_record(
        signature, path, &raw, slot, block_time,
    ));
}
