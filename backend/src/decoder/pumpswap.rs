use super::swap_context::{Fill, Invocation};
use crate::venues::PUMPSWAP;

// Discriminators and account order are from pump-fun/pump-public-docs `idl/pump_amm.json`.
const BUY: [u8; 8] = [102, 6, 61, 18, 1, 218, 235, 234];
const BUY_EXACT_QUOTE_IN: [u8; 8] = [198, 46, 21, 82, 180, 217, 232, 112];
const BUY_V2: [u8; 8] = [184, 23, 238, 97, 103, 197, 211, 61];
const BUY_EXACT_QUOTE_IN_V2: [u8; 8] = [194, 171, 28, 70, 104, 77, 91, 47];
const SELL: [u8; 8] = [51, 230, 133, 164, 1, 127, 131, 173];
const SELL_V2: [u8; 8] = [93, 246, 130, 60, 231, 233, 64, 178];

#[derive(Clone, Copy)]
enum Swap {
    Buy,
    BuyExactQuoteIn,
    BuyV2,
    BuyExactQuoteInV2,
    Sell,
    SellV2,
}

impl Swap {
    fn decode(program_id: &str, data: &[u8]) -> Option<Self> {
        if program_id != PUMPSWAP {
            return None;
        }
        let swap = match <[u8; 8]>::try_from(data.get(..8)?).ok()? {
            BUY => Self::Buy,
            BUY_EXACT_QUOTE_IN => Self::BuyExactQuoteIn,
            BUY_V2 => Self::BuyV2,
            BUY_EXACT_QUOTE_IN_V2 => Self::BuyExactQuoteInV2,
            SELL => Self::Sell,
            SELL_V2 => Self::SellV2,
            _ => return None,
        };
        let valid_len = match swap {
            Self::Buy | Self::BuyExactQuoteIn => (24..=26).contains(&data.len()),
            Self::BuyV2 | Self::BuyExactQuoteInV2 | Self::Sell | Self::SellV2 => data.len() == 24,
        };
        valid_len.then_some(swap)
    }

    fn fill<'a>(self, ix: &Invocation<'a>) -> Option<Fill<'a>> {
        // The first nine accounts are fixed by the official IDL for buy and sell.
        // base_mint and quote_mint checks reject malformed or unrelated account layouts.
        let base = ix.key(3)?;
        let quote = ix.key(4)?;
        let (fill, a_to_b) = match self {
            Self::Buy | Self::BuyExactQuoteIn | Self::BuyV2 | Self::BuyExactQuoteInV2 => {
                (ix.fill(0, (6, 8), (7, 5), false)?, false)
            }
            Self::Sell | Self::SellV2 => (ix.fill(0, (5, 7), (8, 6), true)?, true),
        };
        let mints_match = if a_to_b {
            fill.input == base && fill.output == quote
        } else {
            fill.input == quote && fill.output == base
        };
        mints_match.then_some(fill)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::BuyExactQuoteIn => "buy_exact_quote_in",
            Self::BuyV2 => "buy_v2",
            Self::BuyExactQuoteInV2 => "buy_exact_quote_in_v2",
            Self::Sell => "sell",
            Self::SellV2 => "sell_v2",
        }
    }
}

pub(super) fn decode_fill<'a>(
    program: &str,
    data: &[u8],
    ix: &Invocation<'a>,
) -> Option<(Fill<'a>, usize, &'static str)> {
    let kind = Swap::decode(program, data)?;
    Some((kind.fill(ix)?, 1, kind.label()))
}
