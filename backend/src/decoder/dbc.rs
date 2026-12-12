use crate::decoder::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DecodedLbPair, ParsedSwapEvt, RpcCompiledInstruction,
};

pub const DBC_PROGRAM_ID: &str = "dbcij3LWUppWqq96dh6gJWwBifmcGfLSB5D4DuSMaqN";
pub const DBC_SDK_REPO: &str = "https://github.com/MeteoraAg/dynamic-bonding-curve-sdk";
pub const DBC_IDL_REVISION: &str = "a13081cb03131fc12a36eb6c4ebd04235ca5824b (v0.2.2)";

pub const DBC_VIRTUAL_POOL_DISCRIMINATOR: [u8; 8] = [213, 224, 5, 209, 98, 69, 119, 92];

pub const IX_DBC_SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
pub const IX_DBC_SWAP2: [u8; 8] = [65, 75, 63, 76, 235, 91, 91, 136];
pub const IX_DBC_SWAP2_TRANSFER_HOOK: [u8; 8] = [183, 93, 153, 40, 24, 230, 194, 151];

pub const EVT_DBC_SWAP: [u8; 8] = [27, 60, 21, 213, 138, 170, 187, 147];
pub const EVT_DBC_SWAP2: [u8; 8] = [189, 66, 51, 168, 38, 80, 117, 153];
pub const EVT_DBC_SWAP2_HOOK: [u8; 8] = [134, 59, 168, 120, 94, 51, 114, 231];
pub const EVT_DBC_SWAP3: [u8; 8] = [187, 119, 248, 13, 175, 255, 64, 63];
pub const EVT_DBC_SWAP3_HOOK: [u8; 8] = [156, 88, 188, 49, 227, 146, 165, 93];

/// All 32 verified non-swap instructions from MeteoraAg/dynamic-bonding-curve-sdk IDL v0.2.2.
const KNOWN_NON_SWAP_DISCS: [[u8; 8]; 32] = [
    [82, 220, 250, 189, 3, 85, 107, 45],     // claim_creator_trading_fee
    [238, 247, 213, 94, 110, 145, 88, 142],  // claim_creator_trading_fee2
    [250, 238, 26, 4, 139, 10, 101, 248],    // claim_partner_pool_creation_fee
    [235, 194, 54, 69, 65, 10, 236, 112],    // claim_protocol_fee2
    [114, 205, 83, 188, 240, 153, 25, 54],   // claim_protocol_pool_creation_fee
    [8, 236, 89, 49, 152, 125, 177, 81],     // claim_trading_fee
    [84, 191, 71, 50, 9, 162, 55, 193],      // claim_trading_fee2
    [8, 41, 87, 35, 80, 48, 121, 26],        // close_claim_protocol_fee_operator
    [171, 9, 213, 74, 120, 23, 3, 29],       // close_operator_account
    [108, 146, 86, 110, 179, 254, 10, 104],  // close_token_badge
    [201, 207, 243, 114, 75, 111, 47, 189],  // create_config
    [9, 202, 24, 203, 143, 212, 252, 81],    // create_config2
    [216, 37, 1, 57, 88, 226, 25, 41],       // create_config_with_transfer_hook
    [167, 90, 137, 154, 75, 47, 17, 84],     // create_locker
    [221, 64, 246, 149, 240, 153, 229, 163], // create_operator_account
    [192, 168, 234, 191, 188, 226, 227, 255], // create_partner_metadata
    [88, 206, 0, 91, 60, 175, 151, 118],     // create_token_badge
    [45, 97, 187, 103, 254, 109, 124, 134],  // create_virtual_pool_metadata
    [165, 3, 137, 7, 28, 134, 76, 80],       // creator_withdraw_surplus
    [140, 85, 215, 176, 102, 54, 104, 79],   // initialize_virtual_pool_with_spl_token
    [169, 118, 51, 78, 145, 110, 220, 155],  // initialize_virtual_pool_with_token2022
    [182, 13, 233, 177, 42, 145, 135, 2],    // initialize_virtual_pool_with_token2022_transfer_hook
    [27, 1, 48, 22, 180, 63, 118, 217],      // migrate_meteora_damm
    [139, 133, 2, 30, 91, 145, 127, 154],    // migrate_meteora_damm_claim_lp_token
    [177, 55, 238, 157, 251, 88, 165, 42],   // migrate_meteora_damm_lock_lp_token
    [156, 169, 230, 103, 53, 228, 80, 64],   // migration_damm_v2
    [109, 189, 19, 36, 195, 183, 222, 82],   // migration_damm_v2_create_metadata
    [47, 94, 126, 115, 221, 226, 194, 133],  // migration_meteora_damm_create_metadata
    [168, 173, 72, 100, 201, 98, 38, 92],    // partner_withdraw_surplus
    [20, 7, 169, 33, 58, 147, 166, 33],      // transfer_pool_creator
    [20, 198, 202, 237, 235, 243, 183, 66],  // withdraw_leftover
    [237, 142, 45, 23, 129, 6, 222, 162],    // withdraw_migration_fee
];

/// Decode DBC `VirtualPool` account (verified offsets against IDL v0.2.2):
/// 0..8 disc, 136..168 base_mint, 168..200 base_vault, 200..232 quote_vault, 304 pool_type.
pub fn decode_dbc_virtual_pool_account(
    data: &[u8],
    fallback_quote_mint: &str,
) -> Result<DecodedLbPair, String> {
    if data.len() < 305 {
        return Err(format!("DBC VirtualPool account too short: {} bytes", data.len()));
    }
    if data[0..8] != DBC_VIRTUAL_POOL_DISCRIMINATOR {
        return Err("Invalid DBC VirtualPool discriminator".to_string());
    }

    let base_mint = bs58::encode(&data[136..168]).into_string();
    let base_vault = bs58::encode(&data[168..200]).into_string();
    let quote_vault = bs58::encode(&data[200..232]).into_string();
    let pool_type = data[304];

    Ok(DecodedLbPair {
        pair_type: pool_type,
        active_id: 0,
        bin_step: 0,
        token_x_mint: base_mint,
        token_y_mint: fallback_quote_mint.to_string(),
        reserve_x: base_vault,
        reserve_y: quote_vault,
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
        IX_DBC_SWAP => Some("dbc_swap"),
        IX_DBC_SWAP2 => Some("dbc_swap2"),
        IX_DBC_SWAP2_TRANSFER_HOOK => Some("dbc_swap2_hook"),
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

/// Account layout across DBC `swap`, `swap2`, and `swap2_with_transfer_hook`:
/// [2] pool, [7] base_mint (token_x), [8] quote_mint (token_y), [9] payer.
pub(crate) fn extract_swap_accounts(
    ix: &RpcCompiledInstruction,
    keys: &[String],
) -> Option<(String, String, String, String)> {
    if ix.accounts.len() < 10 {
        return None;
    }
    let pool_pubkey = keys.get(ix.accounts[2]).cloned().unwrap_or_default();
    let base_mint = keys.get(ix.accounts[7]).cloned().unwrap_or_default();
    let quote_mint = keys.get(ix.accounts[8]).cloned().unwrap_or_default();
    let payer = keys.get(ix.accounts[9]).cloned().unwrap_or_default();
    Some((pool_pubkey, base_mint, quote_mint, payer))
}

/// Parse any of the 5 DBC swap CPI events (`EvtSwap`, `EvtSwap2`, `EvtSwap2WithTransferHook`,
/// `EvtSwap3`, `EvtSwap3WithTransferHook`).
pub(crate) fn parse_dbc_cpi_event(ev_disc: &[u8], payload: &[u8]) -> Option<ParsedSwapEvt> {
    let disc: [u8; 8] = ev_disc.try_into().ok()?;
    if payload.len() < 65 {
        return None;
    }
    let pool = bs58::encode(&payload[0..32]).into_string();
    // trade_direction: 0 = BaseToQuote (swap_for_y=true), 1 = QuoteToBase (swap_for_y=false)
    let swap_for_y = match payload[64] {
        0 => true,
        1 => false,
        _ => return None,
    };

    if disc == EVT_DBC_SWAP {
        if payload.len() < 138 {
            return None;
        }
        let amount_in = u64::from_le_bytes(payload[82..90].try_into().ok()?);
        let amount_out = u64::from_le_bytes(payload[90..98].try_into().ok()?);
        let trading_fee = u64::from_le_bytes(payload[114..122].try_into().ok()?);
        let protocol_fee = u64::from_le_bytes(payload[122..130].try_into().ok()?);
        Some(ParsedSwapEvt {
            lb_pair: pool,
            from: String::new(),
            amount_in,
            amount_out,
            swap_for_y,
            fee: trading_fee.saturating_add(protocol_fee),
            protocol_fee,
            fee_bps: 0,
        })
    } else if disc == EVT_DBC_SWAP2 || disc == EVT_DBC_SWAP2_HOOK {
        if payload.len() < 155 {
            return None;
        }
        let amount_in = u64::from_le_bytes(payload[83..91].try_into().ok()?);
        let amount_out = u64::from_le_bytes(payload[107..115].try_into().ok()?);
        let trading_fee = u64::from_le_bytes(payload[131..139].try_into().ok()?);
        let protocol_fee = u64::from_le_bytes(payload[139..147].try_into().ok()?);
        Some(ParsedSwapEvt {
            lb_pair: pool,
            from: String::new(),
            amount_in,
            amount_out,
            swap_for_y,
            fee: trading_fee.saturating_add(protocol_fee),
            protocol_fee,
            fee_bps: 0,
        })
    } else if disc == EVT_DBC_SWAP3 || disc == EVT_DBC_SWAP3_HOOK {
        if payload.len() < 124 {
            return None;
        }
        let incl_in = u64::from_le_bytes(payload[68..76].try_into().ok()?);
        let excl_in = u64::from_le_bytes(payload[76..84].try_into().ok()?);
        let incl_out = u64::from_le_bytes(payload[84..92].try_into().ok()?);
        let excl_out = u64::from_le_bytes(payload[92..100].try_into().ok()?);
        let trading_fee = u64::from_le_bytes(payload[100..108].try_into().ok()?);
        let protocol_fee = u64::from_le_bytes(payload[108..116].try_into().ok()?);
        Some(ParsedSwapEvt {
            lb_pair: pool,
            from: String::new(),
            amount_in: if incl_in > 0 { incl_in } else { excl_in },
            amount_out: if excl_out > 0 { excl_out } else { incl_out },
            swap_for_y,
            fee: trading_fee.saturating_add(protocol_fee),
            protocol_fee,
            fee_bps: 0,
        })
    } else {
        None
    }
}
