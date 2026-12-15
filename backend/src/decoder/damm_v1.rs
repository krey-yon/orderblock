use crate::decoder::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DecodedLbPair, RpcCompiledInstruction, SPL_TOKEN_PROGRAM_ID,
    TOKEN_2022_PROGRAM_ID,
};
use std::collections::HashMap;

pub const DAMM_V1_PROGRAM_ID: &str = "Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB";
pub const DAMM_V1_SDK_REPO: &str = "https://github.com/MeteoraAg/damm-v1-sdk";
pub const DAMM_V1_IDL_REVISION: &str = "5386170f55d32deed0b4a128a36fd6a34d339610 (v0.5.7)";

pub const DAMM_V1_POOL_DISCRIMINATOR: [u8; 8] = [241, 154, 109, 4, 17, 177, 109, 188];
pub const IX_DAMM_V1_SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];

/// All 29 verified non-swap instructions from MeteoraAg/damm-v1-sdk IDL v0.5.7.
const KNOWN_NON_SWAP_DISCS: [[u8; 8]; 29] = [
    [168, 227, 50, 62, 189, 171, 84, 176],  // add_balance_liquidity
    [79, 35, 122, 84, 173, 15, 93, 191],    // add_imbalance_liquidity
    [4, 228, 215, 71, 225, 253, 119, 206],  // bootstrap_liquidity
    [169, 32, 79, 137, 136, 232, 70, 137],  // claim_fee
    [235, 194, 54, 69, 65, 10, 236, 112],   // claim_protocol_fee2
    [145, 9, 72, 157, 95, 125, 61, 85],     // close_config
    [171, 9, 213, 74, 120, 23, 3, 29],      // close_operator_account
    [201, 207, 243, 114, 75, 111, 47, 189], // create_config
    [54, 87, 165, 19, 69, 227, 218, 224],   // create_lock_escrow
    [13, 70, 168, 41, 250, 100, 148, 90],   // create_mint_metadata
    [221, 64, 246, 149, 240, 153, 229, 163], // create_operator_account
    [128, 6, 228, 131, 55, 161, 52, 169],   // enable_or_disable_pool
    [9, 48, 220, 101, 22, 240, 78, 200],    // get_pool_info
    [145, 24, 172, 194, 219, 125, 3, 190], // initialize_customizable_permissionless_constant_product_pool
    [77, 85, 178, 157, 50, 48, 212, 126],  // initialize_permissioned_pool
    [7, 166, 138, 171, 206, 171, 236, 244], // initialize_permissionless_constant_product_pool_with_config
    [48, 149, 220, 130, 61, 11, 9, 178], // initialize_permissionless_constant_product_pool_with_config2
    [118, 173, 41, 157, 173, 72, 97, 103], // initialize_permissionless_pool
    [6, 135, 68, 147, 229, 82, 169, 113], // initialize_permissionless_pool_with_fee_tier
    [21, 19, 208, 43, 237, 62, 255, 87], // lock
    [98, 86, 204, 51, 94, 71, 69, 187],  // override_curve_param
    [57, 53, 176, 30, 123, 70, 52, 64],  // partner_claim_fee
    [133, 109, 44, 179, 56, 238, 114, 33], // remove_balance_liquidity
    [84, 84, 177, 66, 254, 185, 10, 251], // remove_liquidity_single_side
    [102, 44, 158, 54, 205, 37, 126, 78], // set_pool_fees
    [12, 148, 94, 42, 55, 57, 83, 247],  // set_whitelisted_vault
    [150, 62, 125, 219, 171, 220, 26, 237], // update_activation_point
    [11, 68, 165, 98, 18, 208, 134, 73], // withdraw_protocol_fees
    [213, 155, 187, 34, 56, 182, 91, 240], // zap_protocol_fee
];

/// Decode DAMM v1 `Pool` account (verified against IDL v0.5.7):
/// 0..8 disc, 8..40 lp_mint, 40..72 token_a_mint, 72..104 token_b_mint, 104..136 a_vault, 136..168 b_vault.
pub fn decode_damm_v1_pool_account(data: &[u8]) -> Result<DecodedLbPair, String> {
    if data.len() < 168 {
        return Err(format!(
            "DAMM v1 Pool account too short: {} bytes",
            data.len()
        ));
    }
    if data[0..8] != DAMM_V1_POOL_DISCRIMINATOR {
        return Err("Invalid DAMM v1 Pool discriminator".to_string());
    }

    let token_a_mint = bs58::encode(&data[40..72]).into_string();
    let token_b_mint = bs58::encode(&data[72..104]).into_string();
    let a_vault = bs58::encode(&data[104..136]).into_string();
    let b_vault = bs58::encode(&data[136..168]).into_string();

    Ok(DecodedLbPair {
        pair_type: 0,
        active_id: 0,
        bin_step: 0,
        token_x_mint: token_a_mint,
        token_y_mint: token_b_mint,
        reserve_x: a_vault,
        reserve_y: b_vault,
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
        IX_DAMM_V1_SWAP => Some("damm_v1_swap"),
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

#[derive(Debug, Clone)]
pub(crate) struct DammV1SwapMeta {
    pub(crate) pool_pubkey: String,
    pub(crate) user_source_token: String,
    pub(crate) user_destination_token: String,
    pub(crate) user_source_token_index: usize,
    pub(crate) user_destination_token_index: usize,
    pub(crate) mint_in: String,
    pub(crate) mint_out: String,
    pub(crate) user: String,
}

/// Account layout for DAMM v1 `swap`:
/// [0] pool, [1] user_source_token, [2] user_destination_token, ..., [12] user.
pub(crate) fn extract_swap_accounts(
    ix: &RpcCompiledInstruction,
    keys: &[String],
    acct_to_mint: &HashMap<usize, String>,
) -> Option<DammV1SwapMeta> {
    if ix.accounts.len() < 13 {
        return None;
    }
    let pool_pubkey = keys.get(ix.accounts[0]).cloned().unwrap_or_default();
    let user_source_idx = ix.accounts[1];
    let user_dest_idx = ix.accounts[2];
    let user_source_token = keys.get(user_source_idx).cloned().unwrap_or_default();
    let user_destination_token = keys.get(user_dest_idx).cloned().unwrap_or_default();
    let mint_in = acct_to_mint
        .get(&user_source_idx)
        .cloned()
        .unwrap_or_default();
    let mint_out = acct_to_mint
        .get(&user_dest_idx)
        .cloned()
        .unwrap_or_default();
    let user = keys.get(ix.accounts[12]).cloned().unwrap_or_default();

    Some(DammV1SwapMeta {
        pool_pubkey,
        user_source_token,
        user_destination_token,
        user_source_token_index: user_source_idx,
        user_destination_token_index: user_dest_idx,
        mint_in,
        mint_out,
        user,
    })
}

#[derive(Debug, Clone)]
pub(crate) struct SplTokenTransfer {
    pub(crate) source: String,
    pub(crate) destination: String,
    pub(crate) source_index: usize,
    pub(crate) dest_index: usize,
    pub(crate) mint: Option<String>,
    pub(crate) amount: u64,
    pub(crate) fee: u64,
}

impl SplTokenTransfer {
    pub(crate) fn net_amount(&self) -> u64 {
        self.amount.saturating_sub(self.fee)
    }
}

/// Parse inner SPL Token / Token-2022 `Transfer` (opcode 3), `TransferChecked` (opcode 12),
/// or Token-2022 `TransferCheckedWithFee` (`[26, 1, amount, decimals, fee]`).
pub(crate) fn parse_spl_token_transfer(
    program_id: &str,
    ix: &RpcCompiledInstruction,
    keys: &[String],
) -> Option<SplTokenTransfer> {
    if program_id != SPL_TOKEN_PROGRAM_ID && program_id != TOKEN_2022_PROGRAM_ID {
        return None;
    }
    let raw = bs58::decode(&ix.data).into_vec().ok()?;
    let (dst_pos, mint_pos, amt_offset, fee) = match raw.as_slice() {
        [3, ..] if raw.len() >= 9 && ix.accounts.len() >= 2 => (1usize, None, 1usize, 0u64),
        [12, ..] if raw.len() >= 10 && ix.accounts.len() >= 3 => {
            (2usize, Some(1usize), 1usize, 0u64)
        }
        [26, 1, ..]
            if program_id == TOKEN_2022_PROGRAM_ID && raw.len() >= 19 && ix.accounts.len() >= 3 =>
        {
            let fee = u64::from_le_bytes(raw.get(11..19)?.try_into().ok()?);
            (2usize, Some(1usize), 2usize, fee)
        }
        _ => return None,
    };
    let amount = u64::from_le_bytes(raw.get(amt_offset..amt_offset + 8)?.try_into().ok()?);
    let source_index = *ix.accounts.first()?;
    let dest_index = *ix.accounts.get(dst_pos)?;
    let source = keys.get(source_index)?.clone();
    let destination = keys.get(dest_index)?.clone();
    let mint = mint_pos
        .and_then(|pos| ix.accounts.get(pos).copied())
        .and_then(|idx| keys.get(idx).cloned());
    Some(SplTokenTransfer {
        source,
        destination,
        source_index,
        dest_index,
        mint,
        amount,
        fee,
    })
}
