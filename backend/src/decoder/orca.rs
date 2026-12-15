use super::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DecodedSwapEvent, RpcTransaction, TxDecodeOutput,
    unknown_discriminator_record,
};
use super::swap_context::{Fill, Invocation, SwapTransaction, amount_at};
use crate::venues::{self, Protocol, TradingProgram};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::HashMap;

const SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
const SWAP_V2: [u8; 8] = [43, 4, 237, 11, 26, 201, 30, 98];
const TWO_HOP_SWAP: [u8; 8] = [195, 96, 237, 108, 68, 162, 219, 230];
const TWO_HOP_SWAP_V2: [u8; 8] = [186, 143, 209, 29, 254, 2, 194, 117];
const TRADED: [u8; 8] = [225, 202, 73, 175, 147, 43, 160, 150];

const LEGACY_NON_SWAP_OPCODES: &[u8] = &[0, 2, 3, 4, 5];
// Verified against the Wavebreak program IDL: 64 one-byte instruction
// discriminators 0x00..=0x3f, where 0x08..=0x0b are the four token swap variants.
const WAVEBREAK_NON_SWAP_OPCODES: &[u8] = &[
    0, 1, 2, 3, 4, 5, 6, 7, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29,
    30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53,
    54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
];

// Verified against orca-so/whirlpools programs/whirlpool/src/lib.rs.
const WHIRLPOOL_NON_SWAP_DISCS: &[[u8; 8]] = &[
    [208, 127, 21, 1, 194, 190, 196, 70],     // initialize_config
    [95, 180, 10, 172, 84, 174, 232, 40],     // initialize_pool
    [11, 188, 193, 214, 141, 91, 149, 184],   // initialize_tick_array
    [41, 33, 165, 200, 120, 231, 142, 50],    // initialize_dynamic_tick_array
    [183, 74, 156, 160, 112, 2, 42, 30],      // initialize_fee_tier
    [95, 135, 192, 196, 242, 129, 230, 68],   // initialize_reward
    [13, 197, 86, 168, 109, 176, 27, 244],    // set_reward_emissions
    [135, 128, 47, 77, 15, 152, 240, 49],     // open_position
    [242, 29, 134, 48, 58, 110, 14, 60],      // open_position_with_metadata
    [46, 156, 243, 118, 13, 205, 251, 178],   // increase_liquidity
    [160, 38, 208, 111, 104, 91, 44, 1],      // decrease_liquidity
    [154, 230, 250, 13, 236, 209, 75, 223],   // update_fees_and_rewards
    [164, 152, 207, 99, 30, 186, 19, 182],    // collect_fees
    [70, 5, 132, 87, 86, 235, 177, 34],       // collect_reward
    [22, 67, 23, 98, 150, 178, 70, 220],      // collect_protocol_fees
    [123, 134, 81, 0, 49, 68, 98, 98],        // close_position
    [118, 215, 214, 157, 182, 229, 208, 228], // set_default_fee_rate
    [107, 205, 249, 226, 151, 35, 86, 0],     // set_default_protocol_fee_rate
    [53, 243, 137, 65, 8, 140, 158, 6],       // set_fee_rate
    [95, 7, 4, 50, 154, 79, 156, 131],        // set_protocol_fee_rate
    [31, 1, 50, 87, 237, 101, 97, 132],       // set_fee_authority
    [34, 150, 93, 244, 139, 225, 233, 67],    // set_collect_protocol_fees_authority
    [34, 39, 183, 252, 83, 28, 85, 127],      // set_reward_authority
    [240, 154, 201, 198, 148, 93, 56, 25],    // set_reward_authority_by_super_authority
    [207, 5, 200, 209, 122, 56, 82, 183],     // set_reward_emissions_super_authority
    [117, 45, 241, 149, 24, 18, 194, 65],     // initialize_position_bundle
    [93, 124, 16, 179, 249, 131, 115, 245],   // initialize_position_bundle_with_metadata
    [100, 25, 99, 2, 217, 239, 124, 173],     // delete_position_bundle
    [169, 113, 126, 171, 213, 172, 212, 49],  // open_bundled_position
    [41, 36, 216, 245, 27, 85, 103, 67],      // close_bundled_position
    [212, 47, 95, 92, 114, 102, 131, 250],    // open_position_with_token_extensions
    [1, 182, 135, 59, 155, 25, 99, 223],      // close_position_with_token_extensions
    [227, 62, 2, 252, 247, 10, 171, 185],     // lock_position
    [164, 123, 180, 141, 194, 100, 160, 175], // reset_position_range
    [179, 121, 229, 46, 67, 138, 194, 138],   // transfer_locked_position
    [77, 99, 208, 200, 141, 123, 117, 48],    // initialize_adaptive_fee_tier
    [229, 66, 84, 251, 164, 134, 183, 7],     // set_default_base_fee_rate
    [193, 234, 231, 147, 138, 57, 3, 122],    // set_delegated_fee_authority
    [125, 43, 127, 235, 149, 26, 106, 236],   // set_initialize_pool_authority
    [132, 185, 66, 148, 83, 88, 134, 198],    // set_preset_adaptive_fee_constants
    [143, 94, 96, 76, 172, 124, 119, 199],    // initialize_pool_with_adaptive_fee
    [121, 121, 54, 114, 131, 230, 162, 104],  // set_fee_rate_by_delegated_fee_authority
    [133, 158, 212, 189, 237, 12, 73, 39],    // set_adaptive_fee_constants
    [71, 173, 228, 18, 67, 247, 210, 57],     // set_config_feature_flag
    [207, 117, 95, 191, 229, 180, 226, 15],   // collect_fees_v2
    [103, 128, 222, 134, 114, 200, 22, 200],  // collect_protocol_fees_v2
    [177, 107, 37, 180, 160, 19, 49, 209],    // collect_reward_v2
    [58, 127, 188, 62, 79, 82, 196, 96],      // decrease_liquidity_v2
    [133, 29, 89, 223, 69, 238, 176, 10],     // increase_liquidity_v2
    [239, 251, 9, 124, 210, 198, 53, 43],     // increase_liquidity_by_token_amounts_v2
    [207, 45, 87, 242, 27, 63, 204, 67],      // initialize_pool_v2
    [91, 1, 77, 50, 235, 229, 133, 49],       // initialize_reward_v2
    [114, 228, 72, 32, 193, 48, 160, 102],    // set_reward_emissions_v2
    [191, 169, 224, 11, 131, 19, 158, 253],   // reposition_liquidity_v2
    [55, 9, 53, 9, 114, 57, 209, 52],         // initialize_config_extension
    [44, 94, 241, 116, 24, 188, 60, 143],     // set_config_extension_authority
    [207, 202, 4, 32, 205, 79, 13, 178],      // set_token_badge_authority
    [253, 77, 205, 95, 27, 224, 89, 223],     // initialize_token_badge
    [53, 146, 68, 8, 18, 117, 17, 185],       // delete_token_badge
    [224, 88, 65, 33, 138, 147, 246, 137],    // set_token_badge_attribute
    [223, 253, 121, 121, 60, 193, 129, 31],   // idl_include
];

pub(crate) fn is_known_non_swap(program_id: &str, raw: &[u8]) -> bool {
    if raw.len() >= 8 && raw[0..8] == ANCHOR_EVENT_CPI_TAG {
        return true;
    }
    match program_id {
        venues::ORCA_SWAP_V1 | venues::ORCA_SWAP_V2 => raw
            .first()
            .is_some_and(|opcode| LEGACY_NON_SWAP_OPCODES.contains(opcode)),
        venues::WAVEBREAK => raw
            .first()
            .is_some_and(|opcode| WAVEBREAK_NON_SWAP_OPCODES.contains(opcode)),
        venues::WHIRLPOOL | venues::WHIRLPOOL_IMMUTABLE => {
            raw.len() >= 8
                && <[u8; 8]>::try_from(&raw[0..8])
                    .is_ok_and(|disc| WHIRLPOOL_NON_SWAP_DISCS.contains(&disc))
        }
        _ => false,
    }
}

impl<'a> Invocation<'a> {
    fn whirlpool_fill(
        &self,
        pool: usize,
        a: (usize, usize),
        b: (usize, usize),
        a_to_b: bool,
    ) -> Option<Fill<'a>> {
        let (input, output) = if a_to_b { (a, b) } else { (b, a) };
        self.fill(pool, input, (output.1, output.0), a_to_b)
    }

    fn swaps(
        &self,
        program: &TradingProgram,
        variant: SwapVariant,
    ) -> Option<[Option<Fill<'a>>; 2]> {
        let fills = match variant {
            SwapVariant::Single { v2: false, a_to_b } => {
                [self.whirlpool_fill(2, (3, 4), (5, 6), a_to_b), None]
            }
            SwapVariant::Single { v2: true, a_to_b } => {
                [self.whirlpool_fill(4, (7, 8), (9, 10), a_to_b), None]
            }
            SwapVariant::TwoHop {
                v2: false,
                first,
                second,
            } => [
                Some(self.whirlpool_fill(2, (4, 5), (6, 7), first)?),
                Some(self.whirlpool_fill(3, (8, 9), (10, 11), second)?),
            ],
            SwapVariant::TwoHop {
                v2: true,
                first,
                second,
            } => [
                Some(self.fill(0, (8, 9), (10, 11), first)?),
                Some(self.fill(1, (10, 11), (12, 13), second)?),
            ],
            SwapVariant::Legacy => [self.fill(0, (3, 4), (5, 6), true), None],
            SwapVariant::Wavebreak { buy, .. } => [
                if buy {
                    self.fill(1, (6, 5), (2, 3), false)
                } else {
                    self.fill(1, (3, 2), (5, 6), true)
                },
                None,
            ],
        };
        if program.program_id == venues::WAVEBREAK
            && let Some(fill) = &fills[0]
        {
            let (base, quote) = if fill.a_to_b {
                (fill.input, fill.output)
            } else {
                (fill.output, fill.input)
            };
            if self.key(2) != Some(base) || self.key(4) != Some(quote) {
                return None;
            }
        }
        Some(fills)
    }
}

#[derive(Clone, Copy)]
enum SwapVariant {
    Single { v2: bool, a_to_b: bool },
    TwoHop { v2: bool, first: bool, second: bool },
    Legacy,
    Wavebreak { buy: bool, exact_in: bool },
}

impl SwapVariant {
    fn decode(program: &TradingProgram, data: &[u8]) -> Option<Self> {
        match program.program_id {
            venues::ORCA_SWAP_V1 | venues::ORCA_SWAP_V2 => {
                (data.len() == 17 && data[0] == 1).then_some(Self::Legacy)
            }
            venues::WAVEBREAK => match data.first()? {
                8..=11 => Some(Self::Wavebreak {
                    buy: data[0] < 10,
                    exact_in: data[0].is_multiple_of(2),
                }),
                _ => None,
            },
            venues::WHIRLPOOL | venues::WHIRLPOOL_IMMUTABLE => {
                let discriminator: [u8; 8] = data.get(..8)?.try_into().ok()?;
                match discriminator {
                    SWAP | SWAP_V2 => Some(Self::Single {
                        v2: discriminator == SWAP_V2,
                        a_to_b: *data.get(41)? != 0,
                    }),
                    TWO_HOP_SWAP | TWO_HOP_SWAP_V2 => Some(Self::TwoHop {
                        v2: discriminator == TWO_HOP_SWAP_V2,
                        first: *data.get(25)? != 0,
                        second: *data.get(26)? != 0,
                    }),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Single { v2: false, .. } | Self::Legacy => "swap",
            Self::Single { v2: true, .. } => "swap_v2",
            Self::TwoHop { v2: false, .. } => "two_hop_swap",
            Self::TwoHop { v2: true, .. } => "two_hop_swap_v2",
            Self::Wavebreak {
                buy: true,
                exact_in: true,
            } => "token_buy_exact_in",
            Self::Wavebreak {
                buy: true,
                exact_in: false,
            } => "token_buy_exact_out",
            Self::Wavebreak {
                buy: false,
                exact_in: true,
            } => "token_sell_exact_in",
            Self::Wavebreak {
                buy: false,
                exact_in: false,
            } => "token_sell_exact_out",
        }
    }

    fn trader(self) -> usize {
        match self {
            Self::Single { v2: true, .. } => 3,
            Self::TwoHop { v2: true, .. } => 14,
            Self::Single { .. } | Self::TwoHop { .. } => 1,
            Self::Legacy => 2,
            Self::Wavebreak { .. } => 0,
        }
    }
}

type FeeKey = (String, u64, u64);
type FeeAmounts = (u64, u64);

fn whirlpool_fees(logs: &[String]) -> HashMap<FeeKey, FeeAmounts> {
    let mut stack: Vec<&str> = Vec::new();
    let mut fees = HashMap::new();
    for line in logs {
        if let Some((program, rest)) = line
            .strip_prefix("Program ")
            .and_then(|line| line.split_once(' '))
        {
            if rest.starts_with("invoke [") {
                stack.push(program);
            } else if (rest == "success" || rest.starts_with("failed:"))
                && stack.pop() != Some(program)
            {
                return HashMap::new();
            }
        }
        if !matches!(
            stack.last().copied(),
            Some(venues::WHIRLPOOL | venues::WHIRLPOOL_IMMUTABLE)
        ) {
            continue;
        }
        let Some(data) = line
            .strip_prefix("Program data: ")
            .and_then(|data| STANDARD.decode(data).ok())
        else {
            continue;
        };
        if !data.starts_with(&TRADED) || data.len() != 121 {
            continue;
        }
        let pool = bs58::encode(&data[8..40]).into_string();
        let input = amount_at(&data, 73).unwrap();
        let output = amount_at(&data, 81).unwrap();
        let observed = (
            amount_at(&data, 105).unwrap(),
            amount_at(&data, 113).unwrap(),
        );
        fees.entry((pool, input, output))
            .and_modify(|prior| {
                if *prior != observed {
                    *prior = (0, 0);
                }
            })
            .or_insert(observed);
    }
    fees
}

pub(super) fn decode_orca(signature: &str, tx: &RpcTransaction) -> TxDecodeOutput {
    let mut output = TxDecodeOutput::default();
    let Some(context) = SwapTransaction::new(tx, Protocol::Orca) else {
        return output;
    };
    let fees = whirlpool_fees(context.meta.log_messages.as_deref().unwrap_or_default());
    for scope in context.instructions(Protocol::Orca) {
        let program = scope.program;
        let Ok(data) = bs58::decode(&scope.instruction.data).into_vec() else {
            continue;
        };
        if let Some(variant) = SwapVariant::decode(program, &data) {
            let movements: Vec<_> = scope.movements(&context.keys).collect();
            let invocation = Invocation {
                accounts: &scope.instruction.accounts,
                keys: &context.keys,
                mints: &context.mints,
                movements: &movements,
            };
            let Some(fills) = invocation.swaps(program, variant) else {
                continue;
            };
            let path = scope.path();
            for (ordinal, fill) in fills.into_iter().enumerate() {
                let Some(fill) = fill else { continue };
                let (token_x, token_y) = if fill.a_to_b {
                    (fill.input, fill.output)
                } else {
                    (fill.output, fill.input)
                };
                let (lp_fee, protocol_fee) = fees
                    .get(&(fill.pool.to_owned(), fill.amount_in, fill.amount_out))
                    .copied()
                    .unwrap_or_default();
                let fee = lp_fee.saturating_add(protocol_fee);
                output.swaps.push(DecodedSwapEvent {
                    venue: program.id.into(),
                    signature: signature.into(),
                    instruction_path: path.clone(),
                    event_ordinal: ordinal as u32,
                    slot: tx.slot,
                    block_time: context.block_time,
                    pool_pubkey: fill.pool.into(),
                    trader_wallet: invocation.key(variant.trader()).unwrap_or_default().into(),
                    variant: variant.label().into(),
                    swap_for_y: fill.a_to_b,
                    token_x_mint: token_x.into(),
                    token_y_mint: token_y.into(),
                    mint_in: fill.input.into(),
                    mint_out: fill.output.into(),
                    raw_amount_in: fill.amount_in,
                    raw_amount_out: fill.amount_out,
                    fee_raw: fee,
                    protocol_fee_raw: protocol_fee,
                    fee_bps: u128::from(fee) * 10_000 / u128::from(fill.amount_in),
                });
            }
            continue;
        }
        if !data.is_empty() && !is_known_non_swap(program.program_id, &data) {
            output.unknown_variants.push(unknown_discriminator_record(
                signature,
                &scope.path(),
                &data,
                tx.slot,
                context.block_time,
            ));
        }
    }
    output
}

pub(crate) const WHIRLPOOL_ACCOUNT_DISCRIMINATOR: [u8; 8] = [63, 149, 209, 12, 225, 128, 99, 9];

pub(crate) fn decode_pool(
    owner: &str,
    data: &[u8],
) -> Option<(&'static str, super::dlmm::DecodedLbPair)> {
    let program = venues::trading_program(owner)?;
    let key = |offset| {
        data.get(offset..offset + 32)
            .map(|bytes| bs58::encode(bytes).into_string())
    };
    let (token_a, token_b, vault_a, vault_b) = match owner {
        venues::WHIRLPOOL | venues::WHIRLPOOL_IMMUTABLE
            if data.starts_with(&WHIRLPOOL_ACCOUNT_DISCRIMINATOR) =>
        {
            (101, 181, 133, 213)
        }
        venues::ORCA_SWAP_V1 | venues::ORCA_SWAP_V2
            if data.len() == 324 && data.starts_with(&[1, 1]) =>
        {
            (131, 163, 35, 67)
        }
        _ => return None,
    };
    Some((
        program.id,
        super::dlmm::DecodedLbPair {
            token_x_mint: key(token_a)?,
            token_y_mint: key(token_b)?,
            reserve_x: key(vault_a)?,
            reserve_y: key(vault_b)?,
            bin_step: 0,
            active_id: 0,
            pair_type: 0,
            token_x_program_flag: 0,
            token_y_program_flag: 0,
        },
    ))
}
