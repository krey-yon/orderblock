use super::dlmm::{DecodedLbPair, DecodedSwapEvent, RpcTransaction};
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

pub(super) fn decode_raydium_swaps(signature: &str, tx: &RpcTransaction) -> Vec<DecodedSwapEvent> {
    let Some(context) = SwapTransaction::new(tx, Protocol::Raydium) else {
        return Vec::new();
    };
    let mut swaps = Vec::new();
    for scope in context.instructions(Protocol::Raydium) {
        let Ok(data) = bs58::decode(&scope.instruction.data).into_vec() else {
            continue;
        };
        let accounts = &scope.instruction.accounts;
        let Some((swap, variant)) = Swap::decode(scope.program.program_id, &data, accounts.len())
        else {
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
            swaps.push(DecodedSwapEvent {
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
    swaps
}
