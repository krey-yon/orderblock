use super::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DecodedLbPair, DecodedSwapEvent, RpcTransaction, TxDecodeOutput,
    unknown_discriminator_record,
};
use super::swap_context::{Fill, Invocation, SwapTransaction};
use crate::venues::{
    Protocol, RAYDIUM_AMM_V4, RAYDIUM_CLMM, RAYDIUM_CPMM, RAYDIUM_LAUNCHLAB, RAYDIUM_STABLE,
};

const SWAP_BASE_INPUT: [u8; 8] = [143, 190, 90, 218, 196, 30, 51, 222];
const SWAP_BASE_OUTPUT: [u8; 8] = [55, 217, 98, 86, 163, 74, 180, 173];
const SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
const SWAP_V2: [u8; 8] = [43, 4, 237, 11, 26, 201, 30, 98];
const SWAP_ROUTER_BASE_IN: [u8; 8] = [69, 125, 115, 218, 245, 186, 242, 196];
const BUY_EXACT_IN: [u8; 8] = [250, 234, 13, 123, 213, 156, 19, 236];
const BUY_EXACT_OUT: [u8; 8] = [24, 211, 116, 40, 105, 3, 153, 56];
const SELL_EXACT_IN: [u8; 8] = [149, 39, 222, 155, 211, 124, 152, 26];
const SELL_EXACT_OUT: [u8; 8] = [95, 200, 71, 34, 8, 9, 11, 166];
const POOL_STATE: [u8; 8] = [247, 237, 227, 245, 215, 195, 222, 70];

const AMM_V4_NON_SWAP_OPCODES: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 13, 14, 15, 18];
// Verified against raydium-io/raydium-contract-instructions
// lib/src/stable_instruction.rs plus fixture-verified Withdraw opcode 4.
const STABLE_NON_SWAP_OPCODES: &[u8] = &[0, 3, 4, 10];

// Verified against raydium-io/raydium-clmm programs/amm/src/lib.rs.
const CLMM_NON_SWAP_DISCS: &[[u8; 8]] = &[
    [137, 52, 237, 212, 215, 117, 108, 104], // create_amm_config
    [17, 251, 65, 92, 136, 242, 14, 169],    // create_support_mint_associated
    [49, 60, 174, 136, 154, 28, 116, 200],   // update_amm_config
    [189, 14, 181, 120, 85, 118, 227, 62],   // create_dynamic_fee_config
    [7, 7, 80, 8, 2, 199, 132, 240],         // update_dynamic_fee_config
    [96, 136, 183, 99, 72, 152, 54, 131],    // close_support_mint_associated
    [233, 146, 209, 142, 207, 104, 64, 188], // create_pool
    [43, 68, 212, 167, 89, 47, 164, 1],      // create_customizable_pool
    [29, 172, 106, 188, 103, 45, 70, 100],   // create_customizable_pool_v2
    [130, 87, 108, 6, 46, 224, 117, 123],    // update_pool_status
    [63, 87, 148, 33, 109, 35, 8, 104],      // create_operation_account
    [127, 70, 119, 40, 188, 227, 61, 7],     // update_operation_account
    [7, 22, 12, 83, 242, 43, 48, 121],       // transfer_reward_owner
    [95, 135, 192, 196, 242, 129, 230, 68],  // initialize_reward
    [18, 237, 166, 197, 34, 16, 213, 144],   // collect_remaining_rewards
    [163, 172, 224, 52, 11, 154, 106, 223],  // update_reward_infos
    [112, 52, 167, 75, 32, 201, 211, 137],   // set_reward_params
    [136, 136, 252, 221, 194, 66, 126, 89],  // collect_protocol_fee
    [167, 138, 78, 149, 223, 194, 6, 126],   // collect_fund_fee
    [135, 128, 47, 77, 15, 152, 240, 49],    // open_position
    [77, 184, 74, 214, 112, 86, 241, 199],   // open_position_v2
    [77, 255, 174, 82, 125, 29, 201, 46],    // open_position_with_token22_nft
    [123, 134, 81, 0, 49, 68, 98, 98],       // close_position
    [46, 156, 243, 118, 13, 205, 251, 178],  // increase_liquidity
    [133, 29, 89, 223, 69, 238, 176, 10],    // increase_liquidity_v2
    [160, 38, 208, 111, 104, 91, 44, 1],     // decrease_liquidity
    [58, 127, 188, 62, 79, 82, 196, 96],     // decrease_liquidity_v2
    [201, 117, 152, 144, 85, 85, 108, 178],  // close_protocol_position
    [157, 32, 218, 183, 71, 29, 18, 147],    // open_limit_order
    [177, 144, 89, 236, 250, 186, 125, 99],  // increase_limit_order
    [117, 157, 60, 103, 66, 49, 163, 0],     // decrease_limit_order
    [205, 78, 116, 33, 92, 105, 26, 96],     // settle_limit_order
    [76, 124, 128, 15, 213, 87, 37, 250],    // close_limit_order
    [28, 189, 19, 40, 164, 176, 118, 17],    // collect_excess_lamports
];

// Verified against the archived Raydium LaunchLab IDL (raydium_launchpad.json,
// 2026-12-07, superset of 2026-09-09).
const LAUNCHLAB_NON_SWAP_DISCS: &[[u8; 8]] = &[
    [26, 97, 138, 203, 132, 171, 141, 252],   // claim_creator_fee
    [156, 39, 208, 135, 76, 237, 61, 72],     // claim_platform_fee
    [117, 241, 198, 168, 248, 218, 80, 29],   // claim_platform_fee_from_vault
    [49, 33, 104, 30, 189, 157, 79, 35],      // claim_vested_token
    [82, 205, 36, 216, 16, 6, 240, 215],      // close_platform_allow_config
    [194, 114, 82, 45, 136, 88, 169, 159],    // close_platform_curve_rule
    [28, 189, 19, 40, 164, 176, 118, 17],     // collect_excess_lamports
    [60, 173, 247, 103, 4, 93, 130, 48],      // collect_fee
    [255, 186, 150, 223, 235, 118, 201, 186], // collect_migrate_fee
    [201, 207, 243, 114, 75, 111, 47, 189],   // create_config
    [69, 71, 168, 7, 214, 250, 107, 102],     // create_platform_allow_config
    [176, 90, 196, 175, 253, 113, 220, 20],   // create_platform_config
    [148, 71, 180, 136, 122, 144, 59, 21],    // create_platform_curve_rule
    [146, 71, 173, 69, 98, 19, 15, 106],      // create_platform_vesting_account
    [129, 178, 2, 13, 217, 172, 230, 218],    // create_vesting_account
    [175, 175, 109, 31, 13, 152, 155, 237],   // initialize
    [67, 153, 175, 39, 218, 16, 38, 32],      // initialize_v2
    [37, 190, 126, 222, 44, 154, 171, 17],    // initialize_with_token_2022
    [152, 164, 119, 240, 213, 235, 252, 21],  // migrate_fee_vault
    [207, 82, 192, 145, 254, 207, 145, 223],  // migrate_to_amm
    [136, 92, 200, 103, 28, 218, 144, 140],   // migrate_to_cpswap
    [236, 77, 154, 138, 32, 145, 127, 219],   // remove_platform_curve_rule
    [29, 158, 252, 191, 10, 83, 219, 99],     // update_config
    [195, 60, 76, 129, 146, 45, 67, 143],     // update_platform_config
    [90, 100, 206, 196, 54, 117, 120, 139],   // update_platform_curve_rule
];

// Verified against raydium-io/raydium-cp-swap programs/cp-swap/src/lib.rs.
const CPMM_NON_SWAP_DISCS: &[[u8; 8]] = &[
    [137, 52, 237, 212, 215, 117, 108, 104], // create_amm_config
    [49, 60, 174, 136, 154, 28, 116, 200],   // update_amm_config
    [130, 87, 108, 6, 46, 224, 117, 123],    // update_pool_status
    [136, 136, 252, 221, 194, 66, 126, 89],  // collect_protocol_fee
    [167, 138, 78, 149, 223, 194, 6, 126],   // collect_fund_fee
    [20, 22, 86, 123, 198, 28, 219, 132],    // collect_creator_fee
    [202, 202, 34, 83, 226, 122, 145, 229],  // collect_creator_fee_permissionless
    [135, 136, 2, 216, 137, 169, 181, 202],  // create_permission_pda
    [156, 84, 32, 118, 69, 135, 70, 123],    // close_permission_pda
    [127, 31, 188, 119, 171, 236, 128, 36],  // create_creator_fee_share
    [74, 166, 82, 58, 13, 215, 255, 66],     // close_creator_fee_share
    [175, 175, 109, 31, 13, 152, 155, 237],  // initialize
    [67, 153, 175, 39, 218, 16, 38, 32],     // initialize_v2
    [63, 55, 254, 65, 49, 178, 89, 121],     // initialize_with_permission
    [242, 35, 198, 137, 82, 225, 242, 182],  // deposit
    [183, 18, 70, 156, 148, 109, 161, 34],   // withdraw
    [17, 251, 65, 92, 136, 242, 14, 169],    // create_support_mint_associated
    [96, 136, 183, 99, 72, 152, 54, 131],    // close_support_mint_associated
    [28, 189, 19, 40, 164, 176, 118, 17],    // collect_excess_lamports
];

pub(crate) fn is_known_non_swap(program_id: &str, raw: &[u8]) -> bool {
    if raw.len() >= 8 && raw[0..8] == ANCHOR_EVENT_CPI_TAG {
        return true;
    }
    match program_id {
        RAYDIUM_AMM_V4 => raw
            .first()
            .is_some_and(|opcode| AMM_V4_NON_SWAP_OPCODES.contains(opcode)),
        RAYDIUM_STABLE => raw
            .first()
            .is_some_and(|opcode| STABLE_NON_SWAP_OPCODES.contains(opcode)),
        RAYDIUM_CLMM => {
            raw.len() >= 8
                && <[u8; 8]>::try_from(&raw[0..8])
                    .is_ok_and(|disc| CLMM_NON_SWAP_DISCS.contains(&disc))
        }
        RAYDIUM_CPMM => {
            raw.len() >= 8
                && <[u8; 8]>::try_from(&raw[0..8])
                    .is_ok_and(|disc| CPMM_NON_SWAP_DISCS.contains(&disc))
        }
        RAYDIUM_LAUNCHLAB => {
            raw.len() >= 8
                && <[u8; 8]>::try_from(&raw[0..8])
                    .is_ok_and(|disc| LAUNCHLAB_NON_SWAP_DISCS.contains(&disc))
        }
        _ => false,
    }
}

pub(crate) fn decode_pool(owner: &str, data: &[u8]) -> Option<(&'static str, DecodedLbPair)> {
    let (mint_offset, vault_offset) = match owner {
        RAYDIUM_AMM_V4 if data.len() == 752 => (400, 336),
        RAYDIUM_STABLE if data.len() == 1232 => (432, 368),
        RAYDIUM_CPMM if data.starts_with(&POOL_STATE) => (168, 72),
        RAYDIUM_CLMM if data.starts_with(&POOL_STATE) => (73, 137),
        RAYDIUM_LAUNCHLAB if data.starts_with(&POOL_STATE) => (205, 269),
        _ => return None,
    };
    let key = |offset| {
        data.get(offset..offset + 32)
            .map(|bytes| bs58::encode(bytes).into_string())
    };
    Some((
        crate::venues::trading_program(owner)?.id,
        DecodedLbPair {
            token_x_mint: key(mint_offset)?,
            token_y_mint: key(mint_offset + 32)?,
            reserve_x: key(vault_offset)?,
            reserve_y: key(vault_offset + 32)?,
            bin_step: 0,
            active_id: 0,
            pair_type: 0,
            token_x_program_flag: 0,
            token_y_program_flag: 0,
        },
    ))
}

enum Swap {
    Amm { coin_vault: usize, trader: usize },
    Cpmm,
    Clmm,
    ClmmRoute,
    LaunchLab { buy: bool },
}

impl Swap {
    fn decode(program: &str, data: &[u8], accounts: usize) -> Option<(Self, &'static str)> {
        match (program, data, accounts) {
            (RAYDIUM_AMM_V4, [opcode @ (16 | 17), ..], 8) if data.len() == 17 => Some((
                Self::Amm {
                    coin_vault: 3,
                    trader: 7,
                },
                if *opcode == 16 {
                    "swap_base_in_v2"
                } else {
                    "swap_base_out_v2"
                },
            )),
            (RAYDIUM_AMM_V4, [opcode @ (9 | 11), ..], 17 | 18) if data.len() == 17 => Some((
                Self::Amm {
                    coin_vault: accounts - 13,
                    trader: accounts - 1,
                },
                if *opcode == 9 {
                    "swap_base_in"
                } else {
                    "swap_base_out"
                },
            )),
            (RAYDIUM_STABLE, [opcode @ (9 | 11), ..], 9 | 18 | 19) if data.len() == 17 => Some((
                Self::Amm {
                    coin_vault: if accounts == 9 { 3 } else { accounts - 14 },
                    trader: accounts - 1,
                },
                if *opcode == 9 {
                    "swap_base_in"
                } else {
                    "swap_base_out"
                },
            )),
            _ => match (program, <[u8; 8]>::try_from(data.get(..8)?).ok()?) {
                (RAYDIUM_CPMM, SWAP_BASE_INPUT) => Some((Self::Cpmm, "swap_base_input")),
                (RAYDIUM_CPMM, SWAP_BASE_OUTPUT) => Some((Self::Cpmm, "swap_base_output")),
                (RAYDIUM_CLMM, SWAP) => Some((Self::Clmm, "swap")),
                (RAYDIUM_CLMM, SWAP_V2) => Some((Self::Clmm, "swap_v2")),
                (RAYDIUM_CLMM, SWAP_ROUTER_BASE_IN) => {
                    Some((Self::ClmmRoute, "swap_router_base_in"))
                }
                (RAYDIUM_LAUNCHLAB, BUY_EXACT_IN) => {
                    Some((Self::LaunchLab { buy: true }, "buy_exact_in"))
                }
                (RAYDIUM_LAUNCHLAB, BUY_EXACT_OUT) => {
                    Some((Self::LaunchLab { buy: true }, "buy_exact_out"))
                }
                (RAYDIUM_LAUNCHLAB, SELL_EXACT_IN) => {
                    Some((Self::LaunchLab { buy: false }, "sell_exact_in"))
                }
                (RAYDIUM_LAUNCHLAB, SELL_EXACT_OUT) => {
                    Some((Self::LaunchLab { buy: false }, "sell_exact_out"))
                }
                _ => None,
            },
        }
    }

    fn trader(&self) -> usize {
        match self {
            Self::Amm { trader, .. } => *trader,
            _ => 0,
        }
    }

    fn fill<'a>(&self, ix: &Invocation<'a>) -> Option<Fill<'a>> {
        match *self {
            Self::Amm { coin_vault, trader } => {
                let (source, destination) = (trader - 2, trader - 1);
                let pc_vault = coin_vault + 1;
                ix.fill(1, (source, coin_vault), (pc_vault, destination), true)
                    .or_else(|| ix.fill(1, (source, pc_vault), (coin_vault, destination), false))
            }
            Self::Cpmm => {
                let mut fill = ix.fill(3, (4, 6), (7, 5), true)?;
                if ix.key(10) != Some(fill.input) || ix.key(11) != Some(fill.output) {
                    return None;
                }
                fill.a_to_b = token_zero_first(fill.input, fill.output)?;
                Some(fill)
            }
            Self::Clmm => {
                let mut fill = ix.fill(2, (3, 5), (6, 4), true)?;
                fill.a_to_b = token_zero_first(fill.input, fill.output)?;
                Some(fill)
            }
            Self::LaunchLab { buy } => {
                let (input, output, input_mint, output_mint) = if buy {
                    ((6, 8), (7, 5), 10, 9)
                } else {
                    ((5, 7), (8, 6), 9, 10)
                };
                let fill = ix.fill(4, input, output, !buy)?;
                (ix.key(input_mint) == Some(fill.input) && ix.key(output_mint) == Some(fill.output))
                    .then_some(fill)
            }
            Self::ClmmRoute => None,
        }
    }
}

fn token_zero_first(input: &str, output: &str) -> Option<bool> {
    let bytes = |mint: &str| {
        let mut key = [0u8; 32];
        (bs58::decode(mint).onto(&mut key).ok()? == key.len()).then_some(key)
    };
    Some(bytes(input)? < bytes(output)?)
}

// CLMM's router calls its swap implementation in-process, so a hop has two
// SPL transfer CPIs but no nested CLMM instruction. Tick arrays can appear
// between hop account groups. Match each ordered transfer pair to its group.
fn clmm_route<'a>(ix: &Invocation<'a>) -> Option<Vec<Fill<'a>>> {
    let mut fills = Vec::new();
    let mut next_account = 6;
    let mut source = 1;
    let mut input_mint = ix.key(2)?;
    if !ix.movements.len().is_multiple_of(2) {
        return None;
    }
    for transfers in ix.movements.chunks_exact(2) {
        let (group, fill) =
            (next_account..ix.accounts.len().saturating_sub(6)).find_map(|group| {
                let (input, amount_in) = ix.amount(&transfers[0], (source, group + 3))?;
                let (output, amount_out) = ix.amount(&transfers[1], (group + 4, group + 2))?;
                if input != input_mint || ix.key(group + 5) != Some(output) || input == output {
                    return None;
                }
                let fill = Fill {
                    pool: ix.key(group + 1)?,
                    input,
                    output,
                    amount_in,
                    amount_out,
                    a_to_b: token_zero_first(input, output)?,
                };
                Some((group, fill))
            })?;
        next_account = group + 7;
        source = group + 2;
        input_mint = fill.output;
        fills.push(fill);
    }
    Some(fills)
}

pub(super) fn decode_raydium(signature: &str, tx: &RpcTransaction) -> TxDecodeOutput {
    let mut output = TxDecodeOutput::default();
    let Some(context) = SwapTransaction::new(tx, Protocol::Raydium) else {
        return output;
    };
    for scope in context.instructions(Protocol::Raydium) {
        let Ok(data) = bs58::decode(&scope.instruction.data).into_vec() else {
            continue;
        };
        let accounts = &scope.instruction.accounts;
        let Some((swap, variant)) = Swap::decode(scope.program.program_id, &data, accounts.len())
        else {
            if !data.is_empty() && !is_known_non_swap(scope.program.program_id, &data) {
                output.unknown_variants.push(unknown_discriminator_record(
                    signature,
                    &scope.path(),
                    &data,
                    tx.slot,
                    context.block_time,
                ));
            }
            continue;
        };
        let movements: Vec<_> = scope
            .movements(&context.keys)
            .filter(|movement| movement.is_transfer)
            .collect();
        let invocation = Invocation {
            accounts,
            keys: &context.keys,
            mints: &context.mints,
            movements: &movements,
        };
        let Some(trader) = invocation.key(swap.trader()) else {
            continue;
        };
        let path = scope.path();
        let mut record = |ordinal, fill: Fill<'_>| {
            let (token_x, token_y) = if fill.a_to_b {
                (fill.input, fill.output)
            } else {
                (fill.output, fill.input)
            };
            output.swaps.push(DecodedSwapEvent {
                venue: scope.program.id.into(),
                signature: signature.into(),
                instruction_path: path.clone(),
                event_ordinal: ordinal,
                slot: tx.slot,
                block_time: context.block_time,
                pool_pubkey: fill.pool.into(),
                trader_wallet: trader.into(),
                variant: variant.into(),
                swap_for_y: fill.a_to_b,
                token_x_mint: token_x.into(),
                token_y_mint: token_y.into(),
                mint_in: fill.input.into(),
                mint_out: fill.output.into(),
                raw_amount_in: fill.amount_in,
                raw_amount_out: fill.amount_out,
                fee_raw: 0,
                protocol_fee_raw: 0,
                fee_bps: 0,
            });
        };
        if matches!(swap, Swap::ClmmRoute) {
            if let Some(fills) = clmm_route(&invocation) {
                for (ordinal, fill) in fills.into_iter().enumerate() {
                    record(ordinal as u32, fill);
                }
            }
        } else if let Some(fill) = swap.fill(&invocation) {
            record(0, fill);
        }
    }
    output
}
