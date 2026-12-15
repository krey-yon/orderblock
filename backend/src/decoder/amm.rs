use super::dlmm::RpcCompiledInstruction;
use super::swap_context::{Fill, Invocation};
use crate::venues::Protocol;

const METADAO_SPOT_SWAP: [u8; 8] = [167, 97, 12, 231, 237, 78, 166, 251];
const OMNIPAIR_SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];

pub(super) struct DecodedFill<'a> {
    pub(super) fill: Fill<'a>,
    pub(super) trader_index: usize,
    pub(super) variant: &'static str,
}

pub(super) fn decode_invocation<'a>(
    protocol: Protocol,
    instruction: &RpcCompiledInstruction,
    data: &[u8],
    invocation: &Invocation<'a>,
) -> Option<DecodedFill<'a>> {
    match protocol {
        Protocol::Metadao => decode_metadao(instruction, data, invocation),
        Protocol::Omnipair => decode_omnipair(instruction, data, invocation),
        _ => None,
    }
}

fn decode_metadao<'a>(
    instruction: &RpcCompiledInstruction,
    data: &[u8],
    invocation: &Invocation<'a>,
) -> Option<DecodedFill<'a>> {
    // Official Futarchy `spot_swap`: 8-byte Anchor discriminator, u64 input,
    // u8 swap type (0=buy, 1=sell), u64 minimum output. Its fixed account list
    // is DAO, user A/B accounts, vault A/B accounts, signer, token program,
    // event authority, and program.
    if data.len() != 25 || data.get(..8)? != METADAO_SPOT_SWAP || instruction.accounts.len() != 9 {
        return None;
    }
    let amount_in = super::swap_context::amount_at(data, 8)?;
    let swap_type = *data.get(16)?;
    let min_amount_out = super::swap_context::amount_at(data, 17)?;
    if amount_in == 0 || swap_type > 1 {
        return None;
    }
    let fill = if swap_type == 1 {
        invocation.fill(0, (1, 3), (4, 2), true)?
    } else {
        invocation.fill(0, (2, 4), (3, 1), false)?
    };
    if fill.amount_in != amount_in || fill.amount_out < min_amount_out {
        return None;
    }
    Some(DecodedFill {
        fill,
        trader_index: 5,
        variant: "spot_swap",
    })
}

fn decode_omnipair<'a>(
    instruction: &RpcCompiledInstruction,
    data: &[u8],
    invocation: &Invocation<'a>,
) -> Option<DecodedFill<'a>> {
    // The published Omnipair IDL's `swap` instruction has a fixed 14-account
    // layout. These indexes are corroborated by finalized Jupiter-routed swaps:
    // pair=0, trader=9, user token A/B=5/6, vault A/B=3/4, mint A/B=7/8.
    if data.len() != 24 || data.get(..8)? != OMNIPAIR_SWAP || instruction.accounts.len() != 14 {
        return None;
    }
    let amount_in = super::swap_context::amount_at(data, 8)?;
    let min_amount_out = super::swap_context::amount_at(data, 16)?;
    if amount_in == 0 {
        return None;
    }
    let mint_a = invocation.key(7)?;
    let mint_b = invocation.key(8)?;
    let a_to_b = invocation
        .fill(0, (5, 3), (4, 6), true)
        .filter(|fill| fill.input == mint_a && fill.output == mint_b)
        .filter(|fill| fill.amount_in == amount_in && fill.amount_out >= min_amount_out);
    let fill = if let Some(fill) = a_to_b {
        fill
    } else {
        invocation
            .fill(0, (6, 4), (3, 5), false)
            .filter(|fill| fill.input == mint_b && fill.output == mint_a)
            .filter(|fill| fill.amount_in == amount_in && fill.amount_out >= min_amount_out)?
    };
    Some(DecodedFill {
        fill,
        trader_index: 9,
        variant: "swap",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decoder::dlmm::{
        RpcInnerInstructionGroup, RpcTransaction, RpcTxEnvelope, RpcTxMessage, RpcTxMeta,
        SPL_TOKEN_PROGRAM_ID,
    };
    use crate::decoder::vault_swaps::decode;

    const USER: &str = "DGkV35Ewztwc2fCYPYcbBM2andr1KodsCjCAtaojB7Wi";
    const TOKEN_A: &str = "So11111111111111111111111111111111111111112";
    const TOKEN_B: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";

    fn checked_transfer(
        program_index: usize,
        source: usize,
        mint: usize,
        destination: usize,
        amount: u64,
    ) -> RpcCompiledInstruction {
        let mut data = vec![12];
        data.extend_from_slice(&amount.to_le_bytes());
        data.push(6);
        RpcCompiledInstruction {
            program_id_index: program_index,
            accounts: vec![source, mint, destination],
            data: bs58::encode(data).into_string(),
            stack_height: Some(2),
        }
    }

    fn metadao_tx(is_sell: bool) -> RpcTransaction {
        let dao = "Dao111111111111111111111111111111111111111";
        let user_a = "UserA11111111111111111111111111111111111111";
        let user_b = "UserB11111111111111111111111111111111111111";
        let vault_a = "VaultA1111111111111111111111111111111111111";
        let vault_b = "VaultB1111111111111111111111111111111111111";
        let event_authority = "EventAuthority11111111111111111111111111111";
        let mut data = METADAO_SPOT_SWAP.to_vec();
        data.extend_from_slice(&100_u64.to_le_bytes());
        data.push(u8::from(is_sell));
        data.extend_from_slice(&90_u64.to_le_bytes());
        let accounts = vec![0, 1, 2, 3, 4, 5, 6, 7, 8];
        let program = crate::venues::TRADING_PROGRAMS
            .iter()
            .find(|p| p.id == "metadao")
            .unwrap()
            .program_id;
        let (first, second) = if is_sell {
            (
                checked_transfer(6, 1, 9, 3, 100),
                checked_transfer(6, 4, 10, 2, 95),
            )
        } else {
            (
                checked_transfer(6, 2, 10, 4, 100),
                checked_transfer(6, 3, 9, 1, 95),
            )
        };
        RpcTransaction {
            slot: 42,
            block_time: Some(43),
            transaction: RpcTxEnvelope {
                message: RpcTxMessage {
                    account_keys: vec![
                        dao.into(),
                        user_a.into(),
                        user_b.into(),
                        vault_a.into(),
                        vault_b.into(),
                        USER.into(),
                        SPL_TOKEN_PROGRAM_ID.into(),
                        event_authority.into(),
                        program.into(),
                        TOKEN_A.into(),
                        TOKEN_B.into(),
                    ],
                    instructions: vec![RpcCompiledInstruction {
                        program_id_index: 8,
                        accounts,
                        data: bs58::encode(data).into_string(),
                        stack_height: Some(1),
                    }],
                },
                signatures: vec!["MetaDaoFixture".into()],
            },
            meta: Some(RpcTxMeta {
                err: None,
                inner_instructions: vec![RpcInnerInstructionGroup {
                    index: 0,
                    instructions: vec![first, second],
                }],
                loaded_addresses: None,
                log_messages: None,
                pre_token_balances: vec![],
                post_token_balances: vec![],
            }),
        }
    }

    fn omnipair_tx(a_to_b: bool) -> RpcTransaction {
        let program = crate::venues::TRADING_PROGRAMS
            .iter()
            .find(|p| p.id == "omnipair")
            .unwrap()
            .program_id;
        let mut keys: Vec<String> = (0..14)
            .map(|i| format!("Key{i}1111111111111111111111111111111111111"))
            .collect();
        keys[0] = "Pair11111111111111111111111111111111111111".into();
        keys[3] = "VaultA1111111111111111111111111111111111111".into();
        keys[4] = "VaultB1111111111111111111111111111111111111".into();
        keys[5] = "UserA11111111111111111111111111111111111111".into();
        keys[6] = "UserB11111111111111111111111111111111111111".into();
        keys[7] = TOKEN_A.into();
        keys[8] = TOKEN_B.into();
        keys[9] = USER.into();
        keys.push(program.into());
        keys.push(SPL_TOKEN_PROGRAM_ID.into());
        let mut data = OMNIPAIR_SWAP.to_vec();
        data.extend_from_slice(&100_u64.to_le_bytes());
        data.extend_from_slice(&90_u64.to_le_bytes());
        let (first, second) = if a_to_b {
            (
                checked_transfer(15, 5, 7, 3, 100),
                checked_transfer(15, 4, 8, 6, 95),
            )
        } else {
            (
                checked_transfer(15, 6, 8, 4, 100),
                checked_transfer(15, 3, 7, 5, 95),
            )
        };
        RpcTransaction {
            slot: 52,
            block_time: Some(53),
            transaction: RpcTxEnvelope {
                message: RpcTxMessage {
                    account_keys: keys,
                    instructions: vec![RpcCompiledInstruction {
                        program_id_index: 14,
                        accounts: (0..14).collect(),
                        data: bs58::encode(data).into_string(),
                        stack_height: Some(1),
                    }],
                },
                signatures: vec!["OmnipairFixture".into()],
            },
            meta: Some(RpcTxMeta {
                err: None,
                inner_instructions: vec![RpcInnerInstructionGroup {
                    index: 0,
                    instructions: vec![first, second],
                }],
                loaded_addresses: None,
                log_messages: None,
                pre_token_balances: vec![],
                post_token_balances: vec![],
            }),
        }
    }

    #[test]
    fn decodes_metadao_spot_swap_buy_and_sell_with_scoped_transfers() {
        for (is_sell, expected_in, expected_out, expected_direction) in [
            (false, TOKEN_B, TOKEN_A, false),
            (true, TOKEN_A, TOKEN_B, true),
        ] {
            let decoded = decode("MetaDaoFixture", &metadao_tx(is_sell));
            assert_eq!(decoded.len(), 1);
            let swap = &decoded[0];
            assert_eq!(swap.venue, "metadao");
            assert_eq!(swap.variant, "spot_swap");
            assert_eq!(
                swap.pool_pubkey,
                "Dao111111111111111111111111111111111111111"
            );
            assert_eq!(swap.trader_wallet, USER);
            assert_eq!(swap.mint_in, expected_in);
            assert_eq!(swap.mint_out, expected_out);
            assert_eq!(swap.swap_for_y, expected_direction);
            assert_eq!(swap.raw_amount_in, 100);
            assert_eq!(swap.raw_amount_out, 95);
        }
    }

    #[test]
    fn decodes_omnipair_swap_in_both_directions_and_checks_layout() {
        for (a_to_b, expected_in, expected_out) in
            [(true, TOKEN_A, TOKEN_B), (false, TOKEN_B, TOKEN_A)]
        {
            let decoded = decode("OmnipairFixture", &omnipair_tx(a_to_b));
            assert_eq!(decoded.len(), 1);
            let swap = &decoded[0];
            assert_eq!(swap.venue, "omnipair");
            assert_eq!(swap.variant, "swap");
            assert_eq!(
                swap.pool_pubkey,
                "Pair11111111111111111111111111111111111111"
            );
            assert_eq!(swap.trader_wallet, USER);
            assert_eq!(swap.mint_in, expected_in);
            assert_eq!(swap.mint_out, expected_out);
            assert_eq!(swap.swap_for_y, a_to_b);
            assert_eq!(swap.raw_amount_in, 100);
            assert_eq!(swap.raw_amount_out, 95);
        }

        let mut tx = omnipair_tx(true);
        tx.transaction.message.instructions[0].accounts.pop();
        assert!(decode("OmnipairFixture", &tx).is_empty());
    }

    #[test]
    fn rejects_parameter_mismatches_and_wrong_discriminators() {
        let mut tx = metadao_tx(true);
        let ix = &mut tx.transaction.message.instructions[0];
        let mut data = bs58::decode(&ix.data).into_vec().unwrap();
        data[0] ^= 1;
        ix.data = bs58::encode(data).into_string();
        assert!(decode("MetaDaoFixture", &tx).is_empty());

        let mut tx = omnipair_tx(true);
        let ix = &mut tx.transaction.message.instructions[0];
        let mut data = bs58::decode(&ix.data).into_vec().unwrap();
        data[16..24].copy_from_slice(&96_u64.to_le_bytes());
        ix.data = bs58::encode(data).into_string();
        assert!(decode("OmnipairFixture", &tx).is_empty());

        let mut tx = omnipair_tx(true);
        tx.meta.as_mut().unwrap().inner_instructions[0]
            .instructions
            .truncate(1);
        assert!(decode("OmnipairFixture", &tx).is_empty());
    }
}
