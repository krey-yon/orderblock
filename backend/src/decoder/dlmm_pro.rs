use crate::decoder::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DecodedLbPair, ParsedSwapEvt, RpcCompiledInstruction,
};

pub const DLMM_PRO_PROGRAM_ID: &str = "dPro1D5wiqnGMH8vMDG23jh35btTHoWdyqXjqkqxe8n";
pub const DLMM_PRO_SDK_REPO: &str = "https://github.com/MeteoraAg/dlmm-pro-sdk";
pub const DLMM_PRO_IDL_REVISION: &str = "75ac53e8133da0e63402bae37a3edd6929081018 (v0.2.0)";

pub const DLMM_PRO_POOL_DISCRIMINATOR: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];
pub const EVT_SWAP_DISCRIMINATOR: [u8; 8] = [27, 60, 21, 213, 138, 170, 187, 147];

pub const IX_DLMM_PRO_SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
pub const IX_DLMM_PRO_SWAP_PARTIAL_FILL: [u8; 8] = [139, 73, 134, 66, 95, 129, 56, 200];

/// All 41 verified non-swap instructions from MeteoraAg/dlmm-pro-sdk IDL v0.2.0.
const KNOWN_NON_SWAP_DISCS: [[u8; 8]; 41] = [
    [181, 157, 89, 67, 143, 182, 52, 72],    // add_liquidity
    [28, 140, 238, 99, 231, 162, 21, 149],   // add_liquidity_by_weight
    [12, 68, 222, 87, 138, 56, 203, 54],     // add_liquidity_imbalance
    [132, 156, 132, 31, 67, 40, 232, 97],    // cancel_limit_order
    [169, 32, 79, 137, 136, 232, 70, 137],   // claim_fee
    [97, 206, 39, 105, 94, 94, 126, 148],    // claim_partner_fee
    [235, 194, 54, 69, 65, 10, 236, 112],    // claim_protocol_fee2
    [149, 95, 181, 242, 94, 90, 158, 162],   // claim_reward
    [145, 9, 72, 157, 95, 125, 61, 85],      // close_config
    [76, 124, 128, 15, 213, 87, 37, 250],    // close_limit_order
    [171, 9, 213, 74, 120, 23, 3, 29],       // close_operator_account
    [123, 134, 81, 0, 49, 68, 98, 98],       // close_position
    [81, 251, 122, 78, 66, 57, 208, 82],     // create_dynamic_config
    [221, 64, 246, 149, 240, 153, 229, 163], // create_operator_account
    [213, 102, 10, 153, 255, 23, 107, 85],   // create_static_config
    [225, 19, 137, 20, 203, 60, 46, 233],    // expand_position
    [180, 105, 69, 80, 95, 50, 73, 108],     // for_idl_type_generation_do_not_call
    [190, 61, 125, 87, 103, 79, 158, 173],   // increase_oracle_length
    [2, 213, 148, 179, 213, 119, 70, 142],   // initialize_circuit_breaker
    [93, 7, 113, 208, 205, 146, 140, 86],    // initialize_launch_pool
    [149, 82, 72, 197, 253, 252, 68, 15],    // initialize_pool_with_dynamic_config
    [31, 137, 135, 139, 16, 202, 132, 165],  // initialize_pool_with_static_config
    [95, 135, 192, 196, 242, 129, 230, 68],  // initialize_reward
    [11, 188, 193, 214, 141, 91, 149, 184],  // initialize_tick_array
    [115, 38, 91, 170, 127, 154, 45, 215],   // initialize_tick_bitmap_extension
    [16, 252, 253, 25, 44, 162, 121, 210],   // lock_permanent_position
    [249, 133, 194, 132, 243, 138, 177, 40], // lock_vesting_position
    [157, 32, 218, 183, 71, 29, 18, 147],    // open_limit_order
    [135, 128, 47, 77, 15, 152, 240, 49],    // open_position
    [79, 227, 79, 141, 141, 165, 202, 20],   // refresh_fees_and_rewards
    [80, 85, 209, 72, 24, 206, 177, 108],    // remove_liquidity
    [218, 16, 16, 235, 228, 186, 196, 237],  // remove_liquidity_by_bps
    [219, 24, 236, 110, 138, 80, 129, 6],    // remove_position
    [135, 207, 46, 31, 152, 94, 123, 247],   // set_circuit_breaker
    [112, 87, 135, 223, 83, 204, 132, 53],   // set_pool_status
    [43, 97, 246, 165, 236, 217, 184, 193],  // set_reward_emission
    [24, 118, 227, 203, 225, 210, 24, 22],   // update_limit_order_delegate_permission
    [249, 155, 163, 84, 99, 131, 168, 241],  // update_partner_fee
    [40, 46, 122, 247, 20, 225, 29, 122],    // update_position_delegate_permission
    [65, 118, 233, 219, 224, 104, 111, 154], // update_reward_authority
    [210, 167, 115, 21, 123, 152, 213, 243], // withdraw_ineligible_rewards
];

/// Decode DLMM Pro `Pool` account (offsets verified against IDL v0.2.0):
/// 0..8 discriminator, 8..40 token_x_mint, 40..72 token_y_mint, 72..104 reserve_x, 104..136 reserve_y.
pub fn decode_dlmm_pro_pool_account(data: &[u8]) -> Result<DecodedLbPair, String> {
    if data.len() < 136 {
        return Err(format!(
            "DLMM Pro Pool account too short: {} bytes",
            data.len()
        ));
    }
    if data[0..8] != DLMM_PRO_POOL_DISCRIMINATOR {
        return Err("Invalid DLMM Pro Pool discriminator".to_string());
    }

    let token_x_mint = bs58::encode(&data[8..40]).into_string();
    let token_y_mint = bs58::encode(&data[40..72]).into_string();
    let reserve_x = bs58::encode(&data[72..104]).into_string();
    let reserve_y = bs58::encode(&data[104..136]).into_string();

    Ok(DecodedLbPair {
        pair_type: 0,
        active_id: 0,
        bin_step: 0,
        token_x_mint,
        token_y_mint,
        reserve_x,
        reserve_y,
        token_x_program_flag: 0,
        token_y_program_flag: 0,
    })
}

pub(crate) fn swap_variant_name(disc: &[u8]) -> Option<&'static str> {
    if disc.len() < 8 {
        return None;
    }
    let d: [u8; 8] = disc[0..8].try_into().ok()?;
    match d {
        IX_DLMM_PRO_SWAP => Some("dlmm_pro_swap"),
        IX_DLMM_PRO_SWAP_PARTIAL_FILL => Some("dlmm_pro_swap_partial_fill"),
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

/// Account layout for DLMM Pro `swap` and `swap_partial_fill`:
/// [0] pool, [8] token_x_mint, [9] token_y_mint, [11] user.
pub(crate) fn extract_swap_accounts(
    ix: &RpcCompiledInstruction,
    keys: &[String],
) -> Option<(String, String, String, String)> {
    if ix.accounts.len() < 12 {
        return None;
    }
    let pool_pubkey = keys.get(ix.accounts[0]).cloned().unwrap_or_default();
    let token_x_mint = keys.get(ix.accounts[8]).cloned().unwrap_or_default();
    let token_y_mint = keys.get(ix.accounts[9]).cloned().unwrap_or_default();
    let user = keys.get(ix.accounts[11]).cloned().unwrap_or_default();
    Some((pool_pubkey, token_x_mint, token_y_mint, user))
}

/// Decode DLMM Pro `EvtSwap` event payload (after 8B CPI tag + 8B event disc).
/// Verified field offsets (IDL v0.2.0):
/// 0..32 pool, 72 swap_for_y, 73..81 amount_in, 89..97 amount_out, 113..121 mm_fee, 121..129 protocol_fee.
pub(crate) fn parse_evt_swap(payload: &[u8]) -> Option<ParsedSwapEvt> {
    if payload.len() < 129 {
        return None;
    }
    let pool = bs58::encode(&payload[0..32]).into_string();
    let swap_for_y = payload[72] != 0;
    let amount_in = u64::from_le_bytes(payload[73..81].try_into().ok()?);
    let amount_out = u64::from_le_bytes(payload[89..97].try_into().ok()?);
    let mm_fee = u64::from_le_bytes(payload[113..121].try_into().ok()?);
    let protocol_fee = u64::from_le_bytes(payload[121..129].try_into().ok()?);

    Some(ParsedSwapEvt {
        lb_pair: pool,
        from: String::new(),
        amount_in,
        amount_out,
        swap_for_y,
        fee: mm_fee.saturating_add(protocol_fee),
        protocol_fee,
        fee_bps: 0,
    })
}
