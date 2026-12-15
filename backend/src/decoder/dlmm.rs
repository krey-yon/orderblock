use serde::Deserialize;
use std::collections::HashMap;

pub const DLMM_PROGRAM_ID: &str = "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo";
pub const DLMM_SDK_REPO: &str = "https://github.com/MeteoraAg/dlmm-sdk";
pub const DLMM_SDK_COMMIT: &str = "1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1";
pub const DLMM_IDL_VERSION: &str = "0.12.0";

pub const SPL_TOKEN_PROGRAM_ID: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
pub const TOKEN_2022_PROGRAM_ID: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";

pub const LB_PAIR_DISCRIMINATOR: [u8; 8] = [33, 11, 49, 98, 181, 101, 177, 13];
pub const ANCHOR_EVENT_CPI_TAG: [u8; 8] = [228, 69, 165, 46, 81, 203, 154, 29];
pub const SWAP_EVENT_DISCRIMINATOR: [u8; 8] = [81, 108, 227, 190, 205, 208, 10, 196];
pub const SWAP2_EVENT_DISCRIMINATOR: [u8; 8] = [46, 116, 82, 215, 148, 27, 84, 77];

pub const IX_SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
pub const IX_SWAP2: [u8; 8] = [65, 75, 63, 76, 235, 91, 91, 136];
pub const IX_SWAP_EXACT_OUT: [u8; 8] = [250, 73, 101, 33, 38, 207, 75, 184];
pub const IX_SWAP_EXACT_OUT2: [u8; 8] = [43, 215, 247, 132, 137, 60, 243, 81];
pub const IX_SWAP_WITH_PRICE_IMPACT: [u8; 8] = [56, 173, 230, 208, 173, 228, 156, 205];
pub const IX_SWAP_WITH_PRICE_IMPACT2: [u8; 8] = [74, 98, 192, 214, 177, 51, 75, 51];

const KNOWN_NON_SWAP_DISCS: &[[u8; 8]] = &[
    [181, 157, 89, 67, 143, 182, 52, 72],     // add_liquidity
    [228, 162, 78, 28, 70, 219, 116, 115],    // add_liquidity2
    [7, 3, 150, 127, 148, 40, 61, 200],       // add_liquidity_by_strategy
    [3, 221, 149, 218, 111, 141, 118, 213],   // add_liquidity_by_strategy2
    [41, 5, 238, 175, 100, 225, 6, 205],      // add_liquidity_by_strategy_one_side
    [28, 140, 238, 99, 231, 162, 21, 149],    // add_liquidity_by_weight
    [209, 59, 63, 91, 111, 200, 153, 228],    // add_liquidity_by_weight2
    [94, 155, 103, 151, 70, 95, 220, 165],    // add_liquidity_one_side
    [161, 194, 103, 84, 171, 71, 250, 154],   // add_liquidity_one_side_precise
    [33, 51, 163, 201, 117, 98, 125, 231],    // add_liquidity_one_side_precise2
    [132, 156, 132, 31, 67, 40, 232, 97],     // cancel_limit_order
    [169, 32, 79, 137, 136, 232, 70, 137],    // claim_fee
    [112, 191, 101, 171, 28, 144, 127, 187],  // claim_fee2
    [149, 95, 181, 242, 94, 90, 158, 162],    // claim_reward
    [190, 3, 127, 119, 178, 87, 157, 183],    // claim_reward2
    [68, 174, 88, 80, 181, 204, 19, 224],     // close_bin_array
    [184, 213, 88, 31, 179, 101, 130, 36],    // close_claim_fee_operator_account
    [57, 124, 36, 155, 126, 249, 93, 171],    // close_limit_order_if_empty
    [171, 9, 213, 74, 120, 23, 3, 29],        // close_operator_account
    [123, 134, 81, 0, 49, 68, 98, 98],        // close_position
    [174, 90, 35, 115, 186, 40, 147, 226],    // close_position2
    [59, 124, 212, 118, 91, 152, 110, 157],   // close_position_if_empty
    [4, 148, 145, 100, 134, 26, 181, 61],     // close_preset_parameter
    [39, 25, 95, 107, 116, 17, 115, 28],      // close_preset_parameter2
    [108, 146, 86, 110, 179, 254, 10, 104],   // close_token_badge
    [221, 64, 246, 149, 240, 153, 229, 163],  // create_operator_account
    [194, 219, 136, 32, 25, 96, 105, 37],     // decrease_position_length
    [180, 105, 69, 80, 95, 50, 73, 108],      // for_idl_type_generation_do_not_call
    [188, 50, 249, 165, 93, 151, 38, 63],     // fund_reward
    [146, 72, 174, 224, 40, 253, 84, 174],    // go_to_a_bin
    [190, 61, 125, 87, 103, 79, 158, 173],    // increase_oracle_length
    [80, 83, 117, 211, 66, 13, 33, 149],      // increase_position_length
    [255, 210, 204, 71, 115, 137, 225, 113],  // increase_position_length2
    [35, 86, 19, 185, 78, 212, 75, 211],      // initialize_bin_array
    [47, 157, 226, 180, 12, 240, 33, 71],     // initialize_bin_array_bitmap_extension
    [46, 39, 41, 135, 111, 183, 200, 64],     // initialize_customizable_permissionless_lb_pair
    [243, 73, 129, 126, 51, 19, 241, 107],    // initialize_customizable_permissionless_lb_pair2
    [45, 154, 237, 210, 221, 15, 166, 92],    // initialize_lb_pair
    [73, 59, 36, 120, 237, 83, 108, 198],     // initialize_lb_pair2
    [108, 102, 213, 85, 251, 3, 53, 21],      // initialize_permission_lb_pair
    [219, 192, 234, 71, 190, 191, 102, 80],   // initialize_position
    [143, 19, 242, 145, 213, 15, 104, 115],   // initialize_position2
    [251, 189, 190, 244, 117, 254, 35, 148],  // initialize_position_by_operator
    [46, 82, 125, 146, 85, 141, 228, 153],    // initialize_position_pda
    [66, 188, 71, 211, 98, 109, 14, 186],     // initialize_preset_parameter
    [95, 135, 192, 196, 242, 129, 230, 68],   // initialize_reward
    [253, 77, 205, 95, 27, 224, 89, 223],     // initialize_token_badge
    [108, 176, 33, 186, 146, 229, 1, 197],    // place_limit_order
    [92, 4, 176, 193, 119, 185, 83, 9],       // rebalance_liquidity
    [10, 51, 61, 35, 112, 105, 24, 85],       // remove_all_liquidity
    [80, 85, 209, 72, 24, 206, 177, 108],     // remove_liquidity
    [230, 215, 82, 127, 241, 101, 227, 146],  // remove_liquidity2
    [26, 82, 102, 152, 240, 74, 105, 26],     // remove_liquidity_by_range
    [204, 2, 195, 145, 53, 145, 145, 205],    // remove_liquidity_by_range2
    [91, 249, 15, 165, 26, 129, 254, 125],    // set_activation_point
    [67, 248, 231, 137, 154, 149, 217, 174],  // set_pair_status
    [78, 59, 152, 211, 70, 183, 46, 208],     // set_pair_status_permissionless
    [84, 58, 203, 139, 163, 81, 190, 186],    // set_permissionless_operation_bits
    [165, 61, 201, 244, 130, 159, 22, 100],   // set_pre_activation_duration
    [57, 139, 47, 123, 216, 80, 223, 10],     // set_pre_activation_swap_address
    [75, 168, 223, 161, 16, 195, 3, 47],      // update_base_fee_parameters
    [92, 161, 46, 246, 255, 189, 22, 22],     // update_dynamic_fee_parameters
    [32, 142, 184, 154, 103, 65, 184, 88],    // update_fees_and_reward2
    [154, 230, 250, 13, 236, 209, 75, 223],   // update_fees_and_rewards
    [202, 184, 103, 143, 180, 191, 116, 217], // update_position_operator
    [138, 174, 196, 169, 213, 235, 254, 107], // update_reward_duration
    [211, 28, 48, 32, 215, 160, 35, 23],      // update_reward_funder
    [148, 206, 42, 195, 247, 49, 103, 8],     // withdraw_ineligible_reward
    [158, 201, 158, 189, 33, 93, 162, 103],   // withdraw_protocol_fee
    [213, 155, 187, 34, 56, 182, 91, 240],    // zap_protocol_fee
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedLbPair {
    pub pair_type: u8,
    pub active_id: i32,
    pub bin_step: u16,
    pub token_x_mint: String,
    pub token_y_mint: String,
    pub reserve_x: String,
    pub reserve_y: String,
    pub token_x_program_flag: u8,
    pub token_y_program_flag: u8,
}

pub fn decode_lb_pair_account(data: &[u8]) -> Result<DecodedLbPair, String> {
    if data.len() < 216 {
        return Err(format!("LbPair account too short: {} bytes", data.len()));
    }
    if data[0..8] != LB_PAIR_DISCRIMINATOR {
        return Err("Invalid LbPair discriminator".to_string());
    }

    let pair_type = data[75];
    let active_id = i32::from_le_bytes(data[76..80].try_into().unwrap());
    let bin_step = u16::from_le_bytes(data[80..82].try_into().unwrap());
    let token_x_mint = bs58::encode(&data[88..120]).into_string();
    let token_y_mint = bs58::encode(&data[120..152]).into_string();
    let reserve_x = bs58::encode(&data[152..184]).into_string();
    let reserve_y = bs58::encode(&data[184..216]).into_string();

    let (token_x_program_flag, token_y_program_flag) = if data.len() >= 882 {
        (data[880], data[881])
    } else {
        (0, 0)
    };

    Ok(DecodedLbPair {
        pair_type,
        active_id,
        bin_step,
        token_x_mint,
        token_y_mint,
        reserve_x,
        reserve_y,
        token_x_program_flag,
        token_y_program_flag,
    })
}

pub fn decode_mint_decimals(data: &[u8]) -> Result<u8, String> {
    // SPL Token & Token-2022 share the base 82-byte Mint layout with decimals at offset 44.
    if data.len() < 82 {
        return Err(format!("Mint account too short: {} bytes", data.len()));
    }
    Ok(data[44])
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcBlockTx {
    pub transaction: RpcTxEnvelope,
    pub meta: Option<RpcTxMeta>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcBlockResult {
    pub block_time: Option<i64>,
    pub parent_slot: Option<u64>,
    #[serde(default)]
    pub transactions: Vec<RpcBlockTx>,
}

pub(crate) fn block_tx_mentions_trading_program(tx: &RpcBlockTx) -> bool {
    let tracked = |key: &String| crate::venues::trading_program(key).is_some();
    tx.transaction.message.account_keys.iter().any(tracked)
        || tx
            .meta
            .as_ref()
            .and_then(|meta| meta.loaded_addresses.as_ref())
            .is_some_and(|loaded| loaded.writable.iter().chain(&loaded.readonly).any(tracked))
}

fn optional_vec<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Option::<Vec<T>>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcTransaction {
    pub slot: u64,
    pub block_time: Option<i64>,
    pub transaction: RpcTxEnvelope,
    pub meta: Option<RpcTxMeta>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RpcTxEnvelope {
    pub message: RpcTxMessage,
    #[serde(default)]
    pub signatures: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcTxMessage {
    pub account_keys: Vec<String>,
    pub instructions: Vec<RpcCompiledInstruction>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcCompiledInstruction {
    pub program_id_index: usize,
    #[serde(default)]
    pub accounts: Vec<usize>,
    pub data: String,
    pub stack_height: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcTxMeta {
    pub err: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "optional_vec")]
    pub inner_instructions: Vec<RpcInnerInstructionGroup>,
    pub loaded_addresses: Option<RpcLoadedAddresses>,
    pub log_messages: Option<Vec<String>>,
    #[serde(default, deserialize_with = "optional_vec")]
    pub pre_token_balances: Vec<RpcTokenBalance>,
    #[serde(default, deserialize_with = "optional_vec")]
    pub post_token_balances: Vec<RpcTokenBalance>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcInnerInstructionGroup {
    pub index: usize,
    pub instructions: Vec<RpcCompiledInstruction>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RpcLoadedAddresses {
    #[serde(default)]
    pub writable: Vec<String>,
    #[serde(default)]
    pub readonly: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcTokenBalance {
    pub account_index: usize,
    pub mint: String,
    #[serde(default)]
    pub owner: Option<String>,
    pub ui_token_amount: RpcUiTokenAmount,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcUiTokenAmount {
    pub amount: String,
    pub decimals: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSwapEvent {
    pub venue: String,
    pub signature: String,
    pub instruction_path: String,
    pub event_ordinal: u32,
    pub slot: u64,
    pub block_time: i64,
    pub pool_pubkey: String,
    pub trader_wallet: String,
    pub variant: String,
    pub swap_for_y: bool,
    pub token_x_mint: String,
    pub token_y_mint: String,
    pub mint_in: String,
    pub mint_out: String,
    pub raw_amount_in: u64,
    pub raw_amount_out: u64,
    pub fee_raw: u64,
    pub protocol_fee_raw: u64,
    pub fee_bps: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownVariantRecord {
    pub signature: String,
    pub instruction_path: String,
    pub discriminator_hex: String,
    pub slot: u64,
    pub block_time: Option<i64>,
    pub raw_b64: String,
}

pub(crate) fn unknown_discriminator_record(
    signature: &str,
    instruction_path: &str,
    raw: &[u8],
    slot: u64,
    block_time: i64,
) -> UnknownVariantRecord {
    use base64::Engine as _;
    let disc_len = raw.len().min(8);
    let discriminator_hex = raw[..disc_len]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join("");
    UnknownVariantRecord {
        signature: signature.to_string(),
        instruction_path: instruction_path.to_string(),
        discriminator_hex,
        slot,
        block_time: Some(block_time),
        raw_b64: base64::engine::general_purpose::STANDARD.encode(raw),
    }
}

#[derive(Debug, Clone, Default)]
pub struct TxDecodeOutput {
    pub swaps: Vec<DecodedSwapEvent>,
    pub unknown_variants: Vec<UnknownVariantRecord>,
    pub mint_decimal_hints: HashMap<String, u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct ParsedSwapEvt {
    pub(crate) lb_pair: String,
    pub(crate) from: String,
    pub(crate) amount_in: u64,
    pub(crate) amount_out: u64,
    pub(crate) swap_for_y: bool,
    pub(crate) fee: u64,
    pub(crate) protocol_fee: u64,
    pub(crate) fee_bps: u128,
}

pub(crate) fn swap_variant_name(disc: &[u8]) -> Option<&'static str> {
    if disc.len() < 8 {
        return None;
    }
    let d: [u8; 8] = disc[0..8].try_into().ok()?;
    match d {
        IX_SWAP => Some("swap"),
        IX_SWAP2 => Some("swap2"),
        IX_SWAP_EXACT_OUT => Some("swap_exact_out"),
        IX_SWAP_EXACT_OUT2 => Some("swap_exact_out2"),
        IX_SWAP_WITH_PRICE_IMPACT => Some("swap_with_price_impact"),
        IX_SWAP_WITH_PRICE_IMPACT2 => Some("swap_with_price_impact2"),
        _ => None,
    }
}

pub(crate) fn is_known_non_swap(disc: &[u8]) -> bool {
    if disc.len() < 8 {
        return false;
    }
    if disc[0..8] == ANCHOR_EVENT_CPI_TAG {
        return true;
    }
    let Ok(d) = <[u8; 8]>::try_from(&disc[0..8]) else {
        return false;
    };
    KNOWN_NON_SWAP_DISCS.contains(&d)
}

pub(crate) fn parse_swap_v1_event(payload: &[u8]) -> Option<ParsedSwapEvt> {
    // lb_pair(32) + from(32) + start_bin_id(4) + end_bin_id(4) + amount_in(8) + amount_out(8) + swap_for_y(1) + fee(8) + protocol_fee(8) + fee_bps(16) + host_fee(8)
    if payload.len() < 129 {
        return None;
    }
    let lb_pair = bs58::encode(&payload[0..32]).into_string();
    let from = bs58::encode(&payload[32..64]).into_string();
    let amount_in = u64::from_le_bytes(payload[72..80].try_into().ok()?);
    let amount_out = u64::from_le_bytes(payload[80..88].try_into().ok()?);
    let swap_for_y = payload[88] != 0;
    let fee = u64::from_le_bytes(payload[89..97].try_into().ok()?);
    let protocol_fee = u64::from_le_bytes(payload[97..105].try_into().ok()?);
    let fee_bps = u128::from_le_bytes(payload[105..121].try_into().ok()?);

    Some(ParsedSwapEvt {
        lb_pair,
        from,
        amount_in,
        amount_out,
        swap_for_y,
        fee,
        protocol_fee,
        fee_bps,
    })
}

pub(crate) fn parse_swap_v2_event(payload: &[u8]) -> Option<ParsedSwapEvt> {
    // lb_pair(32) + from(32) + start_bin_id(4) + end_bin_id(4) + swap_for_y(1) + fee_bps(16) + amount_in(8) + amount_left(8) + amount_out(8) + mm_fee(8) + protocol_fee(8) + limit_order_fee(8) + host_fee(8) + fees_on_input(1) + fees_on_token_x(1)
    if payload.len() < 147 {
        return None;
    }
    let lb_pair = bs58::encode(&payload[0..32]).into_string();
    let from = bs58::encode(&payload[32..64]).into_string();
    let swap_for_y = payload[72] != 0;
    let fee_bps = u128::from_le_bytes(payload[73..89].try_into().ok()?);
    let amount_in = u64::from_le_bytes(payload[89..97].try_into().ok()?);
    let amount_out = u64::from_le_bytes(payload[105..113].try_into().ok()?);
    let mm_fee = u64::from_le_bytes(payload[113..121].try_into().ok()?);
    let protocol_fee = u64::from_le_bytes(payload[121..129].try_into().ok()?);

    Some(ParsedSwapEvt {
        lb_pair,
        from,
        amount_in,
        amount_out,
        swap_for_y,
        fee: mm_fee.saturating_add(protocol_fee),
        protocol_fee,
        fee_bps,
    })
}

/// Decode all Meteora DLMM and DAMM v2 swaps from a finalized RPC transaction.
/// Excludes failed transactions, deposits, withdrawals, and fee claims.
pub fn decode_transaction(signature: &str, tx: &RpcTransaction) -> TxDecodeOutput {
    crate::decoder::decode_meteora_transaction(signature, tx)
}
