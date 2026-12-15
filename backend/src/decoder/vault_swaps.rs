// Account positions verified against finalized transactions in the replay tests.
// Count only actual token transfers between this invocation's user and vaults.
use super::dlmm::{DecodedSwapEvent, RpcTransaction};
use super::swap_context::{Fill, Invocation, SwapTransaction, amount_at};
use crate::venues::Protocol;

const LIQUIDITY: &str = "jupeiUmn818Jg1ekPURTpr4mFo29p46vygyykFJ3wZC";

fn decode_fill<'a>(
    protocol: Protocol,
    data: &[u8],
    ix: &Invocation<'a>,
) -> Option<(Fill<'a>, usize, &'static str)> {
    let count = ix.accounts.len();
    match protocol {
        Protocol::Hadron if count >= 18 && data.len() == 26 && data[0] == 3 && data[1] <= 1 => {
            let fill = ix.fill(2, (8, 9), (10, 11), data[1] == 0)?;
            (fill.amount_in == amount_at(data, 2)?).then_some((fill, 7, "swap_exact_in"))
        }
        Protocol::Zerofi if count == 15 && data.len() == 18 && data[0] == 0x15 => {
            let mut fill = ix.fill(0, (6, 3), (5, 7), true)?;
            let (a, b) = (ix.key(10)?, ix.key(12)?);
            fill.a_to_b = fill.input == a && fill.output == b;
            ((fill.a_to_b || (fill.input == b && fill.output == a))
                && fill.amount_in == amount_at(data, 1)?)
            .then_some((fill, 8, "swap"))
        }
        // HumidiFi obfuscates instruction data. Require the observed swap wire
        // size, both mint accounts and reciprocal, direct vault transfers.
        Protocol::Humidifi if count == 20 && data.len() == 137 && ix.movements.len() == 2 => {
            let fill = ix
                .fill(1, (4, 2), (3, 5), true)
                .or_else(|| ix.fill(1, (5, 3), (2, 4), false))?;
            let (a, b) = (ix.key(10)?, ix.key(11)?);
            let expected = if fill.a_to_b { (a, b) } else { (b, a) };
            ((fill.input, fill.output) == expected).then_some((fill, 0, "swap"))
        }
        Protocol::Juplend
            if count >= 24
                && data.len() == 25
                && ix.key(20)? == LIQUIDITY
                && data[..8] == [0x8d, 0xac, 0x0a, 0xd0, 0x45, 0x09, 0x38, 0x9a] =>
        {
            let fill = match data[8] {
                1 => ix.fill(1, (2, 13), (14, 3), true)?,
                0 => ix.fill(1, (3, 14), (13, 2), false)?,
                _ => return None,
            };
            let (a, b) = (ix.key(7)?, ix.key(8)?);
            let expected = if fill.a_to_b { (a, b) } else { (b, a) };
            ((fill.input, fill.output) == expected && fill.amount_in == amount_at(data, 9)?)
                .then_some((fill, 0, "swap_in"))
        }
        _ => None,
    }
}

pub(super) fn decode(signature: &str, tx: &RpcTransaction) -> Vec<DecodedSwapEvent> {
    let mut out = Vec::new();
    // Share loaded addresses, mint lookups and one traversal across all new DEXes.
    let accepts = |p: &crate::venues::TradingProgram| {
        !matches!(
            p.protocol,
            Protocol::Orca | Protocol::Raydium | Protocol::Meteora
        )
    };
    let Some(context) = SwapTransaction::matching(tx, accepts) else {
        return out;
    };
    for scope in context.matching_instructions(accepts) {
        let protocol = scope.program.protocol;
        let Ok(data) = bs58::decode(&scope.instruction.data).into_vec() else {
            continue;
        };
        let mut moves: Vec<_> = scope
            .movements(&context.keys)
            .filter(|m| m.is_transfer)
            .collect();
        if protocol == Protocol::Juplend {
            if moves.len() != 1 {
                continue;
            }
            moves.extend(scope.liquidity_transfers(&context.keys, LIQUIDITY));
        }
        let ix = Invocation {
            accounts: &scope.instruction.accounts,
            keys: &context.keys,
            mints: &context.mints,
            movements: &moves,
        };
        let decoded = match protocol {
            Protocol::PumpSwap => {
                super::pumpswap::decode_fill(scope.program.program_id, &data, &ix)
            }
            Protocol::Manifest | Protocol::Fluxbeam | Protocol::Dexlab => {
                super::classic::decode_fill(scope.program, &data, &ix)
            }
            Protocol::Saros if scope.program.id == "saros_amm" => {
                super::classic::decode_fill(scope.program, &data, &ix)
            }
            Protocol::Byreal | Protocol::Pancakeswap | Protocol::Saros | Protocol::Defituna => {
                super::concentrated::decode_fill(scope.program.program_id, &data, &ix)
            }
            Protocol::Metadao | Protocol::Omnipair => {
                super::amm::decode_invocation(protocol, scope.instruction, &data, &ix)
                    .map(|d| (d.fill, d.trader_index, d.variant))
            }
            _ => decode_fill(protocol, &data, &ix),
        };
        let Some((f, trader, variant)) = decoded else {
            continue;
        };
        let Some(wallet) = ix.key(trader) else {
            continue;
        };
        let (x, y) = if f.a_to_b {
            (f.input, f.output)
        } else {
            (f.output, f.input)
        };
        out.push(DecodedSwapEvent {
            venue: scope.program.id.into(),
            signature: signature.into(),
            instruction_path: scope.path(),
            event_ordinal: 0,
            slot: tx.slot,
            block_time: context.block_time,
            pool_pubkey: f.pool.into(),
            trader_wallet: wallet.into(),
            variant: variant.into(),
            swap_for_y: f.a_to_b,
            token_x_mint: x.into(),
            token_y_mint: y.into(),
            mint_in: f.input.into(),
            mint_out: f.output.into(),
            raw_amount_in: f.amount_in,
            raw_amount_out: f.amount_out,
            fee_raw: 0,
            protocol_fee_raw: 0,
            fee_bps: 0,
        });
    }
    out
}
