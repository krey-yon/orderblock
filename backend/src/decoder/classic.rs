use super::swap_context::{Fill, Invocation};
use crate::venues::{Protocol, TradingProgram};

#[derive(Clone, Copy)]
enum SwapKind {
    Classic { pool: usize, trader: usize },
    Manifest { v2: bool, is_base_in: bool },
}

impl SwapKind {
    fn decode(program: &TradingProgram, data: &[u8], account_count: usize) -> Option<Self> {
        let tag = *data.first()?;
        match program.protocol {
            Protocol::Manifest => {
                if data.len() != 19 || data.get(17).copied()? > 1 || data.get(18).copied()? > 1 {
                    return None;
                }
                match tag {
                    // ManifestInstruction::Swap. SwapParams is (in_atoms, out_atoms,
                    // is_base_in, is_exact_in), following the one-byte variant.
                    4 if account_count >= 7 => Some(Self::Manifest {
                        v2: false,
                        is_base_in: data[17] != 0,
                    }),
                    // ManifestInstruction::SwapV2 uses the same SwapParams encoding.
                    13 if account_count >= 8 => Some(Self::Manifest {
                        v2: true,
                        is_base_in: data[17] != 0,
                    }),
                    _ => None,
                }
            }
            Protocol::Fluxbeam if program.id == "fluxbeam" => {
                (tag == 1 && data.len() == 17 && account_count == 14)
                    .then_some(Self::Classic { pool: 0, trader: 2 })
            }
            Protocol::Saros if program.id == "saros_amm" => {
                (tag == 1 && data.len() == 17 && account_count == 10)
                    .then_some(Self::Classic { pool: 0, trader: 2 })
            }
            Protocol::Dexlab => (tag == 1 && data.len() == 17 && matches!(account_count, 14 | 15))
                .then_some(Self::Classic { pool: 0, trader: 2 }),
            _ => None,
        }
    }

    fn variant(self) -> &'static str {
        match self {
            Self::Classic { .. } => "swap",
            Self::Manifest { v2: false, .. } => "swap",
            Self::Manifest { v2: true, .. } => "swap_v2",
        }
    }

    fn fill<'a>(self, ix: &Invocation<'a>) -> Option<Fill<'a>> {
        match self {
            Self::Classic { pool, .. } => ix.fill(pool, (3, 4), (5, 6), true),
            Self::Manifest {
                v2: false,
                is_base_in: true,
            } => ix.fill(1, (3, 5), (6, 4), true),
            Self::Manifest {
                v2: false,
                is_base_in: false,
            } => ix.fill(1, (4, 6), (5, 3), false),
            Self::Manifest {
                v2: true,
                is_base_in: true,
            } => ix.fill(2, (4, 6), (7, 5), true),
            Self::Manifest {
                v2: true,
                is_base_in: false,
            } => ix.fill(2, (5, 7), (6, 4), false),
        }
    }

    fn trader(self) -> usize {
        match self {
            Self::Classic { trader, .. } => trader,
            Self::Manifest { v2, .. } => usize::from(v2),
        }
    }
}

pub(super) fn decode_fill<'a>(
    program: &TradingProgram,
    data: &[u8],
    ix: &Invocation<'a>,
) -> Option<(Fill<'a>, usize, &'static str)> {
    let kind = SwapKind::decode(program, data, ix.accounts.len())?;
    Some((kind.fill(ix)?, kind.trader(), kind.variant()))
}

#[cfg(test)]
mod tests {
    use crate::decoder::dlmm::RpcTransaction;
    use crate::decoder::vault_swaps::decode;
    use crate::venues;
    use serde_json::{Value, json};

    const INPUT_MINT: &str = "So11111111111111111111111111111111111111112";
    const OUTPUT_MINT: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";

    fn transaction(
        program: &str,
        local_accounts: Vec<usize>,
        data: Vec<u8>,
        input_transfer: (usize, usize),
        output_transfer: (usize, usize),
    ) -> RpcTransaction {
        let mut keys: Vec<String> = (0..40).map(|n| format!("key-{n}")).collect();
        keys[0] = "11111111111111111111111111111111".into();
        keys[1] = program.into();
        keys[2] = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA".into();
        keys[3] = "pool-key".into();
        keys[4] = "trader-key".into();
        keys[5] = "user-input".into();
        keys[6] = INPUT_MINT.into();
        keys[7] = "pool-input".into();
        keys[8] = "pool-output".into();
        keys[9] = OUTPUT_MINT.into();
        keys[10] = "user-output".into();

        let transfer = |source_local: usize, destination_local: usize, amount: u64, mint: usize| {
            let source = local_accounts[source_local];
            let destination = local_accounts[destination_local];
            json!({
                "programIdIndex": 2,
                "accounts": [source, mint, destination, 4],
                "data": bs58::encode([vec![12], amount.to_le_bytes().to_vec(), vec![9]].concat()).into_string(),
                "stackHeight": 3
            })
        };
        let swap_ix = json!({
            "programIdIndex": 1,
            "accounts": local_accounts,
            "data": bs58::encode(data).into_string(),
            "stackHeight": 2
        });
        let input_ix = transfer(input_transfer.0, input_transfer.1, 1234, 6);
        let output_ix = transfer(output_transfer.0, output_transfer.1, 987, 9);
        let payload: Value = json!({
            "slot": 123,
            "blockTime": 456,
            "transaction": {
                "signatures": [],
                "message": {
                    "accountKeys": keys,
                    "instructions": [{
                        "programIdIndex": 0,
                        "accounts": [],
                        "data": bs58::encode([1]).into_string(),
                        "stackHeight": 1
                    }]
                }
            },
            "meta": {
                "err": null,
                "loadedAddresses": {"writable": [], "readonly": []},
                "innerInstructions": [{"index": 0, "instructions": [swap_ix, input_ix, output_ix]}],
                "preTokenBalances": [
                    {"accountIndex": 5, "mint": INPUT_MINT, "uiTokenAmount": {"amount": "10000", "decimals": 9}},
                    {"accountIndex": 7, "mint": INPUT_MINT, "uiTokenAmount": {"amount": "10000", "decimals": 9}},
                    {"accountIndex": 8, "mint": OUTPUT_MINT, "uiTokenAmount": {"amount": "10000", "decimals": 6}},
                    {"accountIndex": 10, "mint": OUTPUT_MINT, "uiTokenAmount": {"amount": "10000", "decimals": 6}}
                ],
                "postTokenBalances": []
            }
        });
        serde_json::from_value(payload).expect("valid fixture transaction")
    }

    fn classic_fixture(program: &str, account_count: usize) -> RpcTransaction {
        let mut accounts = vec![3; account_count];
        accounts[0] = 3;
        accounts[2] = 4;
        accounts[3] = 5;
        accounts[4] = 7;
        accounts[5] = 8;
        accounts[6] = 10;
        // Observed classic token-swap wire discriminator and 17-byte payload.
        transaction(
            program,
            accounts,
            vec![1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            (3, 4),
            (5, 6),
        )
    }

    #[test]
    fn decodes_fluxbeam_saros_and_dexlab_only_with_scoped_token_transfers() {
        let fixtures = [("fluxbeam", 14), ("saros_amm", 10), ("dexlab", 15)];
        for (id, account_count) in fixtures {
            let program = venues::TRADING_PROGRAMS
                .iter()
                .find(|candidate| candidate.id == id)
                .unwrap()
                .program_id;
            let decoded = decode(
                "fixture-signature",
                &classic_fixture(program, account_count),
            );
            assert_eq!(decoded.len(), 1, "{id}");
            assert_eq!(decoded[0].venue, id);
            assert_eq!(decoded[0].raw_amount_in, 1234);
            assert_eq!(decoded[0].raw_amount_out, 987);
            assert_eq!(decoded[0].mint_in, INPUT_MINT);
            assert_eq!(decoded[0].mint_out, OUTPUT_MINT);
            assert_eq!(decoded[0].instruction_path, "0.0");
        }

        let program = venues::TRADING_PROGRAMS
            .iter()
            .find(|candidate| candidate.id == "fluxbeam")
            .unwrap()
            .program_id;
        let mut no_transfers = classic_fixture(program, 14);
        no_transfers.meta.as_mut().unwrap().inner_instructions[0]
            .instructions
            .truncate(1);
        assert!(decode("fixture-signature", &no_transfers).is_empty());
    }

    #[test]
    fn decodes_manifest_swap_and_swap_v2_with_side_specific_transfers() {
        let program = venues::TRADING_PROGRAMS
            .iter()
            .find(|candidate| candidate.id == "manifest")
            .unwrap()
            .program_id;

        // Swap (tag 4): payer, market, system, trader base/quote, vault base/quote.
        let mut legacy = vec![4];
        legacy.extend(100u64.to_le_bytes());
        legacy.extend(80u64.to_le_bytes());
        legacy.extend([0, 1]); // quote in, exact-in
        let mut accounts = vec![4, 3, 0, 5, 10, 7, 8, 2, 9, 2, 6, 11, 12];
        let decoded = decode(
            "manifest-legacy",
            &transaction(program, accounts.clone(), legacy, (4, 6), (5, 3)),
        );
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].venue, "manifest");
        assert_eq!(decoded[0].variant, "swap");
        assert_eq!(decoded[0].pool_pubkey, "pool-key");
        assert_eq!(decoded[0].raw_amount_in, 1234);
        assert_eq!(decoded[0].raw_amount_out, 987);
        assert!(!decoded[0].swap_for_y);

        // SwapV2 (tag 13): payer, owner, market, system, trader base/quote, vaults.
        let mut v2 = vec![13];
        v2.extend(100u64.to_le_bytes());
        v2.extend(80u64.to_le_bytes());
        v2.extend([0, 1]);
        accounts = vec![4, 4, 3, 0, 5, 10, 7, 8, 2, 9, 2, 6, 11, 12];
        let decoded = decode(
            "manifest-v2",
            &transaction(program, accounts, v2, (5, 7), (6, 4)),
        );
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].variant, "swap_v2");
        assert_eq!(decoded[0].trader_wallet, "trader-key");
        assert_eq!(decoded[0].raw_amount_in, 1234);
        assert_eq!(decoded[0].raw_amount_out, 987);
    }

    #[test]
    fn rejects_wrong_discriminators_and_non_swap_manifest_variants() {
        let program = venues::TRADING_PROGRAMS
            .iter()
            .find(|candidate| candidate.id == "dexlab")
            .unwrap()
            .program_id;
        let mut tx = classic_fixture(program, 15);
        let swap = &mut tx.meta.as_mut().unwrap().inner_instructions[0].instructions[0];
        swap.data = bs58::encode([2, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]).into_string();
        assert!(decode("fixture-signature", &tx).is_empty());

        let program = venues::TRADING_PROGRAMS
            .iter()
            .find(|candidate| candidate.id == "manifest")
            .unwrap()
            .program_id;
        let mut non_swap = vec![6];
        non_swap.extend([0; 18]);
        let accounts = vec![4, 3, 0, 5, 10, 7, 8, 2, 9, 2, 6, 11, 12];
        let tx = transaction(program, accounts, non_swap, (4, 6), (5, 3));
        assert!(decode("fixture-signature", &tx).is_empty());
    }
}
