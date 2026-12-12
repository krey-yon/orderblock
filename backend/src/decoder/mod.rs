pub mod damm_v1;
pub mod damm_v2;
pub mod dbc;
pub mod dlmm;
pub mod dlmm_pro;
pub(crate) mod orca;
pub(crate) mod raydium;
mod swap_context;

use std::collections::HashMap;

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
    parse_swap_v2_event, swap_variant_name as dlmm_swap_variant,
};
use dlmm_pro::{
    DLMM_PRO_PROGRAM_ID, EVT_SWAP_DISCRIMINATOR as DLMM_PRO_EVT_SWAP_DISC,
    extract_swap_accounts as extract_dlmm_pro_accounts, is_known_non_swap as is_dlmm_pro_non_swap,
    parse_evt_swap as parse_dlmm_pro_evt_swap, swap_variant_name as dlmm_pro_swap_variant,
};

pub fn decode_trade_transaction(signature: &str, tx: &RpcTransaction) -> TxDecodeOutput {
    let mut output = decode_meteora_transaction(signature, tx);
    let mut needs_sort = false;
    for other in [
        orca::decode_orca_swaps(signature, tx),
        raydium::decode_raydium_swaps(signature, tx),
    ] {
        needs_sort |= !output.swaps.is_empty() && !other.is_empty();
        output.swaps.extend(other);
    }
    if needs_sort {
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
    damm_v1_in: u64,
    damm_v1_out: u64,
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
            damm_v1_in: 0,
            damm_v1_out: 0,
        }
    }
}

fn flush_frame(
    frame: SwapFrame,
    signature: &str,
    slot: u64,
    block_time: i64,
    out: &mut Vec<DecodedSwapEvent>,
) {
    if frame.venue == MeteoraVenue::DammV1 {
        if frame.damm_v1_in == 0
            || frame.damm_v1_out == 0
            || frame.token_x_mint.is_empty()
            || frame.token_y_mint.is_empty()
            || frame.token_x_mint == frame.token_y_mint
        {
            return;
        }
        out.push(DecodedSwapEvent {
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
            raw_amount_in: frame.damm_v1_in,
            raw_amount_out: frame.damm_v1_out,
            fee_raw: 0,
            protocol_fee_raw: 0,
            fee_bps: 0,
        });
        return;
    }

    // `swap2` on DLMM emits both `Swap` and `Swap2Evt` inside one invocation; prefer `swap_v2`.
    let Some(evt) = frame.swap_v2.or(frame.swap_v1) else {
        return;
    };

    let pool_pubkey = if evt.lb_pair.is_empty() {
        frame.pool_pubkey
    } else {
        evt.lb_pair
    };
    let trader_wallet = if evt.from.is_empty() {
        frame.fallback_user
    } else {
        evt.from
    };

    let (mint_in, mint_out) = if evt.swap_for_y {
        (frame.token_x_mint, frame.token_y_mint)
    } else {
        (frame.token_y_mint, frame.token_x_mint)
    };

    if evt.amount_in == 0 || evt.amount_out == 0 || mint_in.is_empty() || mint_out.is_empty() {
        return;
    }

    out.push(DecodedSwapEvent {
        venue: frame.venue.as_str().to_string(),
        signature: signature.to_string(),
        instruction_path: frame.instruction_path,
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
                        flush_frame(popped, signature, tx.slot, block_time, &mut output.swaps);
                    } else {
                        break;
                    }
                }
                let path = format!("{outer_idx}.{inner_idx}");
                process_instruction(
                    inner_ix,
                    sh,
                    &path,
                    &keys,
                    &acct_to_mint,
                    signature,
                    tx.slot,
                    block_time,
                    &mut stack,
                    &mut output,
                );
            }
        }

        while let Some(popped) = stack.pop() {
            flush_frame(popped, signature, tx.slot, block_time, &mut output.swaps);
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
    signature: &str,
    slot: u64,
    block_time: i64,
    stack: &mut Vec<SwapFrame>,
    output: &mut TxDecodeOutput,
) {
    let Some(program_id) = keys.get(ix.program_id_index) else {
        return;
    };

    // Track SPL Token / Token-2022 inner transfers for an active DAMM v1 swap frame.
    if let Some(frame) = stack.last_mut()
        && frame.venue == MeteoraVenue::DammV1
        && stack_height > frame.stack_height
        && let Some((src, dst, amt)) = parse_spl_token_transfer(program_id, ix, keys)
    {
        if src == frame.damm_v1_src_token {
            frame.damm_v1_in = frame.damm_v1_in.saturating_add(amt);
        } else if dst == frame.damm_v1_dst_token {
            frame.damm_v1_out = frame.damm_v1_out.saturating_add(amt);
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
                        }
                    } else if ev_disc == SWAP2_EVENT_DISCRIMINATOR
                        && let Some(parsed) = parse_swap_v2_event(payload)
                    {
                        frame.swap_v2 = Some(parsed);
                    }
                }
                MeteoraVenue::DammV2 => {
                    if ev_disc == EVT_SWAP2_DISCRIMINATOR
                        && let Some(parsed) = parse_evt_swap2(payload)
                    {
                        frame.swap_v2 = Some(parsed);
                    }
                }
                MeteoraVenue::DlmmPro => {
                    if ev_disc == DLMM_PRO_EVT_SWAP_DISC
                        && let Some(parsed) = parse_dlmm_pro_evt_swap(payload)
                    {
                        frame.swap_v2 = Some(parsed);
                    }
                }
                MeteoraVenue::Dbc => {
                    if let Some(parsed) = parse_dbc_cpi_event(ev_disc, payload) {
                        frame.swap_v2 = Some(parsed);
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
                    stack.push(SwapFrame::new(
                        venue,
                        path.to_string(),
                        stack_height,
                        variant,
                        keys.get(ix.accounts[0]).cloned().unwrap_or_default(),
                        keys.get(ix.accounts[6]).cloned().unwrap_or_default(),
                        keys.get(ix.accounts[7]).cloned().unwrap_or_default(),
                        keys.get(ix.accounts[10]).cloned().unwrap_or_default(),
                    ));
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
                    stack.push(SwapFrame::new(
                        venue,
                        path.to_string(),
                        stack_height,
                        variant,
                        pool_pubkey,
                        token_a_mint,
                        token_b_mint,
                        payer,
                    ));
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
                    stack.push(SwapFrame::new(
                        venue,
                        path.to_string(),
                        stack_height,
                        variant,
                        pool_pubkey,
                        token_x_mint,
                        token_y_mint,
                        user,
                    ));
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
                    stack.push(SwapFrame::new(
                        venue,
                        path.to_string(),
                        stack_height,
                        variant,
                        pool_pubkey,
                        base_mint,
                        quote_mint,
                        payer,
                    ));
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
                    stack.push(frame);
                }
                return;
            }
            if is_damm_v1_non_swap(&raw) {
                return;
            }
        }
    }

    use base64::Engine as _;
    let disc_hex = raw[0..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join("");
    output.unknown_variants.push(UnknownVariantRecord {
        signature: signature.to_string(),
        instruction_path: path.to_string(),
        discriminator_hex: disc_hex,
        slot,
        block_time: Some(block_time),
        raw_b64: base64::engine::general_purpose::STANDARD.encode(&raw),
    });
}
