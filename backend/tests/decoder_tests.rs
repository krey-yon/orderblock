use orderblock_backend::db::{SwapRow, commit_tx_swaps, init_db, load_swaps_since};
use orderblock_backend::decoder::damm_v1::{DAMM_V1_PROGRAM_ID, IX_DAMM_V1_SWAP};
use orderblock_backend::decoder::dbc::{
    DBC_PROGRAM_ID, EVT_DBC_SWAP2, EVT_DBC_SWAP3, IX_DBC_SWAP2,
};
use orderblock_backend::decoder::dlmm::{
    ANCHOR_EVENT_CPI_TAG, DLMM_PROGRAM_ID, IX_SWAP, RpcCompiledInstruction,
    RpcInnerInstructionGroup, RpcLoadedAddresses, RpcTokenBalance, RpcTransaction, RpcTxEnvelope,
    RpcTxMessage, RpcTxMeta, RpcUiTokenAmount, SPL_TOKEN_PROGRAM_ID, SWAP_EVENT_DISCRIMINATOR,
    TOKEN_2022_PROGRAM_ID, decode_transaction,
};
use orderblock_backend::decoder::dlmm_pro::{
    DLMM_PRO_PROGRAM_ID, EVT_SWAP_DISCRIMINATOR as DLMM_PRO_EVT_SWAP, IX_DLMM_PRO_SWAP,
};

const REAL_MAINNET_TX_JSON: &str = include_str!("fixtures/mainnet_swap2_tx.json");
const REAL_MAINNET_SIG: &str =
    "3dzKk7KbsgMG9YFwCukuA8Lvt8nENzd6Ueu6MPnGDoNhyHUnqLvnf8h3H2r7ViTYt1sNQpvEm8KMU3T7QvPff5Ry";
const REAL_DAMM_V2_TX_JSON: &str = include_str!("fixtures/mainnet_damm_v2_tx.json");
const REAL_DAMM_V2_SIG: &str =
    "4wXDXpGdbmenuxFrZc3ewykmipMDXyvP9RxcQasdJVCsPcPPN4dNipZy42pu6wgDs28kdPBTZc34VpqmnNZVLrfL";

#[test]
fn decodes_real_mainnet_dlmm_swap2_without_double_counting() {
    let tx: RpcTransaction =
        serde_json::from_str(REAL_MAINNET_TX_JSON).expect("valid fixture json");
    let decoded = decode_transaction(REAL_MAINNET_SIG, &tx);

    assert!(decoded.unknown_variants.is_empty());
    // Must emit exactly 1 swap despite `swap2` emitting both `Swap` and `Swap2Evt` inner CPI events.
    assert_eq!(decoded.swaps.len(), 1);

    let swap = &decoded.swaps[0];
    assert_eq!(swap.slot, 480_337_454);
    assert_eq!(swap.block_time, 1_797_021_125);
    assert_eq!(swap.variant, "swap2");
    assert_eq!(swap.instruction_path, "2");
    assert_eq!(
        swap.pool_pubkey,
        "13MEx6gjRadJNUdmToaGSzgeWHLH7FzScUQS9Mc5nYF5"
    );
    assert_eq!(
        swap.trader_wallet,
        "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa"
    );
    assert!(!swap.swap_for_y);
    assert_eq!(swap.mint_in, "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v");
    assert_eq!(swap.mint_out, "MUxEsUKSMACyw5fZf68wxf5FLnZVhtU9CwH8uNNGay1");
    assert_eq!(swap.raw_amount_in, 3_674_342_532);
    assert_eq!(swap.raw_amount_out, 4_853_716);
    assert_eq!(
        decoded.mint_decimal_hints.get(&swap.mint_in).copied(),
        Some(6)
    );
    assert_eq!(
        decoded.mint_decimal_hints.get(&swap.mint_out).copied(),
        Some(6)
    );
    assert_eq!(swap.venue, "dlmm");
}

#[test]
fn decodes_real_mainnet_damm_v2_swap2() {
    let tx: RpcTransaction =
        serde_json::from_str(REAL_DAMM_V2_TX_JSON).expect("valid DAMM v2 fixture json");
    let decoded = decode_transaction(REAL_DAMM_V2_SIG, &tx);

    assert!(decoded.unknown_variants.is_empty());
    assert_eq!(decoded.swaps.len(), 1);

    let swap = &decoded.swaps[0];
    assert_eq!(swap.venue, "damm_v2");
    assert_eq!(swap.slot, 480_354_203);
    assert_eq!(swap.block_time, 1_797_024_722);
    assert_eq!(swap.variant, "damm_v2_swap2");
    assert_eq!(swap.instruction_path, "5");
    assert_eq!(
        swap.pool_pubkey,
        "HmkqB1cRoL49u4rdD3fpSZz35pp5ZMTB8NVojduYDC3N"
    );
    assert_eq!(
        swap.trader_wallet,
        "6ZGLfN6Q4ySKi71eZCxugDXpr8bLKKX5ESLhfUaWHbLF"
    );
    assert!(swap.swap_for_y);
    assert_eq!(swap.mint_in, "So11111111111111111111111111111111111111112");
    assert_eq!(
        swap.mint_out,
        "EMr6miE9vmA1C9xicX3zzoicpVoPNRyVmxMY2US3uAAs"
    );
    assert_eq!(swap.raw_amount_in, 308_233);
    assert_eq!(swap.raw_amount_out, 769_108_719);
    assert_eq!(
        decoded.mint_decimal_hints.get(&swap.mint_in).copied(),
        Some(9)
    );
    assert_eq!(
        decoded.mint_decimal_hints.get(&swap.mint_out).copied(),
        Some(6)
    );
}

fn encode_swap_event(
    lb_pair: &str,
    from: &str,
    amount_in: u64,
    amount_out: u64,
    swap_for_y: bool,
) -> String {
    let mut raw = Vec::with_capacity(145);
    raw.extend_from_slice(&ANCHOR_EVENT_CPI_TAG);
    raw.extend_from_slice(&SWAP_EVENT_DISCRIMINATOR);
    raw.extend_from_slice(&bs58::decode(lb_pair).into_vec().unwrap());
    raw.extend_from_slice(&bs58::decode(from).into_vec().unwrap());
    raw.extend_from_slice(&10_i32.to_le_bytes());
    raw.extend_from_slice(&12_i32.to_le_bytes());
    raw.extend_from_slice(&amount_in.to_le_bytes());
    raw.extend_from_slice(&amount_out.to_le_bytes());
    raw.push(if swap_for_y { 1 } else { 0 });
    raw.extend_from_slice(&100_u64.to_le_bytes()); // fee
    raw.extend_from_slice(&10_u64.to_le_bytes()); // protocol_fee
    raw.extend_from_slice(&200_u128.to_le_bytes()); // fee_bps
    raw.extend_from_slice(&0_u64.to_le_bytes()); // host_fee
    bs58::encode(raw).into_string()
}

fn sample_routed_multi_hop_tx(failed: bool) -> RpcTransaction {
    let router = "JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4".to_string();
    let dlmm = DLMM_PROGRAM_ID.to_string();
    let pool_a = "13MEx6gjRadJNUdmToaGSzgeWHLH7FzScUQS9Mc5nYF5".to_string();
    let pool_b = "7Bqxw8DRkHJc1iGcxbXJFqH9NPtJABetRSFQJsPEYaJp".to_string();
    let mint_sol = "So11111111111111111111111111111111111111112".to_string();
    let mint_usdc = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".to_string();
    let mint_x = "MUxEsUKSMACyw5fZf68wxf5FLnZVhtU9CwH8uNNGay1".to_string();
    let user = "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa".to_string();
    let dummy = "11111111111111111111111111111111".to_string();

    // account_keys indices:
    // 0: user, 1: router, 2: dlmm, 3: pool_a, 4: pool_b, 5: mint_sol, 6: mint_usdc, 7: mint_x, 8: dummy
    let keys = vec![
        user.clone(),
        router,
        dlmm,
        pool_a.clone(),
        pool_b.clone(),
        mint_sol,
        mint_usdc,
        mint_x,
        dummy,
    ];

    let mut swap_ix_data = Vec::from(IX_SWAP);
    swap_ix_data.extend_from_slice(&1_000_000_000_u64.to_le_bytes());
    swap_ix_data.extend_from_slice(&1_u64.to_le_bytes());
    let swap_b58 = bs58::encode(swap_ix_data).into_string();

    let mut add_liq_data = vec![181, 157, 89, 67, 143, 182, 52, 72];
    add_liq_data.extend_from_slice(&[0_u8; 8]);
    let add_liq_b58 = bs58::encode(add_liq_data).into_string();

    let mut unknown_data = vec![9, 9, 9, 9, 9, 9, 9, 9];
    unknown_data.extend_from_slice(&[1_u8; 8]);
    let unknown_b58 = bs58::encode(unknown_data).into_string();

    let leg_a_accounts = vec![3, 8, 8, 8, 8, 8, 5, 6, 8, 8, 0];
    let leg_b_accounts = vec![4, 8, 8, 8, 8, 8, 7, 6, 8, 8, 0];

    RpcTransaction {
        slot: 480_337_999,
        block_time: Some(1_797_022_000),
        transaction: RpcTxEnvelope {
            signatures: vec!["RoutedSig111".to_string()],
            message: RpcTxMessage {
                account_keys: keys,
                instructions: vec![
                    RpcCompiledInstruction {
                        program_id_index: 1,
                        accounts: vec![0],
                        data: "1111".to_string(),
                        stack_height: None,
                    },
                    // Direct add_liquidity (must be excluded)
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: vec![3],
                        data: add_liq_b58,
                        stack_height: None,
                    },
                    // Unknown DLMM instruction (must be counted)
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: vec![3],
                        data: unknown_b58,
                        stack_height: None,
                    },
                ],
            },
        },
        meta: Some(RpcTxMeta {
            log_messages: None,
            err: if failed {
                Some(serde_json::json!({"InstructionError": [0, "Custom"]}))
            } else {
                None
            },
            inner_instructions: vec![RpcInnerInstructionGroup {
                index: 0,
                instructions: vec![
                    // Leg A: SOL -> USDC via pool_a at stackHeight=2
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: leg_a_accounts,
                        data: swap_b58.clone(),
                        stack_height: Some(2),
                    },
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: vec![8],
                        data: encode_swap_event(&pool_a, &user, 1_000_000_000, 56_000_000, true),
                        stack_height: Some(3),
                    },
                    // Leg B: USDC -> X via pool_b at stackHeight=2
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: leg_b_accounts,
                        data: swap_b58,
                        stack_height: Some(2),
                    },
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: vec![8],
                        data: encode_swap_event(&pool_b, &user, 56_000_000, 74_000, false),
                        stack_height: Some(3),
                    },
                ],
            }],
            loaded_addresses: Some(RpcLoadedAddresses {
                writable: vec![],
                readonly: vec![],
            }),
            pre_token_balances: vec![],
            post_token_balances: vec![],
        }),
    }
}

#[test]
fn decodes_routed_multi_hop_and_excludes_failed_and_deposits() {
    let ok_tx = sample_routed_multi_hop_tx(false);
    let out = decode_transaction("RoutedSig111", &ok_tx);
    assert_eq!(out.swaps.len(), 2);
    assert_eq!(out.swaps[0].instruction_path, "0.0");
    assert_eq!(
        out.swaps[0].pool_pubkey,
        "13MEx6gjRadJNUdmToaGSzgeWHLH7FzScUQS9Mc5nYF5"
    );
    assert_eq!(out.swaps[0].raw_amount_in, 1_000_000_000);
    assert_eq!(out.swaps[1].instruction_path, "0.2");
    assert_eq!(
        out.swaps[1].pool_pubkey,
        "7Bqxw8DRkHJc1iGcxbXJFqH9NPtJABetRSFQJsPEYaJp"
    );
    assert_eq!(out.swaps[1].raw_amount_out, 74_000);

    // Deposits excluded, unknown discriminator retained
    assert_eq!(out.unknown_variants.len(), 1);
    assert_eq!(
        out.unknown_variants[0].discriminator_hex,
        "0909090909090909"
    );

    // Failed transactions produce zero swaps and zero unknowns
    let failed_tx = sample_routed_multi_hop_tx(true);
    let failed_out = decode_transaction("FailedSig", &failed_tx);
    assert!(failed_out.swaps.is_empty());
    assert!(failed_out.unknown_variants.is_empty());
}

#[tokio::test]
async fn replaying_same_transaction_twice_is_idempotent_in_sqlite() {
    let pool = init_db("sqlite::memory:").await.expect("in-memory db");
    let tx: RpcTransaction = serde_json::from_str(REAL_MAINNET_TX_JSON).unwrap();
    let decoded = decode_transaction(REAL_MAINNET_SIG, &tx);
    let s = &decoded.swaps[0];

    let row = SwapRow {
        cluster: "mainnet-beta".to_string(),
        signature: s.signature.clone(),
        instruction_path: s.instruction_path.clone(),
        event_ordinal: i64::from(s.event_ordinal),
        slot: s.slot as i64,
        tx_index: Some(0),
        block_time: s.block_time,
        pool_pubkey: s.pool_pubkey.clone(),
        venue: s.venue.clone(),
        trader_wallet: Some(s.trader_wallet.clone()),
        variant: s.variant.clone(),
        swap_for_y: s.swap_for_y,
        mint_in: s.mint_in.clone(),
        mint_out: s.mint_out.clone(),
        raw_amount_in: s.raw_amount_in.to_string(),
        raw_amount_out: s.raw_amount_out.to_string(),
        decimals_in: 6,
        decimals_out: 6,
        quote_mint: Some(s.mint_in.clone()),
        usd_amount: Some(3674.34),
        quote_price_usd: Some(1.0),
        quote_source: Some("coingecko_pro".to_string()),
        quote_age_secs: Some(12),
        is_priced: true,
        fee_raw: s.fee_raw.to_string(),
        protocol_fee_raw: s.protocol_fee_raw.to_string(),
        fee_bps: s.fee_bps.to_string(),
        created_at: 1_797_021_130,
    };

    let first = commit_tx_swaps(
        &pool,
        std::slice::from_ref(&row),
        &[],
        REAL_MAINNET_SIG,
        1_797_021_130,
    )
    .await
    .unwrap();
    assert_eq!(first.len(), 1);

    let second = commit_tx_swaps(&pool, &[row], &[], REAL_MAINNET_SIG, 1_797_021_135)
        .await
        .unwrap();
    assert_eq!(second.len(), 0);

    let loaded = load_swaps_since(&pool, 0).await.unwrap();
    assert_eq!(loaded.len(), 1);
}

#[test]
fn decodes_dlmm_pro_swap_and_evt_swap() {
    let user = "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa".to_string();
    let pool = "13MEx6gjRadJNUdmToaGSzgeWHLH7FzScUQS9Mc5nYF5".to_string();
    let mint_x = "cbbtcf3aa214zXHbiAZQwf4122FBYbraNdFqgw4iMij".to_string();
    let mint_y = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".to_string();
    let dummy = "11111111111111111111111111111111".to_string();
    let keys = vec![
        user.clone(),               // 0
        DLMM_PRO_PROGRAM_ID.into(), // 1
        pool.clone(),               // 2
        mint_x.clone(),             // 3
        mint_y.clone(),             // 4
        dummy,                      // 5
    ];

    let mut ix_data = Vec::from(IX_DLMM_PRO_SWAP);
    ix_data.extend_from_slice(&[0_u8; 8]);
    let mut accts = vec![5; 17];
    accts[0] = 2;
    accts[8] = 3;
    accts[9] = 4;
    accts[11] = 0;

    let mut ev = Vec::with_capacity(160);
    ev.extend_from_slice(&ANCHOR_EVENT_CPI_TAG);
    ev.extend_from_slice(&DLMM_PRO_EVT_SWAP);
    ev.extend_from_slice(&bs58::decode(&pool).into_vec().unwrap()); // 0..32 pool
    ev.extend_from_slice(&0_i32.to_le_bytes());
    ev.extend_from_slice(&1_i32.to_le_bytes());
    ev.extend_from_slice(&1_u128.to_le_bytes());
    ev.extend_from_slice(&1_u128.to_le_bytes());
    ev.push(1); // swap_for_y = true at offset 72
    ev.extend_from_slice(&250_000_u64.to_le_bytes()); // amount_in 73..81
    ev.extend_from_slice(&0_u64.to_le_bytes()); // amount_left 81..89
    ev.extend_from_slice(&18_500_000_u64.to_le_bytes()); // amount_out 89..97
    ev.extend_from_slice(&0_u64.to_le_bytes());
    ev.extend_from_slice(&0_u64.to_le_bytes());
    ev.extend_from_slice(&500_u64.to_le_bytes()); // mm_fee 113..121
    ev.extend_from_slice(&100_u64.to_le_bytes()); // protocol_fee 121..129
    ev.extend_from_slice(&[0_u8; 26]);

    let tx = RpcTransaction {
        slot: 480_365_000,
        block_time: Some(1_797_026_600),
        transaction: RpcTxEnvelope {
            message: RpcTxMessage {
                account_keys: keys,
                instructions: vec![RpcCompiledInstruction {
                    program_id_index: 1,
                    accounts: accts,
                    data: bs58::encode(ix_data).into_string(),
                    stack_height: Some(1),
                }],
            },
            signatures: vec!["DlmmProSig1".into()],
        },
        meta: Some(RpcTxMeta {
            log_messages: None,
            err: None,
            inner_instructions: vec![RpcInnerInstructionGroup {
                index: 0,
                instructions: vec![RpcCompiledInstruction {
                    program_id_index: 1,
                    accounts: vec![],
                    data: bs58::encode(ev).into_string(),
                    stack_height: Some(2),
                }],
            }],
            loaded_addresses: None,
            pre_token_balances: vec![],
            post_token_balances: vec![],
        }),
    };

    let out = decode_transaction("DlmmProSig1", &tx);
    assert!(out.unknown_variants.is_empty());
    assert_eq!(out.swaps.len(), 1);
    assert_eq!(out.swaps[0].venue, "dlmm_pro");
    assert_eq!(out.swaps[0].variant, "dlmm_pro_swap");
    assert_eq!(out.swaps[0].mint_in, mint_x);
    assert_eq!(out.swaps[0].mint_out, mint_y);
    assert_eq!(out.swaps[0].raw_amount_in, 250_000);
    assert_eq!(out.swaps[0].raw_amount_out, 18_500_000);
}

#[test]
fn decodes_dbc_swap2_and_swap3_events() {
    let user = "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa".to_string();
    let pool = "7Bqxw8DRkHJc1iGcxbXJFqH9NPtJABetRSFQJsPEYaJp".to_string();
    let cfg = "11111111111111111111111111111111".to_string();
    let base_mint = "MUxEsUKSMACyw5fZf68wxf5FLnZVhtU9CwH8uNNGay1".to_string();
    let quote_mint = "So11111111111111111111111111111111111111112".to_string();
    let keys = vec![
        user,                  // 0
        DBC_PROGRAM_ID.into(), // 1
        pool.clone(),          // 2
        cfg.clone(),           // 3
        base_mint.clone(),     // 4
        quote_mint.clone(),    // 5
    ];

    let mut ix_data = Vec::from(IX_DBC_SWAP2);
    ix_data.extend_from_slice(&[0_u8; 17]);
    let mut accts = vec![3; 15];
    accts[2] = 2;
    accts[7] = 4;
    accts[8] = 5;
    accts[9] = 0;

    // EvtSwap2 payload (179B)
    let mut ev2 = Vec::with_capacity(200);
    ev2.extend_from_slice(&ANCHOR_EVENT_CPI_TAG);
    ev2.extend_from_slice(&EVT_DBC_SWAP2);
    ev2.extend_from_slice(&bs58::decode(&pool).into_vec().unwrap()); // 0..32
    ev2.extend_from_slice(&bs58::decode(&cfg).into_vec().unwrap()); // 32..64
    ev2.push(1); // 64 trade_direction = 1 (QuoteToBase -> swap_for_y=false)
    ev2.push(0); // 65 has_referral
    ev2.extend_from_slice(&[0_u8; 17]); // 66..83 SwapParameters2
    ev2.extend_from_slice(&1_000_000_000_u64.to_le_bytes()); // 83..91 included_fee_input_amount
    ev2.extend_from_slice(&[0_u8; 16]); // 91..107
    ev2.extend_from_slice(&42_000_000_u64.to_le_bytes()); // 107..115 output_amount
    ev2.extend_from_slice(&[0_u8; 16]); // 115..131 next_sqrt_price
    ev2.extend_from_slice(&200_u64.to_le_bytes()); // 131..139 trading_fee
    ev2.extend_from_slice(&50_u64.to_le_bytes()); // 139..147 protocol_fee
    ev2.extend_from_slice(&[0_u8; 32]);

    // EvtSwap3 payload (156B)
    let mut ev3 = Vec::with_capacity(180);
    ev3.extend_from_slice(&ANCHOR_EVENT_CPI_TAG);
    ev3.extend_from_slice(&EVT_DBC_SWAP3);
    ev3.extend_from_slice(&bs58::decode(&pool).into_vec().unwrap()); // 0..32
    ev3.extend_from_slice(&bs58::decode(&cfg).into_vec().unwrap()); // 32..64
    ev3.push(0); // 64 trade_direction = 0 (BaseToQuote -> swap_for_y=true)
    ev3.extend_from_slice(&[0_u8; 3]); // 65..68
    ev3.extend_from_slice(&15_000_000_u64.to_le_bytes()); // 68..76 incl_in
    ev3.extend_from_slice(&[0_u8; 16]); // 76..92
    ev3.extend_from_slice(&500_000_000_u64.to_le_bytes()); // 92..100 excl_out
    ev3.extend_from_slice(&300_u64.to_le_bytes()); // 100..108 trading_fee
    ev3.extend_from_slice(&25_u64.to_le_bytes()); // 108..116 protocol_fee
    ev3.extend_from_slice(&[0_u8; 40]);

    let tx = RpcTransaction {
        slot: 480_365_001,
        block_time: Some(1_797_026_601),
        transaction: RpcTxEnvelope {
            message: RpcTxMessage {
                account_keys: keys,
                instructions: vec![
                    RpcCompiledInstruction {
                        program_id_index: 1,
                        accounts: accts.clone(),
                        data: bs58::encode(&ix_data).into_string(),
                        stack_height: Some(1),
                    },
                    RpcCompiledInstruction {
                        program_id_index: 1,
                        accounts: accts,
                        data: bs58::encode(&ix_data).into_string(),
                        stack_height: Some(1),
                    },
                ],
            },
            signatures: vec!["DbcSig1".into()],
        },
        meta: Some(RpcTxMeta {
            log_messages: None,
            err: None,
            inner_instructions: vec![
                RpcInnerInstructionGroup {
                    index: 0,
                    instructions: vec![RpcCompiledInstruction {
                        program_id_index: 1,
                        accounts: vec![],
                        data: bs58::encode(ev2).into_string(),
                        stack_height: Some(2),
                    }],
                },
                RpcInnerInstructionGroup {
                    index: 1,
                    instructions: vec![RpcCompiledInstruction {
                        program_id_index: 1,
                        accounts: vec![],
                        data: bs58::encode(ev3).into_string(),
                        stack_height: Some(2),
                    }],
                },
            ],
            loaded_addresses: None,
            pre_token_balances: vec![],
            post_token_balances: vec![],
        }),
    };

    let out = decode_transaction("DbcSig1", &tx);
    assert!(out.unknown_variants.is_empty());
    assert_eq!(out.swaps.len(), 2);
    assert_eq!(out.swaps[0].venue, "dbc");
    assert_eq!(out.swaps[0].mint_in, quote_mint);
    assert_eq!(out.swaps[0].mint_out, base_mint);
    assert_eq!(out.swaps[0].raw_amount_in, 1_000_000_000);
    assert_eq!(out.swaps[0].raw_amount_out, 42_000_000);
    assert_eq!(out.swaps[1].venue, "dbc");
    assert_eq!(out.swaps[1].mint_in, base_mint);
    assert_eq!(out.swaps[1].mint_out, quote_mint);
    assert_eq!(out.swaps[1].raw_amount_in, 15_000_000);
    assert_eq!(out.swaps[1].raw_amount_out, 500_000_000);
}

#[test]
fn decodes_damm_v1_swap_via_inner_spl_transfers() {
    let user = "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa".to_string();
    let pool = "7Bqxw8DRkHJc1iGcxbXJFqH9NPtJABetRSFQJsPEYaJp".to_string();
    let src_tok = "13MEx6gjRadJNUdmToaGSzgeWHLH7FzScUQS9Mc5nYF5".to_string();
    let dst_tok = "HmkqB1cRoL49u4rdD3fpSZz35pp5ZMTB8NVojduYDC3N".to_string();
    let vault_tok = "6ZGLfN6Q4ySKi71eZCxugDXpr8bLKKX5ESLhfUaWHbLF".to_string();
    let mint_a = "So11111111111111111111111111111111111111112".to_string();
    let mint_b = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".to_string();
    let dummy = "11111111111111111111111111111111".to_string();

    // indices: 0 user, 1 DAMM_V1, 2 SPL_TOKEN, 3 pool, 4 src_tok, 5 dst_tok, 6 vault_tok, 7 dummy
    let keys = vec![
        user,                        // 0
        DAMM_V1_PROGRAM_ID.into(),   // 1
        SPL_TOKEN_PROGRAM_ID.into(), // 2
        pool,                        // 3
        src_tok,                     // 4
        dst_tok,                     // 5
        vault_tok,                   // 6
        dummy,                       // 7
    ];

    let mut swap_ix = Vec::from(IX_DAMM_V1_SWAP);
    swap_ix.extend_from_slice(&[0_u8; 16]);
    let mut accts = vec![7; 15];
    accts[0] = 3;
    accts[1] = 4;
    accts[2] = 5;
    accts[12] = 0;

    let mut tfer_in = vec![3_u8]; // SPL Transfer
    tfer_in.extend_from_slice(&2_500_000_000_u64.to_le_bytes());

    let mut tfer_out = vec![3_u8]; // SPL Transfer
    tfer_out.extend_from_slice(&350_000_000_u64.to_le_bytes());

    let tx = RpcTransaction {
        slot: 480_365_002,
        block_time: Some(1_797_026_602),
        transaction: RpcTxEnvelope {
            message: RpcTxMessage {
                account_keys: keys,
                instructions: vec![RpcCompiledInstruction {
                    program_id_index: 1,
                    accounts: accts,
                    data: bs58::encode(swap_ix).into_string(),
                    stack_height: Some(1),
                }],
            },
            signatures: vec!["DammV1Sig1".into()],
        },
        meta: Some(RpcTxMeta {
            log_messages: None,
            err: None,
            inner_instructions: vec![RpcInnerInstructionGroup {
                index: 0,
                instructions: vec![
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: vec![4, 6, 0],
                        data: bs58::encode(tfer_in).into_string(),
                        stack_height: Some(3),
                    },
                    RpcCompiledInstruction {
                        program_id_index: 2,
                        accounts: vec![6, 5, 7],
                        data: bs58::encode(tfer_out).into_string(),
                        stack_height: Some(3),
                    },
                ],
            }],
            loaded_addresses: None,
            pre_token_balances: vec![
                RpcTokenBalance {
                    account_index: 4,
                    mint: mint_a.clone(),
                    owner: None,
                    ui_token_amount: RpcUiTokenAmount {
                        amount: "0".into(),
                        decimals: 9,
                    },
                },
                RpcTokenBalance {
                    account_index: 5,
                    mint: mint_b.clone(),
                    owner: None,
                    ui_token_amount: RpcUiTokenAmount {
                        amount: "0".into(),
                        decimals: 6,
                    },
                },
            ],
            post_token_balances: vec![],
        }),
    };

    let out = decode_transaction("DammV1Sig1", &tx);
    assert!(out.unknown_variants.is_empty());
    assert_eq!(out.swaps.len(), 1);
    assert_eq!(out.swaps[0].venue, "damm_v1");
    assert_eq!(out.swaps[0].mint_in, mint_a);
    assert_eq!(out.swaps[0].mint_out, mint_b);
    assert_eq!(out.swaps[0].raw_amount_in, 2_500_000_000);
    assert_eq!(out.swaps[0].raw_amount_out, 350_000_000);
}

fn damm_v1_token_transfer_tx(
    token_program: &str,
    inner_instructions: Vec<RpcCompiledInstruction>,
    pre_token_balances: Vec<RpcTokenBalance>,
    post_token_balances: Vec<RpcTokenBalance>,
) -> RpcTransaction {
    let user = "MfDuWeqSHEqTFVYZ7LoexgAK9dxk7cy4DFJWjWMGVWa".to_string();
    let pool = "7Bqxw8DRkHJc1iGcxbXJFqH9NPtJABetRSFQJsPEYaJp".to_string();
    let src_tok = "13MEx6gjRadJNUdmToaGSzgeWHLH7FzScUQS9Mc5nYF5".to_string();
    let dst_tok = "HmkqB1cRoL49u4rdD3fpSZz35pp5ZMTB8NVojduYDC3N".to_string();
    let vault_tok = "6ZGLfN6Q4ySKi71eZCxugDXpr8bLKKX5ESLhfUaWHbLF".to_string();
    let mint_a = "So11111111111111111111111111111111111111112".to_string();
    let mint_b = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v".to_string();
    let dummy = "11111111111111111111111111111111".to_string();
    let keys = vec![
        user,
        DAMM_V1_PROGRAM_ID.into(),
        token_program.into(),
        pool,
        src_tok,
        dst_tok,
        vault_tok,
        dummy,
        mint_a,
        mint_b,
    ];
    let mut swap_ix = Vec::from(IX_DAMM_V1_SWAP);
    swap_ix.extend_from_slice(&[0_u8; 16]);
    let mut accts = vec![7; 15];
    accts[0] = 3;
    accts[1] = 4;
    accts[2] = 5;
    accts[12] = 0;
    RpcTransaction {
        slot: 480_365_003,
        block_time: Some(1_797_026_603),
        transaction: RpcTxEnvelope {
            message: RpcTxMessage {
                account_keys: keys,
                instructions: vec![RpcCompiledInstruction {
                    program_id_index: 1,
                    accounts: accts,
                    data: bs58::encode(swap_ix).into_string(),
                    stack_height: Some(1),
                }],
            },
            signatures: vec!["DammV1FeeSig1".into()],
        },
        meta: Some(RpcTxMeta {
            log_messages: None,
            err: None,
            inner_instructions: vec![RpcInnerInstructionGroup {
                index: 0,
                instructions: inner_instructions,
            }],
            loaded_addresses: None,
            pre_token_balances,
            post_token_balances,
        }),
    }
}

fn token_balance_with_amount(
    account_index: usize,
    mint: &str,
    decimals: u8,
    amount: &str,
) -> RpcTokenBalance {
    RpcTokenBalance {
        account_index,
        mint: mint.to_string(),
        owner: None,
        ui_token_amount: RpcUiTokenAmount {
            amount: amount.to_string(),
            decimals,
        },
    }
}

fn token2022_transfer_checked_with_fee(
    program_index: usize,
    src: usize,
    mint: usize,
    dst: usize,
    amount: u64,
    decimals: u8,
    fee: u64,
) -> RpcCompiledInstruction {
    let mut raw = vec![26, 1];
    raw.extend_from_slice(&amount.to_le_bytes());
    raw.push(decimals);
    raw.extend_from_slice(&fee.to_le_bytes());
    RpcCompiledInstruction {
        program_id_index: program_index,
        accounts: vec![src, mint, dst, 0],
        data: bs58::encode(raw).into_string(),
        stack_height: Some(2),
    }
}

fn transfer_checked(
    program_index: usize,
    src: usize,
    mint: usize,
    dst: usize,
    amount: u64,
    decimals: u8,
) -> RpcCompiledInstruction {
    let mut raw = vec![12];
    raw.extend_from_slice(&amount.to_le_bytes());
    raw.push(decimals);
    RpcCompiledInstruction {
        program_id_index: program_index,
        accounts: vec![src, mint, dst, 0],
        data: bs58::encode(raw).into_string(),
        stack_height: Some(2),
    }
}

#[test]
fn decodes_damm_v1_token2022_transfer_checked_with_fee() {
    let mint_a = "So11111111111111111111111111111111111111112";
    let mint_b = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
    let pre = vec![
        token_balance_with_amount(4, mint_a, 9, "0"),
        token_balance_with_amount(5, mint_b, 6, "0"),
    ];
    let inners = vec![
        token2022_transfer_checked_with_fee(2, 4, 8, 6, 2_500_000_000, 9, 50_000_000),
        token2022_transfer_checked_with_fee(2, 6, 9, 5, 350_000_000, 6, 17_500_000),
    ];
    let tx = damm_v1_token_transfer_tx(TOKEN_2022_PROGRAM_ID, inners, pre, vec![]);
    let out = decode_transaction("DammV1FeeSig1", &tx);
    assert!(out.unknown_variants.is_empty());
    assert_eq!(out.swaps.len(), 1);
    assert_eq!(out.swaps[0].venue, "damm_v1");
    assert_eq!(out.swaps[0].mint_in, mint_a);
    assert_eq!(out.swaps[0].mint_out, mint_b);
    assert_eq!(out.swaps[0].raw_amount_in, 2_500_000_000);
    assert_eq!(out.swaps[0].raw_amount_out, 332_500_000);
}

#[test]
fn decodes_damm_v1_token2022_fee_swap_from_pre_post_balances() {
    let mint_a = "So11111111111111111111111111111111111111112";
    let mint_b = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
    let pre = vec![
        token_balance_with_amount(4, mint_a, 9, "3000000000"),
        token_balance_with_amount(5, mint_b, 6, "0"),
    ];
    let post = vec![
        token_balance_with_amount(4, mint_a, 9, "500000000"),
        token_balance_with_amount(5, mint_b, 6, "332000000"),
    ];
    let inners = vec![
        transfer_checked(2, 4, 8, 6, 2_500_000_000, 9),
        transfer_checked(2, 6, 9, 5, 350_000_000, 6),
    ];
    let tx = damm_v1_token_transfer_tx(TOKEN_2022_PROGRAM_ID, inners, pre, post);
    let out = decode_transaction("DammV1FeeSig2", &tx);
    assert!(out.unknown_variants.is_empty());
    assert_eq!(out.swaps.len(), 1);
    assert_eq!(out.swaps[0].raw_amount_in, 2_500_000_000);
    assert_eq!(out.swaps[0].raw_amount_out, 332_000_000);
}

fn pumpswap_fixture(sell: bool) -> RpcTransaction {
    use orderblock_backend::decoder::dlmm::{
        RpcInnerInstructionGroup, RpcTokenBalance, RpcUiTokenAmount,
    };
    use orderblock_backend::venues::PUMPSWAP;

    let pool = "11111111111111111111111111111111";
    let trader = "SysvarRent111111111111111111111111111111111";
    let base = "So11111111111111111111111111111111111111112";
    let quote = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
    let mut ix_data = if sell {
        vec![51, 230, 133, 164, 1, 127, 131, 173]
    } else {
        vec![102, 6, 61, 18, 1, 218, 235, 234]
    };
    ix_data.extend_from_slice(&17_u64.to_le_bytes());
    ix_data.extend_from_slice(&9_u64.to_le_bytes());
    let token_transfer = |source, mint, destination, amount: u64| {
        let mut data = vec![12];
        data.extend_from_slice(&amount.to_le_bytes());
        RpcCompiledInstruction {
            program_id_index: 9,
            accounts: vec![source, mint, destination],
            data: bs58::encode(data).into_string(),
            stack_height: Some(2),
        }
    };
    let (input, output) = if sell {
        (token_transfer(5, 3, 7, 17), token_transfer(8, 4, 6, 9))
    } else {
        (token_transfer(6, 4, 8, 17), token_transfer(7, 3, 5, 9))
    };
    RpcTransaction {
        slot: 123,
        block_time: Some(456),
        transaction: RpcTxEnvelope {
            message: RpcTxMessage {
                account_keys: vec![
                    pool.into(),
                    trader.into(),
                    "GlobalConfig111111111111111111111111111111".into(),
                    base.into(),
                    quote.into(),
                    "UserBase111111111111111111111111111111111".into(),
                    "UserQuote1111111111111111111111111111111".into(),
                    "PoolBase11111111111111111111111111111111".into(),
                    "PoolQuote1111111111111111111111111111111".into(),
                    SPL_TOKEN_PROGRAM_ID.into(),
                    PUMPSWAP.into(),
                ],
                instructions: vec![RpcCompiledInstruction {
                    program_id_index: 10,
                    accounts: (0..9).collect(),
                    data: bs58::encode(ix_data).into_string(),
                    stack_height: Some(1),
                }],
            },
            signatures: vec!["PumpSwapFixture".into()],
        },
        meta: Some(RpcTxMeta {
            err: None,
            inner_instructions: vec![RpcInnerInstructionGroup {
                index: 0,
                instructions: vec![input, output],
            }],
            loaded_addresses: None,
            log_messages: None,
            pre_token_balances: vec![RpcTokenBalance {
                account_index: 5,
                mint: base.into(),
                owner: None,
                ui_token_amount: RpcUiTokenAmount {
                    amount: "17".into(),
                    decimals: 9,
                },
            }],
            post_token_balances: vec![],
        }),
    }
}

#[test]
fn decodes_official_pumpswap_buy_and_sell_account_flows() {
    use orderblock_backend::decoder::decode_trade_transaction;

    for (sell, expected_variant, mint_in, mint_out, swap_for_y) in [
        (
            false,
            "buy",
            "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
            "So11111111111111111111111111111111111111112",
            false,
        ),
        (
            true,
            "sell",
            "So11111111111111111111111111111111111111112",
            "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
            true,
        ),
    ] {
        let tx = pumpswap_fixture(sell);
        let decoded = decode_trade_transaction("PumpSwapFixture", &tx);
        assert_eq!(decoded.swaps.len(), 1);
        let swap = &decoded.swaps[0];
        assert_eq!(swap.venue, "pumpswap");
        assert_eq!(swap.variant, expected_variant);
        assert_eq!(swap.instruction_path, "0");
        assert_eq!(swap.pool_pubkey, "11111111111111111111111111111111");
        assert_eq!(
            swap.trader_wallet,
            "SysvarRent111111111111111111111111111111111"
        );
        assert_eq!(swap.mint_in, mint_in);
        assert_eq!(swap.mint_out, mint_out);
        assert_eq!(swap.swap_for_y, swap_for_y);
        assert_eq!(swap.raw_amount_in, 17);
        assert_eq!(swap.raw_amount_out, 9);
    }
}

#[test]
fn pumpswap_rejects_wrong_transfer_direction_and_truncated_instruction() {
    use orderblock_backend::decoder::decode_trade_transaction;

    let mut tx = pumpswap_fixture(false);
    tx.meta.as_mut().unwrap().inner_instructions[0].instructions[0].accounts = vec![5, 3, 7];
    assert!(
        decode_trade_transaction("PumpSwapFixture", &tx)
            .swaps
            .is_empty()
    );

    let mut tx = pumpswap_fixture(false);
    let mut data = bs58::decode(&tx.transaction.message.instructions[0].data)
        .into_vec()
        .unwrap();
    data.truncate(23);
    tx.transaction.message.instructions[0].data = bs58::encode(data).into_string();
    assert!(
        decode_trade_transaction("PumpSwapFixture", &tx)
            .swaps
            .is_empty()
    );
}

#[test]
fn decodes_pumpswap_v2_account_prefix() {
    use orderblock_backend::decoder::decode_trade_transaction;

    let mut tx = pumpswap_fixture(false);
    let mut data = bs58::decode(&tx.transaction.message.instructions[0].data)
        .into_vec()
        .unwrap();
    data[..8].copy_from_slice(&[184, 23, 238, 97, 103, 197, 211, 61]);
    tx.transaction.message.instructions[0].data = bs58::encode(data).into_string();
    tx.transaction.message.instructions[0].accounts = (0..17).collect();

    let decoded = decode_trade_transaction("PumpSwapV2Fixture", &tx);
    assert_eq!(decoded.swaps.len(), 1);
    assert_eq!(decoded.swaps[0].venue, "pumpswap");
    assert_eq!(decoded.swaps[0].variant, "buy_v2");
    assert_eq!(decoded.swaps[0].raw_amount_in, 17);
    assert_eq!(decoded.swaps[0].raw_amount_out, 9);
}
