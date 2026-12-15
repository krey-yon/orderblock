use crate::decoder::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DecodedLbPair, ParsedSwapEvt, RpcCompiledInstruction,
};

pub const DAMM_V2_PROGRAM_ID: &str = "cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG";
pub const DAMM_V2_SDK_REPO: &str = "https://github.com/MeteoraAg/damm-v2-sdk";
pub const DAMM_V2_IDL_REVISION: &str = "10e8ca3171e467265438bad0de234f5e487c962d (v0.2.5)";

pub const DAMM_V2_POOL_DISCRIMINATOR: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];
pub const EVT_SWAP2_DISCRIMINATOR: [u8; 8] = [189, 66, 51, 168, 38, 80, 117, 153];

pub const IX_DAMM_V2_SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
pub const IX_DAMM_V2_SWAP2: [u8; 8] = [65, 75, 63, 76, 235, 91, 91, 136];

/// Verified non-swap instructions from MeteoraAg/damm-v2-sdk IDL v0.2.5 (excluded cleanly).
const KNOWN_NON_SWAP_DISCS: [[u8; 8]; 37] = [
    [181, 157, 89, 67, 143, 182, 52, 72],     // add_liquidity
    [180, 38, 154, 17, 133, 33, 162, 211],    // claim_position_fee
    [235, 194, 54, 69, 65, 10, 236, 112],     // claim_protocol_fee2
    [149, 95, 181, 242, 94, 90, 158, 162],    // claim_reward
    [145, 9, 72, 157, 95, 125, 61, 85],       // close_config
    [171, 9, 213, 74, 120, 23, 3, 29],        // close_operator_account
    [123, 134, 81, 0, 49, 68, 98, 98],        // close_position
    [108, 146, 86, 110, 179, 254, 10, 104],   // close_token_badge
    [201, 207, 243, 114, 75, 111, 47, 189],   // create_config
    [81, 251, 122, 78, 66, 57, 208, 82],      // create_dynamic_config
    [221, 64, 246, 149, 240, 153, 229, 163],  // create_operator_account
    [48, 215, 197, 153, 96, 203, 180, 133],   // create_position
    [88, 206, 0, 91, 60, 175, 151, 118],      // create_token_badge
    [234, 95, 176, 185, 7, 42, 35, 159],      // dummy_ix
    [38, 30, 216, 81, 250, 177, 243, 254],    // fix_config_fee_params
    [132, 98, 81, 196, 44, 58, 120, 193],     // fix_pool_fee_params
    [166, 158, 69, 35, 81, 167, 200, 215],    // fix_pool_layout_version
    [188, 50, 249, 165, 93, 151, 38, 63],     // fund_reward
    [20, 161, 241, 24, 189, 221, 180, 2],     // initialize_customizable_pool
    [95, 180, 10, 172, 84, 174, 232, 40],     // initialize_pool
    [149, 82, 72, 197, 253, 252, 68, 15],     // initialize_pool_with_dynamic_config
    [95, 135, 192, 196, 242, 129, 230, 68],   // initialize_reward
    [72, 19, 49, 204, 18, 122, 23, 90],       // lock_inner_position
    [227, 62, 2, 252, 247, 10, 171, 185],     // lock_position
    [165, 176, 125, 6, 231, 171, 186, 213],   // permanent_lock_position
    [9, 94, 216, 14, 116, 204, 247, 0],       // refresh_vesting
    [10, 51, 61, 35, 112, 105, 24, 85],       // remove_all_liquidity
    [80, 85, 209, 72, 24, 206, 177, 108],     // remove_liquidity
    [112, 87, 135, 223, 83, 204, 132, 53],    // set_pool_status
    [172, 241, 221, 138, 161, 29, 253, 42],   // split_position
    [221, 147, 228, 207, 140, 212, 17, 119],  // split_position2
    [175, 165, 56, 64, 0, 251, 89, 47],       // update_delegate_permission
    [118, 217, 203, 179, 60, 8, 70, 89],      // update_pool_fees
    [138, 174, 196, 169, 213, 235, 254, 107], // update_reward_duration
    [211, 28, 48, 32, 215, 160, 35, 23],      // update_reward_funder
    [121, 99, 224, 91, 178, 14, 22, 132],     // withdraw_dead_liquidity_reward
    [148, 206, 42, 195, 247, 49, 103, 8],     // withdraw_ineligible_reward
];

/// Decode a Meteora DAMM v2 (cp_amm) Pool account using verified offsets from IDL v0.2.5.
/// Pool total size = 1112B (with 8B Anchor discriminator):
/// token_a_mint 168..200, token_b_mint 200..232, token_a_vault 232..264, token_b_vault 264..296,
/// token_a_flag 482, token_b_flag 483, pool_type 485.
pub fn decode_damm_v2_pool_account(data: &[u8]) -> Result<DecodedLbPair, String> {
    if data.len() < 486 {
        return Err(format!(
            "DAMM v2 Pool account too short: {} bytes",
            data.len()
        ));
    }
    if data[0..8] != DAMM_V2_POOL_DISCRIMINATOR {
        return Err("Invalid DAMM v2 Pool discriminator".to_string());
    }

    let token_x_mint = bs58::encode(&data[168..200]).into_string();
    let token_y_mint = bs58::encode(&data[200..232]).into_string();
    let reserve_x = bs58::encode(&data[232..264]).into_string();
    let reserve_y = bs58::encode(&data[264..296]).into_string();
    let token_x_program_flag = data[482];
    let token_y_program_flag = data[483];
    let pair_type = data[485];

    Ok(DecodedLbPair {
        pair_type,
        active_id: 0,
        bin_step: 0,
        token_x_mint,
        token_y_mint,
        reserve_x,
        reserve_y,
        token_x_program_flag,
        token_y_program_flag,
    })
}

pub(crate) fn swap_variant_name(disc: &[u8]) -> Option<&'static str> {
    if disc.len() < 8 {
        return None;
    }
    let d: [u8; 8] = disc[0..8].try_into().ok()?;
    match d {
        IX_DAMM_V2_SWAP => Some("damm_v2_swap"),
        IX_DAMM_V2_SWAP2 => Some("damm_v2_swap2"),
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

/// Account layout for DAMM v2 `swap` and `swap2` (from cp_amm IDL v0.2.5):
/// [0] pool_authority, [1] pool, [2] input_token_account, [3] output_token_account,
/// [4] token_a_vault, [5] token_b_vault, [6] token_a_mint, [7] token_b_mint, [8] payer
pub(crate) fn extract_swap_accounts(
    ix: &RpcCompiledInstruction,
    keys: &[String],
) -> Option<(String, String, String, String)> {
    if ix.accounts.len() < 9 {
        return None;
    }
    let pool_pubkey = keys.get(ix.accounts[1]).cloned().unwrap_or_default();
    let token_a_mint = keys.get(ix.accounts[6]).cloned().unwrap_or_default();
    let token_b_mint = keys.get(ix.accounts[7]).cloned().unwrap_or_default();
    let payer = keys.get(ix.accounts[8]).cloned().unwrap_or_default();
    Some((pool_pubkey, token_a_mint, token_b_mint, payer))
}

/// Decode `EvtSwap2` event body (after 8B CPI tag + 8B event discriminator).
/// Exact verified byte offsets in `cp_amm_idl.json` v0.2.5:
/// - `0..32`: pool
/// - `32`: trade_direction (0 = A->B / swap_for_y=true, 1 = B->A / swap_for_y=false)
/// - `52..60`: swap_result.included_fee_input_amount
/// - `76..84`: swap_result.output_amount
/// - `100..108`: swap_result.claiming_fee
/// - `108..116`: swap_result.protocol_fee
/// - `132..140`: included_transfer_fee_amount_in
/// - `148..156`: excluded_transfer_fee_amount_out
pub(crate) fn parse_evt_swap2(payload: &[u8]) -> Option<ParsedSwapEvt> {
    if payload.len() < 156 {
        return None;
    }
    let pool = bs58::encode(&payload[0..32]).into_string();
    let trade_direction = payload[32];
    let swap_for_y = match trade_direction {
        0 => true,
        1 => false,
        _ => return None,
    };

    let res_in = u64::from_le_bytes(payload[52..60].try_into().ok()?);
    let res_out = u64::from_le_bytes(payload[76..84].try_into().ok()?);
    let claiming_fee = u64::from_le_bytes(payload[100..108].try_into().ok()?);
    let protocol_fee = u64::from_le_bytes(payload[108..116].try_into().ok()?);
    let incl_in = u64::from_le_bytes(payload[132..140].try_into().ok()?);
    let excl_out = u64::from_le_bytes(payload[148..156].try_into().ok()?);

    let amount_in = if incl_in > 0 { incl_in } else { res_in };
    let amount_out = if excl_out > 0 { excl_out } else { res_out };

    Some(ParsedSwapEvt {
        lb_pair: pool,
        from: String::new(),
        amount_in,
        amount_out,
        swap_for_y,
        fee: claiming_fee.saturating_add(protocol_fee),
        protocol_fee,
        fee_bps: 0,
    })
}
