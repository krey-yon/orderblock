use super::dlmm::{DecodedSwapEvent, RpcTransaction};
use super::swap_context::{Fill, Invocation, SwapTransaction, amount_at};
use crate::venues::{self, Protocol, TradingProgram};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::collections::HashMap;

const SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
const SWAP_V2: [u8; 8] = [43, 4, 237, 11, 26, 201, 30, 98];
const TWO_HOP_SWAP: [u8; 8] = [195, 96, 237, 108, 68, 162, 219, 230];
const TWO_HOP_SWAP_V2: [u8; 8] = [186, 143, 209, 29, 254, 2, 194, 117];
const TRADED: [u8; 8] = [225, 202, 73, 175, 147, 43, 160, 150];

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

pub(super) fn decode_orca_swaps(signature: &str, tx: &RpcTransaction) -> Vec<DecodedSwapEvent> {
    let Some(context) = SwapTransaction::new(tx, Protocol::Orca) else {
        return Vec::new();
    };
    let fees = whirlpool_fees(context.meta.log_messages.as_deref().unwrap_or_default());
    let mut swaps = Vec::new();
    for scope in context.instructions(Protocol::Orca) {
        let program = scope.program;
        let Ok(data) = bs58::decode(&scope.instruction.data).into_vec() else {
            continue;
        };
        let Some(variant) = SwapVariant::decode(program, &data) else {
            continue;
        };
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
            swaps.push(DecodedSwapEvent {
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
    }
    swaps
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
