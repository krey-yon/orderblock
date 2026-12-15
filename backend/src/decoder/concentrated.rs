use super::swap_context::{Fill, Invocation};

const BYREAL: &str = "REALQqNEomY6cQGZJUGwywTBD2UmDT32rZcNnfxQ5N2";
const PANCAKESWAP: &str = "HpNfyc2Saw7RKkQd8nEL4khUcuPhQ7WwY1B2qjx8jxFq";
const SAROS_DLMM: &str = "1qbkdrr3z4ryLA7pZykqxvxWPoeifcVKo6ZG9CfkvVE";
const DEFITUNA: &str = "fUSioN9YKKSa3CUC2YUc4tPkHJ5Y6XW1yz8y6F7qWz9";

const SWAP: [u8; 8] = [248, 198, 158, 145, 225, 117, 135, 200];
const SWAP_V2: [u8; 8] = [43, 4, 237, 11, 26, 201, 30, 98];
const BYREAL_SWAP_V3_DYN: [u8; 8] = [229, 46, 213, 132, 105, 40, 40, 228];

#[derive(Clone, Copy)]
enum SwapKind {
    RaydiumStyle(&'static str),
    Saros { for_y: bool, exact_input: bool },
    Fusion { a_to_b: bool },
}

impl SwapKind {
    fn decode(program: &str, data: &[u8], account_count: usize) -> Option<Self> {
        let discriminator: [u8; 8] = data.get(..8)?.try_into().ok()?;
        match program {
            BYREAL if account_count >= 13 && data.len() == 41 => match discriminator {
                SWAP => Some(Self::RaydiumStyle("swap")),
                SWAP_V2 => Some(Self::RaydiumStyle("swap_v2")),
                BYREAL_SWAP_V3_DYN => Some(Self::RaydiumStyle("swap_v3_dyn")),
                _ => None,
            },
            PANCAKESWAP if account_count >= 13 && data.len() == 41 => match discriminator {
                SWAP => Some(Self::RaydiumStyle("swap")),
                SWAP_V2 => Some(Self::RaydiumStyle("swap_v2")),
                _ => None,
            },
            SAROS_DLMM if account_count >= 15 && discriminator == SWAP && data.len() == 26 => {
                let for_y = match data[24] {
                    0 => false,
                    1 => true,
                    _ => return None,
                };
                let exact_input = match data[25] {
                    0 => true,
                    1 => false,
                    _ => return None,
                };
                Some(Self::Saros { for_y, exact_input })
            }
            DEFITUNA if account_count >= 14 && data.len() >= 43 && discriminator == SWAP => {
                // Fusion's swap_v2 argument layout is Whirlpool-compatible. Remaining account
                // slices are serialized after the two direction flags.
                let exact_input = data[40];
                let a_to_b = data[41];
                if exact_input > 1 || a_to_b > 1 {
                    return None;
                }
                let remaining = match data[42] {
                    0 if data.len() == 43 && account_count == 14 => 0,
                    1 if data.len() >= 47 => {
                        let slices = u32::from_le_bytes(data[43..47].try_into().ok()?) as usize;
                        let encoded_len = 47usize.checked_add(slices.checked_mul(2)?)?;
                        if slices == 0 || data.len() != encoded_len {
                            return None;
                        }
                        let mut total_accounts = 0usize;
                        for slice in data[47..].chunks_exact(2) {
                            total_accounts = total_accounts.checked_add(slice[1] as usize)?;
                        }
                        total_accounts
                    }
                    _ => return None,
                };
                if account_count != 14 + remaining {
                    return None;
                }
                Some(Self::Fusion {
                    a_to_b: a_to_b == 1,
                })
            }
            _ => None,
        }
    }

    fn fill<'a>(self, ix: &Invocation<'a>) -> Option<Fill<'a>> {
        match self {
            Self::RaydiumStyle(_) => {
                let mut fill = ix.fill(2, (3, 5), (6, 4), true)?;
                fill.a_to_b = token_zero_first(fill.input, fill.output)?;
                Some(fill)
            }
            Self::Saros { for_y: true, .. } => ix.fill(0, (7, 5), (6, 8), true),
            Self::Saros { for_y: false, .. } => ix.fill(0, (8, 6), (5, 7), false),
            Self::Fusion { a_to_b: true } => ix.fill(4, (7, 9), (10, 8), true),
            Self::Fusion { a_to_b: false } => ix.fill(4, (8, 10), (9, 7), false),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::RaydiumStyle(label) => label,
            Self::Saros {
                exact_input: true, ..
            } => "swap_exact_in",
            Self::Saros {
                exact_input: false, ..
            } => "swap_exact_out",
            Self::Fusion { .. } => "swap",
        }
    }

    fn trader(self) -> usize {
        match self {
            Self::RaydiumStyle(_) => 0,
            Self::Saros { .. } => 9,
            Self::Fusion { .. } => 3,
        }
    }
}

fn token_zero_first(input: &str, output: &str) -> Option<bool> {
    let key = |mint: &str| {
        let mut bytes = [0; 32];
        (bs58::decode(mint).onto(&mut bytes).ok()? == bytes.len()).then_some(bytes)
    };
    Some(key(input)? < key(output)?)
}

pub(super) fn decode_fill<'a>(
    program: &str,
    data: &[u8],
    ix: &Invocation<'a>,
) -> Option<(Fill<'a>, usize, &'static str)> {
    let kind = SwapKind::decode(program, data, ix.accounts.len())?;
    Some((kind.fill(ix)?, kind.trader(), kind.label()))
}

#[cfg(test)]
mod tests {
    use super::super::dlmm::{
        RpcCompiledInstruction, RpcInnerInstructionGroup, RpcTokenBalance, RpcTxEnvelope,
        RpcTxMessage, RpcTxMeta, RpcUiTokenAmount,
    };
    use super::*;
    use crate::decoder::{dlmm::RpcTransaction, vault_swaps::decode};

    fn data(discriminator: [u8; 8], len: usize) -> Vec<u8> {
        let mut data = vec![0; len];
        data[..8].copy_from_slice(&discriminator);
        data
    }

    #[test]
    fn recognizes_only_verified_instruction_shapes() {
        let raydium_style = data(SWAP_V2, 41);
        assert!(matches!(
            SwapKind::decode(BYREAL, &raydium_style, 13),
            Some(SwapKind::RaydiumStyle("swap_v2"))
        ));
        assert!(matches!(
            SwapKind::decode(PANCAKESWAP, &raydium_style, 13),
            Some(SwapKind::RaydiumStyle("swap_v2"))
        ));

        let saros = data(SWAP, 26);
        assert!(matches!(
            SwapKind::decode(SAROS_DLMM, &saros, 15),
            Some(SwapKind::Saros {
                for_y: false,
                exact_input: true
            })
        ));
        assert!(SwapKind::decode(SAROS_DLMM, &data(SWAP, 25), 15).is_none());
        assert!(SwapKind::decode(PANCAKESWAP, &data(SWAP, 40), 13).is_none());
        assert!(SwapKind::decode(BYREAL, &data(SWAP, 41), 12).is_none());

        let mut fusion = data(SWAP, 49);
        fusion[40] = 1;
        fusion[41] = 0;
        fusion[42] = 1;
        fusion[43..47].copy_from_slice(&1u32.to_le_bytes());
        fusion[47] = 5; // Supplemental tick arrays.
        fusion[48] = 2;
        assert!(matches!(
            SwapKind::decode(DEFITUNA, &fusion, 16),
            Some(SwapKind::Fusion { a_to_b: false })
        ));
        assert!(SwapKind::decode(DEFITUNA, &fusion, 14).is_none());
    }

    #[test]
    fn byreal_dynamic_variant_requires_scoped_input_and_output_transfers() {
        let mint_a = bs58::encode([1u8; 32]).into_string();
        let mint_b = bs58::encode([2u8; 32]).into_string();
        let mut keys: Vec<String> = (0..16).map(|i| format!("key-{i}")).collect();
        keys[1] = mint_a.clone();
        keys[2] = mint_b.clone();
        keys[14] = BYREAL.into();
        keys[15] = super::super::dlmm::SPL_TOKEN_PROGRAM_ID.into();
        let transfer = |source, mint, destination, amount: u64| {
            let mut bytes = vec![12];
            bytes.extend_from_slice(&amount.to_le_bytes());
            bytes.push(6);
            RpcCompiledInstruction {
                program_id_index: 15,
                accounts: vec![source, mint, destination],
                data: bs58::encode(bytes).into_string(),
                stack_height: Some(2),
            }
        };
        let mut payload = data(BYREAL_SWAP_V3_DYN, 41);
        payload[40] = 1;
        let tx = RpcTransaction {
            slot: 7,
            block_time: Some(123),
            transaction: RpcTxEnvelope {
                message: RpcTxMessage {
                    account_keys: keys,
                    instructions: vec![RpcCompiledInstruction {
                        program_id_index: 14,
                        accounts: vec![0, 8, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13],
                        data: bs58::encode(payload).into_string(),
                        stack_height: None,
                    }],
                },
                signatures: vec![],
            },
            meta: Some(RpcTxMeta {
                err: None,
                inner_instructions: vec![RpcInnerInstructionGroup {
                    index: 0,
                    instructions: vec![transfer(4, 1, 6, 100), transfer(7, 2, 5, 90)],
                }],
                loaded_addresses: None,
                log_messages: None,
                pre_token_balances: vec![
                    balance(4, &mint_a),
                    balance(5, &mint_b),
                    balance(6, &mint_a),
                    balance(7, &mint_b),
                ],
                post_token_balances: vec![],
            }),
        };
        let swaps = decode("sig", &tx);
        assert_eq!(swaps.len(), 1);
        assert_eq!(swaps[0].venue, "byreal");
        assert_eq!(swaps[0].raw_amount_in, 100);
        assert_eq!(swaps[0].raw_amount_out, 90);

        // Transfers with the wrong account direction cannot be attributed to this invocation.
        let mut unrelated = tx.clone();
        unrelated.meta.as_mut().unwrap().inner_instructions[0].instructions[0] =
            transfer(6, 1, 4, 100);
        assert!(decode("sig", &unrelated).is_empty());
    }

    fn balance(account_index: usize, mint: &str) -> RpcTokenBalance {
        RpcTokenBalance {
            account_index,
            mint: mint.into(),
            owner: None,
            ui_token_amount: RpcUiTokenAmount {
                amount: "0".into(),
                decimals: 6,
            },
        }
    }
}
